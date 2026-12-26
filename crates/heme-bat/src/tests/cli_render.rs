//! `bbat_cli_render_tests.blood`, ported test by test: argument parsing, themes, detection, git
//! hunks, every renderer decoration, and whole runs against captured streams.
use super::support::*;
use crate::app::{self, adjust_width, clamp_width};
use crate::cli::Config;
use crate::detect::*;
use crate::lex::*;
use crate::render::emit::*;
use crate::render::lines::*;
use crate::render::{self, *};
use crate::sink::{self, Sink, pager_command};
use crate::theme::{self, *};

// Blood passes these by value.
fn can_passthrough(o: Opts, ranges: &[LineRange], hl: &[LineRange]) -> bool {
    render::can_passthrough(&o.with(&ThemeSgr::none()), ranges, hl)
}

fn render_can_fast_plain(o: Opts, hl: &[LineRange]) -> bool {
    can_fast_plain(&o.with(&ThemeSgr::none()), hl)
}

fn resolve_deco_enabled(cfg: Config, env: TermEnv) -> bool {
    app::resolve_deco_enabled(&cfg, &env)
}

fn should_page(cfg: Config, env: TermEnv) -> bool {
    app::should_page(&cfg, &env)
}

fn resolve_theme(name: Option<&str>) -> Theme {
    *theme::resolve_theme(name).unwrap()
}

fn bake_theme_sgr(palette: Theme, depth: ColorDepth) -> ThemeSgr {
    theme::bake_theme_sgr(&palette, depth)
}

fn detect_color_depth(env: &TestEnv, tty: bool) -> ColorDepth {
    app::detect_color_depth(tty, &*env.lookup())
}

fn pager_is_blank(command: Option<&str>) -> bool {
    sink::pager_is_blank(command)
}

const THEME_MONOKAI_EXTENDED: usize = 0;
const THEME_ONE_HALF_DARK: usize = 1;
const THEME_ONE_HALF_LIGHT: usize = 2;
const THEME_GITHUB: usize = 3;
const THEME_NORD: usize = 4;
const THEME_DRACULA: usize = 5;
const THEME_SOLARIZED_DARK: usize = 6;
const THEME_SOLARIZED_LIGHT: usize = 7;
const THEME_GRUVBOX_DARK: usize = 8;
const THEME_TOKYO_NIGHT: usize = 9;
const THEME_ANSI: usize = 10;
const THEME_LEET: usize = 11;

fn theme_palette(theme: usize) -> Theme {
    THEMES[theme]
}

fn bt_theme_is(key: &str, want: usize) -> bool {
    theme_id(key) == Some(want)
}

/// The escape `push_sgr_token` writes for one token kind at `depth`.
fn bt_sgr(p: Theme, kind: TokenKind, depth: ColorDepth) -> String {
    let mut out = Vec::new();
    push_sgr_token(&mut out, p.tokens[kind as usize], depth);
    String::from_utf8(out).unwrap()
}

fn bt_size_str(size: u64) -> String {
    format_file_size(size)
}

fn bt_rule(n: usize) -> String {
    "─".repeat(n)
}

fn bt_lang(path: &str) -> Lang {
    detect_lang(path, b"")
}

fn bt_lang_head(path: impl AsRef<str>, line: &str) -> Lang {
    detect_lang(path.as_ref(), line.as_bytes())
}

fn bt_changes(diff: impl AsRef<str>) -> Vec<ChangeKind> {
    parse_git_changes(diff.as_ref().as_bytes())
}

/// 9000 ASCII bytes with one NUL at `at`, for the binary probe window.
fn bt_ascii_nul_at(at: usize) -> Vec<u8> {
    let mut v = vec![b'a'; 9000];
    v[at] = 0;
    v
}

fn bt_numbers_style() -> StyleFlags {
    StyleFlags {
        numbers: true,
        ..StyleFlags::default()
    }
}

fn bt_grid_style() -> StyleFlags {
    StyleFlags {
        grid: true,
        ..StyleFlags::default()
    }
}

fn bt_rule_style() -> StyleFlags {
    StyleFlags {
        rule: true,
        ..StyleFlags::default()
    }
}

fn bt_snip_style() -> StyleFlags {
    StyleFlags {
        snip: true,
        ..StyleFlags::default()
    }
}

/// Every case asks `wrap_enabled`, the one place the wrap rule lives.
fn bt_wrap(color: bool, deco: bool, mode: WrapMode, tty: bool, grid: bool) -> bool {
    let style = if grid {
        bt_grid_style()
    } else {
        StyleFlags::default()
    };
    let mut opts = bt_opts(style, color, deco, 80);
    opts.wrap = mode;
    opts.is_tty = tty;
    wrap_enabled(&opts.with(&ThemeSgr::none()))
}

fn of_str(s: impl AsRef<str>) -> Vec<u8> {
    s.as_ref().into()
}

fn bytes_eq(a: impl AsRef<[u8]>, b: impl AsRef<[u8]>) -> bool {
    a.as_ref() == b.as_ref()
}

fn replace_all(s: impl AsRef<str>, from: &str, to: &str) -> String {
    s.as_ref().replace(from, to)
}

/// Render through chosen escapes. `scratch_cap` 0 is Blood's way to force the general path; here
/// a highlight past the end of the input does that, and highlights nothing.
fn bt_render_raw(
    data: impl AsRef<[u8]>,
    name: &str,
    opts: Opts,
    sgr: &ThemeSgr,
    scratch_cap: usize,
    ranges: &[LineRange],
    hl: &[LineRange],
) -> Vec<u8> {
    let nowhere = [LineRange {
        start: 999_999,
        end: 999_999,
    }];
    let hl = if scratch_cap == 0 { &nowhere } else { hl };
    bt_render_with(data.as_ref(), name, opts, sgr, ranges, hl, &[])
}

/// The 1-based inclusive lines `from..=to` of `raw`.
fn bt_slice_lines(raw: impl AsRef<[u8]>, from: usize, to: usize) -> Vec<u8> {
    let lines = raw.as_ref().split_inclusive(|b| *b == b'\n');
    lines
        .skip(from - 1)
        .take(to - from + 1)
        .flatten()
        .copied()
        .collect()
}

fn bt_push_bytes(buf: &mut Vec<u8>, chunk: &[u8]) {
    buf.extend_from_slice(chunk);
}

fn bt_assert_fast_matches_slow(data: impl AsRef<[u8]>, name: &str, opts: Opts) {
    let (data, sgr) = (data.as_ref(), opts.sgr());
    let fast = bt_render_raw(data, name, opts, &sgr, SCRATCH_CAP, &[], &[]);
    let slow = bt_render_raw(data, name, opts, &sgr, 0, &[], &[]);
    assert_eq!(text(&fast), text(&slow));
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn action_flags_v_version_h_help_l_list_languages_and_list_themes() {
    {
        let env = TestEnv::default();
        assert!(is_action(bt_action(&env, &["-V"]), "Version"));
        assert!(is_action(bt_action(&env, &["--version"]), "Version"));
        assert!(is_action(bt_action(&env, &["-h"]), "Help"));
        assert!(is_action(bt_action(&env, &["--help"]), "Help"));
        assert!(is_action(bt_action(&env, &["-L"]), "ListLanguages"));
        assert!(is_action(
            bt_action(&env, &["--list-languages"]),
            "ListLanguages"
        ));
        assert!(is_action(bt_action(&env, &["--list-themes"]), "ListThemes"));
    }
}

#[test]
fn help_and_version_remain_usable_with_broken_display_defaults() {
    {
        let env = TestEnv::default();
        env.set("BAT_TABS", "oops");
        assert!(is_action(bt_action(&env, &["--help"]), "Help"));
        assert!(is_action(bt_action(&env, &["--version"]), "Version"));
        assert!(bt_rejects(&env, &["-"]));
        env.set("BAT_TABS", "4");
        env.set("BAT_STYLE", "oops");
        assert!(is_action(bt_action(&env, &["-V"]), "Version"));
        assert!(is_action(bt_action(&env, &["-h"]), "Help"));
    }
}

#[test]
fn explicit_color_hints_override_term_and_generic_256color_terminals_stay_indexed() {
    {
        let env = TestEnv::default();
        for name in ["xterm-256color", "tmux-256color", "screen-256color"] {
            env.set("TERM", name);
            assert!(detect_color_depth(&env, true) == ColorDepth::Ansi256);
        }
        env.set("COLORTERM", "truecolor");
        assert!(detect_color_depth(&env, true) == ColorDepth::TrueColor);
        env.set("COLORTERM", "");
        env.set("TERM", "xterm-kitty");
        assert!(detect_color_depth(&env, true) == ColorDepth::TrueColor);
        env.set("TERM", "dumb");
        assert!(detect_color_depth(&env, true) == ColorDepth::Ansi16);
    }
}

#[test]
fn defaults_stdin_input_auto_modes_tab_pass_through_and_monokai() {
    {
        let env = TestEnv::default();
        let none: &[&str] = &[];
        let c: Config = bt_parse_cfg(&env, none);
        assert!(c.inputs.len() == 1);
        assert!(c.inputs[0].is_stdin);
        assert!(c.inputs[0].path == "-");
        assert!(c.style == StyleFlags::DEFAULT);
        assert!(!c.style_explicit);
        assert!(c.plain_count == 0);
        assert!(c.color == When::Auto);
        assert!(c.decorations == When::Auto);
        assert!(c.paging == When::Auto);
        assert!(bt_is_none_str(&c.pager));
        assert!(bt_is_none_str(&c.language));
        assert!(bt_is_none_str(&c.theme));
        assert!(c.tabs == 0);
        assert!(c.wrap == WrapMode::Auto);
        assert!(c.squeeze_limit == 1);
        assert!(c.diff_context == 2);
        assert!(c.strip_ansi == When::Auto);
    }
}

#[test]
fn p_counts_once_and_pp_counts_twice_the_second_time_disabling_paging() {
    {
        let env = TestEnv::default();
        let one: Config = bt_parse_cfg(&env, &["-p"]);
        assert!(one.plain_count == 1);
        assert!(one.paging == When::Auto);
        assert!(one.style == StyleFlags::default());
        let two: Config = bt_parse_cfg(&env, &["-pp"]);
        assert!(two.plain_count == 2);
        assert!(two.paging == When::Never);
        let split: Config = bt_parse_cfg(&env, &["-p", "-p"]);
        assert!(split.plain_count == 2 && split.paging == When::Never);
        let long: Config = bt_parse_cfg(&env, &["--plain"]);
        assert!(long.plain_count == 1);
    }
}

#[test]
fn n_cancels_an_earlier_p_count_and_restores_pps_paging() {
    {
        let env = TestEnv::default();
        // `-n` starts the plain count over: a trailing `-p` counts once, not three times.
        let pnp: Config = bt_parse_cfg(&env, &["-p", "-n", "-p"]);
        assert!(pnp.plain_count == 1);
        assert!(pnp.paging == When::Auto);
        assert!(!pnp.number_from_cli && !pnp.style.numbers);
        // `-pp`'s forced "no pager" returns to auto when `-n` cancels it, but an explicit
        // `--paging` value survives (never stays never, auto stays auto, always stays always).
        let ppn: Config = bt_parse_cfg(&env, &["-pp", "-n"]);
        assert!(ppn.plain_count == 0);
        assert!(ppn.paging == When::Auto);
        assert!(ppn.number_from_cli && ppn.style.numbers);
        let np: Config = bt_parse_cfg(&env, &["-n", "-pp"]);
        assert!(np.plain_count == 2 && np.paging == When::Never);
        assert!(bt_parse_cfg(&env, &["--paging=never", "-n"]).paging == When::Never);
        assert!(bt_parse_cfg(&env, &["--paging=never", "-pp", "-n"]).paging == When::Never);
        assert!(bt_parse_cfg(&env, &["--paging=auto", "-pp", "-n"]).paging == When::Auto);
        assert!(bt_parse_cfg(&env, &["--paging=always", "-pp", "-n"]).paging == When::Always);
        // A second -p after --paging=always turns the pager off; the reverse order keeps it.
        assert!(bt_parse_cfg(&env, &["--paging=always", "-pp"]).paging == When::Never);
        assert!(bt_parse_cfg(&env, &["-pp", "--paging=always"]).paging == When::Always);
    }
}

#[test]
fn style_is_validated_after_n_or_p_but_cannot_replace_their_style() {
    {
        let env = TestEnv::default();
        assert!(bt_rejects(&env, &["-n", "--style=bogus"]));
        assert!(bt_rejects(&env, &["-n", "--style="]));
        assert!(bt_rejects(&env, &["-p", "--style=bogus"]));
        assert!(bt_rejects(&env, &["--style=bogus", "-n"]));
        assert!(bt_rejects(&env, &["--style=", "-p"]));
        // A valid list after -n parses but -n keeps its numbers-only style.
        let numbers: Config = bt_parse_cfg(&env, &["-n", "--style=full"]);
        assert!(numbers.style.numbers && !numbers.style.grid && numbers.style_explicit);
        // An active -p keeps plain over a later --style, as bat does in either order.
        let plain: Config = bt_parse_cfg(&env, &["-p", "--style=full"]);
        assert!(plain.style == StyleFlags::default() && plain.style_explicit);
        let plain_after: Config = bt_parse_cfg(&env, &["--style=full", "-p"]);
        assert!(plain_after.style == StyleFlags::default());
        // Without either flag the list still replaces the component set.
        assert!(bt_parse_cfg(&env, &["--style=full"]).style == StyleFlags::FULL);
    }
}

#[test]
fn style_full_and_style_plain_replace_the_whole_component_set() {
    {
        let env = TestEnv::default();
        let full: Config = bt_parse_cfg(&env, &["--style=full"]);
        assert!(full.style == StyleFlags::FULL);
        assert!(full.style_explicit);
        assert!(full.style.numbers && full.style.changes && full.style.grid);
        assert!(full.style.header_filename && full.style.header_filesize);
        let plain: Config = bt_parse_cfg(&env, &["--style=plain"]);
        assert!(plain.style == StyleFlags::default());
        assert!(plain.style_explicit);
        assert!(!plain.style.numbers && !plain.style.grid);
    }
}

#[test]
fn style_numbers_grid_starts_from_plain_and_adds_both_components() {
    {
        let env = TestEnv::default();
        let c: Config = bt_parse_cfg(&env, &["--style=numbers,grid"]);
        assert!(c.style.numbers);
        assert!(c.style.grid);
        assert!(!c.style.changes);
        assert!(!c.style.header_filename);
        assert!(!c.style.header_filesize);
        assert!(!c.style.snip);
        assert!(c.style_explicit);
    }
}

#[test]
fn style_header_is_an_alias_for_header_filename_only() {
    {
        let env = TestEnv::default();
        let header: Config = bt_parse_cfg(&env, &["--style=header"]);
        assert!(header.style.header_filename);
        assert!(!header.style.header_filesize);
        assert!(!header.style.numbers && !header.style.grid);
        let plus: Config = bt_parse_cfg(&env, &["--style=default,+header"]);
        assert!(plus.style.header_filename && !plus.style.header_filesize);
        let minus: Config = bt_parse_cfg(&env, &["--style=full,-header"]);
        assert!(!minus.style.header_filename && minus.style.header_filesize);
        let sized: Config = bt_parse_cfg(&env, &["--style=header-filesize"]);
        assert!(!sized.style.header_filename && sized.style.header_filesize);
    }
}

#[test]
fn style_default_grid_plus_header_filesize_resets_removes_and_adds_in_order() {
    {
        let env = TestEnv::default();
        let c: Config = bt_parse_cfg(&env, &["--style=default,-grid,+header-filesize"]);
        assert!(c.style.numbers && c.style.changes && c.style.snip);
        assert!(!c.style.grid);
        assert!(c.style.header_filename && c.style.header_filesize);
        assert!(!c.style.rule);
    }
}

#[test]
fn color_decorations_and_paging_take_auto_always_and_never() {
    {
        let env = TestEnv::default();
        assert!(bt_parse_cfg(&env, &["--color=always"]).color == When::Always);
        assert!(bt_parse_cfg(&env, &["--color=never"]).color == When::Never);
        assert!(bt_parse_cfg(&env, &["--color", "auto"]).color == When::Auto);
        assert!(bt_parse_cfg(&env, &["--decorations=always"]).decorations == When::Always);
        assert!(bt_parse_cfg(&env, &["--decorations=never"]).decorations == When::Never);
        assert!(bt_parse_cfg(&env, &["--decorations", "auto"]).decorations == When::Auto);
        assert!(bt_parse_cfg(&env, &["--paging=always"]).paging == When::Always);
        assert!(bt_parse_cfg(&env, &["--paging=never"]).paging == When::Never);
        assert!(bt_parse_cfg(&env, &["--paging", "auto"]).paging == When::Auto);
    }
}

#[test]
fn resolve_deco_enabled_a_pipe_honours_n_like_cat_n_a_terminal_keeps_every_style() {
    {
        let env = TestEnv::default();
        let pipe: TermEnv = TermEnv {
            stdout_tty: false,
            width: 80,
            color_depth: ColorDepth::Ansi256,
        };
        let tty: TermEnv = TermEnv {
            stdout_tty: true,
            width: 80,
            color_depth: ColorDepth::Ansi256,
        };
        let bare: &[&str] = &[];
        assert!(!resolve_deco_enabled(bt_parse_cfg(&env, bare), pipe));
        // A terminal decorates under every style, explicit or not.
        assert!(resolve_deco_enabled(
            bt_parse_cfg(&env, &["--style=full"]),
            tty
        ));
        assert!(resolve_deco_enabled(
            bt_parse_cfg(&env, &["--style=numbers"]),
            tty
        ));
        // A pipe only decorates for `-n`/`--number`: an explicit --style and -p stay raw.
        assert!(!resolve_deco_enabled(
            bt_parse_cfg(&env, &["--style=full"]),
            pipe
        ));
        assert!(!resolve_deco_enabled(
            bt_parse_cfg(&env, &["--style=numbers"]),
            pipe
        ));
        assert!(resolve_deco_enabled(bt_parse_cfg(&env, &["-n"]), pipe));
        assert!(resolve_deco_enabled(
            bt_parse_cfg(&env, &["--number"]),
            pipe
        ));
        assert!(!resolve_deco_enabled(bt_parse_cfg(&env, &["-p"]), pipe));
        assert!(!resolve_deco_enabled(
            bt_parse_cfg(&env, &["-n", "-p"]),
            pipe
        ));
        assert!(resolve_deco_enabled(
            bt_parse_cfg(&env, &["-p", "-n"]),
            pipe
        ));
        // Plain output stays undecorated on a terminal too, so `-p` never auto-wraps a copy.
        assert!(!resolve_deco_enabled(bt_parse_cfg(&env, &["-p"]), tty));
        assert!(!resolve_deco_enabled(bt_parse_cfg(&env, &["-pp"]), tty));
        assert!(!resolve_deco_enabled(bt_parse_cfg(&env, &["--plain"]), tty));
        assert!(!resolve_deco_enabled(
            bt_parse_cfg(&env, &["-n", "-p"]),
            tty
        ));
        assert!(!resolve_deco_enabled(
            bt_parse_cfg(&env, &["-p", "-n", "-p"]),
            tty
        ));
        assert!(resolve_deco_enabled(bt_parse_cfg(&env, &["-p", "-n"]), tty));
        // --decorations wins outright in both directions.
        assert!(!resolve_deco_enabled(
            bt_parse_cfg(&env, &["-n", "--decorations=never"]),
            pipe
        ));
        assert!(resolve_deco_enabled(
            bt_parse_cfg(&env, &["--decorations=always"]),
            pipe
        ));
        assert!(resolve_deco_enabled(
            bt_parse_cfg(&env, &["-n", "--decorations=always"]),
            tty
        ));
    }
}

#[test]
fn pager_l_language_and_theme_store_their_values() {
    {
        let env = TestEnv::default();
        let c: Config = bt_parse_cfg(&env, &["--pager=less", "-l", "rs", "--theme=Nord"]);
        assert!(bt_opt_eq(&c.pager, "less"));
        assert!(bt_opt_eq(&c.language, "rs"));
        assert!(bt_opt_eq(&c.theme, "Nord"));
        assert!(bt_opt_eq(
            &bt_parse_cfg(&env, &["--language=python"]).language,
            "python"
        ));
        assert!(bt_opt_eq(
            &bt_parse_cfg(&env, &["--theme", "Dracula"]).theme,
            "Dracula"
        ));
    }
}

#[test]
fn r_m_n_n_plus_k_and_repeated_ranges_fill_the_line_list() {
    {
        let env = TestEnv::default();
        let a: Config = bt_parse_cfg(&env, &["-r", "2:5"]);
        assert!(a.ranges.len() == 1);
        assert!(a.ranges[0].start == 2 && a.ranges[0].end == 5);
        let b: Config = bt_parse_cfg(&env, &["--line-range=:10"]);
        assert!(b.ranges.len() == 1);
        assert!(b.ranges[0].start == 0 && b.ranges[0].end == 10);
        let d: Config = bt_parse_cfg(&env, &["-r", "5:"]);
        assert!(d.ranges[0].start == 5 && d.ranges[0].end == 0);
        let e: Config = bt_parse_cfg(&env, &["-r", "10:+5"]);
        assert!(e.ranges[0].start == 10 && e.ranges[0].end == 15);
        let zero: Config = bt_parse_cfg(&env, &["-r", "3:+0"]);
        assert!(zero.ranges[0].start == 3 && zero.ranges[0].end == 3);
        let many: Config = bt_parse_cfg(&env, &["-r", "1:2", "-r", "7:9"]);
        assert!(many.ranges.len() == 2);
        assert!(many.ranges[0].start == 1 && many.ranges[0].end == 2);
        assert!(many.ranges[1].start == 7 && many.ranges[1].end == 9);
        let single: Config = bt_parse_cfg(&env, &["--line-range=3"]);
        assert!(single.ranges[0].start == 3 && single.ranges[0].end == 3);
    }
}

#[test]
fn invalid_line_ranges_fail_with_fault_usage() {
    {
        let env = TestEnv::default();
        assert!(bt_rejects(&env, &["-r", "0:5"]));
        assert!(bt_rejects(&env, &["-r", "5:2"]));
        assert!(bt_rejects(&env, &["-r", "0"]));
        assert!(bt_rejects(&env, &["-r", "1:0"]));
        assert!(bt_rejects(&env, &["-r", "1:+"]));
        assert!(bt_rejects(&env, &["-r"]));
        assert!(bt_rejects(&env, &["--line-range="]));
    }
}

#[test]
fn h_accepts_n_n_m_and_n_plus_k_highlight_specs() {
    {
        let env = TestEnv::default();
        let a: Config = bt_parse_cfg(&env, &["-H", "3"]);
        assert!(a.highlight_lines.len() == 1);
        assert!(a.highlight_lines[0].start == 3 && a.highlight_lines[0].end == 3);
        let b: Config = bt_parse_cfg(&env, &["--highlight-line=2:4"]);
        assert!(b.highlight_lines[0].start == 2 && b.highlight_lines[0].end == 4);
        let c: Config = bt_parse_cfg(&env, &["-H", "5:+2"]);
        assert!(c.highlight_lines[0].start == 5 && c.highlight_lines[0].end == 7);
        assert!(bt_rejects(&env, &["-H", "4:2"]));
    }
}

#[test]
fn display_flags_a_notation_tabs_wrap_s_and_terminal_width() {
    {
        let env = TestEnv::default();
        let a: Config = bt_parse_cfg(
            &env,
            &[
                "-A",
                "--nonprintable-notation=caret",
                "--tabs=4",
                "--wrap=character",
            ],
        );
        assert!(a.show_all);
        assert!(a.show_all_notation == ShowAllNotation::Caret);
        assert!(a.tabs == 4);
        assert!(a.wrap == WrapMode::Character);
        assert!(
            bt_parse_cfg(&env, &["--nonprintable-notation=unicode"]).show_all_notation
                == ShowAllNotation::Unicode
        );
        assert!(bt_parse_cfg(&env, &["-S"]).wrap == WrapMode::Never);
        let w: Config = bt_parse_cfg(&env, &["--terminal-width=60"]);
        assert!(bt_opt_u64_eq(w.terminal_width, 60) && w.terminal_width_delta == 0);
        let rel: Config = bt_parse_cfg(&env, &["--terminal-width=-10"]);
        assert!(!bt_opt_u64_eq(rel.terminal_width, 0));
        assert!(rel.terminal_width_delta == -10);
        let plus: Config = bt_parse_cfg(&env, &["--terminal-width=+5"]);
        assert!(plus.terminal_width_delta == 5 && !bt_opt_u64_eq(plus.terminal_width, 0));
    }
}

#[test]
fn file_name_d_diff_context_s_squeeze_limit_and_strip_ansi() {
    {
        let env = TestEnv::default();
        let f: Config = bt_parse_cfg(&env, &["--file-name=foo.rs"]);
        assert!(f.file_names.len() == 1 && f.file_names[0] == "foo.rs");
        let d: Config = bt_parse_cfg(&env, &["-d", "--diff-context=3"]);
        assert!(d.diff_only && d.style.changes && d.diff_context == 3);
        assert!(bt_parse_cfg(&env, &["--diff"]).diff_only);
        // An explicit style keeps its own components: `--diff --style=numbers` has no change column.
        let number_only: Config = bt_parse_cfg(&env, &["--diff", "--style=numbers"]);
        assert!(number_only.diff_only && number_only.style.numbers && !number_only.style.changes);
        let s: Config = bt_parse_cfg(&env, &["-s", "--squeeze-limit=2"]);
        assert!(s.squeeze_blank && s.squeeze_limit == 2);
        assert!(bt_parse_cfg(&env, &["--squeeze-blank"]).squeeze_blank);
        assert!(bt_parse_cfg(&env, &["--strip-ansi=always"]).strip_ansi == When::Always);
        assert!(bt_parse_cfg(&env, &["--strip-ansi=never"]).strip_ansi == When::Never);
    }
}

#[test]
fn bundled_short_flags_parse_left_to_right_np_na_sa_and_lrs() {
    {
        let env = TestEnv::default();
        let np: Config = bt_parse_cfg(&env, &["-np"]);
        assert!(np.plain_count == 1);
        assert!(np.style == StyleFlags::default());
        let na: Config = bt_parse_cfg(&env, &["-nA"]);
        assert!(na.style.numbers && na.show_all);
        let sa: Config = bt_parse_cfg(&env, &["-sA"]);
        assert!(sa.squeeze_blank && sa.show_all);
        let lrs: Config = bt_parse_cfg(&env, &["-lrs"]);
        assert!(bt_opt_eq(&lrs.language, "rs"));
    }
}

#[test]
fn ordered_flags_and_repeated_values_retain_their_argv_order_across_files() {
    {
        let env = TestEnv::default();
        let c: Config = bt_parse_cfg(
            &env,
            &[
                "--paging=always",
                "-ppnpS",
                "--wrap",
                "character",
                "-lrs",
                "--file-name=first",
                "-r1",
                "-H2",
                "-",
                "--language=go",
                "--file-name",
                "second",
                "-r",
                "3:5",
                "--highlight-line=4",
                "--",
                "-",
                "-n",
            ],
        );
        assert!(c.plain_count == 1 && !c.number_from_cli && c.paging == When::Always);
        assert!(c.wrap == WrapMode::Character && c.language.as_deref() == Some("go"));
        assert!(
            c.file_names.len() == 2 && c.file_names[0] == "first" && c.file_names[1] == "second"
        );
        assert!(c.ranges.len() == 2 && c.ranges[0].start == 1 && c.ranges[1].end == 5);
        assert!(
            c.highlight_lines.len() == 2
                && c.highlight_lines[0].start == 2
                && c.highlight_lines[1].start == 4
        );
        assert!(c.inputs.len() == 3 && c.inputs[0].is_stdin && !c.inputs[1].is_stdin);
        assert!(c.inputs[1].path == "-" && c.inputs[2].path == "-n");
        assert!(bt_parse_cfg(&env, &["--wrap=character", "-S"]).wrap == WrapMode::Never);
        assert!(
            bt_parse_cfg(&env, &["--wrap=character", "--chop-long-lines"]).wrap == WrapMode::Never
        );
        assert!(
            bt_parse_cfg(&env, &["--chop-long-lines", "--wrap=character"]).wrap
                == WrapMode::Character
        );
        assert!(is_action(
            bt_action(&env, &["-L", "--version"]),
            "ListLanguages"
        ));
        assert!(bt_rejects(&env, &["--color=bad", "--color=never"]));
        assert!(bt_rejects(&env, &["--style=bad", "-p"]));
        assert!(bt_rejects(&env, &["--tabs=1025", "--tabs=4"]));
        assert!(bt_rejects(&env, &["--theme"]));
        assert!(bt_rejects(&env, &["--wrap=bad", "-S"]));
        assert!(bt_rejects(&env, &["--paging=bad", "--paging=auto"]));
        assert!(
            bt_parse_cfg(&env, &["--paging=always", "-pp", "--paging=never", "-n"]).paging
                == When::Never
        );
    }
}

#[test]
fn a_bare_is_stdin_makes_it_a_file_and_no_file_means_stdin() {
    {
        let env = TestEnv::default();
        let literal: Config = bt_parse_cfg(&env, &["--", "-"]);
        assert!(literal.inputs.len() == 1);
        assert!(!literal.inputs[0].is_stdin);
        assert!(literal.inputs[0].path == "-");
        let piped: Config = bt_parse_cfg(&env, &["-"]);
        assert!(piped.inputs.len() == 1 && piped.inputs[0].is_stdin);
        let none: &[&str] = &[];
        let implicit: Config = bt_parse_cfg(&env, none);
        assert!(implicit.inputs.len() == 1 && implicit.inputs[0].is_stdin);
        let mixed: Config = bt_parse_cfg(&env, &["--", "-", "a.txt"]);
        assert!(mixed.inputs.len() == 2);
        assert!(!mixed.inputs[0].is_stdin && mixed.inputs[1].path == "a.txt");
    }
}

#[test]
fn every_environment_default_reads_at_once_bat_language_included() {
    {
        let env = TestEnv::default();
        for (name, value) in [
            ("BAT_THEME", "Nord"),
            ("BAT_STYLE", "full"),
            ("BAT_TABS", "8"),
            ("BAT_LANGUAGE", "rust"),
            ("BAT_PAGER", "less -R"),
        ] {
            env.set(name, value);
        }
        let c: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&c.theme, "Nord"));
        assert!(c.style == StyleFlags::FULL && c.style_explicit);
        assert!(c.tabs == 8);
        assert!(bt_opt_eq(&c.language, "rust"));
        assert!(bt_opt_eq(&c.pager, "less -R"));
    }
}

