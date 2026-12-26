//! Rust, Blood, C, C++, Go, Zig and Java share one parametrized scanner.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

pub const CFAM_DQ: u8 = b'"';
pub const CFAM_SQ: u8 = b'\'';
pub const CFAM_BT: u8 = b'`';
pub const CFAM_BS: u8 = b'\\';
/// Lex one line into `spans`, resuming any multi-line construct carried in `state`.
/// Every span is an exclusive end offset, so the spans always cover `0..line.len()`.
pub fn lex_cfamily_line<T: Tokens>(kind: Lang, line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    if n == 0 {
        return;
    }
    let at: usize = cfam_resume(kind, line, state, spans);
    if at < n && (matches!(state.mode, LexMode::Normal)) {
        cfam_scan_normal(kind, line, at, state, spans)
    }
    push_span(spans, n, TokenKind::Plain);
}

/// Continue the multi-line construct named by `state.mode` at the start of a line.
pub fn cfam_resume<T: Tokens>(
    kind: Lang,
    line: &[u8],
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    if matches!(state.mode, LexMode::Normal) {
        return 0;
    }
    if matches!(state.mode, LexMode::BlockComment) {
        if kind == Lang::Rust {
            return cfam_scan_block_nested(line, 0, state, spans);
        }
        return cfam_scan_block_plain(line, 0, state, spans);
    }
    if matches!(state.mode, LexMode::RustRaw) {
        let d: usize = state.depth as usize;
        return cfam_scan_rust_raw(line, 0, d, state, spans);
    }
    if matches!(state.mode, LexMode::GoRaw) {
        return cfam_scan_backtick(line, 0, state, spans);
    }
    if matches!(state.mode, LexMode::JavaText) {
        return cfam_scan_java_text(line, 0, state, spans);
    }
    if matches!(state.mode, LexMode::CString) {
        return cfam_scan_c_string(line, 0, state, spans);
    }
    0
}

