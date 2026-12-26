//! JSON, YAML and TOML.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

// JSON

pub fn lx_scan_json_number(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    if i < n && line[i] == b'-' {
        i += 1;
    }
    while i < n && is_digit(line[i]) {
        i += 1;
    }
    if i < n && line[i] == b'.' {
        i += 1;
        while i < n && is_digit(line[i]) {
            i += 1;
        }
    }
    if i < n && (line[i] == b'e' || line[i] == b'E') {
        let mut j: usize = i + 1;
        if j < n && (line[j] == b'+' || line[j] == b'-') {
            j += 1;
        }
        if j < n && is_digit(line[j]) {
            i = j + 1;
            while i < n && is_digit(line[i]) {
                i += 1;
            }
        }
    }
    i
}

#[inline(always)]
pub fn lx_json_const(line: &[u8], from: usize, to: usize) -> bool {
    slice_eq_b(line, from, to, b"true")
        || slice_eq_b(line, from, to, b"false")
        || slice_eq_b(line, from, to, b"null")
}

pub fn lex_json_line<T: Tokens>(line: &[u8], spans: &mut T) {
    let n: usize = line.len();
    let mut i: usize = 0;
    let mut gap: bool = false;
    while i < n {
        let b: u8 = line[i];
        if b == b'"' {
            if gap {
                push_span(spans, i, TokenKind::Plain);
                gap = false
            }
            let mut j: usize = i + 1;
            let mut send: usize = n;
            let mut esc: bool = false;
            let lim: usize = if n - j < 24 { n } else { j + 24 };
            while j < lim {
                let c: u8 = line[j];
                if c == b'"' {
                    send = j + 1;
                    break;
                }
                if c == b'\\' {
                    esc = true;
                    break;
                }
                j += 1;
            }
            if send == n && !esc && j < n {
                let hit: usize = find_byte2(line, j, n, b'"', b'\\');
                if hit < n {
                    if line[hit] == b'"' {
                        send = hit + 1
                    } else {
                        esc = true
                    }
                }
            }
            if esc {
                let (se, _): (usize, bool) =
                    scan_quoted(line, i, b'"', &mut Discard, QuoteStyle::Escaped);
                send = se;
            }
            let is_key: bool = if send < n {
                let nb: u8 = line[send];
                if nb == b':' {
                    true
                } else if nb == b',' || nb == b'}' || nb == b']' {
                    false
                } else {
                    let after: usize = scan_hspace(line, send);
                    after < n && line[after] == b':'
                }
            } else {
                false
            };
            if is_key {
                push_span(spans, send, TokenKind::Property);
                i = send;
            } else if esc {
                i = lex_quoted_string(line, i, b'"', spans);
            } else {
                push_span(spans, send, TokenKind::StringLit);
                i = send;
            }
        } else if b == b':' || b == b',' || b == b'{' || b == b'}' || b == b'[' || b == b']' {
            if gap {
                push_span(spans, i, TokenKind::Plain);
                gap = false
            }
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
        } else if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            gap = true;
        } else if b == b'-' || is_digit(b) {
            if gap {
                push_span(spans, i, TokenKind::Plain);
                gap = false
            }
            i = lx_scan_json_number(line, i);
            push_span(spans, i, TokenKind::Number);
        } else if is_ident_start(b) {
            let e: usize = scan_ident(line, i + 1);
            if gap {
                push_span(spans, i, TokenKind::Plain);
                gap = false
            }
            if lx_json_const(line, i, e) {
                push_span(spans, e, TokenKind::Constant);
            } else {
                push_span(spans, e, TokenKind::Plain);
            }
            i = e;
        } else {
            i += 1;
            gap = true;
        }
    }
    if gap {
        push_span(spans, n, TokenKind::Plain)
    }
}

// YAML

/// A block header has at most one chomping sign and one nonzero indent, in either order.
pub fn lx_yaml_ind_end(line: &[u8], from: usize) -> usize {
    let n = line.len();
    let mut j = from;
    let sign = j < n && (line[j] == b'+' || line[j] == b'-');
    if sign {
        j += 1
    }
    if j < n && line[j] >= b'1' && line[j] <= b'9' {
        j += 1
    }
    if !sign && j < n && (line[j] == b'+' || line[j] == b'-') {
        j += 1
    }
    j
}