#[test]
fn bat_theme_bat_style_bat_tabs_and_bat_pager_with_pager_as_the_fallback() {
    {
        let env = TestEnv::default();
        env.set("BAT_THEME", "Nord");
        env.set("BAT_STYLE", "full");
        env.set("BAT_TABS", "8");
        env.set("BAT_PAGER", "less -R");
        let c: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&c.theme, "Nord"));
        assert!(c.style == StyleFlags::FULL && c.style_explicit);
        assert!(c.tabs == 8);
        assert!(bt_opt_eq(&c.pager, "less -R"));
        env.unset("BAT_PAGER");
        env.set("PAGER", "more");
        let fallback: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&fallback.pager, "more"));
        env.set("BAT_PAGER", "less");
        let both: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&both.pager, "less"));
    }
}

#[test]
fn bat_tabs_and_bat_style_are_validated_only_when_argv_needs_them() {
    {
        let env = TestEnv::default();
        env.set("BAT_TABS", "oops");
        // Any --tabs replaces BAT_TABS outright, so its broken default is never parsed.
        assert!(bt_parse_cfg(&env, &["--tabs=4"]).tabs == 4);
        assert!(bt_parse_cfg(&env, &["--tabs", "2"]).tabs == 2);
        assert!(bt_parse_cfg(&env, &["--tabs=0"]).tabs == 0);
        assert!(bt_rejects(&env, &["-"]));
        env.set("BAT_TABS", "4");
        env.set("BAT_STYLE", "oops");
        // -n, -p and a bare --style value each set the whole style.
        assert!(bt_parse_cfg(&env, &["-n"]).style.numbers);
        assert!(bt_parse_cfg(&env, &["-p"]).plain_count == 1);
        assert!(bt_parse_cfg(&env, &["--style=full"]).style == StyleFlags::FULL);
        assert!(bt_parse_cfg(&env, &["--style=numbers"]).style.numbers);
        // A +component only edits the environment style, so that style is still validated.
        assert!(bt_rejects(&env, &["--style=+grid"]));
        assert!(bt_rejects(&env, &["-"]));
        env.set("BAT_STYLE", "plain");
        let added: Config = bt_parse_cfg(&env, &["--style=+grid"]);
        assert!(added.style.grid && !added.style.numbers);
    }
}

#[test]
fn an_empty_pager_disables_paging_and_never_falls_through_to_pager() {
    let tty: TermEnv = TermEnv {
        stdout_tty: true,
        width: 80,
        color_depth: ColorDepth::Ansi256,
    };
    {
        let env = TestEnv::default();
        let blank: Config = bt_parse_cfg(&env, &["--pager="]);
        assert!(bt_opt_eq(&blank.pager, ""));
        assert!(!should_page(blank, tty));
        let forced: Config = bt_parse_cfg(&env, &["--pager=", "--paging=always"]);
        assert!(!should_page(forced, tty));
        let default: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_is_none_str(&default.pager));
        assert!(should_page(default, tty));
        let never: Config = bt_parse_cfg(&env, &["--pager=less", "--paging=never"]);
        assert!(!should_page(never, tty));
        assert!(pager_is_blank(Some("")) && pager_is_blank(Some("   ")));
        assert!(!pager_is_blank(Some("less")) && !pager_is_blank(None));
    }
    {
        let env = TestEnv::default();
        // BAT_PAGER="" is an instruction, not an absent default: PAGER never gets a say.
        env.set("BAT_PAGER", "");
        env.set("PAGER", "more");
        let blank: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&blank.pager, ""));
        assert!(!should_page(blank, tty));
        env.unset("BAT_PAGER");
        let fallback: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&fallback.pager, "more"));
        assert!(should_page(fallback, tty));
    }
}

#[test]
fn bat_language_sets_the_default_language_and_l_or_language_wins() {
    {
        let env = TestEnv::default();
        env.set("BAT_LANGUAGE", "python");
        let from_env: Config = bt_parse_cfg(&env, &["-"]);
        assert!(bt_opt_eq(&from_env.language, "python"));
        let short: Config = bt_parse_cfg(&env, &["-l", "rust", "-"]);
        assert!(bt_opt_eq(&short.language, "rust"));
        let long: Config = bt_parse_cfg(&env, &["--language=go", "-"]);
        assert!(bt_opt_eq(&long.language, "go"));
        env.set("BAT_LANGUAGE", "");
        let empty: Config = bt_parse_cfg(&env, &["-"]);
        assert!(empty.language.is_none());
        env.unset("BAT_LANGUAGE");
        let unset: Config = bt_parse_cfg(&env, &["-"]);
        assert!(unset.language.is_none());
    }
}

#[test]
fn flags_override_environment_defaults_read_first() {
    {
        let env = TestEnv::default();
        env.set("BAT_THEME", "Nord");
        env.set("BAT_STYLE", "plain");
        env.set("BAT_TABS", "8");
        let c: Config = bt_parse_cfg(&env, &["--theme=Dracula", "--style=full", "--tabs=2"]);
        assert!(bt_opt_eq(&c.theme, "Dracula"));
        assert!(c.style == StyleFlags::FULL);
        assert!(c.tabs == 2);
    }
}

#[test]
fn theme_aliases_map_to_their_built_in_ids() {
    assert!(bt_theme_is("monokai", THEME_MONOKAI_EXTENDED));
    assert!(bt_theme_is("default", THEME_MONOKAI_EXTENDED));
    assert!(bt_theme_is("dark", THEME_MONOKAI_EXTENDED));
    assert!(bt_theme_is("LIGHT", THEME_GITHUB));
    assert!(bt_theme_is("Monokai Extended", THEME_MONOKAI_EXTENDED));
    assert!(bt_theme_is("monokai-extended", THEME_MONOKAI_EXTENDED));
    assert!(bt_theme_is("dracula", THEME_DRACULA));
    assert!(bt_theme_is("nord", THEME_NORD));
    assert!(bt_theme_is("ansi", THEME_ANSI));
    assert!(bt_theme_is("ansi16", THEME_ANSI));
    assert!(bt_theme_is("1337", THEME_LEET));
    assert!(bt_theme_is("leet", THEME_LEET));
    assert!(bt_theme_is("tokyonight", THEME_TOKYO_NIGHT));
    assert!(bt_theme_is("Tokyo Night", THEME_TOKYO_NIGHT));
    assert!(bt_theme_is("one-half-dark", THEME_ONE_HALF_DARK));
    assert!(bt_theme_is("one half light", THEME_ONE_HALF_LIGHT));
    assert!(bt_theme_is("solarized", THEME_SOLARIZED_DARK));
    assert!(bt_theme_is("solarized-light", THEME_SOLARIZED_LIGHT));
    assert!(bt_theme_is("gruvbox", THEME_GRUVBOX_DARK));
    assert!(bt_theme_is("github-light", THEME_GITHUB));
    assert!(!bt_theme_is("not-a-theme", THEME_ANSI));
}

