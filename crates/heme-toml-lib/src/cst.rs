//! `pkg/toml/cst.blood`.
use crate::*;

/// A half-open byte range `[start, end)` in the original source bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: u64,
    pub end: u64,
}
impl rt::deep::Hollow for Span {
    #[inline]
    fn hollow() -> Span {
        Span {
            start: rt::deep::Hollow::hollow(),
            end: rt::deep::Hollow::hollow(),
        }
    }
}
rt::shown_piece!(Span);
impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Span {{ start: {}, end: {} }}", self.start, self.end)
    }
}

impl Span {
    #[inline]
    pub fn len(self) -> u64 {
        if self.end >= self.start {
            self.end - self.start
        } else {
            0
        }
    }
}

impl Span {
    #[inline]
    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }
}

/// One key segment in a dotted key or header, storing both its exact source span and decoded name.
#[derive(Clone, Debug)]
pub struct KeySegment {
    pub span: Span,
    pub name: Str,
}

/// One component of a section's resolved semantic address. Plain tables have `aot_index: .None`;
/// each `[[array_of_tables]]` instance carries its zero-based logical index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddrPart {
    pub key: Str,
    pub aot_index: Option<u64>,
}
rt::shown_piece!(AddrPart);
impl std::fmt::Display for AddrPart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "AddrPart {{ key: {}, aot_index: {} }}",
            self.key,
            rt::Shown(&self.aot_index)
        )
    }
}

/// Trivia (blank line or standalone comment) inside a multiline array or TOML 1.1 inline table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayTrivia {
    Blank,
    Comment(Span),
}

/// One element inside a TOML array, retaining leading trivia, pre-comma comments, comma span,
/// and same-line inline comment.
#[derive(Clone, Debug)]
pub struct CstArrayItem {
    pub leading: Vec<ArrayTrivia>,
    pub value: CstValue,
    pub value_span: Span,
    pub same_line_pre_comma: Option<Span>,
    pub pre_comma_trivia: Vec<ArrayTrivia>,
    pub comma_span: Option<Span>,
    pub inline_comment: Option<Span>,
}

/// A TOML array `[...]`, preserving layout (`multiline`) and every comment and blank line.
#[derive(Clone, Debug)]
pub struct CstArray {
    pub span: Span,
    pub multiline: bool,
    pub items: Vec<CstArrayItem>,
    pub trailing: Vec<ArrayTrivia>,
}

/// One key-value entry inside a TOML inline table `{ ... }`.
#[derive(Clone, Debug)]
pub struct CstInlineEntry {
    pub leading: Vec<ArrayTrivia>,
    pub keys: Vec<KeySegment>,
    pub key_span: Span,
    pub value: CstValue,
    pub value_span: Span,
    pub same_line_pre_comma: Option<Span>,
    pub pre_comma_trivia: Vec<ArrayTrivia>,
    pub comma_span: Option<Span>,
    pub inline_comment: Option<Span>,
}

/// A TOML inline table `{ ... }` (single-line in 1.0, optionally multiline with comments and
/// trailing commas in 1.1).
#[derive(Clone, Debug)]
pub struct CstInlineTable {
    pub span: Span,
    pub multiline: bool,
    pub entries: Vec<CstInlineEntry>,
    pub trailing: Vec<ArrayTrivia>,
}

/// A CST value node. Scalars retain their exact source span so numbers, strings, escapes, and
/// date-times never lose precision or spelling.
#[derive(Debug)]
pub enum CstValue {
    Scalar(Span),
    Array(CstArray),
    InlineTable(CstInlineTable),
}
impl rt::deep::Hollow for CstValue {
    #[inline]
    fn hollow() -> CstValue {
        CstValue::Scalar(rt::deep::Hollow::hollow())
    }
}
impl rt::deep::Deep for CstValue {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            CstValue::Array(y0_0) => !y0_0.items.is_empty(),
            CstValue::InlineTable(y0_0) => !y0_0.entries.is_empty(),
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<CstValue>>) {
        match self {
            CstValue::Array(y0_0) => {
                for x1 in (*y0_0).items.iter_mut() {
                    rt::deep::free_one(&mut (*x1).value, todo);
                }
            }
            CstValue::InlineTable(y0_0) => {
                for x1 in (*y0_0).entries.iter_mut() {
                    rt::deep::free_one(&mut (*x1).value, todo);
                }
            }
            _ => {}
        }
    }
}
impl Drop for CstValue {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}
impl rt::deep::DeepCopy for CstValue {
    fn bare(&self) -> CstValue {
        match self {
            CstValue::Scalar(a0) => CstValue::Scalar(*a0),
            CstValue::Array(a0) => CstValue::Array(CstArray {
                span: a0.span,
                multiline: a0.multiline,
                items: Vec::new(),
                trailing: a0.trailing.clone(),
            }),
            CstValue::InlineTable(a0) => CstValue::InlineTable(CstInlineTable {
                span: a0.span,
                multiline: a0.multiline,
                entries: Vec::new(),
                trailing: a0.trailing.clone(),
            }),
        }
    }
    fn copy_children<'a>(
        &'a self,
        to: &'a mut CstValue,
        todo: &mut Option<Vec<rt::deep::Pair<'a, CstValue>>>,
    ) {
        match (self, to) {
            (CstValue::Array(a0), CstValue::Array(b0)) => {
                b0.items = a0
                    .items
                    .iter()
                    .map(|x| CstArrayItem {
                        leading: x.leading.clone(),
                        value: rt::deep::DeepCopy::bare(&x.value),
                        value_span: x.value_span,
                        same_line_pre_comma: x.same_line_pre_comma,
                        pre_comma_trivia: x.pre_comma_trivia.clone(),
                        comma_span: x.comma_span,
                        inline_comment: x.inline_comment,
                    })
                    .collect();
                for (a1, b1) in a0.items.iter().zip(&mut b0.items) {
                    rt::deep::copy_one(&a1.value, &mut b1.value, todo);
                }
            }
            (CstValue::InlineTable(a0), CstValue::InlineTable(b0)) => {
                b0.entries = a0
                    .entries
                    .iter()
                    .map(|x| CstInlineEntry {
                        leading: x.leading.clone(),
                        keys: x.keys.clone(),
                        key_span: x.key_span,
                        value: rt::deep::DeepCopy::bare(&x.value),
                        value_span: x.value_span,
                        same_line_pre_comma: x.same_line_pre_comma,
                        pre_comma_trivia: x.pre_comma_trivia.clone(),
                        comma_span: x.comma_span,
                        inline_comment: x.inline_comment,
                    })
                    .collect();
                for (a1, b1) in a0.entries.iter().zip(&mut b0.entries) {
                    rt::deep::copy_one(&a1.value, &mut b1.value, todo);
                }
            }
            _ => {}
        }
    }
}
impl Clone for CstValue {
    #[inline]
    fn clone(&self) -> CstValue {
        rt::deep::copy(self)
    }
}