pub const YAML_PLAIN_STOP_LO: u64 = 0x440014E700003E00u64;
pub const YAML_PLAIN_STOP_HI: u64 = 0x3800000128000001u64;
#[inline(always)]
pub fn lx_scan_plain(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let b: u8 = line[i];
        let stops = match b {
            0..64 => YAML_PLAIN_STOP_LO,
            64..128 => YAML_PLAIN_STOP_HI,
            _ => 0,
        };
        if stops >> (b & 63) & 1 != 0 {
            return i;
        }
        i += 1;
    }
    i
}

pub fn lx_scan_tag(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n
        && !is_space(line[i])
        && line[i] != b','
        && line[i] != b'['
        && line[i] != b']'
        && line[i] != b'{'
        && line[i] != b'}'
    {
        i += 1;
    }
    i
}

#[inline(always)]
pub fn lx_yaml_const(line: &[u8], from: usize, to: usize) -> bool {
    let slen: usize = to - from;
    if !(2..=5).contains(&slen) || from > line.len() || slen > line.len() - from {
        return false;
    }
    let mut buf: [u8; 16] = [0; 16];
    kw_to_upper16(line, from, slen, &mut buf);
    match slen {
        2 => kw_tag::<2>(&buf, 0, b"NOKONK") != 0u8,
        3 => kw_tag::<3>(&buf, 0, b"NILKOFFKYESK") != 0u8,
        4 => kw_tag::<4>(&buf, 0, b"NULLKTRUEK") != 0u8,
        5 => slice_eq_b(&buf, 0, 5, b"FALSE"),
        _ => false,
    }
}

pub fn lx_yaml_numberish(line: &[u8], from: usize, to: usize) -> bool {
    let mut has_digit: bool = false;
    let mut i: usize = from;
    while i < to {
        let b: u8 = line[i];
        if is_digit(b) {
            has_digit = true;
        } else if b == b'_'
            || b == b'.'
            || b == b':'
            || b == b'-'
            || b == b'+'
            || b == b'e'
            || b == b'E'
            || b == b'T'
            || b == b'Z'
            || b == b't'
            || b == b'z'
            || b == b'x'
            || b == b'X'
            || b == b'o'
            || b == b'O'
            || b == b'b'
            || b == b'B'
            || (b'a'..=b'f').contains(&b)
            || (b'A'..=b'F').contains(&b)
        {
        } else {
            return false;
        }
        i += 1;
    }
    has_digit
}

pub fn lx_yaml_plain_kind(line: &[u8], from: usize, to: usize) -> TokenKind {
    if to <= from {
        return TokenKind::Plain;
    }
    if lx_yaml_const(line, from, to) {
        return TokenKind::Constant;
    }
    let b: u8 = line[from];
    let numeric_start: bool = is_digit(b)
        || ((b == b'-' || b == b'+' || b == b'.') && from + 1 < to && is_digit(line[from + 1]));
    if numeric_start && lx_yaml_numberish(line, from, to) {
        return TokenKind::Number;
    }
    TokenKind::Plain
}

