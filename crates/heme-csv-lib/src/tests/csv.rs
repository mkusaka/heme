//! `pkg/csv/csv_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_count::*;
#[allow(unused_imports)]
use crate::tests_escape::*;
#[allow(unused_imports)]
use crate::tests_grammar::*;
#[allow(unused_imports)]
use crate::tests_projected::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

pub(crate) const RFC: Options = Options::rfc4180();

pub(crate) const TSV: Options = Options::tsv();

pub(crate) const STRICT: Options = Options { strict_quotes: true, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };

pub(crate) const SEMI: Options = Options { delimiter: b';', quote: b'\'', strict_quotes: true, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };

pub(crate) const LAZY: Options = Options { track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };

pub(crate) static DEFAULT_IS_RFC: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| RFC == (Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }));

pub(crate) static TAB_IS_TSV: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| TSV == (Options { delimiter: b'\t', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }));

#[test]
fn preset_dialects_have_constant_defaults_and_inclusive_limits() {
rt::testing::check(|| {
assert!((*DEFAULT_IS_RFC));
assert!((*TAB_IS_TSV));
assert_eq!(RFC.delimiter, b',');
assert_eq!(RFC.quote, b'"');
assert!(!RFC.strict_quotes);
assert!(RFC.track_lines);
assert_eq!(RFC.max_field_bytes, 16_777_216);
assert_eq!(RFC.max_fields_per_row, 65_536);
Ok(())
});
}

#[test]
fn skipping_an_exact_utf_8_bom_starts_the_first_record_at_byte_three() {
rt::testing::check(|| {
let data = *b"\xef\xbb\xbf\"a,b\",c\n";
for i in 0u64..3 {
assert_eq!(bom_len(&data[..i as usize]), 0);
}
assert_eq!(bom_len(b"\xee\xbb\xbf"), 0);
assert_eq!(bom_len(b"\xef\xba\xbf"), 0);
assert_eq!(bom_len(b"\xef\xbb\xbe"), 0);
assert_eq!(bom_len(&data[..3]), 3);
assert_eq!(bom_len(&data), 3);
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(matches!(parse_row(&data[..3], 3, RFC, 1, &mut spans)?, None));
assert!(matches!(parse_row(&data, 3, RFC, 1, &mut spans)?, Some(row) if row.fields == 2));
assert!(matches!(spans[0].quoting, Quoting::Quoted));
assert!(spans[0].slice(&data) == b"a,b");
assert!(spans[1].slice(&data) == b"c");
Ok(())
});
}

#[test]
fn borrowing_and_writing_invalid_spans_produce_empty_bytes() {
rt::testing::check(|| {
let data = *b"0123456789";
assert!((FieldSpan { start: 0, end: 3, quoting: Quoting::Plain }).slice(&data) == b"012");
assert!((FieldSpan { start: 7, end: 10, quoting: Quoting::Quoted }).slice(&data) == b"789");
let mut out = Bytes::new();
for &sp in [FieldSpan { start: 10, end: 10, quoting: Quoting::Plain }, FieldSpan { start: 8, end: 3, quoting: Quoting::Escaped }, FieldSpan { start: 2, end: 11, quoting: Quoting::Plain }, FieldSpan { start: 13, end: 15, quoting: Quoting::Quoted }].iter() {
assert_eq!(sp.slice(&data).len() as u64, 0);
write_span(&mut out, &data, sp, RFC);
assert_eq!(out.len() as u64, 0);
}
Ok(())
});
}