/// A top-level or table-level `key = value` statement with full line, indent, and comment spans.
#[derive(Clone, Debug)]
pub struct CstEntry {
    pub line_span: Span,
    pub indent_span: Span,
    pub keys: Vec<KeySegment>,
    pub key_span: Span,
    pub value_span: Span,
    pub value: CstValue,
    pub inline_comment: Option<Span>,
    pub eol_span: Span,
}

/// One item inside a section body.
#[derive(Clone, Debug)]
pub enum Item {
    Blank(Span),
    Comment { line_span: Span, text_span: Span },
    Entry(CstEntry),
}

/// Which kind of section a `CstSection` represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderKind {
    Root,
    Table,
    ArrayTable,
}

/// One comment line: full line span (including indent and EOL) plus `#...` text span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommentLine {
    pub line_span: Span,
    pub text_span: Span,
}

/// A document section: the implicit root section (index 0) or a `[table]` / `[[aot]]` section.
#[derive(Clone, Debug)]
pub struct CstSection {
    pub kind: HeaderKind,
    pub leading_comments: Vec<CommentLine>,
    pub header_line_span: Span,
    pub header_indent_span: Span,
    pub header_keys: Vec<KeySegment>,
    pub header_inline_comment: Option<Span>,
    pub header_eol_span: Span,
    pub items: Vec<Item>,
    pub start_offset: u64,
    pub end_offset: u64,
    pub addr: Vec<AddrPart>,
}

/// Total item count seen for one `[[array_of_tables]]` address prefix.
#[derive(Clone, Debug)]
pub struct AotCount {
    pub prefix: Vec<AddrPart>,
    pub count: u64,
}

/// A lossless CST parsed from spec-validated TOML source bytes.
#[derive(Clone, Debug)]
pub struct CstDoc {
    pub crlf: bool,
    pub sections: Vec<CstSection>,
    pub(crate) aot_counts: Vec<AotCount>,
    pub(crate) aot_slots: Vec<u64>,
}

// ── CST construction routed through shared `Parser` token scanners (`EolMode.Raw`) ──────────
// ── CST construction over pre-validated bytes (`check_bytes_with_cr`) ───────────────────────
pub(crate) fn detect_crlf(s: &[u8]) -> bool {
    let nl: u64 = rt::bytes::find_byte(s, 0, s.len() as u64, b'\n');
    nl < s.len() as u64 && nl > 0 && s[(nl - 1) as usize] == b'\r'
}

#[inline(always)]
pub(crate) fn cst_skip_ws(at: &mut u64, s: &[u8]) {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    while i < n {
        let b: u8 = s[i as usize];
        if b != b' ' && b != b'\t' {
            break;
        }
        i = i.wrapping_add(1);
    }
    *at = i;
}

#[inline(always)]
pub(crate) fn cst_eat_nl(at: &mut u64, s: &[u8], has_cr: bool) -> bool {
    let n: u64 = s.len() as u64;
    let i: u64 = *at;
    if i < n {
        if s[i as usize] == b'\n' {
            *at = i.wrapping_add(1);
            return true;
        }
        if has_cr
            && s[i as usize] == b'\r'
            && i.wrapping_add(1) < n
            && s[i.wrapping_add(1) as usize] == b'\n'
        {
            *at = i.wrapping_add(2);
            return true;
        }
    }
    false
}

#[inline(always)]
pub(crate) fn cst_skip_eol(at: &mut u64, s: &[u8], has_cr: bool) -> Span {
    let start: u64 = *at;
    let _ = cst_eat_nl(at, s, has_cr);
    Span { start, end: *at }
}

#[inline]
pub(crate) fn cst_skip_comment(at: &mut u64, s: &[u8], has_cr: bool) -> Span {
    let start: u64 = *at;
    let n: u64 = s.len() as u64;
    let mut i: u64 = start.wrapping_add(1);
    while i < n {
        i = scan_ctrl_stop(s, i);
        if i >= n {
            break;
        }
        let b: u8 = s[i as usize];
        if b == b'\n'
            || (has_cr
                && b == b'\r'
                && i.wrapping_add(1) < n
                && s[i.wrapping_add(1) as usize] == b'\n')
        {
            break;
        }
        i = i.wrapping_add(1);
    }
    *at = i;
    Span { start, end: i }
}

/// Infallibly advances `at` past any already-validated TOML quoted string (basic, literal, or multiline).
#[cold]
pub(crate) fn cst_skip_quoted_slow(at: &mut u64, s: &[u8]) {
    let n: u64 = s.len() as u64;
    let delim: u8 = s[*at as usize];
    let other: u8 = if delim == b'"' { b'\\' } else { delim };
    let multiline: bool = (*at).wrapping_add(2) < n
        && s[(*at).wrapping_add(1) as usize] == delim
        && s[(*at).wrapping_add(2) as usize] == delim;
    let width: u64 = if multiline { 3 } else { 1 };
    let mut i: u64 = (*at).wrapping_add(width);
    while i < n {
        i = scan_stop(s, i, delim, other);
        if i >= n {
            break;
        }
        let c: u8 = s[i as usize];
        if c == delim {
            let mut end: u64 = i.wrapping_add(1);
            if multiline {
                while end < n && end < i.wrapping_add(5) && s[end as usize] == delim {
                    end = end.wrapping_add(1);
                }
                if end.wrapping_sub(i) < 3 {
                    i = end;
                    continue;
                }
            }
            *at = end;
            return;
        }
        if c == b'\\' {
            i = i.wrapping_add(2);
            continue;
        }
        i = i.wrapping_add(1);
    }
    *at = n;
}

