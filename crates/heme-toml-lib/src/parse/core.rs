//! `pkg/toml/parse/core.blood`.
use crate::*;

/// Maximum container depth below the document root and segments per key.
pub(crate) const MAX_DEPTH: u64 = 64;

pub(crate) const SMALL_TABLE_LIMIT: u64 = 32;

pub(crate) const DEC_MAX_DIV10: u64 = 1844674407370955161;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Mode {
    Parse,
    Check,
    Tagged,
}

/// Whether `assignment` may invoke fast LF scanners or must stay inside exact oracles.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ValueScan {
    Fast,
    Exact,
}

/// Whether the scanner reads LF-normalized text or raw source bytes (preserving CRLF spans).
#[derive(Clone, Copy, Debug)]
pub enum EolMode {
    Lf,
    Raw,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Parser {
    pub at: u64,
    pub mode: Mode,
    pub spec: Spec,
    pub eol: EolMode,
}

#[cold]
pub(crate) fn err_at(sb: &[u8], at: u64, msg: &str) -> Error {
    let pos: u64 = if at > sb.len() as u64 {
        sb.len() as u64
    } else {
        at
    };
    let mut line: u64 = 1;
    let mut start: u64 = 0;
    let mut i: u64 = 0;
    while i < pos {
        let nl: u64 = rt::bytes::find_byte(sb, i, pos, 10);
        if nl >= pos {
            break;
        }
        line = line + 1;
        start = nl + 1;
        i = start;
    }
    // Count Unicode scalar values, not UTF-8 code units. The offset stays byte-based.
    let mut col: u64 = 1;
    for j in start..pos {
        if (sb[j as usize] & 0xc0) != 0x80 {
            col += 1;
        }
    }
    Error {
        line,
        col,
        offset: pos,
        msg: rt::owned(&msg),
    }
}

/// Maps an offset in CRLF-normalized text back to the byte offset in `orig`.
#[cold]
pub(crate) fn raw_offset(orig: &[u8], norm_pos: u64) -> u64 {
    let ob = orig;
    let mut raw: u64 = 0;
    let mut norm: u64 = 0;
    while raw < ob.len() as u64 && norm < norm_pos {
        if ob[raw as usize] == 13
            && raw.wrapping_add(1) < ob.len() as u64
            && ob[raw.wrapping_add(1) as usize] == 10
        {
            raw = raw.wrapping_add(1);
        }
        raw = raw.wrapping_add(1);
        norm = norm.wrapping_add(1);
    }
    raw
}

/// `s` with every CRLF turned into LF. Lone CR stays and is refused as a control character,
/// so a document cannot smuggle one into whitespace, a comment, or a string.
#[cold]
pub(crate) fn normalize(s: &[u8]) -> Bytes {
    let n: u64 = s.len() as u64;
    let mut out: Bytes = Bytes::with_capacity(n as usize);
    let mut seg: u64 = 0;
    let mut i: u64 = 0;
    while i < n {
        let hit: u64 = rt::bytes::find_byte(s, i, n, 13);
        if hit >= n {
            break;
        }
        if hit.wrapping_add(1) < n && s[hit.wrapping_add(1) as usize] == b'\n' {
            if hit > seg {
                rt::push_bytes(&mut out, &s[seg as usize..hit as usize]);
            }
            seg = hit.wrapping_add(1);
            i = hit.wrapping_add(2);
        } else {
            i = hit.wrapping_add(1);
        }
    }
    if seg < n {
        rt::push_bytes(&mut out, &s[seg as usize..n as usize]);
    }
    out
}

/// Single-pass branchless SIMD scan: bit 0 = any byte `>= 0x80`, bit 1 = any `\r`.
pub fn scan_ascii_and_cr(s: &[u8]) -> u8 {
    let n: u64 = s.len() as u64;
    let mut at: u64 = 0;
    let vcr: U8x32 = U8x32::splat(13);
    let mut acc_hi: U8x32 = U8x32::splat(0);
    let mut acc_cr: M8x32 = acc_hi.eq(vcr);
    if n >= 128 {
        let lim128: u64 = n.wrapping_sub(128);
        while at <= lim128 {
            let w0_: &[_; 128] = rt::window(s, at);
            let x0: U8x32 = U8x32::load(w0_, 0);
            let x1: U8x32 = U8x32::load(w0_, 32);
            let x2: U8x32 = U8x32::load(w0_, 64);
            let x3: U8x32 = U8x32::load(w0_, 96);
            acc_hi = acc_hi | ((x0 | x1) | (x2 | x3));
            acc_cr = acc_cr | (x0.eq(vcr) | x1.eq(vcr)) | (x2.eq(vcr) | x3.eq(vcr));
            at = at.wrapping_add(128);
        }
    }
    while n.wrapping_sub(at) >= 32 {
        let x: U8x32 = U8x32::load(s, at as usize);
        acc_hi = acc_hi | x;
        acc_cr = acc_cr | x.eq(vcr);
        at = at.wrapping_add(32);
    }
    let mut flags: u8 = 0;
    if acc_hi.ge(U8x32::splat(128)).any() {
        flags = flags | 1;
    }
    if acc_cr.any() {
        flags = flags | 2;
    }
    let mut tail_or: u8 = 0;
    while at < n {
        let b: u8 = s[at as usize];
        tail_or = tail_or | b;
        if b == b'\r' {
            flags = flags | 2;
        }
        at = at.wrapping_add(1);
    }
    if tail_or >= 128 {
        flags = flags | 1;
    }
    flags
}

#[inline]
pub(crate) fn is_digit(b: u8) -> bool {
    b.wrapping_sub(48) <= 9
}

pub(crate) const BARE_KEY: [u8; 256] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0,
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1,
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[inline]
pub(crate) fn is_bare(b: u8) -> bool {
    BARE_KEY[b as u64 as usize] != 0
}

/// First offset `>= from` that is not a TOML bare-key byte (`A-Z`, `a-z`, `0-9`, `-`, `_`).
#[inline(always)]
pub fn scan_bare_end(s: &[u8], from: u64) -> u64 {
    let n: u64 = s.len() as u64;
    if from >= n {
        return n;
    }
    let mut at: u64 = from;
    if n >= 16 {
        let lim: u64 = n.wrapping_sub(16);
        let v32: U8x16 = U8x16::splat(32);
        let va: U8x16 = U8x16::splat(97);
        let v25: U8x16 = U8x16::splat(25);
        let v0: U8x16 = U8x16::splat(48);
        let v9: U8x16 = U8x16::splat(9);
        let vdash: U8x16 = U8x16::splat(45);
        let vunder: U8x16 = U8x16::splat(95);
        while at <= lim {
            let v: U8x16 = U8x16::load(s, at as usize);
            let ok: M8x16 = ((v | v32) - va).le(v25) | (v - v0).le(v9) | v.eq(vdash) | v.eq(vunder);
            let bad: u32 = (!ok).bitmask();
            if bad != 0 {
                return at.wrapping_add(bad.trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(16);
        }
    }
    while at < n && is_bare(s[at as usize]) {
        at = at.wrapping_add(1);
    }
    at
}

/// Advances `at` past optional TOML `ws` (`' '` or `'\t'`), `'='`, and trailing `ws`.
/// Returns `true` when `'='` was consumed; otherwise leaves `at` at the first non-`ws` byte
/// (or `s.len()`).
#[inline(always)]
pub(crate) fn scan_assign_ws(at: &mut u64, s: &[u8]) -> bool {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    if i.wrapping_add(2) < n
        && s[i as usize] == b' '
        && s[i.wrapping_add(1) as usize] == b'='
        && s[i.wrapping_add(2) as usize] == b' '
    {
        i = i.wrapping_add(3);
        if i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
            skip_ws_lf(&mut i, s);
        }
        *at = i;
        return true;
    }
    skip_ws_lf(&mut i, s);
    if i >= n || s[i as usize] != b'=' {
        *at = i;
        return false;
    }
    i = i.wrapping_add(1);
    skip_ws_lf(&mut i, s);
    *at = i;
    true
}

/// Bitmask where each byte is `a`, `b`, an ASCII control byte (`< 0x20`), or DEL (`0x7F`).
/// Valid UTF-8 bytes (`>= 0x80`) stream past. Uses direct unsigned comparisons instead of the
/// generic out-of-line nibble-LUT scanner in `std.bytes` (avoids 2x `vpshufb`, call frame, and
/// runtime mode switch on every string and key).
#[inline(always)]
pub(crate) fn stop_mask32(sb: &[u8], at: u64, a: u8, b: u8) -> u32 {
    let v: U8x32 = U8x32::load(sb, at as usize);
    (v.lt(U8x32::splat(32u8))
        | v.eq(U8x32::splat(127u8))
        | v.eq(U8x32::splat(a))
        | v.eq(U8x32::splat(b)))
    .bitmask()
}

/// Stride-64 continuation and tail for `scan_stop` when a run exceeds 32 bytes or nears EOF.
pub(crate) fn scan_stop_tail(sb: &[u8], from: u64, a: u8, b: u8) -> u64 {
    let n: u64 = sb.len() as u64;
    let mut at: u64 = from;
    if n >= 64 {
        let lim64: u64 = n.wrapping_sub(64);
        while at <= lim64 {
            let w1_: &[_; 64] = rt::window(sb, at);
            let v0: U8x32 = U8x32::load(w1_, 0);
            let v1: U8x32 = U8x32::load(w1_, 32);
            let h0: M8x32 = v0.lt(U8x32::splat(32u8))
                | v0.eq(U8x32::splat(127u8))
                | v0.eq(U8x32::splat(a))
                | v0.eq(U8x32::splat(b));
            let h1: M8x32 = v1.lt(U8x32::splat(32u8))
                | v1.eq(U8x32::splat(127u8))
                | v1.eq(U8x32::splat(a))
                | v1.eq(U8x32::splat(b));
            if (h0 | h1).any() {
                let m0: u32 = h0.bitmask();
                if m0 != 0 {
                    return at.wrapping_add(m0.trailing_zeros() as u32 as u64);
                }
                return at
                    .wrapping_add(32)
                    .wrapping_add(h1.bitmask().trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(64);
        }
    }
    if n >= 16 {
        let lim16: u64 = n.wrapping_sub(16);
        while at <= lim16 {
            let v: U8x16 = U8x16::load(sb, at as usize);
            let hit: u32 = (v.lt(U8x16::splat(32u8))
                | v.eq(U8x16::splat(127u8))
                | v.eq(U8x16::splat(a))
                | v.eq(U8x16::splat(b)))
            .bitmask();
            if hit != 0 {
                return at.wrapping_add(hit.trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(16);
        }
        if at < n {
            let v: U8x16 = U8x16::load(sb, lim16 as usize);
            let hit: u32 = (v.lt(U8x16::splat(32u8))
                | v.eq(U8x16::splat(127u8))
                | v.eq(U8x16::splat(a))
                | v.eq(U8x16::splat(b)))
            .bitmask()
                & 0xffff_ffffu32.wrapping_shl(at.wrapping_sub(lim16) as u32);
            if hit != 0 {
                return lim16.wrapping_add(hit.trailing_zeros() as u32 as u64);
            }
        }
        return n;
    }
    while at < n {
        let c: u8 = sb[at as usize];
        if c < 32 || c == 127 || c == a || c == b {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

/// First byte of `sb[from..]` that is `a`, `b`, `< 0x20`, or DEL (`0x7F`), or `sb.len`.
/// Probes the first 32 bytes inline so typical keys and strings return with zero call overhead.
#[inline(always)]
pub(crate) fn scan_stop(sb: &[u8], from: u64, a: u8, b: u8) -> u64 {
    let n: u64 = sb.len() as u64;
    if from >= n {
        return n;
    }
    if n.wrapping_sub(from) >= 32 {
        let hit0: u32 = stop_mask32(sb, from, a, b);
        if hit0 != 0 {
            return from.wrapping_add(hit0.trailing_zeros() as u32 as u64);
        }
        return scan_stop_tail(sb, from.wrapping_add(32), a, b);
    }
    scan_stop_tail(sb, from, a, b)
}

/// First byte in `sb[from..]` that is a control byte or DEL, for comments.
#[inline(always)]
pub(crate) fn scan_ctrl_stop(sb: &[u8], from: u64) -> u64 {
    scan_stop(sb, from, 0, 0)
}

pub(crate) fn strip_underscores(sb: &[u8], start: u64, end: u64) -> Bytes {
    let mut out: Bytes = Bytes::with_capacity((end - start) as usize);
    for i in start..end {
        let b: u8 = sb[i as usize];
        if b != b'_' {
            rt::push_byte(&mut out, b);
        }
    }
    out
}

#[inline]
pub(crate) fn parser_bad(p: Parser, sb: &[u8], msg: &str) -> Error {
    err_at(sb, p.at, msg)
}

#[inline]
pub(crate) fn parser_skip_ws(p: &mut Parser, sb: &[u8]) {
    let n: u64 = sb.len() as u64;
    let mut i: u64 = p.at;
    while i < n {
        let b: u8 = sb[i as usize];
        if b != b' ' && b != b'\t' {
            break;
        }
        i = i.wrapping_add(1);
    }
    p.at = i;
}

#[inline]
pub fn parser_at_eol(p: Parser, s: &[u8]) -> bool {
    p.at < s.len() as u64
        && (s[p.at as usize] == b'\n'
            || (matches!(p.eol, EolMode::Raw)
                && s[p.at as usize] == b'\r'
                && p.at + 1 < s.len() as u64
                && s[(p.at + 1) as usize] == b'\n'))
}

#[inline(always)]
pub fn parser_eat_nl(p: &mut Parser, s: &[u8]) -> bool {
    if p.at < s.len() as u64 {
        if s[p.at as usize] == b'\n' {
            p.at += 1;
            return true;
        }
        if matches!(p.eol, EolMode::Raw)
            && s[p.at as usize] == b'\r'
            && p.at + 1 < s.len() as u64
            && s[(p.at + 1) as usize] == b'\n'
        {
            p.at += 2;
            return true;
        }
    }
    false
}

#[inline]
pub(crate) fn parser_skip_comment(p: &mut Parser, s: &[u8]) -> Result<Span, Error> {
    let start: u64 = p.at;
    let n: u64 = s.len() as u64;
    let mut i: u64 = start.wrapping_add(1);
    while i < n {
        i = scan_ctrl_stop(s, i);
        if i >= n {
            break;
        }
        let b: u8 = s[i as usize];
        if b == b'\n'
            || (matches!(p.eol, EolMode::Raw)
                && b == b'\r'
                && i.wrapping_add(1) < n
                && s[i.wrapping_add(1) as usize] == b'\n')
        {
            break;
        }
        if b == b'\t' {
            i = i.wrapping_add(1);
            continue;
        }
        p.at = i;
        return Err(parser_bad(*p, s, "control character in a comment"));
    }
    p.at = i;
    Ok(Span { start, end: i })
}

/// The end of a statement: optional whitespace and comment, then a newline or end of document.
#[inline]
pub(crate) fn parser_line_end(p: &mut Parser, s: &[u8]) -> Result<(), Error> {
    parser_skip_ws(p, s);
    if p.at < s.len() as u64 && s[p.at as usize] == b'#' {
        let _ = parser_skip_comment(p, s)?;
    }
    if p.at >= s.len() as u64 {
        return Ok(());
    }
    if !parser_eat_nl(p, s) {
        return Err(parser_bad(*p, s, "expected a newline after the statement"));
    };
    Ok(())
}

#[inline]
pub fn is_composite_val(v: &Value) -> bool {
    match v {
        Value::Array(..) | Value::Table(..) => true,
        _ => false,
    }
}

/// Caller must guarantee `at < s.len && s[at] == '"'`.
#[inline(always)]
pub(crate) fn scan_plain_str_at(s: &[u8], at: u64) -> u64 {
    let n: u64 = s.len() as u64;
    let body: u64 = at.wrapping_add(1);
    let end: u64 = scan_stop(s, body, b'"', b'\\');
    if end >= n || s[end as usize] != b'"' {
        return 0;
    }
    if end == body && end.wrapping_add(1) < n && s[end.wrapping_add(1) as usize] == b'"' {
        return 0;
    }
    end.wrapping_add(1)
}

/// Caller must guarantee `at < s.len && s[at] == '\''`.
/// Returns `end + 1` for a plain single-line literal string with no control chars or `'''`, else `0`.
#[inline(always)]
pub fn scan_plain_lit_at(s: &[u8], at: u64) -> u64 {
    let n: u64 = s.len() as u64;
    let body: u64 = at.wrapping_add(1);
    let end: u64 = scan_stop(s, body, b'\'', b'\'');
    if end >= n || s[end as usize] != b'\'' {
        return 0;
    }
    if end == body && end.wrapping_add(1) < n && s[end.wrapping_add(1) as usize] == b'\'' {
        return 0;
    }
    end.wrapping_add(1)
}

#[inline(always)]
pub fn scan_plain_str(s: &[u8], at: u64) -> u64 {
    if at >= s.len() as u64 || s[at as usize] != b'"' {
        return 0;
    }
    scan_plain_str_at(s, at)
}

/// Scan a single key segment into a compact `KeyRef` (LF-normalized input).
#[inline]
pub(crate) fn scan_key_ref(
    at: &mut u64,
    s: &[u8],
    spec: Spec,
    decoded: &mut Vec<Str>,
    free_decoded: &mut Vec<u64>,
) -> Result<KeyRef, Error> {
    let n: u64 = s.len() as u64;
    let start: u64 = *at;
    if start >= n {
        return Err(err_at(s, start, "expected a key"));
    }
    let c: u8 = s[start as usize];
    if is_bare(c) {
        let end: u64 = scan_bare_end(s, start);
        *at = end;
        return Ok(KeyRef {
            from: start,
            to: end | KEY_JSON_SAFE,
        });
    }
    if c == b'"' {
        let end: u64 = scan_stop(s, start.wrapping_add(1), b'"', b'\\');
        if end < n && s[end as usize] == b'"' {
            *at = end.wrapping_add(1);
            return Ok(KeyRef {
                from: start.wrapping_add(1),
                to: end | KEY_JSON_SAFE,
            });
        }
        let mut qp = Parser {
            at: start,
            mode: Mode::Parse,
            spec,
            eol: EolMode::Lf,
        };
        let lex: Lexeme = parser_string(&mut qp, s, false, Mode::Parse)?;
        *at = qp.at;
        return Ok(match lex {
            Lexeme::Source { from, to } => KeyRef { from, to },
            Lexeme::Decoded(text) => KeyRef {
                from: decoded_push(decoded, free_decoded, text),
                to: KEY_DECODED,
            },
        });
    }
    if c == b'\'' {
        let end: u64 = scan_stop(s, start.wrapping_add(1), b'\'', b'\'');
        if end < n && s[end as usize] == b'\'' {
            *at = end.wrapping_add(1);
            return Ok(KeyRef {
                from: start.wrapping_add(1),
                to: end,
            });
        }
        let mut qp = Parser {
            at: start,
            mode: Mode::Parse,
            spec,
            eol: EolMode::Lf,
        };
        let lex: Lexeme = parser_string(&mut qp, s, false, Mode::Parse)?;
        *at = qp.at;
        return Ok(match lex {
            Lexeme::Source { from, to } => KeyRef { from, to },
            Lexeme::Decoded(text) => KeyRef {
                from: decoded_push(decoded, free_decoded, text),
                to: KEY_DECODED,
            },
        });
    }
    Err(err_at(s, start, "invalid character at the start of a key"))
}

pub const AMODE_SKIP: u8 = 0;

pub const AMODE_JSON_NODE: u8 = 1;

pub const AMODE_JSON_STREAM: u8 = 2;

pub const AMODE_SEEK_LEAF: u8 = 3;

pub const AMODE_KEEP: u8 = 4;