#[test]
fn push_sgr_token_emits_true_color_256_color_and_16_color_escapes() {
    let mono: Theme = resolve_theme(Some("monokai"));
    assert!(bt_sgr(mono, TokenKind::Keyword, ColorDepth::TrueColor) == "\x1b[0;38;2;249;38;114m");
    assert!(bt_sgr(mono, TokenKind::Control, ColorDepth::TrueColor) == "\x1b[0;1;38;2;249;38;114m");
    assert!(bt_sgr(mono, TokenKind::Keyword, ColorDepth::Ansi256) == "\x1b[0;38;5;197m");
    assert!(bt_sgr(mono, TokenKind::Keyword, ColorDepth::Ansi16) == "\x1b[0;91m");
    let ansi_theme: Theme = resolve_theme(Some("ansi"));
    assert!(bt_sgr(ansi_theme, TokenKind::Keyword, ColorDepth::TrueColor) == "\x1b[0;94m");
    assert!(bt_sgr(ansi_theme, TokenKind::Comment, ColorDepth::Ansi16) == "\x1b[0;3;90m");
    assert!(bt_sgr(ansi_theme, TokenKind::Plain, ColorDepth::Ansi16) == "\x1b[0;37m");
}

#[test]
fn special_basenames_are_recognized_without_an_extension() {
    assert!(bt_lang("Dockerfile") == Lang::Dockerfile);
    assert!(bt_lang("Dockerfile.prod") == Lang::Dockerfile);
    assert!(bt_lang("/x/y/Makefile") == Lang::Makefile);
    assert!(bt_lang("Cargo.lock") == Lang::Toml);
    assert!(bt_lang("package.blood") == Lang::Blood);
    assert!(bt_lang(".bashrc") == Lang::Shell);
    assert!(bt_lang(".env") == Lang::Ini);
    assert!(bt_lang("go.mod") == Lang::Go);
    assert!(bt_lang("CMakeLists.txt") == Lang::Plaintext);
}

#[test]
fn all_twenty_four_registered_extensions_map_to_their_language() {
    assert!(bt_lang("a.txt") == Lang::Plaintext);
    assert!(bt_lang("a.rs") == Lang::Rust);
    assert!(bt_lang("a.blood") == Lang::Blood);
    assert!(bt_lang("a.ts") == Lang::TypeScript);
    assert!(bt_lang("a.js") == Lang::JavaScript);
    assert!(bt_lang("a.py") == Lang::Python);
    assert!(bt_lang("a.go") == Lang::Go);
    assert!(bt_lang("a.c") == Lang::C);
    assert!(bt_lang("a.cpp") == Lang::Cpp);
    assert!(bt_lang("a.json") == Lang::Json);
    assert!(bt_lang("a.yaml") == Lang::Yaml);
    assert!(bt_lang("a.toml") == Lang::Toml);
    assert!(bt_lang("a.md") == Lang::Markdown);
    assert!(bt_lang("a.sh") == Lang::Shell);
    assert!(bt_lang("a.sql") == Lang::Sql);
    assert!(bt_lang("a.html") == Lang::Html);
    assert!(bt_lang("a.xml") == Lang::Xml);
    assert!(bt_lang("a.css") == Lang::Css);
    assert!(bt_lang("a.dockerfile") == Lang::Dockerfile);
    assert!(bt_lang("a.diff") == Lang::Diff);
    assert!(bt_lang("a.mk") == Lang::Makefile);
    assert!(bt_lang("a.zig") == Lang::Zig);
    assert!(bt_lang("a.java") == Lang::Java);
    assert!(bt_lang("a.ini") == Lang::Ini);
    assert!(bt_lang("A.RS") == Lang::Rust);
}

#[test]
fn shebangs_pick_the_interpreter_and_an_extension_wins_over_one() {
    assert!(bt_lang_head("script", "#!/usr/bin/env sh -c 'node x'") == Lang::Shell);
    assert!(bt_lang_head("script", "#!/usr/bin/env -S sh -c 'node x'") == Lang::Shell);
    assert!(
        bt_lang_head(
            "script",
            "#!/usr/bin/env -u NODE FOO=python /bin/zsh -c node"
        ) == Lang::Shell
    );
    assert!(bt_lang_head("script", "#!/opt/node/bin/dash -c python") == Lang::Shell);
    assert!(bt_lang_head("script", "#! /usr/bin/python3.12 -u") == Lang::Python);
    assert!(bt_lang_head("script", "#!/bin/notsh node") == Lang::Plaintext);
    assert!(bt_lang_head("script", "#!/usr/bin/env pythonista") == Lang::Plaintext);
    assert!(bt_lang_head("script", "#!/usr/bin/env -S") == Lang::Plaintext);
    assert!(bt_lang_head("script", "#!/usr/bin/env python3") == Lang::Python);
    assert!(bt_lang_head("script", "#!/bin/bash") == Lang::Shell);
    assert!(bt_lang_head("script", "#!/usr/bin/env node") == Lang::JavaScript);
    assert!(bt_lang_head("script", "#!/usr/bin/env ts-node") == Lang::TypeScript);
    assert!(bt_lang_head("script", "#!/usr/bin/env deno") == Lang::JavaScript);
    assert!(bt_lang_head("script.rs", "#!/bin/bash") == Lang::Rust);
}

#[test]
fn first_line_heuristics_recognize_xml_html_diffs_and_json() {
    assert!(bt_lang_head("stdin", "<?xml version=\"1.0\"?>") == Lang::Xml);
    assert!(bt_lang_head("stdin", "<!DOCTYPE html>") == Lang::Html);
    assert!(bt_lang_head("stdin", "  <html lang=\"en\">") == Lang::Html);
    assert!(bt_lang_head("stdin", "diff --git a/x b/x") == Lang::Diff);
    assert!(bt_lang_head("stdin", "--- a/x") == Lang::Diff);
    assert!(bt_lang_head("stdin", "{\"a\":1}") == Lang::Json);
    assert!(bt_lang_head("stdin", "[1,2]") == Lang::Json);
    assert!(bt_lang_head("stdin", "[dependencies]") == Lang::Plaintext);
    assert!(bt_lang_head("stdin", "plain words") == Lang::Plaintext);
}

#[test]
fn is_binary_chunk_sees_a_nul_only_inside_the_8_kib_probe_and_any_utf_16_bom() {
    let tiny: Vec<u8> = vec![0x61u8, 0x00u8, 0x62u8];
    assert!(is_binary_chunk(&tiny));
    let at_zero: Vec<u8> = bt_ascii_nul_at(0);
    let at_last: Vec<u8> = bt_ascii_nul_at(8191);
    let at_probe: Vec<u8> = bt_ascii_nul_at(8192);
    let at_tail: Vec<u8> = bt_ascii_nul_at(8999);
    assert!(is_binary_chunk(&at_zero));
    assert!(is_binary_chunk(&at_last));
    assert!(!is_binary_chunk(&at_probe));
    assert!(!is_binary_chunk(&at_tail));
    let bom_le: Vec<u8> = vec![0xFFu8, 0xFEu8, 0x61u8];
    let bom_be: Vec<u8> = vec![0xFEu8, 0xFFu8];
    assert!(is_binary_chunk(&bom_le));
    assert!(is_binary_chunk(&bom_be));
    let clean: Vec<u8> = of_str("hello, world\n");
    assert!(!is_binary_chunk(&clean));
    let empty: Vec<u8> = vec![];
    assert!(!is_binary_chunk(&empty));
}

#[test]
fn parse_git_changes_marks_additions_and_a_deletion_above_line_one() {
    let add: Vec<ChangeKind> = bt_changes("@@ -0,0 +1,3 @@\n+a\n+b\n+c\n");
    assert!(add.len() == 4);
    assert!(add[0] == ChangeKind::None);
    assert!(add[1] == ChangeKind::Added);
    assert!(add[2] == ChangeKind::Added);
    assert!(add[3] == ChangeKind::Added);
    let above: Vec<ChangeKind> = bt_changes("@@ -1,2 +0,0 @@\n-a\n-b\n");
    assert!(above.len() == 2);
    assert!(above[1] == ChangeKind::RemovedAbove);
}

#[test]
fn parse_git_changes_marks_a_deletion_below_replacements_and_several_hunks() {
    let below: Vec<ChangeKind> = bt_changes("@@ -7,1 +6,0 @@\n-x\n");
    assert!(below.len() == 7);
    assert!(below[6] == ChangeKind::RemovedBelow);
    let repl: Vec<ChangeKind> = bt_changes("@@ -3,2 +3,2 @@\n-a\n+b\n");
    assert!(repl.len() == 5);
    assert!(repl[3] == ChangeKind::Modified);
    assert!(repl[4] == ChangeKind::Modified);
    let multi: Vec<ChangeKind> = bt_changes("@@ -1 +1 @@\n-a\n+b\n@@ -10,1 +12,2 @@\n-x\n+y\n+z\n");
    assert!(multi.len() == 14);
    assert!(multi[1] == ChangeKind::Modified);
    assert!(multi[2] == ChangeKind::None);
    assert!(multi[12] == ChangeKind::Modified);
    assert!(multi[13] == ChangeKind::Modified);
}

#[test]
fn parse_git_changes_marks_a_single_line_added_at_eof_from_a_count_less_hunk() {
    let eof: Vec<ChangeKind> =
        bt_changes("@@ -12,0 +12 @@\n+newline-added\n\\ No newline at end of file\n");
    assert!(eof.len() == 13);
    assert!(eof[12] == ChangeKind::Added);
    assert!(eof[0] == ChangeKind::None);
    let counted: Vec<ChangeKind> = bt_changes("@@ -12,0 +12,2 @@\n+\n+newline-added\n");
    assert!(counted.len() == 14);
    assert!(counted[12] == ChangeKind::Added && counted[13] == ChangeKind::Added);
}

#[test]
fn parse_git_changes_ignores_malformed_and_combined_hunk_headers() {
    assert!(bt_changes("@@@ -1,2 -1,2 +1,2 @@@\n-a\n+b\n").is_empty());
    assert!(bt_changes("@@ -x +1 @@\n-a\n+b\n").is_empty());
    assert!(bt_changes("not a diff\n").is_empty());
}

#[test]
fn parse_git_changes_drops_earlier_hunks_when_a_later_hunk_exceeds_the_gutter_or_overflows() {
    let first = "@@ -1 +1 @@\n-a\n+b\n";
    assert!(bt_changes(format!("{}@@ -2 +{} @@\n", first, GIT_LINE_LIMIT + 1)).is_empty());
    assert!(bt_changes(format!("{}@@ -2 +{},2 @@\n", first, GIT_LINE_LIMIT)).is_empty());
    assert!(bt_changes(format!("{}@@ -2 +2,18446744073709551616 @@\n", first)).is_empty());
    assert!(bt_changes(format!("{}@@ -18446744073709551616 +2 @@\n", first)).is_empty());
    assert!(bt_changes(format!("{}@@ -x +2 @@\n", first)).len() == 2);
}

#[test]
fn git_hunk_bounds_and_closing_markers_are_validated_before_growing_the_gutter() {
    assert!(bt_changes("@@ -1 +18446744073709551615,1 @@\n").is_empty());
    assert!(bt_changes("@@ -1 +18446744073709551615,0 @@\n").is_empty());
    assert!(bt_changes("@@ -1 +2,18446744073709551615 @@\n").is_empty());
    assert!(bt_changes("@@ -1 +999999999 @@\n").is_empty());
    assert!(bt_changes("@@ -1 +2 @@garbage\n").is_empty());
    assert!(bt_changes("@@ -1 +2,1\n").is_empty());
    assert!(bt_changes("@@ -1 +2 @@ function\n").len() == 3);
    assert!(bt_changes("@@ -1 +2,1 @@\r\n").len() == 3);
}

#[test]
fn the_language_list_names_every_language_with_its_extensions() {
    let list = format_language_list();
    assert!(list.contains("Plain Text:txt,text,log\n"));
    assert!(list.contains("Rust:rs\n"));
    assert!(list.contains("Shell Script:sh,bash,zsh,ksh,dash,fish\n"));
    assert!(list.contains("Dockerfile:dockerfile,docker,containerfile\n"));
    assert!(list.contains("INI:ini,conf,cfg,config,properties,dotenv,env\n"));
    assert!(list.contains("C++:cpp,c++,cxx,cc,hpp,hxx,hh\n"));
}

#[test]
fn format_file_size_rounds_through_b_kb_mb_and_gb() {
    assert!(bt_size_str(0) == "0 B");
    assert!(bt_size_str(61) == "61 B");
    assert!(bt_size_str(999) == "999 B");
    assert!(bt_size_str(1000) == "1.0 KB");
    assert!(bt_size_str(1_048_576u64) == "1048.6 KB");
    assert!(bt_size_str(1_500_000u64) == "1.5 MB");
    assert!(bt_size_str(2_000_000_000u64) == "2.0 GB");
    assert!(bt_size_str(1_049) == "1.0 KB");
    assert!(bt_size_str(1_050) == "1.1 KB");
    assert!(bt_size_str(u64::MAX) == "18446744073.7 GB");
}

#[test]
fn strip_ansi_into_leaves_plain_text_and_removes_csi_and_osc_sequences() {
    assert!(bt_strip_str("plain text\n") == "plain text\n");
    assert!(bt_strip_str("\x1b[1;31mred\x1b[0m") == "red");
    assert!(bt_strip_str("\x1b]8;;http://x\x07link\x1b]8;;\x07") == "link");
    assert!(bt_strip_str("a\x1b[0mb\x1b[0mc") == "abc");
}

#[test]
fn stripping_escapes_cannot_splice_malformed_utf_8_into_a_c1_control() {
    let mut clean: Vec<u8> = vec![];
    strip_ansi_into(b"\xc2\x1b[0m\x9b2J|\xc2\xc2\x9b0m\x1bc\x9d52", &mut clean);
    assert!(bytes_eq(&clean, b"\xef\xbf\xbd\x9b2J|\xef\xbf\xbd\x9d52"));
    let mut again: Vec<u8> = vec![];
    strip_ansi_into(&clean, &mut again);
    assert!(bytes_eq(&again, &clean));
}

#[test]
fn strip_ansi_removes_control_strings_charset_selection_and_truncated_escapes() {
    assert!(
        bt_strip_str("a\x1bPq\x07tail\x1b\\b\x1bXsos\x1b\\c\x1b^pm\x1b\\d\x1b_apc\x1b\\e")
            == "abcde"
    );
    assert!(bt_strip_str("a\x1b]0;title\x07b\x1b]0;title\x1b\\c") == "abc");
    assert!(bt_strip_str("a\x1bc\x1b(0b\x1b☃\x1b[\x1b[31m!") == "ab☃!");
    assert!(bt_strip_str("a\x1bPtail") == "a");
    assert!(bt_strip_str("a\x1b_tail\x1b") == "a");
    assert!(bt_strip_str("a\x1b") == "a");
    let mut opts = bt_opts(StyleFlags::default(), false, false, 80);
    opts.strip_ansi = When::Always;
    assert!(bt_render_str("a\x1bPpayload\nstill hidden\x1b\\b\n", opts) == "a\nb\n");
}

#[test]
fn c1_only_input_uses_the_same_ansi_boundaries_for_stripping_and_retained_tab_stops() {
    let controls =
        "\u{90}q\u{9c}\u{98}sos\u{9c}\u{9e}pm\u{9c}\u{9f}apc\u{9c}\u{9b}31m\u{9d}osc\u{9c}";
    let mut opts = bt_opts(StyleFlags::default(), false, false, 80);
    opts.strip_ansi = When::Always;
    assert!(bt_render_str(format!("Д{}界\u{a0}🚀", controls), opts) == "Д界\u{a0}🚀");
    opts.strip_ansi = When::Never;
    opts.tabs = 4;
    assert!(bt_render_str(format!("ab{}\tx\n", controls), opts) == format!("ab{}  x\n", controls));
}

#[test]
fn can_passthrough_needs_no_color_decoration_tabs_ranges_or_rewriting() {
    let ranges: Vec<LineRange> = vec![];
    let hl: Vec<LineRange> = vec![];
    let mut base: Opts = bt_opts(StyleFlags::default(), false, false, 80);
    base.tabs = 0;
    assert!(can_passthrough(base, &ranges, &hl));
    let mut colored: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    colored.tabs = 0;
    assert!(!can_passthrough(colored, &ranges, &hl));
    let mut decorated: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    decorated.tabs = 0;
    assert!(!can_passthrough(decorated, &ranges, &hl));
    let mut shown: Opts = bt_opts(StyleFlags::default(), false, false, 80);
    shown.tabs = 0;
    shown.show_all = true;
    assert!(!can_passthrough(shown, &ranges, &hl));
    let tabbed: Opts = bt_opts(StyleFlags::default(), false, false, 80);
    assert!(!can_passthrough(tabbed, &ranges, &hl));
    let one: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
    assert!(!can_passthrough(base, &one, &hl));
    let mut stripped: Opts = bt_opts(StyleFlags::default(), false, false, 80);
    stripped.tabs = 0;
    stripped.strip_ansi = When::Always;
    assert!(!can_passthrough(stripped, &ranges, &hl));
    let mut rust_auto: Opts = bt_opts(StyleFlags::default(), false, false, 80);
    rust_auto.tabs = 0;
    rust_auto.lang = Lang::Rust;
    rust_auto.strip_ansi = When::Auto;
    assert!(!can_passthrough(rust_auto, &ranges, &hl));
    assert!(bt_render_str("\x1b[31mfn\x1b[0m\n", rust_auto) == "fn\n");
    let mut plain_auto: Opts = bt_opts(StyleFlags::default(), false, false, 80);
    plain_auto.tabs = 0;
    plain_auto.strip_ansi = When::Auto;
    assert!(can_passthrough(plain_auto, &ranges, &hl));
}

#[test]
fn diff_ranges_widens_each_change_by_diff_context_and_clamps_at_eof() {
    let changes: Vec<ChangeKind> = bt_changes(
        "@@ -3,2 +3,2 @@\n-a\n+b\n@@ -6 +5,0 @@\n-x\n@@ -12,0 +12,2 @@\n+\n+newline-added\n",
    );
    let one: Vec<LineRange> = diff_ranges(&changes, 1, 12);
    assert!(one.len() == 2);
    assert!(one[0].start == 2 && one[0].end == 6);
    assert!(one[1].start == 11 && one[1].end == 12);
    let two: Vec<LineRange> = diff_ranges(&changes, 2, 12);
    assert!(two.len() == 2);
    assert!(two[0].start == 1 && two[0].end == 7);
    assert!(two[1].start == 10 && two[1].end == 12);
    let empty: Vec<ChangeKind> = vec![];
    assert!(diff_ranges(&empty, 2, 12).is_empty());

    // Extreme --diff-context values near u64::MAX must saturate cleanly, never trap integer_overflow.
    let huge_max: Vec<LineRange> = diff_ranges(&changes, usize::MAX, 12);
    assert!(huge_max.len() == 1 && huge_max[0].start == 1 && huge_max[0].end == 12);
    let huge_edge: Vec<LineRange> = diff_ranges(&changes, usize::MAX - 3, 12);
    assert!(huge_edge.len() == 1 && huge_edge[0].start == 1 && huge_edge[0].end == 12);
    let huge_lines: Vec<LineRange> = diff_ranges(&changes, usize::MAX - 3, usize::MAX);
    assert!(huge_lines.len() == 1 && huge_lines[0].start == 1 && huge_lines[0].end == usize::MAX);
}

