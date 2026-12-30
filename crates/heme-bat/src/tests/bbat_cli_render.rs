//! `apps/bbat/bbat_cli_render_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bbat_lex::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_detect_git::*;
#[allow(unused_imports)]
use crate::tests_io_pager::*;

// ---------------------------------------------------------------------------------------------
// CLI parsing helpers
// ---------------------------------------------------------------------------------------------
/// The test seam's `Vec<str>` entry point: same run as `main`, minus the `argv` decode.
pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
exec_raw_words(&raw_words(words))
}

/// The test seam's `Vec<str>` as the raw OS words `exec_raw_words` takes.
pub(crate) fn raw_words(words: &Vec<Str>) -> Vec<Bytes> {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let mut b: Bytes = Bytes::with_capacity(w.len());
rt::push_bytes(&mut b, w.as_bytes());
raw.push(b);
}
raw
}

/// The action `parse_cli_args` takes for `words`, with the environment read as `provide`d.
pub(crate) fn bt_action(words: &Vec<Str>) -> Result<CliAction, Fault> {
parse_cli_args(&raw_words(words))
}

/// The `Config` of a run request; a flag-only action is a test error.
pub(crate) fn bt_parse_cfg(words: &Vec<Str>) -> Result<Config, Fault> {
match bt_action(words)? {
CliAction::Run(c) => Ok(c),
CliAction::Help(..) => Err(Fault::Usage(Str::lit("expected a run action"))),
CliAction::Version => Err(Fault::Usage(Str::lit("expected a run action"))),
CliAction::ListLanguages => Err(Fault::Usage(Str::lit("expected a run action"))),
CliAction::ListThemes => Err(Fault::Usage(Str::lit("expected a run action"))),
}
}

/// `true` when `words` are rejected with `Fault.Usage`.
pub(crate) fn bt_rejects(words: &Vec<Str>) -> bool {
match 'try_2: {
let _c: Config = match bt_parse_cfg(words) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::UnknownTheme(..)) => false, Err(Fault::UnknownLang(..)) => false, }
}

/// `true` when an optional string is present and equals `want`.
pub(crate) fn bt_opt_eq(v: &Option<Str>, want: &str) -> bool {
match v {
Some(got) => got == want,
None => false,
}
}

/// `true` when an optional string is absent.
pub(crate) fn bt_is_none_str(v: &Option<Str>) -> bool {
v.is_none()
}

/// `true` when an optional number is present and equals `want`.
pub(crate) fn bt_opt_u64_eq(v: Option<u64>, want: u64) -> bool {
v == Some(want)
}

// ---------------------------------------------------------------------------------------------
// Theme, detection and rendering helpers
// ---------------------------------------------------------------------------------------------
/// The built-in theme `key` names, or `false` for an unknown name.
pub(crate) fn bt_theme_is(key: &str, want: Theme) -> bool {
theme_id(key) == Some(want)
}

/// The SGR escape `push_sgr_token` writes for one token kind at `depth`.
pub(crate) fn bt_sgr(p: ThemePalette, kind: TokenKind, depth: ColorDepth) -> Result<Str, Malformed> {
let mut out: Bytes = Bytes::with_capacity(48);
push_sgr_token(&mut out, p.tokens[token_kind_idx(kind) as usize], depth);
bytes_to_str(&out)
}

/// `format_file_size` of `sz`, as text.
pub(crate) fn bt_size_str(sz: u64) -> Result<Str, Malformed> {
let mut out: Bytes = Bytes::with_capacity(32);
format_file_size(sz, &mut out);
bytes_to_str(&out)
}

/// Strip a complete input, appending to `dst`.
pub(crate) fn strip_ansi_into(line: &[u8], dst: &mut Bytes) {
let mut pending: heme_ansi::Pending = heme_ansi::Pending::None;
heme_ansi::strip_into(line, &mut pending, heme_ansi::Strip::All, dst);
}

/// `strip_ansi_into` over a whole text.
pub(crate) fn bt_strip_str(s: &str) -> Result<Str, Malformed> {
let src: Vec<u8> = s.as_bytes().to_vec();
let mut out: Bytes = Bytes::new();
strip_ansi_into(&src, &mut out);
bytes_to_str(&out)
}

/// `n` copies of the horizontal grid glyph.
pub(crate) fn bt_rule(n: u64) -> Result<Str, Malformed> {
let mut out: Bytes = Bytes::with_capacity((n * 3 + 1) as usize);
render_glyphs(&mut out, &GLYPH_H, n);
bytes_to_str(&out)
}

/// A language detected from `path` alone (no first line).
pub(crate) fn bt_lang(path: &str) -> Lang {
let head: Vec<u8> = Vec::new();
detect_lang(path, &head)
}

/// A language detected from `path` and its first line `line`.
pub(crate) fn bt_lang_head(path: &str, line: &str) -> Lang {
let head: Vec<u8> = line.as_bytes().to_vec();
detect_lang(path, &head)
}

/// The per-line change table folded from zero-context hunk spans, dropping all on overflow.
pub(crate) fn bt_changes(spans: &[HunkSpan]) -> Vec<ChangeKind> {
let mut changes: Vec<ChangeKind> = Vec::new();
for &h in spans.iter() {
if !apply_hunk_span(h, &mut changes) {
return Vec::new();
}
}
changes
}

/// 9000 ASCII bytes with one NUL at `at`, for the binary probe window.
pub(crate) fn bt_ascii_nul_at(at: u64) -> Vec<u8> {
let mut v: Vec<u8> = Vec::new();
for i in 0..9000u64 {
v.push(if i == at {
0
} else {
0x61
});
}
v
}

/// `style_plain()` with line numbers on.
pub(crate) fn bt_numbers_style() -> StyleFlags {
let mut s: StyleFlags = style_plain();
s.numbers = true;
s
}

/// `style_plain()` with the grid on.
pub(crate) fn bt_grid_style() -> StyleFlags {
let mut s: StyleFlags = style_plain();
s.grid = true;
s
}

/// `style_plain()` with the between-file rule on.
pub(crate) fn bt_rule_style() -> StyleFlags {
let mut s: StyleFlags = style_plain();
s.rule = true;
s
}

/// `style_plain()` with the `8<` snip separator on.
pub(crate) fn bt_snip_style() -> StyleFlags {
let mut s: StyleFlags = style_plain();
s.snip = true;
s
}

/// A fully specified `RenderOpts`; tests tweak the one or two fields they exercise.
pub(crate) fn bt_opts(style_flags: StyleFlags, color: bool, deco: bool, width: u64) -> RenderOpts {
RenderOpts { lang: Lang::Plaintext, color_enabled: color, color_depth: ColorDepth::C256, deco_enabled: deco, style: style_flags, palette: theme_palette(Theme::MonokaiExtended), term_width: width, show_all: false, show_all_notation: ShowAllNotation::Unicode, tabs: 4, wrap: WrapMode::Never, squeeze_blank: false, squeeze_limit: 1, strip_ansi: StripAnsiMode::Never, diff_only: false, is_tty: false, file_index: 0, file_size: None, diff_context: 0 }
}

/// One `RenderOpts` per wrap case: `bt_opts` with the style, mode and terminal under test. Every
/// case asks `render_wrap_enabled(opts)`, the one place the wrap rule lives.
pub(crate) fn bt_wrap(color: bool, deco: bool, mode: WrapMode, tty: bool, grid: bool) -> bool {
let style_flags: StyleFlags = if grid {
bt_grid_style()
} else {
style_plain()
};
let mut opts: RenderOpts = bt_opts(style_flags, color, deco, 80);
opts.wrap = mode;
opts.is_tty = tty;
render_wrap_enabled(opts)
}

pub(crate) fn bt_write_full(data: &[u8], name: &str, opts: RenderOpts, ranges: &[LineRange], hl: &[LineRange], changes: &[ChangeKind]) -> bool {
let mut out = Bytes::with_capacity(8192);
let sgr: ThemeSgr = if opts.color_enabled {
bake_theme_sgr(opts.palette, opts.color_depth)
} else {
ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }
};
let mut scratch: Bytes = if opts.color_enabled || opts.deco_enabled {
vec![0; SCRATCH_CAP as usize]
} else {
Bytes::new()
};
let mut spans: Vec<TokenSpan> = Vec::new();
let mut sink: OutSink = sink_stdout();
let written: bool = match 'try_5: {
let _ = match render_bytes(data, name, opts, &sgr, ranges, hl, changes, &mut out, &mut scratch, &mut spans, &mut sink) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(SinkErr::Io | SinkErr::BrokenPipe | SinkErr::ProbeOverflow) => false, };
let closed: bool = sink_close(sink);
written && closed
}

/// Capture the production renderer, including every flush, on an in-memory stdout.
pub(crate) fn bt_render_full(data: &[u8], name: &str, opts: RenderOpts, ranges: &[LineRange], hl: &[LineRange], changes: &[ChangeKind]) -> Result<Str, Malformed> {
let (written, bytes) = {
let _layer_6 = rt::sys::stdio::Capture::provide();
let _layer_7 = rt::sys::process::Test::provide();
let _layer_8 = rt::sys::signals::Test::provide();

let ok = bt_write_full(data, name, opts, ranges, hl, changes);
(ok, rt::sys::stdio::Capture::stdout_bytes())
};
assert!(written);
bytes_to_str(&bytes)
}

/// Render `data` with no ranges, highlights or changes.
pub(crate) fn bt_render_data(data: &[u8], name: &str, opts: RenderOpts) -> Result<Str, Malformed> {
bt_render_full(data, name, opts, &[], &[], &[])
}

/// Render a text file called `t.txt`.
pub(crate) fn bt_render_str(data: &str, opts: RenderOpts) -> Result<Str, Malformed> {
bt_render_data(data.as_bytes(), "t.txt", opts)
}

/// `true` when every output row that opens an SGR closes it before the row's newline, the
/// invariant decorated character-wrap output must keep.
pub(crate) fn bt_sgr_lines_reset(text: &str) -> bool {
for line in rt::text::split(text, "\n").iter() {
if !line.contains("\x1b[") {
continue;
}
if !line.ends_with("\x1b[0m") {
return false;
}
}
true
}

// ---------------------------------------------------------------------------------------------
// CLI: actions, defaults and styles
// ---------------------------------------------------------------------------------------------
#[test]
fn action_flags_v_version_h_help_l_list_languages_and_list_themes() {
rt::testing::check(|| {
{
let _layer_10 = rt::sys::env::Empty::provide();

assert!(matches!(bt_action(&vec![Str::lit("-V")])?, CliAction::Version));
assert!(matches!(bt_action(&vec![Str::lit("--version")])?, CliAction::Version));
assert!(matches!(bt_action(&vec![Str::lit("-h")])?, CliAction::Help(..)));
assert!(matches!(bt_action(&vec![Str::lit("--help")])?, CliAction::Help(..)));
assert!(matches!(bt_action(&vec![Str::lit("-L")])?, CliAction::ListLanguages));
assert!(matches!(bt_action(&vec![Str::lit("--list-languages")])?, CliAction::ListLanguages));
assert!(matches!(bt_action(&vec![Str::lit("--list-themes")])?, CliAction::ListThemes));
Ok(())
}
});
}

#[test]
fn help_and_version_remain_usable_with_broken_display_defaults() {
rt::testing::check(|| {
{
let _layer_11 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BAT_TABS", "oops");
assert!(matches!(bt_action(&vec![Str::lit("--help")])?, CliAction::Help(..)));
assert!(matches!(bt_action(&vec![Str::lit("--version")])?, CliAction::Version));
assert!(bt_rejects(&vec![Str::lit("-")]));
rt::sys::env::Test::set("BAT_TABS", "4");
rt::sys::env::Test::set("BAT_STYLE", "oops");
assert!(matches!(bt_action(&vec![Str::lit("-V")])?, CliAction::Version));
assert!(matches!(bt_action(&vec![Str::lit("-h")])?, CliAction::Help(..)));
Ok(())
}
});
}

#[test]
fn explicit_color_hints_override_term_and_generic_256color_terminals_stay_indexed() {
rt::testing::check(|| {
{
let _layer_13 = rt::sys::env::Test::provide();

for &name in ["xterm-256color", "tmux-256color", "screen-256color"].iter() {
rt::sys::env::Test::set("TERM", name);
assert!(detect_color_depth(true) == ColorDepth::C256);
}
rt::sys::env::Test::set("COLORTERM", "truecolor");
assert!(detect_color_depth(true) == ColorDepth::Truecolor);
rt::sys::env::Test::set("COLORTERM", "");
rt::sys::env::Test::set("TERM", "xterm-kitty");
assert!(detect_color_depth(true) == ColorDepth::Truecolor);
rt::sys::env::Test::set("TERM", "dumb");
assert!(detect_color_depth(true) == ColorDepth::C16);
Ok(())
}
});
}

#[test]
fn defaults_stdin_input_auto_modes_tab_pass_through_and_monokai() {
rt::testing::check(|| {
{
let _layer_14 = rt::sys::env::Empty::provide();

let none: Vec<Str> = Vec::new();
let c: Config = bt_parse_cfg(&none)?;
assert_eq!(c.inputs.len() as u64, 1);
assert!(c.inputs[0].is_stdin);
assert_eq!(&*c.inputs[0].path, "-");
assert!(c.style == style_default());
assert!(!c.style_explicit);
assert_eq!(c.plain_count, 0);
assert!(c.color == ColorMode::Auto);
assert!(c.decorations == DecoWhen::Auto);
assert!(c.paging == PagingWhen::Auto);
assert!(bt_is_none_str(&c.pager));
assert!(bt_is_none_str(&c.language));
assert!(bt_is_none_str(&c.theme));
assert_eq!(c.tabs, 0);
assert!(c.wrap == WrapMode::Auto);
assert_eq!(c.squeeze_limit, 1);
assert_eq!(c.diff_context, 2);
assert!(c.strip_ansi == StripAnsiMode::Auto);
Ok(())
}
});
}

#[test]
fn p_counts_once_and_pp_counts_twice_the_second_time_disabling_paging() {
rt::testing::check(|| {
{
let _layer_15 = rt::sys::env::Empty::provide();

let one: Config = bt_parse_cfg(&vec![Str::lit("-p")])?;
assert_eq!(one.plain_count, 1);
assert!(one.paging == PagingWhen::Auto);
assert!(one.style == style_plain());
let two: Config = bt_parse_cfg(&vec![Str::lit("-pp")])?;
assert_eq!(two.plain_count, 2);
assert!(two.paging == PagingWhen::Never);
let split: Config = bt_parse_cfg(&vec![Str::lit("-p"), Str::lit("-p")])?;
assert!(split.plain_count == 2 && split.paging == PagingWhen::Never);
let long: Config = bt_parse_cfg(&vec![Str::lit("--plain")])?;
assert_eq!(long.plain_count, 1);
Ok(())
}
});
}

#[test]
fn n_cancels_an_earlier_p_count_and_restores_pp_s_paging() {
rt::testing::check(|| {
{
let _layer_16 = rt::sys::env::Empty::provide();

// `-n` starts the plain count over: a trailing `-p` counts once, not three times.
let pnp: Config = bt_parse_cfg(&vec![Str::lit("-p"), Str::lit("-n"), Str::lit("-p")])?;
assert_eq!(pnp.plain_count, 1);
assert!(pnp.paging == PagingWhen::Auto);
assert!(!pnp.number_from_cli && !pnp.style.numbers);
// `-pp`'s forced "no pager" returns to auto when `-n` cancels it, but an explicit
// `--paging` value survives (never stays never, auto stays auto, always stays always).
let ppn: Config = bt_parse_cfg(&vec![Str::lit("-pp"), Str::lit("-n")])?;
assert_eq!(ppn.plain_count, 0);
assert!(ppn.paging == PagingWhen::Auto);
assert!(ppn.number_from_cli && ppn.style.numbers);
let np: Config = bt_parse_cfg(&vec![Str::lit("-n"), Str::lit("-pp")])?;
assert!(np.plain_count == 2 && np.paging == PagingWhen::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--paging=never"), Str::lit("-n")])?.paging == PagingWhen::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--paging=never"), Str::lit("-pp"), Str::lit("-n")])?.paging == PagingWhen::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--paging=auto"), Str::lit("-pp"), Str::lit("-n")])?.paging == PagingWhen::Auto);
assert!(bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("-pp"), Str::lit("-n")])?.paging == PagingWhen::Always);
// A second -p after --paging=always turns the pager off; the reverse order keeps it.
assert!(bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("-pp")])?.paging == PagingWhen::Never);
assert!(bt_parse_cfg(&vec![Str::lit("-pp"), Str::lit("--paging=always")])?.paging == PagingWhen::Always);
Ok(())
}
});
}

#[test]
fn style_is_validated_after_n_or_p_but_cannot_replace_their_style() {
rt::testing::check(|| {
{
let _layer_17 = rt::sys::env::Empty::provide();

assert!(bt_rejects(&vec![Str::lit("-n"), Str::lit("--style=bogus")]));
assert!(bt_rejects(&vec![Str::lit("-n"), Str::lit("--style=")]));
assert!(bt_rejects(&vec![Str::lit("-p"), Str::lit("--style=bogus")]));
assert!(bt_rejects(&vec![Str::lit("--style=bogus"), Str::lit("-n")]));
assert!(bt_rejects(&vec![Str::lit("--style="), Str::lit("-p")]));
// A valid list after -n parses but -n keeps its numbers-only style.
let numbers: Config = bt_parse_cfg(&vec![Str::lit("-n"), Str::lit("--style=full")])?;
assert!(numbers.style.numbers && !numbers.style.grid && numbers.style_explicit);
// An active -p keeps plain over a later --style, as bat does in either order.
let plain: Config = bt_parse_cfg(&vec![Str::lit("-p"), Str::lit("--style=full")])?;
assert!(plain.style == style_plain() && plain.style_explicit);
let plain_after: Config = bt_parse_cfg(&vec![Str::lit("--style=full"), Str::lit("-p")])?;
assert!(plain_after.style == style_plain());
// Without either flag the list still replaces the component set.
assert!(bt_parse_cfg(&vec![Str::lit("--style=full")])?.style == style_full());
Ok(())
}
});
}

#[test]
fn style_full_and_style_plain_replace_the_whole_component_set() {
rt::testing::check(|| {
{
let _layer_18 = rt::sys::env::Empty::provide();

let full: Config = bt_parse_cfg(&vec![Str::lit("--style=full")])?;
assert!(full.style == style_full());
assert!(full.style_explicit);
assert!(full.style.numbers && full.style.changes && full.style.grid);
assert!(full.style.header_filename && full.style.header_filesize);
let plain: Config = bt_parse_cfg(&vec![Str::lit("--style=plain")])?;
assert!(plain.style == style_plain());
assert!(plain.style_explicit);
assert!(!plain.style.numbers && !plain.style.grid);
Ok(())
}
});
}

#[test]
fn style_numbers_grid_starts_from_plain_and_adds_both_components() {
rt::testing::check(|| {
{
let _layer_19 = rt::sys::env::Empty::provide();

let c: Config = bt_parse_cfg(&vec![Str::lit("--style=numbers,grid")])?;
assert!(c.style.numbers);
assert!(c.style.grid);
assert!(!c.style.changes);
assert!(!c.style.header_filename);
assert!(!c.style.header_filesize);
assert!(!c.style.snip);
assert!(c.style_explicit);
Ok(())
}
});
}

#[test]
fn style_header_is_an_alias_for_header_filename_only() {
rt::testing::check(|| {
{
let _layer_20 = rt::sys::env::Empty::provide();

let header: Config = bt_parse_cfg(&vec![Str::lit("--style=header")])?;
assert!(header.style.header_filename);
assert!(!header.style.header_filesize);
assert!(!header.style.numbers && !header.style.grid);
let plus: Config = bt_parse_cfg(&vec![Str::lit("--style=default,+header")])?;
assert!(plus.style.header_filename && !plus.style.header_filesize);
let minus: Config = bt_parse_cfg(&vec![Str::lit("--style=full,-header")])?;
assert!(!minus.style.header_filename && minus.style.header_filesize);
let sized: Config = bt_parse_cfg(&vec![Str::lit("--style=header-filesize")])?;
assert!(!sized.style.header_filename && sized.style.header_filesize);
Ok(())
}
});
}

#[test]
fn style_default_grid_header_filesize_resets_removes_and_adds_in_order() {
rt::testing::check(|| {
{
let _layer_21 = rt::sys::env::Empty::provide();

let c: Config = bt_parse_cfg(&vec![Str::lit("--style=default,-grid,+header-filesize")])?;
assert!(c.style.numbers && c.style.changes && c.style.snip);
assert!(!c.style.grid);
assert!(c.style.header_filename && c.style.header_filesize);
assert!(!c.style.rule);
Ok(())
}
});
}

#[test]
fn color_decorations_and_paging_take_auto_always_and_never() {
rt::testing::check(|| {
{
let _layer_22 = rt::sys::env::Empty::provide();

assert!(bt_parse_cfg(&vec![Str::lit("--color=always")])?.color == ColorMode::Always);
assert!(bt_parse_cfg(&vec![Str::lit("--color=never")])?.color == ColorMode::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--color"), Str::lit("auto")])?.color == ColorMode::Auto);
assert!(bt_parse_cfg(&vec![Str::lit("--decorations=always")])?.decorations == DecoWhen::Always);
assert!(bt_parse_cfg(&vec![Str::lit("--decorations=never")])?.decorations == DecoWhen::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--decorations"), Str::lit("auto")])?.decorations == DecoWhen::Auto);
assert!(bt_parse_cfg(&vec![Str::lit("--paging=always")])?.paging == PagingWhen::Always);
assert!(bt_parse_cfg(&vec![Str::lit("--paging=never")])?.paging == PagingWhen::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--paging"), Str::lit("auto")])?.paging == PagingWhen::Auto);
Ok(())
}
});
}

#[test]
fn resolve_deco_enabled_a_pipe_honours_n_like_cat_n_a_terminal_keeps_every_style() {
rt::testing::check(|| {
{
let _layer_23 = rt::sys::env::Empty::provide();

let pipe: TermEnv = TermEnv { stdout_tty: false, width: 80, color_depth: ColorDepth::C256 };
let tty: TermEnv = TermEnv { stdout_tty: true, width: 80, color_depth: ColorDepth::C256 };
let bare: Vec<Str> = Vec::new();
assert!(!resolve_deco_enabled(&bt_parse_cfg(&bare)?, pipe));
// A terminal decorates under every style, explicit or not.
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--style=full")])?, tty));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--style=numbers")])?, tty));
// A pipe only decorates for `-n`/`--number`: an explicit --style and -p stay raw.
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--style=full")])?, pipe));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--style=numbers")])?, pipe));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-n")])?, pipe));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--number")])?, pipe));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-p")])?, pipe));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-n"), Str::lit("-p")])?, pipe));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-p"), Str::lit("-n")])?, pipe));
// Plain output stays undecorated on a terminal too, so `-p` never auto-wraps a copy.
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-p")])?, tty));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-pp")])?, tty));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--plain")])?, tty));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-n"), Str::lit("-p")])?, tty));
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-p"), Str::lit("-n"), Str::lit("-p")])?, tty));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-p"), Str::lit("-n")])?, tty));
// --decorations wins outright in both directions.
assert!(!resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-n"), Str::lit("--decorations=never")])?, pipe));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("--decorations=always")])?, pipe));
assert!(resolve_deco_enabled(&bt_parse_cfg(&vec![Str::lit("-n"), Str::lit("--decorations=always")])?, tty));
Ok(())
}
});
}