/// The hot loop: one branch ladder per byte class, no allocation, no backtracking.
pub fn cfam_scan_normal<T: Tokens>(
    kind: Lang,
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) {
    let n: usize = line.len();
    let mut i: usize = at;
    let is_rb: bool = kind == Lang::Rust || kind == Lang::Blood;
    let is_c_cpp: bool = kind == Lang::C || kind == Lang::Cpp;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            let w: usize = scan_hspace(line, i + 1);
            push_span(spans, w, TokenKind::Plain);
            i = w;
            continue;
        }
        let cls: u8 = char_class(b);
        if (cls & CC_IDENT_START) != 0 {
            let maybe_pref: bool = if i + 1 < n {
                let nxt: u8 = line[i + 1];
                nxt == CFAM_DQ
                    || nxt == b'#'
                    || (nxt == b'r' && (b == b'b' || b == b'c'))
                    || (nxt == b'8' && b == b'u')
                    || (nxt == b'R' && kind == Lang::Cpp)
            } else {
                false
            };
            if !maybe_pref {
                let we: usize = cfam_scan_word(line, i + 1);
                if T::LIVE {
                    push_span(spans, we, cfam_classify_ident(kind, line, i, we))
                }
                i = we;
                continue;
            }
        }
        if is_ascii_punct10(b) {
            let mut j: usize = i + 1;
            while j < n && is_ascii_punct10(line[j]) {
                j += 1
            }
            push_span(spans, j, TokenKind::Punctuation);
            i = j;
            continue;
        }
        if (cls & CC_SPACE) != 0 {
            push_span(spans, i + 1, TokenKind::Plain);
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n {
            if line[i + 1] == b'/' {
                push_span(spans, n, TokenKind::Comment);
                return;
            }
            if line[i + 1] == b'*' && kind != Lang::Zig && kind != Lang::Blood {
                if kind == Lang::Rust {
                    state.depth = 1;
                    state.mode = LexMode::BlockComment;
                    i = cfam_scan_block_nested(line, i + 2, state, spans);
                } else {
                    state.depth = 0;
                    state.mode = LexMode::BlockComment;
                    i = cfam_scan_block_plain(line, i + 2, state, spans);
                }
                if !(matches!(state.mode, LexMode::Normal)) {
                    return;
                }
                continue;
            }
        }
        if b == CFAM_DQ {
            if kind == Lang::Java && i + 2 < n && line[i + 1] == CFAM_DQ && line[i + 2] == CFAM_DQ {
                state.mode = LexMode::JavaText;
                i = cfam_scan_java_text(line, i + 3, state, spans);
                if !(matches!(state.mode, LexMode::Normal)) {
                    return;
                }
                continue;
            }
            if is_c_cpp {
                i = cfam_scan_c_string(line, i + 1, state, spans);
                if !(matches!(state.mode, LexMode::Normal)) {
                    return;
                }
                continue;
            }
            i = lex_quoted_string(line, i, CFAM_DQ, spans);
            continue;
        }
        if (b == b'r' || b == b'b' || b == b'c') && is_rb && i + 1 < n {
            let nxt: u8 = line[i + 1];
            if b == b'r'
                && nxt == b'#'
                && i + 2 < n
                && (is_ident_start(line[i + 2]) || line[i + 2] >= 0x80)
            {
                let end = cfam_scan_word(line, i + 2);
                if T::LIVE {
                    push_span(spans, end, classify_ident_fallback(line, i + 2, end))
                }
                i = end;
                continue;
            }
            if (b == b'r' && (nxt == b'#' || nxt == CFAM_DQ)) || (b != b'r' && nxt == b'r') {
                let rh: Option<usize> = cfam_rust_raw_hashes(line, i);
                if let Some(hs) = rh {
                    let q: usize = cfam_rust_raw_open_at(line, i, hs);
                    i = cfam_scan_rust_raw(line, q + 1, hs, state, spans);
                    if !(matches!(state.mode, LexMode::Normal)) {
                        return;
                    }
                    continue;
                }
            }
        }
        if b == CFAM_BT && kind == Lang::Go {
            state.mode = LexMode::GoRaw;
            i = cfam_scan_backtick(line, i + 1, state, spans);
            if !(matches!(state.mode, LexMode::Normal)) {
                return;
            }
            continue;
        }
        if b == CFAM_BS && kind == Lang::Zig && i + 1 < n && line[i + 1] == CFAM_BS {
            push_span(spans, n, TokenKind::StringLit);
            return;
        }
        if b == CFAM_SQ {
            if is_rb {
                let clen: usize = cfam_rust_char_len(line, i);
                if clen > 0 {
                    i = lex_quoted_string(line, i, CFAM_SQ, spans);
                    continue;
                }
                let we: usize = cfam_scan_word(line, i + 1);
                if we > i + 1 {
                    push_span(spans, we, TokenKind::Variable);
                    i = we;
                    continue;
                }
                push_span(spans, i + 1, TokenKind::Operator);
                i += 1;
                continue;
            }
            let ce: usize = cfam_skip_char(line, i);
            if ce > i + 1 {
                i = lex_quoted_string(line, i, CFAM_SQ, spans);
                continue;
            }
            push_span(spans, i + 1, TokenKind::Operator);
            i += 1;
            continue;
        }
        if b == b'#' {
            if kind == Lang::Rust {
                i = cfam_scan_attr(line, i, spans);
                continue;
            }
            if is_c_cpp && cfam_at_line_start(line, i) {
                i = cfam_scan_preproc(line, i, spans);
                continue;
            }
        }
        if b == b'@' && (kind == Lang::Blood || kind == Lang::Zig || kind == Lang::Java) {
            let de: usize = scan_ident(line, i + 1);
            if de > i + 1 {
                push_span(spans, de, TokenKind::Attribute);
                i = de;
                continue;
            }
        }
        if is_digit(b) {
            let ne: usize = scan_number(line, i);
            push_span(spans, ne, TokenKind::Number);
            i = ne;
            continue;
        }
        if is_alpha(b) && i + 1 < n {
            if kind == Lang::Cpp && (b == b'R' || b == b'L' || b == b'U' || b == b'u') {
                let opener: Option<CppRawOpen> = cfam_cpp_raw_open(line, i);
                if let Some(open) = opener {
                    push_span(spans, open.paren + 1, TokenKind::StringLit);
                    i = cfam_scan_cpp_raw(line, open.paren + 1, open.quote + 1, open.paren, spans);
                    continue;
                }
            }
            let nxt: u8 = line[i + 1];
            let may_prefix: bool = (nxt == CFAM_DQ
                && (b == b'b' || b == b'c' || b == b'L' || b == b'U' || b == b'u'))
                || (b == b'u' && nxt == b'8');
            if may_prefix {
                let plen: usize = cfam_string_prefix_len(kind, line, i);
                if plen > 0 {
                    if is_c_cpp {
                        i = cfam_scan_c_string(line, i + plen + 1, state, spans);
                        if !(matches!(state.mode, LexMode::Normal)) {
                            return;
                        }
                    } else {
                        i = lex_quoted_string(line, i + plen, CFAM_DQ, spans);
                    }
                    continue;
                }
            }
        }
        if is_ident_start(b) || b >= 0x80 {
            let we: usize = cfam_scan_word(line, i);
            if T::LIVE {
                push_span(spans, we, cfam_classify_ident(kind, line, i, we))
            }
            i = we;
            continue;
        }
        // All 10 single-byte punctuation chars were already consumed above.
        push_span(spans, i + 1, TokenKind::Operator);
        i += 1;
    }
}

