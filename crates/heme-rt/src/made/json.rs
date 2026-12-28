//! Translated from `std.json`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/dom.blood
/// How deep a typed `from_json` may nest before it refuses: every level is another recursive
/// call, so a host's stack is the real bound and 128 keeps the worst case small.
pub const MAX_DEPTH: u64 = 128;

// std/json/dom.blood
/// The deepest a `Value` document may nest when the caller says its stack holds that much
/// ([[std.json.decode_value_bytes]]). `jq` 1.7.1 stops at 256 nested containers, so a program
/// that mirrors it reads exactly the documents `jq` reads and refuses the rest with a depth
/// sentence. (`jq` 1.8 raised its own ceiling to 10,000; this stays at 1.7.1's because the
/// installed bjq documents that oracle.) The default stays [[std.json.MAX_DEPTH]], because the
/// reader is recursive and every other caller shares whatever stack this process happens to have.
pub const MAX_VALUE_DEPTH: u64 = 256;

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

// std/json.blood
/// The `T` that `text` holds, with nothing but whitespace after it, or the `Bad` that says
/// where and why it isn't one: `std.json.decode<Value>("[1, 2]")`.
pub fn decode<T: rt::Json>(text: &str) -> Result<T, Bad> {
    rt::json::decode_bytes::<T>(text.as_bytes())
}

// std/json.blood
/// Read exactly one `T` from `bytes`, allowing trailing JSON whitespace.
pub fn decode_bytes<T: rt::Json>(bytes: &[u8]) -> Result<T, Bad> {
    let mut at: u64 = 0;
    let x: T = <T as rt::Json>::from_json(bytes, &mut at)?;
    rt::json_check_end(bytes, at)?;
    Ok(x)
}

// std/json/parse.blood
/// Decodes one JSON backslash escape starting at `bytes[at]`, returning `None` when `at` is out
/// of bounds, `bytes[at]` is not `\`, the escape is unknown/truncated/non-hex, or an unpaired
/// surrogate is rejected under `surrogates`.
#[inline]
pub fn decode_escape_at(bytes: &[u8], at: u64, surrogates: Surrogates) -> Option<DecodedEscape> {
    if at >= bytes.len() as u64 || bytes[at as usize] != b'\\' {
        return None;
    }
    let mut next: u64 = at;
    let cp: u32 = rt::decode_escape_with(bytes, &mut next, bytes.len() as u64, surrogates);
    if cp == rt::UNESCAPE_BAD {
        None
    } else {
        Some(DecodedEscape { cp, next })
    }
}

// std/json/parse.blood
/// Decodes four ASCII hex digits starting at `bytes[at]` as a 16-bit value (`0..=0xffff`),
/// returning `None` when fewer than four bytes remain or any byte is not a hex digit.
#[inline]
pub fn decode_hex4(bytes: &[u8], at: u64) -> Option<u32> {
    if at > bytes.len() as u64 || (bytes.len() as u64).wrapping_sub(at) < 4 {
        return None;
    }
    let v: u32 = rt::decode_hex4_raw(bytes, at);
    if v == rt::UNESCAPE_BAD { None } else { Some(v) }
}

// std/json/dom.blood
/// One `Value` document, refusing past `max_depth` nested containers — never past
/// [[std.json.MAX_VALUE_DEPTH]]. The generic `from_json` keeps [[std.json.MAX_DEPTH]] because it
/// shares whatever stack the process has; a program that measured its own stack (and refuses past
/// what it holds) passes that ceiling here.
pub fn decode_value_bytes(bytes: &[u8], max_depth: u64) -> Result<Value, Bad> {
    let mut at: u64 = 0;
    let value: Value = rt::read_elem(bytes, &mut at, 0, rt::json::value_depth_ceiling(max_depth))?;
    let mut tail: u64 = rt::json::skip_ws(bytes, at);
    if tail != bytes.len() as u64 {
        return Err(Bad {
            at: tail,
            field: None,
            expected: Str::lit("end of input"),
            found: rt::json::lex(bytes, &mut tail),
        });
    }
    Ok(value)
}

