//! `pkg/csv/stream_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_count::*;
#[allow(unused_imports)]
use crate::tests_csv::*;
#[allow(unused_imports)]
use crate::tests_escape::*;
#[allow(unused_imports)]
use crate::tests_grammar::*;
#[allow(unused_imports)]
use crate::tests_projected::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Chunks {
Every(u64),
Split(u64),
Random(u64),
}

pub(crate) fn chunk_ends(n: u64, chunks: Chunks) -> Vec<u64> {
let mut ends: Vec<u64> = Vec::new();
let mut at: u64 = 0;
match chunks {
Chunks::Split(k) => {
ends.push(k);
ends.push(n);
},
Chunks::Every(size) => {
while at < n {
at = n.min(at + size);
ends.push(at);
}
},
Chunks::Random(seed) => {
let mut rng = rt::rand::seeded(seed);
while at < n {
at = n.min(at + rng.below(37) + 1);
ends.push(at);
}
},
}
ends
}

pub(crate) fn same_stream(got: &Log, want: &Log) {
assert!(!got.bad_width);
assert_eq!(got.in_row, 0);
assert!(!want.bad_width);
assert_eq!(want.in_row, 0);
assert!(got.cells == want.cells);
assert!(got.options == want.options);
assert_eq!(got.rows.len() as u64, want.rows.len() as u64);
assert_eq!(got.spans.len() as u64, want.spans.len() as u64);
for i in 0..got.rows.len() as u64 {
assert_eq!(got.rows[i as usize].line, want.rows[i as usize].line);
assert_eq!(got.rows[i as usize].fields, want.rows[i as usize].fields);
}
for i in 0..got.spans.len() as u64 {
let a = got.spans[i as usize];
let b = want.spans[i as usize];
assert!(a.quoting == b.quoting);
assert_eq!(a.end - a.start, b.end - b.start);
}
}

pub(crate) fn drain_pulls(r: &mut StreamReader, log: &mut Log, spans: &mut Vec<FieldSpan>) -> Result<(), Error> {
loop {
let step = r.next_row(spans)?;
if let StreamStep::Row(row) = step {
assert_eq!(row.fields, spans.len() as u64);
assert_eq!(row.line, r.line());
log_spans(log, r.buffer(), r.opts, row, spans);
} else {
assert_eq!(spans.len() as u64, 0);
assert!(step == (if r.is_finished() {
StreamStep::Eof
} else {
StreamStep::NeedMore
}));
break;
}
};
Ok(())
}

pub(crate) fn drain_scans(r: &mut StreamReader, log: &mut Log) -> Result<(), Error> {
loop {
let step = r.scan_row(log)?;
if let StreamStep::Row(row) = step {
assert!(log.rows[log.rows.len() - 1] == row);
} else {
assert!(step == (if r.is_finished() {
StreamStep::Eof
} else {
StreamStep::NeedMore
}));
break;
}
};
Ok(())
}

