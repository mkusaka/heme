//! JavaScript, TypeScript and JSX.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

/// Length-switched keyword lookup for the JS/TS core: one bucket per identifier length, then
/// direct compares, so a keyword costs the same as a non-keyword.
pub fn webjs_keyword_kind(
    line: &[u8],
    from: usize,
    to: usize,
    dialect: JsDialect,
    position: &mut JsPosition,
) -> TokenKind {
    if from >= line.len() {
        return TokenKind::Plain;
    }
    let ts: bool = matches!(dialect, JsDialect::Ts);
    let b0: u8 = line[from];
    let tag: u8 = match to - from {
        2 => {
            if kw_has_b0(0x0000410900000000u64, b0) {
                kw_tag::<2>(line, from, b"asqdoSifDinEisqofE")
            } else {
                0u8
            }
        }
        3 => {
            if kw_has_b0(0x0028282100043000u64, b0) {
                kw_tag::<3>(line, from, b"MapTNaNVSetTanytforDletKnewktryCvarK")
            } else {
                0u8
            }
        }
        4 => {
            if kw_has_b0(0x0068203400000000u64, b0) {
                kw_tag::<4>(
                    line,
                    from,
                    b"caseEelseSenumqfromKnullVthisVtrueVtypeqvoidWwithD",
                )
            } else {
                0u8
            }
        }
        5 => {
            if kw_has_b0(0x014C252700000001u64, b0) {
                kw_tag::<5>(line, from, b"ArrayTasyncKawaitkbreakCcatchDclassKconstKfalseVinferqkeyofqnevertsuperVthrowEwhileDyieldE")
            } else {
                0u8
            }
        }
        6 => {
            if kw_has_b0(0x000EF11A00020000u64, b0) {
                kw_tag::<6>(line, from, b"RecordTbiginttdeletekexportKimportKmoduleqnumbertobjecttpublicqreturnEstaticKstringtswitchDsymbolttypeofk")
            } else {
                0u8
            }
        }
        7 => {
            if kw_has_b0(0x0010803A00008000u64, b0) {
                kw_tag::<7>(
                    line,
                    from,
                    b"PromiseTbooleantdeclareqdefaultKextendsKfinallyCprivatequnknownt",
                )
            } else {
                0u8
            }
        }
        8 => {
            if kw_has_b0(0x0002402500000100u64, b0) {
                kw_tag::<8>(
                    line,
                    from,
                    b"InfinityVabstractqcontinueCfunctionKoverrideqreadonlyq",
                )
            } else {
                0u8
            }
        }
        9 => kw_tag::<9>(
            line,
            from,
            b"interfaceqnamespaceqprotectedqsatisfiesqundefinedV",
        ),
        10 => kw_tag::<10>(line, from, b"implementsqinstanceofk"),
        _ => 0u8,
    };
    match tag {
        b'K' => TokenKind::Keyword,
        b'k' => {
            *position = JsPosition::ExpectValue;
            TokenKind::Keyword
        }
        b'C' => TokenKind::Control,
        b'E' => {
            *position = JsPosition::ExpectValue;
            TokenKind::Control
        }
        b'D' => {
            *position = JsPosition::Condition;
            TokenKind::Control
        }
        b'S' => {
            *position = JsPosition::Statement;
            TokenKind::Control
        }
        b'T' => TokenKind::TypeName,
        b'V' => TokenKind::Constant,
        b'W' => {
            *position = JsPosition::ExpectValue;
            if ts {
                TokenKind::TypeName
            } else {
                TokenKind::Keyword
            }
        }
        b'q' => {
            if ts {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            }
        }
        b't' => {
            if ts {
                TokenKind::TypeName
            } else {
                TokenKind::Plain
            }
        }
        _ => TokenKind::Plain,
    }
}

/// Classify one JS/TS identifier: property after a dot, then keyword, then the shared fallback
/// (call target, SCREAMING constant, leading-uppercase type, else plain).
#[inline(always)]
pub fn webjs_ident_kind(
    line: &[u8],
    from: usize,
    to: usize,
    dialect: JsDialect,
    position: &mut JsPosition,
) -> TokenKind {
    let after_dot = *position == JsPosition::Property;
    *position = JsPosition::AfterValue;
    if after_dot {
        let after: usize = scan_hspace(line, to);
        if after < line.len() && line[after] == b'(' {
            return TokenKind::Function;
        }
        return TokenKind::Property;
    }
    let slen: usize = to - from;
    if (2..=10).contains(&slen) {
        let kw: TokenKind = webjs_keyword_kind(line, from, to, dialect, position);
        if !(matches!(kw, TokenKind::Plain)) {
            return kw;
        }
    }
    classify_ident_fallback(line, from, to)
}

