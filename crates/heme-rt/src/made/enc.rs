//! Translated from `std.enc`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/enc.blood
/// The value of each byte a hex decoder can see, 0 to 15 for a digit of either case and 255 for
/// everything else: one load where `std.num.digit_value` ran three range tests.
pub const HEX_VALUES: [u8; 256] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 255, 255, 255,
    255, 255, 255, 255, 10, 11, 12, 13, 14, 15, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 10, 11, 12, 13,
    14, 15, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255,
];

// std/enc/base64.blood
/// Decodes strict RFC 4648 base64 `s` under `alphabet` into an owned `Vec<u8>` in one
/// allocation: [[std.enc.base64_decode_into]] without a caller-supplied buffer.
#[inline]
pub fn base64_decode_vec(s: &[u8], alphabet: Base64) -> Result<Vec<u8>, Malformed> {
    rt::enc::base64_decode_vec_with(s, alphabet, Base64Mode::Strict)
}

// std/enc/base64.blood
/// Appends the base64 decoding of `s` to `out` under `alphabet` and `mode`, returning bytes added.
/// On malformed input `out` may contain a decoded prefix. In `Lenient` mode, decoding stops at the
/// first `=`, non-zero unused trailing bits are ignored, and a single valid trailing digit fails
/// `Malformed { at: data_len }` (after checking all bytes).
pub fn base64_decode_with(
    s: &[u8],
    alphabet: Base64,
    mode: Base64Mode,
    out: &mut Vec<u8>,
) -> Result<u64, Malformed> {
    if s.is_empty() {
        return Ok(0);
    }
    let (data, need): (u64, u64) = rt::base64_decoded_shape(s, alphabet, mode)?;
    if data == 0 {
        return Ok(0);
    }
    let old_len: u64 = out.len() as u64;
    rt::grow_u8(out, old_len, old_len + need);
    let mut written: u64 = 0;
    let bad_at: u64 = {
        let dst = &mut out[old_len as usize..(old_len + need) as usize];
        rt::base64_decode_raw(
            s,
            data,
            alphabet,
            matches!(mode, Base64Mode::Strict),
            dst,
            &mut written,
        )
    };
    out.truncate((old_len + written) as usize);
    if bad_at != u64::MAX {
        return Err(Malformed { at: bad_at });
    }
    Ok(written)
}

// std/enc/base64.blood
/// Encodes `bytes` in RFC 4648 base64 directly into `out[0..]` without allocating, returning bytes
/// written (counterpart to [[std.enc.base64_decode_into]]). Requires `out` to hold at least
/// [[std.enc.base64_encoded_len]]`(bytes.len, alphabet)` bytes; any bytes past the written prefix
/// are left untouched.
#[inline]
pub fn base64_encode_into(bytes: &[u8], alphabet: Base64, out: &mut [u8]) -> u64 {
    assert!(out.len() as u64 >= rt::enc::base64_encoded_len(bytes.len() as u64, alphabet));
    let len: u64 = bytes.len() as u64;
    if len == 0 {
        return 0;
    }
    let groups: u64 = len / 3;
    let rest: u64 = len - groups * 3;
    let pads: bool = rt::base64_pads(alphabet);
    let is_std: bool = rt::base64_is_standard(alphabet);
    let add: u64 = groups * 4
        + (if rest == 0 {
            0
        } else if pads {
            4
        } else {
            rest + 1
        });
    let done: u64 = if groups >= 4 && len >= 16 {
        rt::enc_b64_bulk(bytes, groups, out, is_std)
    } else {
        0
    };
    if done < groups || rest > 0 {
        rt::enc_b64_scalar(bytes, done, groups, rest, rt::b64_flags(pads, is_std), out);
    }
    add
}

