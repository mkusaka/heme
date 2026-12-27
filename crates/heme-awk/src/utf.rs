//! `apps/bawk2/utf.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharUnit {
pub cp: u32,
pub byte_len: u64,
pub valid: bool,
}

pub(crate) fn env_ctype_or_lang() -> Str {
match rt::sys::env::var("LC_CTYPE") {
Some(v) => if !v.is_empty() {
v
} else {
rt::sys::env::var("LANG").unwrap_or_default()
},
None => rt::sys::env::var("LANG").unwrap_or_default(),
}
}

pub(crate) fn contains_utf8_tag(s: &str) -> bool {
let b = s.as_bytes();
if b.len() < 4 {
return false;
}
let mut i: u64 = 0;
while i + 4 <= b.len() as u64 {
let c0: u8 = b[i as usize] | 32;
let c1: u8 = b[(i + 1) as usize] | 32;
let c2: u8 = b[(i + 2) as usize] | 32;
if c0 == b'u' && c1 == b't' && c2 == b'f' {
if b[(i + 3) as usize] == b'8' {
return true;
}
if i + 5 <= b.len() as u64 && (b[(i + 3) as usize] == b'-' || b[(i + 3) as usize] == b'_') && b[(i + 4) as usize] == b'8' {
return true;
}
}
i += 1;
}
false
}

/// Detects active encoding from `LC_ALL`, `LC_CTYPE`, and `LANG`.
/// When all three are unset/empty, returns `Encoding.Single` under `--posix` and `Encoding.Utf8` otherwise.
pub fn detect_encoding(posix_mode: bool) -> Encoding {
let raw: Str = match rt::sys::env::var("LC_ALL") {
Some(v) => if !v.is_empty() {
v
} else {
env_ctype_or_lang()
},
None => env_ctype_or_lang(),
};
if raw.is_empty() {
return if posix_mode {
Encoding::Single
} else {
Encoding::Utf8
};
}
if raw == "C" || raw == "POSIX" {
return Encoding::Single;
}
if contains_utf8_tag(&raw) {
return Encoding::Utf8;
}
Encoding::Single
}

/// Decodes one character unit at `bytes[at]`. Ill-formed UTF-8 bytes yield `0xdc00 + b0` with `byte_len = 1`.
#[inline]
pub fn decode_unit(bytes: &[u8], at: u64, enc: Encoding) -> CharUnit {
assert!(at < bytes.len() as u64);
let b0: u8 = bytes[at as usize];
if matches!(enc, Encoding::Single) || b0 < 0x80 {
return CharUnit { cp: b0 as u32, byte_len: 1, valid: true };
}
let step: u64 = match rt::bytes::utf8_step(bytes, at) { Ok(v) => v, Err(Malformed { .. }) => return CharUnit { cp: 0xdc00u32.wrapping_add(b0 as u32), byte_len: 1, valid: false }, };
let lead: u32 = b0 as u32;
let init: u32 = if step == 2 {
lead & 0x1f
} else if step == 3 {
lead & 0x0f
} else {
lead & 0x07
};
let cp: u32 = {
let (mut i, mut v): (u64, u32) = (1, init);
loop {
if i >= step {
break v;
} else {
{
(i, v) = (i.wrapping_add(1), (v << 6) | (bytes[at.wrapping_add(i) as usize] as u32 & 0x3f));
continue;
};
}
}
};
CharUnit { cp, byte_len: step, valid: true }
}

/// Character count under `enc`. O(1) for `Encoding.Single` and pure-ASCII slices.
#[cold]
pub(crate) fn utf_char_len_slow(bytes: &[u8], enc: Encoding) -> u64 {
let mut count: u64 = 0;
let mut at: u64 = 0;
while at < bytes.len() as u64 {
at = at.wrapping_add(decode_unit(bytes, at, enc).byte_len);
count = count.wrapping_add(1);
}
count
}

#[inline(always)]
pub fn utf_char_len(bytes: &[u8], enc: Encoding) -> u64 {
if matches!(enc, Encoding::Single) || rt::bytes::is_ascii(bytes) {
return bytes.len() as u64;
}
utf_char_len_slow(bytes, enc)
}