#[cold]
pub(crate) fn cst_decode_key_slow(at: &mut u64, s: &[u8], spec: Spec) -> Str {
    let mut qp = Parser {
        at: *at,
        mode: Mode::Parse,
        spec,
        eol: EolMode::Raw,
    };
    let lex: Lexeme = match parser_string(&mut qp, s, false, Mode::Parse) {
        Ok(v) => v,
        Err(Error { .. }) => {
            assert!(false);
            Lexeme::Decoded(Str::new())
        }
    };
    *at = qp.at;
    match Lexeme::own(lex, s) {
        Ok(v) => v,
        Err(Error { .. }) => {
            assert!(false);
            Str::new()
        }
    }
}

#[inline]
pub(crate) fn cst_parse_key_part(
    at: &mut u64,
    s: &[u8],
    src: &str,
    need_names: bool,
    spec: Spec,
) -> KeySegment {
    let n: u64 = s.len() as u64;
    let start: u64 = *at;
    let c: u8 = s[start as usize];
    if is_bare(c) {
        let end: u64 = scan_bare_end(s, start);
        *at = end;
        let name: Str = if need_names {
            Str::from(&src[start as usize..end as usize])
        } else {
            Str::new()
        };
        return KeySegment {
            span: Span { start, end },
            name,
        };
    }
    if c == b'"' {
        let end: u64 = scan_stop(s, start.wrapping_add(1), b'"', b'\\');
        if end < n && s[end as usize] == b'"' {
            *at = end.wrapping_add(1);
            let name: Str = if need_names {
                Str::from(&src[start.wrapping_add(1) as usize..end as usize])
            } else {
                Str::new()
            };
            return KeySegment {
                span: Span { start, end: *at },
                name,
            };
        }
    } else if c == b'\'' {
        let end: u64 = scan_stop(s, start.wrapping_add(1), b'\'', b'\'');
        if end < n && s[end as usize] == b'\'' {
            *at = end.wrapping_add(1);
            let name: Str = if need_names {
                Str::from(&src[start.wrapping_add(1) as usize..end as usize])
            } else {
                Str::new()
            };
            return KeySegment {
                span: Span { start, end: *at },
                name,
            };
        }
    }
    if need_names {
        let name: Str = cst_decode_key_slow(at, s, spec);
        KeySegment {
            span: Span { start, end: *at },
            name,
        }
    } else {
        cst_skip_quoted_slow(at, s);
        KeySegment {
            span: Span { start, end: *at },
            name: Str::new(),
        }
    }
}

pub(crate) fn cst_parse_dotted_key(
    at: &mut u64,
    s: &[u8],
    src: &str,
    need_names: bool,
    spec: Spec,
    key_span: &mut Span,
) -> Vec<KeySegment> {
    let n: u64 = s.len() as u64;
    cst_skip_ws(at, s);
    let first: KeySegment = cst_parse_key_part(at, s, src, need_names, spec);
    let first_start: u64 = first.span.start;
    let mut last_end: u64 = first.span.end;
    cst_skip_ws(at, s);
    if *at >= n || s[*at as usize] != b'.' {
        let mut keys: Vec<KeySegment> = Vec::with_capacity(1);
        keys.push_grown(first);
        *key_span = Span {
            start: first_start,
            end: last_end,
        };
        return keys;
    }
    let mut keys: Vec<KeySegment> = Vec::with_capacity(3);
    keys.push_grown(first);
    *at = (*at).wrapping_add(1);
    loop {
        cst_skip_ws(at, s);
        let seg: KeySegment = cst_parse_key_part(at, s, src, need_names, spec);
        last_end = seg.span.end;
        keys.push_grown(seg);
        cst_skip_ws(at, s);
        if *at < n && s[*at as usize] == b'.' {
            *at = (*at).wrapping_add(1);
            continue;
        }
        break;
    }
    *key_span = Span {
        start: first_start,
        end: last_end,
    };
    keys
}

/// Scan trivia (comments and blank lines) inside an array or TOML 1.1 inline table.
/// `at_line_start` is true when `at` already sits at the beginning of a line (after a newline).
pub(crate) fn cst_scan_container_trivia(
    at: &mut u64,
    s: &[u8],
    has_cr: bool,
    at_line_start: bool,
    multiline: &mut bool,
) -> Vec<ArrayTrivia> {
    let n: u64 = s.len() as u64;
    cst_skip_ws(at, s);
    if *at >= n
        || (s[*at as usize] != b'#'
            && s[*at as usize] != b'\n'
            && !(has_cr && s[*at as usize] == b'\r'))
    {
        return Vec::new();
    }
    let mut trivia: Vec<ArrayTrivia> = Vec::new();
    let mut line_start: bool = at_line_start;
    loop {
        cst_skip_ws(at, s);
        if *at >= n {
            break;
        }
        let b: u8 = s[*at as usize];
        if b == b'#' {
            let cspan: Span = cst_skip_comment(at, s, has_cr);
            trivia.push_grown(ArrayTrivia::Comment(cspan));
            if cst_eat_nl(at, s, has_cr) {
                *multiline = true;
                line_start = true;
            }
            continue;
        }
        if cst_eat_nl(at, s, has_cr) {
            *multiline = true;
            if line_start {
                trivia.push_grown(ArrayTrivia::Blank);
            }
            line_start = true;
            continue;
        }
        break;
    }
    trivia
}

/// Result of scanning separator/trivia after an item value inside an array or inline table.
#[derive(Clone, Debug)]
pub(crate) struct PostItem {
    pub(crate) same_line_pre_comma: Option<Span>,
    pub(crate) pre_comma_trivia: Vec<ArrayTrivia>,
    pub(crate) comma_span: Option<Span>,
    pub(crate) inline_comment: Option<Span>,
    pub(crate) trailing: Vec<ArrayTrivia>,
    pub(crate) at_line_start: bool,
    pub(crate) closed: bool,
}

