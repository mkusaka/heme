//! `apps/bgrep/cli.blood`.
use crate::*;

#[derive(Clone, Debug)]
pub enum Fault {
Usage(Str),
Help,
Version,
TypeList,
}

/// Stdout flushing mode: auto line-buffers interactive terminals (`is_tty(1)`).
#[derive(Clone, Copy, Debug)]
pub enum BufferMode {
Auto,
Line,
Block,
}

#[derive(Clone, Copy, Debug)]
pub enum Mode {
Lines,
Files,
Count,
CountMatches,
List,
FilesWithoutMatch,
}

/// Case-folding policy chosen by `-s`, `-i`, and `-S`; the last flag on the command line wins.
#[derive(Clone, Copy, Debug)]
pub enum CaseMode {
Sensitive,
Insensitive,
Smart,
}

/// Regex engine policy chosen by `-P`/`--pcre2`, `--no-pcre2`, `--auto-hybrid-regex`, and `--engine`.
#[derive(Clone, Copy, Debug)]
pub enum RegexEngine {
Default,
Pcre2,
Auto,
}

/// File byte encoding mode chosen by `-E`/`--encoding` and `--no-encoding`.
#[derive(Clone, Copy, Debug)]
pub enum Encoding {
Auto,
None,
Utf8,
Utf16,
Utf16Le,
Utf16Be,
Latin1,
Windows1252,
}

/// Which binary check a named file gets, mirroring ripgrep's memory-map choice: `Always` (its
/// mapped slice, NUL-checked only in the first 64 KiB), `Never` (its 64 KiB read buffer), or
/// `Auto`, which [[mmap_for_run]] settles once per run into one of the other two.
#[derive(Clone, Copy, Debug)]
pub enum MmapMode {
Auto,
Always,
Never,
}

/// Whether printed paths carry an OSC-8 hyperlink (`--hyperlink-format`): `none`, or the default
/// `file://` target that terminals and editors turn into a clickable path.
#[derive(Clone, Copy, Debug)]
pub enum HyperlinkFormat {
None,
Default,
}

/// Output ordering chosen by `--sort`/`--sortr` (`None` by default, matching `rg`): path
/// order, or file metadata ascending (`Modified`/`Accessed`/`Created`) with the `*Rev` twins
/// descending. The `Path` family streams through the walker; the metadata family collects every
/// path first because a file's time is only known after `stat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMode {
None,
Path,
PathRev,
Modified,
ModifiedRev,
Accessed,
AccessedRev,
Created,
CreatedRev,
}

/// The metadata key `--sort` names, independent of direction (see [[SortMode.key]]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
None,
Path,
Modified,
Accessed,
Created,
}

/// Foreground or background color configured via `--colors`.
#[derive(Clone, Copy, Debug)]
pub enum TermColor {
None,
Ansi(u8),
Ansi256(u8),
Rgb { r: u8, g: u8, b: u8 },
}

/// Terminal attributes for one `--colors` output role (`path`, `line`, `column`, `match`, `highlight`).
#[derive(Clone, Copy, Debug)]
pub struct ColorSpec {
pub fg: TermColor,
pub bg: TermColor,
pub bold: bool,
pub italic: bool,
pub underline: bool,
pub intense: bool,
}

impl ColorSpec {
#[inline]
pub fn is_empty(self) -> bool {
matches!(self.fg, TermColor::None) && matches!(self.bg, TermColor::None) && !self.bold && !self.italic && !self.underline
}
}

impl ColorSpec {
#[inline]
pub fn default_path() -> ColorSpec {
ColorSpec { fg: TermColor::Ansi(5), bg: TermColor::None, bold: false, italic: false, underline: false, intense: false }
}
}

impl ColorSpec {
#[inline]
pub fn default_line() -> ColorSpec {
ColorSpec { fg: TermColor::Ansi(2), bg: TermColor::None, bold: false, italic: false, underline: false, intense: false }
}
}

impl ColorSpec {
#[inline]
pub fn default_match() -> ColorSpec {
ColorSpec { fg: TermColor::Ansi(1), bold: true, bg: TermColor::None, italic: false, underline: false, intense: false }
}
}

/// All five ripgrep `--colors` role specs (`copy` so `Format` carries them with zero allocation).
#[derive(Clone, Copy, Debug)]
pub struct ColorSpecs {
pub path: ColorSpec,
pub line: ColorSpec,
pub column: ColorSpec,
pub matched: ColorSpec,
pub highlight: ColorSpec,
}

impl ColorSpecs {
#[inline]
pub fn default() -> ColorSpecs {
ColorSpecs { path: ColorSpec::default_path(), line: ColorSpec::default_line(), column: ColorSpec { fg: TermColor::None, bg: TermColor::None, bold: false, italic: false, underline: false, intense: false }, matched: ColorSpec::default_match(), highlight: ColorSpec { fg: TermColor::None, bg: TermColor::None, bold: false, italic: false, underline: false, intense: false } }
}
}