#[test]
fn diff_rendering_suppresses_empty_frames_and_uses_only_marks_or_their_context() {
    let mut opts = bt_opts(StyleFlags::FULL, false, true, 40);
    opts.diff_only = true;
    opts.file_index = 1;
    let data = "first\nbefore\nchanged\nafter\nlast\n";
    assert!(bt_render_str(data, opts).is_empty());
    let clean: Vec<ChangeKind> = vec![ChangeKind::None, ChangeKind::None, ChangeKind::None];
    assert!(bt_render_full(data, "clean", opts, &[], &[], &clean).is_empty());
    let marks: Vec<ChangeKind> = vec![
        ChangeKind::None,
        ChangeKind::None,
        ChangeKind::None,
        ChangeKind::Modified,
    ];
    let framed = bt_render_full(data, "file.txt", opts, &[], &[], &marks);
    assert!(framed.contains("file.txt"));
    assert!(framed.contains("changed"));
    assert!(!framed.contains("before") && !framed.contains("after"));
    opts.style = StyleFlags::default();
    opts.deco_enabled = false;
    opts.tabs = 0;
    assert!(bt_render_full(data, "file.txt", opts, &[], &[], &marks) == "changed\n");
    opts.diff_context = 1;
    assert!(bt_render_full(data, "file.txt", opts, &[], &[], &marks) == "before\nchanged\nafter\n");
    let ranges: Vec<LineRange> = vec![LineRange { start: 1, end: 2 }];
    assert!(bt_render_full(data, "file.txt", opts, &ranges, &[], &marks) == "before\n");
}

#[test]
fn explicit_line_ranges_intersect_the_diff_and_never_substitute_for_it() {
    let mut opts = bt_opts(StyleFlags::FULL, true, true, 40);
    opts.diff_only = true;
    opts.diff_context = 2;
    let changes = bt_changes("@@ -10,1 +10,1 @@\n-old\n+new\n");
    let data = "line\n".repeat(12);
    let early: Vec<LineRange> = vec![LineRange { start: 1, end: 2 }];
    assert!(bt_render_full(data, "file.txt", opts, &early, &[], &changes).is_empty());
    let windows = diff_ranges(&changes, 2, 12);
    assert!(!shown(1, &early, &windows, true));
    assert!(!shown(10, &early, &windows, true));
    assert!(shown(1, &early, &[], false));
    assert!(shown(8, &[], &windows, true));
    assert!(!shown(8, &[], &[], true));
}

#[test]
fn style_full_draws_the_grid_box_with_file_and_size_rows() {
    let mut o: Opts = bt_opts(StyleFlags::FULL, false, true, 40);
    o.file_size = Some(12);
    let text = bt_render_str("hi\n", o);
    let h5 = bt_rule(5);
    let h34 = bt_rule(34);
    assert!(text.starts_with(&format!("{}┬{}\n", h5, h34)));
    let m5 = bt_rule(5);
    let m34 = bt_rule(34);
    assert!(text.contains(&format!("{}┼{}\n", m5, m34)));
    let b5 = bt_rule(5);
    let b34 = bt_rule(34);
    assert!(text.ends_with(&format!("{}┴{}\n", b5, b34)));
    assert!(text.contains("File: t.txt\n"));
    assert!(text.contains("Size: 12 B\n"));
    assert!(text.contains("│ hi\n"));
}

#[test]
fn n_prints_numbers_only_plain_prints_bare_text() {
    let numbered: Opts = bt_opts(bt_numbers_style(), false, true, 80);
    assert!(bt_render_str("a\nb\n", numbered) == "   1 a\n   2 b\n");
    let bare: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    assert!(bt_render_str("just text\n", bare) == "just text\n");
}

#[test]
fn grid_alone_draws_full_width_rules_and_rule_separates_files() {
    let grid: Opts = bt_opts(bt_grid_style(), false, true, 10);
    let text = bt_render_str("x\n", grid);
    let top = bt_rule(10);
    let bottom = bt_rule(10);
    assert!(text == format!("{}\nx\n{}\n", top, bottom));
    let mut ruled: Opts = bt_opts(bt_rule_style(), false, true, 10);
    ruled.file_index = 1;
    let sep = bt_rule(10);
    assert!(bt_render_str("x\n", ruled) == format!("{}\nx\n", sep));
}

#[test]
fn r_prints_a_single_range_and_two_ranges_keep_their_order() {
    let o: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    let one: Vec<LineRange> = vec![LineRange { start: 2, end: 3 }];
    let none_r: Vec<LineRange> = vec![];
    let none_c: Vec<ChangeKind> = vec![];
    let src: Vec<u8> = of_str("a\nb\nc\nd\n");
    let text = bt_render_full(&src, "t.txt", o, &one, &none_r, &none_c);
    assert!(text == "b\nc\n");
    let two: Vec<LineRange> = vec![
        LineRange { start: 1, end: 1 },
        LineRange { start: 4, end: 4 },
    ];
    let ordered = bt_render_full(&src, "t.txt", o, &two, &none_r, &none_c);
    assert!(ordered.starts_with("a\n"));
    assert!(ordered.ends_with("d\n"));
    assert!(!ordered.contains("b"));
}

#[test]
fn two_ranges_with_a_gap_print_the_8_snip_separator_and_snip_can_be_off() {
    let o: Opts = bt_opts(bt_snip_style(), false, true, 80);
    let rs: Vec<LineRange> = vec![
        LineRange { start: 1, end: 1 },
        LineRange { start: 3, end: 3 },
    ];
    let none_h: Vec<LineRange> = vec![];
    let none_c: Vec<ChangeKind> = vec![];
    let src: Vec<u8> = of_str("a\nb\nc\n");
    let text = bt_render_full(&src, "t.txt", o, &rs, &none_h, &none_c);
    assert!(text.starts_with("a\n"));
    assert!(text.ends_with("c\n"));
    assert!(text.contains("8<"));
    assert!(!text.contains("b"));
    let no_snip: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    let plain_text = bt_render_full(&src, "t.txt", no_snip, &rs, &none_h, &none_c);
    assert!(plain_text == "a\nc\n");
}

#[test]
fn h_paints_its_line_with_the_highlight_background_leaving_others_untouched() {
    let o: Opts = bt_opts(StyleFlags::default(), true, true, 40);
    let ranges: Vec<LineRange> = vec![];
    let hl: Vec<LineRange> = vec![LineRange { start: 2, end: 2 }];
    let changes: Vec<ChangeKind> = vec![];
    let src: Vec<u8> = of_str("one\ntwo\n");
    let text = bt_render_full(&src, "t.txt", o, &ranges, &hl, &changes);
    assert!(text.starts_with("one\n"));
    assert!(text.contains("\x1b[0;48;5;236;"));
    assert!(text.contains("\x1b[48;5;236m"));
    assert!(text.contains("two"));
    assert!(text.contains("\x1b[0m\n"));
}

#[test]
fn h_under_the_ansi_theme_underlines_the_highlighted_line() {
    let mut o: Opts = bt_opts(StyleFlags::default(), true, true, 40);
    o.palette = resolve_theme(Some("ansi"));
    o.color_depth = ColorDepth::Ansi16;
    let ranges: Vec<LineRange> = vec![];
    let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
    let changes: Vec<ChangeKind> = vec![];
    let src: Vec<u8> = of_str("hi\n");
    let text = bt_render_full(&src, "t.txt", o, &ranges, &hl, &changes);
    assert!(text.contains("\x1b[0;4;37m"));
    assert!(text.contains("\x1b[4m"));
    assert!(text.contains("hi"));
}

#[test]
fn a_shows_unicode_pictures_for_space_tab_cr_lf_and_nul() {
    let mut o: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    o.show_all = true;
    assert!(bt_render_str("a b\tc\r\n", o) == "a·b↹c␍␊\n");
    assert!(bt_render_str("\tx\n", o) == "├──┤x␊\n");
    assert!(bt_render_str("x\0y\n", o) == "x␀y␊\n");
    let mut caret: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    caret.show_all = true;
    caret.show_all_notation = ShowAllNotation::Caret;
    assert!(bt_render_str("x\0y\n", caret) == "x^@y^J\n");
    assert!(bt_render_str("a\rb\n", caret) == "a^Mb^J\n");
    assert!(bt_render_str("a b\tc\r\n", caret) == "a·b↹c^M^J\n");
}

#[test]
fn retained_csi_and_osc_are_indivisible_zero_width_runs_for_tabs_wrapping_and_padding() {
    let mut opts = bt_opts(StyleFlags::default(), false, true, 4);
    opts.strip_ansi = When::Never;
    opts.tabs = 4;
    let red = "\x1b[31mfn\x1b[0m";
    assert!(bt_render_str(format!("{}\tx\n", red), opts) == format!("{}  x\n", red));
    let link = "\x1b]8;;https://example.org\x07ab\x1b]8;;\x1b\\";
    assert!(bt_render_str(format!("{}\tx\n", link), opts) == format!("{}  x\n", link));
    opts.wrap = WrapMode::Character;
    assert!(bt_render_str(format!("{}\tx\n", red), opts) == format!("{}  \nx\n", red));
    assert!(bt_render_str(format!("12{}x\n", link), opts) == format!("12{}\nx\n", link));
    opts.color_enabled = true;
    opts.lang = Lang::Rust;
    assert!(bt_strip_str(bt_render_str(format!("{}\tx\n", red), opts)) == "fn  \nx\n");
    let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
    let padded = bt_render_full(format!("{}\n", red), "t.rs", opts, &[], &hl, &[]);
    assert!(bt_strip_str(padded) == "fn  \n");
}

#[test]
fn colored_spans_share_tab_stops_with_plain_output_and_show_all() {
    let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.lang = Lang::Rust;
    opts.tabs = 4;
    let raw = bt_render_str("fn\tx\n", opts);
    assert!(raw.contains("\x1b["));
    assert!(bt_strip_str(raw) == "fn  x\n");
    opts.color_enabled = false;
    assert!(bt_render_str("fn\tx\n", opts) == "fn  x\n");
    opts.color_enabled = true;
    assert!(bt_strip_str(bt_render_str("fn\t日\tx\n", opts)) == "fn  日  x\n");
    opts.show_all = true;
    assert!(bt_strip_str(bt_render_str("fn\tx\n", opts)) == "fn├┤x␊\n");
    opts.color_enabled = false;
    assert!(bt_render_str("fn\tx\n", opts) == "fn├┤x␊\n");
}

#[test]
fn tabs_expands_to_the_requested_tab_stops() {
    let four: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    assert!(bt_render_str("a\tb\n", four) == "a   b\n");
    let mut eight: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    eight.tabs = 8;
    assert!(bt_render_str("a\tb\n", eight) == "a       b\n");
    assert!(bt_render_str("ab\tc\n", eight) == "ab      c\n");
}

#[test]
fn tabs_0_measures_a_passed_through_tab_at_8_column_terminal_stops() {
    // Without --tabs the raw tab goes to the terminal, which stops every 8 columns; measuring it
    // as 4 would both under-wrap here and over-pad a highlighted row below.
    let mut raw: Opts = bt_opts(StyleFlags::default(), false, true, 8);
    raw.tabs = 0;
    raw.wrap = WrapMode::Character;
    assert!(bt_render_str("12\tX\n", raw) == "12\t\nX\n");
    let mut four: Opts = bt_opts(StyleFlags::default(), false, true, 8);
    four.tabs = 4;
    four.wrap = WrapMode::Character;
    assert!(bt_render_str("12\tX\n", four) == "12  X\n");
    // -A keeps its own 4-column default: the notation, not the terminal, decides the stop.
    let mut shown: Opts = bt_opts(StyleFlags::default(), false, true, 8);
    shown.tabs = 0;
    shown.show_all = true;
    assert!(bt_render_str("12\tX\n", shown) == "12├┤X␊\n");
    // A decorated row's raw tab stops count from the printed row's start, panel included:
    // "   1 " is 5 columns, so the tab after "a" reaches column 8 and adds 2, not 3.
    let mut numbered: Opts = bt_opts(bt_numbers_style(), true, true, 20);
    numbered.tabs = 0;
    let ranges: Vec<LineRange> = vec![];
    let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
    let changes: Vec<ChangeKind> = vec![];
    let src: Vec<u8> = of_str("a\tb\n");
    let padded = bt_render_full(&src, "t.txt", numbered, &ranges, &hl, &changes);
    let pad = " ".repeat(11);
    assert!(padded.ends_with(&format!("b\x1b[48;5;236m{}\x1b[0m\n", pad)));
    // Grid without numbers/changes draws no left gutter (width >= 12 keeps geom.grid true),
    // so raw tabs still start at column 0: "1234567\tX" is 9 cols (fits in 12 without wrap),
    // and "a\tb" is 9 cols (pads 3 spaces in 12, not 5).
    let mut grid_wrap: Opts = bt_opts(bt_grid_style(), false, true, 12);
    grid_wrap.tabs = 0;
    grid_wrap.wrap = WrapMode::Character;
    let grid_wrapped = bt_render_str("1234567\tX\n", grid_wrap);
    assert!(grid_wrapped.contains("1234567\tX\n"));
    let mut grid_hl: Opts = bt_opts(bt_grid_style(), true, true, 12);
    grid_hl.tabs = 0;
    let grid_padded = bt_render_full(&src, "t.txt", grid_hl, &ranges, &hl, &changes);
    assert!(grid_padded.contains("b\x1b[48;5;236m   \x1b[0m\n"));
    // Numbers + grid adds the 2-column "│ " bar (5 + 2 = 7 cols): "a" lands at col 7, then
    // "\t" starts at col 8 (adv 8 -> col 16) + "b" = 10 content cols in 13 -> 3 spaces pad.
    let ng_style = StyleFlags {
        numbers: true,
        grid: true,
        ..StyleFlags::default()
    };
    let mut ng_hl: Opts = bt_opts(ng_style, true, true, 20);
    ng_hl.tabs = 0;
    let ng_padded = bt_render_full(&src, "t.txt", ng_hl, &ranges, &hl, &changes);
    assert!(ng_padded.contains("b\x1b[48;5;236m   \x1b[0m\n"));
}

#[test]
fn wrap_character_splits_a_long_line_and_blanks_the_continuation_panel() {
    let mut o: Opts = bt_opts(bt_numbers_style(), false, true, 20);
    o.wrap = WrapMode::Character;
    assert!(bt_render_str("01234567890123456789\n", o) == "   1 012345678901234\n     56789\n");
    let never: Opts = bt_opts(bt_numbers_style(), false, true, 20);
    assert!(bt_render_str("01234567890123456789\n", never) == "   1 01234567890123456789\n");
}

#[test]
fn an_osc_payload_on_a_skipped_line_cannot_start_a_rust_comment() {
    let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.tabs = 0;
    opts.lang = Lang::Rust;
    opts.strip_ansi = When::Auto;
    let data = "\x1b]0;/*\x07\nfn\n";
    let tail = bt_render_full(
        data,
        "x.rs",
        opts,
        &[LineRange { start: 2, end: 2 }],
        &[],
        &[],
    );
    let keyword = bt_sgr(opts.palette, TokenKind::Keyword, opts.color_depth);
    assert!(tail == format!("{}fn\x1b[0m\n", keyword));
    assert!(bt_render_str(data, opts).ends_with(&tail));
}

#[test]
fn a_skipped_shell_heredoc_terminator_is_stripped_and_cr_trimmed_before_matching() {
    let mut opts = bt_opts(bt_numbers_style(), true, true, 80);
    opts.lang = Lang::Shell;
    opts.strip_ansi = When::Always;
    let data = "cat <<EOF\r\nbody\r\n\x1b[31mEOF\x1b[0m\r\necho\r\n";
    let full = bt_render_str(data, opts);
    let tail = bt_render_full(
        data,
        "x.sh",
        opts,
        &[LineRange { start: 4, end: 4 }],
        &[],
        &[],
    );
    let command = bt_sgr(opts.palette, TokenKind::Keyword, opts.color_depth);
    assert!(tail.contains(&format!("{}echo", command)));
    assert!(full.ends_with(&tail));
    let gap = bt_render_full(
        data,
        "x.sh",
        opts,
        &[
            LineRange { start: 1, end: 1 },
            LineRange { start: 4, end: 4 },
        ],
        &[],
        &[],
    );
    assert!(gap.ends_with(&tail));
    let cr = bt_render_full(
        b"cat <<EOF\r\nEOF\r\necho\r\n",
        "x.sh",
        opts,
        &[LineRange { start: 3, end: 3 }],
        &[],
        &[],
    );
    assert!(cr.contains(&format!("{}echo", command)));
}

#[test]
fn five_digit_numbers_share_one_grid_edge_with_rules_and_wrapped_rows() {
    let mut style = bt_numbers_style();
    style.grid = true;
    let mut opts = bt_opts(style, false, true, 12);
    opts.wrap = WrapMode::Character;
    let data = "\n".repeat(9_998) + "x\n12345";
    let rows = bt_render_full(
        data,
        "t",
        opts,
        &[LineRange {
            start: 9_999,
            end: 0,
        }],
        &[],
        &[],
    );
    assert!(rows == "──────┬─────\n 9999 │ x\n10000 │ 1234\n      │ 5\n──────┴─────\n");
}

#[test]
fn a_range_starting_inside_a_makefile_define_keeps_the_string_color() {
    let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.lang = Lang::Makefile;
    let body = bt_render_full(
        b"define MSG\nhello\nendef\n",
        "Makefile",
        opts,
        &[LineRange { start: 2, end: 2 }],
        &[],
        &[],
    );
    let color = bt_sgr(opts.palette, TokenKind::StringLit, opts.color_depth);
    assert!(body == format!("{}hello\x1b[0m\n", color));
}

#[test]
fn r_inside_a_continued_makefile_rule_treats_include_as_a_prerequisite() {
    {
        let env = TestEnv::default();
        let cfg = bt_parse_cfg(&env, &["-r", "2"]);
        let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
        opts.lang = Lang::Makefile;
        let data = b"all: foo.o \\\ninclude\n";
        let row = bt_render_full(data, "Makefile", opts, &cfg.ranges, &[], &[]);
        assert!(row == "include\n");
        assert!(bt_render_data(data, "Makefile", opts).ends_with(&row));
    }
}