pub fn lex_yaml_line<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    let first_indent: usize = scan_hspace(line, 0);
    if state.mode == LexMode::YamlScalar {
        if first_indent >= n || first_indent > (state.depth as usize) {
            push_span(spans, n, TokenKind::StringLit);
            return;
        }
        *state = lex_state_normal();
    }
    let mut i: usize = 0;
    let mut bol: bool = true;
    let mut value_start = true;
    while i < n {
        let b: u8 = line[i];
        if is_space(b) {
            i += 1;
            continue;
        }
        push_span(spans, i, TokenKind::Plain);
        let can_open = value_start;
        value_start = false;
        if b == b'#' && (i == 0 || is_space(line[i - 1])) {
            push_span(spans, n, TokenKind::Comment);
            return;
        } else if bol
            && i + 3 <= n
            && (b == b'-' || b == b'.')
            && line[i + 1] == b
            && line[i + 2] == b
            && (i + 3 >= n || is_space(line[i + 3]))
        {
            push_span(spans, i + 3, TokenKind::Tag);
            value_start = b == b'-';
            i += 3;
            bol = false;
        } else if can_open && (b == b'-' || b == b'?') && (i + 1 >= n || is_space(line[i + 1])) {
            push_span(spans, i + 1, TokenKind::Punctuation);
            value_start = true;
            i += 1;
            bol = false;
        } else if can_open && (b == b'|' || b == b'>') {
            let j: usize = lx_yaml_ind_end(line, i + 1);
            let k: usize = scan_hspace(line, j);
            if k >= n || (k > j && line[k] == b'#') {
                push_span(spans, j, TokenKind::Punctuation);
                *state = lex_state_normal();
                state.mode = LexMode::YamlScalar;
                state.delim = b;
                state.depth = lex_width(first_indent);
                i = j;
                bol = false;
            } else {
                i += 1;
            }
        } else if b == b'&' || b == b'*' {
            value_start = can_open && b == b'&';
            let e = lx_scan_tag(line, i + 1);
            push_span(spans, e, TokenKind::Variable);
            i = e;
            bol = false;
        } else if b == b'!' {
            value_start = can_open;
            let e: usize = lx_scan_tag(line, i + 1);
            push_span(spans, e, TokenKind::Attribute);
            i = e;
            bol = false;
        } else if bol && b == b'%' {
            push_span(spans, n, TokenKind::Tag);
            i = n;
        } else if b == b',' || b == b'[' || b == b']' || b == b'{' || b == b'}' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
        } else if b == b':' {
            value_start = i + 1 < n && is_space(line[i + 1]);
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            bol = false;
        } else if b == b'~' && (i + 1 >= n || is_space(line[i + 1])) {
            push_span(spans, i + 1, TokenKind::Constant);
            i += 1;
            bol = false;
        } else {
            let (end, escaped) = if b == b'"' {
                scan_quoted(line, i, b, &mut Discard, QuoteStyle::Escaped)
            } else if b == b'\'' {
                (lx_find_quote_end(line, i, b), false)
            } else {
                (lx_scan_plain(line, i), false)
            };
            let e = if end > i { end } else { i + 1 };
            let after = scan_hspace(line, e);
            if after < n && line[after] == b':' && (after + 1 >= n || is_space(line[after + 1])) {
                push_span(spans, e, TokenKind::Property);
                push_span(spans, after, TokenKind::Plain);
                push_span(spans, after + 1, TokenKind::Punctuation);
                value_start = true;
                i = after + 1;
            } else if T::LIVE && escaped {
                i = lex_quoted_string(line, i, b, spans);
            } else {
                if T::LIVE {
                    let kind: TokenKind = if b == b'"' || b == b'\'' {
                        TokenKind::StringLit
                    } else {
                        lx_yaml_plain_kind(line, i, e)
                    };
                    push_span(spans, e, kind);
                }
                i = e;
            }
            bol = false;
        }
    }
    push_span(spans, n, TokenKind::Plain);
}

// TOML

/// A TOML literal ends at the first apostrophe, even beside another apostrophe or a backslash.
pub fn toml_literal_end(line: &[u8], at: usize) -> usize {
    let hit = find_byte(line, at + 1, line.len(), b'\'');
    if hit < line.len() { hit + 1 } else { hit }
}

pub fn lx_toml_find_eq(line: &[u8], from: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = from;
    while i < n {
        let b: u8 = line[i];
        if b == b'\'' {
            i = toml_literal_end(line, i);
        } else if b == b'"' {
            i = lx_find_quote_end(line, i, b);
        } else if b == b'=' {
            return i;
        } else if b == b'#' {
            return n;
        } else {
            i += 1;
        }
    }
    n
}

pub fn lx_toml_header_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let dbl: bool = at + 1 < n && line[at + 1] == b'[';
    let off: usize = if dbl { 2 } else { 1 };
    let i: usize = at + off;
    if dbl {
        let hit: usize = lx_find_pair(line, i, b']', b']');
        if hit < n {
            return hit + 2;
        }
        return n;
    }
    let hit: usize = find_byte(line, i, n, b']');
    if hit < n {
        return hit + 1;
    }
    n
}

#[inline(always)]
pub fn lx_toml_bool(line: &[u8], from: usize, to: usize) -> bool {
    slice_eq_b(line, from, to, b"true") || slice_eq_b(line, from, to, b"false")
}

#[inline(always)]
pub fn lx_toml_word_num(line: &[u8], from: usize, to: usize) -> bool {
    slice_eq_b(line, from, to, b"inf") || slice_eq_b(line, from, to, b"nan")
}

