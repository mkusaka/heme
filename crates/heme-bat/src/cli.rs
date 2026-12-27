//! `apps/bbat/cli.blood`.
use crate::*;

/// The one release fact: `--version` and the `--help` header both read it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// The `--version` line, derived from [[VERSION_TRIPLE]].
pub const VERSION: &str = concat!("hbat ", env!("CARGO_PKG_VERSION"));

/// Keep all occurrences of validated options: a later value must not mask an invalid one.
/// Help and version are explicit hits so the first action wins even in `-LV`.
#[derive(Debug)]
pub(crate) struct Cli {
pub(crate) files: Vec<heme_cli::RawOperand>,
pub(crate) number: bool,
pub(crate) plain: u8,
pub(crate) style: Vec<Str>,
pub(crate) show_all: bool,
pub(crate) nonprintable_notation: Vec<ShowAllNotation>,
pub(crate) color: Vec<ColorMode>,
pub(crate) decorations: Vec<DecoWhen>,
pub(crate) strip_ansi: Vec<StripAnsiMode>,
pub(crate) tabs: Vec<Str>,
pub(crate) wrap: Vec<WrapMode>,
pub(crate) chop_long_lines: bool,
pub(crate) terminal_width: Vec<Str>,
pub(crate) file_name: Vec<Str>,
pub(crate) language: Option<Str>,
pub(crate) theme: Option<Str>,
pub(crate) highlight_line: Vec<Str>,
pub(crate) line_range: Vec<Str>,
pub(crate) paging: Vec<PagingWhen>,
pub(crate) pager: Option<Str>,
pub(crate) diff: bool,
pub(crate) diff_context: Vec<Str>,
pub(crate) squeeze_blank: bool,
pub(crate) squeeze_limit: Vec<Str>,
pub(crate) list_languages: bool,
pub(crate) list_themes: bool,
pub(crate) help: bool,
pub(crate) version: bool,
}

pub(crate) const AFTER_HELP: &str = "Environment:
  NO_COLOR, CLICOLOR=0, TERM=dumb     Disable automatic color
  FORCE_COLOR, CLICOLOR_FORCE         Enable color unless NO_COLOR is non-empty
  BAT_THEME, BAT_STYLE, BAT_TABS      Defaults for --theme, --style and --tabs
  BAT_LANGUAGE                        Default language when -l is absent
  BAT_PAGER, PAGER                    Default pager, BAT_PAGER first

Use -- before a FILE named -. With no FILE, standard input is read.";

pub(crate) fn command_spec() -> heme_cli::Spec {
let mut spec = heme_cli::root(Str::lit("hbat"), rt::text(&[&VERSION, &"\nA cat(1) clone with wings: syntax highlighting, git change marks and line ranges."]));
<Cli as heme_cli::Command>::spec(&mut spec, heme_cli::ROOT_CMD);
heme_cli::with_after_help(spec, AFTER_HELP)
}

pub(crate) fn help_text(spec: &heme_cli::Spec) -> Str {
heme_cli::help(spec, heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long)
}

/// Signs are range/width operators, never part of an unsigned operand.
pub(crate) fn cli_dec_u64(s: &str) -> Option<u64> {
let mut at: u64 = 0;
let n = match rt::bytes::parse_u64(s.as_bytes(), 10, &mut at) { Ok(v) => v, Err(_) => return None };
if at == s.len() as u64 {
Some(n)
} else {
None
}
}

pub(crate) fn set_component(style: &mut StyleFlags, name: &str, enabled: bool, list: &str) -> Result<(), Fault> {
match name {
"numbers" => { { style.numbers = enabled; }; Ok(()) },
"changes" => { { style.changes = enabled; }; Ok(()) },
"grid" => { { style.grid = enabled; }; Ok(()) },
"header" | "header-filename" => { { style.header_filename = enabled; }; Ok(()) },
"header-filesize" => { { style.header_filesize = enabled; }; Ok(()) },
"rule" => { { style.rule = enabled; }; Ok(()) },
"snip" => { { style.snip = enabled; }; Ok(()) },
_ => Err(Fault::Usage(rt::text(&[&"unknown style component in ", &list]))),
}
}