#[test]
fn a_wrapped_colored_line_resets_ansi_before_each_newline() {
    let mut o: Opts = bt_opts(bt_numbers_style(), true, true, 20);
    o.wrap = WrapMode::Character;
    let text = bt_render_str("01234567890123456789\n", o);
    assert!(text.contains("\x1b[0m\n"));
    assert!(text.contains("56789\x1b[0m\n"));
    assert!(!text.contains("0123456789\n"));
}

#[test]
fn a_wrapped_highlighted_span_closes_before_the_break_and_reopens_after_the_panel() {
    let mut o: Opts = bt_opts(bt_numbers_style(), true, true, 24);
    o.lang = Lang::Rust;
    o.wrap = WrapMode::Character;
    let text = bt_render_str("let s = \"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\";\n", o);
    assert!(bt_sgr_lines_reset(&text));
    // The row ends with a reset, then the continuation panel, then the string's own SGR again.
    assert!(text.contains("\x1b[0m\n     \x1b["));
}

#[test]
fn wrap_auto_wraps_only_on_a_terminal_character_wraps_a_styled_row_never_never() {
    let mut auto_pipe: Opts = bt_opts(bt_numbers_style(), false, true, 20);
    auto_pipe.wrap = WrapMode::Auto;
    assert!(bt_render_str("01234567890123456789\n", auto_pipe) == "   1 01234567890123456789\n");
    let mut auto_tty: Opts = bt_opts(bt_numbers_style(), false, true, 20);
    auto_tty.wrap = WrapMode::Auto;
    auto_tty.is_tty = true;
    assert!(
        bt_render_str("01234567890123456789\n", auto_tty) == "   1 012345678901234\n     56789\n"
    );
    let mut chars: Opts = bt_opts(bt_numbers_style(), false, true, 20);
    chars.wrap = WrapMode::Character;
    assert!(bt_render_str("01234567890123456789\n", chars) == "   1 012345678901234\n     56789\n");
}

#[test]
fn a_character_wrap_needs_a_row_of_its_own_an_auto_wrap_needs_decorations() {
    // `bat 0.27.0`: `-p`, a pipe and `--decorations=never` leave no row of the renderer's own, so
    // an explicit character wrap passes the bytes through and the input still streams untouched.
    let mut plain: Opts = bt_opts(StyleFlags::default(), false, false, 10);
    plain.tabs = 0;
    plain.wrap = WrapMode::Character;
    let ranges: Vec<LineRange> = vec![];
    let hl: Vec<LineRange> = vec![];
    assert!(can_passthrough(plain, &ranges, &hl));
    assert!(bt_render_str("0123456789abc\n", plain) == "0123456789abc\n");
    // Color gives the row its own escapes, so the same explicit wrap now breaks it.
    let mut colors: Opts = bt_opts(StyleFlags::default(), true, false, 10);
    colors.lang = Lang::Rust;
    colors.wrap = WrapMode::Character;
    colors.tabs = 0;
    assert!(!can_passthrough(colors, &ranges, &hl));
    // The color-only fast path would stream the row unwrapped, so it must decline too.
    assert!(!render_can_fast_plain(colors, &hl));
    // Auto keeps bat's rule: decorations on, plus a terminal or a grid. A pipe gets one row.
    assert!(!bt_wrap(false, false, WrapMode::Auto, true, false));
    assert!(bt_wrap(false, true, WrapMode::Auto, true, false));
    assert!(!bt_wrap(false, false, WrapMode::Auto, false, true));
    assert!(bt_wrap(false, true, WrapMode::Auto, false, true));
    // A character wrap needs color, a decoration or a terminal before it has a row to rewrite.
    assert!(!bt_wrap(false, false, WrapMode::Character, false, false));
    assert!(bt_wrap(true, false, WrapMode::Character, false, false));
    assert!(bt_wrap(false, true, WrapMode::Character, false, false));
    assert!(bt_wrap(false, false, WrapMode::Character, true, false));
    assert!(!bt_wrap(true, true, WrapMode::Never, true, true));
    let mut auto: Opts = bt_opts(StyleFlags::default(), false, false, 10);
    auto.wrap = WrapMode::Auto;
    auto.is_tty = true;
    assert!(bt_render_str("0123456789abc\n", auto) == "0123456789abc\n");
    // A plain pipe that carries a grid wraps on the grid alone.
    let mut gridded: Opts = bt_opts(bt_grid_style(), false, true, 12);
    gridded.wrap = WrapMode::Auto;
    let rule = bt_rule(12);
    assert!(
        bt_render_str("0123456789abc\n", gridded)
            == format!("{}\n0123456789ab\nc\n{}\n", rule, rule)
    );
    // A colored undecorated wrap keeps every row SGR-balanced and draws no gutter.
    let rows = bt_render_str("let s = \"AAAAAAAA\";\n", colors);
    assert!(!rows.contains("│"));
    assert!(bt_sgr_lines_reset(&rows));
    assert!(bt_strip_str(&rows) == "let s = \"A\nAAAAAAA\";\n");
}

#[test]
fn a_highlighted_line_pads_only_its_last_physical_row_out_to_the_content_width() {
    let mut o: Opts = bt_opts(bt_numbers_style(), true, true, 20);
    o.wrap = WrapMode::Character;
    let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
    let ranges: Vec<LineRange> = vec![];
    let changes: Vec<ChangeKind> = vec![];
    let src: Vec<u8> = of_str("01234567890123456789\n");
    let text = bt_render_full(&src, "t.txt", o, &ranges, &hl, &changes);
    assert!(text.contains("\x1b[0;48;5;236;"));
    assert!(text.contains("012345678901234\x1b[0m\n     \x1b[0;48;5;236;"));
    assert!(text.ends_with("56789\x1b[48;5;236m          \x1b[0m\n"));
}

#[test]
fn decorated_output_drops_the_cr_of_crlf_plain_pass_through_keeps_every_byte() {
    let deco: Opts = bt_opts(bt_numbers_style(), false, true, 40);
    assert!(bt_render_str("a\r\nb\r\n", deco) == "   1 a\n   2 b\n");
    let mut raw: Opts = bt_opts(StyleFlags::default(), false, false, 40);
    raw.tabs = 0;
    assert!(bt_render_str("a\r\nb\r\n", raw) == "a\r\nb\r\n");
    let plain_deco: Opts = bt_opts(StyleFlags::default(), false, true, 40);
    assert!(bt_render_str("a\r\nb\r\n", plain_deco) == "a\r\nb\r\n");
    let mut shown: Opts = bt_opts(StyleFlags::default(), false, true, 40);
    shown.show_all = true;
    assert!(bt_render_str("a\r\n", shown) == "a␍␊\n");
}

#[test]
fn crlf_lexes_like_lf_in_heredocs_make_rules_c_strings_and_yaml_block_scalars() {
    // The lexer never sees the carriage return: it is half of one line ending, and a heredoc
    // terminator, a trailing backslash continuation or a `|` header would each miss with it.
    let mut shell: Opts = bt_opts(bt_numbers_style(), true, true, 80);
    shell.lang = Lang::Shell;
    assert!(
        bt_render_str("cat <<EOF\r\nbody\r\nEOF\r\necho hi\r\n", shell)
            == bt_render_str("cat <<EOF\nbody\nEOF\necho hi\n", shell)
    );
    let mut make: Opts = bt_opts(bt_numbers_style(), true, true, 80);
    make.lang = Lang::Makefile;
    assert!(
        bt_render_str("all: foo.o \\\r\ninclude\r\n", make)
            == bt_render_str("all: foo.o \\\ninclude\n", make)
    );
    let mut c: Opts = bt_opts(bt_numbers_style(), true, true, 80);
    c.lang = Lang::C;
    assert!(
        bt_render_str("#define X \"abc\\\r\ndef\"\r\n", c)
            == bt_render_str("#define X \"abc\\\ndef\"\n", c)
    );
    let mut yaml: Opts = bt_opts(bt_numbers_style(), true, true, 80);
    yaml.lang = Lang::Yaml;
    assert!(
        bt_render_str("key: |\r\n  one\r\n  two\r\nnext: 1\r\n", yaml)
            == bt_render_str("key: |\n  one\n  two\nnext: 1\n", yaml)
    );
    // A colored pipe keeps every raw CR byte but lexes the row exactly as it would with LF.
    let mut pipe: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    pipe.tabs = 0;
    pipe.lang = Lang::Shell;
    let lf = bt_render_str("cat <<EOF\nbody\nEOF\necho hi\n", pipe);
    let crlf = bt_render_str("cat <<EOF\r\nbody\r\nEOF\r\necho hi\r\n", pipe);
    assert!(crlf != lf);
    assert!(replace_all(crlf, "\r", "") == lf);
    // A skipped row still advances the shared state through the same trimmed bytes.
    let ranges: Vec<LineRange> = vec![LineRange { start: 4, end: 4 }];
    let none: Vec<LineRange> = vec![];
    let changes: Vec<ChangeKind> = vec![];
    let body: Vec<u8> = of_str("cat <<EOF\r\nbody\r\nEOF\r\necho hi\r\n");
    let only = bt_render_full(&body, "s.sh", pipe, &ranges, &none, &changes);
    let keyword = bt_sgr(pipe.palette, TokenKind::Keyword, pipe.color_depth);
    assert!(only.contains(&format!("{}echo", keyword)));
    assert!(bt_strip_str(only) == "echo hi\r\n");
}

#[test]
fn style_plain_keeps_an_unterminated_last_line_a_decorated_style_terminates_it() {
    let plain: Opts = bt_opts(StyleFlags::default(), false, true, 40);
    assert!(bt_render_str("no-newline", plain) == "no-newline");
    let numbered: Opts = bt_opts(bt_numbers_style(), false, true, 40);
    assert!(bt_render_str("no-newline", numbered) == "   1 no-newline\n");
    let snipped: Opts = bt_opts(bt_snip_style(), false, true, 40);
    assert!(bt_render_str("no-newline", snipped) == "no-newline\n");
    assert!(bt_render_str("with-newline\n", plain) == "with-newline\n");
}

#[test]
fn squeeze_blank_collapses_blank_runs_to_the_squeeze_limit() {
    let mut one: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    one.squeeze_blank = true;
    assert!(bt_render_str("a\n\n\n\nb\n", one) == "a\n\nb\n");
    let mut two: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    two.squeeze_blank = true;
    two.squeeze_limit = 2;
    assert!(bt_render_str("a\n\n\n\nb\n", two) == "a\n\n\nb\n");
    let off: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    assert!(bt_render_str("a\n\n\n\nb\n", off) == "a\n\n\n\nb\n");
}

#[test]
fn strip_ansi_always_removes_color_a_normal_file_keeps_with_never() {
    let mut strip: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    strip.strip_ansi = When::Always;
    assert!(bt_render_str("\x1b[31mred\x1b[0m\n", strip) == "red\n");
    let keep: Opts = bt_opts(StyleFlags::default(), false, true, 80);
    assert!(keep.strip_ansi == When::Never);
    assert!(bt_render_str("\x1b[31mred\x1b[0m\n", keep) == "\x1b[31mred\x1b[0m\n");
}

#[test]
fn a_binary_file_gets_a_binary_header_a_warning_without_one_and_a_overrides() {
    let cell: Vec<u8> = vec![0x41u8, 0x00u8, 0x42u8];
    let headed: Opts = bt_opts(StyleFlags::DEFAULT, false, true, 20);
    let text = bt_render_data(&cell, "b.bin", headed);
    assert!(text.contains("File: b.bin   <BINARY>\n"));
    assert!(text.contains("┬"));
    assert!(text.contains("┴"));
    assert!(!text.contains("AB"));
    assert!(!text.contains("<EMPTY>"));
    let warned: Opts = bt_opts(StyleFlags::default(), false, true, 20);
    let warning = bt_render_data(&cell, "b.bin", warned);
    assert!(warning.contains("[hbat warning]"));
    assert!(!warning.contains("\x1b"));
    let colored = bt_opts(StyleFlags::default(), true, true, 20);
    let yellow = bt_render_data(&cell, "b.bin", colored);
    assert!(yellow.starts_with("\x1b[33m[hbat warning]\x1b[0m: "));
    assert!(warning.contains("Binary content from file 'b.bin'"));
    let mut shown: Opts = bt_opts(StyleFlags::default(), false, true, 20);
    shown.show_all = true;
    // `--style=plain` copies the input's own line endings, so the unterminated last line stays so.
    assert!(bt_render_data(&cell, "b.bin", shown) == "A␀B");
}

#[test]
fn an_empty_file_shows_empty_with_a_header_and_nothing_without_one() {
    let headed: Opts = bt_opts(StyleFlags::DEFAULT, false, true, 20);
    let tagged = bt_render_str("", headed);
    assert!(tagged.contains("File: t.txt   <EMPTY>\n"));
    let bare: Opts = bt_opts(StyleFlags::default(), false, true, 20);
    assert!(bt_render_str("", bare).is_empty());
    let mut quiet: Opts = bt_opts(StyleFlags::default(), false, false, 20);
    quiet.tabs = 0;
    assert!(bt_render_str("", quiet).is_empty());
    let grid: Opts = bt_opts(bt_grid_style(), false, true, 20);
    assert!(bt_render_str("", grid).is_empty());
    let mut grid_num_style: StyleFlags = bt_grid_style();
    grid_num_style.numbers = true;
    assert!(bt_render_str("", bt_opts(grid_num_style, false, true, 20)).is_empty());
    let mut grid_rule_style: StyleFlags = bt_grid_style();
    grid_rule_style.rule = true;
    let mut grid_next: Opts = bt_opts(grid_rule_style, false, true, 20);
    grid_next.file_index = 1;
    assert!(bt_render_str("", grid_next).is_empty());
}

#[test]
fn colored_size_header_resets_label_attributes_and_sets_bold_explicitly() {
    let mut o: Opts = bt_opts(StyleFlags::FULL, true, true, 40);
    o.file_size = Some(12);
    let def_out = bt_render_str("hi\n", o);
    assert!(def_out.contains("Size: \x1b[0;1;38;5;255m12 B\x1b[0m\n"));
    assert!(bt_sgr_lines_reset(def_out));

    let mut italic_label: Opts = bt_opts(StyleFlags::FULL, true, true, 40);
    italic_label.file_size = Some(12);
    italic_label.palette.header_label = Some(ThemeColor {
        flags: ITALIC,
        ..italic_label.palette.gutter
    });
    let iso_out = bt_render_str("hi\n", italic_label);
    assert!(iso_out.contains("Size: \x1b[0;1;38;5;255m12 B\x1b[0m\n"));
    assert!(bt_sgr_lines_reset(iso_out));
}

#[test]
fn color_always_plain_colors_rust_but_strips_back_to_the_same_bytes() {
    let src_text: &str = "fn main() {\n    let x = 1;\n}\n";
    let src: Vec<u8> = of_str(src_text);
    let mut o: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    o.lang = Lang::Rust;
    o.strip_ansi = When::Auto;
    let text = bt_render_data(&src, "x.rs", o);
    assert!(text.contains("\x1b["));
    let text_bytes: Vec<u8> = of_str(text.clone());
    assert!(!bytes_eq(&text_bytes, &src));
    let mut clean: Vec<u8> = vec![];
    strip_ansi_into(&text_bytes, &mut clean);
    assert!(bytes_eq(&clean, &src));
    assert!(String::from_utf8(clean).unwrap() == src_text);
}

#[test]
fn automatic_color_honors_terminal_and_environment_defaults_explicit_flags_win() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let path = path_in(&td, "sample.rs");
        let plain = "let x = 1;\n";
        write_file(&path, plain);
        env.set("TERM", "xterm-256color");
        let colored = bt_run_file(&env, true, &["-pp"], path_of(&path));
        assert!(colored.contains("\x1b["));
        env.set("TERM", "dumb");
        assert!(bt_run_file(&env, true, &["-pp"], path_of(&path)) == plain);
        env.set("TERM", "xterm-256color");
        env.set("CLICOLOR", "0");
        assert!(bt_run_file(&env, true, &["-pp"], path_of(&path)) == plain);
        env.set("FORCE_COLOR", "1");
        assert!(bt_run_file(&env, false, &["-pp"], path_of(&path)) == colored);
        assert!(bt_run_file(&env, false, &["-pp", "--color=never"], path_of(&path)) == plain);
        env.set("FORCE_COLOR", "0");
        assert!(bt_run_file(&env, false, &["-pp"], path_of(&path)) == plain);
        env.set("CLICOLOR_FORCE", "1");
        assert!(bt_run_file(&env, false, &["-pp"], path_of(&path)) == colored);
        env.set("NO_COLOR", "1");
        assert!(bt_run_file(&env, false, &["-pp"], path_of(&path)) == plain);
        assert!(bt_run_file(&env, false, &["-pp", "--color=always"], path_of(&path)) == colored);
    }
}

#[test]
fn auto_stripping_keeps_an_otherwise_raw_pipe_byte_for_byte_before_detection() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let path = path_in(&td, "sample.rs");
        let escaped = "\x1b[31mfn\x1b[0m\n";
        write_file(&path, escaped);
        assert!(
            bt_run_file(
                &env,
                false,
                &["--color=never", "--strip-ansi=auto"],
                path_of(&path)
            ) == escaped
        );
        assert!(
            bt_run_file(
                &env,
                false,
                &["--color=never", "--strip-ansi=always"],
                path_of(&path)
            ) == "fn\n"
        );
    }
}

#[test]
fn bat_language_overrides_file_detection_and_a_flag_overrides_even_an_invalid_default() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let path = path_in(&td, "sample.rs");
        write_file(&path, "let x = 1;\n");
        let detected = bt_run_file(&env, false, &["--color=always", "-pp"], path_of(&path));
        env.set("BAT_LANGUAGE", "txt");
        let plain = bt_run_file(&env, false, &["--color=always", "-pp"], path_of(&path));
        assert!(plain != detected);
        assert!(
            plain
                == bt_run_file(
                    &env,
                    false,
                    &["--color=always", "-pp", "-ltxt"],
                    path_of(&path)
                )
        );
        env.set("BAT_LANGUAGE", "not-a-language");
        assert!(
            detected
                == bt_run_file(
                    &env,
                    false,
                    &["--color=always", "-pp", "--language=rust"],
                    path_of(&path)
                )
        );
    }
}

