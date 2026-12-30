//! `pkg/csv/count_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_csv::*;
#[allow(unused_imports)]
use crate::tests_escape::*;
#[allow(unused_imports)]
use crate::tests_grammar::*;
#[allow(unused_imports)]
use crate::tests_projected::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

#[test]
fn chunk_hints_choose_a_late_lf_or_the_full_slice() {
rt::testing::check(|| {
assert_eq!(chunk_cut(b""), 0);
assert_eq!(chunk_cut(b"no newline"), 10);
assert_eq!(chunk_cut(b"a\nbcdef"), 7);
assert_eq!(chunk_cut(b"abc\nde"), 4);
assert_eq!(chunk_cut(b"abc\nx\ny"), 6);
assert_eq!(chunk_cut(b"abc\n"), 4);
assert_eq!(chunk_cut(&rt::str_concat(&rt::text::repeat("z", 70), "\nabc").as_bytes().to_vec()), 71);
assert_eq!(chunk_cut(b"ab\ncde"), 6);
let head = rt::text::repeat("a", 120);
assert_eq!(chunk_cut(&rt::text(&[&head, &"\n12345678901234567890"]).as_bytes().to_vec()), 121);
Ok(())
});
}

pub(crate) fn checkpoints(data: &[u8], size: u64, stride: u64) -> Result<(), Error> {
let mut starts: Vec<u64> = Vec::new();
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut total: u64 = 0;
while cur.at < data.len() as u64 {
if total % stride == 0 {
starts.push(13 + cur.at);
}
assert!(matches!(cur.next_row(data, RFC, &mut spans)?, Some(row) if row.next == cur.at));
total += 1;
}
let mut full: Vec<u64> = Vec::new();
let all = index_rows_prefix(data, 0, 1, RFC, true, stride, 0, 13, &mut full)?;
assert_eq!(all.rows, total);
assert_eq!(all.consumed, data.len() as u64);
assert_eq!(all.line, cur.line);
assert!(full == starts);
let mut offsets: Vec<u64> = Vec::new();
let mut at: u64 = 0;
let mut line: u64 = 1;
let mut rows: u64 = 0;
let mut end: u64 = 0;
while end < data.len() as u64 {
end = (end + size).min(data.len() as u64);
let part = &data[at as usize..end as usize];
let eof = end == data.len() as u64;
let res = index_rows_prefix(part, 0, line, RFC, eof, stride, rows, 13 + at, &mut offsets)?;
assert!(res == count_rows_prefix(part, 0, line, RFC, eof)?);
let mut pos: u64 = 0;
for i in 0..res.rows {
let Some(row) = parse_row(part, pos, RFC, line, &mut spans)? else { panic!("pattern assertion failed") };
pos = row.next;
line = row.line;
}
assert_eq!(pos, res.consumed);
assert_eq!(line, res.line);
at += pos;
rows += res.rows;
}
assert_eq!(rows, total);
assert_eq!(at, data.len() as u64);
assert_eq!(line, cur.line);
assert!(offsets == starts);
Ok(())
}

