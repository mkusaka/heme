//! `apps/bdu/fmt.blood`.
use crate::*;

#[derive(Debug)]
pub struct BadSize {
pub text: Str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threshold {
Min(u64),
Max(u64),
}
rt::shown_piece!(Threshold);
impl std::fmt::Display for Threshold {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Threshold::Min(v0) => write!(f, "Threshold.Min {{ bytes: {} }}", v0),
Threshold::Max(v0) => write!(f, "Threshold.Max {{ bytes: {} }}", v0),
}
}
}

#[inline]
pub fn add_sat(a: u64, b: u64) -> u64 {
if u64::MAX - a < b {
u64::MAX
} else {
a + b
}
}

#[inline]
pub fn scale_ratio(part: u64, total: u64, scale: u64, round: bool) -> u64 {
if total == 0 || scale == 0 {
return 0;
}
let lim: u64 = (u64::MAX / 2) / scale;
let mut p: u64 = part;
let mut t: u64 = total;
while p > lim || t > u64::MAX / 2 {
p >>= 1u64;
t = if t > 1 {
t >> 1u64
} else {
1
};
}
(p * scale + (if round {
t / 2
} else {
0
})) / t
}

pub fn clamp_utf8_prefix(raw: &[u8], max_len: u64) -> u64 {
if (raw.len() as u64) <= max_len {
return raw.len() as u64;
}
let mut k: u64 = max_len;
while k > 0 && (raw[k as usize] & 0xC0) == 0x80 {
k -= 1;
}
k
}

#[inline(always)]
pub(crate) fn is_ascii_printable(raw: &[u8]) -> bool {
for i in 0..raw.len() as u64 {
let b: u8 = raw[i as usize];
if b < 32 || b >= 127 {
return false;
}
}
true
}

pub(crate) fn push_utf8_sanitized(raw: &[u8], max_bytes: u64, escape_ctrl: bool, out: &mut Bytes) -> u64 {
let start: u64 = out.len() as u64;
if is_ascii_printable(raw) {
let take: u64 = if (raw.len() as u64) <= max_bytes {
raw.len() as u64
} else {
max_bytes
};
rt::push_bytes(out, &raw[..take as usize]);
return take;
}
if rt::bytes::is_valid_utf8(raw) && (!escape_ctrl || !has_ctrl_bytes(raw)) {
let take: u64 = clamp_utf8_prefix(raw, max_bytes);
rt::push_bytes(out, &raw[..take as usize]);
return take;
}
let mut i: u64 = 0;
while i < raw.len() as u64 {
let avail: u64 = max_bytes - (out.len() as u64 - start);
let b: u8 = raw[i as usize];
if escape_ctrl && (b < b' ' || b == 127) {
if !push_ctrl_esc(out, b, avail) {
break;
}
i += 1;
continue;
}
let step: u64 = match rt::bytes::utf8_step(raw, i) { Ok(v) => v, Err(Malformed { .. }) => 0, };
if escape_ctrl && step == 2 && is_c1_pair(b, raw[(i + 1) as usize]) {
if !push_ctrl_esc(out, raw[(i + 1) as usize], avail) {
break;
}
i += 2;
} else if step > 0 {
if step > avail {
break;
}
rt::push_bytes(out, &raw[i as usize..(i + step) as usize]);
i += step;
} else {
if avail < 3 {
break;
}
rt::push_byte(out, 0xEF);
rt::push_byte(out, 0xBF);
rt::push_byte(out, 0xBD);
i += 1;
}
}
out.len() as u64 - start
}

pub fn push_sanitized_utf8(raw: &[u8], max_bytes: u64, out: &mut Bytes) -> u64 {
push_utf8_sanitized(raw, max_bytes, false, out)
}

pub fn bytes_to_str_lossy(b: &Bytes, from: u64, to: u64) -> Str {
if to <= from {
return Str::new();
}
rt::text::from_utf8_lossy(&b[from as usize..to as usize])
}

#[inline]
pub(crate) fn is_c1_pair(b0: u8, b1: u8) -> bool {
b0 == 0xC2 && b1 >= 0x80 && b1 <= 0x9F
}

pub(crate) fn has_ctrl_bytes(raw: &[u8]) -> bool {
for i in 0..raw.len() as u64 {
let b: u8 = raw[i as usize];
if b < b' ' || b == 127 || (i + 1 < raw.len() as u64 && is_c1_pair(b, raw[(i + 1) as usize])) {
return true;
}
}
false
}