pub(crate) fn parse_color_u8(text: &str) -> Option<u8> {
if text.is_empty() {
return None;
}
if text.len() >= 3 && text.as_bytes()[0] == b'0' && (text.as_bytes()[1] == b'x' || text.as_bytes()[1] == b'X') {
let mut n: u64 = 0;
for i in 2..text.len() as u64 {
let c: u8 = text.as_bytes()[i as usize];
let d: u64 = if c >= b'0' && c <= b'9' {
(c - b'0') as u64
} else if c >= b'a' && c <= b'f' {
(c - b'a') as u64 + 10
} else if c >= b'A' && c <= b'F' {
(c - b'A') as u64 + 10
} else {
return None;
};
n = n * 16 + d;
if n > 255 {
return None;
}
}
return Some(n as u8);
}
let mut n: u64 = 0;
for i in 0..text.len() as u64 {
let c: u8 = text.as_bytes()[i as usize];
if c < b'0' || c > b'9' {
return None;
}
n = n * 10 + (c - b'0') as u64;
if n > 255 {
return None;
}
}
Some(n as u8)
}

pub(crate) fn parse_term_color(arg: &str, raw_spec: &str) -> Result<TermColor, Fault> {
if arg == "black" {
return Ok(TermColor::Ansi(0));
}
if arg == "red" {
return Ok(TermColor::Ansi(1));
}
if arg == "green" {
return Ok(TermColor::Ansi(2));
}
if arg == "yellow" {
return Ok(TermColor::Ansi(3));
}
if arg == "blue" {
return Ok(TermColor::Ansi(4));
}
if arg == "magenta" {
return Ok(TermColor::Ansi(5));
}
if arg == "cyan" {
return Ok(TermColor::Ansi(6));
}
if arg == "white" {
return Ok(TermColor::Ansi(7));
}
let comma1: u64 = rt::bytes::find_byte(arg.as_bytes(), 0, arg.len() as u64, 44);
if comma1 < arg.len() as u64 {
let comma2: u64 = rt::bytes::find_byte(arg.as_bytes(), comma1 + 1, arg.len() as u64, 44);
if comma2 >= arg.len() as u64 || rt::bytes::find_byte(arg.as_bytes(), comma2 + 1, arg.len() as u64, 44) < arg.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: invalid RGB color in '", &raw_spec, &"'"])));
}
let Some(r) = parse_color_u8(&arg[..comma1 as usize]) else {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: invalid RGB color in '", &raw_spec, &"'"])));
};
let Some(g) = parse_color_u8(&arg[(comma1 + 1) as usize..comma2 as usize]) else {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: invalid RGB color in '", &raw_spec, &"'"])));
};
let Some(b) = parse_color_u8(&arg[(comma2 + 1) as usize..arg.len()]) else {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: invalid RGB color in '", &raw_spec, &"'"])));
};
return Ok(TermColor::Rgb { r, g, b });
}
if !arg.is_empty() {
let b0: u8 = arg.as_bytes()[0];
if b0 >= b'0' && b0 <= b'9' {
if let Some(n) = parse_color_u8(arg) {
return Ok(TermColor::Ansi256(n));
}
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized ansi256 color '", &arg, &"'"])));
}
}
Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized color name '", &arg, &"'"])))
}

pub(crate) fn apply_role_spec(spec: &mut ColorSpec, rest: &str, raw_spec: &str) -> Result<(), Fault> {
if rest == "none" {
*spec = ColorSpec { fg: TermColor::None, bg: TermColor::None, bold: false, italic: false, underline: false, intense: false };
return Ok(());
}
let c2: u64 = rt::bytes::find_byte(rest.as_bytes(), 0, rest.len() as u64, 58);
if c2 >= rest.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized color spec '", &raw_spec, &"'"])));
}
let attr = &rest[..c2 as usize];
let arg = &rest[(c2 + 1) as usize..rest.len()];
if arg.is_empty() || rt::bytes::find_byte(arg.as_bytes(), 0, arg.len() as u64, 58) < arg.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized color spec '", &raw_spec, &"'"])));
}
if attr == "fg" {
spec.fg = parse_term_color(arg, raw_spec)?;
Ok(())
} else if attr == "bg" {
spec.bg = parse_term_color(arg, raw_spec)?;
Ok(())
} else if attr == "style" {
if arg == "bold" {
spec.bold = true;
Ok(())
} else if arg == "nobold" {
spec.bold = false;
Ok(())
} else if arg == "intense" {
spec.intense = true;
Ok(())
} else if arg == "nointense" {
spec.intense = false;
Ok(())
} else if arg == "underline" {
spec.underline = true;
Ok(())
} else if arg == "nounderline" {
spec.underline = false;
Ok(())
} else if arg == "italic" {
spec.italic = true;
Ok(())
} else if arg == "noitalic" {
spec.italic = false;
Ok(())
} else {
Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized style attribute '", &arg, &"'"])))
}
} else {
Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized attribute '", &attr, &"'"])))
}
}

