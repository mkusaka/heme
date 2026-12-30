//! `pkg/csv/grammar_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_count::*;
#[allow(unused_imports)]
use crate::tests_csv::*;
#[allow(unused_imports)]
use crate::tests_escape::*;
#[allow(unused_imports)]
use crate::tests_projected::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

// Derived equality for Error is not const in Rust.
fn shifted_cases() -> bool {
let cases: [(Error, Error); 5] = [(Error::BareQuote { line: 3, offset: 4 }, Error::BareQuote { line: 3, offset: 9 }), (Error::TrailingAfterQuote { line: 3, offset: 4 }, Error::TrailingAfterQuote { line: 3, offset: 9 }), (Error::UnclosedQuote { line: 3, offset: 4 }, Error::UnclosedQuote { line: 3, offset: 9 }), (Error::FieldTooLarge { line: 3, offset: 4 }, Error::FieldTooLarge { line: 3, offset: 9 }), (Error::TooManyFields { line: 3, offset: 4 }, Error::TooManyFields { line: 3, offset: 9 })];
let mut ok = true;
for (e, want) in cases {
if e.shifted(0) != e || e.shifted(5) != want {
ok = false;
}
}
ok
}

pub(crate) fn shifted_case(err: Error, shifted: Error, name: &str, digits: &str) {
assert!(err.shifted(0) == err);
assert!(err.shifted(17) == shifted);
let text = rt::text(&[&err]);
assert!(text.contains(name));
assert!(text.contains(digits));
}

#[test]
fn shifting_changes_only_the_byte_offset_and_show_names_every_fault() {
rt::testing::check(|| {
assert!(shifted_cases());
shifted_case(Error::UnclosedQuote { line: 2, offset: 91 }, Error::UnclosedQuote { line: 2, offset: 108 }, "UnclosedQuote", "91");
shifted_case(Error::BareQuote { line: 4, offset: 125 }, Error::BareQuote { line: 4, offset: 142 }, "BareQuote", "125");
shifted_case(Error::TrailingAfterQuote { line: 7, offset: 638 }, Error::TrailingAfterQuote { line: 7, offset: 655 }, "TrailingAfterQuote", "638");
shifted_case(Error::FieldTooLarge { line: 11, offset: 241 }, Error::FieldTooLarge { line: 11, offset: 258 }, "FieldTooLarge", "241");
shifted_case(Error::TooManyFields { line: 13, offset: 999 }, Error::TooManyFields { line: 13, offset: 1016 }, "TooManyFields", "999");
Ok(())
});
}

pub(crate) fn parse_until_error(data: &[u8], o: Options, at: u64, line: u64) -> Result<(), Error> {
let mut pos = at;
let mut base = line;
let mut spans: Vec<FieldSpan> = Vec::new();
while let Some(row) = parse_row(data, pos, o, base, &mut spans)? {
base = if o.track_lines {
row.line
} else {
base + physical_breaks(&data[pos as usize..row.next as usize])
};
pos = row.next;
}
Ok(())
}

pub(crate) fn cursor_error(data: &[u8], o: Options, cur: &mut Cursor) -> Result<(), Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
while let Some(row) = cur.next_row(data, o, &mut spans)? {
if row.next == data.len() as u64 {
break;
}
}
Ok(())
}

pub(crate) fn visit_all(data: &[u8], o: Options) -> Result<(), Error> {
for_each_row(data, o, |_row, _spans| {})
}

pub(crate) fn visit_owned(data: &[u8], o: Options) -> Result<(), Error> {
for_each_record(data, o, |_row, _rec| {})
}

pub(crate) fn all_fault(data: &[u8], o: Options, want: Error) {
for &track in [true, false].iter() {
let mut opts = o;
opts.track_lines = track;
let mut cur = Cursor::new(0, 1);
let mut noop = NoopSink {  };
let mut batch = Batches { log: Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false } };
assert!(matches!(parse_until_error(data, opts, 0, 1), Err(e) if e == want));
assert!(matches!(cursor_error(data, opts, &mut cur), Err(e) if e == want));
assert!(matches!(scan_all(data, opts, &mut noop), Err(e) if e == want));
assert!(matches!(scan_rows(data, opts, &mut batch), Err(e) if e == want));
assert!(matches!(fold_all(data, opts, NoopSink {  }), Err(e) if e == want));
assert!(matches!(fold_rows(data, opts, Batches { log: Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false } }), Err(e) if e == want));
assert!(matches!(visit_all(data, opts), Err(e) if e == want));
assert!(matches!(visit_owned(data, opts), Err(e) if e == want));
assert!(matches!(count_rows(data, opts), Err(e) if e == want));
assert!(matches!(count_rows_prefix(data, 0, 1, opts, true), Err(e) if e == want));
}
}

