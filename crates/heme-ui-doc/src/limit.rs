//! `pkg/ui_doc/limit.blood`.
use crate::*;

/// Unit counted by `LengthLimit`. All cuts still land on extended grapheme cluster boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
Bytes,
Utf16,
Graphemes,
}
rt::shown_piece!(Unit);
impl std::fmt::Display for Unit {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Unit::Bytes => f.write_str("Unit.Bytes"),
Unit::Utf16 => f.write_str("Unit.Utf16"),
Unit::Graphemes => f.write_str("Unit.Graphemes"),
}
}
}

/// Upper bound on text length in `unit`, always truncating at whole UAX #29 grapheme boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LengthLimit {
pub unit: Unit,
pub max: u64,
}
rt::shown_piece!(LengthLimit);
impl std::fmt::Display for LengthLimit {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LengthLimit {{ unit: {}, max: {} }}", self.unit, self.max)
}
}

/// Number of standalone 1-byte ASCII clusters in `bytes[from..to]` (at most `rem`) that can be
/// skipped safely under UAX #29. Stops at CR (so CRLF stays whole) and holds back one trailing
/// byte before any byte `>= 0x80` so combining marks, ZWJ, and spacing marks stay attached.
#[inline]
pub(crate) fn ascii_cluster_take(bytes: &[u8], from: u64, to: u64, rem: u64) -> u64 {
let scan_to = if to.wrapping_sub(from) > rem {
from.wrapping_add(rem).wrapping_add(1)
} else {
to
};
let mut j: u64 = from;
if scan_to.wrapping_sub(j) >= 32 {
let cr = U8x32::splat(0x0d);
let high = U8x32::splat(0x80);
let lim = scan_to.wrapping_sub(32);
while j <= lim {
let v = U8x32::load(bytes, j as usize);
let bad = (v.ge(high) | v.eq(cr)).bitmask();
if bad != 0 {
j = j.wrapping_add((bad as u64).trailing_zeros() as u64);
let safe = if j > from && bytes[j as usize] >= 0x80 {
j.wrapping_sub(1)
} else {
j
};
return safe.wrapping_sub(from).min(rem);
}
j = j.wrapping_add(32);
}
}
while j < scan_to && bytes[j as usize] < 0x80 && bytes[j as usize] != 0x0d {
j = j.wrapping_add(1);
}
let safe = if j > from && j < to && bytes[j as usize] >= 0x80 {
j.wrapping_sub(1)
} else {
j
};
safe.wrapping_sub(from).min(rem)
}

/// UTF-16 code-unit length of valid UTF-8 `bytes[from..to]` (`from <= to <= bytes.len()`, both on
/// scalar boundaries), stopping early once the count reaches `cap`. Exact when `< cap`, else
/// `>= cap` (always `<= to - from`).
#[inline]
pub(crate) fn utf16_len_capped(bytes: &[u8], from: u64, to: u64, cap: u64) -> u64 {
let mut units: u64 = 0;
let mut i: u64 = from;
if to.wrapping_sub(i) >= 32 {
let mask = U8x32::splat(0xc0);
let cont_tag = U8x32::splat(0x80);
let four_tag = U8x32::splat(0xf0);
let lim = to.wrapping_sub(32);
while i <= lim && units < cap {
let v = U8x32::load(bytes, i as usize);
let cont = ((v & mask).eq(cont_tag).bitmask() as u64).count_ones() as u64;
let four = (v.ge(four_tag).bitmask() as u64).count_ones() as u64;
units = units.wrapping_add(32u64.wrapping_sub(cont).wrapping_add(four));
i = i.wrapping_add(32);
}
}
if units < cap {
for j in i..to {
let b = bytes[j as usize];
if (b & 0xc0) != 0x80 {
units = units.wrapping_add(if b >= 0xf0 {
2
} else {
1
});
}
}
}
units
}

/// Standalone grapheme count of grapheme-aligned `text[from..to]`, stopping at `cap` on long spans.
pub(crate) fn grapheme_count_capped(text: &str, from: u64, to: u64, cap: u64) -> u64 {
if to - from <= cap || to - from < 64 {
return rt::text::grapheme_count(&text[from as usize..to as usize]);
}
let bytes = text.as_bytes();
let slice = &bytes[..to as usize];
let mut i: u64 = from;
let mut count: u64 = 0;
while i < to && count < cap {
if bytes[i as usize] < 0x80 && bytes[i as usize] != 0x0d {
let take = ascii_cluster_take(bytes, i, to, cap - count);
i += take;
count += take;
if count >= cap || i >= to {
break;
}
}
i = rt::text::next_grapheme_bytes(slice, i);
count += 1;
}
count
}