/// Validates and applies one `--colors TYPE:ATTR:VALUE` (or `TYPE:none`) spec into `specs`.
pub fn apply_color_spec(specs: &mut ColorSpecs, val: &str) -> Result<(), Fault> {
if val.is_empty() {
return Err(usage_err(Str::lit("hgrep: error parsing flag --colors: invalid empty color spec")));
}
let c1: u64 = rt::bytes::find_byte(val.as_bytes(), 0, val.len() as u64, 58);
if c1 >= val.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized color spec '", &val, &"'"])));
}
let role = &val[..c1 as usize];
let rest = &val[(c1 + 1) as usize..val.len()];
if role == "path" {
apply_role_spec(&mut specs.path, rest, val)
} else if role == "line" {
apply_role_spec(&mut specs.line, rest, val)
} else if role == "column" {
apply_role_spec(&mut specs.column, rest, val)
} else if role == "match" {
apply_role_spec(&mut specs.matched, rest, val)
} else if role == "highlight" {
apply_role_spec(&mut specs.highlight, rest, val)
} else {
Err(usage_err(rt::text(&[&"hgrep: error parsing flag --colors: unrecognized output type '", &role, &"'"])))
}
}

#[derive(Clone, Debug)]
pub struct Options {
pub mode: Mode,
pub json: bool,
pub hidden: bool,
pub no_ignore: bool,
pub no_ignore_vcs: bool,
pub no_ignore_parent: bool,
pub no_require_git: bool,
pub follow: bool,
pub vimgrep: bool,
pub stats: bool,
pub passthru: bool,
pub crlf: bool,
pub ignore_case: bool,
pub fixed: bool,
pub no_messages: bool,
pub quiet: bool,
pub invert: bool,
pub word: bool,
pub line_regexp: bool,
pub only_matching: bool,
pub text: bool,
pub binary: bool,
pub search_zip: bool,
pub encoding: Encoding,
pub cache: Option<bool>,
pub fragments: Option<FragmentCache>,
pub mmap: MmapMode,
/// Whether serial walked regular files in `HUGE..=WALK_MMAP_MAX` may use read-only `mmap` on Linux (disabled by `--no-mmap`).
pub walk_mmap: bool,
pub multiline: bool,
/// Preserve `-U` when `--null-data` selects the record scanner.
pub multiline_requested: bool,
pub multiline_dotall: bool,
pub engine: RegexEngine,
pub include_zero: bool,
pub max_columns_preview: bool,
pub trim: bool,
pub with_filename: bool,
pub line_number: bool,
pub heading: bool,
pub null_sep: bool,
pub null_data: bool,
pub path_separator: Option<u8>,
pub hyperlink: HyperlinkFormat,
pub column: bool,
pub byte_offset: bool,
pub explicit_filename: bool,
pub explicit_line_number: bool,
pub explicit_heading: bool,
pub explicit_column: bool,
pub implicit_root: bool,
/// Whether the pattern came from the first positional operand (rather than `-e`/`-f`).
pub pattern_from_positional: bool,
pub sort_mode: SortMode,
pub buffer: BufferMode,
pub color: ColorMode,
pub colors: ColorSpecs,
pub before: u64,
pub after: u64,
pub threads: u64,
pub limit: Option<u64>,
pub max_depth: Option<u64>,
pub max_filesize: Option<u64>,
pub max_columns: Option<u64>,
pub replace: Option<Str>,
pub case_mode: CaseMode,
pub field_sep: FieldSep,
pub field_context_sep: FieldSep,
pub context_separator: Option<Str>,
pub glob_case_insensitive: bool,
pub no_glob_case_insensitive: bool,
pub no_unicode: bool,
// Ignore-rule hooks parsed now, wired into `pkg/walk` by the walk lane: each is one line of
// `walk.Options` plumbing, never a second code path.
pub no_ignore_dot: bool,
pub no_ignore_global: bool,
pub no_ignore_exclude: bool,
pub no_ignore_files: bool,
pub ignore_file_case_insensitive: bool,
pub one_file_system: bool,
pub query: Str,
pub patterns: Vec<Str>,
pub pattern_files: Vec<Str>,
pub raw_pattern_files: Vec<OsPath>,
pub ignore_files: Vec<Str>,
pub raw_ignore_files: Vec<OsPath>,
pub roots: Vec<Bytes>,
pub globs: Vec<heme_walk::Glob>,
pub types: TypeFilter,
}