pub(crate) fn cst_scan_post_item(
    at: &mut u64,
    s: &[u8],
    has_cr: bool,
    close_ch: u8,
    multiline: &mut bool,
) -> PostItem {
    let n: u64 = s.len() as u64;
    let mut same_line_pre_comma: Option<Span> = None;
    let mut pre_comma_trivia: Vec<ArrayTrivia> = Vec::new();
    let mut comma_span: Option<Span> = None;
    let mut inline_comment: Option<Span> = None;
    let mut trailing: Vec<ArrayTrivia> = Vec::new();
    let mut at_line_start: bool = false;
    let mut closed: bool = false;
    cst_skip_ws(at, s);
    if *at < n && s[*at as usize] == b',' {
        comma_span = Some(Span {
            start: *at,
            end: (*at).wrapping_add(1),
        });
        *at = (*at).wrapping_add(1);
        cst_skip_ws(at, s);
        if *at < n && s[*at as usize] == b'#' {
            inline_comment = Some(cst_skip_comment(at, s, has_cr));
        }
        if cst_eat_nl(at, s, has_cr) {
            *multiline = true;
            at_line_start = true;
        }
        return PostItem {
            same_line_pre_comma,
            pre_comma_trivia,
            comma_span,
            inline_comment,
            trailing,
            at_line_start,
            closed,
        };
    }
    if *at < n && s[*at as usize] == close_ch {
        *at = (*at).wrapping_add(1);
        closed = true;
        return PostItem {
            same_line_pre_comma,
            pre_comma_trivia,
            comma_span,
            inline_comment,
            trailing,
            at_line_start,
            closed,
        };
    }
    let mut same_line_comment: Option<Span> = None;
    if *at < n && s[*at as usize] == b'#' {
        same_line_comment = Some(cst_skip_comment(at, s, has_cr));
    }
    if cst_eat_nl(at, s, has_cr) {
        *multiline = true;
        at_line_start = true;
    }
    let between: Vec<ArrayTrivia> =
        cst_scan_container_trivia(at, s, has_cr, at_line_start, multiline);
    if *at < n && s[*at as usize] == b',' {
        same_line_pre_comma = same_line_comment;
        pre_comma_trivia = between;
        comma_span = Some(Span {
            start: *at,
            end: (*at).wrapping_add(1),
        });
        *at = (*at).wrapping_add(1);
        at_line_start = false;
        cst_skip_ws(at, s);
        if *at < n && s[*at as usize] == b'#' {
            inline_comment = Some(cst_skip_comment(at, s, has_cr));
        }
        if cst_eat_nl(at, s, has_cr) {
            *multiline = true;
            at_line_start = true;
        }
    } else {
        inline_comment = same_line_comment;
        trailing = between;
        if *at < n && s[*at as usize] == close_ch {
            *at = (*at).wrapping_add(1);
        }
        closed = true;
    }
    PostItem {
        same_line_pre_comma,
        pre_comma_trivia,
        comma_span,
        inline_comment,
        trailing,
        at_line_start,
        closed,
    }
}

#[inline(always)]
pub(crate) fn cst_scan_unquoted_scalar(s: &[u8], start: u64) -> u64 {
    let n: u64 = s.len() as u64;
    let mut i: u64 = start.wrapping_add(1);
    while i < n && n.wrapping_sub(i) >= 32 {
        let v: U8x32 = U8x32::load(s, i as usize);
        let m: u32 = (v.eq(U8x32::splat(44u8))
            | v.eq(U8x32::splat(93u8))
            | v.eq(U8x32::splat(125u8))
            | v.eq(U8x32::splat(35u8))
            | v.eq(U8x32::splat(10u8))
            | v.eq(U8x32::splat(13u8)))
        .bitmask();
        if m != 0 {
            i = i.wrapping_add(m.trailing_zeros() as u32 as u64);
            break;
        }
        i = i.wrapping_add(32);
    }
    while i < n {
        let b: u8 = s[i as usize];
        if b == b',' || b == b']' || b == b'}' || b == b'#' || b == b'\n' || b == b'\r' {
            break;
        }
        i = i.wrapping_add(1);
    }
    while i > start
        && (s[i.wrapping_sub(1) as usize] == b' ' || s[i.wrapping_sub(1) as usize] == b'\t')
    {
        i = i.wrapping_sub(1);
    }
    i
}

#[inline]
pub(crate) fn cst_push_simple_array_item(
    items: &mut Vec<CstArrayItem>,
    leading: Vec<ArrayTrivia>,
    value: CstValue,
    value_span: Span,
    comma_span: Option<Span>,
) {
    if items.is_empty() {
        buf_reserve(items, 4);
    }
    items.push_grown(CstArrayItem {
        leading,
        value,
        value_span,
        same_line_pre_comma: None,
        pre_comma_trivia: Vec::new(),
        comma_span,
        inline_comment: None,
    });
}

pub(crate) fn cst_parse_dotted_key_eq(
    at: &mut u64,
    s: &[u8],
    src: &str,
    need_names: bool,
    spec: Spec,
    key_span: &mut Span,
) -> Vec<KeySegment> {
    let ks: Vec<KeySegment> = cst_parse_dotted_key(at, s, src, need_names, spec, key_span);
    cst_skip_ws(at, s);
    if *at < s.len() as u64 && s[*at as usize] == b'=' {
        *at = (*at).wrapping_add(1);
    }
    cst_skip_ws(at, s);
    ks
}

pub(crate) fn cst_parse_array(
    at: &mut u64,
    s: &[u8],
    src: &str,
    need_names: bool,
    has_cr: bool,
    spec: Spec,
    out_span: &mut Span,
) -> CstValue {
    let n: u64 = s.len() as u64;
    let start: u64 = *at;
    *at = (*at).wrapping_add(1);
    let mut multiline: bool = false;
    let mut items: Vec<CstArrayItem> = Vec::new();
    let mut trailing: Vec<ArrayTrivia> = Vec::new();
    let mut at_line_start: bool = false;
    loop {
        let lead: Vec<ArrayTrivia> =
            cst_scan_container_trivia(at, s, has_cr, at_line_start, &mut multiline);
        if *at >= n || s[*at as usize] == b']' {
            trailing = lead;
            if *at < n && s[*at as usize] == b']' {
                *at = (*at).wrapping_add(1);
            }
            break;
        }
        let mut vspan = Span {
            start: *at,
            end: *at,
        };
        let val: CstValue = cst_parse_value(at, s, src, need_names, has_cr, spec, &mut vspan);
        if *at < n && (s[*at as usize] == b' ' || s[*at as usize] == b'\t') {
            cst_skip_ws(at, s);
        }
        if *at < n && s[*at as usize] == b',' {
            let cspan = Span {
                start: *at,
                end: (*at).wrapping_add(1),
            };
            *at = (*at).wrapping_add(1);
            if *at < n && (s[*at as usize] == b' ' || s[*at as usize] == b'\t') {
                cst_skip_ws(at, s);
            }
            if *at >= n || s[*at as usize] != b'#' {
                let mut next_ls: bool = false;
                if cst_eat_nl(at, s, has_cr) {
                    multiline = true;
                    next_ls = true;
                }
                cst_push_simple_array_item(&mut items, lead, val, vspan, Some(cspan));
                at_line_start = next_ls;
                continue;
            }
            *at = cspan.start;
        } else if *at < n && s[*at as usize] == b']' {
            *at = (*at).wrapping_add(1);
            cst_push_simple_array_item(&mut items, lead, val, vspan, None);
            break;
        }
        let post: PostItem = cst_scan_post_item(at, s, has_cr, b']', &mut multiline);
        if items.is_empty() {
            buf_reserve(&mut items, 4);
        }
        items.push_grown(CstArrayItem {
            leading: lead,
            value: val,
            value_span: vspan,
            same_line_pre_comma: post.same_line_pre_comma,
            pre_comma_trivia: post.pre_comma_trivia,
            comma_span: post.comma_span,
            inline_comment: post.inline_comment,
        });
        if post.closed {
            trailing = post.trailing;
            break;
        }
        at_line_start = post.at_line_start;
    }
    let span = Span { start, end: *at };
    *out_span = span;
    CstValue::Array(CstArray {
        span,
        multiline,
        items,
        trailing,
    })
}

