//! Byte classification, keyword tables and the scanners shared by every lexer.
use crate::types::*;

pub const CC_ALPHA: u8 = 1;
pub const CC_DIGIT: u8 = 2;
pub const CC_HEX: u8 = 4;
pub const CC_IDENT_START: u8 = 8;
pub const CC_IDENT_CONT: u8 = 16;
pub const CC_SPACE: u8 = 32;
pub const CC_UPPER: u8 = 64;
pub const CC_NON_ASCII: u8 = 128;

static CHAR_CLASS: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        let mut c = 0;
        if b.is_ascii_alphabetic() {
            c |= CC_ALPHA;
        }
        if b.is_ascii_digit() {
            c |= CC_DIGIT;
        }
        if b.is_ascii_hexdigit() {
            c |= CC_HEX;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            c |= CC_IDENT_START;
        }
        if b.is_ascii_alphanumeric() || b == b'_' {
            c |= CC_IDENT_CONT;
        }
        if matches!(b, 9..=13 | b' ') {
            c |= CC_SPACE;
        }
        if b.is_ascii_uppercase() {
            c |= CC_UPPER;
        }
        if b >= 0x80 {
            c |= CC_NON_ASCII;
        }
        t[i] = c;
        i += 1;
    }
    t
};

#[inline(always)]
pub fn char_class(b: u8) -> u8 {
    CHAR_CLASS[b as usize]
}

#[inline(always)]
pub fn is_alpha(b: u8) -> bool {
    char_class(b) & CC_ALPHA != 0
}

#[inline(always)]
pub fn is_digit(b: u8) -> bool {
    char_class(b) & CC_DIGIT != 0
}

#[inline(always)]
pub fn is_hex(b: u8) -> bool {
    char_class(b) & CC_HEX != 0
}

#[inline(always)]
pub fn is_ident_start(b: u8) -> bool {
    char_class(b) & CC_IDENT_START != 0
}

#[inline(always)]
pub fn is_ident_cont(b: u8) -> bool {
    char_class(b) & CC_IDENT_CONT != 0
}

#[inline(always)]
pub fn is_word_cont(b: u8) -> bool {
    char_class(b) & (CC_IDENT_CONT | CC_NON_ASCII) != 0
}

#[inline(always)]
pub fn is_space(b: u8) -> bool {
    char_class(b) & CC_SPACE != 0
}

/// The ten single-byte punctuation characters `( ) , . : ; [ ] { }`.
#[inline(always)]
pub fn is_ascii_punct10(b: u8) -> bool {
    lo_mask_has(0x0C00_5300_0000_0000, b) || matches!(b | 0x20, b'{' | b'}') && b >= 64
}

/// Membership in a bit set of the bytes below 64.
#[inline(always)]
pub fn lo_mask_has(mask: u64, b: u8) -> bool {
    b < 64 && (mask >> b) & 1 != 0
}

/// `line[from..to] == lit`, where `from <= to <= line.len()`.
#[inline(always)]
pub fn slice_eq_str(line: &[u8], from: usize, to: usize, lit: &str) -> bool {
    slice_eq_b(line, from, to, lit.as_bytes())
}

#[inline(always)]
pub fn slice_eq_b(line: &[u8], from: usize, to: usize, lit: &[u8]) -> bool {
    to - from == lit.len() && &line[from..to] == lit
}

#[inline(always)]
pub fn slice_eq_ci(line: &[u8], from: usize, to: usize, lit: &str) -> bool {
    line[from..to].eq_ignore_ascii_case(lit.as_bytes())
}

#[inline]
pub fn slice_starts_with(line: &[u8], from: usize, lit: &str) -> bool {
    slice_starts_b(line, from, lit.as_bytes())
}

#[inline(always)]
pub fn slice_starts_b(line: &[u8], from: usize, lit: &[u8]) -> bool {
    line.get(from..).is_some_and(|s| s.starts_with(lit))
}

/// Compare whole comma-delimited entries without allocating a list of names.
pub fn list_has_ci(list: &str, key: &[u8]) -> bool {
    !list.is_empty()
        && list
            .split(',')
            .any(|e| e.as_bytes().eq_ignore_ascii_case(key))
}

/// The tag a keyword table stores, as a token kind.
#[inline(always)]
pub fn kw_tag_kind(tag: u8) -> TokenKind {
    match tag {
        b'K' => TokenKind::Keyword,
        b'C' => TokenKind::Control,
        b'T' => TokenKind::TypeName,
        b'V' => TokenKind::Constant,
        b'S' => TokenKind::Variable,
        b'O' => TokenKind::Operator,
        b'F' => TokenKind::Function,
        _ => TokenKind::Plain,
    }
}

/// Look up `line[from..from + N]` in a packed table of `N` keyword bytes plus one tag byte per
/// entry, sorted by first byte. Returns 0 when absent.
#[inline(always)]
pub fn kw_tag<const N: usize>(line: &[u8], from: usize, table: &[u8]) -> u8 {
    let Some(key) = line.get(from..).and_then(|s| s.first_chunk::<N>()) else {
        return 0;
    };
    for entry in table.chunks_exact(N + 1) {
        if entry[0] >= key[0] {
            if entry[0] > key[0] {
                return 0;
            }
            if entry.first_chunk::<N>() == Some(key) {
                return entry[N];
            }
        }
    }
    0
}