/// Converts a byte offset `byte_off` (`0..=bytes.len`) into a 0-based character index.
#[inline]
pub fn byte_off_to_char_idx(bytes: &[u8], byte_off: u64, enc: Encoding) -> u64 {
assert!(byte_off <= bytes.len() as u64);
if matches!(enc, Encoding::Single) || rt::bytes::is_ascii(&bytes[..byte_off as usize]) {
return byte_off;
}
let mut count: u64 = 0;
let mut at: u64 = 0;
while at < byte_off {
at = at.wrapping_add(decode_unit(bytes, at, enc).byte_len);
count = count.wrapping_add(1);
}
count
}

/// UTF-8 slow path for [[utf_substr_range]] using 0-based scalar start `pos0` and count `want`.
pub(crate) fn utf_substr_range_utf8(bytes: &[u8], pos0: u64, want: u64, enc: Encoding) -> (u64, u64) {
if pos0 >= bytes.len() as u64 {
return (bytes.len() as u64, bytes.len() as u64);
}
let avail: u64 = (bytes.len() as u64).wrapping_sub(pos0);
let take: u64 = if want < avail {
want
} else {
avail
};
if rt::bytes::is_ascii(&bytes[..pos0.wrapping_add(take) as usize]) {
return (pos0, pos0.wrapping_add(take));
}
let mut at: u64 = 0;
let mut idx: u64 = 0;
while at < bytes.len() as u64 && idx < pos0 {
at = at.wrapping_add(decode_unit(bytes, at, enc).byte_len);
idx = idx.wrapping_add(1);
}
if at >= bytes.len() as u64 {
return (bytes.len() as u64, bytes.len() as u64);
}
let byte_start: u64 = at;
let mut taken: u64 = 0;
while at < bytes.len() as u64 && taken < want {
at = at.wrapping_add(decode_unit(bytes, at, enc).byte_len);
taken = taken.wrapping_add(1);
}
(byte_start, at)
}

/// Computes `(byte_start, byte_end)` for AWK `substr(s, start_pos, max_chars)` (1-based start).
#[inline(always)]
pub fn utf_substr_range(bytes: &[u8], start_pos: i64, max_chars: i64, enc: Encoding) -> (u64, u64) {
if max_chars <= 0 || bytes.is_empty() {
return (0, 0);
}
let pos0: u64 = if start_pos <= 1 {
0
} else {
start_pos.wrapping_sub(1) as u64
};
let want: u64 = max_chars as u64;
if matches!(enc, Encoding::Single) {
if pos0 >= bytes.len() as u64 {
return (bytes.len() as u64, bytes.len() as u64);
}
let avail: u64 = (bytes.len() as u64).wrapping_sub(pos0);
return (pos0, pos0.wrapping_add((if want < avail {
want
} else {
avail
})));
}
utf_substr_range_utf8(bytes, pos0, want, enc)
}

pub(crate) fn kmp_build_lps(needle: &[u8]) -> Vec<u64> {
let m: u64 = needle.len() as u64;
let mut lps: Vec<u64> = vec![0; m as usize];
let mut len: u64 = 0;
let mut i: u64 = 1;
while i < m {
if needle[i as usize] == needle[len as usize] {
len += 1;
lps[i as usize] = len;
i += 1;
} else if len != 0 {
len = lps[(len - 1) as usize];
} else {
lps[i as usize] = 0;
i += 1;
}
}
lps
}

pub(crate) fn kmp_find_from(haystack: &[u8], from: u64, needle: &[u8]) -> Option<u64> {
let n: u64 = haystack.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 {
return Some(from);
}
if from > n || m > n - from {
return None;
}
let lps: Vec<u64> = kmp_build_lps(needle);
let mut i: u64 = from;
let mut j: u64 = 0;
while i < n {
if haystack[i as usize] == needle[j as usize] {
i += 1;
j += 1;
if j == m {
return Some(i - m);
}
} else if j != 0 {
j = lps[(j - 1) as usize];
} else {
i += 1;
}
}
None
}

/// Verifies `haystack[cand..cand + needle.len]` against `needle` under `budget` comparisons.
/// Returns `0` on mismatch, `1` on match, or `2` when comparison budget expired.
#[cold]
pub(crate) fn find_pair_verify_slow(haystack: &[u8], cand: u64, needle: &[u8], budget: &mut u64) -> u8 {
let m: u64 = needle.len() as u64;
let mut k: u64 = 0;
while k < m {
if haystack[cand.wrapping_add(k) as usize] != needle[k as usize] {
if *budget == 0 {
return 2;
}
*budget = (*budget).wrapping_sub(1);
return 0;
}
k = k.wrapping_add(1);
if *budget == 0 {
return 2;
}
*budget = (*budget).wrapping_sub(1);
}
1
}