pub(crate) fn cst_parse_inline_table(
    at: &mut u64,
    s: &[u8],
    src: &str,
    need_names: bool,
    has_cr: bool,
    spec: Spec,
    out_span: &mut Span,
) -> CstValue {
    let n: u64 = s.len() as u64;
    let start: u64 = *at;
    *at = (*at).wrapping_add(1);
    let mut multiline: bool = false;
    let mut entries: Vec<CstInlineEntry> = Vec::new();
    let mut trailing: Vec<ArrayTrivia> = Vec::new();
    let mut at_line_start: bool = false;
    loop {
        let lead: Vec<ArrayTrivia> =
            cst_scan_container_trivia(at, s, has_cr, at_line_start, &mut multiline);
        if *at >= n || s[*at as usize] == b'}' {
            trailing = lead;
            if *at < n && s[*at as usize] == b'}' {
                *at = (*at).wrapping_add(1);
            }
            break;
        }
        let mut key_span = Span {
            start: *at,
            end: *at,
        };
        let keys: Vec<KeySegment> =
            cst_parse_dotted_key_eq(at, s, src, need_names, spec, &mut key_span);
        let mut vspan = Span {
            start: *at,
            end: *at,
        };
        let val: CstValue = cst_parse_value(at, s, src, need_names, has_cr, spec, &mut vspan);
        let post: PostItem = cst_scan_post_item(at, s, has_cr, b'}', &mut multiline);
        if entries.is_empty() {
            buf_reserve(&mut entries, 4);
        }
        entries.push_grown(CstInlineEntry {
            leading: lead,
            keys,
            key_span,
            value: val,
            value_span: vspan,
            same_line_pre_comma: post.same_line_pre_comma,
            pre_comma_trivia: post.pre_comma_trivia,
            comma_span: post.comma_span,
            inline_comment: post.inline_comment,
        });
        if post.closed {
            trailing = post.trailing;
            break;
        }
        at_line_start = post.at_line_start;
    }
    let span = Span { start, end: *at };
    *out_span = span;
    CstValue::InlineTable(CstInlineTable {
        span,
        multiline,
        entries,
        trailing,
    })
}

/// Scan one CST value from bytes already validated by `check_bytes_with_cr`.
pub(crate) fn cst_parse_value(
    at: &mut u64,
    s: &[u8],
    src: &str,
    need_names: bool,
    has_cr: bool,
    spec: Spec,
    out_span: &mut Span,
) -> CstValue {
    let start: u64 = *at;
    let c: u8 = s[start as usize];
    if c == b'[' {
        return cst_parse_array(at, s, src, need_names, has_cr, spec, out_span);
    }
    if c == b'{' {
        return cst_parse_inline_table(at, s, src, need_names, has_cr, spec, out_span);
    }
    if c == b'"' || c == b'\'' {
        let end: u64 = if c == b'"' {
            scan_plain_str_at(s, start)
        } else {
            scan_plain_lit_at(s, start)
        };
        if end > 0 {
            *at = end;
        } else {
            cst_skip_quoted_slow(at, s);
        }
    } else {
        *at = cst_scan_unquoted_scalar(s, start);
    }
    let sp = Span { start, end: *at };
    *out_span = sp;
    CstValue::Scalar(sp)
}

// ── Section semantic address resolution ─────────────────────────────────────────────────────
pub(crate) fn addr_prefix_eq(a: &[AddrPart], b: &[AddrPart]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize].key != b[i as usize].key
            || a[i as usize].aot_index != b[i as usize].aot_index
        {
            return false;
        }
    }
    true
}

#[inline]
pub(crate) fn addr_prefix_eq_tail(a: &[AddrPart], prefix: &[AddrPart], tail_key: &str) -> bool {
    let plen: u64 = prefix.len() as u64;
    if a.len() as u64 != plen + 1 {
        return false;
    }
    let mut i: u64 = 0;
    while i < plen {
        if a[i as usize].key != prefix[i as usize].key
            || a[i as usize].aot_index != prefix[i as usize].aot_index
        {
            return false;
        }
        i += 1;
    }
    matches!(a[plen as usize].aot_index, None) && a[plen as usize].key == *tail_key
}

pub(crate) const ADDR_HASH_SEED: u64 = 0x9e3779b97f4a7c15;

#[inline]
pub(crate) fn hash_addr_step_key(h: u64, key: &str) -> u64 {
    (h.wrapping_mul(0xbf58476d1ce4e5b9) ^ hash_bytes_fast(key.as_bytes()))
        .wrapping_mul(0x94d049bb133111eb)
}

#[inline]
pub(crate) fn hash_addr_raw(prefix: &[AddrPart]) -> u64 {
    let mut h: u64 = ADDR_HASH_SEED;
    for p in prefix.iter() {
        let idx: u64 = match p.aot_index {
            Some(v) => v.wrapping_add(1),
            None => 0,
        };
        h = hash_addr_step_key(h, &p.key) ^ idx;
    }
    h
}

#[inline]
pub(crate) fn hash_addr_prefix_tail(prefix: &[AddrPart], tail_key: &str) -> u64 {
    hash_addr_step_key(hash_addr_raw(prefix), tail_key) ^ (prefix.len() as u64).wrapping_add(1)
}