#[test]
fn chunked_checkpoints_honor_byte_and_row_bases_through_multiline_carries() {
rt::testing::check(|| {
let data = *b"a,b\r\n\"a\r\n\"\"b\",c\n\r\n\"\"\n\xff,\0\nbare\rlast";
for size in 1..data.len() as u64 + 1 {
checkpoints(&data, size, 1)?;
}
let prefix = rt::text::repeat("abcdefghijklmnop,qrstuvwxyz,1234567890\n", 40);
let group = "\"a\nb\",c\r\n\"x\"\"y\",z\n";
let rows = rt::str_concat(&rt::str_concat(&prefix, &rt::text::repeat(group, 20)), "last").as_bytes().to_vec();
assert_eq!(count_rows(&rows, RFC)?, 81);
for &stride in [1u64, 2, 7, 16, 256].iter() {
checkpoints(&rows, 73, stride)?;
}
let tail = *b"\"abcd";
let o = Options { max_field_bytes: 4, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let mut offsets: Vec<u64> = Vec::new();
let res = index_rows_prefix(&tail, 0, 1, o, false, 1, 0, 0, &mut offsets)?;
assert!(res == (CountResult { consumed: 0, rows: 0, line: 1 }));
assert_eq!(offsets.len() as u64, 0);
let unclosed = index_rows_prefix(&tail, 0, 1, o, true, 1, 0, 0, &mut offsets);
assert!(matches!(unclosed, Err(Error::UnclosedQuote { line: 1, offset: 1 })));
let over = *b"\"abcde";
let early = index_rows_prefix(&over, 0, 1, o, false, 1, 0, 0, &mut offsets);
assert!(matches!(early, Err(Error::FieldTooLarge { line: 1, offset: 1 })));
let bad = index_rows_prefix(&over, 0, 1, o, true, 1, 0, 0, &mut offsets);
assert!(matches!(bad, Err(Error::FieldTooLarge { line: 1, offset: 1 })));
Ok(())
});
}

pub(crate) fn allocation_free_scan(data: &[u8], o: Options) -> Result<ScanStats, Error> {
let _budget = AllocBudget::new(0);
let mut sink = NoopSink {  };
scan_all(data, o, &mut sink)
}

pub(crate) fn linear_count(data: &[u8], o: Options) -> Result<u64, Error> {
let _steps = rt::steps::StepBudget::new(500_000_000);
let _budget = AllocBudget::new(0);
count_rows(data, o)
}

#[test]
fn dense_counts_scale_linearly_and_preserve_exact_fault_coordinates() {
rt::testing::check(|| {
let line = rt::str_concat(&rt::text::repeat(",", 64), "\n");
let mut data = rt::text::repeat(&line, 12_000).as_bytes().to_vec();
let o = Options { max_fields_per_row: 65, strict_quotes: true, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, track_lines: true };
assert_eq!(data.len() as u64, 780_000);
assert_eq!(linear_count(&data, o)?, 12_000);
let stats = allocation_free_scan(&data[..6500], o)?;
assert!(stats == (ScanStats { rows: 100, fields: 6500, line: 101 }));
let aligned = rt::str_concat("\"", &rt::text::repeat("a", 63));
let aligned_err = count_rows(&aligned.as_bytes().to_vec(), RFC);
assert!(matches!(aligned_err, Err(Error::UnclosedQuote { line: 1, offset: 1 })));
for tail in [Str::lit("\"open"), rt::str_concat(&rt::text::repeat("\"", 63), "a")].iter() {
data.extend_from_slice(&tail.as_bytes().to_vec());
let err = count_rows(&data, o);
assert!(matches!(err, Err(Error::UnclosedQuote { line: 12001, offset: 780001 })));
data.truncate(780_000);
}
assert_eq!(allocation_free_scan(b"\"a\"\"b\",c\n1,2\r\n", RFC)?.rows, 2);
let commas = rt::text::repeat(",", 64);
let extra = rt::text::repeat(",", 65);
let tail = rt::text::repeat("x", 64);
data.extend_from_slice(&rt::text(&[&extra, &"\n", &tail]).as_bytes().to_vec());
let err = count_rows(&data, o);
assert!(matches!(err, Err(Error::TooManyFields { line: 12001, offset: 780066 })));
let field70 = rt::text::repeat("y", 70);
let prefix = rt::text(&[&commas, &"\r\n\"a\nb\"\r", &field70, &commas, &"\r\n"]);
let mixed = rt::text(&[&prefix, &extra, &"\n", &tail]).as_bytes().to_vec();
let want = Error::TooManyFields { line: 5, offset: prefix.len() as u64 + 66 };
assert!(matches!(count_rows(&mixed, o), Err(e) if e == want));
assert!(matches!(allocation_free_scan(&mixed, o), Err(e) if e == want));
let a = rt::text::repeat("x", 63);
let b = rt::text::repeat("y", 140);
let c = rt::text::repeat("z", 330);
let mut triple = rt::text(&[&a, &"\n", &b, &"\n", &c]).as_bytes().to_vec();
let field = Options { max_field_bytes: 330, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
assert_eq!(count_rows(&triple, field)?, 3);
triple.push(b'z');
let large = count_rows(&triple, field);
assert!(matches!(large, Err(Error::FieldTooLarge { line: 3, offset: 206 })));
Ok(())
});
}

#[test]
fn prefix_counts_stop_at_incomplete_rows_under_tight_limits() {
rt::testing::check(|| {
let o = Options { max_field_bytes: 3, max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let mixed = count_rows_prefix(b"a,b\r\nx\n\"yz", 0, 1, o, false)?;
assert!(mixed == (CountResult { rows: 2, consumed: 7, line: 3 }));
let bare = count_rows_prefix(b"x\ry", 0, 1, o, false)?;
assert!(bare == (CountResult { rows: 1, consumed: 2, line: 2 }));
let pending = count_rows_prefix(b"x\ry\r", 0, 1, o, false)?;
assert!(pending == (CountResult { consumed: 2, rows: 1, line: 2 }));
let fields = count_rows_prefix(b"a,b,c\n", 0, 1, o, false);
assert!(matches!(fields, Err(Error::TooManyFields { line: 1, offset: 5 })));
let bytes = count_rows_prefix(b"abcd\n", 0, 1, o, false);
assert!(matches!(bytes, Err(Error::FieldTooLarge { line: 1, offset: 1 })));
Ok(())
});
}

#[test]
fn block_counters_reject_the_129th_column_and_retain_a_four_byte_tail() {
rt::testing::check(|| {
let o = Options { max_fields_per_row: 128, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true };
let mut input = rt::str_concat(&rt::text::repeat(",", 127), "\n").as_bytes().to_vec();
let valid = whole(&input, o)?;
assert_eq!(valid.cells.len() as u64, 128);
input[127] = b',';
input.push(b'\n');
all_fault(&input, o, Error::TooManyFields { line: 1, offset: 129 });
let mut reader = StreamReader::new(o);
assert!(matches!(reader.feed_count(&input), Err(Error::TooManyFields { line: 1, offset: 129 })));
let chunk = rt::str_concat(&rt::text::repeat("a,b,c\n", 128), "tail").as_bytes().to_vec();
let mut r = StreamReader::new(STRICT);
assert_eq!(r.feed_count(&chunk)?, 128);
assert_eq!(r.line(), 129);
assert_eq!(r.buffered_bytes(), 4);
let result = r.feed_count(b"\nab\"\n");
assert!(matches!(result, Err(Error::BareQuote { line: 130, offset: 776 })));
Ok(())
});
}

pub(crate) fn crlf_cut(data: &[u8], cut: u64, rows: u64, total: u64) -> Result<(), Error> {
let (pos, n, clean) = plain_count_crlf_prefix(data, b'"');
assert_eq!(pos, cut);
assert_eq!(n, rows);
assert!(clean == (cut == data.len() as u64));
assert_eq!(count_rows(data, RFC)?, total);
Ok(())
}

#[test]
fn crlf_counting_preserves_the_safe_cut_around_the_256_byte_block() {
rt::testing::check(|| {
let prefix = rt::text::repeat("abc,def,gh\r\n", 20);
let a = rt::str_concat(&prefix, "abc,def,gh\r\n\"x\"").as_bytes().to_vec();
assert_eq!(a.len() as u64, 255);
crlf_cut(&a, 252, 21, 22)?;
let b = rt::str_concat(&prefix, "abcdefgh,def,gh\r\n").as_bytes().to_vec();
assert_eq!(b.len() as u64, 257);
crlf_cut(&b, 257, 21, 21)?;
let c = rt::str_concat(&prefix, "abc,\"quoted\",z\r\n").as_bytes().to_vec();
crlf_cut(&c[..255], 240, 20, 21)?;
let d = rt::str_concat(&prefix, "abcdefgh,def,gh\r\n\"x\"\r\n").as_bytes().to_vec();
crlf_cut(&d, 257, 21, 22)?;
let bare = rt::str_concat(&prefix, "abc,def,gh\r\nabc\r\"q1\r\nq2\",z\r\n").as_bytes().to_vec();
assert_eq!(bare[255], b'\r');
crlf_cut(&bare, 252, 21, 23)?;
let split = rt::str_concat(&rt::str_concat(&prefix, "abcdefgh,def,gh\r\n\"q\",w\r\n"), &prefix).as_bytes().to_vec();
assert_eq!(split[255], b'\r');
assert_eq!(split[256], b'\n');
crlf_cut(&split, 240, 20, 42)?;
let mut clean = rt::str_concat(&prefix, &prefix).as_bytes().to_vec();
crlf_cut(&clean, 480, 40, 40)?;
clean.extend_from_slice(b"tail");
crlf_cut(&clean, 484, 40, 41)?;
Ok(())
});
}

pub(crate) fn count_chunks(data: &[u8], o: Options, size: u64, want: ScanStats) -> Result<(), Error> {
let mut r = StreamReader::new(o);
let mut rows: u64 = 0;
let mut at: u64 = 0;
while at < data.len() as u64 {
let end = (at + size).min(data.len() as u64);
rows += r.feed_count(&data[at as usize..end as usize])?;
assert_eq!(r.consumed_bytes() + r.buffered_bytes(), end);
at = end;
}
rows += r.finish_count()?;
assert_eq!(rows, want.rows);
assert_eq!(r.line(), want.line);
assert_eq!(r.consumed_bytes(), data.len() as u64);
assert_eq!(r.buffered_bytes(), 0);
Ok(())
}

#[test]
fn every_chunk_size_counts_mixed_terminators_and_preserves_strict_errors() {
rt::testing::check(|| {
let data = *b"a,b\r\n\"a\r\nb\",\"q\"\"r\"\nx\ry,z\nend";
let mut skip = NoopSink {  };
let want = scan_all(&data, STRICT, &mut skip)?;
assert_eq!(want.rows, 5);
for size in 1..data.len() as u64 {
count_chunks(&data, STRICT, size, want)?;
}
let mut r = StreamReader::new(STRICT);
assert_eq!(r.feed_count(b"a,b\r\n")?, 1);
assert!(matches!(r.feed_count(b"z\"\n"), Err(Error::BareQuote { line: 2, offset: 7 })));
let mut mixed = StreamReader::new(STRICT);
assert_eq!(mixed.feed_count(b"a,b\r\n\"one\r")?, 1);
let bad = mixed.feed_count(b"\ntwo\",b\nx\"y\n");
assert!(matches!(bad, Err(Error::BareQuote { line: 4, offset: 20 })));
Ok(())
});
}

#[test]
fn long_mixed_streams_count_identically_across_small_and_multi_block_chunks() {
rt::testing::check(|| {
let unit = "alpha,beta,gamma,delta\n1,2\r\n3,4\r5,6\n\"a\r\nb\",q\n";
let prefix = rt::text::repeat(unit, 18);
let pad = rt::text::repeat("p", 140);
let mut data = rt::text(&[&prefix, &pad, &"\nlast"]).as_bytes().to_vec();
let mut noop = NoopSink {  };
let want = scan_all(&data, STRICT, &mut noop)?;
assert_eq!(want.rows, 92);
for size in 1u64..514 {
count_chunks(&data, STRICT, size, want)?;
}
for &size in [1u64, 2, 3, 7, 63, 64, 65, 128, 255, 256, 257, 511, 512, 513].iter() {
stream_match(&data, STRICT, Chunks::Every(size))?;
}
assert!(data.len() > 500);
let offset = data.len() as u64 + 1;
data.push(b'"');
let fault = Error::BareQuote { line: want.line, offset };
all_fault(&data, STRICT, fault);
for &size in [1u64, 7, 64, 255, 256, 513, 1024].iter() {
let count = stream_fault(&data, STRICT, Chunks::Every(size), ReadMode::Count);
assert!(matches!(count, Err(e) if e == fault));
}
let bad = rt::str_concat(&rt::text::repeat("a,b,c,d\n", 65), "x,bad\"q,z").as_bytes().to_vec();
let mut shifted = StreamReader::new(STRICT);
assert_eq!(shifted.feed_sink(b"h,i\n", &mut noop)?.rows, 1);
assert_eq!(shifted.consumed_bytes(), 4);
assert_eq!(shifted.line(), 2);
let err = shifted.feed_sink(&bad, &mut noop);
assert!(matches!(err, Err(Error::BareQuote { line: 67, offset: 530 })));
let mut fresh = StreamReader::new(STRICT);
let direct = fresh.feed_sink(&bad, &mut noop);
assert!(matches!(direct, Err(Error::BareQuote { line: 66, offset: 526 })));
Ok(())
});
}

pub(crate) fn count_bytes(data: &[u8], o: Options) -> Result<(CountResult, u64), Error> {
let _steps = rt::steps::StepBudget::new(1_000_000_000);
let _budget = AllocBudget::new(32);
let mut r = StreamReader::new(o);
let mut rows: u64 = 0;
for i in 0..data.len() as u64 {
rows += r.feed_count(&data[i as usize..(i + 1) as usize])?;
if i == 65_536 {
if o.max_fields_per_row > 65_537 {
assert_eq!(r.plain_checked, 65_537);
} else {
assert!(r.probe_active);
}
}
}
let tail = r.finish_count()?;
Ok((CountResult { rows: rows + tail, consumed: r.consumed_bytes(), line: r.line() }, tail))
}

#[test]
fn one_byte_counts_remain_linear_for_long_fields_and_split_terminators() {
rt::testing::check(|| {
for &size in [70_000u64, 2048].iter() {
let field = rt::text::repeat("x", size);
for &end in ["\n", "\r\n", "\r"].iter() {
if size > 2048 && end != "\n" {
continue;
}
let data = rt::str_concat(&field, end).as_bytes().to_vec();
let want = CountResult { rows: 1, line: 2, consumed: data.len() as u64 };
let (got, tail) = count_bytes(&data, Options { max_field_bytes: 512_000, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true })?;
assert_eq!(tail, (if end == "\r" {
1
} else {
0
}));
assert!(got == want);
}
}
let big = Options { max_field_bytes: 512_000, max_fields_per_row: 512_000, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let full = rt::str_concat(&rt::text::repeat("x", 131_072), "\ntail").as_bytes().to_vec();
let (all, tail) = count_bytes(&full, big)?;
assert!(all == (CountResult { rows: 2, line: 2, consumed: full.len() as u64 }));
assert_eq!(tail, 1);
let bad = rt::str_concat(&rt::text::repeat("a", 2048), "\"\n").as_bytes().to_vec();
let (loose, rest) = count_bytes(&bad, RFC)?;
assert!(loose == (CountResult { rows: 1, line: 2, consumed: 2050 }));
assert_eq!(rest, 0);
let mut r = StreamReader::new(STRICT);
for i in 0u64..2048 {
assert_eq!(r.feed_count(&bad[i as usize..(i + 1) as usize])?, 0);
}
let error = r.feed_count(&bad[2048..2049]);
assert!(matches!(error, Err(Error::BareQuote { line: 1, offset: 2049 })));
let bare = rt::str_concat(&rt::text::repeat("x", 2048), "\rx\n").as_bytes().to_vec();
let (mixed, last) = count_bytes(&bare, RFC)?;
assert!(mixed == (CountResult { rows: 2, line: 3, consumed: 2051 }));
assert_eq!(last, 0);
let small = Options { max_field_bytes: 5, max_fields_per_row: 4, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let (cols, end) = count_bytes(b"aa,bb,cc,dd\n", small)?;
assert!(cols == (CountResult { rows: 1, line: 2, consumed: 12 }));
assert_eq!(end, 0);
let mut reader = StreamReader::new(RFC);
reader.feed(b"a,b\nc,");
assert_eq!(reader.feed_count(b"d\n")?, 2);
assert_eq!(reader.finish_count()?, 0);
Ok(())
});
}

pub(crate) fn chunk_stats(r: &StreamReader, got: ScanStats, want: ScanStats, buffered: u64) {
assert!(got == want);
assert_eq!(r.line(), want.line);
assert_eq!(r.buffered_bytes(), buffered);
}

pub(crate) fn sink_chunk(r: &mut StreamReader, log: &mut Log, data: &[u8], want: ScanStats, buffered: u64) -> Result<(), Error> {
let before = log.cells.len() as u64;
let rows = log.rows.len() as u64;
let got = r.feed_sink(data, log)?;
chunk_stats(r, got, want, buffered);
assert!(!log.bad_width);
assert_eq!(log.in_row, 0);
assert_eq!(log.cells.len() as u64, before + want.fields);
assert_eq!(log.rows.len() as u64, rows + want.rows);
if want.fields == 2 * want.rows {
for i in rows..log.rows.len() as u64 {
assert_eq!(log.rows[i as usize].fields, 2);
}
};
Ok(())
}

pub(crate) fn cells_in_order(log: &Log, letters: &[u8]) {
assert_eq!(log.cells.len() as u64, letters.len() as u64);
for i in 0..letters.len() as u64 {
assert!(&log.cells[i as usize] == &letters[i as usize..(i + 1) as usize]);
}
}

#[test]
fn bare_cr_with_lookahead_commits_immediately_after_crlf() {
rt::testing::check(|| {
let mut r = StreamReader::new(RFC);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
sink_chunk(&mut r, &mut log, b"a,b\r\nc,d\re", ScanStats { rows: 2, fields: 4, line: 3 }, 1)?;
assert_eq!(r.consumed_bytes(), 9);
cells_in_order(&log, b"abcd");
sink_chunk(&mut r, &mut log, b",f\n", ScanStats { rows: 1, fields: 2, line: 4 }, 0)?;
assert!(r.finish_sink(&mut log)? == (ScanStats { rows: 0, fields: 0, line: 4 }));
assert_eq!(r.consumed_bytes(), 13);
assert_eq!(r.buffered_bytes(), 0);
cells_in_order(&log, b"abcdef");
Ok(())
});
}

#[test]
fn a_split_crlf_carries_the_entire_pending_row_with_or_without_a_prefix() {
rt::testing::check(|| {
for &prior in [0u64, 1].iter() {
let mut r = StreamReader::new(RFC);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let data = *b"a,b\r\nc,d\r";
let start = if prior == 1 {
0
} else {
5
};
let want = ScanStats { rows: prior, fields: 2 * prior, line: 1 + prior };
sink_chunk(&mut r, &mut log, &data[start as usize..9], want, 4)?;
assert!(r.buffer() == b"c,d\r");
let rest = ScanStats { rows: 2, fields: 4, line: 3 + prior };
sink_chunk(&mut r, &mut log, b"\ne,f\n", rest, 0)?;
assert!(r.finish_sink(&mut log)? == (ScanStats { rows: 0, fields: 0, line: 3 + prior }));
cells_in_order(&log, &b"abcdef"[(2 - 2 * prior) as usize..6]);
}
Ok(())
});
}

#[test]
fn finish_consumes_a_pending_bare_cr_as_a_terminator() {
rt::testing::check(|| {
let mut r = StreamReader::new(RFC);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
sink_chunk(&mut r, &mut log, b"a,b\r\nc,d\r", ScanStats { rows: 1, fields: 2, line: 2 }, 4)?;
let last = r.finish_sink(&mut log)?;
chunk_stats(&r, last, ScanStats { rows: 1, fields: 2, line: 3 }, 0);
assert_eq!(r.consumed_bytes(), 9);
cells_in_order(&log, b"abcd");
Ok(())
});
}

#[test]
fn two_bare_cr_rows_leave_an_unterminated_field_on_the_same_line() {
rt::testing::check(|| {
let mut r = StreamReader::new(RFC);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
sink_chunk(&mut r, &mut log, b"a,b\rc,d\re", ScanStats { rows: 2, fields: 4, line: 3 }, 1)?;
let last = r.finish_sink(&mut log)?;
chunk_stats(&r, last, ScanStats { rows: 1, fields: 1, line: 3 }, 0);
assert_eq!(log.rows[2].fields, 1);
cells_in_order(&log, b"abcde");
Ok(())
});
}

#[test]
fn a_second_cr_supplies_lookahead_and_starts_a_blank_crlf_row() {
rt::testing::check(|| {
let mut r = StreamReader::new(RFC);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
sink_chunk(&mut r, &mut log, b"a,b\r\nc,d\r\r", ScanStats { rows: 2, fields: 4, line: 3 }, 1)?;
assert!(r.buffer() == b"\r");
sink_chunk(&mut r, &mut log, b"\ne\n", ScanStats { rows: 2, fields: 1, line: 5 }, 0)?;
assert_eq!(log.rows.len() as u64, 4);
assert_eq!(log.rows[2].fields, 0);
assert_eq!(log.rows[3].fields, 1);
cells_in_order(&log, b"abcde");
Ok(())
});
}

#[test]
fn direct_counting_and_callbacks_agree_on_bare_cr_after_sixty_crlf_rows() {
rt::testing::check(|| {
let data = rt::str_concat(&rt::text::repeat("a,b\r\n", 60), "c,d\re").as_bytes().to_vec();
assert_eq!(data.len() as u64, 305);
let mut r = StreamReader::new(RFC);
let mut c = StreamReader::new(RFC);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
sink_chunk(&mut r, &mut log, &data, ScanStats { rows: 61, fields: 122, line: 62 }, 1)?;
assert_eq!(c.feed_count(&data)?, 61);
assert_eq!(c.buffered_bytes(), 1);
assert_eq!(c.line(), 62);
assert_eq!(log.rows[60].fields, 2);
assert!(&log.cells[120] == b"c");
assert!(&log.cells[121] == b"d");
let last = r.finish_sink(&mut log)?;
chunk_stats(&r, last, ScanStats { rows: 1, fields: 1, line: 62 }, 0);
assert_eq!(c.finish_count()?, 1);
assert_eq!(c.line(), 62);
assert_eq!(c.buffered_bytes(), 0);
assert_eq!(log.rows.len() as u64, 62);
assert_eq!(log.rows[61].fields, 1);
assert!(&log.cells[122] == b"e");
Ok(())
});
}

pub(crate) fn complete_feeds(r: &mut StreamReader, block: &[u8]) -> Result<u64, Error> {
let _steps = rt::steps::StepBudget::new(200_000_000);
let _budget = AllocBudget::new(0);
let mut noop = NoopSink {  };
let mut rows: u64 = 0;
for i in 0u64..63 {
let stats = r.feed_sink(block, &mut noop)?;
assert_eq!(r.buffered_bytes(), 0);
rows += stats.rows;
}
Ok(rows)
}

#[test]
fn warm_complete_chunks_and_alternating_byte_feeds_reuse_reserved_storage() {
rt::testing::check(|| {
let block = boundary_corpus();
let field = rt::text::repeat("x", 4096).as_bytes().to_vec();
let mut r = StreamReader::with_capacity(RFC, 4096);
let mut skip = NoopSink {  };
let warm = r.feed_sink(&block, &mut skip)?;
assert_eq!(warm.rows, 16);
assert_eq!(r.buffered_bytes(), 0);
let rows = complete_feeds(&mut r, &block)?;
assert_eq!(rows + warm.rows, 64 * warm.rows);
for i in 0..field.len() as u64 {
if i % 2 == 0 {
assert_eq!(r.feed_sink(&field[i as usize..(i + 1) as usize], &mut skip)?.rows, 0);
} else {
assert_eq!(r.feed_count(&field[i as usize..(i + 1) as usize])?, 0);
}
}
assert_eq!(r.buffered_bytes(), field.len() as u64);
assert_eq!(r.feed_sink(b"\n", &mut skip)?.rows, 1);
assert_eq!(r.finish_count()?, 0);
assert_eq!(r.buffered_bytes(), 0);
assert_eq!(r.consumed_bytes(), block.len() as u64 * 64 + 4097);
Ok(())
});
}
