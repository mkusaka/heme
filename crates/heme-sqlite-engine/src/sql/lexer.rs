use crate::*;

/// The catalog and the SELECT parser use the same source coordinates. Spans always
/// include quotes; only evaluation spans (StrSpan/Val) address decoded literal bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: u8,
    pub off: u64,
    pub len: u64,
}

pub const TK_END: u8 = 0;

pub const TK_IDENT: u8 = 1;

pub const TK_NUM: u8 = 2;

pub const TK_STR: u8 = 3;

pub const TK_BLOB: u8 = 4;

pub const TK_PUNCT: u8 = 5;

pub const TK_QUOTED: u8 = 6;

pub const TK_BAD: u8 = 7;

pub const MAX_SQL_BYTES: u64 = 1_048_576;

pub const MAX_SQL_TOKENS: u64 = 32_768;

#[inline]
pub fn is_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == 12
}

#[inline]
pub fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

#[inline]
pub fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c > 127
}

#[inline]
pub fn is_ident(c: u8) -> bool {
    is_ident_start(c) || is_digit(c) || c == b'$'
}

#[inline]
pub fn is_ident_token(t: Token) -> bool {
    t.kind == TK_IDENT || t.kind == TK_QUOTED
}

#[inline]
pub fn tok_after(t: Token) -> u64 {
    t.off + t.len
}

#[inline]
pub fn tok_is(b: &[u8], t: Token, word: &str) -> bool {
    if t.kind != TK_IDENT || t.len != word.len() as u64 {
        return false;
    }
    for i in 0..t.len {
        if b[(t.off + i) as usize].to_ascii_uppercase()
            != word.as_bytes()[i as usize].to_ascii_uppercase()
        {
            return false;
        }
    }
    true
}

#[inline]
pub fn tok_punct(b: &[u8], t: Token, c: u8) -> bool {
    t.kind == TK_PUNCT && t.len == 1 && b[t.off as usize] == c
}

pub fn raw_text(b: &[u8], t: Token) -> CompactString {
    CompactString::from_utf8(&b[t.off as usize..tok_after(t) as usize]).unwrap_or_default()
}

pub fn span_text(b: &[u8], t: Token) -> CompactString {
    if t.kind != TK_QUOTED && t.kind != TK_STR && t.kind != TK_BLOB {
        return raw_text(b, t);
    }
    let start: u64 = if t.kind == TK_BLOB {
        t.off + 2
    } else {
        t.off + 1
    };
    let end: u64 = tok_after(t) - 1;
    let quote = b[(start - 1) as usize];
    if quote == b'[' {
        return CompactString::from_utf8(&b[start as usize..end as usize]).unwrap_or_default();
    }
    let hit = find_byte(b, start, end, quote);
    if hit == end {
        return CompactString::from_utf8(&b[start as usize..end as usize]).unwrap_or_default();
    }
    let mut out = Bytes::with_capacity((end - start) as usize);
    let mut i = start;
    let mut stop = hit;
    loop {
        if stop > i {
            out.extend_from_slice(&b[i as usize..stop as usize]);
        }
        if stop == end {
            break;
        }
        out.push(quote);
        i = if stop + 1 < end { stop + 2 } else { end };
        stop = find_byte(b, i, end, quote);
    }
    CompactString::from_utf8(out).unwrap_or_default()
}

/// Numeric prefixes in stored TEXT follow different rules from SQL literals:
/// '_' separators and hexadecimal notation are lexical, never conversions.
pub fn literal_digit(c: u8, hex: bool) -> bool {
    is_digit(c) || (hex && c.to_ascii_uppercase() >= b'A' && c.to_ascii_uppercase() <= b'F')
}

#[derive(Clone, Copy, Debug)]
pub enum Digits {
    Text,
    Decimal,
    Hex,
}

pub fn digits_end(b: &[u8], at: u64, kind: Digits) -> u64 {
    let hex = matches!(kind, Digits::Hex);
    let mut i = at;
    while i < b.len() as u64 && literal_digit(b[i as usize], hex) {
        i += 1;
        if !matches!(kind, Digits::Text)
            && i + 1 < b.len() as u64
            && b[i as usize] == b'_'
            && literal_digit(b[(i + 1) as usize], hex)
        {
            i += 1;
        }
    }
    i
}

