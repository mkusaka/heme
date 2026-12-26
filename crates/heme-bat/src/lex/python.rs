//! Python.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

// Python

#[inline]
pub fn py_is_quote(b: u8) -> bool {
    b == b'"' || b == b'\''
}

#[inline]
pub fn py_is_punct_char(b: u8) -> bool {
    b == b'('
        || b == b')'
        || b == b'['
        || b == b']'
        || b == b'{'
        || b == b'}'
        || b == b','
        || b == b';'
        || b == b':'
        || b == b'.'
}

/// True for the two-letter prefixes Python accepts before a string quote.
#[inline]
pub fn py_prefix_pair(c0: u8, c1: u8) -> bool {
    if c0 == b'r' {
        return c1 == b'b' || c1 == b'f' || c1 == b'u';
    }
    if c0 == b'b' {
        return c1 == b'r';
    }
    if c0 == b'f' {
        return c1 == b'r';
    }
    if c0 == b'u' {
        return c1 == b'r';
    }
    false
}

/// Length of a Python string prefix (`r`, `b`, `f`, `u`, `rb`, `br`, `rf`, `fr`) ending
/// immediately before a quote at `at`, or 0 when there is no prefix.
#[inline(always)]
pub fn py_prefix_len(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    if at + 1 >= n {
        return 0;
    }
    let c0: u8 = line[at] | 0x20u8;
    if c0 != b'r' && c0 != b'b' && c0 != b'f' && c0 != b'u' {
        return 0;
    }
    let b1: u8 = line[at + 1];
    if b1 == b'"' || b1 == b'\'' {
        return 1;
    }
    if at + 2 < n {
        let b2: u8 = line[at + 2];
        if (b2 == b'"' || b2 == b'\'') && py_prefix_pair(c0, b1 | 0x20u8) {
            return 2;
        }
    }
    0
}

/// True when a prefix run contains `r` (a raw string keeps backslashes in its value).
pub fn py_prefix_raw(line: &[u8], at: usize, len: usize) -> bool {
    let mut i: usize = at;
    let stop: usize = at + len;
    while i < stop {
        if line[i].eq_ignore_ascii_case(&b'r') {
            return true;
        }
        i += 1;
    }
    false
}

/// Scan the body of a triple-quoted Python string starting at `at`, emitting `StringLit`
/// runs and `Escape` spans. Returns the index just past the closing delimiter, or
/// `line.len()` while the string remains open (the triple quote stays open).
pub fn py_scan_triple<T: Tokens>(
    line: &[u8],
    at: usize,
    q: u8,
    raw: bool,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte2(line, i, n, q, b'\\');
        if hit >= n {
            push_span(spans, n, TokenKind::StringLit);
            return n;
        }
        let b: u8 = line[hit];
        if b == b'\\' {
            // A raw backslash still protects the next quote from closing the string.
            let esc_end: usize = if hit + 1 < n { hit + 2 } else { n };
            push_span(spans, hit, TokenKind::StringLit);
            push_span(
                spans,
                esc_end,
                if raw {
                    TokenKind::StringLit
                } else {
                    TokenKind::Escape
                },
            );
            i = esc_end;
            continue;
        }
        if hit + 2 < n && line[hit + 1] == q && line[hit + 2] == q {
            push_span(spans, hit + 3, TokenKind::StringLit);
            *state = lex_state_normal();
            return hit + 3;
        }
        push_span(spans, hit + 1, TokenKind::StringLit);
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Scan the body of a Python single- or double-quoted string from `at`, emitting `StringLit` runs
/// and (when not `raw`) `Escape` spans. A backslash protects the byte after it, so `"a\"b"` and
/// `r"a\""` stay one string; a trailing backslash carries the literal (and `raw` in `state.extra`)
/// into the next line through `LexMode.PyString`.
pub fn py_scan_single<T: Tokens>(
    line: &[u8],
    at: usize,
    q: u8,
    raw: bool,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte2(line, i, n, q, b'\\');
        if hit >= n {
            break;
        }
        if line[hit] == b'\\' {
            // A raw backslash still protects the next byte from closing the string.
            let esc_end: usize = if hit + 1 < n { hit + 2 } else { n };
            push_span(spans, hit, TokenKind::StringLit);
            push_span(
                spans,
                esc_end,
                if raw {
                    TokenKind::StringLit
                } else {
                    TokenKind::Escape
                },
            );
            i = esc_end;
            continue;
        }
        push_span(spans, hit + 1, TokenKind::StringLit);
        *state = lex_state_normal();
        return hit + 1;
    }
    push_span(spans, n, TokenKind::StringLit);
    if script_trailing_escape(line) {
        state.mode = LexMode::PyString;
        state.delim = q;
        state.extra = if raw { 1u32 } else { 0u32 };
    } else {
        *state = lex_state_normal();
    }
    n
}