pub(crate) fn push_ctrl_esc(out: &mut Bytes, b: u8, avail: u64) -> bool {
let sc: u8 = if b == b'\n' {
110
} else if b == b'\r' {
114
} else if b == b'\t' {
116
} else {
0
};
if sc != 0 {
if avail < 2 {
return false;
}
rt::push_byte(out, 92);
rt::push_byte(out, sc);
return true;
}
if avail < 4 {
return false;
}
rt::push_byte(out, 92);
rt::push_byte(out, 120);
rt::push_byte(out, rt::enc::hex_digit_lower((b >> 4u8) as u64));
rt::push_byte(out, rt::enc::hex_digit_lower((b & 15) as u64));
true
}

pub fn push_human_sanitized(raw: &[u8], max_bytes: u64, out: &mut Bytes) {
let _ = push_utf8_sanitized(raw, max_bytes, true, out);
}

pub fn push_human_str(s: &str, out: &mut Bytes) {
let mut tmp: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut tmp, s.as_bytes());
push_human_sanitized(&tmp, u64::MAX, out);
}

pub fn human_sanitize_str(s: &str) -> Str {
let mut out: Bytes = Bytes::with_capacity(s.len());
push_human_str(s, &mut out);
bytes_to_str_lossy(&out, 0, out.len() as u64)
}

pub fn push_json_bytes(out: &mut Bytes, raw: &[u8]) {
if rt::bytes::is_valid_utf8(raw) {
rt::json::push_str_bytes(out, raw);
return;
}
let mut tmp: Bytes = Bytes::with_capacity(raw.len() + 8);
let _ = push_sanitized_utf8(raw, u64::MAX, &mut tmp);
rt::json::push_str_bytes(out, &tmp);
}

/// An entry's name inside the `ncdu` export: the exact bytes the filesystem holds, the way
/// `ncdu 2.9.2` writes them (a name the filesystem accepted is not the exporter's to rewrite).
/// Only JSON syntax is escaped — `"`, `\`, and `0x00..0x1f` as `\u00XX` — while `0x80..0xff`
/// go out raw; valid UTF-8 is written exactly as [[push_json_bytes]] writes it, so every export
/// that was valid before is byte-for-byte unchanged.
pub fn push_json_raw_bytes(out: &mut Bytes, raw: &[u8]) {
if rt::bytes::is_valid_utf8(raw) {
rt::json::push_str_bytes(out, raw);
return;
}
bytes_reserve(out, raw.len() as u64 + 2);
rt::push_byte(out, 34);
for i in 0..raw.len() as u64 {
let b: u8 = raw[i as usize];
if b == b'"' || b == b'\\' {
rt::push_byte(out, 92);
rt::push_byte(out, b);
} else if b < b' ' {
rt::push_byte(out, 92);
rt::push_byte(out, 117);
rt::push_byte(out, 48);
rt::push_byte(out, 48);
rt::push_byte(out, rt::enc::hex_digit_lower((b >> 4u8) as u64));
rt::push_byte(out, rt::enc::hex_digit_lower((b & 15) as u64));
} else {
rt::push_byte(out, b);
}
}
rt::push_byte(out, 34);
}

/// A quoted lowercase-hex string of `raw`, the shape `--json`'s `"name_raw_hex"` /
/// `"path_raw_hex"` / `"root_raw_hex"` fields take: RFC 8259 cannot carry a non-UTF-8 name, so
/// the document names those bytes instead of replacing them, and two entries that a lossy
/// `"name"` renders alike stay distinct and reversible.
pub fn push_hex_quoted(out: &mut Bytes, raw: &[u8]) {
bytes_reserve(out, raw.len() as u64 * 2 + 2);
rt::push_byte(out, 34);
for i in 0..raw.len() as u64 {
let b: u8 = raw[i as usize];
rt::push_byte(out, rt::enc::hex_digit_lower((b >> 4u8) as u64));
rt::push_byte(out, rt::enc::hex_digit_lower((b & 15) as u64));
}
rt::push_byte(out, 34);
}