/// End of the JS/TS operator starting at `at` (always at least one byte).
pub fn webjs_operator_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let c: u8 = line[at];
    if at + 1 >= n {
        return at + 1;
    }
    let d: u8 = line[at + 1];
    if c == b'=' && d == b'>' {
        return at + 2;
    }
    let arith: bool = c == b'=' || c == b'+' || c == b'-' || c == b'*' || c == b'/' || c == b'%';
    let bits: bool = c == b'!' || c == b'<' || c == b'>' || c == b'&' || c == b'|' || c == b'^';
    if (arith || bits) && d == b'=' {
        if at + 2 < n && line[at + 2] == b'=' {
            return at + 3;
        }
        return at + 2;
    }
    if (c == b'&' && d == b'&') || (c == b'|' && d == b'|') || (c == b'?' && d == b'?') {
        return at + 2;
    }
    if c == b'?' && d == b'.' {
        return at + 2;
    }
    if c == b'*' && d == b'*' {
        return at + 2;
    }
    if (c == b'<' && d == b'<') || (c == b'>' && d == b'>') {
        if at + 2 < n && line[at + 2] == b'=' {
            return at + 3;
        }
        return at + 2;
    }
    at + 1
}

/// Closing tags can follow text. Openers need a value position, and a TS
/// generic parameter list must leave the following code in the JS scanner.
pub fn webjs_jsx_at(line: &[u8], i: usize, position: JsPosition, dialect: JsDialect) -> bool {
    let n = line.len();
    if i + 1 >= n {
        return false;
    }
    let a = line[i + 1];
    if a == b'/' {
        return i + 2 < n && (line[i + 2] == b'>' || is_ident_start(line[i + 2]));
    }
    let line_start = scan_hspace(line, 0) == i;
    if !line_start
        && !(matches!(
            position,
            JsPosition::ExpectValue | JsPosition::Statement | JsPosition::AfterTag
        ))
    {
        return false;
    }
    if a == b'>' {
        return true;
    }
    if !is_ident_start(a) {
        return false;
    }
    if matches!(dialect, JsDialect::Js) {
        return true;
    }
    let end = scan_ident(line, i + 1);
    let next = scan_hspace(line, end);
    if next >= n {
        return true;
    }
    if line[next] == b',' || slice_eq_b(line, next, scan_ident(line, next), b"extends") {
        return false;
    }
    if line[next] == b'>' && a.is_ascii_uppercase() {
        let after = scan_hspace(line, next + 1);
        if after < n && line[after] == b'(' {
            return false;
        }
    }
    true
}

/// Lex a braced expression island inside a JSX tag without touching the multi-line state: a
/// template literal written in the island, and a `${...}` island written in that template, nest
/// alternately, so a brace inside a template never closes the attribute (`<div x={`a}b`}>` stays
/// one island) and a literal that runs past the line ends the island at `line.len()`.
///
/// The nesting lives on an explicit heap stack, never on the OS stack: each open template saves
/// the brace depth of the expression island it suspended, and the closing backtick restores it.
/// Only that backtick pops a frame, so a `}` closing an island inside a template hands the scanner
/// back to the template (`<div style={{ a: `${w}px`, b: `${t}px` }} />` restores depth two, then
/// one) instead of spending a frame of its own. One flat loop over those frames keeps the cost
/// linear in the line's bytes at any depth, so 200,000 nested `${` islands lex in one pass on any
/// stack size.
pub fn webjs_jsx_expr<T: Tokens>(line: &[u8], at: usize, spans: &mut T) -> usize {
    let n: usize = line.len();
    let mut i: usize = at + 1;
    let mut level: usize = 1;
    let mut in_template: bool = false;
    // One entry per template literal open around `i`: the brace depth of the expression island
    // that literal suspended. The last entry is the innermost one.
    let mut saved: Vec<usize> = Vec::new();
    while i < n {
        if in_template {
            let hit: usize = find_byte3(line, i, n, WEB_TICK, WEB_BSLASH, WEB_DOLLAR);
            if hit >= n {
                push_span(spans, n, TokenKind::StringLit);
                return n;
            }
            let b: u8 = line[hit];
            if b == WEB_TICK {
                push_span(spans, hit + 1, TokenKind::StringLit);
                i = hit + 1;
                in_template = false;
                let Some(outer) = saved.pop() else {
                    return i;
                };
                level = outer;
                continue;
            }
            if b == WEB_BSLASH {
                push_span(spans, hit, TokenKind::StringLit);
                let esc_end: usize = if hit + 1 < n { hit + 2 } else { n };
                push_span(spans, esc_end, TokenKind::Escape);
                i = esc_end;
                continue;
            }
            if hit + 1 < n && line[hit + 1] == b'{' {
                push_span(spans, hit, TokenKind::StringLit);
                push_span(spans, hit + 2, TokenKind::Punctuation);
                i = hit + 2;
                level = 1;
                in_template = false;
                continue;
            }
            push_span(spans, hit + 1, TokenKind::StringLit);
            i = hit + 1;
            continue;
        }
        // Not in a template: lex the expression island itself.
        let c: u8 = line[i];
        if c == b' ' || c == b'\t' || c == b'\r' {
            let ws: usize = web_space_end(line, i);
            push_span(spans, ws, TokenKind::Plain);
            i = ws;
            continue;
        }
        if c == b'{' {
            level += 1;
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        if c == b'}' {
            level -= 1;
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            // An island that closes inside a template hands the scanner back to that template: only
            // the template's own closing backtick pops the frame it saved.
            if level == 0 {
                if saved.is_empty() {
                    return i;
                }
                in_template = true;
            }
            continue;
        }
        if c == b'"' || c == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            i = lex_quoted_string(line, i, c, spans);
            continue;
        }
        if c == WEB_TICK {
            push_span(spans, i + 1, TokenKind::StringLit);
            saved.push(level);
            i += 1;
            in_template = true;
            continue;
        }
        if is_ident_start(c) {
            let end: usize = scan_ident(line, i);
            push_span(spans, end, TokenKind::Property);
            i = end;
            continue;
        }
        if is_digit(c) {
            let end: usize = scan_number(line, i);
            push_span(spans, end, TokenKind::Number);
            i = end;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Punctuation);
        i += 1;
    }
    n
}