#[test]
fn pager_l_language_and_theme_store_their_values() {
rt::testing::check(|| {
{
let _layer_24 = rt::sys::env::Empty::provide();

let c: Config = bt_parse_cfg(&vec![Str::lit("--pager=less"), Str::lit("-l"), Str::lit("rs"), Str::lit("--theme=Nord")])?;
assert!(bt_opt_eq(&c.pager, "less"));
assert!(bt_opt_eq(&c.language, "rs"));
assert!(bt_opt_eq(&c.theme, "Nord"));
assert!(bt_opt_eq(&bt_parse_cfg(&vec![Str::lit("--language=python")])?.language, "python"));
assert!(bt_opt_eq(&bt_parse_cfg(&vec![Str::lit("--theme"), Str::lit("Dracula")])?.theme, "Dracula"));
Ok(())
}
});
}

#[test]
fn r_m_n_n_k_and_repeated_ranges_fill_the_line_list() {
rt::testing::check(|| {
{
let _layer_25 = rt::sys::env::Empty::provide();

let a: Config = bt_parse_cfg(&vec![Str::lit("-r"), Str::lit("2:5")])?;
assert_eq!(a.ranges.len() as u64, 1);
assert!(a.ranges[0].start == 2 && a.ranges[0].end == 5);
let b: Config = bt_parse_cfg(&vec![Str::lit("--line-range=:10")])?;
assert_eq!(b.ranges.len() as u64, 1);
assert!(b.ranges[0].start == 0 && b.ranges[0].end == 10);
let d: Config = bt_parse_cfg(&vec![Str::lit("-r"), Str::lit("5:")])?;
assert!(d.ranges[0].start == 5 && d.ranges[0].end == 0);
let e: Config = bt_parse_cfg(&vec![Str::lit("-r"), Str::lit("10:+5")])?;
assert!(e.ranges[0].start == 10 && e.ranges[0].end == 15);
let zero: Config = bt_parse_cfg(&vec![Str::lit("-r"), Str::lit("3:+0")])?;
assert!(zero.ranges[0].start == 3 && zero.ranges[0].end == 3);
let many: Config = bt_parse_cfg(&vec![Str::lit("-r"), Str::lit("1:2"), Str::lit("-r"), Str::lit("7:9")])?;
assert_eq!(many.ranges.len() as u64, 2);
assert!(many.ranges[0].start == 1 && many.ranges[0].end == 2);
assert!(many.ranges[1].start == 7 && many.ranges[1].end == 9);
let single: Config = bt_parse_cfg(&vec![Str::lit("--line-range=3")])?;
assert!(single.ranges[0].start == 3 && single.ranges[0].end == 3);
Ok(())
}
});
}

#[test]
fn invalid_line_ranges_fail_with_fault_usage() {
rt::testing::check(|| {
{
let _layer_26 = rt::sys::env::Empty::provide();

assert!(bt_rejects(&vec![Str::lit("-r"), Str::lit("0:5")]));
assert!(bt_rejects(&vec![Str::lit("-r"), Str::lit("5:2")]));
assert!(bt_rejects(&vec![Str::lit("-r"), Str::lit("0")]));
assert!(bt_rejects(&vec![Str::lit("-r"), Str::lit("1:0")]));
assert!(bt_rejects(&vec![Str::lit("-r"), Str::lit("1:+")]));
assert!(bt_rejects(&vec![Str::lit("-r")]));
assert!(bt_rejects(&vec![Str::lit("--line-range=")]));
Ok(())
}
});
}

#[test]
fn h_accepts_n_n_m_and_n_k_highlight_specs() {
rt::testing::check(|| {
{
let _layer_27 = rt::sys::env::Empty::provide();

let a: Config = bt_parse_cfg(&vec![Str::lit("-H"), Str::lit("3")])?;
assert_eq!(a.highlight_lines.len() as u64, 1);
assert!(a.highlight_lines[0].start == 3 && a.highlight_lines[0].end == 3);
let b: Config = bt_parse_cfg(&vec![Str::lit("--highlight-line=2:4")])?;
assert!(b.highlight_lines[0].start == 2 && b.highlight_lines[0].end == 4);
let c: Config = bt_parse_cfg(&vec![Str::lit("-H"), Str::lit("5:+2")])?;
assert!(c.highlight_lines[0].start == 5 && c.highlight_lines[0].end == 7);
assert!(bt_rejects(&vec![Str::lit("-H"), Str::lit("4:2")]));
Ok(())
}
});
}

#[test]
fn display_flags_a_notation_tabs_wrap_s_and_terminal_width() {
rt::testing::check(|| {
{
let _layer_28 = rt::sys::env::Empty::provide();

let a: Config = bt_parse_cfg(&vec![Str::lit("-A"), Str::lit("--nonprintable-notation=caret"), Str::lit("--tabs=4"), Str::lit("--wrap=character")])?;
assert!(a.show_all);
assert!(a.show_all_notation == ShowAllNotation::Caret);
assert_eq!(a.tabs, 4);
assert!(a.wrap == WrapMode::Character);
assert!(bt_parse_cfg(&vec![Str::lit("--nonprintable-notation=unicode")])?.show_all_notation == ShowAllNotation::Unicode);
assert!(bt_parse_cfg(&vec![Str::lit("-S")])?.wrap == WrapMode::Never);
let w: Config = bt_parse_cfg(&vec![Str::lit("--terminal-width=60")])?;
assert!(bt_opt_u64_eq(w.terminal_width, 60) && w.terminal_width_delta == 0);
let rel: Config = bt_parse_cfg(&vec![Str::lit("--terminal-width=-10")])?;
assert!(!bt_opt_u64_eq(rel.terminal_width, 0));
assert_eq!(rel.terminal_width_delta, -10);
let plus: Config = bt_parse_cfg(&vec![Str::lit("--terminal-width=+5")])?;
assert!(plus.terminal_width_delta == 5 && !bt_opt_u64_eq(plus.terminal_width, 0));
Ok(())
}
});
}

#[test]
fn file_name_d_diff_context_s_squeeze_limit_and_strip_ansi() {
rt::testing::check(|| {
{
let _layer_29 = rt::sys::env::Empty::provide();

let f: Config = bt_parse_cfg(&vec![Str::lit("--file-name=foo.rs")])?;
assert!(f.file_names.len() == 1 && f.file_names[0] == "foo.rs");
let d: Config = bt_parse_cfg(&vec![Str::lit("-d"), Str::lit("--diff-context=3")])?;
assert!(d.diff_only && d.style.changes && d.diff_context == 3);
assert!(bt_parse_cfg(&vec![Str::lit("--diff")])?.diff_only);
// An explicit style keeps its own components: `--diff --style=numbers` has no change column.
let number_only: Config = bt_parse_cfg(&vec![Str::lit("--diff"), Str::lit("--style=numbers")])?;
assert!(number_only.diff_only && number_only.style.numbers && !number_only.style.changes);
let s: Config = bt_parse_cfg(&vec![Str::lit("-s"), Str::lit("--squeeze-limit=2")])?;
assert!(s.squeeze_blank && s.squeeze_limit == 2);
assert!(bt_parse_cfg(&vec![Str::lit("--squeeze-blank")])?.squeeze_blank);
assert!(bt_parse_cfg(&vec![Str::lit("--strip-ansi=always")])?.strip_ansi == StripAnsiMode::Always);
assert!(bt_parse_cfg(&vec![Str::lit("--strip-ansi=never")])?.strip_ansi == StripAnsiMode::Never);
Ok(())
}
});
}

#[test]
fn bundled_short_flags_parse_left_to_right_np_na_sa_and_lrs() {
rt::testing::check(|| {
{
let _layer_30 = rt::sys::env::Empty::provide();

let np: Config = bt_parse_cfg(&vec![Str::lit("-np")])?;
assert_eq!(np.plain_count, 1);
assert!(np.style == style_plain());
let na: Config = bt_parse_cfg(&vec![Str::lit("-nA")])?;
assert!(na.style.numbers && na.show_all);
let sa: Config = bt_parse_cfg(&vec![Str::lit("-sA")])?;
assert!(sa.squeeze_blank && sa.show_all);
let lrs: Config = bt_parse_cfg(&vec![Str::lit("-lrs")])?;
assert!(bt_opt_eq(&lrs.language, "rs"));
Ok(())
}
});
}

#[test]
fn ordered_flags_and_repeated_values_retain_their_argv_order_across_files() {
rt::testing::check(|| {
{
let _layer_31 = rt::sys::env::Empty::provide();

let c: Config = bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("-ppnpS"), Str::lit("--wrap"), Str::lit("character"), Str::lit("-lrs"), Str::lit("--file-name=first"), Str::lit("-r1"), Str::lit("-H2"), Str::lit("-"), Str::lit("--language=go"), Str::lit("--file-name"), Str::lit("second"), Str::lit("-r"), Str::lit("3:5"), Str::lit("--highlight-line=4"), Str::lit("--"), Str::lit("-"), Str::lit("-n")])?;
assert!(c.plain_count == 1 && !c.number_from_cli && c.paging == PagingWhen::Always);
assert!(c.wrap == WrapMode::Character && c.language == Some(Str::lit("go")));
assert!(c.file_names.len() == 2 && c.file_names[0] == "first" && c.file_names[1] == "second");
assert!(c.ranges.len() == 2 && c.ranges[0].start == 1 && c.ranges[1].end == 5);
assert!(c.highlight_lines.len() == 2 && c.highlight_lines[0].start == 2 && c.highlight_lines[1].start == 4);
assert!(c.inputs.len() == 3 && c.inputs[0].is_stdin && !c.inputs[1].is_stdin);
assert!(c.inputs[1].path == "-" && c.inputs[2].path == "-n");
assert!(bt_parse_cfg(&vec![Str::lit("--wrap=character"), Str::lit("-S")])?.wrap == WrapMode::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--wrap=character"), Str::lit("--chop-long-lines")])?.wrap == WrapMode::Never);
assert!(bt_parse_cfg(&vec![Str::lit("--chop-long-lines"), Str::lit("--wrap=character")])?.wrap == WrapMode::Character);
assert!(matches!(bt_action(&vec![Str::lit("-L"), Str::lit("--version")])?, CliAction::ListLanguages));
assert!(bt_rejects(&vec![Str::lit("--color=bad"), Str::lit("--color=never")]));
assert!(bt_rejects(&vec![Str::lit("--style=bad"), Str::lit("-p")]));
assert!(bt_rejects(&vec![Str::lit("--tabs=1025"), Str::lit("--tabs=4")]));
assert!(bt_rejects(&vec![Str::lit("--theme")]));
assert!(bt_rejects(&vec![Str::lit("--wrap=bad"), Str::lit("-S")]));
assert!(bt_rejects(&vec![Str::lit("--paging=bad"), Str::lit("--paging=auto")]));
assert!(bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("-pp"), Str::lit("--paging=never"), Str::lit("-n")])?.paging == PagingWhen::Never);
Ok(())
}
});
}

#[test]
fn a_bare_is_stdin_makes_it_a_file_and_no_file_means_stdin() {
rt::testing::check(|| {
{
let _layer_32 = rt::sys::env::Empty::provide();

let literal: Config = bt_parse_cfg(&vec![Str::lit("--"), Str::lit("-")])?;
assert_eq!(literal.inputs.len() as u64, 1);
assert!(!literal.inputs[0].is_stdin);
assert_eq!(&*literal.inputs[0].path, "-");
let piped: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(piped.inputs.len() == 1 && piped.inputs[0].is_stdin);
let none: Vec<Str> = Vec::new();
let implicit: Config = bt_parse_cfg(&none)?;
assert!(implicit.inputs.len() == 1 && implicit.inputs[0].is_stdin);
let mixed: Config = bt_parse_cfg(&vec![Str::lit("--"), Str::lit("-"), Str::lit("a.txt")])?;
assert_eq!(mixed.inputs.len() as u64, 2);
assert!(!mixed.inputs[0].is_stdin && mixed.inputs[1].path == "a.txt");
Ok(())
}
});
}

// ---------------------------------------------------------------------------------------------
// CLI: environment defaults
// ---------------------------------------------------------------------------------------------
#[test]
fn every_environment_default_reads_at_once_bat_language_included() {
rt::testing::check(|| {
let env = rt::EnvMap::from_in(EnvCase::Exact, &[(Str::lit("BAT_THEME"), Str::lit("Nord")), (Str::lit("BAT_STYLE"), Str::lit("full")), (Str::lit("BAT_TABS"), Str::lit("8")), (Str::lit("BAT_LANGUAGE"), Str::lit("rust")), (Str::lit("BAT_PAGER"), Str::lit("less -R"))])?;
{
let _layer_33 = rt::sys::env::Fixed::provide(env.clone());

let c: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&c.theme, "Nord"));
assert!(c.style == style_full() && c.style_explicit);
assert_eq!(c.tabs, 8);
assert!(bt_opt_eq(&c.language, "rust"));
assert!(bt_opt_eq(&c.pager, "less -R"));
Ok(())
}
});
}

#[test]
fn bat_theme_bat_style_bat_tabs_and_bat_pager_with_pager_as_the_fallback() {
rt::testing::check(|| {
{
let _layer_34 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BAT_THEME", "Nord");
rt::sys::env::Test::set("BAT_STYLE", "full");
rt::sys::env::Test::set("BAT_TABS", "8");
rt::sys::env::Test::set("BAT_PAGER", "less -R");
let c: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&c.theme, "Nord"));
assert!(c.style == style_full() && c.style_explicit);
assert_eq!(c.tabs, 8);
assert!(bt_opt_eq(&c.pager, "less -R"));
rt::sys::env::Test::unset("BAT_PAGER");
rt::sys::env::Test::set("PAGER", "more");
let fallback: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&fallback.pager, "more"));
rt::sys::env::Test::set("BAT_PAGER", "less");
let both: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&both.pager, "less"));
Ok(())
}
});
}

#[test]
fn bat_tabs_and_bat_style_are_validated_only_when_argv_needs_them() {
rt::testing::check(|| {
{
let _layer_35 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BAT_TABS", "oops");
// Any --tabs replaces BAT_TABS outright, so its broken default is never parsed.
assert_eq!(bt_parse_cfg(&vec![Str::lit("--tabs=4")])?.tabs, 4);
assert_eq!(bt_parse_cfg(&vec![Str::lit("--tabs"), Str::lit("2")])?.tabs, 2);
assert_eq!(bt_parse_cfg(&vec![Str::lit("--tabs=0")])?.tabs, 0);
assert!(bt_rejects(&vec![Str::lit("-")]));
rt::sys::env::Test::set("BAT_TABS", "4");
rt::sys::env::Test::set("BAT_STYLE", "oops");
// -n, -p and a bare --style value each set the whole style.
assert!(bt_parse_cfg(&vec![Str::lit("-n")])?.style.numbers);
assert_eq!(bt_parse_cfg(&vec![Str::lit("-p")])?.plain_count, 1);
assert!(bt_parse_cfg(&vec![Str::lit("--style=full")])?.style == style_full());
assert!(bt_parse_cfg(&vec![Str::lit("--style=numbers")])?.style.numbers);
// A +component only edits the environment style, so that style is still validated.
assert!(bt_rejects(&vec![Str::lit("--style=+grid")]));
assert!(bt_rejects(&vec![Str::lit("-")]));
rt::sys::env::Test::set("BAT_STYLE", "plain");
let added: Config = bt_parse_cfg(&vec![Str::lit("--style=+grid")])?;
assert!(added.style.grid && !added.style.numbers);
Ok(())
}
});
}

#[test]
fn an_empty_pager_disables_paging_and_never_falls_through_to_pager() {
rt::testing::check(|| {
let tty: TermEnv = TermEnv { stdout_tty: true, width: 80, color_depth: ColorDepth::C256 };
{
let _layer_36 = rt::sys::env::Empty::provide();

let blank: Config = bt_parse_cfg(&vec![Str::lit("--pager=")])?;
assert!(bt_opt_eq(&blank.pager, ""));
assert!(!should_page(&blank, tty));
let forced: Config = bt_parse_cfg(&vec![Str::lit("--pager="), Str::lit("--paging=always")])?;
assert!(!should_page(&forced, tty));
let default: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_is_none_str(&default.pager));
assert!(should_page(&default, tty));
let never: Config = bt_parse_cfg(&vec![Str::lit("--pager=less"), Str::lit("--paging=never")])?;
assert!(!should_page(&never, tty));
assert!(pager_is_blank(&Some(Str::new())) && pager_is_blank(&Some(Str::lit("   "))));
assert!(!pager_is_blank(&Some(Str::lit("less"))) && !pager_is_blank(&None));
}
{
let _layer_37 = rt::sys::env::Test::provide();

// BAT_PAGER="" is an instruction, not an absent default: PAGER never gets a say.
rt::sys::env::Test::set("BAT_PAGER", "");
rt::sys::env::Test::set("PAGER", "more");
let blank: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&blank.pager, ""));
assert!(!should_page(&blank, tty));
rt::sys::env::Test::unset("BAT_PAGER");
let fallback: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&fallback.pager, "more"));
assert!(should_page(&fallback, tty));
Ok(())
}
});
}