pub(crate) fn parse_size_from(s: &str, start: u64, orig: &str, si: bool) -> Result<u64, BadSize> {
if start >= s.len() as u64 {
return Err(BadSize { text: rt::owned(&orig) });
}
let mut i: u64 = start;
let mut whole: u64 = 0;
let mut saw_digit: bool = false;
while i < s.len() as u64 && s.as_bytes()[i as usize].is_ascii_digit() {
saw_digit = true;
let d: u64 = (s.as_bytes()[i as usize] - 48) as u64;
if whole > (u64::MAX - d) / 10 {
return Err(BadSize { text: rt::owned(&orig) });
}
whole = whole * 10 + d;
i += 1;
}
let mut frac: u64 = 0;
let mut frac_scale: u64 = 1;
if i < s.len() as u64 && s.as_bytes()[i as usize] == b'.' {
i += 1;
while i < s.len() as u64 && s.as_bytes()[i as usize].is_ascii_digit() {
saw_digit = true;
if frac_scale < 1_000_000 {
frac = frac * 10 + (s.as_bytes()[i as usize] - 48) as u64;
frac_scale *= 10;
}
i += 1;
}
}
if !saw_digit {
return Err(BadSize { text: rt::owned(&orig) });
}
while i < s.len() as u64 && s.as_bytes()[i as usize] == b' ' {
i += 1;
}
let Some(mult) = parse_unit_mult(s, i, si) else {
return Err(BadSize { text: rt::owned(&orig) });
};
if whole > u64::MAX / mult {
return Err(BadSize { text: rt::owned(&orig) });
}
let base_val: u64 = whole * mult;
let frac_val: u64 = frac * (mult / frac_scale) + (frac * (mult % frac_scale)) / frac_scale;
if frac_val > u64::MAX - base_val {
return Err(BadSize { text: rt::owned(&orig) });
}
Ok(base_val + frac_val)
}

pub fn parse_size(text: &str, si: bool) -> Result<u64, BadSize> {
parse_size_from(text.trim_ascii(), 0, text, si)
}

/// Bytes named by the unit suffix `raw[from..]`: empty or `B` (`1`), `K`/`M`/`G`/`T`/`P`/`E`
/// (1000-based when `si`, else 1024-based), `*B` (1000-based), or `*iB` (1024-based), ASCII
/// case-insensitive. Returns `.None` for any other spelling.
pub(crate) fn parse_unit_mult(raw: &str, from: u64, si: bool) -> Option<u64> {
let n: u64 = raw.len() as u64 - from;
if n == 0 || (n == 1 && raw.as_bytes()[from as usize].to_ascii_lowercase() == b'b') {
return Some(1);
}
let Some(prefix) = UnitPrefix::from_byte(raw.as_bytes()[from as usize]) else {
return None;
};
let base: u64 = if n == 1 {
if si {
1000
} else {
1024
}
} else if n == 2 && raw.as_bytes()[(from + 1) as usize].to_ascii_lowercase() == b'b' {
1000
} else if n == 3 && raw.as_bytes()[(from + 1) as usize].to_ascii_lowercase() == b'i' && raw.as_bytes()[(from + 2) as usize].to_ascii_lowercase() == b'b' {
1024
} else {
return None;
};
Some(UnitPrefix::scale(prefix, base))
}

/// Parses GNU `du -t/--threshold SIZE`: a non-negative `SIZE` (or `+SIZE`) sets a lower bound
/// (`>= SIZE`), while `-SIZE` sets an upper bound (`<= SIZE`). `-0` is refused like GNU `du`.
pub fn parse_threshold(text: &str, si: bool) -> Result<Threshold, BadSize> {
let s = text.trim_ascii();
if s.is_empty() {
return Err(BadSize { text: rt::owned(&text) });
}
let b0: u8 = s.as_bytes()[0];
if b0 == b'-' || b0 == b'+' {
if s.len() <= 1 || (!s.as_bytes()[1].is_ascii_digit() && s.as_bytes()[1] != b'.') {
return Err(BadSize { text: rt::owned(&text) });
}
let mag: u64 = parse_size_from(s, 1, text, si)?;
if b0 == b'-' {
if mag == 0 {
return Err(BadSize { text: rt::owned(&text) });
}
return Ok(Threshold::Max(mag));
}
return Ok(Threshold::Min(mag));
}
Ok(Threshold::Min(parse_size_from(s, 0, text, si)?))
}

