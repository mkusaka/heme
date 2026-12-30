//! `apps/blood-loc/scan.blood`.
use crate::*;

pub const READ_CHUNK: u64 = 262144;

pub(crate) const MAX_RAW_HASHES: u64 = 65535;

pub(crate) const ONES: u64 = 0x0101_0101_0101_0101;

pub(crate) const HIGHS: u64 = 0x8080_8080_8080_8080;

pub(crate) const PAT_NL: u64 = 0x0a0a_0a0a_0a0a_0a0a;

pub(crate) const PAT_SP: u64 = 0x2020_2020_2020_2020;

/// Aggregated counters; invariant `lines == code + comments + blanks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub files: u64,
    pub lines: u64,
    pub blanks: u64,
    pub comments: u64,
    pub code: u64,
    pub bytes: u64,
}
rt::shown_piece!(Counts);
impl std::fmt::Display for Counts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Counts {{ files: {}, lines: {}, blanks: {}, comments: {}, code: {}, bytes: {} }}",
            self.files, self.lines, self.blanks, self.comments, self.code, self.bytes
        )
    }
}

impl Counts {
    pub fn zero() -> Counts {
        Counts {
            files: 0,
            lines: 0,
            blanks: 0,
            comments: 0,
            code: 0,
            bytes: 0,
        }
    }
}

impl Counts {
    #[inline]
    pub fn add(&mut self, o: Counts) {
        self.files = self.files + o.files;
        self.lines = self.lines + o.lines;
        self.blanks = self.blanks + o.blanks;
        self.comments = self.comments + o.comments;
        self.code = self.code + o.code;
        self.bytes = self.bytes + o.bytes;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StrMode {
    Double,
    DoublePlain,
    Single,
    Backtick,
    TripleDouble,
    TripleSingle,
    RawHash,
    RawTriple,
    CppRaw,
    LuaLong,
    NixIndent,
}

/// What the scanner is inside at the current byte. Exactly one variant holds, so a block
/// comment and a string (or a line comment and a string) can never be open at the same time.
/// `LineCommentEsc` and `LineCommentEscCr` record a trailing `\` or `\<CR>` at a chunk end inside
/// an `F_LINE_SPLICE` line comment, so a following `<LF>` (or `<CR><LF>`) continues it;
/// `StrEscaped` is a string whose last chunk byte was a backslash still to be consumed;
/// `StrEscCr` is a string right after `\\<CR>`, so a following `<LF>` continues the string;
/// `Regex` and `RegexEsc` track a JS/TS or Ruby regex literal (and whether it is inside `[...]`);
/// `YamlSqClose` is a YAML single-quoted scalar whose last chunk byte was `'` (a following `'`
/// stays inside the scalar as an escaped apostrophe, anything else closes it and is re-scanned).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Code,
    LineComment,
    LineCommentEsc,
    LineCommentEscCr,
    Block(u32),
    RubyDoc,
    Str(StrMode),
    StrEscaped(StrMode),
    StrEscCr(StrMode),
    Regex(bool),
    RegexEsc(bool),
    YamlSqClose,
}

/// How much of the current line has counted so far. `Blank` is a line with only whitespace
/// so far; `Code` wins over `Comment` when both appear on one line.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LineKind {
    Start,
    Blank,
    Comment,
    Code,
}

/// Markup tag, raw-text, and CDATA context for `F_MARKUP` (1 byte, fits in 64-byte `Cursor`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum MarkupState {
    Text,
    Tag,
    OpenScript,
    OpenStyle,
    RawScript,
    RawStyle,
    Cdata,
    CdataScript,
    CdataStyle,
    CommentScript,
    CommentStyle,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PrefixMatch {
    NoMatch,
    NeedMore,
    Matched,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RawTagMatch {
    NoMatch,
    NeedMore,
    Script,
    Style,
}

/// Position within the current YAML node, so `"` and `'` only open strings at a real node start
/// rather than inside plain scalars after whitespace or punctuation. `LineStart` and `DocDash1..3`
/// track column-zero `---` document markers separately from indented or mid-line dashes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum YamlNode {
    LineStart,
    Ready,
    DocDash1,
    DocDash2,
    DocDash3,
    AfterColon,
    AfterDash,
    Plain,
    Prop,
    Closed,
}

/// Preceding token state for `F_JS_REGEX`, distinguishing regex literals from division `/` across
/// chunk boundaries. Stored inside `ScanAux` so `Cursor` and `ScanState` both stay 64 bytes.
#[derive(Clone, Copy, Debug)]
pub enum RegexCtx {
    AllowStmt,
    AllowExpr,
    Eq,
    Plus,
    Minus,
    Ques,
    Lt,
    Deny,
    DenyNl,
    Dot,
    IdentStmt,
    IdentExpr,
    IdentVal,
    IdentLong,
    AfterLt,
}

/// Pending single-construct hint carried across whitespace, comments, and newlines for `F_JS_REGEX`.
#[derive(Clone, Copy, Debug)]
pub enum RegexPend {
    None,
    Ctrl,
    CtrlFor,
    ForDecl,
    FnExpr,
    ClassExpr,
    BraceIsExpr,
    Arrow,
    AsyncStmt,
    Export,
    ExportDefault,
    LabelIdent,
    DefaultKw,
    JsxExtends,
}

/// Streaming JS/TS/JSX/TSX lexical context (36 bytes, align 1): partial identifier buffer, token
/// state, `case`/ternary counters (`flags`), a 32-entry 4-bit scope stack plus overflow count,
/// and a per-depth `case` bitmask (`case_mask`, depths 0..31; depth 32 uses `FL_IN_CASE`).
#[derive(Clone, Copy, Debug)]
pub struct JsRegex {
    pub buf: [u8; 10],
    pub len: u8,
    pub ctx: RegexCtx,
    pub pend: RegexPend,
    pub flags: u8,
    pub depth: u8,
    pub over: u8,
    pub stack: [u8; 16],
    pub case_mask: [u8; 4],
}