#[test]
fn pager_command_splits_on_ascii_whitespace_including_tabs() {
rt::testing::check(|| {
assert!(pager_is_blank(&Some(Str::lit("\t\r\n"))));
{
let _layer_38 = rt::sys::env::Test::provide();
let _layer_39 = rt::sys::SystemFs::provide();

rt::sys::env::Test::set("PATH", "/bin:/usr/bin");
assert!(matches!(pager_command(&Some(Str::lit("\t \r\n"))), None));
match pager_command(&Some(Str::lit(" \tsh\t-c\n echo \r"))) {
Some(cmd) => {
assert!((cmd.program == "/bin/sh" || cmd.program == "/usr/bin/sh"));
assert!(cmd.args.len() == 2 && cmd.args[0] == "-c" && cmd.args[1] == "echo");
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
}
});
}

#[test]
fn bat_language_sets_the_default_language_and_l_or_language_wins() {
rt::testing::check(|| {
{
let _layer_40 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BAT_LANGUAGE", "python");
let from_env: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(bt_opt_eq(&from_env.language, "python"));
let short: Config = bt_parse_cfg(&vec![Str::lit("-l"), Str::lit("rust"), Str::lit("-")])?;
assert!(bt_opt_eq(&short.language, "rust"));
let long: Config = bt_parse_cfg(&vec![Str::lit("--language=go"), Str::lit("-")])?;
assert!(bt_opt_eq(&long.language, "go"));
rt::sys::env::Test::set("BAT_LANGUAGE", "");
let empty: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(matches!(empty.language, None));
rt::sys::env::Test::unset("BAT_LANGUAGE");
let unset: Config = bt_parse_cfg(&vec![Str::lit("-")])?;
assert!(matches!(unset.language, None));
Ok(())
}
});
}

#[test]
fn flags_override_environment_defaults_read_first() {
rt::testing::check(|| {
{
let _layer_41 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BAT_THEME", "Nord");
rt::sys::env::Test::set("BAT_STYLE", "plain");
rt::sys::env::Test::set("BAT_TABS", "8");
let c: Config = bt_parse_cfg(&vec![Str::lit("--theme=Dracula"), Str::lit("--style=full"), Str::lit("--tabs=2")])?;
assert!(bt_opt_eq(&c.theme, "Dracula"));
assert!(c.style == style_full());
assert_eq!(c.tabs, 2);
Ok(())
}
});
}

#[test]
fn parse_lang_name_takes_canonical_names_and_aliases_rejecting_unknowns() {
rt::testing::check(|| {
assert!(parse_lang_name("rs")? == Lang::Rust);
assert!(parse_lang_name(" Rust ")? == Lang::Rust);
assert!(parse_lang_name("python3")? == Lang::Python);
assert!(parse_lang_name("c++")? == Lang::Cpp);
assert!(parse_lang_name("shell script")? == Lang::Shell);
assert!(parse_lang_name("gnumakefile")? == Lang::Makefile);
assert!(parse_lang_name("dotenv")? == Lang::Ini);
assert!(parse_lang_name("txt")? == Lang::Plaintext);
let bad: bool = match 'try_42: {
let _l: Lang = match parse_lang_name("klingon") { Ok(v) => v, Err(e) => break 'try_42 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::UnknownLang(..)) => true, Err(Fault::Usage(..)) => false, Err(Fault::UnknownTheme(..)) => false, };
assert!(bad);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Themes
// ---------------------------------------------------------------------------------------------
#[test]
fn all_twelve_built_in_themes_resolve_list_one_per_line() {
rt::testing::check(|| {
assert_eq!(THEMES.len() as u64, 12);
for spec in THEMES.iter() {
assert!(bt_theme_is(spec.name, spec.theme));
let p: ThemePalette = resolve_theme(&Some(Str::from(&*spec.name)))?;
assert!(p.tokens[2].ansi256 != 0);
assert!(p.tokens[20].ansi256 != 0);
assert!(p.ansi_only == (spec.theme == Theme::Ansi));
}
let list: Str = format_theme_list();
for spec in THEMES.iter() {
assert!(list.contains(spec.name));
}
assert!(list.starts_with("Monokai Extended\n"));
assert!(list.ends_with("1337"));
assert!(!list.contains("\n\n"));
Ok(())
});
}

#[test]
fn theme_aliases_map_to_their_built_in_ids() {
rt::testing::check(|| {
assert!(bt_theme_is("monokai", Theme::MonokaiExtended));
assert!(bt_theme_is("default", Theme::MonokaiExtended));
assert!(bt_theme_is("dark", Theme::MonokaiExtended));
assert!(bt_theme_is("LIGHT", Theme::GitHub));
assert!(bt_theme_is("Monokai Extended", Theme::MonokaiExtended));
assert!(bt_theme_is("monokai-extended", Theme::MonokaiExtended));
assert!(bt_theme_is("dracula", Theme::Dracula));
assert!(bt_theme_is("nord", Theme::Nord));
assert!(bt_theme_is("ansi", Theme::Ansi));
assert!(bt_theme_is("ansi16", Theme::Ansi));
assert!(bt_theme_is("1337", Theme::Leet));
assert!(bt_theme_is("leet", Theme::Leet));
assert!(bt_theme_is("tokyonight", Theme::TokyoNight));
assert!(bt_theme_is("Tokyo Night", Theme::TokyoNight));
assert!(bt_theme_is("one-half-dark", Theme::OneHalfDark));
assert!(bt_theme_is("one half light", Theme::OneHalfLight));
assert!(bt_theme_is("solarized", Theme::SolarizedDark));
assert!(bt_theme_is("solarized-light", Theme::SolarizedLight));
assert!(bt_theme_is("gruvbox", Theme::GruvboxDark));
assert!(bt_theme_is("github-light", Theme::GitHub));
assert!(!bt_theme_is("not-a-theme", Theme::Ansi));
Ok(())
});
}

#[test]
fn an_unknown_theme_fails_fault_unknowntheme() {
rt::testing::check(|| {
let bad: bool = match 'try_45: {
let _p: ThemePalette = match resolve_theme(&Some(Str::lit("solarized-midnight"))) { Ok(v) => v, Err(e) => break 'try_45 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::UnknownTheme(name)) => name == "solarized-midnight", Err(Fault::Usage(..)) => false, Err(Fault::UnknownLang(..)) => false, };
assert!(bad);
Ok(())
});
}

#[test]
fn push_sgr_token_emits_true_color_256_color_and_16_color_escapes() {
rt::testing::check(|| {
let mono: ThemePalette = resolve_theme(&Some(Str::lit("monokai")))?;
assert_eq!(&*bt_sgr(mono, TokenKind::Keyword, ColorDepth::Truecolor)?, "\x1b[0;38;2;249;38;114m");
assert_eq!(&*bt_sgr(mono, TokenKind::Control, ColorDepth::Truecolor)?, "\x1b[0;1;38;2;249;38;114m");
assert_eq!(&*bt_sgr(mono, TokenKind::Keyword, ColorDepth::C256)?, "\x1b[0;38;5;197m");
assert_eq!(&*bt_sgr(mono, TokenKind::Keyword, ColorDepth::C16)?, "\x1b[0;91m");
assert_eq!(&*bt_sgr(mono, TokenKind::Keyword, ColorDepth::Mono)?, "");
let mut mono_buf: Bytes = Bytes::new();
push_sgr_color(&mut mono_buf, mono.tokens[0], ColorDepth::Mono);
push_sgr_bg(&mut mono_buf, mono.highlight_bg, ColorDepth::Mono);
push_sgr_token_hl(&mut mono_buf, mono, mono.tokens[0], ColorDepth::Mono);
let mono_baked: ThemeSgr = bake_theme_sgr(mono, ColorDepth::Mono);
push_baked_token(&mut mono_buf, &mono_baked, TokenKind::Keyword);
push_baked_token_hl(&mut mono_buf, &mono_baked, TokenKind::Keyword);
assert_eq!(mono_buf.len() as u64, 0);
let ansi_theme: ThemePalette = resolve_theme(&Some(Str::lit("ansi")))?;
push_sgr_bg(&mut mono_buf, ansi_theme.highlight_bg, ColorDepth::Mono);
push_sgr_token_hl(&mut mono_buf, ansi_theme, ansi_theme.tokens[0], ColorDepth::Mono);
let ansi_baked: ThemeSgr = bake_theme_sgr(ansi_theme, ColorDepth::Mono);
push_baked_token(&mut mono_buf, &ansi_baked, TokenKind::Keyword);
push_baked_token_hl(&mut mono_buf, &ansi_baked, TokenKind::Keyword);
assert_eq!(mono_buf.len() as u64, 0);
assert_eq!(&*bt_sgr(ansi_theme, TokenKind::Keyword, ColorDepth::Truecolor)?, "\x1b[0;94m");
assert_eq!(&*bt_sgr(ansi_theme, TokenKind::Comment, ColorDepth::C16)?, "\x1b[0;3;90m");
assert_eq!(&*bt_sgr(ansi_theme, TokenKind::Plain, ColorDepth::C16)?, "\x1b[0;37m");
Ok(())
});
}

/// Check the entire baked sequence: reset, optional highlight, attributes, then foreground.
pub(crate) fn bt_valid_ansi16(run: &[u8], highlight: bool) -> bool {
if run.len() < 7 || !slice_starts_with(run, 0, "\x1b[0;") {
return false;
}
let mut at: u64 = 4;
while at < run.len() as u64 {
let first = at == 4;
let code = match rt::bytes::parse_u64(run, 10, &mut at) { Ok(v) => v, Err(_) => return false };
if at >= run.len() as u64 {
return false;
}
if run[at as usize] == b'm' {
if highlight && first {
return false;
}
return at + 1 == run.len() as u64 && ((code >= 30 && code <= 37) || (code >= 90 && code <= 97));
}
if run[at as usize] != b';' {
return false;
}
if first && highlight {
if code != 4 && !(code >= 40 && code <= 47) && !(code >= 100 && code <= 107) {
return false;
}
} else if code != 1 && code != 3 && code != 4 {
return false;
}
at += 1;
}
false
}

#[test]
fn all_ansi16_foreground_and_highlight_parameters_stay_in_their_own_sgr_banks() {
rt::testing::check(|| {
for spec in THEMES.iter() {
let palette = theme_palette(spec.theme);
let sgr = bake_theme_sgr(palette, ColorDepth::C16);
for k in 0..TOKEN_KIND_COUNT {
let fg = sgr.off[k as usize] as u64;
let hl = sgr.hl_off[k as usize] as u64;
assert!(bt_valid_ansi16(&sgr.bytes[fg as usize..(fg + sgr.len[k as usize] as u64) as usize], false));
assert!(bt_valid_ansi16(&sgr.hl_bytes[hl as usize..(hl + sgr.hl_len[k as usize] as u64) as usize], true));
}
for &c in [palette.gutter, palette.line_number, palette.header_label, palette.header_value, palette.git_add, palette.git_mod, palette.git_del].iter() {
let mut buf = Bytes::new();
push_sgr_token(&mut buf, c, ColorDepth::C16);
assert!(bt_valid_ansi16(&buf, false));
}
}
Ok(())
});
}

#[test]
fn the_baked_pools_hold_every_fully_styled_three_digit_rgb_escape() {
rt::testing::check(|| {
let mut palette = theme_palette(Theme::MonokaiExtended);
let color = ThemeColor { r: 255, g: 255, b: 255, ansi256: 231, flags: COLOR_BOLD | COLOR_ITALIC | COLOR_UNDERLINE };
for i in 0..TOKEN_KIND_COUNT {
palette.tokens[i as usize] = color;
}
palette.highlight_bg = ThemeColor { r: 100, g: 100, b: 100, ansi256: 241, flags: 0 };
let sgr = bake_theme_sgr(palette, ColorDepth::Truecolor);
let mut out = Bytes::new();
push_baked_token(&mut out, &sgr, TokenKind::Link);
assert_eq!(&*bytes_to_str(&out)?, "\x1b[0;1;3;4;38;2;255;255;255m");
let mut hl = Bytes::new();
push_baked_token_hl(&mut hl, &sgr, TokenKind::Link);
assert_eq!(&*bytes_to_str(&hl)?, "\x1b[0;48;2;100;100;100;1;3;4;38;2;255;255;255m");
Ok(())
});
}

#[test]
fn resolve_theme_defaults_to_monokai_and_trims_its_name() {
rt::testing::check(|| {
let none: Option<Str> = None;
let default_p: ThemePalette = resolve_theme(&none)?;
assert_eq!(default_p.tokens[token_kind_idx(TokenKind::Plain) as usize].ansi256, 255);
let trimmed: ThemePalette = resolve_theme(&Some(Str::lit("  Nord  ")))?;
assert_eq!(trimmed.tokens[token_kind_idx(TokenKind::Plain) as usize].ansi256, 253);
assert!(!trimmed.ansi_only);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------------------------
#[test]
fn special_basenames_are_recognized_without_an_extension() {
rt::testing::check(|| {
assert!(bt_lang("Dockerfile") == Lang::Dockerfile);
assert!(bt_lang("Dockerfile.prod") == Lang::Dockerfile);
assert!(bt_lang("/x/y/Makefile") == Lang::Makefile);
assert!(bt_lang("Cargo.lock") == Lang::Toml);
assert!(bt_lang("package.blood") == Lang::Blood);
assert!(bt_lang(".bashrc") == Lang::Shell);
assert!(bt_lang(".env") == Lang::Ini);
assert!(bt_lang("go.mod") == Lang::Go);
assert!(bt_lang("CMakeLists.txt") == Lang::Plaintext);
Ok(())
});
}

#[test]
fn all_twenty_four_registered_extensions_map_to_their_language() {
rt::testing::check(|| {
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
Ok(())
});
}

#[test]
fn every_listed_extension_and_canonical_name_resolves_back_to_its_language() {
rt::testing::check(|| {
for spec in LANGS.iter() {
assert!(parse_lang_name(spec.name)? == spec.lang);
let exts = spec.extensions;
let mut at: u64 = 0;
while at < exts.len() as u64 {
let end: u64 = rt::text::find_byte_in(exts, at, exts.len() as u64, b',');
let ext: Str = Str::from(&exts[at as usize..end as usize]);
assert!(parse_lang_name(&ext)? == spec.lang);
assert!(bt_lang_head(&rt::text(&[&"file.", &ext]), "#!/usr/bin/env node") == spec.lang);
at = end + 1;
}
}
assert!(bt_lang_head("file.python3", "#!/bin/sh") == Lang::Shell);
assert!(bt_lang_head("file.plaintext", "#!/bin/sh") == Lang::Plaintext);
assert!(bt_lang("Containerfile.release.rs") == Lang::Dockerfile);
assert!(bt_lang_head("script", "#!/usr/bin/env python3 node") == Lang::Python);
Ok(())
});
}

#[test]
fn shebangs_pick_the_interpreter_and_an_extension_wins_over_one() {
rt::testing::check(|| {
assert!(bt_lang_head("script", "#!/usr/bin/env sh -c 'node x'") == Lang::Shell);
assert!(bt_lang_head("script", "#!/usr/bin/env -S sh -c 'node x'") == Lang::Shell);
assert!(bt_lang_head("script", "#!/usr/bin/env -u NODE FOO=python /bin/zsh -c node") == Lang::Shell);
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
Ok(())
});
}

#[test]
fn first_line_heuristics_recognize_xml_html_diffs_and_json() {
rt::testing::check(|| {
assert!(bt_lang_head("stdin", "<?xml version=\"1.0\"?>") == Lang::Xml);
assert!(bt_lang_head("stdin", "<!DOCTYPE html>") == Lang::Html);
assert!(bt_lang_head("stdin", "  <html lang=\"en\">") == Lang::Html);
assert!(bt_lang_head("stdin", "diff --git a/x b/x") == Lang::Diff);
assert!(bt_lang_head("stdin", "--- a/x") == Lang::Diff);
assert!(bt_lang_head("stdin", "{\"a\":1}") == Lang::Json);
assert!(bt_lang_head("stdin", "[1,2]") == Lang::Json);
assert!(bt_lang_head("stdin", "[dependencies]") == Lang::Plaintext);
assert!(bt_lang_head("stdin", "plain words") == Lang::Plaintext);
Ok(())
});
}

#[test]
fn is_binary_chunk_sees_a_nul_only_inside_the_8_kib_probe_and_any_utf_16_bom() {
rt::testing::check(|| {
let tiny: Vec<u8> = vec![0x61, 0x00, 0x62];
assert!(is_binary_chunk(&tiny));
let at_zero: Vec<u8> = bt_ascii_nul_at(0);
let at_last: Vec<u8> = bt_ascii_nul_at(8191);
let at_probe: Vec<u8> = bt_ascii_nul_at(8192);
let at_tail: Vec<u8> = bt_ascii_nul_at(8999);
assert!(is_binary_chunk(&at_zero));
assert!(is_binary_chunk(&at_last));
assert!(!is_binary_chunk(&at_probe));
assert!(!is_binary_chunk(&at_tail));
let bom_le: Vec<u8> = vec![0xFF, 0xFE, 0x61];
let bom_be: Vec<u8> = vec![0xFE, 0xFF];
assert!(is_binary_chunk(&bom_le));
assert!(is_binary_chunk(&bom_be));
let clean: Vec<u8> = "hello, world\n".as_bytes().to_vec();
assert!(!is_binary_chunk(&clean));
let empty: Vec<u8> = Vec::new();
assert!(!is_binary_chunk(&empty));
Ok(())
});
}

#[test]
fn apply_hunk_span_marks_additions_and_a_deletion_above_line_one() {
rt::testing::check(|| {
let add: Vec<ChangeKind> = bt_changes(&[HunkSpan { old_count: 0, new_start: 1, new_count: 3 }]);
assert_eq!(add.len() as u64, 4);
assert!(add[0] == ChangeKind::None);
assert!(add[1] == ChangeKind::Added);
assert!(add[2] == ChangeKind::Added);
assert!(add[3] == ChangeKind::Added);
let above: Vec<ChangeKind> = bt_changes(&[HunkSpan { old_count: 2, new_start: 0, new_count: 0 }]);
assert_eq!(above.len() as u64, 2);
assert!(above[1] == ChangeKind::RemovedAbove);
Ok(())
});
}

#[test]
fn apply_hunk_span_marks_a_deletion_below_replacements_and_several_hunks() {
rt::testing::check(|| {
let below: Vec<ChangeKind> = bt_changes(&[HunkSpan { old_count: 1, new_start: 6, new_count: 0 }]);
assert_eq!(below.len() as u64, 7);
assert!(below[6] == ChangeKind::RemovedBelow);
let repl: Vec<ChangeKind> = bt_changes(&[HunkSpan { old_count: 2, new_start: 3, new_count: 2 }]);
assert_eq!(repl.len() as u64, 5);
assert!(repl[3] == ChangeKind::Modified);
assert!(repl[4] == ChangeKind::Modified);
let multi: Vec<ChangeKind> = bt_changes(&[HunkSpan { old_count: 1, new_start: 1, new_count: 1 }, HunkSpan { old_count: 1, new_start: 12, new_count: 2 }]);
assert_eq!(multi.len() as u64, 14);
assert!(multi[1] == ChangeKind::Modified);
assert!(multi[2] == ChangeKind::None);
assert!(multi[12] == ChangeKind::Modified);
assert!(multi[13] == ChangeKind::Modified);
Ok(())
});
}

#[test]
fn apply_hunk_span_validates_bounds_and_overflow_before_growing_the_gutter() {
rt::testing::check(|| {
let first = HunkSpan { old_count: 1, new_start: 1, new_count: 1 };
assert_eq!(bt_changes(&[first, HunkSpan { old_count: 1, new_start: GIT_LINE_LIMIT + 1, new_count: 1 }]).len() as u64, 0);
assert_eq!(bt_changes(&[first, HunkSpan { old_count: 1, new_start: GIT_LINE_LIMIT, new_count: 2 }]).len() as u64, 0);
assert_eq!(bt_changes(&[HunkSpan { old_count: 1, new_start: u64::MAX, new_count: 1 }]).len() as u64, 0);
assert_eq!(bt_changes(&[HunkSpan { old_count: 1, new_start: u64::MAX, new_count: 0 }]).len() as u64, 0);
assert_eq!(bt_changes(&[HunkSpan { old_count: 1, new_start: 2, new_count: u64::MAX }]).len() as u64, 0);
assert_eq!(bt_changes(&[HunkSpan { old_count: 1, new_start: 999_999_999, new_count: 1 }]).len() as u64, 0);
assert_eq!(bt_changes(&[HunkSpan { old_count: 0, new_start: 0, new_count: 1 }]).len() as u64, 0);
let mut changes: Vec<ChangeKind> = Vec::new();
assert!(apply_hunk_span(first, &mut changes));
assert!(!apply_hunk_span(HunkSpan { old_count: 1, new_start: GIT_LINE_LIMIT, new_count: 2 }, &mut changes));
assert_eq!(changes.len() as u64, 2);
assert!(apply_hunk_span(HunkSpan { old_count: 0, new_start: GIT_LINE_LIMIT, new_count: 0 }, &mut changes));
assert!(!apply_hunk_span(HunkSpan { old_count: 0, new_start: GIT_LINE_LIMIT + 1, new_count: 0 }, &mut changes));
assert_eq!(changes.len() as u64, 2);
Ok(())
});
}

#[test]
fn the_language_list_names_every_language_with_its_extensions() {
rt::testing::check(|| {
let list: Str = format_language_list();
assert!(list.contains("Plain Text:txt,text,log\n"));
assert!(list.contains("Rust:rs\n"));
assert!(list.contains("Shell Script:sh,bash,zsh,ksh,dash,fish\n"));
assert!(list.contains("Dockerfile:dockerfile,docker,containerfile\n"));
assert!(list.contains("INI:ini,conf,cfg,config,properties,dotenv,env\n"));
assert!(list.contains("C++:cpp,c++,cxx,cc,hpp,hxx,hh\n"));
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Renderer: sizes, stripping and passthrough
// ---------------------------------------------------------------------------------------------
#[test]
fn format_file_size_rounds_through_b_kb_mb_and_gb() {
rt::testing::check(|| {
assert_eq!(&*bt_size_str(0)?, "0 B");
assert_eq!(&*bt_size_str(61)?, "61 B");
assert_eq!(&*bt_size_str(999)?, "999 B");
assert_eq!(&*bt_size_str(1000)?, "1.0 KB");
assert_eq!(&*bt_size_str(1_048_576)?, "1048.6 KB");
assert_eq!(&*bt_size_str(1_500_000)?, "1.5 MB");
assert_eq!(&*bt_size_str(2_000_000_000)?, "2.0 GB");
assert_eq!(&*bt_size_str(1_049)?, "1.0 KB");
assert_eq!(&*bt_size_str(1_050)?, "1.1 KB");
assert_eq!(&*bt_size_str(u64::MAX)?, "18446744073.7 GB");
Ok(())
});
}

#[test]
fn strip_ansi_into_leaves_plain_text_and_removes_csi_and_osc_sequences() {
rt::testing::check(|| {
assert_eq!(&*bt_strip_str("plain text\n")?, "plain text\n");
assert_eq!(&*bt_strip_str("\x1b[1;31mred\x1b[0m")?, "red");
assert_eq!(&*bt_strip_str("\x1b]8;;http://x\x07link\x1b]8;;\x07")?, "link");
assert_eq!(&*bt_strip_str("a\x1b[0mb\x1b[0mc")?, "abc");
Ok(())
});
}

#[test]
fn stripping_escapes_cannot_splice_malformed_utf_8_into_a_c1_control() {
rt::testing::check(|| {
let mut clean = Bytes::new();
strip_ansi_into(b"\xc2\x1b[0m\x9b2J|\xc2\xc2\x9b0m\x1bc\x9d52", &mut clean);
assert!(&clean == b"\xef\xbf\xbd\x9b2J|\xef\xbf\xbd\x9d52");
let mut again = Bytes::new();
strip_ansi_into(&clean, &mut again);
assert!(&again == &clean);
Ok(())
});
}

#[test]
fn strip_ansi_removes_control_strings_charset_selection_and_truncated_escapes() {
rt::testing::check(|| {
assert_eq!(&*bt_strip_str("a\x1bPq\x07tail\x1b\\b\x1bXsos\x1b\\c\x1b^pm\x1b\\d\x1b_apc\x1b\\e")?, "abcde");
assert_eq!(&*bt_strip_str("a\x1b]0;title\x07b\x1b]0;title\x1b\\c")?, "abc");
assert_eq!(&*bt_strip_str("a\x1bc\x1b(0b\x1b☃\x1b[\x1b[31m!")?, "ab☃!");
assert_eq!(&*bt_strip_str("a\x1bPtail")?, "a");
assert_eq!(&*bt_strip_str("a\x1b_tail\x1b")?, "a");
assert_eq!(&*bt_strip_str("a\x1b")?, "a");
let mut opts = bt_opts(style_plain(), false, false, 80);
opts.strip_ansi = StripAnsiMode::Always;
assert_eq!(&*bt_render_str("a\x1bPpayload\nstill hidden\x1b\\b\n", opts)?, "a\nb\n");
Ok(())
});
}

#[test]
fn c1_only_input_uses_the_same_ansi_boundaries_for_stripping_and_retained_tab_stops() {
rt::testing::check(|| {
let controls = "\u{90}q\u{9c}\u{98}sos\u{9c}\u{9e}pm\u{9c}\u{9f}apc\u{9c}\u{9b}31m\u{9d}osc\u{9c}";
let mut opts = bt_opts(style_plain(), false, false, 80);
opts.strip_ansi = StripAnsiMode::Always;
assert_eq!(&*bt_render_str(&rt::text(&[&"Д", &controls, &"界\u{a0}🚀"]), opts)?, "Д界\u{a0}🚀");
opts.strip_ansi = StripAnsiMode::Never;
opts.tabs = 4;
assert_eq!(&*bt_render_str(&rt::text(&[&"ab", &controls, &"\tx\n"]), opts)?, &*rt::text(&[&"ab", &controls, &"  x\n"]));
Ok(())
});
}

#[test]
fn can_passthrough_needs_no_color_decoration_tabs_ranges_or_rewriting() {
rt::testing::check(|| {
let ranges: Vec<LineRange> = Vec::new();
let hl: Vec<LineRange> = Vec::new();
let mut base: RenderOpts = bt_opts(style_plain(), false, false, 80);
base.tabs = 0;
assert!(can_passthrough(base, &ranges, &hl));
let mut colored: RenderOpts = bt_opts(style_plain(), true, false, 80);
colored.tabs = 0;
assert!(!can_passthrough(colored, &ranges, &hl));
let mut decorated: RenderOpts = bt_opts(style_plain(), false, true, 80);
decorated.tabs = 0;
assert!(!can_passthrough(decorated, &ranges, &hl));
let mut shown: RenderOpts = bt_opts(style_plain(), false, false, 80);
shown.tabs = 0;
shown.show_all = true;
assert!(!can_passthrough(shown, &ranges, &hl));
let tabbed: RenderOpts = bt_opts(style_plain(), false, false, 80);
assert!(!can_passthrough(tabbed, &ranges, &hl));
let one: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
assert!(!can_passthrough(base, &one, &hl));
let mut stripped: RenderOpts = bt_opts(style_plain(), false, false, 80);
stripped.tabs = 0;
stripped.strip_ansi = StripAnsiMode::Always;
assert!(!can_passthrough(stripped, &ranges, &hl));
let mut rust_auto: RenderOpts = bt_opts(style_plain(), false, false, 80);
rust_auto.tabs = 0;
rust_auto.lang = Lang::Rust;
rust_auto.strip_ansi = StripAnsiMode::Auto;
assert!(!can_passthrough(rust_auto, &ranges, &hl));
assert_eq!(&*bt_render_str("\x1b[31mfn\x1b[0m\n", rust_auto)?, "fn\n");
let mut plain_auto: RenderOpts = bt_opts(style_plain(), false, false, 80);
plain_auto.tabs = 0;
plain_auto.strip_ansi = StripAnsiMode::Auto;
assert!(can_passthrough(plain_auto, &ranges, &hl));
Ok(())
});
}

#[test]
fn diff_ranges_widens_each_change_by_diff_context_and_clamps_at_eof() {
rt::testing::check(|| {
let changes: Vec<ChangeKind> = bt_changes(&[HunkSpan { old_count: 2, new_start: 3, new_count: 2 }, HunkSpan { old_count: 1, new_start: 5, new_count: 0 }, HunkSpan { old_count: 0, new_start: 12, new_count: 2 }]);
let one: Vec<LineRange> = diff_ranges(&changes, 1, 12);
assert_eq!(one.len() as u64, 2);
assert!(one[0].start == 2 && one[0].end == 6);
assert!(one[1].start == 11 && one[1].end == 12);
let two: Vec<LineRange> = diff_ranges(&changes, 2, 12);
assert_eq!(two.len() as u64, 2);
assert!(two[0].start == 1 && two[0].end == 7);
assert!(two[1].start == 10 && two[1].end == 12);
let empty: Vec<ChangeKind> = Vec::new();
assert_eq!(diff_ranges(&empty, 2, 12).len() as u64, 0);
// Extreme --diff-context values near u64::MAX must saturate cleanly, never trap integer_overflow.
let huge_max: Vec<LineRange> = diff_ranges(&changes, u64::MAX, 12);
assert!(huge_max.len() == 1 && huge_max[0].start == 1 && huge_max[0].end == 12);
let huge_edge: Vec<LineRange> = diff_ranges(&changes, u64::MAX - 3, 12);
assert!(huge_edge.len() == 1 && huge_edge[0].start == 1 && huge_edge[0].end == 12);
let huge_lines: Vec<LineRange> = diff_ranges(&changes, u64::MAX - 3, u64::MAX);
assert!(huge_lines.len() == 1 && huge_lines[0].start == 1 && huge_lines[0].end == u64::MAX);
Ok(())
});
}

#[test]
fn diff_rendering_suppresses_empty_frames_and_uses_only_marks_or_their_context() {
rt::testing::check(|| {
let mut opts = bt_opts(style_full(), false, true, 40);
opts.diff_only = true;
opts.file_index = 1;
let data = "first\nbefore\nchanged\nafter\nlast\n";
assert_eq!(&*bt_render_str(data, opts)?, "");
let clean: Vec<ChangeKind> = vec![ChangeKind::None, ChangeKind::None, ChangeKind::None];
assert_eq!(&*bt_render_full(data.as_bytes(), "clean", opts, &[], &[], &clean)?, "");
let marks: Vec<ChangeKind> = vec![ChangeKind::None, ChangeKind::None, ChangeKind::None, ChangeKind::Modified];
let framed = bt_render_full(data.as_bytes(), "file.txt", opts, &[], &[], &marks)?;
assert!(framed.contains("file.txt"));
assert!(framed.contains("changed"));
assert!(!framed.contains("before") && !framed.contains("after"));
opts.style = style_plain();
opts.deco_enabled = false;
opts.tabs = 0;
assert_eq!(&*bt_render_full(data.as_bytes(), "file.txt", opts, &[], &[], &marks)?, "changed\n");
opts.diff_context = 1;
assert_eq!(&*bt_render_full(data.as_bytes(), "file.txt", opts, &[], &[], &marks)?, "before\nchanged\nafter\n");
let ranges: Vec<LineRange> = vec![LineRange { start: 1, end: 2 }];
assert_eq!(&*bt_render_full(data.as_bytes(), "file.txt", opts, &ranges, &[], &marks)?, "before\n");
Ok(())
});
}

#[test]
fn explicit_line_ranges_intersect_the_diff_and_never_substitute_for_it() {
rt::testing::check(|| {
let mut opts = bt_opts(style_full(), true, true, 40);
opts.diff_only = true;
opts.diff_context = 2;
let changes = bt_changes(&[HunkSpan { old_count: 1, new_start: 10, new_count: 1 }]);
let data = rt::text::repeat("line\n", 12);
let early: Vec<LineRange> = vec![LineRange { start: 1, end: 2 }];
assert_eq!(&*bt_render_full(data.as_bytes(), "file.txt", opts, &early, &[], &changes)?, "");
let windows = diff_ranges(&changes, 2, 12);
assert!(!render_shown(1, &early, &windows, true));
assert!(!render_shown(10, &early, &windows, true));
assert!(render_shown(1, &early, &[], false));
assert!(render_shown(8, &[], &windows, true));
assert!(!render_shown(8, &[], &[], true));
Ok(())
});
}

#[test]
fn a_suppressed_diff_does_not_consume_a_file_separator() {
rt::testing::check(|| {
let (ok, bytes) = {
let _layer_54 = rt::sys::stdio::Capture::provide();
let _layer_55 = rt::sys::process::Test::provide();
let _layer_56 = rt::sys::signals::Test::provide();

let mut opts = bt_opts(style_plain(), false, true, 40);
opts.diff_only = true;
opts.style.header_filename = true;
let changes: Vec<ChangeKind> = vec![ChangeKind::None, ChangeKind::Modified];
let mut sink = sink_stdout();
let mut out = Bytes::new();
let sgr: ThemeSgr = ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 };
let mut scratch: Bytes = Bytes::new();
let mut spans: Vec<TokenSpan> = Vec::new();
let wrote = match 'try_53: {
if match render_bytes(b"unchanged\n", "clean.txt", opts, &sgr, &[], &[], &[], &mut out, &mut scratch, &mut spans, &mut sink) { Ok(v) => v, Err(e) => break 'try_53 Err(e) } {
opts.file_index += 1;
}
if match render_bytes(b"first\n", "dirty.txt", opts, &sgr, &[], &[], &changes, &mut out, &mut scratch, &mut spans, &mut sink) { Ok(v) => v, Err(e) => break 'try_53 Err(e) } {
opts.file_index += 1;
}
Ok(match render_bytes(b"second\n", "next.txt", opts, &sgr, &[], &[], &changes, &mut out, &mut scratch, &mut spans, &mut sink) { Ok(v) => v, Err(e) => break 'try_53 Err(e) })
} { Ok(v) => v, Err(SinkErr::Io | SinkErr::BrokenPipe | SinkErr::ProbeOverflow) => false, };
let closed = sink_close(sink);
(wrote && closed, rt::sys::stdio::Capture::stdout_bytes())
};
assert!(ok);
assert_eq!(&*bytes_to_str(&bytes)?, "File: dirty.txt\nfirst\n\nFile: next.txt\nsecond\n");
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Renderer: panels, headers and ranges
// ---------------------------------------------------------------------------------------------
#[test]
fn style_full_draws_the_grid_box_with_file_and_size_rows() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(style_full(), false, true, 40);
o.file_size = Some(12);
let text: Str = bt_render_str("hi\n", o)?;
let h5: Str = bt_rule(5)?;
let h34: Str = bt_rule(34)?;
assert!(text.starts_with(&*rt::text(&[&h5, &"┬", &h34, &"\n"])));
let m5: Str = bt_rule(5)?;
let m34: Str = bt_rule(34)?;
assert!(text.contains(&*rt::text(&[&m5, &"┼", &m34, &"\n"])));
let b5: Str = bt_rule(5)?;
let b34: Str = bt_rule(34)?;
assert!(text.ends_with(&*rt::text(&[&b5, &"┴", &b34, &"\n"])));
assert!(text.contains("File: t.txt\n"));
assert!(text.contains("Size: 12 B\n"));
assert!(text.contains("│ hi\n"));
Ok(())
});
}

#[test]
fn n_prints_numbers_only_plain_prints_bare_text() {
rt::testing::check(|| {
let numbered: RenderOpts = bt_opts(bt_numbers_style(), false, true, 80);
assert_eq!(&*bt_render_str("a\nb\n", numbered)?, "   1 a\n   2 b\n");
let bare: RenderOpts = bt_opts(style_plain(), false, true, 80);
assert_eq!(&*bt_render_str("just text\n", bare)?, "just text\n");
Ok(())
});
}

#[test]
fn grid_alone_draws_full_width_rules_and_rule_separates_files() {
rt::testing::check(|| {
let grid: RenderOpts = bt_opts(bt_grid_style(), false, true, 10);
let text: Str = bt_render_str("x\n", grid)?;
let top: Str = bt_rule(10)?;
let bottom: Str = bt_rule(10)?;
assert_eq!(&*text, &*rt::text(&[&top, &"\nx\n", &bottom, &"\n"]));
let mut ruled: RenderOpts = bt_opts(bt_rule_style(), false, true, 10);
ruled.file_index = 1;
let sep: Str = bt_rule(10)?;
assert_eq!(&*bt_render_str("x\n", ruled)?, &*rt::text(&[&sep, &"\nx\n"]));
Ok(())
});
}

#[test]
fn r_prints_a_single_range_and_two_ranges_keep_their_order() {
rt::testing::check(|| {
let o: RenderOpts = bt_opts(style_plain(), false, true, 80);
let one: Vec<LineRange> = vec![LineRange { start: 2, end: 3 }];
let none_r: Vec<LineRange> = Vec::new();
let none_c: Vec<ChangeKind> = Vec::new();
let src: Vec<u8> = "a\nb\nc\nd\n".as_bytes().to_vec();
let text: Str = bt_render_full(&src, "t.txt", o, &one, &none_r, &none_c)?;
assert_eq!(&*text, "b\nc\n");
let two: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }, LineRange { start: 4, end: 4 }];
let ordered: Str = bt_render_full(&src, "t.txt", o, &two, &none_r, &none_c)?;
assert!(ordered.starts_with("a\n"));
assert!(ordered.ends_with("d\n"));
assert!(!ordered.contains("b"));
Ok(())
});
}

#[test]
fn two_ranges_with_a_gap_print_the_8_snip_separator_and_snip_can_be_off() {
rt::testing::check(|| {
let o: RenderOpts = bt_opts(bt_snip_style(), false, true, 80);
let rs: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }, LineRange { start: 3, end: 3 }];
let none_h: Vec<LineRange> = Vec::new();
let none_c: Vec<ChangeKind> = Vec::new();
let src: Vec<u8> = "a\nb\nc\n".as_bytes().to_vec();
let text: Str = bt_render_full(&src, "t.txt", o, &rs, &none_h, &none_c)?;
assert!(text.starts_with("a\n"));
assert!(text.ends_with("c\n"));
assert!(text.contains("8<"));
assert!(!text.contains("b"));
let no_snip: RenderOpts = bt_opts(style_plain(), false, true, 80);
let plain_text: Str = bt_render_full(&src, "t.txt", no_snip, &rs, &none_h, &none_c)?;
assert_eq!(&*plain_text, "a\nc\n");
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Renderer: highlighting, show-all, tabs, wrapping and squeezing
// ---------------------------------------------------------------------------------------------
#[test]
fn h_paints_its_line_with_the_highlight_background_leaving_others_untouched() {
rt::testing::check(|| {
let o: RenderOpts = bt_opts(style_plain(), true, true, 40);
let ranges: Vec<LineRange> = Vec::new();
let hl: Vec<LineRange> = vec![LineRange { start: 2, end: 2 }];
let changes: Vec<ChangeKind> = Vec::new();
let src: Vec<u8> = "one\ntwo\n".as_bytes().to_vec();
let text: Str = bt_render_full(&src, "t.txt", o, &ranges, &hl, &changes)?;
assert!(text.starts_with("one\n"));
assert!(text.contains("\x1b[0;48;5;236;"));
assert!(text.contains("\x1b[48;5;236m"));
assert!(text.contains("two"));
assert!(text.contains("\x1b[0m\n"));
Ok(())
});
}

#[test]
fn h_under_the_ansi_theme_underlines_the_highlighted_line() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(style_plain(), true, true, 40);
o.palette = resolve_theme(&Some(Str::lit("ansi")))?;
o.color_depth = ColorDepth::C16;
let ranges: Vec<LineRange> = Vec::new();
let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
let changes: Vec<ChangeKind> = Vec::new();
let src: Vec<u8> = "hi\n".as_bytes().to_vec();
let text: Str = bt_render_full(&src, "t.txt", o, &ranges, &hl, &changes)?;
assert!(text.contains("\x1b[0;4;37m"));
assert!(text.contains("\x1b[4m"));
assert!(text.contains("hi"));
Ok(())
});
}

#[test]
fn a_shows_unicode_pictures_for_space_tab_cr_lf_and_nul() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(style_plain(), false, true, 80);
o.show_all = true;
assert_eq!(&*bt_render_str("a b\tc\r\n", o)?, "a·b↹c␍␊\n");
assert_eq!(&*bt_render_str("\tx\n", o)?, "├──┤x␊\n");
assert_eq!(&*bt_render_str("x\0y\n", o)?, "x␀y␊\n");
let mut caret: RenderOpts = bt_opts(style_plain(), false, true, 80);
caret.show_all = true;
caret.show_all_notation = ShowAllNotation::Caret;
assert_eq!(&*bt_render_str("x\0y\n", caret)?, "x^@y^J\n");
assert_eq!(&*bt_render_str("a\rb\n", caret)?, "a^Mb^J\n");
assert_eq!(&*bt_render_str("a b\tc\r\n", caret)?, "a·b↹c^M^J\n");
Ok(())
});
}

#[test]
fn a_escapes_c1_controls_and_invalid_utf_8_bytes_in_both_notations() {
rt::testing::check(|| {
let mut uni = bt_opts(style_plain(), false, true, 80);
uni.show_all = true;
let mut caret = bt_opts(style_plain(), false, true, 80);
caret.show_all = true;
caret.show_all_notation = ShowAllNotation::Caret;
let c1: &[u8] = b"\xc2\x80\xc2\x85\xc2\x9b\xc2\x9f\n";
assert_eq!(&*bt_render_data(c1, "t.bin", uni)?, "\\u{80}\\u{85}\\u{9b}\\u{9f}\u{240a}\n");
assert_eq!(&*bt_render_data(c1, "t.bin", caret)?, "\\u{80}\\u{85}\\u{9b}\\u{9f}^J\n");
let bad: &[u8] = b"\x80\x9b\xff\xc0\xaf\xed\xa0\x80\xc3";
let want_bad = "\\x80\\x9B\\xFF\\xC0\\xAF\\xED\\xA0\\x80\\xC3";
assert_eq!(&*bt_render_data(bad, "t.bin", uni)?, AsRef::<str>::as_ref(&want_bad));
assert_eq!(&*bt_render_data(bad, "t.bin", caret)?, AsRef::<str>::as_ref(&want_bad));
// A truncated lead byte does not swallow a following valid scalar or C1 control.
assert_eq!(&*bt_render_data(b"\xc3a\xc2\xc2\x9b", "t.bin", uni)?, "\\xC3a\\xC2\\u{9b}");
assert_eq!(&*bt_render_data(b"\xc1\xf5\xe0\x80\xaf", "t.bin", caret)?, "\\xC1\\xF5\\xE0\\x80\\xAF");
// Valid non-C1 UTF-8 scalars (NBSP, Latin, CJK, emoji, U+FFFD) stay intact.
let valid = "\u{a0}\u{e9}\u{65e5}\u{1f680}\u{fffd}";
assert_eq!(&*bt_render_str(valid, uni)?, AsRef::<str>::as_ref(&valid));
assert_eq!(&*bt_render_str(valid, caret)?, AsRef::<str>::as_ref(&valid));
Ok(())
});
}

#[test]
fn a_keeps_wrapping_tab_stops_padding_and_colored_spans_aligned_for_c1_and_invalid_bytes() {
rt::testing::check(|| {
let mut w6 = bt_opts(style_plain(), false, true, 6);
w6.show_all = true;
w6.wrap = WrapMode::Character;
assert_eq!(&*bt_render_data(b"a\xc2\x9bx\n", "t.bin", w6)?, "a\n\\u{9b}\nx\u{240a}\n");
assert_eq!(&*bt_render_data(b"a\x80xy\n", "t.bin", w6)?, "a\\x80x\ny\u{240a}\n");
w6.show_all_notation = ShowAllNotation::Caret;
assert_eq!(&*bt_render_data(b"a\xc2\x9bx\n", "t.bin", w6)?, "a\n\\u{9b}\nx^J\n");
assert_eq!(&*bt_render_data(b"a\x80xy\n", "t.bin", w6)?, "a\\x80x\ny^J\n");
// A 6-column C1 escape on a 4-column row stays intact and still advances.
let mut w4 = bt_opts(style_plain(), false, true, 4);
w4.show_all = true;
w4.wrap = WrapMode::Character;
assert_eq!(&*bt_render_data(b"\xc2\x80x\n", "t.bin", w4)?, "\\u{80}\nx\u{240a}\n");
// Tab stops advance by 6 for C1 (2 cols left) and 4 for an invalid byte (4 cols left).
let mut tabs = bt_opts(style_plain(), false, true, 80);
tabs.show_all = true;
tabs.tabs = 4;
assert_eq!(&*bt_render_data(b"\xc2\x80\tx", "t.bin", tabs)?, "\\u{80}\u{251c}\u{2524}x");
assert_eq!(&*bt_render_data(b"\x80\tx", "t.bin", tabs)?, "\\x80\u{251c}\u{2500}\u{2500}\u{2524}x");
// Highlight padding measures the escaped display widths (6 and 4 of 10 columns).
let mut hl_opts = bt_opts(style_plain(), true, true, 10);
hl_opts.show_all = true;
let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
let p_c1 = bt_render_full(b"\xc2\x9b\n", "t.bin", hl_opts, &[], &hl, &[])?;
assert_eq!(&*bt_strip_str(&p_c1)?, "\\u{9b}    \u{240a}\n");
let p_bad = bt_render_full(b"\xff\n", "t.bin", hl_opts, &[], &hl, &[])?;
assert_eq!(&*bt_strip_str(&p_bad)?, "\\xFF      \u{240a}\n");
// A byte-oriented backslash escape span does not split a C1 control or valid scalar.
let mut md = bt_opts(style_plain(), true, true, 80);
md.show_all = true;
md.lang = Lang::Markdown;
md.strip_ansi = StripAnsiMode::Never;
let md_out = bt_render_data(b"\\\xc2\x9b\\\xc3\xa9\n", "t.md", md)?;
assert_eq!(&*bt_strip_str(&md_out)?, "\\\\u{9b}\\\u{e9}\u{240a}\n");
Ok(())
});
}

#[test]
fn colored_single_scalar_spans_keep_multi_byte_utf_8_scalars_whole_across_lexers() {
rt::testing::check(|| {
let cases: Vec<(Lang, Str, Str)> = vec![(Lang::Markdown, Str::lit("t.md"), Str::lit("\\\u{e9}\\\u{65e5}\tx\n")), (Lang::C, Str::lit("t.c"), Str::lit("\"\\\u{e9}\\\u{65e5}\tx\"\n")), (Lang::Python, Str::lit("t.py"), Str::lit("\"\\\u{e9}\\\u{65e5}\tx\"\n")), (Lang::Python, Str::lit("t.py"), Str::lit("\"\"\"\\\u{e9}\\\u{65e5}\tx\"\"\"\n")), (Lang::Shell, Str::lit("t.sh"), Str::lit("\"\\\u{e9}\\\u{65e5}\tx\"\n")), (Lang::Shell, Str::lit("t.sh"), Str::lit("echo \\\u{e9}\\\u{65e5}\tx\n")), (Lang::Sql, Str::lit("t.sql"), Str::lit("E'\\\u{e9}\\\u{65e5}\tx'\n")), (Lang::JavaScript, Str::lit("t.js"), Str::lit("`\\\u{e9}\\\u{65e5}\tx`\n")), (Lang::Json, Str::lit("t.json"), Str::lit("\"\\\u{e9}\\\u{65e5}\tx\"\n")), (Lang::Makefile, Str::lit("Makefile"), Str::lit("X = $\u{e9}\tx\n")), (Lang::Xml, Str::lit("t.xml"), Str::lit("</\u{e9}>\tx\n")), (Lang::Html, Str::lit("t.html"), Str::lit("</\u{e9}>\tx\n"))];
for (lang, name, src) in cases.iter() {
for &show_all in [false, true].iter() {
for &tabs in [0u64, 4u64].iter() {
let mut col = bt_opts(style_plain(), true, true, 80);
col.lang = *lang;
col.show_all = show_all;
col.tabs = tabs;
let mut plain = bt_opts(style_plain(), false, true, 80);
plain.lang = *lang;
plain.show_all = show_all;
plain.tabs = tabs;
// `bt_render_data` fails `Malformed` if an ANSI SGR sequence splits a UTF-8 scalar.
let colored = bt_render_data(src.as_bytes(), name, col)?;
let uncolored = bt_render_data(src.as_bytes(), name, plain)?;
assert_eq!(&*bt_strip_str(&colored)?, &*uncolored);
}
}
}
// Truncated/invalid byte after backslash stays a single escaped byte under `-A`.
let mut bad = bt_opts(style_plain(), true, true, 80);
bad.lang = Lang::C;
bad.show_all = true;
let bad_out = bt_render_data(b"\"\\\xc3a\"\n", "t.c", bad)?;
assert_eq!(&*bt_strip_str(&bad_out)?, "\"\\\\xC3a\"\u{240a}\n");
Ok(())
});
}

#[test]
fn a_disables_ansi_stripping_under_auto_and_always_modes() {
rt::testing::check(|| {
let sample = "a\u{85}b\x1b[31mfn\n";
let want_uni = "a\\u{85}b\u{241b}[31mfn\u{240a}\n";
let want_caret = "a\\u{85}b^[[31mfn^J\n";
let mut opts = bt_opts(style_plain(), false, true, 80);
opts.lang = Lang::Rust;
opts.strip_ansi = StripAnsiMode::Auto;
assert_eq!(&*bt_render_str(sample, opts)?, "abfn\n");
opts.show_all = true;
assert_eq!(&*bt_render_str(sample, opts)?, AsRef::<str>::as_ref(&want_uni));
opts.show_all_notation = ShowAllNotation::Caret;
assert_eq!(&*bt_render_str(sample, opts)?, AsRef::<str>::as_ref(&want_caret));
opts.show_all_notation = ShowAllNotation::Unicode;
opts.strip_ansi = StripAnsiMode::Always;
assert_eq!(&*bt_render_str(sample, opts)?, AsRef::<str>::as_ref(&want_uni));
opts.lang = Lang::Plaintext;
assert_eq!(&*bt_render_str(sample, opts)?, AsRef::<str>::as_ref(&want_uni));
let mut colored = bt_opts(style_plain(), true, true, 80);
colored.lang = Lang::Rust;
colored.strip_ansi = StripAnsiMode::Auto;
colored.show_all = true;
assert_eq!(&*bt_strip_str(&bt_render_str(sample, colored)?)?, AsRef::<str>::as_ref(&want_uni));
{
let _layer_60 = rt::sys::SystemFs::provide();
let _layer_61 = rt::sys::env::Empty::provide();
let _layer_62 = rt::sys::SystemProcess::provide();
let _layer_63 = rt::sys::signals::Live::provide();
let _layer_64 = rt::sys::tty::Live::provide();
let _layer_65 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bbat-show-all-strip")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let path = rt::text(&[&rt::TempDir::path(td), &"/sample.rs"]);
rt::sys::write_text(&path, sample)?;
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-A"), Str::lit("--color=never")], path.clone())?, AsRef::<str>::as_ref(&want_uni));
let always = bt_run_file(false, &mut vec![Str::lit("-A"), Str::lit("--color=never"), Str::lit("--strip-ansi=always")], path)?;
assert_eq!(&*always, AsRef::<str>::as_ref(&want_uni));
Ok(())
}
});
}

#[test]
fn retained_csi_and_osc_are_indivisible_zero_width_runs_for_tabs_wrapping_and_padding() {
rt::testing::check(|| {
let mut opts = bt_opts(style_plain(), false, true, 4);
opts.strip_ansi = StripAnsiMode::Never;
opts.tabs = 4;
let red = "\x1b[31mfn\x1b[0m";
assert_eq!(&*bt_render_str(&rt::text(&[&red, &"\tx\n"]), opts)?, &*rt::text(&[&red, &"  x\n"]));
let link = "\x1b]8;;https://example.org\x07ab\x1b]8;;\x1b\\";
assert_eq!(&*bt_render_str(&rt::text(&[&link, &"\tx\n"]), opts)?, &*rt::text(&[&link, &"  x\n"]));
opts.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str(&rt::text(&[&red, &"\tx\n"]), opts)?, &*rt::text(&[&red, &"  \nx\n"]));
assert_eq!(&*bt_render_str(&rt::text(&[&"12", &link, &"x\n"]), opts)?, &*rt::text(&[&"12", &link, &"\nx\n"]));
opts.color_enabled = true;
opts.lang = Lang::Rust;
assert_eq!(&*bt_strip_str(&bt_render_str(&rt::text(&[&red, &"\tx\n"]), opts)?)?, "fn  \nx\n");
let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
let padded = bt_render_full(rt::text(&[&red, &"\n"]).as_bytes(), "t.rs", opts, &[], &hl, &[])?;
assert_eq!(&*bt_strip_str(&padded)?, "fn  \n");
Ok(())
});
}

#[test]
fn colored_spans_share_tab_stops_with_plain_output_and_show_all() {
rt::testing::check(|| {
let mut opts = bt_opts(style_plain(), true, false, 80);
opts.lang = Lang::Rust;
opts.tabs = 4;
let raw = bt_render_str("fn\tx\n", opts)?;
assert!(raw.contains("\x1b["));
assert_eq!(&*bt_strip_str(&raw)?, "fn  x\n");
opts.color_enabled = false;
assert_eq!(&*bt_render_str("fn\tx\n", opts)?, "fn  x\n");
opts.color_enabled = true;
assert_eq!(&*bt_strip_str(&bt_render_str("fn\t日\tx\n", opts)?)?, "fn  日  x\n");
opts.show_all = true;
assert_eq!(&*bt_strip_str(&bt_render_str("fn\tx\n", opts)?)?, "fn├┤x␊\n");
opts.color_enabled = false;
assert_eq!(&*bt_render_str("fn\tx\n", opts)?, "fn├┤x␊\n");
Ok(())
});
}

#[test]
fn tabs_expands_to_the_requested_tab_stops() {
rt::testing::check(|| {
let four: RenderOpts = bt_opts(style_plain(), false, true, 80);
assert_eq!(&*bt_render_str("a\tb\n", four)?, "a   b\n");
let mut eight: RenderOpts = bt_opts(style_plain(), false, true, 80);
eight.tabs = 8;
assert_eq!(&*bt_render_str("a\tb\n", eight)?, "a       b\n");
assert_eq!(&*bt_render_str("ab\tc\n", eight)?, "ab      c\n");
Ok(())
});
}

#[test]
fn tabs_0_measures_a_passed_through_tab_at_8_column_terminal_stops() {
rt::testing::check(|| {
// Without --tabs the raw tab goes to the terminal, which stops every 8 columns; measuring it
// as 4 would both under-wrap here and over-pad a highlighted row below.
let mut raw: RenderOpts = bt_opts(style_plain(), false, true, 8);
raw.tabs = 0;
raw.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("12\tX\n", raw)?, "12\t\nX\n");
let mut four: RenderOpts = bt_opts(style_plain(), false, true, 8);
four.tabs = 4;
four.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("12\tX\n", four)?, "12  X\n");
// -A keeps its own 4-column default: the notation, not the terminal, decides the stop.
let mut shown: RenderOpts = bt_opts(style_plain(), false, true, 8);
shown.tabs = 0;
shown.show_all = true;
assert_eq!(&*bt_render_str("12\tX\n", shown)?, "12├┤X␊\n");
// A decorated row's raw tab stops count from the printed row's start, panel included:
// "   1 " is 5 columns, so the tab after "a" reaches column 8 and adds 2, not 3.
let mut numbered: RenderOpts = bt_opts(bt_numbers_style(), true, true, 20);
numbered.tabs = 0;
let ranges: Vec<LineRange> = Vec::new();
let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
let changes: Vec<ChangeKind> = Vec::new();
let src: Vec<u8> = "a\tb\n".as_bytes().to_vec();
let padded: Str = bt_render_full(&src, "t.txt", numbered, &ranges, &hl, &changes)?;
let pad: Str = rt::text::repeat(" ", 11);
assert!(padded.ends_with(&*rt::text(&[&"b\x1b[48;5;236m", &pad, &"\x1b[0m\n"])));
// Grid without numbers/changes draws no left gutter (width >= 12 keeps geom.grid true),
// so raw tabs still start at column 0: "1234567\tX" is 9 cols (fits in 12 without wrap),
// and "a\tb" is 9 cols (pads 3 spaces in 12, not 5).
let mut grid_wrap: RenderOpts = bt_opts(bt_grid_style(), false, true, 12);
grid_wrap.tabs = 0;
grid_wrap.wrap = WrapMode::Character;
let grid_wrapped: Str = bt_render_str("1234567\tX\n", grid_wrap)?;
assert!(grid_wrapped.contains("1234567\tX\n"));
let mut grid_hl: RenderOpts = bt_opts(bt_grid_style(), true, true, 12);
grid_hl.tabs = 0;
let grid_padded: Str = bt_render_full(&src, "t.txt", grid_hl, &ranges, &hl, &changes)?;
assert!(grid_padded.contains("b\x1b[48;5;236m   \x1b[0m\n"));
// Numbers + grid adds the 2-column "│ " bar (5 + 2 = 7 cols): "a" lands at col 7, then
// "\t" starts at col 8 (adv 8 -> col 16) + "b" = 10 content cols in 13 -> 3 spaces pad.
let mut ng_style: StyleFlags = style_plain();
ng_style.numbers = true;
ng_style.grid = true;
let mut ng_hl: RenderOpts = bt_opts(ng_style, true, true, 20);
ng_hl.tabs = 0;
let ng_padded: Str = bt_render_full(&src, "t.txt", ng_hl, &ranges, &hl, &changes)?;
assert!(ng_padded.contains("b\x1b[48;5;236m   \x1b[0m\n"));
Ok(())
});
}

#[test]
fn wrap_character_splits_a_long_line_and_blanks_the_continuation_panel() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(bt_numbers_style(), false, true, 20);
o.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("01234567890123456789\n", o)?, "   1 012345678901234\n     56789\n");
let never: RenderOpts = bt_opts(bt_numbers_style(), false, true, 20);
assert_eq!(&*bt_render_str("01234567890123456789\n", never)?, "   1 01234567890123456789\n");
Ok(())
});
}