/// GNU `du -B SIZE`'s multiplier: an optional positive decimal count (default `1`, so a bare unit
/// such as `K` means 1024) times an optional unit suffix — `K`/`KiB` = 1024, `KB` = 1000, and the
/// same pair for `M`, `G`, `T`, `P` and `E`, with a lone `B` = 1. Case is ignored like GNU `du`.
/// `.None` for an empty spec, a zero count, a product that overflows `u64`, or any other
/// spelling, so the caller can refuse it as a usage error instead of silently guessing.
pub fn parse_block_size(text: &str) -> Option<u64> {
let s = text.trim_ascii();
if s.is_empty() {
return None;
}
let mut i: u64 = 0;
let mut count: u64 = 0;
let mut saw_digit: bool = false;
while i < s.len() as u64 && s.as_bytes()[i as usize].is_ascii_digit() {
let d: u64 = (s.as_bytes()[i as usize] - 48) as u64;
if count > (u64::MAX - d) / 10 {
return None;
}
count = count * 10 + d;
saw_digit = true;
i += 1;
}
let Some(mult) = parse_unit_mult(s, i, false) else {
return None;
};
// A spec with no count is one unit (`-BK` = 1024); an explicit `0` is never a block size.
let scalar: u64 = if saw_digit {
count
} else {
1
};
if scalar == 0 {
return None;
}
if scalar > u64::MAX / mult {
return None;
}
Some(scalar * mult)
}

impl UnitPrefix {
/// Maps an ASCII unit-prefix byte (`K`..`E`, either case) to its `UnitPrefix`.
pub(crate) fn from_byte(b: u8) -> Option<UnitPrefix> {
match b.to_ascii_lowercase() {
b'k' => Some(UnitPrefix::K),
b'm' => Some(UnitPrefix::M),
b'g' => Some(UnitPrefix::G),
b't' => Some(UnitPrefix::T),
b'p' => Some(UnitPrefix::P),
b'e' => Some(UnitPrefix::E),
_ => None,
}
}
}

impl UnitPrefix {
/// Raises `base` (1000 or 1024) to this prefix's exponent (`1` for `K` through `6` for `E`).
pub(crate) fn scale(self, base: u64) -> u64 {
let exp: u64 = match self {
UnitPrefix::K => 1,
UnitPrefix::M => 2,
UnitPrefix::G => 3,
UnitPrefix::T => 4,
UnitPrefix::P => 5,
UnitPrefix::E => 6,
};
let mut m: u64 = 1;
for _k in 0..exp {
m *= base;
}
m
}
}

/// Uppercase ASCII letter for this prefix (`K`..`E`).
pub(crate) fn unit_prefix_letter(p: UnitPrefix) -> u8 {
match p {
UnitPrefix::K => b'K',
UnitPrefix::M => b'M',
UnitPrefix::G => b'G',
UnitPrefix::T => b'T',
UnitPrefix::P => b'P',
UnitPrefix::E => b'E',
}
}

/// Byte multiplier represented by a bare `-B UNIT` suffix.
pub(crate) fn block_suffix_bytes(s: BlockSuffix) -> u64 {
match s {
BlockSuffix::Short(p) | BlockSuffix::Binary(p) => UnitPrefix::scale(p, 1024),
BlockSuffix::Decimal(p) => UnitPrefix::scale(p, 1000),
}
}

/// Parses GNU `du -B SIZE` into its `BlockUnit`, keeping the canonical output suffix when no
/// leading count is given (`-BK` -> `K`, `-BKB` -> `kB`, `-BKiB` -> `KiB`, `-B1K` -> plain).
pub(crate) fn parse_block_unit(text: &str) -> Option<BlockUnit> {
let Some(size) = parse_block_size(text) else {
return None;
};
let s = text.trim_ascii();
if size == 1 || s.as_bytes()[0].is_ascii_digit() {
return Some(BlockUnit::Blocks(size));
}
let Some(prefix) = UnitPrefix::from_byte(s.as_bytes()[0]) else {
return Some(BlockUnit::Blocks(size));
};
let suffix: BlockSuffix = if s.len() == 1 {
BlockSuffix::Short(prefix)
} else if s.len() == 2 {
BlockSuffix::Decimal(prefix)
} else {
BlockSuffix::Binary(prefix)
};
Some(BlockUnit::Suffixed(suffix))
}

