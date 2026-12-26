//! CSS, and the helpers shared by the web lexers.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

/// Which keyword table the shared JS core uses: `Ts` adds the TypeScript-only declarations,
/// modifiers and primitive type names on top of the JavaScript set.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JsDialect {
    Ts,
    Js,
}

/// The template-literal delimiter.
pub const WEB_TICK: u8 = b'`';
/// The escape lead byte inside JS/TS strings and template literals.
pub const WEB_BSLASH: u8 = b'\\';
/// The interpolation lead byte inside template literals.
pub const WEB_DOLLAR: u8 = b'$';
/// Deepest template interpolation whose brace depth is saved across a line boundary.
pub const WEB_NEST_MAX: usize = 4;
/// Maximum failed regex-probe lookahead bytes shared across a JS/TS line.
pub const WEB_REGEX_PROBE_CAP: usize = 1024;
/// Sticky overflow sentinel for active template interpolation brace depth (`u16::MAX`).
/// Once saturated, closing braces do not decrement the counter so an interpolation cannot
/// unwind early.
pub const WEB_BRACE_OVERFLOW: u16 = 0xFFFF;
/// Sticky byte marker in `LexState.extra` for packed brace depths `>= 255`; unpacking it
/// restores `WEB_BRACE_OVERFLOW`.
pub const WEB_NEST_OVERFLOW: u32 = 255;
/// End of the run of horizontal whitespace and carriage returns starting at `at`.
#[inline]
pub fn web_space_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n && (line[i] == b' ' || line[i] == b'\t' || line[i] == b'\r') {
        i += 1;
    }
    i
}

/// Scan the tail of a comment that ends at the two-byte close sequence led by an asterisk
/// (JS, TS and CSS block comments). Resume the enclosing interpolation or declaration block.
pub fn web_comment_star<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, b'*');
        if hit >= n {
            push_span(spans, n, TokenKind::Comment);
            return n;
        }
        if hit + 1 < n && line[hit + 1] == b'/' {
            push_span(spans, hit + 2, TokenKind::Comment);
            state.mode = state.resume;
            state.resume = LexMode::Normal;
            return hit + 2;
        }
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::Comment);
    n
}

/// Save `depth` in the four-slot byte stack carried by `extra` (one byte per template level).
/// Depths of `WEB_NEST_OVERFLOW` (255) or more pack as `WEB_NEST_OVERFLOW` so unpacking restores
/// the sticky `WEB_BRACE_OVERFLOW` sentinel instead of clamping to 255.
#[inline]
pub fn web_nest_pack(extra: u32, slot: usize, depth: u16) -> u32 {
    let sh: u32 = (slot as u32) * 8;
    let d32: u32 = depth as u32;
    let d: u32 = if d32 >= WEB_NEST_OVERFLOW {
        WEB_NEST_OVERFLOW
    } else {
        d32
    };
    (extra & !(255u32 << sh)) | (d << sh)
}

/// Read back the brace depth saved for template level `slot`, restoring `WEB_BRACE_OVERFLOW`
/// when that slot saturated.
#[inline]
pub fn web_nest_unpack(extra: u32, slot: usize) -> u16 {
    let sh: u32 = (slot as u32) * 8;
    let raw: u32 = (extra >> sh) & 255u32;
    if raw == WEB_NEST_OVERFLOW {
        WEB_BRACE_OVERFLOW
    } else {
        raw as u16
    }
}

/// End of a CSS identifier: identifier bytes plus the hyphen of vendor prefixes and custom properties.
#[inline(always)]
pub fn webcss_ident_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n && (is_ident_cont(line[i]) || line[i] == b'-') {
        i += 1;
    }
    i
}

/// Whether a hex run of this length spells a CSS color (3, 4, 6 or 8 digits).
#[inline]
pub fn webcss_color_len(d: usize) -> bool {
    d == 3 || d == 4 || d == 6 || d == 8
}

/// End of a CSS number: the shared numeric scan plus a trailing percent sign. Units are already
/// swallowed by the identifier-continuation tail of `scan_number`.
#[inline]
pub fn webcss_number_end(line: &[u8], at: usize) -> usize {
    let end: usize = scan_number(line, at);
    if end < line.len() && line[end] == b'%' {
        end + 1
    } else {
        end
    }
}

/// Lex a hash run: a color constant inside a declaration block, otherwise an id selector.
pub fn webcss_hash<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at + 1;
    while i < n && is_hex(line[i]) {
        i += 1;
    }
    let bounded: bool = i >= n || (!is_ident_cont(line[i]) && line[i] != b'-');
    if state.mode == LexMode::CssBlock && bounded && webcss_color_len(i - at - 1) {
        push_span(spans, i, TokenKind::Constant);
        return i;
    }
    let end: usize = webcss_ident_end(line, at + 1);
    push_span(spans, end, TokenKind::Tag);
    end
}