#[inline(always)]
pub(crate) fn find_pair_check_mask(haystack: &[u8], base: u64, mask_in: u64, needle: &[u8], m: u64, p0: u64, p1: u64, budget: &mut u64) -> Option<Option<u64>> {
let mut mask: u64 = mask_in;
while mask != 0 {
let cand: u64 = base.wrapping_add(mask.trailing_zeros() as u64);
if m == 2 && p0 != p1 {
return Some(Some(cand));
}
if m == 3 && p0 != p1 {
let p2: u64 = 3u64.wrapping_sub(p0).wrapping_sub(p1);
if haystack[cand.wrapping_add(p2) as usize] == needle[p2 as usize] {
return Some(Some(cand));
}
} else if m == 4 {
if load_u32_le(haystack, cand) == load_u32_le(needle, 0) {
return Some(Some(cand));
}
} else if m > 4 && m <= 8 {
let t: u64 = m.wrapping_sub(4);
if load_u32_le(haystack, cand) == load_u32_le(needle, 0) && load_u32_le(haystack, cand.wrapping_add(t)) == load_u32_le(needle, t) {
return Some(Some(cand));
}
} else if m > 8 && m <= 16 {
let t: u64 = m.wrapping_sub(8);
if load_u64_le(haystack, cand) == load_u64_le(needle, 0) && load_u64_le(haystack, cand.wrapping_add(t)) == load_u64_le(needle, t) {
return Some(Some(cand));
}
} else {
let st: u8 = find_pair_verify_slow(haystack, cand, needle, budget);
if st == 1 {
return Some(Some(cand));
}
if st == 2 {
return Some(kmp_find_from(haystack, cand, needle));
}
}
mask = mask & mask.wrapping_sub(1);
}
None
}