/// Apply a --style list to style: default/auto/full/plain replace it, a bare component starts
/// from plain and adds itself, +name and -name add or remove one component.
pub(crate) fn parse_style_str(s: &str, style: &mut StyleFlags) -> Result<(), Fault> {
let b = s.as_bytes();
if b.is_empty() {
return Err(Fault::Usage(Str::lit("empty --style value")));
}
let mut at: u64 = 0;
let mut reset: bool = false;
loop {
let end: u64 = rt::bytes::find_byte(b, at, b.len() as u64, b',');
if end == at {
return Err(Fault::Usage(rt::text(&[&"empty component in --style value ", &s])));
}
let c: u8 = b[at as usize];
if c == b'+' || c == b'-' {
set_component(style, &s[(at + 1) as usize..end as usize], c == b'+', s)?;
} else if slice_eq_str(b, at, end, "default") || slice_eq_str(b, at, end, "auto") {
*style = style_default();
reset = true;
} else if slice_eq_str(b, at, end, "full") {
*style = style_full();
reset = true;
} else if slice_eq_str(b, at, end, "plain") {
*style = style_plain();
reset = true;
} else {
if !reset {
*style = style_plain();
reset = true;
}
set_component(style, &s[at as usize..end as usize], true, s)?;
}
if end >= b.len() as u64 {
break;
}
at = end + 1;
};
Ok(())
}

/// One -r or -H spec: N, N:M, :M, N: (through EOF) or N:+K (through N+K, inclusive).
pub(crate) fn parse_range_str(s: &str) -> Result<LineRange, Fault> {
let b = s.as_bytes();
if b.is_empty() {
return Err(Fault::Usage(Str::lit("empty line range")));
}
match rt::bytes::find_byte_opt(b, b':') {
None => {
let n: u64 = match cli_dec_u64(s) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"invalid line number ", &s]))) };
if n == 0 {
return Err(Fault::Usage(Str::lit("line numbers start at 1")));
}
Ok(LineRange { start: n, end: n })
},
Some(i) => {
let mut start: u64 = 0;
if i > 0 {
start = match cli_dec_u64(&s[..i as usize]) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"invalid line range ", &s]))) };
if start == 0 {
return Err(Fault::Usage(Str::lit("line numbers start at 1")));
}
}
if i + 1 >= b.len() as u64 {
return Ok(LineRange { start, end: 0 });
}
// `N:+K` is inclusive in `bat 0.26.1`: `3:+3` is lines 3,4,5,6 and `3:+0` is line 3.
if b[(i + 1) as usize] == b'+' {
let k: u64 = match cli_dec_u64(&s[(i + 2) as usize..b.len()]) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"invalid line range ", &s]))) };
let lo: u64 = if start == 0 {
1
} else {
start
};
if k > u64::MAX - lo {
return Err(Fault::Usage(rt::text(&[&"line range ", &s, &" is out of bounds"])));
}
return Ok(LineRange { start: lo, end: lo + k });
}
let stop: u64 = match cli_dec_u64(&s[(i + 1) as usize..b.len()]) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"invalid line range ", &s]))) };
if stop == 0 {
return Err(Fault::Usage(Str::lit("line numbers start at 1")));
}
if stop < start {
return Err(Fault::Usage(Str::lit("a line range ends before it starts")));
}
Ok(LineRange { start, end: stop })
},
}
}

pub(crate) fn parse_tabs_value(s: &str, label: &str) -> Result<u64, Fault> {
let t: u64 = match cli_dec_u64(s) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&label, &" expects a number, not ", &s]))) };
if t > MAX_TABS {
return Err(Fault::Usage(rt::text(&[&label, &" value ", &s, &" exceeds maximum (", &MAX_TABS, &")"])));
}
Ok(t)
}

pub(crate) fn apply_terminal_width(s: &str, cfg: &mut Config) -> Result<(), Fault> {
let b = s.as_bytes();
if b.is_empty() {
return Err(Fault::Usage(Str::lit("--terminal-width needs a number")));
}
let relative = b[0] == b'+' || b[0] == b'-';
let start: u64 = if relative {
1
} else {
0
};
let width = match cli_dec_u64(&s[start as usize..b.len()]) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"invalid --terminal-width value ", &s]))) };
if width > MAX_TERMINAL_WIDTH || (!relative && width == 0) {
return Err(Fault::Usage(rt::text(&[&"invalid --terminal-width value ", &s])));
}
if relative {
cfg.terminal_width = None;
cfg.terminal_width_delta = if b[0] == b'-' {
0 - width as i64
} else {
width as i64
};
Ok(())
} else {
cfg.terminal_width = Some(width);
cfg.terminal_width_delta = 0;
Ok(())
}
}

pub(crate) fn apply_numbers(cfg: &mut Config) {
cfg.style = style_plain();
cfg.style.numbers = true;
cfg.style_explicit = true;
cfg.number_from_cli = true;
// `bat`'s `-n` cancels an earlier `-p`/`-pp` the way `-p` cancels `-n`: the plain count
// starts over, and a `-pp` "no pager" returns to the last `--paging` value (or `auto`).
cfg.plain_count = 0;
if matches!(cfg.paging, PagingWhen::Never) {
cfg.paging = cfg.paging_request.unwrap_or(PagingWhen::Auto);
}
}