/// Nested block comments for Rust: `state.depth` counts openers.
pub fn cfam_scan_block_nested<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut depth: u16 = if state.depth > 0 { state.depth } else { 1 };
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte2(line, i, n, b'*', b'/');
        if hit >= n {
            break;
        }
        if line[hit] == b'*' {
            if hit + 1 < n && line[hit + 1] == b'/' {
                if depth == 1 {
                    state.depth = 0;
                    state.mode = LexMode::Normal;
                    push_span(spans, hit + 2, TokenKind::Comment);
                    return hit + 2;
                }
                depth -= 1;
                i = hit + 2;
            } else {
                i = hit + 1;
            }
        } else if hit + 1 < n && line[hit + 1] == b'*' {
            if depth < 60000 {
                depth += 1;
            }
            i = hit + 2;
        } else {
            i = hit + 1;
        }
    }
    state.depth = depth;
    state.mode = LexMode::BlockComment;
    push_span(spans, n, TokenKind::Comment);
    n
}

/// Flat block comments for C, C++, Go and Java: the first closer ends the comment.
pub fn cfam_scan_block_plain<T: Tokens>(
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
            break;
        }
        if hit + 1 < n && line[hit + 1] == b'/' {
            state.depth = 0;
            state.mode = LexMode::Normal;
            push_span(spans, hit + 2, TokenKind::Comment);
            return hit + 2;
        }
        i = hit + 1;
    }
    state.mode = LexMode::BlockComment;
    push_span(spans, n, TokenKind::Comment);
    n
}

/// Rust and Blood raw strings `r#"..."#` / `br#"..."#`; `hashes` is the `#` count.
pub fn cfam_scan_rust_raw<T: Tokens>(
    line: &[u8],
    at: usize,
    hashes: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, CFAM_DQ);
        if hit >= n {
            break;
        }
        let j: usize = hit + 1;
        let mut k: usize = 0;
        while k < hashes && j + k < n && line[j + k] == b'#' {
            k += 1;
        }
        if k == hashes {
            state.depth = 0;
            state.mode = LexMode::Normal;
            push_span(spans, j + hashes, TokenKind::StringLit);
            return j + hashes;
        }
        i = hit + 1;
    }
    state.mode = LexMode::RustRaw;
    state.depth = lex_width(hashes);
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Go raw string literals delimited by backticks.
pub fn cfam_scan_backtick<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let hit: usize = find_byte(line, at, n, CFAM_BT);
    if hit >= n {
        state.mode = LexMode::GoRaw;
        push_span(spans, n, TokenKind::StringLit);
        return n;
    }
    state.mode = LexMode::Normal;
    push_span(spans, hit + 1, TokenKind::StringLit);
    hit + 1
}

/// Java text blocks opened by three double quotes.
pub fn cfam_scan_java_text<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, CFAM_DQ);
        if hit >= n {
            break;
        }
        let mut start = hit;
        while start > at && line[start - 1] == CFAM_BS {
            start -= 1
        }
        if !(hit - start).is_multiple_of(2) {
            i = hit + 1;
            continue;
        }
        if hit + 2 < n && line[hit + 1] == CFAM_DQ && line[hit + 2] == CFAM_DQ {
            state.mode = LexMode::Normal;
            push_span(spans, hit + 3, TokenKind::StringLit);
            return hit + 3;
        }
        i = hit + 1;
    }
    state.mode = LexMode::JavaText;
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Scan a C or C++ string body, continuing it only after an unpaired trailing backslash.
pub fn cfam_scan_c_string<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte2(line, i, n, CFAM_DQ, CFAM_BS);
        if hit >= n {
            break;
        }
        if line[hit] == CFAM_DQ {
            state.mode = LexMode::Normal;
            push_span(spans, hit + 1, TokenKind::StringLit);
            return hit + 1;
        }
        push_span(spans, hit, TokenKind::StringLit);
        if hit + 1 >= n {
            state.mode = LexMode::CString;
            push_span(spans, n, TokenKind::Escape);
            return n;
        }
        push_span(spans, hit + 2, TokenKind::Escape);
        i = hit + 2;
    }
    state.mode = LexMode::Normal;
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// A C++ raw-string opener's two offsets: its opening quote and the `(` that ends its delimiter.
pub struct CppRawOpen {
    quote: usize,
    paren: usize,
}

/// A byte a C++ raw-string delimiter may hold: anything but space, tab, `(`, `)` or backslash.
#[inline]
pub fn cfam_raw_delim_byte(b: u8) -> bool {
    b != b' ' && b != b'\t' && b != b'(' && b != b')' && b != b'\\'
}

