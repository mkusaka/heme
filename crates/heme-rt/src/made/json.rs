//! Translated from `std.json`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/emit.blood
/// Writes `s` as a quoted RFC 8259 JSON string into `out` at `at`.
#[inline]
pub fn put_str(out: &mut [u8], at: &mut u64, s: &str) {
    rt::json::put_str_bytes(out, at, s.as_bytes());
}

// std/json/emit.blood
/// Writes valid UTF-8 `bytes` as a quoted RFC 8259 JSON string into `out` at `at`, escaping
/// `0x00..0x1f`, `"`, and `\` (leaving `0x7f` and valid UTF-8 bytes unescaped). Runs `>= 32`
/// bytes scan via 128-byte SIMD; shorter strings complete in a single fused SWAR/SIMD scan-and-copy.
#[inline]
pub fn put_str_bytes(out: &mut [u8], at: &mut u64, bytes: &[u8]) {
    *at = rt::put_str_bytes_at(out, *at, bytes);
}

// std/json/emit.blood
/// How many bytes valid UTF-8 `bytes` takes as a JSON string (`put_str_bytes`), without writing.
#[inline(always)]
pub fn bytes_encoded_len(bytes: &[u8]) -> u64 {
    if bytes.len() <= 32 && rt::json::is_plain_json_short(bytes, bytes.len() as u64) {
        (bytes.len() as u64).wrapping_add(2)
    } else {
        rt::bytes_encoded_len_slow(bytes)
    }
}

// std/json/emit.blood
/// First offset in `bytes[from..bytes.len]` that requires RFC 8259 JSON string escaping
/// (`0x00..0x1f`, `"`, or `\`), or `bytes.len` when none does. Leaves `0x7f` (DEL) and UTF-8
/// bytes `>= 0x80` unescaped. Handles `<= 16` B slices inline via overlapping SWAR and delegates
/// longer runs to `u8x16` / 128-byte `u8x32` SIMD scanning.
#[inline]
pub fn find_escape(bytes: &[u8], from: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if from >= n {
        return n;
    }
    let rem: u64 = n.wrapping_sub(from);
    if rem <= 16 {
        if rem >= 8 {
            let h0: u64 = rt::swar_esc(load_u64_le(bytes, from));
            if h0 != 0 {
                return from.wrapping_add((h0.trailing_zeros() as u64 >> 3));
            }
            let h1: u64 = rt::swar_esc(load_u64_le(bytes, n.wrapping_sub(8)));
            if h1 != 0 {
                return n
                    .wrapping_sub(8)
                    .wrapping_add((h1.trailing_zeros() as u64 >> 3));
            }
            return n;
        }
        if rem >= 4 {
            let h0: u32 = rt::swar_esc32(load_u32_le(bytes, from));
            if h0 != 0 {
                return from.wrapping_add((h0.trailing_zeros() as u32 >> 3) as u64);
            }
            let h1: u32 = rt::swar_esc32(load_u32_le(bytes, n.wrapping_sub(4)));
            if h1 != 0 {
                return n
                    .wrapping_sub(4)
                    .wrapping_add((h1.trailing_zeros() as u32 >> 3) as u64);
            }
            return n;
        }
        if rt::needs_json_escape(bytes[from as usize]) {
            return from;
        }
        if rem >= 2 && rt::needs_json_escape(bytes[from.wrapping_add(1) as usize]) {
            return from.wrapping_add(1);
        }
        if rem == 3 && rt::needs_json_escape(bytes[from.wrapping_add(2) as usize]) {
            return from.wrapping_add(2);
        }
        return n;
    }
    rt::find_escape_wide(bytes, from)
}

// std/json/emit.blood
/// Whether `bytes[0..n]` (`n <= 32`) contains no byte requiring mandatory JSON escaping.
#[inline(always)]
pub(crate) fn is_plain_json_short(bytes: &[u8], n: u64) -> bool {
    if n > 16 {
        (rt::esc_lanes16(U8x16::load(bytes, 0))
            | rt::esc_lanes16(U8x16::load(bytes, n.wrapping_sub(16) as usize)))
        .bitmask()
            == 0
    } else if n >= 8 {
        (rt::swar_esc(load_u64_le(bytes, 0)) | rt::swar_esc(load_u64_le(bytes, n.wrapping_sub(8))))
            == 0
    } else if n >= 4 {
        (rt::swar_esc32(load_u32_le(bytes, 0))
            | rt::swar_esc32(load_u32_le(bytes, n.wrapping_sub(4))))
            == 0
    } else if n == 0 {
        true
    } else {
        !rt::needs_json_escape(bytes[0])
            && !rt::needs_json_escape(bytes[(n >> 1) as usize])
            && !rt::needs_json_escape(bytes[n.wrapping_sub(1) as usize])
    }
}

// std/json.blood
/// The string at `at`, unescaped; `Bad` at its `"` when an escape or its UTF-8 is broken.
#[inline(always)]
pub fn get_str(bytes: &[u8], at: &mut u64) -> Result<Str, Bad> {
    if *at < bytes.len() as u64 && bytes[*at as usize] == b'"' {
        let start: u64 = *at;
        return rt::get_str_quoted(bytes, at, start);
    }
    rt::get_str_slow(bytes, at)
}