/// Linear-time byte substring search starting at `from` using caller-cached pair offsets
/// `(p0, p1)` and bytes `(b0, b1)` (`needle[p0] == b0`, `needle[p1] == b1` when `needle.len >= 2`).
/// Uses `std.bytes.find_byte` for single-byte needles and a dual-byte SIMD pair-filter for longer
/// needles, switching to KMP after `2 * needle.len` interior comparisons so periodic inputs stay `O(N + M)`.
pub fn find_bytes_from_pair(haystack: &[u8], from: u64, needle: &[u8], p0: u64, p1: u64, b0: u8, b1: u8) -> Option<u64> {
let n: u64 = haystack.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 {
return if from <= n {
Some(from)
} else {
None
};
}
if from > n || m > n.wrapping_sub(from) || p0 >= m || p1 >= m {
return None;
}
if m == 1 {
let hit: u64 = rt::bytes::find_byte(haystack, from, n, b0);
return if hit < n {
Some(hit)
} else {
None
};
}
let last_start: u64 = n.wrapping_sub(m);
let scan_end: u64 = last_start.wrapping_add(1);
let mut pos: u64 = from;
let mut budget: u64 = m.wrapping_mul(2);
if scan_end.wrapping_sub(pos) >= 32 {
let vb0: U8x32 = U8x32::splat(b0);
let vb1: U8x32 = U8x32::splat(b1);
if scan_end >= 64 {
let lim64: u64 = scan_end.wrapping_sub(64);
let (from0__, from1__) = rt::starts(haystack, p0, p1);
while pos <= lim64 {
let round0__: &[u8; 64] = rt::round(from0__, pos, haystack, p0);
let round1__: &[u8; 64] = rt::round(from1__, pos, haystack, p1);
let m0: u32 = (U8x32::load(round0__, 0).eq(vb0) & U8x32::load(round1__, 0).eq(vb1)).bitmask();
let m1: u32 = (U8x32::load(round0__, 32).eq(vb0) & U8x32::load(round1__, 32).eq(vb1)).bitmask();
let mask: u64 = m0 as u64 | ((m1 as u64) << 32);
if mask != 0 {
if let Some(res) = find_pair_check_mask(haystack, pos, mask, needle, m, p0, p1, &mut budget) {
return res;
}
}
pos = pos.wrapping_add(64);
}
}
let lim32: u64 = scan_end.wrapping_sub(32);
if pos <= lim32 {
let mask: u64 = (U8x32::load(haystack, pos.wrapping_add(p0) as usize).eq(vb0) & U8x32::load(haystack, pos.wrapping_add(p1) as usize).eq(vb1)).bitmask() as u64;
if mask != 0 {
if let Some(res) = find_pair_check_mask(haystack, pos, mask, needle, m, p0, p1, &mut budget) {
return res;
}
}
pos = pos.wrapping_add(32);
}
if pos < scan_end {
let shift: u64 = pos.wrapping_sub(lim32);
let mask: u64 = ((U8x32::load(haystack, lim32.wrapping_add(p0) as usize).eq(vb0) & U8x32::load(haystack, lim32.wrapping_add(p1) as usize).eq(vb1)).bitmask() as u64).wrapping_shr(shift as u32);
if mask != 0 {
if let Some(res) = find_pair_check_mask(haystack, pos, mask, needle, m, p0, p1, &mut budget) {
return res;
}
}
}
return None;
}
if scan_end.wrapping_sub(pos) >= 16 {
let vb0: U8x16 = U8x16::splat(b0);
let vb1: U8x16 = U8x16::splat(b1);
let m0: u64 = (U8x16::load(haystack, pos.wrapping_add(p0) as usize).eq(vb0) & U8x16::load(haystack, pos.wrapping_add(p1) as usize).eq(vb1)).bitmask() as u64;
if m0 != 0 {
if let Some(res) = find_pair_check_mask(haystack, pos, m0, needle, m, p0, p1, &mut budget) {
return res;
}
}
pos = pos.wrapping_add(16);
if pos < scan_end {
let lim16: u64 = scan_end.wrapping_sub(16);
let shift: u64 = pos.wrapping_sub(lim16);
let m1: u64 = ((U8x16::load(haystack, lim16.wrapping_add(p0) as usize).eq(vb0) & U8x16::load(haystack, lim16.wrapping_add(p1) as usize).eq(vb1)).bitmask() as u64).wrapping_shr(shift as u32);
if m1 != 0 {
if let Some(res) = find_pair_check_mask(haystack, pos, m1, needle, m, p0, p1, &mut budget) {
return res;
}
}
}
return None;
}
while pos <= last_start {
if haystack[pos.wrapping_add(p0) as usize] == b0 && haystack[pos.wrapping_add(p1) as usize] == b1 {
if m == 2 && p0 != p1 {
return Some(pos);
}
let st: u8 = find_pair_verify_slow(haystack, pos, needle, &mut budget);
if st == 1 {
return Some(pos);
}
if st == 2 {
return kmp_find_from(haystack, pos, needle);
}
}
pos = pos.wrapping_add(1);
}
None
}

pub fn find_bytes_from(haystack: &[u8], from: u64, needle: &[u8]) -> Option<u64> {
let n: u64 = haystack.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 {
return if from <= n {
Some(from)
} else {
None
};
}
if from > n || m > n - from {
return None;
}
if m == 1 {
let hit: u64 = rt::bytes::find_byte(haystack, from, n, needle[0]);
return if hit < n {
Some(hit)
} else {
None
};
}
let (p0, p1) = rt::bytes::find_pair_offsets(needle);
find_bytes_from_pair(haystack, from, needle, p0, p1, needle[p0 as usize], needle[p1 as usize])
}

/// True worst-case `O(N + M)` byte substring search.
#[inline]
pub fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<u64> {
find_bytes_from(haystack, 0, needle)
}

/// Returns the offset of a trailing non-ASCII UTF-8 lead byte within the last 3 bytes of `needle`,
/// or `needle.len` if no match ending at `start + needle.len` can split a valid multi-byte scalar.
pub(crate) fn utf_trail_lead(needle: &[u8]) -> u64 {
let m: u64 = needle.len() as u64;
if m == 0 || needle[(m - 1) as usize] < 0x80 {
return m;
}
let lo: u64 = if m > 3 {
m - 3
} else {
0
};
let mut k: u64 = m - 1;
loop {
let b: u8 = needle[k as usize];
if (b & 0xc0) != 0x80 {
return if b < 0x80 {
m
} else {
k
};
}
if k == lo {
return m;
}
k -= 1;
}
}