impl Options {
pub fn new() -> Options {
Options { types: TypeFilter::empty(), context_separator: Some(Str::lit("--")), mode: Mode::Lines, json: false, hidden: false, no_ignore: false, no_ignore_vcs: false, no_ignore_parent: false, no_require_git: false, follow: false, vimgrep: false, stats: false, passthru: false, crlf: false, ignore_case: false, fixed: false, no_messages: false, quiet: false, invert: false, word: false, line_regexp: false, only_matching: false, text: false, binary: false, search_zip: false, encoding: Encoding::Auto, cache: None, fragments: None, mmap: MmapMode::Auto, walk_mmap: false, multiline: false, multiline_requested: false, multiline_dotall: false, engine: RegexEngine::Default, include_zero: false, max_columns_preview: false, trim: false, with_filename: true, line_number: true, heading: false, null_sep: false, null_data: false, path_separator: None, hyperlink: HyperlinkFormat::None, column: false, byte_offset: false, explicit_filename: false, explicit_line_number: false, explicit_heading: false, explicit_column: false, implicit_root: false, pattern_from_positional: false, sort_mode: SortMode::None, buffer: BufferMode::Auto, color: ColorMode::Auto, colors: ColorSpecs::default(), before: 0, after: 0, threads: 0, limit: None, max_depth: None, max_filesize: None, max_columns: None, replace: None, case_mode: CaseMode::Sensitive, field_sep: FieldSep { custom: false, bytes: Bytes::new() }, field_context_sep: FieldSep { custom: false, bytes: Bytes::new() }, glob_case_insensitive: false, no_glob_case_insensitive: false, no_unicode: false, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, one_file_system: false, query: Str::new(), patterns: Vec::new(), pattern_files: Vec::new(), raw_pattern_files: Vec::new(), ignore_files: Vec::new(), raw_ignore_files: Vec::new(), roots: Vec::new(), globs: Vec::new() }
}
}

impl Options {
#[inline]
pub fn is_sorted(&self) -> bool {
!matches!(self.sort_mode, SortMode::None)
}
}

impl SortMode {
/// The metadata key `o.sort_mode` orders by ([[SortKey.None]] means `--sort none`).
pub fn key(self) -> SortKey {
match self {
SortMode::None => SortKey::None,
SortMode::Path | SortMode::PathRev => SortKey::Path,
SortMode::Modified | SortMode::ModifiedRev => SortKey::Modified,
SortMode::Accessed | SortMode::AccessedRev => SortKey::Accessed,
SortMode::Created | SortMode::CreatedRev => SortKey::Created,
}
}
}

impl SortMode {
/// Whether `m` orders descending (`--sortr`).
#[inline]
pub fn reverse(self) -> bool {
matches!(self, SortMode::PathRev) || matches!(self, SortMode::ModifiedRev) || matches!(self, SortMode::AccessedRev) || matches!(self, SortMode::CreatedRev)
}
}

impl Options {
/// Whether `o` asks for a metadata order, which needs every path collected before searching.
#[inline]
pub fn sorts_by_time(&self) -> bool {
matches!(self.sort_mode.key(), SortKey::Modified) || matches!(self.sort_mode.key(), SortKey::Accessed) || matches!(self.sort_mode.key(), SortKey::Created)
}
}

impl Options {
/// Whether `-q` can short-circuit after the first match (`false` under `--stats` or `--json`).
#[inline]
pub fn stop_on_match(&self) -> bool {
self.quiet && !self.stats && !self.json
}
}

