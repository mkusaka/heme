//! `pkg/regex/teddy.blood`.
use crate::*;

pub(crate) const TEDDY_MIN_LITERALS: u64 = 2;

pub(crate) const TEDDY_MAX_LITERALS: u64 = 64;

pub(crate) const TEDDY_MAX_AST_LIT_LEN: u64 = 64;

pub(crate) const TEDDY_MAX_REPEAT_UNROLL: u64 = 8;

/// Tie-breaking semantics when multiple literals match at the same earliest start offset.
#[derive(Clone, Copy, Debug)]
pub enum MatchKind {
/// Return the matching pattern with the smallest 0-based index (standard NFA / `bgrep` / `Pike`).
LeftmostFirst,
/// Return the longest matching pattern, breaking ties by smallest 0-based index (`Matcher`).
LeftmostLongest,
}

/// One multi-literal match: 0-based `pattern` index plus half-open byte span `[lo, hi)`.
#[derive(Clone, Copy, Debug)]
pub struct MultiMatch {
pub pattern: u64,
pub lo: u64,
pub hi: u64,
}

/// Nybble-mask `std.simd.u8x32.swizzle` / `u8x16.swizzle` lookup tables stored directly inside
/// `Teddy` (borrowed in place on every scan call with zero enum-payload copy):
/// - 8-bucket Slim (`2..=8` literals): bank A (`lo0a..hi2a`, `c0..c2`, `two_byte`, `has_c2`).
/// - 16-bucket dual-bank Fat (`9..=64` literals): bank A (`0..7`) + bank B (`8..15`) across
///   columns `c0..c3` (`lo0a..hi3b`, `two_byte`, `has_c2`, `inline_c2`, `has_c3`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TeddyTables {
pub(crate) c0: u64,
pub(crate) c1: u64,
pub(crate) c2: u64,
pub(crate) c3: u64,
pub(crate) two_byte: bool,
pub(crate) has_c2: bool,
pub(crate) inline_c2: bool,
pub(crate) has_c3: bool,
pub(crate) lo0a: [u8; 32],
pub(crate) hi0a: [u8; 32],
pub(crate) lo1a: [u8; 32],
pub(crate) hi1a: [u8; 32],
pub(crate) lo2a: [u8; 32],
pub(crate) hi2a: [u8; 32],
pub(crate) lo0b: [u8; 32],
pub(crate) hi0b: [u8; 32],
pub(crate) lo1b: [u8; 32],
pub(crate) hi1b: [u8; 32],
pub(crate) lo2b: [u8; 32],
pub(crate) hi2b: [u8; 32],
pub(crate) lo3a: [u8; 32],
pub(crate) hi3a: [u8; 32],
pub(crate) lo3b: [u8; 32],
pub(crate) hi3b: [u8; 32],
}

/// Compiled portable SIMD multi-literal matcher (`2..=64` non-empty byte literals).
/// Uses 8-bucket Slim tables for `2..=8` literals and 16-bucket dual-bank Fat tables for `9..=64`
/// literals, backed by a flat byte slab and first-byte CSR verification table.
#[derive(Clone, Debug)]
pub struct Teddy {
pub(crate) tbl: TeddyTables,
pub(crate) fat: bool,
pub(crate) fold: bool,
pub(crate) count: u64,
pub(crate) min_len: u64,
pub(crate) blob: Vec<u8>,
pub(crate) off: Vec<u32>,
pub(crate) len: Vec<u32>,
pub(crate) first_off: [u32; 257],
pub(crate) first_idx: Vec<u32>,
pub(crate) first_mask: [u8; 256],
}

/// Whether appending `needle_len` bytes at `cur` stays non-empty and within `u32` bounds.
pub(crate) fn teddy_fits_u32(cur: u64, needle_len: u64) -> bool {
let max_u32: u64 = u32::MAX as u64;
needle_len > 0 && needle_len <= max_u32 && cur <= max_u32 - needle_len
}