/// Checks in O(1) that `hay[start..start + m]` does not end inside a valid multi-byte UTF-8 scalar.
#[inline]
pub(crate) fn utf_end_aligned(hay: &[u8], start: u64, m: u64, trail_lead: u64) -> bool {
let end: u64 = start + m;
if trail_lead >= m || end >= hay.len() as u64 || (hay[end as usize] & 0xc0) != 0x80 {
return true;
}
let step: u64 = match rt::bytes::utf8_step(hay, start + trail_lead) { Ok(v) => v, Err(Malformed { .. }) => return true, };
trail_lead + step <= m
}

/// Single-pass KMP search in UTF-8 mode that checks character-boundary alignment monotonically.
pub(crate) fn utf_kmp_index(hay: &[u8], needle: &[u8], enc: Encoding, init_byte: u64, init_char: u64, trail_lead: u64) -> u64 {
let n: u64 = hay.len() as u64;
let m: u64 = needle.len() as u64;
let lps: Vec<u64> = kmp_build_lps(needle);
let mut i: u64 = init_byte;
let mut j: u64 = 0;
let mut scan_byte: u64 = init_byte;
let mut scan_char: u64 = init_char;
while i < n {
if hay[i as usize] == needle[j as usize] {
i += 1;
j += 1;
if j == m {
let start: u64 = i - m;
while scan_byte < start {
scan_byte += decode_unit(hay, scan_byte, enc).byte_len;
scan_char += 1;
}
if scan_byte == start && utf_end_aligned(hay, start, m, trail_lead) {
return scan_char;
}
j = lps[(j - 1) as usize];
}
} else if j != 0 {
j = lps[(j - 1) as usize];
} else {
i += 1;
}
}
0
}

/// Single-byte helper for [[utf_index]] when `2 <= needle.len <= hay.len`.
pub(crate) fn utf_index_single_short(hay: &[u8], needle: &[u8]) -> u64 {
let m: u64 = needle.len() as u64;
if m == 2 || m == 3 {
let lim: u64 = (hay.len() as u64).wrapping_sub(m).wrapping_add(1);
let b0: u8 = needle[0];
let b1: u8 = needle[1];
let mut pos: u64 = 0;
while pos < lim {
let hit: u64 = rt::bytes::find_byte(hay, pos, lim, b0);
if hit >= lim {
return 0;
}
if hay[hit.wrapping_add(1) as usize] == b1 && (m == 2 || hay[hit.wrapping_add(2) as usize] == needle[2]) {
return hit.wrapping_add(1);
}
pos = hit.wrapping_add(1);
}
return 0;
}
match find_bytes(hay, needle) {
Some(pos) => pos.wrapping_add(1),
None => 0,
}
}

pub(crate) fn utf_index_utf8(hay: &[u8], needle: &[u8], enc: Encoding) -> u64 {
let first_hit: u64 = match find_bytes(hay, needle) {
Some(p) => p,
None => return 0,
};
let trail_lead: u64 = utf_trail_lead(needle);
let mut scan_byte: u64 = 0;
let mut scan_char: u64 = 1;
let mut search_from: u64 = 0;
let mut probes: u64 = 0;
while search_from <= hay.len() as u64 - needle.len() as u64 {
let hit: u64 = if probes == 0 {
probes = 1;
first_hit
} else {
if probes >= 4 {
return utf_kmp_index(hay, needle, enc, scan_byte, scan_char, trail_lead);
}
probes += 1;
match find_bytes_from(hay, search_from, needle) {
Some(p) => p,
None => return 0,
}
};
while scan_byte < hit {
if hay[scan_byte as usize] < 0x80 {
scan_byte += 1;
scan_char += 1;
} else {
scan_byte += decode_unit(hay, scan_byte, enc).byte_len;
scan_char += 1;
}
}
if scan_byte == hit {
if utf_end_aligned(hay, hit, needle.len() as u64, trail_lead) {
return scan_char;
}
search_from = hit + 1;
continue;
}
search_from = scan_byte;
}
0
}