#[derive(Debug)]
pub(crate) struct BgrepCli {
pub type_list: bool,
pub no_encoding: bool,
pub json: bool,
pub files: bool,
pub count: bool,
pub count_matches: bool,
pub include_zero: bool,
pub no_include_zero: bool,
pub files_with_matches: bool,
pub files_without_match: bool,
pub hidden: bool,
pub no_hidden: bool,
pub no_ignore: bool,
pub no_ignore_vcs: bool,
pub no_ignore_parent: bool,
pub no_require_git: bool,
pub follow: bool,
pub no_follow: bool,
// ripgrep's memory-map switch, which decides how far a named file is checked for NUL ([[MmapMode]]).
pub mmap: bool,
pub no_mmap: bool,
pub cache: bool,
pub no_cache: bool,
pub vimgrep: bool,
pub stats: bool,
pub passthru: bool,
pub trim: bool,
pub crlf: bool,
pub no_crlf: bool,
pub unrestricted: bool,
pub ignore_case: bool,
pub case_sensitive: bool,
pub smart_case: bool,
pub fixed_strings: bool,
pub multiline: bool,
pub no_multiline: bool,
pub multiline_dotall: bool,
pub no_multiline_dotall: bool,
pub pcre2: bool,
pub no_pcre2: bool,
pub auto_hybrid_regex: bool,
pub text: bool,
pub binary: bool,
pub search_zip: bool,
pub no_search_zip: bool,
pub no_messages: bool,
pub invert_match: bool,
pub word_regexp: bool,
pub line_regexp: bool,
pub only_matching: bool,
pub quiet: bool,
pub pretty: bool,
pub null_sep: bool,
pub null_data: bool,
pub path_separator: Option<Str>,
pub hyperlink_format: Option<Str>,
pub no_unicode: bool,
pub no_pcre2_unicode: bool,
// rg's positive twins share one global Unicode switch across engines: the four flags' last
// appearance wins, so `--no-unicode --unicode` folds Unicode and the reverse stays ASCII.
pub unicode: bool,
pub pcre2_unicode: bool,
pub no_glob_case_insensitive: bool,
pub no_ignore_dot: bool,
pub no_ignore_global: bool,
pub no_ignore_exclude: bool,
pub no_ignore_files: bool,
pub ignore_file_case_insensitive: bool,
pub one_file_system: bool,
pub require_git: bool,
pub column: bool,
pub no_column: bool,
pub byte_offset: bool,
pub no_byte_offset: bool,
pub no_config: bool,
pub heading: bool,
pub no_heading: bool,
pub with_filename: bool,
pub no_filename: bool,
pub line_number: bool,
pub no_line_number: bool,
pub max_columns_preview: bool,
pub no_max_columns_preview: bool,
pub line_buffered: bool,
pub block_buffered: bool,
pub threads: Option<Str>,
pub sort: Vec<Str>,
pub sortr: Vec<Str>,
pub sort_files: bool,
pub no_sort_files: bool,
pub after_context: Option<Str>,
pub before_context: Option<Str>,
pub context: Option<Str>,
pub max_count: Option<Str>,
pub max_depth: Option<Str>,
pub maxdepth: Option<Str>,
pub max_filesize: Option<Str>,
pub max_columns: Option<Str>,
pub replace: Option<Str>,
pub color: Option<Str>,
pub colors: Vec<Str>,
pub field_match_separator: Option<Str>,
pub field_context_separator: Option<Str>,
pub context_separator: Option<Str>,
pub no_context_separator: bool,
pub glob: Vec<Str>,
pub glob_not: Vec<Str>,
pub iglob: Vec<Str>,
pub glob_case_insensitive: bool,
pub ignore_file: Vec<OsPath>,
pub type_add: Vec<Str>,
pub type_clear: Vec<Str>,
pub want_type: Vec<Str>,
pub type_not: Vec<Str>,
pub encoding: Option<Str>,
pub engine: Option<Str>,
pub regexp: Vec<Str>,
pub file: Vec<OsPath>,
pub positionals: Vec<OsPath>,
}

pub(crate) fn usage_err(msg: Str) -> Fault {
Fault::Usage(msg)
}

/// `--path-separator`'s value with its C escapes unescaped via `unescape_field_sep` (matching
/// `rg`'s `bstr::unescape_bytes` rules, including malformed `\x` consuming failed nibble byte(s)
/// before resuming). Returns the last unescaped byte (or `0` when empty) and the byte count,
/// which is the length `rg` measures; bytes are raw, so `\x80` is one byte.
pub fn unescape_sep(raw: &str) -> (u8, u64) {
let out: Bytes = unescape_field_sep(raw);
let n: u64 = out.len() as u64;
if n == 0 {
(0, 0)
} else {
((&out)[(n - 1) as usize], n)
}
}

/// Unescapes `--field-match-separator` and `--field-context-separator` values using ripgrep's
/// (`bstr::unescape_bytes`) rules: `\0`, `\\`, `\r`, `\n`, `\t`, and `\xHH` (two ASCII hex digits,
/// producing any raw byte `0x00..=0xff`, including non-UTF-8). Any other escape stays literal; a
/// malformed `\x` consumes the failed first byte (and, when the first byte is a hex digit, the
/// failed second byte) before resuming scanning.
pub fn unescape_field_sep(raw: &str) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(raw.len());
let mut i: u64 = 0;
while i < raw.len() as u64 {
let c: u8 = raw.as_bytes()[i as usize];
i += 1;
if c != b'\\' || i >= raw.len() as u64 {
rt::push_byte(&mut out, c);
continue;
}
let e: u8 = raw.as_bytes()[i as usize];
i += 1;
if e == b'0' {
rt::push_byte(&mut out, 0);
} else if e == b'\\' {
rt::push_byte(&mut out, b'\\');
} else if e == b'r' {
rt::push_byte(&mut out, 13);
} else if e == b'n' {
rt::push_byte(&mut out, 10);
} else if e == b't' {
rt::push_byte(&mut out, 9);
} else if e == b'x' {
if i >= raw.len() as u64 {
rt::push_bytes(&mut out, b"\\x");
} else {
let b1: u8 = raw.as_bytes()[i as usize];
i += 1;
match rt::enc::hex_nibble(b1) {
None => {
rt::push_bytes(&mut out, b"\\x");
rt::push_byte(&mut out, b1);
},
Some(hi) => if i >= raw.len() as u64 {
rt::push_bytes(&mut out, b"\\x");
rt::push_byte(&mut out, b1);
} else {
let b2: u8 = raw.as_bytes()[i as usize];
i += 1;
match rt::enc::hex_nibble(b2) {
None => {
rt::push_bytes(&mut out, b"\\x");
rt::push_byte(&mut out, b1);
rt::push_byte(&mut out, b2);
},
Some(lo) => rt::push_byte(&mut out, hi * 16 + lo),
}
},
}
}
} else {
rt::push_byte(&mut out, b'\\');
rt::push_byte(&mut out, e);
}
}
out
}