#[test]
fn an_osc_payload_on_a_skipped_line_cannot_start_a_rust_comment() {
rt::testing::check(|| {
let mut opts = bt_opts(style_plain(), true, false, 80);
opts.tabs = 0;
opts.lang = Lang::Rust;
opts.strip_ansi = StripAnsiMode::Auto;
let data = "\x1b]0;/*\x07\nfn\n";
let tail = bt_render_full(data.as_bytes(), "x.rs", opts, &[LineRange { start: 2, end: 2 }], &[], &[])?;
let keyword = bt_sgr(opts.palette, TokenKind::Keyword, opts.color_depth)?;
assert_eq!(&*tail, &*rt::text(&[&keyword, &"fn\x1b[0m\n"]));
assert!(bt_render_str(data, opts)?.ends_with(&*tail));
Ok(())
});
}

#[test]
fn a_skipped_shell_heredoc_terminator_is_stripped_and_cr_trimmed_before_matching() {
rt::testing::check(|| {
let mut opts = bt_opts(bt_numbers_style(), true, true, 80);
opts.lang = Lang::Shell;
opts.strip_ansi = StripAnsiMode::Always;
let data = "cat <<EOF\r\nbody\r\n\x1b[31mEOF\x1b[0m\r\necho\r\n";
let full = bt_render_str(data, opts)?;
let tail = bt_render_full(data.as_bytes(), "x.sh", opts, &[LineRange { start: 4, end: 4 }], &[], &[])?;
let command = bt_sgr(opts.palette, TokenKind::Keyword, opts.color_depth)?;
assert!(tail.contains(&*rt::text(&[&command, &"echo"])));
assert!(full.ends_with(&*tail));
let gap = bt_render_full(data.as_bytes(), "x.sh", opts, &[LineRange { start: 1, end: 1 }, LineRange { start: 4, end: 4 }], &[], &[])?;
assert!(gap.ends_with(&*tail));
let cr = bt_render_full(b"cat <<EOF\r\nEOF\r\necho\r\n", "x.sh", opts, &[LineRange { start: 3, end: 3 }], &[], &[])?;
assert!(cr.contains(&*rt::text(&[&command, &"echo"])));
Ok(())
});
}