/// Lex one line of a CSS rule outside a comment. Normal is selector context, CssBlock a declaration
/// block (brace depth in `depth`, value context in `css_value`).
pub fn webcss_line<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    let mut paren: u32 = 0;
    while i < n {
        let c: u8 = line[i];
        if c == b'/' && i + 1 < n && line[i + 1] == b'*' {
            push_span(spans, i, TokenKind::Plain);
            state.resume = state.mode;
            state.mode = LexMode::BlockComment;
            return web_comment_star(line, i + 2, state, spans);
        }
        if c == b' ' || c == b'\t' || c == b'\r' {
            let ws: usize = web_space_end(line, i);
            push_span(spans, ws, TokenKind::Plain);
            i = ws;
            continue;
        }
        if c == b'{' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            if state.depth < u16::MAX {
                state.depth += 1
            }
            state.mode = LexMode::CssBlock;
            state.css_value = false;
            i += 1;
            continue;
        }
        if c == b'}' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            if state.depth > 0 {
                state.depth -= 1
            }
            if state.depth == 0 {
                state.mode = LexMode::Normal
            }
            state.css_value = false;
            i += 1;
            continue;
        }
        if c == b';' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            state.css_value = false;
            i += 1;
            continue;
        }
        if c == b'"' || c == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            i = lex_quoted_string(line, i, c, spans);
            continue;
        }
        if c == b'!' {
            if slice_starts_b(line, i, b"!important") {
                push_span(spans, i + 10, TokenKind::Keyword);
                i += 10;
            } else {
                push_span(spans, i + 1, TokenKind::Operator);
                i += 1;
            }
            continue;
        }
        if c == b'@' && i + 1 < n && is_ident_start(line[i + 1]) {
            let end: usize = webcss_ident_end(line, i + 1);
            push_span(spans, end, TokenKind::Attribute);
            i = end;
            continue;
        }
        if c == b'-' && i + 1 < n && line[i + 1] == b'-' {
            let end: usize = webcss_ident_end(line, i);
            push_span(spans, end, TokenKind::Variable);
            i = end;
            continue;
        }
        if c == b'#' {
            i = webcss_hash(line, i, state, spans);
            continue;
        }
        if c == b'.' && i + 1 < n && is_digit(line[i + 1]) {
            let end: usize = webcss_number_end(line, i);
            push_span(spans, end, TokenKind::Number);
            i = end;
            continue;
        }
        if c == b'.' && i + 1 < n && is_ident_start(line[i + 1]) && paren == 0 {
            let end: usize = webcss_ident_end(line, i + 1);
            push_span(spans, end, TokenKind::Function);
            i = end;
            continue;
        }
        if c == b':' {
            if state.mode == LexMode::Normal {
                let mut colon_end: usize = i + 1;
                if colon_end < n && line[colon_end] == b':' {
                    colon_end += 1
                }
                let name_end: usize = if colon_end < n && is_ident_start(line[colon_end]) {
                    webcss_ident_end(line, colon_end)
                } else {
                    colon_end
                };
                let kind: TokenKind = if slice_eq_b(line, colon_end, name_end, b"root") {
                    TokenKind::Variable
                } else {
                    TokenKind::Attribute
                };
                push_span(spans, name_end, kind);
                i = name_end;
            } else {
                push_span(spans, i + 1, TokenKind::Punctuation);
                state.css_value = true;
                i += 1;
            }
            continue;
        }
        if is_digit(c) {
            let end: usize = webcss_number_end(line, i);
            push_span(spans, end, TokenKind::Number);
            i = end;
            continue;
        }
        if is_ident_start(c) {
            let end: usize = webcss_ident_end(line, i);
            let after: usize = scan_hspace(line, end);
            let kind: TokenKind = if after < n && line[after] == b'(' {
                TokenKind::Function
            } else if paren > 0 || state.mode == LexMode::CssBlock {
                if after < n && line[after] == b':' {
                    TokenKind::Property
                } else if state.css_value {
                    TokenKind::Constant
                } else {
                    TokenKind::Tag
                }
            } else {
                TokenKind::Tag
            };
            push_span(spans, end, kind);
            i = end;
            continue;
        }
        if c == b'(' {
            paren += 1;
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        if c == b')' {
            paren = paren.saturating_sub(1);
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Punctuation);
        i += 1;
    }
    n
}

/// Driver for CSS lines.
pub fn webcss_core<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    let mut i: usize = 0;
    while i < n {
        if state.mode == LexMode::BlockComment {
            i = web_comment_star(line, i, state, spans);
        } else {
            i = webcss_line(line, i, state, spans);
        }
    }
    push_span(spans, n, TokenKind::Plain);
}