/// A C++ raw-string opener at `at`: `R"delim(`, optionally behind `L`, `u`, `U` or `u8`. The
/// delimiter is at most 16 bytes of [`cfam_raw_delim_byte`], exactly what C++ allows.
pub fn cfam_cpp_raw_open(line: &[u8], at: usize) -> Option<CppRawOpen> {
    let n: usize = line.len();
    let mut r: usize = at;
    let b: u8 = line[at];
    if b == b'L' || b == b'U' {
        r = at + 1;
    } else if b == b'u' {
        r = if at + 1 < n && line[at + 1] == b'8' {
            at + 2
        } else {
            at + 1
        };
    } else if b != b'R' {
        return None;
    }
    if r + 1 >= n || line[r] != b'R' || line[r + 1] != CFAM_DQ {
        return None;
    }
    let quote: usize = r + 1;
    let from: usize = quote + 1;
    let mut k: usize = from;
    while k < n && k - from < 16 && cfam_raw_delim_byte(line[k]) {
        k += 1;
    }
    if k >= n || line[k] != b'(' {
        return None;
    }
    Some(CppRawOpen { quote, paren: k })
}

/// `true` when `line[at..at + dlen]` holds the raw-string delimiter that starts at `from`.
pub fn cfam_raw_delim_eq(line: &[u8], at: usize, from: usize, dlen: usize) -> bool {
    let mut k: usize = 0;
    while k < dlen {
        if line[at + k] != line[from + k] {
            return false;
        }
        k += 1;
    }
    true
}

/// End of a same-line C++ raw string whose body starts at `at` and closes at `)`, the bytes
/// `delim_from..delim_to` and `"`. A literal that does not close on this line is colored to the
/// end of it, so the next line starts from a clean state.
pub fn cfam_scan_cpp_raw<T: Tokens>(
    line: &[u8],
    at: usize,
    delim_from: usize,
    delim_to: usize,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let dlen: usize = delim_to - delim_from;
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, b')');
        if hit >= n {
            break;
        }
        if hit + 1 + dlen < n
            && line[hit + 1 + dlen] == CFAM_DQ
            && cfam_raw_delim_eq(line, hit + 1, delim_from, dlen)
        {
            let end: usize = hit + 2 + dlen;
            push_span(spans, end, TokenKind::StringLit);
            return end;
        }
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Number of `#` signs in a Rust raw-string opener at `at`, or `Option.None`.
pub fn cfam_rust_raw_hashes(line: &[u8], at: usize) -> Option<usize> {
    let n: usize = line.len();
    let p: usize = if line[at] == b'r' {
        at + 1
    } else if (line[at] == b'b' || line[at] == b'c') && at + 1 < n && line[at + 1] == b'r' {
        at + 2
    } else {
        return None;
    };
    let mut h: usize = 0;
    while p + h < n && line[p + h] == b'#' {
        h += 1;
    }
    if p + h < n && line[p + h] == CFAM_DQ {
        Some(h)
    } else {
        None
    }
}

#[inline]
pub fn cfam_rust_raw_open_at(line: &[u8], at: usize, hashes: usize) -> usize {
    let p: usize = if line[at] == b'r' { at + 1 } else { at + 2 };
    p + hashes
}

/// Prefix length (0, 1 or 2) of a byte or wide string literal whose opening delimiter follows.
pub fn cfam_string_prefix_len(kind: Lang, line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let b: u8 = line[at];
    if kind == Lang::Rust || kind == Lang::Blood {
        if (b == b'b' || b == b'c') && at + 1 < n && line[at + 1] == CFAM_DQ {
            return 1;
        }
        return 0;
    }
    if kind == Lang::C || kind == Lang::Cpp {
        if b == b'L' || b == b'U' {
            if at + 1 < n && line[at + 1] == CFAM_DQ {
                return 1;
            }
            return 0;
        }
        if b == b'u' {
            if at + 1 < n && line[at + 1] == CFAM_DQ {
                return 1;
            }
            if at + 2 < n && line[at + 1] == b'8' && line[at + 2] == CFAM_DQ {
                return 2;
            }
            return 0;
        }
        return 0;
    }
    0
}

/// Length of a Rust character literal at `at`, or 0 when it is really a lifetime.
pub fn cfam_rust_char_len(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let j: usize = at + 1;
    if j >= n {
        return 0;
    }
    if line[j] == CFAM_BS {
        let mut k: usize = j + 2;
        while k < n && k < at + 12 {
            if line[k] == CFAM_SQ {
                return k + 1 - at;
            }
            k += 1;
        }
        return 0;
    }
    if j + 1 < n && line[j + 1] == CFAM_SQ {
        return 3;
    }
    if line[j] >= 0x80 {
        let mut k: usize = j + 1;
        while k < n && k < j + 4 && line[k] >= 0x80 {
            k += 1;
        }
        if k < n && line[k] == CFAM_SQ {
            return k + 1 - at;
        }
    }
    0
}

