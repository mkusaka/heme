//! `pkg/terminal/sanitize.blood`.
use crate::*;

/// True for controls a terminal could act on or a reader could hide: C0, DEL, C1, line and
/// paragraph separators, and the BiDi controls.
#[inline]
pub fn is_term_hazard(c: u32) -> bool {
if c.wrapping_sub(0x20) < 0x5F {
return false;
}
if c > 0x2069 {
return false;
}
c <= 0x9F || c == 0x061C || c.wrapping_sub(0x200E) <= 1 || c.wrapping_sub(0x2028) <= 6 || c.wrapping_sub(0x2066) <= 3
}

/// Decodes one scalar at byte offset at as (scalar, byte length, valid). An invalid, truncated,
/// overlong, surrogate or out-of-range byte returns the raw byte with length 1 and valid false,
/// so the caller advances over exactly that byte and reports the rest on its own.
pub(crate) fn tsan_decode(b: &[u8], at: u64) -> (u32, u64, bool) {
match 'try_1: {
let d: Decoded = match rt::bytes::decode_utf8_at(b, at) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
let cp: u32 = d.c;
Ok((cp, d.len, true))
} { Ok(v) => v, Err(Malformed { .. }) => (b[at as usize] as u32, 1, false), }
}

/// Advances past printable ASCII bytes (`0x20..=0x7E`), which are valid UTF-8 and neither
/// `is_term_hazard` nor ANSI control introducers.
#[inline]
pub(crate) fn tsan_skip_ascii(b: &[u8], from: u64) -> u64 {
let n: u64 = b.len() as u64;
let mut at: u64 = from;
let lo = U8x32::splat(0x20);
let hi = U8x32::splat(0x7F);
if n >= 32 {
let lim: u64 = n - 32;
while at <= lim {
let v = U8x32::load(b, at as usize);
let bad: u32 = v.lt(lo).bitmask() | v.ge(hi).bitmask();
if bad != 0 {
return at + (bad as u64).trailing_zeros() as u64;
}
at += 32;
}
}
while at < n {
let c: u8 = b[at as usize];
if c < 0x20 || c >= 0x7F {
return at;
}
at += 1;
}
at
}

/// Same as `tsan_skip_ascii`, also stopping at `'\\'` (`0x5C`) for `push_visible`.
#[inline]
pub(crate) fn tsan_skip_visible_ascii(b: &[u8], from: u64) -> u64 {
let n: u64 = b.len() as u64;
let mut at: u64 = from;
let lo = U8x32::splat(0x20);
let hi = U8x32::splat(0x7F);
let bs = U8x32::splat(0x5C);
if n >= 32 {
let lim: u64 = n - 32;
while at <= lim {
let v = U8x32::load(b, at as usize);
let bad: u32 = v.lt(lo).bitmask() | v.ge(hi).bitmask() | v.eq(bs).bitmask();
if bad != 0 {
return at + (bad as u64).trailing_zeros() as u64;
}
at += 32;
}
}
while at < n {
let c: u8 = b[at as usize];
if c < 0x20 || c >= 0x7F || c == 0x5C {
return at;
}
at += 1;
}
at
}

/// Whether s holds any is_term_hazard scalar or invalid UTF-8. Scans without allocating so
/// display paths can copy only when this is true.
pub fn has_term_hazard(s: &str) -> bool {
let b = s.as_bytes();
let mut at: u64 = tsan_skip_ascii(b, 0);
while at < b.len() as u64 {
let (c, n, ok) = tsan_decode(b, at);
if !ok || is_term_hazard(c) {
return true;
}
at = tsan_skip_ascii(b, at + n);
}
false
}