/// Mutually exclusive per-language scanner state (C++ raw delimiter, YAML flow depth, JS/TS, or
/// Blood/Nix `${...}` interpolation stack: 35 bytes, align 1, 128 2-bit slots + 16-bit overflow).
#[derive(Clone, Copy, Debug)]
pub enum ScanAux {
    None,
    CppRaw {
        delim: [u8; 16],
        len: u8,
    },
    Yaml([u8; 4]),
    Js(JsRegex),
    Blood {
        depth: u8,
        over: [u8; 2],
        stack: [u8; 32],
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScanState {
    pub phase: Phase,
    pub raw_hashes: u32,
    /// Trailing JS/TS identifier bytes carried across a partial chunk for `F_SQ_JS_KW`
    /// (`0..=10` exact bytes; `11` means longer than `instanceof`). For `F_NIX_STR`, `ident_len`
    /// holds the `NIX_TOK_*` state; for `F_RUBY_DOC`, `ident_len` holds `RB_*` (with `1..=6`
    /// buffering a lowercase keyword candidate in `ident_buf`) to tell `/.../` from division.
    pub ident_buf: [u8; 10],
    pub ident_len: u8,
    pub line: LineKind,
    /// The byte before the next chunk (or `' '` at line/file start), for lookback at byte 0.
    pub prev: u8,
    /// Current tag or `<script>`/`<style>` raw-text state for `F_MARKUP`.
    pub markup: MarkupState,
    /// Current YAML node-start state for `F_QUOTE_YAML`.
    pub yaml_node: YamlNode,
    /// Per-language auxiliary state (37 bytes, align 1; total `ScanState` = 64B).
    pub aux: ScanAux,
}

pub fn js_regex_init() -> JsRegex {
    JsRegex {
        buf: [0u8; 10],
        len: 0,
        ctx: RegexCtx::AllowStmt,
        pend: RegexPend::None,
        flags: 0,
        depth: 0,
        over: 0,
        stack: [0u8; 16],
        case_mask: [0u8; 4],
    }
}

pub(crate) fn scan_state_init() -> ScanState {
    ScanState {
        phase: Phase::Code,
        raw_hashes: 0,
        ident_buf: [0u8; 10],
        ident_len: 0,
        line: LineKind::Start,
        prev: b' ',
        markup: MarkupState::Text,
        yaml_node: YamlNode::LineStart,
        aux: ScanAux::None,
    }
}

#[inline]
pub(crate) fn splat(b: u8) -> u64 {
    (b as u64).wrapping_mul(ONES)
}

#[inline]
pub(crate) fn z_raw(w: u64) -> u64 {
    w.wrapping_sub(ONES) & !w
}

#[inline]
pub(crate) fn b_raw(w: u64, pat: u64) -> u64 {
    let x: u64 = w ^ pat;
    x.wrapping_sub(ONES) & !x
}

#[inline]
pub(crate) fn first_hit(m: u64) -> u64 {
    m.trailing_zeros() as u64 >> 3u64
}

#[inline(always)]
pub(crate) fn is_ws(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\r' || b == 11 || b == 12
}

#[inline(always)]
pub(crate) fn is_ident(b: u8) -> bool {
    (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'_'
}

#[inline(always)]
pub(crate) fn is_js_ident(b: u8) -> bool {
    is_ident(b) || b == b'$'
}

// Ruby trailing-token states in `ScanState.ident_len` (1..=6 = lowercase word in `ident_buf`).
pub(crate) const RB_ALLOW: u8 = 0;

pub(crate) const RB_IDENT: u8 = 7;

pub(crate) const RB_IDENT_WS: u8 = 8;

pub(crate) const RB_DENY: u8 = 9;

pub(crate) const RB_DOT: u8 = 10;

pub(crate) const RB_SIGIL: u8 = 11;

pub(crate) const RB_COLON: u8 = 12;

pub(crate) const RB_PCT: u8 = 13;

pub(crate) const RB_PCT_R: u8 = 14;

pub(crate) const RB_PCT_BODY: u8 = 15;

/// Classifies a buffered 1..=6 byte lowercase Ruby word as regexp-allowing, value/def-denying,
/// or an ordinary identifier (which may precede a paren-less regexp argument after whitespace).
pub(crate) fn ruby_finish_word(st: ScanState) -> u8 {
    let n = st.ident_len as u64;
    let w = &st.ident_buf[..n as usize];
    let allow = match n {
        2 => {
            rt::bytes::eq(w, b"if")
                || rt::bytes::eq(w, b"in")
                || rt::bytes::eq(w, b"or")
                || rt::bytes::eq(w, b"do")
        }
        3 => rt::bytes::eq(w, b"and") || rt::bytes::eq(w, b"not"),
        4 => {
            rt::bytes::eq(w, b"when")
                || rt::bytes::eq(w, b"then")
                || rt::bytes::eq(w, b"else")
                || rt::bytes::eq(w, b"case")
                || rt::bytes::eq(w, b"next")
        }
        5 => {
            rt::bytes::eq(w, b"elsif")
                || rt::bytes::eq(w, b"while")
                || rt::bytes::eq(w, b"until")
                || rt::bytes::eq(w, b"begin")
                || rt::bytes::eq(w, b"break")
        }
        6 => {
            rt::bytes::eq(w, b"unless")
                || rt::bytes::eq(w, b"return")
                || rt::bytes::eq(w, b"rescue")
                || rt::bytes::eq(w, b"ensure")
        }
        _ => false,
    };
    if allow {
        return RB_ALLOW;
    }
    let deny = match n {
        3 => rt::bytes::eq(w, b"def") || rt::bytes::eq(w, b"end") || rt::bytes::eq(w, b"nil"),
        4 => rt::bytes::eq(w, b"self") || rt::bytes::eq(w, b"true"),
        5 => {
            rt::bytes::eq(w, b"alias")
                || rt::bytes::eq(w, b"class")
                || rt::bytes::eq(w, b"false")
                || rt::bytes::eq(w, b"undef")
        }
        6 => rt::bytes::eq(w, b"module"),
        _ => false,
    };
    if deny { RB_DENY } else { RB_IDENT }
}

/// Advances Ruby's trailing-token state across one code byte `b` (outside strings and comments).
#[inline]
pub(crate) fn ruby_tok_step(st: &mut ScanState, b: u8) {
    let mut s = st.ident_len;
    if s == RB_PCT_BODY {
        let close = st.ident_buf[1];
        if b == close {
            if st.ident_buf[2] == 0 {
                st.ident_len = RB_SIGIL;
            } else {
                st.ident_buf[2] -= 1;
            }
        } else if st.ident_buf[0] != close && b == st.ident_buf[0] && st.ident_buf[2] < 255 {
            st.ident_buf[2] += 1;
        }
        return;
    }
    if s == RB_PCT || s == RB_PCT_R {
        if s == RB_PCT
            && (b == b'r'
                || b == b'q'
                || b == b'Q'
                || b == b'w'
                || b == b'W'
                || b == b'i'
                || b == b'I'
                || b == b's'
                || b == b'x')
        {
            st.ident_buf[0] = b;
            st.ident_len = RB_PCT_R;
            return;
        }
        if b > b' ' && b < 127 && !is_ident(b) && (s == RB_PCT_R || b != b'=') {
            st.ident_buf[0] = b;
            st.ident_buf[1] = match b {
                b'{' => b'}',
                b'(' => b')',
                b'[' => b']',
                b'<' => b'>',
                _ => b,
            };
            st.ident_buf[2] = 0;
            st.ident_len = RB_PCT_BODY;
            return;
        }
        s = if s == RB_PCT {
            RB_ALLOW
        } else if st.ident_buf[0] >= b'a' {
            1
        } else {
            RB_SIGIL
        };
        st.ident_len = s;
    }
    if is_ws(b) {
        if s >= 1 && s <= 6 {
            let fin = ruby_finish_word(*st);
            st.ident_len = if fin == RB_IDENT { RB_IDENT_WS } else { fin };
        } else if s == RB_IDENT {
            st.ident_len = RB_IDENT_WS;
        } else if s == RB_COLON {
            st.ident_len = RB_ALLOW;
        } else if s == RB_SIGIL {
            st.ident_len = RB_DENY;
        }
        return;
    }
    if is_ident(b) {
        if s >= 1 && s <= 6 {
            if b >= b'a' && b <= b'z' && s < 6 {
                st.ident_buf[s as u64 as usize] = b;
                st.ident_len = s + 1;
            } else {
                st.ident_len = RB_IDENT;
            }
        } else if s == RB_IDENT {
            st.ident_len = RB_IDENT;
        } else if s == RB_DOT {
            st.ident_len = if b >= b'0' && b <= b'9' {
                RB_SIGIL
            } else {
                RB_IDENT
            };
        } else if s == RB_SIGIL || s == RB_COLON {
            st.ident_len = RB_SIGIL;
        } else if b >= b'a' && b <= b'z' {
            st.ident_buf[0] = b;
            st.ident_len = 1;
        } else if b == b'_' {
            st.ident_len = RB_IDENT;
        } else {
            st.ident_len = RB_SIGIL;
        }
        return;
    }
    let in_word = s >= 1 && s <= RB_IDENT;
    st.ident_len = if b == b')' || b == b']' || b == b'}' {
        RB_DENY
    } else if b == b'.' {
        RB_DOT
    } else if b == b'@' || b == b'$' || b >= 128 {
        RB_SIGIL
    } else if b == b':' {
        if in_word { RB_ALLOW } else { RB_COLON }
    } else if b == b'?' {
        if in_word { RB_IDENT } else { RB_COLON }
    } else if b == b'!' {
        if in_word { RB_IDENT } else { RB_ALLOW }
    } else if b == b'%'
        && (s == RB_ALLOW
            || s == RB_IDENT_WS
            || (s >= 1 && s <= 6 && ruby_finish_word(*st) == RB_ALLOW))
    {
        RB_PCT
    } else {
        RB_ALLOW
    };
}

/// Advances Ruby's trailing-token state across `d[from..to]`.
#[inline]
pub(crate) fn ruby_tok_advance(d: &[u8], from: u64, to: u64, st: &mut ScanState) {
    assert!(from <= to && to <= d.len() as u64);
    for p in from..to {
        ruby_tok_step(st, d[p as usize]);
    }
}

pub(crate) const NIX_TOK_NONE: u8 = 0;

pub(crate) const NIX_TOK_IDENT: u8 = 1;

pub(crate) const NIX_TOK_SLASH: u8 = 2;

pub(crate) const NIX_TOK_PATH: u8 = 3;

#[inline(always)]
pub(crate) fn is_nix_ident_cont(b: u8) -> bool {
    is_ident(b) || b == b'\'' || b == b'-'
}

#[inline(always)]
pub(crate) fn is_nix_path_char(b: u8) -> bool {
    is_ident(b) || b == b'.' || b == b'-' || b == b'+'
}

#[inline(always)]
pub(crate) fn is_nix_tok_byte(b: u8) -> bool {
    is_nix_path_char(b) || b == b'\'' || b == b'/'
}

/// Advances the Nix trailing-token state across one code byte `b` so identifiers
/// (`[a-zA-Z_][a-zA-Z0-9_'-]*`) block a following `''`, while single-`/` path segments
/// (`./foo`, `/etc/hosts`, `~/cfg`, `a/b`) do not and `//` resets to `NIX_TOK_NONE`.
#[inline]
pub(crate) fn nix_ident_step(state: u8, b: u8) -> u8 {
    if b == b'/' {
        if state == NIX_TOK_SLASH {
            NIX_TOK_NONE
        } else {
            NIX_TOK_SLASH
        }
    } else if state == NIX_TOK_SLASH || state == NIX_TOK_PATH {
        if is_nix_path_char(b) {
            NIX_TOK_PATH
        } else {
            NIX_TOK_NONE
        }
    } else if state == NIX_TOK_IDENT {
        if is_nix_ident_cont(b) {
            NIX_TOK_IDENT
        } else {
            NIX_TOK_NONE
        }
    } else if is_ascii_alpha(b) || b == b'_' {
        NIX_TOK_IDENT
    } else {
        NIX_TOK_NONE
    }
}

/// Returns the `NIX_TOK_*` state after `d[from..to]`, starting from `prev_state` at `from`.
/// Callers advance `seg_lo` to at least `to` to stay linear.
#[inline]
pub(crate) fn nix_ident_after(d: &[u8], from: u64, to: u64, prev_state: u8) -> u8 {
    assert!(from <= to && to <= d.len() as u64);
    let mut p = to;
    while p > from && is_nix_tok_byte(d[(p - 1) as usize]) {
        p -= 1;
    }
    let mut state = if p == from { prev_state } else { NIX_TOK_NONE };
    while p < to {
        state = nix_ident_step(state, d[p as usize]);
        p += 1;
    }
    state
}

#[inline(always)]
pub(crate) fn is_sh_sep(b: u8) -> bool {
    is_ws(b) || b == b';' || b == 38 || b == 124 || b == 40 || b == 41 || b == 60 || b == 62
}

#[inline(always)]
pub(crate) fn is_ascii_alpha(b: u8) -> bool {
    (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z')
}

#[inline(always)]
pub(crate) fn is_markup_quote_sep(b: u8) -> bool {
    b == b'=' || is_ws(b)
}

#[inline(always)]
pub(crate) fn is_in_tag(m: MarkupState) -> bool {
    matches!(m, MarkupState::Tag)
        || matches!(m, MarkupState::OpenScript)
        || matches!(m, MarkupState::OpenStyle)
}

#[inline(always)]
pub(crate) fn is_in_cdata(m: MarkupState) -> bool {
    matches!(
        m,
        MarkupState::Cdata | MarkupState::CdataScript | MarkupState::CdataStyle
    )
}

#[inline(always)]
pub(crate) fn is_in_raw_comment(m: MarkupState) -> bool {
    matches!(m, MarkupState::CommentScript | MarkupState::CommentStyle)
}

#[inline]
pub(crate) fn is_tag_name_end(b: u8) -> bool {
    is_ws(b) || b == b'\n' || b == b'>' || b == b'/'
}

#[inline]
pub(crate) fn is_yaml_ready(n: YamlNode) -> bool {
    matches!(n, YamlNode::LineStart) || matches!(n, YamlNode::Ready)
}

#[inline(always)]
pub(crate) fn is_markup_tag_start(d: &[u8], p: u64, end: u64) -> bool {
    assert!(p < end && end <= d.len() as u64);
    let b: u8 = d[p as usize];
    is_ascii_alpha(b)
        || b == b'/'
        || b == b'?'
        || (b == b'!' && p.wrapping_add(1) < end && is_ascii_alpha(d[p.wrapping_add(1) as usize]))
}

/// Compares `d[p..end]` byte-for-byte against `pat`, returning `NeedMore` only while the prefix
/// still matches.
#[inline(always)]
pub(crate) fn match_prefix(d: &[u8], p: u64, end: u64, pat: &[u8]) -> PrefixMatch {
    assert!(p <= end && end <= d.len() as u64);
    let avail = end.wrapping_sub(p);
    let cmp = if avail < pat.len() as u64 {
        avail
    } else {
        pat.len() as u64
    };
    for i in 0..cmp {
        if d[p.wrapping_add(i) as usize] != pat[i as usize] {
            return PrefixMatch::NoMatch;
        }
    }
    if avail < pat.len() as u64 {
        PrefixMatch::NeedMore
    } else {
        PrefixMatch::Matched
    }
}

/// Matches a Ruby column-zero `=begin` or `=end` marker followed by ASCII whitespace, `\n`, or
/// EOF, returning `NeedMore` only when a partial chunk ends inside the marker or right after it.
#[inline]
pub(crate) fn match_ruby_doc_marker(
    d: &[u8],
    p: u64,
    end: u64,
    pat: &[u8],
    tail: ChunkEnd,
) -> PrefixMatch {
    assert!(p <= end && end <= d.len() as u64);
    match match_prefix(d, p, end, pat) {
        PrefixMatch::NoMatch => PrefixMatch::NoMatch,
        PrefixMatch::NeedMore => {
            if matches!(tail, ChunkEnd::Partial) {
                PrefixMatch::NeedMore
            } else {
                PrefixMatch::NoMatch
            }
        }
        PrefixMatch::Matched => {
            let after = p + pat.len() as u64;
            if after >= end {
                if matches!(tail, ChunkEnd::Partial) {
                    PrefixMatch::NeedMore
                } else {
                    PrefixMatch::Matched
                }
            } else if is_ws(d[after as usize]) || d[after as usize] == b'\n' {
                PrefixMatch::Matched
            } else {
                PrefixMatch::NoMatch
            }
        }
    }
}

/// Compares `d[p..end]` ASCII-case-insensitively against lowercase `name` plus a tag-name
/// terminator (whitespace, `\n`, `>`, or `/`). Returns `NeedMore` only while the prefix still matches.
#[inline(always)]
pub(crate) fn match_tag_name(d: &[u8], p: u64, end: u64, name: &[u8]) -> PrefixMatch {
    assert!(p <= end && end <= d.len() as u64);
    let avail: u64 = end.wrapping_sub(p);
    let cmp: u64 = if avail < name.len() as u64 {
        avail
    } else {
        name.len() as u64
    };
    for i in 0..cmp {
        if (d[p.wrapping_add(i) as usize] | 32) != name[i as usize] {
            return PrefixMatch::NoMatch;
        }
    }
    if avail <= name.len() as u64 {
        return PrefixMatch::NeedMore;
    }
    if is_tag_name_end(d[p.wrapping_add(name.len() as u64) as usize]) {
        PrefixMatch::Matched
    } else {
        PrefixMatch::NoMatch
    }
}

/// Matches an ASCII-case-insensitive `script` or `style` tag name (plus terminator) at `d[p..end]`.
/// Returns `NeedMore` only when the available bytes are still a valid prefix of either name.
#[inline(always)]
pub(crate) fn match_raw_tag(d: &[u8], p: u64, end: u64) -> RawTagMatch {
    assert!(p <= end && end <= d.len() as u64);
    let st: PrefixMatch = match_tag_name(d, p, end, b"style");
    if matches!(st, PrefixMatch::Matched) {
        return RawTagMatch::Style;
    }
    let sc: PrefixMatch = match_tag_name(d, p, end, b"script");
    if matches!(sc, PrefixMatch::Matched) {
        return RawTagMatch::Script;
    }
    if matches!(st, PrefixMatch::NeedMore) || matches!(sc, PrefixMatch::NeedMore) {
        RawTagMatch::NeedMore
    } else {
        RawTagMatch::NoMatch
    }
}

pub(crate) const fn build_yaml_cls() -> [u8; 256] {
    let mut t: [u8; 256] = [0u8; 256];
    t[32] = 1;
    t[9] = 1;
    t[13] = 1;
    t[11] = 1;
    t[12] = 1;
    t[58] = 2;
    t[91] = 3;
    t[123] = 3;
    t[93] = 4;
    t[125] = 4;
    t[44] = 5;
    t[45] = 6;
    t[63] = 7;
    t[33] = 8;
    t[38] = 8;
    t[0] = 9;
    t[10] = 10;
    t[35] = 11;
    t[34] = 12;
    t[39] = 13;
    t
}

pub(crate) const YAML_CLS: [u8; 256] = build_yaml_cls();

pub(crate) const YAML_LO: [u8; 32] = [
    65, 0, 2, 8, 0, 0, 0, 2, 0, 32, 160, 36, 32, 36, 0, 0, 65, 0, 2, 8, 0, 0, 0, 2, 0, 32, 160, 36,
    32, 36, 0, 0,
];

pub(crate) const YAML_HI: [u8; 32] = [
    161, 0, 74, 0, 0, 4, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 161, 0, 74, 0, 0, 4, 0, 4, 0, 0, 0, 0, 0, 0,
    0, 0,
];

impl Cursor {
    /// Single-pass YAML scanner for `Phase.Code` (`SH_LIT | F_QUOTE_YAML`, `LineStyle.Hash`, `BlockStyle.None`).
    pub(crate) fn scan_yaml_fast(&mut self, d: &[u8], lx: Lexer, st: &mut ScanState) -> Step {
        assert!(lx.end <= d.len() as u64);
        let end: u64 = lx.end;
        let mut n: YamlNode = self.yaml_node;
        let mut flow: u32 = match st.aux {
            ScanAux::Yaml(b) => load_u32_le(&b[..], 0),
            _ => 0,
        };
        let mut res = Step::Stop;
        let mut i: u64 = self.i;
        let (ylo, yhi) = (U8x32::from_array(YAML_LO), U8x32::from_array(YAML_HI));
        let (v0f, vsh, vz) = (U8x32::splat(15), U8x32::splat(4), U8x32::splat(0));
        let (v07, v08, v60, v80) = (
            U8x32::splat(7),
            U8x32::splat(8),
            U8x32::splat(96),
            U8x32::splat(128),
        );
        while i < end {
            if flow == 0
                && matches!(n, YamlNode::LineStart)
                && end >= 64
                && i <= end.wrapping_sub(64)
            {
                let (lim, mut lc, mut lm, mut lb, mut moved): (u64, u64, u64, u64, bool) = (
                    end.wrapping_sub(64),
                    self.code,
                    self.comments,
                    self.blanks,
                    false,
                );
                let mut cin: u64 = if matches!(self.line, LineKind::Code) {
                    1
                } else {
                    0
                };
                while i <= lim {
                    let (v0, v1) = (
                        U8x32::load(d, i as usize),
                        U8x32::load(d, i.wrapping_add(32) as usize),
                    );
                    let c0: U8x32 = ylo.swizzle(v0 & v0f) & yhi.swizzle(v0 >> vsh);
                    let c1: U8x32 = ylo.swizzle(v1 & v0f) & yhi.swizzle(v1 >> vsh);
                    let m_tok: u64 = (!(c0 & v07).eq(vz).bitmask()) as u64
                        | (((!(c1 & v07).eq(vz).bitmask()) as u64) << 32u64);
                    if m_tok != 0 && !((c0 | c1) & U8x32::splat(1)).eq(vz).all() {
                        return Step::Binary;
                    }
                    let m_nl: u64 =
                        c0.ge(v80).bitmask() as u64 | ((c1.ge(v80).bitmask() as u64) << 32u64);
                    let cut: u64 = if m_tok == 0 {
                        m_nl
                    } else {
                        m_nl & 1u64
                            .wrapping_shl(m_tok.trailing_zeros() as u64 as u32)
                            .wrapping_sub(1)
                    };
                    if cut == 0 {
                        break;
                    }
                    let span: u64 = 64u64.wrapping_sub(cut.leading_zeros() as u64);
                    let keep: u64 = if span == 64 {
                        !0
                    } else {
                        1u64.wrapping_shl(span as u32).wrapping_sub(1)
                    };
                    let nws: u64 = ((c0 & v60).eq(vz).bitmask() as u64
                        | (((c1 & v60).eq(vz).bitmask() as u64) << 32u64))
                        & keep;
                    let hm: u64 = ((!(c0 & v08).eq(vz).bitmask()) as u64
                        | (((!(c1 & v08).eq(vz).bitmask()) as u64) << 32u64))
                        & keep;
                    let s2: u64 = nws.wrapping_add((!cut)).wrapping_add(cin);
                    let (tot, cn): (u64, u64) =
                        (cut.count_ones() as u64, (s2 & cut).count_ones() as u64);
                    let cm: u64 = if hm != 0 {
                        (hm & (!s2)).count_ones() as u64
                    } else {
                        0
                    };
                    lc = lc.wrapping_add(cn.wrapping_sub(cm));
                    lm = lm.wrapping_add(cm);
                    lb = lb.wrapping_add(tot.wrapping_sub(cn));
                    cin = 0;
                    i = i.wrapping_add(span);
                    moved = true;
                }
                if moved {
                    self.code = lc;
                    self.comments = lm;
                    self.blanks = lb;
                    self.line = LineKind::Start;
                    self.line_lo = i;
                    self.seg_lo = i;
                    self.prev = b' ';
                    if i >= end {
                        break;
                    }
                }
            }
            if matches!(n, YamlNode::Plain) {
                if flow == 0 {
                    while i < end {
                        let c: u8 = YAML_CLS[d[i as usize] as u64 as usize];
                        if c == 1 || c == 2 || c >= 9 {
                            break;
                        }
                        i = i.wrapping_add(1);
                    }
                } else {
                    while i < end {
                        let c: u8 = YAML_CLS[d[i as usize] as u64 as usize];
                        if (c >= 1 && c <= 5) || c >= 9 {
                            break;
                        }
                        i = i.wrapping_add(1);
                    }
                }
                if i >= end {
                    self.line = LineKind::Code;
                    break;
                }
            } else if matches!(n, YamlNode::Prop) {
                if flow == 0 {
                    while i < end {
                        let c: u8 = YAML_CLS[d[i as usize] as u64 as usize];
                        if c == 1 || c >= 9 {
                            break;
                        }
                        i = i.wrapping_add(1);
                    }
                } else {
                    while i < end {
                        let c: u8 = YAML_CLS[d[i as usize] as u64 as usize];
                        if c == 1 || (c >= 3 && c <= 5) || c >= 9 {
                            break;
                        }
                        i = i.wrapping_add(1);
                    }
                }
                if i >= end {
                    self.line = LineKind::Code;
                    break;
                }
            }
            let c: u8 = YAML_CLS[d[i as usize] as u64 as usize];
            if c == 1 {
                if matches!(self.line, LineKind::Start) {
                    self.line = LineKind::Blank;
                }
                i = i.wrapping_add(1);
                while i < end && YAML_CLS[d[i as usize] as u64 as usize] == 1 {
                    i = i.wrapping_add(1);
                }
                n = match n {
                    YamlNode::LineStart
                    | YamlNode::Ready
                    | YamlNode::DocDash1
                    | YamlNode::DocDash3
                    | YamlNode::AfterColon
                    | YamlNode::AfterDash
                    | YamlNode::Prop => YamlNode::Ready,
                    _ => YamlNode::Plain,
                };
                continue;
            }
            if c == 10 {
                self.newline(i);
                n = YamlNode::LineStart;
                i = i.wrapping_add(1);
                continue;
            }
            if c == 9 {
                return Step::Binary;
            }
            if c == 11 {
                let prev_ws: bool = matches!(self.line, LineKind::Start)
                    || is_ws(byte_before(d, i, self.line_lo, lx.start, self.prev));
                if prev_ws {
                    self.line = mark_comment(self.line);
                    let nl: u64 = find_nl_or_nul(d, i.wrapping_add(1), end);
                    if nl >= end {
                        self.phase = Phase::LineComment;
                        i = end;
                        break;
                    }
                    if d[nl as usize] == 0 {
                        return Step::Binary;
                    }
                    self.newline(nl);
                    n = YamlNode::LineStart;
                    i = nl.wrapping_add(1);
                } else {
                    self.line = LineKind::Code;
                    if !matches!(n, YamlNode::Prop) {
                        n = YamlNode::Plain;
                    }
                    i = i.wrapping_add(1);
                }
                continue;
            }
            if c == 12 || c == 13 {
                self.line = LineKind::Code;
                if is_yaml_ready(n) {
                    if c == 12 {
                        let hit: u64 = find_nn2(d, i.wrapping_add(1), end, 34, 92);
                        if hit < end && d[hit as usize] == 34 {
                            n = YamlNode::Closed;
                            i = hit.wrapping_add(1);
                            self.seg_lo = i;
                            continue;
                        }
                        self.phase = Phase::Str(StrMode::Double);
                        i = i.wrapping_add(1);
                        res = Step::Go;
                        break;
                    }
                    let hit: u64 = find_nn1(d, i.wrapping_add(1), end, 39);
                    if hit.wrapping_add(1) < end
                        && d[hit as usize] == 39
                        && d[hit.wrapping_add(1) as usize] != 39
                    {
                        n = YamlNode::Closed;
                        i = hit.wrapping_add(1);
                        self.seg_lo = i;
                        continue;
                    }
                    self.phase = Phase::Str(StrMode::Single);
                    i = i.wrapping_add(1);
                    res = Step::Go;
                    break;
                }
                if !matches!(n, YamlNode::Prop) {
                    n = YamlNode::Plain;
                }
                i = i.wrapping_add(1);
                continue;
            }
            if matches!(self.line, LineKind::Start) || matches!(self.line, LineKind::Blank) {
                self.line = LineKind::Code;
                self.line_lo = i;
                self.seg_lo = i;
            } else {
                self.line = LineKind::Code;
            }
            i = i.wrapping_add(1);
            match c {
                0 => {
                    n = YamlNode::Plain;
                }
                2 => {
                    n = match n {
                        YamlNode::Closed => YamlNode::Ready,
                        YamlNode::Prop => YamlNode::Prop,
                        _ => YamlNode::AfterColon,
                    };
                }
                3 => {
                    if is_yaml_ready(n) || flow > 0 {
                        if flow < 4294967295 {
                            flow = flow.wrapping_add(1);
                        }
                        n = YamlNode::Ready;
                    } else {
                        n = YamlNode::Plain;
                    }
                }
                4 => {
                    if flow > 0 {
                        flow = flow.wrapping_sub(1);
                        n = YamlNode::Closed;
                    } else {
                        n = YamlNode::Plain;
                    }
                }
                5 => {
                    n = if flow > 0 {
                        YamlNode::Ready
                    } else {
                        YamlNode::Plain
                    };
                }
                6 => {
                    n = match n {
                        YamlNode::LineStart => YamlNode::DocDash1,
                        YamlNode::DocDash1 => YamlNode::DocDash2,
                        YamlNode::DocDash2 => YamlNode::DocDash3,
                        YamlNode::Ready => YamlNode::AfterDash,
                        _ => YamlNode::Plain,
                    };
                }
                7 => {
                    n = if is_yaml_ready(n) {
                        YamlNode::AfterDash
                    } else {
                        YamlNode::Plain
                    };
                }
                _ => {
                    n = if is_yaml_ready(n) {
                        YamlNode::Prop
                    } else {
                        YamlNode::Plain
                    };
                }
            }
        }
        self.i = i;
        self.yaml_node = n;
        if flow == 0 {
            st.aux = ScanAux::None;
        } else {
            let mut b = [0u8; 4];
            store_u32_le(&mut b[..], 0, flow);
            st.aux = ScanAux::Yaml(b);
        }
        res
    }
}

#[inline(always)]
pub(crate) fn is_inline_esc(b: u8) -> bool {
    b != 10 && b != 13 && b != 0
}

#[inline]
pub(crate) fn is_cpp_delim_char(b: u8) -> bool {
    b > b' ' && b != 40 && b != 41 && b != b'\\'
}

#[inline(always)]
pub(crate) fn mark_comment(l: LineKind) -> LineKind {
    if matches!(l, LineKind::Code) {
        l
    } else {
        LineKind::Comment
    }
}

#[inline(always)]
pub(crate) fn has_flag(spec: LangSpec, bit: u32) -> bool {
    (spec.flags & bit) != 0
}

#[inline]
pub(crate) fn has_non_ws(d: &[u8], from: u64, to: u64) -> bool {
    assert!(from <= to && to <= d.len() as u64);
    let mut i: u64 = from;
    while i.wrapping_add(8) <= to {
        if load_u64_le(d, i) != PAT_SP {
            break;
        }
        i = i.wrapping_add(8);
    }
    while i < to {
        if !is_ws(d[i as usize]) {
            return true;
        }
        i = i.wrapping_add(1);
    }
    false
}

#[inline]
pub(crate) fn need_defer(partial: bool, hit: u64, start: u64, end: u64, need: u64) -> bool {
    partial && hit.wrapping_add(need) > end && (hit > start || end.wrapping_sub(start) < need)
}

/// Fast leading-whitespace skip: jumps 8 spaces at a time via SWAR before checking tabs/CR.
#[inline]
pub(crate) fn skip_ws(d: &[u8], from: u64, end: u64) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let result__: u64 = {
        let mut i: u64 = from;
        while i.wrapping_add(8) <= end {
            let w: u64 = load_u64_le(d, i);
            if w != PAT_SP {
                i = i.wrapping_add(((w ^ PAT_SP).trailing_zeros() as u64 >> 3u64));
                break;
            }
            i = i.wrapping_add(8);
        }
        while i < end {
            let b: u8 = d[i as usize];
            if b == b' ' {
                i = i.wrapping_add(1);
            } else if b <= b'\r' && (b == b'\t' || b == b'\r' || b == 11 || b == 12) {
                i = i.wrapping_add(1);
            } else {
                break;
            }
        }
        i
    };
    let r = result__;
    assert!(r >= from && r <= end);
    result__
}

/// First offset in `d[from..end]` equal to `\0` or `\n`, or `end` (64B SIMD + 32B SIMD + 8B SWAR + scalar tail).
#[inline(always)]
pub(crate) fn find_nl_or_nul(d: &[u8], from: u64, end: u64) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let result__ = (|| -> u64 {
        let mut i: u64 = from;
        let vz: U8x32 = U8x32::splat(0);
        let vn: U8x32 = U8x32::splat(10);
        while i.wrapping_add(64) <= end {
            let w0_: &[_; 64] = rt::window(d, i);
            let v0: U8x32 = U8x32::load(w0_, 0);
            let v1: U8x32 = U8x32::load(w0_, 32);
            let h0: M8x32 = v0.eq(vz) | v0.eq(vn);
            let h1: M8x32 = v1.eq(vz) | v1.eq(vn);
            if (h0 | h1).any() {
                let m0: u32 = h0.bitmask();
                if m0 != 0 {
                    return i.wrapping_add(m0.trailing_zeros() as u32 as u64);
                }
                return i
                    .wrapping_add(32)
                    .wrapping_add(h1.bitmask().trailing_zeros() as u32 as u64);
            }
            i = i.wrapping_add(64);
        }
        if i.wrapping_add(32) <= end {
            let v: U8x32 = U8x32::load(d, i as usize);
            let m: u32 = (v.eq(vz) | v.eq(vn)).bitmask();
            if m != 0 {
                return i.wrapping_add(m.trailing_zeros() as u32 as u64);
            }
            i = i.wrapping_add(32);
        }
        while i.wrapping_add(8) <= end {
            let w: u64 = load_u64_le(d, i);
            let m: u64 = (z_raw(w) | b_raw(w, PAT_NL)) & HIGHS;
            if m != 0 {
                return i.wrapping_add(first_hit(m));
            }
            i = i.wrapping_add(8);
        }
        while i < end {
            let b: u8 = d[i as usize];
            if b == b'\n' || b == 0 {
                return i;
            }
            i = i.wrapping_add(1);
        }
        end
    })();
    let r = result__;
    assert!(r >= from && r <= end);
    result__
}

/// First offset in `d[from..end]` equal to `\0`, `\n`, or `a`.
#[inline]
pub(crate) fn find_nn1(d: &[u8], from: u64, end: u64, a: u8) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let result__ = (|| -> u64 {
        let mut i: u64 = from;
        if i.wrapping_add(32) <= end {
            let vz: U8x32 = U8x32::splat(0);
            let vn: U8x32 = U8x32::splat(10);
            let va: U8x32 = U8x32::splat(a);
            while i.wrapping_add(32) <= end {
                let v: U8x32 = U8x32::load(d, i as usize);
                let m: u32 = (v.eq(vz) | v.eq(vn) | v.eq(va)).bitmask();
                if m != 0 {
                    return i.wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                i = i.wrapping_add(32);
            }
        }
        let pa: u64 = splat(a);
        while i.wrapping_add(8) <= end {
            let w: u64 = load_u64_le(d, i);
            let m: u64 = (z_raw(w) | b_raw(w, PAT_NL) | b_raw(w, pa)) & HIGHS;
            if m != 0 {
                return i.wrapping_add(first_hit(m));
            }
            i = i.wrapping_add(8);
        }
        while i < end {
            let x: u8 = d[i as usize];
            if x == 10 || x == 0 || x == a {
                return i;
            }
            i = i.wrapping_add(1);
        }
        end
    })();
    let r = result__;
    assert!(r >= from && r <= end);
    result__
}

/// First offset in `d[from..end]` equal to `\0`, `\n`, `a`, or `b`.
#[inline(always)]
pub(crate) fn find_nn2(d: &[u8], from: u64, end: u64, a: u8, b: u8) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let result__ = (|| -> u64 {
        let mut i: u64 = from;
        if i.wrapping_add(32) <= end {
            let vz: U8x32 = U8x32::splat(0);
            let vn: U8x32 = U8x32::splat(10);
            let va: U8x32 = U8x32::splat(a);
            let vb: U8x32 = U8x32::splat(b);
            while i.wrapping_add(32) <= end {
                let v: U8x32 = U8x32::load(d, i as usize);
                let m: u32 = ((v.eq(vz) | v.eq(vn)) | (v.eq(va) | v.eq(vb))).bitmask();
                if m != 0 {
                    return i.wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                i = i.wrapping_add(32);
            }
        }
        let pa: u64 = splat(a);
        let pb: u64 = splat(b);
        while i.wrapping_add(8) <= end {
            let w: u64 = load_u64_le(d, i);
            let m: u64 = (z_raw(w) | b_raw(w, PAT_NL) | b_raw(w, pa) | b_raw(w, pb)) & HIGHS;
            if m != 0 {
                return i.wrapping_add(first_hit(m));
            }
            i = i.wrapping_add(8);
        }
        while i < end {
            let x: u8 = d[i as usize];
            if x == 10 || x == 0 || x == a || x == b {
                return i;
            }
            i = i.wrapping_add(1);
        }
        end
    })();
    let r = result__;
    assert!(r >= from && r <= end);
    result__
}

/// First offset in `d[from..end]` equal to `\0`, `\n`, `a`, `b`, or `c`.
#[inline]
pub(crate) fn find_nn3(d: &[u8], from: u64, end: u64, a: u8, b: u8, c: u8) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let result__ = (|| -> u64 {
        let mut i: u64 = from;
        if i.wrapping_add(32) <= end {
            let vz: U8x32 = U8x32::splat(0);
            let vn: U8x32 = U8x32::splat(10);
            let va: U8x32 = U8x32::splat(a);
            let vb: U8x32 = U8x32::splat(b);
            let vc: U8x32 = U8x32::splat(c);
            while i.wrapping_add(32) <= end {
                let v: U8x32 = U8x32::load(d, i as usize);
                let m: u32 = ((v.eq(vz) | v.eq(vn)) | (v.eq(va) | v.eq(vb)) | v.eq(vc)).bitmask();
                if m != 0 {
                    return i.wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                i = i.wrapping_add(32);
            }
        }
        let pa: u64 = splat(a);
        let pb: u64 = splat(b);
        let pc: u64 = splat(c);
        while i.wrapping_add(8) <= end {
            let w: u64 = load_u64_le(d, i);
            let m: u64 =
                (z_raw(w) | b_raw(w, PAT_NL) | b_raw(w, pa) | b_raw(w, pb) | b_raw(w, pc)) & HIGHS;
            if m != 0 {
                return i.wrapping_add(first_hit(m));
            }
            i = i.wrapping_add(8);
        }
        while i < end {
            let x: u8 = d[i as usize];
            if x == 10 || x == 0 || x == a || x == b || x == c {
                return i;
            }
            i = i.wrapping_add(1);
        }
        end
    })();
    let r = result__;
    assert!(r >= from && r <= end);
    result__
}

/// First offset in `d[from..end]` equal to `\0`, `\n`, `a`, `b`, `c`, or `e`.
#[inline]
pub(crate) fn find_nn4(d: &[u8], from: u64, end: u64, a: u8, b: u8, c: u8, e: u8) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let result__ = (|| -> u64 {
        let mut i: u64 = from;
        if i.wrapping_add(32) <= end {
            let vz: U8x32 = U8x32::splat(0);
            let vn: U8x32 = U8x32::splat(10);
            let va: U8x32 = U8x32::splat(a);
            let vb: U8x32 = U8x32::splat(b);
            let vc: U8x32 = U8x32::splat(c);
            let ve: U8x32 = U8x32::splat(e);
            while i.wrapping_add(32) <= end {
                let v: U8x32 = U8x32::load(d, i as usize);
                let m: u32 =
                    ((v.eq(vz) | v.eq(vn)) | (v.eq(va) | v.eq(vb)) | (v.eq(vc) | v.eq(ve)))
                        .bitmask();
                if m != 0 {
                    return i.wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                i = i.wrapping_add(32);
            }
        }
        let pa: u64 = splat(a);
        let pb: u64 = splat(b);
        let pc: u64 = splat(c);
        let pe: u64 = splat(e);
        while i.wrapping_add(8) <= end {
            let w: u64 = load_u64_le(d, i);
            let m: u64 = (z_raw(w)
                | b_raw(w, PAT_NL)
                | b_raw(w, pa)
                | b_raw(w, pb)
                | b_raw(w, pc)
                | b_raw(w, pe))
                & HIGHS;
            if m != 0 {
                return i.wrapping_add(first_hit(m));
            }
            i = i.wrapping_add(8);
        }
        while i < end {
            let x: u8 = d[i as usize];
            if x == 10 || x == 0 || x == a || x == b || x == c || x == e {
                return i;
            }
            i = i.wrapping_add(1);
        }
        end
    })();
    let r = result__;
    assert!(r >= from && r <= end);
    result__
}

#[inline]
pub(crate) fn line_lead(s: LineStyle) -> u8 {
    match s {
        LineStyle::None => 0,
        LineStyle::Slash => 47,
        LineStyle::Hash => 35,
        LineStyle::Dash => 45,
        LineStyle::Semi => 59,
        LineStyle::Percent => 37,
    }
}

#[inline]
pub(crate) fn block_leads(b: BlockStyle) -> (u8, u8) {
    match b {
        BlockStyle::None => (0, 0),
        BlockStyle::SlashStar => (47, 42),
        BlockStyle::Html => (60, 45),
        BlockStyle::BraceDash => (123, 45),
        BlockStyle::ParenStar => (40, 42),
        BlockStyle::Lua => (45, 93),
    }
}

#[inline]
pub(crate) fn at_line(d: &[u8], i: u64, end: u64, s: LineStyle) -> bool {
    match s {
        LineStyle::None => false,
        LineStyle::Hash => d[i as usize] == 35,
        LineStyle::Semi => d[i as usize] == 59,
        LineStyle::Percent => d[i as usize] == 37,
        LineStyle::Slash => {
            i.wrapping_add(1) < end && d[i as usize] == 47 && d[i.wrapping_add(1) as usize] == 47
        }
        LineStyle::Dash => {
            i.wrapping_add(1) < end && d[i as usize] == 45 && d[i.wrapping_add(1) as usize] == 45
        }
    }
}

/// Checks a Lua `[=*[` opener at `pos` (`d[pos] == '['`). Returns `(kind, eq_count)` where
/// `kind` is `1` (matched), `0` (not an opener), or `2` (incomplete at `end`, retry next chunk).
pub(crate) fn lua_bracket_open(d: &[u8], pos: u64, end: u64) -> (u8, u32) {
    assert!(pos <= end && end <= d.len() as u64);
    if pos >= end || d[pos as usize] != 91 {
        return (0, 0);
    }
    let mut k: u64 = pos.wrapping_add(1);
    while k < end && d[k as usize] == 61 && k.wrapping_sub(pos.wrapping_add(1)) < MAX_RAW_HASHES {
        k = k.wrapping_add(1);
    }
    if k >= end {
        return (2, 0);
    }
    if d[k as usize] == 91 {
        (1, k.wrapping_sub(pos.wrapping_add(1)) as u32)
    } else {
        (0, 0)
    }
}

pub(crate) fn lua_bracket_close(d: &[u8], pos: u64, end: u64, eq: u32) -> bool {
    assert!(pos <= end && end <= d.len() as u64);
    let need: u64 = eq as u64;
    if pos.wrapping_add(1).wrapping_add(need) >= end
        || d[pos as usize] != 93
        || d[pos.wrapping_add(1).wrapping_add(need) as usize] != 93
    {
        return false;
    }
    for h in 1..need.wrapping_add(1) {
        if d[pos.wrapping_add(h) as usize] != 61 {
            return false;
        }
    }
    true
}

#[inline]
pub(crate) fn open_len(d: &[u8], i: u64, end: u64, b: BlockStyle) -> u64 {
    match b {
        BlockStyle::None => 0,
        BlockStyle::SlashStar => {
            if i.wrapping_add(1) < end && d[i as usize] == 47 && d[i.wrapping_add(1) as usize] == 42
            {
                2
            } else {
                0
            }
        }
        BlockStyle::BraceDash => {
            if i.wrapping_add(1) < end
                && d[i as usize] == 123
                && d[i.wrapping_add(1) as usize] == 45
            {
                2
            } else {
                0
            }
        }
        BlockStyle::ParenStar => {
            if i.wrapping_add(1) < end && d[i as usize] == 40 && d[i.wrapping_add(1) as usize] == 42
            {
                2
            } else {
                0
            }
        }
        BlockStyle::Html => {
            if i.wrapping_add(3) < end
                && d[i as usize] == 60
                && d[i.wrapping_add(1) as usize] == 33
                && d[i.wrapping_add(2) as usize] == 45
                && d[i.wrapping_add(3) as usize] == 45
            {
                4
            } else {
                0
            }
        }
        BlockStyle::Lua => 0,
    }
}

#[inline]
pub(crate) fn close_len(d: &[u8], i: u64, end: u64, b: BlockStyle, eq: u32) -> u64 {
    match b {
        BlockStyle::None => 0,
        BlockStyle::SlashStar => {
            if i + 1 < end && d[i as usize] == 42 && d[(i + 1) as usize] == 47 {
                2
            } else {
                0
            }
        }
        BlockStyle::BraceDash => {
            if i + 1 < end && d[i as usize] == 45 && d[(i + 1) as usize] == 125 {
                2
            } else {
                0
            }
        }
        BlockStyle::ParenStar => {
            if i + 1 < end && d[i as usize] == 42 && d[(i + 1) as usize] == 41 {
                2
            } else {
                0
            }
        }
        BlockStyle::Lua => {
            if lua_bracket_close(d, i, end, eq) {
                2 + eq as u64
            } else {
                0
            }
        }
        BlockStyle::Html => {
            if i + 2 < end
                && d[i as usize] == 45
                && d[(i + 1) as usize] == 45
                && d[(i + 2) as usize] == 62
            {
                3
            } else {
                0
            }
        }
    }
}

#[inline]
pub(crate) fn min_open_need(b: BlockStyle) -> u64 {
    match b {
        BlockStyle::None => 1,
        BlockStyle::Html | BlockStyle::Lua => 4,
        _ => 2,
    }
}

#[inline]
pub(crate) fn min_close_need(b: BlockStyle, eq: u32) -> u64 {
    match b {
        BlockStyle::None => 1,
        BlockStyle::Html => 3,
        BlockStyle::Lua => 2 + eq as u64,
        _ => 2,
    }
}

pub(crate) fn skip_char(d: &[u8], i: u64, end: u64) -> u64 {
    if i + 2 < end
        && d[(i + 1) as usize] != 92
        && d[(i + 1) as usize] != 39
        && d[(i + 1) as usize] != 10
        && d[(i + 1) as usize] != 0
        && d[(i + 2) as usize] == 39
    {
        return i + 3;
    }
    if i + 3 < end
        && d[(i + 1) as usize] == 92
        && d[(i + 2) as usize] != 10
        && d[(i + 2) as usize] != 0
    {
        let lim: u64 = if i + 13 < end { i + 13 } else { end };
        for k in (i + 3)..lim {
            let b: u8 = d[k as usize];
            if b == b'\'' {
                return k + 1;
            }
            if b == b'\n' || b == 0 || is_ws(b) {
                break;
            }
        }
    } else if i + 2 < end && d[(i + 1) as usize] >= 128 {
        let lim: u64 = if i + 6 < end { i + 6 } else { end };
        for k in (i + 2)..lim {
            let b: u8 = d[k as usize];
            if b == b'\'' {
                return k + 1;
            }
            if b == b'\n' || b == 0 {
                break;
            }
        }
    }
    i + 1
}

#[inline(always)]
pub(crate) fn byte_before(d: &[u8], pos: u64, line_lo: u64, start: u64, prev: u8) -> u8 {
    if pos > line_lo {
        d[pos.wrapping_sub(1) as usize]
    } else if pos == start {
        prev
    } else {
        b' '
    }
}

#[inline]
pub(crate) fn ident_before(d: &[u8], pos: u64, line_lo: u64, start: u64, prev: u8) -> bool {
    is_ident(byte_before(d, pos, line_lo, start, prev))
}

pub(crate) fn is_js_quote_kw(w: &[u8]) -> bool {
    match w.len() as u64 {
        2 => rt::bytes::eq(w, b"in") || rt::bytes::eq(w, b"of") || rt::bytes::eq(w, b"as"),
        3 => rt::bytes::eq(w, b"new"),
        4 => {
            rt::bytes::eq(w, b"case")
                || rt::bytes::eq(w, b"void")
                || rt::bytes::eq(w, b"else")
                || rt::bytes::eq(w, b"from")
        }
        5 => rt::bytes::eq(w, b"throw") || rt::bytes::eq(w, b"yield") || rt::bytes::eq(w, b"await"),
        6 => {
            rt::bytes::eq(w, b"return")
                || rt::bytes::eq(w, b"typeof")
                || rt::bytes::eq(w, b"delete")
                || rt::bytes::eq(w, b"export")
                || rt::bytes::eq(w, b"import")
        }
        7 => rt::bytes::eq(w, b"default") || rt::bytes::eq(w, b"extends"),
        9 => rt::bytes::eq(w, b"satisfies"),
        10 => rt::bytes::eq(w, b"instanceof"),
        _ => false,
    }
}

pub(crate) fn js_kw_before(d: &[u8], hit: u64, line_lo: u64, start: u64, st: ScanState) -> bool {
    let mut p: u64 = hit;
    while p > line_lo && is_js_ident(d[p.wrapping_sub(1) as usize]) && hit.wrapping_sub(p) < 11 {
        p = p.wrapping_sub(1);
    }
    let local_len: u64 = hit.wrapping_sub(p);
    if local_len >= 11 {
        return false;
    }
    if p > start {
        return is_js_quote_kw(&d[p as usize..hit as usize]);
    }
    let prev_len: u64 = st.ident_len as u64;
    let total: u64 = prev_len.wrapping_add(local_len);
    if total > 10 {
        return false;
    }
    let mut buf: [u8; 10] = [0u8; 10];
    for h in 0..prev_len {
        buf[h as usize] = st.ident_buf[h as usize];
    }
    for h in 0..local_len {
        buf[prev_len.wrapping_add(h) as usize] = d[start.wrapping_add(h) as usize];
    }
    is_js_quote_kw(&buf[..total as usize])
}

pub(crate) fn save_ident_tail(d: &[u8], start: u64, line_lo: u64, end: u64, st: &mut ScanState) {
    let mut p: u64 = end;
    while p > line_lo && is_js_ident(d[p.wrapping_sub(1) as usize]) && end.wrapping_sub(p) < 11 {
        p = p.wrapping_sub(1);
    }
    let local_len: u64 = end.wrapping_sub(p);
    if local_len >= 11 {
        st.ident_len = 11;
        return;
    }
    if p == start {
        let prev_len: u64 = st.ident_len as u64;
        let total: u64 = prev_len.wrapping_add(local_len);
        if total > 10 {
            st.ident_len = 11;
            return;
        }
        for h in 0..local_len {
            st.ident_buf[prev_len.wrapping_add(h) as usize] = d[start.wrapping_add(h) as usize];
        }
        st.ident_len = total as u8;
    } else {
        for h in 0..local_len {
            st.ident_buf[h as usize] = d[p.wrapping_add(h) as usize];
        }
        st.ident_len = local_len as u8;
    }
}

pub const RX_STACK_CAP: u8 = 32;

pub const SC_NONE: u8 = 0;

pub const SC_BRACE_BLOCK: u8 = 1;

pub const SC_BRACE_EXPR: u8 = 2;

pub const SC_PAREN_EXPR: u8 = 3;

pub const SC_PAREN_FN_EXPR: u8 = 4;

pub const SC_PAREN_CTRL: u8 = 5;

pub const SC_PAREN_FOR_LHS: u8 = 6;

pub const SC_BRACKET: u8 = 7;

pub const SC_JSX_TAG: u8 = 8;

pub const SC_JSX_SELF: u8 = 9;

pub const SC_JSX_CLOSE: u8 = 10;

pub const SC_JSX_CHILD: u8 = 11;

pub const SC_TYPE_ANGLE: u8 = 12;

pub const SC_PAREN_CLASS_EXT: u8 = 13;

pub(crate) const SC_TEMPLATE: u8 = 14;

pub const SC_OVER: u8 = 15;

pub const FL_IN_CASE: u8 = 1;

pub(crate) const FL_OUTER_TERN: u8 = 2;

/// Loads the 33-bit per-depth `case` mask (depths 0..31 in `case_mask`, depth 32 in `FL_IN_CASE`).
#[inline(always)]
pub(crate) fn rx_load_case(rx: JsRegex) -> u64 {
    load_u32_le(&rx.case_mask[..], 0) as u64 | (((rx.flags & FL_IN_CASE) as u64) << 32)
}

/// Stores the 33-bit per-depth `case` mask and ternary flags back into `rx`.
#[inline(always)]
pub(crate) fn rx_save_case(rx: &mut JsRegex, cm: u64, flags: u8) {
    store_u32_le(&mut rx.case_mask[..], 0, (cm & 0xffff_ffff) as u32);
    rx.flags = (flags & !FL_IN_CASE) | ((cm >> 32) as u8 & FL_IN_CASE);
}

/// Whether the active `case` at `depth` owns the shared 6-bit ternary counter in `flags >> 2`.
#[inline(always)]
pub(crate) fn rx_owns_tern(cm: u64, flags: u8, depth: u8, over: u8) -> bool {
    let bit = 1u64.wrapping_shl(depth as u64 as u32);
    over == 0
        && (cm & bit) != 0
        && ((cm & bit.wrapping_sub(1)) == 0 || (flags & FL_OUTER_TERN) == 0)
}

/// Marks a `case` label open at `depth`, preserving enclosing `case` bits.
/// `FL_OUTER_TERN` preserves only the outermost open `case`'s (lowest set bit) ternary count.
#[inline(always)]
pub(crate) fn rx_set_case(cm: &mut u64, flags: &mut u8, depth: u8, over: u8) {
    if over > 0 {
        return;
    }
    let bit = 1u64.wrapping_shl(depth as u64 as u32);
    let keep_outer = (*cm & bit.wrapping_sub(1)) != 0
        && (*flags >> 2) > 0
        && ((*flags & FL_OUTER_TERN) != 0 || (*cm & (*cm).wrapping_sub(1)) == 0);
    *flags = if keep_outer {
        *flags | FL_OUTER_TERN
    } else {
        0
    };
    *cm = *cm | bit;
}

/// Clears any open `case` label at `depth`, releasing the ternary counter when it belonged here.
#[inline(always)]
pub(crate) fn rx_clear_case(cm: &mut u64, flags: &mut u8, depth: u8, over: u8) {
    let bit = 1u64.wrapping_shl(depth as u64 as u32);
    if over > 0 || (*cm & bit) == 0 {
        return;
    }
    *cm = *cm & !bit;
    if *cm == 0 || (*flags & FL_OUTER_TERN) == 0 {
        *flags = 0;
    } else if (*cm & (*cm).wrapping_sub(1)) == 0 {
        *flags = *flags & !FL_OUTER_TERN;
    }
}

#[inline(always)]
pub fn is_open_jsx_frame(v: u8) -> bool {
    v == SC_JSX_TAG || v == SC_JSX_SELF || v == SC_JSX_CLOSE || v == SC_TYPE_ANGLE
}

#[inline]
pub fn rx_top(rx: JsRegex) -> u8 {
    if rx.over > 0 {
        return SC_OVER;
    }
    if rx.depth == 0 || rx.depth > RX_STACK_CAP {
        return SC_NONE;
    }
    let idx: u64 = rx.depth.wrapping_sub(1) as u64;
    let byte: u8 = rx.stack[(idx >> 1u64) as usize];
    if (idx & 1) == 0 {
        byte & 15
    } else {
        byte >> 4u8
    }
}

#[inline]
pub fn rx_set_top(rx: &mut JsRegex, v: u8) {
    if rx.over > 0 || rx.depth == 0 || rx.depth > RX_STACK_CAP {
        return;
    }
    let idx: u64 = rx.depth.wrapping_sub(1) as u64;
    let si: u64 = idx >> 1u64;
    let cur: u8 = rx.stack[si as usize];
    let nv: u8 = v & 15;
    rx.stack[si as usize] = if (idx & 1) == 0 {
        (cur & 240) | nv
    } else {
        (cur & 15) | (nv << 4u8)
    };
}

#[inline(always)]
pub fn rx_is_allow(ctx: RegexCtx) -> bool {
    match ctx {
        RegexCtx::AllowStmt
        | RegexCtx::AllowExpr
        | RegexCtx::Eq
        | RegexCtx::Plus
        | RegexCtx::Minus
        | RegexCtx::Ques
        | RegexCtx::Lt => true,
        _ => false,
    }
}

pub(crate) const fn build_js_cls() -> [u8; 256] {
    let mut t: [u8; 256] = [22u8; 256];
    t[32] = 0;
    t[9] = 0;
    t[13] = 0;
    t[11] = 0;
    t[12] = 0;
    let mut i_next__: u64 = 48u64;
    while i_next__ < 58 {
        let i = i_next__;
        i_next__ += 1;

        t[i as usize] = 1;
    }
    let mut i_next__: u64 = 65u64;
    while i_next__ < 91 {
        let i = i_next__;
        i_next__ += 1;

        t[i as usize] = 1;
    }
    let mut i_next__: u64 = 97u64;
    while i_next__ < 123 {
        let i = i_next__;
        i_next__ += 1;

        t[i as usize] = 1;
    }
    let mut i_next__: u64 = 128u64;
    while i_next__ < 256 {
        let i = i_next__;
        i_next__ += 1;

        t[i as usize] = 1;
    }
    t[95] = 1;
    t[36] = 1;
    t[43] = 2;
    t[45] = 3;
    t[63] = 4;
    t[46] = 5;
    t[61] = 6;
    t[62] = 7;
    t[60] = 8;
    t[123] = 9;
    t[125] = 10;
    t[40] = 11;
    t[41] = 12;
    t[91] = 13;
    t[93] = 14;
    t[59] = 15;
    t[44] = 16;
    t[58] = 17;
    t[33] = 18;
    t[42] = 19;
    t[37] = 20;
    t[38] = 20;
    t[124] = 20;
    t[94] = 20;
    t[126] = 20;
    t[35] = 21;
    t[0] = 23;
    t[10] = 24;
    t[47] = 25;
    t[34] = 26;
    t[39] = 27;
    t[96] = 28;
    t
}

pub(crate) const JS_CLS: [u8; 256] = build_js_cls();

/// Classifies a JS/TS keyword (`d[lo..lo+n]`, `n in 2..=10, n != 9`) without loops (`0` = ordinary).
#[inline(always)]
pub(crate) fn js_kw_tag(d: &[u8], lo: u64, n: u64) -> u8 {
    assert!(lo.wrapping_add(n) <= d.len() as u64);
    let b0: u8 = d[lo as usize];
    if n == 10 {
        return if b0 == 105
            && load_u64_le(d, lo) == 0x65636e6174736e69
            && d[lo.wrapping_add(8) as usize] == 111
            && d[lo.wrapping_add(9) as usize] == 102
        {
            1
        } else {
            0
        };
    }
    if b0 < 97 || b0 > 121 {
        return 0;
    }
    let key: u64 = if lo.wrapping_add(8) <= d.len() as u64 {
        load_u64_le(d, lo) & 1u64.wrapping_shl((n << 3u64) as u32).wrapping_sub(1)
    } else {
        let mut k: u64 = 0;
        let mut j: u64 = n;
        while j > 0 {
            j = j.wrapping_sub(1);
            k = (k << 8u64) | d[lo.wrapping_add(j) as usize] as u64;
        }
        k
    };
    // Note: when n == 8, 1u64 << 64 wraps to 0 on x86_64 unless masked — handle n == 8 directly below.
    let key8: u64 = if n == 8 { load_u64_le(d, lo) } else { key };
    match key8 {
        0x6e69 => 2,                                              // in
        0x666f => 3,                                              // of
        0x6f64 | 0x797274 | 0x65736c65 | 0x796c6c616e6966 => 4,   // do, try, else, finally
        0x6669 | 0x68746977 | 0x656c696877 | 0x686374697773 => 5, // if, with, while, switch
        0x726f66 => 6,                                            // for
        0x726176 | 0x74736e6f63 => 7,                             // var, const
        0x74656c => 8,                                            // let
        0x65736163 => 9,                                          // case
        0x6863746163 => 10,                                       // catch
        0x7469617761 => 11,                                       // await
        0x636e797361 => 12,                                       // async
        0x7373616c63 => 13,                                       // class
        0x74726f707865 => 14,                                     // export
        0x746c7561666564 => 15,                                   // default
        0x73646e65747865 => 16,                                   // extends
        0x6e6f6974636e7566 => 17,                                 // function
        0x77656e | 0x64696f76 | 0x776f726874 | 0x646c656979 | 0x6574656c6564 | 0x6e7275746572
        | 0x666f65707974 => 1, // new, void, throw, yield, delete, return, typeof
        _ => 0,
    }
}

#[inline(always)]
pub(crate) fn rx_apply_kw(
    tag: u8,
    from_stmt: bool,
    from_val: bool,
    prev_pend: RegexPend,
    top: u8,
    is_jsx: bool,
) -> (RegexCtx, RegexPend, u8, u8) {
    let ord_pend: RegexPend =
        if matches!(prev_pend, RegexPend::FnExpr) || matches!(prev_pend, RegexPend::ClassExpr) {
            prev_pend
        } else if from_stmt {
            RegexPend::LabelIdent
        } else {
            RegexPend::None
        };
    let decl_ok: bool = from_stmt
        || matches!(prev_pend, RegexPend::Export)
        || matches!(prev_pend, RegexPend::ExportDefault);
    match tag {
        1 => (RegexCtx::AllowExpr, RegexPend::None, 255, 255),
        2 => (
            RegexCtx::AllowExpr,
            RegexPend::None,
            if top == SC_PAREN_FOR_LHS {
                SC_PAREN_CTRL
            } else {
                255
            },
            255,
        ),
        3 => {
            if top == SC_PAREN_FOR_LHS && from_val && !matches!(prev_pend, RegexPend::ForDecl) {
                (RegexCtx::AllowExpr, RegexPend::None, SC_PAREN_CTRL, 255)
            } else {
                (RegexCtx::Deny, ord_pend, 255, 255)
            }
        }
        4 => (RegexCtx::AllowStmt, RegexPend::None, 255, 255),
        5 => (RegexCtx::Deny, RegexPend::Ctrl, 255, 255),
        6 => (RegexCtx::Deny, RegexPend::CtrlFor, 255, 255),
        7 => (
            RegexCtx::Deny,
            if top == SC_PAREN_FOR_LHS && !from_val {
                RegexPend::ForDecl
            } else {
                RegexPend::None
            },
            255,
            255,
        ),
        8 => {
            if top == SC_PAREN_FOR_LHS && !from_val {
                (RegexCtx::Deny, RegexPend::ForDecl, 255, 255)
            } else {
                (RegexCtx::Deny, ord_pend, 255, 255)
            }
        }
        9 => (
            RegexCtx::AllowExpr,
            RegexPend::None,
            255,
            if top == SC_NONE || top == SC_BRACE_BLOCK {
                FL_IN_CASE
            } else {
                255
            },
        ),
        10 => (RegexCtx::AllowStmt, RegexPend::Ctrl, 255, 255),
        11 => (
            RegexCtx::AllowExpr,
            if matches!(prev_pend, RegexPend::CtrlFor) {
                RegexPend::CtrlFor
            } else {
                RegexPend::None
            },
            255,
            255,
        ),
        12 => {
            if decl_ok {
                (RegexCtx::Deny, RegexPend::AsyncStmt, 255, 255)
            } else {
                (RegexCtx::Deny, ord_pend, 255, 255)
            }
        }
        13 => (
            RegexCtx::Deny,
            if !decl_ok {
                RegexPend::ClassExpr
            } else {
                RegexPend::None
            },
            255,
            255,
        ),
        14 => {
            if from_stmt {
                (RegexCtx::AllowStmt, RegexPend::Export, 255, 255)
            } else {
                (RegexCtx::Deny, RegexPend::None, 255, 255)
            }
        }
        15 => (
            RegexCtx::AllowExpr,
            if matches!(prev_pend, RegexPend::Export) {
                RegexPend::ExportDefault
            } else {
                RegexPend::DefaultKw
            },
            255,
            255,
        ),
        16 => {
            if is_jsx && top == SC_JSX_TAG {
                (RegexCtx::Deny, RegexPend::JsxExtends, 255, 255)
            } else {
                (RegexCtx::Deny, ord_pend, 255, 255)
            }
        }
        _ => (
            RegexCtx::Deny,
            if !(decl_ok || matches!(prev_pend, RegexPend::AsyncStmt)) {
                RegexPend::FnExpr
            } else {
                RegexPend::None
            },
            255,
            255,
        ),
    }
}

/// Finalizes any in-progress identifier or multi-byte operator at whitespace or a comment.
pub(crate) fn rx_finish_ident_buf(rx: &mut JsRegex, is_jsx: bool) {
    let prev_ctx: RegexCtx = rx.ctx;
    let prev_pend: RegexPend = rx.pend;
    let buf: [u8; 10] = rx.buf;
    let n: u64 = rx.len as u64;
    rx.len = 0;
    let from_stmt: bool = matches!(prev_ctx, RegexCtx::IdentStmt);
    let tag: u8 = if n >= 2 && n <= 10 && n != 9 {
        js_kw_tag(&buf[..10], 0, n)
    } else {
        0
    };
    if tag == 0 {
        rx.ctx = RegexCtx::Deny;
        rx.pend = if matches!(prev_pend, RegexPend::FnExpr)
            || matches!(prev_pend, RegexPend::ClassExpr)
        {
            prev_pend
        } else if from_stmt && n <= 10 {
            RegexPend::LabelIdent
        } else {
            RegexPend::None
        };
        return;
    }
    let (nc, np, st, sf) = rx_apply_kw(
        tag,
        from_stmt,
        matches!(prev_ctx, RegexCtx::IdentVal),
        prev_pend,
        rx_top(*rx),
        is_jsx,
    );
    rx.ctx = nc;
    rx.pend = np;
    if st != 255 {
        rx_set_top(rx, st);
    }
    if sf != 255 {
        let mut cm = rx_load_case(*rx);
        let mut f = rx.flags;
        rx_set_case(&mut cm, &mut f, rx.depth, rx.over);
        rx_save_case(rx, cm, f);
    }
}

#[inline(always)]
pub(crate) fn js_regex_finish_tok(rx: &mut JsRegex, is_jsx: bool) {
    match rx.ctx {
        RegexCtx::IdentStmt | RegexCtx::IdentExpr | RegexCtx::IdentVal => {
            rx_finish_ident_buf(rx, is_jsx)
        }
        RegexCtx::IdentLong => {
            rx.len = 0;
            rx.ctx = RegexCtx::Deny;
            if !matches!(rx.pend, RegexPend::FnExpr) && !matches!(rx.pend, RegexPend::ClassExpr) {
                rx.pend = RegexPend::None;
            }
        }
        RegexCtx::Plus | RegexCtx::Minus | RegexCtx::Eq | RegexCtx::Ques | RegexCtx::Lt => {
            rx.ctx = RegexCtx::AllowExpr;
        }
        RegexCtx::AfterLt => {
            if rx_top(*rx) == SC_JSX_CHILD {
                rx.ctx = RegexCtx::AllowExpr;
            }
        }
        _ => {}
    }
}

#[inline(always)]
pub(crate) fn rx_pack_save(rx: &mut JsRegex, lo: u64, hi: u64, depth: u8, over: u8) {
    rx.depth = depth;
    rx.over = over;
    rx.stack[0] = (lo & 255) as u8;
    rx.stack[1] = ((lo >> 8u64) & 255) as u8;
    rx.stack[2] = ((lo >> 16u64) & 255) as u8;
    rx.stack[3] = ((lo >> 24u64) & 255) as u8;
    rx.stack[4] = ((lo >> 32u64) & 255) as u8;
    rx.stack[5] = ((lo >> 40u64) & 255) as u8;
    rx.stack[6] = ((lo >> 48u64) & 255) as u8;
    rx.stack[7] = ((lo >> 56u64) & 255) as u8;
    if depth > 16 {
        rx.stack[8] = (hi & 255) as u8;
        rx.stack[9] = ((hi >> 8u64) & 255) as u8;
        rx.stack[10] = ((hi >> 16u64) & 255) as u8;
        rx.stack[11] = ((hi >> 24u64) & 255) as u8;
        rx.stack[12] = ((hi >> 32u64) & 255) as u8;
        rx.stack[13] = ((hi >> 40u64) & 255) as u8;
        rx.stack[14] = ((hi >> 48u64) & 255) as u8;
        rx.stack[15] = ((hi >> 56u64) & 255) as u8;
    }
}

#[inline(always)]
pub(crate) fn reg_top(lo: u64, hi: u64, depth: u8, over: u8) -> u8 {
    if over > 0 {
        return SC_OVER;
    }
    if depth == 0 || depth > RX_STACK_CAP {
        return SC_NONE;
    }
    let idx: u64 = depth.wrapping_sub(1) as u64;
    if idx < 16 {
        (lo.wrapping_shr((idx << 2u64) as u32) & 15) as u8
    } else {
        (hi.wrapping_shr((idx.wrapping_sub(16) << 2u64) as u32) & 15) as u8
    }
}

#[inline(always)]
pub(crate) fn reg_set(lo: u64, hi: u64, depth: u8, over: u8, v: u8) -> (u64, u64) {
    if over > 0 || depth == 0 || depth > RX_STACK_CAP {
        return (lo, hi);
    }
    let idx: u64 = depth.wrapping_sub(1) as u64;
    let nv: u64 = (v & 15) as u64;
    if idx < 16 {
        let sh: u64 = idx << 2u64;
        (
            (lo & !15u64.wrapping_shl(sh as u32)) | nv.wrapping_shl(sh as u32),
            hi,
        )
    } else {
        let sh: u64 = idx.wrapping_sub(16) << 2u64;
        (
            lo,
            (hi & !15u64.wrapping_shl(sh as u32)) | nv.wrapping_shl(sh as u32),
        )
    }
}

#[inline(always)]
pub(crate) fn reg_push(
    lo: u64,
    hi: u64,
    depth: u8,
    over: u8,
    v: u8,
    trk: bool,
) -> (u64, u64, u8, u8, u8) {
    if over == 0 && depth < RX_STACK_CAP {
        let idx: u64 = depth as u64;
        let nv: u64 = (v & 15) as u64;
        if idx < 16 {
            let sh: u64 = idx << 2u64;
            (
                (lo & !15u64.wrapping_shl(sh as u32)) | nv.wrapping_shl(sh as u32),
                hi,
                depth.wrapping_add(1),
                over,
                nv as u8,
            )
        } else {
            let sh: u64 = idx.wrapping_sub(16) << 2u64;
            (
                lo,
                (hi & !15u64.wrapping_shl(sh as u32)) | nv.wrapping_shl(sh as u32),
                depth.wrapping_add(1),
                over,
                nv as u8,
            )
        }
    } else if trk && over < 255 {
        (lo, hi, depth, over.wrapping_add(1), SC_OVER)
    } else {
        (lo, hi, depth, over, reg_top(lo, hi, depth, over))
    }
}

#[inline(always)]
pub(crate) fn rx_fin_op(ctx: RegexCtx, top: u8) -> RegexCtx {
    match ctx {
        RegexCtx::Plus | RegexCtx::Minus | RegexCtx::Eq | RegexCtx::Ques | RegexCtx::Lt => {
            RegexCtx::AllowExpr
        }
        RegexCtx::AfterLt => {
            if top == SC_JSX_CHILD {
                RegexCtx::AllowExpr
            } else {
                ctx
            }
        }
        _ => ctx,
    }
}

/// Whether any active frame in `stack[0..depth]` is `SC_TEMPLATE`.
#[inline(always)]
pub(crate) fn reg_has_template(lo: u64, hi: u64, depth: u8) -> bool {
    for d in 1..(depth as u64 + 1) {
        if reg_top(lo, hi, d as u8, 0) == SC_TEMPLATE {
            return true;
        }
    }
    false
}

/// Pushes `SC_TEMPLATE` on `${`, or returns `false` when the 32-entry stack is full.
#[inline]
pub(crate) fn rx_push_template(st: &mut ScanState) -> bool {
    let mut rx = match st.aux {
        ScanAux::Js(r) => r,
        _ => js_regex_init(),
    };
    if rx.depth >= RX_STACK_CAP || rx.over > 0 {
        return false;
    }
    rx.depth = rx.depth.wrapping_add(1);
    rx_set_top(&mut rx, SC_TEMPLATE);
    rx.ctx = RegexCtx::AllowExpr;
    rx.pend = RegexPend::None;
    st.aux = ScanAux::Js(rx);
    true
}

impl Cursor {
    /// Loads and saves `ScanAux.Js` around `Cursor.scan_js_fast`.
    pub(crate) fn scan_js_entry(&mut self, d: &[u8], lx: Lexer, st: &mut ScanState) -> Step {
        assert!(lx.end <= d.len() as u64);
        let mut rx: JsRegex = match st.aux {
            ScanAux::Js(r) => r,
            _ => js_regex_init(),
        };
        let s: Step = self.scan_js_fast(d, lx, *st, &mut rx);
        if lx.partial || matches!(s, Step::Go) {
            st.aux = ScanAux::Js(rx);
        } else {
            st.aux = ScanAux::None;
        }
        s
    }
}

impl Cursor {
    /// Fused single-pass `Phase.Code` scanner for JS/TS/JSX/TSX (`F_JS_REGEX`, `Slash`/`SlashStar`,
    /// `QUOTES | F_BT`), keeping `JsRegex` scope/token state in registers across newlines, comments,
    /// single-line strings, and divisions.
    pub(crate) fn scan_js_fast(
        &mut self,
        d: &[u8],
        lx: Lexer,
        st: ScanState,
        rx: &mut JsRegex,
    ) -> Step {
        assert!(lx.end <= d.len() as u64);
        let end: u64 = lx.end;
        let is_jsx: bool = has_flag(lx.spec, F_SQ_JS_KW);
        let mut i: u64 = self.i;
        // Finish any identifier split across the previous partial chunk once before entering the loop.
        let c0: RegexCtx = rx.ctx;
        if matches!(c0, RegexCtx::IdentStmt)
            || matches!(c0, RegexCtx::IdentExpr)
            || matches!(c0, RegexCtx::IdentVal)
            || matches!(c0, RegexCtx::IdentLong)
        {
            let mut saw: bool = false;
            while i < end && JS_CLS[d[i as usize] as u64 as usize] == 1 {
                saw = true;
                if !matches!(rx.ctx, RegexCtx::IdentLong) {
                    let n: u64 = rx.len as u64;
                    if n < 10 {
                        rx.buf[n as usize] = d[i as usize];
                        rx.len = n.wrapping_add(1) as u8;
                    } else {
                        rx.len = 0;
                        rx.ctx = RegexCtx::IdentLong;
                    }
                }
                i = i.wrapping_add(1);
            }
            if saw {
                if matches!(self.line, LineKind::Start) || matches!(self.line, LineKind::Blank) {
                    self.line = LineKind::Code;
                }
            }
            if i >= end {
                self.i = end;
                return Step::Stop;
            }
            js_regex_finish_tok(rx, is_jsx);
        }
        let mut ctx: RegexCtx = rx.ctx;
        let mut pend: RegexPend = rx.pend;
        let mut flags: u8 = rx.flags;
        let mut cm = rx_load_case(*rx);
        let mut depth: u8 = rx.depth;
        let mut over: u8 = rx.over;
        let mut st_lo: u64 = if depth > 0 {
            load_u64_le(&rx.stack[..], 0)
        } else {
            0
        };
        let mut st_hi: u64 = if depth > 16 {
            load_u64_le(&rx.stack[..], 8)
        } else {
            0
        };
        let mut top: u8 = reg_top(st_lo, st_hi, depth, over);
        let mut dirty: bool = false;
        let mut res: Step = Step::Stop;
        while i < end {
            let b: u8 = d[i as usize];
            let cls: u8 = JS_CLS[b as u64 as usize];
            if cls == 0 {
                if matches!(self.line, LineKind::Start) {
                    self.line = LineKind::Blank;
                }
                i = i.wrapping_add(1);
                while i < end && JS_CLS[d[i as usize] as u64 as usize] == 0 {
                    i = i.wrapping_add(1);
                }
                ctx = rx_fin_op(ctx, top);
                continue;
            }
            if cls == 1 {
                if matches!(self.line, LineKind::Start) || matches!(self.line, LineKind::Blank) {
                    self.line = LineKind::Code;
                    self.line_lo = i;
                    self.seg_lo = i;
                } else {
                    self.line = LineKind::Code;
                }
                let id_lo: u64 = i;
                i = i.wrapping_add(1);
                while i < end && JS_CLS[d[i as usize] as u64 as usize] == 1 {
                    i = i.wrapping_add(1);
                }
                let n: u64 = i.wrapping_sub(id_lo);
                if matches!(ctx, RegexCtx::Dot) {
                    if i < end || !lx.partial {
                        ctx = RegexCtx::Deny;
                        if !matches!(pend, RegexPend::FnExpr)
                            && !matches!(pend, RegexPend::ClassExpr)
                        {
                            pend = RegexPend::None;
                        }
                    } else {
                        rx.len = 0;
                        ctx = RegexCtx::IdentLong;
                    }
                    continue;
                }
                let mut from_stmt: bool = false;
                let mut from_val: bool = false;
                if matches!(ctx, RegexCtx::AfterLt) {
                    if b < b'0' || b > b'9' {
                        let (nl, nh, nd, no, nt) =
                            reg_push(st_lo, st_hi, depth, over, SC_JSX_TAG, false);
                        st_lo = nl;
                        st_hi = nh;
                        depth = nd;
                        over = no;
                        top = nt;
                        dirty = true;
                        pend = RegexPend::None;
                    }
                } else {
                    if is_jsx && matches!(pend, RegexPend::JsxExtends) && top == SC_JSX_TAG {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_TYPE_ANGLE);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_TYPE_ANGLE;
                        dirty = true;
                        pend = RegexPend::None;
                    }
                    from_stmt =
                        matches!(ctx, RegexCtx::AllowStmt) || matches!(ctx, RegexCtx::DenyNl);
                    from_val = matches!(ctx, RegexCtx::Deny);
                }
                if i >= end && lx.partial {
                    if n <= 10 {
                        let mut h: u64 = 0;
                        while h < n {
                            rx.buf[h as usize] = d[id_lo.wrapping_add(h) as usize];
                            h = h.wrapping_add(1);
                        }
                        rx.len = n as u8;
                        ctx = if from_stmt {
                            RegexCtx::IdentStmt
                        } else if from_val {
                            RegexCtx::IdentVal
                        } else {
                            RegexCtx::IdentExpr
                        };
                    } else {
                        rx.len = 0;
                        ctx = RegexCtx::IdentLong;
                    }
                    break;
                }
                let tag: u8 = if n >= 2 && n <= 10 && n != 9 {
                    js_kw_tag(d, id_lo, n)
                } else {
                    0
                };
                if tag == 0 {
                    ctx = RegexCtx::Deny;
                    if !matches!(pend, RegexPend::FnExpr) && !matches!(pend, RegexPend::ClassExpr) {
                        pend = if from_stmt && n <= 10 {
                            RegexPend::LabelIdent
                        } else {
                            RegexPend::None
                        };
                    }
                } else {
                    let (nc, np, stv, sfv) =
                        rx_apply_kw(tag, from_stmt, from_val, pend, top, is_jsx);
                    ctx = nc;
                    pend = np;
                    if stv != 255 {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, stv);
                        st_lo = nl;
                        st_hi = nh;
                        top = reg_top(st_lo, st_hi, depth, over);
                        dirty = true;
                    }
                    if sfv != 255 {
                        rx_set_case(&mut cm, &mut flags, depth, over);
                    }
                }
                continue;
            }
            if cls == 24 {
                ctx = rx_fin_op(ctx, top);
                if matches!(ctx, RegexCtx::Deny)
                    && over == 0
                    && (top == SC_NONE || top == SC_BRACE_BLOCK)
                {
                    ctx = RegexCtx::DenyNl;
                }
                self.newline(i);
                i = i.wrapping_add(1);
                continue;
            }
            if cls == 23 {
                return Step::Binary;
            }
            if cls == 25 {
                // Inside `${...}`, `/` in JSX child text (outside `</`) must not open a JS comment
                // or regex and swallow the closing `}`; leave top-level JSX/TSX scanning unchanged.
                if is_jsx
                    && top == SC_JSX_CHILD
                    && !matches!(ctx, RegexCtx::AfterLt)
                    && reg_has_template(st_lo, st_hi, depth)
                {
                    self.line = LineKind::Code;
                    ctx = RegexCtx::Deny;
                    pend = RegexPend::None;
                    i = i.wrapping_add(1);
                    continue;
                }
                if need_defer(lx.partial, i, lx.start, end, 2) {
                    break;
                }
                if i.wrapping_add(1) < end && d[i.wrapping_add(1) as usize] == 42 {
                    ctx = rx_fin_op(ctx, top);
                    self.line = mark_comment(self.line);
                    let mut bp: u64 = i.wrapping_add(2);
                    let mut bdone: bool = false;
                    while bp < end {
                        if matches!(self.line, LineKind::Start) {
                            self.line = LineKind::Blank;
                        }
                        let bh: u64 = find_nn1(d, bp, end, 42);
                        if bh > bp && matches!(self.line, LineKind::Blank) && has_non_ws(d, bp, bh)
                        {
                            self.line = LineKind::Comment;
                        }
                        if bh >= end {
                            bp = end;
                            break;
                        }
                        let bb: u8 = d[bh as usize];
                        if bb == 0 {
                            return Step::Binary;
                        }
                        if bb == 10 {
                            self.newline(bh);
                            bp = bh.wrapping_add(1);
                            continue;
                        }
                        if bh.wrapping_add(1) >= end {
                            bp = bh;
                            break;
                        }
                        self.line = mark_comment(self.line);
                        if d[bh.wrapping_add(1) as usize] == 47 {
                            i = bh.wrapping_add(2);
                            self.seg_lo = i;
                            bdone = true;
                            break;
                        }
                        bp = bh.wrapping_add(1);
                    }
                    if bdone {
                        continue;
                    }
                    self.phase = Phase::Block(1);
                    i = bp;
                    res = Step::Go;
                    break;
                }
                if i.wrapping_add(1) < end && d[i.wrapping_add(1) as usize] == 47 {
                    self.line = mark_comment(self.line);
                    let nl: u64 = find_nl_or_nul(d, i.wrapping_add(2), end);
                    ctx = rx_fin_op(ctx, top);
                    if matches!(ctx, RegexCtx::Deny)
                        && over == 0
                        && (top == SC_NONE || top == SC_BRACE_BLOCK)
                    {
                        ctx = RegexCtx::DenyNl;
                    }
                    if nl >= end {
                        self.phase = Phase::LineComment;
                        i = end;
                        res = Step::Go;
                        break;
                    }
                    if d[nl as usize] == 0 {
                        return Step::Binary;
                    }
                    self.newline(nl);
                    i = nl.wrapping_add(1);
                    continue;
                }
                self.line = LineKind::Code;
                if is_jsx && matches!(ctx, RegexCtx::AfterLt) {
                    let (nl, nh, nd, no, nt) =
                        reg_push(st_lo, st_hi, depth, over, SC_JSX_CLOSE, false);
                    st_lo = nl;
                    st_hi = nh;
                    depth = nd;
                    over = no;
                    top = nt;
                    dirty = true;
                    ctx = RegexCtx::AllowExpr;
                    pend = RegexPend::None;
                    i = i.wrapping_add(1);
                    continue;
                }
                ctx = rx_fin_op(ctx, top);
                if is_jsx && (top == SC_JSX_TAG || top == SC_JSX_SELF || top == SC_JSX_CLOSE) {
                    if top == SC_JSX_TAG {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_JSX_SELF);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_JSX_SELF;
                        dirty = true;
                    }
                    ctx = RegexCtx::AllowExpr;
                    pend = RegexPend::None;
                    i = i.wrapping_add(1);
                    continue;
                }
                let open: bool = rx_is_allow(ctx);
                pend = RegexPend::None;
                if open {
                    ctx = RegexCtx::Deny;
                    let mut rp: u64 = i.wrapping_add(1);
                    let mut in_cls: bool = false;
                    while rp < end {
                        let rb: u8 = d[rp as usize];
                        if rb == 47 && !in_cls {
                            i = rp.wrapping_add(1);
                            self.seg_lo = i;
                            break;
                        }
                        if rb == 92 {
                            if rp.wrapping_add(1) >= end {
                                self.phase = Phase::RegexEsc(in_cls);
                                i = end;
                                res = Step::Go;
                                break;
                            }
                            let eb: u8 = d[rp.wrapping_add(1) as usize];
                            if eb == 0 {
                                return Step::Binary;
                            }
                            if eb == 10 {
                                self.newline(rp.wrapping_add(1));
                                i = rp.wrapping_add(2);
                                break;
                            }
                            rp = rp.wrapping_add(2);
                            continue;
                        }
                        if rb == 10 {
                            self.newline(rp);
                            i = rp.wrapping_add(1);
                            break;
                        }
                        if rb == 0 {
                            return Step::Binary;
                        }
                        if rb == 91 {
                            in_cls = true;
                        } else if rb == 93 {
                            in_cls = false;
                        }
                        rp = rp.wrapping_add(1);
                    }
                    if matches!(res, Step::Go) {
                        break;
                    }
                    if rp >= end {
                        i = end;
                        self.phase = Phase::Regex(in_cls);
                        break;
                    }
                    continue;
                }
                if top == SC_PAREN_FOR_LHS {
                    let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                    st_lo = nl;
                    st_hi = nh;
                    top = SC_PAREN_CTRL;
                    dirty = true;
                }
                ctx = RegexCtx::AllowExpr;
                i = i.wrapping_add(1);
                continue;
            }
            if cls >= 26 {
                if matches!(self.line, LineKind::Start) || matches!(self.line, LineKind::Blank) {
                    self.line = LineKind::Code;
                    self.line_lo = i;
                    self.seg_lo = i;
                } else {
                    self.line = LineKind::Code;
                }
                ctx = rx_fin_op(ctx, top);
                if is_jsx && matches!(pend, RegexPend::JsxExtends) && top == SC_JSX_TAG {
                    let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_TYPE_ANGLE);
                    st_lo = nl;
                    st_hi = nh;
                    top = SC_TYPE_ANGLE;
                    dirty = true;
                }
                ctx = RegexCtx::Deny;
                rx.len = 0;
                pend = RegexPend::None;
                if cls == 27 && is_jsx {
                    let pb: u8 = byte_before(d, i, self.line_lo, lx.start, self.prev);
                    if is_js_ident(pb) && !js_kw_before(d, i, self.line_lo, lx.start, st) {
                        i = i.wrapping_add(1);
                        continue;
                    }
                }
                let hit = if cls == 28 {
                    find_nn3(d, i.wrapping_add(1), end, b, 92, 36)
                } else {
                    find_nn2(d, i.wrapping_add(1), end, b, 92)
                };
                if hit < end && d[hit as usize] == b {
                    i = hit.wrapping_add(1);
                    self.seg_lo = i;
                    continue;
                }
                self.phase = Phase::Str(if cls == 26 {
                    StrMode::Double
                } else if cls == 27 {
                    StrMode::Single
                } else {
                    StrMode::Backtick
                });
                i = i.wrapping_add(1);
                res = Step::Go;
                break;
            }
            if matches!(self.line, LineKind::Start) || matches!(self.line, LineKind::Blank) {
                self.line = LineKind::Code;
                self.line_lo = i;
                self.seg_lo = i;
            } else {
                self.line = LineKind::Code;
            }
            i = i.wrapping_add(1);
            if matches!(ctx, RegexCtx::AfterLt) && cls != 7 {
                ctx = RegexCtx::AllowExpr;
            }
            let fin_ctx: RegexCtx = rx_fin_op(ctx, top);
            if is_jsx
                && matches!(pend, RegexPend::JsxExtends)
                && top == SC_JSX_TAG
                && cls != 6
                && cls != 7
                && !(cls == 2 && matches!(ctx, RegexCtx::Plus))
                && !(cls == 3 && matches!(ctx, RegexCtx::Minus))
                && !((cls == 4 || cls == 5) && matches!(ctx, RegexCtx::Ques))
            {
                let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_TYPE_ANGLE);
                st_lo = nl;
                st_hi = nh;
                top = SC_TYPE_ANGLE;
                dirty = true;
                pend = RegexPend::None;
            }
            match cls {
                2 => {
                    if matches!(ctx, RegexCtx::Plus) {
                        ctx = RegexCtx::Deny;
                    } else {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        ctx = RegexCtx::Plus;
                    }
                    pend = RegexPend::None;
                }
                3 => {
                    if matches!(ctx, RegexCtx::Minus) {
                        ctx = RegexCtx::Deny;
                    } else {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        ctx = RegexCtx::Minus;
                    }
                    pend = RegexPend::None;
                }
                4 => {
                    let owns = rx_owns_tern(cm, flags, depth, over);
                    if matches!(ctx, RegexCtx::Ques) {
                        if owns && (flags >> 2) > 0 {
                            flags = flags.wrapping_sub(4);
                        }
                        ctx = RegexCtx::AllowExpr;
                    } else {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        if owns && (flags >> 2) < 63 {
                            flags = flags.wrapping_add(4);
                        }
                        ctx = RegexCtx::Ques;
                    }
                    pend = RegexPend::None;
                }
                5 => {
                    if matches!(ctx, RegexCtx::Ques)
                        && (flags >> 2) > 0
                        && rx_owns_tern(cm, flags, depth, over)
                    {
                        flags = flags.wrapping_sub(4);
                    }
                    ctx = RegexCtx::Dot;
                    if !matches!(pend, RegexPend::ClassExpr) {
                        pend = RegexPend::None;
                    }
                }
                6 => {
                    let was_eq: bool = matches!(ctx, RegexCtx::Eq);
                    if top == SC_PAREN_FOR_LHS {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_PAREN_CTRL;
                        dirty = true;
                    }
                    ctx = if was_eq {
                        RegexCtx::AllowExpr
                    } else {
                        RegexCtx::Eq
                    };
                    pend = RegexPend::None;
                }
                7 => {
                    let was_eq: bool = matches!(ctx, RegexCtx::Eq);
                    let was_al: bool = matches!(ctx, RegexCtx::AfterLt);
                    if was_eq {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        ctx = RegexCtx::AllowExpr;
                        pend = RegexPend::Arrow;
                    } else if is_jsx && was_al {
                        let (nl, nh, nd, no, nt) =
                            reg_push(st_lo, st_hi, depth, over, SC_JSX_CHILD, false);
                        st_lo = nl;
                        st_hi = nh;
                        depth = nd;
                        over = no;
                        top = nt;
                        dirty = true;
                        ctx = RegexCtx::Deny;
                        pend = RegexPend::None;
                    } else if is_jsx && top == SC_JSX_TAG {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_JSX_CHILD);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_JSX_CHILD;
                        dirty = true;
                        ctx = RegexCtx::Deny;
                        pend = RegexPend::None;
                    } else if is_jsx && (top == SC_JSX_SELF || top == SC_TYPE_ANGLE) {
                        if depth > 0 {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                        }
                        top = reg_top(st_lo, st_hi, depth, over);
                        ctx = RegexCtx::Deny;
                        pend = RegexPend::None;
                    } else if is_jsx && top == SC_JSX_CLOSE {
                        if depth > 0 {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                        }
                        top = reg_top(st_lo, st_hi, depth, over);
                        if top == SC_JSX_CHILD && depth > 0 {
                            depth = depth.wrapping_sub(1);
                            top = reg_top(st_lo, st_hi, depth, over);
                        }
                        ctx = RegexCtx::Deny;
                        pend = RegexPend::None;
                    } else {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        ctx = RegexCtx::AllowExpr;
                        pend = RegexPend::None;
                    }
                }
                8 => {
                    let was_lt: bool = matches!(ctx, RegexCtx::Lt);
                    pend = RegexPend::None;
                    if is_jsx {
                        if top == SC_TYPE_ANGLE || (top == SC_JSX_TAG && !rx_is_allow(fin_ctx)) {
                            let (nl, nh, nd, no, nt) =
                                reg_push(st_lo, st_hi, depth, over, SC_TYPE_ANGLE, false);
                            st_lo = nl;
                            st_hi = nh;
                            depth = nd;
                            over = no;
                            top = nt;
                            dirty = true;
                            ctx = RegexCtx::AllowExpr;
                        } else if top == SC_JSX_TAG
                            || (!was_lt && (top == SC_JSX_CHILD || rx_is_allow(fin_ctx)))
                        {
                            ctx = RegexCtx::AfterLt;
                        } else {
                            if top == SC_PAREN_FOR_LHS {
                                let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                                st_lo = nl;
                                st_hi = nh;
                                top = SC_PAREN_CTRL;
                                dirty = true;
                            }
                            ctx = RegexCtx::Lt;
                        }
                    } else {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        ctx = RegexCtx::AllowExpr;
                    }
                }
                9 => {
                    let is_e: bool = (is_jsx && (top == SC_JSX_TAG || top == SC_JSX_CHILD))
                        || matches!(pend, RegexPend::BraceIsExpr)
                        || matches!(pend, RegexPend::ClassExpr)
                        || matches!(pend, RegexPend::ForDecl)
                        || (!matches!(pend, RegexPend::Arrow)
                            && matches!(fin_ctx, RegexCtx::AllowExpr));
                    let (nl, nh, nd, no, nt) = reg_push(
                        st_lo,
                        st_hi,
                        depth,
                        over,
                        if is_e { SC_BRACE_EXPR } else { SC_BRACE_BLOCK },
                        true,
                    );
                    st_lo = nl;
                    st_hi = nh;
                    depth = nd;
                    over = no;
                    top = nt;
                    dirty = true;
                    ctx = if is_e {
                        RegexCtx::AllowExpr
                    } else {
                        RegexCtx::AllowStmt
                    };
                    pend = RegexPend::None;
                }
                10 => {
                    pend = RegexPend::None;
                    if over > 0 {
                        over = over.wrapping_sub(1);
                        dirty = true;
                        top = reg_top(st_lo, st_hi, depth, over);
                        ctx = RegexCtx::Deny;
                    } else {
                        if is_jsx {
                            // Valid JSX/TSX never closes `}` inside an open `(`, `[`, JSX, or `<T>`
                            // frame; unwind SC_PAREN_EXPR..=SC_PAREN_CLASS_EXT to reach `{` or `${`.
                            while depth > 0 && top > SC_BRACE_EXPR && top < SC_TEMPLATE {
                                depth = depth.wrapping_sub(1);
                                dirty = true;
                                top = reg_top(st_lo, st_hi, depth, over);
                            }
                        }
                        if top == SC_BRACE_BLOCK {
                            rx_clear_case(&mut cm, &mut flags, depth, over);
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                            ctx = RegexCtx::AllowStmt;
                        } else if top == SC_BRACE_EXPR {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                            ctx = RegexCtx::Deny;
                        } else if top == SC_TEMPLATE {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            ctx = RegexCtx::Deny;
                            self.phase = Phase::Str(StrMode::Backtick);
                            res = Step::Go;
                            break;
                        } else {
                            ctx = RegexCtx::Deny;
                        }
                    }
                }
                11 => {
                    let fr: u8 = match pend {
                        RegexPend::Ctrl => SC_PAREN_CTRL,
                        RegexPend::CtrlFor => SC_PAREN_FOR_LHS,
                        RegexPend::FnExpr => SC_PAREN_FN_EXPR,
                        RegexPend::ClassExpr => SC_PAREN_CLASS_EXT,
                        _ => SC_PAREN_EXPR,
                    };
                    let (nl, nh, nd, no, nt) = reg_push(st_lo, st_hi, depth, over, fr, true);
                    st_lo = nl;
                    st_hi = nh;
                    depth = nd;
                    over = no;
                    top = nt;
                    dirty = true;
                    ctx = RegexCtx::AllowExpr;
                    pend = RegexPend::None;
                }
                12 => {
                    pend = RegexPend::None;
                    if over > 0 {
                        over = over.wrapping_sub(1);
                        dirty = true;
                        top = reg_top(st_lo, st_hi, depth, over);
                        ctx = RegexCtx::Deny;
                    } else {
                        if is_jsx && top >= SC_JSX_TAG {
                            while depth > 0 && is_open_jsx_frame(top) {
                                depth = depth.wrapping_sub(1);
                                dirty = true;
                                top = reg_top(st_lo, st_hi, depth, over);
                            }
                        }
                        if top == SC_PAREN_CTRL || top == SC_PAREN_FOR_LHS {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                            ctx = RegexCtx::AllowStmt;
                        } else if top == SC_PAREN_FN_EXPR {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                            ctx = RegexCtx::Deny;
                            pend = RegexPend::BraceIsExpr;
                        } else if top == SC_PAREN_CLASS_EXT {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                            ctx = RegexCtx::Deny;
                            pend = RegexPend::ClassExpr;
                        } else if top == SC_PAREN_EXPR {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                            ctx = RegexCtx::Deny;
                        } else {
                            ctx = RegexCtx::Deny;
                        }
                    }
                }
                13 => {
                    let (nl, nh, nd, no, nt) =
                        reg_push(st_lo, st_hi, depth, over, SC_BRACKET, true);
                    st_lo = nl;
                    st_hi = nh;
                    depth = nd;
                    over = no;
                    top = nt;
                    dirty = true;
                    ctx = RegexCtx::AllowExpr;
                    pend = RegexPend::None;
                }
                14 => {
                    pend = RegexPend::None;
                    if over > 0 {
                        over = over.wrapping_sub(1);
                        dirty = true;
                        top = reg_top(st_lo, st_hi, depth, over);
                    } else {
                        if is_jsx && top >= SC_JSX_TAG {
                            while depth > 0 && is_open_jsx_frame(top) {
                                depth = depth.wrapping_sub(1);
                                dirty = true;
                                top = reg_top(st_lo, st_hi, depth, over);
                            }
                        }
                        if top == SC_BRACKET {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                        }
                    }
                    ctx = RegexCtx::Deny;
                }
                15 => {
                    if is_jsx && top >= SC_JSX_TAG {
                        while depth > 0 && is_open_jsx_frame(top) {
                            depth = depth.wrapping_sub(1);
                            dirty = true;
                            top = reg_top(st_lo, st_hi, depth, over);
                        }
                    }
                    if top == SC_PAREN_FOR_LHS {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_PAREN_CTRL;
                        dirty = true;
                    }
                    rx_clear_case(&mut cm, &mut flags, depth, over);
                    pend = RegexPend::None;
                    ctx = if top == SC_NONE || top == SC_BRACE_BLOCK {
                        RegexCtx::AllowStmt
                    } else {
                        RegexCtx::AllowExpr
                    };
                }
                16 => {
                    if is_jsx && top == SC_JSX_TAG {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_TYPE_ANGLE);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_TYPE_ANGLE;
                        dirty = true;
                    }
                    if top == SC_PAREN_FOR_LHS {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_PAREN_CTRL;
                        dirty = true;
                    }
                    ctx = RegexCtx::AllowExpr;
                    pend = RegexPend::None;
                }
                17 => {
                    if top == SC_PAREN_FOR_LHS {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_PAREN_CTRL;
                        dirty = true;
                    }
                    let ss: bool = top == SC_NONE || top == SC_BRACE_BLOCK;
                    let lbl: bool = ss
                        && (matches!(pend, RegexPend::LabelIdent)
                            || matches!(pend, RegexPend::DefaultKw)
                            || matches!(pend, RegexPend::AsyncStmt));
                    let mut cc: bool = false;
                    if (flags >> 2) > 0 && rx_owns_tern(cm, flags, depth, over) {
                        flags = flags.wrapping_sub(4);
                    } else if ss && over == 0 && (cm & 1u64.wrapping_shl(depth as u64 as u32)) != 0
                    {
                        rx_clear_case(&mut cm, &mut flags, depth, over);
                        cc = true;
                    }
                    pend = RegexPend::None;
                    ctx = if lbl || cc {
                        RegexCtx::AllowStmt
                    } else {
                        RegexCtx::AllowExpr
                    };
                }
                18 => {
                    if matches!(fin_ctx, RegexCtx::Deny) || matches!(fin_ctx, RegexCtx::Dot) {
                        ctx = RegexCtx::Deny;
                    } else {
                        if top == SC_PAREN_FOR_LHS {
                            let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                            st_lo = nl;
                            st_hi = nh;
                            top = SC_PAREN_CTRL;
                            dirty = true;
                        }
                        ctx = RegexCtx::AllowExpr;
                    }
                    pend = RegexPend::None;
                }
                19 => {
                    let kf: bool = matches!(pend, RegexPend::FnExpr);
                    if top == SC_PAREN_FOR_LHS {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_PAREN_CTRL;
                        dirty = true;
                    }
                    ctx = RegexCtx::AllowExpr;
                    pend = if kf {
                        RegexPend::FnExpr
                    } else {
                        RegexPend::None
                    };
                }
                20 => {
                    if top == SC_PAREN_FOR_LHS {
                        let (nl, nh) = reg_set(st_lo, st_hi, depth, over, SC_PAREN_CTRL);
                        st_lo = nl;
                        st_hi = nh;
                        top = SC_PAREN_CTRL;
                        dirty = true;
                    }
                    ctx = RegexCtx::AllowExpr;
                    pend = RegexPend::None;
                }
                21 => {
                    ctx = RegexCtx::Dot;
                    pend = RegexPend::None;
                }
                _ => {
                    ctx = RegexCtx::Deny;
                    pend = RegexPend::None;
                }
            }
        }
        self.i = i;
        rx.ctx = ctx;
        rx.pend = pend;
        rx_save_case(rx, cm, flags);
        if dirty {
            rx_pack_save(rx, st_lo, st_hi, depth, over);
        }
        res
    }
}