/// Raw byte separator for `--field-match-separator` and `--field-context-separator`.
/// Leaves `bytes` unallocated until explicitly set so default `:` / `-` options allocate nothing.
#[derive(Clone, Debug)]
pub struct FieldSep {
pub custom: bool,
pub bytes: Bytes,
}

impl FieldSep {
#[inline]
pub fn or_default<'a>(&'a self, fallback: &'a [u8]) -> &'a [u8] {
if self.custom {
&self.bytes[..]
} else {
fallback
}
}
}

#[inline]
pub(crate) fn clone_field_sep(s: &FieldSep) -> FieldSep {
if s.custom {
FieldSep { custom: true, bytes: rt::clone_vec(&s.bytes) }
} else {
FieldSep { custom: false, bytes: Bytes::new() }
}
}

#[inline]
pub(crate) fn field_sep_bytes(opts: &Options) -> &[u8] {
opts.field_sep.or_default(b":")
}

#[inline]
pub(crate) fn field_context_sep_bytes(opts: &Options) -> &[u8] {
opts.field_context_sep.or_default(b"-")
}

/// Parses `-E`/`--encoding` value (case-insensitive) matching ripgrep's encoding aliases.
pub fn parse_encoding_mode(val: &str) -> Result<Encoding, Fault> {
let low: Str = rt::text::ascii_lower_str(val);
if low == "auto" {
Ok(Encoding::Auto)
} else if low == "none" {
Ok(Encoding::None)
} else if low == "utf-8" || low == "utf8" {
Ok(Encoding::Utf8)
} else if low == "utf-16" || low == "utf16" {
Ok(Encoding::Utf16)
} else if low == "utf-16le" || low == "utf16le" {
Ok(Encoding::Utf16Le)
} else if low == "utf-16be" || low == "utf16be" {
Ok(Encoding::Utf16Be)
} else if low == "latin1" || low == "latin-1" || low == "iso-8859-1" || low == "iso_8859_1" || low == "l1" || low == "iso-ir-100" || low == "cp819" || low == "ibm819" {
Ok(Encoding::Latin1)
} else if low == "windows-1252" || low == "cp1252" || low == "win1252" || low == "x-cp1252" || low == "ascii" || low == "us-ascii" || low == "ansi_x3.4-1968" {
Ok(Encoding::Windows1252)
} else {
Err(usage_err(rt::text(&[&"hgrep: error parsing flag -E: unknown encoding '", &val, &"'"])))
}
}

/// Parses `--engine` value (`default`, `pcre2`, or `auto`).
pub fn parse_engine_mode(val: &str) -> Result<RegexEngine, Fault> {
if val == "default" {
Ok(RegexEngine::Default)
} else if val == "pcre2" {
Ok(RegexEngine::Pcre2)
} else if val == "auto" {
Ok(RegexEngine::Auto)
} else {
Err(usage_err(rt::text(&[&"hgrep: error parsing flag --engine: unrecognized regex engine '", &val, &"'"])))
}
}

/// A count argument: optional leading `+` followed by decimal digits; rejects overflow past `u64.MAX`.
pub fn count_value(text: &str, flag: &str) -> Result<u64, Fault> {
let start: u64 = if !text.is_empty() && text.as_bytes()[0] == b'+' {
1
} else {
0
};
if start >= text.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: invalid number '", &text, &"' for '", &flag, &"'"])));
}
let mut n: u64 = 0;
for i in start..text.len() as u64 {
let c: u8 = text.as_bytes()[i as usize];
if c < b'0' || c > b'9' {
return Err(usage_err(rt::text(&[&"hgrep: invalid number '", &text, &"' for '", &flag, &"'"])));
}
let d: u64 = (c - b'0') as u64;
if n > (u64::MAX - d) / 10 {
return Err(usage_err(rt::text(&[&"hgrep: invalid number '", &text, &"' for '", &flag, &"': number too large"])));
}
n = n * 10 + d;
}
Ok(n)
}