/// Appends s visibly: doubled backslash for a backslash, literal \n, \t, \r and \e for those
/// controls, \xNN for other C0, DEL and invalid raw bytes, and \u{NNNN} for the rest of
/// is_term_hazard.
pub fn push_visible(out: &mut Bytes, s: &str) {
let b = s.as_bytes();
let mut at: u64 = 0;
let mut run: u64 = 0;
while at < b.len() as u64 {
at = tsan_skip_visible_ascii(b, at);
if at >= b.len() as u64 {
break;
}
let (c, n, ok) = tsan_decode(b, at);
let hazard: bool = !ok || c == 0x5C || is_term_hazard(c);
if hazard {
if at > run {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
if !ok {
rt::push_bytes(out, "\\x".as_bytes());
rt::bytes::bytes_::push_hex(out, c as u64, 2, Case::Lower);
} else if c == 0x5C {
rt::push_bytes(out, "\\\\".as_bytes());
} else if c == 0x0A {
rt::push_bytes(out, "\\n".as_bytes());
} else if c == 0x09 {
rt::push_bytes(out, "\\t".as_bytes());
} else if c == 0x0D {
rt::push_bytes(out, "\\r".as_bytes());
} else if c == 0x1B {
rt::push_bytes(out, "\\e".as_bytes());
} else if c < 0x80 {
rt::push_bytes(out, "\\x".as_bytes());
rt::bytes::bytes_::push_hex(out, c as u64, 2, Case::Lower);
} else {
rt::push_bytes(out, "\\u{".as_bytes());
rt::bytes::bytes_::push_hex(out, c as u64, 4, Case::Lower);
rt::push_byte(out, b'}');
}
run = at + n;
}
at += n;
}
if run < b.len() as u64 {
rt::push_bytes(out, &b[run as usize..b.len()]);
}
}

/// push_visible into a new string.
pub fn sanitize_visible(s: &str) -> Str {
let mut out: Bytes = Bytes::with_capacity(s.len() + 8);
push_visible(&mut out, s);
rt::bytes::bytes_::into_str_lossy(out)
}

/// Appends s for untrusted TUI text or an OSC 2 title: complete CSI/OSC/DCS/SOS/PM/APC and
/// two-byte ESC sequences are stripped, CR is dropped, tab becomes a space, and when
/// allow_newlines is false newline becomes a space too (true keeps it). Other is_term_hazard
/// scalars are dropped; invalid UTF-8 bytes become U+FFFD.
pub fn push_sanitized(out: &mut Bytes, s: &str, allow_newlines: bool) {
let b = s.as_bytes();
let _ = tsan_push_sanitized_bounded(out, b, allow_newlines, u64::MAX, TsanInvalid::ReplaceChar);
}

/// How `tsan_push_sanitized_bounded` handles invalid UTF-8 bytes in its input slice.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TsanInvalid {
ReplaceChar,
Abort,
}

/// Outcome of `tsan_push_sanitized_bounded`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TsanResult {
Clean,
Overflow,
InvalidUtf8,
}

/// Shared bounded sanitizer keeping the SIMD `tsan_skip_ascii` fast path: strips complete
/// CSI/OSC/DCS/SOS/PM/APC and two-byte ESC sequences, drops CR and other `is_term_hazard` scalars,
/// maps TAB (and LF when `!allow_newlines`) to `' '`, and enforces `max_bytes` on the sanitized
/// output without growing `out` past the cap. On `.Overflow` or `.InvalidUtf8`, `out` is truncated
/// back to its entry length.
pub(crate) fn tsan_push_sanitized_bounded(out: &mut Bytes, b: &[u8], allow_newlines: bool, max_bytes: u64, invalid: TsanInvalid) -> TsanResult {
let start = out.len() as u64;
let mut at: u64 = 0;
let mut run: u64 = 0;
while at < b.len() as u64 {
at = tsan_skip_ascii(b, at);
let rem = max_bytes - (out.len() as u64 - start);
if at - run > rem {
out.truncate(start as usize);
return TsanResult::Overflow;
}
if at >= b.len() as u64 {
break;
}
let (c, n, ok) = tsan_decode(b, at);
let clean = at - run;
if !ok {
if matches!(invalid, TsanInvalid::Abort) {
out.truncate(start as usize);
return TsanResult::InvalidUtf8;
}
if 3 > rem - clean {
out.truncate(start as usize);
return TsanResult::Overflow;
}
if clean > 0 {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
rt::push_byte(out, 0xEF);
rt::push_byte(out, 0xBF);
rt::push_byte(out, 0xBD);
at += 1;
run = at;
} else if heme_ansi::is_control(b, at) {
let end = heme_ansi::sequence_end(b, at);
if matches!(invalid, TsanInvalid::Abort) && !rt::bytes::is_valid_utf8(&b[at as usize..end as usize]) {
out.truncate(start as usize);
return TsanResult::InvalidUtf8;
}
if clean > 0 {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
at = end;
run = at;
} else if c == 0x0D {
if clean > 0 {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
at += n;
run = at;
} else if c == 0x0A {
if 1 > rem - clean {
out.truncate(start as usize);
return TsanResult::Overflow;
}
if clean > 0 {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
rt::push_byte(out, if allow_newlines {
0x0A
} else {
0x20
});
at += n;
run = at;
} else if c == 0x09 {
if 1 > rem - clean {
out.truncate(start as usize);
return TsanResult::Overflow;
}
if clean > 0 {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
rt::push_byte(out, 0x20);
at += n;
run = at;
} else if is_term_hazard(c) {
if clean > 0 {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
at += n;
run = at;
} else {
if n > rem - clean {
out.truncate(start as usize);
return TsanResult::Overflow;
}
at += n;
}
}
if run < b.len() as u64 {
let rem = max_bytes - (out.len() as u64 - start);
if b.len() as u64 - run > rem {
out.truncate(start as usize);
return TsanResult::Overflow;
}
rt::push_bytes(out, &b[run as usize..b.len()]);
}
TsanResult::Clean
}

/// push_sanitized with newlines kept, into a new string. Hot callers should check
/// `has_term_hazard(s)` first to stay borrowed; otherwise this clones `s` on the clean path.
pub fn sanitize(s: &str) -> Str {
if !has_term_hazard(s) {
return rt::owned(&s);
}
let mut out: Bytes = Bytes::with_capacity(s.len());
push_sanitized(&mut out, s, true);
rt::bytes::bytes_::into_str_lossy(out)
}