#[test]
fn piped_stdout_matches_bat_bare_style_and_p_stay_raw_n_and_number_number() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let p = path_in(&td, "sample.txt");
        let content: &str = "alpha\nbeta\n";
        write_file(&p, content);
        let numbered: &str = "   1 alpha\n   2 beta\n";
        // `bat file | cat` prints raw bytes; so does every explicit --style, because only the
        // `-n`/`--number` alias forces bat's printer on when stdout is a pipe.
        let bare: &[&str] = &[];
        assert!(bt_run_file(&env, false, bare, path_of(&p)) == content);
        let style_numbers: &[&str] = &["--style=numbers"];
        let style_full: &[&str] = &["--style=full"];
        let style_default: &[&str] = &["--style=default"];
        let style_auto: &[&str] = &["--style=auto"];
        let style_plain: &[&str] = &["--style=plain"];
        let style_grid: &[&str] = &["--style=grid"];
        assert!(bt_run_file(&env, false, style_numbers, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, style_full, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, style_default, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, style_auto, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, style_plain, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, style_grid, path_of(&p)) == content);
        let plain: &[&str] = &["-p"];
        let plain_twice: &[&str] = &["-pp"];
        let long_plain: &[&str] = &["--plain"];
        assert!(bt_run_file(&env, false, plain, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, plain_twice, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, long_plain, path_of(&p)) == content);
        // `-p` after `-n` clears the number flag; `-n` after `-p` wins, exactly as in bat.
        let numbers_then_plain: &[&str] = &["-n", "-p"];
        assert!(bt_run_file(&env, false, numbers_then_plain, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, &["-n"], path_of(&p)) == numbered);
        assert!(bt_run_file(&env, false, &["--number"], path_of(&p)) == numbered);
        let plain_then_numbers: &[&str] = &["-p", "-n"];
        assert!(bt_run_file(&env, false, plain_then_numbers, path_of(&p)) == numbered);
        // `-n` also beats a later --style, so the pipe keeps its numbers.
        let numbers_then_style: &[&str] = &["-n", "--style=full"];
        assert!(bt_run_file(&env, false, numbers_then_style, path_of(&p)) == numbered);
    }
}

#[test]
fn piped_decorations_overrides_the_style_never_wins_over_n_always_decorates() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let p = path_in(&td, "sample.txt");
        let content: &str = "alpha\nbeta\n";
        write_file(&p, content);
        let never_bare: &[&str] = &["--decorations=never"];
        let never_numbers: &[&str] = &["-n", "--decorations=never"];
        let never_style: &[&str] = &["--style=numbers", "--decorations=never"];
        assert!(bt_run_file(&env, false, never_bare, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, never_numbers, path_of(&p)) == content);
        assert!(bt_run_file(&env, false, never_style, path_of(&p)) == content);
        let always_numbers: &[&str] = &["-n", "--decorations=always"];
        assert!(bt_run_file(&env, false, always_numbers, path_of(&p)) == "   1 alpha\n   2 beta\n");
        // The default style's grid, header and change column still appear when forced on a pipe.
        let always: &[&str] = &["--decorations=always"];
        let text = bt_run_file(&env, false, always, path_of(&p));
        assert!(text.contains("File: "));
        assert!(text.contains("│ alpha\n"));
        assert!(text.contains("│ beta\n"));
    }
}

#[test]
fn a_terminal_still_decorates_by_default_and_keeps_style_and_p_unchanged() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let p = path_in(&td, "sample.txt");
        let content: &str = "alpha\nbeta\n";
        write_file(&p, content);
        let numbered: &str = "   1 alpha\n   2 beta\n";
        let bare: &[&str] = &["--color=never", "--paging=never"];
        let decorated = bt_run_file(&env, true, bare, path_of(&p));
        assert!(decorated.contains("File: "));
        assert!(decorated.contains("│ alpha\n"));
        let plain: &[&str] = &["--color=never", "--paging=never", "-p"];
        assert!(bt_run_file(&env, true, plain, path_of(&p)) == content);
        let numbers: &[&str] = &["--color=never", "--paging=never", "-n"];
        assert!(bt_run_file(&env, true, numbers, path_of(&p)) == numbered);
        let style_numbers: &[&str] = &["--color=never", "--paging=never", "--style=numbers"];
        assert!(bt_run_file(&env, true, style_numbers, path_of(&p)) == numbered);
    }
}

#[test]
fn tty_p_and_pp_copy_a_long_line_without_auto_wrapping() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let p = path_in(&td, "long.txt");
        let mut raw: Vec<u8> = vec![];
        let mut i: usize = 0;
        while i < 300 {
            raw.push(b'x');
            i += 1;
        }
        raw.push(b'\n');
        let content = text(&raw);
        write_file(&p, &content);
        // Plain styles keep the input's own line endings on a terminal: no hard wrap at the width.
        let plain: &[&str] = &["--color=never", "--paging=never", "-p"];
        assert!(bt_run_file(&env, true, plain, path_of(&p)) == content);
        let plain_twice: &[&str] = &["--color=never", "--paging=never", "-pp"];
        assert!(bt_run_file(&env, true, plain_twice, path_of(&p)) == content);
        let long_plain: &[&str] = &["--color=never", "--paging=never", "--plain"];
        assert!(bt_run_file(&env, true, long_plain, path_of(&p)) == content);
        // The same line with numbers does wrap at the forced width, so the checks above really
        // prove plain decoration is off rather than a width that never overflows.
        let decorated: &[&str] = &[
            "--color=never",
            "--paging=never",
            "--terminal-width=80",
            "--style=numbers",
        ];
        let wrapped = bt_run_file(&env, true, decorated, path_of(&p));
        let rows: Vec<&str> = wrapped.split('\n').collect();
        assert!(rows.len() > 2);
    }
}

#[test]
fn a_piped_p_wrap_character_passes_through_and_color_always_wraps_it() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let p = path_in(&td, "sample.txt");
        write_file(&p, "0123456789abc\n");
        // `bat 0.27.0`: -p with --color=never leaves no row of the renderer's own, so the pipe gets
        // its bytes back untouched even under an explicit character wrap.
        let chars: &[&str] = &[
            "--color=never",
            "-p",
            "--wrap=character",
            "--terminal-width=10",
        ];
        assert!(bt_run_file(&env, false, chars, path_of(&p)) == "0123456789abc\n");
        // Color gives the row its own escapes, so the same wrap does break it at the width.
        let styled: &[&str] = &[
            "--color=always",
            "--style=plain",
            "--wrap=character",
            "--terminal-width=10",
        ];
        assert!(bt_run_file(&env, false, styled, path_of(&p)) == "0123456789\nabc\n");
        let plain: &[&str] = &["--color=never", "-p"];
        assert!(bt_run_file(&env, false, plain, path_of(&p)) == "0123456789abc\n");
    }
}

#[test]
fn bat_style_numbers_stays_raw_on_a_pipe_while_n_still_numbers_it() {
    {
        let env = TestEnv::default();
        let td = tempdir();
        let p = path_in(&td, "sample.txt");
        let content: &str = "alpha\nbeta\n";
        write_file(&p, content);
        let numbered: &str = "   1 alpha\n   2 beta\n";
        env.set("BAT_STYLE", "numbers");
        let bare: &[&str] = &[];
        assert!(bt_run_file(&env, false, bare, path_of(&p)) == content);
        env.set("BAT_STYLE", "full");
        let numbers: &[&str] = &["-n"];
        assert!(bt_run_file(&env, false, numbers, path_of(&p)) == numbered);
        let bare_full: &[&str] = &[];
        assert!(bt_run_file(&env, false, bare_full, path_of(&p)) == content);
    }
}

#[test]
fn terminal_width_rejects_i64_min_overflow_zero_and_oversized_values_cleanly() {
    {
        let env = TestEnv::default();
        assert!(bt_rejects(&env, &["--terminal-width=-9223372036854775808"]));
        assert!(bt_rejects(&env, &["--terminal-width=+9223372036854775808"]));
        assert!(bt_rejects(
            &env,
            &["--terminal-width=+99999999999999999999"]
        ));
        assert!(bt_rejects(&env, &["--terminal-width=99999999999999999999"]));
        assert!(bt_rejects(&env, &["--terminal-width=18446744073709551615"]));
        assert!(bt_rejects(&env, &["--terminal-width=0"]));
        assert!(bt_rejects(&env, &["--terminal-width=65536"]));
        assert!(bt_rejects(&env, &["--terminal-width=+65536"]));
        assert!(bt_rejects(&env, &["--terminal-width=-65536"]));
        let max_w: Config = bt_parse_cfg(&env, &["--terminal-width=65535"]);
        assert!(bt_opt_u64_eq(max_w.terminal_width, 65535) && max_w.terminal_width_delta == 0);
        let rel_zero: Config = bt_parse_cfg(&env, &["--terminal-width=-0"]);
        assert!(rel_zero.terminal_width_delta == 0);
        assert!(adjust_width(80, isize::MIN) == 0);
        assert!(adjust_width(80, isize::MAX) == MAX_TERMINAL_WIDTH);
        assert!(clamp_width(999_999) == MAX_TERMINAL_WIDTH);
    }
}

#[test]
fn tabs_and_bat_tabs_reject_huge_or_invalid_values_without_oom() {
    {
        let env = TestEnv::default();
        assert!(bt_rejects(&env, &["--tabs=999999999"]));
        assert!(bt_rejects(&env, &["--tabs=999999999999999"]));
        assert!(bt_rejects(&env, &["--tabs=1025"]));
        assert!(bt_parse_cfg(&env, &["--tabs=1024"]).tabs == 1024);
        assert!(bt_parse_cfg(&env, &["--tabs=0"]).tabs == 0);
    }
    {
        let env = TestEnv::default();
        env.set("BAT_TABS", "999999999");
        assert!(bt_rejects(&env, &["-"]));
        env.set("BAT_TABS", "999999999999999");
        assert!(bt_rejects(&env, &["-"]));
        env.set("BAT_TABS", "not-a-number");
        assert!(bt_rejects(&env, &["-"]));
        env.set("BAT_TABS", "16");
        assert!(bt_parse_cfg(&env, &["-"]).tabs == 16);
    }
}

#[test]
fn display_cell_wrap_width_matches_bat_on_cjk_emoji_and_combining_marks() {
    let mut o4: Opts = bt_opts(StyleFlags::default(), false, true, 4);
    o4.wrap = WrapMode::Character;
    assert!(bt_render_str("日本語テスト\n", o4) == "日本\n語テ\nスト\n");
    assert!(bt_render_str("a日本語\n", o4) == "a日\n本語\n");
    assert!(bt_render_str("ab日本cd\n", o4) == "ab日\n本cd\n");
    assert!(bt_render_str("🚀🎉🔥✨💡\n", o4) == "🚀🎉\n🔥✨\n💡\n");
    assert!(
        bt_render_str("e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}\n", o4)
            == "e\u{301}e\u{301}e\u{301}e\u{301}\ne\u{301}e\u{301}\n"
    );

    let mut o5: Opts = bt_opts(StyleFlags::default(), false, true, 5);
    o5.wrap = WrapMode::Character;
    assert!(bt_render_str("日本語テスト\n", o5) == "日本\n語テ\nスト\n");
    assert!(bt_render_str("a日本語\n", o5) == "a日本\n語\n");
    assert!(bt_render_str("ab日本cd\n", o5) == "ab日\n本cd\n");
    assert!(bt_render_str("🚀🎉🔥✨💡\n", o5) == "🚀🎉\n🔥✨\n💡\n");

    let mut o6: Opts = bt_opts(StyleFlags::default(), false, true, 6);
    o6.wrap = WrapMode::Character;
    assert!(bt_render_str("日本語テスト\n", o6) == "日本語\nテスト\n");
    assert!(bt_render_str("🚀🎉🔥✨💡\n", o6) == "🚀🎉🔥\n✨💡\n");
}

#[test]
fn a_with_wrapping_preserves_valid_utf_8_on_multi_byte_scalars() {
    let mut o: Opts = bt_opts(StyleFlags::default(), false, true, 10);
    o.show_all = true;
    o.wrap = WrapMode::Character;
    let out = bt_render_str("éééééé日本語🚀🎉\n", o);
    assert!(out == "éééééé日本\n語🚀🎉␊\n");
    let mut o5: Opts = bt_opts(StyleFlags::default(), false, true, 5);
    o5.show_all = true;
    o5.wrap = WrapMode::Character;
    assert!(bt_render_str("日本語🚀\n", o5) == "日本\n語🚀␊\n");
    let mut caret: Opts = bt_opts(StyleFlags::default(), false, true, 6);
    caret.show_all = true;
    caret.show_all_notation = ShowAllNotation::Caret;
    caret.wrap = WrapMode::Character;
    assert!(bt_render_str("a\x01é日\n", caret) == "a^Aé日^J\n");
}

#[test]
fn wrapped_colored_minified_json_line_preserves_all_spans_in_linear_time() {
    let mut src: Vec<u8> = vec![];
    src.push(b'[');
    let mut k: usize = 0;
    while k < 1_000 {
        if k > 0 {
            src.push(b',')
        }
        src.extend_from_slice(b"{\"id\":");
        src.extend_from_slice(k.to_string().as_bytes());
        src.extend_from_slice(b",\"name\":\"item\",\"ok\":true}");
        k += 1;
    }
    src.extend_from_slice(b"]\n");
    let mut o: Opts = bt_opts(StyleFlags::default(), true, true, 80);
    o.lang = Lang::Json;
    o.wrap = WrapMode::Character;
    let rendered = bt_render_data(&src, "big.json", o);
    assert!(bt_sgr_lines_reset(rendered.clone()));
    assert!(rendered.contains("\x1b[0m\n"));
    let raw: Vec<u8> = of_str(rendered);
    let mut clean: Vec<u8> = vec![];
    strip_ansi_into(&raw, &mut clean);
    let mut joined: Vec<u8> = vec![];
    let cv: &[u8] = &clean;
    let mut i: usize = 0;
    while i < cv.len() {
        if cv[i] != b'\n' {
            joined.push(cv[i])
        }
        i += 1;
    }
    joined.push(b'\n');
    assert!(bytes_eq(&joined, &src));
}

#[test]
fn scratch_spill_boundaries_preserve_exact_bytes_in_fast_plain_and_decorated_modes() {
    // 1. Multi-spill colored line (> SCRATCH_CAP) covering count <= dst.len() spill,
    //    plus a single plain token > SCRATCH_CAP covering the direct-to-out bypass.
    let mut src: Vec<u8> = vec![];
    let mut k: usize = 0;
    while k < 2_000 {
        src.extend_from_slice(b"let x = 1; ");
        k += 1;
    }
    src.push(b'\n');
    let mut p: usize = 0;
    while p < 70_000 {
        src.push(b'a');
        p += 1;
    }
    src.push(b'\n');
    let mut fp: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    fp.tabs = 0;
    fp.lang = Lang::Blood;
    let empty_hl: Vec<LineRange> = vec![];
    assert!(render_can_fast_plain(fp, &empty_hl));
    let out_fp = bt_render_data(&src, "spill.blood", fp);
    assert!(bt_sgr_lines_reset(out_fp.clone()));
    let raw: Vec<u8> = of_str(out_fp);
    let mut clean: Vec<u8> = vec![];
    strip_ansi_into(&raw, &mut clean);
    assert!(bytes_eq(&clean, &src));

    // 2. Exact SCRATCH_CAP (65_536) bytes before newline (sat == cap newline spill).
    let mut exact: Vec<u8> = vec![];
    let mut e: usize = 0;
    while e < 65_536 {
        exact.push(b'z');
        e += 1;
    }
    exact.push(b'\n');
    exact.push(b'!');
    let mut fp_txt: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    fp_txt.tabs = 0;
    fp_txt.lang = Lang::Plaintext;
    assert!(render_can_fast_plain(fp_txt, &empty_hl));
    let out_exact = bt_render_data(&exact, "exact.txt", fp_txt);
    let exact_bytes: Vec<u8> = of_str(out_exact);
    assert!(bytes_eq(&exact_bytes, &exact));

    // 3. Plaintext with embedded ESC in fast_plain stays exact without altering bytes.
    let esc_src: &str = "head\n\x1b[31mred\x1b[0m\ntail\n";
    let out_esc = bt_render_str(esc_src, fp_txt);
    assert!(out_esc == esc_src);

    // 3b. Syntax-highlighted fast_plain with When::Never and embedded ESC (batched `out` path).
    let mut fp_rs: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    fp_rs.tabs = 0;
    fp_rs.lang = Lang::Rust;
    fp_rs.strip_ansi = When::Never;
    assert!(render_can_fast_plain(fp_rs, &empty_hl));
    let rs_esc: &str = "let a = 1;\n// \x1b[32mok\x1b[0m\nlet b = 2;\n";
    let out_rs = bt_render_str(rs_esc, fp_rs);
    assert!(out_rs.contains("\x1b[32mok\x1b[0m"));
    assert!(bt_sgr_lines_reset(out_rs));

    // 4. Decorated full-line fast-emit path crossing SCRATCH_CAP.
    let mut deco: Opts = bt_opts(StyleFlags::default(), true, true, 80);
    deco.lang = Lang::Blood;
    let out_deco = bt_render_data(&src, "spill.blood", deco);
    assert!(bt_sgr_lines_reset(out_deco.clone()));
    let raw_d: Vec<u8> = of_str(out_deco);
    let mut clean_d: Vec<u8> = vec![];
    strip_ansi_into(&raw_d, &mut clean_d);
    assert!(bytes_eq(&clean_d, &src));
}

#[test]
fn range_r_2_2_matches_full_render_when_is_inside_include_or_escaped_char_literal() {
    let cases = [
        (
            Lang::C,
            "t.c",
            &b"#include <dir//hdr.h> /*\nint x = 1;\n"[..],
        ),
        (
            Lang::Cpp,
            "t.cpp",
            &b"#include <dir//hdr.h> /*\nint x = 1;\n"[..],
        ),
        (
            Lang::C,
            "t.c",
            &b"#include <dir//hdr.h> \"a\\\nint x = 1;\n"[..],
        ),
        (
            Lang::Cpp,
            "t.cpp",
            &b"#include <dir//hdr.h> \"a\\\nint x = 1;\n"[..],
        ),
        (Lang::C, "t.c", &b"'\\//' /*\nlet x = 1;\n"[..]),
        (Lang::Cpp, "t.cpp", &b"'\\//' /*\nlet x = 1;\n"[..]),
        (Lang::Rust, "t.rs", &b"'\\//' /*\nlet x = 1;\n"[..]),
        (Lang::Go, "t.go", &b"'\\//' /*\nlet x = 1;\n"[..]),
        (Lang::Java, "t.java", &b"'\\//' /*\nlet x = 1;\n"[..]),
        (Lang::Rust, "t.rs", &b"'\\//' r#\"\nlet x = 1;\n"[..]),
        (Lang::Go, "t.go", &b"'\\//' `\nlet x = 1;\n"[..]),
        (Lang::Java, "t.java", &b"'\\//' \"\"\"\nint x = 1;\n"[..]),
    ];
    let r2 = [LineRange { start: 2, end: 2 }];
    for (lang, name, src) in cases {
        let mut opts: Opts = bt_opts(StyleFlags::default(), true, false, 80);
        opts.lang = lang;
        opts.color_depth = ColorDepth::TrueColor;
        opts.tabs = 0;
        let sgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);
        let full = bt_render_raw(src, name, opts, &sgr, SCRATCH_CAP, &[], &[]);
        let want: Vec<u8> = bt_slice_lines(&full, 2, 2);
        let got = bt_render_raw(src, name, opts, &sgr, SCRATCH_CAP, &r2, &[]);
        assert!(bytes_eq(&got, &want));
    }
}