/// Lex a Python string literal starting at `at`, whose opening quote sits at `at + pref`.
pub fn py_string<T: Tokens>(
    line: &[u8],
    at: usize,
    pref: usize,
    raw: bool,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let q: u8 = line[at + pref];
    if at + pref + 2 < n && line[at + pref + 1] == q && line[at + pref + 2] == q {
        push_span(spans, at + pref + 3, TokenKind::StringLit);
        state.mode = LexMode::TripleString;
        state.delim = q;
        state.extra = if raw { 1u32 } else { 0u32 };
        return py_scan_triple(line, at + pref + 3, q, raw, state, spans);
    }
    push_span(spans, at + pref + 1, TokenKind::StringLit);
    py_scan_single(line, at + pref + 1, q, raw, state, spans)
}

/// Lex a decorator (`@app.route`) starting at the `@` byte.
pub fn py_decorator<T: Tokens>(line: &[u8], at: usize, spans: &mut T) -> usize {
    let n: usize = line.len();
    let start: usize = at + 1;
    let fin: usize = scan_ident(line, start);
    let mut i: usize = fin;
    while i + 1 < n && line[i] == b'.' && is_ident_start(line[i + 1]) {
        i = scan_ident(line, i + 1);
    }
    if i > start {
        push_span(spans, i, TokenKind::Attribute);
        return i;
    }
    push_span(spans, at + 1, TokenKind::Punctuation);
    at + 1
}

