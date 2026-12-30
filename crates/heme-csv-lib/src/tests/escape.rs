//! `pkg/csv/escape_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_count::*;
#[allow(unused_imports)]
use crate::tests_csv::*;
#[allow(unused_imports)]
use crate::tests_grammar::*;
#[allow(unused_imports)]
use crate::tests_projected::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

// Consume pairs from the left; an unmatched quote is literal data.
pub(crate) fn collapse(raw: &[u8], q: u8) -> Vec<u8> {
let mut out: Vec<u8> = Vec::with_capacity(raw.len());
let mut i: u64 = 0;
while i < raw.len() as u64 {
let b = raw[i as usize];
out.push(b);
i += 1;
if b == q && i < raw.len() as u64 && raw[i as usize] == q {
i += 1;
}
}
out
}

pub(crate) fn check_escape(data: &[u8], q: u8) {
let expected = collapse(data, q);
let mut out = Bytes::new();
rt::push_bytes(&mut out, b"old contents");
unescape_into(data, Options { quote: q, delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, 0, data.len() as u64, &mut out);
assert!(&out == &expected);
}

#[test]
fn unescape_collapses_adjacent_pairs_at_scalar_and_vector_seams() {
rt::testing::check(|| {
let dense = rt::str_concat(&rt::text::repeat("ab\"\"", 15), "xyz\"\"end").as_bytes().to_vec();
for &n in [8u64, 32, 68].iter() {
let raw = &dense[..n as usize];
let mut dst: [u8; 144] = [0xa5; 144];
let used = unescape_to_slice(raw, b'"', &mut dst);
assert!(&dst[..used as usize] == &collapse(raw, b'"'));
}
for &q in [0xffu8, 0].iter() {
let mut data: [u8; 48] = [0xa2; 48];
data[15] = q;
data[16] = q;
data[31] = q;
check_escape(&data, q);
}
for &seam in [16u64, 32, 64].iter() {
for &run in [4u64, 5].iter() {
let mut data: [u8; 100] = [0u8; 100];
for i in 0u64..100 {
data[i as usize] = b"\xff\0\xa2"[(i % 3) as usize];
}
for j in 0..run {
data[(seam - 2 + j) as usize] = b'"';
}
check_escape(&data, b'"');
}
}
for &n in [1u64, 2, 15, 16, 63, 64].iter() {
for &avail in [127u64, 128].iter() {
for &paired in [true, false].iter() {
let mut buf: [u8; 128] = [b'x'; 128];
if !paired || n > 1 {
buf[0] = b'"';
}
if paired && n > 1 {
buf[1] = b'"';
}
for &old in [0u64, 192].iter() {
let mut out = Bytes::new();
out.resize(old as usize, 0xee);
let cap = out.capacity() as u64;
unescape_into(&buf[..avail as usize], RFC, 0, n, &mut out);
assert!(&out == &collapse(&buf[..n as usize], b'"'));
if old == 192 {
assert_eq!(out.capacity() as u64, cap);
}
if old == 0 && n <= 63 && avail >= 128 {
assert!(out.capacity() >= 128);
}
}
}
}
}
check_escape(b"", b'"');
for n in 0u64..145 {
if n > 25 && n % 16 > 2 && n % 16 < 14 {
continue;
}
for at in 0..n {
if n > 25 && at % 16 > 1 && at % 16 < 14 && at + 2 < n {
continue;
}
let mut data = rt::text::repeat("a", n).as_bytes().to_vec();
data[at as usize] = b'"';
check_escape(&data, b'"');
if at + 1 < n {
data[(at + 1) as usize] = b'"';
check_escape(&data, b'"');
}
}
}
for &n in [255u64, 256].iter() {
let run = rt::text::repeat("\"", n);
check_escape(&run.as_bytes().to_vec(), b'"');
}
check_escape(b"a\xff\xff\0\xff\x80", 0xff);
check_escape(b"\0\0\x80\0\xff\0\0", 0);
let left = rt::text::repeat("a", 150);
let right = rt::text::repeat("b", 140);
let data = rt::text(&[&left, &"\"\"", &right]).as_bytes().to_vec();
let mut out = Bytes::new();
unescape_into(&data, RFC, 0, 292, &mut out);
assert_eq!(out.len() as u64, 291);
assert!(&out == &collapse(&data, b'"'));
assert_eq!((&out)[150], b'"');
for &(start, end) in [(1u64, 1u64), (3, 2), (0, 293), (307, 309)].iter() {
rt::push_byte(&mut out, b'x');
unescape_into(&data, RFC, start, end, &mut out);
assert_eq!(out.len() as u64, 0);
}
Ok(())
});
}

pub(crate) fn short_case(raw: &[u8], prefix: u64, avail: u64, cap: u64) {
let mut padded: [u8; 160] = [b'!'; 160];
let used = copy_into(&mut padded[prefix as usize..(prefix + raw.len() as u64) as usize], raw);
assert_eq!(used, raw.len() as u64);
if raw.len() <= 63 {
padded[(prefix + raw.len() as u64) as usize] = b'"';
}
let src = &padded[..(prefix + avail) as usize];
let storage: [u8; 4114] = [0xa5; 4114];
let mut buf = storage.to_vec();
let sc = &mut buf[1..(cap + 1) as usize];
let want = collapse(raw, b'"');
let mut drop: u64 = 0;
let mut lone: u64 = 0;
let mut paired = true;
let mut i: u64 = 0;
while i < raw.len() as u64 {
if raw[i as usize] == b'"' {
if i + 1 < raw.len() as u64 && raw[(i + 1) as usize] == b'"' {
i += 1;
drop |= 1u64 << i;
} else {
paired = false;
lone += 1;
}
}
i += 1;
}
let n = try_unescape_short_paired(src, b'"', prefix, raw.len() as u64, sc);
if paired && raw.len() <= 63 && cap >= 128 && avail >= 128 {
assert_eq!(n, want.len() as u64);
assert!(&sc[..n as usize] == &want);
} else {
assert_eq!(n, u64::MAX);
}
// Internal straddle assumes paired CSV; a lone final quote needs no lookahead.
if !paired {
check_escape(raw, b'"');
}
if paired || (lone == 1 && raw[raw.len() - 1] == b'"') {
sc.fill(0xa5);
let end = prefix + raw.len() as u64;
let m = unescape_straddle(src, b'"', prefix, end, sc);
assert_eq!(m, want.len() as u64);
assert!(&sc[..m as usize] == &want);
if drop != 0 {
sc.fill(0xa5);
let k = unescape_drop64(src, b'"', prefix, end, drop, sc);
assert_eq!(k, want.len() as u64);
assert!(&sc[..k as usize] == &want);
}
}
assert_eq!(buf[0], 0xa5);
assert_eq!(buf[(cap + 1) as usize], 0xa5);
}

#[test]
fn short_paired_mask_and_straddle_decoding_respect_input_and_scratch_bounds() {
rt::testing::check(|| {
let data: [u8; 128] = [b'x'; 128];
let mut dst: [u8; 128] = [0u8; 128];
assert_eq!(try_unescape_short_paired(&data, b'"', 0, 0, &mut dst), u64::MAX);
assert_eq!(try_unescape_short_paired(&data, b'"', 129, 1, &mut dst), u64::MAX);
assert_eq!(try_unescape_short_paired(&data, b'"', 0, 1, &mut dst[..127]), u64::MAX);
assert_eq!(try_unescape_short_paired(&data, b'"', 0, 1, &mut dst), 1);
assert_eq!(dst[0], b'x');
short_case(b"plain", 11, 128, 128);
for &n in [32u64, 33, 62, 63, 64].iter() {
let pad = rt::text::repeat("x", n - 2);
let inner = rt::text::repeat("x", n - 4);
for raw in [rt::text(&[&"\"\"", &pad]), rt::text(&[&pad, &"\"\""]), rt::text(&[&"\"\"", &inner, &"\"\""]), rt::text(&[&"\"", &pad, &"\""]), rt::text(&[&"\"x", &pad]), rt::text(&[&"x", &pad, &"\""]), rt::text(&[&"\"\"\"x", &inner]), rt::text(&[&"\"\":", &inner, &"\""]), rt::text::repeat("\"", n)].iter() {
for &prefix in [0u64, 11, 17].iter() {
for &cap in [127u64, 128, 4111, 4112].iter() {
short_case(&raw.as_bytes().to_vec(), prefix, 128, cap);
}
}
short_case(&raw.as_bytes().to_vec(), 17, 127, 128);
let bytes = raw.as_bytes().to_vec();
for &avail in [63u64, 64].iter() {
if n <= avail {
short_case(&bytes, 11, avail, 128);
}
}
for &cap in [4111u64, 4112].iter() {
for &avail in [n + 15, n + 16, 127].iter() {
short_case(&bytes, 11, avail, cap);
}
}
}
let left = rt::text::repeat("a", 53);
for &size in [1u64, 128].iter() {
let tail = rt::text::repeat("z", size);
let input = rt::text(&[&left, &",\"", &pad, &"\"\"\",", &tail, &"\n"]);
decoded_size(&input, ScanStats { rows: 1, fields: 3, line: 2 }, 52 + n + size)?;
}
}
Ok(())
});
}

#[test]
fn short_drops_ignore_padding_and_scalar_writes_stop_at_the_destination() {
rt::testing::check(|| {
let mut data: [u8; 145] = [b'"'; 145];
data[17] = b'x';
let mut sc: [u8; 128] = [0u8; 128];
let mask: u64 = 0xd555_5555_5555_5554;
assert_eq!(unescape_short_drops(&data, 17, 63, mask, &mut sc), 32);
assert_eq!(sc[0], b'x');
assert!(&sc[1..32] == &data[18..49]);
let pairs = *b"\"\"abc\"\"def\"\"ghijklmnopqrstuvwxyz";
assert_eq!(pairs.len() as u64, 32);
assert_eq!(copy_into(&mut data[..32], &pairs), 32);
let extra: u64 = 0x8000_0001_0000_0842;
assert_eq!(unescape_short_drops(&data, 0, 32, extra, &mut sc), 29);
assert!(&sc[..29] == b"\"abc\"def\"ghijklmnopqrstuvwxyz");
data.fill(b'\'');
data[17] = b'"';
for &cap in [0u64, 127, 128, 256].iter() {
let mut out = Bytes::with_capacity(cap as usize);
let before = out.capacity() as u64;
unescape_into(&data, SEMI, 17, 80, &mut out);
assert!(out.capacity() >= 128);
if before >= 128 {
assert_eq!(out.capacity() as u64, before);
}
assert_eq!(out.len() as u64, 32);
assert_eq!((&out)[0], b'"');
assert!(&(&out)[1..32] == &data[18..49]);
}
let mut dst: [u8; 4] = [0xee; 4];
assert_eq!(unescape_scalar(b"a\"\"bcdefg", b'"', &mut dst[..3], 0, 0), 3);
assert!(&dst[..3] == b"a\"b");
assert_eq!(dst[3], 0xee);
Ok(())
});
}

pub(crate) fn decoded_size(input: &str, want: ScanStats, bytes: u64) -> Result<(), Error> {
let mut log = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let data = input.as_bytes().to_vec();
assert!(scan_all(&data, RFC, &mut log)? == want);
let mut total: u64 = 0;
for i in 0..log.cells.len() as u64 {
let raw = log.spans[i as usize].slice(&data);
assert!(log.cells[i as usize] == collapse(raw, b'"'));
total += log.cells[i as usize].len() as u64;
}
assert_eq!(total, bytes);
let mut cursor = Cursor::new(0, 1);
let mut other = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
while let Some(row) = cursor.scan_row(&data, RFC, &mut other)? {
assert_eq!(row.next, cursor.at);
}
same_log(&log, &other);
let mut index: u64 = 0;
for_each_record(&data, RFC, |row, rec| {
for i in 0..row.fields {
assert!(rec.field(i) == &log.cells[index as usize]);
index += 1;
}
})?;
assert_eq!(index, log.cells.len() as u64);
Ok(())
}

#[test]
fn decoded_sinks_retain_exact_bytes_through_scratch_and_overflow_paths() {
rt::testing::check(|| {
let unit = rt::text::repeat("ab\"\"c", 900);
decoded_size(&rt::text(&[&"\"x\"\"y\",\"a\"\"\",\"\"\"b\"\n\"", &unit, &"\"\n"]), ScanStats { rows: 2, fields: 4, line: 3 }, 3607)?;
let half = rt::text::repeat("x", 2500);
let tail = rt::text::repeat("t", 300);
let dense = rt::text::repeat("q\"\"z", 4200);
let data = rt::text(&[&"\"", &half, &"\"\"", &half, &"\",", &tail, &"\n\"", &dense, &"\"\n123456789,0123456789\n"]);
decoded_size(&data, ScanStats { rows: 3, fields: 5, line: 4 }, 17920)?;
let medium = rt::text::repeat("abcdefghijklmnopqrs\"\"", 150);
decoded_size(&rt::text(&[&"ab,\"", &medium, &"\",xyz\n"]), ScanStats { rows: 1, fields: 3, line: 2 }, 3005)?;
Ok(())
});
}

pub(crate) fn escaped_cell(log: &Log, index: u64, mode: Unescape) {
let cell = &log.cells[index as usize];
assert!(matches!(log.spans[index as usize].quoting, Quoting::Escaped));
match mode {
Unescape::Raw => { assert!(cell == b"a\"\"b"); },
Unescape::Decode => { assert!(cell == b"a\"b"); },
}
}

#[test]
fn scan_entry_fixes_unescaping_through_cold_block_and_tail_callbacks() {
rt::testing::check(|| {
for &mode in [Unescape::Raw, Unescape::Decode].iter() {
for &(n, size) in [(1u64, 64u64), (60, 70)].iter() {
let pad = rt::text::repeat("x", n);
let tail = rt::text::repeat("z", size);
let data = rt::text(&[&pad, &",\"a\"\"b\"\n", &tail]).as_bytes().to_vec();
let mut log = Log { decode: matches!(mode, Unescape::Decode), flip: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false };
assert_eq!(scan_all(&data, STRICT, &mut log)?.fields, 3);
assert!(log.decode == matches!(mode, Unescape::Raw));
escaped_cell(&log, 1, mode);
}
for &n in [1u64, 62, 80].iter() {
let pad = rt::text::repeat("x", n);
let data = rt::text(&[&pad, &",\"a\"\"b\"\ny,\"a\"\"b\"\n"]).as_bytes().to_vec();
let mut log = Log { decode: matches!(mode, Unescape::Decode), flip: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false };
let stats = scan_all(&data, STRICT, &mut log)?;
assert_eq!(stats.fields, 4);
assert!(log.decode == matches!(mode, Unescape::Raw));
escaped_cell(&log, 1, mode);
escaped_cell(&log, 3, mode);
}
}
Ok(())
});
}

#[test]
fn carried_rows_use_the_completing_feed_or_finish_decode_setting() {
rt::testing::check(|| {
for &mode in [Unescape::Raw, Unescape::Decode].iter() {
for &prefix in ["p,\"a\"\"b\"", "p"].iter() {
let mut r = StreamReader::new(RFC);
let mut log = Log { decode: matches!(mode, Unescape::Raw), cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
assert_eq!(r.feed_sink(&prefix.as_bytes().to_vec(), &mut log)?.fields, 0);
log.decode = matches!(mode, Unescape::Decode);
log.flip = true;
let stats = r.feed_sink(b"\nx,\"a\"\"b\"\n", &mut log)?;
assert_eq!(stats.rows, 2);
if prefix.len() > 1 {
escaped_cell(&log, 1, mode);
}
escaped_cell(&log, log.cells.len() as u64 - 1, mode);
assert!(!log.flip);
}
let mut r = StreamReader::new(RFC);
let mut log = Log { decode: matches!(mode, Unescape::Raw), cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
assert_eq!(r.feed_sink(b"x,\"a\"\"b\"", &mut log)?.fields, 0);
log.decode = matches!(mode, Unescape::Decode);
log.flip = true;
assert_eq!(r.finish_sink(&mut log)?.fields, 2);
assert!(!log.flip);
escaped_cell(&log, 1, mode);
}
Ok(())
});
}

#[test]
fn each_feed_observes_the_decode_toggle_from_the_previous_call() {
rt::testing::check(|| {
let mut r = StreamReader::new(STRICT);
let mut log = Log { flip: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false };
let data = *b"x,\"a\"\"b\"\n";
assert_eq!(r.feed_sink(&data, &mut log)?.rows, 1);
assert!(log.decode);
escaped_cell(&log, 1, Unescape::Raw);
log.flip = true;
assert_eq!(r.feed_sink(&data, &mut log)?.rows, 1);
assert!(!log.decode);
escaped_cell(&log, 3, Unescape::Decode);
Ok(())
});
}