/// `bat`'s `-p` overrides an earlier `-n` (but `-n` after `-p` wins), so the plain flag
/// clears `number_from_cli` exactly where it clears the style. A second `-p` turns paging off
/// until a later `-n` restores `paging_request`.
pub(crate) fn apply_plain(cfg: &mut Config) {
if cfg.plain_count < 255 {
cfg.plain_count += 1;
}
cfg.style = style_plain();
cfg.style_explicit = true;
cfg.number_from_cli = false;
if cfg.plain_count >= 2 {
cfg.paging = PagingWhen::Never;
}
}

/// `--diff` narrows the output to changed regions; change markers only appear when the style
/// itself carries `changes` (`bat`'s default style already does, an explicit `--style=numbers` does
/// not).
pub(crate) fn apply_diff(cfg: &mut Config) {
cfg.diff_only = true;
if !cfg.style_explicit {
cfg.style.changes = true;
}
}

/// A default that is only a default when it has a value: an empty `BAT_THEME` names nothing.
pub(crate) fn env_default(name: &str) -> Option<Str> {
let Some(v) = rt::sys::env::var(name) else {
return None;
};
if v.is_empty() {
None
} else {
Some(v)
}
}

/// The variable's value verbatim, present even when empty. `BAT_PAGER=""` is an instruction to
/// page with nothing, which is how `bat` spells "do not page"; it must not fall through to
/// `PAGER` or the default pager.
pub(crate) fn env_present(name: &str) -> Option<Str> {
rt::sys::env::var(name)
}

/// Read the environment defaults into `cfg`. `defer_style` and `defer_tabs` are set when argv
/// replaces that whole setting later (`-n`, `-p` or a bare `--style` value; any `--tabs`), so an
/// invalid `BAT_STYLE`/`BAT_TABS` is never parsed and never validated for a value nobody reads.
pub(crate) fn apply_env(cfg: &mut Config, defer_style: bool, defer_tabs: bool) -> Result<(), Fault> {
cfg.theme = env_default("BAT_THEME");
cfg.language = env_default("BAT_LANGUAGE");
cfg.pager = env_present("BAT_PAGER");
if matches!(cfg.pager, None) {
cfg.pager = env_present("PAGER");
}
if !defer_style {
if let Some(v) = env_default("BAT_STYLE") {
parse_style_str(&v, &mut cfg.style)?;
cfg.style_explicit = true;
}
}
if !defer_tabs {
if let Some(v) = env_default("BAT_TABS") {
cfg.tabs = parse_tabs_value(&v, "BAT_TABS")?;
}
};
Ok(())
}

/// `true` when argv replaces the whole style, so `BAT_STYLE` is never consulted: the `-n` and
/// `-p` aliases set a style outright, and `--style=full` (or any value without a `+`/`-` lead)
/// starts a new one. A `+name`/`-name` only edits the environment-derived style, so that one still
/// needs — and validates — `BAT_STYLE`.
pub(crate) fn cli_replaces_style(m: &heme_cli::Matches) -> bool {
for hit in m.hits.iter() {
let f = m.spec.field(hit.arg);
if f == "number" || f == "plain" {
return true;
} else if f == "style" {
let text = hit.text.as_deref().unwrap_or("");
if text.is_empty() || (text.as_bytes()[0] != b'+' && text.as_bytes()[0] != b'-') {
return true;
}
}
}
false
}

/// The first action wins even inside a short-option cluster.
pub(crate) fn early_action(m: &heme_cli::Matches) -> Option<CliAction> {
for hit in m.hits.iter() {
let f = m.spec.field(hit.arg);
if f == "help" {
return Some(CliAction::Help(help_text(&m.spec)));
} else if f == "version" {
return Some(CliAction::Version);
} else if f == "list_languages" {
return Some(CliAction::ListLanguages);
} else if f == "list_themes" {
return Some(CliAction::ListThemes);
}
}
None
}