/// Validates a `--glob` / `-g` pattern for syntax errors that ripgrep rejects with exit code 2.
pub fn validate_glob(raw: &str) -> Result<(), Fault> {
let mut i: u64 = if !raw.is_empty() && raw.as_bytes()[0] == b'!' {
1
} else {
0
};
let mut brace_depth: u64 = 0;
while i < raw.len() as u64 {
let c: u8 = raw.as_bytes()[i as usize];
if c == b'\\' {
if i + 1 >= raw.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing glob '", &raw, &"': dangling '\\'"])));
}
i += 2;
continue;
}
if c == b'[' {
i += 1;
if i < raw.len() as u64 && (raw.as_bytes()[i as usize] == b'!' || raw.as_bytes()[i as usize] == b'^') {
i += 1;
}
let body_start: u64 = i;
let mut closed: bool = false;
let mut has_prev: bool = false;
let mut prev_cp: u32 = 0;
while i < raw.len() as u64 {
let b: u8 = raw.as_bytes()[i as usize];
// A POSIX class (`[[:alpha:]]`) owns its inner `[:name:]`, so its `]` never closes
// the outer class — the same skip `pkg/walk`'s glob parser makes.
if b == b'[' && i + 1 < raw.len() as u64 && (raw.as_bytes()[(i + 1) as usize] == b':' || raw.as_bytes()[(i + 1) as usize] == b'.' || raw.as_bytes()[(i + 1) as usize] == b'=') {
let kind: u8 = raw.as_bytes()[(i + 1) as usize];
let mut j: u64 = i + 2;
while j + 1 < raw.len() as u64 && !(raw.as_bytes()[j as usize] == kind && raw.as_bytes()[(j + 1) as usize] == b']') {
j += 1;
}
if j + 1 < raw.len() as u64 {
i = j + 2;
has_prev = false;
continue;
}
}
if b == b']' && i > body_start {
closed = true;
i += 1;
break;
}
if b == b'-' && has_prev && i + 1 < raw.len() as u64 && raw.as_bytes()[(i + 1) as usize] != b']' {
let mut hi: u64 = i + 1;
if raw.as_bytes()[hi as usize] == b'\\' {
if hi + 1 >= raw.len() as u64 {
break;
}
hi += 1;
}
let hb: u8 = raw.as_bytes()[hi as usize];
let hi_cp: u32 = if hb >= 128 {
rt::text::scalar_at(raw, hi)
} else {
hb as u32
};
if prev_cp > hi_cp {
return Err(usage_err(rt::text(&[&"hgrep: error parsing glob '", &raw, &"': invalid character range"])));
}
has_prev = false;
i = hi + (if hb >= 128 {
rt::text::scalar_len(hb)
} else {
1
});
continue;
}
let at: u64 = if b == b'\\' {
if i + 1 >= raw.len() as u64 {
break;
}
i + 1
} else {
i
};
let nb: u8 = raw.as_bytes()[at as usize];
prev_cp = if nb >= 128 {
rt::text::scalar_at(raw, at)
} else {
nb as u32
};
has_prev = true;
i = at + (if nb >= 128 {
rt::text::scalar_len(nb)
} else {
1
});
}
if !closed {
return Err(usage_err(rt::text(&[&"hgrep: error parsing glob '", &raw, &"': unclosed character class"])));
}
continue;
}
if c == b'{' {
brace_depth += 1;
} else if c == b'}' {
if brace_depth == 0 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing glob '", &raw, &"': unopened alternate group"])));
}
brace_depth -= 1;
}
i += 1;
}
if brace_depth > 0 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing glob '", &raw, &"': unclosed alternate group"])));
};
Ok(())
}

/// `--color`'s value: `never`/`no`, `always`/`yes`/`ansi`, or `auto`.
pub fn color_value(text: &str) -> Result<ColorMode, Fault> {
if text == "no" {
Ok(ColorMode::Never)
} else if text == "yes" || text == "ansi" {
Ok(ColorMode::Always)
} else {
Ok(match rt::ColorMode::parse(text) { Ok(v) => v, Err(Malformed { .. }) => return Err(usage_err(rt::text(&[&"hgrep: invalid color '", &text, &"' (expected never, always, auto, or ansi)"]))), })
}
}

/// `--sort` / `--sortr`'s value: `none` (default, streaming), `path` (deterministic walk
/// order), or a file timestamp (`modified`, `accessed`, `created`).
pub fn sort_value(text: &str, reverse: bool) -> Result<SortMode, Fault> {
if text == "path" {
if reverse {
Ok(SortMode::PathRev)
} else {
Ok(SortMode::Path)
}
} else if text == "modified" {
if reverse {
Ok(SortMode::ModifiedRev)
} else {
Ok(SortMode::Modified)
}
} else if text == "accessed" {
if reverse {
Ok(SortMode::AccessedRev)
} else {
Ok(SortMode::Accessed)
}
} else if text == "created" {
if reverse {
Ok(SortMode::CreatedRev)
} else {
Ok(SortMode::Created)
}
} else if text == "none" {
Ok(SortMode::None)
} else {
Err(usage_err(rt::text(&[&"hgrep: invalid sort '", &text, &"' (expected none, path, modified, accessed, or created)"])))
}
}