pub fn push_bytes_human(out: &mut Bytes, bytes: u64, si: bool) {
let base: u64 = if si {
1000
} else {
1024
};
if bytes < base {
rt::bytes::bytes_::push_u64(out, bytes);
rt::push_bytes(out, " B".as_bytes());
return;
}
let mut div: u64 = base;
let mut u: u64 = 0;
while u < 3 && bytes / div >= base {
div *= base;
u += 1;
}
let extra: u64 = ((bytes % div) * 10 + div / 2) / div;
let mut whole: u64 = bytes / div + extra / 10;
let mut tenth: u64 = extra % 10;
if whole >= base && u < 3 {
whole = 1;
tenth = 0;
u += 1;
}
rt::bytes::bytes_::push_u64(out, whole);
rt::push_byte(out, 46);
rt::bytes::bytes_::push_u64(out, tenth);
rt::push_byte(out, 32);
let letters: [u8; 4] = [75, 77, 71, 84];
rt::push_byte(out, letters[u as usize]);
if !si {
rt::push_byte(out, 105);
}
rt::push_byte(out, 66);
}

/// `du -h` / `du --si`'s compact size field: rounds up (ceiling) like GNU `du` (`4.0K`/`21k`/
/// `1.0M`), one decimal below ten units and none at or above ten, promoting on ceiling overflow,
/// with lowercase `k` for SI 1000 and uppercase `K` for binary 1024.
pub fn push_du_human(out: &mut Bytes, bytes: u64, si: bool) {
let base: u64 = if si {
1000
} else {
1024
};
if bytes < base {
rt::bytes::bytes_::push_u64(out, bytes);
return;
}
let mut div: u64 = base;
let mut u: u64 = 0;
while u < 5 && bytes / div >= base {
div *= base;
u += 1;
}
let whole: u64 = bytes / div;
let rem: u64 = bytes % div;
let ceil_whole: u64 = if rem == 0 {
whole
} else {
whole + 1
};
if ceil_whole >= base && u < 5 {
u += 1;
rt::push_bytes(out, "1.0".as_bytes());
} else if whole < 10 {
let tenth: u64 = if rem == 0 {
0
} else {
(rem * 10 + div - 1) / div
};
if tenth >= 10 {
let bumped: u64 = whole + 1;
if bumped >= 10 {
rt::bytes::bytes_::push_u64(out, bumped);
} else {
rt::bytes::bytes_::push_u64(out, bumped);
rt::push_bytes(out, ".0".as_bytes());
}
} else {
rt::bytes::bytes_::push_u64(out, whole);
rt::push_byte(out, 46);
rt::bytes::bytes_::push_u64(out, tenth);
}
} else {
rt::bytes::bytes_::push_u64(out, ceil_whole);
}
let k_ch: u8 = if si {
107
} else {
75
};
let letters: [u8; 6] = [k_ch, 77, 71, 84, 80, 69];
rt::push_byte(out, letters[u as usize]);
}

pub fn format_bytes_str(bytes: u64, si: bool) -> Str {
let mut b: Bytes = Bytes::with_capacity(16);
push_bytes_human(&mut b, bytes, si);
bytes_to_str_lossy(&b, 0, b.len() as u64)
}

/// Formats `mtime_sec` (Unix epoch seconds) as GNU `du --time`'s default `YYYY-MM-DD HH:MM` in
/// the local timezone (falling back to UTC if the clock zone cannot be queried or the instant sits
/// outside `Timestamp`'s `i64` nanosecond range).
pub fn push_du_time(out: &mut Bytes, mtime_sec: i64) {
let min_sec: i64 = -9_223_372_036;
let max_sec: i64 = 9_223_372_036;
let dt: DateTime = if mtime_sec >= min_sec && mtime_sec <= max_sec {
let ts: Timestamp = Timestamp { ns: mtime_sec * 1_000_000_000 };
match rt::time::local(ts) { Ok(v) => v, Err(IoError { .. }) => rt::time::utc(ts), }
} else {
let raw_days: i64 = rt::i64_::div_floor(mtime_sec, 86400);
let days: i64 = if raw_days < -784_353_015_833i64 {
-784_353_015_833i64
} else if raw_days > 784_351_576_776i64 {
784_351_576_776i64
} else {
raw_days
};
let rem: i64 = rt::i64_::rem_floor(mtime_sec, 86400);
let h: u8 = (rem / 3600) as u8;
let m: u8 = ((rem % 3600) / 60) as u8;
let s: u8 = (rem % 60) as u8;
let date: Date = rt::time::civil_from_days(days);
DateTime { date, time: TimeOfDay { hour: rt::time::Hour(h), minute: rt::time::Minute(m), second: rt::time::Second(s), nano: rt::time::Nano(0) } }
};
rt::push_bytes(out, rt::time::format_civil(dt, "%Y-%m-%d %H:%M").as_bytes());
}