#[test]
fn five_digit_numbers_share_one_grid_edge_with_rules_and_wrapped_rows() {
rt::testing::check(|| {
let mut style = bt_numbers_style();
style.grid = true;
let mut opts = bt_opts(style, false, true, 12);
opts.wrap = WrapMode::Character;
let data = rt::str_concat(&rt::text::repeat("\n", 9_998), "x\n12345");
let rows = bt_render_full(data.as_bytes(), "t", opts, &[LineRange { start: 9_999, end: 0 }], &[], &[])?;
assert_eq!(&*rows, "──────┬─────\n 9999 │ x\n10000 │ 1234\n      │ 5\n──────┴─────\n");
Ok(())
});
}

#[test]
fn a_range_starting_inside_a_makefile_define_keeps_the_string_color() {
rt::testing::check(|| {
let mut opts = bt_opts(style_plain(), true, false, 80);
opts.lang = Lang::Makefile;
let body = bt_render_full(b"define MSG\nhello\nendef\n", "Makefile", opts, &[LineRange { start: 2, end: 2 }], &[], &[])?;
let color = bt_sgr(opts.palette, TokenKind::StringLit, opts.color_depth)?;
assert_eq!(&*body, &*rt::text(&[&color, &"hello\x1b[0m\n"]));
Ok(())
});
}

#[test]
fn r_inside_a_continued_makefile_rule_treats_include_as_a_prerequisite() {
rt::testing::check(|| {
{
let _layer_66 = rt::sys::env::Empty::provide();

let cfg = bt_parse_cfg(&vec![Str::lit("-r"), Str::lit("2")])?;
let mut opts = bt_opts(style_plain(), true, false, 80);
opts.lang = Lang::Makefile;
let data = *b"all: foo.o \\\ninclude\n";
let row = bt_render_full(&data, "Makefile", opts, &cfg.ranges, &[], &[])?;
assert_eq!(&*row, "include\n");
assert!(bt_render_data(&data, "Makefile", opts)?.ends_with(&*row));
Ok(())
}
});
}

#[test]
fn a_wrapped_colored_line_resets_ansi_before_each_newline() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(bt_numbers_style(), true, true, 20);
o.wrap = WrapMode::Character;
let text: Str = bt_render_str("01234567890123456789\n", o)?;
assert!(text.contains("\x1b[0m\n"));
assert!(text.contains("56789\x1b[0m\n"));
assert!(!text.contains("0123456789\n"));
Ok(())
});
}

#[test]
fn a_wrapped_highlighted_span_closes_before_the_break_and_reopens_after_the_panel() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(bt_numbers_style(), true, true, 24);
o.lang = Lang::Rust;
o.wrap = WrapMode::Character;
let text: Str = bt_render_str("let s = \"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\";\n", o)?;
assert!(bt_sgr_lines_reset(&text));
// The row ends with a reset, then the continuation panel, then the string's own SGR again.
assert!(text.contains("\x1b[0m\n     \x1b["));
Ok(())
});
}

#[test]
fn wrap_auto_wraps_only_on_a_terminal_character_wraps_a_styled_row_never_never() {
rt::testing::check(|| {
let mut auto_pipe: RenderOpts = bt_opts(bt_numbers_style(), false, true, 20);
auto_pipe.wrap = WrapMode::Auto;
assert_eq!(&*bt_render_str("01234567890123456789\n", auto_pipe)?, "   1 01234567890123456789\n");
let mut auto_tty: RenderOpts = bt_opts(bt_numbers_style(), false, true, 20);
auto_tty.wrap = WrapMode::Auto;
auto_tty.is_tty = true;
assert_eq!(&*bt_render_str("01234567890123456789\n", auto_tty)?, "   1 012345678901234\n     56789\n");
let mut chars: RenderOpts = bt_opts(bt_numbers_style(), false, true, 20);
chars.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("01234567890123456789\n", chars)?, "   1 012345678901234\n     56789\n");
Ok(())
});
}

#[test]
fn a_character_wrap_needs_a_row_of_its_own_an_auto_wrap_needs_decorations() {
rt::testing::check(|| {
// `bat 0.27.0`: `-p`, a pipe and `--decorations=never` leave no row of the renderer's own, so
// an explicit character wrap passes the bytes through and the input still streams untouched.
let mut plain: RenderOpts = bt_opts(style_plain(), false, false, 10);
plain.tabs = 0;
plain.wrap = WrapMode::Character;
let ranges: Vec<LineRange> = Vec::new();
let hl: Vec<LineRange> = Vec::new();
assert!(can_passthrough(plain, &ranges, &hl));
assert_eq!(&*bt_render_str("0123456789abc\n", plain)?, "0123456789abc\n");
// Color gives the row its own escapes, so the same explicit wrap now breaks it.
let mut colors: RenderOpts = bt_opts(style_plain(), true, false, 10);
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
let mut auto: RenderOpts = bt_opts(style_plain(), false, false, 10);
auto.wrap = WrapMode::Auto;
auto.is_tty = true;
assert_eq!(&*bt_render_str("0123456789abc\n", auto)?, "0123456789abc\n");
// A plain pipe that carries a grid wraps on the grid alone.
let mut gridded: RenderOpts = bt_opts(bt_grid_style(), false, true, 12);
gridded.wrap = WrapMode::Auto;
let rule: Str = bt_rule(12)?;
assert_eq!(&*bt_render_str("0123456789abc\n", gridded)?, &*rt::text(&[&rule, &"\n0123456789ab\nc\n", &rule, &"\n"]));
// A colored undecorated wrap keeps every row SGR-balanced and draws no gutter.
let rows: Str = bt_render_str("let s = \"AAAAAAAA\";\n", colors)?;
assert!(!rows.contains("│"));
assert!(bt_sgr_lines_reset(&rows));
assert_eq!(&*bt_strip_str(&rows)?, "let s = \"A\nAAAAAAA\";\n");
Ok(())
});
}

#[test]
fn a_highlighted_line_pads_only_its_last_physical_row_out_to_the_content_width() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(bt_numbers_style(), true, true, 20);
o.wrap = WrapMode::Character;
let hl: Vec<LineRange> = vec![LineRange { start: 1, end: 1 }];
let ranges: Vec<LineRange> = Vec::new();
let changes: Vec<ChangeKind> = Vec::new();
let src: Vec<u8> = "01234567890123456789\n".as_bytes().to_vec();
let text: Str = bt_render_full(&src, "t.txt", o, &ranges, &hl, &changes)?;
assert!(text.contains("\x1b[0;48;5;236;"));
assert!(text.contains("012345678901234\x1b[0m\n     \x1b[0;48;5;236;"));
assert!(text.ends_with("56789\x1b[48;5;236m          \x1b[0m\n"));
Ok(())
});
}

#[test]
fn decorated_output_drops_the_cr_of_crlf_plain_pass_through_keeps_every_byte() {
rt::testing::check(|| {
let deco: RenderOpts = bt_opts(bt_numbers_style(), false, true, 40);
assert_eq!(&*bt_render_str("a\r\nb\r\n", deco)?, "   1 a\n   2 b\n");
let mut raw: RenderOpts = bt_opts(style_plain(), false, false, 40);
raw.tabs = 0;
assert_eq!(&*bt_render_str("a\r\nb\r\n", raw)?, "a\r\nb\r\n");
let plain_deco: RenderOpts = bt_opts(style_plain(), false, true, 40);
assert_eq!(&*bt_render_str("a\r\nb\r\n", plain_deco)?, "a\r\nb\r\n");
let mut shown: RenderOpts = bt_opts(style_plain(), false, true, 40);
shown.show_all = true;
assert_eq!(&*bt_render_str("a\r\n", shown)?, "a␍␊\n");
Ok(())
});
}

#[test]
fn crlf_lexes_like_lf_in_heredocs_make_rules_c_strings_and_yaml_block_scalars() {
rt::testing::check(|| {
// The lexer never sees the carriage return: it is half of one line ending, and a heredoc
// terminator, a trailing backslash continuation or a `|` header would each miss with it.
let mut shell: RenderOpts = bt_opts(bt_numbers_style(), true, true, 80);
shell.lang = Lang::Shell;
assert_eq!(&*bt_render_str("cat <<EOF\r\nbody\r\nEOF\r\necho hi\r\n", shell)?, &*bt_render_str("cat <<EOF\nbody\nEOF\necho hi\n", shell)?);
let mut make: RenderOpts = bt_opts(bt_numbers_style(), true, true, 80);
make.lang = Lang::Makefile;
assert_eq!(&*bt_render_str("all: foo.o \\\r\ninclude\r\n", make)?, &*bt_render_str("all: foo.o \\\ninclude\n", make)?);
let mut c: RenderOpts = bt_opts(bt_numbers_style(), true, true, 80);
c.lang = Lang::C;
assert_eq!(&*bt_render_str("#define X \"abc\\\r\ndef\"\r\n", c)?, &*bt_render_str("#define X \"abc\\\ndef\"\n", c)?);
let mut yaml: RenderOpts = bt_opts(bt_numbers_style(), true, true, 80);
yaml.lang = Lang::Yaml;
assert_eq!(&*bt_render_str("key: |\r\n  one\r\n  two\r\nnext: 1\r\n", yaml)?, &*bt_render_str("key: |\n  one\n  two\nnext: 1\n", yaml)?);
// A colored pipe keeps every raw CR byte but lexes the row exactly as it would with LF.
let mut pipe: RenderOpts = bt_opts(style_plain(), true, false, 80);
pipe.tabs = 0;
pipe.lang = Lang::Shell;
let lf: Str = bt_render_str("cat <<EOF\nbody\nEOF\necho hi\n", pipe)?;
let crlf: Str = bt_render_str("cat <<EOF\r\nbody\r\nEOF\r\necho hi\r\n", pipe)?;
assert!(crlf != lf);
assert_eq!(&*rt::text::replace(&crlf, "\r", ""), &*lf);
// A skipped row still advances the shared state through the same trimmed bytes.
let ranges: Vec<LineRange> = vec![LineRange { start: 4, end: 4 }];
let none: Vec<LineRange> = Vec::new();
let changes: Vec<ChangeKind> = Vec::new();
let body: Vec<u8> = "cat <<EOF\r\nbody\r\nEOF\r\necho hi\r\n".as_bytes().to_vec();
let only: Str = bt_render_full(&body, "s.sh", pipe, &ranges, &none, &changes)?;
let keyword: Str = bt_sgr(pipe.palette, TokenKind::Keyword, pipe.color_depth)?;
assert!(only.contains(&*rt::text(&[&keyword, &"echo"])));
assert_eq!(&*bt_strip_str(&only)?, "echo hi\r\n");
Ok(())
});
}

#[test]
fn style_plain_keeps_an_unterminated_last_line_a_decorated_style_terminates_it() {
rt::testing::check(|| {
let plain: RenderOpts = bt_opts(style_plain(), false, true, 40);
assert_eq!(&*bt_render_str("no-newline", plain)?, "no-newline");
let numbered: RenderOpts = bt_opts(bt_numbers_style(), false, true, 40);
assert_eq!(&*bt_render_str("no-newline", numbered)?, "   1 no-newline\n");
let snipped: RenderOpts = bt_opts(bt_snip_style(), false, true, 40);
assert_eq!(&*bt_render_str("no-newline", snipped)?, "no-newline\n");
assert_eq!(&*bt_render_str("with-newline\n", plain)?, "with-newline\n");
Ok(())
});
}

#[test]
fn squeeze_blank_collapses_blank_runs_to_the_squeeze_limit() {
rt::testing::check(|| {
let mut one: RenderOpts = bt_opts(style_plain(), false, true, 80);
one.squeeze_blank = true;
assert_eq!(&*bt_render_str("a\n\n\n\nb\n", one)?, "a\n\nb\n");
let mut two: RenderOpts = bt_opts(style_plain(), false, true, 80);
two.squeeze_blank = true;
two.squeeze_limit = 2;
assert_eq!(&*bt_render_str("a\n\n\n\nb\n", two)?, "a\n\n\nb\n");
let off: RenderOpts = bt_opts(style_plain(), false, true, 80);
assert_eq!(&*bt_render_str("a\n\n\n\nb\n", off)?, "a\n\n\n\nb\n");
Ok(())
});
}

#[test]
fn strip_ansi_always_removes_color_a_normal_file_keeps_with_never() {
rt::testing::check(|| {
let mut strip: RenderOpts = bt_opts(style_plain(), false, true, 80);
strip.strip_ansi = StripAnsiMode::Always;
assert_eq!(&*bt_render_str("\x1b[31mred\x1b[0m\n", strip)?, "red\n");
let keep: RenderOpts = bt_opts(style_plain(), false, true, 80);
assert!(keep.strip_ansi == StripAnsiMode::Never);
assert_eq!(&*bt_render_str("\x1b[31mred\x1b[0m\n", keep)?, "\x1b[31mred\x1b[0m\n");
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Renderer: binary, empty, and byte identity
// ---------------------------------------------------------------------------------------------
#[test]
fn a_binary_file_gets_a_binary_header_a_warning_without_one_and_a_overrides() {
rt::testing::check(|| {
let cell: Vec<u8> = vec![0x41, 0x00, 0x42];
let headed: RenderOpts = bt_opts(style_default(), false, true, 20);
let text: Str = bt_render_data(&cell, "b.bin", headed)?;
assert!(text.contains("File: b.bin   <BINARY>\n"));
assert!(text.contains("┬"));
assert!(text.contains("┴"));
assert!(!text.contains("AB"));
assert!(!text.contains("<EMPTY>"));
let warned: RenderOpts = bt_opts(style_plain(), false, true, 20);
let warning: Str = bt_render_data(&cell, "b.bin", warned)?;
assert!(warning.contains("[hbat warning]"));
assert!(!warning.contains("\x1b"));
let colored = bt_opts(style_plain(), true, true, 20);
let yellow = bt_render_data(&cell, "b.bin", colored)?;
assert!(yellow.starts_with("\x1b[33m[hbat warning]\x1b[0m: "));
assert!(warning.contains("Binary content from file 'b.bin'"));
let mut shown: RenderOpts = bt_opts(style_plain(), false, true, 20);
shown.show_all = true;
// `--style=plain` copies the input's own line endings, so the unterminated last line stays so.
assert_eq!(&*bt_render_data(&cell, "b.bin", shown)?, "A␀B");
Ok(())
});
}

#[test]
fn an_empty_file_shows_empty_with_a_header_and_nothing_without_one() {
rt::testing::check(|| {
let headed: RenderOpts = bt_opts(style_default(), false, true, 20);
let tagged: Str = bt_render_str("", headed)?;
assert!(tagged.contains("File: t.txt   <EMPTY>\n"));
let bare: RenderOpts = bt_opts(style_plain(), false, true, 20);
assert_eq!(&*bt_render_str("", bare)?, "");
let mut quiet: RenderOpts = bt_opts(style_plain(), false, false, 20);
quiet.tabs = 0;
assert_eq!(&*bt_render_str("", quiet)?, "");
let grid: RenderOpts = bt_opts(bt_grid_style(), false, true, 20);
assert_eq!(&*bt_render_str("", grid)?, "");
let mut grid_num_style: StyleFlags = bt_grid_style();
grid_num_style.numbers = true;
assert_eq!(&*bt_render_str("", bt_opts(grid_num_style, false, true, 20))?, "");
let mut grid_rule_style: StyleFlags = bt_grid_style();
grid_rule_style.rule = true;
let mut grid_next: RenderOpts = bt_opts(grid_rule_style, false, true, 20);
grid_next.file_index = 1;
assert_eq!(&*bt_render_str("", grid_next)?, "");
Ok(())
});
}

#[test]
fn colored_size_header_resets_label_attributes_and_sets_bold_explicitly() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(style_full(), true, true, 40);
o.file_size = Some(12);
let def_out: Str = bt_render_str("hi\n", o)?;
assert!(def_out.contains("Size: \x1b[0;1;38;5;255m12 B\x1b[0m\n"));
assert!(bt_sgr_lines_reset(&def_out));
let mut italic_label: RenderOpts = bt_opts(style_full(), true, true, 40);
italic_label.file_size = Some(12);
italic_label.palette.header_label.flags = COLOR_ITALIC;
let iso_out: Str = bt_render_str("hi\n", italic_label)?;
assert!(iso_out.contains("Size: \x1b[0;1;38;5;255m12 B\x1b[0m\n"));
assert!(bt_sgr_lines_reset(&iso_out));
Ok(())
});
}

