//! `pkg/toml/parse/string.blood`.
use crate::*;

#[derive(Clone, Debug)]
pub enum Lexeme {
    Source { from: u64, to: u64 },
    Decoded(Str),
}

impl Lexeme {
    pub fn own(self, s: &[u8]) -> Result<Str, Error> {
        match self {
            Lexeme::Source { from, to } => decode_utf8(&s[from as usize..to as usize]),
            Lexeme::Decoded(text) => Ok(text),
        }
    }
}

/// The fast paths discard the byte offset and reason. Only the exact parser
/// needs to locate a line and column or build an error message.
#[derive(Clone, Copy, Debug)]
pub enum StringFault {
    HexDigit(u64),
    Scalar(u64),
    Continuation(u64),
    EscapeEnd(u64),
    Escape(u64),
    End(u64),
    Control(u64),
}

impl StringFault {
    #[cold]
    pub fn diagnostic(self, s: &[u8]) -> Error {
        match self {
            StringFault::HexDigit(at) => err_at(s, at, "expected a hexadecimal digit in an escape"),
            StringFault::Scalar(at) => err_at(s, at, "escape is not a Unicode scalar value"),
            StringFault::Continuation(at) => {
                err_at(s, at, "a line-ending backslash must end its line")
            }
            StringFault::EscapeEnd(at) => err_at(s, at, "unterminated escape"),
            StringFault::Escape(at) => err_at(s, at, "invalid escape in a string"),
            StringFault::End(at) => err_at(s, at, "unterminated string"),
            StringFault::Control(at) => err_at(s, at, "control character in a string"),
        }
    }
}

#[inline]
pub fn is_multiline(s: &[u8], at: u64) -> bool {
    at.wrapping_add(2) < s.len() as u64
        && s[at.wrapping_add(1) as usize] == s[at as usize]
        && s[at.wrapping_add(2) as usize] == s[at as usize]
}

#[inline]
pub fn parser_hex_scalar(p: &mut Parser, s: &[u8], digits: u64) -> Result<u32, StringFault> {
    let start = p.at;
    let mut v: u64 = 0;
    for _ in 0..digits {
        if p.at >= s.len() as u64 {
            return Err(StringFault::HexDigit(p.at));
        }
        let Some(d) = rt::enc::hex_nibble(s[p.at as usize]) else {
            return Err(StringFault::HexDigit(p.at));
        };
        v = (v << 4) | d as u64;
        p.at = p.at.wrapping_add(1);
    }
    if v > 0x10_FFFF || (v >= 0xD800 && v <= 0xDFFF) {
        return Err(StringFault::Scalar(start));
    }
    Ok(v as u32)
}

/// A line-ending backslash requires an actual newline after any horizontal space.
/// It eats the indentation and blank lines up to the next non-whitespace byte.
#[inline]
pub fn continuation(p: &mut Parser, s: &[u8]) -> Result<(), StringFault> {
    parser_skip_ws(p, s);
    if !parser_at_eol(*p, s) {
        return Err(StringFault::Continuation(p.at));
    }
    while parser_eat_nl(p, s) {
        parser_skip_ws(p, s);
    }
    Ok(())
}

#[inline]
pub fn parser_escape_into(
    p: &mut Parser,
    s: &[u8],
    multiline: bool,
    mode: Mode,
    out: &mut Bytes,
) -> Result<(), StringFault> {
    p.at += 1;
    if p.at >= s.len() as u64 {
        return Err(StringFault::EscapeEnd(p.at));
    }
    let c = s[p.at as usize];
    if multiline && (c == b' ' || c == b'\t' || parser_at_eol(*p, s)) {
        continuation(p, s)?;
        return Ok(());
    }
    p.at += 1;
    let scalar: u32 = match c {
        b'b' => 8,
        b't' => b'\t' as u32,
        b'n' => b'\n' as u32,
        b'f' => 12,
        b'r' => b'\r' as u32,
        b'e' => {
            if matches!(p.spec, Spec::V1_1) {
                27
            } else {
                return Err(StringFault::Escape(p.at - 1));
            }
        }
        b'"' | b'\\' => c as u32,
        b'x' => {
            if matches!(p.spec, Spec::V1_1) {
                parser_hex_scalar(p, s, 2)?
            } else {
                return Err(StringFault::Escape(p.at - 1));
            }
        }
        b'u' => parser_hex_scalar(p, s, 4)?,
        b'U' => parser_hex_scalar(p, s, 8)?,
        _ => return Err(StringFault::Escape(p.at - 1)),
    };
    if matches!(mode, Mode::Parse) {
        let _ = rt::bytes::bytes_::push_scalar(out, scalar);
    };
    Ok(())
}