pub fn decimal_end(b: &[u8], at: u64, kind: Digits) -> u64 {
    let mut i = digits_end(b, at, kind);
    if i < b.len() as u64 && b[i as usize] == b'.' {
        let start: u64 = i + 1;
        i = digits_end(b, start, kind);
        if start == at + 1 && i == start {
            return at;
        }
    }
    if i == at {
        return at;
    }
    if i < b.len() as u64 && (b[i as usize] == b'e' || b[i as usize] == b'E') {
        let mut j: u64 = i + 1;
        if j < b.len() as u64 && (b[j as usize] == b'+' || b[j as usize] == b'-') {
            j += 1;
        }
        if j < b.len() as u64 && is_digit(b[j as usize]) {
            i = digits_end(b, j, kind);
        }
    }
    i
}

pub fn numeric_spelling(b: &[u8], t: Token) -> CompactString {
    let start = t.off;
    let end = tok_after(t);
    let hit = find_byte(b, start, end, b'_');
    if hit == end {
        return CompactString::from_utf8(&b[start as usize..end as usize]).unwrap_or_default();
    }
    let mut s = Bytes::with_capacity((end - start) as usize);
    let mut i = start;
    let mut stop = hit;
    loop {
        if stop > i {
            s.extend_from_slice(&b[i as usize..stop as usize]);
        }
        if stop == end {
            break;
        }
        i = stop + 1;
        stop = find_byte(b, i, end, b'_');
    }
    CompactString::from_utf8(s).unwrap_or_default()
}

pub fn literal_number(b: &[u8], t: Token) -> Option<Val> {
    let text = numeric_spelling(b, t);
    if text.len() > 2
        && text.as_bytes()[0] == b'0'
        && text.as_bytes()[1].to_ascii_uppercase() == b'X'
    {
        let n: u64 = match parse_u64_radix(&text[2..text.len()], 16) {
            Ok(v) => v,
            Err(_) => return None,
        };
        return Some(Val::Int(n as i64));
    }
    if let Some(n) = parse_i64_opt(&text) {
        return Some(Val::Int(n));
    }
    if let Some(f) = parse_f64_opt(&text) {
        return Some(Val::Real(f));
    }
    None
}

pub fn quoted_token(b: &[u8], at: u64, start: u64, kind: u8) -> Token {
    let q = b[start as usize];
    let close: u8 = if q == b'[' { b']' } else { q };
    let mut i: u64 = start + 1;
    while i < b.len() as u64 {
        let hit = find_byte(b, i, b.len() as u64, close);
        if hit >= b.len() as u64 {
            break;
        }
        if q != b'[' && kind != TK_BLOB && hit + 1 < b.len() as u64 && b[(hit + 1) as usize] == q {
            i = hit + 2;
            continue;
        }
        return Token {
            kind,
            off: at,
            len: hit - at + 1,
        };
    }
    Token {
        kind: TK_BAD,
        off: at,
        len: b.len() as u64 - at,
    }
}