/// End of a plausible `'x'` literal at `at`, or `at + 1` when the apostrophe is a digit separator.
pub fn cfam_skip_char(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let j: usize = at + 1;
    if j >= n {
        return n;
    }
    if line[j] == CFAM_BS {
        let mut k: usize = j + 2;
        while k < n && k < at + 12 {
            if line[k] == CFAM_SQ {
                return k + 1;
            }
            k += 1;
        }
        return n;
    }
    if line[j] >= 0x80 {
        let (_, seq): (u32, usize) = decode_utf8(line, j);
        if seq > 1 && n - j > seq && line[j + seq] == CFAM_SQ {
            return j + seq + 1;
        }
        return at + 1;
    }
    if j + 1 < n && line[j + 1] == CFAM_SQ {
        return j + 2;
    }
    at + 1
}

#[inline(always)]
pub fn cfam_scan_word(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n && is_word_cont(line[i]) {
        i += 1;
    }
    i
}

#[inline]
pub fn cfam_at_line_start(line: &[u8], at: usize) -> bool {
    let mut i: usize = at;
    while i > 0 {
        i -= 1;
        let b: u8 = line[i];
        if b != b' ' && b != b'\t' {
            return false;
        }
    }
    true
}

/// Rust `#[...]` / `#![...]` attributes, balanced on one line.
pub fn cfam_scan_attr<T: Tokens>(line: &[u8], at: usize, spans: &mut T) -> usize {
    let n: usize = line.len();
    let j: usize = at + 1;
    let b: usize = if j < n && line[j] == b'!' { j + 1 } else { j };
    if b >= n || line[b] != b'[' {
        push_span(spans, at + 1, TokenKind::Punctuation);
        return at + 1;
    }
    let mut depth: usize = 0;
    let mut k: usize = b;
    while k < n {
        // Let the normal scanner handle strings and comments that can outlive the attribute line.
        if line[k] == CFAM_DQ || line[k] == CFAM_SQ || line[k] == b'/' || line[k] == b'#' {
            push_span(spans, b + 1, TokenKind::Attribute);
            return b + 1;
        }
        if line[k] == b'[' {
            depth += 1;
        } else if line[k] == b']' {
            depth -= 1;
            if depth == 0 {
                push_span(spans, k + 1, TokenKind::Attribute);
                return k + 1;
            }
        }
        k += 1;
    }
    push_span(spans, n, TokenKind::Attribute);
    n
}

/// A C or C++ preprocessor directive line: the directive is `Attribute`, an include path is `StringLit`.
pub fn cfam_scan_preproc<T: Tokens>(line: &[u8], at: usize, spans: &mut T) -> usize {
    let n: usize = line.len();
    let hs: usize = scan_hspace(line, at + 1);
    let de: usize = scan_ident(line, hs);
    if de <= hs {
        push_span(spans, at + 1, TokenKind::Punctuation);
        return at + 1;
    }
    push_span(spans, de, TokenKind::Attribute);
    let inc: bool = slice_eq_str(line, hs, de, "include")
        || slice_eq_str(line, hs, de, "include_next")
        || slice_eq_str(line, hs, de, "import");
    if !inc {
        return de;
    }
    let p = scan_hspace(line, de);
    if p >= n || (line[p] != b'<' && line[p] != CFAM_DQ) {
        return de;
    }
    push_span(spans, p, TokenKind::Plain);
    if line[p] == b'<' {
        let q: usize = find_byte(line, p + 1, n, b'>');
        if q >= n {
            push_span(spans, n, TokenKind::StringLit);
            return n;
        }
        push_span(spans, q + 1, TokenKind::StringLit);
        return q + 1;
    }
    let q: usize = find_byte(line, p + 1, n, CFAM_DQ);
    if q >= n {
        push_span(spans, n, TokenKind::StringLit);
        return n;
    }
    push_span(spans, q + 1, TokenKind::StringLit);
    q + 1
}

/// Classify an identifier: exact keyword table first, then the macro and function heuristics.
#[inline(always)]
pub fn cfam_classify_ident(kind: Lang, line: &[u8], from: usize, to: usize) -> TokenKind {
    let slen: usize = to - from;
    if (2..=16).contains(&slen) {
        let kw: TokenKind = match kind {
            Lang::Rust => cfam_kw_rust(line, from, to),
            Lang::Blood => cfam_kw_blood(line, from, to),
            Lang::C => cfam_kw_c(line, from, to),
            Lang::Cpp => cfam_kw_cpp(line, from, to),
            Lang::Go => cfam_kw_go(line, from, to),
            Lang::Zig => cfam_kw_zig(line, from, to),
            Lang::Java => cfam_kw_java(line, from, to),
            _ => TokenKind::Plain,
        };
        if !(matches!(kw, TokenKind::Plain)) {
            return kw;
        }
    } else if slen == 1 && kind == Lang::Blood && from < line.len() && line[from] == b'_' {
        return TokenKind::Keyword;
    }
    if (kind == Lang::Rust || kind == Lang::Blood)
        && to < line.len()
        && line[to] == b'!'
        && (to + 1 >= line.len() || line[to + 1] != b'=')
    {
        return TokenKind::Function;
    }
    classify_ident_fallback(line, from, to)
}