/// Keys always use one opening delimiter. For multiline strings, up to two
/// additional quotes belong to the text immediately before the delimiter.
pub fn scan_string_body(
    p: &mut Parser,
    s: &[u8],
    multiline: bool,
    mode: Mode,
    out: &mut Bytes,
) -> Result<Option<Span>, StringFault> {
    let delimiter = s[p.at as usize];
    let other: u8 = if delimiter == b'"' { b'\\' } else { delimiter };
    let width: u64 = if multiline { 3 } else { 1 };
    p.at = p.at.wrapping_add(width);
    if multiline {
        let _ = parser_eat_nl(p, s);
    }
    let start = p.at;
    let mut run = start;
    let mut i = start;
    loop {
        i = scan_stop(s, i, delimiter, other);
        if i >= s.len() as u64 {
            return Err(StringFault::End(s.len() as u64));
        }
        let c = s[i as usize];
        if c == delimiter {
            let mut end = i.wrapping_add(1);
            if multiline {
                while end < s.len() as u64
                    && end < i.wrapping_add(5)
                    && s[end as usize] == delimiter
                {
                    end = end.wrapping_add(1);
                }
                if end.wrapping_sub(i) < width {
                    i = end;
                    continue;
                }
            }
            p.at = end;
            let stop = end.wrapping_sub(width);
            if matches!(mode, Mode::Check) {
                return Ok(None);
            }
            if run == start {
                return Ok(Some(Span { start, end: stop }));
            }
            rt::push_bytes(out, &s[run as usize..stop as usize]);
            return Ok(None);
        }
        if c == b'\\' {
            if matches!(mode, Mode::Parse) {
                if run == start {
                    bytes_reserve(out, i.wrapping_sub(start).wrapping_add(32));
                }
                rt::push_bytes(out, &s[run as usize..i as usize]);
            }
            p.at = i;
            parser_escape_into(p, s, multiline, mode, out)?;
            run = p.at;
            i = run;
            continue;
        }
        if multiline
            && matches!(p.eol, EolMode::Raw)
            && c == b'\r'
            && i.wrapping_add(1) < s.len() as u64
            && s[i.wrapping_add(1) as usize] == b'\n'
        {
            if matches!(mode, Mode::Parse) {
                rt::push_bytes(out, &s[run as usize..i as usize]);
                rt::push_byte(out, b'\n');
            }
            i = i.wrapping_add(2);
            run = i;
            continue;
        }
        if c != b'\t' && !(multiline && c == b'\n') {
            return Err(StringFault::Control(i));
        }
        i = i.wrapping_add(1);
    }
}

pub fn parser_string(
    p: &mut Parser,
    s: &[u8],
    multiline: bool,
    mode: Mode,
) -> Result<Lexeme, Error> {
    let mut out = Bytes::new();
    let source = scan_string_body(p, s, multiline, mode, &mut out).map_err(|e| e.diagnostic(s))?;
    if let Some(span) = source {
        return Ok(Lexeme::Source {
            from: span.start,
            to: span.end,
        });
    }
    if matches!(mode, Mode::Check) {
        return Ok(Lexeme::Decoded(Str::new()));
    }
    Ok(Lexeme::Decoded(decode_bytes_owned(out)?))
}

/// Single-line basic string containing only JSON-identical short escapes (`\"`, `\\`,
/// `\b`, `\f`, `\n`, `\r`, `\t`) and no raw control bytes; returns `end + 1` or `0`.
#[inline]
pub fn scan_json_basic_str(s: &[u8], at: u64) -> u64 {
    if is_multiline(s, at) {
        return 0;
    }
    let n: u64 = s.len() as u64;
    let mut i: u64 = at.wrapping_add(1);
    loop {
        i = scan_stop(s, i, b'"', b'\\');
        if i >= n {
            return 0;
        }
        let c: u8 = s[i as usize];
        if c == b'"' {
            return i.wrapping_add(1);
        }
        if c != b'\\' || i.wrapping_add(1) >= n {
            return 0;
        }
        let e: u8 = s[i.wrapping_add(1) as usize];
        if e != b'"' && e != b'\\' && e != b'n' && e != b't' && e != b'r' && e != b'b' && e != b'f'
        {
            return 0;
        }
        i = i.wrapping_add(2);
    }
}