/// AWK `index(hay, needle)`: 1-based character index, or `0` if absent.
/// Returns `1` when `needle` is empty (including `index("", "") == 1`).
/// Guaranteed linear-time `O(N + M)` under both `Encoding.Single` and `Encoding.Utf8`,
/// matching malformed UTF-8 bytes as isolated 1-byte units.
#[inline(always)]
pub fn utf_index(hay: &[u8], needle: &[u8], enc: Encoding) -> u64 {
let m: u64 = needle.len() as u64;
if m == 0 {
return 1;
}
if m > hay.len() as u64 {
return 0;
}
if matches!(enc, Encoding::Single) {
if m == 1 {
let hit: u64 = rt::bytes::find_byte(hay, 0, hay.len() as u64, needle[0]);
return if hit < hay.len() as u64 {
hit + 1
} else {
0
};
}
return utf_index_single_short(hay, needle);
}
utf_index_utf8(hay, needle, enc)
}

#[inline]
pub fn unicode_to_lower(cp: u32) -> u32 {
if cp < 0xd800 || (cp > 0xdfff && cp <= 0x10ffff) {
rt::text::lower_char(rt::text::Char(cp))
} else {
cp
}
}

#[inline]
pub fn unicode_to_upper(cp: u32) -> u32 {
if cp < 0xd800 || (cp > 0xdfff && cp <= 0x10ffff) {
rt::text::upper_char(rt::text::Char(cp))
} else {
cp
}
}