pub(crate) fn find_aot_count_hashed(
    counts: &[AotCount],
    slots: &Vec<u64>,
    prefix: &[AddrPart],
    tail_key: &str,
    tail_hash: u64,
) -> Option<u64> {
    if counts.is_empty() {
        return None;
    }
    let nslots: u64 = slots.len() as u64;
    if nslots == 0 {
        for i in 0..counts.len() as u64 {
            if addr_prefix_eq_tail(&counts[i as usize].prefix, prefix, tail_key) {
                return Some(i);
            }
        }
        return None;
    }
    if (nslots & nslots.wrapping_sub(1)) != 0 {
        return None;
    }
    let mask: u64 = nslots.wrapping_sub(1);
    let mut slot: u64 = tail_hash & mask;
    for _ in 0..nslots {
        let entry: u64 = slots[slot as usize];
        if entry == 0 {
            break;
        }
        let ci: u64 = entry.wrapping_sub(1);
        if ci < counts.len() as u64
            && addr_prefix_eq_tail(&counts[ci as usize].prefix, prefix, tail_key)
        {
            return Some(ci);
        }
        slot = slot.wrapping_add(1) & mask;
    }
    None
}

pub(crate) fn find_aot_count_with_tail(
    counts: &[AotCount],
    slots: &Vec<u64>,
    prefix: &[AddrPart],
    tail_key: &str,
) -> Option<u64> {
    if counts.is_empty() {
        return None;
    }
    let h: u64 = if slots.is_empty() {
        0
    } else {
        hash_addr_prefix_tail(prefix, tail_key)
    };
    find_aot_count_hashed(counts, slots, prefix, tail_key, h)
}

pub(crate) fn aot_push(
    counts: &mut Vec<AotCount>,
    hashes: &mut Vec<u64>,
    slots: &mut Vec<u64>,
    prefix: Vec<AddrPart>,
    h: u64,
) {
    let ci: u64 = counts.len() as u64;
    counts.push_grown(AotCount { prefix, count: 1 });
    let count: u64 = counts.len() as u64;
    if count < SMALL_TABLE_LIMIT {
        return;
    }
    if hashes.is_empty() {
        *hashes = Vec::with_capacity(count as usize);
        for i in 0..count {
            let p = &counts[i as usize].prefix;
            hashes.push_grown(hash_addr_raw(p) ^ p.len() as u64);
        }
    } else {
        hashes.push_grown(h);
    }
    if 2 * count > slots.len() as u64 {
        let cap: u64 = if slots.is_empty() {
            64
        } else {
            slots.len() as u64 * 2
        };
        *slots = vec![0; cap as usize];
        for i in 0..count {
            index_field_hash(slots, i, hashes[i as usize]);
        }
    } else {
        index_field_hash(slots, ci, h);
    }
}

pub(crate) fn resolve_section_addrs(sections: &mut Vec<CstSection>) -> (Vec<AotCount>, Vec<u64>) {
    let mut counts: Vec<AotCount> = Vec::new();
    let mut hashes: Vec<u64> = Vec::new();
    let mut slots: Vec<u64> = Vec::new();
    for si in 1..sections.len() as u64 {
        let kind: HeaderKind = sections[si as usize].kind;
        let nkeys: u64 = sections[si as usize].header_keys.len() as u64;
        let mut addr: Vec<AddrPart> = Vec::with_capacity(nkeys as usize);
        let need_hash: bool = !slots.is_empty();
        let mut running_h: u64 = ADDR_HASH_SEED;
        for ki in 0..nkeys {
            let kname: Str = sections[si as usize].header_keys[ki as usize].name.clone();
            let base_h: u64 = if need_hash {
                hash_addr_step_key(running_h, &kname)
            } else {
                0
            };
            let tail_h: u64 = if need_hash { base_h ^ (ki + 1) } else { 0 };
            if ki + 1 < nkeys {
                if !counts.is_empty() {
                    match find_aot_count_hashed(&counts, &slots, &addr, &kname, tail_h) {
                        Some(ci) => {
                            let idx: u64 = counts[ci as usize].count - 1;
                            addr.push_grown(AddrPart {
                                key: kname,
                                aot_index: Some(idx),
                            });
                            running_h = base_h ^ (idx + 1);
                        }
                        None => {
                            addr.push_grown(AddrPart {
                                key: kname,
                                aot_index: None,
                            });
                            running_h = base_h;
                        }
                    }
                } else {
                    addr.push_grown(AddrPart {
                        key: kname,
                        aot_index: None,
                    });
                    running_h = base_h;
                }
            } else if matches!(kind, HeaderKind::ArrayTable) {
                match find_aot_count_hashed(&counts, &slots, &addr, &kname, tail_h) {
                    Some(ci) => {
                        let idx: u64 = counts[ci as usize].count;
                        counts[ci as usize].count = idx + 1;
                        addr.push_grown(AddrPart {
                            key: kname,
                            aot_index: Some(idx),
                        });
                    }
                    None => {
                        let mut probe: Vec<AddrPart> = Vec::with_capacity(addr.len() + 1);
                        for p in addr.iter() {
                            probe.push_grown(AddrPart {
                                key: p.key.clone(),
                                aot_index: p.aot_index,
                            });
                        }
                        probe.push_grown(AddrPart {
                            key: kname.clone(),
                            aot_index: None,
                        });
                        aot_push(&mut counts, &mut hashes, &mut slots, probe, tail_h);
                        addr.push_grown(AddrPart {
                            key: kname,
                            aot_index: Some(0),
                        });
                    }
                }
            } else {
                addr.push_grown(AddrPart {
                    key: kname,
                    aot_index: None,
                });
            }
        }
        sections[si as usize].addr = addr;
    }
    (counts, slots)
}

/// Pop contiguous trailing standalone comments from the previous section so they attach as
/// `leading_comments` of the immediately following `[table]` or `[[array_of_tables]]` header.
pub(crate) fn detach_leading_comments(prev: &mut CstSection) -> Vec<CommentLine> {
    let mut rev: Vec<CommentLine> = Vec::new();
    while !prev.items.is_empty() {
        let last_idx: u64 = prev.items.len() as u64 - 1;
        if let Item::Comment {
            line_span,
            text_span,
        } = prev.items[last_idx as usize]
        {
            prev.items.truncate(last_idx as usize);
            rev.push_grown(CommentLine {
                line_span,
                text_span,
            });
        } else {
            break;
        }
    }
    rev.reverse();
    rev
}