#[test]
fn color_always_plain_colors_rust_but_strips_back_to_the_same_bytes() {
rt::testing::check(|| {
let src_text: Str = Str::lit("fn main() {\n    let x = 1;\n}\n");
let src: Vec<u8> = src_text.clone().as_bytes().to_vec();
let mut o: RenderOpts = bt_opts(style_plain(), true, false, 80);
o.lang = Lang::Rust;
o.strip_ansi = StripAnsiMode::Auto;
let text: Str = bt_render_data(&src, "x.rs", o)?;
assert!(text.contains("\x1b["));
let text_bytes: Vec<u8> = text.clone().as_bytes().to_vec();
assert!(!(&text_bytes == &src));
let mut clean: Bytes = Bytes::new();
strip_ansi_into(&text_bytes, &mut clean);
assert!(&clean == &src);
assert_eq!(&*bytes_to_str(&clean)?, &*src_text);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// End-to-end exec_words
// ---------------------------------------------------------------------------------------------
#[test]
fn exec_words_h_l_and_list_themes_write_their_full_reports() {
rt::testing::check(|| {
{
let _layer_67 = rt::sys::SystemFs::provide();
let _layer_68 = rt::sys::SystemEnv::provide();
let _layer_69 = rt::sys::SystemProcess::provide();
let _layer_70 = rt::sys::signals::Live::provide();
let _layer_71 = rt::sys::tty::Live::provide();
let _layer_72 = rt::sys::stdio::Capture::provide();

assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, concat!("hbat ", env!("CARGO_PKG_VERSION"), "\n"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
let help: Str = rt::sys::stdio::Capture::stdout_text()?;
assert!(help.contains("Usage: hbat [OPTIONS] [FILE]..."));
assert!(help.contains("--show-all"));
assert!(help.contains("-l, --language <LANG>"));
assert!(help.contains("\n  -S, --chop-long-lines               Do not wrap long lines\n"));
assert!(help.contains("\n\nEnvironment:\n  NO_COLOR, CLICOLOR=0, TERM=dumb"));
assert!(help.contains("FORCE_COLOR, CLICOLOR_FORCE"));
assert!(help.contains("BAT_LANGUAGE"));
assert!(help.contains("Plain style; twice also disables paging"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-L")]), 0);
let langs: Str = rt::sys::stdio::Capture::stdout_text()?;
assert!(langs.contains("Rust:rs\n"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--list-themes")]), 0);
let themes: Str = format_theme_list();
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&themes, &"\n"]));
Ok(())
}
});
}

#[test]
fn exec_words_plain_color_never_copies_a_file_byte_for_byte() {
rt::testing::check(|| {
{
let _layer_73 = rt::sys::SystemFs::provide();
let _layer_74 = rt::sys::SystemEnv::provide();
let _layer_75 = rt::sys::SystemProcess::provide();
let _layer_76 = rt::sys::signals::Live::provide();
let _layer_77 = rt::sys::tty::Live::provide();
let _layer_78 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-cli-plain")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let p: Str = rt::text(&[&root, &"/sample.txt"]);
let content: Str = Str::lit("alpha\nbeta\n");
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
assert_eq!(exec_words(&vec![Str::lit("--plain"), Str::lit("--color=never"), p]), 0);
let got: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let want: Vec<u8> = content.as_bytes().to_vec();
assert!(&got == &want);
Ok(())
}
});
}

#[test]
fn exec_words_color_always_plain_colors_a_rust_file_but_preserves_its_bytes() {
rt::testing::check(|| {
{
let _layer_79 = rt::sys::SystemFs::provide();
let _layer_80 = rt::sys::SystemEnv::provide();
let _layer_81 = rt::sys::SystemProcess::provide();
let _layer_82 = rt::sys::signals::Live::provide();
let _layer_83 = rt::sys::tty::Live::provide();
let _layer_84 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-cli-color")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let p: Str = rt::text(&[&root, &"/sample.rs"]);
let content: Str = Str::lit("fn main() {\n    let x = 1;\n}\n");
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
assert_eq!(exec_words(&vec![Str::lit("--color=always"), Str::lit("--plain"), p]), 0);
let got: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let want: Vec<u8> = content.as_bytes().to_vec();
assert!(!(&got == &want));
let mut clean: Bytes = Bytes::new();
strip_ansi_into(&got, &mut clean);
assert!(&clean == &want);
assert_eq!(&*bytes_to_str(&clean)?, "fn main() {\n    let x = 1;\n}\n");
Ok(())
}
});
}

#[test]
fn exec_words_exits_1_for_a_missing_file_and_0_when_stdout_closes_early() {
rt::testing::check(|| {
{
let _layer_87 = rt::sys::SystemFs::provide();
let _layer_88 = rt::sys::SystemEnv::provide();
let _layer_89 = rt::sys::SystemProcess::provide();
let _layer_90 = rt::sys::signals::Live::provide();
let _layer_91 = rt::sys::tty::Live::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-cli-io")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let p: Str = rt::text(&[&root, &"/sample.txt"]);
rt::sys::fs::write(&p.clone(), &"hello\n".as_bytes().to_vec())?;
let missing: Str = rt::text(&[&root, &"/not-here.txt"]);
{
let _layer_85 = rt::sys::stdio::Null::provide();

assert_eq!(exec_words(&vec![missing.clone()]), 1);
assert_eq!(exec_words(&vec![p.clone()]), 0);
}
{
let _layer_86 = rt::sys::stdio::BrokenPipe::provide();

assert_eq!(exec_words(&vec![p.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
Ok(())
}
}
});
}

// ---------------------------------------------------------------------------------------------
// End-to-end piped (non-TTY) decorations
// ---------------------------------------------------------------------------------------------
/// Runs `bbat` with `flags` plus `path`, stdout simulated as a terminal or a pipe, and returns
/// everything written; a non-zero exit is a test failure.
pub(crate) fn bt_run_file(stdout_tty: bool, flags: &mut Vec<Str>, path: Str) -> Result<Str, Malformed> {
flags.push(path);
rt::sys::stdio::Capture::set_tty(stdout_tty);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(flags), 0);
rt::sys::stdio::Capture::stdout_text()
}

#[test]
fn automatic_color_honors_terminal_and_environment_defaults_explicit_flags_win() {
rt::testing::check(|| {
{
let _layer_92 = rt::sys::SystemFs::provide();
let _layer_93 = rt::sys::env::Test::provide();
let _layer_94 = rt::sys::SystemProcess::provide();
let _layer_95 = rt::sys::signals::Live::provide();
let _layer_96 = rt::sys::tty::Live::provide();
let _layer_97 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bbat-color")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let path = rt::text(&[&rt::TempDir::path(td), &"/sample.rs"]);
let plain = "let x = 1;\n";
rt::sys::write_text(&path, plain)?;
rt::sys::env::Test::set("TERM", "xterm-256color");
let colored = bt_run_file(true, &mut vec![Str::lit("-pp")], path.clone())?;
assert!(colored.contains("\x1b["));
rt::sys::env::Test::set("TERM", "dumb");
assert_eq!(&*bt_run_file(true, &mut vec![Str::lit("-pp")], path.clone())?, AsRef::<str>::as_ref(&plain));
rt::sys::env::Test::set("TERM", "xterm-256color");
rt::sys::env::Test::set("CLICOLOR", "0");
assert_eq!(&*bt_run_file(true, &mut vec![Str::lit("-pp")], path.clone())?, AsRef::<str>::as_ref(&plain));
rt::sys::env::Test::set("FORCE_COLOR", "1");
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-pp")], path.clone())?, &*colored);
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-pp"), Str::lit("--color=never")], path.clone())?, AsRef::<str>::as_ref(&plain));
rt::sys::env::Test::set("FORCE_COLOR", "0");
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-pp")], path.clone())?, AsRef::<str>::as_ref(&plain));
rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-pp")], path.clone())?, &*colored);
rt::sys::env::Test::set("NO_COLOR", "1");
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-pp")], path.clone())?, AsRef::<str>::as_ref(&plain));
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-pp"), Str::lit("--color=always")], path)?, &*colored);
Ok(())
}
});
}

#[test]
fn auto_stripping_keeps_an_otherwise_raw_pipe_byte_for_byte_before_detection() {
rt::testing::check(|| {
{
let _layer_98 = rt::sys::SystemFs::provide();
let _layer_99 = rt::sys::env::Empty::provide();
let _layer_100 = rt::sys::SystemProcess::provide();
let _layer_101 = rt::sys::signals::Live::provide();
let _layer_102 = rt::sys::tty::Live::provide();
let _layer_103 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bbat-raw")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let path = rt::text(&[&rt::TempDir::path(td), &"/sample.rs"]);
let escaped = "\x1b[31mfn\x1b[0m\n";
rt::sys::write_text(&path, escaped)?;
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("--color=never"), Str::lit("--strip-ansi=auto")], path.clone())?, AsRef::<str>::as_ref(&escaped));
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("--color=never"), Str::lit("--strip-ansi=always")], path.clone())?, "fn\n");
Ok(())
}
});
}

#[test]
fn bat_language_overrides_file_detection_and_a_flag_overrides_even_an_invalid_default() {
rt::testing::check(|| {
{
let _layer_104 = rt::sys::SystemFs::provide();
let _layer_105 = rt::sys::env::Test::provide();
let _layer_106 = rt::sys::SystemProcess::provide();
let _layer_107 = rt::sys::signals::Live::provide();
let _layer_108 = rt::sys::tty::Live::provide();
let _layer_109 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bbat-lang")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let path = rt::text(&[&rt::TempDir::path(td), &"/sample.rs"]);
rt::sys::write_text(&path, "let x = 1;\n")?;
let detected = bt_run_file(false, &mut vec![Str::lit("--color=always"), Str::lit("-pp")], path.clone())?;
rt::sys::env::Test::set("BAT_LANGUAGE", "txt");
let plain = bt_run_file(false, &mut vec![Str::lit("--color=always"), Str::lit("-pp")], path.clone())?;
assert!(plain != detected);
assert_eq!(&*plain, &*bt_run_file(false, &mut vec![Str::lit("--color=always"), Str::lit("-pp"), Str::lit("-ltxt")], path.clone())?);
rt::sys::env::Test::set("BAT_LANGUAGE", "not-a-language");
assert_eq!(&*detected, &*bt_run_file(false, &mut vec![Str::lit("--color=always"), Str::lit("-pp"), Str::lit("--language=rust")], path)?);
Ok(())
}
});
}

#[test]
fn piped_stdout_matches_bat_bare_style_and_p_stay_raw_n_and_number_number() {
rt::testing::check(|| {
{
let _layer_110 = rt::sys::SystemFs::provide();
let _layer_111 = rt::sys::env::Empty::provide();
let _layer_112 = rt::sys::SystemProcess::provide();
let _layer_113 = rt::sys::signals::Live::provide();
let _layer_114 = rt::sys::tty::Live::provide();
let _layer_115 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-pipe-deco")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let p: Str = rt::text(&[&rt::TempDir::path(td), &"/sample.txt"]);
let content: Str = Str::lit("alpha\nbeta\n");
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
let numbered: Str = Str::lit("   1 alpha\n   2 beta\n");
// `bat file | cat` prints raw bytes; so does every explicit --style, because only the
// `-n`/`--number` alias forces bat's printer on when stdout is a pipe.
let mut bare: Vec<Str> = Vec::new();
assert_eq!(&*bt_run_file(false, &mut bare, p.clone())?, &*content);
let mut style_numbers: Vec<Str> = vec![Str::lit("--style=numbers")];
let mut style_full: Vec<Str> = vec![Str::lit("--style=full")];
let mut style_default: Vec<Str> = vec![Str::lit("--style=default")];
let mut style_auto: Vec<Str> = vec![Str::lit("--style=auto")];
let mut style_plain: Vec<Str> = vec![Str::lit("--style=plain")];
let mut style_grid: Vec<Str> = vec![Str::lit("--style=grid")];
assert_eq!(&*bt_run_file(false, &mut style_numbers, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut style_full, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut style_default, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut style_auto, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut style_plain, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut style_grid, p.clone())?, &*content);
let mut plain: Vec<Str> = vec![Str::lit("-p")];
let mut plain_twice: Vec<Str> = vec![Str::lit("-pp")];
let mut long_plain: Vec<Str> = vec![Str::lit("--plain")];
assert_eq!(&*bt_run_file(false, &mut plain, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut plain_twice, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut long_plain, p.clone())?, &*content);
// `-p` after `-n` clears the number flag; `-n` after `-p` wins, exactly as in bat.
let mut numbers_then_plain: Vec<Str> = vec![Str::lit("-n"), Str::lit("-p")];
assert_eq!(&*bt_run_file(false, &mut numbers_then_plain, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("-n")], p.clone())?, &*numbered);
assert_eq!(&*bt_run_file(false, &mut vec![Str::lit("--number")], p.clone())?, &*numbered);
let mut plain_then_numbers: Vec<Str> = vec![Str::lit("-p"), Str::lit("-n")];
assert_eq!(&*bt_run_file(false, &mut plain_then_numbers, p.clone())?, &*numbered);
// `-n` also beats a later --style, so the pipe keeps its numbers.
let mut numbers_then_style: Vec<Str> = vec![Str::lit("-n"), Str::lit("--style=full")];
assert_eq!(&*bt_run_file(false, &mut numbers_then_style, p.clone())?, &*numbered);
Ok(())
}
});
}

#[test]
fn piped_decorations_overrides_the_style_never_wins_over_n_always_decorates() {
rt::testing::check(|| {
{
let _layer_116 = rt::sys::SystemFs::provide();
let _layer_117 = rt::sys::env::Empty::provide();
let _layer_118 = rt::sys::SystemProcess::provide();
let _layer_119 = rt::sys::signals::Live::provide();
let _layer_120 = rt::sys::tty::Live::provide();
let _layer_121 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-pipe-deco-when")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let p: Str = rt::text(&[&rt::TempDir::path(td), &"/sample.txt"]);
let content: Str = Str::lit("alpha\nbeta\n");
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
let mut never_bare: Vec<Str> = vec![Str::lit("--decorations=never")];
let mut never_numbers: Vec<Str> = vec![Str::lit("-n"), Str::lit("--decorations=never")];
let mut never_style: Vec<Str> = vec![Str::lit("--style=numbers"), Str::lit("--decorations=never")];
assert_eq!(&*bt_run_file(false, &mut never_bare, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut never_numbers, p.clone())?, &*content);
assert_eq!(&*bt_run_file(false, &mut never_style, p.clone())?, &*content);
let mut always_numbers: Vec<Str> = vec![Str::lit("-n"), Str::lit("--decorations=always")];
assert_eq!(&*bt_run_file(false, &mut always_numbers, p.clone())?, "   1 alpha\n   2 beta\n");
// The default style's grid, header and change column still appear when forced on a pipe.
let mut always: Vec<Str> = vec![Str::lit("--decorations=always")];
let text: Str = bt_run_file(false, &mut always, p.clone())?;
assert!(text.contains("File: "));
assert!(text.contains("│ alpha\n"));
assert!(text.contains("│ beta\n"));
Ok(())
}
});
}

#[test]
fn a_terminal_still_decorates_by_default_and_keeps_style_and_p_unchanged() {
rt::testing::check(|| {
{
let _layer_122 = rt::sys::SystemFs::provide();
let _layer_123 = rt::sys::env::Empty::provide();
let _layer_124 = rt::sys::SystemProcess::provide();
let _layer_125 = rt::sys::signals::Live::provide();
let _layer_126 = rt::sys::tty::Live::provide();
let _layer_127 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-tty-deco")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let p: Str = rt::text(&[&rt::TempDir::path(td), &"/sample.txt"]);
let content: Str = Str::lit("alpha\nbeta\n");
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
let numbered: Str = Str::lit("   1 alpha\n   2 beta\n");
let mut bare: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never")];
let decorated: Str = bt_run_file(true, &mut bare, p.clone())?;
assert!(decorated.contains("File: "));
assert!(decorated.contains("│ alpha\n"));
let mut plain: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("-p")];
assert_eq!(&*bt_run_file(true, &mut plain, p.clone())?, &*content);
let mut numbers: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("-n")];
assert_eq!(&*bt_run_file(true, &mut numbers, p.clone())?, &*numbered);
let mut style_numbers: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--style=numbers")];
assert_eq!(&*bt_run_file(true, &mut style_numbers, p.clone())?, &*numbered);
Ok(())
}
});
}

#[test]
fn tty_p_and_pp_copy_a_long_line_without_auto_wrapping() {
rt::testing::check(|| {
{
let _layer_129 = rt::sys::SystemFs::provide();
let _layer_130 = rt::sys::env::Empty::provide();
let _layer_131 = rt::sys::SystemProcess::provide();
let _layer_132 = rt::sys::signals::Live::provide();
let _layer_133 = rt::sys::tty::Live::provide();
let _layer_134 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-tty-plain-wrap")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let p: Str = rt::text(&[&rt::TempDir::path(td), &"/long.txt"]);
let mut raw: Bytes = Bytes::with_capacity(320);
let mut i: u64 = 0;
while i < 300 {
rt::push_byte(&mut raw, b'x');
i += 1;
}
rt::push_byte(&mut raw, b'\n');
let content: Str = bytes_to_str(&raw)?;
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
// Plain styles keep the input's own line endings on a terminal: no hard wrap at the width.
let mut plain: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("-p")];
assert_eq!(&*bt_run_file(true, &mut plain, p.clone())?, &*content);
let mut plain_twice: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("-pp")];
assert_eq!(&*bt_run_file(true, &mut plain_twice, p.clone())?, &*content);
let mut long_plain: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--plain")];
assert_eq!(&*bt_run_file(true, &mut long_plain, p.clone())?, &*content);
// The same line with numbers does wrap at the forced width, so the checks above really
// prove plain decoration is off rather than a width that never overflows.
let mut decorated: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--terminal-width=80"), Str::lit("--style=numbers")];
let wrapped: Str = bt_run_file(true, &mut decorated, p.clone())?;
let rows: Vec<Str> = rt::text::split(&wrapped, "\n");
assert!(rows.len() > 2);
Ok(())
}
});
}

#[test]
fn a_piped_p_wrap_character_passes_through_and_color_always_wraps_it() {
rt::testing::check(|| {
{
let _layer_135 = rt::sys::SystemFs::provide();
let _layer_136 = rt::sys::env::Empty::provide();
let _layer_137 = rt::sys::SystemProcess::provide();
let _layer_138 = rt::sys::signals::Live::provide();
let _layer_139 = rt::sys::tty::Live::provide();
let _layer_140 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bbat-pipe-char-wrap")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let p = rt::text(&[&rt::TempDir::path(td), &"/sample.txt"]);
rt::sys::write_text(&p, "0123456789abc\n")?;
// `bat 0.27.0`: -p with --color=never leaves no row of the renderer's own, so the pipe gets
// its bytes back untouched even under an explicit character wrap.
let mut chars: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("-p"), Str::lit("--wrap=character"), Str::lit("--terminal-width=10")];
assert_eq!(&*bt_run_file(false, &mut chars, p.clone())?, "0123456789abc\n");
// Color gives the row its own escapes, so the same wrap does break it at the width.
let mut styled: Vec<Str> = vec![Str::lit("--color=always"), Str::lit("--style=plain"), Str::lit("--wrap=character"), Str::lit("--terminal-width=10")];
assert_eq!(&*bt_run_file(false, &mut styled, p.clone())?, "0123456789\nabc\n");
let mut plain: Vec<Str> = vec![Str::lit("--color=never"), Str::lit("-p")];
assert_eq!(&*bt_run_file(false, &mut plain, p.clone())?, "0123456789abc\n");
Ok(())
}
});
}

#[test]
fn bat_style_numbers_stays_raw_on_a_pipe_while_n_still_numbers_it() {
rt::testing::check(|| {
{
let _layer_141 = rt::sys::SystemFs::provide();
let _layer_142 = rt::sys::env::Test::provide();
let _layer_143 = rt::sys::SystemProcess::provide();
let _layer_144 = rt::sys::signals::Live::provide();
let _layer_145 = rt::sys::tty::Live::provide();
let _layer_146 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-pipe-bat-style")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let p: Str = rt::text(&[&rt::TempDir::path(td), &"/sample.txt"]);
let content: Str = Str::lit("alpha\nbeta\n");
rt::sys::fs::write(&p.clone(), &content.clone().as_bytes().to_vec())?;
let numbered: Str = Str::lit("   1 alpha\n   2 beta\n");
rt::sys::env::Test::set("BAT_STYLE", "numbers");
let mut bare: Vec<Str> = Vec::new();
assert_eq!(&*bt_run_file(false, &mut bare, p.clone())?, &*content);
rt::sys::env::Test::set("BAT_STYLE", "full");
let mut numbers: Vec<Str> = vec![Str::lit("-n")];
assert_eq!(&*bt_run_file(false, &mut numbers, p.clone())?, &*numbered);
let mut bare_full: Vec<Str> = Vec::new();
assert_eq!(&*bt_run_file(false, &mut bare_full, p.clone())?, &*content);
Ok(())
}
});
}

// ---------------------------------------------------------------------------------------------
// Regressions: bounds, display-cell wrapping, valid UTF-8 under -A, and linear wrap spans
// ---------------------------------------------------------------------------------------------
#[test]
fn terminal_width_rejects_i64_min_overflow_zero_and_oversized_values_cleanly() {
rt::testing::check(|| {
{
let _layer_147 = rt::sys::env::Empty::provide();

assert!(bt_rejects(&vec![Str::lit("--terminal-width=-9223372036854775808")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=+9223372036854775808")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=+99999999999999999999")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=99999999999999999999")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=18446744073709551615")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=0")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=65536")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=+65536")]));
assert!(bt_rejects(&vec![Str::lit("--terminal-width=-65536")]));
let max_w: Config = bt_parse_cfg(&vec![Str::lit("--terminal-width=65535")])?;
assert!(bt_opt_u64_eq(max_w.terminal_width, 65535) && max_w.terminal_width_delta == 0);
let rel_zero: Config = bt_parse_cfg(&vec![Str::lit("--terminal-width=-0")])?;
assert_eq!(rel_zero.terminal_width_delta, 0);
assert_eq!(adjust_width(80, i64::MIN), 0);
assert_eq!(adjust_width(80, i64::MAX), MAX_TERMINAL_WIDTH);
assert_eq!(clamp_width(999_999), MAX_TERMINAL_WIDTH);
Ok(())
}
});
}