pub(crate) fn stream_match(data: &[u8], o: Options, chunks: Chunks) -> Result<(), Error> {
let ends = chunk_ends(data.len() as u64, chunks);
for &decode in [false, true].iter() {
let mut want = Log { decode, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let stats = scan_all(data, o, &mut want)?;
let mut a = StreamReader::new(o);
let mut b = StreamReader::new(o);
let mut c = StreamReader::new(o);
let mut d = StreamReader::new(o);
let mut pull = Log { decode, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let mut scan = Log { decode, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let mut push = Log { decode, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let mut spans: Vec<FieldSpan> = Vec::new();
let mut start: u64 = 0;
let mut rows: u64 = 0;
let mut fields: u64 = 0;
let mut counted: u64 = 0;
for &end in ends.iter() {
let part = &data[start as usize..end as usize];
a.feed(part);
b.feed(part);
drain_pulls(&mut a, &mut pull, &mut spans)?;
drain_scans(&mut b, &mut scan)?;
let res = c.feed_sink(part, &mut push)?;
rows += res.rows;
fields += res.fields;
counted += d.feed_count(part)?;
assert_eq!(rows, push.rows.len() as u64);
assert_eq!(fields, push.cells.len() as u64);
assert_eq!(res.line, c.line());
assert_eq!(counted, rows);
assert_eq!(a.consumed_bytes(), c.consumed_bytes());
assert_eq!(b.consumed_bytes(), c.consumed_bytes());
assert_eq!(d.buffered_bytes(), c.buffered_bytes());
assert_eq!(c.consumed_bytes() + c.buffered_bytes(), end);
start = end;
}
a.finish();
b.finish();
drain_pulls(&mut a, &mut pull, &mut spans)?;
drain_scans(&mut b, &mut scan)?;
let last = c.finish_sink(&mut push)?;
counted += d.finish_count()?;
assert_eq!(counted, stats.rows);
assert_eq!(rows + last.rows, stats.rows);
assert_eq!(fields + last.fields, stats.fields);
assert_eq!(last.line, stats.line);
assert_eq!(d.line(), stats.line);
assert_eq!(a.line(), stats.line);
assert_eq!(b.line(), stats.line);
assert_eq!(c.line(), stats.line);
assert_eq!(a.consumed_bytes(), data.len() as u64);
assert_eq!(b.consumed_bytes(), data.len() as u64);
assert_eq!(c.consumed_bytes(), data.len() as u64);
assert_eq!(d.consumed_bytes(), data.len() as u64);
if decode {
for &sp in want.spans.iter() {
if matches!(sp.quoting, Quoting::Escaped) && sp.end - sp.start > SCRATCH_INIT {
assert!(c.ubuf.overflow.capacity() as u64 >= sp.end - sp.start);
}
}
}
assert_eq!(a.buffered_bytes(), 0);
assert_eq!(b.buffered_bytes(), 0);
assert_eq!(c.buffered_bytes(), 0);
assert_eq!(d.buffered_bytes(), 0);
assert!(c.is_finished());
assert!(d.is_finished());
assert!(matches!(a.next_row(&mut spans)?, StreamStep::Eof));
assert!(c.finish_sink(&mut push)? == (ScanStats { rows: 0, fields: 0, line: stats.line }));
same_stream(&pull, &want);
same_stream(&scan, &want);
same_stream(&push, &want);
}
Ok(())
}

pub(crate) fn dialect_bytes(data: &[u8], o: Options) -> Vec<u8> {
let mut out = data.to_vec();
for b in out.iter_mut() {
if *b == b',' {
*b = o.delimiter;
} else if *b == b'"' {
*b = o.quote;
}
}
out
}

#[test]
fn streaming_callbacks_and_pulls_preserve_raw_and_decoded_bytes_in_four_dialects() {
rt::testing::check(|| {
for &o in [RFC, STRICT, TSV, SEMI].iter() {
let data = dialect_bytes(b"x,\"a\r\nb\"\"c,d\ne\rf\"\r\nz,w\r\xff,\x80\0\nlast", o);
for &size in [1u64, 2, 3, 7, 16, 31, 64, 1024].iter() {
stream_match(&data, o, Chunks::Every(size))?;
}
}
let loose = *b"a\"b,c\"d\"e\r\n\"f\"g,h\n\"i\"\"j\"k,l";
let wide = rt::str_concat(&rt::text::repeat("x,", 79), "y\n");
let long = rt::text::repeat("a\"\"b", 1100);
let big = rt::text(&[&wide, &"\"", &long, &"\"\n"]).as_bytes().to_vec();
for &size in [1u64, 64, 8192].iter() {
stream_match(&loose, RFC, Chunks::Every(size))?;
stream_match(b",,\n\"\"\n", Options { max_field_bytes: 0, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Chunks::Every(size))?;
stream_match(&loose, Options { max_field_bytes: u64::MAX, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Chunks::Every(size))?;
stream_match(b"\n\r\n", Options { max_fields_per_row: 0, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, Chunks::Every(size))?;
stream_match(&big, RFC, Chunks::Every(size))?;
}
stream_match(&"é,東京\n\"🪶\",µ\n".as_bytes().to_vec(), RFC, Chunks::Every(1))?;
for &o in [Options { delimiter: b'\n', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Options { quote: b'\n', delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }].iter() {
for cut in 0u64..5 {
stream_match(b"a\r\nb", o, Chunks::Split(cut))?;
}
}
Ok(())
});
}

#[test]
fn seeded_multiblock_records_agree_across_random_and_fixed_feeds() {
fn run(seed: u64) -> TestResult {
let mut r = rt::rand::seeded(seed);
for &o in [RFC, STRICT, TSV, SEMI].iter() {
for trial in 0u64..8 {
let mut data: Vec<u8> = Vec::new();
for i in 0..1 + r.below(28) {
for j in 0..r.below(7) {
if j > 0 {
data.push(b',');
}
let v = rt::text(&[&"v", &i, &".", &j]).as_bytes().to_vec();
let cells: [&[u8]; 5] = [&b"abc"[..], &b"\"a,b\"\"c\r\nd\""[..], &b"\"\""[..], &b"\xff\0"[..], &v[..]];
data.extend_from_slice(cells[r.below(5) as usize]);
}
let ends: [&[u8]; 3] = [&b"\r"[..], &b"\n"[..], &b"\r\n"[..]];
data.extend_from_slice(ends[r.below(3) as usize]);
}
if trial % 2 == 0 {
data.extend_from_slice(b"last");
}
let bytes = dialect_bytes(&data, o);
stream_match(&bytes, o, Chunks::Random(r.below(65536)))?;
stream_match(&bytes, o, Chunks::Every(23))?;
stream_match(&bytes, o, Chunks::Every(64))?;
stream_match(&bytes, o, Chunks::Every((bytes.len() as u64).max(1)))?;
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn every_two_part_split_commits_complete_rows_once_and_finish_is_idempotent() {
rt::testing::check(|| {
let input = *b"\na,b\r\n\"a\"\"x\r\ny\",c\rz\n\nend";
for cut in 0..input.len() as u64 + 1 {
stream_match(&input, STRICT, Chunks::Split(cut))?;
}
stream_match(b"", RFC, Chunks::Split(0))?;
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadMode {
Pull,
Scan,
Push,
Count,
}

pub(crate) fn stream_fault(data: &[u8], o: Options, chunks: Chunks, mode: ReadMode) -> Result<(), Error> {
let mut r = StreamReader::new(o);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut noop = NoopSink {  };
let mut at: u64 = 0;
let ends = chunk_ends(data.len() as u64, chunks);
for i in 0..ends.len() as u64 + 1 {
let eof = i == ends.len() as u64;
let end = if eof {
at
} else {
ends[i as usize]
};
let part = &data[at as usize..end as usize];
match mode {
ReadMode::Pull => {
if eof {
r.finish();
} else {
r.feed(part);
}
while let StreamStep::Row(row) = r.next_row(&mut spans)? {
if row.next == r.buffer().len() as u64 {
break;
}
}
},
ReadMode::Scan => {
if eof {
r.finish();
} else {
r.feed(part);
}
while let StreamStep::Row(row) = r.scan_row(&mut noop)? {
if row.next == r.buffer().len() as u64 {
break;
}
}
},
ReadMode::Push => {
let _stats = if eof {
r.finish_sink(&mut noop)?
} else {
r.feed_sink(part, &mut noop)?
};
},
ReadMode::Count => {
let _rows = if eof {
r.finish_count()?
} else {
r.feed_count(part)?
};
},
}
at = end;
}
Ok(())
}

pub(crate) fn split_errors(data: &[u8], o: Options, want: Error) {
let mut noop = NoopSink {  };
assert!(matches!(scan_all(data, o, &mut noop), Err(e) if e == want));
for &mode in [ReadMode::Pull, ReadMode::Scan, ReadMode::Push, ReadMode::Count].iter() {
for &size in [1u64, 2, 3, 7, 64].iter() {
assert!(matches!(stream_fault(data, o, Chunks::Every(size), mode), Err(e) if e == want));
}
for cut in 0..data.len() as u64 + 1 {
assert!(matches!(stream_fault(data, o, Chunks::Split(cut), mode), Err(e) if e == want));
}
}
}

#[test]
fn all_stream_modes_retain_global_error_coordinates_at_every_split() {
rt::testing::check(|| {
split_errors(b"a,b\r\nc,\"open", STRICT, Error::UnclosedQuote { line: 2, offset: 8 });
split_errors(b"x\nab\"cd\n", STRICT, Error::BareQuote { line: 2, offset: 5 });
split_errors(b"x\n\"a\r\nb\"z", STRICT, Error::TrailingAfterQuote { line: 3, offset: 9 });
split_errors(b"a;b\r\n'a''b'z", SEMI, Error::TrailingAfterQuote { line: 2, offset: 12 });
split_errors(b"x\r\np,abcd\n", Options { max_field_bytes: 3, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Error::FieldTooLarge { line: 2, offset: 6 });
split_errors(b"x,y\n1,2,3\n", Options { max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, Error::TooManyFields { line: 2, offset: 9 });
let cap = Options { strict_quotes: true, max_field_bytes: 4, delimiter: b',', quote: b'"', max_fields_per_row: 65_536, track_lines: true };
split_errors(b"ab\"defgh\r\n", cap, Error::BareQuote { line: 1, offset: 3 });
split_errors(b"abcd\"fgh\r\n", cap, Error::FieldTooLarge { line: 1, offset: 1 });
split_errors(b"ok\n\"a\nb", RFC, Error::UnclosedQuote { line: 2, offset: 4 });
let five = Options { max_field_bytes: 5, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let large = Error::FieldTooLarge { line: 2, offset: 4 };
split_errors(b"ok\n\"1234\"x\n", five, large);
split_errors(b"ok\n\"123456\n", five, large);
let mut r = StreamReader::new(five);
let mut skip = NoopSink {  };
assert_eq!(r.feed_sink(b"ok\n\"12345", &mut skip)?.rows, 1);
assert!(matches!(r.feed_sink(b"6", &mut skip), Err(e) if e == large));
let data = *b"ok\r\n'abcd''";
let semi = Options { delimiter: b';', quote: b'\'', max_field_bytes: 4, strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
for cut in 5..data.len() as u64 {
let mut reader = StreamReader::new(semi);
assert_eq!(reader.feed_sink(&data[..cut as usize], &mut skip)?.rows, 1);
let fault = reader.feed_sink(&data[cut as usize..data.len()], &mut skip);
assert!(matches!(fault, Err(Error::FieldTooLarge { line: 2, offset: 5 })));
}
Ok(())
});
}

#[test]
fn split_probes_resume_quoted_fields_and_reset_on_a_repeated_error() {
rt::testing::check(|| {
let input = *b"a,\"b\nc\"\"d\"\n";
for &cut in [5u64, 7].iter() {
let mut r = StreamReader::new(STRICT);
let mut sink = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
assert_eq!(r.feed_sink(&input[..cut as usize], &mut sink)?.rows, 0);
assert_eq!(r.buffered_bytes(), cut);
assert_eq!(r.feed_sink(&input[cut as usize..input.len()], &mut sink)?.rows, 1);
assert!(&sink.cells[1] == b"b\nc\"d");
stream_match(&input, STRICT, Chunks::Split(cut))?;
}
let mut r = StreamReader::new(STRICT);
let mut spans: Vec<FieldSpan> = Vec::new();
r.feed(b"ok,\"a");
assert!(matches!(r.next_row(&mut spans)?, StreamStep::NeedMore));
assert!(r.probe_active);
r.feed(b"\"x\n");
let want = Error::TrailingAfterQuote { line: 1, offset: 7 };
for i in 0u64..2 {
assert!(matches!(r.next_row(&mut spans), Err(e) if e == want));
assert!(!r.probe_active);
assert_eq!(spans.len() as u64, 0);
}
let pushed = stream_fault(b"ok,\"a\"x\n", STRICT, Chunks::Split(5), ReadMode::Push);
assert!(matches!(pushed, Err(e) if e == want));
let mut reader = StreamReader::new(STRICT);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert_eq!(reader.feed_sink(b"\"a", &mut log)?.rows, 0);
let err = Error::TrailingAfterQuote { line: 1, offset: 4 };
assert!(matches!(reader.feed_sink(b"\"x", &mut log), Err(e) if e == err));
assert!(!reader.probe_active);
assert!(matches!(reader.next_row(&mut spans), Err(e) if e == err));
Ok(())
});
}

#[test]
fn drains_pulls_and_push_calls_share_one_row_position() {
rt::testing::check(|| {
let mut r = StreamReader::new(RFC);
let mut sink = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
r.feed(b"a,b\nc\r\n\"d\n");
assert!(r.drain_sink(&mut sink)? == (ScanStats { rows: 2, fields: 3, line: 3 }));
assert_eq!(r.buffered_bytes(), 3);
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(matches!(r.next_row(&mut spans)?, StreamStep::NeedMore));
r.feed(b"e\",\"f\"\"g\"\nh,");
let step = r.next_row(&mut spans)?;
assert!(matches!(step, StreamStep::Row(row) if row.line == 5));
assert!(matches!(spans[0].quoting, Quoting::Quoted));
assert!(matches!(spans[1].quoting, Quoting::Escaped));
assert!(spans[0].slice(r.buffer()) == b"d\ne");
assert!(spans[1].slice(r.buffer()) == b"f\"\"g");
if let StreamStep::Row(row) = step {
log_spans(&mut sink, r.buffer(), RFC, row, &spans);
}
assert!(r.drain_sink(&mut sink)? == (ScanStats { rows: 0, fields: 0, line: 5 }));
assert_eq!(r.buffered_bytes(), 2);
let head = r.feed_sink(b"i\nlast", &mut sink)?;
assert!(head == (ScanStats { rows: 1, fields: 2, line: 6 }));
assert!(r.finish_sink(&mut sink)? == (ScanStats { rows: 1, fields: 1, line: 6 }));
let mut want = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let stats = scan_all(b"a,b\nc\r\n\"d\ne\",\"f\"\"g\"\nh,i\nlast", RFC, &mut want)?;
assert_eq!(stats.rows, 5);
assert_eq!(stats.fields, 8);
same_stream(&sink, &want);
Ok(())
});
}

#[test]
fn owned_pulls_survive_needmore_and_compaction_of_a_held_record() {
rt::testing::check(|| {
for &n in [3u64, 4200].iter() {
let first = rt::text::repeat("a", n);
let data = rt::text(&[&first, &";'b''c'\nnext;"]).as_bytes().to_vec();
let mut r = StreamReader::new(SEMI);
let mut rec = OwnedRecord::new();
r.feed(&data);
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Row(row) if row.fields == 2));
assert!(matches!(r.next_record(&mut rec)?, StreamStep::NeedMore));
assert!(rec.field(0) == &first.as_bytes().to_vec());
assert!(rec.field(1) == b"b'c");
r.feed(b"'last'");
if n > 4096 {
assert_eq!(r.buffer().len() as u64, 11);
}
assert!(matches!(r.next_record(&mut rec)?, StreamStep::NeedMore));
assert!(rec.field(0) == &first.as_bytes().to_vec());
assert!(rec.field(1) == b"b'c");
r.finish();
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Row(row) if row.line == 2));
assert!(rec.field(0) == b"next");
assert!(rec.field(1) == b"last");
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Eof));
}
Ok(())
});
}

#[test]
fn fragmented_comments_discard_bytes_immediately_except_for_a_trailing_cr() {
rt::testing::check(|| {
let mut r = StreamReader::new(STRICT);
r.feed(b"#");
let fragment = rt::text::repeat("\"", 8192).as_bytes().to_vec();
for i in 0u64..32 {
assert!(!r.skip_comments(b'#'));
assert_eq!(r.buffered_bytes(), 0);
r.feed(&fragment);
}
assert!(!r.skip_comments(b'#'));
assert_eq!(r.buffered_bytes(), 0);
r.feed(b"\r");
assert!(!r.skip_comments(b'#'));
assert_eq!(r.buffered_bytes(), 1);
r.feed(b"\n\"#a\n#b\",c\n#last");
assert!(r.skip_comments(b'#'));
assert_eq!(r.line(), 2);
let mut rec = OwnedRecord::new();
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Row(row) if row.line == 4));
assert!(rec.field(0) == b"#a\n#b");
assert!(!r.skip_comments(b'#'));
r.finish();
assert!(r.skip_comments(b'#'));
assert_eq!(r.buffered_bytes(), 0);
assert_eq!(r.line(), 4);
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Eof));
Ok(())
});
}

#[test]
fn comments_skip_physical_lines_at_every_cut_and_between_counted_rows() {
rt::testing::check(|| {
let o = Options { delimiter: b';', strict_quotes: true, quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };
let data = *b"#\"unclosed\r\n#second\r\"a\n#b\";c\n#ignored\nlast;#value\n";
for cut in 0..data.len() as u64 + 1 {
let mut r = StreamReader::new(o);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let mut at: u64 = 0;
for &end in [cut, data.len() as u64].iter() {
r.feed(&data[at as usize..end as usize]);
while r.skip_comments(b'#') {
if matches!(r.scan_row(&mut log)?, StreamStep::NeedMore) {
break;
}
}
at = end;
}
r.finish();
assert!(r.skip_comments(b'#'));
assert!(matches!(r.scan_row(&mut log)?, StreamStep::Eof));
assert_eq!(log.rows.len() as u64, 2);
assert_eq!(log.rows[0].line, 5);
assert_eq!(log.rows[1].line, 7);
assert!(&log.cells[0] == b"a\n#b");
assert!(&log.cells[1] == b"c");
assert!(&log.cells[2] == b"last");
assert!(&log.cells[3] == b"#value");
assert_eq!(r.consumed_bytes(), data.len() as u64);
}
let mut r = StreamReader::new(o);
let mut rows: u64 = 0;
for i in 0..data.len() as u64 {
r.feed(&data[i as usize..(i + 1) as usize]);
if r.skip_comments(b'#') {
rows += r.feed_count(b"")?;
}
}
rows += r.finish_count()?;
assert_eq!(rows, 2);
assert_eq!(r.line(), 7);
assert_eq!(r.consumed_bytes(), data.len() as u64);
let mut split = StreamReader::new(STRICT);
split.feed(b"#first\r");
assert!(!split.skip_comments(b'#'));
split.feed(b"\n#second\na");
assert!(split.skip_comments(b'#'));
assert_eq!(split.line(), 3);
assert_eq!(split.feed_count(b",b")?, 0);
assert_eq!(split.feed_count(b",c\n")?, 1);
assert_eq!(split.finish_count()?, 0);
assert_eq!(split.line(), 4);
Ok(())
});
}

pub(crate) fn boundary_corpus() -> Vec<u8> {
let mut data: Vec<u8> = Vec::new();
for n in 58u64..71 {
let pad = rt::text::repeat("x", n);
data.extend_from_slice(&rt::text(&[&pad, &",\"a\"\"b\r\nc\rd\ne\"\r\n"]).as_bytes().to_vec());
}
let big = rt::text::repeat("y", 300);
let half = rt::text::repeat("q", 150);
data.extend_from_slice(&rt::text(&[&big, &",\"", &half, &"\"\"", &half, &"\"\r"]).as_bytes().to_vec());
data.extend_from_slice(&rt::text::repeat("\"q\"\"r\",\"q,r\",z,z,z,", 18).as_bytes().to_vec());
let at_37__ = data.len() - 1;
data[at_37__] = b'\n';
data.extend_from_slice(&rt::str_concat(&rt::text::repeat("z,", 89), "x\n").as_bytes().to_vec());
data
}

#[test]
fn block_seams_preserve_multiline_large_escaped_and_wide_streamed_rows() {
rt::testing::check(|| {
let data = boundary_corpus();
let mut sink = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let stats = scan_all(&data, RFC, &mut sink)?;
assert_eq!(stats.rows, 16);
assert_eq!(stats.fields, 208);
assert_eq!(sink.cells[26].len() as u64, 300);
assert_eq!(sink.cells[27].len() as u64, 301);
assert_eq!(count_rows(&data, RFC)?, stats.rows);
for &size in [1u64, 3, 7, 16, 31, 64, 65, 127, 128, 1024].iter() {
stream_match(&data, RFC, Chunks::Every(size))?;
}
for size in 1u64..15 {
count_chunks(&data, RFC, size, stats)?;
}
Ok(())
});
}

pub(crate) fn bytewise_rows() -> Result<(), Error> {
let _steps = rt::steps::StepBudget::new(250_000_000);
let line = rt::str_concat(&rt::text::repeat("a", 96), "\n");
let quoted = rt::str_concat(&rt::text::repeat(&line, 42), &rt::text::repeat("a", 22));
let plain = rt::text::repeat("x", 4096);
assert_eq!(quoted.len() as u64, 4096);
let data = rt::text(&[&"\"", &quoted, &"\"\n", &plain, &"\n"]).as_bytes().to_vec();
stream_match(&data, STRICT, Chunks::Every(1))
}

pub(crate) fn compaction_run() -> Result<(), Error> {
let _steps = rt::steps::StepBudget::new(300_000_000);
assert_eq!(STREAM_COMPACT_MIN, 4096);
let pad = rt::text::repeat("p", 28);
let mut data: Vec<u8> = Vec::new();
for i in 0u64..1600 {
let end = if i % 2 == 0 {
"\n"
} else {
"\r\n"
};
let cell = if i % 2 == 0 {
"\"a\"\"b\""
} else {
"\"x\"\"y\""
};
data.extend_from_slice(&rt::text(&[&i, &",", &pad, &",", &cell, &end]).as_bytes().to_vec());
}
let mut r = StreamReader::new(STRICT);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut at: u64 = 0;
let mut seen: u64 = 0;
let mut below_min = false;
let mut below_half = false;
let mut compacted = false;
loop {
if at < data.len() as u64 {
let end = if at == 0 {
8192
} else {
(at + 47).min(data.len() as u64)
};
let old = r.buffer().len() as u64;
let unread = r.buffered_bytes();
let consumed = old - unread;
r.feed(&data[at as usize..end as usize]);
if unread > 0 && consumed > 0 {
if consumed >= 4096 && consumed >= unread {
assert_eq!(r.buffer().len() as u64, unread + end - at);
compacted = true;
} else {
assert_eq!(r.buffer().len() as u64, old + end - at);
if consumed < 4096 && consumed >= unread {
below_min = true;
}
if consumed >= 4096 && consumed < unread {
below_half = true;
}
}
}
at = end;
} else {
r.finish();
}
let before = seen;
for i in 0u64..4 {
let step = r.next_row(&mut spans)?;
if let StreamStep::Row(row) = step {
assert_eq!(row.line, seen + 2);
assert_eq!(row.fields, 3);
assert!(spans[0].slice(r.buffer()) == &rt::text(&[&seen]).as_bytes().to_vec());
assert!(spans[1].slice(r.buffer()) == &pad.as_bytes().to_vec());
let want = if seen % 2 == 0 {
*b"a\"\"b"
} else {
*b"x\"\"y"
};
assert!(spans[2].slice(r.buffer()) == &want);
assert!(matches!(spans[2].quoting, Quoting::Escaped));
seen += 1;
} else {
break;
}
}
if r.is_finished() {
if r.buffered_bytes() == 0 {
break;
}
assert!(seen > before);
}
}
assert!(below_min);
assert!(below_half);
assert!(compacted);
assert_eq!(seen, 1600);
assert_eq!(r.consumed_bytes(), data.len() as u64);
assert!(matches!(r.next_row(&mut spans)?, StreamStep::Eof));
let mut small = StreamReader::new(STRICT);
small.feed(b"x,y\n");
assert!(matches!(small.next_row(&mut spans)?, StreamStep::Row(row) if row.fields == 2));
assert_eq!(small.buffer().len() as u64, 4);
assert_eq!(small.buffered_bytes(), 0);
small.feed(b"");
assert_eq!(small.buffer().len() as u64, 0);
assert_eq!(small.consumed_bytes(), 4);
let mut mixed = StreamReader::new(STRICT);
mixed.feed(&data[..8192]);
assert!(matches!(mixed.next_row(&mut spans)?, StreamStep::Row(row) if row.fields == 3));
mixed.feed(&data[8192..8200]);
assert!(mixed.buffer().len() as u64 > mixed.buffered_bytes());
mixed.feed(&data[8200..]);
let mut skip = NoopSink {  };
let body = mixed.drain_sink(&mut skip)?;
let tail = mixed.finish_sink(&mut skip)?;
assert_eq!(1 + body.rows + tail.rows, 1600);
assert_eq!(mixed.consumed_bytes(), data.len() as u64);
Ok(())
}

#[test]
fn bytewise_multiline_and_plain_pulls_stay_linear_at_four_kib() {
rt::testing::check(|| {
bytewise_rows()?;
Ok(())
});
}

#[test]
fn interleaved_small_feeds_compact_only_after_consuming_half_and_four_kib() {
rt::testing::check(|| {
compaction_run()?;
Ok(())
});
}

#[test]
fn incomplete_quoted_rows_emit_no_callbacks_before_the_terminator() {
rt::testing::check(|| {
let mut a = StreamReader::new(RFC);
let mut b = StreamReader::new(RFC);
let mut scan = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let mut push = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let prefix = *b"first,\"ab";
a.feed(&prefix);
assert!(matches!(a.scan_row(&mut scan)?, StreamStep::NeedMore));
assert_eq!(a.buffered_bytes(), prefix.len() as u64);
assert_eq!(scan.cells.len() as u64, 0);
assert_eq!(scan.rows.len() as u64, 0);
sink_chunk(&mut b, &mut push, &prefix, ScanStats { rows: 0, fields: 0, line: 1 }, prefix.len() as u64)?;
a.feed(b"cd\"\n");
assert!(matches!(a.scan_row(&mut scan)?, StreamStep::Row(row) if row.fields == 2));
sink_chunk(&mut b, &mut push, b"cd\"\n", ScanStats { rows: 1, fields: 2, line: 2 }, 0)?;
same_log(&scan, &push);
assert!(&scan.cells[0] == b"first");
assert!(&scan.cells[1] == b"abcd");
assert!(matches!(a.scan_row(&mut scan)?, StreamStep::NeedMore));
assert_eq!(scan.rows.len() as u64, 1);
Ok(())
});
}

#[test]
fn decoded_pulls_defer_scratch_until_a_complete_escaped_row() {
rt::testing::check(|| {
assert_eq!(SCRATCH_INIT, 4160);
let mut r = StreamReader::new(STRICT);
let mut log = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
assert!(matches!(r.scan_row(&mut log)?, StreamStep::NeedMore));
assert_eq!(r.ubuf.scratch.capacity() as u64, 0);
r.feed(b"plain,row\nx,\"a\"\"");
assert!(matches!(r.scan_row(&mut log)?, StreamStep::Row(row) if row.fields == 2));
assert_eq!(r.ubuf.scratch.capacity() as u64, 0);
assert!(matches!(r.scan_row(&mut log)?, StreamStep::NeedMore));
assert_eq!(r.ubuf.scratch.capacity() as u64, 0);
r.feed(b"b\"\n");
assert!(matches!(r.scan_row(&mut log)?, StreamStep::Row(row) if row.fields == 2));
assert_eq!(r.ubuf.scratch.len() as u64, 4160);
assert_eq!(r.ubuf.overflow.capacity() as u64, 0);
escaped_cell(&log, 3, Unescape::Decode);
let mut bad = StreamReader::new(STRICT);
bad.feed(b"x,y\"\n");
assert!(matches!(bad.scan_row(&mut log), Err(Error::BareQuote { line: 1, offset: 4 })));
assert_eq!(log.cells.len() as u64, 4);
assert_eq!(bad.ubuf.scratch.capacity() as u64, 0);
assert_eq!(bad.ubuf.overflow.capacity() as u64, 0);
let mut empty = StreamReader::new(STRICT);
empty.finish();
assert!(matches!(empty.scan_row(&mut log)?, StreamStep::Eof));
assert_eq!(empty.ubuf.scratch.capacity() as u64, 0);
let mut plain = StreamReader::new(STRICT);
plain.feed(b"a,b");
plain.finish();
assert!(matches!(plain.scan_row(&mut log)?, StreamStep::Row(row) if row.fields == 2));
assert_eq!(plain.ubuf.scratch.capacity() as u64, 0);
assert_eq!(plain.ubuf.overflow.capacity() as u64, 0);
let mut carry = StreamReader::new(STRICT);
carry.feed(b"a,\"b");
assert_eq!(carry.feed_sink(b"c", &mut log)?.rows, 0);
assert_eq!(carry.ubuf.scratch.capacity() as u64, 0);
let stats = carry.feed_sink(b"\"\"d\"\n", &mut log)?;
assert!(stats == (ScanStats { rows: 1, fields: 2, line: 2 }));
assert!(&log.cells[log.cells.len() - 1] == b"bc\"d");
assert_eq!(carry.ubuf.scratch.len() as u64, 4160);
Ok(())
});
}

pub(crate) fn callback_lines(log: &Log, o: Options, lines: &[u64]) {
assert_eq!(log.rows.len() as u64, lines.len() as u64);
for i in 0..lines.len() as u64 {
assert_eq!(log.rows[i as usize].line, lines[i as usize]);
}
assert_eq!(log.options.len() as u64, log.cells.len() as u64);
assert!(!log.bad_width);
assert_eq!(log.in_row, 0);
for &got in log.options.iter() {
assert!(got == o);
}
}

#[test]
fn callbacks_receive_caller_options_while_stream_lines_stay_absolute() {
rt::testing::check(|| {
let data = *b"a,b\nc,d\r\n\"e\nf\",g\nh,i\n";
for &track in [true, false].iter() {
let o = Options { track_lines: track, strict_quotes: true, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };
let lines: [u64; 4] = [2, 3, 5, 6];
let expected: [u64; 4] = if track {
lines
} else {
[0u64; 4]
};
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let stats = scan_all(&data, o, &mut log)?;
assert_eq!(stats.line, expected[3]);
assert_eq!(log.options.len() as u64, 8);
callback_lines(&log, o, &expected);
let mut cur = Cursor::new(0, 1);
let mut walked = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
while let Some(row) = cur.scan_row(&data, o, &mut walked)? {
assert_eq!(cur.line, row.line);
}
same_log(&log, &walked);
callback_lines(&walked, o, &expected);
let mut r = StreamReader::new(o);
let mut push = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert_eq!(r.feed_sink(&data[..data.len() - 1], &mut push)?.line, 5);
assert_eq!(r.finish_sink(&mut push)?.line, 5);
assert_eq!(r.line(), 5);
assert_eq!(push.options.len() as u64, 8);
callback_lines(&push, o, &[2, 3, 5, 5]);
let mut scan = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let mut pull = StreamReader::new(o);
pull.feed(&data);
drain_scans(&mut pull, &mut scan)?;
assert_eq!(pull.line(), 6);
assert_eq!(scan.options.len() as u64, 8);
callback_lines(&scan, o, &lines);
let mut partial = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let err = scan_all(b"a,\"open", o, &mut partial);
assert!(matches!(err, Err(Error::UnclosedQuote { line: 1, offset: 3 })));
assert_eq!(partial.cells.len() as u64, 1);
assert!(&partial.cells[0] == b"a");
assert!(partial.options[0] == o);
assert_eq!(partial.rows.len() as u64, 0);
let mut pending = StreamReader::new(o);
let mut failed = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert_eq!(pending.feed_sink(b"a,\"open", &mut failed)?.fields, 0);
let eof = pending.finish_sink(&mut failed);
assert!(matches!(eof, Err(Error::UnclosedQuote { line: 1, offset: 3 })));
assert!(failed.cells == partial.cells);
assert!(failed.options == partial.options);
assert_eq!(failed.rows.len() as u64, 0);
let plain = rt::text::repeat("abcdefghij,klmnopqrstu\n", 20).as_bytes().to_vec();
let mut all = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert_eq!(scan_all(&plain, o, &mut all)?.rows, 20);
let mut c = Cursor::new(0, 1);
let mut via = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
while let Some(row) = c.scan_row(&plain, o, &mut via)? {
assert_eq!(c.line, row.line);
}
same_log(&all, &via);
assert_eq!(via.options.len() as u64, 40);
for &got in via.options.iter() {
assert!(got == o);
}
for i in 0u64..20 {
assert_eq!(via.rows[i as usize].line, (if track {
i + 2
} else {
0
}));
}
let mut direct = StreamReader::new(o);
let mut sent = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
sink_chunk(&mut direct, &mut sent, &plain, ScanStats { rows: 20, fields: 40, line: 21 }, 0)?;
for i in 0u64..20 {
assert_eq!(sent.rows[i as usize].line, i + 2);
}
assert!(sent.options == via.options);
assert_eq!(direct.feed_sink(b"bad,\"unclosed", &mut sent)?.fields, 0);
assert_eq!(sent.cells.len() as u64, 40);
let end = direct.finish_sink(&mut sent);
assert!(matches!(end, Err(e) if e == (Error::UnclosedQuote { line: 21, offset: plain.len() as u64 + 5 })));
assert_eq!(sent.cells.len() as u64, 41);
assert!(&sent.cells[40] == b"bad");
assert!(sent.options[40] == o);
assert_eq!(sent.rows.len() as u64, 20);
let mut rows = StreamReader::new(o);
let mut spans: Vec<FieldSpan> = Vec::new();
rows.feed(b"a,b\n\"m\nn\",c\nok,\"q\"bad\n");
rows.finish();
assert!(rows.next_row(&mut spans)? == (StreamStep::Row(Row { next: 4, fields: 2, line: 2 })));
assert!(rows.next_row(&mut spans)? == (StreamStep::Row(Row { next: 12, fields: 2, line: 4 })));
let failure = rows.next_row(&mut spans);
assert!(matches!(failure, Err(Error::TrailingAfterQuote { line: 4, offset: 19 })));
assert_eq!(spans.len() as u64, 0);
let mut carry = StreamReader::new(o);
let mut log2 = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert_eq!(carry.feed_sink(b"a,b", &mut log2)?.rows, 0);
assert_eq!(carry.feed_sink(b",c\n", &mut log2)?.line, 2);
let bare = carry.feed_sink(b"ok,ab\"cd\n", &mut log2);
assert!(matches!(bare, Err(Error::BareQuote { line: 2, offset: 12 })));
assert_eq!(log2.cells.len() as u64, 3);
callback_lines(&log2, o, &[2]);
let pad = rt::text::repeat("p", 150);
let mut reader = StreamReader::new(o);
reader.feed(&rt::text(&[&pad, &",z\n\"a\nb\",c\nok,\"x\"tail\n"]).as_bytes().to_vec());
reader.finish();
let mut logged = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert!(matches!(reader.scan_row(&mut logged)?, StreamStep::Row(row) if row.line == 2));
assert!(matches!(reader.scan_row(&mut logged)?, StreamStep::Row(row) if row.line == 4));
let bad = reader.scan_row(&mut logged);
assert!(matches!(bad, Err(Error::TrailingAfterQuote { line: 4, offset: 168 })));
assert_eq!(logged.cells.len() as u64, 4);
callback_lines(&logged, o, &[2, 4]);
}
Ok(())
});
}

pub(crate) fn pending_cycle() -> u64 {
let mut p = stream_state_new();
for i in 0u64..64 {
stream_state_push(&mut p, FieldSpan { start: 3 * i, end: 3 * i + 2, quoting: Quoting::Plain });
}
if p.spilled || !p.all_plain || p.len != 64 {
return 1;
}
let last = FieldSpan { start: 193, end: 200, quoting: Quoting::Quoted };
stream_state_push(&mut p, last);
if !p.spilled || p.all_plain || Pending::len(&p) != 65 {
return 2;
}
if p.span(64) != last {
return 3;
}
for i in 0u64..64 {
let want = FieldSpan { start: 3 * i, end: 3 * i + 2, quoting: Quoting::Plain };
if p.span(i) != want {
return 4 + i;
}
}
stream_state_clear(&mut p);
if p.spilled || !p.all_plain || Pending::len(&p) != 0 || !p.spill.is_empty() {
return 68;
}
for i in 0u64..64 {
stream_state_push(&mut p, FieldSpan { start: 10 + i, end: 11 + i, quoting: Quoting::Plain });
}
if p.spilled || !p.all_plain || Pending::len(&p) != 64 {
return 69;
}
for i in 0u64..64 {
let want = FieldSpan { start: 10 + i, end: 11 + i, quoting: Quoting::Plain };
if p.span(i) != want {
return 70 + i;
}
}
let extra = FieldSpan { start: 74, end: 75, quoting: Quoting::Plain };
stream_state_push(&mut p, extra);
if !p.spilled || !p.all_plain || p.spill.len() != 65 || Pending::len(&p) != 65 {
return 134;
}
let first = FieldSpan { start: 10, end: 11, quoting: Quoting::Plain };
if p.span(0) != first {
return 135;
}
if p.span(64) != extra {
return 136;
}
0
}

pub(crate) static PENDING_RESULT: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| pending_cycle());

#[test]
fn pending_spans_spill_on_field_65_and_reset_inline_at_compile_time_and_runtime() {
rt::testing::check(|| {
assert_eq!((*PENDING_RESULT), 0);
assert_eq!(pending_cycle(), 0);
Ok(())
});
}