// std/enc/base64.blood
/// Exact byte length of `len` bytes encoded under `alphabet`, without writing. Traps on `u64`
/// overflow.
#[inline]
pub fn base64_encoded_len(len: u64, alphabet: Base64) -> u64 {
    let groups: u64 = len / 3;
    let rest: u64 = len - groups * 3;
    let tail: u64 = if rest == 0 {
        0
    } else if rt::base64_pads(alphabet) {
        4
    } else {
        rest + 1
    };
    groups * 4 + tail
}

// std/enc/hex.blood
/// A 32-byte digest as 64 lowercase hex digits in one unzeroed allocation: the one-shot writer for
/// a fixed 32-byte hash digest.
pub fn hex_32(bytes: [u8; 32]) -> Str {
    let mut out: Vec<u8> = Vec::new();
    rt::grow_u8(&mut out, 0, 64);
    let dst = &mut out[..64];
    if dst.len() >= 64 {
        let (o0, o1) = rt::enc_hex_vec32(
            U8x32::from_array(bytes),
            U8x32::from_array(rt::HEX_LUT_LOWER),
        );
        o0.store(dst, 0);
        o1.store(dst, 32);
    }
    Str::from(rt::text_into_str(out, 64))
}

// std/enc/hex.blood
/// Decodes hex (either case) into an owned `Vec<u8>` in one unzeroed allocation (zero allocations
/// on empty or odd-length input): [[std.enc.hex_decode]] without a caller-supplied buffer.
pub fn hex_decode_vec(s: &str) -> Result<Vec<u8>, Malformed> {
    let n: u64 = s.len() as u64;
    if (n & 1) != 0 {
        return Err(Malformed { at: n });
    }
    let half: u64 = n >> 1u64;
    if half == 0 {
        return Ok(Vec::new());
    }
    if s.as_bytes()[0] >= 128 {
        return Err(Malformed { at: 0 });
    }
    let mut out: Vec<u8> = Vec::new();
    rt::grow_u8(&mut out, 0, half);
    {
        let dst = &mut out[..half as usize];
        let sb = s.as_bytes();
        let _ = rt::hex_decode_bytes(sb, dst, half)?;
    }
    out.truncate(half as usize);
    Ok(out)
}

// std/enc.blood
/// The ASCII hex digit for the low four bits of `v` in `case`: the one place std spells a hex
/// digit one at a time, for the fixed-width writers and the percent encoder.
pub fn hex_digit_in(v: u64, case: Case) -> u8 {
    let base: u64 = if matches!(case, Case::Upper) { 16 } else { 0 };
    rt::HEX_DIGITS[(base + (v & 15)) as usize]
}

// std/enc.blood
/// Lowercase ASCII hex digit (`'0'..'9'`, `'a'..'f'`) for the low four bits of `v`.
#[inline]
pub fn hex_digit_lower(v: u64) -> u8 {
    rt::HEX_DIGITS[(v & 15) as usize]
}

// std/enc.blood
/// Uppercase ASCII hex digit (`'0'..'9'`, `'A'..'F'`) for the low four bits of `v`.
#[inline]
pub fn hex_digit_upper(v: u64) -> u8 {
    rt::HEX_DIGITS[(16 + (v & 15)) as usize]
}

// std/enc.blood
/// Numeric value (`0..=15`) of an ASCII hex digit of either case, or `.None` for any other byte.
#[inline]
pub fn hex_nibble(b: u8) -> Option<u8> {
    let v: u8 = rt::enc::HEX_VALUES[b as u64 as usize];
    if v < 16 { Some(v) } else { None }
}