pub fn push_bar(out: &mut Bytes, frac_milli: u64, width: u64) {
let clamped: u64 = if frac_milli > 1000 {
1000
} else {
frac_milli
};
let eighths: u64 = (clamped * width * 8 + 500) / 1000;
if eighths == 0 && width == 12 {
rt::push_bytes(out, b"            ");
return;
}
let full: u64 = eighths / 8;
let rem: u64 = eighths % 8;
bytes_reserve(out, width * 3);
for i in 0..width {
if i < full || (i == full && rem > 0) {
rt::push_byte(out, 0xE2);
rt::push_byte(out, 0x96);
rt::push_byte(out, if i < full {
0x88
} else {
(0x90 - rem) as u8
});
} else {
rt::push_byte(out, 32);
}
}
}

pub fn push_pct(out: &mut Bytes, part: u64, total: u64) {
if part == 0 || total == 0 {
rt::push_bytes(out, b"  0.0%");
return;
}
let tenths: u64 = scale_ratio(part, total, 1000, true);
if tenths == 0 {
rt::push_bytes(out, b"  0.0%");
return;
}
let clamped: u64 = if tenths > 1000 {
1000
} else {
tenths
};
let w: u64 = clamped / 10;
if w < 10 {
rt::push_bytes(out, "  ".as_bytes());
} else if w < 100 {
rt::push_byte(out, 32);
}
rt::bytes::bytes_::push_u64(out, w);
rt::push_byte(out, 46);
rt::bytes::bytes_::push_u64(out, clamped % 10);
rt::push_byte(out, 37);
}

pub fn push_pad_left(out: &mut Bytes, text: &str, width: u64) {
if (text.len() as u64) < width {
for _i in 0..(width - text.len() as u64) {
rt::push_byte(out, 32);
}
}
rt::push_bytes(out, text.as_bytes());
}

pub fn push_kv_u64(out: &mut Bytes, key: &str, val: u64) {
rt::push_bytes(out, ",\"".as_bytes());
rt::push_bytes(out, key.as_bytes());
rt::push_bytes(out, "\":".as_bytes());
rt::bytes::bytes_::push_u64(out, val);
}

pub fn push_kv_str(out: &mut Bytes, key: &str, val: &str) {
rt::push_bytes(out, ",\"".as_bytes());
rt::push_bytes(out, key.as_bytes());
rt::push_bytes(out, "\":".as_bytes());
rt::json::push_str(out, val);
}

pub fn path_sep_in(flavor: PathFlavor) -> u8 {
match flavor {
PathFlavor::Windows => b'\\',
PathFlavor::Posix => b'/',
}
}

pub fn push_path_sep_if_needed(out: &mut Bytes, flavor: PathFlavor) {
let n: u64 = out.len() as u64;
if n == 0 {
return;
}
if matches!(flavor, PathFlavor::Windows) && n == 2 && out[1] == b':' {
return;
}
if !rt::path::is_sep_in(flavor, out[(n - 1) as usize]) {
rt::push_byte(out, path_sep_in(flavor));
}
}

pub fn is_root_path(path: &str, flavor: PathFlavor) -> bool {
rt::path::is_root_in(flavor, path)
}

pub fn normalize_abs_path(cwd: &str, path: &str, flavor: PathFlavor) -> Str {
let joined: Str = if path.is_empty() {
rt::owned(&cwd)
} else {
rt::path::join_in(flavor, cwd, path)
};
rt::path::normalize_in(flavor, &joined)
}

pub fn climb_parent_path(path: &str, cwd: &str, flavor: PathFlavor) -> Option<(Str, Str)> {
let abs: Str = normalize_abs_path(cwd, path, flavor);
if rt::path::is_root_in(flavor, &abs) {
return None;
}
let parent: Str = match rt::path::parent_in(flavor, &abs) { Ok(v) => v, Err(NotFound {  }) => return None, };
let leaf: Str = match rt::path::file_name_in(flavor, &abs) { Ok(v) => v, Err(NotFound {  }) => return None, };
if parent.is_empty() || leaf.is_empty() {
None
} else {
Some((parent, leaf))
}
}