#[test]
fn owned_records_replace_decoded_and_raw_bytes_on_reuse_and_clear() {
rt::testing::check(|| {
let mut rec = OwnedRecord::with_capacity(64);
let data = *b"a,\"b\"\"c\",de\r\nz";
assert!(matches!(parse_record(&data, 0, RFC, 1, &mut rec)?, Some(r) if r.next == 13));
assert!(!rec.is_empty());
assert_eq!(rec.len(), 3);
assert_eq!(rec.byte_len(), 6);
assert!(rec.raw() == b"a,\"b\"\"c\",de");
assert!(rec.field(0) == b"a");
assert!(rec.field(1) == b"b\"c");
assert!(rec.field(2) == b"de");
assert_eq!(rec.field(3).len() as u64, 0);
assert!(matches!(parse_record(&data, 13, RFC, 2, &mut rec)?, Some(r) if r.fields == 1));
assert!(rec.raw() == b"z");
assert_eq!(rec.len(), 1);
assert_eq!(rec.byte_len(), 1);
assert!(rec.field(0) == b"z");
assert_eq!(rec.field(1).len() as u64, 0);
rec.clear();
assert!(rec.is_empty());
assert_eq!(rec.len(), 0);
assert_eq!(rec.byte_len(), 0);
assert_eq!(rec.raw().len() as u64, 0);
assert_eq!(rec.field(0).len() as u64, 0);
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StopVisit {
pub(crate) seen: u64,
}

pub(crate) fn stop_on_three(data: &[u8]) -> Result<(), rt::OneOf2<Error, StopVisit>> {
let mut seen: u64 = 0;
{
// The error leaves the call only at its end. `for_each_row` has no `defer` and changes nothing of the caller, and an error of its own comes second.
let mut left_3__: Option<StopVisit> = None;
let done__ = for_each_row(data, RFC, |row, _fields| if left_3__.is_none() {
left_3__ = (|| -> Result<_, StopVisit> {
seen += 1;
if row.fields == 3 {
return Err(StopVisit { seen });
};
Ok(())
})().err();
});
if let Some(e) = left_3__ { Err(rt::OneOf2::B(e)) } else { done__.map_err(|e| rt::OneOf2::A(e)) }
}
}

#[test]
fn a_visitor_failure_escapes_at_the_second_row_on_plain_and_quoted_input() {
rt::testing::check(|| {
let cases: [&[u8]; 2] = [&b"a,b\n1,2,3\nx\n"[..], &b"\"a\",b\n1,\"2\",3\nx\n"[..]];
assert_eq!(plain_all_kind(cases[0], RFC), 1);
assert!(plain_all_kind(cases[1], RFC) != 1);
for &data in cases.iter() {
let seen: u64 = match 'try_5: {
match stop_on_three(data) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf2::B(StopVisit { seen })) => seen, Err(rt::OneOf2::A(err)) => return Err(err.into()), };
assert_eq!(seen, 2);
}
Ok(())
});
}

// Keep cell boundaries as well as bytes: empty fields and blank rows are different.
#[derive(Clone, Debug)]
pub(crate) struct Log {
pub(crate) cells: Vec<Vec<u8>>,
pub(crate) spans: Vec<FieldSpan>,
pub(crate) rows: Vec<Row>,
pub(crate) options: Vec<Options>,
pub(crate) in_row: u64,
pub(crate) bad_width: bool,
pub(crate) decode: bool,
pub(crate) flip: bool,
}

impl FieldSink for Log {
fn unescape(&self) -> bool {
self.decode
}
fn on_field(&mut self, field: &[u8], opts: Options, span: FieldSpan) {
self.in_row += 1;
self.cells.push(field.to_vec());
self.spans.push(span);
self.options.push(opts);
if self.flip {
self.decode = !self.decode;
self.flip = false;
}
}
fn on_row(&mut self, row: Row) {
if self.in_row != row.fields {
self.bad_width = true;
}
self.in_row = 0;
self.rows.push(row);
}
}

#[derive(Clone, Debug)]
pub(crate) struct Batches {
pub(crate) log: Log,
}

impl RowSink for Batches {
fn on_row(&mut self, data: &[u8], o: Options, row: Row, fields: &[FieldSpan]) {
log_spans(&mut self.log, data, o, row, fields);
}
}

pub(crate) fn log_spans(s: &mut Log, data: &[u8], o: Options, row: Row, fields: &[FieldSpan]) {
for &sp in fields.iter() {
if s.decode && matches!(sp.quoting, Quoting::Escaped) {
let cell = collapse(sp.slice(data), o.quote);
s.on_field(&cell, o, sp);
} else {
s.on_field(sp.slice(data), o, sp);
}
}
s.on_row(row);
}

pub(crate) fn same_log(a: &Log, b: &Log) {
assert!(!a.bad_width);
assert!(!b.bad_width);
assert_eq!(a.in_row, 0);
assert_eq!(b.in_row, 0);
assert!(a.rows == b.rows);
assert!(a.spans == b.spans);
assert!(a.options == b.options);
assert!(a.cells == b.cells);
}

pub(crate) fn check_record(rec: &OwnedRecord, row: Row, data: &[u8], start: u64, spans: &[FieldSpan], quote: u8) {
assert_eq!(row.fields, spans.len() as u64);
assert!(rec.is_empty() == spans.is_empty());
assert_eq!(rec.len(), row.fields);
let mut end = row.next;
if end > start && data[(end - 1) as usize] == b'\n' {
end -= 1;
}
if end > start && data[(end - 1) as usize] == b'\r' {
end -= 1;
}
assert!(rec.raw() == &data[start as usize..end as usize]);
let mut total: u64 = 0;
for i in 0..spans.len() as u64 {
let sp = spans[i as usize];
if matches!(sp.quoting, Quoting::Escaped) {
let cell = collapse(sp.slice(data), quote);
assert!(rec.field(i) == &cell);
} else {
assert!(rec.field(i) == sp.slice(data));
}
total += rec.field(i).len() as u64;
}
assert_eq!(rec.byte_len(), total);
}

pub(crate) fn compare_owned(data: &[u8], o: Options) -> Result<(), Error> {
let mut a = Cursor::new(0, 1);
let mut b = Cursor::new(0, 1);
let mut rec = OwnedRecord::new();
let mut spans: Vec<FieldSpan> = Vec::new();
let mut left = Bytes::new();
let mut right = Bytes::new();
while let Some(row) = a.next_row(data, o, &mut spans)? {
let start = b.at;
assert!(matches!(b.next_record(data, o, &mut rec)?, Some(got) if got == row));
check_record(&rec, row, data, start, &spans, o.quote);
write_row(&mut left, data, &spans, o);
write_record(&mut right, &rec, o);
assert!(&left == &right);
left.clear();
right.clear();
}
assert!(matches!(b.next_record(data, o, &mut rec)?, None));
assert_eq!(b.at, data.len() as u64);
Ok(())
}

#[test]
fn owned_and_borrowed_rows_agree_on_binary_wide_and_block_straddling_records() {
rt::testing::check(|| {
let wide = rt::str_concat(&rt::text::repeat("x,", 299), "y\n");
let block = rt::str_concat(&rt::text::repeat("p", 61), ",zz\n");
let many = rt::text::repeat(&block, 8);
let mut binary = rt::text::repeat("x,", 299).as_bytes().to_vec();
binary.extend_from_slice(b"\"a\xff\"\"b\"\n");
let mixed = rt::text::repeat("x,\"y\",\"z\"\"w\"\n", 80).as_bytes().to_vec();
let a = rt::text::repeat("a", 70);
let z = rt::text::repeat("z", 96);
let plain = rt::text::repeat("p", 260);
assert_eq!(plain_all_kind(&many.as_bytes().to_vec(), RFC), 1);
let crlf = *b"a,b\r\n";
let late = rt::text(&[&plain, &",\"x\"\n"]).as_bytes().to_vec();
assert_eq!(plain_all_kind(&crlf, RFC), 2);
assert_eq!(plain_all_kind(&late, RFC), 0);
let bad = rt::text(&[&a, &"\"b\n", &z]).as_bytes().to_vec();
let want = Error::BareQuote { line: 1, offset: 71 };
all_fault(&bad, STRICT, want);
for &o in [RFC, LAZY].iter() {
let mut cur = Cursor::new(0, 1);
let mut rec = OwnedRecord::new();
let strict = Options { strict_quotes: true, track_lines: o.track_lines, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };
assert!(matches!(cur.next_record(&bad, strict, &mut rec), Err(e) if e == want));
compare_owned(&crlf, o)?;
compare_owned(&late, o)?;
compare_owned(&binary, o)?;
compare_owned(&mixed, o)?;
for &end in [",\"b,c\"\n", ",b\r\n", ",b\rc\n"].iter() {
let bytes = rt::text(&[&a, &end, &z]).as_bytes().to_vec();
let log = whole(&bytes, o)?;
compare_owned(&bytes, o)?;
let stop = if end == ",b\rc\n" {
73
} else {
70 + end.len() as u64
};
let line: u64 = if o.track_lines {
2
} else {
0
};
assert!(log.rows[0] == (Row { next: stop, fields: 2, line }));
assert!(&log.cells[0] == &a.as_bytes().to_vec());
if end == ",\"b,c\"\n" {
assert!(&log.cells[1] == b"b,c");
assert!(matches!(log.spans[1].quoting, Quoting::Quoted));
} else {
assert!(&log.cells[1] == b"b");
}
}
for &(bytes, cols) in [(127u64, 129u64), (128, 128), (128, 129)].iter() {
let caps = Options { max_field_bytes: bytes, max_fields_per_row: cols, track_lines: o.track_lines, delimiter: b',', quote: b'"', strict_quotes: false };
for &n in [47u64, 90].iter() {
let tail = rt::text::repeat("t", n);
let buf = rt::text(&[&"123456789\nx,", &a, &",y\n", &tail]).as_bytes().to_vec();
let log = whole(&buf, caps)?;
compare_owned(&buf, caps)?;
assert_eq!(log.rows[1].fields, 3);
assert_eq!(log.rows[1].next, 85);
assert!(&log.cells[1] == b"x");
assert!(&log.cells[2] == &a.as_bytes().to_vec());
assert!(&log.cells[3] == b"y");
}
}
let cases: [&[u8]; 6] = [&b""[..], &b"\n"[..], &b"\"\""[..], &b"\"a\"\"b\",,\r\n"[..], &b"\"\r\nx\ry\n\",b\rc,"[..], &b"\xff\x80,\0,\"x\xff\"\"\"\n"[..]];
for &data in cases.iter() {
compare_owned(data, o)?;
}
compare_owned(&wide.as_bytes().to_vec(), o)?;
compare_owned(&many.as_bytes().to_vec(), o)?;
let blank = rt::text(&[&"a,b,c\n\n", &many]).as_bytes().to_vec();
assert_eq!(whole(&blank, o)?.rows[1].fields, 0);
compare_owned(&blank, o)?;
}
Ok(())
});
}

pub(crate) const ALPHABET: [u8; 18] = *b",;\t\"'\r\n\0\xff\x80\xef\xbb\xbfabc39";

#[test]
fn seeded_owned_records_preserve_binary_quoted_and_plain_fields() {
fn run(seed: u64) -> TestResult {
let mut rng = rt::rand::seeded(seed);
for trial in 0u64..48 {
let mut data: Vec<u8> = Vec::new();
for i in 0..rng.below(9) {
for j in 0..rng.below(7) {
if j > 0 {
data.push(b',');
}
if rng.below(2) == 0 {
data.push(b'"');
for k in 0..rng.below(16) {
let b = ALPHABET[rng.below(ALPHABET.len() as u64) as usize];
data.push(b);
if b == b'"' {
data.push(b);
}
}
data.push(b'"');
} else {
for k in 0..rng.below(12) {
data.push(b"xy\0\xff\x80"[rng.below(5) as usize]);
}
}
}
if rng.below(2) == 0 {
data.push(b'\r');
}
data.push(b'\n');
}
compare_owned(&data, if trial % 2 == 0 {
RFC
} else {
LAZY
})?;
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

pub(crate) fn whole(data: &[u8], o: Options) -> Result<Log, Error> {
let mut a = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let stats = scan_all(data, o, &mut a)?;
let mut batch = Batches { log: Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false } };
assert!(scan_rows(data, o, &mut batch)? == stats);
same_log(&a, &batch.log);
let (fs, fields) = fold_all(data, o, Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false })?;
let (rs, rows) = fold_rows(data, o, Batches { log: Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false } })?;
assert!(fs == stats);
assert!(rs == stats);
same_log(&a, &fields);
same_log(&a, &rows.log);
let mut borrowed = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let mut expected = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let mut spans: Vec<FieldSpan> = Vec::new();
let mut reader = Cursor::new(0, 1);
while let Some(row) = reader.next_row(data, o, &mut spans)? {
if !o.track_lines {
assert_eq!(row.line, 0);
}
log_spans(&mut borrowed, data, o, row, &spans);
log_spans(&mut expected, data, o, row, &spans);
}
same_log(&a, &borrowed);
let mut decoded = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
assert!(scan_all(data, o, &mut decoded)? == stats);
same_log(&expected, &decoded);
let mut visits = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
for_each_row(data, o, |row, fields| {
assert_eq!(fields.len() as u64, row.fields);
log_spans(&mut visits, data, o, row, fields);
})?;
same_log(&a, &visits);
let mut cur = Cursor::new(0, 1);
let mut via_cursor = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
while let Some(row) = cur.scan_row(data, o, &mut via_cursor)? {
assert_eq!(cur.at, row.next);
assert_eq!(cur.line, row.line);
}
same_log(&a, &via_cursor);
let mut decoder = Cursor::new(0, 1);
let mut cells = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
for &row in expected.rows.iter() {
assert!(matches!(decoder.scan_row(data, o, &mut cells)?, Some(got) if got == row));
}
assert!(matches!(decoder.scan_row(data, o, &mut cells)?, None));
same_log(&expected, &cells);
let mut start: u64 = 0;
let mut col: u64 = 0;
let mut n: u64 = 0;
for_each_record(data, o, |row, rec| {
assert!(row == a.rows[n as usize]);
let end = col + row.fields;
check_record(rec, row, data, start, &(&a.spans)[col as usize..end as usize], o.quote);
start = row.next;
col = end;
n += 1;
})?;
assert_eq!(n, stats.rows);
assert_eq!(col, stats.fields);
assert_eq!(start, data.len() as u64);
assert_eq!(stats.rows, a.rows.len() as u64);
assert_eq!(stats.fields, a.cells.len() as u64);
assert_eq!(count_rows(data, o)?, stats.rows);
let prefix = count_rows_prefix(data, 0, 1, o, true)?;
assert_eq!(prefix.consumed, data.len() as u64);
assert_eq!(prefix.rows, stats.rows);
assert_eq!(stats.line, (if o.track_lines {
prefix.line
} else {
0
}));
Ok(a)
}

#[test]
fn batch_and_cursor_callbacks_preserve_spans_across_row_and_field_spills() {
rt::testing::check(|| {
let mut data = b"p,\"q\",\"a\"\"b\"\n\r\n".to_vec();
data.extend_from_slice(&rt::text::repeat("x,", 63).as_bytes().to_vec());
data.extend_from_slice(b"x\n");
for i in 0u64..80 {
if i > 0 {
data.push(b',');
}
if i % 7 == 0 {
data.extend_from_slice(b"\"q\"\"r\"");
} else {
data.push(b'z');
}
}
let log = whole(&data, RFC)?;
assert_eq!(log.rows.len() as u64, 4);
assert_eq!(log.cells.len() as u64, 147);
let mut plain: u64 = 0;
let mut quoted: u64 = 0;
let mut escaped: u64 = 0;
for &sp in log.spans.iter() {
match sp.quoting {
Quoting::Plain => { plain += 1; },
Quoting::Quoted => { quoted += 1; },
Quoting::Escaped => { escaped += 1; },
}
}
assert_eq!(plain, 133);
assert_eq!(quoted, 1);
assert_eq!(escaped, 13);
let long = rt::text::repeat("q", 90);
let head = rt::str_concat(&rt::text::repeat("a,\"x\"\n", 66), &rt::text(&[&"a\r\nb\r\"", &long, &"\"\n"]));
let wide = rt::text::repeat("\"a\"\"b\",", 299);
let stream = rt::str_concat(&rt::str_concat(&head, &wide), "x\n\ns\n1,2\n3,4,5\nend");
for &o in [RFC, LAZY].iter() {
let big = whole(&stream.as_bytes().to_vec(), o)?;
assert_eq!(big.rows.len() as u64, 75);
for i in 0u64..6 {
assert_eq!(big.rows[(69 + i) as usize].fields, [300u64, 0, 1, 2, 3, 1][i as usize]);
}
}
let line = rt::str_concat(&rt::text::repeat("a,", 89), "z\n");
let block = rt::str_concat(&rt::text::repeat(&line, 4), "\nx");
let plain_rows = whole(&block.as_bytes().to_vec(), RFC)?;
for i in 0u64..6 {
assert_eq!(plain_rows.rows[i as usize].fields, [90u64, 90, 90, 90, 0, 1][i as usize]);
}
Ok(())
});
}

#[test]
fn whole_scans_agree_at_maximum_caps_split_crlf_and_an_unterminated_tail() {
rt::testing::check(|| {
let wide = rt::text::repeat("a", 170);
let esc = rt::text::repeat("a\"\"b", 20);
let data = rt::text(&[&wide, &",\"", &esc, &"\"\r\n\"x\r\ny\",z\nend"]);
let grid = rt::text::repeat(&rt::str_concat(&rt::text::repeat("x,\"a\r\nb\",", 24), "x,y\n"), 40);
let seam = rt::str_concat(&rt::text::repeat("x", 59), ",abc\r\n\"d\ne\"\nf");
for &track in [true, false].iter() {
let o = Options { strict_quotes: true, track_lines: track, max_fields_per_row: u64::MAX, max_field_bytes: u64::MAX, delimiter: b',', quote: b'"' };
for input in [data.clone(), seam.clone()].iter() {
let bytes = input.as_bytes().to_vec();
let log = whole(&bytes, o)?;
assert_eq!(log.rows.len() as u64, 3);
assert_eq!(log.rows[2].line, (if track {
4
} else {
0
}));
let cut = count_rows_prefix(&bytes, 0, 1, o, false)?;
assert_eq!(cut.rows, 2);
assert_eq!(cut.line, 4);
assert_eq!(cut.consumed, log.rows[1].next);
}
let a = rt::text::repeat("a", 80);
let b = rt::text::repeat("b", 90);
let c = rt::text::repeat("c", 150);
let full = rt::text(&[&wide, &",\"", &a, &"\"\"\r\n", &b, &"\"\n", &a, &",", &c, &",\"", &c, &"\"\n", &a]).as_bytes().to_vec();
for &strict in [true, false].iter() {
let caps = Options { strict_quotes: strict, track_lines: track, max_field_bytes: u64::MAX, max_fields_per_row: u64::MAX, delimiter: b',', quote: b'"' };
let log = whole(&full, caps)?;
let kinds = [Quoting::Plain, Quoting::Escaped, Quoting::Plain, Quoting::Plain, Quoting::Quoted, Quoting::Plain];
assert_eq!(log.cells.len() as u64, 6);
for i in 0u64..6 {
assert_eq!(log.cells[i as usize].len() as u64, [170u64, 174, 80, 150, 150, 80][i as usize]);
assert!(log.spans[i as usize].quoting == kinds[i as usize]);
}
assert_eq!(log.rows[0].line, (if track {
3
} else {
0
}));
assert_eq!(log.rows[1].line, (if track {
4
} else {
0
}));
let cut = count_rows_prefix(&full, 0, 1, caps, false)?;
assert_eq!(cut.rows, 2);
assert_eq!(cut.line, 4);
assert_eq!(cut.consumed, full.len() as u64 - 80);
}
let many = whole(&grid.as_bytes().to_vec(), o)?;
assert_eq!(many.cells.len() as u64, 2000);
assert_eq!(many.rows[39].line, (if track {
1001
} else {
0
}));
}
Ok(())
});
}

pub(crate) fn canonical(data: &[u8], o: Options, expected: &[u8], widths: &[u64]) -> Result<(), Error> {
let mut spans = Bytes::new();
let mut records = Bytes::new();
let mut n: u64 = 0;
for_each_row(data, o, |row, fields| {
assert_eq!(row.fields, widths[n as usize]);
write_row(&mut spans, data, fields, o);
n += 1;
})?;
for_each_record(data, o, |_row, rec| write_record(&mut records, rec, o))?;
assert_eq!(count_rows(data, o)?, widths.len() as u64);
assert_eq!(n, widths.len() as u64);
assert!(&spans == expected);
assert!(&records == expected);
Ok(())
}

// RFC 4180
#[test]
fn csv_and_tsv_normalize_terminators_while_preserving_binary_and_empty_cells() {
rt::testing::check(|| {
canonical(b"a\"b\n", RFC, b"\"a\"\"b\"\n", &[1])?;
canonical(b"a\"b,c\n", RFC, b"\"a\"\"b\",c\n", &[2])?;
let loose = *b"\"ab\"cd,x\"y\n";
canonical(&loose, RFC, b"\"\"\"ab\"\"cd\",\"x\"\"y\"\n", &[2])?;
let ragged = *b",\n,a\na,\n,,\n\"\"\n\na,b,c,d";
canonical(&ragged, RFC, b",\n,a\na,\n,,\n\"\"\n\na,b,c,d\n", &[2, 2, 2, 3, 1, 0, 4])?;
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(matches!(parse_row(&loose, 0, RFC, 1, &mut spans)?, Some(r) if r.fields == 2));
assert!(matches!(spans[0].quoting, Quoting::Plain));
assert!(spans[0].slice(&loose) == b"\"ab\"cd");
let multi = *b"\"line1\nline2\"after,ok\nrow2,val\n";
let Some(row) = parse_row(&multi, 0, RFC, 1, &mut spans)? else { panic!("pattern assertion failed") };
assert_eq!(row.fields, 2);
assert_eq!(row.line, 3);
assert!(matches!(spans[0].quoting, Quoting::Plain));
assert!(spans[0].slice(&multi) == b"\"line1\nline2\"after");
let four = whole(b"\"\"\"\"", RFC)?;
assert_eq!(four.spans.len() as u64, 1);
assert!(matches!(four.spans[0].quoting, Quoting::Escaped));
let mut rec = OwnedRecord::new();
assert!(matches!(parse_record(b"\"\"\"\"", 0, RFC, 1, &mut rec)?, Some(r) if r.fields == 1));
assert!(rec.field(0) == b"\"");
assert!(matches!(parse_row(b"\"\"", 0, RFC, 1, &mut spans)?, Some(r) if r.fields == 1));
assert!(spans[0] == (FieldSpan { start: 1, end: 1, quoting: Quoting::Quoted }));
assert!(matches!(parse_row(b"", 0, RFC, 1, &mut spans)?, None));
assert_eq!(spans.len() as u64, 0);
assert!(matches!(parse_row(b"\"a\nb\nc\"", 0, RFC, 1, &mut spans)?, Some(r) if r.line == 3));
assert!(matches!(parse_row(b"\"a\nb\",tail", 0, RFC, 1, &mut spans)?, Some(r) if r.line == 2));
for &o in [RFC, TSV].iter() {
canonical(b"", o, b"", &[])?;
canonical(b"\n\r\r\n\"\"", o, b"\n\n\n\"\"\n", &[0, 0, 0, 1])?;
let mut data = b"\"a\r\nb\",x,\r\n\"c\"\"d\",\"e,f\"\ry\n\xff,\0\xc0\x80\r".to_vec();
let mut want = b"\"a\r\nb\",x,\n\"c\"\"d\",\"e,f\"\ny\n\xff,\0\xc0\x80\n".to_vec();
for b in data.iter_mut() {
if *b == b',' {
*b = o.delimiter;
}
}
for b in want.iter_mut() {
if *b == b',' {
*b = o.delimiter;
}
}
canonical(&data, o, &want, &[3, 2, 1, 2])?;
}
Ok(())
});
}

pub(crate) fn transcode(src: &str, o: Options, expected: &str) -> Result<(), Error> {
let data = src.as_bytes().to_vec();
let mut spans: Vec<FieldSpan> = Vec::new();
let mut rec = OwnedRecord::new();
let mut a = Bytes::new();
let mut b = Bytes::new();
let Some(row) = parse_row(&data, 0, RFC, 1, &mut spans)? else { panic!("pattern assertion failed") };
assert!(matches!(parse_record(&data, 0, RFC, 1, &mut rec)?, Some(r) if r == row));
write_row(&mut a, &data, &spans, o);
write_record(&mut b, &rec, o);
assert!(&a == &expected.as_bytes().to_vec());
assert!(&b == &a);
Ok(())
}

#[test]
fn writer_quotes_the_first_special_byte_and_transcodes_contiguous_rows() {
rt::testing::check(|| {
assert!(!needs_quotes(b"", RFC));
let mut direct = Bytes::new();
write_field(&mut direct, b"", RFC);
assert_eq!(direct.len() as u64, 0);
write_field(&mut direct, b"\"a,\"\"b\"", RFC);
assert!(&direct == b"\"\"\"a,\"\"\"\"b\"\"\"");
let src = "alpha,beta;x,gamma'y";
transcode(src, TSV, "alpha\tbeta;x\tgamma'y\n")?;
transcode(src, SEMI, "alpha;'beta;x';'gamma''y'\n")?;
transcode("has\ttab,plain", TSV, "\"has\ttab\"\tplain\n")?;
transcode("a;b,c", SEMI, "'a;b';c\n")?;
transcode("a'b,c", SEMI, "'a''b';c\n")?;
let tail = rt::text::repeat("t", 40);
transcode(&rt::text(&[&"ab;c,", &tail]), SEMI, &rt::text(&[&"'ab;c';", &tail, &"\n"]))?;
transcode(&rt::text(&[&"ab'c,", &tail]), SEMI, &rt::text(&[&"'ab''c';", &tail, &"\n"]))?;
transcode(&rt::text(&[&"abcd,", &tail]), SEMI, &rt::text(&[&"abcd;", &tail, &"\n"]))?;
transcode(&rt::text(&[&"abcd,", &tail]), TSV, &rt::text(&[&"abcd\t", &tail, &"\n"]))?;
transcode(&rt::text(&[&"abcd,efgh\n", &tail, &tail]), TSV, "abcd\tefgh\n")?;
let huge = rt::text::repeat("a", 65_536);
transcode(&rt::text(&[&huge, &",b\n"]), TSV, &rt::text(&[&huge, &"\tb\n"]))?;
let long = rt::text::repeat("c", 140);
transcode(&rt::text(&[&long, &",end\n"]), TSV, &rt::text(&[&long, &"\tend\n"]))?;
transcode(&rt::text(&[&"alpha,", &tail, &",", &tail, &",omega"]), TSV, &rt::text(&[&"alpha\t", &tail, &"\t", &tail, &"\tomega\n"]))?;
for n in 1u64..130 {
let clean = rt::text::repeat("z", n).as_bytes().to_vec();
assert!(!needs_quotes(&clean, RFC));
assert_eq!(find_quote_need(&clean, b',', b'"'), n);
let mut out = Bytes::new();
write_field(&mut out, &clean, RFC);
assert!(&out == &clean);
for &pos in [0u64, n / 2, n - 1].iter() {
for &ch in b",\"\n\r".iter() {
let mut cell = rt::clone_vec(&clean);
cell[pos as usize] = ch;
assert!(needs_quotes(&cell, RFC));
if ch == b',' {
assert!(!needs_quotes(&cell, TSV));
cell[pos as usize] = b'\t';
assert!(needs_quotes(&cell, TSV));
cell[pos as usize] = b',';
}
assert_eq!(find_quote_need(&cell, b',', b'"'), pos);
out.clear();
write_field(&mut out, &cell, RFC);
let mut want: Vec<u8> = vec![b'"'];
want.extend_from_slice(&cell[..pos as usize]);
if ch == b'"' {
want.push(ch);
}
want.extend_from_slice(&cell[pos as usize..n as usize]);
want.push(b'"');
assert!(&out == &want);
}
}
}
assert_eq!(find_quote_need(b"abc,def\"g\r\n", b',', b'"'), 3);
assert_eq!(find_quote_need(b"012,456789\"123456789", b',', b'"'), 3);
assert_eq!(find_quote_need(b"xxxxx\rxxxx\"xxxxx,xxx\nxxxxxxxxxxx", b',', b'"'), 5);
assert_eq!(find_quote_need(b"0123456789abcdef0123456789abcdef01\"34,67", b',', b'"'), 34);
direct.clear();
write_field(&mut direct, b"aaaaaaaaaaaaaaaaa,bc\"de\"fg", RFC);
assert!(&direct == b"\"aaaaaaaaaaaaaaaaa,bc\"\"de\"\"fg\"");
direct.clear();
write_field(&mut direct, b"\"123456789\"01234567890123456789\"", RFC);
assert!(&direct == b"\"\"\"123456789\"\"01234567890123456789\"\"\"");
let data = *b"first,middle,last";
let mut spans: Vec<FieldSpan> = Vec::new();
let mut rec = OwnedRecord::new();
assert!(matches!(parse_row(&data, 0, RFC, 1, &mut spans)?, Some(r) if r.fields == 3));
assert!(matches!(parse_record(&data, 0, RFC, 1, &mut rec)?, Some(r) if r.fields == 3));
for &o in [TSV, SEMI, Options { delimiter: b'"', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }].iter() {
let mut a = Bytes::new();
let mut b = Bytes::new();
write_row(&mut a, &data, &spans, o);
write_record(&mut b, &rec, o);
let mut want = b"first,middle,last\n".to_vec();
want[5] = o.delimiter;
want[12] = o.delimiter;
assert!(&a == &want);
assert!(&b == &want);
}
spans[2] = FieldSpan { start: 99, end: 50, quoting: Quoting::Plain };
let mut out = Bytes::new();
write_row(&mut out, &data, &spans, RFC);
write_row(&mut out, &data, &[], RFC);
write_row(&mut out, &data, &(&spans)[2..3], RFC);
assert!(&out == b"first,middle,\n\n\"\"\n");
out.clear();
let left = FieldSpan { start: 0, end: 3, quoting: Quoting::Plain };
let right = FieldSpan { start: 4, end: 5, quoting: Quoting::Plain };
write_row(&mut out, b"a,b,c", &[left, right], RFC);
let bad = FieldSpan { start: 3, end: 2, quoting: Quoting::Escaped };
write_row(&mut out, b"abc,d", &[right, bad, left], RFC);
write_row(&mut out, b"a\"b", &[FieldSpan { start: 0, end: 1, quoting: Quoting::Plain }, FieldSpan { start: 2, end: 3, quoting: Quoting::Plain }], Options { delimiter: b'"', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true });
assert!(&out == b"\"a,b\",c\nd,,abc\na\"b\n");
out.clear();
write_span(&mut out, b"abc", left, RFC);
write_span(&mut out, b"a,b", FieldSpan { start: 0, end: 3, quoting: Quoting::Quoted }, RFC);
write_span(&mut out, b"a\"\"b", FieldSpan { start: 0, end: 4, quoting: Quoting::Escaped }, RFC);
assert!(&out == b"abc\"a,b\"\"a\"\"b\"");
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct Table {
pub(crate) widths: Vec<u64>,
pub(crate) cells: Vec<Vec<u8>>,
}

pub(crate) fn random_table(rng: &mut Rng, cols: u64, size: u64) -> Table {
let mut t = Table { widths: Vec::new(), cells: Vec::new() };
for i in 0..rng.below(8) {
let width = rng.below(cols + 1);
t.widths.push(width);
for j in 0..width {
let mut cell: Vec<u8> = Vec::new();
let n = if width == 1 && rng.below(2) == 0 {
0
} else {
rng.below(size + 1)
};
for k in 0..n {
cell.push(ALPHABET[rng.below(ALPHABET.len() as u64) as usize]);
}
t.cells.push(cell);
}
}
t
}

pub(crate) fn encode_table(t: &Table, o: Options) -> Vec<u8> {
let mut out = Bytes::new();
let mut i: u64 = 0;
for &width in t.widths.iter() {
for col in 0..width {
if col != 0 {
rt::push_byte(&mut out, o.delimiter);
}
if width == 1 && t.cells[i as usize].is_empty() {
rt::push_byte(&mut out, o.quote);
rt::push_byte(&mut out, o.quote);
} else {
write_field(&mut out, &t.cells[i as usize], o);
}
i += 1;
}
rt::push_byte(&mut out, b'\n');
}
out
}

pub(crate) fn check_table(t: &Table, o: Options, data: &[u8]) -> Result<(), Error> {
assert_eq!(count_rows(data, o)?, t.widths.len() as u64);
let mut out = Bytes::new();
let mut i: u64 = 0;
let mut j: u64 = 0;
for_each_record(data, o, |row, rec| {
assert_eq!(row.fields, t.widths[i as usize]);
assert_eq!(rec.len(), row.fields);
for col in 0..row.fields {
assert!(rec.field(col) == &t.cells[j as usize]);
j += 1;
}
i += 1;
write_record(&mut out, rec, o);
})?;
assert_eq!(i, t.widths.len() as u64);
assert_eq!(j, t.cells.len() as u64);
assert!(&out == data);
out.clear();
for_each_row(data, o, |_row, fields| write_row(&mut out, data, fields, o))?;
assert!(&out == data);
Ok(())
}

#[test]
fn seeded_binary_tables_round_trip_and_rewrite_identically() {
fn run(seed: u64) -> TestResult {
let mut rng = rt::rand::seeded(seed);
for i in 0u64..80 {
let o = [RFC, STRICT, TSV, SEMI][rng.below(4) as usize];
let t = random_table(&mut rng, 6, 15);
let data = encode_table(&t, o);
check_table(&t, o, &data)?;
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn owned_streaming_transcodes_seeded_tables_between_dialects() {
fn run(seed: u64) -> TestResult {
let mut rng = rt::rand::seeded(seed);
for i in 0u64..36 {
let source = [RFC, TSV, SEMI][(i % 3) as usize];
let dest = [RFC, TSV, SEMI][(i / 3 % 3) as usize];
let t = random_table(&mut rng, 5, 11);
let data = encode_table(&t, source);
let mut r = StreamReader::new(source);
let mut rec = OwnedRecord::new();
let mut out = Bytes::new();
let mut at: u64 = 0;
loop {
if at == data.len() as u64 {
r.finish();
} else {
let end = (at + 1 + rng.below(12)).min(data.len() as u64);
r.feed(&data[at as usize..end as usize]);
at = end;
}
while let StreamStep::Row(row) = r.next_record(&mut rec)? {
assert_eq!(row.fields, rec.len());
write_record(&mut out, &rec, dest);
}
if r.is_finished() {
break;
}
}
assert_eq!(r.consumed_bytes(), data.len() as u64);
check_table(&t, dest, &out)?;
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}