/// Whether `b0` is in a bit set anchored at `'A'`.
#[inline(always)]
pub fn kw_has_b0(mask: u64, b0: u8) -> bool {
    lo_mask_has(mask, b0.wrapping_sub(b'A'))
}

#[inline(always)]
pub fn kw_to_upper16(line: &[u8], from: usize, slen: usize, buf: &mut [u8; 16]) {
    buf[..slen].copy_from_slice(&line[from..from + slen]);
    buf.make_ascii_uppercase();
}

/// Offset of the first `a` in `line[from..to]`, or `to`.
#[inline(always)]
pub fn find_byte(line: &[u8], from: usize, to: usize, a: u8) -> usize {
    if from >= to {
        return to;
    }
    memchr::memchr(a, &line[from..to]).map_or(to, |i| from + i)
}

#[inline(always)]
pub fn find_byte2(line: &[u8], from: usize, to: usize, a: u8, b: u8) -> usize {
    if from >= to {
        return to;
    }
    memchr::memchr2(a, b, &line[from..to]).map_or(to, |i| from + i)
}

#[inline(always)]
pub fn find_byte3(line: &[u8], from: usize, to: usize, a: u8, b: u8, c: u8) -> usize {
    if from >= to {
        return to;
    }
    memchr::memchr3(a, b, c, &line[from..to]).map_or(to, |i| from + i)
}

/// Decimal integers inline; floats, separators, radixes and suffixes through `scan_number`.
#[inline(always)]
pub fn scan_dec_fast(src: &[u8], at: usize, n: usize) -> usize {
    let mut j = at + 1;
    while j < n && is_digit(src[j]) {
        j += 1;
    }
    if j < n && (src[j] == b'.' || is_ident_cont(src[j])) {
        return scan_number(&src[..n], at);
    }
    j
}

/// End of an escape-free literal quoted by `q` at `i`, or 0 when it has an escape or stays open.
#[inline(always)]
pub fn scan_str_simple(src: &[u8], i: usize, n: usize, q: u8) -> usize {
    let mut j = i + 1;
    while j < n {
        let c = src[j];
        if c == q {
            return j + 1;
        }
        if c == b'\\' {
            return 0;
        }
        j += 1;
    }
    0
}

#[inline(always)]
pub fn is_ascii_printable(src: &[u8]) -> bool {
    // Fold whole chunks without an early exit so the comparison vectorizes.
    src.chunks(32).all(|c| {
        c.iter()
            .fold(true, |ok, &b| ok & (b.wrapping_sub(0x20) < 0x5F))
    })
}

#[inline(always)]
pub fn scan_ident(line: &[u8], at: usize) -> usize {
    let mut i = at;
    while i < line.len() && is_ident_cont(line[i]) {
        i += 1;
    }
    i
}

#[inline(always)]
pub fn scan_hspace(line: &[u8], at: usize) -> usize {
    let mut i = at;
    while i < line.len() && matches!(line[i], b' ' | b'\t') {
        i += 1;
    }
    i
}

#[inline(always)]
fn skip_while(line: &[u8], mut i: usize, f: impl Fn(u8) -> bool) -> usize {
    while i < line.len() && f(line[i]) {
        i += 1;
    }
    i
}

