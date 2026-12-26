//! HTML and XML.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

/// End of a markup name: identifier bytes plus the hyphen, colon and dot that appear in web
/// component, namespace and JSX-dotted names.
#[inline]
pub fn webmk_name_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n && (is_ident_cont(line[i]) || line[i] == b'-' || line[i] == b':' || line[i] == b'.')
    {
        i += 1;
    }
    i
}

/// End of a character or numeric reference (past the semicolon), or `at` when none starts there.
pub fn webmk_entity_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at + 1;
    if i < n && line[i] == b'#' {
        i += 1;
        if i < n && (line[i] == b'x' || line[i] == b'X') {
            i += 1
        }
        let start: usize = i;
        while i < n && is_hex(line[i]) {
            i += 1;
        }
        if i == start {
            return at;
        }
    } else {
        let start: usize = i;
        while i < n && (is_alpha(line[i]) || is_digit(line[i])) {
            i += 1;
        }
        if i == start || i - start > 32 {
            return at;
        }
    }
    if i < n && line[i] == b';' { i + 1 } else { at }
}

/// Scroll a comment that ends at the three-byte close sequence led by a hyphen (markup comments).
pub fn webmk_comment<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, b'-');
        if hit >= n {
            push_span(spans, n, TokenKind::Comment);
            return n;
        }
        if hit + 2 < n && line[hit + 1] == b'-' && line[hit + 2] == b'>' {
            push_span(spans, hit + 3, TokenKind::Comment);
            state.mode = LexMode::Normal;
            return hit + 3;
        }
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::Comment);
    n
}

/// Scroll an HTML bogus comment (such as `<![CDATA[` outside foreign content, which this lexer
/// does not track) through its first `>`.
pub fn webmk_bogus_comment<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let hit: usize = find_byte(line, at, n, b'>');
    if hit >= n {
        push_span(spans, n, TokenKind::Comment);
        return n;
    }
    push_span(spans, hit + 1, TokenKind::Comment);
    state.mode = LexMode::Normal;
    hit + 1
}

/// Scroll a CDATA section that ends at the three-byte close sequence led by a bracket.
pub fn webmk_cdata<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, b']');
        if hit >= n {
            push_span(spans, n, TokenKind::Plain);
            return n;
        }
        if hit + 2 < n && line[hit + 1] == b']' && line[hit + 2] == b'>' {
            push_span(spans, hit, TokenKind::Plain);
            push_span(spans, hit + 3, TokenKind::Punctuation);
            state.mode = LexMode::Normal;
            return hit + 3;
        }
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::Plain);
    n
}

/// Emit the tag name at `at` (which must start with an identifier byte) and switch to tag mode.
pub fn webmk_tag_name<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    if at >= n {
        state.mode = LexMode::MarkupTag;
        return n;
    }
    if !is_ident_start(line[at]) {
        push_span(spans, at + 1, TokenKind::Punctuation);
        state.mode = LexMode::Normal;
        return at + 1;
    }
    let end: usize = webmk_name_end(line, at);
    push_span(spans, end, TokenKind::Tag);
    state.mode = LexMode::MarkupTag;
    end
}

/// Lex an attribute value body after the opening delimiter. Closing it returns to tag mode;
/// reaching the line end saves the delimiter byte in `delim` and resumes the value on the next line.
pub fn webmk_attr_value<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let q: u8 = state.delim;
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte2(line, i, n, q, b'&');
        if hit >= n {
            push_span(spans, n, TokenKind::StringLit);
            state.mode = LexMode::AttributeValue;
            return n;
        }
        if line[hit] == q {
            push_span(spans, hit + 1, TokenKind::StringLit);
            state.mode = LexMode::MarkupTag;
            return hit + 1;
        }
        let end: usize = webmk_entity_end(line, hit);
        if end > hit {
            push_span(spans, hit, TokenKind::StringLit);
            push_span(spans, end, TokenKind::Escape);
            i = end;
        } else {
            push_span(spans, hit + 1, TokenKind::StringLit);
            i = hit + 1;
        }
    }
    push_span(spans, n, TokenKind::StringLit);
    state.mode = LexMode::AttributeValue;
    n
}

/// Resume a quoted attribute value that began on an earlier line, then keep lexing the tag.
pub fn webmk_attr_tail<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let end: usize = webmk_attr_value(line, at, state, spans);
    if end < n {
        return webmk_tag(line, end, state, spans);
    }
    n
}