// std/json/emit.blood
/// `x` as indented JSON with two spaces a level: `std.json.encode_pretty(p)`.
pub fn encode_pretty<T: rt::Json>(x: &T) -> Str {
    rt::json::encode_pretty_with::<T>(
        x,
        PrettyOptions {
            indent: 2,
            max_output: 0,
            escape_non_ascii: false,
        },
    )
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

// std/json.blood
/// The string at `at`, unescaped, keeping bytes that are not UTF-8 exactly as they are: an
/// `ncdu` export names a file by its raw bytes, and refusing them would reject a whole export
/// over one name. It answers **bytes**, never a `str`: a Blood `str` is always UTF-8, so handing
/// these bytes out as one would trap the first `std.path` slice over `0x80..0xBF`. A display
/// layer escapes or replaces them ([[std.bytes.is_valid_utf8]]). An unclosed string still applies
/// the same strict UTF-8 prefix rule as [[std.json.get_str]]: valid UTF-8 prefixes report `End`,
/// while non-UTF-8 bytes in an unclosed string report `Other`.
pub fn get_str_bytes(bytes: &[u8], at: &mut u64) -> Result<Bytes, Bad> {
    let n: u64 = bytes.len() as u64;
    let start: u64 = rt::json::skip_ws(bytes, *at);
    if start < n && bytes[start as usize] == b'"' {
        let stop: u64 = rt::json::stop_at(bytes, start.wrapping_add(1));
        return rt::get_bytes_from(bytes, at, start, stop);
    }
    Err(rt::json_bad_at(bytes, at, start, "str"))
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
/// The token at `at`, after whitespace, moving `at` past it (to the token on `Other`, to the
/// end on `End`).
pub fn lex(bytes: &[u8], at: &mut u64) -> rt::json::Token {
    rt::lex_with_delim(bytes, at, ScalarDelim::InContainer)
}

// std/json/emit.blood
/// Appends the RFC 8259 JSON escape sequence for `c` (`0x00..0x1f`, `"`, or `\`) into `out`.
/// Any other byte (including `0x7f` DEL) is written verbatim.
#[inline]
pub fn push_escape_byte(out: &mut Bytes, c: u8) {
    let short: u8 = if c < b' ' {
        rt::ESC_SHORT[c as u64 as usize]
    } else if c == b'"' || c == b'\\' {
        c
    } else {
        0
    };
    if short != 0 {
        rt::push_bytes(out, &(92 | ((short as u16) << 8u16)).to_le_bytes());
    } else if c < b' ' {
        let hi: u16 = (b'0' | (c >> 4)) as u16;
        let lo: u16 = rt::enc::hex_digit_lower(c as u64) as u16;
        rt::push_bytes(out, &0x3030_755cu32.to_le_bytes());
        rt::push_bytes(out, &(hi | (lo << 8u16)).to_le_bytes());
    } else {
        rt::push_byte(out, c);
    }
}

// std/json/emit.blood
/// Appends the JSON escape sequence for `c` (`0x00..=0x1f`, `"`, `\`, and `0x7f` DEL as `\u007f`
/// when `escape_del` is true), writing every other byte (including UTF-8 bytes `>= 0x80`) verbatim.
/// Escaping non-ASCII Unicode scalars requires UTF-8 decoding; use [[std.json.push_str_bytes_with]]
/// with `PutStrOptions.escape_non_ascii` instead.
#[inline]
pub fn push_escape_byte_with(out: &mut Bytes, c: u8, escape_del: bool) {
    if c == 127 && escape_del {
        rt::push_bytes(out, "\\u007f".as_bytes());
    } else {
        rt::json::push_escape_byte(out, c);
    }
}

// std/json/emit.blood
/// Appends `s` as a quoted RFC 8259 JSON string (`"..."`) into `out`.
#[inline]
pub fn push_str(out: &mut Bytes, s: &str) {
    rt::json::push_str_bytes(out, s.as_bytes());
}

// std/json/emit.blood
/// Appends valid UTF-8 `bytes` as a quoted RFC 8259 JSON string (`"..."`) into `out`, using
/// inline short-string scanning, 128-byte SIMD `find_escape`, and [[std.bytes.SpareWriter]] writes
/// with zero pre-zeroing.
#[inline]
pub fn push_str_bytes(out: &mut Bytes, bytes: &[u8]) {
    let n: u64 = bytes.len() as u64;
    if n <= 16 && rt::json::is_plain_json_short(bytes, n) {
        if n == 2 {
            let w: u32 = 0x2200_0022 | ((bytes[0] as u32) << 8u32) | ((bytes[1] as u32) << 16u32);
            rt::push_bytes(out, &w.to_le_bytes());
            return;
        }
        if n == 0 {
            rt::push_bytes(out, &0x2222u16.to_le_bytes());
            return;
        }
        let _ = write_spare(out, n + 2, |w| {
            w.push(b'"');
            w.push_bytes(bytes);
            w.push(b'"');
        });
        return;
    }
    let esc0: u64 = rt::json::find_escape(bytes, 0);
    if esc0 == n {
        let _ = write_spare(out, n + 2, |w| {
            w.push(b'"');
            if n > 0 {
                w.push_bytes(bytes);
            }
            w.push(b'"');
        });
        return;
    }
    rt::push_str_bytes_escaped(out, bytes, esc0);
}

// std/json/emit.blood
/// Appends `s` as a quoted JSON string (`"..."`) into `out` honoring `options`.
#[inline]
pub fn push_str_with(out: &mut Bytes, s: &str, options: PutStrOptions) {
    rt::json::push_str_bytes_with(out, s.as_bytes(), options);
}

// std/json/emit.blood
/// Writes the bytes of `s` as they are.
#[inline]
pub fn put(out: &mut [u8], at: &mut u64, s: &str) {
    rt::put_range(out, at, s.as_bytes(), 0, s.len() as u64);
}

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

// std/json/parse.blood
/// Validates one quoted JSON string opening at `bytes[at]` without allocating: rejects raw
/// control bytes (`< 0x20`), invalid or truncated escapes, invalid UTF-8, unclosed quotes, and
/// unpaired surrogate escapes when `surrogates` is `Surrogates.Reject`.
#[inline]
pub fn scan_string_span(bytes: &[u8], at: u64, surrogates: Surrogates) -> Option<StringSpan> {
    let n: u64 = bytes.len() as u64;
    if at >= n || bytes[at as usize] != b'"' {
        return None;
    }
    let stop: u64 = rt::json::stop_at(bytes, at.wrapping_add(1));
    if stop < n && bytes[stop as usize] == b'"' {
        return Some(StringSpan {
            end: stop.wrapping_add(1),
            has_escape: false,
        });
    }
    let mut has_escape: bool = false;
    let end: u64 = rt::valid_string_end_from(bytes, at, stop, surrogates, &mut has_escape);
    if end == at {
        None
    } else {
        Some(StringSpan { end, has_escape })
    }
}

// std/json/parse.blood
/// Skips one complete RFC 8259 JSON value at `at`, strictly validating structure and `std.json.MAX_DEPTH`.
pub fn skip_value(bytes: &[u8], at: &mut u64) -> Result<(), Bad> {
    rt::json::skip_value_at(bytes, at, 0)
}

// std/json/parse.blood
/// Skips one complete RFC 8259 JSON value at `at` assuming `base_depth` enclosing containers,
/// validating container matching (`[` vs `{`), object `key : value` structure, comma separators,
/// token grammar, and `std.json.MAX_DEPTH` (128) with zero heap allocations.
pub fn skip_value_at(bytes: &[u8], at: &mut u64, base_depth: u64) -> Result<(), Bad> {
    rt::skip_value_core(bytes, at, base_depth, ScalarDelim::InContainer)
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

// std/json/emit.blood
/// Appends valid UTF-8 `bytes` as a quoted RFC 8259 JSON string (`"..."`) into `w` when its full
/// encoded length fits in `w.remaining()`, escaping `0x00..0x1f`, `"`, and `\` (leaving `0x7f` and
/// UTF-8 bytes `>= 0x80` unescaped). Returns `false` without advancing `w` when `w` is too short.
pub fn try_push_str_bytes_spare(w: &mut SpareWriter, bytes: &[u8]) -> bool {
    let n: u64 = bytes.len() as u64;
    let rem: u64 = w.remaining();
    if rem < 2 || rem.wrapping_sub(2) < n {
        return false;
    }
    let esc0: u64 = rt::json::find_escape(bytes, 0);
    if esc0 == n {
        w.push(b'"');
        if n > 0 {
            w.push_bytes(bytes);
        }
        w.push(b'"');
        return true;
    }
    if rem.wrapping_sub(2) == n {
        return false;
    }
    let need: u64 = 2u64
        .wrapping_add(esc0)
        .wrapping_add(rt::str_encoded_tail_len(bytes, esc0));
    if rem < need {
        return false;
    }
    rt::spare_write_str_bytes_escaped(w, bytes, esc0);
    true
}

// std/json/emit.blood
/// Writes `x` as serde_json writes an `f64` (the `zmij` crate's `format_finite`): the shortest
/// decimal that reads back as `x`, the nearest of those, plain from `0.00001` up to 16 integer
/// digits (`100.0`, `0.00012`), else `1.5e-7` / `1e+16`; NaN and the infinities write `null`.
pub fn put_f64(out: &mut [u8], at: &mut u64, x: f64) {
    let bits: u64 = x.to_bits();
    let neg: bool = (bits >> 63) != 0;
    let ieee_exp: u64 = (bits >> 52) & 0x7ff;
    let ieee_mant: u64 = bits & 0x000f_ffff_ffff_ffff;
    if ieee_exp == 0x7ff {
        rt::put_null(out, at);
        return;
    }
    if ieee_exp == 0 && ieee_mant == 0 {
        let (z0, _, _, zlen): (u64, u64, u64, u64) = rt::dbx_sign(neg, 0x30_2e30, 0, 0, 3);
        rt::put_packed(out, at, z0, 0, 0, zlen);
        return;
    }
    let iv: u64 = rt::dbx_exact_int(ieee_exp, ieee_mant);
    let (mant, e10): (u64, i64) = if iv != 0 {
        (iv, 0)
    } else {
        rt::zmij64_decimal(ieee_exp, ieee_mant)
    };
    let (d0, d1, d2, klen): (u64, u64, u64, u64) = rt::dbx_digits(mant);
    let (p0, p1, p2, len): (u64, u64, u64, u64) =
        rt::dbx_layout(d0, d1, d2, klen, e10.wrapping_add(klen as i64), 16, 4, true);
    let (w0, w1, w2, total): (u64, u64, u64, u64) = rt::dbx_sign(neg, p0, p1, p2, len);
    rt::put_packed(out, at, w0, w1, w2, total);
}

// std/json/emit.blood
/// Whether `bytes[0..n]` (`n <= 32`) contains no byte requiring mandatory JSON escaping.
#[inline(always)]
pub(crate) fn is_plain_json_short(bytes: &[u8], n: u64) -> bool {
    if n > 16 {
        !(rt::esc_lanes16(U8x16::load(bytes, 0))
            | rt::esc_lanes16(U8x16::load(bytes, n.wrapping_sub(16) as usize)))
        .any()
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

// std/json/dom.blood
/// The nesting ceiling a caller's asked depth really gets: past [[std.json.MAX_VALUE_DEPTH]] the
/// reader would promise a recursive descent this library cannot vouch for, so the ceiling holds
/// there whatever the caller asks.
pub(crate) fn value_depth_ceiling(asked: u64) -> u64 {
    if asked < rt::json::MAX_VALUE_DEPTH {
        asked
    } else {
        rt::json::MAX_VALUE_DEPTH
    }
}

// std/json/emit.blood
/// `x` as indented JSON (`std.json.encode_pretty_with(p, std.json.PrettyOptions { indent: 4 })`),
/// falling back to the compact text if `x` nests past `std.json.MAX_DEPTH`, exceeds
/// `options.max_output`, or a custom `std.Json` impl emits invalid JSON. When
/// `options.escape_non_ascii` is `true`, the compact fallback still escapes every raw non-ASCII
/// scalar as lowercase `\uXXXX` or a UTF-16 surrogate pair (matching
/// [[std.json.PutStrOptions.escape_non_ascii]]) regardless of nesting depth or
/// `options.max_output`, and escapes any non-ASCII bytes emitted outside strings or in an
/// unterminated string by a custom `std.Json` impl, so the output remains ASCII (the infallible
/// fallback may exceed `options.max_output`).
pub fn encode_pretty_with<T: rt::Json>(x: &T, options: PrettyOptions) -> Str {
    let compact: Str = rt::json::encode::<T>(x);
    match rt::json::format_pretty_with(&compact, options) {
        Ok(v) => v,
        Err(Bad { .. }) => {
            if options.escape_non_ascii {
                let bytes = compact.as_bytes();
                let hi0: u64 = rt::bytes::find_non_ascii(bytes, 0, bytes.len() as u64);
                if hi0 < bytes.len() as u64 {
                    let mut out: Bytes = Bytes::new();
                    rt::push_compact_ascii(bytes, hi0, &mut out);
                    let len: u64 = out.len() as u64;
                    return Str::from(rt::text_into_str(out, len));
                }
            }
            compact
        }
    }
}

// std/json/emit.blood
/// Appends valid UTF-8 `bytes` as a quoted JSON string (`"..."`) into `out` honoring `options`.
pub fn push_str_bytes_with(out: &mut Bytes, bytes: &[u8], options: PutStrOptions) {
    if !options.escape_del && !options.escape_non_ascii {
        rt::json::push_str_bytes(out, bytes);
        return;
    }
    let n: u64 = bytes.len() as u64;
    let esc0: u64 = rt::find_escape_with(bytes, 0, options);
    if esc0 == n {
        bytes_reserve(out, n.wrapping_add(2));
        rt::push_byte(out, b'"');
        if n > 0 {
            rt::push_bytes(out, bytes);
        }
        rt::push_byte(out, b'"');
        return;
    }
    bytes_reserve(out, n.wrapping_add(7));
    rt::push_byte(out, b'"');
    let mut i: u64 = 0;
    let mut esc: u64 = esc0;
    loop {
        if esc > i {
            rt::push_bytes(out, &bytes[i as usize..esc as usize]);
        }
        if esc >= n {
            break;
        }
        let c: u8 = bytes[esc as usize];
        if options.escape_non_ascii && c >= 128 {
            let dec: Decoded = rt::bytes::decode_utf8_at(bytes, esc).unwrap_or_else(|_| Decoded {
                c: rt::text::Char(0xfffd),
                len: 1,
            });
            let cp: u32 = dec.c;
            if cp < 0x10000 {
                rt::push_escape_unit(out, cp);
            } else {
                let pair: u32 = cp.wrapping_sub(0x10000);
                rt::push_escape_unit(out, 0xd800 | (pair >> 10u32));
                rt::push_escape_unit(out, 0xdc00 | (pair & 0x3ff));
            }
            i = esc.wrapping_add(dec.len);
        } else {
            rt::json::push_escape_byte_with(out, c, options.escape_del);
            i = esc.wrapping_add(1);
        }
        esc = rt::find_escape_with(bytes, i, options);
    }
    rt::push_byte(out, b'"');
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

// std/json/framer.blood
/// Fast post-value transition when `depth > 0`: folds compact `, "key":` (object) and `,` (array)
/// inline without looping through `ObjAfter`/`ArrAfter` + `ObjKey`.
#[inline]
pub(crate) fn framer_after_value(
    data: &[u8],
    n: u64,
    i: &mut u64,
    lo: u64,
    hi: u64,
    extra: &Vec<u64>,
    depth: u64,
) -> rt::json::FrameState {
    if rt::json::framer_stack_is_obj(lo, hi, extra, depth.wrapping_sub(1)) {
        if (*i).wrapping_add(1) < n
            && data[*i as usize] == b','
            && data[(*i).wrapping_add(1) as usize] == b'"'
        {
            let stop: u64 = rt::json::stop_at(data, (*i).wrapping_add(2));
            if stop.wrapping_add(1) < n
                && data[stop as usize] == b'"'
                && data[stop.wrapping_add(1) as usize] == b':'
            {
                *i = stop.wrapping_add(2);
                return rt::json::FrameState::WantValue;
            }
            if stop < n && data[stop as usize] == b'"' {
                *i = stop.wrapping_add(1);
                return rt::json::FrameState::ObjColon;
            }
            *i = stop;
            return rt::json::FrameState::InString {
                phase: StrPhase::Plain,
                is_key: true,
            };
        }
        rt::json::FrameState::ObjAfter
    } else {
        if *i < n && data[*i as usize] == b',' {
            *i = (*i).wrapping_add(1);
            return rt::json::FrameState::WantValue;
        }
        rt::json::FrameState::ArrAfter
    }
}

// std/json/framer.blood
#[inline]
pub(crate) fn framer_is_digit(c: u8) -> bool {
    c.wrapping_sub(b'0') <= 9
}

// std/json/framer.blood
#[inline]
pub(crate) fn framer_is_scalar_delim(c: u8, top_level: bool) -> bool {
    if top_level {
        rt::json::is_ws(c) || c == b'{' || c == b'[' || c == b'"'
    } else {
        rt::json::is_ws(c) || c == b',' || c == b']' || c == b'}'
    }
}

// std/json/framer.blood
#[inline]
pub(crate) fn framer_literal_word(kind: LitKind) -> Str {
    match kind {
        LitKind::True => Str::lit("true"),
        LitKind::False => Str::lit("false"),
        LitKind::Null => Str::lit("null"),
    }
}

// std/json/framer.blood
/// Advances string scanning from `phase` at `i` until the closing `"` is consumed, input ends
/// (updating `phase`), or an invalid byte/escape/UTF-8 sequence is encountered.
pub(crate) fn framer_scan_string(
    data: &[u8],
    i: &mut u64,
    phase: &mut StrPhase,
    eof: bool,
) -> ScanStep {
    let n: u64 = data.len() as u64;
    loop {
        match *phase {
            StrPhase::Plain => {
                let j: u64 = rt::json::stop_at(data, *i);
                if j >= n {
                    *i = n;
                    return if eof {
                        ScanStep::Bad {
                            at: n,
                            reason: FramerError::Truncated,
                        }
                    } else {
                        ScanStep::More
                    };
                }
                let c: u8 = data[j as usize];
                if c == b'"' {
                    *i = j.wrapping_add(1);
                    return ScanStep::Done(*i);
                }
                if c == b'\\' {
                    *i = j.wrapping_add(1);
                    if *i < n {
                        let e: u8 = data[*i as usize];
                        if rt::json::is_simple_escape(e) {
                            *i = (*i).wrapping_add(1);
                            continue;
                        }
                        if e == b'u' {
                            *i = (*i).wrapping_add(1);
                            *phase = StrPhase::Unicode(0);
                            continue;
                        }
                        return ScanStep::Bad {
                            at: *i,
                            reason: FramerError::Syntax,
                        };
                    }
                    *phase = StrPhase::Escape;
                    return if eof {
                        ScanStep::Bad {
                            at: n,
                            reason: FramerError::Truncated,
                        }
                    } else {
                        ScanStep::More
                    };
                }
                if c < b' ' {
                    return ScanStep::Bad {
                        at: j,
                        reason: FramerError::Syntax,
                    };
                }
                let step: u64 = match rt::bytes::utf8_step_here(data, j) {
                    Ok(v) => v,
                    Err(Malformed { at }) => {
                        if at < n {
                            return ScanStep::Bad {
                                at,
                                reason: FramerError::Syntax,
                            };
                        }
                        let have: u8 = n.wrapping_sub(j) as u8;
                        let width: u8 = if c < 0xe0 {
                            2
                        } else if c < 0xf0 {
                            3
                        } else {
                            4
                        };
                        let lo: u8 = if have == 1 {
                            if c == 0xe0 {
                                0xa0
                            } else if c == 0xf0 {
                                0x90
                            } else {
                                0x80
                            }
                        } else {
                            0x80
                        };
                        let hi: u8 = if have == 1 {
                            if c == 0xed {
                                0x9f
                            } else if c == 0xf4 {
                                0x8f
                            } else {
                                0xbf
                            }
                        } else {
                            0xbf
                        };
                        *i = n;
                        *phase = StrPhase::Utf8 {
                            need: width.wrapping_sub(have),
                            lo,
                            hi,
                        };
                        return if eof {
                            ScanStep::Bad {
                                at: n,
                                reason: FramerError::Truncated,
                            }
                        } else {
                            ScanStep::More
                        };
                    }
                };
                *i = j.wrapping_add(step);
            }
            StrPhase::Escape => {
                if *i >= n {
                    return if eof {
                        ScanStep::Bad {
                            at: n,
                            reason: FramerError::Truncated,
                        }
                    } else {
                        ScanStep::More
                    };
                }
                let e: u8 = data[*i as usize];
                if rt::json::is_simple_escape(e) {
                    *i = (*i).wrapping_add(1);
                    *phase = StrPhase::Plain;
                } else if e == b'u' {
                    *i = (*i).wrapping_add(1);
                    *phase = StrPhase::Unicode(0);
                } else {
                    return ScanStep::Bad {
                        at: *i,
                        reason: FramerError::Syntax,
                    };
                }
            }
            StrPhase::Unicode(count) => {
                let mut cnt: u8 = count;
                while cnt < 4 {
                    if *i >= n {
                        *phase = StrPhase::Unicode(cnt);
                        return if eof {
                            ScanStep::Bad {
                                at: n,
                                reason: FramerError::Truncated,
                            }
                        } else {
                            ScanStep::More
                        };
                    }
                    let hv: u8 = rt::enc::HEX_VALUES[data[*i as usize] as u64 as usize];
                    if hv >= 16 {
                        return ScanStep::Bad {
                            at: *i,
                            reason: FramerError::Syntax,
                        };
                    }
                    cnt = cnt.wrapping_add(1);
                    *i = (*i).wrapping_add(1);
                }
                // Lone surrogates are valid RFC 8259 grammar (std.json.decode maps them to
                // U+FFFD), so any four hex digits complete the escape and resume `.Plain`.
                // Lone surrogates are valid RFC 8259 grammar (std.json.decode maps them to
                // U+FFFD), so any four hex digits complete the escape and resume `.Plain`.
                *phase = StrPhase::Plain;
            }
            StrPhase::Utf8 { need, lo, hi } => {
                let mut rem: u8 = need;
                let mut min_b: u8 = lo;
                let mut max_b: u8 = hi;
                while rem > 0 {
                    if *i >= n {
                        *phase = StrPhase::Utf8 {
                            need: rem,
                            lo: min_b,
                            hi: max_b,
                        };
                        return if eof {
                            ScanStep::Bad {
                                at: n,
                                reason: FramerError::Truncated,
                            }
                        } else {
                            ScanStep::More
                        };
                    }
                    let b: u8 = data[*i as usize];
                    if b < min_b || b > max_b {
                        return ScanStep::Bad {
                            at: *i,
                            reason: FramerError::Syntax,
                        };
                    }
                    min_b = 0x80;
                    max_b = 0xbf;
                    rem = rem.wrapping_sub(1);
                    *i = (*i).wrapping_add(1);
                }
                *phase = StrPhase::Plain;
            }
        }
    }
}

// std/json/framer.blood
#[inline]
pub(crate) fn framer_stack_is_obj(lo: u64, hi: u64, extra: &Vec<u64>, depth: u64) -> bool {
    if depth < 64 {
        (lo.wrapping_shr(depth as u32) & 1) != 0
    } else if depth < 128 {
        (hi.wrapping_shr(depth.wrapping_sub(64) as u32) & 1) != 0
    } else {
        let idx: u64 = depth.wrapping_sub(128) >> 6;
        ((extra[idx as usize] >> (depth.wrapping_sub(128) & 63)) & 1) != 0
    }
}

// std/json/framer.blood
#[inline]
pub(crate) fn framer_stack_push(
    lo: &mut u64,
    hi: &mut u64,
    extra: &mut Vec<u64>,
    depth: u64,
    is_obj: bool,
) {
    if depth < 64 {
        let bit: u64 = 1u64.wrapping_shl(depth as u32);
        *lo = if is_obj { *lo | bit } else { *lo & !bit };
    } else if depth < 128 {
        let bit: u64 = 1u64.wrapping_shl(depth.wrapping_sub(64) as u32);
        *hi = if is_obj { *hi | bit } else { *hi & !bit };
    } else {
        let idx: u64 = depth.wrapping_sub(128) >> 6;
        let bit: u64 = 1u64 << (depth.wrapping_sub(128) & 63);
        while (extra.len() as u64) <= idx {
            extra.push(0);
        }
        extra[idx as usize] = if is_obj {
            extra[idx as usize] | bit
        } else {
            extra[idx as usize] & !bit
        };
    }
}

// std/json/emit.blood
/// `raw` as indented JSON, two spaces a level by default, keeping existing string escapes and
/// number spellings verbatim (and escaping raw non-ASCII UTF-8 scalars as lowercase `\uXXXX` or
/// UTF-16 surrogate pairs when `options.escape_non_ascii` is `true`).
pub fn format_pretty_with(raw: &str, options: PrettyOptions) -> Result<Str, Bad> {
    let budget: u64 = rt::pretty_output_budget(raw.len() as u64, options.max_output);
    let hint: u64 = raw.len() as u64 + (raw.len() as u64 >> 1) + 64;
    let cap: u64 = if hint < budget { hint } else { budget };
    let mut out: Bytes = Bytes::with_capacity(cap as usize);
    rt::format_pretty_core(raw.as_bytes(), options, 0, &mut out)?;
    let len: u64 = out.len() as u64;
    if len == 0 {
        Ok(Str::new())
    } else {
        Ok(Str::from(rt::text_into_str(out, len)))
    }
}

// std/json/parse.blood
/// Whether `c` is RFC 8259 §2 whitespace: space (`0x20`), tab (`0x09`), LF (`0x0A`), or CR (`0x0D`).
#[inline(always)]
pub fn is_ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r'
}

// std/json/emit.blood
/// Largest per-level indentation width `std.json.PrettyOptions.indent` honors before clamping,
/// preventing an untrusted or huge indent value from causing unbounded output allocation or CPU work.
pub const MAX_PRETTY_INDENT: u64 = 256;

// std/json/emit.blood
/// Hard ceiling (64 MiB) on the default output budget used when `PrettyOptions.max_output == 0`,
/// preventing hostile depth × indent amplification from exhausting memory.
pub const DEFAULT_MAX_PRETTY_OUTPUT: u64 = 67_108_864;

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
/// The rest of a wrapped variant that holds nothing, `{"Name":` already read: an object whose
/// members are all skipped, then the `}` closing the wrapper. `depth` is the enum's own reading
/// depth and `name` the enum's name, which a missing `{` reports. Every derived enum shares this
/// one reader instead of spelling a scan for each such variant; its errors are the ones that
/// scan gave.
pub fn skip_unit_variant(bytes: &[u8], at: &mut u64, depth: u64, name: &str) -> Result<(), Bad> {
    let n: u64 = bytes.len() as u64;
    let p: u64 = rt::json::skip_ws(bytes, *at);
    if p < n && bytes[p as usize] == b'{' {
        if depth >= rt::json::MAX_DEPTH - 1 {
            return Err(rt::json_bad_depth(p, true));
        }
        *at = p + 1;
    } else {
        let start: u64 = *at;
        let t: rt::json::Token = <rt::json::Token as rt::Json>::from_json_at(bytes, at, 0)?;
        if !matches!(t, rt::json::Token::Open) {
            return Err(Bad {
                at: start,
                field: None,
                expected: rt::owned(&name),
                found: t,
            });
        }
    }
    {
        let mut i: u64 = 0;
        loop {
            let start: u64 = *at;
            let dp: u64 = rt::json::skip_ws(bytes, *at);
            let got: rt::json::Token = if dp < n && bytes[dp as usize] == b',' {
                *at = dp + 1;
                rt::json::Token::Comma
            } else if dp < n && bytes[dp as usize] == b'}' {
                *at = dp + 1;
                rt::json::Token::Close
            } else if dp < n && bytes[dp as usize] == b'"' {
                rt::json::Token::Str
            } else {
                rt::json::lex(bytes, at)
            };
            let go: bool = match got {
                rt::json::Token::Close => false,
                rt::json::Token::Comma => {
                    if i > 0 {
                        true
                    } else {
                        return Err(Bad {
                            at: start,
                            field: None,
                            expected: Str::lit("a key or `}`"),
                            found: got,
                        });
                    }
                }
                rt::json::Token::Str => {
                    if i == 0 {
                        *at = start;
                        true
                    } else {
                        return Err(Bad {
                            at: start,
                            field: None,
                            expected: Str::lit("a key or `}`"),
                            found: got,
                        });
                    }
                }
                rt::json::Token::End | rt::json::Token::Other => {
                    return Err(Bad {
                        at: rt::json::skip_ws(bytes, start),
                        field: None,
                        expected: Str::lit("a JSON value"),
                        found: got,
                    });
                }
                other => {
                    return Err(Bad {
                        at: start,
                        field: None,
                        expected: Str::lit("a key or `}`"),
                        found: other,
                    });
                }
            };
            if !go {
                break;
            }
            let ks: u64 = rt::json::skip_ws(bytes, *at);
            let k_tok: rt::json::Token = rt::json::lex(bytes, at);
            if !matches!(k_tok, rt::json::Token::Str) {
                if ks < n && bytes[ks as usize] == b'"' {
                    return Err(rt::json_bad_str_at(bytes, ks, "str", Surrogates::Replace));
                }
                return Err(Bad {
                    at: ks,
                    field: None,
                    expected: Str::lit("str"),
                    found: k_tok,
                });
            }
            let klo: u64 = ks + 1;
            let khi: u64 = *at - 1;
            if rt::bytes::find_byte(bytes, klo, khi, b'\\') < khi
                || !rt::bytes::is_ascii(&bytes[klo as usize..khi as usize])
            {
                *at = ks;
                let _ = <Str as rt::Json>::from_json_at(bytes, at, 0)?;
            }
            if *at < n && bytes[*at as usize] == b':' {
                *at += 1;
            } else {
                let cs: u64 = *at;
                let c: rt::json::Token = rt::lex_punct_token(bytes, at)?;
                if !matches!(c, rt::json::Token::Colon) {
                    return Err(Bad {
                        at: cs,
                        field: None,
                        expected: Str::lit("`:`"),
                        found: c,
                    });
                }
            }
            rt::json::skip_value_at(bytes, at, depth + 2)?;
            {
                i = i + 1;
                continue;
            };
        }
    }
    let cs: u64 = *at;
    let c: rt::json::Token = rt::lex_punct_token(bytes, at)?;
    if !matches!(c, rt::json::Token::Close) {
        return Err(Bad {
            at: cs,
            field: None,
            expected: Str::lit("`}`"),
            found: c,
        });
    };
    Ok(())
}

// std/json/emit.blood
/// Writes `x` as serde_json writes an `f32` (the `zmij` crate's `format_finite`): the shortest
/// decimal that reads back as `x` as an `f32`, the nearest of those, plain from `0.000001` up to
/// 13 integer digits (`-65.61361`), else `1.5e-7` / `1e+13`; NaN and the infinities write `null`.
#[inline]
#[cfg(test)]
pub fn put_f32(out: &mut [u8], at: &mut u64, x: f32) {
    let bits: u64 = x.to_bits() as u64;
    let neg: bool = (bits >> 31) != 0;
    let ieee_exp: u64 = (bits >> 23) & 0xff;
    let ieee_mant: u64 = bits & 0x7f_ffff;
    if ieee_exp == 0xff {
        rt::put_null(out, at);
        return;
    }
    if ieee_exp == 0 && ieee_mant == 0 {
        let (z0, _, _, zlen): (u64, u64, u64, u64) = rt::dbx_sign(neg, 0x30_2e30, 0, 0, 3);
        rt::put_packed(out, at, z0, 0, 0, zlen);
        return;
    }
    let (d0, d1, klen, e): (u64, u64, u64, i64) = rt::zmij32_digits(ieee_exp, ieee_mant);
    let point: i64 = e.wrapping_add(klen as i64);
    if point > 0 && klen <= 8 && point < klen as i64 {
        let dot: u64 = point as u64;
        let sh: u64 = (dot << 3u64) & 63;
        let mask: u64 = 1u64.wrapping_shl(sh as u32).wrapping_sub(1);
        let p0: u64 = (d0 & mask) | 46u64.wrapping_shl(sh as u32) | ((d0 & !mask) << 8u64);
        let p1: u64 = (d0 >> 56u64) | (d1 << 8u64);
        let (w0, w1, w2, total): (u64, u64, u64, u64) =
            rt::dbx_sign(neg, p0, p1, 0, klen.wrapping_add(1));
        rt::put_packed(out, at, w0, w1, w2, total);
        return;
    }
    let (p0, p1, p2, len): (u64, u64, u64, u64) =
        rt::dbx_layout(d0, d1, 0, klen, point, 13, 5, true);
    let (w0, w1, w2, total): (u64, u64, u64, u64) = rt::dbx_sign(neg, p0, p1, p2, len);
    rt::put_packed(out, at, w0, w1, w2, total);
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

// std/json/framer.blood
#[derive(Clone, Copy, Debug)]
pub enum FrameState {
    WantValue,
    ObjFirst,
    ObjKey,
    ObjColon,
    ObjAfter,
    ArrFirst,
    ArrAfter,
    InString { phase: StrPhase, is_key: bool },
    InLiteral { kind: LitKind, matched: u8 },
    InNumber(NumPhase),
}