/// Validate one non-empty needle against the `u32` slab cap and append its bytes.
pub(crate) fn teddy_push_needle(s: &[u8], ascii_case_insensitive: bool, blob: &mut Vec<u8>, off: &mut Vec<u32>, len: &mut Vec<u32>, min_len: &mut u64) -> bool {
let cur: u64 = blob.len() as u64;
if !teddy_fits_u32(cur, s.len() as u64) {
return false;
}
if (s.len() as u64) < *min_len {
*min_len = s.len() as u64;
}
off.push(cur as u32);
len.push(s.len() as u64 as u32);
for k in 0..s.len() as u64 {
blob.push(if ascii_case_insensitive {
s[k as usize].to_ascii_lowercase()
} else {
s[k as usize]
});
}
true
}

impl Teddy {
/// Build a `Teddy` multi-literal matcher from `2..=64` non-empty UTF-8 strings.
/// Returns `None` if `needles.len` is outside `2..=64`, any needle is empty, or total bytes exceed `u32.MAX`.
pub fn from_strs(needles: &[Str], ascii_case_insensitive: bool) -> Option<Teddy> {
let n: u64 = needles.len() as u64;
if n < TEDDY_MIN_LITERALS || n > TEDDY_MAX_LITERALS {
return None;
}
let mut blob: Vec<u8> = Vec::new();
let mut off: Vec<u32> = Vec::new();
let mut len: Vec<u32> = Vec::new();
let mut min_len: u64 = u64::MAX;
for i in 0..n {
if !teddy_push_needle(needles[i as usize].as_bytes(), ascii_case_insensitive, &mut blob, &mut off, &mut len, &mut min_len) {
return None;
}
}
teddy_build_flat(n, min_len, ascii_case_insensitive, blob, off, len)
}
}

impl Teddy {
/// Build a `Teddy` multi-literal matcher from `2..=64` non-empty raw byte buffers (`0x00..0xFF`).
pub fn from_bytes(needles: &[Bytes], ascii_case_insensitive: bool) -> Option<Teddy> {
let n: u64 = needles.len() as u64;
if n < TEDDY_MIN_LITERALS || n > TEDDY_MAX_LITERALS {
return None;
}
let mut blob: Vec<u8> = Vec::new();
let mut off: Vec<u32> = Vec::new();
let mut len: Vec<u32> = Vec::new();
let mut min_len: u64 = u64::MAX;
for i in 0..n {
if !teddy_push_needle(&needles[i as usize], ascii_case_insensitive, &mut blob, &mut off, &mut len, &mut min_len) {
return None;
}
}
teddy_build_flat(n, min_len, ascii_case_insensitive, blob, off, len)
}
}

impl Teddy {
/// Build a `Teddy` multi-literal matcher from `2..=64` non-empty byte vectors (matches `bgrep`).
pub fn from_vecs(needles: &Vec<Vec<u8>>, ascii_case_insensitive: bool) -> Option<Teddy> {
let n: u64 = needles.len() as u64;
if n < TEDDY_MIN_LITERALS || n > TEDDY_MAX_LITERALS {
return None;
}
let mut blob: Vec<u8> = Vec::new();
let mut off: Vec<u32> = Vec::new();
let mut len: Vec<u32> = Vec::new();
let mut min_len: u64 = u64::MAX;
for i in 0..n {
if !teddy_push_needle(&needles[i as usize], ascii_case_insensitive, &mut blob, &mut off, &mut len, &mut min_len) {
return None;
}
}
teddy_build_flat(n, min_len, ascii_case_insensitive, blob, off, len)
}
}

impl Teddy {
/// Number of literals stored in `t` (`2..=64`).
pub fn len(&self) -> u64 {
self.count
}
}

impl Teddy {
/// Minimum literal byte length (`>= 1`).
pub fn min_len(&self) -> u64 {
self.min_len
}
}

impl Teddy {
/// Whether `t` uses 16-bucket dual-bank `FatTeddy` (`true` for `9..=64` literals) vs `SlimTeddy`.
pub fn is_fat(&self) -> bool {
self.fat
}
}