pub fn lx_scan_toml_number(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    if i < n && (line[i] == b'+' || line[i] == b'-') {
        i += 1;
    }
    if i + 1 < n
        && line[i] == b'0'
        && (line[i + 1] == b'x' || line[i + 1] == b'o' || line[i + 1] == b'b')
    {
        i += 2;
        while i < n && (is_hex(line[i]) || line[i] == b'_') {
            i += 1;
        }
        return i;
    }
    while i < n {
        let c: u8 = line[i];
        if is_digit(c)
            || matches!(
                c,
                b'_' | b'.' | b':' | b'-' | b'+' | b'T' | b'Z' | b't' | b'z' | b'e' | b'E'
            )
        {
            i += 1;
        } else {
            break;
        }
    }
    i
}

pub fn lex_toml_line<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    let ind: usize = scan_hspace(line, 0);
    let mut i: usize = 0;
    let mut bol: bool = true;
    if state.mode == LexMode::TripleString {
        let q: u8 = state.delim;
        let hit: usize = lx_find_triple(line, 0, q);
        if hit >= n {
            push_span(spans, n, TokenKind::StringLit);
            return;
        }
        push_span(spans, hit + 3, TokenKind::StringLit);
        *state = lex_state_normal();
        i = hit + 3;
        bol = false;
    }
    if bol {
        if ind < n && line[ind] == b'[' {
            let e: usize = lx_toml_header_end(line, ind);
            push_span(spans, ind, TokenKind::Plain);
            push_span(spans, e, TokenKind::Tag);
            i = e;
        } else if ind < n && line[ind] == b'#' {
            push_span(spans, ind, TokenKind::Plain);
            push_span(spans, n, TokenKind::Comment);
            return;
        } else if ind < n {
            let eq: usize = lx_toml_find_eq(line, ind);
            if eq < n {
                let ke: usize = lx_trim_end(line, ind, eq);
                push_span(spans, ind, TokenKind::Plain);
                push_span(spans, ke, TokenKind::Property);
                i = eq;
            }
        }
    }
    while i < n {
        let b: u8 = line[i];
        if is_space(b) {
            i += 1;
        } else if b == b'#' {
            push_span(spans, i, TokenKind::Plain);
            if i == 0 || is_space(line[i - 1]) {
                push_span(spans, n, TokenKind::Comment);
            } else {
                push_span(spans, n, TokenKind::Plain);
            }
            i = n;
        } else if b == b'"' || b == b'\'' {
            let triple: bool = i + 2 < n && line[i + 1] == b && line[i + 2] == b;
            if triple {
                push_span(spans, i, TokenKind::Plain);
                let hit: usize = lx_find_triple(line, i + 3, b);
                if hit >= n {
                    push_span(spans, n, TokenKind::StringLit);
                    *state = lex_state_normal();
                    state.mode = LexMode::TripleString;
                    state.delim = b;
                    return;
                }
                push_span(spans, hit + 3, TokenKind::StringLit);
                i = hit + 3;
            } else if b == b'\'' {
                push_span(spans, i, TokenKind::Plain);
                let e = toml_literal_end(line, i);
                push_span(spans, e, TokenKind::StringLit);
                i = e;
            } else {
                push_span(spans, i, TokenKind::Plain);
                i = lex_quoted_string(line, i, b, spans);
            }
        } else if b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b',' || b == b'.' {
            push_span(spans, i, TokenKind::Plain);
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
        } else if b == b'=' {
            push_span(spans, i, TokenKind::Plain);
            push_span(spans, i + 1, TokenKind::Operator);
            i += 1;
        } else if is_ident_start(b) {
            let e: usize = scan_ident(line, i);
            let after: usize = scan_hspace(line, e);
            push_span(spans, i, TokenKind::Plain);
            if after < n && line[after] == b'=' {
                push_span(spans, e, TokenKind::Property);
            } else if lx_toml_bool(line, i, e) {
                push_span(spans, e, TokenKind::Constant);
            } else if lx_toml_word_num(line, i, e) {
                push_span(spans, e, TokenKind::Number);
            } else {
                push_span(spans, e, TokenKind::Plain);
            }
            i = e;
        } else if b == b'+' || b == b'-' || is_digit(b) {
            push_span(spans, i, TokenKind::Plain);
            i = lx_scan_toml_number(line, i);
            push_span(spans, i, TokenKind::Number);
        } else {
            i += 1;
        }
    }
    push_span(spans, n, TokenKind::Plain);
}