pub(crate) const HOLE_CAP: u8 = 128;

pub(crate) const HOLE_NIX_INDENT: u8 = 0;

pub(crate) const HOLE_BRACE: u8 = 1;

pub(crate) const HOLE_DOUBLE: u8 = 2;

pub(crate) const HOLE_TRIPLE: u8 = 3;

#[derive(Clone, Copy, Debug)]
pub(crate) enum RawPrefix {
    Rust,
    Blood,
}

#[inline(always)]
pub(crate) fn has_blood_hole(st: ScanState) -> bool {
    matches!(st.aux, ScanAux::Blood { .. })
}

/// Pushes a Blood `${...}` hole or nested `{` frame onto `ScanAux.Blood` (128 2-bit slots).
/// Extra `{` braces spill into the saturating 16-bit `over` count; a `${` while full or
/// overflowing returns `false` so the scanner stays in string mode.
#[inline]
pub(crate) fn push_blood_hole(st: &mut ScanState, kind: u8) -> bool {
    let (depth, mut over, mut stack) = match st.aux {
        ScanAux::Blood { depth, over, stack } => (depth, over, stack),
        _ => (0, [0u8; 2], [0u8; 32]),
    };
    let ov: u32 = over[0] as u32 | ((over[1] as u32) << 8);
    if depth >= HOLE_CAP || ov > 0 {
        if kind != HOLE_BRACE {
            return false;
        }
        if ov < 65535 {
            let nv = ov.wrapping_add(1);
            over[0] = (nv & 255) as u8;
            over[1] = (nv >> 8) as u8;
            st.aux = ScanAux::Blood { depth, over, stack };
        }
        return true;
    }
    let idx = (depth >> 2) as u64;
    let shift: u8 = (depth & 3) << 1;
    let mask: u8 = 3u8.wrapping_shl(shift as u32);
    stack[idx as usize] = (stack[idx as usize] & !mask) | kind.wrapping_shl(shift as u32);
    st.aux = ScanAux::Blood {
        depth: depth.wrapping_add(1),
        over,
        stack,
    };
    true
}