pub fn cfam_kw_rust(line: &[u8], from: usize, to: usize) -> TokenKind {
    if from >= line.len() {
        return TokenKind::Plain;
    }
    let b0: u8 = line[from];
    let tag: u8 = match to - from {
        2 => {
            if kw_has_b0(0x0010012100004000u64, b0) {
                kw_tag::<2>(line, from, b"OkVasKfnKifCinKioTi8Tu8T")
            } else {
                0u8
            }
        }
        3 => {
            if kw_has_b0(0x001ED92E00200013u64, b0) {
                kw_tag::<3>(line, from, b"ArcTBoxTErrVVecTboxKcmpTdynKforCfmtTf16Tf32Tf64Ti16Ti32Ti64TletKmodKmutKmemTopsTpubKptrTrefKstrTtryKuseKu16Tu32Tu64T")
            } else {
                0u8
            }
        }
        4 => {
            if kw_has_b0(0x001C19360004A00Cu64, b0) {
                kw_tag::<4>(line, from, b"CellTCopyTDropTNoneVPathTSelfTSomeVSendTSyncTboolTcharTelseCenumKf128TimplKi128TloopCmoveKselfStypeKtrueVu128T")
            } else {
                0u8
            }
        }
        5 => {
            if kw_has_b0(0x015C11270014500Du64, b0) {
                kw_tag::<5>(line, from, b"AsRefTAsMutTCloneTDebugTMutexTOsStrTSizedTUnpinTasyncKawaitCbreakCconstKcrateKfalseVisizeTmatchCsuperKtraitKunionKusizeTwhereKwhileCyieldC")
            } else {
                0u8
            }
        }
        6 => {
            if kw_has_b0(0x0016001000064000u64, b0) {
                kw_tag::<6>(
                    line,
                    from,
                    b"OptionTResultTRwLockTStringTexternKreturnCstaticKstructKunsafeK",
                )
            } else {
                0u8
            }
        }
        7 => {
            if kw_has_b0(0x00000008000A8088u64, b0) {
                kw_tag::<7>(
                    line,
                    from,
                    b"DisplayTHashMapTHashSetTPathBufTRefCellTTryFromTTryIntoTdefaultK",
                )
            } else {
                0u8
            }
        }
        8 => {
            if kw_has_b0(0x000000040028410Au64, b0) {
                kw_tag::<8>(line, from, b"BTreeMapTBTreeSetTDurationTIteratorTOsStringTOrderingTToStringTVecDequeTcontinueC")
            } else {
                0u8
            }
        }
        9 => {
            if slice_eq_b(line, from, to, b"PartialEq") {
                b'T'
            } else {
                0u8
            }
        }
        10 => kw_tag::<10>(line, from, b"BinaryHeapTPartialOrdT"),
        12 if slice_eq_b(line, from, to, b"IntoIterator") => b'T',
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

/// The keywords of the pinned Blood compiler.
pub fn cfam_kw_blood(line: &[u8], from: usize, to: usize) -> TokenKind {
    if from >= line.len() {
        return TokenKind::Plain;
    }
    let b0: u8 = line[from];
    let tag: u8 = match to - from {
        1 => {
            if b0 == b'_' {
                b'K'
            } else {
                0u8
            }
        }
        2 => {
            if kw_has_b0(0x0010012000004000u64, b0) {
                kw_tag::<2>(line, from, b"OkVfnKifCinKisOi8Tu8T")
            } else {
                0u8
            }
        }
        3 => {
            if kw_has_b0(0x001C992B00241010u64, b0) {
                kw_tag::<3>(line, from, b"ErrVMapTSetTVecTallCbufTdynKforCf16Tf32Tf64Ti16Ti32Ti64TletKmutKpubKstrTtryCu16Tu32Tu64T")
            } else {
                0u8
            }
        }
        4 => {
            if kw_has_b0(0x002E993600042000u64, b0) {
                kw_tag::<4>(line, from, b"NoneVSelfTSomeVboolTcopyKenumKelseCfromKfailCforkCimplKloopCmoveKprivKraceCselfSsimdTtypeKtestKtrueVviewK")
            } else {
                0u8
            }
        }
        5 => {
            if kw_has_b0(0x004F382E00000002u64, b0) {
                kw_tag::<5>(line, from, b"BytesTbreakCconstKcatchCdeferCfailsKfalseVlayerKmatchCneedsKquoteKrecurCscopeCtraitKwhereKwhileC")
            } else {
                0u8
            }
        }
        6 => {
            if kw_has_b0(0x0006081300024000u64, b0) {
                kw_tag::<6>(
                    line,
                    from,
                    b"OptionTResultTassertKbundleKexternKlinearKreturnCstructK",
                )
            } else {
                0u8
            }
        }
        7 => {
            if kw_has_b0(0x0004801800000000u64, b0) {
                kw_tag::<7>(line, from, b"defaultKensuresKprovideKserviceK")
            } else {
                0u8
            }
        }
        8 => {
            if kw_has_b0(0x0002001400000000u64, b0) {
                kw_tag::<8>(line, from, b"continueCerrdeferCrequiresK")
            } else {
                0u8
            }
        }
        9 if kw_has_b0(0x0004200000000000u64, b0) => {
            kw_tag::<9>(line, from, b"namespaceKshareableK")
        }
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

pub fn cfam_kw_c(line: &[u8], from: usize, to: usize) -> TokenKind {
    let tag: u8 = match to - from {
        2 => kw_tag::<2>(line, from, b"doCifC"),
        3 => kw_tag::<3>(line, from, b"forCintT"),
        4 => kw_tag::<4>(line, from, b"FILETNULLVautoKboolTcaseCcharTelseCenumKgotoClongTtrueVvoidT"),
        5 => kw_tag::<5>(line, from, b"_BoolTbreakCconstKfalseVfloatTshortTunionKwhileC"),
        6 => kw_tag::<6>(line, from, b"doubleTexternKinlineKint8_tTreturnCsignedKsize_tTsizeofOstaticKstructKswitchC"),
        7 => kw_tag::<7>(line, from, b"defaultCint16_tTint32_tTint64_tTssize_tTtypedefKuint8_tTva_listTwchar_tT"),
        8 => kw_tag::<8>(line, from, b"SEEK_CURVSEEK_ENDVSEEK_SETV_AlignasK_AlignofK_GenericKcontinueCintmax_tTintptr_tTregisterKrestrictKuint16_tTuint32_tTuint64_tTunsignedKvolatileK"),
        9 => kw_tag::<9>(line, from, b"_NoreturnKptrdiff_tTuintptr_tT"),
        12 => kw_tag::<12>(line, from, b"EXIT_FAILUREVEXIT_SUCCESSV"),
        13 => if slice_eq_b(line, from, to, b"_Thread_local") { b'K' } else { 0u8 },
        14 if slice_eq_b(line, from, to, b"_Static_assert") => { b'K' },
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

pub fn cfam_kw_cpp(line: &[u8], from: usize, to: usize) -> TokenKind {
    let ck: TokenKind = cfam_kw_c(line, from, to);
    if ck != TokenKind::Plain {
        return ck;
    }
    let tag: u8 = match to - from {
        3 => kw_tag::<3>(line, from, b"cinSnewOstdT"),
        4 => kw_tag::<4>(line, from, b"cerrScoutSendlVpairTthisS"),
        5 => kw_tag::<5>(line, from, b"catchCclassKfinalKmutexTthrowCusingK"),
        6 => kw_tag::<6>(line, from, b"deleteOexportKfriendKimportKmoduleKpublicKstringTvectorT"),
        7 => kw_tag::<7>(line, from, b"alignasKconceptKmutableKnullptrVprivateKvariantTvirtualK"),
        8 => kw_tag::<8>(line, from, b"co_awaitCco_yieldCdecltypeKexplicitKnoexceptKoperatorKoptionalToverrideKrequiresKtemplateKtypenameK"),
        9 => kw_tag::<9>(line, from, b"co_returnCconstevalKconstexprKconstinitKnamespaceKprotectedK"),
        10 => kw_tag::<10>(line, from, b"shared_ptrTunique_ptrT"),
        11 => if slice_eq_b(line, from, to, b"static_cast") { b'O' } else { 0u8 },
        12 => kw_tag::<12>(line, from, b"dynamic_castOthread_localK"),
        13 => kw_tag::<13>(line, from, b"static_assertKunordered_mapTunordered_setT"),
        16 if slice_eq_b(line, from, to, b"reinterpret_cast") => { b'O' },
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

pub fn cfam_kw_go(line: &[u8], from: usize, to: usize) -> TokenKind {
    let tag: u8 = match to - from {
        2 => kw_tag::<2>(line, from, b"goCifC"),
        3 => kw_tag::<3>(line, from, b"anyTforCintTmapTnilVvarK"),
        4 => kw_tag::<4>(
            line,
            from,
            b"boolTbyteTcaseCchanTelseCfuncKgotoCint8TruneTtrueVtypeKuintT",
        ),
        5 => kw_tag::<5>(
            line,
            from,
            b"breakCconstKdeferCerrorTfalseVint16Tint32Tint64TrangeCuint8T",
        ),
        6 => kw_tag::<6>(
            line,
            from,
            b"importKreturnCselectCstringTstructKswitchCuint16Tuint32Tuint64T",
        ),
        7 => kw_tag::<7>(line, from, b"defaultCfloat32Tfloat64TpackageKuintptrT"),
        8 => {
            if slice_eq_b(line, from, to, b"continue") {
                b'C'
            } else {
                0u8
            }
        }
        9 => kw_tag::<9>(line, from, b"complex64TinterfaceK"),
        10 => {
            if slice_eq_b(line, from, to, b"complex128") {
                b'T'
            } else {
                0u8
            }
        }
        11 if slice_eq_b(line, from, to, b"fallthrough") => b'C',
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

pub fn cfam_kw_zig(line: &[u8], from: usize, to: usize) -> TokenKind {
    let tag: u8 = match to - from {
        2 => kw_tag::<2>(line, from, b"fnKi8TifCorOu8T"),
        3 => kw_tag::<3>(line, from, b"andOasmKf16Tf32Tf64TforCi16Ti32Ti64TpubKtryCu16Tu32Tu64TvarK"),
        4 => kw_tag::<4>(line, from, b"boolTelseCenumKf128TnullVtestKtrueVtypeTvoidT"),
        5 => kw_tag::<5>(line, from, b"asyncKbreakCc_intTcatchCconstKdeferCerrorTfalseVisizeTunionKusizeTwhileC"),
        6 => kw_tag::<6>(line, from, b"c_longTc_uintTexportKexternKinlineKopaqueKorelseOpackedKresumeCreturnCstructKswitchC"),
        7 => kw_tag::<7>(line, from, b"anytypeKc_shortTc_ulongTnoaliasKsuspendC"),
        8 => kw_tag::<8>(line, from, b"anyerrorTanyframeTc_ushortTcallconvKcomptimeKcontinueCerrdeferCnoinlineKnoreturnTvolatileK"),
        9 => kw_tag::<9>(line, from, b"addrspaceKallowzeroKnosuspendKundefinedV"),
        10 => if slice_eq_b(line, from, to, b"c_longlong") { b'T' } else { 0u8 },
        11 => kw_tag::<11>(line, from, b"c_ulonglongTlinksectionKthreadlocalKunreachableC"),
        12 => if slice_eq_b(line, from, to, b"comptime_int") { b'T' } else { 0u8 },
        14 => kw_tag::<14>(line, from, b"comptime_floatTusingnamespaceK"),
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

pub fn cfam_kw_java(line: &[u8], from: usize, to: usize) -> TokenKind {
    let tag: u8 = match to - from {
        2 => kw_tag::<2>(line, from, b"doCifC"),
        3 => kw_tag::<3>(line, from, b"forCintTnewOtryCvarK"),
        4 => kw_tag::<4>(line, from, b"ByteTLongTMathTbyteTcaseCcharTelseCenumKgotoClongTnullVthisStrueVusesKvoidT"),
        5 => kw_tag::<5>(line, from, b"ClassTFloatTShortTbreakCcatchCclassKconstKfalseVfinalKfloatTshortTsuperSthrowCwhileCyieldC"),
        6 => kw_tag::<6>(line, from, b"ObjectTStreamTStringTSystemTThreadTassertCdoubleTimportKmoduleKnativeKpublicKrecordKreturnCsealedKstaticKswitchCthrowsK"),
        7 => kw_tag::<7>(line, from, b"BooleanTHashMapTHashSetTIntegerTbooleanTdefaultCexportsKextendsKfinallyCpackageKpermitsKprivateK"),
        8 => kw_tag::<8>(line, from, b"OptionalTabstractKcontinueCprovidesKstrictfpKvolatileK"),
        9 => kw_tag::<9>(line, from, b"ArrayListTCharacterTExceptionTinterfaceKprotectedKtransientK"),
        10 => kw_tag::<10>(line, from, b"implementsKinstanceofO"),
        11 => if slice_eq_b(line, from, to, b"IOException") { b'T' } else { 0u8 },
        12 => if slice_eq_b(line, from, to, b"synchronized") { b'K' } else { 0u8 },
        13 => if slice_eq_b(line, from, to, b"StringBuilder") { b'T' } else { 0u8 },
        16 if slice_eq_b(line, from, to, b"RuntimeException") => { b'T' },
        _ => 0u8,
    };
    kw_tag_kind(tag)
}