pub fn lex_at_inner(b: &[u8], from: u64) -> Token {
    let mut at = from;
    while at < b.len() as u64 {
        let ch = b[at as usize];
        if ch == b' ' {
            at += 1;
            if at < b.len() as u64 && b[at as usize] == b' ' {
                while b.len() as u64 - at >= 64 {
                    let non: u64 = mask64(b, at, b' ') ^ u64::MAX;
                    if non != 0 {
                        at += non.trailing_zeros() as u64;
                        break;
                    }
                    at += 64;
                }
                while at < b.len() as u64 && b[at as usize] == b' ' {
                    at += 1;
                }
            }
            continue;
        }
        if ch < b' ' && is_space(ch) {
            at += 1;
            continue;
        }
        if ch == b'-' && at + 1 < b.len() as u64 && b[(at + 1) as usize] == b'-' {
            at = find_byte(b, at + 2, b.len() as u64, b'\n');
            continue;
        }
        if ch == b'/' && at + 1 < b.len() as u64 && b[(at + 1) as usize] == b'*' {
            let start = at;
            let mut scan: u64 = at + 2;
            loop {
                let star = find_byte(b, scan, b.len() as u64, b'*');
                if b.len() as u64 - star <= 1 {
                    return Token {
                        kind: TK_BAD,
                        off: start,
                        len: b.len() as u64 - start,
                    };
                }
                if b[(star + 1) as usize] == b'/' {
                    at = star + 2;
                    break;
                }
                scan = star + 1;
            }
            continue;
        }
        break;
    }
    if at >= b.len() as u64 {
        return Token {
            kind: TK_END,
            off: b.len() as u64,
            len: 0,
        };
    }
    let c = b[at as usize];
    let next: u8 = if at + 1 < b.len() as u64 {
        b[(at + 1) as usize]
    } else {
        0
    };
    if c == b'\'' {
        return quoted_token(b, at, at, TK_STR);
    }
    if c == b'"' || c == b'[' || c == b'`' {
        return quoted_token(b, at, at, TK_QUOTED);
    }
    if (c == b'x' || c == b'X') && next == b'\'' {
        return quoted_token(b, at, at + 1, TK_BLOB);
    }
    if is_ident_start(c) {
        let mut end: u64 = at + 1;
        while end < b.len() as u64 && is_ident(b[end as usize]) {
            end += 1;
        }
        return Token {
            kind: TK_IDENT,
            off: at,
            len: end - at,
        };
    }
    if is_digit(c) || (c == b'.' && is_digit(next)) {
        let hex = c == b'0' && next.to_ascii_uppercase() == b'X';
        let end: u64 = if hex {
            digits_end(b, at + 2, Digits::Hex)
        } else {
            decimal_end(b, at, Digits::Decimal)
        };
        let bad = (hex && end == at + 2)
            || (end < b.len() as u64
                && (is_ident_start(b[end as usize]) || b[end as usize] == b'.'));
        return Token {
            kind: if bad { TK_BAD } else { TK_NUM },
            off: at,
            len: end - at,
        };
    }
    if c == b'-' && next == b'>' {
        let arrow: u64 = if at + 2 < b.len() as u64 && b[(at + 2) as usize] == b'>' {
            3
        } else {
            2
        };
        return Token {
            kind: TK_PUNCT,
            off: at,
            len: arrow,
        };
    }
    let pair = ((c == b'<' || c == b'>' || c == b'!' || c == b'=') && next == b'=')
        || (c == b'<' && next == b'>')
        || ((c == b'|' || c == b'<' || c == b'>') && c == next);
    Token {
        kind: TK_PUNCT,
        off: at,
        len: if pair { 2 } else { 1 },
    }
}

#[inline]
pub fn lex_at(b: &[u8], from: u64) -> Token {
    lex_at_inner(b, from)
}

/// Sparse SQL (long comments or literals) reserves little; dense SQL grows.
pub fn token_reserve(len: u64) -> u64 {
    (len / 12 + 8).min(16)
}

pub fn tokenize_inner(src: &[u8]) -> Result<Vec<Token>, Error> {
    if src.len() as u64 > MAX_SQL_BYTES {
        return Err(Error::Unsupported);
    }
    let mut toks = Vec::with_capacity(token_reserve(src.len() as u64) as usize);
    let mut at: u64 = 0;
    loop {
        let t = lex_at(src, at);
        if t.kind == TK_END {
            break;
        }
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        if toks.len() as u64 >= MAX_SQL_TOKENS {
            return Err(Error::Unsupported);
        }
        toks.push(t);
        at = tok_after(t);
    }
    Ok(toks)
}

#[inline]
pub fn tokenize(src: &[u8]) -> Result<Vec<Token>, Error> {
    tokenize_inner(src)
}

/// Tokens a statement scan keeps for its parser. Past [[tokenize]]'s caps it
/// keeps none, and the caller lexes or streams the statement itself.
#[derive(Debug)]
pub struct TokenSink {
    pub keep: bool,
    pub toks: Vec<Token>,
}

impl TokenSink {
    pub fn new(b: &[u8], keep: bool) -> TokenSink {
        if !keep || b.len() as u64 > MAX_SQL_BYTES {
            return TokenSink {
                keep: false,
                toks: Vec::new(),
            };
        }
        TokenSink {
            keep: true,
            toks: Vec::with_capacity(token_reserve(b.len() as u64) as usize),
        }
    }
}

impl TokenSink {
    pub fn push(&mut self, t: Token) {
        if !self.keep {
            return;
        }
        if self.toks.len() as u64 >= MAX_SQL_TOKENS {
            self.keep = false;
            self.toks = Vec::new();
            return;
        }
        self.toks.push(t);
    }
}

pub fn decode_blob(lits: &mut Vec<u8>, hex: &str, at: u64) -> Result<Val, Error> {
    let mut bytes = Bytes::new();
    let len: u64 = match push_hex_decoded(&mut bytes, hex) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(Error::Sql(at)),
    };
    let off = lits.len() as u64;
    if off + len > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    lits.extend_from_slice(&bytes);
    Ok(Val::LitBlob {
        off: off as u32,
        len: len as u32,
    })
}