/// Validate `bytes` against `spec` and build its lossless CST.
pub fn parse_cst_bytes_with(bytes: &[u8], spec: Spec) -> Result<CstDoc, Error> {
    parse_cst_bytes_internal(bytes, spec, true)
}

pub(crate) fn parse_cst_bytes_internal(
    bytes: &[u8],
    spec: Spec,
    need_names: bool,
) -> Result<CstDoc, Error> {
    let has_cr: bool = check_bytes_with_cr(bytes, spec)?;
    build_cst_validated(bytes, spec, need_names, has_cr)
}

/// Build the lossless CST for bytes the caller already validated with `check_bytes_with_cr`.
pub(crate) fn parse_cst_bytes_validated(
    bytes: &[u8],
    spec: Spec,
    need_names: bool,
    has_cr: bool,
) -> Result<CstDoc, Error> {
    build_cst_validated(bytes, spec, need_names, has_cr)
}

pub(crate) fn build_cst_validated(
    bytes: &[u8],
    spec: Spec,
    need_names: bool,
    has_cr: bool,
) -> Result<CstDoc, Error> {
    let crlf: bool = has_cr && detect_crlf(bytes);
    let src_own__;
    let src: &str = if need_names {
        src_own__ = decode_utf8(bytes)?;
        &*src_own__
    } else {
        ""
    };
    let n: u64 = bytes.len() as u64;
    let sec_cap: u64 = if n >= 256 {
        (n >> 8u64).wrapping_add(2)
    } else {
        2
    };
    let item_cap: u64 = if n >= 1024 { 8 } else { 4 };
    let mut sections: Vec<CstSection> = Vec::with_capacity(sec_cap as usize);
    sections.push_grown(CstSection {
        kind: HeaderKind::Root,
        leading_comments: Vec::new(),
        header_line_span: Span { start: 0, end: 0 },
        header_indent_span: Span { start: 0, end: 0 },
        header_keys: Vec::new(),
        header_inline_comment: None,
        header_eol_span: Span { start: 0, end: 0 },
        items: Vec::new(),
        start_offset: 0,
        end_offset: n,
        addr: Vec::new(),
    });
    let mut at: u64 = 0;
    let mut cur: u64 = 0;
    while at < n {
        let line_start: u64 = at;
        if bytes[at as usize] == b' ' || bytes[at as usize] == b'\t' {
            cst_skip_ws(&mut at, bytes);
        }
        let indent_span = Span {
            start: line_start,
            end: at,
        };
        if at >= n {
            if line_start < n {
                sections[cur as usize].items.push_grown(Item::Blank(Span {
                    start: line_start,
                    end: n,
                }));
            }
            break;
        }
        let c: u8 = bytes[at as usize];
        if c == b'\n'
            || (has_cr
                && c == b'\r'
                && at.wrapping_add(1) < n
                && bytes[at.wrapping_add(1) as usize] == b'\n')
        {
            at = at.wrapping_add(if c == b'\n' { 1 } else { 2 });
            sections[cur as usize].items.push_grown(Item::Blank(Span {
                start: line_start,
                end: at,
            }));
            continue;
        }
        if c == b'#' {
            let text_span: Span = cst_skip_comment(&mut at, bytes, has_cr);
            let _ = cst_eat_nl(&mut at, bytes, has_cr);
            sections[cur as usize].items.push_grown(Item::Comment {
                line_span: Span {
                    start: line_start,
                    end: at,
                },
                text_span,
            });
            continue;
        }
        if c == b'[' {
            let prev_idx: u64 = cur;
            let leading: Vec<CommentLine> =
                detach_leading_comments(&mut sections[prev_idx as usize]);
            let sec_start: u64 = if !leading.is_empty() {
                leading[0].line_span.start
            } else {
                line_start
            };
            sections[prev_idx as usize].end_offset = sec_start;
            at = at.wrapping_add(1);
            let is_aot: bool = at < n && bytes[at as usize] == b'[';
            if is_aot {
                at = at.wrapping_add(1);
            }
            let mut dummy_span = Span { start: at, end: at };
            let hkeys: Vec<KeySegment> =
                cst_parse_dotted_key(&mut at, bytes, src, need_names, spec, &mut dummy_span);
            cst_skip_ws(&mut at, bytes);
            at = at.wrapping_add(if is_aot { 2 } else { 1 });
            if at > n {
                at = n;
            }
            cst_skip_ws(&mut at, bytes);
            let hcomment: Option<Span> = if at < n && bytes[at as usize] == b'#' {
                Some(cst_skip_comment(&mut at, bytes, has_cr))
            } else {
                None
            };
            let heol: Span = cst_skip_eol(&mut at, bytes, has_cr);
            sections.push_grown(CstSection {
                kind: if is_aot {
                    HeaderKind::ArrayTable
                } else {
                    HeaderKind::Table
                },
                leading_comments: leading,
                header_line_span: Span {
                    start: line_start,
                    end: at,
                },
                header_indent_span: indent_span,
                header_keys: hkeys,
                header_inline_comment: hcomment,
                header_eol_span: heol,
                items: Vec::with_capacity(item_cap as usize),
                start_offset: sec_start,
                end_offset: n,
                addr: Vec::new(),
            });
            cur = (sections.len() as u64).wrapping_sub(1);
            continue;
        }
        // Fast path: single bare key followed by ` = ` and a scalar ending in `\n`.
        let mut key_span = Span { start: at, end: at };
        let keys: Vec<KeySegment> = if is_bare(c) {
            let kstart: u64 = at;
            let kend: u64 = scan_bare_end(bytes, kstart);
            if kend.wrapping_add(2) < n
                && bytes[kend as usize] == b' '
                && bytes[kend.wrapping_add(1) as usize] == b'='
                && bytes[kend.wrapping_add(2) as usize] == b' '
            {
                let mut vi: u64 = kend.wrapping_add(3);
                if vi < n && (bytes[vi as usize] == b' ' || bytes[vi as usize] == b'\t') {
                    cst_skip_ws(&mut vi, bytes);
                }
                let ks = Span {
                    start: kstart,
                    end: kend,
                };
                let mut single: Vec<KeySegment> = Vec::with_capacity(1);
                single.push_grown(KeySegment {
                    span: ks,
                    name: if need_names {
                        Str::from(&src[kstart as usize..kend as usize])
                    } else {
                        Str::new()
                    },
                });
                if vi < n && bytes[vi as usize] != b'[' && bytes[vi as usize] != b'{' {
                    let vc: u8 = bytes[vi as usize];
                    let vend: u64 = if vc == b'"' {
                        scan_plain_str_at(bytes, vi)
                    } else if vc == b'\'' {
                        scan_plain_lit_at(bytes, vi)
                    } else {
                        cst_scan_unquoted_scalar(bytes, vi)
                    };
                    if vend > 0
                        && vend < n
                        && (bytes[vend as usize] == b'\n'
                            || (has_cr
                                && bytes[vend as usize] == b'\r'
                                && vend.wrapping_add(1) < n
                                && bytes[vend.wrapping_add(1) as usize] == b'\n'))
                    {
                        let eol_len: u64 = if bytes[vend as usize] == b'\n' { 1 } else { 2 };
                        let eol_span = Span {
                            start: vend,
                            end: vend.wrapping_add(eol_len),
                        };
                        let vsp = Span {
                            start: vi,
                            end: vend,
                        };
                        at = vend.wrapping_add(eol_len);
                        sections[cur as usize]
                            .items
                            .push_grown(Item::Entry(CstEntry {
                                line_span: Span {
                                    start: line_start,
                                    end: at,
                                },
                                indent_span,
                                keys: single,
                                key_span: ks,
                                value_span: vsp,
                                value: CstValue::Scalar(vsp),
                                inline_comment: None,
                                eol_span,
                            }));
                        continue;
                    }
                }
                at = vi;
                key_span = ks;
                single
            } else {
                cst_parse_dotted_key_eq(&mut at, bytes, src, need_names, spec, &mut key_span)
            }
        } else {
            cst_parse_dotted_key_eq(&mut at, bytes, src, need_names, spec, &mut key_span)
        };
        let mut vspan = Span { start: at, end: at };
        let val: CstValue =
            cst_parse_value(&mut at, bytes, src, need_names, has_cr, spec, &mut vspan);
        cst_skip_ws(&mut at, bytes);
        let icomment: Option<Span> = if at < n && bytes[at as usize] == b'#' {
            Some(cst_skip_comment(&mut at, bytes, has_cr))
        } else {
            None
        };
        let eol_span: Span = cst_skip_eol(&mut at, bytes, has_cr);
        sections[cur as usize]
            .items
            .push_grown(Item::Entry(CstEntry {
                line_span: Span {
                    start: line_start,
                    end: at,
                },
                indent_span,
                keys,
                key_span,
                value_span: vspan,
                value: val,
                inline_comment: icomment,
                eol_span,
            }));
    }
    sections[cur as usize].end_offset = n;
    let (aot_counts, aot_slots) = if need_names {
        resolve_section_addrs(&mut sections)
    } else {
        (Vec::new(), Vec::new())
    };
    Ok(CstDoc {
        crlf,
        sections,
        aot_counts,
        aot_slots,
    })
}