/// First byte in `sb[from..]` that is `'`, `"`, `\`, `< 0x20`, or DEL (`0x7F`), or `sb.len`.
#[inline(always)]
pub(crate) fn scan_lit_json_stop(sb: &[u8], from: u64) -> u64 {
    let (n, mut at): (u64, u64) = (sb.len() as u64, from);
    if n >= 32 {
        let lim: u64 = n.wrapping_sub(32);
        while at <= lim {
            let v: U8x32 = U8x32::load(sb, at as usize);
            let hit: u32 = (v.lt(U8x32::splat(32u8))
                | v.eq(U8x32::splat(127u8))
                | v.eq(U8x32::splat(39u8))
                | v.eq(U8x32::splat(34u8))
                | v.eq(U8x32::splat(92u8)))
            .bitmask();
            if hit != 0 {
                return at.wrapping_add(hit.trailing_zeros() as u32 as u64);
            }
            at = at.wrapping_add(32);
        }
    }
    while at < n {
        let c: u8 = sb[at as usize];
        if c < 32 || c == 127 || c == b'\'' || c == b'"' || c == b'\\' {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

#[inline]
pub(crate) fn spare_push_json_scalar(w: &mut SpareWriter, sc: u32) {
    if sc < 0x80 {
        let b: u8 = sc as u8;
        if b >= 0x20 && b != b'"' && b != b'\\' {
            w.push(b);
        } else if b == b'"' {
            w.push_bytes(b"\\\"");
        } else if b == b'\\' {
            w.push_bytes(b"\\\\");
        } else if b == 8 {
            w.push_bytes(b"\\b");
        } else if b == 9 {
            w.push_bytes(b"\\t");
        } else if b == 10 {
            w.push_bytes(b"\\n");
        } else if b == 12 {
            w.push_bytes(b"\\f");
        } else if b == 13 {
            w.push_bytes(b"\\r");
        } else {
            w.push_bytes(b"\\u00");
            w.push(rt::enc::hex_digit_lower((b >> 4u8) as u64));
            w.push(rt::enc::hex_digit_lower((b & 15) as u64));
        }
    } else if sc < 0x800 {
        w.push((0xC0 | (sc >> 6u32)) as u8);
        w.push((0x80 | (sc & 0x3F)) as u8);
    } else if sc < 0x10000 {
        w.push((0xE0 | (sc >> 12u32)) as u8);
        w.push((0x80 | ((sc >> 6u32) & 0x3F)) as u8);
        w.push((0x80 | (sc & 0x3F)) as u8);
    } else {
        w.push((0xF0 | (sc >> 18u32)) as u8);
        w.push((0x80 | ((sc >> 12u32) & 0x3F)) as u8);
        w.push((0x80 | ((sc >> 6u32) & 0x3F)) as u8);
        w.push((0x80 | (sc & 0x3F)) as u8);
    }
}

pub(crate) fn stream_string_json_chunk(
    s: &[u8],
    i: &mut u64,
    delim: u8,
    basic: bool,
    multiline: bool,
    spec: Spec,
    tagged: bool,
    w: &mut SpareWriter,
    need: &mut u64,
) -> u8 {
    let n: u64 = s.len() as u64;
    loop {
        let j: u64 = if basic {
            scan_stop(s, *i, b'"', b'\\')
        } else {
            scan_lit_json_stop(s, *i)
        };
        if j >= n {
            return 1;
        }
        let run: u64 = j.wrapping_sub(*i);
        if w.remaining() < run.wrapping_add(16) {
            *need = if run.wrapping_add(512) > 4096 {
                run.wrapping_add(512)
            } else {
                4096
            };
            return 2;
        }
        if run > 0 {
            w.push_bytes(&s[*i as usize..j as usize]);
        }
        let c: u8 = s[j as usize];
        if c == delim {
            let mut end: u64 = j.wrapping_add(1);
            if multiline {
                while end < n && end < j.wrapping_add(5) && s[end as usize] == delim {
                    end = end.wrapping_add(1);
                }
                let emit_q: u64 = if end.wrapping_sub(j) < 3 {
                    end.wrapping_sub(j)
                } else {
                    end.wrapping_sub(j).wrapping_sub(3)
                };
                for _ in 0u64..emit_q {
                    if basic {
                        w.push_bytes(b"\\\"");
                    } else {
                        w.push_bytes(b"'");
                    }
                }
                if end.wrapping_sub(j) < 3 {
                    *i = end;
                    continue;
                }
            }
            if tagged {
                w.push_bytes(b"\"}");
            } else {
                w.push_bytes(b"\"");
            }
            *i = end;
            return 3;
        }
        if c == b'\n' {
            if !multiline {
                return 1;
            }
            w.push_bytes(b"\\n");
            *i = j.wrapping_add(1);
            continue;
        }
        if c == b'\t' {
            w.push_bytes(b"\\t");
            *i = j.wrapping_add(1);
            continue;
        }
        if c == b'"' {
            w.push_bytes(b"\\\"");
            *i = j.wrapping_add(1);
            continue;
        }
        if c != b'\\' {
            return 1;
        }
        if !basic {
            w.push_bytes(b"\\\\");
            *i = j.wrapping_add(1);
            continue;
        }
        if j.wrapping_add(1) >= n {
            return 1;
        }
        let e: u8 = s[j.wrapping_add(1) as usize];
        if e == b'n' || e == b't' || e == b'r' || e == b'b' || e == b'f' || e == b'"' || e == b'\\'
        {
            w.push(b'\\');
            w.push(e);
            *i = j.wrapping_add(2);
            continue;
        }
        if multiline && (e == b' ' || e == b'\t' || e == b'\n') {
            let mut k: u64 = j.wrapping_add(1);
            while k < n && (s[k as usize] == b' ' || s[k as usize] == b'\t') {
                k = k.wrapping_add(1);
            }
            if k >= n || s[k as usize] != b'\n' {
                return 1;
            }
            while k < n
                && (s[k as usize] == b' ' || s[k as usize] == b'\t' || s[k as usize] == b'\n')
            {
                k = k.wrapping_add(1);
            }
            *i = k;
            continue;
        }
        let mut qp = Parser {
            at: j.wrapping_add(2),
            mode: Mode::Parse,
            spec,
            eol: EolMode::Lf,
        };
        let digits: u64 = if e == b'u' {
            4
        } else if e == b'U' {
            8
        } else if e == b'x' && matches!(spec, Spec::V1_1) {
            2
        } else {
            0
        };
        let sc: u32 = if digits > 0 {
            match parser_hex_scalar(&mut qp, s, digits) {
                Ok(v) => v,
                Err(_) => return 1,
            }
        } else if e == b'e' && matches!(spec, Spec::V1_1) {
            27
        } else {
            return 1;
        };
        spare_push_json_scalar(w, sc);
        *i = qp.at;
    }
}

/// Single-pass direct JSON emission for LF-normalized TOML strings; caller truncates `out` on `false`.
pub(crate) fn stream_string_json_lf(
    at: &mut u64,
    s: &[u8],
    spec: Spec,
    tagged: bool,
    out: &mut Bytes,
) -> bool {
    let delim: u8 = s[*at as usize];
    let (basic, multiline): (bool, bool) = (delim == b'"', is_multiline(s, *at));
    let mut i: u64 = *at + (if multiline { 3 } else { 1 });
    if multiline && i < s.len() as u64 && s[i as usize] == b'\n' {
        i += 1;
    }
    if tagged {
        rt::push_bytes(out, TAG_STR_PFX);
    }
    rt::push_byte(out, b'"');
    let mut chunk: u64 = if multiline { 2048 } else { 256 };
    loop {
        let mut status: u8 = 0;
        let _ = write_spare(out, chunk, |w: &mut SpareWriter| {
            status = stream_string_json_chunk(
                s, &mut i, delim, basic, multiline, spec, tagged, w, &mut chunk,
            );
        });
        if status == 3 {
            *at = i;
            return true;
        }
        if status != 2 {
            return false;
        }
    }
}

pub fn scan_string_lf(at: &mut u64, s: &[u8], spec: Spec, mode: Mode, out: &mut Bytes) -> bool {
    if s[*at as usize] == b'"' {
        let end: u64 = scan_json_basic_str(s, *at);
        if end > 0 {
            if matches!(mode, Mode::Parse) {
                push_slice_fast(out, s, *at, end - *at);
            } else if matches!(mode, Mode::Tagged) {
                emit_tagged_str_raw(out, &s[*at as usize..end as usize]);
            }
            *at = end;
            return true;
        }
    }
    if !matches!(mode, Mode::Check) {
        return stream_string_json_lf(at, s, spec, matches!(mode, Mode::Tagged), out);
    }
    let mut p = Parser {
        at: *at,
        mode: Mode::Check,
        spec,
        eol: EolMode::Lf,
    };
    let mut scratch = Bytes::new();
    let _ = match scan_string_body(&mut p, s, is_multiline(s, *at), Mode::Check, &mut scratch) {
        Ok(v) => v,
        Err(_) => return false,
    };
    *at = p.at;
    true
}