// std/json/emit.blood
/// Writes the bytes of `s` as they are.
#[inline]
pub fn put(out: &mut [u8], at: &mut u64, s: &str) {
    rt::put_range(out, at, s.as_bytes(), 0, s.len() as u64);
}

// std/json/parse.blood
#[inline(always)]
pub fn skip_ws(bytes: &[u8], at: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if at >= n {
        return at;
    }
    let c: u8 = bytes[at as usize];
    if c > b' ' {
        return at;
    }
    if c == b' ' {
        let p: u64 = at.wrapping_add(1);
        if p >= n || bytes[p as usize] > b' ' {
            return p;
        }
        return rt::skip_ws_slow(bytes, p);
    }
    if c == b'\n' {
        return rt::skip_indent(bytes, at.wrapping_add(1));
    }
    rt::skip_ws_slow(bytes, at)
}

// std/json/parse.blood
#[inline(always)]
pub fn stop_at(bytes: &[u8], from: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if n >= 16 && from <= n.wrapping_sub(16) {
        let v: I8x16 = I8x16::load(bytes, from as usize);
        let m16: u32 =
            (v.lt(I8x16::splat(32)) | v.eq(I8x16::splat(34)) | v.eq(I8x16::splat(92))).bitmask();
        if m16 != 0 {
            return from.wrapping_add(m16.trailing_zeros() as u32 as u64);
        }
        return rt::stop_at_slow(bytes, from.wrapping_add(16));
    }
    rt::stop_at_slow(bytes, from)
}

// std/json/parse.blood
/// Whether `c` is RFC 8259 §2 whitespace: space (`0x20`), tab (`0x09`), LF (`0x0A`), or CR (`0x0D`).
#[inline(always)]
pub fn is_ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r'
}

// std/json/parse.blood
/// End of the run of ASCII digits at `start`: peels up to two 8-byte SWAR words inline and sends
/// runs past 16 digits or within 15 bytes of EOF to `digit_run_end_slow`.
#[inline]
pub(crate) fn digit_run_end(bytes: &[u8], start: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if start <= n && n.wrapping_sub(start) >= 16 {
        let bad0: u64 = rt::swar_non_digits(load_u64_le(bytes, start));
        if bad0 != 0 {
            return start.wrapping_add((bad0.trailing_zeros() as u64 >> 3));
        }
        let bad1: u64 = rt::swar_non_digits(load_u64_le(bytes, start.wrapping_add(8)));
        if bad1 != 0 {
            return start
                .wrapping_add(8)
                .wrapping_add((bad1.trailing_zeros() as u64 >> 3));
        }
        return rt::digit_run_end_slow(bytes, start.wrapping_add(16));
    } else if start <= n && n.wrapping_sub(start) >= 8 {
        let bad0: u64 = rt::swar_non_digits(load_u64_le(bytes, start));
        if bad0 != 0 {
            return start.wrapping_add((bad0.trailing_zeros() as u64 >> 3));
        }
        return rt::digit_run_end_slow(bytes, start.wrapping_add(8));
    }
    rt::digit_run_end_slow(bytes, start)
}

// std/json/parse.blood
/// Whether `c` is a single-letter RFC 8259 string escape after `\` (`"`, `\`, `/`, `b`, `f`, `n`, `r`, `t`).
#[inline(always)]
pub fn is_simple_escape(c: u8) -> bool {
    c == b'"'
        || c == b'\\'
        || c == b'/'
        || c == b'b'
        || c == b'f'
        || c == b'n'
        || c == b'r'
        || c == b't'
}

// std/json/parse.blood
/// Returns `End` if `bytes[pos..]` is a valid truncated string under `surrogates`, else `fallback`.
#[cold]
pub(crate) fn bad_str_token(
    bytes: &[u8],
    pos: u64,
    surrogates: Surrogates,
    fallback: rt::json::Token,
) -> rt::json::Token {
    match rt::scan_string_status(bytes, pos, surrogates) {
        ScanOutcome::Incomplete => rt::json::Token::End,
        ScanOutcome::Complete(_) | ScanOutcome::Invalid => fallback,
    }
}

// std/json.blood
/// One piece of JSON text. [[std.json.lex]] returns `End` between tokens at end of input
/// and `Other` for malformed or incomplete tokens. Only [[std.json.Bad]] uses `Missing`
/// for a required field without a default or an absent array element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Open,
    Close,
    OpenList,
    CloseList,
    Comma,
    Colon,
    Str,
    Number,
    True,
    False,
    Null,
    End,
    Missing,
    Other,
}
rt::shown_piece!(Token);
impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::Open => f.write_str("Token.Open"),
            Token::Close => f.write_str("Token.Close"),
            Token::OpenList => f.write_str("Token.OpenList"),
            Token::CloseList => f.write_str("Token.CloseList"),
            Token::Comma => f.write_str("Token.Comma"),
            Token::Colon => f.write_str("Token.Colon"),
            Token::Str => f.write_str("Token.Str"),
            Token::Number => f.write_str("Token.Number"),
            Token::True => f.write_str("Token.True"),
            Token::False => f.write_str("Token.False"),
            Token::Null => f.write_str("Token.Null"),
            Token::End => f.write_str("Token.End"),
            Token::Missing => f.write_str("Token.Missing"),
            Token::Other => f.write_str("Token.Other"),
        }
    }
}
