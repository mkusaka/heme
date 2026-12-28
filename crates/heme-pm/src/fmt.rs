//! `apps/bpm/fmt.blood`.
use crate::*;

/// Tenths as a decimal with one place: `998` is `99.8`, `5` is `0.5`.
pub fn push_tenths(out: &mut Bytes, t: u64) {
rt::bytes::bytes_::push_u64(out, t / 10);
rt::push_byte(out, b'.');
rt::push_byte(out, b'0' + (t % 10) as u8);
}

pub fn tenths_str(t: u64) -> Str {
let mut b: Bytes = Bytes::with_capacity(8);
push_tenths(&mut b, t);
rt::text::from_utf8_lossy(&b)
}

/// A byte count in binary units, at most five cells: `512B`, `6.5M`, `594M`, `2.2G`.
pub fn bytes_str(n: u64) -> Str {
let units: Str = Str::lit("BKMGTPE");
let mut u: u64 = 0;
let mut scaled: u64 = n;
let mut rem: u64 = 0;
while scaled >= 1024 && u < 6 {
rem = scaled % 1024;
scaled = scaled / 1024;
u += 1;
}
let mut b: Bytes = Bytes::with_capacity(8);
if u > 0 && scaled < 10 {
let tenth: u64 = (rem * 10 + 512) / 1024;
if tenth >= 10 {
rt::bytes::bytes_::push_u64(&mut b, scaled + 1);
} else {
rt::bytes::bytes_::push_u64(&mut b, scaled);
rt::push_byte(&mut b, b'.');
rt::bytes::bytes_::push_u64(&mut b, tenth);
}
} else {
rt::bytes::bytes_::push_u64(&mut b, scaled);
}
rt::push_byte(&mut b, units.as_bytes()[u as usize]);
rt::text::from_utf8_lossy(&b)
}

pub(crate) fn push_2(out: &mut Bytes, v: u64) {
if v < 10 {
rt::push_byte(out, b'0');
}
rt::bytes::bytes_::push_u64(out, v);
}

/// Seconds as `ps` writes an elapsed time: `mm:ss`, `hh:mm:ss`, `d-hh:mm:ss`.
pub fn elapsed_str(secs: u64) -> Str {
let mut b: Bytes = Bytes::with_capacity(16);
let d: u64 = secs / 86400;
let h: u64 = secs / 3600 % 24;
let m: u64 = secs / 60 % 60;
let s: u64 = secs % 60;
if d > 0 {
rt::bytes::bytes_::push_u64(&mut b, d);
rt::push_byte(&mut b, b'-');
}
if d > 0 || h > 0 {
push_2(&mut b, h);
rt::push_byte(&mut b, b':');
}
push_2(&mut b, m);
rt::push_byte(&mut b, b':');
push_2(&mut b, s);
rt::text::from_utf8_lossy(&b)
}

/// `s` padded with spaces to `w` cells, on the left (`right` aligned) or the right.
pub fn push_pad(out: &mut Bytes, s: &str, w: u64, right: bool) {
let sw: u64 = rt::text::str_width(s);
if right {
for _ in sw..w {
rt::push_byte(out, b' ');
}
}
rt::push_bytes(out, s.as_bytes());
if !right {
for _ in sw..w {
rt::push_byte(out, b' ');
}
}
}

/// Seconds as a short age, at most six cells: `45s`, `10m35s`, `11h39m`, `19d01h`, `412d`.
pub fn age_str(secs: u64) -> Str {
let mut b: Bytes = Bytes::with_capacity(8);
if secs < 60 {
rt::bytes::bytes_::push_u64(&mut b, secs);
rt::push_byte(&mut b, b's');
} else if secs < 3600 {
rt::bytes::bytes_::push_u64(&mut b, secs / 60);
rt::push_byte(&mut b, b'm');
push_2(&mut b, secs % 60);
rt::push_byte(&mut b, b's');
} else if secs < 86400 {
rt::bytes::bytes_::push_u64(&mut b, secs / 3600);
rt::push_byte(&mut b, b'h');
push_2(&mut b, secs / 60 % 60);
rt::push_byte(&mut b, b'm');
} else if secs < 100 * 86400 {
rt::bytes::bytes_::push_u64(&mut b, secs / 86400);
rt::push_byte(&mut b, b'd');
push_2(&mut b, secs / 3600 % 24);
rt::push_byte(&mut b, b'h');
} else {
rt::bytes::bytes_::push_u64(&mut b, secs / 86400);
rt::push_byte(&mut b, b'd');
}
rt::text::from_utf8_lossy(&b)
}