/// Maps ASCII letters in `dst` in place (`to_upper == false` -> `A..=Z` to `a..=z`, else `a..=z` to `A..=Z`).
#[inline(always)]
pub fn utf_ascii_case_inplace(dst: &mut [u8], to_upper: bool) {
let n: u64 = dst.len() as u64;
let lo: u8 = if to_upper {
97
} else {
65
};
let hi: u8 = lo.wrapping_add(25);
if n >= 32 {
let lim: u64 = n.wrapping_sub(32);
let mut at: u64 = 0;
let vlo: U8x32 = U8x32::splat(lo);
while at <= lim {
let v: U8x32 = U8x32::load(dst, at as usize);
(v ^ (v - vlo).le(U8x32::splat(25u8)).select_u8(32, 0)).store(dst, at as usize);
at = at.wrapping_add(32);
}
if at < n {
let v: U8x32 = U8x32::load(dst, lim as usize);
(v ^ (v - vlo).le(U8x32::splat(25u8)).select_u8(32, 0)).store(dst, lim as usize);
}
} else if n >= 16 {
let lim: u64 = n.wrapping_sub(16);
let vlo: U8x16 = U8x16::splat(lo);
let a: U8x16 = U8x16::load(dst, 0);
(a ^ (a - vlo).le(U8x16::splat(25u8)).select_u8(32, 0)).store(dst, 0);
if lim > 0 {
let b: U8x16 = U8x16::load(dst, lim as usize);
(b ^ (b - vlo).le(U8x16::splat(25u8)).select_u8(32, 0)).store(dst, lim as usize);
}
} else {
let mut i: u64 = 0;
while i < n {
let c: u8 = dst[i as usize];
if c >= lo && c <= hi {
dst[i as usize] = c ^ 32;
}
i = i.wrapping_add(1);
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LetterCase {
Lower,
Upper,
}

pub(crate) fn map_case_into(src: &[u8], enc: Encoding, target: LetterCase, out: &mut Bytes) {
let n = src.len() as u64;
out.clear();
if n == 0 {
return;
}
if matches!(enc, Encoding::Single) || rt::bytes::is_ascii(src) {
rt::push_bytes(out, src);
let dst = &mut out[..n as usize];
utf_ascii_case_inplace(dst, matches!(target, LetterCase::Upper));
return;
}
bytes_reserve(out, n);
let (lo, hi): (u8, u8) = match target {
LetterCase::Lower => (b'A', b'Z'),
LetterCase::Upper => (b'a', b'z'),
};
let mut at: u64 = 0;
let mut run: u64 = 0;
while at < n {
let c = src[at as usize];
if c < 0x80 {
if c >= lo && c <= hi {
if at > run {
rt::push_bytes(out, &src[run as usize..at as usize]);
}
rt::push_byte(out, c ^ 32);
at += 1;
run = at;
} else {
at += 1;
}
} else {
if at > run {
rt::push_bytes(out, &src[run as usize..at as usize]);
}
let u = decode_unit(src, at, enc);
if u.valid {
let mapped = match target {
LetterCase::Lower => unicode_to_lower(u.cp),
LetterCase::Upper => unicode_to_upper(u.cp),
};
let _ = rt::bytes::bytes_::push_scalar(out, mapped);
} else {
rt::push_byte(out, c);
}
at += u.byte_len;
run = at;
}
}
if run < n {
rt::push_bytes(out, &src[run as usize..n as usize]);
}
}

pub fn utf_tolower_into(src: &[u8], enc: Encoding, out: &mut Bytes) {
map_case_into(src, enc, LetterCase::Lower, out);
}

pub fn utf_toupper_into(src: &[u8], enc: Encoding, out: &mut Bytes) {
map_case_into(src, enc, LetterCase::Upper, out);
}

#[inline]
pub fn hex_val(b: u8) -> u32 {
if b >= b'0' && b <= b'9' {
return (b - b'0') as u32;
}
let lo: u8 = b | 32;
if lo >= b'a' && lo <= b'f' {
return (lo - b'a' + 10) as u32;
}
255
}

/// Unescapes AWK string / `-v` / `var=val` escape sequences into raw bytes.
pub fn unescape_awk_bytes(src: &[u8], keep_unknown_backslash: bool) -> Bytes {
let first_bs: u64 = rt::bytes::find_byte(src, 0, src.len() as u64, b'\\');
if first_bs >= src.len() as u64 {
let mut out: Bytes = Bytes::with_capacity(src.len());
rt::push_bytes(&mut out, src);
return out;
}
let mut out: Bytes = Bytes::with_capacity(src.len());
rt::push_bytes(&mut out, &src[..first_bs as usize]);
let mut i: u64 = first_bs;
while i < src.len() as u64 {
let b: u8 = src[i as usize];
if b != b'\\' {
rt::push_byte(&mut out, b);
i += 1;
continue;
}
if i + 1 >= src.len() as u64 {
rt::push_byte(&mut out, b'\\');
break;
}
let c: u8 = src[(i + 1) as usize];
i += 2;
if c == b'a' {
rt::push_byte(&mut out, 7);
} else if c == b'b' {
rt::push_byte(&mut out, 8);
} else if c == b'f' {
rt::push_byte(&mut out, 12);
} else if c == b'n' {
rt::push_byte(&mut out, b'\n');
} else if c == b'r' {
rt::push_byte(&mut out, b'\r');
} else if c == b't' {
rt::push_byte(&mut out, b'\t');
} else if c == b'v' {
rt::push_byte(&mut out, 11);
} else if c == b'\\' {
rt::push_byte(&mut out, b'\\');
} else if c == b'"' {
rt::push_byte(&mut out, b'"');
} else if c == b'/' {
rt::push_byte(&mut out, b'/');
} else if c >= b'0' && c <= b'7' {
let mut oct: u32 = (c - b'0') as u32;
let mut digits: u64 = 1;
while digits < 3 && i < src.len() as u64 && src[i as usize] >= b'0' && src[i as usize] <= b'7' {
oct = (oct << 3) | (src[i as usize] - b'0') as u32;
i += 1;
digits += 1;
}
rt::push_byte(&mut out, (oct & 0xff) as u8);
} else if c == b'x' {
if i < src.len() as u64 && hex_val(src[i as usize]) < 16 {
let mut hx: u32 = hex_val(src[i as usize]);
i += 1;
if i < src.len() as u64 && hex_val(src[i as usize]) < 16 {
hx = (hx << 4) | hex_val(src[i as usize]);
i += 1;
}
rt::push_byte(&mut out, (hx & 0xff) as u8);
} else {
rt::push_byte(&mut out, b'x');
}
} else if c == b'u' {
if i < src.len() as u64 && hex_val(src[i as usize]) < 16 {
let mut ux: u32 = 0;
let mut digits: u64 = 0;
while digits < 8 && i < src.len() as u64 && hex_val(src[i as usize]) < 16 {
ux = (ux << 4) | hex_val(src[i as usize]);
i += 1;
digits += 1;
}
let _ = rt::bytes::bytes_::push_scalar(&mut out, ux);
} else {
rt::push_byte(&mut out, b'u');
}
} else {
if keep_unknown_backslash {
rt::push_byte(&mut out, b'\\');
}
rt::push_byte(&mut out, c);
}
}
out
}
