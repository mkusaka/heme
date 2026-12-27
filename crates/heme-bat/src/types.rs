//! `apps/bbat/types.blood`.
use crate::*;

pub const IO_BUF_CAP: u64 = 262_144;

pub const BINARY_PROBE_LEN: u64 = 8_192;

pub const MAX_TABS: u64 = 1_024;

pub const MAX_TERMINAL_WIDTH: u64 = 65_535;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecoWhen {
Auto,
Always,
Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagingWhen {
Auto,
Always,
Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapMode {
Auto,
Character,
Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripAnsiMode {
Auto,
Always,
Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowAllNotation {
Unicode,
Caret,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
None,
Added,
Modified,
RemovedBelow,
RemovedAbove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
Plain,
Comment,
Keyword,
Control,
TypeName,
Function,
StringLit,
Escape,
Number,
Constant,
Operator,
Punctuation,
Attribute,
Tag,
Property,
Variable,
DiffAdd,
DiffDel,
DiffHunk,
Heading,
Link,
}

pub const TOKEN_KIND_COUNT: u64 = 21;

#[inline]
pub fn token_kind_idx(k: TokenKind) -> u64 {
match k {
TokenKind::Plain => 0,
TokenKind::Comment => 1,
TokenKind::Keyword => 2,
TokenKind::Control => 3,
TokenKind::TypeName => 4,
TokenKind::Function => 5,
TokenKind::StringLit => 6,
TokenKind::Escape => 7,
TokenKind::Number => 8,
TokenKind::Constant => 9,
TokenKind::Operator => 10,
TokenKind::Punctuation => 11,
TokenKind::Attribute => 12,
TokenKind::Tag => 13,
TokenKind::Property => 14,
TokenKind::Variable => 15,
TokenKind::DiffAdd => 16,
TokenKind::DiffDel => 17,
TokenKind::DiffHunk => 18,
TokenKind::Heading => 19,
TokenKind::Link => 20,
}
}

#[inline]
pub fn token_kind_eq(a: TokenKind, b: TokenKind) -> bool {
token_kind_idx(a) == token_kind_idx(b)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
Plaintext,
Rust,
Blood,
TypeScript,
JavaScript,
Python,
Go,
C,
Cpp,
Json,
Yaml,
Toml,
Markdown,
Shell,
Sql,
Html,
Xml,
Css,
Dockerfile,
Diff,
Makefile,
Zig,
Java,
Ini,
}

/// A construct that can survive a line break. The delimiter and nesting depth are data,
/// never numeric encodings of these states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LexMode {
Normal,
BlockComment,
RustRaw,
GoRaw,
JavaText,
CString,
YamlScalar,
TripleString,
PyString,
ShellDouble,
ShellSingle,
ShellAnsi,
Heredoc,
SqlSingle,
SqlDollar,
MakeDefine,
MakeContinuation,
MakeRecipeContinuation,
Template,
Interpolation,
JsxTag,
MarkupComment,
BogusComment,
Cdata,
MarkupTag,
Declaration,
AttributeValue,
CssBlock,
}

/// Markdown keeps the fence separate from the embedded lexer's own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fence {
pub lang: Lang,
pub delim: u8,
pub width: u16,
}

/// Slash context persists across lines, including inside a block comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsPosition {
Statement,
ExpectValue,
AfterValue,
Property,
Condition,
AfterTag,
}

/// Multi-line lexer state carried across line boundaries without heap allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LexState {
pub mode: LexMode,
pub resume: LexMode,
pub depth: u16,
pub delim: u8,
pub heredoc_len: u8,
pub css_value: bool,
pub js_position: JsPosition,
// One bit per enclosing pair: control condition vs call, block vs object.
pub js_conditions: u64,
pub js_blocks: u64,
pub extra: u32,
// Per parenthesis: arithmetic here, and whether ')' resumes a double quote.
pub shell_math: u64,
pub shell_quoted: u64,
pub template_nesting: u64,
pub fence: Option<Fence>,
}