// std/enc/base64.blood
/// Appends `bytes[0..len]` in base64 with zero UTF-8 re-scan. Short outputs (`add <= 46`, covering
/// up to 33–34 input bytes) encode on the stack and push via inline `<= 23`-byte SSO chunks. Longer
/// outputs encode via [[enc_b64_bulk]] and [[enc_b64_scalar]] directly into `s`'s spare capacity
/// (preserving a pre-allocated or cleared heap string's capacity with 0 heap allocations, or
/// reserving once without an intermediate buffer copy).
pub fn push_base64(s: &mut Str, bytes: &[u8], len: u64, alphabet: Base64) {
    assert!(len <= bytes.len() as u64);
    if len == 0 {
        return;
    }
    let groups: u64 = len / 3;
    let rest: u64 = len - groups * 3;
    let pads: bool = rt::base64_pads(alphabet);
    let is_std: bool = rt::base64_is_standard(alphabet);
    let add: u64 = groups * 4
        + (if rest == 0 {
            0
        } else if pads {
            4
        } else {
            rest + 1
        });
    let flags: u8 = rt::b64_flags(pads, is_std);
    if add <= 46 {
        let mut tmp: [u8; 48] = [0u8; 48];
        let mut done: u64 = 0;
        if groups >= 4 && bytes.len() >= 16 {
            let lut16: U8x16 = U8x16::from_array(if is_std {
                rt::B64_ENC_LUT_STD16
            } else {
                rt::B64_ENC_LUT_URL16
            });
            rt::enc_b64_block12(U8x16::load(bytes, 0), lut16).store(&mut tmp, 0);
            done = 4;
            if groups >= 8 && bytes.len() >= 28 {
                rt::enc_b64_block12(U8x16::load(bytes, 12), lut16).store(&mut tmp, 16);
                done = 8;
            }
        }
        rt::enc_b64_scalar(bytes, done, groups, rest, flags, &mut tmp);
        rt::push_utf8_sso_chunks(s, &tmp[..add as usize]);
        return;
    }
    if s.push_with(add, |dst| {
        rt::enc_b64_write(bytes, groups, rest, flags, is_std, dst);
        add
    }) {
        return;
    }
    let encoded: Str = rt::enc_b64_alloc_str(bytes, groups, rest, add, flags, is_std);
    if s.is_empty() {
        *s = encoded;
    } else {
        s.push_str(&encoded);
    }
}

// std/enc/hex.blood
/// Appends `bytes[0..len]` as lowercase hex, two digits a byte, via [[std.enc.push_hex_in]].
#[inline]
pub fn push_hex(s: &mut Str, bytes: &[u8], len: u64) {
    assert!(len <= bytes.len() as u64);
    rt::enc::push_hex_in(s, bytes, len, Case::Lower);
}

// std/enc/percent.blood
/// Appends `x` percent-encoded for `set`: `PercentSet.Form` turns ASCII space `' '` into `'+'`, and
/// every other escaped byte becomes uppercase `%XX`. Pushes `x` directly when every byte is kept;
/// otherwise shares [[std.enc.push_percent_bytes]]'s encoder and capacity behavior.
#[inline]
pub fn push_percent(s: &mut Str, x: &str, set: PercentSet) {
    let bytes = x.as_bytes();
    let n = bytes.len() as u64;
    if n == 0 {
        return;
    }
    let first = rt::percent_find_stop(bytes, set);
    if first == n {
        s.push_str(x);
        return;
    }
    rt::percent_encode_escaped(s, bytes, first, set);
}

// std/enc/base64.blood
/// Decodes base64 `s` under `alphabet` and `mode` into an owned `Vec<u8>` in one allocation:
/// [[std.enc.base64_decode_with]] without a caller-supplied buffer.
pub fn base64_decode_vec_with(
    s: &[u8],
    alphabet: Base64,
    mode: Base64Mode,
) -> Result<Vec<u8>, Malformed> {
    let mut out: Vec<u8> = Vec::new();
    let _ = rt::enc::base64_decode_with(s, alphabet, mode, &mut out)?;
    Ok(out)
}