/// Measures grapheme-aligned `text[from..to]` in `unit`, stopping once the count reaches `cap`.
pub(crate) fn measure_capped(text: &str, from: u64, to: u64, unit: Unit, cap: u64) -> u64 {
if cap == 0 || from >= to {
return 0;
}
match unit {
Unit::Bytes => (to - from).min(cap),
Unit::Utf16 => utf16_len_capped(text.as_bytes(), from, to, cap),
Unit::Graphemes => grapheme_count_capped(text, from, to, cap),
}
}

impl LengthLimit {
/// Length of `text` in `limit.unit`.
pub fn measure(self, text: &str) -> u64 {
measure_capped(text, 0, text.len() as u64, self.unit, u64::MAX)
}
}

impl LengthLimit {
/// Whether `text` fits within `limit.max` in `limit.unit`.
pub fn fits(self, text: &str) -> bool {
let n: u64 = text.len() as u64;
if n <= self.max {
return true;
}
if matches!(self.unit, Unit::Bytes) {
return false;
}
// `n > limit.max` implies `limit.max < std.u64.MAX`, so `limit.max + 1` cannot overflow.
measure_capped(text, 0, n, self.unit, self.max + 1) <= self.max
}
}

impl LengthLimit {
/// Largest grapheme-boundary byte offset `end <= text.len()` such that `text[0..end]` measures
/// at most `limit.max` in `limit.unit`. A cluster that does not fit whole is excluded.
pub fn fit_prefix(self, text: &str) -> u64 {
let n: u64 = text.len() as u64;
if self.max == 0 || n == 0 {
return 0;
}
// Bytes, UTF-16 code units, and grapheme clusters are each bounded above by UTF-8 byte length.
if n <= self.max {
return n;
}
if matches!(self.unit, Unit::Bytes) {
return snap(text, self.max, Edge::Before);
}
let bytes = text.as_bytes();
let mut i: u64 = 0;
let mut used: u64 = 0;
while i < n && used < self.max {
if bytes[i as usize] < 0x80 && bytes[i as usize] != 0x0d {
let take = ascii_cluster_take(bytes, i, n, self.max - used);
i += take;
used += take;
if used >= self.max || i >= n {
break;
}
}
let next: u64 = rt::text::next_grapheme(text, i);
let rem: u64 = self.max - used;
let w = if matches!(self.unit, Unit::Utf16) {
utf16_len_capped(bytes, i, next, rem + 1)
} else {
1
};
if w > rem {
break;
}
used += w;
i = next;
}
i
}
}

impl LengthLimit {
/// Grapheme-boundary byte offset of `insert` that fits when replacing `selection` in `base`.
/// `selection` endpoints are clamped to `base.len()`, then snapped like `Document.apply` (which
/// rejects out-of-bounds selections): collapsed down with `.Before`, non-empty outward with
/// `.Before`/`.After`. Prefix `base[0..lo]` and suffix `base[hi..]` are measured separately;
/// returns `0` when their sum already meets or exceeds `limit.max`, so deleting from an over-limit
/// value stays allowed. Under `.Graphemes`, prefix, suffix, and `insert` are budgeted
/// conservatively by standalone clusters (not welded across seams) so combining marks cannot grow
/// a full buffer without bound while keeping the spliced result within `limit.max` whenever the
/// summed prefix and suffix fit.
pub fn fit_replace(self, base: &str, selection: Selection, insert: &str) -> u64 {
if self.max == 0 || insert.is_empty() {
return 0;
}
let n: u64 = base.len() as u64;
let lo0: u64 = selection.start().min(n);
let hi0: u64 = selection.end().min(n);
// Outward snapping only shrinks kept bytes, so the unsnapped byte count is a safe upper bound.
let kept_upper: u64 = lo0 + (n - hi0);
if kept_upper <= self.max && (insert.len() as u64) <= self.max - kept_upper {
return insert.len() as u64;
}
let lo: u64 = snap(base, lo0, Edge::Before);
let hi: u64 = if hi0 == lo0 {
lo
} else {
snap(base, hi0, Edge::After)
};
let kept_bytes: u64 = lo + (n - hi);
if kept_bytes <= self.max && (insert.len() as u64) <= self.max - kept_bytes {
return insert.len() as u64;
}
let prefix: u64 = measure_capped(base, 0, lo, self.unit, self.max);
if prefix >= self.max {
return 0;
}
let suffix: u64 = measure_capped(base, hi, n, self.unit, self.max - prefix);
if suffix >= self.max - prefix {
return 0;
}
(LengthLimit { unit: self.unit, max: self.max - prefix - suffix }).fit_prefix(insert)
}
}