#[test]
fn every_scanner_reports_exact_quote_and_inclusive_limit_errors_after_multiline_rows() {
rt::testing::check(|| {
let empty = Options { max_field_bytes: 0, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
assert_eq!(count_rows(b"\"\"\n,,", empty)?, 2);
for &raw in ["a", "\"a\"", "\"a", "\"\"\""].iter() {
all_fault(&raw.as_bytes().to_vec(), empty, Error::FieldTooLarge { line: 1, offset: 1 });
}
all_fault(b"\"", empty, Error::UnclosedQuote { line: 1, offset: 1 });
let none = Options { max_fields_per_row: 0, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true };
assert_eq!(count_rows(b"", none)?, 0);
assert_eq!(count_rows(b"\n", none)?, 1);
all_fault(b"a", none, Error::TooManyFields { line: 1, offset: 1 });
let one = Options { max_fields_per_row: 1, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true };
assert_eq!(count_rows(b"a", one)?, 1);
all_fault(b"a,", one, Error::TooManyFields { line: 1, offset: 3 });
all_fault(b"\"a\r\"x", STRICT, Error::TrailingAfterQuote { line: 2, offset: 5 });
let open = rt::str_concat("ok\n\"", &rt::text::repeat("x\n", 200)).as_bytes().to_vec();
let unclosed = Error::UnclosedQuote { line: 2, offset: 4 };
all_fault(&open, RFC, unclosed);
let mut cur = Cursor::new(0, 1);
assert!(matches!(cursor_error(&open, RFC, &mut cur), Err(e) if e == unclosed));
assert_eq!(cur.at, 3);
assert_eq!(cur.line, 2);
let large = Error::FieldTooLarge { line: 1, offset: 1 };
let cap = Options { max_field_bytes: 3, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
assert_eq!(count_rows(b"\"a\"\"\"\n\"ab\r\"", cap)?, 2);
all_fault(b"\"ab\"\"\"", cap, large);
all_fault(b"\"ab\r\n\"", cap, large);
all_fault(b"\"a\"\"", cap, Error::UnclosedQuote { line: 1, offset: 1 });
all_fault(b"\"ab\r", cap, Error::UnclosedQuote { line: 1, offset: 1 });
for &n in [2u64, 3].iter() {
all_fault(b"\"ab\"c", Options { max_field_bytes: n, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, large);
}
let four = Options { max_field_bytes: 4, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
all_fault(b"\"ab\"cd", four, large);
let exact = whole(b"\"a\"x", four)?;
assert_eq!(exact.rows.len() as u64, 1);
assert!(&exact.cells[0] == b"\"a\"x");
all_fault(b"ok\n\"1234\"x\n", Options { max_field_bytes: 5, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Error::FieldTooLarge { line: 2, offset: 4 });
let fill = rt::text::repeat("x", 1023);
let pad = rt::text::repeat("t", 90);
all_fault(&rt::text(&[&"\"", &fill, &"\"\"\",", &pad]).as_bytes().to_vec(), Options { max_field_bytes: 1024, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, large);
for suffix in [rt::text(&[&"\n", &pad]), rt::text(&[&pad, &"\n"])].iter() {
let bare = rt::text(&[&"ab\"", &suffix]).as_bytes().to_vec();
let after = rt::text(&[&"\"a\"x", &suffix]).as_bytes().to_vec();
all_fault(&bare, STRICT, Error::BareQuote { line: 1, offset: 3 });
all_fault(&after, STRICT, Error::TrailingAfterQuote { line: 1, offset: 4 });
let rows: u64 = if *suffix == rt::text(&[&pad, &"\n"]) {
1
} else {
2
};
assert_eq!(whole(&bare, RFC)?.rows.len() as u64, rows);
assert_eq!(whole(&after, RFC)?.rows.len() as u64, rows);
}
let prefix = rt::text::repeat("a\r\nb\r\"x\ny\"\n", 8);
let offset = prefix.len() as u64 + 1;
all_fault(&rt::text(&[&prefix, &"\""]).as_bytes().to_vec(), RFC, Error::UnclosedQuote { line: 33, offset });
all_fault(&rt::text(&[&prefix, &"-x\""]).as_bytes().to_vec(), STRICT, Error::BareQuote { line: 33, offset: offset + 2 });
all_fault(&rt::text(&[&prefix, &"\"x\"y"]).as_bytes().to_vec(), STRICT, Error::TrailingAfterQuote { line: 33, offset: offset + 3 });
all_fault(&rt::text(&[&prefix, &"-abc"]).as_bytes().to_vec(), cap, Error::FieldTooLarge { line: 33, offset });
all_fault(&rt::text(&[&prefix, &"-a,"]).as_bytes().to_vec(), one, Error::TooManyFields { line: 33, offset: offset + 3 });
let more = rt::text::repeat("p,q\n", 80);
let bad = rt::text(&[&"x\ny\nc,d\ne,\"a\"x\n", &more]).as_bytes().to_vec();
let open = rt::text(&[&"x\ny\nc,d\ne,\"a\n", &more]).as_bytes().to_vec();
for &track in [true, false].iter() {
let o = Options { strict_quotes: true, track_lines: track, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };
let err = count_rows_prefix(&bad, 4, 10, o, false);
assert!(matches!(err, Err(Error::TrailingAfterQuote { line: 11, offset: 14 })));
let pending = count_rows_prefix(&open, 4, 10, o, false)?;
assert!(pending == (CountResult { consumed: 8, rows: 1, line: 11 }));
let eof = count_rows_prefix(&open, 4, 10, o, true);
assert!(matches!(eof, Err(Error::UnclosedQuote { line: 11, offset: 11 })));
}
for &n in [0u64, 200].iter() {
let prefix = rt::text::repeat("\"x\ny\"\n", n);
let line = 1 + 2 * n;
let off = prefix.len() as u64 + 3;
let tail = rt::text::repeat("z", if n == 0 {
0
} else {
90
});
all_fault(&rt::str_concat(&prefix, &rt::text(&[&"a,\"", &tail])).as_bytes().to_vec(), STRICT, Error::UnclosedQuote { line, offset: off });
all_fault(&rt::str_concat(&prefix, &rt::text(&[&"ab\"", &tail])).as_bytes().to_vec(), STRICT, Error::BareQuote { line, offset: off });
all_fault(&rt::text(&[&prefix, &"\"a\"b", &tail]).as_bytes().to_vec(), STRICT, Error::TrailingAfterQuote { line, offset: off + 1 });
let field = Options { max_field_bytes: 3, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let cols = Options { max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true };
assert_eq!(count_rows(&rt::str_concat(&prefix, "a,xyz").as_bytes().to_vec(), field)?, n + 1);
assert_eq!(count_rows(&rt::str_concat(&prefix, "a,b").as_bytes().to_vec(), cols)?, n + 1);
all_fault(&rt::str_concat(&prefix, &rt::text(&[&"a,xyzz", &tail])).as_bytes().to_vec(), field, Error::FieldTooLarge { line, offset: off });
all_fault(&rt::str_concat(&prefix, &rt::text(&[&"a,b,", &tail])).as_bytes().to_vec(), cols, Error::TooManyFields { line, offset: off + 2 });
}
Ok(())
});
}

#[test]
fn nonzero_parser_anchors_count_only_subsequent_physical_lines() {
rt::testing::check(|| {
let wide = rt::text::repeat("a", 80);
let cases: [(Str, Options, Error); 5] = [(rt::text(&[&"x\ny\n\"", &wide, &"\nb\"x"]), STRICT, Error::TrailingAfterQuote { line: 8, offset: 89 }), (Str::lit("x\ny\n\"x\ny"), RFC, Error::UnclosedQuote { line: 7, offset: 5 }), (Str::lit("x\ny\na\""), STRICT, Error::BareQuote { line: 7, offset: 6 }), (Str::lit("x\ny\nab"), Options { max_field_bytes: 1, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Error::FieldTooLarge { line: 7, offset: 5 }), (Str::lit("x\ny\na,"), Options { max_fields_per_row: 1, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, Error::TooManyFields { line: 7, offset: 7 })];
for (input, opts, want) in cases.iter() {
let bytes = input.as_bytes().to_vec();
let mut rec = OwnedRecord::new();
for &track in [true, false].iter() {
let mut o = *opts;
o.track_lines = track;
let mut c = Cursor::new(4, 7);
assert!(matches!(parse_until_error(&bytes, o, 4, 7), Err(e) if e == *want));
assert!(matches!(parse_record(&bytes, 4, o, 7, &mut rec), Err(e) if e == *want));
assert!(matches!(cursor_error(&bytes, o, &mut c), Err(e) if e == *want));
assert!(matches!(count_rows_prefix(&bytes, 4, 7, o, true), Err(e) if e == *want));
}
}
let mut rec = OwnedRecord::new();
let anchored = parse_record(b"x\ny\n\"x\"y", 4, STRICT, 1, &mut rec);
assert!(matches!(anchored, Err(Error::TrailingAfterQuote { line: 1, offset: 8 })));
for &n in [1u64, 90].iter() {
let pad = rt::text::repeat("p", n);
let input = rt::text(&[&"x\ny\n\"", &pad, &"\r\nq\"\nsecond\r\nab\""]);
let data = input.as_bytes().to_vec();
let want = Error::BareQuote { line: 10, offset: data.len() as u64 };
for &track in [true, false].iter() {
let o = Options { strict_quotes: true, track_lines: track, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };
let mut cur = Cursor::new(4, 7);
assert!(matches!(parse_until_error(&data, o, 4, 7), Err(e) if e == want));
assert!(matches!(cursor_error(&data, o, &mut cur), Err(e) if e == want));
assert!(matches!(count_rows_prefix(&data, 4, 7, o, true), Err(e) if e == want));
}
}
Ok(())
});
}

#[test]
fn a_failed_cursor_pull_publishes_no_spans_or_position_change() {
rt::testing::check(|| {
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
let result = cur.next_row(b"ok,\"open", RFC, &mut spans);
assert!(matches!(result, Err(Error::UnclosedQuote { line: 1, offset: 4 })));
assert_eq!(cur.at, 0);
assert_eq!(cur.line, 1);
assert_eq!(spans.len() as u64, 0);
Ok(())
});
}

pub(crate) fn fresh_step(cur: &mut Cursor, data: &[u8], o: Options, fields: u64) -> Result<(), Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
let mut fresh: Vec<FieldSpan> = Vec::new();
let parsed = parse_row(data, cur.at, o, cur.line, &mut fresh)?;
let Some(row) = cur.next_row(data, o, &mut spans)? else { panic!("pattern assertion failed") };
assert!(matches!(parsed, Some(other) if other == row));
assert!(spans == fresh);
assert_eq!(row.fields, fields);
assert_eq!(cur.at, row.next);
assert_eq!(cur.line, row.line);
Ok(())
}

pub(crate) fn both_pulls(a: &mut Cursor, b: &mut Cursor, data: &[u8], o: Options, cells: &[Str]) -> Result<Row, Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
let mut rec = OwnedRecord::new();
let start = a.at;
let Some(row) = a.next_row(data, o, &mut spans)? else { panic!("pattern assertion failed") };
assert!(matches!(b.next_record(data, o, &mut rec)?, Some(r) if r == row));
assert_eq!(a.at, row.next);
assert_eq!(b.at, row.next);
assert_eq!(a.line, row.line);
assert_eq!(b.line, row.line);
check_record(&rec, row, data, start, &spans, o.quote);
assert_eq!(row.fields, cells.len() as u64);
for i in 0..cells.len() as u64 {
assert!(rec.field(i) == &cells[i as usize].as_bytes().to_vec());
let quoted = o.quote == b'\'' && cells[i as usize].contains(",");
assert!(spans[i as usize].quoting == (if quoted {
Quoting::Quoted
} else {
Quoting::Plain
}));
}
Ok(row)
}

#[test]
fn cursor_masks_respect_seeks_shorter_views_dialect_changes_and_column_limits() {
rt::testing::check(|| {
let pad = rt::text::repeat("x", 120);
let head = rt::text::repeat("h", 24);
let data = rt::text(&[&"a,b\n", &pad, &"\n", &head, &"\nxx\np;q;r\n'a;b';c\nz\"", &pad]).as_bytes().to_vec();
let mut cur = Cursor::new(0, 1);
fresh_step(&mut cur, &data, RFC, 2)?;
cur.at = 153;
cur.line = 6;
fresh_step(&mut cur, &data, RFC, 1)?;
cur.at = 153;
cur.line = 6;
fresh_step(&mut cur, &data[..156], SEMI, 2)?;
cur.at = 150;
cur.line = 5;
fresh_step(&mut cur, &data, RFC, 1)?;
fresh_step(&mut cur, &data, Options { delimiter: b';', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, 3)?;
fresh_step(&mut cur, &data, SEMI, 2)?;
let single = Options { quote: b'\'', delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };
let swaps: [(Str, Options, Vec<Str>); 4] = [(Str::lit("a,b\nc;d,e\nf,g\n"), Options { delimiter: b';', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, vec![Str::lit("c"), Str::lit("d,e")]), (Str::lit("a,b\n'c,d',\"e\"\n"), single, vec![Str::lit("c,d"), Str::lit("\"e\"")]), (Str::lit("a,b\n'a,b',c\n"), single, vec![Str::lit("a,b"), Str::lit("c")]), (Str::lit("a,b\nx,'a,b',c\n"), single, vec![Str::lit("x"), Str::lit("a,b"), Str::lit("c")])];
for (head, opts, fields) in swaps.iter() {
let bytes = rt::text(&[&head, &pad]).as_bytes().to_vec();
let mut a = Cursor::new(0, 1);
let mut b = Cursor::new(0, 1);
assert_eq!(both_pulls(&mut a, &mut b, &bytes, RFC, &[Str::lit("a"), Str::lit("b")])?.next, 4);
assert!(a.valid);
assert!(b.valid);
assert_eq!(a.blk.cr, 0);
assert_eq!(b.blk.cr, 0);
assert!((a.blk.quote != 0) == head.contains("\""));
assert!((b.blk.quote != 0) == head.contains("\""));
assert_eq!(both_pulls(&mut a, &mut b, &bytes, *opts, fields)?.line, 3);
}
let lead = rt::text::repeat("a", 70);
let buf = rt::text(&[&lead, &"\nb,c\nd,e\n", &pad]).as_bytes().to_vec();
let mut a = Cursor::new(0, 1);
let mut b = Cursor::new(0, 1);
assert_eq!(both_pulls(&mut a, &mut b, &buf, RFC, &[lead])?.next, 71);
assert_eq!(both_pulls(&mut a, &mut b, &buf, RFC, &[Str::lit("b"), Str::lit("c")])?.next, 75);
assert_eq!(a.mask_at, 75);
assert_eq!(b.mask_at, 75);
let short = &buf[..79];
assert_eq!(both_pulls(&mut a, &mut b, short, RFC, &[Str::lit("d"), Str::lit("e")])?.next, 79);
let rows = rt::text(&[&"abc,def\n123,456\n", &pad, &"\n123456789012345\nend\n", &pad]).as_bytes().to_vec();
let mut x = Cursor::new(0, 1);
let mut y = Cursor::new(0, 1);
let seeks: [(u64, Vec<Str>); 5] = [(0, vec![Str::lit("abc"), Str::lit("def")]), (0, vec![Str::lit("abc"), Str::lit("def")]), (16, vec![pad.clone()]), (153, vec![Str::lit("end")]), (8, vec![Str::lit("123"), Str::lit("456")])];
for (pos, want) in seeks.iter() {
x.at = *pos;
y.at = *pos;
assert!(both_pulls(&mut x, &mut y, &rows, RFC, want)?.next > *pos);
}
let mut first = Cursor::new(0, 1);
let mut second = Cursor::new(0, 1);
assert_eq!(both_pulls(&mut first, &mut second, &rows, RFC, &[Str::lit("abc"), Str::lit("def")])?.next, 8);
let small = *b"12345678x,y\n";
assert_eq!(both_pulls(&mut first, &mut second, &small, RFC, &[Str::lit("x"), Str::lit("y")])?.next, 12);
let at = cur.at;
let line = cur.line;
assert!(matches!(cursor_error(&data, STRICT, &mut cur), Err(e) if e == (Error::BareQuote { line, offset: at + 2 })));
assert_eq!(cur.at, at);
assert_eq!(cur.line, line);
let wide = rt::str_concat(&rt::text::repeat("x,", 63), "y\n").as_bytes().to_vec();
all_fault(&wide, Options { max_fields_per_row: 63, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, Error::TooManyFields { line: 1, offset: 127 });
for &limit in [64u64, 65].iter() {
let mut c = Cursor::new(0, 1);
fresh_step(&mut c, &wide, Options { max_fields_per_row: limit, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, 64)?;
}
Ok(())
});
}

#[test]
fn lazy_cursor_anchors_survive_manual_resets_and_switches_to_eager_lines() {
rt::testing::check(|| {
let data = *b"foo\n\"a\r\nb\"\r\nc\rd\"";
let lazy = Options { track_lines: false, strict_quotes: true, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };
for &base in [7u64, 40, 60].iter() {
let mut eager = Cursor::new(4, base);
fresh_step(&mut eager, &data, STRICT, 1)?;
assert_eq!(eager.line, base + 2);
let mut cur = Cursor::new(4, 7);
if base == 40 {
reset_cursor(&mut cur, 4, base);
}
if base == 60 {
cur.line = base;
}
fresh_step(&mut cur, &data, lazy, 1)?;
assert_eq!(cur.line, 0);
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(matches!(cur.next_row(&data, STRICT, &mut spans)?, Some(row) if row.line == base + 3));
let fault = cur.next_row(&data, lazy, &mut spans);
assert!(matches!(fault, Err(e) if e == (Error::BareQuote { line: base + 3, offset: data.len() as u64 })));
}
let mixed = *b"h\n\"x\ry\"\r\n1\r2\n3\r\n";
for &o in [RFC, LAZY].iter() {
let mut c = Cursor::new(0, 1);
for &line in [2u64, 4, 5, 6, 7].iter() {
fresh_step(&mut c, &mixed, o, 1)?;
assert_eq!(c.line, (if o.track_lines {
line
} else {
0
}));
}
}
let pad = rt::text::repeat("z", 63);
let block = rt::text(&[&pad, &"\n\"x\ny\"\nq\""]).as_bytes().to_vec();
for &o in [STRICT, lazy].iter() {
let mut cur = Cursor::new(0, 19);
let mut spans: Vec<FieldSpan> = Vec::new();
fresh_step(&mut cur, &block, o, 1)?;
assert_eq!(cur.at, 64);
let next = if o.track_lines {
lazy
} else {
STRICT
};
assert!(matches!(cur.next_row(&block, next, &mut spans)?, Some(row) if row.next == 70));
assert_eq!(cur.line, (if next.track_lines {
22
} else {
0
}));
let result = cur.next_row(&block, o, &mut spans);
assert!(matches!(result, Err(Error::BareQuote { line: 22, offset: 72 })));
}
let fill = rt::text::repeat("x", 80);
let plain = rt::text(&[&"a\nb\n", &fill, &",\"x\"y\n"]).as_bytes().to_vec();
let mut a = Cursor::new(0, 1);
let mut b = Cursor::new(0, 1);
assert!(both_pulls(&mut a, &mut b, &plain, LAZY, &[Str::lit("a")])? == (Row { next: 2, line: 0, fields: 1 }));
assert!(both_pulls(&mut a, &mut b, &plain, STRICT, &[Str::lit("b")])? == (Row { next: 4, line: 3, fields: 1 }));
let mut spans: Vec<FieldSpan> = Vec::new();
let mut rec = OwnedRecord::new();
let after = Error::TrailingAfterQuote { line: 3, offset: 89 };
assert!(matches!(a.next_row(&plain, STRICT, &mut spans), Err(e) if e == after));
assert!(matches!(b.next_record(&plain, STRICT, &mut rec), Err(e) if e == after));
assert_eq!(a.at, 4);
assert_eq!(b.at, 4);
assert_eq!(a.line, 3);
assert_eq!(b.line, 3);
let mut anchored = Cursor::new(4, 7);
fresh_step(&mut anchored, &data, lazy, 1)?;
fresh_step(&mut anchored, &data, lazy, 1)?;
let at = anchored.at;
for &line in [60u64, 0].iter() {
anchored.line = line;
let want = Error::BareQuote { line: if line == 0 {
10
} else {
line
}, offset: data.len() as u64 };
assert!(matches!(anchored.next_row(&data, lazy, &mut spans), Err(e) if e == want));
assert_eq!(anchored.at, at);
assert_eq!(anchored.line, line);
let mut skip = NoopSink {  };
assert!(matches!(anchored.scan_row(&data, lazy, &mut skip), Err(e) if e == want));
assert_eq!(anchored.at, at);
assert_eq!(anchored.line, line);
}
for &n in [1u64, 63, 64, 65, 127, 128, 129, 200, 300].iter() {
let field = rt::text::repeat("x", n);
let bytes = rt::text(&[&field, &"\n", &fill]).as_bytes().to_vec();
for &line in [0u64, 1].iter() {
for &o in [RFC, LAZY].iter() {
let mut x = Cursor::new(0, line);
let mut y = Cursor::new(0, line);
let row = both_pulls(&mut x, &mut y, &bytes, o, &[field.clone()])?;
assert_eq!(row.next, n + 1);
assert_eq!(row.line, (if o.track_lines {
line + 1
} else {
0
}));
}
}
}
Ok(())
});
}

#[test]
fn hostile_byte_streams_agree_on_scanner_results_across_dialects_and_caps() {
fn run(seed: u64) -> TestResult {
let mut r = rt::rand::seeded(seed);
let sizes: [u64; 10] = [0, 1, 63, 64, 65, 127, 128, 129, 255, 256];
let delims = *b",\t;";
for trial in 0u64..96 {
let o = Options { delimiter: delims[r.below(3) as usize], quote: b"\"'"[r.below(2) as usize], max_field_bytes: [5u64, 64, 256][r.below(3) as usize], max_fields_per_row: [3u64, 65, 1024][r.below(3) as usize], strict_quotes: r.below(2) == 0, track_lines: r.below(2) == 0 };
let n = if trial < sizes.len() as u64 {
sizes[trial as usize]
} else {
r.below(220) + 1
};
let mut data: Vec<u8> = Vec::new();
for i in 0..n {
data.push(ALPHABET[r.below(ALPHABET.len() as u64) as usize]);
}
let mut noop = NoopSink {  };
match scan_all(&data, o, &mut noop) {
Ok(stats) => {
let log = whole(&data, o)?;
assert_eq!(stats.rows, log.rows.len() as u64);
assert_eq!(stats.fields, log.cells.len() as u64);
},
Err(e) => all_fault(&data, o, e),
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

pub(crate) fn physical_breaks(data: &[u8]) -> u64 {
let mut n: u64 = 0;
for i in 0..data.len() as u64 {
let b = data[i as usize];
if b == b'\r' || (b == b'\n' && (i == 0 || data[(i - 1) as usize] != b'\r')) {
n += 1;
}
}
n
}

pub(crate) fn quoted_span(body: &str, suffix: &str, kind: Quoting) -> Result<(), Error> {
let data = rt::text(&[&"\"", &body, &"\",", &suffix, &"\n"]).as_bytes().to_vec();
let mut spans: Vec<FieldSpan> = Vec::new();
let row = parse_row(&data, 0, STRICT, 1, &mut spans)?;
let expected = Row { fields: 2, next: data.len() as u64, line: 1 + physical_breaks(&data) };
assert!(matches!(row, Some(r) if r == expected));
assert!(spans[0] == (FieldSpan { start: 1, end: 1 + body.len() as u64, quoting: kind }));
assert!(spans[1].slice(&data) == &suffix.as_bytes().to_vec());
Ok(())
}

#[test]
fn quoted_spans_classify_doubled_runs_and_count_crlf_at_every_block_edge() {
rt::testing::check(|| {
for tail in [Str::new(), rt::text::repeat("t", 70)].iter() {
for n in 0u64..130 {
let pad = rt::text::repeat("a", n);
quoted_span(&rt::text(&[&"\"\"", &pad]), tail, Quoting::Escaped)?;
quoted_span(&rt::text(&[&"\n", &pad]), tail, Quoting::Quoted)?;
quoted_span(&rt::text(&[&pad, &"\r\r\n"]), tail, Quoting::Quoted)?;
}
}
let z = rt::text::repeat("z", 80);
let seam = rt::text::repeat("a", 62);
for &body in ["\r\n", "\rx", "\r", "\n\r"].iter() {
quoted_span(body, &z, Quoting::Quoted)?;
quoted_span(&rt::text(&[&seam, &body]), &z, Quoting::Quoted)?;
}
let head = rt::text(&[&"\"", &seam, &"\""]);
let rest = rt::text::repeat("x", 64);
let good = whole(&rt::text(&[&head, &"\r\n", &rest, &"\n"]).as_bytes().to_vec(), STRICT)?;
assert_eq!(good.rows.len() as u64, 2);
assert_eq!(good.rows[1].line, 3);
for n in 65u64..130 {
let bad = rt::str_concat(&head, &rt::text::repeat("x", n - 64)).as_bytes().to_vec();
all_fault(&bad, STRICT, Error::TrailingAfterQuote { line: 1, offset: 65 });
}
let extra = rt::text::repeat(",a", 32);
let plain = rt::text(&[&"ok,", &rest, &extra, &"\n"]).as_bytes().to_vec();
for &n in [62u64, 63, 64, 65].iter() {
let opts = Options { max_field_bytes: n, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let bytes = &plain[..];
if n < 64 {
all_fault(bytes, opts, Error::FieldTooLarge { line: 1, offset: 4 });
} else {
assert_eq!(count_rows(bytes, opts)?, 1);
}
}
for pad in 0u64..64 {
let left = rt::text::repeat("x", pad);
for &pairs in [1u64, 2, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 127, 128].iter() {
let run = rt::text::repeat("\"", 2 * pairs);
let body = rt::text(&[&left, &run, &"-after"]);
quoted_span(&rt::text(&[&left, &run]), "end", Quoting::Escaped)?;
quoted_span(&body, &z, Quoting::Escaped)?;
let bytes = rt::text(&[&"\"", &body, &"\",", &z, &"\n"]).as_bytes().to_vec();
let mut log = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
assert_eq!(scan_all(&bytes, STRICT, &mut log)?.rows, 1);
assert!(log.cells[0] == collapse(&body.as_bytes().to_vec(), b'"'));
assert_eq!(count_rows(&bytes, STRICT)?, 1);
}
}
for &cap in [63u64, 64, 65, 127, 128, 129].iter() {
let pad = rt::text::repeat("a", cap - 2);
let opts = Options { max_field_bytes: cap, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let mut open = rt::text(&[&"\"", &pad, &"-+"]).as_bytes().to_vec();
all_fault(&open, opts, Error::UnclosedQuote { line: 1, offset: 1 });
open.push(b'x');
all_fault(&open, opts, Error::FieldTooLarge { line: 1, offset: 1 });
assert_eq!(count_rows(&rt::text(&[&"\"", &pad, &"\"\"\"\n"]).as_bytes().to_vec(), opts)?, 1);
all_fault(&rt::text(&[&"\"", &pad, &"\"\"b\"\n"]).as_bytes().to_vec(), opts, Error::FieldTooLarge { line: 1, offset: 1 });
}
Ok(())
});
}

#[test]
fn alignment_preserves_row_spans_comma_limits_and_checkpoint_offsets() {
rt::testing::check(|| {
let mut row: [u8; 64] = [b'x'; 64];
for &i in [0u64, 15, 16, 31, 32, 47, 48, 62].iter() {
row[i as usize] = b',';
}
row[63] = b'\n';
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(matches!(parse_row(&row, 0, RFC, 1, &mut spans)?, Some(r) if r.fields == 9));
let starts: [u64; 9] = [0, 1, 16, 17, 32, 33, 48, 49, 63];
for i in 0u64..9 {
assert_eq!(spans[i as usize].start, starts[i as usize]);
assert_eq!(spans[i as usize].end, (if i == 8 {
63
} else {
starts[(i + 1) as usize] - 1
}));
}
for &pattern in ["\"a,b\"\n", "\"a\"\"b\"\n", "\"\"\n", "x,,z\r\n", "a,b,\r", "\r\n", "\"a\r\nb\"\n", "\"a\r\rb\",z\n", "a,\"b\"\"c\",d\n", "a,b,c\n", ",ab\"cd,ef\"gh\n", ",\"ab\"cd,ef\n"].iter() {
let opts = if pattern.starts_with(",") {
RFC
} else {
STRICT
};
let base = pattern.as_bytes().to_vec();
let mut baseline = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let want = scan_all(&base, opts, &mut baseline)?;
let trailing = rt::text::repeat("t", 90);
for pad in 0u64..81 {
let head = if pad == 0 {
Str::new()
} else {
rt::str_concat(&rt::text::repeat("a", pad - 1), "\n")
};
let joined = rt::text(&[&head, &pattern, &trailing]).as_bytes().to_vec();
let mut all = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let stats = scan_all(&joined, opts, &mut all)?;
assert_eq!(count_rows(&joined, opts)?, stats.rows);
let index = if pad == 0 {
0
} else {
1
};
assert_eq!(stats.rows, index + 2);
assert_eq!(all.rows[index as usize].next, pad + base.len() as u64);
assert_eq!(all.rows[index as usize].line, want.line + index);
assert_eq!(all.rows[index as usize].fields, want.fields);
let data = rt::str_concat(&rt::text::repeat("x", pad), pattern).as_bytes().to_vec();
let mut c = Cursor::new(pad, 1);
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert!(matches!(c.scan_row(&data, opts, &mut log)?, Some(r) if r.next == data.len() as u64));
assert_eq!(c.line, want.line);
assert!(log.cells == baseline.cells);
for i in 0..baseline.spans.len() as u64 {
let sp = baseline.spans[i as usize];
let shifted = FieldSpan { start: pad + sp.start, end: pad + sp.end, quoting: sp.quoting };
assert!(log.spans[i as usize] == shifted);
let j = if pad > 1 {
i + 1
} else {
i
};
assert!(all.spans[j as usize] == shifted);
assert!(all.cells[j as usize] == baseline.cells[i as usize]);
}
}
}
for &pos in [0u64, 31, 32, 63, 64, 255, 256].iter() {
let prefix = if pos == 0 {
Str::new()
} else {
rt::str_concat(&rt::text::repeat("x", pos - 1), ",")
};
let data = rt::text(&[&prefix, &"\"a\"\"b\"\n"]).as_bytes().to_vec();
let log = whole(&data, RFC)?;
assert_eq!(log.spans[log.spans.len() - 1].start, pos + 1);
let head = rt::str_concat(&rt::text::repeat("x\n", pos / 2), &(if pos % 2 == 1 {
Str::lit("\n")
} else {
Str::new()
}));
let tail = rt::text::repeat("c,d\n", 40);
let mixed = whole(&rt::text(&[&head, &"\"a\nb\",x\n", &tail]).as_bytes().to_vec(), RFC)?;
let i = (pos + 1) / 2;
assert_eq!(mixed.rows.len() as u64, i + 41);
assert_eq!(mixed.rows[i as usize].next, pos + 8);
assert_eq!(mixed.rows[i as usize].line, i + 3);
assert!(&mixed.cells[(pos / 2) as usize] == b"a\nb");
}
for &pos in [63u64, 255].iter() {
let data = rt::str_concat(&rt::text::repeat("x", pos), "\r\ny\n").as_bytes().to_vec();
let log = whole(&data, RFC)?;
assert_eq!(log.rows[0].next, pos + 2);
assert_eq!(log.rows[1].line, 3);
}
let plain = rt::text::repeat("a,b,c\n", 50).as_bytes().to_vec();
for n in 250u64..301 {
let log = whole(&plain[..n as usize], RFC)?;
assert_eq!(log.rows.len() as u64, (n + 5) / 6);
}
let fault = rt::str_concat(&rt::text::repeat("\"a\",\"b\"\n", 80), "\"bad\"x,1\n").as_bytes().to_vec();
assert_eq!(whole(&fault, RFC)?.rows.len() as u64, 81);
all_fault(&fault, STRICT, Error::TrailingAfterQuote { line: 81, offset: 646 });
let many = rt::str_concat(&rt::text::repeat(",", 256), "\n").as_bytes().to_vec();
let wide = whole(&many, Options { max_fields_per_row: 257, max_field_bytes: 257, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true })?;
assert_eq!(wide.cells.len() as u64, 257);
all_fault(&many, Options { max_fields_per_row: 256, max_field_bytes: 257, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }, Error::TooManyFields { line: 1, offset: 257 });
let data = rt::text::repeat("\"\"\"\n\",,\n", 80).as_bytes().to_vec();
let mut offsets: Vec<u64> = Vec::new();
let result = index_rows_prefix(&data, 0, 1, RFC, true, 16, 0, 0, &mut offsets)?;
assert_eq!(result.rows, 80);
assert_eq!(result.line, 161);
assert_eq!(offsets.len() as u64, 5);
for i in 0u64..5 {
assert_eq!(offsets[i as usize], [0u64, 128, 256, 384, 512][i as usize]);
}
for &o in [RFC, LAZY].iter() {
let log = whole(&data, o)?;
assert_eq!(log.cells.len() as u64, 240);
assert_eq!(log.rows[79].line, (if o.track_lines {
161
} else {
0
}));
}
Ok(())
});
}

#[test]
fn seeded_quoted_seams_count_physical_breaks_and_decode_doubled_quotes() {
fn run(seed: u64) -> TestResult {
let mut rng = rt::rand::seeded(seed);
for trial in 0u64..48 {
let mut data: Vec<u8> = Vec::new();
let cap = 63 + rng.below(67);
for i in 0u64..4 {
for col in 0..1 + rng.below(5) {
if col != 0 {
data.push(b',');
}
if rng.below(4) == 0 {
let plain = rt::text::repeat("p", rng.below(cap.min(70) + 1));
data.extend_from_slice(&plain.as_bytes().to_vec());
continue;
}
data.push(b'"');
let start = data.len() as u64;
let goal = rng.below(cap + 1);
while data.len() as u64 - start < goal {
let run = rt::text::repeat("x", rng.below(17) + 1);
let unit = &[Str::lit("\"\""), Str::lit("\r\n"), Str::lit("\r"), Str::lit("\n"), Str::lit(","), run][rng.below(6) as usize];
if data.len() as u64 - start + unit.len() as u64 > cap {
break;
}
data.extend_from_slice(&unit.as_bytes().to_vec());
}
data.push(b'"');
}
if rng.below(2) == 0 {
data.push(b'\r');
}
data.push(b'\n');
}
let mut log = Log { decode: true, cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, flip: false };
let opts = Options { max_field_bytes: cap, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let stats = scan_all(&data, opts, &mut log)?;
assert_eq!(stats.rows, 4);
assert_eq!(stats.line, 1 + physical_breaks(&data));
let mut c = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut out = Bytes::new();
let mut index: u64 = 0;
{
// The error leaves the call only at its end. `for_each_row` has no `defer` and changes nothing of the caller, and an error of its own comes second.
let mut left_51__: Option<Error> = None;
let done__ = for_each_row(&data, opts, |row, fields| if left_51__.is_none() {
left_51__ = (|| -> Result<_, Error> {
assert!(matches!(c.next_row(&data, opts, &mut spans)?, Some(got) if got == row));
assert_eq!(spans.len() as u64, fields.len() as u64);
for i in 0..fields.len() as u64 {
let sp = fields[i as usize];
assert!(sp == spans[i as usize]);
assert!(sp == log.spans[index as usize]);
unescape_into(&data, opts, sp.start, sp.end, &mut out);
assert!(&out == &log.cells[index as usize]);
index += 1;
}
Ok(())
})().err();
});
if let Some(e) = left_51__ { Err(e) } else { done__.map_err(|e| e) }
}?;
assert_eq!(index, log.cells.len() as u64);
for i in 0..log.cells.len() as u64 {
assert!(log.cells[i as usize] == collapse(log.spans[i as usize].slice(&data), b'"'));
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}