impl Teddy {
/// Whether `t` matches ASCII letters case-insensitively.
pub fn is_folded(&self) -> bool {
self.fold
}
}

impl Teddy {
/// Whether any literal in `t` equals the entire `haystack`.
pub fn matches_whole(&self, haystack: &[u8]) -> bool {
if (haystack.len() as u64) < self.min_len {
return false;
}
let b0: u64 = haystack[0] as u64;
let lo_i: u64 = self.first_off[b0 as usize] as u64;
let hi_i: u64 = self.first_off[b0.wrapping_add(1) as usize] as u64;
if lo_i >= hi_i {
return false;
}
let blob = &self.blob[..self.blob.len()];
let offs = &self.off[..self.off.len()];
let lens = &self.len[..self.len.len()];
let idxs = &self.first_idx[..self.first_idx.len()];
let mut j: u64 = lo_i;
while j < hi_i {
let pat: u64 = idxs[j as usize] as u64;
let nlen: u64 = lens[pat as usize] as u64;
if nlen == haystack.len() as u64 && teddy_eq_at(haystack, 0, blob, offs[pat as usize] as u64, nlen, self.fold) {
return true;
}
j = j.wrapping_add(1);
}
false
}
}

impl Teddy {
/// Whether any literal in `t` appears anywhere in `haystack`.
pub fn is_match(&self, haystack: &[u8]) -> bool {
matches!(teddy_scan(self, haystack, 0, false), Some(_))
}
}

impl Teddy {
/// Earliest leftmost-first match in `haystack`.
pub fn find(&self, haystack: &[u8]) -> Option<MultiMatch> {
teddy_scan(self, haystack, 0, false)
}
}

impl Teddy {
/// Earliest leftmost-first match in `haystack` starting at or after byte `from`.
pub fn find_at(&self, haystack: &[u8], from: u64) -> Option<MultiMatch> {
teddy_scan(self, haystack, from, false)
}
}

impl Teddy {
/// Earliest leftmost-longest match in `haystack` starting at or after byte `from`.
pub fn find_longest_at(&self, haystack: &[u8], from: u64) -> Option<MultiMatch> {
teddy_scan(self, haystack, from, true)
}
}

impl Teddy {
/// Earliest match in `haystack` starting at or after byte `from` using `kind` tie-breaking.
pub fn find_with_kind(&self, haystack: &[u8], from: u64, kind: MatchKind) -> Option<MultiMatch> {
let longest: bool = matches!(kind, MatchKind::LeftmostLongest);
teddy_scan(self, haystack, from, longest)
}
}

impl Teddy {
/// Earliest byte offset `>= from` in `haystack` where any literal in `t` starts, or `haystack.len`.
pub fn find_candidate_at(&self, haystack: &[u8], from: u64) -> u64 {
match teddy_scan(self, haystack, from, false) {
Some(mm) => mm.lo,
None => haystack.len() as u64,
}
}
}

impl Teddy {
/// Every non-overlapping leftmost-first match of `t` in `haystack`, in order.
pub fn find_all(&self, haystack: &[u8]) -> Vec<MultiMatch> {
let mut out: Vec<MultiMatch> = Vec::new();
let mut at: u64 = 0;
while at < haystack.len() as u64 {
match teddy_scan(self, haystack, at, false) {
Some(mm) => {
out.push(mm);
at = mm.hi;
},
None => break,
}
}
out
}
}

impl Teddy {
/// Every non-overlapping leftmost-longest match of `t` in `haystack`, in order.
pub fn find_all_longest(&self, haystack: &[u8]) -> Vec<MultiMatch> {
let mut out: Vec<MultiMatch> = Vec::new();
let mut at: u64 = 0;
while at < haystack.len() as u64 {
match teddy_scan(self, haystack, at, true) {
Some(mm) => {
out.push(mm);
at = mm.hi;
},
None => break,
}
}
out
}
}