#[test]
fn yaml_vertical_whitespace_trailing_plain_span_and_markdown_yaml_fence_sgr_parity() {
    let mut opts: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.lang = Lang::Yaml;
    opts.palette = theme_palette(THEME_MONOKAI_EXTENDED);
    opts.color_depth = ColorDepth::TrueColor;
    opts.tabs = 0;
    let sgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);

    // Exact expected SGR on short input (reset precedes space because trailing Plain coalesces).
    let got_short = bt_render_raw(b"&a |\x0b\n", "t.yaml", opts, &sgr, SCRATCH_CAP, &[], &[]);
    assert!(bytes_eq(
        &got_short,
        b"\x1b[0;3;38;2;253;151;31m&a\x1b[0m |\x0b\n"
    ));

    let samples = [
        &b"&a |\x0b\n"[..],
        &b"--- |\x0b\n"[..],
        &b"!t |\x0b\n"[..],
        &b"&a >\x0c\n"[..],
    ];
    let mut md_opts: Opts = opts;
    md_opts.lang = Lang::Markdown;
    for sample in samples {
        // Short (hits render_emit_spans_fast because n + 32 > win_rem) and padded (hits render_emit_line_fast).
        bt_assert_fast_matches_slow(sample, "t.yaml", opts);
        let mut padded: Vec<u8> = vec![];
        bt_push_bytes(&mut padded, sample);
        bt_push_bytes(
            &mut padded,
            b"k: 1234567890123456789012345678901234567890\n",
        );
        bt_assert_fast_matches_slow(&padded, "t.yaml", opts);

        // Inside a ```yaml Markdown fence (short and padded).
        let mut md: Vec<u8> = vec![];
        bt_push_bytes(&mut md, b"```yaml\n");
        bt_push_bytes(&mut md, sample);
        bt_push_bytes(&mut md, b"```\n");
        bt_assert_fast_matches_slow(&md, "t.md", md_opts);
        bt_push_bytes(
            &mut md,
            b"trailing plain padding bytes 0123456789abcdef0123456789\n",
        );
        bt_assert_fast_matches_slow(&md, "t.md", md_opts)
    }
}

#[test]
fn bulk_32_byte_range_skip_past_line_33_and_fused_mid_line_bailout_parity() {
    let r60 = [LineRange { start: 60, end: 65 }];
    let sgr: ThemeSgr =
        bake_theme_sgr(theme_palette(THEME_MONOKAI_EXTENDED), ColorDepth::TrueColor);

    // 1. 80-line bulk range skip parity (JSON, TOML, Plaintext, Blood quote-free w/ 32B-aligned NL,
    //    Blood with raw string across line 60, Blood with /*, C with #include <dir//hdr.h> /*, no-color).
    let mut b_json: Vec<u8> = vec![];
    let mut b_toml: Vec<u8> = vec![];
    let mut b_pt: Vec<u8> = vec![];
    let mut b_qf: Vec<u8> = vec![];
    let mut b_raw: Vec<u8> = vec![];
    let mut b_bblk: Vec<u8> = vec![];
    let mut b_cinc: Vec<u8> = vec![];
    let mut ln: usize = 1;
    while ln <= 80 {
        if ln == 1 {
            bt_push_bytes(&mut b_json, b"{\n")
        } else if ln == 80 {
            bt_push_bytes(&mut b_json, b"}\n")
        } else {
            bt_push_bytes(&mut b_json, b"  \"k\": 123,\n")
        }
        bt_push_bytes(&mut b_toml, b"key = 42 # comment\n");
        bt_push_bytes(&mut b_pt, b"plain line text here\n");
        // Exactly 31 bytes + '\n' = 32 bytes so every 32-byte SIMD chunk ends right on '\n'.
        bt_push_bytes(&mut b_qf, b"let val_ident_01234567890 = 42;\n");
        if ln == 15 {
            bt_push_bytes(&mut b_raw, b"let s = \"inline quote\"\n")
        } else if ln == 40 {
            bt_push_bytes(&mut b_raw, b"let r = r#\"open raw\n")
        } else if ln == 70 {
            bt_push_bytes(&mut b_raw, b"close\"#\n")
        } else {
            bt_push_bytes(&mut b_raw, b"let x = 1\n")
        }
        if ln == 20 {
            bt_push_bytes(&mut b_bblk, b"let x = 1 /* not block\n")
        } else {
            bt_push_bytes(&mut b_bblk, b"let x = 1\n")
        }
        if ln == 20 {
            bt_push_bytes(&mut b_cinc, b"#include <dir//hdr.h> /*\n")
        } else {
            bt_push_bytes(&mut b_cinc, b"int x = 1;\n")
        }
        ln += 1;
    }
    let skip_cases = [
        (Lang::Json, true, &b_json),
        (Lang::Toml, true, &b_toml),
        (Lang::Plaintext, true, &b_pt),
        (Lang::Blood, true, &b_qf),
        (Lang::Blood, true, &b_raw),
        (Lang::Blood, true, &b_bblk),
        (Lang::C, true, &b_cinc),
        (Lang::Blood, false, &b_qf),
    ];
    for (lang, colored, data) in skip_cases {
        let mut o: Opts = bt_opts(StyleFlags::default(), colored, false, 80);
        o.lang = lang;
        o.color_depth = ColorDepth::TrueColor;
        o.tabs = 0;
        let none = ThemeSgr::none();
        let ts = if colored { &sgr } else { &none };
        let full = bt_render_raw(data, "s", o, ts, SCRATCH_CAP, &[], &[]);
        let got = bt_render_raw(data, "s", o, ts, SCRATCH_CAP, &r60, &[]);
        assert!(bytes_eq(&got, bt_slice_lines(&full, 60, 65)));
    }

    // 2. End-to-end render_bytes fallback after mid-line fused emitter bailout (no duplicated prefix).
    let mut js_tpl: Vec<u8> = vec![];
    bt_push_bytes(&mut js_tpl, b"const a = 1; const t = `a");
    js_tpl.push(b'$');
    bt_push_bytes(&mut js_tpl, b"{b}`;\n");
    let pad_tail: &[u8] = b"\n// trailing pad to keep n + 32 <= win_rem 0123456789abcdef\n";
    let bail_cases = [
        (Lang::C, &b"int a = 1; /* blk */\n"[..]),
        (Lang::C, &b"int a = 1; char c = 'x';\n"[..]),
        (Lang::C, &b"int a = 1;\tint b = 2;\n"[..]),
        (Lang::C, &b"int a = 1; // \xc3\xa9\n"[..]),
        (Lang::Blood, &b"let a = 1; let c = 'x'\n"[..]),
        (Lang::Blood, &b"let a = 1; let r = r#\"hi\"#\n"[..]),
        (Lang::JavaScript, &b"const a = 1; const el = <Tag />;\n"[..]),
        (Lang::JavaScript, &js_tpl),
        (
            Lang::JavaScript,
            &b"const a = 1; const u = \"\xc3\xa9\";\n"[..],
        ),
        (Lang::Python, &b"x = 1; s = \"\"\"hi\"\"\"\n"[..]),
        (Lang::Python, &b"x = 1; y = f\"hi\"\n"[..]),
        (Lang::Python, &b"x = 1;\ty = 2\n"[..]),
        (Lang::Css, &b"a { color: red; background: url(x); }\n"[..]),
        (Lang::Css, &b"a { color: red; } /* c */\n"[..]),
        (Lang::Css, &b"a:hover { color: red; }\n"[..]),
        (Lang::Css, &b"a { content: \"\xc3\xa9\"; }\n"[..]),
        (Lang::Json, &b"{\"a\": 1, \"b\": \"hi\\\"there\"}\n"[..]),
        (Lang::Json, &b"{\"a\": 1,\t\"b\": 2}\n"[..]),
    ];
    for (lang, line) in bail_cases {
        let mut buf: Vec<u8> = vec![];
        bt_push_bytes(&mut buf, line);
        bt_push_bytes(&mut buf, pad_tail);
        let mut o: Opts = bt_opts(StyleFlags::default(), true, false, 80);
        o.lang = lang;
        o.color_depth = ColorDepth::TrueColor;
        o.tabs = 0;
        bt_assert_fast_matches_slow(&buf, "f", o)
    }

    // Wrapped C-family mid-line bailout.
    let mut wo: Opts = bt_opts(StyleFlags::FULL, true, true, 20);
    wo.lang = Lang::C;
    wo.color_depth = ColorDepth::TrueColor;
    wo.tabs = 0;
    wo.wrap = WrapMode::Character;
    let mut wbuf: Vec<u8> = vec![];
    bt_push_bytes(&mut wbuf, b"int a = 1; /* blk */\n");
    bt_push_bytes(&mut wbuf, pad_tail);
    bt_assert_fast_matches_slow(&wbuf, "w.c", wo);

    // 3. CR, CRLF, empty lines (normal + inside block comment), long lines (>512, >4KiB, >16KiB/>512 spans),
    //    and wild_copy long-copy tokens (32, 64, 128 bytes).
    let mut edge: Vec<u8> = vec![];
    bt_push_bytes(
        &mut edge,
        b"\nint a = 1;\r\n/* open\n\nclose */\r\nint b = 2;\r",
    );
    bt_push_bytes(&mut edge, b"let ");
    for tlen in [32, 64, 128] {
        let mut k: usize = 0;
        while k < tlen {
            edge.push(b'v');
            k += 1
        }
        edge.push(b' ');
    }
    edge.push(b'\n');
    let mut k512: usize = 0;
    while k512 < 600 {
        edge.push(b'x');
        k512 += 1
    }
    edge.push(b'\n');
    let mut k4k: usize = 0;
    while k4k < 4200 {
        edge.push(b'y');
        k4k += 1
    }
    edge.push(b'\n');
    let mut k16k: usize = 0;
    while k16k < 600 {
        bt_push_bytes(&mut edge, b"a+b+");
        k16k += 1
    }
    while k16k < 17000 {
        edge.push(b'z');
        k16k += 1
    }
    edge.push(b'\n');
    let mut eo_p: Opts = bt_opts(StyleFlags::default(), true, false, 80);
    eo_p.lang = Lang::C;
    eo_p.tabs = 0;
    bt_assert_fast_matches_slow(&edge, "e.c", eo_p);
    let mut eo_d: Opts = bt_opts(StyleFlags::FULL, true, true, 80);
    eo_d.lang = Lang::C;
    eo_d.tabs = 0;
    bt_assert_fast_matches_slow(&edge, "e.c", eo_d);
    let mut eo_nc: Opts = bt_opts(StyleFlags::FULL, false, true, 80);
    eo_nc.lang = Lang::C;
    eo_nc.tabs = 0;
    let e_nc_fast = bt_render_raw(
        &edge,
        "e.c",
        eo_nc,
        &ThemeSgr::none(),
        SCRATCH_CAP,
        &[],
        &[],
    );
    let e_nc_slow = bt_render_raw(&edge, "e.c", eo_nc, &ThemeSgr::none(), 0, &[], &[]);
    assert!(bytes_eq(&e_nc_fast, &e_nc_slow));
}

#[test]
fn pager_command_splits_on_ascii_whitespace_including_tabs() {
    assert!(pager_is_blank(Some("\t\r\n")));
    let path = "/bin:/usr/bin";
    assert!(pager_command(Some("\t \r\n"), path).is_none());
    let cmd = pager_command(Some(" \tsh\t-c\n echo \r"), path).unwrap();
    assert!(
        ["/bin/sh", "/usr/bin/sh"]
            .map(Some)
            .contains(&cmd.get_program().to_str())
    );
    assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-c", "echo"]);
}

#[test]
fn parse_lang_name_takes_canonical_names_and_aliases_rejecting_unknowns() {
    assert_eq!(parse_lang_name("rs"), Some(Lang::Rust));
    assert_eq!(parse_lang_name(" Rust "), Some(Lang::Rust));
    assert_eq!(parse_lang_name("python3"), Some(Lang::Python));
    assert_eq!(parse_lang_name("c++"), Some(Lang::Cpp));
    assert_eq!(parse_lang_name("shell script"), Some(Lang::Shell));
    assert_eq!(parse_lang_name("gnumakefile"), Some(Lang::Makefile));
    assert_eq!(parse_lang_name("dotenv"), Some(Lang::Ini));
    assert_eq!(parse_lang_name("txt"), Some(Lang::Plaintext));
    assert_eq!(parse_lang_name("klingon"), None);
}

#[test]
fn all_twelve_built_in_themes_resolve_list_one_per_line() {
    assert_eq!(THEMES.len(), 12);
    for (i, spec) in THEMES.iter().enumerate() {
        assert!(bt_theme_is(spec.name, i));
        let p = resolve_theme(Some(spec.name));
        assert_ne!(p.tokens[2].ansi256, 0);
        assert_ne!(p.tokens[20].ansi256, 0);
        assert_eq!(p.ansi_only, i == THEME_ANSI);
    }
    let list = format_theme_list();
    for spec in &THEMES {
        assert!(list.contains(spec.name));
    }
    assert!(list.starts_with("Monokai Extended\n"));
    assert!(list.ends_with("1337"));
    assert!(!list.contains("\n\n"));
}

#[test]
fn an_unknown_theme_fails_fault_unknown_theme() {
    assert!(theme::resolve_theme(Some("solarized-midnight")).is_none());
    let env = TestEnv::default();
    let (code, _, err) = exec_words(&env, false, &["--theme=solarized-midnight", "x"]);
    assert_eq!(code, 1);
    assert_eq!(err, "[hbat error]: unknown theme 'solarized-midnight'\n");
}

/// Check the entire baked sequence: reset, optional highlight, attributes, then foreground.
fn bt_valid_ansi16(run: &[u8], highlight: bool) -> bool {
    let run = std::str::from_utf8(run).unwrap();
    let Some(body) = run
        .strip_prefix("\x1b[0;")
        .and_then(|r| r.strip_suffix('m'))
    else {
        return false;
    };
    let codes: Option<Vec<u32>> = body.split(';').map(|c| c.parse().ok()).collect();
    let Some(codes) = codes else { return false };
    let Some((last, rest)) = codes.split_last() else {
        return false;
    };
    let rest = if highlight {
        let Some((first, rest)) = rest.split_first() else {
            return false;
        };
        if !matches!(first, 4 | 40..=47 | 100..=107) {
            return false;
        }
        rest
    } else {
        rest
    };
    rest.iter().all(|c| matches!(c, 1 | 3 | 4)) && matches!(last, 30..=37 | 90..=97)
}

#[test]
fn all_ansi16_foreground_and_highlight_parameters_stay_in_their_own_sgr_banks() {
    for palette in THEMES {
        let sgr = bake_theme_sgr(palette, ColorDepth::Ansi16);
        for k in 0..TOKEN_KIND_COUNT {
            let fg = k << 5;
            assert!(bt_valid_ansi16(
                &sgr.bytes[fg..fg + sgr.len[k] as usize],
                false
            ));
            assert!(bt_valid_ansi16(sgr.hl(k), true));
        }
        for c in [
            palette.gutter,
            palette.header_label(),
            palette.header_value(),
            palette.git_add(),
            palette.git_mod,
            palette.git_del(),
        ] {
            let mut buf = Vec::new();
            push_sgr_token(&mut buf, c, ColorDepth::Ansi16);
            assert!(bt_valid_ansi16(&buf, false));
        }
    }
}

#[test]
fn the_baked_pools_hold_every_fully_styled_three_digit_rgb_escape() {
    let color = |v, ansi256, flags| ThemeColor {
        r: v,
        g: v,
        b: v,
        ansi256,
        flags,
    };
    let mut palette = theme_palette(THEME_MONOKAI_EXTENDED);
    palette.tokens = [color(255, 231, BOLD | ITALIC | UNDERLINE); TOKEN_KIND_COUNT];
    palette.highlight_bg = color(100, 241, 0);
    let sgr = bake_theme_sgr(palette, ColorDepth::TrueColor);
    let link = TokenKind::Link as usize;
    let fg = &sgr.bytes[link << 5..][..sgr.len[link] as usize];
    assert_eq!(text(fg), "\x1b[0;1;3;4;38;2;255;255;255m");
    let hl = "\x1b[0;48;2;100;100;100;1;3;4;38;2;255;255;255m";
    assert_eq!(text(sgr.hl(link)), hl);
}

#[test]
fn resolve_theme_defaults_to_monokai_and_trims_its_name() {
    let default = resolve_theme(None);
    assert_eq!(default.tokens[TokenKind::Plain as usize].ansi256, 255);
    let trimmed = resolve_theme(Some("  Nord  "));
    assert_eq!(trimmed.tokens[TokenKind::Plain as usize].ansi256, 253);
    assert!(!trimmed.ansi_only);
}

#[test]
fn every_listed_extension_and_canonical_name_resolves_back_to_its_language() {
    for spec in &LANGS {
        assert_eq!(parse_lang_name(spec.name), Some(spec.lang));
        for ext in spec.extensions.split(',') {
            assert_eq!(parse_lang_name(ext), Some(spec.lang));
            let lang = bt_lang_head(format!("file.{ext}"), "#!/usr/bin/env node");
            assert_eq!(lang, spec.lang);
        }
    }
    assert_eq!(bt_lang_head("file.python3", "#!/bin/sh"), Lang::Shell);
    assert_eq!(bt_lang_head("file.plaintext", "#!/bin/sh"), Lang::Plaintext);
    assert_eq!(bt_lang("Containerfile.release.rs"), Lang::Dockerfile);
    assert_eq!(
        bt_lang_head("script", "#!/usr/bin/env python3 node"),
        Lang::Python
    );
}

#[test]
fn a_suppressed_diff_does_not_consume_a_file_separator() {
    let mut opts = bt_opts(StyleFlags::default(), false, true, 40);
    opts.diff_only = true;
    opts.style.header_filename = true;
    let changes = [ChangeKind::None, ChangeKind::Modified];
    let mut out = Capture::default();
    let mut sink = Sink::stdout(&mut out);
    for (data, name, changes) in [
        ("unchanged\n", "clean.txt", &[][..]),
        ("first\n", "dirty.txt", &changes),
        ("second\n", "next.txt", &changes),
    ] {
        let selection = Selection {
            ranges: &[],
            highlight: &[],
            changes,
        };
        let sgr = ThemeSgr::none();
        let wrote = render_to(
            &mut sink,
            data.as_bytes(),
            name,
            &opts.with(&sgr),
            &selection,
        );
        opts.file_index += usize::from(wrote.unwrap());
    }
    assert!(sink.close());
    assert_eq!(
        out.text(),
        "File: dirty.txt\nfirst\n\nFile: next.txt\nsecond\n"
    );
}