/// Lex the remainder of a markup tag: attribute names, the equals sign, quoted values,
/// the self-closing slash and the closing angle bracket.
pub fn webmk_tag<T: Tokens>(line: &[u8], at: usize, state: &mut LexState, spans: &mut T) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    let mut after_eq: bool = false;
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
            state.mode = LexMode::Normal;
            return i + 1;
        }
        if c == b'/' {
            if i + 1 < n && line[i + 1] == b'>' {
                push_span(spans, i + 2, TokenKind::Punctuation);
                state.mode = LexMode::Normal;
                return i + 2;
            }
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        if c == b'=' {
            push_span(spans, i + 1, TokenKind::Operator);
            after_eq = true;
            i += 1;
            continue;
        }
        if c == b'"' || c == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            state.delim = c;
            i = webmk_attr_value(line, i + 1, state, spans);
            after_eq = false;
            continue;
        }
        if after_eq && is_ident_start(c) {
            let end: usize = webmk_name_end(line, i);
            push_span(spans, end, TokenKind::StringLit);
            i = end;
            after_eq = false;
            continue;
        }
        if is_ident_start(c) {
            let end: usize = webmk_name_end(line, i);
            push_span(spans, end, TokenKind::Property);
            i = end;
            after_eq = false;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Punctuation);
        i += 1;
        after_eq = false;
    }
    n
}

/// Lex the remainder of a doctype or processing instruction up to its closing bracket.
pub fn webmk_decl<T: Tokens>(line: &[u8], at: usize, state: &mut LexState, spans: &mut T) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let c: u8 = line[i];
        if c == b'>' {
            push_span(spans, i + 1, TokenKind::Attribute);
            state.mode = LexMode::Normal;
            return i + 1;
        }
        if c == b'"' || c == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            let (end, _) = scan_quoted(line, i, c, spans, QuoteStyle::Literal);
            i = end;
            continue;
        }
        let mut j: usize = i;
        while j < n && line[j] != b'>' && line[j] != b'"' && line[j] != b'\'' {
            j += 1;
        }
        push_span(spans, j, TokenKind::Attribute);
        i = j;
    }
    n
}

/// Lex markup text: entities, comments, CDATA, doctypes, processing instructions and tags.
pub fn webmk_text<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
    dialect: Lang,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte2(line, i, n, b'<', b'&');
        if hit >= n {
            push_span(spans, n, TokenKind::Plain);
            return n;
        }
        if line[hit] == b'&' {
            push_span(spans, hit, TokenKind::Plain);
            let end: usize = webmk_entity_end(line, hit);
            if end > hit {
                push_span(spans, end, TokenKind::Escape);
                i = end;
            } else {
                push_span(spans, hit + 1, TokenKind::Plain);
                i = hit + 1;
            }
            continue;
        }
        push_span(spans, hit, TokenKind::Plain);
        let rest: usize = n - hit;
        if rest >= 4 && slice_eq_str(line, hit, hit + 4, "<!--") {
            push_span(spans, hit + 4, TokenKind::Comment);
            state.mode = LexMode::MarkupComment;
            return hit + 4;
        }
        if rest >= 9 && slice_eq_str(line, hit, hit + 9, "<![CDATA[") {
            if dialect == Lang::Xml {
                push_span(spans, hit + 9, TokenKind::Punctuation);
                state.mode = LexMode::Cdata;
            } else {
                push_span(spans, hit + 9, TokenKind::Comment);
                state.mode = LexMode::BogusComment;
            }
            return hit + 9;
        }
        if rest >= 2 && line[hit + 1] == b'!' {
            push_span(spans, hit + 2, TokenKind::Attribute);
            state.mode = LexMode::Declaration;
            return hit + 2;
        }
        if rest >= 2 && line[hit + 1] == b'?' {
            push_span(spans, hit + 2, TokenKind::Attribute);
            state.mode = LexMode::Declaration;
            return hit + 2;
        }
        if rest >= 2 && line[hit + 1] == b'/' {
            push_span(spans, hit + 2, TokenKind::Punctuation);
            return webmk_tag_name(line, hit + 2, state, spans);
        }
        if rest >= 2 && is_ident_start(line[hit + 1]) {
            push_span(spans, hit + 1, TokenKind::Punctuation);
            return webmk_tag_name(line, hit + 1, state, spans);
        }
        push_span(spans, hit + 1, TokenKind::Plain);
        i = hit + 1;
    }
    n
}

/// Driver for HTML and XML lines.
pub fn webmk_core<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T, dialect: Lang) {
    let n: usize = line.len();
    let mut i: usize = 0;
    while i < n {
        let mode: LexMode = state.mode;
        if mode == LexMode::MarkupComment {
            i = webmk_comment(line, i, state, spans);
        } else if mode == LexMode::BogusComment {
            i = webmk_bogus_comment(line, i, state, spans);
        } else if mode == LexMode::Cdata {
            i = webmk_cdata(line, i, state, spans);
        } else if mode == LexMode::MarkupTag {
            i = webmk_tag(line, i, state, spans);
        } else if mode == LexMode::Declaration {
            i = webmk_decl(line, i, state, spans);
        } else if mode == LexMode::AttributeValue {
            i = webmk_attr_tail(line, i, state, spans);
        } else {
            i = webmk_text(line, i, state, spans, dialect);
        }
    }
    push_span(spans, n, TokenKind::Plain);
}