/// `--hyperlink-format`'s value: ripgrep's `none`, or any target format (`default`, `file`,
/// `grep+`, `kitty`, `vscode`, `vscode-insiders`, `file://<host>`) which all mean one `file://`
/// OSC-8 hyperlink here.
pub fn hyperlink_value(text: &str) -> Result<HyperlinkFormat, Fault> {
if text == "none" {
Ok(HyperlinkFormat::None)
} else if text == "default" || text == "file" || text == "grep+" || text == "kitty" || text == "vscode" || text == "vscode-insiders" || text.starts_with("file://") {
Ok(HyperlinkFormat::Default)
} else {
Err(usage_err(rt::text(&[&"hgrep: invalid hyperlink format '", &text, &"' (expected none or default)"])))
}
}

pub(crate) fn opt_max_cols(n: u64) -> Option<u64> {
if n == 0 {
None
} else {
Some(n)
}
}

/// Parses a `--max-filesize` value: non-empty decimal digits with an optional case-insensitive
/// `K`/`M`/`G` suffix (1024-based, matching `rg`).
pub fn parse_filesize(text: &str) -> Result<u64, Fault> {
if text.is_empty() {
return Err(usage_err(Str::lit("hgrep: error parsing flag --max-filesize: invalid empty size")));
}
let last: u8 = text.as_bytes()[text.len() - 1];
let (digits_end, mult): (u64, u64) = if last == b'K' || last == b'k' {
(text.len() as u64 - 1, 1024)
} else if last == b'M' || last == b'm' {
(text.len() as u64 - 1, 1_048_576)
} else if last == b'G' || last == b'g' {
(text.len() as u64 - 1, 1_073_741_824)
} else {
(text.len() as u64, 1)
};
if digits_end == 0 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --max-filesize: invalid size '", &text, &"'"])));
}
let mut n: u64 = 0;
for i in 0..digits_end {
let c: u8 = text.as_bytes()[i as usize];
if c < b'0' || c > b'9' {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --max-filesize: invalid size '", &text, &"'"])));
}
let d: u64 = (c - b'0') as u64;
if n > (u64::MAX - d) / 10 {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --max-filesize: size '", &text, &"' too large"])));
}
n = n * 10 + d;
}
if mult > 1 && n > u64::MAX / mult {
return Err(usage_err(rt::text(&[&"hgrep: error parsing flag --max-filesize: size '", &text, &"' too large"])));
}
Ok(n * mult)
}

/// Synthetic internal error code signalling `regex.MatchLimitExceeded` in `PcreMatcher`.
pub const ERR_PCRE_MATCH_LIMIT: i32 = -7001;

pub(crate) fn fmt_diag_path(path: &[u8]) -> Str {
rt::text::escape_term_hazards(&rt::OsPath::from_bytes(path).display_safe())
}

/// Formats an OS or PCRE2 match-limit error (`bgrep: <path>: <message>`); the path is raw bytes
/// and only this diagnostic decodes it, so output and file names stay lossless.
pub fn fmt_errno_msg(path: &[u8], code: i32) -> Str {
let p: Str = fmt_diag_path(path);
if code == ERR_PCRE_MATCH_LIMIT {
rt::text(&[&"hgrep: ", &p, &": PCRE2: error matching: match limit exceeded"])
} else if is_zip_err(code) {
rt::text(&[&"hgrep: ", &p, &": ", &zip_err_message(code)])
} else {
rt::text(&[&"hgrep: ", &p, &": ", &(Errno { code }).message()])
}
}

/// Terminal and root-arity environment used to resolve ripgrep's default output flags.
#[derive(Clone, Copy, Debug)]
pub struct OutputEnv {
pub stdout_tty: bool,
pub single_file: bool,
pub sole_stdin: bool,
}

/// Resolves ripgrep's TTY / pipe / single-file defaults without overriding explicit CLI flags.
pub fn apply_output_defaults(opts: &mut Options, env: OutputEnv) {
if !opts.explicit_filename {
opts.with_filename = opts.vimgrep || !env.single_file;
}
if !opts.explicit_column && opts.vimgrep {
opts.column = true;
}
if !opts.explicit_line_number {
opts.line_number = opts.vimgrep || (env.stdout_tty && !env.sole_stdin) || opts.column || opts.json;
}
if !opts.explicit_heading {
opts.heading = !opts.vimgrep && env.stdout_tty && opts.with_filename;
}
}