/// Pops one frame on `}` inside a Blood `${...}` hole, returning the enclosing string mode when
/// the brace ends a hole and clearing `st.aux` once the outermost hole closes.
#[inline]
pub(crate) fn pop_blood_hole(st: &mut ScanState) -> Option<StrMode> {
    let ScanAux::Blood {
        depth,
        mut over,
        stack,
    } = st.aux
    else {
        return None;
    };
    let ov: u32 = over[0] as u32 | ((over[1] as u32) << 8);
    if ov > 0 {
        let nv = ov.wrapping_sub(1);
        over[0] = (nv & 255) as u8;
        over[1] = (nv >> 8) as u8;
        st.aux = ScanAux::Blood { depth, over, stack };
        return None;
    }
    if depth == 0 {
        st.aux = ScanAux::None;
        return None;
    }
    let nd = depth.wrapping_sub(1);
    let idx = (nd >> 2) as u64;
    let shift: u8 = (nd & 3) << 1;
    let kind = stack[idx as usize].wrapping_shr(shift as u32) & 3;
    st.aux = if nd == 0 {
        ScanAux::None
    } else {
        ScanAux::Blood {
            depth: nd,
            over,
            stack,
        }
    };
    if kind == HOLE_DOUBLE {
        Some(StrMode::Double)
    } else if kind == HOLE_TRIPLE {
        Some(StrMode::TripleDouble)
    } else if kind == HOLE_NIX_INDENT {
        Some(StrMode::NixIndent)
    } else {
        None
    }
}

/// Whether `d[pos]` (`pos >= seg_lo`) follows an unattached `r#` escaped-identifier prefix.
#[inline]
pub(crate) fn is_escaped_ident_at(
    d: &[u8],
    seg_lo: u64,
    line_lo: u64,
    start: u64,
    prev: u8,
    pos: u64,
) -> bool {
    pos.wrapping_sub(seg_lo) >= 2
        && d[pos.wrapping_sub(1) as usize] == b'#'
        && d[pos.wrapping_sub(2) as usize] == b'r'
        && !ident_before(d, pos.wrapping_sub(2), line_lo, start, prev)
}

/// Whether a Blood `"` at `quote_at` opens a non-interpolating `b"..."` or `c"..."` literal
/// (excluding longer tags such as `xb"` and escaped-identifier tags such as `r#b"`).
#[inline]
pub(crate) fn is_blood_plain_prefix(
    d: &[u8],
    seg_lo: u64,
    line_lo: u64,
    start: u64,
    prev: u8,
    quote_at: u64,
) -> bool {
    if quote_at <= seg_lo {
        return false;
    }
    let p = quote_at.wrapping_sub(1);
    let c = d[p as usize];
    (c == b'b' || c == b'c')
        && !ident_before(d, p, line_lo, start, prev)
        && !is_escaped_ident_at(d, seg_lo, line_lo, start, prev, p)
}

#[inline]
pub(crate) fn cut_escaped_ident(d: &[u8], seg_lo: u64, p: u64) -> u64 {
    if p.wrapping_sub(seg_lo) >= 2
        && d[p.wrapping_sub(1) as usize] == b'#'
        && d[p.wrapping_sub(2) as usize] == b'r'
    {
        p.wrapping_sub(2)
    } else {
        p
    }
}

#[inline]
pub(crate) fn raw_hash_before(
    d: &[u8],
    seg_lo: u64,
    line_lo: u64,
    start: u64,
    prev: u8,
    quote_at: u64,
    kind: RawPrefix,
) -> Option<u32> {
    let mut p: u64 = quote_at;
    while p > seg_lo
        && d[p.wrapping_sub(1) as usize] == 35
        && quote_at.wrapping_sub(p) < MAX_RAW_HASHES
    {
        p = p.wrapping_sub(1);
    }
    if p <= seg_lo || d[p.wrapping_sub(1) as usize] != 114 {
        return None;
    }
    let r: u64 = p.wrapping_sub(1);
    if ident_before(d, r, line_lo, start, prev) {
        if matches!(kind, RawPrefix::Blood) || r <= line_lo {
            return None;
        }
        let pr: u8 = d[r.wrapping_sub(1) as usize];
        if !((pr == 98 || pr == 99) && !ident_before(d, r.wrapping_sub(1), line_lo, start, prev)) {
            return None;
        }
    } else if matches!(kind, RawPrefix::Blood)
        && is_escaped_ident_at(d, seg_lo, line_lo, start, prev, r)
    {
        return None;
    }
    Some(quote_at.wrapping_sub(p) as u32)
}

#[inline]
pub(crate) fn swift_hash_before(d: &[u8], seg_lo: u64, quote_at: u64) -> u32 {
    let mut p: u64 = quote_at;
    while p > seg_lo
        && d[p.wrapping_sub(1) as usize] == 35
        && quote_at.wrapping_sub(p) < MAX_RAW_HASHES
    {
        p = p.wrapping_sub(1);
    }
    quote_at.wrapping_sub(p) as u32
}

pub(crate) fn try_open_cpp_raw(
    d: &[u8],
    seg_lo: u64,
    line_lo: u64,
    start: u64,
    prev: u8,
    hit: u64,
    end: u64,
    st: &mut ScanState,
) -> u64 {
    if hit <= seg_lo || d[hit.wrapping_sub(1) as usize] != 82 {
        return 0;
    }
    let r: u64 = hit.wrapping_sub(1);
    let ok_pfx: bool = if !ident_before(d, r, line_lo, start, prev) {
        true
    } else if r <= line_lo {
        false
    } else {
        let p1: u8 = d[r.wrapping_sub(1) as usize];
        if (p1 == 76 || p1 == 117 || p1 == 85)
            && !ident_before(d, r.wrapping_sub(1), line_lo, start, prev)
        {
            true
        } else {
            p1 == 56
                && r >= line_lo.wrapping_add(2)
                && d[r.wrapping_sub(2) as usize] == 117
                && !ident_before(d, r.wrapping_sub(2), line_lo, start, prev)
        }
    };
    if !ok_pfx {
        return 0;
    }
    let mut p: u64 = hit.wrapping_add(1);
    let lim: u64 = if hit.wrapping_add(17) < end {
        hit.wrapping_add(17)
    } else {
        end
    };
    while p < lim && is_cpp_delim_char(d[p as usize]) {
        p = p.wrapping_add(1);
    }
    if p < end && d[p as usize] == 40 {
        let dl: u64 = p.wrapping_sub(hit.wrapping_add(1));
        let mut db: [u8; 16] = [0u8; 16];
        for h in 0..dl {
            db[h as usize] = d[hit.wrapping_add(1).wrapping_add(h) as usize];
        }
        st.aux = ScanAux::CppRaw {
            delim: db,
            len: dl as u8,
        };
        return p.wrapping_add(1);
    }
    0
}

pub(crate) fn match_cpp_raw_close(d: &[u8], hit: u64, end: u64, st: ScanState) -> u64 {
    match st.aux {
        ScanAux::CppRaw { delim, len } => {
            let dl: u64 = len as u64;
            if hit.wrapping_add(1).wrapping_add(dl) < end
                && d[hit.wrapping_add(1).wrapping_add(dl) as usize] == 34
            {
                for h in 0..dl {
                    if d[hit.wrapping_add(1).wrapping_add(h) as usize] != delim[h as usize] {
                        return 0;
                    }
                }
                return 2u64.wrapping_add(dl);
            }
            0
        }
        _ => 0,
    }
}