#[test]
fn tabs_and_bat_tabs_reject_huge_or_invalid_values_without_oom() {
rt::testing::check(|| {
{
let _layer_148 = rt::sys::env::Empty::provide();

assert!(bt_rejects(&vec![Str::lit("--tabs=999999999")]));
assert!(bt_rejects(&vec![Str::lit("--tabs=999999999999999")]));
assert!(bt_rejects(&vec![Str::lit("--tabs=1025")]));
assert_eq!(bt_parse_cfg(&vec![Str::lit("--tabs=1024")])?.tabs, 1024);
assert_eq!(bt_parse_cfg(&vec![Str::lit("--tabs=0")])?.tabs, 0);
}
{
let _layer_149 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BAT_TABS", "999999999");
assert!(bt_rejects(&vec![Str::lit("-")]));
rt::sys::env::Test::set("BAT_TABS", "999999999999999");
assert!(bt_rejects(&vec![Str::lit("-")]));
rt::sys::env::Test::set("BAT_TABS", "not-a-number");
assert!(bt_rejects(&vec![Str::lit("-")]));
rt::sys::env::Test::set("BAT_TABS", "16");
assert_eq!(bt_parse_cfg(&vec![Str::lit("-")])?.tabs, 16);
Ok(())
}
});
}

#[test]
fn display_cell_wrap_width_matches_bat_on_cjk_emoji_and_combining_marks() {
rt::testing::check(|| {
let mut o4: RenderOpts = bt_opts(style_plain(), false, true, 4);
o4.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("日本語テスト\n", o4)?, "日本\n語テ\nスト\n");
assert_eq!(&*bt_render_str("a日本語\n", o4)?, "a日\n本語\n");
assert_eq!(&*bt_render_str("ab日本cd\n", o4)?, "ab日\n本cd\n");
assert_eq!(&*bt_render_str("🚀🎉🔥✨💡\n", o4)?, "🚀🎉\n🔥✨\n💡\n");
assert_eq!(&*bt_render_str("e\u{0301}e\u{0301}e\u{0301}e\u{0301}e\u{0301}e\u{0301}\n", o4)?, "e\u{0301}e\u{0301}e\u{0301}e\u{0301}\ne\u{0301}e\u{0301}\n");
let mut o5: RenderOpts = bt_opts(style_plain(), false, true, 5);
o5.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("日本語テスト\n", o5)?, "日本\n語テ\nスト\n");
assert_eq!(&*bt_render_str("a日本語\n", o5)?, "a日本\n語\n");
assert_eq!(&*bt_render_str("ab日本cd\n", o5)?, "ab日\n本cd\n");
assert_eq!(&*bt_render_str("🚀🎉🔥✨💡\n", o5)?, "🚀🎉\n🔥✨\n💡\n");
let mut o6: RenderOpts = bt_opts(style_plain(), false, true, 6);
o6.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("日本語テスト\n", o6)?, "日本語\nテスト\n");
assert_eq!(&*bt_render_str("🚀🎉🔥✨💡\n", o6)?, "🚀🎉🔥\n✨💡\n");
Ok(())
});
}

#[test]
fn a_with_wrapping_preserves_valid_utf_8_on_multi_byte_scalars() {
rt::testing::check(|| {
let mut o: RenderOpts = bt_opts(style_plain(), false, true, 10);
o.show_all = true;
o.wrap = WrapMode::Character;
let out: Str = bt_render_str("éééééé日本語🚀🎉\n", o)?;
assert_eq!(&*out, "éééééé日本\n語🚀🎉␊\n");
let mut o5: RenderOpts = bt_opts(style_plain(), false, true, 5);
o5.show_all = true;
o5.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("日本語🚀\n", o5)?, "日本\n語🚀␊\n");
let mut caret: RenderOpts = bt_opts(style_plain(), false, true, 6);
caret.show_all = true;
caret.show_all_notation = ShowAllNotation::Caret;
caret.wrap = WrapMode::Character;
assert_eq!(&*bt_render_str("a\x01é日\n", caret)?, "a^Aé日^J\n");
Ok(())
});
}

#[test]
fn wrapped_colored_minified_json_line_preserves_all_spans_in_linear_time() {
rt::testing::check(|| {
let mut src: Bytes = Bytes::with_capacity(60_000);
rt::push_byte(&mut src, b'[');
let mut k: u64 = 0;
while k < 1_000 {
if k > 0 {
rt::push_byte(&mut src, b',');
}
rt::push_bytes(&mut src, b"{\"id\":");
rt::bytes::bytes_::push_u64(&mut src, k);
rt::push_bytes(&mut src, b",\"name\":\"item\",\"ok\":true}");
k += 1;
}
rt::push_bytes(&mut src, b"]\n");
let mut o: RenderOpts = bt_opts(style_plain(), true, true, 80);
o.lang = Lang::Json;
o.wrap = WrapMode::Character;
let rendered: Str = bt_render_data(&src, "big.json", o)?;
assert!(bt_sgr_lines_reset(&rendered.clone()));
assert!(rendered.contains("\x1b[0m\n"));
let raw: Vec<u8> = rendered.as_bytes().to_vec();
let mut clean: Bytes = Bytes::new();
strip_ansi_into(&raw, &mut clean);
let mut joined: Bytes = Bytes::with_capacity(src.len());
let cv = &clean[..];
let mut i: u64 = 0;
while i < cv.len() as u64 {
if cv[i as usize] != b'\n' {
rt::push_byte(&mut joined, cv[i as usize]);
}
i += 1;
}
rt::push_byte(&mut joined, b'\n');
assert!(&joined == &src);
Ok(())
});
}

#[test]
fn scratch_spill_boundaries_preserve_exact_bytes_in_fast_plain_and_decorated_modes() {
rt::testing::check(|| {
// 1. Multi-spill colored line (> SCRATCH_CAP) covering count <= dst.len() spill,
//    plus a single plain token > SCRATCH_CAP covering the direct-to-out bypass.
let mut src: Bytes = Bytes::with_capacity(145_000);
let mut k: u64 = 0;
while k < 2_000 {
rt::push_bytes(&mut src, b"let x = 1; ");
k += 1;
}
rt::push_byte(&mut src, b'\n');
let mut p: u64 = 0;
while p < 70_000 {
rt::push_byte(&mut src, b'a');
p += 1;
}
rt::push_byte(&mut src, b'\n');
let mut fp: RenderOpts = bt_opts(style_plain(), true, false, 80);
fp.tabs = 0;
fp.lang = Lang::Blood;
let empty_hl: &[LineRange] = &[];
assert!(render_can_fast_plain(fp, empty_hl));
let out_fp: Str = bt_render_data(&src, "spill.blood", fp)?;
assert!(bt_sgr_lines_reset(&out_fp.clone()));
let raw: Vec<u8> = out_fp.as_bytes().to_vec();
let mut clean: Bytes = Bytes::new();
strip_ansi_into(&raw, &mut clean);
assert!(&clean == &src);
// 2. Exact SCRATCH_CAP (65_536) bytes before newline (sat == cap newline spill).
let mut exact: Bytes = Bytes::with_capacity(65_538);
let mut e: u64 = 0;
while e < 65_536 {
rt::push_byte(&mut exact, b'z');
e += 1;
}
rt::push_byte(&mut exact, b'\n');
rt::push_byte(&mut exact, b'!');
let mut fp_txt: RenderOpts = bt_opts(style_plain(), true, false, 80);
fp_txt.tabs = 0;
fp_txt.lang = Lang::Plaintext;
assert!(render_can_fast_plain(fp_txt, empty_hl));
let out_exact: Str = bt_render_data(&exact, "exact.txt", fp_txt)?;
let exact_bytes: Vec<u8> = out_exact.as_bytes().to_vec();
assert!(&exact_bytes == &exact);
// 3. Plaintext with embedded ESC in fast_plain stays exact without altering bytes.
let esc_src: Str = Str::lit("head\n\x1b[31mred\x1b[0m\ntail\n");
let out_esc: Str = bt_render_str(&esc_src, fp_txt)?;
assert_eq!(&*out_esc, &*esc_src);
// 3b. Syntax-highlighted fast_plain with StripAnsiMode.Never and embedded ESC (batched `out` path).
let mut fp_rs: RenderOpts = bt_opts(style_plain(), true, false, 80);
fp_rs.tabs = 0;
fp_rs.lang = Lang::Rust;
fp_rs.strip_ansi = StripAnsiMode::Never;
assert!(render_can_fast_plain(fp_rs, empty_hl));
let rs_esc: Str = Str::lit("let a = 1;\n// \x1b[32mok\x1b[0m\nlet b = 2;\n");
let out_rs: Str = bt_render_str(&rs_esc, fp_rs)?;
assert!(out_rs.contains("\x1b[32mok\x1b[0m"));
assert!(bt_sgr_lines_reset(&out_rs));
// 4. Decorated full-line fast-emit path crossing SCRATCH_CAP.
let mut deco: RenderOpts = bt_opts(style_plain(), true, true, 80);
deco.lang = Lang::Blood;
let out_deco: Str = bt_render_data(&src, "spill.blood", deco)?;
assert!(bt_sgr_lines_reset(&out_deco.clone()));
let raw_d: Vec<u8> = out_deco.as_bytes().to_vec();
let mut clean_d: Bytes = Bytes::new();
strip_ansi_into(&raw_d, &mut clean_d);
assert!(&clean_d == &src);
Ok(())
});
}

#[test]
fn sink_close_reports_pager_exit_status_true_on_0_false_on_non_zero() {
rt::testing::check(|| {
{
let _layer_155 = rt::sys::SystemProcess::provide();
let _layer_156 = rt::sys::signals::Live::provide();

let ok_child = rt::sys::spawn_stdin(&rt::sys::command("/usr/bin/true"))?;
let ok_sink = OutSink { target: OutTarget::Pager, pager: Some(ok_child), sigint: None, probe: None, needs_abort: false };
assert!(sink_close(ok_sink));
let fail_child = rt::sys::spawn_stdin(&rt::sys::command("/usr/bin/false"))?;
let fail_sink = OutSink { target: OutTarget::Pager, pager: Some(fail_child), sigint: None, probe: None, needs_abort: false };
assert!(!sink_close(fail_sink));
Ok(())
}
});
}

/// Reference unwrapped emission via `lex_line` + `render_emit_spans_fast` (no `Stdio`/`Process`).
pub(crate) fn bt_ref_emit_line(lang: Lang, line: &[u8], st: &mut LexState, sgr: &ThemeSgr, force_reset: bool, add_nl: bool) -> Vec<u8> {
let mut spans: Vec<TokenSpan> = Vec::new();
lex_line(lang, line, st, &mut spans);
let mut out = Bytes::new();
let mut scratch = vec![0; SCRATCH_CAP as usize];
let dst = &mut scratch[..SCRATCH_CAP as usize];
let mut pad: Vec<u8> = Vec::new();
for &b in line.iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let mut at: u64 = 0;
let mut si: u64 = 0;
let cur: u64 = render_emit_spans_fast(&mut out, dst, &mut at, &pad, 0, line.len() as u64, sgr, &spans, &mut si, 255);
if cur != 255 || force_reset {
at = scratch_push_reset(dst, at, &mut out);
}
if add_nl {
at = scratch_push_nl(dst, at, &mut out);
}
let mut res: Vec<u8> = Vec::new();
for &b in (&out).iter() {
res.push(b);
}
for &b in (&dst[..at as usize]).iter() {
res.push(b);
}
res
}

#[test]
fn fused_unwrapped_line_emitters_and_render_emit_line_fast_match_span_emitter_exactly() {
rt::testing::check(|| {
let opts: RenderOpts = bt_opts(style_plain(), true, false, 80);
let sgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);
// Also test with an underlined token kind (e.g. bit 1 = Comment, bit 6 = StringLit).
let cfam_cases: Vec<(Lang, CFamKind, Str)> = vec![(Lang::Blood, CFamKind::Blood, Str::lit("let a = 1    xyz  ")), (Lang::Blood, CFamKind::Blood, Str::lit("pub fn f(x: u64) -> u64 { x + 42 }   // comment   ")), (Lang::Blood, CFamKind::Blood, Str::lit("@derive(Copy)  let _ = 0x10_u64 + 3.14e-2")), (Lang::Blood, CFamKind::Blood, Str::lit("   ")), (Lang::Rust, CFamKind::Rust, Str::lit("fn main() { let s = \"hi\"; x = y ^ z | ~w; }")), (Lang::Java, CFamKind::Java, Str::lit("@Override int x = 1; // tail")), (Lang::Zig, CFamKind::Zig, Str::lit("const x = 1 / 2; /* not block */"))];
for (lang, ck, body) in cfam_cases.iter() {
let raw: Vec<u8> = body.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
for &use_ul in [false, true].iter() {
let mut tsgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);
if use_ul {
tsgr.underline_mask = (1u32 << 1u32) | (1u32 << 6u32);
}
for &fr in [false, true].iter() {
for &anl in [false, true].iter() {
let mut st_r: LexState = lex_state_normal();
let want: Vec<u8> = bt_ref_emit_line(*lang, &raw, &mut st_r, &tsgr, fr, anl);
let mut scratch = vec![0; SCRATCH_CAP as usize];
let dst = &mut scratch[..SCRATCH_CAP as usize];
let end: u64 = cfam_emit_line(*ck, &pad, raw.len() as u64, &tsgr, dst, 0, fr, anl);
assert!(end != EMIT_BAIL);
assert!(&dst[..end as usize] == &want);
// Also check render_emit_line_fast against reference.
let mut spans: Vec<TokenSpan> = Vec::new();
let mut st_s: LexState = lex_state_normal();
lex_line(*lang, &raw, &mut st_s, &mut spans);
let mut scratch2 = vec![0; SCRATCH_CAP as usize];
let dst2 = &mut scratch2[..SCRATCH_CAP as usize];
let end2: u64 = render_emit_line_fast(dst2, 0, &pad, raw.len() as u64, &tsgr, &spans, fr, anl);
assert!(&dst2[..end2 as usize] == &want);
}
}
}
}
// Bailout checks (escaped quote, unclosed quote, C++ raw, Java text block, char literal).
let bails: Vec<(CFamKind, Str)> = vec![(CFamKind::Blood, Str::lit("let s = \"a\\\"b\"")), (CFamKind::Blood, Str::lit("let s = \"open")), (CFamKind::Blood, Str::lit("let c = 'a'")), (CFamKind::Blood, Str::lit("let r = r#\"x\"#")), (CFamKind::Cpp, Str::lit("auto s = R\"(x)\";")), (CFamKind::Java, Str::lit("String s = \"\"\"hi")), (CFamKind::C, Str::lit("int x = 1; /* blk */"))];
for (ck, body) in bails.iter() {
let raw: Vec<u8> = body.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let mut scratch = vec![0; SCRATCH_CAP as usize];
let dst = &mut scratch[..SCRATCH_CAP as usize];
assert_eq!(cfam_emit_line(*ck, &pad, raw.len() as u64, &sgr, dst, 0, false, true), EMIT_BAIL);
}
// JSON, JS, TS, Python, CSS fused emitters + state preservation across lines and on bailout.
let mut scratch = vec![0; SCRATCH_CAP as usize];
let dst = &mut scratch[..SCRATCH_CAP as usize];
let j_lines: Vec<Str> = vec![Str::lit("{\"a\": 1, \"b\" : [true, false, null, -3.5, \"\"], \"c\": \"ok\"}"), Str::lit("  unknown_id  ")];
for s in j_lines.iter() {
let raw: Vec<u8> = s.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let mut st_r: LexState = lex_state_normal();
let want: Vec<u8> = bt_ref_emit_line(Lang::Json, &raw, &mut st_r, &sgr, false, true);
let end: u64 = json_emit_line(&pad, raw.len() as u64, &sgr, dst, 0, false, true);
assert!(end != EMIT_BAIL && &dst[..end as usize] == &want);
}
let j_esc: Vec<u8> = "{\"a\":\"\\\"\"}".as_bytes().to_vec();
let mut j_pad: Vec<u8> = Vec::new();
for &b in (&j_esc).iter() {
j_pad.push(b);
}
let mut jz: u64 = 0;
while jz < 40 {
j_pad.push(0);
jz += 1;
}
assert_eq!(json_emit_line(&j_pad, j_esc.len() as u64, &sgr, dst, 0, false, true), EMIT_BAIL);
let mut js_st_f: LexState = lex_state_normal();
let mut js_st_r: LexState = lex_state_normal();
let js_lines: Vec<Str> = vec![Str::lit("const f = (x) => x < 3 && x !== 1 ? `plain` : 'alt'; // c"), Str::lit("if (a <= b) { let n = a++ + b--; return a / 2; }")];
for s in js_lines.iter() {
let raw: Vec<u8> = s.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let want: Vec<u8> = bt_ref_emit_line(Lang::JavaScript, &raw, &mut js_st_r, &sgr, false, true);
let end: u64 = js_emit_line(JsDialect::Js, &pad, raw.len() as u64, &mut js_st_f, &sgr, dst, 0, false, true);
assert!(end != EMIT_BAIL && &dst[..end as usize] == &want);
assert!(js_st_f == js_st_r);
}
// JS bailout must leave LexState untouched.
let js_snap: LexState = js_st_f;
for &bs in ["const el = <div />;", "const t = `hi \\x24{x}`;", "const r = /ab/g;"].iter() {
let raw: Vec<u8> = bs.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
assert_eq!(js_emit_line(JsDialect::Js, &pad, raw.len() as u64, &mut js_st_f, &sgr, dst, 0, false, true), EMIT_BAIL);
assert!(js_st_f == js_snap);
}
let mut ts_st_f: LexState = lex_state_normal();
let mut ts_st_r: LexState = lex_state_normal();
for &s in ["function id<T>(x: T): Array<T> { return [x!?.valueOf()]; }", "const g = <T extends string>(s: T) => s;"].iter() {
let raw: Vec<u8> = s.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let want: Vec<u8> = bt_ref_emit_line(Lang::TypeScript, &raw, &mut ts_st_r, &sgr, false, true);
let end: u64 = js_emit_line(JsDialect::Ts, &pad, raw.len() as u64, &mut ts_st_f, &sgr, dst, 0, false, true);
assert!(end != EMIT_BAIL && &dst[..end as usize] == &want);
assert!(ts_st_f == ts_st_r);
}
let mut py_st_r: LexState = lex_state_normal();
let py_raw: Vec<u8> = "def f(x=1): # cmt".as_bytes().to_vec();
let mut py_pad: Vec<u8> = Vec::new();
for &b in (&py_raw).iter() {
py_pad.push(b);
}
let mut pz: u64 = 0;
while pz < 40 {
py_pad.push(0);
pz += 1;
}
let py_want: Vec<u8> = bt_ref_emit_line(Lang::Python, &py_raw, &mut py_st_r, &sgr, false, true);
let py_end: u64 = py_emit_line(&py_pad, py_raw.len() as u64, &sgr, dst, 0, false, true);
assert!(py_end != EMIT_BAIL && &dst[..py_end as usize] == &py_want);
let mut css_st_f: LexState = lex_state_normal();
let mut css_st_r: LexState = lex_state_normal();
for &s in [".cls { color: #fff; --gap: 12px; width: calc(100% - 4px);", "  background: 'x'; } #id { border: 1px solid #123456; }"].iter() {
let raw: Vec<u8> = s.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let want: Vec<u8> = bt_ref_emit_line(Lang::Css, &raw, &mut css_st_r, &sgr, false, true);
let end: u64 = css_emit_line(&pad, raw.len() as u64, &mut css_st_f, &sgr, dst, 0, false, true);
assert!(end != EMIT_BAIL && &dst[..end as usize] == &want);
assert!(css_st_f == css_st_r);
}
let css_snap: LexState = css_st_f;
let css_bail: Vec<u8> = "a:hover { color: red; }".as_bytes().to_vec();
let mut cb_pad: Vec<u8> = Vec::new();
for &b in (&css_bail).iter() {
cb_pad.push(b);
}
let mut cz: u64 = 0;
while cz < 40 {
cb_pad.push(0);
cz += 1;
}
assert_eq!(css_emit_line(&cb_pad, css_bail.len() as u64, &mut css_st_f, &sgr, dst, 0, false, true), EMIT_BAIL);
assert!(css_st_f == css_snap);
Ok(())
});
}

#[test]
fn cfam_emit_line_wrap_matches_wrapped_span_emitter_across_widths_underline_masks_and_panel_cache() {
rt::testing::check(|| {
let opts: RenderOpts = bt_opts(style_full(), true, true, 40);
let lines: Vec<Str> = vec![Str::lit("let a = 1    xyz"), Str::lit("let ab = 12   xyz   123"), Str::lit("let x = \"hi\"    plain_tail    "), Str::lit("pub fn f(a: u64, b: u64) -> u64 { a + b }   // tail   "), Str::lit("let u = 1        ")];
let cont_buf: [u8; 64] = [32u8; 64];
let cont_cases: Vec<(u64, u8)> = vec![(0, b' '), (10, b'|'), (40, b'|')];
for &(clen, tag_b) in cont_cases.iter() {
let mut cb: [u8; 64] = cont_buf;
if clen > 0 {
cb[(clen - 1) as usize] = tag_b;
}
for s in lines.iter() {
let raw: Vec<u8> = s.as_bytes().to_vec();
let mut pad: Vec<u8> = Vec::new();
for &b in (&raw).iter() {
pad.push(b);
}
let mut z: u64 = 0;
while z < 40 {
pad.push(0);
z += 1;
}
let mut spans: Vec<TokenSpan> = Vec::new();
let mut st: LexState = lex_state_normal();
lex_cfamily_line(CFamKind::Blood, &raw, &mut st, &mut spans, true);
for &content in [1u64, 2u64, 3u64, 5u64, 7u64, 9u64, 10u64, 12u64, 15u64, 20u64].iter() {
if (raw.len() as u64) <= content {
continue;
}
for &use_ul in [false, true].iter() {
let mut tsgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);
if use_ul {
tsgr.underline_mask = (1u32 << 1u32) | (1u32 << 2u32) | (1u32 << 6u32) | (1u32 << 8u32);
}
for &fr in [false, true].iter() {
for &anl in [false, true].iter() {
let pc: PanelCache = PanelCache { content, cont: cb, cont_len: clen, end_reset: fr, force_nl: anl, open: [0u8; 32], open_len: 0, mid: [0u8; 64], mid_len: 0, num: [0u8; 32], num_width: 0, num_cur: 0, tabw: 8, row_start: 0, lang: Lang::Plaintext, can_wrap: false, file_has_tab: false, is_plain: false };
let mut out_r = Bytes::new();
let mut sc_r = vec![0; SCRATCH_CAP as usize];
let dst_r = &mut sc_r[..SCRATCH_CAP as usize];
let at_r: u64 = render_emit_wrapped_spans(&raw, &pad, raw.len() as u64, content, false, true, anl, &tsgr, &spans, &pc, &mut out_r, dst_r, 0);
let mut want: Vec<u8> = Vec::new();
for &b in (&out_r).iter() {
want.push(b);
}
for &b in (&dst_r[..at_r as usize]).iter() {
want.push(b);
}
let mut sc_f = vec![0; SCRATCH_CAP as usize];
let dst_f = &mut sc_f[..SCRATCH_CAP as usize];
let at_f: u64 = cfam_emit_line_wrap(CFamKind::Blood, &pad, raw.len() as u64, &tsgr, dst_f, 0, fr, anl, content, &cb, clen);
assert!(at_f != EMIT_BAIL);
assert!(&dst_f[..at_f as usize] == &want);
}
}
}
}
}
}
// --color=never PanelCache keeps is_plain=true, end_reset=false, open_len=0.
let mut nc_opts: RenderOpts = bt_opts(style_full(), false, true, 40);
nc_opts.lang = Lang::Blood;
let geom: PanelGeom = render_panel(nc_opts, &[], b"a\nb\n", 0);
let pc_nc: PanelCache = panel_cache_build(nc_opts, geom, &ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }, true, false);
assert!(pc_nc.is_plain && !pc_nc.end_reset && pc_nc.open_len == 0);
// detect_lang_by_name resolves known names/extensions and falls through on unknown names.
assert!(detect_lang_by_name("src/main.rs") == Some(Lang::Rust));
assert!(detect_lang_by_name("Dockerfile") == Some(Lang::Dockerfile));
assert!(detect_lang_by_name("script_no_ext") == None);
assert!(detect_lang("script_no_ext", b"#!/usr/bin/env python3") == Lang::Python);
Ok(())
});
}

