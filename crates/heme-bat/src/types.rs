//! Types shared by the command line, the lexers and the renderer.
use std::ffi::OsString;

pub const IO_BUF_CAP: usize = 262_144;
pub const BINARY_PROBE_LEN: usize = 8_192;
pub const MAX_TABS: usize = 1_024;
pub const MAX_TERMINAL_WIDTH: usize = 65_535;

/// `--decorations`, `--paging` and `--strip-ansi`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WrapMode {
    Auto,
    Character,
    Never,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShowAllNotation {
    Unicode,
    Caret,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChangeKind {
    None,
    Added,
    Modified,
    RemovedBelow,
    RemovedAbove,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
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

pub const TOKEN_KIND_COUNT: usize = 21;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// A construct that can survive a line break.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// An open Markdown fence, kept apart from the embedded lexer's own state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fence {
    pub lang: Lang,
    pub delim: u8,
    pub width: u16,
}

/// What a slash means in JavaScript; it persists across lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JsPosition {
    Statement,
    ExpectValue,
    AfterValue,
    Property,
    Condition,
    AfterTag,
}

/// Lexer state carried across line boundaries without heap allocation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LexState {
    pub mode: LexMode,
    pub resume: LexMode,
    pub depth: u16,
    pub delim: u8,
    pub heredoc_len: u8,
    pub css_value: bool,
    pub js_position: JsPosition,
    /// One bit per open parenthesis: control condition or call.
    pub js_conditions: u64,
    /// One bit per open brace: block or object.
    pub js_blocks: u64,
    pub extra: u32,
    /// Per parenthesis: arithmetic here, and whether `)` resumes a double quote.
    pub shell_math: u64,
    pub shell_quoted: u64,
    pub template_nesting: usize,
    pub fence: Option<Fence>,
}

pub fn lex_state_normal() -> LexState {
    LexState {
        mode: LexMode::Normal,
        resume: LexMode::Normal,
        depth: 0,
        delim: 0,
        heredoc_len: 0,
        css_value: false,
        js_position: JsPosition::Statement,
        js_conditions: 0,
        js_blocks: 0,
        extra: 0,
        shell_math: 0,
        shell_quoted: 0,
        template_nesting: 0,
        fence: None,
    }
}

/// Saturate sizes carried between lines: a long delimiter must never wrap to a short one.
pub fn lex_width(n: usize) -> u16 {
    n.min(u16::MAX.into()) as u16
}

/// A token ending at byte offset `end` (exclusive) of the current line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TokenSpan {
    pub end: u32,
    pub kind: TokenKind,
}

/// Receives the tokens of one line, as ascending exclusive end offsets. Every lexer is compiled
/// once per receiver, so painting a line does not go through a token list.
pub trait Tokens {
    /// Whether tokens are used at all, or only the lexer state is.
    const LIVE: bool;

    /// The bytes from the previous end up to `end` have this kind. An end that does not advance
    /// is ignored.
    fn push(&mut self, end: usize, kind: TokenKind);
}

#[inline(always)]
pub fn push_span<T: Tokens>(spans: &mut T, end: usize, kind: TokenKind) {
    spans.push(end, kind);
}

/// A state-only scan follows the same token boundaries without recording them.
pub struct Discard;

impl Tokens for Discard {
    const LIVE: bool = false;

    #[inline(always)]
    fn push(&mut self, _: usize, _: TokenKind) {}
}

/// Consecutive tokens of the same kind are one entry.
impl Tokens for Vec<TokenSpan> {
    const LIVE: bool = true;

    #[inline]
    fn push(&mut self, end: usize, kind: TokenKind) {
        // Offsets beyond the compact representation are rendered by the plain tail.
        let Ok(end) = u32::try_from(end) else { return };
        if let Some(last) = self.last_mut() {
            if end <= last.end {
                return;
            }
            if last.kind == kind {
                last.end = end;
                return;
            }
        } else if end == 0 {
            return;
        }
        Vec::push(self, TokenSpan { end, kind });
    }
}

/// 1-based inclusive range. `start == 0` is the first line, `end == 0` the end of the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

/// Components selected by `--style`, `-n`, `-p` and `BAT_STYLE`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct StyleFlags {
    pub numbers: bool,
    pub changes: bool,
    pub grid: bool,
    pub header_filename: bool,
    pub header_filesize: bool,
    pub rule: bool,
    pub snip: bool,
}

impl StyleFlags {
    pub const DEFAULT: Self = StyleFlags {
        numbers: true,
        changes: true,
        grid: true,
        header_filename: true,
        header_filesize: false,
        rule: false,
        snip: true,
    };
    pub const FULL: Self = StyleFlags {
        header_filesize: true,
        ..Self::DEFAULT
    };

    pub fn has_header(self) -> bool {
        self.header_filename || self.header_filesize
    }

    /// `plain` is the only style whose rows keep the input's own line endings.
    pub fn decorates(self) -> bool {
        self != StyleFlags::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorDepth {
    TrueColor,
    Ansi256,
    Ansi16,
}

#[derive(Clone, Debug)]
pub struct InputSpec {
    /// The path as printed: invalid UTF-8 bytes are escaped as `\xHH`.
    pub path: String,
    pub os_path: OsString,
    pub is_stdin: bool,
}

/// Parameters of rendering one input.
#[derive(Clone)]
pub struct RenderOpts<'a> {
    pub lang: Lang,
    pub color_enabled: bool,
    pub color_depth: ColorDepth,
    pub deco_enabled: bool,
    pub style: StyleFlags,
    pub theme: &'a crate::theme::Theme,
    pub sgr: &'a crate::theme::ThemeSgr,
    pub term_width: usize,
    pub show_all: bool,
    pub show_all_notation: ShowAllNotation,
    pub tabs: usize,
    pub wrap: WrapMode,
    pub squeeze_blank: bool,
    pub squeeze_limit: usize,
    pub strip_ansi: When,
    pub diff_only: bool,
    pub diff_context: usize,
    pub is_tty: bool,
    /// How many inputs printed something before this one.
    pub file_index: usize,
    pub file_size: Option<u64>,
}

pub fn is_ascii_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0c' | '\r')
}

pub fn push_num(out: &mut Vec<u8>, n: usize) {
    use std::io::Write;
    write!(out, "{n}").expect("writing to a Vec cannot fail");
}

/// The terminal as it was at startup.
#[derive(Clone, Copy, Debug)]
pub struct TermEnv {
    pub stdout_tty: bool,
    pub width: usize,
    pub color_depth: ColorDepth,
}