/// Speculatively scan a regex literal starting at the opening `/` at `at`. A regex cannot cross
/// a line, and only an unescaped slash outside a class ends it. Only failed probes deduct scanned
/// bytes from `fail_budget`, and each probe stops when `fail_budget` reaches zero.
pub fn webjs_regex_end_budgeted(line: &[u8], at: usize, fail_budget: &mut usize) -> Option<usize> {
    let n = line.len();
    if *fail_budget == 0 || at >= n || n - at <= 1 {
        return None;
    }
    let from = at + 1;
    let limit = if *fail_budget < n - from {
        from + *fail_budget
    } else {
        n
    };
    let mut i = from;
    let mut in_class = false;
    while i < limit {
        let b = line[i];
        i += 1;
        if b == WEB_BSLASH {
            if i >= limit {
                break;
            }
            i += 1;
        } else if b == b'[' {
            in_class = true;
        } else if b == b']' {
            in_class = false;
        } else if b == b'/' && !in_class {
            while i < n && is_alpha(line[i]) {
                i += 1
            }
            return Some(i);
        }
    }
    let spent = i - from;
    *fail_budget = (*fail_budget).saturating_sub(spent);
    None
}

/// Lex one line of ordinary JS/TS code, and of a template interpolation. Returns the
/// offset at which the active mode changed, so the driver can switch scanners.
#[allow(clippy::too_many_arguments)]
pub fn webjs_code<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
    dialect: JsDialect,
    position: &mut JsPosition,
    regex_budget: &mut usize,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let c: u8 = line[i];
        if c == b' ' || c == b'\t' || c == b'\r' {
            let ws: usize = web_space_end(line, i);
            push_span(spans, ws, TokenKind::Plain);
            i = ws;
            continue;
        }
        if c == b'/' && i + 1 < n {
            let d: u8 = line[i + 1];
            if d == b'/' {
                push_span(spans, n, TokenKind::Comment);
                return n;
            }
            if d == b'*' {
                push_span(spans, i, TokenKind::Plain);
                state.resume = state.mode;
                state.mode = LexMode::BlockComment;
                return web_comment_star(line, i + 2, state, spans);
            }
            if (*position == JsPosition::ExpectValue || *position == JsPosition::Statement)
                && (i == 0 || line[i - 1] != b'<')
                && let Some(end) = webjs_regex_end_budgeted(line, i, regex_budget)
            {
                push_span(spans, end, TokenKind::StringLit);
                *position = JsPosition::AfterValue;
                i = end;
                continue;
            }
        }
        if c == WEB_TICK {
            if state.mode == LexMode::Interpolation {
                if state.template_nesting < WEB_NEST_MAX {
                    state.extra = web_nest_pack(state.extra, state.template_nesting, state.depth);
                    state.template_nesting += 1;
                } else {
                    // Past `WEB_NEST_MAX`, scan the nested template literal flat on this line
                    // instead of dropping the enclosing interpolation's brace depth.
                    push_span(spans, i + 1, TokenKind::StringLit);
                    i = lex_quoted_string(line, i, WEB_TICK, spans);
                    *position = JsPosition::AfterValue;
                    continue;
                }
            }
            push_span(spans, i + 1, TokenKind::StringLit);
            state.mode = LexMode::Template;
            return i + 1;
        }
        if c == b'"' || c == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            i = lex_quoted_string(line, i, c, spans);
            *position = JsPosition::AfterValue;
            continue;
        }
        if c == b'}' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            if state.mode == LexMode::Interpolation {
                if state.depth > 0 && state.depth < WEB_BRACE_OVERFLOW {
                    state.depth -= 1
                }
                if state.depth == 0 {
                    state.mode = LexMode::Template;
                    return i + 1;
                }
            }
            *position = if (state.js_blocks & 1) != 0 {
                JsPosition::Statement
            } else {
                JsPosition::AfterValue
            };
            state.js_blocks >>= 1;
            i += 1;
            continue;
        }
        if c == b'{' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            if state.mode == LexMode::Interpolation && state.depth < WEB_BRACE_OVERFLOW {
                state.depth += 1
            }
            let block = !(matches!(*position, JsPosition::ExpectValue | JsPosition::AfterTag));
            state.js_blocks <<= 1;
            if block {
                state.js_blocks |= 1
            }
            *position = if block {
                JsPosition::Statement
            } else {
                JsPosition::ExpectValue
            };
            i += 1;
            continue;
        }
        if c == b'<' && webjs_jsx_at(line, i, *position, dialect) {
            let open = if line[i + 1] == b'/' { i + 2 } else { i + 1 };
            push_span(spans, open, TokenKind::Punctuation);
            let name_end: usize = if open < n && is_ident_start(line[open]) {
                scan_ident(line, open)
            } else {
                open
            };
            if name_end > open {
                push_span(spans, name_end, TokenKind::Tag)
            }
            state.resume = state.mode;
            state.mode = LexMode::JsxTag;
            return name_end;
        }
        if c == b'@' && i + 1 < n && is_ident_start(line[i + 1]) {
            let end: usize = scan_ident(line, i + 1);
            push_span(spans, end, TokenKind::Attribute);
            i = end;
            *position = JsPosition::AfterValue;
            continue;
        }
        if c == b'#' && i + 1 < n && is_ident_start(line[i + 1]) {
            let end: usize = scan_ident(line, i + 1);
            push_span(spans, end, TokenKind::Property);
            i = end;
            *position = JsPosition::AfterValue;
            continue;
        }
        if is_ident_start(c) {
            let end: usize = scan_ident(line, i);
            let kind = webjs_ident_kind(line, i, end, dialect, position);
            push_span(spans, end, kind);
            i = end;
            continue;
        }
        if is_digit(c) || (c == b'.' && i + 1 < n && is_digit(line[i + 1])) {
            let end: usize = scan_number(line, i);
            push_span(spans, end, TokenKind::Number);
            i = end;
            *position = JsPosition::AfterValue;
            continue;
        }
        if c == b';'
            || c == b','
            || c == b'('
            || c == b')'
            || c == b'['
            || c == b']'
            || c == b'.'
            || c == b':'
        {
            push_span(spans, i + 1, TokenKind::Punctuation);
            if c == b'(' {
                state.js_conditions <<= 1;
                if *position == JsPosition::Condition {
                    state.js_conditions |= 1
                }
                *position = JsPosition::ExpectValue;
            } else if c == b')' {
                *position = if (state.js_conditions & 1) != 0 {
                    JsPosition::Statement
                } else {
                    JsPosition::AfterValue
                };
                state.js_conditions >>= 1;
            } else if c == b';' {
                *position = JsPosition::Statement;
            } else {
                *position = if c == b'.' {
                    JsPosition::Property
                } else if c == b']' {
                    JsPosition::AfterValue
                } else {
                    JsPosition::ExpectValue
                };
            }
            i += 1;
            continue;
        }
        if (c == b'+' || c == b'-') && i + 1 < n && line[i + 1] == c {
            // Prefix and postfix updates both preserve the current slash context.
            i += 2;
        } else {
            let op_end = webjs_operator_end(line, i);
            *position = if c == b'?' && line[op_end - 1] == b'.' {
                JsPosition::Property
            } else if c == WEB_DOLLAR
                || c >= 0x80
                || (c == b'!'
                    && op_end == i + 1
                    && (matches!(dialect, JsDialect::Ts))
                    && (matches!(*position, JsPosition::AfterValue | JsPosition::AfterTag)))
            {
                JsPosition::AfterValue
            } else {
                JsPosition::ExpectValue
            };
            i = op_end;
        }
        push_span(spans, i, TokenKind::Operator);
    }
    n
}