/// Render `data` through `render_bytes` with caller-chosen `sgr` and `scratch_cap`, returning raw bytes.
pub(crate) fn bt_render_raw(data: &[u8], name: &str, opts: RenderOpts, sgr: &ThemeSgr, scratch_cap: u64, ranges: &[LineRange], hl: &[LineRange]) -> Vec<u8> {
let (ok, bytes) = {
let _layer_202 = rt::sys::stdio::Capture::provide();
let _layer_203 = rt::sys::process::Test::provide();
let _layer_204 = rt::sys::signals::Test::provide();

let mut out = Bytes::with_capacity(8192);
let mut scratch = if scratch_cap > 0 {
vec![0; scratch_cap as usize]
} else {
Bytes::new()
};
let mut spans: Vec<TokenSpan> = Vec::new();
let mut sink: OutSink = sink_stdout();
let wrote: bool = match 'try_201: {
let _ = match render_bytes(data, name, opts, sgr, ranges, hl, &[], &mut out, &mut scratch, &mut spans, &mut sink) { Ok(v) => v, Err(e) => break 'try_201 Err(e) };
Ok(true)
} { Ok(v) => v, Err(SinkErr::Io | SinkErr::BrokenPipe | SinkErr::ProbeOverflow) => false, };
let closed: bool = sink_close(sink);
(wrote && closed, rt::sys::stdio::Capture::stdout_bytes())
};
assert!(ok);
bytes
}

/// Return the 1-based inclusive slice of `\n`-terminated lines `from..=to` from `raw`.
pub(crate) fn bt_slice_lines(raw: &[u8], from: u64, to: u64) -> Vec<u8> {
let mut res: Vec<u8> = Vec::new();
let mut line_no: u64 = 1;
let mut i: u64 = 0;
while i < raw.len() as u64 {
let start: u64 = i;
while i < raw.len() as u64 && raw[i as usize] != b'\n' {
i += 1;
}
if i < raw.len() as u64 {
i += 1;
}
if line_no >= from && line_no <= to {
for &b in (&raw[start as usize..i as usize]).iter() {
res.push(b);
}
}
line_no += 1;
}
res
}

/// Append `chunk` to `buf`.
pub(crate) fn bt_push_bytes(buf: &mut Vec<u8>, chunk: &[u8]) {
for &b in chunk.iter() {
buf.push(b);
}
}

/// Compare fast path (`SCRATCH_CAP`, `hl=[]`) against slow path (`hl=[999_999]`, forces `use_scratch=false`).
pub(crate) fn bt_assert_fast_matches_slow(data: &[u8], name: &str, opts: RenderOpts) {
let sgr: ThemeSgr = if opts.color_enabled {
bake_theme_sgr(opts.palette, opts.color_depth)
} else {
ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }
};
let slow_hl: [LineRange; 1] = [LineRange { start: 999_999, end: 999_999 }];
let fast = bt_render_raw(data, name, opts, &sgr, SCRATCH_CAP, &[], &[]);
let slow = bt_render_raw(data, name, opts, &sgr, 0, &[], &slow_hl);
assert!(&fast == &slow);
}

#[test]
fn range_r_2_2_matches_full_render_when_is_inside_include_or_escaped_char_literal() {
rt::testing::check(|| {
let cases: Vec<(Lang, Str, &[u8])> = vec![(Lang::C, Str::lit("t.c"), &b"#include <dir//hdr.h> /*\nint x = 1;\n"[..]), (Lang::Cpp, Str::lit("t.cpp"), &b"#include <dir//hdr.h> /*\nint x = 1;\n"[..]), (Lang::C, Str::lit("t.c"), &b"#include <dir//hdr.h> \"a\\\nint x = 1;\n"[..]), (Lang::Cpp, Str::lit("t.cpp"), &b"#include <dir//hdr.h> \"a\\\nint x = 1;\n"[..]), (Lang::C, Str::lit("t.c"), &b"'\\//' /*\nlet x = 1;\n"[..]), (Lang::Cpp, Str::lit("t.cpp"), &b"'\\//' /*\nlet x = 1;\n"[..]), (Lang::Rust, Str::lit("t.rs"), &b"'\\//' /*\nlet x = 1;\n"[..]), (Lang::Go, Str::lit("t.go"), &b"'\\//' /*\nlet x = 1;\n"[..]), (Lang::Java, Str::lit("t.java"), &b"'\\//' /*\nlet x = 1;\n"[..]), (Lang::Rust, Str::lit("t.rs"), &b"'\\//' r#\"\nlet x = 1;\n"[..]), (Lang::Go, Str::lit("t.go"), &b"'\\//' `\nlet x = 1;\n"[..]), (Lang::Java, Str::lit("t.java"), &b"'\\//' \"\"\"\nint x = 1;\n"[..])];
let r2: [LineRange; 1] = [LineRange { start: 2, end: 2 }];
for (lang, name, src) in cases.iter() {
let mut opts: RenderOpts = bt_opts(style_plain(), true, false, 80);
opts.lang = *lang;
opts.color_depth = ColorDepth::Truecolor;
opts.tabs = 0;
let sgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);
let full = bt_render_raw(src, name, opts, &sgr, SCRATCH_CAP, &[], &[]);
let want: Vec<u8> = bt_slice_lines(&full, 2, 2);
let got = bt_render_raw(src, name, opts, &sgr, SCRATCH_CAP, &r2, &[]);
assert!(&got == &want);
}
Ok(())
});
}

#[test]
fn yaml_vertical_whitespace_trailing_plain_span_and_markdown_yaml_fence_sgr_parity() {
rt::testing::check(|| {
let mut opts: RenderOpts = bt_opts(style_plain(), true, false, 80);
opts.lang = Lang::Yaml;
opts.palette = theme_palette(Theme::MonokaiExtended);
opts.color_depth = ColorDepth::Truecolor;
opts.tabs = 0;
let sgr: ThemeSgr = bake_theme_sgr(opts.palette, opts.color_depth);
// Exact expected SGR on short input (reset precedes space because trailing Plain coalesces).
let got_short = bt_render_raw(b"&a |\x0b\n", "t.yaml", opts, &sgr, SCRATCH_CAP, &[], &[]);
assert!(&got_short == b"\x1b[0;3;38;2;253;151;31m&a\x1b[0m |\x0b\n");
let samples: Vec<&[u8]> = vec![&b"&a |\x0b\n"[..], &b"--- |\x0b\n"[..], &b"!t |\x0b\n"[..], &b"&a >\x0c\n"[..]];
let mut md_opts: RenderOpts = opts;
md_opts.lang = Lang::Markdown;
for &sample in samples.iter() {
// Short (hits render_emit_spans_fast because n + 32 > win_rem) and padded (hits render_emit_line_fast).
bt_assert_fast_matches_slow(sample, "t.yaml", opts);
let mut padded: Vec<u8> = Vec::new();
bt_push_bytes(&mut padded, sample);
bt_push_bytes(&mut padded, b"k: 1234567890123456789012345678901234567890\n");
bt_assert_fast_matches_slow(&padded, "t.yaml", opts);
// Inside a ```yaml Markdown fence (short and padded).
let mut md: Vec<u8> = Vec::new();
bt_push_bytes(&mut md, b"```yaml\n");
bt_push_bytes(&mut md, sample);
bt_push_bytes(&mut md, b"```\n");
bt_assert_fast_matches_slow(&md, "t.md", md_opts);
bt_push_bytes(&mut md, b"trailing plain padding bytes 0123456789abcdef0123456789\n");
bt_assert_fast_matches_slow(&md, "t.md", md_opts);
}
Ok(())
});
}

#[test]
fn fast_deco_color_never_32_byte_sgr_budget_plaintext_streaming_and_bounded_ansi_scan() {
rt::testing::check(|| {
// 1. --color=never decorated fast_deco matches empty-scratch slow path across wrap, CRLF, ANSI, no-EOF-nl.
let mut nc: RenderOpts = bt_opts(style_full(), false, true, 24);
nc.lang = Lang::Blood;
nc.tabs = 0;
nc.wrap = WrapMode::Character;
let nc_data: &[u8] = b"short\r\n\n\x1b[31mred\x1b[0m\nthis line is definitely longer than 24 columns so it wraps\nno_trailing_nl";
let nc_fast = bt_render_raw(nc_data, "nc.blood", nc, &ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }, SCRATCH_CAP, &[], &[]);
let nc_slow = bt_render_raw(nc_data, "nc.blood", nc, &ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }, 0, &[], &[]);
assert!(&nc_fast == &nc_slow);
// 2. Custom ThemeSgr with max 32-byte slots on 500 alternating 1-byte tokens near SCRATCH_FLUSH.
let mut big_sgr: ThemeSgr = bake_theme_sgr(theme_palette(Theme::MonokaiExtended), ColorDepth::Truecolor);
let mut ti: u64 = 1;
while ti < 21 {
let slot: u64 = ti << 5;
big_sgr.off[ti as usize] = slot as u16;
big_sgr.len[ti as usize] = 32;
big_sgr.color_id[ti as usize] = ti as u8;
big_sgr.bytes[slot as usize] = 0x1B;
big_sgr.bytes[(slot + 1) as usize] = b'[';
let mut k: u64 = 2;
while k < 31 {
big_sgr.bytes[(slot + k) as usize] = b'0';
k += 1;
}
big_sgr.bytes[(slot + 31) as usize] = b'm';
ti += 1;
}
let mut bud: Vec<u8> = Vec::new();
let mut li: u64 = 0;
while li < 486 {
// 486 * 101 = 49_086 < SCRATCH_FLUSH (49_152), leaving room = 16_450 (in (16_096, 16_596)).
bt_push_bytes(&mut bud, b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n");
li += 1;
}
let alt: [u8; 3] = *b"1+(";
let mut ai: u64 = 0;
while ai < 500 {
bud.push(alt[(ai % 3) as usize]);
ai += 1;
}
bud.push(b'\n');
bt_push_bytes(&mut bud, b"padding_after_line_012345678901234567890123456789\n");
let mut b_opts: RenderOpts = bt_opts(style_plain(), true, false, 80);
b_opts.lang = Lang::C;
b_opts.color_depth = ColorDepth::Truecolor;
b_opts.tabs = 0;
let slow_hl: [LineRange; 1] = [LineRange { start: 999_999, end: 999_999 }];
let b_fast = bt_render_raw(&bud, "b.c", b_opts, &big_sgr, SCRATCH_CAP, &[], &[]);
let b_slow = bt_render_raw(&bud, "b.c", b_opts, &big_sgr, 0, &[], &slow_hl);
assert!(&b_fast == &b_slow);
let mut bw_opts: RenderOpts = bt_opts(style_full(), true, true, 16);
bw_opts.lang = Lang::C;
bw_opts.color_depth = ColorDepth::Truecolor;
bw_opts.tabs = 0;
bw_opts.wrap = WrapMode::Character;
let mut wbud: Vec<u8> = Vec::new();
let mut wi: u64 = 0;
while wi < 480 {
wbud.push(alt[(wi % 3) as usize]);
wi += 1;
}
wbud.push(b'\n');
bt_push_bytes(&mut wbud, b"padding_after_wrap_012345678901234567890123456789\n");
let bw_fast = bt_render_raw(&wbud, "bw.c", bw_opts, &big_sgr, SCRATCH_CAP, &[], &[]);
let bw_slow = bt_render_raw(&wbud, "bw.c", bw_opts, &big_sgr, 0, &[], &slow_hl);
assert!(&bw_fast == &bw_slow);
// 3. Plaintext streaming (stream_mapped) with > 4 KiB, CRLF, and no trailing newline.
let mut pt: Vec<u8> = Vec::new();
let mut pi: u64 = 0;
while pi < 100 {
bt_push_bytes(&mut pt, b"plain streaming line 0123456789abcdefghij\r\n");
pi += 1;
}
bt_push_bytes(&mut pt, b"tail_without_nl");
let mut pt_opts: RenderOpts = bt_opts(style_plain(), true, false, 80);
pt_opts.lang = Lang::Plaintext;
pt_opts.tabs = 0;
bt_assert_fast_matches_slow(&pt, "t.txt", pt_opts);
// 4. Bounded ansi.find_control (max_end <= 512): ESC before 512 vs past 512.
let mut a_early: Vec<u8> = Vec::new();
let mut a_late: Vec<u8> = Vec::new();
let mut ei: u64 = 1;
while ei <= 600 {
if ei == 5 {
bt_push_bytes(&mut a_early, b"let x = \"\x1b[31mhi\x1b[0m\"\n");
} else {
bt_push_bytes(&mut a_early, b"let x = 1\n");
}
if ei == 550 {
bt_push_bytes(&mut a_late, b"let x = \"\x1b[31mhi\x1b[0m\"\n");
} else {
bt_push_bytes(&mut a_late, b"let x = 1\n");
}
ei += 1;
}
let mut ao: RenderOpts = bt_opts(style_plain(), true, false, 80);
ao.lang = Lang::Blood;
ao.tabs = 0;
let asgr: ThemeSgr = bake_theme_sgr(ao.palette, ao.color_depth);
let r_lo: [LineRange; 1] = [LineRange { start: 1, end: 10 }];
let r_hi: [LineRange; 1] = [LineRange { start: 545, end: 555 }];
for &strip_m in [StripAnsiMode::Never, StripAnsiMode::Always].iter() {
ao.strip_ansi = strip_m;
let fe = bt_render_raw(&a_early, "e.blood", ao, &asgr, SCRATCH_CAP, &[], &[]);
let ge = bt_render_raw(&a_early, "e.blood", ao, &asgr, SCRATCH_CAP, &r_lo, &[]);
assert!(&ge == &bt_slice_lines(&fe, 1, 10));
let fl = bt_render_raw(&a_late, "l.blood", ao, &asgr, SCRATCH_CAP, &[], &[]);
let gl_lo = bt_render_raw(&a_late, "l.blood", ao, &asgr, SCRATCH_CAP, &r_lo, &[]);
let gl_hi = bt_render_raw(&a_late, "l.blood", ao, &asgr, SCRATCH_CAP, &r_hi, &[]);
assert!(&gl_lo == &bt_slice_lines(&fl, 1, 10));
assert!(&gl_hi == &bt_slice_lines(&fl, 545, 555));
}
Ok(())
});
}

#[test]
fn bulk_32_byte_range_skip_past_line_33_and_fused_mid_line_bailout_parity() {
rt::testing::check(|| {
let r60: [LineRange; 1] = [LineRange { start: 60, end: 65 }];
let sgr: ThemeSgr = bake_theme_sgr(theme_palette(Theme::MonokaiExtended), ColorDepth::Truecolor);
// 1. 80-line bulk range skip parity (JSON, TOML, Plaintext, Blood quote-free w/ 32B-aligned NL,
//    Blood with raw string across line 60, Blood with /*, C with #include <dir//hdr.h> /*, no-color).
let mut b_json: Vec<u8> = Vec::new();
let mut b_toml: Vec<u8> = Vec::new();
let mut b_pt: Vec<u8> = Vec::new();
let mut b_qf: Vec<u8> = Vec::new();
let mut b_raw: Vec<u8> = Vec::new();
let mut b_bblk: Vec<u8> = Vec::new();
let mut b_cinc: Vec<u8> = Vec::new();
let mut ln: u64 = 1;
while ln <= 80 {
if ln == 1 {
bt_push_bytes(&mut b_json, b"{\n");
} else if ln == 80 {
bt_push_bytes(&mut b_json, b"}\n");
} else {
bt_push_bytes(&mut b_json, b"  \"k\": 123,\n");
}
bt_push_bytes(&mut b_toml, b"key = 42 # comment\n");
bt_push_bytes(&mut b_pt, b"plain line text here\n");
// Exactly 31 bytes + '\n' = 32 bytes so every 32-byte SIMD chunk ends right on '\n'.
bt_push_bytes(&mut b_qf, b"let val_ident_01234567890 = 42;\n");
if ln == 15 {
bt_push_bytes(&mut b_raw, b"let s = \"inline quote\"\n");
} else if ln == 40 {
bt_push_bytes(&mut b_raw, b"let r = r#\"open raw\n");
} else if ln == 70 {
bt_push_bytes(&mut b_raw, b"close\"#\n");
} else {
bt_push_bytes(&mut b_raw, b"let x = 1\n");
}
if ln == 20 {
bt_push_bytes(&mut b_bblk, b"let x = 1 /* not block\n");
} else {
bt_push_bytes(&mut b_bblk, b"let x = 1\n");
}
if ln == 20 {
bt_push_bytes(&mut b_cinc, b"#include <dir//hdr.h> /*\n");
} else {
bt_push_bytes(&mut b_cinc, b"int x = 1;\n");
}
ln += 1;
}
let skip_cases: Vec<(Lang, bool, &[u8])> = vec![(Lang::Json, true, &b_json[..]), (Lang::Toml, true, &b_toml[..]), (Lang::Plaintext, true, &b_pt[..]), (Lang::Blood, true, &b_qf[..]), (Lang::Blood, true, &b_raw[..]), (Lang::Blood, true, &b_bblk[..]), (Lang::C, true, &b_cinc[..]), (Lang::Blood, false, &b_qf[..])];
for &(lang, colored, data) in skip_cases.iter() {
let mut o: RenderOpts = bt_opts(style_plain(), colored, false, 80);
o.lang = lang;
o.color_depth = ColorDepth::Truecolor;
o.tabs = 0;
let ts: ThemeSgr = if colored {
sgr.clone()
} else {
ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }
};
let full = bt_render_raw(data, "s", o, &ts, SCRATCH_CAP, &[], &[]);
let got = bt_render_raw(data, "s", o, &ts, SCRATCH_CAP, &r60, &[]);
assert!(&got == &bt_slice_lines(&full, 60, 65));
}
// 2. End-to-end render_bytes fallback after mid-line fused emitter bailout (no duplicated prefix).
let mut js_tpl: Vec<u8> = Vec::new();
bt_push_bytes(&mut js_tpl, b"const a = 1; const t = `a");
js_tpl.push(b'$');
bt_push_bytes(&mut js_tpl, b"{b}`;\n");
let pad_tail: &[u8] = b"\n// trailing pad to keep n + 32 <= win_rem 0123456789abcdef\n";
let bail_cases: Vec<(Lang, &[u8])> = vec![(Lang::C, &b"int a = 1; /* blk */\n"[..]), (Lang::C, &b"int a = 1; char c = 'x';\n"[..]), (Lang::C, &b"int a = 1;\tint b = 2;\n"[..]), (Lang::C, &b"int a = 1; // \xc3\xa9\n"[..]), (Lang::Blood, &b"let a = 1; let c = 'x'\n"[..]), (Lang::Blood, &b"let a = 1; let r = r#\"hi\"#\n"[..]), (Lang::JavaScript, &b"const a = 1; const el = <Tag />;\n"[..]), (Lang::JavaScript, &js_tpl[..]), (Lang::JavaScript, &b"const a = 1; const u = \"\xc3\xa9\";\n"[..]), (Lang::Python, &b"x = 1; s = \"\"\"hi\"\"\"\n"[..]), (Lang::Python, &b"x = 1; y = f\"hi\"\n"[..]), (Lang::Python, &b"x = 1;\ty = 2\n"[..]), (Lang::Css, &b"a { color: red; background: url(x); }\n"[..]), (Lang::Css, &b"a { color: red; } /* c */\n"[..]), (Lang::Css, &b"a:hover { color: red; }\n"[..]), (Lang::Css, &b"a { content: \"\xc3\xa9\"; }\n"[..]), (Lang::Json, &b"{\"a\": 1, \"b\": \"hi\\\"there\"}\n"[..]), (Lang::Json, &b"{\"a\": 1,\t\"b\": 2}\n"[..])];
for &(lang, line) in bail_cases.iter() {
let mut buf: Vec<u8> = Vec::new();
bt_push_bytes(&mut buf, line);
bt_push_bytes(&mut buf, pad_tail);
let mut o: RenderOpts = bt_opts(style_plain(), true, false, 80);
o.lang = lang;
o.color_depth = ColorDepth::Truecolor;
o.tabs = 0;
bt_assert_fast_matches_slow(&buf, "f", o);
}
// Wrapped C-family mid-line bailout.
let mut wo: RenderOpts = bt_opts(style_full(), true, true, 20);
wo.lang = Lang::C;
wo.color_depth = ColorDepth::Truecolor;
wo.tabs = 0;
wo.wrap = WrapMode::Character;
let mut wbuf: Vec<u8> = Vec::new();
bt_push_bytes(&mut wbuf, b"int a = 1; /* blk */\n");
bt_push_bytes(&mut wbuf, pad_tail);
bt_assert_fast_matches_slow(&wbuf, "w.c", wo);
// 3. CR, CRLF, empty lines (normal + inside block comment), long lines (>512, >4KiB, >16KiB/>512 spans),
//    and wild_copy long-copy tokens (32, 64, 128 bytes).
let mut edge: Vec<u8> = Vec::new();
bt_push_bytes(&mut edge, b"\nint a = 1;\r\n/* open\n\nclose */\r\nint b = 2;\r");
bt_push_bytes(&mut edge, b"let ");
for &tlen in [32u64, 64u64, 128u64].iter() {
let mut k: u64 = 0;
while k < tlen {
edge.push(b'v');
k += 1;
}
edge.push(b' ');
}
edge.push(b'\n');
let mut k512: u64 = 0;
while k512 < 600 {
edge.push(b'x');
k512 += 1;
}
edge.push(b'\n');
let mut k4k: u64 = 0;
while k4k < 4200 {
edge.push(b'y');
k4k += 1;
}
edge.push(b'\n');
let mut k16k: u64 = 0;
while k16k < 600 {
bt_push_bytes(&mut edge, b"a+b+");
k16k += 1;
}
while k16k < 17000 {
edge.push(b'z');
k16k += 1;
}
edge.push(b'\n');
let mut eo_p: RenderOpts = bt_opts(style_plain(), true, false, 80);
eo_p.lang = Lang::C;
eo_p.tabs = 0;
bt_assert_fast_matches_slow(&edge, "e.c", eo_p);
let mut eo_d: RenderOpts = bt_opts(style_full(), true, true, 80);
eo_d.lang = Lang::C;
eo_d.tabs = 0;
bt_assert_fast_matches_slow(&edge, "e.c", eo_d);
let mut eo_nc: RenderOpts = bt_opts(style_full(), false, true, 80);
eo_nc.lang = Lang::C;
eo_nc.tabs = 0;
let e_nc_fast = bt_render_raw(&edge, "e.c", eo_nc, &ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }, SCRATCH_CAP, &[], &[]);
let e_nc_slow = bt_render_raw(&edge, "e.c", eo_nc, &ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }, 0, &[], &[]);
assert!(&e_nc_fast == &e_nc_slow);
Ok(())
});
}