#[inline]
pub fn lex_state_normal() -> LexState {
LexState { mode: LexMode::Normal, resume: LexMode::Normal, depth: 0, delim: 0, heredoc_len: 0, css_value: false, js_position: JsPosition::Statement, js_conditions: 0, js_blocks: 0, extra: 0, shell_math: 0, shell_quoted: 0, template_nesting: 0, fence: None }
}

/// Saturate sizes carried between lines. A long delimiter must never wrap to a short one.
#[inline]
pub fn lex_width(n: u64) -> u16 {
if n > u16::MAX as u64 {
u16::MAX
} else {
n as u16
}
}

/// A contiguous token span ending at byte offset `end` (exclusive) within the current line.
/// `kidx` caches `token_kind_idx(kind)` in the existing padding so emission avoids enum switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenSpan {
pub end: u32,
pub kind: TokenKind,
pub kidx: u8,
}

/// Push a token span into `spans`, coalescing consecutive spans of the same `TokenKind`.
#[inline]
pub fn push_span(spans: &mut Vec<TokenSpan>, end: u64, kind: TokenKind) {
// Offsets beyond the compact representation are rendered by the plain tail.
if end > u32::MAX as u64 {
return;
}
let end32: u32 = end as u32;
let kidx: u8 = token_kind_idx(kind) as u8;
let n: u64 = spans.len() as u64;
if n > 0 {
let last: TokenSpan = spans[n.wrapping_sub(1) as usize];
if end32 <= last.end {
return;
}
if last.kidx == kidx {
spans[n.wrapping_sub(1) as usize] = TokenSpan { end: end32, kind, kidx };
return;
}
} else if end32 == 0 {
return;
}
spans.push(TokenSpan { end: end32, kind, kidx });
}

/// A state-only scan follows the same token boundaries without touching the span buffer.
#[inline(always)]
pub fn emit_span(spans: &mut Vec<TokenSpan>, end: u64, kind: TokenKind, emit: bool) {
if emit {
push_span(spans, end, kind);
}
}

/// 1-based inclusive line range. `start == 0` means from line 1; `end == 0` means through EOF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRange {
pub start: u64,
pub end: u64,
}

/// Active decoration components controlled by `--style`, `-n`, `-p`, and `BAT_STYLE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleFlags {
pub numbers: bool,
pub changes: bool,
pub grid: bool,
pub header_filename: bool,
pub header_filesize: bool,
pub rule: bool,
pub snip: bool,
}

pub fn style_default() -> StyleFlags {
StyleFlags { numbers: true, changes: true, grid: true, header_filename: true, header_filesize: false, rule: false, snip: true }
}

pub fn style_full() -> StyleFlags {
StyleFlags { numbers: true, changes: true, grid: true, header_filename: true, header_filesize: true, rule: false, snip: true }
}

pub fn style_plain() -> StyleFlags {
StyleFlags { numbers: false, changes: false, grid: false, header_filename: false, header_filesize: false, rule: false, snip: false }
}

#[inline]
pub fn style_has_header(s: StyleFlags) -> bool {
s.header_filename || s.header_filesize
}

#[inline]
pub fn style_has_any_deco(s: StyleFlags) -> bool {
s.numbers || s.changes || s.grid || s.header_filename || s.header_filesize || s.rule
}

/// RGB + ANSI-256 fallback color with style attribute bitflags.
/// `flags`: bit 0 = bold, bit 1 = italic, bit 2 = underline, bit 3 = ansi_only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColor {
pub r: u8,
pub g: u8,
pub b: u8,
pub ansi256: u8,
pub flags: u8,
}

pub const COLOR_BOLD: u8 = 1;

pub const COLOR_ITALIC: u8 = 2;

pub const COLOR_UNDERLINE: u8 = 4;

pub const COLOR_ANSI_ONLY: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorDepth {
TrueColor,
Ansi256,
Ansi16,
}

/// Full color palette for a theme, indexed by `token_kind_idx`.
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
pub tokens: [ThemeColor; 21],
pub gutter: ThemeColor,
pub line_number: ThemeColor,
pub header_label: ThemeColor,
pub header_value: ThemeColor,
pub highlight_bg: ThemeColor,
pub git_add: ThemeColor,
pub git_mod: ThemeColor,
pub git_del: ThemeColor,
pub ansi_only: bool,
}

