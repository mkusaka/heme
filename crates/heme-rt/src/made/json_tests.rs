//! Translated from `std.json_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_b(s: &str) -> Bytes {
    s.as_bytes().to_vec()
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_stop(c: u8) -> bool {
    c == b'"' || c == b'\\' || c < b' ' || c >= 128
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn rep(s: &str, n: u64) -> Str {
    rt::text::repeat(s, n)
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wrap_b(pre: &str, b: u8, post: &str) -> Bytes {
    rt::json_tests::wrap_bs(pre, &[b], post)
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_esc(c: u8) -> bool {
    c < b' ' || c == b'"' || c == b'\\'
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r'
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const BAD_WS: [u8; 8] = [0x00, 0x08, 0x0b, 0x0c, 0x1c, 0x1f, 0x7f, 0xa0];

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const OK_DELIMS: [u8; 7] = [b' ', b'\t', b'\n', b'\r', b',', b']', b'}'];

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_refuse_lex(bytes: &[u8]) {
    let mut at: u64 = 0;
    assert!(matches!(
        rt::json::lex(bytes, &mut at),
        rt::json::Token::Other
    ));
    assert_eq!(at, 0);
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn back(text: &str) -> Result<Str, Bad> {
    Ok(rt::json::encode(&rt::json::decode::<Value>(text)?))
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bad_dec<T: rt::Json>(s: &[u8]) {
    rt::json_tests::assert_bad(&rt::json::decode_bytes::<T>(s));
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bad_from0<T: rt::Json>(s: &[u8]) {
    let mut at: u64 = 0;
    rt::json_tests::assert_bad(&<T as rt::Json>::from_json(s, &mut at));
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lex_at(bytes: &[u8], start: u64, want_end: u64) -> rt::json::Token {
    let mut at = start;
    let tok = rt::json::lex(bytes, &mut at);
    assert_eq!(at, want_end);
    tok
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wrap_bs(pre: &str, mid: &[u8], post: &str) -> Bytes {
    let mut out = rt::json_tests::make_b(pre);
    rt::push_bytes(&mut out, mid);
    rt::push_bytes(&mut out, post.as_bytes());
    out
}

// std/json_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_bad<T>(r: &Result<T, Bad>) {
    assert!(matches!(r, Err(_)));
}