// ── Shared TOML key & basic string formatting helpers ───────────────────────────────────────
/// Append `text` encoded as a TOML basic string (valid in both TOML 1.0 and 1.1).
pub fn write_toml_basic_str(out: &mut Bytes, text: &str) {
    let bytes = text.as_bytes();
    rt::push_byte(out, b'"');
    let mut i: u64 = 0;
    while i < bytes.len() as u64 {
        let stop: u64 = scan_stop(bytes, i, b'"', b'\\');
        if stop >= bytes.len() as u64 {
            rt::push_bytes(out, &bytes[i as usize..bytes.len()]);
            break;
        }
        if stop > i {
            rt::push_bytes(out, &bytes[i as usize..stop as usize]);
        }
        let b: u8 = bytes[stop as usize];
        match b {
            8 => rt::push_bytes(out, "\\b".as_bytes()),
            9 => rt::push_bytes(out, "\\t".as_bytes()),
            10 => rt::push_bytes(out, "\\n".as_bytes()),
            12 => rt::push_bytes(out, "\\f".as_bytes()),
            13 => rt::push_bytes(out, "\\r".as_bytes()),
            b'"' => rt::push_bytes(out, "\\\"".as_bytes()),
            b'\\' => rt::push_bytes(out, "\\\\".as_bytes()),
            _ => {
                rt::push_bytes(out, "\\u00".as_bytes());
                rt::push_byte(out, rt::enc::hex_digit_upper((b >> 4u8) as u64));
                rt::push_byte(out, rt::enc::hex_digit_upper(b as u64));
            }
        }
        i = stop + 1;
    }
    rt::push_byte(out, b'"');
}

/// Format `text` as a TOML basic string literal (valid in TOML 1.0 and 1.1).
pub fn format_toml_string(text: &str) -> Str {
    let bytes = text.as_bytes();
    let n: u64 = bytes.len() as u64;
    // When `text` is <= 21 B and contains no TOML-escaped byte (`"`, `\`, `< 0x20`, `0x7f`),
    // `std.text.fmt_quoted` emits the exact same literal via its inline-SSO stack buffer (0 allocs).
    if n <= 21 && scan_stop(bytes, 0, b'"', b'\\') >= n {
        return rt::text::fmt_quoted(text);
    }
    let mut out = Bytes::with_capacity((n + 2) as usize);
    write_toml_basic_str(&mut out, text);
    // `text` is valid UTF-8 and `write_toml_basic_str` emits only ASCII quotes/escapes and valid
    // UTF-8 slices of `text`; `into_str_lossy` transfers ownership without a second allocation.
    rt::bytes::bytes_::into_str_lossy(out)
}

/// True if `key` can be written as a bare TOML key (`[A-Za-z0-9_-]+`).
pub fn is_valid_bare_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    !bytes.is_empty() && scan_bare_end(bytes, 0) == bytes.len() as u64
}

/// Append one TOML key segment: bare when valid, basic-quoted otherwise.
pub fn write_toml_key_seg(out: &mut Bytes, key: &str) {
    if is_valid_bare_key(key) {
        rt::push_bytes(out, key.as_bytes());
    } else {
        write_toml_basic_str(out, key);
    }
}

/// Append a dotted key `k1.k2...` from decoded segment names.
pub fn write_toml_key_path(out: &mut Bytes, keys: &[Str]) {
    for i in 0..keys.len() as u64 {
        if i > 0 {
            rt::push_byte(out, b'.');
        }
        write_toml_key_seg(out, &keys[i as usize]);
    }
}
