//! `apps/bpm/esc.blood`.
use crate::*;

/// Whether `c` must never reach a terminal or a JSON reader as itself.
pub fn is_hazard(c: u32) -> bool {
heme_terminal::is_term_hazard(c)
}

/// `terminal.push_visible` into a new string.
pub fn visible(s: &str) -> Str {
heme_terminal::sanitize_visible(s)
}

/// Appends raw bytes `b` as a quoted JSON string. Decodes each scalar with
/// `std.bytes.decode_utf8_at` so invalid, truncated, overlong or surrogate sequences fail closed
/// as `\ufffd` one byte at a time instead of emitting malformed UTF-8 or swallowing following
/// bytes. Every `terminal.is_term_hazard` scalar is escaped as `\uNNNN`.
pub(crate) fn push_json_bytes(out: &mut Bytes, b: &[u8]) {
rt::push_byte(out, b'"');
let mut at: u64 = 0;
let mut run: u64 = 0;
while at < b.len() as u64 {
match rt::bytes::decode_utf8_at(b, at) {
Ok(dec) => {
let c: u32 = dec.c;
let n: u64 = dec.len;
if c == 0x22 || c == 0x5C || heme_terminal::is_term_hazard(c) {
if at > run {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
if c == 0x22 {
rt::push_bytes(out, "\\\"".as_bytes());
} else if c == 0x5C {
rt::push_bytes(out, "\\\\".as_bytes());
} else if c == 0x0A {
rt::push_bytes(out, "\\n".as_bytes());
} else if c == 0x09 {
rt::push_bytes(out, "\\t".as_bytes());
} else if c == 0x0D {
rt::push_bytes(out, "\\r".as_bytes());
} else {
rt::push_bytes(out, "\\u".as_bytes());
rt::bytes::bytes_::push_hex(out, c as u64, 4, Case::Lower);
}
run = at + n;
}
at += n;
},
Err(Malformed { .. }) => {
if at > run {
rt::push_bytes(out, &b[run as usize..at as usize]);
}
rt::push_bytes(out, "\\ufffd".as_bytes());
run = at + 1;
at += 1;
},
}
}
if run < b.len() as u64 {
rt::push_bytes(out, &b[run as usize..b.len()]);
}
rt::push_byte(out, b'"');
}

/// Appends `s` as a JSON string, quotes included. Beyond what JSON requires, every
/// `terminal.is_term_hazard` scalar is a `\uNNNN` escape, so a reader that prints the decoded value
/// still sees no control.
pub fn push_json_str(out: &mut Bytes, s: &str) {
let b = s.as_bytes();
push_json_bytes(out, b);
}