#[test]
fn exec_words_h_l_and_list_themes_write_their_full_reports() {
    let env = TestEnv::default();
    let run = |word: &str| {
        let (code, out, _) = exec_words(&env, false, &[word]);
        assert_eq!(code, 0);
        out.text()
    };
    assert_eq!(run("--version"), "hbat 0.1.0\n");
    let help = run("-h");
    assert!(help.contains("Usage: hbat [OPTIONS] [FILE]..."));
    assert!(help.contains("--show-all"));
    assert!(help.contains("-l, --language <LANG>"));
    assert!(help.contains("\n  -S, --chop-long-lines               Do not wrap long lines\n"));
    assert!(help.contains("\n\nEnvironment:\n  NO_COLOR, CLICOLOR=0, TERM=dumb"));
    assert!(help.contains("FORCE_COLOR, CLICOLOR_FORCE"));
    assert!(help.contains("BAT_LANGUAGE"));
    assert!(help.contains("Plain style; twice also disables paging"));
    assert!(run("-L").contains("Rust:rs\n"));
    assert_eq!(run("--list-themes"), format!("{}\n", format_theme_list()));
}

#[test]
fn exec_words_plain_color_never_copies_a_file_byte_for_byte() {
    let td = tempdir();
    let p = path_in(&td, "sample.txt");
    write_file(&p, "alpha\nbeta\n");
    let words = ["--plain", "--color=never", &path_of(&p)];
    let (code, out, _) = exec_words(&TestEnv::default(), false, &words);
    assert_eq!((code, out.text().as_str()), (0, "alpha\nbeta\n"));
}

#[test]
fn exec_words_color_always_plain_colors_a_rust_file_but_preserves_its_bytes() {
    let td = tempdir();
    let p = path_in(&td, "sample.rs");
    let content = "fn main() {\n    let x = 1;\n}\n";
    write_file(&p, content);
    let words = ["--color=always", "--plain", &path_of(&p)];
    let (code, out, _) = exec_words(&TestEnv::default(), false, &words);
    assert_eq!(code, 0);
    assert_ne!(out.text(), content);
    assert_eq!(bt_strip_str(out.text()), content);
}

#[test]
fn exec_words_exits_1_for_a_missing_file_and_0_when_stdout_closes_early() {
    let td = tempdir();
    let p = path_in(&td, "sample.txt");
    write_file(&p, "hello\n");
    let p = path_of(&p);
    let missing = path_of(&path_in(&td, "not-here.txt"));
    let env = TestEnv::default();
    let null = || Box::new(std::io::sink());
    assert_eq!(exec_to(&env, null(), &[&missing]), 1);
    assert_eq!(exec_to(&env, null(), &[&p]), 0);
    for word in [&p, "--version", "-h"] {
        assert_eq!(exec_to(&env, Box::new(BrokenPipe), &[word]), 0);
    }
}

#[test]
fn sink_close_reports_pager_exit_status_true_on_0_false_on_non_zero() {
    for (program, ok) in [("/usr/bin/true", true), ("/usr/bin/false", false)] {
        let mut out = Capture::default();
        let mut sink = Sink::stdout(&mut out);
        sink.pager = crate::sink::open_pager(Some(program), "");
        assert!(sink.pager_running());
        assert_eq!(sink.close(), ok);
    }
}

/// `line` with 40 NUL bytes behind it, the room the fused emitters read past a line.
fn padded(line: &str) -> Vec<u8> {
    [line.as_bytes(), &[0; 40]].concat()
}

fn scratch() -> Box<Dst> {
    Box::new([0; SCRATCH_CAP])
}

/// Reference unwrapped emission through `lex_line` and `render_emit_spans_fast`.
fn bt_ref_emit_line(
    lang: Lang,
    line: &str,
    st: &mut LexState,
    sgr: &ThemeSgr,
    force_reset: bool,
    add_nl: bool,
) -> Vec<u8> {
    let mut spans = Vec::new();
    lex_line(lang, line.as_bytes(), st, &mut spans);
    let (mut out, mut dst) = (crate::buf::Buf::new(64), scratch());
    let (mut at, mut si) = (0, 0);
    let pad = padded(line);
    let cur = render_emit_spans_fast(
        &mut out,
        &mut dst,
        &mut at,
        &pad,
        0,
        line.len(),
        sgr,
        &spans,
        &mut si,
        255,
    );
    if cur != 255 || force_reset {
        at = scratch_push_reset(&mut dst, at, &mut out);
    }
    if add_nl {
        at = scratch_push_nl(&mut dst, at, &mut out);
    }
    [out.as_slice(), &dst[..at]].concat()
}

#[test]
fn fused_unwrapped_line_emitters_and_render_emit_line_fast_match_span_emitter_exactly() {
    let opts = bt_opts(StyleFlags::default(), true, false, 80);
    let sgr = opts.sgr();
    for (lang, body) in [
        (Lang::Blood, "let a = 1    xyz  "),
        (
            Lang::Blood,
            "pub fn f(x: u64) -> u64 { x + 42 }   // comment   ",
        ),
        (Lang::Blood, "@derive(Copy)  let _ = 0x10_u64 + 3.14e-2"),
        (Lang::Blood, "   "),
        (Lang::Rust, "fn main() { let s = \"hi\"; x = y ^ z | ~w; }"),
        (Lang::Java, "@Override int x = 1; // tail"),
        (Lang::Zig, "const x = 1 / 2; /* not block */"),
    ] {
        let (pad, n) = (padded(body), body.len());
        for use_ul in [false, true] {
            // Also with underlined token kinds: comments and strings.
            let mut tsgr = opts.sgr();
            if use_ul {
                tsgr.underline_mask = 1 << 1 | 1 << 6;
            }
            for (fr, anl) in [(false, false), (false, true), (true, false), (true, true)] {
                let want = bt_ref_emit_line(lang, body, &mut lex_state_normal(), &tsgr, fr, anl);
                let mut dst = scratch();
                let end = cfam_emit_line(lang, &pad, n, &tsgr, &mut dst, 0, fr, anl);
                assert_ne!(end, EMIT_BAIL);
                assert_eq!(text(&dst[..end]), text(&want));
                let mut spans = Vec::new();
                lex_line(lang, body.as_bytes(), &mut lex_state_normal(), &mut spans);
                let mut dst = scratch();
                let end = render_emit_line_fast(&mut dst, 0, &pad, n, &tsgr, &spans, fr, anl);
                assert_eq!(text(&dst[..end]), text(&want));
            }
        }
    }

    // Escaped quote, unclosed quote, char literal, raw strings, text block, block comment.
    let mut dst = scratch();
    for (lang, body) in [
        (Lang::Blood, "let s = \"a\\\"b\""),
        (Lang::Blood, "let s = \"open"),
        (Lang::Blood, "let c = 'a'"),
        (Lang::Blood, "let r = r#\"x\"#"),
        (Lang::Cpp, "auto s = R\"(x)\";"),
        (Lang::Java, "String s = \"\"\"hi"),
        (Lang::C, "int x = 1; /* blk */"),
    ] {
        let end = cfam_emit_line(
            lang,
            &padded(body),
            body.len(),
            &sgr,
            &mut dst,
            0,
            false,
            true,
        );
        assert_eq!(end, EMIT_BAIL);
    }

    for s in [
        "{\"a\": 1, \"b\" : [true, false, null, -3.5, \"\"], \"c\": \"ok\"}",
        "  unknown_id  ",
    ] {
        let want = bt_ref_emit_line(Lang::Json, s, &mut lex_state_normal(), &sgr, false, true);
        let end = json_emit_line(&padded(s), s.len(), &sgr, &mut dst, 0, false, true);
        assert_ne!(end, EMIT_BAIL);
        assert_eq!(text(&dst[..end]), text(&want));
    }
    let esc = "{\"a\":\"\\\"\"}";
    let end = json_emit_line(&padded(esc), esc.len(), &sgr, &mut dst, 0, false, true);
    assert_eq!(end, EMIT_BAIL);

    // The state after each line matches the lexer's, and a bailout leaves it untouched.
    let (mut st_f, mut st_r) = (lex_state_normal(), lex_state_normal());
    for s in [
        "const f = (x) => x < 3 && x !== 1 ? `plain` : 'alt'; // c",
        "if (a <= b) { let n = a++ + b--; return a / 2; }",
    ] {
        let want = bt_ref_emit_line(Lang::JavaScript, s, &mut st_r, &sgr, false, true);
        let (pad, js) = (padded(s), JsDialect::Js);
        let end = js_emit_line(js, &pad, s.len(), &mut st_f, &sgr, &mut dst, 0, false, true);
        assert_ne!(end, EMIT_BAIL);
        assert_eq!(text(&dst[..end]), text(&want));
        assert_eq!(st_f, st_r);
    }
    let snap = st_f;
    for s in [
        "const el = <div />;",
        "const t = `hi \\x24{x}`;",
        "const r = /ab/g;",
    ] {
        let (pad, js) = (padded(s), JsDialect::Js);
        let end = js_emit_line(js, &pad, s.len(), &mut st_f, &sgr, &mut dst, 0, false, true);
        assert_eq!(end, EMIT_BAIL);
        assert_eq!(st_f, snap);
    }

    let (mut st_f, mut st_r) = (lex_state_normal(), lex_state_normal());
    for s in [
        "function id<T>(x: T): Array<T> { return [x!?.valueOf()]; }",
        "const g = <T extends string>(s: T) => s;",
    ] {
        let want = bt_ref_emit_line(Lang::TypeScript, s, &mut st_r, &sgr, false, true);
        let (pad, ts) = (padded(s), JsDialect::Ts);
        let end = js_emit_line(ts, &pad, s.len(), &mut st_f, &sgr, &mut dst, 0, false, true);
        assert_ne!(end, EMIT_BAIL);
        assert_eq!(text(&dst[..end]), text(&want));
        assert_eq!(st_f, st_r);
    }

    let py = "def f(x=1): # cmt";
    let want = bt_ref_emit_line(Lang::Python, py, &mut lex_state_normal(), &sgr, false, true);
    let end = py_emit_line(&padded(py), py.len(), &sgr, &mut dst, 0, false, true);
    assert_ne!(end, EMIT_BAIL);
    assert_eq!(text(&dst[..end]), text(&want));

    let (mut st_f, mut st_r) = (lex_state_normal(), lex_state_normal());
    for s in [
        ".cls { color: #fff; --gap: 12px; width: calc(100% - 4px);",
        "  background: 'x'; } #id { border: 1px solid #123456; }",
    ] {
        let want = bt_ref_emit_line(Lang::Css, s, &mut st_r, &sgr, false, true);
        let end = css_emit_line(
            &padded(s),
            s.len(),
            &mut st_f,
            &sgr,
            &mut dst,
            0,
            false,
            true,
        );
        assert_ne!(end, EMIT_BAIL);
        assert_eq!(text(&dst[..end]), text(&want));
        assert_eq!(st_f, st_r);
    }
    let (snap, s) = (st_f, "a:hover { color: red; }");
    let end = css_emit_line(
        &padded(s),
        s.len(),
        &mut st_f,
        &sgr,
        &mut dst,
        0,
        false,
        true,
    );
    assert_eq!(end, EMIT_BAIL);
    assert_eq!(st_f, snap);
}

#[test]
fn cfam_emit_line_wrap_matches_wrapped_span_emitter_across_widths_underline_masks_and_panel_cache()
{
    let opts = bt_opts(StyleFlags::FULL, true, true, 40);
    for (clen, tag) in [(0, b' '), (10, b'|'), (40, b'|')] {
        let mut cont = [b' '; 64];
        if clen > 0 {
            cont[clen - 1] = tag;
        }
        for s in [
            "let a = 1    xyz",
            "let ab = 12   xyz   123",
            "let x = \"hi\"    plain_tail    ",
            "pub fn f(a: u64, b: u64) -> u64 { a + b }   // tail   ",
            "let u = 1        ",
        ] {
            let (raw, pad, n) = (s.as_bytes(), padded(s), s.len());
            let mut spans = Vec::new();
            lex_cfamily_line(Lang::Blood, raw, &mut lex_state_normal(), &mut spans);
            for content in [1, 2, 3, 5, 7, 9, 10, 12, 15, 20] {
                if n <= content {
                    continue;
                }
                for use_ul in [false, true] {
                    let mut tsgr = opts.sgr();
                    if use_ul {
                        tsgr.underline_mask = 1 << 1 | 1 << 2 | 1 << 6 | 1 << 8;
                    }
                    let o = opts.with(&tsgr);
                    let mut geom = panel_geom(&o, &[], raw, usize::MAX);
                    geom.content = content;
                    let p = Painter::new(&o, geom, &[]);
                    for (fr, anl) in [(false, false), (false, true), (true, false), (true, true)] {
                        let mut pc = panel_cache_build(&p, false);
                        pc.cont = cont;
                        pc.cont_len = clen;
                        pc.end_reset = fr;
                        pc.force_nl = anl;
                        let (mut out, mut dst) = (crate::buf::Buf::new(64), scratch());
                        let at = render_emit_wrapped_spans(
                            raw, &pad, n, content, false, true, anl, &p, &spans, &pc, &mut out,
                            &mut dst, 0,
                        );
                        let want = [out.as_slice(), &dst[..at]].concat();
                        let mut dst = scratch();
                        let at = cfam_emit_line_wrap(
                            Lang::Blood,
                            &pad,
                            n,
                            &tsgr,
                            &mut dst,
                            0,
                            fr,
                            anl,
                            content,
                            &cont,
                            clen,
                        );
                        assert_ne!(at, EMIT_BAIL);
                        assert_eq!(text(&dst[..at]), text(&want));
                    }
                }
            }
        }
    }

    // Without color the panel keeps `is_plain`, needs no closing reset and opens nothing.
    let mut nc = bt_opts(StyleFlags::FULL, false, true, 40);
    nc.lang = Lang::Blood;
    let none = ThemeSgr::none();
    let o = nc.with(&none);
    let geom = panel_geom(&o, &[], b"a\nb\n", usize::MAX);
    let pc = panel_cache_build(&Painter::new(&o, geom, &[]), false);
    assert!(pc.is_plain && !pc.end_reset && pc.open_len == 0);

    assert_eq!(detect_lang_by_name("src/main.rs"), Some(Lang::Rust));
    assert_eq!(detect_lang_by_name("Dockerfile"), Some(Lang::Dockerfile));
    assert_eq!(detect_lang_by_name("script_no_ext"), None);
    assert_eq!(
        detect_lang("script_no_ext", b"#!/usr/bin/env python3"),
        Lang::Python
    );
}

#[test]
fn fast_deco_color_never_32_byte_sgr_budget_plaintext_streaming_and_bounded_ansi_scan() {
    // Uncolored decorated rows match the general path across wrap, CRLF, ANSI and no final
    // newline.
    let mut nc = bt_opts(StyleFlags::FULL, false, true, 24);
    nc.lang = Lang::Blood;
    nc.tabs = 0;
    nc.wrap = WrapMode::Character;
    let data = "short\r\n\n\x1b[31mred\x1b[0m\nthis line is definitely longer than 24 columns so it \
                wraps\nno_trailing_nl";
    let none = ThemeSgr::none();
    let fast = bt_render_raw(data, "nc.blood", nc, &none, SCRATCH_CAP, &[], &[]);
    let slow = bt_render_raw(data, "nc.blood", nc, &none, 0, &[], &[]);
    assert_eq!(text(&fast), text(&slow));

    // Escapes that fill their 32-byte slots, on 500 alternating one-byte tokens that start just
    // before the scratch buffer would be flushed.
    let mut big = bake_theme_sgr(THEMES[0], ColorDepth::TrueColor);
    for ti in 1..TOKEN_KIND_COUNT {
        let slot = &mut big.bytes[ti << 5..][..32];
        slot.fill(b'0');
        slot[..2].copy_from_slice(b"\x1b[");
        slot[31] = b'm';
        big.len[ti] = 32;
        big.color_id[ti] = ti as u8;
    }
    let alternating = |n: usize| b"1+(".iter().copied().cycle().take(n);
    let mut bud = [&[b'a'; 100][..], b"\n"].concat().repeat(486);
    bud.extend(alternating(500));
    bud.extend_from_slice(b"\npadding_after_line_012345678901234567890123456789\n");
    let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.lang = Lang::C;
    opts.color_depth = ColorDepth::TrueColor;
    opts.tabs = 0;
    let fast = bt_render_raw(&bud, "b.c", opts, &big, SCRATCH_CAP, &[], &[]);
    let slow = bt_render_raw(&bud, "b.c", opts, &big, 0, &[], &[]);
    assert_eq!(text(&fast), text(&slow));

    let mut opts = bt_opts(StyleFlags::FULL, true, true, 16);
    opts.lang = Lang::C;
    opts.color_depth = ColorDepth::TrueColor;
    opts.tabs = 0;
    opts.wrap = WrapMode::Character;
    let mut bud: Vec<u8> = alternating(480).collect();
    bud.extend_from_slice(b"\npadding_after_wrap_012345678901234567890123456789\n");
    let fast = bt_render_raw(&bud, "bw.c", opts, &big, SCRATCH_CAP, &[], &[]);
    let slow = bt_render_raw(&bud, "bw.c", opts, &big, 0, &[], &[]);
    assert_eq!(text(&fast), text(&slow));

    // Plain text streams without a row loop.
    let mut plain = b"plain streaming line 0123456789abcdefghij\r\n".repeat(100);
    plain.extend_from_slice(b"tail_without_nl");
    let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.tabs = 0;
    bt_assert_fast_matches_slow(&plain, "t.txt", opts);

    // The scan for escapes stops at the end of a short selection.
    let with_escape_at = |line: usize| -> String {
        let row = |i| match i == line {
            true => "let x = \"\x1b[31mhi\x1b[0m\"\n",
            false => "let x = 1\n",
        };
        (1..=600).map(row).collect()
    };
    let (early, late) = (with_escape_at(5), with_escape_at(550));
    let mut opts = bt_opts(StyleFlags::default(), true, false, 80);
    opts.lang = Lang::Blood;
    opts.tabs = 0;
    let sgr = opts.sgr();
    for strip in [When::Never, When::Always] {
        opts.strip_ansi = strip;
        for (data, start, end) in [(&early, 1, 10), (&late, 1, 10), (&late, 545, 555)] {
            let range = [LineRange { start, end }];
            let full = bt_render_raw(data, "e.blood", opts, &sgr, SCRATCH_CAP, &[], &[]);
            let part = bt_render_raw(data, "e.blood", opts, &sgr, SCRATCH_CAP, &range, &[]);
            assert_eq!(text(&part), text(&bt_slice_lines(&full, start, end)));
        }
    }
}