/// Pre-baked ANSI SGR byte sequences for one (ThemePalette, ColorDepth) pair, built once per file.
/// `bytes`/`hl_bytes` pack the plain and highlight escapes for all `TOKEN_KIND_COUNT` kinds;
/// `off`/`len` and `hl_off`/`hl_len` name each kind's run, so painting a token is one
/// `push_bytes` of a ready-made slice instead of formatting three integers. `color_id` maps a
/// kind to the smallest kind whose `ThemeColor` is identical, and `has_underline` records the
/// underline bit the renderer needs for padding. Allow 28 bytes plain and 48 highlighted per
/// token, even with all attributes and three-digit RGB components.
#[derive(Clone, Debug)]
pub struct ThemeSgr {
pub bytes: [u8; 672],
pub off: [u16; 21],
pub len: [u8; 21],
pub hl_bytes: [u8; 1024],
pub hl_off: [u16; 21],
pub hl_len: [u8; 21],
pub color_id: [u8; 21],
pub has_underline: [bool; 21],
pub underline_mask: u32,
pub ln_bytes: [u8; 32],
pub ln_len: u8,
pub gut_bytes: [u8; 32],
pub gut_len: u8,
}

#[derive(Clone, Debug)]
pub struct InputSpec {
pub path: Str,
pub os_path: OsPath,
pub is_stdin: bool,
}

#[derive(Clone, Debug)]
pub struct Config {
pub inputs: Vec<InputSpec>,
pub file_names: Vec<Str>,
pub style: StyleFlags,
pub style_explicit: bool,
pub plain_count: u8,
/// `-n`/`--number` was given and no later `-p` undid it. `bat` keeps this alias's line
/// numbers when stdout is a pipe, while an explicit `--style` leaves a pipe undecorated.
pub number_from_cli: bool,
pub color: ColorMode,
pub decorations: DecoWhen,
pub paging: PagingWhen,
/// The last `--paging` value, kept so `-n` can cancel a `-pp` "no pager" back to it; `None`
/// means the flag was absent and the plain override returns to `auto`.
pub paging_request: Option<PagingWhen>,
pub pager: Option<Str>,
pub language: Option<Str>,
pub theme: Option<Str>,
pub ranges: Vec<LineRange>,
pub highlight_lines: Vec<LineRange>,
pub show_all: bool,
pub show_all_notation: ShowAllNotation,
pub tabs: u64,
pub wrap: WrapMode,
pub terminal_width: Option<u64>,
pub terminal_width_delta: i64,
pub diff_only: bool,
pub diff_context: u64,
pub squeeze_blank: bool,
pub squeeze_limit: u64,
pub strip_ansi: StripAnsiMode,
}

#[derive(Clone, Debug)]
pub enum CliAction {
Run(Config),
Help(Str),
Version,
ListLanguages,
ListThemes,
}

#[derive(Debug)]
pub enum Fault {
Usage(Str),
UnknownTheme(Str),
UnknownLang(Str),
}

/// Terminal environment resolved once at startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermEnv {
pub stdout_tty: bool,
pub width: u64,
pub color_depth: ColorDepth,
}

/// Per-file resolved rendering parameters.
#[derive(Clone, Copy, Debug)]
pub struct RenderOpts {
pub lang: Lang,
pub color_enabled: bool,
pub color_depth: ColorDepth,
pub deco_enabled: bool,
pub style: StyleFlags,
pub palette: ThemePalette,
pub term_width: u64,
pub show_all: bool,
pub show_all_notation: ShowAllNotation,
pub tabs: u64,
pub wrap: WrapMode,
pub squeeze_blank: bool,
pub squeeze_limit: u64,
pub strip_ansi: StripAnsiMode,
pub diff_only: bool,
pub diff_context: u64,
pub is_tty: bool,
pub file_index: u64,
pub file_size: Option<u64>,
}