/// These options interact across fields, even inside a cluster (`-ppnp`). Read the
/// matcher's ordered hits rather than reconstructing their order from final values.
pub(crate) fn apply_ordered(m: &heme_cli::Matches, paging: &[PagingWhen], cfg: &mut Config) -> Result<(), Fault> {
let mut paging_idx: u64 = 0;
for hit in m.hits.iter() {
let field: Str = Str::from(&*m.spec.field(hit.arg));
match field.as_str() {
"number" => apply_numbers(cfg),
"plain" => apply_plain(cfg),
"style" => {
let mut parsed: StyleFlags = cfg.style;
parse_style_str(hit.text.as_deref().unwrap_or(""), &mut parsed)?;
// An active -n or -p forces its own style but never suppresses validation.
if !cfg.number_from_cli && cfg.plain_count == 0 {
cfg.style = parsed;
}
cfg.style_explicit = true;
},
"paging" => {
let mode = paging[paging_idx as usize];
paging_idx += 1;
cfg.paging = mode;
cfg.paging_request = Some(mode);
},
_ => {},
}
}
Ok(())
}

pub(crate) fn apply_options(c: &Cli, cfg: &mut Config) -> Result<(), Fault> {
cfg.show_all = c.show_all;
cfg.squeeze_blank = c.squeeze_blank;
if c.diff {
apply_diff(cfg);
}
if let Some(v) = &c.language {
cfg.language = Some(rt::owned(&v));
}
if let Some(v) = &c.theme {
cfg.theme = Some(rt::owned(&v));
}
if let Some(v) = &c.pager {
cfg.pager = Some(rt::owned(&v));
}
for &v in c.wrap.iter() {
cfg.wrap = v;
}
for &v in c.color.iter() {
cfg.color = v;
}
for &v in c.decorations.iter() {
cfg.decorations = v;
}
for &v in c.strip_ansi.iter() {
cfg.strip_ansi = v;
}
for &v in c.nonprintable_notation.iter() {
cfg.show_all_notation = v;
}
for v in c.tabs.iter() {
cfg.tabs = parse_tabs_value(v, "--tabs")?;
}
for v in c.terminal_width.iter() {
apply_terminal_width(v, cfg)?;
}
for v in c.diff_context.iter() {
cfg.diff_context = match cli_dec_u64(v) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"--diff-context expects a number, not ", &v]))) };
}
for v in c.squeeze_limit.iter() {
cfg.squeeze_limit = match cli_dec_u64(v) { Some(v) => v, None => return Err(Fault::Usage(rt::text(&[&"--squeeze-limit expects a number, not ", &v]))) };
}
for v in c.line_range.iter() {
cfg.ranges.push(parse_range_str(v)?);
}
for v in c.highlight_line.iter() {
cfg.highlight_lines.push(parse_range_str(v)?);
}
for v in c.file_name.iter() {
cfg.file_names.push(rt::owned(&v));
}
for op in c.files.iter() {
cfg.inputs.push(InputSpec { path: op.path.display_safe(), os_path: op.path.clone(), is_stdin: op.is_stdin() });
}
Ok(())
}

/// Parse argv[1..]. Only a run needs environment defaults; apply flags on top of them.
/// A bare - is stdin until --, where it names a literal file.
pub fn parse_cli_args(raw_words: &Vec<Bytes>) -> Result<CliAction, Fault> {
let mut cfg: Config = Config { inputs: Vec::new(), file_names: Vec::new(), style: style_default(), style_explicit: false, plain_count: 0, number_from_cli: false, color: ColorMode::Auto, decorations: DecoWhen::Auto, paging: PagingWhen::Auto, paging_request: None, pager: None, language: None, theme: None, ranges: Vec::new(), highlight_lines: Vec::new(), show_all: false, show_all_notation: ShowAllNotation::Unicode, tabs: 0, wrap: WrapMode::Auto, terminal_width: None, terminal_width_delta: 0, diff_only: false, diff_context: 2, squeeze_blank: false, squeeze_limit: 1, strip_ansi: StripAnsiMode::Auto };
let m: heme_cli::Matches = match heme_cli::matches_bytes(command_spec(), raw_words) { Ok(v) => v, Err(heme_cli::Usage { message, .. }) => return Err(Fault::Usage(message.clone())), };
let c: Cli = match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) { Ok(v) => v, Err(heme_cli::Usage { message, .. }) => return Err(Fault::Usage(message)), };
let action = early_action(&m);
// `--help`, `--version` and the listings never read a display default, so they never parse
// one either: a broken `BAT_TABS` cannot keep the help text from printing.
if matches!(action, None) {
let defer_tabs: bool = !c.tabs.is_empty();
apply_env(&mut cfg, cli_replaces_style(&m), defer_tabs)?;
}
apply_ordered(&m, &c.paging, &mut cfg)?;
apply_options(&c, &mut cfg)?;
if let Some(early) = &action {
return Ok(early.clone());
}
if cfg.inputs.is_empty() {
cfg.inputs.push(InputSpec { path: Str::lit("-"), os_path: rt::OsPath::from_str("-"), is_stdin: true });
}
Ok(CliAction::Run(cfg))
}
