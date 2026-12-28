//! `apps/bdu/std_json.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn bool_from_json(bytes: &[u8], at: &mut u64) -> Result<bool, Bad> {
bool_from_json_at(bytes, at, 0)
}

#[inline(always)]
pub(crate) fn bool_from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<bool, Bad> {
if *at < bytes.len() as u64 {
let c: u8 = bytes[*at as usize];
if c == b't' && rt::match_true(bytes, *at) {
*at = (*at).wrapping_add(4);
return Ok(true);
}
if c == b'f' && rt::match_false(bytes, *at) {
*at = (*at).wrapping_add(5);
return Ok(false);
}
}
rt::get_bool_slow(bytes, at)
}

#[inline(always)]
pub(crate) fn u64_from_json(bytes: &[u8], at: &mut u64) -> Result<u64, Bad> {
u64_from_json_at(bytes, at, 0)
}

#[inline(always)]
pub(crate) fn u64_from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<u64, Bad> {
let mut v: u64 = 0;
let next: u64 = rt::try_parse_uint_in(bytes, *at, u64::MAX, &mut v);
if next != 0 {
*at = next;
return Ok(v);
}
rt::get_u64_slow(bytes, at)
}

pub(crate) fn i64_from_json(bytes: &[u8], at: &mut u64) -> Result<i64, Bad> {
let start: u64 = rt::json::skip_ws(bytes, *at);
let mut v: i64 = 0;
let next: u64 = rt::try_parse_signed_in(bytes, start, i64::MIN, i64::MAX, &mut v);
if next != 0 {
*at = next;
return Ok(v);
}
Err(rt::json_bad_at(bytes, at, start, "i64"))
}

pub(crate) fn i64_from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<i64, Bad> {
let start: u64 = rt::json::skip_ws(bytes, *at);
let mut v: i64 = 0;
let next: u64 = rt::try_parse_signed_in(bytes, start, i64::MIN, i64::MAX, &mut v);
if next != 0 {
*at = next;
return Ok(v);
}
Err(rt::json_bad_at(bytes, at, start, "i64"))
}