/// Lex the body of a multi-line template literal. Scan for the closing tick, an
/// escape or a dollar sign; a dollar sign opening an interpolation switches back to code.
pub fn webjs_template<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
    position: &mut JsPosition,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte3(line, i, n, WEB_TICK, WEB_BSLASH, WEB_DOLLAR);
        if hit >= n {
            push_span(spans, n, TokenKind::StringLit);
            return n;
        }
        let b: u8 = line[hit];
        if b == WEB_TICK {
            *position = JsPosition::AfterValue;
            push_span(spans, hit + 1, TokenKind::StringLit);
            if state.template_nesting > 0 {
                state.template_nesting -= 1;
                if state.template_nesting < WEB_NEST_MAX {
                    state.depth = web_nest_unpack(state.extra, state.template_nesting);
                } else {
                    // An unsaved parent depth cannot be restored safely; keep the sticky sentinel.
                    state.depth = WEB_BRACE_OVERFLOW;
                }
                state.mode = LexMode::Interpolation;
            } else {
                state.mode = LexMode::Normal;
                state.depth = 0;
                state.extra = 0;
            }
            return hit + 1;
        }
        if b == WEB_BSLASH {
            push_span(spans, hit, TokenKind::StringLit);
            let esc_end: usize = if hit + 1 < n { hit + 2 } else { n };
            push_span(spans, esc_end, TokenKind::Escape);
            i = esc_end;
            continue;
        }
        if hit + 1 < n && line[hit + 1] == b'{' {
            push_span(spans, hit, TokenKind::StringLit);
            push_span(spans, hit + 2, TokenKind::Punctuation);
            state.mode = LexMode::Interpolation;
            *position = JsPosition::ExpectValue;
            state.depth = 1;
            return hit + 2;
        }
        push_span(spans, hit + 1, TokenKind::StringLit);
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Lex the remainder of a JSX open or close tag.
pub fn webjs_tag<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
    position: &mut JsPosition,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let c: u8 = line[i];
        if c == b' ' || c == b'\t' || c == b'\r' {
            let ws: usize = web_space_end(line, i);
            push_span(spans, ws, TokenKind::Plain);
            i = ws;
            continue;
        }
        if c == b'>' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            *position = JsPosition::AfterTag;
            state.mode = state.resume;
            state.resume = LexMode::Normal;
            return i + 1;
        }
        if c == b'/' && i + 1 < n && line[i + 1] == b'>' {
            push_span(spans, i + 2, TokenKind::Punctuation);
            *position = JsPosition::AfterTag;
            state.mode = state.resume;
            state.resume = LexMode::Normal;
            return i + 2;
        }
        if c == b'=' {
            push_span(spans, i + 1, TokenKind::Operator);
            i += 1;
            continue;
        }
        if c == b'"' || c == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            i = lex_quoted_string(line, i, c, spans);
            continue;
        }
        if c == b'{' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            i = webjs_jsx_expr(line, i, spans);
            continue;
        }
        if is_ident_start(c) {
            let end: usize = scan_ident(line, i);
            push_span(spans, end, TokenKind::Property);
            i = end;
            continue;
        }
        if is_digit(c) {
            let end: usize = scan_number(line, i);
            push_span(spans, end, TokenKind::Number);
            i = end;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Punctuation);
        i += 1;
    }
    n
}

/// Driver for TypeScript, TSX, JavaScript and JSX lines.
pub fn webjs_core<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T, dialect: JsDialect) {
    let n: usize = line.len();
    let mut i: usize = 0;
    let mut position = state.js_position;
    let mut regex_budget: usize = WEB_REGEX_PROBE_CAP;
    while i < n {
        let mode: LexMode = state.mode;
        if mode == LexMode::BlockComment {
            i = web_comment_star(line, i, state, spans);
        } else if mode == LexMode::Template {
            i = webjs_template(line, i, state, spans, &mut position);
        } else if mode == LexMode::JsxTag {
            i = webjs_tag(line, i, state, spans, &mut position);
        } else {
            i = webjs_code(
                line,
                i,
                state,
                spans,
                dialect,
                &mut position,
                &mut regex_budget,
            );
        }
    }
    state.js_position = position;
    push_span(spans, n, TokenKind::Plain);
}