// std/enc/hex.blood
/// Appends `bytes[0..len]` as hex in `case` with zero UTF-8 re-scan, writing directly into `s`'s
/// spare capacity when `s` already has room (preserving a pre-allocated or cleared heap string's
/// capacity with 0 heap allocations) and reserving once without an intermediate buffer copy
/// otherwise. Short slices (`len <= 11`) push via a single inline SSO chunk.
pub fn push_hex_in(s: &mut Str, bytes: &[u8], len: u64, case: Case) {
    assert!(len <= bytes.len() as u64);
    if len == 0 {
        return;
    }
    let add: u64 = 2 * len;
    if len <= 11 {
        let mut tmp: [u8; 24] = [0u8; 24];
        rt::enc_hex_scalar(bytes, 0, len, &mut tmp, matches!(case, Case::Upper));
        s.push_str(&Str::from(rt::raw_str_view(&tmp[..add as usize])));
        return;
    }
    if s.push_with(add, |dst| {
        rt::enc_hex_write(bytes, len, case, dst);
        add
    }) {
        return;
    }
    let hex: Str = rt::enc_hex_alloc_str(bytes, len, case);
    if s.is_empty() {
        *s = hex;
    } else {
        s.push_str(&hex);
    }
}

// std/enc/hex.blood
/// `bs` as lowercase hex in one allocation: [[std.enc.push_hex]] without a string to append to.
#[inline]
#[cfg(test)]
pub fn hex_str(bs: &[u8]) -> Str {
    rt::enc::hex_str_in(bs, Case::Lower)
}

// std/enc/hex.blood
/// Decodes hex (either case) into `out`, which needs room for `s.len / 2` bytes. Fails `Malformed`
/// at `s.len` on an odd input length or at `out.len * 2` when `out` is too short (without writing
/// `out`), and at the first invalid byte offset otherwise.
#[cfg(test)]
pub fn hex_decode(s: &str, out: &mut [u8]) -> Result<u64, Malformed> {
    let n: u64 = s.len() as u64;
    if (n & 1) != 0 {
        return Err(Malformed { at: n });
    }
    let half: u64 = n >> 1u64;
    if (out.len() as u64) < half {
        return Err(Malformed {
            at: out.len() as u64 * 2,
        });
    }
    if n == 0 {
        return Ok(0);
    }
    if s.as_bytes()[0] >= 128 {
        return Err(Malformed { at: 0 });
    }
    let sb = s.as_bytes();
    rt::hex_decode_bytes(sb, out, half)
}

// std/enc/hex.blood
/// `bs` as hex in `case` in one allocation: [[std.enc.push_hex_in]] without a string to append to.
#[inline]
#[cfg(test)]
pub fn hex_str_in(bs: &[u8], case: Case) -> Str {
    let len: u64 = bs.len() as u64;
    if len == 0 {
        return Str::new();
    }
    if len <= 11 {
        let mut tmp: [u8; 24] = [0u8; 24];
        rt::enc_hex_scalar(bs, 0, len, &mut tmp, matches!(case, Case::Upper));
        return Str::from(rt::raw_str_view(&tmp[..(2 * len) as usize]));
    }
    rt::enc_hex_alloc_str(bs, len, case)
}

// std/enc/hex.blood
/// Whether every byte of `s` is a lowercase ASCII hexadecimal digit (`'0'..'9'` or `'a'..'f'`).
/// Returns `true` for the empty string `""` (vacuously true, matching [[std.enc.hex_decode]] and
/// `std.bytes.is_ascii`); callers that require a non-empty or fixed-width hex string should also
/// check `s.len()`.
#[cfg(test)]
pub fn is_lower_hex(s: &str) -> bool {
    let sb = s.as_bytes();
    for &b in sb.iter() {
        if !rt::enc::is_lower_hex_byte(b) {
            return false;
        }
    }
    true
}

// std/enc/hex.blood
/// Whether `b` is a lowercase ASCII hexadecimal digit (`'0'..'9'` or `'a'..'f'`).
#[inline]
#[cfg(test)]
pub fn is_lower_hex_byte(b: u8) -> bool {
    (b >= b'0' && b <= b'9') || (b >= b'a' && b <= b'f')
}