/// Checks if a special raw string delimiter (`RawHash`, `RawTriple`, `CppRaw`, `LuaLong`) closes
/// at `hit`. Returns `0` (defer partial), `1` (no close, advance 1), or `>= 2` (`close_len + 1`).
pub(crate) fn try_close_special(
    d: &[u8],
    hit: u64,
    start: u64,
    end: u64,
    partial: bool,
    mode: StrMode,
    raw_hashes: u32,
    st: ScanState,
) -> u64 {
    match mode {
        StrMode::RawHash => {
            let need: u64 = raw_hashes as u64;
            if need_defer(partial, hit, start, end, 1u64.wrapping_add(need)) {
                return 0;
            }
            if hit.wrapping_add(need) < end {
                let mut ok: bool = true;
                for h in 1..need.wrapping_add(1) {
                    if d[hit.wrapping_add(h) as usize] != 35 {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return 2u64.wrapping_add(need);
                }
            }
            1
        }
        StrMode::RawTriple => {
            let need: u64 = raw_hashes as u64;
            if need_defer(partial, hit, start, end, 3u64.wrapping_add(need)) {
                return 0;
            }
            if hit.wrapping_add(2).wrapping_add(need) < end
                && d[hit.wrapping_add(1) as usize] == 34
                && d[hit.wrapping_add(2) as usize] == 34
            {
                let mut ok: bool = true;
                for h in 0..need {
                    if d[hit.wrapping_add(3).wrapping_add(h) as usize] != 35 {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return 4u64.wrapping_add(need);
                }
            }
            1
        }
        StrMode::CppRaw => {
            let dl: u64 = match st.aux {
                ScanAux::CppRaw { len, .. } => len as u64,
                _ => 0,
            };
            if need_defer(partial, hit, start, end, 2u64.wrapping_add(dl)) {
                return 0;
            }
            let cl: u64 = match_cpp_raw_close(d, hit, end, st);
            if cl > 0 { cl.wrapping_add(1) } else { 1 }
        }
        StrMode::LuaLong => {
            let need: u64 = raw_hashes as u64;
            if need_defer(partial, hit, start, end, 2u64.wrapping_add(need)) {
                return 0;
            }
            if lua_bracket_close(d, hit, end, raw_hashes) {
                3u64.wrapping_add(need)
            } else {
                1
            }
        }
        _ => 1,
    }
}

/// Rolls back `end` on a `Partial` chunk so a trailing raw-string prefix (`r###`, `br###`, `###`,
/// `u8R`) stays contiguous with a `"` at byte 0 of the next chunk without re-scanning delimiters.
pub(crate) fn partial_prefix_cut(d: &[u8], seg_lo: u64, end: u64, spec: LangSpec) -> u64 {
    assert!(seg_lo <= end && end <= d.len() as u64);
    if end <= seg_lo {
        return end;
    }
    if has_flag(spec, F_RAW_H) {
        let blood = has_flag(spec, F_BLOOD_STR);
        let mut p: u64 = end;
        while p > seg_lo
            && d[p.wrapping_sub(1) as usize] == 35
            && end.wrapping_sub(p) < MAX_RAW_HASHES
        {
            p = p.wrapping_sub(1);
        }
        if p > seg_lo && d[p.wrapping_sub(1) as usize] == 114 {
            p = p.wrapping_sub(1);
            if blood {
                return cut_escaped_ident(d, seg_lo, p);
            }
            if p > seg_lo
                && (d[p.wrapping_sub(1) as usize] == 98 || d[p.wrapping_sub(1) as usize] == 99)
            {
                p = p.wrapping_sub(1);
            }
            return p;
        }
        if p == end {
            let last: u8 = d[end.wrapping_sub(1) as usize];
            if last == b'b' || last == b'c' {
                return if blood {
                    cut_escaped_ident(d, seg_lo, end.wrapping_sub(1))
                } else {
                    end.wrapping_sub(1)
                };
            }
        }
        return end;
    }
    if has_flag(spec, F_SWIFT_RAW) {
        let mut p: u64 = end;
        while p > seg_lo
            && d[p.wrapping_sub(1) as usize] == 35
            && end.wrapping_sub(p) < MAX_RAW_HASHES
        {
            p = p.wrapping_sub(1);
        }
        return p;
    }
    if has_flag(spec, F_CPP_RAW) {
        let mut p: u64 = end;
        if p > seg_lo && d[p.wrapping_sub(1) as usize] == 82 {
            p = p.wrapping_sub(1);
        }
        if p > seg_lo && d[p.wrapping_sub(1) as usize] == 56 {
            p = p.wrapping_sub(1);
        }
        if p > seg_lo
            && (d[p.wrapping_sub(1) as usize] == 76
                || d[p.wrapping_sub(1) as usize] == 117
                || d[p.wrapping_sub(1) as usize] == 85)
        {
            p = p.wrapping_sub(1);
        }
        return p;
    }
    end
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ChunkEnd {
    Partial,
    Eof,
}

/// One chunk's fixed scanning context: its bounds, whether more bytes follow it, and the lead
/// bytes of the comment delimiters `spec` implies.
#[derive(Clone, Copy, Debug)]
pub struct Lexer {
    pub spec: LangSpec,
    pub start: u64,
    pub end: u64,
    pub partial: bool,
    /// First byte of a line comment (`0` when the language has none).
    pub line_lead: u8,
    /// First byte of a block comment's opener and of its closer (`0` when it has none).
    pub open: u8,
    pub close: u8,
    /// First byte of any comment: the line lead, else the block opener (`0`: no comments).
    pub lead: u8,
    /// What else the code scanner stops at, chosen once per chunk.
    pub stops: Stops,
}

/// The bytes the code scanner stops at besides `\0`, `\n` and the comment lead, fixed per chunk so
/// each token search is one branch: both quotes (`Quotes`), plus `\` (`QuotesEsc`), a backtick
/// (`Ticks`) or Lua's `[` (`Lua`); HTML/XML tags, CDATA, or text (`Markup`); a block opener
/// unlike the lead with both quotes (`Opener`) or `"` and `\` (`OpenerDoubleEsc`); `"` alone
/// (`Double`); or nothing more (`Lead`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Stops {
    Quotes,
    QuotesEsc,
    Ticks,
    Lua,
    Markup,
    Nix,
    Opener,
    OpenerDoubleEsc,
    Double,
    Lead,
}

/// Exact-match low-nibble LUT for Nix code stop bytes (`\0`, `\n`, `#`, `/`, `"`, `'`, `\`, `{`,
/// `}`); every target byte has a distinct low nibble.
pub(crate) const TOK_NIX: [u8; 32] = [
    0, 2, b'"', b'#', 5, 6, 7, b'\'', 9, 10, b'\n', b'{', b'\\', b'}', 15, b'/', 0, 2, b'"', b'#',
    5, 6, 7, b'\'', 9, 10, b'\n', b'{', b'\\', b'}', 15, b'/',
];

/// Next Nix or Ruby code stop byte in `d[from..end]`, or `end`, in a single linear pass via
/// `TOK_NIX` (`F_NIX_STR` and `F_RUBY_DOC` share `#`, `/`, `"`, `'`, `\`; Ruby passes `{`/`}`).
#[inline]
pub(crate) fn find_nix_token(d: &[u8], from: u64, end: u64) -> u64 {
    assert!(from <= end && end <= d.len() as u64);
    let mut i = from;
    if end - i >= 32 {
        let lut = U8x32::from_array(TOK_NIX);
        let v0f = U8x32::splat(15);
        while end - i >= 32 {
            let v = U8x32::load(d, i as usize);
            let m = lut.swizzle(v & v0f).eq(v).bitmask();
            if m != 0 {
                return i + (m as u64).trailing_zeros() as u64;
            }
            i += 32;
        }
    }
    while i < end {
        let b = d[i as usize];
        if TOK_NIX[(b & 15) as u64 as usize] == b {
            return i;
        }
        i += 1;
    }
    end
}

impl Lexer {
    #[inline]
    pub(crate) fn of(spec: LangSpec, start: u64, end: u64, mode: ChunkEnd) -> Lexer {
        let line_lead: u8 = line_lead(spec.line);
        let (open, close) = block_leads(spec.block);
        let lead: u8 = if line_lead != 0 { line_lead } else { open };
        let quotes: bool = has_flag(spec, F_SQ | F_CHAR);
        let stops: Stops = if has_flag(spec, F_LUA_LONG) {
            Stops::Lua
        } else if has_flag(spec, F_MARKUP) {
            Stops::Markup
        } else if has_flag(spec, F_NIX_STR | F_RUBY_DOC) {
            Stops::Nix
        } else if open != 0 && open != lead {
            if quotes {
                Stops::Opener
            } else {
                Stops::OpenerDoubleEsc
            }
        } else if has_flag(spec, F_BT) {
            Stops::Ticks
        } else if quotes {
            if has_flag(spec, F_CODE_ESC) {
                Stops::QuotesEsc
            } else {
                Stops::Quotes
            }
        } else if has_flag(spec, F_DQ) {
            Stops::Double
        } else {
            Stops::Lead
        };
        Lexer {
            spec,
            start,
            end,
            partial: matches!(mode, ChunkEnd::Partial),
            line_lead,
            open,
            close,
            lead,
            stops,
        }
    }
}

impl Lexer {
    /// Whether the spec has no comment syntax at all, including column-zero Ruby `=begin`..`=end`.
    #[inline(always)]
    pub(crate) fn is_plain(self) -> bool {
        self.lead == 0 && !has_flag(self.spec, F_RUBY_DOC)
    }
}

impl Lexer {
    /// Whether a delimiter that starts at `at` and may still be incomplete at the chunk end waits for
    /// the next chunk: only when bytes before it can be consumed now, or the chunk is short.
    #[inline]
    pub(crate) fn defers_long(self, at: u64) -> bool {
        self.partial
            && (at > self.start
                || self.end.wrapping_sub(self.start) < MAX_RAW_HASHES.wrapping_add(4))
    }
}

impl Lexer {
    /// Where a partial chunk stops before `at` so a raw-string prefix stays whole: the prefix cut,
    /// unless that would consume nothing from a chunk longer than `slack` bytes.
    #[inline]
    pub(crate) fn cut_before(self, d: &[u8], seg_lo: u64, at: u64, slack: u64) -> u64 {
        let pc: u64 = partial_prefix_cut(d, seg_lo, at, self.spec);
        if pc > self.start || self.end.wrapping_sub(self.start) <= slack {
            pc
        } else {
            at
        }
    }
}

impl Lexer {
    /// Next byte the code scanner stops at: `\0`, `\n`, a comment lead, or a string opener.
    #[inline]
    pub(crate) fn find_token(self, d: &[u8], from: u64, markup: MarkupState) -> u64 {
        assert!(from <= self.end && self.end <= d.len() as u64);
        let result__: u64 = {
            let end: u64 = self.end;
            let c: u8 = self.lead;
            match self.stops {
                Stops::Quotes => find_nn3(d, from, end, c, 34, 39),
                Stops::QuotesEsc => find_nn4(d, from, end, c, 34, 39, 92),
                Stops::Ticks => find_nn4(d, from, end, c, 34, 39, 96),
                Stops::Lua => find_nn4(d, from, end, c, 34, 39, 91),
                Stops::Markup => {
                    if is_in_tag(markup) {
                        find_nn3(d, from, end, b'>', b'"', b'\'')
                    } else if is_in_cdata(markup) {
                        find_nn1(d, from, end, b']')
                    } else if is_in_raw_comment(markup) {
                        find_nn2(d, from, end, b'-', b'<')
                    } else {
                        find_nn1(d, from, end, b'<')
                    }
                }
                Stops::Nix => find_nix_token(d, from, end),
                Stops::Opener => find_nn4(d, from, end, c, self.open, 34, 39),
                Stops::OpenerDoubleEsc => find_nn4(d, from, end, c, self.open, 34, 92),
                Stops::Double => find_nn2(d, from, end, c, 34),
                Stops::Lead => find_nn1(d, from, end, c),
            }
        };
        let r = result__;
        assert!(r >= from && r <= self.end);
        result__
    }
}

/// What one scanner step asks of the chunk loop. `Pass` is a check that found nothing to open at
/// its byte, so the caller tries its next rule.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step {
    Go,
    Stop,
    Binary,
    Pass,
}

/// The scanner's moving state within one chunk, kept in registers: the position, the current
/// line's start and segment start, the lexical phase, and the chunk's line tallies.
#[derive(Clone, Copy, Debug)]
pub struct Cursor {
    pub i: u64,
    pub line_lo: u64,
    pub seg_lo: u64,
    pub phase: Phase,
    pub raw_hashes: u32,
    pub line: LineKind,
    pub prev: u8,
    pub markup: MarkupState,
    pub yaml_node: YamlNode,
    pub code: u64,
    pub comments: u64,
    pub blanks: u64,
}

impl Cursor {
    /// Counts the current line by its kind; the next line starts empty.
    #[inline(always)]
    pub(crate) fn tally(&mut self) {
        match self.line {
            LineKind::Code => {
                self.code = self.code.wrapping_add(1);
            }
            LineKind::Comment => {
                self.comments = self.comments.wrapping_add(1);
            }
            _ => {
                self.blanks = self.blanks.wrapping_add(1);
            }
        }
        self.line = LineKind::Start;
    }
}

impl Cursor {
    /// Counts the current line and starts the next one after the `\n` at `nl`.
    #[inline(always)]
    pub(crate) fn newline(&mut self, nl: u64) {
        self.tally();
        self.prev = b' ';
        self.yaml_node = YamlNode::LineStart;
        self.i = nl.wrapping_add(1);
        self.line_lo = self.i;
        self.seg_lo = self.i;
    }
}

impl Cursor {
    /// Ends a run whose line end `find_nl_or_nul` put at `nl`: counts the line at a `\n`, or leaves
    /// it running at the chunk end with the phase set to `open`.
    #[inline]
    pub(crate) fn close_line(&mut self, d: &[u8], end: u64, nl: u64, open: Phase) -> Step {
        if nl >= end {
            self.phase = open;
            self.i = end;
            return Step::Go;
        }
        if d[nl as usize] == 0 {
            return Step::Binary;
        }
        self.phase = Phase::Code;
        self.newline(nl);
        Step::Go
    }
}

/// Updates the 3-state splice tail (`0` none, `1` `\`, `2` `\<CR>`) across `d[from..to]`.
#[inline]
pub(crate) fn splice_tail(d: &[u8], from: u64, to: u64, prev: u8) -> u8 {
    assert!(from <= to && to <= d.len() as u64);
    if to == from {
        return prev;
    }
    let last = d[to.wrapping_sub(1) as usize];
    if last == b'\\' {
        return 1;
    }
    if last == b'\r' {
        let after_bs = if to.wrapping_sub(from) == 1 {
            prev == 1
        } else {
            d[to.wrapping_sub(2) as usize] == b'\\'
        };
        if after_bs {
            return 2;
        }
    }
    0
}

#[inline]
pub(crate) fn splice_phase(tail: u8) -> Phase {
    if tail == 1 {
        Phase::LineCommentEsc
    } else if tail == 2 {
        Phase::LineCommentEscCr
    } else {
        Phase::LineComment
    }
}

impl Cursor {
    /// Scans one physical line of an `F_LINE_SPLICE` line comment from `from`, staying in the comment
    /// across `\<LF>` and `\<CR><LF>` (ISO C phase 2: last byte only, ignoring `\` parity).
    #[inline]
    pub(crate) fn close_spliced_comment(
        &mut self,
        d: &[u8],
        from: u64,
        end: u64,
        prev: u8,
    ) -> Step {
        assert!(from <= end && end <= d.len() as u64);
        if matches!(self.line, LineKind::Start) {
            self.line = LineKind::Blank;
        }
        let nl = find_nl_or_nul(d, from, end);
        if matches!(self.line, LineKind::Blank) && nl > from && has_non_ws(d, from, nl) {
            self.line = LineKind::Comment;
        }
        let tail = splice_tail(d, from, nl, prev);
        if nl >= end {
            self.phase = splice_phase(tail);
            self.i = end;
            return Step::Go;
        }
        if d[nl as usize] == 0 {
            return Step::Binary;
        }
        self.phase = if tail != 0 {
            Phase::LineComment
        } else {
            Phase::Code
        };
        self.newline(nl);
        Step::Go
    }
}

impl Cursor {
    /// Opens a block comment at `at`, where `d[at]` is the block opener's lead byte.
    #[inline]
    pub(crate) fn open_block(&mut self, d: &[u8], lx: Lexer, at: u64) -> Step {
        if need_defer(
            lx.partial,
            at,
            lx.start,
            lx.end,
            min_open_need(lx.spec.block),
        ) {
            self.i = at;
            return Step::Stop;
        }
        let len: u64 = if matches!(lx.spec.block, BlockStyle::Lua) {
            if at.wrapping_add(2) < lx.end
                && d[at.wrapping_add(1) as usize] == 45
                && d[at.wrapping_add(2) as usize] == 91
            {
                let (lk, leq) = lua_bracket_open(d, at.wrapping_add(2), lx.end);
                if lk == 2 && lx.defers_long(at) {
                    self.i = at;
                    return Step::Stop;
                }
                if lk == 1 {
                    self.raw_hashes = leq;
                    4u64.wrapping_add(leq as u64)
                } else {
                    0
                }
            } else {
                0
            }
        } else {
            open_len(d, at, lx.end, lx.spec.block)
        };
        if len == 0 {
            return Step::Pass;
        }
        self.phase = Phase::Block(1);
        self.line = mark_comment(self.line);
        self.i = at.wrapping_add(len);
        Step::Go
    }
}

impl Cursor {
    /// Opens a line comment at `at`, where `d[at]` is the line comment's lead byte; `word_ok` says
    /// whether a shell `#` there starts a word.
    #[inline]
    pub(crate) fn open_line_comment(
        &mut self,
        d: &[u8],
        lx: Lexer,
        at: u64,
        word_ok: bool,
    ) -> Step {
        if (matches!(lx.spec.line, LineStyle::Slash) || matches!(lx.spec.line, LineStyle::Dash))
            && need_defer(lx.partial, at, lx.start, lx.end, 2)
        {
            self.i = at;
            return Step::Stop;
        }
        if !(word_ok && at_line(d, at, lx.end, lx.spec.line)) {
            return Step::Pass;
        }
        self.line = mark_comment(self.line);
        if has_flag(lx.spec, F_LINE_SPLICE) {
            return self.close_spliced_comment(d, at.wrapping_add(1), lx.end, 0);
        }
        self.close_line(
            d,
            lx.end,
            find_nl_or_nul(d, at.wrapping_add(1), lx.end),
            Phase::LineComment,
        )
    }
}

impl Cursor {
    /// Opens a `q`-quoted string at `hit`: the tripled form when the language has one and it is there.
    #[inline]
    pub(crate) fn open_quote(
        &mut self,
        d: &[u8],
        lx: Lexer,
        hit: u64,
        q: u8,
        one: StrMode,
        three: StrMode,
    ) -> Step {
        let triples: bool = has_flag(lx.spec, F_TRIPLE);
        if triples && need_defer(lx.partial, hit, lx.start, lx.end, 3) {
            self.i = hit;
            return Step::Stop;
        }
        self.line = LineKind::Code;
        let t: bool = triples
            && hit.wrapping_add(2) < lx.end
            && d[hit.wrapping_add(1) as usize] == q
            && d[hit.wrapping_add(2) as usize] == q;
        self.phase = Phase::Str(if t { three } else { one });
        self.i = hit.wrapping_add((if t { 3 } else { 1 }));
        Step::Go
    }
}

impl Cursor {
    /// Opens the string a `"` at `hit` starts: a raw form when its prefix is there, else a plain one.
    #[inline]
    pub(crate) fn open_double(
        &mut self,
        d: &[u8],
        lx: Lexer,
        hit: u64,
        st: &mut ScanState,
    ) -> Step {
        // A copy, so the out-of-line prefix checks never take the cursor's address and the cursor
        // stays in registers.
        let prev: u8 = self.prev;
        if has_flag(lx.spec, F_RAW_H) {
            let blood = has_flag(lx.spec, F_BLOOD_STR);
            let kind: RawPrefix = if blood {
                RawPrefix::Blood
            } else {
                RawPrefix::Rust
            };
            if let Some(nh) =
                raw_hash_before(d, self.seg_lo, self.line_lo, lx.start, prev, hit, kind)
            {
                self.line = LineKind::Code;
                self.phase = Phase::Str(StrMode::RawHash);
                self.raw_hashes = nh;
                self.i = hit.wrapping_add(1);
                return Step::Go;
            }
            if blood && is_blood_plain_prefix(d, self.seg_lo, self.line_lo, lx.start, prev, hit) {
                self.line = LineKind::Code;
                self.phase = Phase::Str(StrMode::DoublePlain);
                self.i = hit.wrapping_add(1);
                return Step::Go;
            }
        }
        if has_flag(lx.spec, F_SWIFT_RAW) {
            let nh: u32 = swift_hash_before(d, self.seg_lo, hit);
            if nh > 0 {
                if need_defer(lx.partial, hit, lx.start, lx.end, 3) {
                    self.i = lx.cut_before(d, self.seg_lo, hit, MAX_RAW_HASHES.wrapping_add(4));
                    return Step::Stop;
                }
                self.line = LineKind::Code;
                let t: bool = hit.wrapping_add(2) < lx.end
                    && d[hit.wrapping_add(1) as usize] == 34
                    && d[hit.wrapping_add(2) as usize] == 34;
                self.phase = Phase::Str(if t {
                    StrMode::RawTriple
                } else {
                    StrMode::RawHash
                });
                self.raw_hashes = nh;
                self.i = hit.wrapping_add((if t { 3 } else { 1 }));
                return Step::Go;
            }
        }
        if has_flag(lx.spec, F_CPP_RAW) {
            if hit > self.seg_lo
                && d[hit.wrapping_sub(1) as usize] == 82
                && need_defer(lx.partial, hit, lx.start, lx.end, 18)
            {
                self.i = lx.cut_before(d, self.seg_lo, hit, 24);
                return Step::Stop;
            }
            let next_p: u64 = try_open_cpp_raw(
                d,
                self.seg_lo,
                self.line_lo,
                lx.start,
                prev,
                hit,
                lx.end,
                st,
            );
            if next_p > 0 {
                self.line = LineKind::Code;
                self.phase = Phase::Str(StrMode::CppRaw);
                self.i = next_p;
                return Step::Go;
            }
        }
        self.open_quote(d, lx, hit, 34, StrMode::Double, StrMode::TripleDouble)
    }
}

impl Cursor {
    /// Scans inside a block comment of nesting `depth`, up to its line end, closer or nested opener.
    #[inline]
    pub(crate) fn in_block(&mut self, d: &[u8], lx: Lexer, depth: u32) -> Step {
        if matches!(self.line, LineKind::Start) {
            self.line = LineKind::Blank;
        }
        let nested: bool = has_flag(lx.spec, F_NEST);
        let hit: u64 = if nested {
            find_nn2(d, self.i, lx.end, lx.open, lx.close)
        } else {
            find_nn1(d, self.i, lx.end, lx.close)
        };
        if matches!(self.line, LineKind::Blank) && has_non_ws(d, self.i, hit) {
            self.line = LineKind::Comment;
        }
        if hit >= lx.end {
            self.i = lx.end;
            return Step::Stop;
        }
        let hb: u8 = d[hit as usize];
        if hb == 0 {
            return Step::Binary;
        }
        if hb == 10 {
            self.newline(hit);
            return Step::Go;
        }
        if lx.partial {
            let need_c: u64 = if hb == lx.close {
                min_close_need(lx.spec.block, self.raw_hashes)
            } else {
                1
            };
            let need_o: u64 = if nested && hb == lx.open {
                min_open_need(lx.spec.block)
            } else {
                1
            };
            if need_defer(true, hit, lx.start, lx.end, need_c.max(need_o)) {
                self.i = hit;
                return Step::Stop;
            }
        }
        self.line = mark_comment(self.line);
        let cl: u64 = close_len(d, hit, lx.end, lx.spec.block, self.raw_hashes);
        if cl > 0 {
            self.phase = if depth > 1 {
                Phase::Block(depth.wrapping_sub(1))
            } else {
                Phase::Code
            };
            self.i = hit.wrapping_add(cl);
            self.seg_lo = self.i;
            return Step::Go;
        }
        let ol: u64 = if nested {
            open_len(d, hit, lx.end, lx.spec.block)
        } else {
            0
        };
        if ol > 0 {
            self.phase = Phase::Block(if depth < 4294967295 {
                depth.wrapping_add(1)
            } else {
                depth
            });
            self.i = hit.wrapping_add(ol);
            return Step::Go;
        }
        self.i = hit.wrapping_add(1);
        Step::Go
    }
}

impl Cursor {
    /// Consumes the byte after a backslash that ended the previous chunk inside a string.
    #[inline]
    pub(crate) fn after_escape(&mut self, d: &[u8], mode: StrMode) -> Step {
        if matches!(self.line, LineKind::Start) {
            self.line = LineKind::Blank;
        }
        let eb: u8 = d[self.i as usize];
        if eb == 0 {
            return Step::Binary;
        }
        self.phase = if eb == 13 {
            Phase::StrEscCr(mode)
        } else {
            Phase::Str(mode)
        };
        if eb == 10 {
            {
                let nl = self.i;
                self.newline(nl)
            };
            return Step::Go;
        }
        self.line = LineKind::Code;
        self.i = self.i.wrapping_add(1);
        Step::Go
    }
}

impl Cursor {
    /// Consumes the byte after a backslash that ended the previous chunk inside a JS/TS regex literal.
    #[inline]
    pub fn after_regex_escape(&mut self, d: &[u8], in_class: bool) -> Step {
        if matches!(self.line, LineKind::Start) {
            self.line = LineKind::Blank;
        }
        let eb: u8 = d[self.i as usize];
        if eb == 0 {
            return Step::Binary;
        }
        if eb == 10 {
            self.phase = Phase::Code;
            {
                let nl = self.i;
                self.newline(nl)
            };
            return Step::Go;
        }
        self.phase = Phase::Regex(in_class);
        self.line = LineKind::Code;
        self.i = self.i.wrapping_add(1);
        Step::Go
    }
}

impl Cursor {
    /// Scans inside a JS/TS regex literal (or its `[...]` character class when `in_class` is true) up
    /// to its line end, escape, class transition, or closing `/`. Unclosed literals end at `\n`.
    #[inline]
    pub fn in_regex(&mut self, d: &[u8], lx: Lexer, in_class: bool) -> Step {
        if matches!(self.line, LineKind::Start) {
            self.line = LineKind::Blank;
        }
        let end: u64 = lx.end;
        let hit: u64 = if has_flag(lx.spec, F_RUBY_DOC) {
            find_nn2(d, self.i, end, b'/', b'\\')
        } else if in_class {
            find_nn2(d, self.i, end, 93, 92)
        } else {
            find_nn3(d, self.i, end, 47, 91, 92)
        };
        if !matches!(self.line, LineKind::Code) && has_non_ws(d, self.i, hit) {
            self.line = LineKind::Code;
        }
        if hit >= end {
            self.i = end;
            return Step::Stop;
        }
        let hb: u8 = d[hit as usize];
        if hb == 0 {
            return Step::Binary;
        }
        if hb == 10 {
            self.phase = Phase::Code;
            self.newline(hit);
            return Step::Go;
        }
        if hb == 92 {
            self.line = LineKind::Code;
            if hit.wrapping_add(1) >= end {
                self.phase = Phase::RegexEsc(in_class);
                self.i = end;
                return Step::Stop;
            }
            let nb: u8 = d[hit.wrapping_add(1) as usize];
            if nb == 0 {
                return Step::Binary;
            }
            if nb == 10 {
                self.phase = Phase::Code;
                self.newline(hit.wrapping_add(1));
            } else {
                self.i = hit.wrapping_add(2);
            }
            return Step::Go;
        }
        self.line = LineKind::Code;
        if in_class {
            self.phase = Phase::Regex(false);
            self.i = hit.wrapping_add(1);
        } else if hb == 91 {
            self.phase = Phase::Regex(true);
            self.i = hit.wrapping_add(1);
        } else {
            self.phase = Phase::Code;
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
        }
        Step::Go
    }
}

impl Cursor {
    /// Scans inside a `mode` string, up to its line end, escape or closing delimiter.
    #[inline]
    pub(crate) fn in_string(
        &mut self,
        d: &[u8],
        lx: Lexer,
        mode: StrMode,
        st: &mut ScanState,
    ) -> Step {
        let (q, esc, triple, no_nl): (u8, bool, bool, bool) = match mode {
            StrMode::Double | StrMode::DoublePlain => (
                b'"',
                !has_flag(lx.spec, F_DQ_RAW),
                false,
                has_flag(lx.spec, F_STR_NO_NL),
            ),
            StrMode::Single => (
                39,
                !has_flag(lx.spec, F_SQ_RAW),
                false,
                has_flag(lx.spec, F_STR_NO_NL),
            ),
            StrMode::Backtick => (96, !has_flag(lx.spec, F_BT_RAW), false, false),
            StrMode::TripleDouble => (
                b'"',
                !has_flag(lx.spec, F_DQ_RAW | F_TRIPLE_RAW),
                true,
                false,
            ),
            StrMode::TripleSingle => (39, !has_flag(lx.spec, F_SQ_RAW), true, false),
            StrMode::CppRaw => (41, false, false, false),
            StrMode::LuaLong => (93, false, false, false),
            _ => (34, false, false, false),
        };
        let tmpl = matches!(mode, StrMode::Backtick) && has_flag(lx.spec, F_JS_REGEX);
        let blood_interp = matches!(mode, StrMode::Double | StrMode::TripleDouble)
            && has_flag(lx.spec, F_BLOOD_STR);
        let nix_interp = matches!(mode, StrMode::Double) && has_flag(lx.spec, F_NIX_STR);
        let dollar = tmpl || blood_interp || nix_interp;
        let end: u64 = lx.end;
        while self.i < end {
            if matches!(self.line, LineKind::Start) {
                self.line = LineKind::Blank;
            }
            let hit = if !esc {
                find_nn1(d, self.i, end, q)
            } else if dollar {
                find_nn3(d, self.i, end, q, b'\\', b'$')
            } else {
                find_nn2(d, self.i, end, q, 92)
            };
            if !matches!(self.line, LineKind::Code) && has_non_ws(d, self.i, hit) {
                self.line = LineKind::Code;
            }
            if hit >= end {
                self.i = end;
                return Step::Stop;
            }
            let hb: u8 = d[hit as usize];
            if hb == 0 {
                return Step::Binary;
            }
            if hb == 10 {
                self.newline(hit);
                if no_nl {
                    self.phase = Phase::Code;
                    return Step::Go;
                }
                continue;
            }
            if esc && hb == 92 {
                self.line = LineKind::Code;
                if hit.wrapping_add(1) >= end {
                    self.phase = Phase::StrEscaped(mode);
                    self.i = end;
                    return Step::Stop;
                }
                let nb: u8 = d[hit.wrapping_add(1) as usize];
                if nb == 0 {
                    return Step::Binary;
                }
                if nb == 10 {
                    self.newline(hit.wrapping_add(1));
                } else if nb == 13 && no_nl && hit.wrapping_add(2) >= end {
                    self.phase = Phase::StrEscCr(mode);
                    self.i = end;
                    return Step::Stop;
                } else if nb == 13 && no_nl && d[hit.wrapping_add(2) as usize] == 10 {
                    self.newline(hit.wrapping_add(2));
                } else {
                    self.i = hit.wrapping_add(2);
                }
                continue;
            }
            if dollar && hb == b'$' {
                if need_defer(lx.partial, hit, lx.start, end, 2) {
                    self.i = hit;
                    return Step::Stop;
                }
                self.line = LineKind::Code;
                if hit.wrapping_add(1) >= end {
                    self.i = end;
                    return Step::Stop;
                }
                let nb = d[hit.wrapping_add(1) as usize];
                if nb == 0 {
                    return Step::Binary;
                }
                if (blood_interp || nix_interp) && nb == b'$' {
                    self.i = hit.wrapping_add(2);
                    continue;
                }
                if nb == b'{' {
                    let pushed = if blood_interp || nix_interp {
                        push_blood_hole(st, if triple { HOLE_TRIPLE } else { HOLE_DOUBLE })
                    } else {
                        rx_push_template(st)
                    };
                    if pushed {
                        self.phase = Phase::Code;
                        self.i = hit.wrapping_add(2);
                        self.seg_lo = self.i;
                        return Step::Go;
                    }
                }
                self.i = hit.wrapping_add((if nb == b'{' { 2 } else { 1 }));
                continue;
            }
            if triple {
                if need_defer(lx.partial, hit, lx.start, end, 6) {
                    self.i = hit;
                    return Step::Stop;
                }
                self.line = LineKind::Code;
                if hit.wrapping_add(2) < end
                    && d[hit.wrapping_add(1) as usize] == q
                    && d[hit.wrapping_add(2) as usize] == q
                {
                    let mut run: u64 = 3;
                    while run < 6
                        && hit.wrapping_add(run) < end
                        && d[hit.wrapping_add(run) as usize] == q
                    {
                        run = run.wrapping_add(1);
                    }
                    self.phase = Phase::Code;
                    self.i = hit.wrapping_add((if run == 4 || run == 5 { run } else { 3 }));
                    self.seg_lo = self.i;
                    return Step::Go;
                }
                self.i = hit.wrapping_add(1);
                continue;
            }
            if matches!(mode, StrMode::RawHash)
                || matches!(mode, StrMode::RawTriple)
                || matches!(mode, StrMode::CppRaw)
                || matches!(mode, StrMode::LuaLong)
            {
                let r: u64 = try_close_special(
                    d,
                    hit,
                    lx.start,
                    end,
                    lx.partial,
                    mode,
                    self.raw_hashes,
                    *st,
                );
                if r == 0 {
                    self.i = hit;
                    return Step::Stop;
                }
                self.line = LineKind::Code;
                if r >= 2 {
                    self.phase = Phase::Code;
                    self.i = hit.wrapping_add(r.wrapping_sub(1));
                    self.seg_lo = self.i;
                    return Step::Go;
                }
                self.i = hit.wrapping_add(1);
                continue;
            }
            self.line = LineKind::Code;
            if matches!(mode, StrMode::Single) && has_flag(lx.spec, F_QUOTE_YAML) {
                if hit.wrapping_add(1) < end && d[hit.wrapping_add(1) as usize] == 39 {
                    self.i = hit.wrapping_add(2);
                    continue;
                }
                if hit.wrapping_add(1) >= end && lx.partial {
                    self.phase = Phase::YamlSqClose;
                    self.i = end;
                    return Step::Stop;
                }
            }
            if has_flag(lx.spec, F_QUOTE_YAML) {
                self.yaml_node = YamlNode::Closed;
            }
            self.phase = Phase::Code;
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
            return Step::Go;
        }
        Step::Stop
    }
}

impl Cursor {
    /// Scans inside a Blood `${...}` interpolation hole (Blood forbids comments inside holes, so only
    /// literals and `{`/`}` change state) until a string opens, a hole closes, or the chunk ends.
    #[inline]
    pub(crate) fn in_blood_hole(&mut self, d: &[u8], lx: Lexer, st: &mut ScanState) -> Step {
        let end = lx.end;
        while self.i < end {
            if matches!(self.line, LineKind::Start) {
                self.line = LineKind::Blank;
            }
            let hit = find_nn4(d, self.i, end, b'"', b'\'', b'{', b'}');
            if hit >= end {
                let cut = if lx.partial {
                    lx.cut_before(d, self.seg_lo, end, MAX_RAW_HASHES.wrapping_add(4))
                } else {
                    end
                };
                if !matches!(self.line, LineKind::Code)
                    && cut > self.i
                    && has_non_ws(d, self.i, cut)
                {
                    self.line = LineKind::Code;
                }
                self.i = cut;
                return Step::Stop;
            }
            if !matches!(self.line, LineKind::Code) && hit > self.i && has_non_ws(d, self.i, hit) {
                self.line = LineKind::Code;
            }
            let b = d[hit as usize];
            if b == 0 {
                return Step::Binary;
            }
            if b == b'\n' {
                self.newline(hit);
                continue;
            }
            if b == b'"' {
                return self.open_double(d, lx, hit, st);
            }
            if b == b'\'' {
                if need_defer(lx.partial, hit, lx.start, end, 13) {
                    self.i = hit;
                    return Step::Stop;
                }
                self.line = LineKind::Code;
                self.i = skip_char(d, hit, end);
                self.seg_lo = self.i;
                continue;
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
            if b == b'{' {
                let _ = push_blood_hole(st, HOLE_BRACE);
            } else if let Some(mode) = pop_blood_hole(st) {
                self.phase = Phase::Str(mode);
                return Step::Go;
            }
        }
        Step::Stop
    }
}

impl Cursor {
    /// Scans inside a Ruby `=begin`..`=end` embedded documentation block until a column-zero `=end`
    /// line closes it (the entire `=end` line counts as a comment; blank lines count as blank).
    pub(crate) fn in_ruby_doc(&mut self, d: &[u8], lx: Lexer) -> Step {
        assert!(lx.end <= d.len() as u64);
        let end = lx.end;
        let tail: ChunkEnd = if lx.partial {
            ChunkEnd::Partial
        } else {
            ChunkEnd::Eof
        };
        while self.i < end {
            if matches!(self.line, LineKind::Start) && d[self.i as usize] == b'=' {
                match match_ruby_doc_marker(d, self.i, end, b"=end", tail) {
                    PrefixMatch::NeedMore => return Step::Stop,
                    PrefixMatch::Matched => {
                        self.line = LineKind::Comment;
                        return {
                            let nl = find_nl_or_nul(d, self.i + 4, end);
                            self.close_line(d, end, nl, Phase::LineComment)
                        };
                    }
                    PrefixMatch::NoMatch => {}
                }
            }
            if matches!(self.line, LineKind::Start) {
                self.line = LineKind::Blank;
            }
            let nl = find_nl_or_nul(d, self.i, end);
            if matches!(self.line, LineKind::Blank) && has_non_ws(d, self.i, nl) {
                self.line = LineKind::Comment;
            }
            if nl >= end {
                self.i = end;
                return Step::Stop;
            }
            if d[nl as usize] == 0 {
                return Step::Binary;
            }
            self.newline(nl);
        }
        Step::Stop
    }
}

impl Cursor {
    /// Scans inside a Nix `''...''` indented string. `\` is literal; `'''`, `''$`, and `''\` + byte
    /// escape content without closing, `${` enters a code hole, and any other `''` closes.
    pub(crate) fn in_nix_indent(&mut self, d: &[u8], lx: Lexer, st: &mut ScanState) -> Step {
        assert!(lx.end <= d.len() as u64);
        let end = lx.end;
        while self.i < end {
            if matches!(self.line, LineKind::Start) {
                self.line = LineKind::Blank;
            }
            let hit = find_nn2(d, self.i, end, b'\'', b'$');
            if !matches!(self.line, LineKind::Code) && has_non_ws(d, self.i, hit) {
                self.line = LineKind::Code;
            }
            if hit >= end {
                self.i = end;
                return Step::Stop;
            }
            let hb = d[hit as usize];
            if hb == 0 {
                return Step::Binary;
            }
            if hb == b'\n' {
                self.newline(hit);
                continue;
            }
            if hb == b'$' {
                if need_defer(lx.partial, hit, lx.start, end, 2) {
                    self.i = hit;
                    return Step::Stop;
                }
                self.line = LineKind::Code;
                if hit + 1 >= end {
                    self.i = end;
                    return Step::Stop;
                }
                let nb = d[(hit + 1) as usize];
                if nb == 0 {
                    return Step::Binary;
                }
                if nb == b'$' {
                    self.i = hit + 2;
                    continue;
                }
                if nb == b'{' && push_blood_hole(st, HOLE_NIX_INDENT) {
                    self.phase = Phase::Code;
                    self.i = hit + 2;
                    self.seg_lo = self.i;
                    return Step::Go;
                }
                self.i = hit + (if nb == b'{' { 2 } else { 1 });
                continue;
            }
            if need_defer(lx.partial, hit, lx.start, end, 2) {
                self.i = hit;
                return Step::Stop;
            }
            self.line = LineKind::Code;
            if hit + 1 >= end {
                self.i = end;
                return Step::Stop;
            }
            if d[(hit + 1) as usize] != b'\'' {
                self.i = hit + 1;
                continue;
            }
            if need_defer(lx.partial, hit, lx.start, end, 3) {
                self.i = hit;
                return Step::Stop;
            }
            if hit + 2 < end {
                let b2 = d[(hit + 2) as usize];
                if b2 == b'\'' || b2 == b'$' {
                    self.i = hit + 3;
                    continue;
                }
                if b2 == b'\\' {
                    if need_defer(lx.partial, hit, lx.start, end, 4) {
                        self.i = hit;
                        return Step::Stop;
                    }
                    if hit + 3 >= end {
                        self.i = end;
                        return Step::Stop;
                    }
                    let b3 = d[(hit + 3) as usize];
                    if b3 == 0 {
                        return Step::Binary;
                    }
                    if b3 == b'\n' {
                        self.newline(hit + 3);
                    } else {
                        self.i = hit + 4;
                    }
                    continue;
                }
            }
            self.phase = Phase::Code;
            self.i = hit + 2;
            self.seg_lo = self.i;
            return Step::Go;
        }
        Step::Stop
    }
}

impl Cursor {
    /// Starts a line in code: skips leading whitespace, counts a blank line, and opens a comment that
    /// begins the line. `Pass` marks the line as code for `in_code` to scan from its first token.
    #[inline]
    pub(crate) fn line_start(&mut self, d: &[u8], lx: Lexer) -> Step {
        if has_flag(lx.spec, F_RUBY_DOC) && d[self.i as usize] == b'=' {
            let tail: ChunkEnd = if lx.partial {
                ChunkEnd::Partial
            } else {
                ChunkEnd::Eof
            };
            match match_ruby_doc_marker(d, self.i, lx.end, b"=begin", tail) {
                PrefixMatch::NeedMore => return Step::Stop,
                PrefixMatch::Matched => {
                    self.line = LineKind::Comment;
                    self.phase = Phase::RubyDoc;
                    self.i = self.i.wrapping_add(6);
                    return Step::Go;
                }
                PrefixMatch::NoMatch => {}
            }
        }
        self.line = LineKind::Blank;
        let ws_start: u64 = self.i;
        self.i = skip_ws(d, self.i, lx.end);
        if self.i > ws_start && matches!(self.yaml_node, YamlNode::LineStart) {
            self.yaml_node = YamlNode::Ready;
        }
        if self.i >= lx.end {
            return Step::Stop;
        }
        let i: u64 = self.i;
        let b: u8 = d[i as usize];
        if b == b'\n' {
            self.newline(i);
            return Step::Go;
        }
        if b == 0 {
            return Step::Binary;
        }
        if lx.is_plain() {
            self.line = LineKind::Code;
            return self.close_line(
                d,
                lx.end,
                find_nl_or_nul(d, i.wrapping_add(1), lx.end),
                Phase::Code,
            );
        }
        if b == lx.open && matches!(self.markup, MarkupState::Text) {
            let s: Step = self.open_block(d, lx, i);
            if matches!(s, Step::Stop) {
                self.line = LineKind::Start;
            }
            if !matches!(s, Step::Pass) {
                return s;
            }
        }
        if b == lx.line_lead {
            let s: Step = self.open_line_comment(d, lx, i, true);
            if matches!(s, Step::Stop) {
                self.line = LineKind::Start;
            }
            if !matches!(s, Step::Pass) {
                return s;
            }
        }
        self.line = LineKind::Code;
        self.line_lo = i;
        self.seg_lo = i;
        Step::Pass
    }
}

impl Cursor {
    /// Opens an XML `<![CDATA[` section at `hit` (where `d[hit..hit+2] == "<!"`), preserving whether
    /// it started in `Text`, `RawScript`, or `RawStyle`.
    #[inline]
    pub(crate) fn open_cdata(&mut self, d: &[u8], lx: Lexer, hit: u64) -> Step {
        assert!(hit.wrapping_add(1) < lx.end && lx.end <= d.len() as u64);
        match match_prefix(d, hit.wrapping_add(2), lx.end, b"[CDATA[") {
            PrefixMatch::NeedMore => {
                if lx.partial {
                    self.i = hit;
                    Step::Stop
                } else {
                    Step::Pass
                }
            }
            PrefixMatch::Matched => {
                self.markup = match self.markup {
                    MarkupState::RawScript => MarkupState::CdataScript,
                    MarkupState::RawStyle => MarkupState::CdataStyle,
                    _ => MarkupState::Cdata,
                };
                self.line = LineKind::Code;
                self.i = hit.wrapping_add(9);
                Step::Go
            }
            PrefixMatch::NoMatch => Step::Pass,
        }
    }
}

impl Cursor {
    /// Updates markup tag and `<script>`/`<style>` raw-text state at `d[hit]` (already past `open_block`).
    #[inline]
    pub(crate) fn step_markup(&mut self, d: &[u8], lx: Lexer, hit: u64, b: u8) -> Step {
        assert!(hit < lx.end && lx.end <= d.len() as u64);
        let end: u64 = lx.end;
        if b == b'<' && matches!(self.markup, MarkupState::Text) {
            if hit.wrapping_add(1) >= end {
                if lx.partial {
                    self.i = hit;
                    return Step::Stop;
                }
            } else {
                let nb: u8 = d[hit.wrapping_add(1) as usize];
                // Defer only while `<!` lacks its next byte, keeping lookahead chunk-safe even with non-HTML block styles.
                if nb == b'!' && hit.wrapping_add(2) >= end && lx.partial {
                    self.i = hit;
                    return Step::Stop;
                }
                if nb == b'!' && has_flag(lx.spec, F_CDATA) {
                    let s = self.open_cdata(d, lx, hit);
                    if !matches!(s, Step::Pass) {
                        return s;
                    }
                }
                if (nb | 32) == b's' {
                    match match_raw_tag(d, hit.wrapping_add(1), end) {
                        RawTagMatch::NeedMore => {
                            if lx.partial {
                                self.i = hit;
                                return Step::Stop;
                            }
                        }
                        RawTagMatch::Script => {
                            self.markup = MarkupState::OpenScript;
                            self.line = LineKind::Code;
                            self.i = hit.wrapping_add(7);
                            return Step::Go;
                        }
                        RawTagMatch::Style => {
                            self.markup = MarkupState::OpenStyle;
                            self.line = LineKind::Code;
                            self.i = hit.wrapping_add(6);
                            return Step::Go;
                        }
                        RawTagMatch::NoMatch => {}
                    }
                }
                if is_markup_tag_start(d, hit.wrapping_add(1), end) {
                    self.markup = MarkupState::Tag;
                }
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        if b == b'<'
            && matches!(
                self.markup,
                MarkupState::RawScript
                    | MarkupState::RawStyle
                    | MarkupState::CommentScript
                    | MarkupState::CommentStyle
            )
        {
            let is_script = matches!(
                self.markup,
                MarkupState::RawScript | MarkupState::CommentScript
            );
            if hit.wrapping_add(1) >= end {
                if lx.partial {
                    self.i = hit;
                    return Step::Stop;
                }
            } else if d[hit.wrapping_add(1) as usize] == b'!'
                && has_flag(lx.spec, F_CDATA)
                && !is_in_raw_comment(self.markup)
            {
                // Suppress `<![CDATA[` inside `<!-- ... -->` while still letting `</script>`/`</style>`
                // end raw-text mode for unclosed `<!--` inside inline SVG scripts.
                match match_prefix(d, hit.wrapping_add(2), end, b"--") {
                    PrefixMatch::NeedMore => {
                        if lx.partial {
                            self.i = hit;
                            return Step::Stop;
                        }
                    }
                    PrefixMatch::Matched => {
                        self.markup = if is_script {
                            MarkupState::CommentScript
                        } else {
                            MarkupState::CommentStyle
                        };
                        self.line = LineKind::Code;
                        self.i = hit.wrapping_add(4);
                        return Step::Go;
                    }
                    PrefixMatch::NoMatch => {}
                }
                let s = self.open_cdata(d, lx, hit);
                if !matches!(s, Step::Pass) {
                    return s;
                }
            } else if d[hit.wrapping_add(1) as usize] == b'/' {
                let name: &[u8] = if is_script {
                    &b"script"[..]
                } else {
                    &b"style"[..]
                };
                match match_tag_name(d, hit.wrapping_add(2), end, name) {
                    PrefixMatch::NeedMore => {
                        if lx.partial {
                            self.i = hit;
                            return Step::Stop;
                        }
                    }
                    PrefixMatch::Matched => {
                        self.markup = MarkupState::Tag;
                        self.line = LineKind::Code;
                        self.i = hit.wrapping_add(2).wrapping_add(name.len() as u64);
                        return Step::Go;
                    }
                    PrefixMatch::NoMatch => {}
                }
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        if b == b'-' && is_in_raw_comment(self.markup) {
            match match_prefix(d, hit, end, b"-->") {
                PrefixMatch::NeedMore => {
                    if lx.partial {
                        self.i = hit;
                        return Step::Stop;
                    }
                }
                PrefixMatch::Matched => {
                    self.markup = if matches!(self.markup, MarkupState::CommentScript) {
                        MarkupState::RawScript
                    } else {
                        MarkupState::RawStyle
                    };
                    self.line = LineKind::Code;
                    self.i = hit.wrapping_add(3);
                    return Step::Go;
                }
                PrefixMatch::NoMatch => {}
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        if b == b']' && is_in_cdata(self.markup) {
            match match_prefix(d, hit, end, b"]]>") {
                PrefixMatch::NeedMore => {
                    if lx.partial {
                        self.i = hit;
                        return Step::Stop;
                    }
                }
                PrefixMatch::Matched => {
                    self.markup = match self.markup {
                        MarkupState::CdataScript => MarkupState::RawScript,
                        MarkupState::CdataStyle => MarkupState::RawStyle,
                        _ => MarkupState::Text,
                    };
                    self.line = LineKind::Code;
                    self.i = hit.wrapping_add(3);
                    return Step::Go;
                }
                PrefixMatch::NoMatch => {}
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        if b == b'>' && is_in_tag(self.markup) {
            self.markup = if byte_before(d, hit, self.line_lo, lx.start, self.prev) == b'/' {
                MarkupState::Text
            } else {
                match self.markup {
                    MarkupState::OpenScript => MarkupState::RawScript,
                    MarkupState::OpenStyle => MarkupState::RawStyle,
                    _ => MarkupState::Text,
                }
            };
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        Step::Pass
    }
}

impl Cursor {
    /// Scans code after a line's first token, up to the next line end, comment or string.
    #[inline]
    pub(crate) fn in_code(&mut self, d: &[u8], lx: Lexer, st: &mut ScanState) -> Step {
        let i: u64 = self.i;
        let end: u64 = lx.end;
        if lx.is_plain() {
            let nl: u64 = find_nl_or_nul(d, i, end);
            if !matches!(self.line, LineKind::Code) && has_non_ws(d, i, nl) {
                self.line = LineKind::Code;
            }
            return self.close_line(d, end, nl, Phase::Code);
        }
        let hit: u64 = lx.find_token(d, i, self.markup);
        if hit >= end {
            let cut: u64 = if lx.partial {
                lx.cut_before(d, self.seg_lo, end, MAX_RAW_HASHES.wrapping_add(4))
            } else {
                end
            };
            if !matches!(self.line, LineKind::Code) && cut > i && has_non_ws(d, i, cut) {
                self.line = LineKind::Code;
            }
            self.i = cut;
            return Step::Stop;
        }
        self.in_code_hit(d, lx, i, hit, st)
    }
}

impl Cursor {
    #[inline]
    pub(crate) fn in_code_hit(
        &mut self,
        d: &[u8],
        lx: Lexer,
        i: u64,
        hit: u64,
        st: &mut ScanState,
    ) -> Step {
        let end: u64 = lx.end;
        if !matches!(self.line, LineKind::Code) && hit > i && has_non_ws(d, i, hit) {
            self.line = LineKind::Code;
        }
        let b: u8 = d[hit as usize];
        if b == 0 {
            return Step::Binary;
        }
        let is_nix = has_flag(lx.spec, F_NIX_STR);
        let is_ruby = has_flag(lx.spec, F_RUBY_DOC);
        if is_nix {
            st.ident_len = if is_nix_tok_byte(b) {
                nix_ident_after(d, self.seg_lo, hit, st.ident_len)
            } else {
                NIX_TOK_NONE
            };
            self.seg_lo = hit;
        } else if is_ruby && b != b'\n' {
            ruby_tok_advance(d, self.seg_lo, hit, st);
            self.seg_lo = hit;
        }
        let is_yaml: bool = has_flag(lx.spec, F_QUOTE_YAML);
        if b == b'\n' {
            self.newline(hit);
            return Step::Go;
        }
        if b == b'\\' && has_flag(lx.spec, F_CODE_ESC) {
            if need_defer(lx.partial, hit, lx.start, end, 2) {
                self.i = hit;
                return Step::Stop;
            }
            self.line = LineKind::Code;
            if hit.wrapping_add(1) >= end {
                self.i = end;
                return Step::Go;
            }
            let nb: u8 = d[hit.wrapping_add(1) as usize];
            if nb == 0 {
                return Step::Binary;
            }
            if nb == 10 {
                self.newline(hit.wrapping_add(1));
                return Step::Go;
            }
            if is_ruby && st.ident_len != RB_PCT_BODY {
                st.ident_len = RB_DENY;
            }
            self.i = hit.wrapping_add(2);
            self.seg_lo = self.i;
            return Step::Go;
        }
        if is_ruby && st.ident_len == RB_PCT_BODY {
            self.line = LineKind::Code;
            ruby_tok_step(st, b);
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
            return Step::Go;
        }
        if b == b'/' && is_ruby {
            let s = if st.ident_len >= 1 && st.ident_len <= 6 {
                ruby_finish_word(*st)
            } else {
                st.ident_len
            };
            let open_re = if s == RB_ALLOW {
                true
            } else if s == RB_IDENT_WS {
                if need_defer(lx.partial, hit, lx.start, end, 2) {
                    self.i = hit;
                    return Step::Stop;
                }
                hit.wrapping_add(1) < end
                    && !is_ws(d[hit.wrapping_add(1) as usize])
                    && d[hit.wrapping_add(1) as usize] != b'\n'
                    && d[hit.wrapping_add(1) as usize] != b'='
            } else {
                false
            };
            self.line = LineKind::Code;
            if open_re {
                st.ident_len = RB_SIGIL;
                self.phase = Phase::Regex(false);
            } else {
                ruby_tok_step(st, b'/');
            }
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
            return Step::Go;
        }
        if b == lx.open && matches!(self.markup, MarkupState::Text) {
            let s: Step = self.open_block(d, lx, hit);
            if !matches!(s, Step::Pass) {
                if is_nix && matches!(s, Step::Go) {
                    st.ident_len = NIX_TOK_NONE;
                }
                return s;
            }
        }
        if has_flag(lx.spec, F_MARKUP) {
            let s: Step = self.step_markup(d, lx, hit, b);
            if !matches!(s, Step::Pass) {
                return s;
            }
        }
        if b == lx.line_lead {
            let word_ok: bool = if has_flag(lx.spec, F_HASH_WORD) {
                is_sh_sep(byte_before(d, hit, self.line_lo, lx.start, self.prev))
            } else if is_yaml {
                is_ws(byte_before(d, hit, self.line_lo, lx.start, self.prev))
            } else {
                true
            };
            let s: Step = self.open_line_comment(d, lx, hit, word_ok);
            if !matches!(s, Step::Pass) {
                return s;
            }
        }
        if b == b'[' && has_flag(lx.spec, F_LUA_LONG) {
            let (lk, leq) = lua_bracket_open(d, hit, end);
            if lk == 2 && lx.defers_long(hit) {
                self.i = hit;
                return Step::Stop;
            }
            self.line = LineKind::Code;
            if lk == 1 {
                self.phase = Phase::Str(StrMode::LuaLong);
                self.raw_hashes = leq;
                self.i = hit.wrapping_add(2).wrapping_add(leq as u64);
            } else {
                self.i = hit.wrapping_add(1);
            }
            return Step::Go;
        }
        if b == b'"' && has_flag(lx.spec, F_DQ) {
            let ok: bool = if is_yaml {
                is_yaml_ready(self.yaml_node)
            } else if has_flag(lx.spec, F_MARKUP) {
                is_in_tag(self.markup)
                    && is_markup_quote_sep(byte_before(d, hit, self.line_lo, lx.start, self.prev))
            } else {
                true
            };
            if ok {
                if is_ruby {
                    st.ident_len = RB_DENY;
                }
                return self.open_double(d, lx, hit, st);
            }
            if is_yaml && !matches!(self.yaml_node, YamlNode::Prop) {
                self.yaml_node = YamlNode::Plain;
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        if b == b'\'' && has_flag(lx.spec, F_SQ) {
            let ok: bool = if is_yaml {
                is_yaml_ready(self.yaml_node)
            } else if has_flag(lx.spec, F_MARKUP) {
                is_in_tag(self.markup)
                    && is_markup_quote_sep(byte_before(d, hit, self.line_lo, lx.start, self.prev))
            } else if has_flag(lx.spec, F_SQ_NO_IDENT) {
                if has_flag(lx.spec, F_SQ_JS_KW) {
                    !is_js_ident(byte_before(d, hit, self.line_lo, lx.start, self.prev))
                        || js_kw_before(d, hit, self.line_lo, lx.start, *st)
                } else {
                    !ident_before(d, hit, self.line_lo, lx.start, self.prev)
                }
            } else {
                true
            };
            if ok {
                if is_ruby {
                    st.ident_len = RB_DENY;
                }
                return self.open_quote(d, lx, hit, 39, StrMode::Single, StrMode::TripleSingle);
            }
            if is_yaml && !matches!(self.yaml_node, YamlNode::Prop) {
                self.yaml_node = YamlNode::Plain;
            }
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            return Step::Go;
        }
        if b == b'\'' && is_nix {
            let tok = st.ident_len;
            if tok != NIX_TOK_IDENT {
                if need_defer(lx.partial, hit, lx.start, end, 2) {
                    st.ident_len = NIX_TOK_NONE;
                    self.i = hit;
                    return Step::Stop;
                }
                if hit.wrapping_add(1) < end && d[hit.wrapping_add(1) as usize] == b'\'' {
                    st.ident_len = NIX_TOK_NONE;
                    self.line = LineKind::Code;
                    self.phase = Phase::Str(StrMode::NixIndent);
                    self.i = hit.wrapping_add(2);
                    self.seg_lo = self.i;
                    return Step::Go;
                }
            }
            st.ident_len = nix_ident_step(tok, b'\'');
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
            return Step::Go;
        }
        if (b == b'{' || b == b'}') && is_nix && has_blood_hole(*st) {
            self.line = LineKind::Code;
            self.i = hit.wrapping_add(1);
            self.seg_lo = self.i;
            if b == b'{' {
                let _ = push_blood_hole(st, HOLE_BRACE);
            } else if let Some(mode) = pop_blood_hole(st) {
                self.phase = Phase::Str(mode);
            }
            return Step::Go;
        }
        if b == b'\'' && has_flag(lx.spec, F_CHAR) {
            if need_defer(lx.partial, hit, lx.start, end, 13) {
                self.i = hit;
                return Step::Stop;
            }
            self.line = LineKind::Code;
            self.i = skip_char(d, hit, end);
            self.seg_lo = self.i;
            return Step::Go;
        }
        self.line = LineKind::Code;
        if is_yaml && !matches!(self.yaml_node, YamlNode::Prop) {
            self.yaml_node = YamlNode::Plain;
        }
        if b == 96 && has_flag(lx.spec, F_BT) {
            self.phase = Phase::Str(StrMode::Backtick);
        }
        self.i = hit.wrapping_add(1);
        if is_nix {
            st.ident_len = nix_ident_step(st.ident_len, b);
            self.seg_lo = self.i;
        } else if is_ruby {
            ruby_tok_step(st, b);
            self.seg_lo = self.i;
        }
        Step::Go
    }
}

/// Single-table `u8x32.swizzle` exact-match LUTs (each target byte has a unique low nibble).
pub(crate) const WS_LUT: [u8; 32] = [
    32, 255, 255, 255, 255, 255, 255, 255, 255, 9, 10, 11, 12, 13, 255, 1, 32, 255, 255, 255, 255,
    255, 255, 255, 255, 9, 10, 11, 12, 13, 255, 1,
];

pub(crate) const TOK_SLASH_Q: [u8; 32] = [
    0, 2, 34, 4, 5, 6, 7, 39, 9, 10, 11, 12, 13, 14, 15, 47, 0, 2, 34, 4, 5, 6, 7, 39, 9, 10, 11,
    12, 13, 14, 15, 47,
];

pub(crate) const TOK_HASH_Q: [u8; 32] = [
    0, 2, 34, 35, 5, 6, 7, 39, 9, 10, 11, 12, 13, 14, 15, 0, 0, 2, 34, 35, 5, 6, 7, 39, 9, 10, 11,
    12, 13, 14, 15, 0,
];

pub(crate) const TOK_MARKUP: [u8; 32] = [
    0, 2, 34, 4, 5, 6, 7, 39, 9, 10, 11, 12, 60, 14, 62, 0, 0, 2, 34, 4, 5, 6, 7, 39, 9, 10, 11,
    12, 60, 14, 62, 0,
];

#[inline]
pub(crate) fn line_to_u8(l: LineKind) -> u8 {
    match l {
        LineKind::Start => 0,
        LineKind::Blank => 1,
        LineKind::Comment => 2,
        LineKind::Code => 3,
    }
}

#[inline]
pub(crate) fn u8_to_line(v: u8) -> LineKind {
    match v {
        0 => LineKind::Start,
        1 => LineKind::Blank,
        2 => LineKind::Comment,
        _ => LineKind::Code,
    }
}

#[inline]
pub(crate) fn put_tok_slot(t: &mut [u8; 32], b: u8, ex: u8) -> u8 {
    let s: u64 = (b & 15) as u64;
    if t[s as usize] == (s.wrapping_add(1) & 15) as u8 || t[s as usize] == b {
        t[s as usize] = b;
        t[s.wrapping_add(16) as usize] = b;
        ex
    } else {
        b
    }
}

/// Builds a repeated 16-byte `u8x32.swizzle` token LUT for `{0, c0, c1, c2, c3}` plus one
/// collision byte (`` ` `` `0x60` shares low nibble 0 with `NUL`). Uses `const` LUTs for the hot shapes.
#[inline]
pub(crate) fn build_tok_lut(stops: Stops, lead: u8, open: u8) -> (U8x32, u8) {
    if matches!(stops, Stops::Quotes) {
        if lead == 47 {
            return (U8x32::from_array(TOK_SLASH_Q), 0);
        }
        if lead == 35 {
            return (U8x32::from_array(TOK_HASH_Q), 0);
        }
    }
    let (c1, c2, c3): (u8, u8, u8) = match stops {
        Stops::Quotes => (34, 39, lead),
        Stops::QuotesEsc => (34, 39, 92),
        Stops::Ticks => (34, 39, 96),
        Stops::Opener => (open, 34, 39),
        Stops::OpenerDoubleEsc => (open, 34, 92),
        Stops::Double => (34, lead, lead),
        _ => (lead, lead, lead),
    };
    let mut t: [u8; 32] = [
        0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11,
        12, 13, 14, 15, 0,
    ];
    let mut ex: u8 = put_tok_slot(&mut t, lead, 0);
    ex = put_tok_slot(&mut t, c1, ex);
    ex = put_tok_slot(&mut t, c2, ex);
    ex = put_tok_slot(&mut t, c3, ex);
    (U8x32::from_array(t), ex)
}

#[inline(always)]
pub(crate) fn nws_lut64(v0: U8x32, v1: U8x32, lo0: U8x32, lo1: U8x32, ws: U8x32) -> u64 {
    (!ws.swizzle(lo0).eq(v0).bitmask()) as u64
        | (((!ws.swizzle(lo1).eq(v1).bitmask()) as u64) << 32u64)
}

#[inline(always)]
pub(crate) fn eq_mask64(v0: U8x32, v1: U8x32, b: U8x32) -> u64 {
    v0.eq(b).bitmask() as u64 | ((v1.eq(b).bitmask() as u64) << 32u64)
}

/// Register-only accumulator shared by `scan_code_fast`, `scan_block_fast`, and `scan_markup_fast`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tallies {
    pub code: u64,
    pub comments: u64,
    pub blanks: u64,
    pub line_lo: u64,
    pub seg_lo: u64,
    pub line: u8,
    pub prev: u8,
}

impl Tallies {
    #[inline]
    pub(crate) fn of(k: Cursor) -> Tallies {
        Tallies {
            code: k.code,
            comments: k.comments,
            blanks: k.blanks,
            line_lo: k.line_lo,
            seg_lo: k.seg_lo,
            line: line_to_u8(k.line),
            prev: k.prev,
        }
    }
}

impl Tallies {
    /// Branchless carry-propagated tally across `d[base..base+len]` (`1 <= len <= 64`) in code or block mode.
    #[inline(always)]
    pub(crate) fn span(
        &mut self,
        base: u64,
        len: u64,
        nl: u64,
        nws: u64,
        is_block: bool,
        track_lo: bool,
    ) {
        let cin: u64 = if is_block {
            if self.line >= 2 { 1 } else { 0 }
        } else {
            if self.line == 3 { 1 } else { 0 }
        };
        let s1: u64 = nws.wrapping_add((!nl));
        let s2: u64 = s1.wrapping_add(cin);
        let carry: bool = (s1 < nws) || (s2 < s1);
        let tot: u64 = nl.count_ones() as u64;
        let mut active: u64 = (s2 & nl).count_ones() as u64;
        let mut bn: u64 = tot.wrapping_sub(active);
        let has_nl: bool = nl != 0;
        if is_block {
            if has_nl && self.line == 3 {
                self.code = self.code.wrapping_add(1);
                active = active.wrapping_sub(1);
            }
            self.comments = self.comments.wrapping_add(active);
        } else {
            if self.line == 2 && has_nl && (s2 & (nl & 0u64.wrapping_sub(nl))) == 0 {
                self.comments = self.comments.wrapping_add(1);
                bn = bn.wrapping_sub(1);
            }
            self.code = self.code.wrapping_add(active);
        }
        self.blanks = self.blanks.wrapping_add(bn);
        if has_nl && track_lo {
            let lo: u64 = base
                .wrapping_add(64)
                .wrapping_sub(nl.leading_zeros() as u64);
            self.line_lo = lo;
            self.seg_lo = lo;
            self.prev = b' ';
        }
        let end_l: u8 = 1u8.wrapping_sub((nl.wrapping_shr(len.wrapping_sub(1) as u32) & 1) as u8);
        let keep_l: u8 = if self.line == 0 { 1 } else { self.line };
        let no_c: u8 = if has_nl { end_l } else { keep_l };
        let hi_l: u8 = if is_block {
            if !has_nl && self.line == 3 { 3 } else { 2 }
        } else {
            3
        };
        self.line = if carry { hi_l } else { no_c };
    }
}

impl Tallies {
    #[inline(always)]
    pub(crate) fn slice_span(
        &mut self,
        base: u64,
        pos: u64,
        len: u64,
        m_nl: u64,
        m_nws: u64,
        is_block: bool,
        track_lo: bool,
    ) {
        let kp: u64 = if len == 64 {
            !0
        } else {
            1u64.wrapping_shl(len as u32).wrapping_sub(1)
        };
        self.span(
            base.wrapping_add(pos),
            len,
            m_nl.wrapping_shr(pos as u32) & kp,
            m_nws.wrapping_shr(pos as u32) & kp,
            is_block,
            track_lo,
        );
    }
}

#[inline]
pub(crate) fn str_mode_of_quote(b: u8) -> StrMode {
    if b == 34 {
        StrMode::Double
    } else if b == 39 {
        StrMode::Single
    } else {
        StrMode::Backtick
    }
}

impl Cursor {
    /// Scans comment-less languages (`lx.lead == 0`, e.g. Markdown, JSON) in 64-byte SIMD blocks.
    pub(crate) fn scan_plain_fast(&mut self, d: &[u8], end: u64) -> Step {
        assert!(end <= d.len() as u64);
        let mut i: u64 = self.i;
        if end < 64 || i > end.wrapping_sub(64) {
            return Step::Go;
        }
        let lim: u64 = end.wrapping_sub(64);
        let (vz, vn, v0f, vws) = (
            U8x32::splat(0),
            U8x32::splat(10),
            U8x32::splat(15),
            U8x32::from_array(WS_LUT),
        );
        let (mut code, mut blanks, mut line): (u64, u64, u8) =
            (self.code, self.blanks, line_to_u8(self.line));
        while i <= lim {
            let (v0, v1) = (
                U8x32::load(d, i as usize),
                U8x32::load(d, i.wrapping_add(32) as usize),
            );
            if (v0.eq(vz) | v1.eq(vz)).any() {
                return Step::Binary;
            }
            let nl: u64 = eq_mask64(v0, v1, vn);
            if nl != 0 {
                let nws: u64 = nws_lut64(v0, v1, v0 & v0f, v1 & v0f, vws);
                let s1: u64 = nws.wrapping_add((!nl));
                let s2: u64 = s1.wrapping_add((if line == 3 { 1 } else { 0 }));
                let cn: u64 = (s2 & nl).count_ones() as u64;
                code = code.wrapping_add(cn);
                blanks = blanks.wrapping_add((nl.count_ones() as u64).wrapping_sub(cn));
                line = if (s1 < nws) || (s2 < s1) {
                    3
                } else {
                    1u8.wrapping_sub((nl >> 63u64) as u8)
                };
            } else if line != 3 {
                line = if nws_lut64(v0, v1, v0 & v0f, v1 & v0f, vws) != 0 {
                    3
                } else {
                    1
                };
            }
            i = i.wrapping_add(64);
        }
        self.i = i;
        self.line_lo = i;
        self.seg_lo = i;
        self.prev = b' ';
        self.code = code;
        self.blanks = blanks;
        self.line = u8_to_line(line);
        Step::Go
    }
}

impl Cursor {
    /// Scans inside a `SlashStar` block comment in 64-byte SIMD blocks, matching only actual `*/`
    /// (and nested `/*`) transitions rather than bare `*` or `/` bytes.
    pub(crate) fn scan_block_fast(
        &mut self,
        d: &[u8],
        end: u64,
        nested: bool,
        depth_in: u32,
    ) -> Step {
        assert!(end <= d.len() as u64);
        let mut i: u64 = self.i;
        if end < 64 || i > end.wrapping_sub(64) {
            self.phase = Phase::Block(depth_in);
            return Step::Pass;
        }
        let lim: u64 = end.wrapping_sub(64);
        let (vz, vn, vst, vsl) = (
            U8x32::splat(0),
            U8x32::splat(10),
            U8x32::splat(42),
            U8x32::splat(47),
        );
        let (v0f, vws) = (U8x32::splat(15), U8x32::from_array(WS_LUT));
        let (mut depth, mut t, mut exit_code) = (depth_in, Tallies::of(*self), false);
        while i <= lim {
            let (v0, v1) = (
                U8x32::load(d, i as usize),
                U8x32::load(d, i.wrapping_add(32) as usize),
            );
            if (v0.eq(vz) | v1.eq(vz)).any() {
                return Step::Binary;
            }
            let (m_st, m_sl): (u64, u64) = (eq_mask64(v0, v1, vst), eq_mask64(v0, v1, vsl));
            let has_nxt: bool = i < lim;
            let nch: u8 = if has_nxt {
                d[i.wrapping_add(64) as usize]
            } else {
                0
            };
            let m_cl: u64 = m_st & ((m_sl >> 1u64) | (if nch == 47 { 1u64 << 63u64 } else { 0 }));
            let m_op: u64 = if nested {
                m_sl & ((m_st >> 1u64) | (if nch == 42 { 1u64 << 63u64 } else { 0 }))
            } else {
                0
            };
            let m_tok: u64 = m_cl
                | m_op
                | (if !has_nxt {
                    (m_st | (if nested { m_sl } else { 0 })) & (1u64 << 63u64)
                } else {
                    0
                });
            let m_nl: u64 = eq_mask64(v0, v1, vn);
            if m_tok == 0 {
                if m_nl != 0 {
                    t.span(
                        i,
                        64,
                        m_nl,
                        nws_lut64(v0, v1, v0 & v0f, v1 & v0f, vws),
                        true,
                        true,
                    );
                } else if t.line < 2 {
                    t.line = if nws_lut64(v0, v1, v0 & v0f, v1 & v0f, vws) != 0 {
                        2
                    } else {
                        1
                    };
                }
                i = i.wrapping_add(64);
                continue;
            }
            let (m_nws, mut pos, mut rem, mut bail): (u64, u64, u64, bool) =
                (nws_lut64(v0, v1, v0 & v0f, v1 & v0f, vws), 0, m_tok, false);
            while rem != 0 {
                let tz: u64 = rem.trailing_zeros() as u64;
                if tz > pos {
                    t.slice_span(i, pos, tz.wrapping_sub(pos), m_nl, m_nws, true, true);
                }
                let hit: u64 = i.wrapping_add(tz);
                if hit.wrapping_add(1) >= end {
                    i = hit;
                    bail = true;
                    break;
                }
                if t.line < 2 {
                    t.line = 2;
                }
                if (m_cl.wrapping_shr(tz as u32) & 1) != 0 {
                    if depth == 1 {
                        i = hit.wrapping_add(2);
                        t.seg_lo = i;
                        exit_code = true;
                        bail = true;
                        break;
                    }
                    depth = depth.wrapping_sub(1);
                    pos = tz.wrapping_add(2);
                    t.seg_lo = i.wrapping_add(pos);
                } else {
                    if depth < 4294967295 {
                        depth = depth.wrapping_add(1);
                    }
                    pos = tz.wrapping_add(2);
                }
                rem = if pos < 64 {
                    m_tok & (!0u64).wrapping_shl(pos as u32)
                } else {
                    0
                };
            }
            if bail {
                break;
            }
            if pos < 64 {
                t.slice_span(i, pos, 64u64.wrapping_sub(pos), m_nl, m_nws, true, true);
                i = i.wrapping_add(64);
            } else {
                i = i.wrapping_add(pos);
            }
        }
        self.i = i;
        self.line_lo = t.line_lo;
        self.seg_lo = t.seg_lo;
        self.prev = t.prev;
        self.code = t.code;
        self.comments = t.comments;
        self.blanks = t.blanks;
        self.line = u8_to_line(t.line);
        if exit_code {
            self.phase = Phase::Code;
            Step::Go
        } else {
            self.phase = Phase::Block(depth);
            Step::Pass
        }
    }
}

impl Cursor {
    /// Scans standard code in 64-byte SIMD blocks via prebuilt `u8x32.swizzle` token/whitespace LUTs,
    /// keeping counters in registers and resolving line comments, inline `/* ... */`, char literals,
    /// single-line strings (including escapes across 64B), 1-hash raw strings, and `\` escapes inline.
    pub(crate) fn scan_code_fast(
        &mut self,
        d: &[u8],
        lx: Lexer,
        fast_end: u64,
        vtok: U8x32,
        ex_b: u8,
    ) -> Step {
        assert!(fast_end <= lx.end && lx.end <= d.len() as u64);
        let mut i: u64 = self.i;
        if fast_end < 64 || i > fast_end.wrapping_sub(64) {
            return Step::Pass;
        }
        let (lim, end, flags, has_ex): (u64, u64, u32, bool) =
            (fast_end.wrapping_sub(64), lx.end, lx.spec.flags, ex_b != 0);
        let (vz, vex, vws, v0f, vn) = (
            U8x32::splat(0),
            U8x32::splat(ex_b),
            U8x32::from_array(WS_LUT),
            U8x32::splat(15),
            U8x32::splat(10),
        );
        let (has_hash_word, has_code_esc): (bool, bool) =
            ((flags & F_HASH_WORD) != 0, (flags & F_CODE_ESC) != 0);
        let (has_dq, has_sq): (bool, bool) = (
            (flags & (F_DQ | F_DQ_RAW)) == F_DQ,
            (flags & (F_SQ | F_SQ_NO_IDENT)) == F_SQ,
        );
        let (has_char, has_bt, sq_esc, bt_esc): (bool, bool, bool, bool) = (
            (flags & F_CHAR) != 0,
            (flags & F_BT) != 0,
            (flags & F_SQ_RAW) == 0,
            (flags & F_BT_RAW) == 0,
        );
        let (has_raw_h, has_triple, has_nest): (bool, bool, bool) = (
            (flags & F_RAW_H) != 0,
            (flags & F_TRIPLE) != 0,
            (flags & F_NEST) != 0,
        );
        let has_blood = (flags & F_BLOOD_STR) != 0;
        let has_splice = (flags & F_LINE_SPLICE) != 0;
        let raw_kind: RawPrefix = if has_blood {
            RawPrefix::Blood
        } else {
            RawPrefix::Rust
        };
        let (mut t, mut ret, mut next_phase, mut next_rh) =
            (Tallies::of(*self), Step::Pass, Phase::Code, self.raw_hashes);
        while i <= lim {
            let (v0, v1) = (
                U8x32::load(d, i as usize),
                U8x32::load(d, i.wrapping_add(32) as usize),
            );
            let (lo0, lo1) = (v0 & v0f, v1 & v0f);
            let (e0, e1) = (v0.eq(vex), v1.eq(vex));
            let m_tok: u64 = (vtok.swizzle(lo0).eq(v0) | e0).bitmask() as u64
                | (((vtok.swizzle(lo1).eq(v1) | e1).bitmask() as u64) << 32u64);
            let (m_nl, m_nws): (u64, u64) =
                (eq_mask64(v0, v1, vn), nws_lut64(v0, v1, lo0, lo1, vws));
            if m_tok == 0 {
                t.span(i, 64, m_nl, m_nws, false, true);
                i = i.wrapping_add(64);
                continue;
            }
            if has_ex {
                if (v0.eq(vz) | v1.eq(vz)).any() {
                    return Step::Binary;
                }
            } else if (e0 | e1).any() {
                return Step::Binary;
            }
            let (mut pos, mut rem, mut jumped, mut stop): (u64, u64, bool, bool) =
                (0, m_tok, false, false);
            while rem != 0 {
                let tz: u64 = rem.trailing_zeros() as u64;
                if tz > pos {
                    t.slice_span(i, pos, tz.wrapping_sub(pos), m_nl, m_nws, false, true);
                }
                let hit: u64 = i.wrapping_add(tz);
                let b: u8 = d[hit as usize];
                if b == 92 && has_code_esc {
                    if tz.wrapping_add(1) < 64 {
                        if d[hit.wrapping_add(1) as usize] == 10 {
                            t.code = t.code.wrapping_add(1);
                            t.line = 0;
                            t.line_lo = hit.wrapping_add(2);
                            t.seg_lo = t.line_lo;
                            t.prev = b' ';
                        } else {
                            t.line = 3;
                            t.seg_lo = hit.wrapping_add(2);
                        }
                        pos = tz.wrapping_add(2);
                        rem = if pos < 64 {
                            m_tok & (!0u64).wrapping_shl(pos as u32)
                        } else {
                            0
                        };
                        continue;
                    }
                    i = hit;
                    stop = true;
                    break;
                }
                if b == lx.open {
                    if matches!(lx.spec.block, BlockStyle::SlashStar)
                        && hit.wrapping_add(1) < end
                        && d[hit.wrapping_add(1) as usize] == 42
                    {
                        if t.line < 2 {
                            t.line = 2;
                        }
                        if !has_nest && tz.wrapping_add(3) < 64 {
                            let mcl: u64 = (eq_mask64(v0, v1, U8x32::splat(42))
                                & (eq_mask64(v0, v1, U8x32::splat(47)) >> 1u64))
                                & (!0u64).wrapping_shl(tz.wrapping_add(2) as u32);
                            if mcl != 0 {
                                let bt: u64 = mcl.trailing_zeros() as u64;
                                if bt > tz.wrapping_add(2) {
                                    t.slice_span(
                                        i,
                                        tz.wrapping_add(2),
                                        bt.wrapping_sub(tz.wrapping_add(2)),
                                        m_nl,
                                        m_nws,
                                        true,
                                        true,
                                    );
                                }
                                if t.line < 2 {
                                    t.line = 2;
                                }
                                pos = bt.wrapping_add(2);
                                t.seg_lo = i.wrapping_add(pos);
                                rem = if pos < 64 {
                                    m_tok & (!0u64).wrapping_shl(pos as u32)
                                } else {
                                    0
                                };
                                continue;
                            }
                        }
                        i = hit.wrapping_add(2);
                        next_phase = Phase::Block(1);
                        ret = Step::Go;
                        stop = true;
                        break;
                    }
                    let is_blk: bool = match lx.spec.block {
                        BlockStyle::SlashStar => hit.wrapping_add(1) >= end,
                        BlockStyle::BraceDash => {
                            hit.wrapping_add(1) >= end || d[hit.wrapping_add(1) as usize] == 45
                        }
                        BlockStyle::ParenStar => {
                            hit.wrapping_add(1) >= end || d[hit.wrapping_add(1) as usize] == 42
                        }
                        BlockStyle::None => false,
                        _ => true,
                    };
                    if is_blk {
                        i = hit;
                        stop = true;
                        break;
                    }
                }
                if b == lx.line_lead {
                    let (is_lc, need_bail): (bool, bool) = match lx.spec.line {
                        LineStyle::Slash => {
                            if hit.wrapping_add(1) >= end {
                                (false, true)
                            } else {
                                (d[hit.wrapping_add(1) as usize] == 47, false)
                            }
                        }
                        LineStyle::Hash => (
                            !has_hash_word
                                || is_sh_sep(byte_before(d, hit, t.line_lo, lx.start, t.prev)),
                            false,
                        ),
                        LineStyle::Dash => {
                            if hit.wrapping_add(1) >= end {
                                (false, true)
                            } else {
                                (d[hit.wrapping_add(1) as usize] == 45, false)
                            }
                        }
                        LineStyle::Semi | LineStyle::Percent => (true, false),
                        LineStyle::None => (false, false),
                    };
                    if need_bail {
                        i = hit;
                        stop = true;
                        break;
                    }
                    if is_lc {
                        let after: u64 = tz.wrapping_add(1);
                        let rn: u64 = if after < 64 {
                            m_nl.wrapping_shr(after as u32)
                        } else {
                            0
                        };
                        if rn != 0 {
                            if t.line == 3 {
                                t.code = t.code.wrapping_add(1);
                            } else {
                                t.comments = t.comments.wrapping_add(1);
                            }
                            pos = after
                                .wrapping_add(rn.trailing_zeros() as u64)
                                .wrapping_add(1);
                            t.line = 0;
                            t.line_lo = i.wrapping_add(pos);
                            t.seg_lo = t.line_lo;
                            t.prev = b' ';
                            if has_splice
                                && splice_tail(d, hit.wrapping_add(1), t.line_lo.wrapping_sub(1), 0)
                                    != 0
                            {
                                i = t.line_lo;
                                next_phase = Phase::LineComment;
                                ret = Step::Go;
                                stop = true;
                                break;
                            }
                            rem = if pos < 64 {
                                m_tok & (!0u64).wrapping_shl(pos as u32)
                            } else {
                                0
                            };
                            continue;
                        }
                        let nl: u64 = find_nl_or_nul(d, i.wrapping_add(64), end);
                        if nl >= end {
                            if t.line < 2 {
                                t.line = 2;
                            }
                            i = end;
                            next_phase = if has_splice {
                                splice_phase(splice_tail(d, hit.wrapping_add(1), end, 0))
                            } else {
                                Phase::LineComment
                            };
                            ret = Step::Go;
                            stop = true;
                            break;
                        }
                        if d[nl as usize] == 0 {
                            return Step::Binary;
                        }
                        if t.line == 3 {
                            t.code = t.code.wrapping_add(1);
                        } else {
                            t.comments = t.comments.wrapping_add(1);
                        }
                        t.line = 0;
                        i = nl.wrapping_add(1);
                        t.line_lo = i;
                        t.seg_lo = i;
                        t.prev = b' ';
                        if has_splice && splice_tail(d, hit.wrapping_add(1), nl, 0) != 0 {
                            next_phase = Phase::LineComment;
                            ret = Step::Go;
                            stop = true;
                            break;
                        }
                        jumped = true;
                        break;
                    }
                    t.line = 3;
                    pos = tz.wrapping_add(1);
                    rem = rem & rem.wrapping_sub(1);
                    continue;
                }
                if b == lx.open {
                    t.line = 3;
                    pos = tz.wrapping_add(1);
                    rem = rem & rem.wrapping_sub(1);
                    continue;
                }
                if b == 39 && has_char && !has_sq {
                    let adv: u64 = if hit.wrapping_add(2) < end
                        && d[hit.wrapping_add(1) as usize] != 92
                        && d[hit.wrapping_add(1) as usize] != 39
                        && d[hit.wrapping_add(1) as usize] != 10
                        && d[hit.wrapping_add(1) as usize] != 0
                        && d[hit.wrapping_add(2) as usize] == 39
                    {
                        3
                    } else if hit.wrapping_add(3) < end
                        && d[hit.wrapping_add(1) as usize] == 92
                        && d[hit.wrapping_add(2) as usize] != 10
                        && d[hit.wrapping_add(2) as usize] != 0
                        && d[hit.wrapping_add(3) as usize] == 39
                    {
                        4
                    } else {
                        0
                    };
                    if adv > 0 {
                        t.line = 3;
                        if tz.wrapping_add(adv) < 64 {
                            pos = tz.wrapping_add(adv);
                            t.seg_lo = i.wrapping_add(pos);
                            rem = m_tok & (!0u64).wrapping_shl(pos as u32);
                            continue;
                        }
                        i = hit.wrapping_add(adv);
                        t.seg_lo = i;
                        jumped = true;
                        break;
                    }
                    i = hit;
                    stop = true;
                    break;
                }
                let mut plain_dq = false;
                let (try_str, esc): (bool, bool) = if b == 34 && has_dq {
                    if has_raw_h
                        && hit > t.seg_lo
                        && (d[hit.wrapping_sub(1) as usize] == 35
                            || d[hit.wrapping_sub(1) as usize] == 114)
                    {
                        let rh_opt = raw_hash_before(
                            d, t.seg_lo, t.line_lo, lx.start, t.prev, hit, raw_kind,
                        );
                        if let Some(nh) = rh_opt {
                            t.line = 3;
                            if nh == 1 {
                                let mut rp: u64 = hit.wrapping_add(1);
                                while rp < end {
                                    let rh: u64 = find_nn1(d, rp, end, 34);
                                    if rh.wrapping_add(1) >= end || d[rh as usize] != 34 {
                                        break;
                                    }
                                    if d[rh.wrapping_add(1) as usize] == 35 {
                                        i = rh.wrapping_add(2);
                                        t.seg_lo = i;
                                        jumped = true;
                                        break;
                                    }
                                    rp = rh.wrapping_add(1);
                                }
                                if jumped {
                                    break;
                                }
                            }
                            i = hit.wrapping_add(1);
                            next_phase = Phase::Str(StrMode::RawHash);
                            next_rh = nh;
                            ret = Step::Go;
                            stop = true;
                            break;
                        }
                    }
                    if has_blood
                        && is_blood_plain_prefix(d, t.seg_lo, t.line_lo, lx.start, t.prev, hit)
                    {
                        plain_dq = true;
                    } else if has_triple
                        && (flags & (F_SWIFT_RAW | F_CPP_RAW)) == 0
                        && hit.wrapping_add(2) < end
                        && d[hit.wrapping_add(1) as usize] == b'"'
                        && d[hit.wrapping_add(2) as usize] == b'"'
                    {
                        t.line = 3;
                        i = hit.wrapping_add(3);
                        next_phase = Phase::Str(StrMode::TripleDouble);
                        ret = Step::Go;
                        stop = true;
                        break;
                    }
                    let ok_dq = plain_dq
                        || ((flags & F_SWIFT_RAW) == 0
                            && ((flags & F_CPP_RAW) == 0
                                || hit <= t.seg_lo
                                || d[hit.wrapping_sub(1) as usize] != b'R')
                            && (!has_triple || hit.wrapping_add(2) < end));
                    (ok_dq, true)
                } else if b == 39 && has_sq {
                    if has_triple
                        && hit.wrapping_add(2) < end
                        && d[hit.wrapping_add(1) as usize] == 39
                        && d[hit.wrapping_add(2) as usize] == 39
                    {
                        t.line = 3;
                        i = hit.wrapping_add(3);
                        next_phase = Phase::Str(StrMode::TripleSingle);
                        ret = Step::Go;
                        stop = true;
                        break;
                    }
                    (!has_triple || hit.wrapping_add(2) < end, sq_esc)
                } else if b == 96 && has_bt {
                    (true, bt_esc)
                } else {
                    (false, false)
                };
                if try_str {
                    t.line = 3;
                    let interp = has_blood && b == b'"' && !plain_dq;
                    let smode: StrMode = if plain_dq {
                        StrMode::DoublePlain
                    } else {
                        str_mode_of_quote(b)
                    };
                    let mut qp: u64 = 0;
                    if tz.wrapping_add(1) < 64 {
                        let mq: u64 = eq_mask64(v0, v1, U8x32::splat(b));
                        let me: u64 = if esc {
                            eq_mask64(v0, v1, U8x32::splat(92))
                        } else {
                            0
                        };
                        let md: u64 = if interp {
                            eq_mask64(v0, v1, U8x32::splat(b'$'))
                        } else {
                            0
                        };
                        let (all_s, mut sp, mut closed, mut hit_nl): (u64, u64, u64, bool) =
                            (mq | me | md | m_nl, tz.wrapping_add(1), 0, false);
                        while sp < 64 {
                            let sm: u64 = all_s & (!0u64).wrapping_shl(sp as u32);
                            if sm == 0 {
                                break;
                            }
                            let stz: u64 = sm.trailing_zeros() as u64;
                            if (mq.wrapping_shr(stz as u32) & 1) != 0 {
                                closed = stz.wrapping_add(1);
                                break;
                            }
                            let nx = i.wrapping_add(stz).wrapping_add(1);
                            if esc
                                && (me.wrapping_shr(stz as u32) & 1) != 0
                                && nx < end
                                && is_inline_esc(d[nx as usize])
                            {
                                if stz < 63 {
                                    sp = stz.wrapping_add(2);
                                    continue;
                                }
                                qp = i.wrapping_add(65);
                                break;
                            }
                            if interp && (md.wrapping_shr(stz as u32) & 1) != 0 && nx < end {
                                let nb = d[nx as usize];
                                if nb == b'$' {
                                    if stz < 63 {
                                        sp = stz.wrapping_add(2);
                                        continue;
                                    }
                                    qp = i.wrapping_add(65);
                                    break;
                                }
                                if nb == b'{' {
                                    // Skip flat, single-line, literal-free `${...}` holes inline.
                                    let tail_from = if stz.wrapping_add(2) < 64 {
                                        let mrc = eq_mask64(v0, v1, U8x32::splat(b'}'));
                                        let mlc = eq_mask64(v0, v1, U8x32::splat(b'{'));
                                        let hm = (mrc | mlc | m_tok | m_nl)
                                            .wrapping_shr(stz.wrapping_add(2) as u32);
                                        if hm != 0 {
                                            let htz = stz
                                                .wrapping_add(2)
                                                .wrapping_add(hm.trailing_zeros() as u64);
                                            if (mrc.wrapping_shr(htz as u32) & 1) != 0 {
                                                sp = htz.wrapping_add(1);
                                                continue;
                                            }
                                            end
                                        } else {
                                            i.wrapping_add(64)
                                        }
                                    } else {
                                        nx.wrapping_add(1)
                                    };
                                    if tail_from < end {
                                        let he =
                                            find_nn4(d, tail_from, end, b'"', b'\'', b'{', b'}');
                                        if he < end && d[he as usize] == b'}' {
                                            qp = he.wrapping_add(1);
                                            break;
                                        }
                                    }
                                } else if nb != 0 {
                                    sp = stz.wrapping_add(1);
                                    continue;
                                }
                            }
                            qp = i.wrapping_add(stz);
                            hit_nl = true;
                            break;
                        }
                        if closed > 0 {
                            pos = closed;
                            t.seg_lo = i.wrapping_add(pos);
                            rem = if pos < 64 {
                                m_tok & (!0u64).wrapping_shl(pos as u32)
                            } else {
                                0
                            };
                            continue;
                        }
                        if hit_nl {
                            i = qp;
                            next_phase = Phase::Str(smode);
                            ret = Step::Go;
                            stop = true;
                            break;
                        }
                    }
                    if qp == 0 {
                        qp = i.wrapping_add(64);
                    }
                    let mut qclosed: bool = false;
                    while qp < end {
                        let qh = if !esc {
                            find_nn1(d, qp, end, b)
                        } else if interp {
                            find_nn3(d, qp, end, b, b'\\', b'$')
                        } else {
                            find_nn2(d, qp, end, b, b'\\')
                        };
                        if qh >= end {
                            qp = end;
                            break;
                        }
                        let qb: u8 = d[qh as usize];
                        if qb == b {
                            i = qh.wrapping_add(1);
                            t.seg_lo = i;
                            qclosed = true;
                            break;
                        }
                        if qb == 0 {
                            return Step::Binary;
                        }
                        if esc
                            && qb == 92
                            && qh.wrapping_add(1) < end
                            && is_inline_esc(d[qh.wrapping_add(1) as usize])
                        {
                            qp = qh.wrapping_add(2);
                            continue;
                        }
                        if interp && qb == b'$' && qh.wrapping_add(1) < end {
                            let nb = d[qh.wrapping_add(1) as usize];
                            if nb == b'$' {
                                qp = qh.wrapping_add(2);
                                continue;
                            }
                            if nb == b'{' {
                                let he =
                                    find_nn4(d, qh.wrapping_add(2), end, b'"', b'\'', b'{', b'}');
                                if he < end && d[he as usize] == b'}' {
                                    qp = he.wrapping_add(1);
                                    continue;
                                }
                            } else if nb != 0 {
                                qp = qh.wrapping_add(1);
                                continue;
                            }
                        }
                        qp = qh;
                        break;
                    }
                    if qclosed {
                        jumped = true;
                        break;
                    }
                    i = qp;
                    next_phase = Phase::Str(smode);
                    ret = Step::Go;
                    stop = true;
                    break;
                }
                i = hit;
                stop = true;
                break;
            }
            if stop {
                break;
            }
            if !jumped {
                if pos < 64 {
                    t.slice_span(i, pos, 64u64.wrapping_sub(pos), m_nl, m_nws, false, true);
                }
                i = i.wrapping_add(64);
            }
        }
        self.i = i;
        self.line_lo = t.line_lo;
        self.seg_lo = t.seg_lo;
        self.prev = t.prev;
        self.code = t.code;
        self.comments = t.comments;
        self.blanks = t.blanks;
        self.line = u8_to_line(t.line);
        if matches!(ret, Step::Go) {
            self.phase = next_phase;
            self.raw_hashes = next_rh;
        }
        ret
    }
}

impl Cursor {
    /// Single-pass `Phase.Code` scanner for HTML/XML (`BlockStyle.Html` + `MARKUP_LIT`).
    /// Handles `Text`, `Tag`, single-block `<!-- ... -->`, and single-block attributes in 64-byte SIMD blocks.
    pub(crate) fn scan_markup_fast(&mut self, d: &[u8], lx: Lexer) -> Step {
        assert!(lx.end <= d.len() as u64);
        let (end, partial, mut i): (u64, bool, u64) = (lx.end, lx.partial, self.i);
        let (vtok, vws) = (U8x32::from_array(TOK_MARKUP), U8x32::from_array(WS_LUT));
        let (v0f, vn, vz, vlt) = (
            U8x32::splat(15),
            U8x32::splat(10),
            U8x32::splat(0),
            U8x32::splat(60),
        );
        while i < end {
            if (matches!(self.markup, MarkupState::Text) || matches!(self.markup, MarkupState::Tag))
                && end >= 64
                && i <= end.wrapping_sub(64)
            {
                let (lim, mut t, mut in_tag, mut moved) = (
                    end.wrapping_sub(64),
                    Tallies::of(*self),
                    matches!(self.markup, MarkupState::Tag),
                    false,
                );
                while i <= lim {
                    let (v0, v1) = (
                        U8x32::load(d, i as usize),
                        U8x32::load(d, i.wrapping_add(32) as usize),
                    );
                    let (lo0, lo1) = (v0 & v0f, v1 & v0f);
                    let (t0, t1) = (vtok.swizzle(lo0).eq(v0), vtok.swizzle(lo1).eq(v1));
                    let m_nl: u64 = eq_mask64(v0, v1, vn);
                    if !(t0 | t1).any() {
                        t.span(i, 64, m_nl, nws_lut64(v0, v1, lo0, lo1, vws), false, true);
                        i = i.wrapping_add(64);
                        moved = true;
                        continue;
                    }
                    if (v0.eq(vz) | v1.eq(vz)).any() {
                        return Step::Binary;
                    }
                    let m_lt: u64 = eq_mask64(v0, v1, vlt);
                    let m_tag: u64 =
                        (t0.bitmask() as u64 | ((t1.bitmask() as u64) << 32u64)) & (!m_lt);
                    let (m_nws, mut pos, mut bail): (u64, u64, bool) =
                        (nws_lut64(v0, v1, lo0, lo1, vws), 0, false);
                    while pos < 64 {
                        let rem: u64 =
                            (if in_tag { m_tag } else { m_lt }) & (!0u64).wrapping_shl(pos as u32);
                        if rem == 0 {
                            break;
                        }
                        let tz: u64 = rem.trailing_zeros() as u64;
                        if tz > pos {
                            t.slice_span(i, pos, tz.wrapping_sub(pos), m_nl, m_nws, false, true);
                        }
                        let hit: u64 = i.wrapping_add(tz);
                        if !in_tag {
                            if tz.wrapping_add(1) >= 64 {
                                i = hit;
                                bail = true;
                                break;
                            }
                            let nb: u8 = d[hit.wrapping_add(1) as usize];
                            if nb == 33 {
                                if tz.wrapping_add(6) < 64
                                    && d[hit.wrapping_add(2) as usize] == 45
                                    && d[hit.wrapping_add(3) as usize] == 45
                                {
                                    let mut mgt: u64 = eq_mask64(v0, v1, U8x32::splat(62))
                                        & (!0u64).wrapping_shl(tz.wrapping_add(6) as u32);
                                    let mut ce: u64 = 0;
                                    while mgt != 0 {
                                        let gt: u64 = mgt.trailing_zeros() as u64;
                                        if d[i.wrapping_add(gt).wrapping_sub(1) as usize] == 45
                                            && d[i.wrapping_add(gt).wrapping_sub(2) as usize] == 45
                                        {
                                            ce = gt;
                                            break;
                                        }
                                        mgt = mgt & mgt.wrapping_sub(1);
                                    }
                                    if ce > 0 {
                                        if t.line < 2 {
                                            t.line = 2;
                                        }
                                        if ce > tz.wrapping_add(6) {
                                            t.slice_span(
                                                i,
                                                tz.wrapping_add(4),
                                                ce.wrapping_sub(tz.wrapping_add(4)),
                                                m_nl,
                                                m_nws,
                                                true,
                                                true,
                                            );
                                        }
                                        pos = ce.wrapping_add(1);
                                        continue;
                                    }
                                }
                                i = hit;
                                bail = true;
                                break;
                            }
                            if (nb | 32) == 115
                                && (tz.wrapping_add(3) >= 64
                                    || (((d[hit.wrapping_add(2) as usize] | 32) == 99
                                        && (d[hit.wrapping_add(3) as usize] | 32) == 114)
                                        || ((d[hit.wrapping_add(2) as usize] | 32) == 116
                                            && (d[hit.wrapping_add(3) as usize] | 32) == 121)))
                            {
                                i = hit;
                                bail = true;
                                break;
                            }
                            if is_ascii_alpha(nb) || nb == 47 || nb == 63 {
                                in_tag = true;
                            }
                            t.line = 3;
                            pos = tz.wrapping_add(1);
                        } else {
                            let b: u8 = d[hit as usize];
                            if b == 62 {
                                in_tag = false;
                                t.line = 3;
                                pos = tz.wrapping_add(1);
                                continue;
                            }
                            if tz == 0 {
                                i = hit;
                                bail = true;
                                break;
                            }
                            if !is_markup_quote_sep(byte_before(
                                d, hit, t.line_lo, lx.start, t.prev,
                            )) {
                                t.line = 3;
                                pos = tz.wrapping_add(1);
                                continue;
                            }
                            let qrem: u64 = if tz.wrapping_add(1) < 64 {
                                (eq_mask64(v0, v1, U8x32::splat(b)) | m_nl)
                                    & (!0u64).wrapping_shl(tz.wrapping_add(1) as u32)
                            } else {
                                0
                            };
                            if qrem != 0 {
                                let qt: u64 = qrem.trailing_zeros() as u64;
                                if (m_nl.wrapping_shr(qt as u32) & 1) == 0 {
                                    t.line = 3;
                                    pos = qt.wrapping_add(1);
                                    continue;
                                }
                            }
                            i = hit;
                            bail = true;
                            break;
                        }
                    }
                    moved = true;
                    if bail {
                        break;
                    }
                    if pos < 64 {
                        t.slice_span(i, pos, 64u64.wrapping_sub(pos), m_nl, m_nws, false, true);
                    }
                    i = i.wrapping_add(64);
                }
                if moved {
                    self.code = t.code;
                    self.comments = t.comments;
                    self.blanks = t.blanks;
                    self.line = u8_to_line(t.line);
                    self.markup = if in_tag {
                        MarkupState::Tag
                    } else {
                        MarkupState::Text
                    };
                    self.line_lo = t.line_lo;
                    self.prev = t.prev;
                    self.seg_lo = i;
                    if i >= end {
                        break;
                    }
                }
            }
            if !is_in_tag(self.markup) {
                let hit: u64 = find_nn1(d, i, end, 60);
                if hit > i {
                    if !matches!(self.line, LineKind::Code) && has_non_ws(d, i, hit) {
                        self.line = LineKind::Code;
                    } else if matches!(self.line, LineKind::Start) {
                        self.line = LineKind::Blank;
                    }
                }
                if hit >= end {
                    self.i = end;
                    return Step::Stop;
                }
                let b: u8 = d[hit as usize];
                if b == 10 {
                    self.newline(hit);
                    i = hit.wrapping_add(1);
                    continue;
                }
                if b == 0 {
                    return Step::Binary;
                }
                if hit.wrapping_add(1) >= end {
                    if partial {
                        self.i = hit;
                        return Step::Stop;
                    }
                    self.line = LineKind::Code;
                    i = end;
                    break;
                }
                let nb: u8 = d[hit.wrapping_add(1) as usize];
                if matches!(self.markup, MarkupState::Text) {
                    if nb == 33 {
                        if partial
                            && hit.wrapping_add(4) > end
                            && (hit.wrapping_add(2) >= end || d[hit.wrapping_add(2) as usize] == 45)
                        {
                            self.i = hit;
                            return Step::Stop;
                        }
                        if hit.wrapping_add(3) < end
                            && d[hit.wrapping_add(2) as usize] == 45
                            && d[hit.wrapping_add(3) as usize] == 45
                        {
                            self.line = mark_comment(self.line);
                            let cp: u64 = hit.wrapping_add(4);
                            let mut ch: u64 = find_nn1(d, cp, end, 45);
                            while ch.wrapping_add(2) < end && d[ch as usize] == 45 {
                                if d[ch.wrapping_add(1) as usize] == 45
                                    && d[ch.wrapping_add(2) as usize] == 62
                                {
                                    break;
                                }
                                ch = find_nn1(d, ch.wrapping_add(1), end, 45);
                            }
                            if ch.wrapping_add(2) < end
                                && d[ch as usize] == 45
                                && d[ch.wrapping_add(1) as usize] == 45
                                && d[ch.wrapping_add(2) as usize] == 62
                            {
                                i = ch.wrapping_add(3);
                                self.seg_lo = i;
                                continue;
                            }
                            self.phase = Phase::Block(1);
                            self.i = cp;
                            return Step::Go;
                        }
                        if hit.wrapping_add(2) >= end && partial {
                            self.i = hit;
                            return Step::Stop;
                        }
                        if has_flag(lx.spec, F_CDATA)
                            && hit.wrapping_add(2) < end
                            && d[hit.wrapping_add(2) as usize] == b'['
                        {
                            self.i = hit;
                            return Step::Pass;
                        }
                    } else if (nb | 32) == 115 {
                        match match_raw_tag(d, hit.wrapping_add(1), end) {
                            RawTagMatch::NeedMore => {
                                if partial {
                                    self.i = hit;
                                    return Step::Stop;
                                }
                            }
                            RawTagMatch::Script => {
                                self.markup = MarkupState::OpenScript;
                                self.line = LineKind::Code;
                                i = hit.wrapping_add(7);
                                continue;
                            }
                            RawTagMatch::Style => {
                                self.markup = MarkupState::OpenStyle;
                                self.line = LineKind::Code;
                                i = hit.wrapping_add(6);
                                continue;
                            }
                            RawTagMatch::NoMatch => {}
                        }
                    }
                    if is_markup_tag_start(d, hit.wrapping_add(1), end) {
                        self.markup = MarkupState::Tag;
                    }
                    self.line = LineKind::Code;
                    i = hit.wrapping_add(1);
                } else {
                    if nb == b'!'
                        && has_flag(lx.spec, F_CDATA)
                        && (hit.wrapping_add(2) >= end
                            || d[hit.wrapping_add(2) as usize] == b'['
                            || d[hit.wrapping_add(2) as usize] == b'-')
                    {
                        self.i = hit;
                        return Step::Pass;
                    }
                    if nb == 47 {
                        let name: &[u8] = if matches!(self.markup, MarkupState::RawScript) {
                            &b"script"[..]
                        } else {
                            &b"style"[..]
                        };
                        match match_tag_name(d, hit.wrapping_add(2), end, name) {
                            PrefixMatch::NeedMore => {
                                if partial {
                                    self.i = hit;
                                    return Step::Stop;
                                }
                            }
                            PrefixMatch::Matched => {
                                self.markup = MarkupState::Tag;
                                self.line = LineKind::Code;
                                i = hit.wrapping_add(2).wrapping_add(name.len() as u64);
                                continue;
                            }
                            PrefixMatch::NoMatch => {}
                        }
                    }
                    self.line = LineKind::Code;
                    i = hit.wrapping_add(1);
                }
            } else {
                let mut p: u64 = i;
                let mut saw_nws: bool = matches!(self.line, LineKind::Code);
                let mut saw_any: bool = !matches!(self.line, LineKind::Start);
                while p < end {
                    let b: u8 = d[p as usize];
                    if b == 62 {
                        let prev_b: u8 = if p > self.line_lo {
                            d[p.wrapping_sub(1) as usize]
                        } else if p == lx.start {
                            self.prev
                        } else {
                            32
                        };
                        self.markup = if prev_b == 47 {
                            MarkupState::Text
                        } else {
                            match self.markup {
                                MarkupState::OpenScript => MarkupState::RawScript,
                                MarkupState::OpenStyle => MarkupState::RawStyle,
                                _ => MarkupState::Text,
                            }
                        };
                        self.line = LineKind::Code;
                        p = p.wrapping_add(1);
                        break;
                    }
                    if b == 34 || b == 39 {
                        let prev_b: u8 = if p > self.line_lo {
                            d[p.wrapping_sub(1) as usize]
                        } else if p == lx.start {
                            self.prev
                        } else {
                            32
                        };
                        self.line = LineKind::Code;
                        saw_nws = true;
                        if is_markup_quote_sep(prev_b) {
                            let mut q: u64 = p.wrapping_add(1);
                            while q < end {
                                let qb: u8 = d[q as usize];
                                if qb == b {
                                    break;
                                }
                                if qb == 10 || qb == 0 {
                                    break;
                                }
                                q = q.wrapping_add(1);
                            }
                            if q < end && d[q as usize] == b {
                                p = q.wrapping_add(1);
                                self.seg_lo = p;
                                continue;
                            }
                            if q < end && d[q as usize] == 0 {
                                return Step::Binary;
                            }
                            self.phase = Phase::Str(if b == 34 {
                                StrMode::Double
                            } else {
                                StrMode::Single
                            });
                            self.i = q;
                            return Step::Go;
                        }
                        p = p.wrapping_add(1);
                        continue;
                    }
                    if b == 10 {
                        if saw_nws {
                            self.line = LineKind::Code;
                        } else if matches!(self.line, LineKind::Start) {
                            self.line = LineKind::Blank;
                        }
                        self.newline(p);
                        saw_nws = false;
                        saw_any = false;
                        p = p.wrapping_add(1);
                        continue;
                    }
                    if b == 0 {
                        return Step::Binary;
                    }
                    saw_any = true;
                    if !saw_nws && !is_ws(b) {
                        saw_nws = true;
                        self.line = LineKind::Code;
                    }
                    p = p.wrapping_add(1);
                }
                if p >= end {
                    if saw_nws {
                        self.line = LineKind::Code;
                    } else if saw_any && matches!(self.line, LineKind::Start) {
                        self.line = LineKind::Blank;
                    }
                    self.i = end;
                    return Step::Stop;
                }
                i = p;
            }
        }
        self.i = end;
        Step::Stop
    }
}

/// Scans `d[start..end]` and returns the bytes consumed, or `None` when a NUL (`\x00`) byte marks
/// the file binary. On `ChunkEnd.Partial`, stops before any split multi-byte delimiter.
pub(crate) fn scan_chunk(
    d: &[u8],
    start: u64,
    end: u64,
    spec: LangSpec,
    st: &mut ScanState,
    c: &mut Counts,
    mode: ChunkEnd,
) -> Option<u64> {
    assert!(start <= end && end <= d.len() as u64);
    let lx: Lexer = Lexer::of(spec, start, end, mode);
    let mut k: Cursor = Cursor {
        i: start,
        line_lo: start,
        seg_lo: start,
        phase: st.phase,
        raw_hashes: st.raw_hashes,
        line: st.line,
        prev: st.prev,
        markup: st.markup,
        yaml_node: st.yaml_node,
        code: 0,
        comments: 0,
        blanks: 0,
    };
    let is_js_re: bool = has_flag(spec, F_JS_REGEX);
    let is_blood_str = has_flag(spec, F_BLOOD_STR);
    let is_nix_str = has_flag(spec, F_NIX_STR);
    let is_ruby = has_flag(spec, F_RUBY_DOC);
    let is_plain = lx.is_plain();
    let is_yaml_fast: bool = has_flag(spec, F_QUOTE_YAML);
    let is_fast_code: bool = !is_plain
        && !is_yaml_fast
        && !is_js_re
        && !is_nix_str
        && !is_ruby
        && !matches!(lx.stops, Stops::Markup)
        && !matches!(lx.stops, Stops::Lua);
    let is_markup_fast: bool = matches!(lx.stops, Stops::Markup)
        && matches!(spec.block, BlockStyle::Html)
        && has_flag(spec, F_DQ)
        && has_flag(spec, F_SQ)
        && has_flag(spec, F_DQ_RAW)
        && has_flag(spec, F_SQ_RAW);
    let code_fast_end: u64 =
        if is_fast_code && lx.partial && has_flag(spec, F_RAW_H | F_SWIFT_RAW | F_CPP_RAW) {
            partial_prefix_cut(d, start, end, spec)
        } else {
            end
        };
    let (vtok, ex_b) = if is_fast_code && start.wrapping_add(64) <= code_fast_end {
        build_tok_lut(lx.stops, lx.lead, lx.open)
    } else {
        (U8x32::splat(0), 0)
    };
    let blk_slash: bool = matches!(spec.block, BlockStyle::SlashStar);
    let blk_nest: bool = has_flag(spec, F_NEST);
    let is_line_splice = has_flag(spec, F_LINE_SPLICE);
    while k.i < end {
        let phase: Phase = k.phase;
        let step: Step = if matches!(phase, Phase::Code) {
            if is_blood_str && has_blood_hole(*st) {
                k.in_blood_hole(d, lx, st)
            } else if is_plain && k.i.wrapping_add(64) <= end {
                k.scan_plain_fast(d, end)
            } else {
                let fs: Step = if is_fast_code && k.i.wrapping_add(64) <= code_fast_end {
                    k.scan_code_fast(d, lx, code_fast_end, vtok, ex_b)
                } else if is_js_re {
                    k.scan_js_entry(d, lx, st)
                } else if is_yaml_fast {
                    k.scan_yaml_fast(d, lx, st)
                } else if is_markup_fast && !is_in_cdata(k.markup) && !is_in_raw_comment(k.markup) {
                    k.scan_markup_fast(d, lx)
                } else {
                    Step::Pass
                };
                if matches!(fs, Step::Pass) && k.i < end {
                    let s: Step = if matches!(k.line, LineKind::Start) {
                        if is_nix_str {
                            st.ident_len = NIX_TOK_NONE;
                        } else if is_ruby {
                            st.ident_len = RB_ALLOW;
                        }
                        k.line_start(d, lx)
                    } else {
                        Step::Pass
                    };
                    if matches!(s, Step::Pass) {
                        k.in_code(d, lx, st)
                    } else {
                        s
                    }
                } else {
                    fs
                }
            }
        } else if let Phase::Str(smode) = phase {
            if matches!(smode, StrMode::NixIndent) {
                k.in_nix_indent(d, lx, st)
            } else {
                k.in_string(d, lx, smode, st)
            }
        } else if matches!(phase, Phase::RubyDoc) {
            k.in_ruby_doc(d, lx)
        } else if let Phase::Block(depth) = phase {
            if blk_slash && k.i.wrapping_add(64) <= end {
                let bs: Step = k.scan_block_fast(d, end, blk_nest, depth);
                if matches!(bs, Step::Pass) && k.i < end {
                    match k.phase {
                        Phase::Block(nd) => k.in_block(d, lx, nd),
                        _ => Step::Go,
                    }
                } else {
                    bs
                }
            } else {
                k.in_block(d, lx, depth)
            }
        } else if let Phase::Regex(in_class) = phase {
            k.in_regex(d, lx, in_class)
        } else if let Phase::RegexEsc(in_class) = phase {
            k.after_regex_escape(d, in_class)
        } else if let Phase::StrEscaped(smode) = phase {
            k.after_escape(d, smode)
        } else if let Phase::StrEscCr(smode) = phase {
            k.phase = Phase::Str(smode);
            if d[k.i as usize] == 10 {
                {
                    let nl = k.i;
                    k.newline(nl)
                };
            }
            Step::Go
        } else if matches!(phase, Phase::YamlSqClose) {
            if d[k.i as usize] == 39 {
                k.phase = Phase::Str(StrMode::Single);
                k.line = LineKind::Code;
                k.i = k.i.wrapping_add(1);
            } else {
                k.phase = Phase::Code;
                k.yaml_node = YamlNode::Closed;
                k.seg_lo = k.i;
            }
            Step::Go
        } else if is_line_splice {
            let prev: u8 = match phase {
                Phase::LineCommentEsc => 1,
                Phase::LineCommentEscCr => 2,
                _ => 0,
            };
            {
                let from = k.i;
                k.close_spliced_comment(d, from, end, prev)
            }
        } else {
            {
                let nl = find_nl_or_nul(d, k.i, end);
                k.close_line(d, end, nl, Phase::LineComment)
            }
        };
        if matches!(step, Step::Binary) {
            return None;
        }
        if matches!(step, Step::Stop) {
            break;
        }
    }
    if lx.partial {
        if has_flag(spec, F_SQ_JS_KW) {
            if !matches!(k.phase, Phase::Code) || matches!(k.line, LineKind::Start) {
                st.ident_len = 0;
            } else if k.i > start {
                save_ident_tail(d, start, k.line_lo, k.i, st);
            }
        } else if is_nix_str {
            if !matches!(k.phase, Phase::Code) || matches!(k.line, LineKind::Start) {
                st.ident_len = NIX_TOK_NONE;
            } else if k.i > k.seg_lo {
                st.ident_len = nix_ident_after(d, k.seg_lo, k.i, st.ident_len);
            }
        } else if is_ruby && matches!(k.phase, Phase::Code) {
            if matches!(k.line, LineKind::Start) {
                st.ident_len = RB_ALLOW;
            } else if k.i > k.seg_lo {
                ruby_tok_advance(d, k.seg_lo, k.i, st);
            }
        }
        if !matches!(k.line, LineKind::Start) && k.i > start {
            k.prev = d[k.i.wrapping_sub(1) as usize];
        }
    } else {
        st.ident_len = 0;
        if is_js_re || is_yaml_fast || is_blood_str || is_nix_str {
            st.aux = ScanAux::None;
        }
        if !matches!(k.line, LineKind::Start) {
            k.tally();
            k.phase = Phase::Code;
            k.prev = b' ';
        }
        k.markup = MarkupState::Text;
        k.yaml_node = YamlNode::LineStart;
    }
    st.phase = k.phase;
    st.raw_hashes = k.raw_hashes;
    st.line = k.line;
    st.prev = k.prev;
    st.markup = k.markup;
    st.yaml_node = k.yaml_node;
    c.lines = c
        .lines
        .wrapping_add(k.code)
        .wrapping_add(k.comments)
        .wrapping_add(k.blanks);
    c.code = c.code.wrapping_add(k.code);
    c.comments = c.comments.wrapping_add(k.comments);
    c.blanks = c.blanks.wrapping_add(k.blanks);
    Some(k.i)
}

#[inline]
pub(crate) fn bom_len(d: &[u8]) -> u64 {
    if d.len() >= 3 && d[0] == 0xef && d[1] == 0xbb && d[2] == 0xbf {
        3
    } else {
        0
    }
}

/// Whether any line in `d[from..end]` contains a `/` outside `//` and `/*` (preserving `/**//`
/// where `*/` immediately precedes a regex opener) followed later on the same line by `"`, `'`,
/// `` ` ``, or `/*`. When `false`, JS/TS regex lexing cannot alter line counts or cross-line phase.
pub(crate) fn has_risky_js_slash(d: &[u8], from: u64, end: u64) -> bool {
    assert!(from <= end && end <= d.len() as u64);
    let mut i: u64 = rt::bytes::find_byte(d, from, end, 47);
    while i < end {
        let prev_sl: bool = i > from && d[i.wrapping_sub(1) as usize] == 47;
        let prev2_st: bool = i > from.wrapping_add(1) && d[i.wrapping_sub(2) as usize] == 42;
        let next_b: u8 = if i.wrapping_add(1) < end {
            d[i.wrapping_add(1) as usize]
        } else {
            0
        };
        if next_b != 47 && next_b != 42 && (!prev_sl || prev2_st) {
            let mut p: u64 = i.wrapping_add(1);
            while p < end {
                let h: u64 = find_nn4(d, p, end, 34, 39, 96, 47);
                if h >= end {
                    return false;
                }
                let hb: u8 = d[h as usize];
                if hb == 10 {
                    i = rt::bytes::find_byte(d, h.wrapping_add(1), end, 47);
                    break;
                }
                if hb == 0 {
                    p = h.wrapping_add(1);
                    continue;
                }
                if hb != 47 || (h.wrapping_add(1) < end && d[h.wrapping_add(1) as usize] == 42) {
                    return true;
                }
                p = h.wrapping_add(1);
            }
            if p >= end {
                return false;
            }
        } else {
            i = rt::bytes::find_byte(d, i.wrapping_add(1), end, 47);
        }
    }
    false
}

/// Whether `d[from..end]` contains `` ` `` followed later by `${` (keeps `F_JS_REGEX` enabled).
pub(crate) fn has_js_template_expr(d: &[u8], from: u64, end: u64) -> bool {
    assert!(from <= end && end <= d.len() as u64);
    let bt = rt::bytes::find_byte(d, from, end, 96);
    bt < end && end - bt > 2 && rt::bytes::find(d, bt + 1, end, b"${") < end
}

/// Counts an in-memory slice; returns `None` when a NUL byte marks it binary.
pub fn count_bytes(d: &[u8], spec: LangSpec) -> Option<Counts> {
    let mut c: Counts = Counts {
        files: 1,
        lines: 0,
        blanks: 0,
        comments: 0,
        code: 0,
        bytes: d.len() as u64,
    };
    let start: u64 = bom_len(d);
    if start >= d.len() as u64 {
        return Some(c);
    }
    let drop_js = has_flag(spec, F_JS_REGEX)
        && !has_risky_js_slash(d, start, d.len() as u64)
        && !has_js_template_expr(d, start, d.len() as u64);
    let eff: LangSpec = if drop_js {
        LangSpec {
            line: spec.line,
            block: spec.block,
            flags: spec.flags & (!F_JS_REGEX),
        }
    } else {
        spec
    };
    let mut st: ScanState = scan_state_init();
    if matches!(
        scan_chunk(
            d,
            start,
            d.len() as u64,
            eff,
            &mut st,
            &mut c,
            ChunkEnd::Eof
        ),
        None
    ) {
        return None;
    }
    Some(c)
}

pub(crate) fn step_stream_buf(
    buf: &mut Bytes,
    spec: LangSpec,
    st: &mut ScanState,
    c: &mut Counts,
) -> bool {
    let consumed: Option<u64> = {
        let d = &*buf;
        let tail_lo: u64 = if d.len() > 4096 {
            d.len() as u64 - 4096
        } else {
            0
        };
        let nl: u64 = match rt::bytes::rfind_byte(&d[tail_lo as usize..d.len()], 10) {
            Some(value) => tail_lo + value,
            None => d.len() as u64,
        };
        if nl < d.len() as u64 {
            let saved: ScanState = *st;
            match scan_chunk(d, 0, nl + 1, spec, st, c, ChunkEnd::Partial) {
                Some(value) => {
                    if value == 0 && nl + 1 < d.len() as u64 {
                        // Scanning only through the last LF stalled on lookahead while more bytes are
                        // already buffered; restore state and scan the full buffer instead of stalling.
                        *st = saved;
                        scan_chunk(d, 0, d.len() as u64, spec, st, c, ChunkEnd::Partial)
                    } else {
                        Some(value)
                    }
                }
                None => None,
            }
        } else if d.len() as u64 >= READ_CHUNK {
            scan_chunk(d, 0, d.len() as u64, spec, st, c, ChunkEnd::Partial)
        } else {
            Some(0)
        }
    };
    let n: u64 = match consumed {
        Some(value) => value,
        None => return false,
    };
    if n > 0 {
        buf.drain(..n as usize);
    }
    true
}

pub(crate) fn finish_stream_buf(
    buf: &Bytes,
    spec: LangSpec,
    st: &mut ScanState,
    c: &mut Counts,
) -> Option<Counts> {
    if !buf.is_empty() || !matches!(st.line, LineKind::Start) {
        if matches!(
            scan_chunk(buf, 0, buf.len() as u64, spec, st, c, ChunkEnd::Eof),
            None
        ) {
            return None;
        }
    }
    Some(*c)
}

/// Streams lossless `OsPath` `path` through reusable `buf` (256 KiB); returns `None` for binary (`\x00`) files.
pub fn count_file(
    path: &OsPath,
    spec: LangSpec,
    buf: &mut Bytes,
) -> Result<Option<Counts>, IoError> {
    let fd = rt::sys::fs::open_os(path, OpenHow::Read)?;
    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
    buf.clear();
    let first: u64 = rt::sys::fs::read_some(fd, buf)?;
    if first == 0 {
        return Ok(Some(Counts {
            files: 1,
            lines: 0,
            blanks: 0,
            comments: 0,
            code: 0,
            bytes: 0,
        }));
    }
    if first < READ_CHUNK && rt::sys::fs::read_some(fd, buf)? == 0 {
        return Ok(count_bytes(buf, spec));
    }
    let mut c: Counts = Counts {
        files: 1,
        lines: 0,
        blanks: 0,
        comments: 0,
        code: 0,
        bytes: buf.len() as u64,
    };
    while buf.len() < 3 {
        let got: u64 = rt::sys::fs::read_some(fd, buf)?;
        if got == 0 {
            break;
        }
        c.bytes = c.bytes + got;
    }
    let bl: u64 = bom_len(buf);
    if bl > 0 {
        buf.drain(..bl as usize);
    }
    let mut st: ScanState = scan_state_init();
    loop {
        if !step_stream_buf(buf, spec, &mut st, &mut c) {
            return Ok(None);
        }
        let got: u64 = rt::sys::fs::read_some(fd, buf)?;
        if got == 0 {
            break;
        }
        c.bytes = c.bytes + got;
    }
    Ok(finish_stream_buf(buf, spec, &mut st, &mut c))
}

/// Streams open `fd` through reusable `buf` (256 KiB). When `known_eof_size > 0` comes from a
/// regular file on a local filesystem where a short read proves EOF, avoids the trailing `read -> 0`
/// probe once the opening read returns `known_eof_size` (`< READ_CHUNK`).
pub(crate) fn count_fd_sized(
    fd: Fd,
    spec: LangSpec,
    buf: &mut Bytes,
    known_eof_size: i64,
) -> Result<Option<Counts>, Errno> {
    if (buf.capacity() as u64) < READ_CHUNK {
        *buf = Bytes::with_capacity(READ_CHUNK as usize);
    } else {
        buf.clear();
    }
    let first: u64 = rt::bytes::bytes_::read_from_fd(buf, fd, READ_CHUNK)?;
    if first == 0 {
        return Ok(count_bytes(b"", spec));
    }
    if first < READ_CHUNK {
        if known_eof_size > 0 && first == known_eof_size as u64 {
            return Ok(count_bytes(buf, spec));
        }
        if rt::bytes::bytes_::read_from_fd(buf, fd, READ_CHUNK - first)? == 0 {
            return Ok(count_bytes(buf, spec));
        }
    }
    count_fd_from_head(fd, spec, buf)
}

/// Streams open `fd` through reusable `buf` (256 KiB); returns `None` for binary (`\x00`) files.
pub fn count_fd(fd: Fd, spec: LangSpec, buf: &mut Bytes) -> Result<Option<Counts>, Errno> {
    count_fd_sized(fd, spec, buf, -1)
}

/// Continues streaming `fd` after its opening bytes are already loaded in `buf`.
pub fn count_fd_from_head(
    fd: Fd,
    spec: LangSpec,
    buf: &mut Bytes,
) -> Result<Option<Counts>, Errno> {
    let mut c: Counts = Counts {
        files: 1,
        lines: 0,
        blanks: 0,
        comments: 0,
        code: 0,
        bytes: buf.len() as u64,
    };
    while buf.len() < 3 {
        let got: u64 = rt::bytes::bytes_::read_from_fd(buf, fd, READ_CHUNK)?;
        if got == 0 {
            break;
        }
        c.bytes = c.bytes + got;
    }
    let bl: u64 = bom_len(buf);
    if bl > 0 {
        buf.drain(..bl as usize);
    }
    let mut st: ScanState = scan_state_init();
    loop {
        if !step_stream_buf(buf, spec, &mut st, &mut c) {
            return Ok(None);
        }
        let got: u64 = rt::bytes::bytes_::read_from_fd(buf, fd, READ_CHUNK)?;
        if got == 0 {
            break;
        }
        c.bytes = c.bytes + got;
    }
    Ok(finish_stream_buf(buf, spec, &mut st, &mut c))
}