/// A numeric literal: optional sign before a digit, decimal, `0x`, `0b`, `0o`, fraction,
/// exponent, `_` separators and a suffix.
pub fn scan_number(line: &[u8], at: usize) -> usize {
    let n = line.len();
    let digits = |b| is_digit(b) || b == b'_';
    let mut i = at;
    if i + 1 < n && matches!(line[i], b'+' | b'-') && is_digit(line[i + 1]) {
        i += 1;
    }
    // Radix digits are a subset of the identifier bytes the suffix scan accepts.
    if i + 1 < n
        && line[i] == b'0'
        && matches!(line[i + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
    {
        return scan_ident(line, i + 2);
    }
    i = skip_while(line, i, digits);
    if i + 1 < n && line[i] == b'.' && is_digit(line[i + 1]) {
        i = skip_while(line, i + 1, digits);
    }
    if i < n && matches!(line[i], b'e' | b'E') {
        let mut j = i + 1;
        if j < n && matches!(line[j], b'+' | b'-') {
            j += 1;
        }
        if j < n && is_digit(line[j]) {
            i = skip_while(line, j + 1, digits);
        }
    }
    scan_ident(line, i)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QuoteStyle {
    Escaped,
    /// Markup declarations treat backslashes literally.
    Literal,
}

/// Scan a quoted literal; return its end and whether it held an escape.
pub fn scan_quoted<T: Tokens>(
    line: &[u8],
    at: usize,
    q: u8,
    spans: &mut T,
    style: QuoteStyle,
) -> (usize, bool) {
    let n = line.len();
    let mut i = if at < n { at + 1 } else { n };
    let mut escaped = false;
    while i < n {
        // Most literals are short, so look at a few bytes before calling the searcher.
        let escapes = style == QuoteStyle::Escaped;
        let near = line[i..n.min(i + 24)]
            .iter()
            .position(|&c| c == q || escapes && c == b'\\');
        let hit = match style {
            _ if near.is_some() => i + near.unwrap_or(0),
            QuoteStyle::Escaped => find_byte2(line, i, n, q, b'\\'),
            QuoteStyle::Literal => find_byte(line, i, n, q),
        };
        if hit >= n {
            break;
        }
        if line[hit] == q {
            push_span(spans, hit + 1, TokenKind::StringLit);
            return (hit + 1, escaped);
        }
        escaped = true;
        push_span(spans, hit, TokenKind::StringLit);
        i = (hit + 2).min(n);
        push_span(spans, i, TokenKind::Escape);
    }
    push_span(spans, n, TokenKind::StringLit);
    (n, escaped)
}

#[inline]
pub fn lex_quoted_string<T: Tokens>(line: &[u8], at: usize, q: u8, spans: &mut T) -> usize {
    scan_quoted(line, at, q, spans, QuoteStyle::Escaped).0
}

pub const FNV_OFFSET_32: u32 = 0x811c_9dc5;

#[inline]
pub fn fnv1a_byte(h: u32, b: u8) -> u32 {
    (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
}

/// FNV-1a of a heredoc or dollar-quote delimiter, which `LexState` carries instead of its text.
pub fn fnv1a_32(line: &[u8], from: usize, to: usize) -> u32 {
    line[from.min(to)..to]
        .iter()
        .fold(FNV_OFFSET_32, |h, &b| fnv1a_byte(h, b))
}

/// Call target, SCREAMING constant, leading-uppercase type, or plain.
#[inline(always)]
pub fn classify_ident_fallback(line: &[u8], from: usize, to: usize) -> TokenKind {
    if line.get(scan_hspace(line, to)) == Some(&b'(') {
        return TokenKind::Function;
    }
    let b0 = line[from];
    if b0.is_ascii_lowercase() {
        return TokenKind::Plain;
    }
    let word = &line[from..to];
    if word.len() >= 2
        && !word.iter().any(u8::is_ascii_lowercase)
        && word.iter().any(u8::is_ascii_uppercase)
    {
        return TokenKind::Constant;
    }
    if b0.is_ascii_uppercase() {
        return TokenKind::TypeName;
    }
    TokenKind::Plain
}

/// Decode the scalar at `line[at]`; an ill-formed byte is U+FFFD of length 1.
#[inline]
pub fn decode_utf8(line: &[u8], at: usize) -> (u32, usize) {
    const BAD: (u32, usize) = (0xFFFD, 1);
    let b0 = line[at];
    if b0 < 0x80 {
        return (b0.into(), 1);
    }
    let tail = |i: usize| match line.get(at + i) {
        Some(&b) if b & 0xC0 == 0x80 => Some(u32::from(b & 0x3F)),
        _ => None,
    };
    let Some(b1) = tail(1) else { return BAD };
    if (0xC2..0xE0).contains(&b0) {
        return (u32::from(b0 & 0x1F) << 6 | b1, 2);
    }
    let Some(b2) = tail(2) else { return BAD };
    if b0 & 0xF0 == 0xE0 {
        let c = u32::from(b0 & 0x0F) << 12 | b1 << 6 | b2;
        // Overlong forms and surrogates are ill-formed.
        return if c < 0x800 || (0xD800..0xE000).contains(&c) {
            BAD
        } else {
            (c, 3)
        };
    }
    let Some(b3) = tail(3) else { return BAD };
    let c = u32::from(b0 & 0x07) << 18 | b1 << 12 | b2 << 6 | b3;
    if b0 & 0xF8 == 0xF0 && (0x1_0000..0x11_0000).contains(&c) {
        (c, 4)
    } else {
        BAD
    }
}

#[cfg(test)]
mod tests {
    use super::decode_utf8;

    #[test]
    fn decoding_agrees_with_the_standard_library() {
        for c in '\0'..=char::MAX {
            let mut buf = [0; 4];
            let s = c.encode_utf8(&mut buf).as_bytes();
            assert_eq!(decode_utf8(s, 0), (c.into(), s.len()));
        }
        let mut seed = 1u32;
        for _ in 0..200_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let b = (seed | 0x8080_0080).to_be_bytes();
            let want = match std::str::from_utf8(&b) {
                Ok(s) => s.chars().next(),
                Err(e) => std::str::from_utf8(&b[..e.valid_up_to()])
                    .unwrap()
                    .chars()
                    .next(),
            };
            let want = want.map_or((0xFFFD, 1), |c| (c.into(), c.len_utf8()));
            assert_eq!(decode_utf8(&b, 0), want, "{b:x?}");
        }
    }
}