/// Classify a Python identifier by length bucket, case-sensitively.
pub fn py_ident_kind(line: &[u8], from: usize, to: usize) -> TokenKind {
    if from >= line.len() {
        return TokenKind::Plain;
    }
    let b0: u8 = line[from];
    let tag: u8 = match to - from {
        2 => {
            if kw_has_b0(0x0000410100000000u64, b0) {
                kw_tag::<2>(line, from, b"asKifCinKisKorK")
            } else {
                0u8
            }
        }
        3 => {
            if kw_has_b0(0x020C392D00000000u64, b0) {
                kw_tag::<3>(
                    line,
                    from,
                    b"andKclsVdefKdelKforCintTlenFmapFnotKsetTstrTtryCzipF",
                )
            } else {
                0u8
            }
        }
        4 => {
            if kw_has_b0(0x004C883E00082000u64, b0) {
                kw_tag::<4>(
                    line,
                    from,
                    b"NoneVTrueVboolTcaseCdictTelifCelseCfromKlistTpassKselfVtypeTwithK",
                )
            } else {
                0u8
            }
        }
        5 => {
            if kw_has_b0(0x014E902700000020u64, b0) {
                kw_tag::<5>(line, from, b"FalseVasyncKawaitCbreakCbytesTclassKfloatTmatchCprintFraiseCrangeFsuperFtupleTwhileCyieldC")
            } else {
                0u8
            }
        }
        6 => {
            if kw_has_b0(0x0002497100000000u64, b0) {
                kw_tag::<6>(
                    line,
                    from,
                    b"assertCexceptCfilterFglobalKimportKlambdaKobjectTreturnC",
                )
            } else {
                0u8
            }
        }
        7 => {
            if slice_eq_b(line, from, to, b"finally") {
                b'C'
            } else {
                0u8
            }
        }
        8 => kw_tag::<8>(line, from, b"EllipsisVnonlocalK"),
        9 => kw_tag::<9>(line, from, b"ExceptionTenumerateF"),
        10 if slice_eq_b(line, from, to, b"isinstance") => b'F',
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

/// Byte length of a Python operator starting at `at`, or 0 for a single byte.
#[inline(always)]
pub fn py_operator_len(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    if at + 3 <= n {
        let a: u8 = line[at];
        let b: u8 = line[at + 1];
        if line[at + 2] == b'='
            && ((a == b'*' && b == b'*')
                || (a == b'/' && b == b'/')
                || (a == b'>' && b == b'>')
                || (a == b'<' && b == b'<'))
        {
            return 3;
        }
    }
    if at + 2 <= n {
        let a: u8 = line[at];
        let b: u8 = line[at + 1];
        if b == b'='
            && (a == b'='
                || a == b'!'
                || a == b'<'
                || a == b'>'
                || a == b'+'
                || a == b'-'
                || a == b'*'
                || a == b'/'
                || a == b'%'
                || a == b'&'
                || a == b'|'
                || a == b'^'
                || a == b'@'
                || a == b':')
        {
            return 2;
        }
        if (a == b'*' && b == b'*')
            || (a == b'/' && b == b'/')
            || (a == b'<' && b == b'<')
            || (a == b'>' && b == b'>')
            || (a == b'-' && b == b'>')
        {
            return 2;
        }
    }
    0
}

/// Lex one Python source line, carrying triple-quoted string state across lines.
pub fn lex_python_line<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    if n == 0 {
        if state.mode == LexMode::PyString {
            *state = lex_state_normal();
        }
        return;
    }
    let mut i: usize = 0;
    let mut at_start: bool = true;
    if state.mode == LexMode::TripleString {
        let q: u8 = state.delim;
        let raw: bool = state.extra == 1;
        let after: usize = py_scan_triple(line, 0, q, raw, state, spans);
        if state.mode == LexMode::TripleString {
            return;
        }
        i = after;
        at_start = false;
    } else if state.mode == LexMode::PyString {
        let q: u8 = state.delim;
        let raw: bool = state.extra == 1;
        let after: usize = py_scan_single(line, 0, q, raw, state, spans);
        if state.mode == LexMode::PyString {
            return;
        }
        i = after;
        at_start = false;
    }
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            let e: usize = scan_hspace(line, i);
            push_span(spans, e, TokenKind::Plain);
            i = e;
            continue;
        }
        if b == b'#' {
            push_span(spans, n, TokenKind::Comment);
            return;
        }
        if b == b'@' && at_start {
            i = py_decorator(line, i, spans);
            at_start = false;
            continue;
        }
        if py_is_quote(b) {
            let e: usize = py_string(line, i, 0, false, state, spans);
            if state.mode == LexMode::TripleString {
                return;
            }
            i = e;
            at_start = false;
            continue;
        }
        if is_ident_start(b) {
            let pref: usize = py_prefix_len(line, i);
            if pref > 0 {
                let raw: bool = py_prefix_raw(line, i, pref);
                let e: usize = py_string(line, i, pref, raw, state, spans);
                if state.mode == LexMode::TripleString {
                    return;
                }
                i = e;
                at_start = false;
                continue;
            }
            let e: usize = scan_ident(line, i);
            if T::LIVE {
                let k = py_ident_kind(line, i, e);
                let kind = if k == TokenKind::Plain {
                    classify_ident_fallback(line, i, e)
                } else {
                    k
                };
                push_span(spans, e, kind);
            }
            i = e;
            at_start = false;
            continue;
        }
        if is_digit(b) || (b == b'.' && i + 1 < n && is_digit(line[i + 1])) {
            let e: usize = scan_number(line, i);
            push_span(spans, e, TokenKind::Number);
            i = e;
            at_start = false;
            continue;
        }
        if b >= 0x80 {
            push_span(spans, i + 1, TokenKind::Plain);
            i += 1;
            at_start = false;
            continue;
        }
        let oplen: usize = py_operator_len(line, i);
        if oplen > 1 {
            push_span(spans, i + oplen, TokenKind::Operator);
            i += oplen;
        } else if py_is_punct_char(b) {
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
        } else {
            push_span(spans, i + 1, TokenKind::Operator);
            i += 1;
        }
        at_start = false;
    }
    push_span(spans, n, TokenKind::Plain);
}
