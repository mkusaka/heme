//! `apps/bcsv/bcsv_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;

/// resolve_cols with a usage error folded into one sentinel column, so a test can assert on it.
pub fn cols_or(spec: &str, data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, opts: heme_csv_lib::Options) -> Vec<u64> {
match resolve_cols(spec, data, hdr, Some(hdr.len() as u64), true, opts) { Ok(v) => v, Err(Fault::Usage(..)) => vec![999], }
}

/// The spans of the comma-separated header names in text.
pub fn spans_of(text: &[u8]) -> Vec<heme_csv_lib::FieldSpan> {
let mut spans: Vec<heme_csv_lib::FieldSpan> = Vec::new();
let mut at: u64 = 0;
while at < text.len() as u64 {
let stop: u64 = rt::bytes::find_byte3(text, at, text.len() as u64, 44, 10, 13);
spans.push(heme_csv_lib::FieldSpan { start: at, end: stop, quoting: heme_csv_lib::Quoting::Plain });
if stop >= text.len() as u64 {
break;
}
at = stop + 1;
}
spans
}

/// Exercise the actual flag decoder, including its default quote.
pub fn delim_or(s: &str) -> u8 {
match 'try_2: {
Ok((match parse_words(&vec![Str::lit("count"), Str::lit("-d"), rt::owned(&s)]) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }).delim)
} { Ok(v) => v, Err(Fault::Usage(..)) => 0, }
}

#[test]
fn a_delimiter_that_is_the_quote_or_a_line_break_is_refused() {
rt::testing::check(|| {
assert_eq!(delim_or(","), 44);
assert_eq!(delim_or("tab"), 9);
assert_eq!(delim_or("\""), 0);
assert_eq!(delim_or("\n"), 0);
assert_eq!(delim_or("\r"), 0);
assert_eq!(delim_or(",,"), 0);
Ok(())
});
}

#[test]
fn a_number_token_is_a_column_and_a_digit_prefixed_name_is_a_header() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"1st,total\n";
let hdr = spans_of(data);
let by_name = cols_or("1st", data, &hdr, opts);
assert!(by_name.len() == 1 && by_name[0] == 0);
let by_number = cols_or("2", data, &hdr, opts);
assert!(by_number.len() == 1 && by_number[0] == 1);
assert_eq!(cols_or("0", data, &hdr, opts)[0], 999);
assert_eq!(cols_or("missing", data, &hdr, opts)[0], 999);
Ok(())
});
}

#[test]
fn a_slice_window_rejects_the_rows_before_its_start_without_subtracting_below_zero() {
rt::testing::check(|| {
// The old guard did idx - start before idx >= start, trapping on row 0 for --start 1.
assert!(!in_window(0, 1, Some(2)));
assert!(in_window(1, 1, Some(2)));
assert!(in_window(2, 1, Some(2)));
assert!(!in_window(3, 1, Some(2)));
assert!(in_window(0, 0, None));
assert!(in_window(9, 0, None));
assert!(!in_window(0, 0, Some(0)));
assert!(in_window(1, 1, Some(u64::MAX)));
assert!(!in_window(0, 1, Some(u64::MAX)));
Ok(())
});
}

#[test]
fn slice_fast_skip_does_not_overflow_when_start_len_exceeds_u64_max() {
rt::testing::check(|| {
let data: &[u8] = b"h\na\nb\nc\n";
let max_s: Str = Str::lit("18446744073709551615");
assert_eq!(&*run_stream_text(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), max_s.clone(), Str::lit("-")], data)?, "h\nb\nc\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), max_s.clone(), Str::lit("-")], data, 4)?, "h\nb\nc\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), max_s.clone(), Str::lit("-")], data, 2)?, "h\nb\nc\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), max_s.clone(), Str::lit("-")], data)?, "h\na\nb\nc\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("slice"), Str::lit("--start"), max_s.clone(), Str::lit("--len"), Str::lit("1"), Str::lit("-")], data)?, "h\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("slice"), Str::lit("--start"), max_s.clone(), Str::lit("--len"), max_s.clone(), Str::lit("-")], data)?, "h\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), max_s, Str::lit("-")], b"a\nb\nc\n")?, "b\nc\n");
Ok(())
});
}

#[test]
fn repeated_headers_are_preserved_deterministically_without_collisions() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"a,b,a,c\n";
let hdr = spans_of(data);
let names = disambiguate_headers(data, &hdr, opts)?;
assert_eq!(names.len() as u64, 4);
assert!(names[0] == "a" && names[1] == "b" && names[2] == "a_2" && names[3] == "c");
let data2: &[u8] = b"a,a,a_2\n";
let n2 = disambiguate_headers(data2, &spans_of(data2), opts)?;
assert!(n2.len() == 3 && n2[0] == "a" && n2[1] == "a_3" && n2[2] == "a_2");
Ok(())
});
}

#[test]
fn an_escaped_header_and_its_unescaped_spelling_disambiguate_cleanly() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"\"a\"\"b\",x,a\"b\n";
let hdr: Vec<heme_csv_lib::FieldSpan> = vec![heme_csv_lib::FieldSpan { start: 1, end: 5, quoting: heme_csv_lib::Quoting::Escaped }, heme_csv_lib::FieldSpan { start: 7, end: 8, quoting: heme_csv_lib::Quoting::Plain }, heme_csv_lib::FieldSpan { start: 9, end: 12, quoting: heme_csv_lib::Quoting::Plain }];
let names = disambiguate_headers(data, &hdr, opts)?;
assert_eq!(names.len() as u64, 3);
assert!(names[0] == "a\"b" && names[1] == "x" && names[2] == "a\"b_2");
Ok(())
});
}

#[test]
fn a_wide_header_row_is_disambiguated_in_one_pass_not_in_its_square() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let mut text: Bytes = Bytes::with_capacity(40000);
for i in 0u64..4000 {
if i > 0 {
rt::push_byte(&mut text, 44);
}
rt::push_bytes(&mut text, "c".as_bytes());
rt::bytes::bytes_::push_u64(&mut text, i % 2000);
}
rt::push_byte(&mut text, 10);
{
let v = &text[..];
let hdr = spans_of(v);
let names = disambiguate_headers(v, &hdr, opts)?;
assert_eq!(names.len() as u64, 4000);
assert!(names[0] == "c0" && names[2000] == "c0_2" && names[3999] == "c1999_2");
Ok(())
}
});
}

impl Input {
pub(crate) fn display(&self) -> Str {
match self {
Input::ImplicitStdin | Input::ExplicitStdin => Str::lit("-"),
Input::File(path) => path.display_safe(),
}
}
}

pub fn parse_ok(words: &Vec<Str>) -> Option<Opts> {
match 'try_4: {
Ok(Some(match parse_words(words) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(Fault::Usage(..)) => None, }
}

#[test]
fn a_non_utf_8_header_reports_invalidutf8_with_1_based_line_number() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let raw: Vec<u8> = vec![0xff, 44, 97, 44, 97, 10];
{
let v = &raw[..];
let hdr = spans_of(v);
let got_line: u64 = match 'try_5: {
let _ = match disambiguate_headers(v, &hdr, opts) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(0)
} { Ok(v) => v, Err(BadUtf8::Invalid { line, at }) => {
assert_eq!(at, 0);
line
}, };
assert_eq!(got_line, 1);
Ok(())
}
});
}

#[test]
fn ends_option_parsing_so_dash_prefixed_arguments_and_files_stay_literal() {
rt::testing::check(|| {
match parse_ok(&vec![Str::lit("count"), Str::lit("--"), Str::lit("-weird.csv")]) {
Some(o) => {
assert!(matches!(o.action, Action::Run(Cmd::Count)));
assert!(o.input.display() == "-weird.csv" && !o.input.is_stdin());
assert_eq!(o.args.len() as u64, 0);
},
None => { assert!(false); },
}
match parse_ok(&vec![Str::lit("filter"), Str::lit("--"), Str::lit("score"), Str::lit("=="), Str::lit("-5"), Str::lit("--file.csv")]) {
Some(o) => {
assert!(matches!(o.action, Action::Run(Cmd::Filter)));
assert_eq!(o.args.len() as u64, 3);
assert!(o.args[0] == "score" && o.args[1] == "==" && o.args[2] == "-5");
assert!(o.input.display() == "--file.csv" && !o.input.is_stdin());
},
None => { assert!(false); },
}
assert!(matches!(parse_ok(&vec![Str::lit("count"), Str::lit("-unknown.csv")]), None));
assert!(matches!(parse_ok(&vec![Str::lit("--no-headers"), Str::lit("to-json"), Str::lit("--"), Str::lit("-in.csv")]), Some(_)));
Ok(())
});
}

#[test]
fn filter_matches_exact_substring_numeric_lexical_and_escaped_values_and_rejects_bad_ops() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"alice,10,\"hi \"\"world\"\"\"\nbob,-3,plain\n";
let mut spans = Vec::new();
let mut scratch = Bytes::with_capacity(64);
let mut next_at: u64 = 0;
let r1 = heme_csv_lib::parse_row(data, 0, opts, 1, &mut spans)?;
match r1 {
Some(row) => {
assert!(test_row_matches(data, &spans, 0, opts, "==", "alice", None, &mut scratch));
assert!(!test_row_matches(data, &spans, 0, opts, "!=", "alice", None, &mut scratch));
assert!(test_row_matches(data, &spans, 0, opts, "contains", "lic", None, &mut scratch));
// Numeric 10 > 2 (unlike lexical "10" < "2").
assert!(test_row_matches(data, &spans, 1, opts, ">", "2", num_of_str("2"), &mut scratch));
assert!(!test_row_matches(data, &spans, 1, opts, "<", "2", num_of_str("2"), &mut scratch));
// Lexical fallback when non-numeric.
assert!(test_row_matches(data, &spans, 0, opts, "<", "bob", None, &mut scratch));
assert!(!test_row_matches(data, &spans, 0, opts, ">", "bob", None, &mut scratch));
// Escaped quotes unescape before comparing.
assert!(test_row_matches(data, &spans, 2, opts, "==", "hi \"world\"", None, &mut scratch));
assert!(test_row_matches(data, &spans, 2, opts, "contains", "\"world\"", None, &mut scratch));
next_at = row.next;
},
None => { assert!(false); },
}
let r2 = heme_csv_lib::parse_row(data, next_at, opts, 2, &mut spans)?;
match r2 {
Some(row) => {
assert!(test_row_matches(data, &spans, 1, opts, "<", "0", num_of_str("0"), &mut scratch));
assert!(test_row_matches(data, &spans, 1, opts, ">", "-10", num_of_str("-10"), &mut scratch));
let _ = row;
},
None => { assert!(false); },
}
assert!(matches!(parse_ok(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("~="), Str::lit("x"), Str::lit("f.csv")]), None));
Ok(())
});
}

#[test]
fn no_headers_keeps_the_first_row_as_data_and_skips_header_lookup() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let parsed = parse_ok(&vec![Str::lit("--no-headers"), Str::lit("to-json"), Str::lit("f.csv")]);
match parsed {
Some(o) => {
assert!(!o.headers);
let mut hdr = Vec::new();
let data: &[u8] = b"1,2\n3,4\n";
let cur = test_read_header(&o, data, opts, &mut hdr)?;
assert_eq!(cur.at, 0);
assert_eq!(cur.line, 1);
assert_eq!(hdr.len() as u64, 0);
assert_eq!(disambiguate_headers(data, &hdr, opts)?.len() as u64, 0);
{
let _layer_9 = rt::sim::SimDisk::provide();

{
let _layer_6 = rt::sys::SimFs::provide();
let _layer_7 = rt::sys::stdio::Null::provide();
let _layer_8 = StreamOnly::provide();

rt::sys::write_text("f.csv", "1,2\n3,4\n")?;
assert_eq!(exec_words(&vec![Str::lit("--no-headers"), Str::lit("to-json"), Str::lit("f.csv")]), 0);
}
}
},
None => { assert!(false); },
}
let with_bom = parse_ok(&vec![Str::lit("--no-headers"), Str::lit("--bom"), Str::lit("count"), Str::lit("f.csv")]);
match with_bom {
Some(o) => {
let mut hdr = Vec::new();
let data: Vec<u8> = vec![0xef, 0xbb, 0xbf, 97, 44, 98, 10];
{
let cur = test_read_header(&o, &data, opts, &mut hdr)?;
assert_eq!(cur.at, 3);
assert_eq!(hdr.len() as u64, 0);
Ok(())
}
},
None => { { assert!(false); }; Ok(()) },
}
});
}

pub(crate) fn json_of(bytes: &[u8]) -> Option<Str> {
let mut out = Out::new();
match 'try_10: {
match out_push_json_range(&mut out, bytes, 0, bytes.len() as u64) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
let mut copy_b: Bytes = Bytes::new();
rt::push_bytes(&mut copy_b, out.view());
Ok(Some(bytes_to_str(&copy_b).unwrap_or_default()))
} { Ok(v) => v, Err(Malformed { at: _ }) => {
assert_eq!(out.len, 0);
None
}, }
}

pub(crate) fn fresh_dir(tag: &str) -> Result<Str, IoError> {
let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"bcsv_", &tag]))?;
Ok(rt::TempDir::keep(d))
}

#[test]
fn push_json_escapes_controls_and_passes_valid_utf_8() {
rt::testing::check(|| {
assert!(json_of(b"hi") == Some(Str::lit("\"hi\"")));
assert!(json_of(b"a\"b\\c\n\r\t\x08\x0c") == Some(Str::lit("\"a\\\"b\\\\c\\n\\r\\t\\b\\f\"")));
let ctrl: Vec<u8> = vec![0, 0x1f, 0x7f];
assert!(json_of(&ctrl) == Some(Str::lit("\"\\u0000\\u001f\x7f\"")));
assert!(json_of("café 日本語 🚀".as_bytes()) == Some(Str::lit("\"café 日本語 🚀\"")));
Ok(())
});
}

#[test]
fn push_json_rejects_invalid_utf_8_without_emitting_raw_bytes() {
rt::testing::check(|| {
let bad_ff: Vec<u8> = vec![0xff];
let stray_cont: Vec<u8> = vec![0x61, 0x80, 0x62];
let trunc2: Vec<u8> = vec![0xc3];
let trunc3: Vec<u8> = vec![0xe2, 0x82];
let trunc4: Vec<u8> = vec![0xf0, 0x9f, 0x98];
let overlong2: Vec<u8> = vec![0xc0, 0xaf];
let overlong3: Vec<u8> = vec![0xe0, 0x80, 0xaf];
let surrogate: Vec<u8> = vec![0xed, 0xa0, 0x80];
let too_high: Vec<u8> = vec![0xf4, 0x90, 0x80, 0x80];
{
assert!(matches!(json_of(&bad_ff), None));
assert!(matches!(json_of(&stray_cont), None));
assert!(matches!(json_of(&trunc2), None));
assert!(matches!(json_of(&trunc3), None));
assert!(matches!(json_of(&trunc4), None));
assert!(matches!(json_of(&overlong2), None));
assert!(matches!(json_of(&overlong3), None));
assert!(matches!(json_of(&surrogate), None));
assert!(matches!(json_of(&too_high), None));
Ok(())
}
});
}

#[test]
fn exec_words_supports_h_v_rejects_invalid_utf_8_in_json_modes_handles_missing_files_and_quiet_epipe() {
rt::testing::check(|| {
assert!(matches!(parse_words(&vec![Str::lit("-h")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("--help")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("-V")])?.action, Action::Version));
assert!(matches!(parse_words(&vec![Str::lit("--version")])?.action, Action::Version));
{
let _layer_12 = rt::sys::SystemEnv::provide();
let _layer_13 = rt::sys::SystemFs::provide();
let _layer_14 = rt::sys::stdio::Null::provide();
let _layer_15 = StreamOnly::provide();

let root: Str = fresh_dir("exec")?;
let end_11__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_11: {
rt::Flow::Value({
let good: Str = rt::text(&[&root, &"/good.csv"]);
let bad_val: Str = rt::text(&[&root, &"/bad_val.csv"]);
let bad_hdr: Str = rt::text(&[&root, &"/bad_hdr.csv"]);
let bad_esc: Str = rt::text(&[&root, &"/bad_esc.csv"]);
match rt::sys::write_text(&good, "name,score\nalice,10\n") { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) };
// name,val\nalice,\xff\n
match rt::sys::fs::write(&bad_val, &vec![110, 97, 109, 101, 44, 118, 97, 108, 10, 97, 44, 0xff, 10]) { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) };
// \xff,val\n1,2\n
match rt::sys::fs::write(&bad_hdr, &vec![0xff, 44, 118, 10, 49, 44, 50, 10]) { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) };
// k\n"a""\xff"\n
match rt::sys::fs::write(&bad_esc, &vec![107, 10, 34, 97, 34, 34, 0xff, 34, 10]) { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) };
assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(exec_words(&vec![Str::lit("count"), good.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("to-json"), good.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("dump"), good.clone()]), 0);
// Non-JSON commands stay byte-transparent on non-UTF-8 CSV.
assert_eq!(exec_words(&vec![Str::lit("count"), bad_val.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("to-tsv"), bad_val.clone()]), 0);
// JSON commands refuse malformed UTF-8 cleanly with exit 2.
assert_eq!(exec_words(&vec![Str::lit("to-json"), bad_val.clone()]), 2);
assert_eq!(exec_words(&vec![Str::lit("dump"), bad_val.clone()]), 2);
assert_eq!(exec_words(&vec![Str::lit("to-json"), bad_hdr.clone()]), 2);
assert_eq!(exec_words(&vec![Str::lit("to-json"), bad_esc.clone()]), 2);
// Extra positional arguments, unknown commands, and missing files exit 2.
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("extra"), good.clone()]), 2);
assert_eq!(exec_words(&vec![Str::lit("nope"), good.clone()]), 2);
assert_eq!(exec_words(&vec![Str::lit("count"), rt::text(&[&root, &"/missing.csv"])]), 2);
})
};
let _ = rt::sys::fs::remove_tree(&root);
match end_11__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
{
let _layer_16 = rt::sys::SystemFs::provide();
let _layer_17 = rt::sys::stdio::BrokenPipe::provide();
let _layer_18 = StreamOnly::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
}
{
let _layer_19 = rt::sys::SystemFs::provide();
let _layer_20 = rt::sys::stdio::Full::provide();
let _layer_21 = StreamOnly::provide();

assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
Ok(())
}
});
}

pub struct BrokenPipeStdin;
impl BrokenPipeStdin {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for BrokenPipeStdin {
fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
Err(rt::sys::io_of(libc::EPIPE, ""))
}
fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, _s: &str) {
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
}

#[test]
fn lone_reads_stdin_while_reads_literal_file_named() {
rt::testing::check(|| {
let s1 = parse_words(&vec![Str::lit("count"), Str::lit("-")])?;
assert!(s1.input.display() == "-" && matches!(s1.input, Input::ExplicitStdin));
let s2 = parse_words(&vec![Str::lit("count"), Str::lit("--"), Str::lit("-")])?;
assert!(s2.input.display() == "-" && !s2.input.is_stdin());
assert!(matches!(parse_words(&vec![Str::lit("count"), Str::lit("-"), Str::lit("--no-headers")])?.input, Input::ExplicitStdin));
assert!(matches!(parse_words(&vec![Str::lit("count"), Str::lit("-"), Str::lit("--")])?.input, Input::ExplicitStdin));
assert!(matches!(parse_words(&vec![Str::lit("filter"), Str::lit("col"), Str::lit("=="), Str::lit("-"), Str::lit("-")])?.input, Input::ExplicitStdin));
assert!(!parse_words(&vec![Str::lit("filter"), Str::lit("col"), Str::lit("=="), Str::lit("-"), Str::lit("--"), Str::lit("-")])?.input.is_stdin());
assert!(matches!(parse_words(&vec![Str::lit("count"), Str::lit("-d"), Str::lit("-"), Str::lit("-")])?.input, Input::ExplicitStdin));
assert!(!parse_words(&vec![Str::lit("count"), Str::lit("-d"), Str::lit("-"), Str::lit("--"), Str::lit("-")])?.input.is_stdin());
assert!(matches!(parse_words(&vec![Str::lit("count"), Str::lit("-dd"), Str::lit("-")])?.input, Input::ExplicitStdin));
assert!(!parse_words(&vec![Str::lit("--"), Str::lit("count"), Str::lit("-")])?.input.is_stdin());
{
let _layer_28 = rt::sim::SimDisk::provide();

{
let _layer_22 = rt::sys::SimFs::provide();
let _layer_23 = rt::sys::stdio::Capture::provide();
let _layer_24 = StreamOnly::provide();

rt::sys::stdio::Capture::feed_text("a,b\n1,2\n");
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("-")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\t2\n");
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("--"), Str::lit("-")]), 2);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::write_text("-", "x,y,z\n1,2,3\n4,5,6\n")?;
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("--"), Str::lit("-")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "2\t3\n");
rt::sys::stdio::Capture::feed(b"a,b\n1,\xff\n");
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("-")]), 0);
rt::sys::stdio::Capture::feed(b"a,b\n1,\xff\n");
assert_eq!(exec_words(&vec![Str::lit("to-json"), Str::lit("-")]), 2);
}
{
let _layer_25 = rt::sys::SimFs::provide();
let _layer_26 = BrokenPipeStdin::provide();
let _layer_27 = StreamOnly::provide();

assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("-")]), 2);
Ok(())
}
}
});
}

pub(crate) fn test_row_matches(data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, c: u64, in_opts: heme_csv_lib::Options, op: &str, val: &str, want_num: Option<NumVal>, scratch: &mut Bytes) -> bool {
let kind: FilterOp = match parse_filter_op(op) { Ok(v) => v, Err(Fault::Usage(..)) => return false, };
row_matches_hint(data, spans, c, in_opts, kind, val, quote_hint_of(val, in_opts.quote), want_num, scratch)
}

pub(crate) fn test_read_header(o: &Opts, data: &[u8], opts: heme_csv_lib::Options, hdr: &mut Vec<heme_csv_lib::FieldSpan>) -> Result<heme_csv_lib::Cursor, heme_csv_lib::Error> {
let mut cur = heme_csv_lib::Cursor::new(bom_start(o, data), 1);
if o.headers {
let _ = cur.next_row(data, opts, hdr)?;
}
Ok(cur)
}

#[test]
fn a_stdin_filter_needs_only_stdio_and_processes_the_final_unterminated_record() {
rt::testing::check(|| {
{
let _layer_29 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text("id,k\n1,3\n2,-7");
let o = parse_words(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("-7"), Str::lit("-")])?;
assert_eq!(run_stdin(o)?, 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "id,k\n2,-7\n");
Ok(())
}
});
}

#[test]
fn field_scans_agree_across_word_tail_and_long_field_boundaries() {
rt::testing::check(|| {
let mut data: [u8; 66] = [0xff; 66];
assert!(!has_any(&data[1..1], b',', b'\n', b'\r'));
for end in 2u64..67 {
assert!(!has_any(&data[1..end as usize], b',', b'\n', b'\r'));
data[(end - 1) as usize] = b'\r';
assert!(has_any(&data[1..end as usize], b',', b'\n', b'\r'));
assert!(!has_any(&data[1..end as usize], b'\t', b'"', b'"'));
data[(end - 1) as usize] = b'"';
assert!(has_any(&data[1..end as usize], b'\t', b'"', b'"'));
assert!(has_any(&data[1..end as usize], b'"', b'"', b'"'));
data[(end - 1) as usize] = 0xff;
}
Ok(())
});
}

#[test]
fn carry_free_swar_handles_comma_minus_in_to_tsv_and_newline_vtab_in_to_json() {
rt::testing::check(|| {
{
let _layer_35 = rt::sys::SystemEnv::provide();
let _layer_36 = rt::sys::SystemFs::provide();
let _layer_37 = rt::sys::stdio::Null::provide();
let _layer_38 = StreamOnly::provide();

let root: Str = fresh_dir("swar_edges")?;
let end_31__ = 'defer_31: {
let p_tsv: Str = rt::text(&[&root, &"/neg.csv"]);
let p_vt: Str = rt::text(&[&root, &"/vtab.csv"]);
// Repeat enough rows to exceed the 128-byte `try_fast` gate, with ",-" across every alignment.
let mut b: Bytes = Bytes::with_capacity(512);
let mut want: Bytes = Bytes::with_capacity(512);
rt::push_bytes(&mut b, "a,b,c,d\n".as_bytes());
rt::push_bytes(&mut want, "a\tb\tc\td\n".as_bytes());
for i in 0u64..16 {
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, ",-1,-23,-456\n".as_bytes());
rt::bytes::bytes_::push_u64(&mut want, i);
rt::push_bytes(&mut want, "\t-1\t-23\t-456\n".as_bytes());
}
let fast_len: u64 = b.len() as u64;
assert!(fast_len >= 128);
{
let v = &b[..];
let got: Str = match run_stream_text(&vec![Str::lit("to-tsv"), Str::lit("-")], v) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
assert_eq!(&*got, &*rt::bytes::bytes_::into_str_lossy(want));
// A trailing error after the >= 128 B plain LF chunk reports the fast_rows-adjusted line.
let mut bad: Bytes = Bytes::with_capacity((fast_len + 16) as usize);
rt::push_bytes(&mut bad, v);
rt::push_bytes(&mut bad, "x,\"unclosed\n".as_bytes());
let (err_line, err_off) = match 'try_33: {
let _ = match run_stream_chunked(&vec![Str::lit("to-tsv"), Str::lit("-")], &bad, fast_len) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
Ok((0u64, 0u64))
} { Ok(v) => v, Err(rt::OneOf5::B(heme_csv_lib::Error::UnclosedQuote { line, offset })) => (line, offset), Err(e) => break 'defer_31 Err(e.into()), };
assert!(err_line == 18 && err_off == fast_len + 3);
}
let mut vt: Bytes = Bytes::with_capacity(256);
rt::push_bytes(&mut vt, "k,v\n".as_bytes());
for _i in 0u64..10 {
rt::push_bytes(&mut vt, "row,ok\n".as_bytes());
}
rt::push_byte(&mut vt, 0x0b);
rt::push_bytes(&mut vt, ",after\n".as_bytes());
{
let vv = &vt[..];
let got_json: Str = match run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], vv) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
assert!(got_json.contains("\"k\":\"\\u000b\",\"v\":\"after\""));
let got_dump: Str = match run_stream_text(&vec![Str::lit("dump"), Str::lit("-")], vv) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
assert!(got_dump.contains("[\"\\u000b\",\"after\"]"));
}
match rt::sys::fs::write(&p_tsv, &b) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
match rt::sys::fs::write(&p_vt, &vt) { Ok(v) => v, Err(e) => break 'defer_31 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("to-tsv"), p_tsv.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("to-json"), p_vt.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("dump"), p_vt.clone()]), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_31__
}
});
}

#[test]
fn streaming_handles_chunk_boundaries_past_256_kib_including_split_quotes_crlf_and_trailing_errors() {
rt::testing::check(|| {
{
let _layer_43 = rt::sys::SystemEnv::provide();
let _layer_44 = rt::sys::SystemFs::provide();
let _layer_45 = rt::sys::stdio::Null::provide();
let _layer_46 = StreamOnly::provide();

let root: Str = fresh_dir("stream_256k")?;
let end_39__ = 'defer_39: {
let path: Str = rt::text(&[&root, &"/big.csv"]);
let mut b: Bytes = Bytes::with_capacity(300000);
rt::push_bytes(&mut b, "id,val\n".as_bytes());
let mut r: u64 = 0;
while b.len() < 262130 {
rt::bytes::bytes_::push_u64(&mut b, r);
rt::push_bytes(&mut b, ",plain_value_abcdef\n".as_bytes());
r += 1;
}
// Span a multiline escaped-quote record right across byte 262,144 (IN_CHUNK).
rt::push_bytes(&mut b, "999999,\"line1\nwith \"\"escaped\"\" quote spanning 256k boundary\nline3\"\r\n".as_bytes());
// Also place a CRLF and plain rows after the boundary.
for j in 0u64..16 {
rt::bytes::bytes_::push_u64(&mut b, 1000000 + j);
rt::push_bytes(&mut b, ",tail\r\n".as_bytes());
}
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("headers"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("select"), Str::lit("2,1"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("filter"), Str::lit("val"), Str::lit("contains"), Str::lit("escaped"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("filter"), Str::lit("val"), Str::lit("contains"), Str::lit("\"escaped\""), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("5"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("to-tsv"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("to-json"), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("dump"), path.clone()]), 0);
// Trailing syntax error past 256 KiB is rejected even by `slice --start 0 --len 1`.
let bad: Str = rt::text(&[&root, &"/bad_tail.csv"]);
let mut bb: Bytes = Bytes::with_capacity(270000);
rt::push_bytes(&mut bb, "a,b\n".as_bytes());
while bb.len() < 262200 {
rt::push_bytes(&mut bb, "1,2\n".as_bytes());
}
rt::push_bytes(&mut bb, "3,\"unclosed\n".as_bytes());
match rt::sys::fs::write(&bad, &bb) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("count"), bad.clone()]), 2);
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("1"), bad.clone()]), 2);
// Header-only file with invalid UTF-8 header exits 0 in to-json (0 data rows).
let hdr_only: Str = rt::text(&[&root, &"/hdr_only.csv"]);
match rt::sys::fs::write(&hdr_only, &vec![0xff, 44, 97, 10]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("to-json"), hdr_only.clone()]), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_39__
}
});
}

#[test]
fn parse_i64_range_matches_signed_64_bit_decimal_boundaries() {
rt::testing::check(|| {
assert!(parse_i64_range(b"0", 0, 1) == Some(0));
assert!(parse_i64_range(b"+42", 0, 3) == Some(42));
assert!(parse_i64_range(b"-42", 0, 3) == Some(-42));
assert!(parse_i64_range(b"9223372036854775807", 0, 19) == Some(9223372036854775807));
assert!(parse_i64_range(b"-9223372036854775808", 0, 20) == Some(-9223372036854775808));
assert!(matches!(parse_i64_range(b"9223372036854775808", 0, 19), None));
assert!(matches!(parse_i64_range(b"-9223372036854775809", 0, 20), None));
assert!(matches!(parse_i64_range(b"", 0, 0), None));
assert!(matches!(parse_i64_range(b"-", 0, 1), None));
assert!(matches!(parse_i64_range(b"12x", 0, 3), None));
Ok(())
});
}

#[test]
fn filter_contains_empty_string_matches_empty_fields_and_blank_header_rows_are_preserved() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b",x\n\"\",y\nfoo,z\n";
let mut spans = Vec::new();
let mut scratch = Bytes::with_capacity(32);
let r1 = heme_csv_lib::parse_row(data, 0, opts, 1, &mut spans)?;
assert!(matches!(r1, Some(_)));
assert!(test_row_matches(data, &spans, 0, opts, "contains", "", None, &mut scratch));
// Out-of-range missing column is treated as empty and also contains "".
assert!(test_row_matches(data, &spans, 5, opts, "contains", "", None, &mut scratch));
{
let _layer_49 = rt::sys::SystemEnv::provide();
let _layer_50 = rt::sys::SystemFs::provide();

let root: Str = fresh_dir("parity2")?;
let end_47__ = 'defer_47: {
// Exercise emit_filter_fast (> 64 bytes) with empty fields and contains "".
let fast_f: Str = rt::text(&[&root, &"/fast_empty.csv"]);
let mut fb: Bytes = Bytes::new();
rt::push_bytes(&mut fb, "a,b\n".as_bytes());
for _i in 0..8u64 {
rt::push_bytes(&mut fb, ",0123456789abcdef\n".as_bytes());
}
rt::push_bytes(&mut fb, "foo,0123456789abcdef\n".as_bytes());
let fast_want: Str = match bytes_to_str(&fb) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
match rt::sys::fs::write(&fast_f, &fb) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let cap_out: Str = match run_stream_text(&vec![Str::lit("filter"), Str::lit("a"), Str::lit("contains"), Str::new(), fast_f.clone()], fast_want.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert_eq!(&*cap_out, &*fast_want);
// Blank first row `\n` is preserved (not conflated with empty input `""`).
let tsv_blank: Str = match run_stream_text(&vec![Str::lit("to-tsv"), Str::lit("-")], b"\na,b\n") { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let tsv_empty: Str = match run_stream_text(&vec![Str::lit("to-tsv"), Str::lit("-")], b"") { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert_eq!(&*tsv_blank, "\na\tb\n");
assert_eq!(tsv_empty.len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_47__
}
});
}

#[test]
fn quoted_count_and_slice_via_noopsink_and_cross_namespace_csv_for_each_row_preserve_exact_rows_and_lines() {
rt::testing::check(|| {
let mut b = Bytes::with_capacity(2048);
rt::push_bytes(&mut b, "id,note\n".as_bytes());
for i in 0u64..32 {
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, ",\"line1\r\nwith \"\"quote\"\" #".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, "\"\n".as_bytes());
}
let text: Str = bytes_to_str(&b)?;
let mut seen: u64 = 0;
let mut esc_fields: u64 = 0;
heme_csv_lib::for_each_row(text.as_bytes(), heme_csv_lib::Options::rfc4180(), |r, fields| {
assert!(r.fields == 2 && fields.len() == 2);
if matches!(fields[1].quoting, heme_csv_lib::Quoting::Escaped) {
esc_fields += 1;
}
seen += 1;
})?;
assert!(seen == 33 && esc_fields == 32);
let cnt_str: Str = run_stream_text(&vec![Str::lit("count"), Str::lit("-")], text.as_bytes())?;
let slc_str: Str = run_stream_text(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("10"), Str::lit("--len"), Str::lit("2"), Str::lit("-")], text.as_bytes())?;
assert_eq!(&*cnt_str, "32\t2\n");
assert!(slc_str.starts_with("id,note\n10,\"line1\r\nwith \"\"quote\"\" #10\"\n11,\"line1\r\nwith \"\"quote\"\" #11\"\n"));
Ok(())
});
}

#[test]
fn t_1_column_select_emits_quoted_empty_record_across_64b_slow_path_64b_fast_path_blank_rows_and_ragged_rows() {
rt::testing::check(|| {
// 1. < 64 B input with leading empty field, `""`, ragged missing col 3, and blank row.
let slow_in = ",Portland\n\"\",Seattle\n\nAlice,Boston\n";
let out_c1: Str = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("1"), Str::lit("-")], slow_in.as_bytes())?;
let out_c3: Str = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("3"), Str::lit("-")], b"a,b,x\nc\n\nd,e\n")?;
let dump_c1: Str = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("dump"), Str::lit("-")], out_c1.as_bytes())?;
assert_eq!(&*out_c1, "\"\"\n\"\"\n\"\"\nAlice\n");
assert_eq!(&*out_c3, "x\n\"\"\n\"\"\n\"\"\n");
assert_eq!(&*dump_c1, "[\"\"]\n[\"\"]\n[\"\"]\n[\"Alice\"]\n");
// 2. >= 64 B input with empty col 1, ragged missing col 3, and blank line.
let mut fast_in = Bytes::with_capacity(256);
let mut want_f1 = Bytes::with_capacity(128);
let mut want_f3 = Bytes::with_capacity(128);
for i in 0u64..8 {
if (i % 3) == 0 {
rt::push_bytes(&mut fast_in, "Alice,Seattle,OR\n".as_bytes());
rt::push_bytes(&mut want_f1, "Alice\n".as_bytes());
rt::push_bytes(&mut want_f3, "OR\n".as_bytes());
} else if (i % 3) == 1 {
rt::push_bytes(&mut fast_in, ",Portland\n".as_bytes());
rt::push_bytes(&mut want_f1, "\"\"\n".as_bytes());
rt::push_bytes(&mut want_f3, "\"\"\n".as_bytes());
} else {
rt::push_bytes(&mut fast_in, "Bob,Austin\n\n".as_bytes());
rt::push_bytes(&mut want_f1, "Bob\n\"\"\n".as_bytes());
rt::push_bytes(&mut want_f3, "\"\"\n\"\"\n".as_bytes());
}
}
let got_f1: Str = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("1"), Str::lit("-")], &fast_in)?;
let got_f3: Str = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("3"), Str::lit("-")], &fast_in)?;
assert!(fast_in.len() >= 64);
assert!(got_f1.as_bytes() == &want_f1);
assert!(got_f3.as_bytes() == &want_f3);
Ok(())
});
}

pub(crate) fn usage_err(words: &Vec<Str>) -> Option<Str> {
match 'try_53: {
let _ = match parse_words(words) { Ok(v) => v, Err(e) => break 'try_53 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Usage(msg)) => Some(msg), }
}

#[test]
fn filter_accepts_negative_and_dash_prefixed_values_and_omits_file_for_piped_stdin() {
rt::testing::check(|| {
let f1 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7"), Str::lit("f.csv")])?;
assert!(matches!(f1.action, Action::Run(Cmd::Filter)) && f1.args[0] == "v" && f1.args[1] == ">" && f1.args[2] == "-7");
assert!(f1.input.display() == "f.csv" && !f1.input.is_stdin());
let f2 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit("=="), Str::lit("-5"), Str::lit("f.csv")])?;
assert!(f2.args[2] == "-5" && f2.input.display() == "f.csv" && !f2.input.is_stdin());
let f3 = parse_words(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("-h"), Str::lit("f.csv")])?;
assert!(matches!(f3.action, Action::Run(Cmd::Filter)) && f3.args[2] == "-h" && f3.input.display() == "f.csv");
let f4 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7"), Str::lit("-")])?;
assert!(f4.args[2] == "-7" && f4.input.display() == "-" && matches!(f4.input, Input::ExplicitStdin));
let f5 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7"), Str::lit("--"), Str::lit("-")])?;
assert!(f5.args[2] == "-7" && f5.input.display() == "-" && !f5.input.is_stdin());
let f6 = parse_words(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("-d"), Str::lit("-")])?;
assert!(f6.args[2] == "-d" && f6.input.display() == "-" && matches!(f6.input, Input::ExplicitStdin));
let f7 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7"), Str::lit("--no-headers"), Str::lit("f.csv")])?;
assert!(!f7.headers && f7.args[2] == "-7" && f7.input.display() == "f.csv");
// Piped stdin without explicit `-`.
let p1 = parse_words(&vec![Str::lit("count")])?;
assert!(matches!(p1.action, Action::Run(Cmd::Count)) && matches!(p1.input, Input::ImplicitStdin));
let p2 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("2")])?;
assert!(matches!(p2.action, Action::Run(Cmd::Filter)) && p2.args[2] == "2" && matches!(p2.input, Input::ImplicitStdin));
let p3 = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7")])?;
assert!(p3.args[2] == "-7" && matches!(p3.input, Input::ImplicitStdin));
let p4 = parse_words(&vec![Str::lit("select"), Str::lit("1,2")])?;
assert!(matches!(p4.action, Action::Run(Cmd::Select)) && p4.args[0] == "1,2" && matches!(p4.input, Input::ImplicitStdin));
let p5 = parse_words(&vec![Str::lit("headers")])?;
assert!(matches!(p5.action, Action::Run(Cmd::Headers)) && matches!(p5.input, Input::ImplicitStdin));
let p6 = parse_words(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("--"), Str::lit("-7")])?;
assert!(p6.args[2] == "-7" && matches!(p6.input, Input::ImplicitStdin));
let p7 = parse_words(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("--"), Str::lit("--"), Str::lit("f.csv")])?;
assert!(p7.args[2] == "--" && p7.input.display() == "f.csv" && !p7.input.is_stdin());
// `-h` outside the filter <VAL> slot still triggers help.
assert!(matches!(parse_words(&vec![Str::lit("filter"), Str::lit("-h")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7"), Str::lit("-h")])?.action, Action::Help));
// `headers --no-headers` and bad invocations return specific diagnostic reasons.
match usage_err(&vec![Str::lit("headers"), Str::lit("--no-headers"), Str::lit("f.csv")]) {
Some(value) => { assert!(value.contains("--no-headers")); },
None => { assert!(false); },
}
match usage_err(&Vec::new()) {
Some(value) => { assert!(value.contains("missing command")); },
None => { assert!(false); },
}
match usage_err(&vec![Str::lit("nope"), Str::lit("f.csv")]) {
Some(value) => { assert!(value.contains("unknown command")); },
None => { assert!(false); },
}
{
let _layer_57 = rt::sim::SimDisk::provide();

{
let _layer_54 = rt::sys::SimFs::provide();
let _layer_55 = rt::sys::stdio::Capture::provide();
let _layer_56 = StreamOnly::provide();

rt::sys::stdio::Capture::feed_text("a,b\n1,2\n");
assert_eq!(exec_words(&vec![Str::lit("count")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\t2\n");
Ok(())
}
}
});
}

#[test]
fn filter_numeric_comparison_handles_floats_large_i64_rejects_non_numeric_cells_and_keeps_lexical_dates() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"2.5,10.2,-5.0,1e3,abc,-,inf,nan,,9007199254740993,2026-01-15\n";
let mut spans = Vec::new();
let mut scratch = Bytes::with_capacity(64);
let _ = heme_csv_lib::parse_row(data, 0, opts, 1, &mut spans)?;
// Float & scientific comparisons.
let w2 = num_of_str("2.5");
assert!(matches!(w2, Some(_)));
assert!(!test_row_matches(data, &spans, 0, opts, ">", "2.5", w2, &mut scratch));
assert!(test_row_matches(data, &spans, 1, opts, ">", "2.5", w2, &mut scratch));
assert!(test_row_matches(data, &spans, 0, opts, "<", "10.2", num_of_str("10.2"), &mut scratch));
assert!(test_row_matches(data, &spans, 2, opts, "<", "-4.5", num_of_str("-4.5"), &mut scratch));
assert!(test_row_matches(data, &spans, 2, opts, ">", "-6", num_of_str("-6"), &mut scratch));
assert!(!test_row_matches(data, &spans, 2, opts, ">", "-5", num_of_str("-5"), &mut scratch));
assert!(!test_row_matches(data, &spans, 2, opts, "<", "-5", num_of_str("-5"), &mut scratch));
assert!(test_row_matches(data, &spans, 3, opts, ">", "999", num_of_str("999"), &mut scratch));
assert!(!test_row_matches(data, &spans, 3, opts, ">", "1000.0", num_of_str("1000.0"), &mut scratch));
// Non-numeric / non-finite / empty cells NEVER match numeric `>` or `<`.
for &col in [4u64, 5u64, 6u64, 7u64, 8u64].iter() {
assert!(!test_row_matches(data, &spans, col, opts, ">", "0", num_of_str("0"), &mut scratch));
assert!(!test_row_matches(data, &spans, col, opts, "<", "0", num_of_str("0"), &mut scratch));
assert!(!test_row_matches(data, &spans, col, opts, ">", "-999", num_of_str("-999"), &mut scratch));
assert!(!test_row_matches(data, &spans, col, opts, "<", "999", num_of_str("999"), &mut scratch));
}
assert!(matches!(num_of_str("inf"), None));
assert!(matches!(num_of_str("nan"), None));
assert!(matches!(num_of_str("1e500"), None));
// Exact 64-bit integer precision vs float `2^53`.
assert!(test_row_matches(data, &spans, 9, opts, ">", "9007199254740992.0", num_of_str("9007199254740992.0"), &mut scratch));
assert!(!test_row_matches(data, &spans, 9, opts, "<", "9007199254740992.0", num_of_str("9007199254740992.0"), &mut scratch));
// Non-numeric target (ISO date) still uses lexicographic comparison.
assert!(matches!(num_of_str("2026-01-01"), None));
assert!(test_row_matches(data, &spans, 10, opts, ">", "2026-01-01", None, &mut scratch));
assert!(test_row_matches(data, &spans, 10, opts, "<", "2026-02-01", None, &mut scratch));
Ok(())
});
}

#[test]
fn out_of_range_column_indexes_exit_2_and_select_preserves_spaced_header_names() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let spaced: &[u8] = b" a ,b, \n";
let hdr = spans_of(spaced);
// Exact match with spaces wins before trimming; ` b` trims to `b` when no exact match exists.
let c_exact = resolve_cols(" a , b, ", spaced, &hdr, Some(hdr.len() as u64), true, opts)?;
assert!(c_exact.len() == 3 && c_exact[0] == 0 && c_exact[1] == 1 && c_exact[2] == 2);
// Out-of-range index fails.
assert_eq!(cols_or("4", spaced, &hdr, opts)[0], 999);
assert_eq!(cols_or("99", spaced, &hdr, opts)[0], 999);
{
let _layer_62 = rt::sim::SimDisk::provide();

{
let _layer_59 = rt::sys::SimFs::provide();
let _layer_60 = rt::sys::stdio::Null::provide();
let _layer_61 = StreamOnly::provide();

rt::sys::write_text("two.csv", "a,b\n1,2\n")?;
assert_eq!(exec_words(&vec![Str::lit("select"), Str::lit("99"), Str::lit("two.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("select"), Str::lit("3"), Str::lit("two.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("filter"), Str::lit("99"), Str::lit("=="), Str::lit("1"), Str::lit("two.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("99"), Str::lit("two.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--no-headers"), Str::lit("filter"), Str::lit("3"), Str::lit("=="), Str::lit("1"), Str::lit("two.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("a"), Str::lit("two.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("select"), Str::lit("2"), Str::lit("two.csv")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("2"), Str::lit("two.csv")]), 0);
Ok(())
}
}
});
}

pub(crate) fn run_stream_chunked(words: &Vec<Str>, input: &[u8], chunk_sz: u64) -> Result<Str, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let o = parse_words(words).map_err(rt::OneOf5::C)?;
let mut st = stream_new(o).map_err(rt::OneOf5::C)?;
{
let _layer_64 = rt::sys::stdio::Capture::provide();

let mut pos: u64 = 0;
let mut done: bool = false;
while pos < input.len() as u64 && !done {
let take: u64 = if input.len() as u64 - pos < chunk_sz {
input.len() as u64 - pos
} else {
chunk_sz
};
done = stream_feed(&mut st, &input[pos as usize..(pos + take) as usize])?;
pos += take;
}
if !done {
stream_eof(&mut st)?;
}
stream_finish(&mut st).map_err(rt::OneOf5::D)?;
Ok(rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf5::E)?)
}
}

pub(crate) fn run_stream_text(words: &Vec<Str>, input: &[u8]) -> Result<Str, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let sz: u64 = if !input.is_empty() {
input.len() as u64
} else {
1
};
run_stream_chunked(words, input, sz)
}

#[test]
fn filter_and_handle_floats_negative_numbers_large_i64_and_reject_non_numeric_cells() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"9.5,10,99.5,500,500.01,-12.5,abc,nan,inf,,9007199254740993\n";
let mut spans = Vec::new();
let mut scratch = Bytes::with_capacity(64);
let _ = heme_csv_lib::parse_row(data, 0, opts, 1, &mut spans)?;
// Classic string-compare traps: "9.5" > "10" and "abc" > "10" MUST be false!
assert!(!test_row_matches(data, &spans, 0, opts, ">", "10", num_of_str("10"), &mut scratch));
assert!(test_row_matches(data, &spans, 0, opts, "<", "10", num_of_str("10"), &mut scratch));
assert!(!test_row_matches(data, &spans, 6, opts, ">", "10", num_of_str("10"), &mut scratch));
assert!(!test_row_matches(data, &spans, 6, opts, ">=", "10", num_of_str("10"), &mut scratch));
assert!(!test_row_matches(data, &spans, 6, opts, "<=", "10", num_of_str("10"), &mut scratch));
// Inclusive >= and <= on decimals and integers.
let w99 = num_of_str("99.5");
assert!(test_row_matches(data, &spans, 2, opts, ">=", "99.5", w99, &mut scratch));
assert!(test_row_matches(data, &spans, 2, opts, "<=", "99.5", w99, &mut scratch));
assert!(!test_row_matches(data, &spans, 2, opts, ">", "99.5", w99, &mut scratch));
assert!(!test_row_matches(data, &spans, 2, opts, "<", "99.5", w99, &mut scratch));
assert!(test_row_matches(data, &spans, 3, opts, ">=", "500", num_of_str("500"), &mut scratch));
assert!(test_row_matches(data, &spans, 4, opts, ">", "500", num_of_str("500"), &mut scratch));
assert!(test_row_matches(data, &spans, 5, opts, "<=", "-12.5", num_of_str("-12.5"), &mut scratch));
assert!(test_row_matches(data, &spans, 5, opts, ">=", "-12.5", num_of_str("-12.5"), &mut scratch));
// Non-numeric / nan / inf / empty NEVER match any numeric ordering op.
for &col in [6u64, 7u64, 8u64, 9u64].iter() {
for &op in [">", "<", ">=", "<="].iter() {
assert!(!test_row_matches(data, &spans, col, opts, op, "0", num_of_str("0"), &mut scratch));
assert!(!test_row_matches(data, &spans, col, opts, op, "99.5", w99, &mut scratch));
}
}
// Exact >53-bit i64 precision preserved with >= and <=.
assert!(test_row_matches(data, &spans, 10, opts, ">=", "9007199254740993", num_of_str("9007199254740993"), &mut scratch));
assert!(test_row_matches(data, &spans, 10, opts, "<=", "9007199254740993", num_of_str("9007199254740993"), &mut scratch));
assert!(!test_row_matches(data, &spans, 10, opts, "<=", "9007199254740992", num_of_str("9007199254740992"), &mut scratch));
// End-to-end CRLF fast path (>= 64 B) with float filter `amount < 99.5` and `>= 500`.
let mut big = Bytes::with_capacity(256);
rt::push_bytes(&mut big, "id,amount\r\n1,9.5\r\n2,99.49\r\n3,99.5\r\n4,500\r\n5,500.5\r\n6,abc\r\n7,10.25\r\n8,1200.0\r\n".as_bytes());
{
let got_lt = run_stream_text(&vec![Str::lit("filter"), Str::lit("amount"), Str::lit("<"), Str::lit("99.5"), Str::lit("-")], &big)?;
assert_eq!(&*got_lt, "id,amount\n1,9.5\n2,99.49\n7,10.25\n");
let got_ge = run_stream_text(&vec![Str::lit("filter"), Str::lit("amount"), Str::lit(">="), Str::lit("500"), Str::lit("-")], &big)?;
assert_eq!(&*got_ge, "id,amount\n4,500\n5,500.5\n8,1200.0\n");
Ok(())
}
});
}

#[test]
fn actionable_1_line_errors_for_bad_column_select_0_select_99_bad_filter_op_and_negative_slice() {
rt::testing::check(|| {
let opts = heme_csv_lib::Options::rfc4180();
let data: &[u8] = b"a,b,c\n1,2,3\n";
let hdr = spans_of(data);
let e_name: Str = match 'try_67: {
let _ = match resolve_cols("foo", data, &hdr, Some(3), true, opts) { Ok(v) => v, Err(e) => break 'try_67 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), };
assert!(e_name == "no column named 'foo'" && !e_name.contains("\n"));
let e_zero: Str = match 'try_68: {
let _ = match resolve_cols("0", data, &hdr, Some(3), true, opts) { Ok(v) => v, Err(e) => break 'try_68 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), };
assert!(e_zero.contains("1-based") && !e_zero.contains("\n"));
let e_oob: Str = match 'try_69: {
let _ = match resolve_cols("99", data, &hdr, Some(3), true, opts) { Ok(v) => v, Err(e) => break 'try_69 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), };
assert!(e_oob == "column index 99 out of range (1..=3)" && !e_oob.contains("\n"));
let e_op: Str = match 'try_70: {
let _ = match parse_filter_op("~=") { Ok(v) => v, Err(e) => break 'try_70 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg, };
assert!(e_op.contains("unknown operator '~='") && e_op.contains(">=") && e_op.contains("<=") && !e_op.contains("\n"));
match usage_err(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("-1"), Str::lit("f.csv")]) {
Some(value) => { assert!(value.contains("non-negative") && !value.contains("\n")); },
None => { assert!(false); },
}
match usage_err(&vec![Str::lit("slice"), Str::lit("--len"), Str::lit("-5"), Str::lit("f.csv")]) {
Some(value) => { assert!(value.contains("non-negative") && !value.contains("\n")); },
None => { assert!(false); },
}
match usage_err(&vec![Str::lit("slice"), Str::lit("--start=-2"), Str::lit("f.csv")]) {
Some(value) => { assert!(value.contains("non-negative") && !value.contains("\n")); },
None => { assert!(false); },
}
// Empty file rejects out-of-range select index with exit 2.
{
let _layer_74 = rt::sim::SimDisk::provide();

{
let _layer_71 = rt::sys::SimFs::provide();
let _layer_72 = rt::sys::stdio::Null::provide();
let _layer_73 = StreamOnly::provide();

rt::sys::write_text("empty.csv", "")?;
assert_eq!(exec_words(&vec![Str::lit("select"), Str::lit("1"), Str::lit("empty.csv")]), 2);
Ok(())
}
}
});
}

#[test]
fn to_json_preserves_duplicate_headers_and_ragged_extra_fields_and_skips_blank_lines_on_slow_and_fast_paths() {
rt::testing::check(|| {
// Slow path (< 64 B): duplicate header `a,b,a`, blank line, quoted empty `""`, ragged extra columns.
let small: &[u8] = b"a,b,a\n1,2,3\n\n4,5,6,7,8\n9\n\"\"\n";
let got_small = run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], small)?;
let want_small: Str = Str::lit("{\"a\":\"1\",\"b\":\"2\",\"a_2\":\"3\"}\n{\"a\":\"4\",\"b\":\"5\",\"a_2\":\"6\",\"_extra_1\":\"7\",\"_extra_2\":\"8\"}\n{\"a\":\"9\",\"b\":\"\",\"a_2\":\"\"}\n{\"a\":\"\",\"b\":\"\",\"a_2\":\"\"}\n");
assert_eq!(&*got_small, &*want_small);
// Header collision avoidance for both `_2` and `_extra_1`.
let col: &[u8] = b"a,a,a_2,_extra_1\n1,2,3,4,5\n";
let got_col = run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], col)?;
assert_eq!(&*got_col, "{\"a\":\"1\",\"a_3\":\"2\",\"a_2\":\"3\",\"_extra_1\":\"4\",\"_extra_2\":\"5\"}\n");
// Fast path (>= 64 B, CRLF, valid UTF-8, blank CRLF lines, ragged extra fields, duplicate header).
let mut fast = Bytes::with_capacity(512);
rt::push_bytes(&mut fast, "k,k\r\ncafé,naïve\r\n\r\n東京,大阪,extra_a,extra_b\r\nshort_only\r\n".as_bytes());
rt::push_bytes(&mut fast, "pad01234567890123456789,pad01234567890123456789\r\n".as_bytes());
{
let got_fast = run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], &fast)?;
let mut want = Bytes::new();
rt::push_bytes(&mut want, "{\"k\":\"café\",\"k_2\":\"naïve\"}\n".as_bytes());
rt::push_bytes(&mut want, "{\"k\":\"東京\",\"k_2\":\"大阪\",\"_extra_1\":\"extra_a\",\"_extra_2\":\"extra_b\"}\n".as_bytes());
rt::push_bytes(&mut want, "{\"k\":\"short_only\",\"k_2\":\"\"}\n".as_bytes());
rt::push_bytes(&mut want, "{\"k\":\"pad01234567890123456789\",\"k_2\":\"pad01234567890123456789\"}\n".as_bytes());
assert_eq!(&*got_fast, &*bytes_to_str(&want).unwrap_or_default());
// `dump` still preserves blank lines as `[]\n` even on CRLF fast path!
let got_dump = run_stream_text(&vec![Str::lit("dump"), Str::lit("-")], &fast)?;
assert!(got_dump.contains("\n[]\n"));
Ok(())
}
});
}

#[test]
fn utf_8_bom_is_stripped_by_default_bom_is_accepted_and_keep_bom_preserves_raw_bytes() {
rt::testing::check(|| {
let mut raw = Bytes::new();
rt::push_byte(&mut raw, 0xef);
rt::push_byte(&mut raw, 0xbb);
rt::push_byte(&mut raw, 0xbf);
rt::push_bytes(&mut raw, "a,b\n1,2\n".as_bytes());
{
let v = &raw[..];
// Default strips BOM so `select a` works without passing `--bom`!
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("a"), Str::lit("-")], v)?, "a\n1\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("--bom"), Str::lit("select"), Str::lit("a"), Str::lit("-")], v)?, "a\n1\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], v)?, "{\"a\":\"1\",\"b\":\"2\"}\n");
// `--keep-bom` keeps raw `\xef\xbb\xbfa`, so `select a` reports missing column.
let keep_failed: bool = match 'try_75: {
let _ = match run_stream_text(&vec![Str::lit("--keep-bom"), Str::lit("select"), Str::lit("a"), Str::lit("-")], v) { Ok(v) => v, Err(e) => break 'try_75 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf5::C(Fault::Usage(msg))) => msg == "no column named 'a'", Err(e) => {
let e = match e { rt::OneOf5::A(e) => rt::OneOf4::A(e), rt::OneOf5::B(e) => rt::OneOf4::B(e), rt::OneOf5::C(_) => unreachable!(), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.into())
}, };
assert!(keep_failed);
Ok(())
}
});
}

#[test]
fn implicit_stdin_works_for_all_commands_and_rejects_interactive_tty_without_explicit() {
rt::testing::check(|| {
let mut cmds: Vec<Vec<Str>> = Vec::new();
cmds.push(vec![Str::lit("count")]);
cmds.push(vec![Str::lit("headers")]);
cmds.push(vec![Str::lit("select"), Str::lit("1")]);
cmds.push(vec![Str::lit("filter"), Str::lit("1"), Str::lit("=="), Str::lit("1")]);
cmds.push(vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("1")]);
cmds.push(vec![Str::lit("to-tsv")]);
cmds.push(vec![Str::lit("to-json")]);
cmds.push(vec![Str::lit("dump")]);
for ci in 0..cmds.len() as u64 {
let words: Vec<Str> = rt::clone_vec(&cmds[ci as usize]);
let o = parse_words(&words)?;
assert!(matches!(o.input, Input::ImplicitStdin));
{
let _layer_80 = rt::sim::SimDisk::provide();

{
let _layer_77 = rt::sys::SimFs::provide();
let _layer_78 = rt::sys::stdio::Capture::provide();
let _layer_79 = StreamOnly::provide();

rt::sys::stdio::Capture::feed_text("a,b\n1,2\n");
assert_eq!(exec_words(&words), 0);
assert!(!rt::sys::stdio::Capture::stdout_bytes().is_empty());
rt::sys::stdio::Capture::set_tty(true);
assert_eq!(exec_words(&words), 2);
}
}
}
// Explicit `-` is allowed even when stdin reports TTY.
{
let _layer_84 = rt::sim::SimDisk::provide();

{
let _layer_81 = rt::sys::SimFs::provide();
let _layer_82 = rt::sys::stdio::Capture::provide();
let _layer_83 = StreamOnly::provide();

rt::sys::stdio::Capture::set_tty(true);
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("-")]), 0);
Ok(())
}
}
});
}

#[test]
fn lenient_vs_strict_quoting_handles_trailing_text_and_bare_quotes_consistently_in_bcsv() {
rt::testing::check(|| {
let data: &[u8] = b"a,b\n\"ab\"cd,x\"y\n";
let got_dump = run_stream_text(&vec![Str::lit("dump"), Str::lit("-")], data)?;
assert_eq!(&*got_dump, "[\"a\",\"b\"]\n[\"\\\"ab\\\"cd\",\"x\\\"y\"]\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("count"), Str::lit("-")], data)?, "1\t2\n");
{
let _layer_88 = rt::sim::SimDisk::provide();

{
let _layer_85 = rt::sys::SimFs::provide();
let _layer_86 = rt::sys::stdio::Null::provide();
let _layer_87 = StreamOnly::provide();

rt::sys::write_text("trail.csv", "a,b\n1,2\n\"ab\"cd,3\n")?;
rt::sys::write_text("bare.csv", "a,b\n1,2\nx\"y,3\n")?;
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("trail.csv")]), 0);
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("bare.csv")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--strict"), Str::lit("count"), Str::lit("trail.csv")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--strict"), Str::lit("count"), Str::lit("bare.csv")]), 2);
Ok(())
}
}
});
}

#[test]
fn invalid_utf_8_reports_exact_1_based_line_numbers_in_to_json_and_dump_including_multiline_and_post_fast_path_rows() {
rt::testing::check(|| {
// 1. Plain row 4 (past >= 64 B valid UTF-8 fast-path prefix!).
let mut b1 = Bytes::new();
rt::push_bytes(&mut b1, "k,v\ncafé_01234567890123456789,ok1\ncafé_01234567890123456789,ok2\nbad,".as_bytes());
rt::push_byte(&mut b1, 0xff);
rt::push_byte(&mut b1, 10);
{
let v = &b1[..];
let ln_json: u64 = match 'try_89: {
let _ = match run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], v) { Ok(v) => v, Err(e) => break 'try_89 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf5::A(BadUtf8::Invalid { line, at })) => {
assert_eq!(at, 0);
line
}, Err(e) => {
let e = match e { rt::OneOf5::A(_) => unreachable!(), rt::OneOf5::B(e) => rt::OneOf4::A(e), rt::OneOf5::C(e) => rt::OneOf4::B(e), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.clone().into())
}, };
assert_eq!(ln_json, 4);
let ln_dump: u64 = match 'try_90: {
let _ = match run_stream_text(&vec![Str::lit("dump"), Str::lit("-")], v) { Ok(v) => v, Err(e) => break 'try_90 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf5::A(BadUtf8::Invalid { line, at })) => {
assert_eq!(at, 0);
line
}, Err(e) => {
let e = match e { rt::OneOf5::A(_) => unreachable!(), rt::OneOf5::B(e) => rt::OneOf4::A(e), rt::OneOf5::C(e) => rt::OneOf4::B(e), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.into())
}, };
assert_eq!(ln_dump, 4);
}
// 2. Multiline quoted/escaped field with invalid UTF-8 on line 4 inside row starting on line 2.
let mut b2 = Bytes::new();
rt::push_bytes(&mut b2, "k\n\"line2\n\"\"line3\"\"\nxy".as_bytes());
rt::push_byte(&mut b2, 0x80);
rt::push_bytes(&mut b2, "\"\n".as_bytes());
{
let ln_ml: u64 = match 'try_91: {
let _ = match run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], &b2) { Ok(v) => v, Err(e) => break 'try_91 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf5::A(BadUtf8::Invalid { line, .. })) => line, Err(e) => {
let e = match e { rt::OneOf5::A(_) => unreachable!(), rt::OneOf5::B(e) => rt::OneOf4::A(e), rt::OneOf5::C(e) => rt::OneOf4::B(e), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.into())
}, };
assert_eq!(ln_ml, 4);
}
// 3. Multiline header with invalid UTF-8 on line 2.
let mut b3 = Bytes::new();
rt::push_bytes(&mut b3, "\"h1\n".as_bytes());
rt::push_byte(&mut b3, 0xff);
rt::push_bytes(&mut b3, "\",b\n1,2\n".as_bytes());
{
let ln_h: u64 = match 'try_92: {
let _ = match run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], &b3) { Ok(v) => v, Err(e) => break 'try_92 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf5::A(BadUtf8::Invalid { line, .. })) => line, Err(e) => {
let e = match e { rt::OneOf5::A(_) => unreachable!(), rt::OneOf5::B(e) => rt::OneOf4::A(e), rt::OneOf5::C(e) => rt::OneOf4::B(e), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.into())
}, };
assert_eq!(ln_h, 2);
Ok(())
}
});
}

#[test]
fn select_remaps_validated_lf_spans_clears_missing_slots_and_rolls_partial_rows_back() {
rt::testing::check(|| {
let mut data = Bytes::new();
let mut expected = Bytes::new();
rt::push_bytes(&mut data, "id;city;note\n".as_bytes());
rt::push_bytes(&mut expected, "note;id;city;note\n".as_bytes());
for _i in 0u64..12 {
rt::push_bytes(&mut data, "1;'Oslo';'two;\nlines ''ok'''\n2;Paris\n3;;''\n\n".as_bytes());
rt::push_bytes(&mut expected, "'two;\nlines ''ok''';1;Oslo;'two;\nlines ''ok'''\n;2;Paris;\n;3;;\n;;;\n".as_bytes());
}
rt::push_bytes(&mut data, "4;Berlin;'end;here'\r\n5;Rome;tail".as_bytes());
rt::push_bytes(&mut expected, "'end;here';4;Berlin;'end;here'\ntail;5;Rome;tail\n".as_bytes());
for &size in [1u64, 64, 95, 129, 257, 65536].iter() {
let words: Vec<Str> = vec![Str::lit("--strict"), Str::lit("-d"), Str::lit(";"), Str::lit("-q"), Str::lit("'"), Str::lit("select"), Str::lit("note,id,city,note")];
let got = run_stream_chunked(&words, &data, size)?;
assert!(got.as_bytes() == &expected);
}
Ok(())
});
}

#[test]
fn select_recognizes_a_quoted_field_starting_at_a_simd_boundary_with_no_separator_in_its_block() {
rt::testing::check(|| {
let wide = "0123456789012345678901234567890123456789012345678901234567890123";
let input = rt::text(&[&"a,b\n\"", &wide, &"\",1\n\"\",2\n\"", &wide, &"\",3\n\"\",4\n"]);
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("b,a,b")], input.as_bytes())?, &*rt::text(&[&"b,a,b\n1,", &wide, &",1\n2,,2\n3,", &wide, &",3\n4,,4\n"]));
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("a")], input.as_bytes())?, &*rt::text(&[&"a\n", &wide, &"\n\"\"\n", &wide, &"\n\"\"\n"]));
Ok(())
});
}

#[test]
fn select_protects_only_the_leading_copy_of_a_repeated_comment_field() {
rt::testing::check(|| {
let input = "id,note\n#skip\n1,\"#first\"\n2,\"#two\nlines\"\n3,\"\"\n";
for &size in [1u64, 65536].iter() {
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("select"), Str::lit("note,id,note")], input.as_bytes(), size)?, "note,id,note\n\"#first\",1,#first\n\"#two\nlines\",2,\"#two\nlines\"\n,3,\n");
}
Ok(())
});
}

#[test]
fn reordered_select_skips_unrequested_plain_blocks_and_reports_a_late_strict_quote_error() {
rt::testing::check(|| {
let mut input = Bytes::new();
rt::push_bytes(&mut input, "id,skip,tail\n".as_bytes());
let mut expected = Bytes::new();
rt::push_bytes(&mut expected, "tail,id\n".as_bytes());
for _i in 0u64..8 {
rt::push_bytes(&mut input, "1,abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz,ok\n".as_bytes());
rt::push_bytes(&mut expected, "ok,1\n".as_bytes());
}
let got = run_stream_text(&vec![Str::lit("select"), Str::lit("tail,id")], &input)?;
assert!(got.as_bytes() == &expected);
rt::push_bytes(&mut input, "2,bad\"quote,broken\n".as_bytes());
for _i in 0u64..16 {
rt::push_bytes(&mut input, "3,x,y\n".as_bytes());
}
for &size in [1u64, 65536].iter() {
let line = match 'try_99: {
let _ = match run_stream_chunked(&vec![Str::lit("--strict"), Str::lit("select"), Str::lit("tail,id")], &input, size) { Ok(v) => v, Err(e) => break 'try_99 Err(e) };
Ok(0u64)
} { Ok(v) => v, Err(rt::OneOf5::B(heme_csv_lib::Error::BareQuote { line, .. })) => line, Err(e) => return Err(e.into()), };
assert_eq!(line, 10);
}
Ok(())
});
}

#[test]
fn crlf_fast_paths_normalize_to_lf_bare_cr_falls_back_safely_and_sparse_late_column_select_matches() {
rt::testing::check(|| {
let mut crlf = Bytes::with_capacity(512);
rt::push_bytes(&mut crlf, "a,b,c\r\n".as_bytes());
for i in 0u64..16 {
rt::bytes::bytes_::push_u64(&mut crlf, i);
rt::push_bytes(&mut crlf, ",val_xyz,tail\r\n".as_bytes());
}
// Add a bare CR record at the end so bare-CR fallback is exercised in the same buffer.
rt::push_bytes(&mut crlf, "99,bare,cr\r100,last,ok\r\n".as_bytes());
{
let v = &crlf[..];
assert_eq!(&*run_stream_text(&vec![Str::lit("count"), Str::lit("-")], v)?, "18\t3\n");
let tsv = run_stream_text(&vec![Str::lit("to-tsv"), Str::lit("-")], v)?;
assert!(!tsv.contains("\r") && tsv.contains("99\tbare\tcr\n100\tlast\tok\n"));
let slc = run_stream_text(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("15"), Str::lit("--len"), Str::lit("3"), Str::lit("-")], v)?;
assert_eq!(&*slc, "a,b,c\n15,val_xyz,tail\n99,bare,cr\n100,last,ok\n");
let sel = run_stream_text(&vec![Str::lit("select"), Str::lit("3,1,3"), Str::lit("-")], v)?;
assert!(sel.starts_with("c,a,c\ntail,0,tail\n") && sel.contains("cr,99,cr\n") && !sel.contains("\r"));
}
// Valid UTF-8 with ASCII delimiter passes dump; splitting inside UTF-8 via 0xc3 delimiter fails BadUtf8.
let mut hi = Bytes::new();
for _i in 0u64..8 {
rt::push_bytes(&mut hi, "café_0123456789\n".as_bytes());
}
{
let v = &hi[..];
let ok_dump: Str = run_stream_text(&vec![Str::lit("dump"), Str::lit("-")], v)?;
assert!(ok_dump.contains("\"café_0123456789\""));
let mut o = parse_words(&vec![Str::lit("dump"), Str::lit("-")])?;
o.delim = 0xc3;
let mut st = stream_new(o)?;
let rejected: bool = {
let _layer_103 = rt::sys::stdio::Null::provide();

match 'try_102: {
let _ = match stream_feed(&mut st, v) { Ok(v) => v, Err(e) => break 'try_102 Err(e) };
match stream_eof(&mut st) { Ok(v) => v, Err(e) => break 'try_102 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf5::A(BadUtf8::Invalid { .. })) => true, Err(e) => {
let e = match e { rt::OneOf5::A(_) => unreachable!(), rt::OneOf5::B(e) => rt::OneOf4::A(e), rt::OneOf5::C(e) => rt::OneOf4::B(e), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.into())
}, }
};
assert!(rejected);
Ok(())
}
});
}

#[test]
fn streamreader_chunked_parity_across_1_2_3_7_17_64_512_65536_byte_chunks_for_all_commands() {
rt::testing::check(|| {
let mut raw = Bytes::with_capacity(2048);
// Leading UTF-8 BOM + CRLF + quoted newlines + escaped quotes + blank lines + ragged rows + UTF-8 + no trailing NL
rt::push_byte(&mut raw, 0xef);
rt::push_byte(&mut raw, 0xbb);
rt::push_byte(&mut raw, 0xbf);
rt::push_bytes(&mut raw, "id,name,score,note,id\r\n".as_bytes());
rt::push_bytes(&mut raw, "1,\"Smith, Alice\",98.5,\"line1\r\nwith \"\"escaped\"\"\nline3\",x1\r\n".as_bytes());
rt::push_bytes(&mut raw, "\r\n".as_bytes());
rt::push_bytes(&mut raw, "2,Bob,-4.25,\"\",x2,extra_col\n".as_bytes());
rt::push_bytes(&mut raw, "3,café,100\r\n".as_bytes());
rt::push_bytes(&mut raw, "4,bare_cr,12.0,ok,x4\r5,日本語,55.5,\"trailing\tquote\"\"end\"\"\",x5".as_bytes());
let data = &raw[..];
let mut cmds: Vec<Vec<Str>> = Vec::new();
cmds.push(vec![Str::lit("count"), Str::lit("-")]);
cmds.push(vec![Str::lit("--no-headers"), Str::lit("count"), Str::lit("-")]);
cmds.push(vec![Str::lit("headers"), Str::lit("-")]);
cmds.push(vec![Str::lit("select"), Str::lit("2,4"), Str::lit("-")]);
cmds.push(vec![Str::lit("select"), Str::lit("5,1,3,1"), Str::lit("-")]);
cmds.push(vec![Str::lit("select"), Str::lit("2"), Str::lit("-")]);
cmds.push(vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("1,3"), Str::lit("-")]);
cmds.push(vec![Str::lit("filter"), Str::lit("score"), Str::lit(">"), Str::lit("50"), Str::lit("-")]);
cmds.push(vec![Str::lit("filter"), Str::lit("note"), Str::lit("contains"), Str::lit("\"escaped\""), Str::lit("-")]);
cmds.push(vec![Str::lit("filter"), Str::lit("note"), Str::lit("=="), Str::new(), Str::lit("-")]);
cmds.push(vec![Str::lit("--no-headers"), Str::lit("filter"), Str::lit("3"), Str::lit("<="), Str::lit("55.5"), Str::lit("-")]);
cmds.push(vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), Str::lit("3"), Str::lit("-")]);
cmds.push(vec![Str::lit("--no-headers"), Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("2"), Str::lit("-")]);
cmds.push(vec![Str::lit("to-tsv"), Str::lit("-")]);
cmds.push(vec![Str::lit("--no-headers"), Str::lit("to-tsv"), Str::lit("-")]);
cmds.push(vec![Str::lit("to-json"), Str::lit("-")]);
cmds.push(vec![Str::lit("--no-headers"), Str::lit("to-json"), Str::lit("-")]);
cmds.push(vec![Str::lit("dump"), Str::lit("-")]);
let sizes: [u64; 8] = [1, 2, 3, 7, 17, 64, 512, 65536];
for ci in 0..cmds.len() as u64 {
let words: Vec<Str> = rt::clone_vec(&cmds[ci as usize]);
let want: Str = run_stream_text(&words, data)?;
for si in 0u64..8 {
let got: Str = run_stream_chunked(&words, data, sizes[si as usize])?;
assert_eq!(&*got, &*want);
}
}
Ok(())
});
}

#[test]
fn streamreader_64_kib_boundary_splits_crlf_multiline_quoted_fields_and_trailing_errors_cleanly() {
rt::testing::check(|| {
let mut b = Bytes::with_capacity(140000);
rt::push_bytes(&mut b, "id,name,score,note\r\n".as_bytes());
let mut i: u64 = 0;
// Land a CRLF pair and multiline escaped-quote row squarely across 65,536 (IN_CHUNK).
while b.len() < 65520 {
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, ",plain_row,42.5,payload_0123456789\r\n".as_bytes());
i += 1;
}
rt::push_bytes(&mut b, "777777,\"Span, Quote\",99.9,\"across\r\n64KiB \"\"boundary\"\"\nend\"\r\n".as_bytes());
let mut j: u64 = 0;
while b.len() < 131200 {
rt::bytes::bytes_::push_u64(&mut b, 800000 + j);
rt::push_bytes(&mut b, ",after_row,10.0,tail_payload_012345\r\n".as_bytes());
j += 1;
}
let data = &b[..];
let expected_rows: u64 = i + 1 + j;
let cnt_whole: Str = run_stream_text(&vec![Str::lit("count"), Str::lit("-")], data)?;
let cnt_64k: Str = run_stream_chunked(&vec![Str::lit("count"), Str::lit("-")], data, 65536)?;
let cnt_4k: Str = run_stream_chunked(&vec![Str::lit("count"), Str::lit("-")], data, 4096)?;
assert_eq!(&*cnt_whole, &*rt::text(&[&expected_rows, &"\t4\n"]));
assert!(cnt_64k == cnt_whole && cnt_4k == cnt_whole);
let flt_whole: Str = run_stream_text(&vec![Str::lit("filter"), Str::lit("note"), Str::lit("contains"), Str::lit("\"boundary\""), Str::lit("-")], data)?;
let flt_64k: Str = run_stream_chunked(&vec![Str::lit("filter"), Str::lit("note"), Str::lit("contains"), Str::lit("\"boundary\""), Str::lit("-")], data, 65536)?;
assert_eq!(&*flt_64k, &*flt_whole);
assert_eq!(&*flt_64k, "id,name,score,note\n777777,\"Span, Quote\",99.9,\"across\r\n64KiB \"\"boundary\"\"\nend\"\n");
let sel_whole: Str = run_stream_text(&vec![Str::lit("select"), Str::lit("name,score"), Str::lit("-")], data)?;
let sel_64k: Str = run_stream_chunked(&vec![Str::lit("select"), Str::lit("name,score"), Str::lit("-")], data, 65536)?;
assert_eq!(&*sel_64k, &*sel_whole);
let tsv_whole: Str = run_stream_text(&vec![Str::lit("to-tsv"), Str::lit("-")], data)?;
let tsv_64k: Str = run_stream_chunked(&vec![Str::lit("to-tsv"), Str::lit("-")], data, 65536)?;
assert_eq!(&*tsv_64k, &*tsv_whole);
let jsn_whole: Str = run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], data)?;
let jsn_64k: Str = run_stream_chunked(&vec![Str::lit("to-json"), Str::lit("-")], data, 65536)?;
assert_eq!(&*jsn_64k, &*jsn_whole);
let dmp_whole: Str = run_stream_text(&vec![Str::lit("dump"), Str::lit("-")], data)?;
let dmp_64k: Str = run_stream_chunked(&vec![Str::lit("dump"), Str::lit("-")], data, 65536)?;
assert_eq!(&*dmp_64k, &*dmp_whole);
// Error offset and line parity across 64 KiB boundary (including BOM offset shift!).
let mut bad = Bytes::with_capacity(70000);
rt::push_byte(&mut bad, 0xef);
rt::push_byte(&mut bad, 0xbb);
rt::push_byte(&mut bad, 0xbf);
rt::push_bytes(&mut bad, "a,b\n".as_bytes());
while bad.len() < 65600 {
rt::push_bytes(&mut bad, "1,2\n".as_bytes());
}
rt::push_bytes(&mut bad, "3,\"unclosed_past_64k\n".as_bytes());
let bv = &bad[..];
let e_whole: (u64, u64) = match 'try_109: {
let _ = match run_stream_text(&vec![Str::lit("count"), Str::lit("-")], bv) { Ok(v) => v, Err(e) => break 'try_109 Err(e) };
Ok((0, 0))
} { Ok(v) => v, Err(rt::OneOf5::B(heme_csv_lib::Error::UnclosedQuote { line, offset })) => (line, offset), Err(e) => return Err(e.clone().into()), };
let e_64k: (u64, u64) = match 'try_110: {
let _ = match run_stream_chunked(&vec![Str::lit("count"), Str::lit("-")], bv, 65536) { Ok(v) => v, Err(e) => break 'try_110 Err(e) };
Ok((0, 0))
} { Ok(v) => v, Err(rt::OneOf5::B(heme_csv_lib::Error::UnclosedQuote { line, offset })) => (line, offset), Err(e) => return Err(e.clone().into()), };
let e_4k: (u64, u64) = match 'try_111: {
let _ = match run_stream_chunked(&vec![Str::lit("count"), Str::lit("-")], bv, 4096) { Ok(v) => v, Err(e) => break 'try_111 Err(e) };
Ok((0, 0))
} { Ok(v) => v, Err(rt::OneOf5::B(heme_csv_lib::Error::UnclosedQuote { line, offset })) => (line, offset), Err(e) => return Err(e.into()), };
assert!(e_whole.0 > 10000 && e_64k == e_whole && e_4k == e_whole);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// the slice window
// ---------------------------------------------------------------------------------------------
/// The usage message `parse_words` alone produces, or "" when it accepts the words. Parsing owns
/// the verb word too, so this proves every refusal (options and command alike) comes out before
/// any dispatch, and therefore before `Fs.open` or `Stdio.is_tty`.
pub fn words_message(words: &Vec<Str>) -> Str {
match 'try_112: {
let _ = match parse_words(words) { Ok(v) => v, Err(e) => break 'try_112 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), }
}

/// The usage message a command line produces, or "" when it is accepted.
pub fn cmd_message(words: &Vec<Str>) -> Str {
words_message(words)
}

/// True when a command line is refused at parse time.
pub fn cmd_refused(words: &Vec<Str>) -> bool {
!words_message(words).is_empty()
}

#[test]
fn start_and_len_belong_to_slice_and_are_refused_by_every_other_command() {
rt::testing::check(|| {
assert_eq!(&*cmd_message(&vec![Str::lit("count"), Str::lit("--start"), Str::lit("1"), Str::lit("f.csv")]), "'--start' and '--len' only apply to 'slice'");
assert_eq!(&*cmd_message(&vec![Str::lit("to-json"), Str::lit("--len"), Str::lit("2"), Str::lit("f.csv")]), "'--start' and '--len' only apply to 'slice'");
assert!(cmd_refused(&vec![Str::lit("headers"), Str::lit("--start"), Str::lit("1")]));
assert!(cmd_refused(&vec![Str::lit("select"), Str::lit("1"), Str::lit("--len"), Str::lit("1"), Str::lit("f.csv")]));
assert!(cmd_refused(&vec![Str::lit("filter"), Str::lit("a"), Str::lit("=="), Str::lit("1"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("3")]));
assert!(cmd_refused(&vec![Str::lit("to-tsv"), Str::lit("--len"), Str::lit("1")]));
assert!(cmd_refused(&vec![Str::lit("dump"), Str::lit("--start"), Str::lit("2")]));
assert!(!cmd_refused(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), Str::lit("2"), Str::lit("f.csv")]));
assert!(!cmd_refused(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("f.csv")]));
assert!(!cmd_refused(&vec![Str::lit("count"), Str::lit("f.csv")]));
Ok(())
});
}

#[test]
fn a_start_of_zero_is_still_a_slice_window_the_other_commands_refuse() {
rt::testing::check(|| {
// The flag was accepted and ignored; a start of 0 reads as "no window", so the check tracks
// whether --start was written at all rather than comparing its value.
assert_eq!(&*cmd_message(&vec![Str::lit("count"), Str::lit("--start"), Str::lit("0"), Str::lit("f.csv")]), "'--start' and '--len' only apply to 'slice'");
assert!(cmd_refused(&vec![Str::lit("headers"), Str::lit("--start=0"), Str::lit("f.csv")]));
assert!(cmd_refused(&vec![Str::lit("to-tsv"), Str::lit("--start"), Str::lit("0")]));
assert!(cmd_refused(&vec![Str::lit("select"), Str::lit("1"), Str::lit("--start"), Str::lit("0"), Str::lit("f.csv")]));
assert!(!cmd_refused(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("f.csv")]));
assert!(!cmd_refused(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("0"), Str::lit("f.csv")]));
Ok(())
});
}

#[test]
fn help_and_version_print_the_one_version_constant() {
rt::testing::check(|| {
let text = usage();
assert!(text.starts_with(&*rt::text(&[&TOOL, &" ", &VERSION_TRIPLE])));
assert!(text.contains(concat!("hcsv ", env!("CARGO_PKG_VERSION"))));
assert!(text.contains("Usage: hcsv [OPTIONS] COMMAND [ARGS] [FILE]"));
assert_eq!(VERSION_TRIPLE, env!("CARGO_PKG_VERSION"));
Ok(())
});
}

#[test]
fn start_len_are_refused_inside_parse_words_before_any_file_open_or_tty_probe() {
rt::testing::check(|| {
// The refusal is parse-time, not dispatch-time: parse_words itself carries the one line.
assert_eq!(&*words_message(&vec![Str::lit("count"), Str::lit("--start"), Str::lit("0"), Str::lit("missing.csv")]), "'--start' and '--len' only apply to 'slice'");
assert_eq!(&*words_message(&vec![Str::lit("count"), Str::lit("--start"), Str::lit("0")]), "'--start' and '--len' only apply to 'slice'");
assert_eq!(&*words_message(&vec![Str::lit("to-json"), Str::lit("--len"), Str::lit("2"), Str::lit("f.csv")]), "'--start' and '--len' only apply to 'slice'");
assert_eq!(&*words_message(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("f.csv")]), "");
// A TTY stdin with a window but the wrong verb refuses before `Stdio.is_tty(0)` would say
// "no input file": the slice line wins and nothing is read.
{
let _layer_113 = rt::sys::SystemFs::provide();
let _layer_114 = rt::sys::stdio::Capture::provide();
let _layer_115 = StreamOnly::provide();

rt::sys::stdio::Capture::set_tty(true);
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("--start"), Str::lit("0")]), 2);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "hcsv: '--start' and '--len' only apply to 'slice'\n");
assert_eq!(rt::sys::stdio::Capture::stdin_left(), 0);
}
// A missing file refuses with the slice line, never the file system's `not_found`: the exit
// happens before `Fs.open` is ever reached.
{
let _layer_116 = rt::sys::SystemFs::provide();
let _layer_117 = rt::sys::stdio::Capture::provide();
let _layer_118 = StreamOnly::provide();

assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("--start"), Str::lit("0"), Str::lit("/nonexistent/bcsv/missing.csv")]), 2);
let err: Str = rt::sys::stdio::Capture::stderr_text()?;
assert_eq!(&*err, "hcsv: '--start' and '--len' only apply to 'slice'\n");
assert!(!err.contains("not_found"));
Ok(())
}
});
}

#[test]
fn custom_quoting_and_comments_work_across_every_command_and_one_byte_input_splits() {
rt::testing::check(|| {
let raw: &[u8] = b"# \"broken\r\nid;note\r#'\n1;'hi\n#data'\r\n2;'it''s'\n# ignored";
let cmds: Vec<Vec<Str>> = vec![vec![Str::lit("count")], vec![Str::lit("headers")], vec![Str::lit("select"), Str::lit("note,id")], vec![Str::lit("filter"), Str::lit("note"), Str::lit("=="), Str::lit("it's")], vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1")], vec![Str::lit("to-tsv")], vec![Str::lit("to-json")], vec![Str::lit("dump")]];
let expected: Vec<Str> = vec![Str::lit("2\t2\n"), Str::lit("1\tid\n2\tnote\n"), Str::lit("note;id\n'hi\n#data';1\n'it''s';2\n"), Str::lit("id;note\n2;'it''s'\n"), Str::lit("id;note\n2;'it''s'\n"), Str::lit("id\tnote\n1\t\"hi\n#data\"\n2\tit's\n"), Str::lit("{\"id\":\"1\",\"note\":\"hi\\n#data\"}\n{\"id\":\"2\",\"note\":\"it's\"}\n"), Str::lit("[\"id\",\"note\"]\n[\"1\",\"hi\\n#data\"]\n[\"2\",\"it's\"]\n")];
for i in 0..cmds.len() as u64 {
let mut words: Vec<Str> = vec![Str::lit("--comment"), Str::lit("#"), Str::lit("-q"), Str::lit("'"), Str::lit("-d"), Str::lit(";"), Str::lit("--strict")];
for word in cmds[i as usize].iter() {
words.push(rt::owned(&word));
}
for &chunk in [1u64, 2, 7, 64, 65536].iter() {
assert_eq!(&*run_stream_chunked(&words, raw, chunk)?, &*expected[i as usize]);
}
}
Ok(())
});
}

#[test]
fn strict_custom_input_quotes_do_not_exempt_literal_double_quotes_in_tsv_output() {
rt::testing::check(|| {
let raw: &[u8] = b"a;\"b\"\n\"x;z\"\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("--strict"), Str::lit("-q"), Str::lit("'"), Str::lit("-d"), Str::lit(";"), Str::lit("to-tsv")], raw)?, "a\t\"\"\"b\"\"\"\n\"\"\"x\"\t\"z\"\"\"\n");
Ok(())
});
}

#[test]
fn bad_flags_and_operators_fail_before_reading_double_dash_protects_a_literal_long_value() {
rt::testing::check(|| {
assert!(cmd_refused(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("=="), Str::lit("--unknown")]));
assert!(cmd_refused(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("=="), Str::lit("-oops")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--version")]));
assert!(cmd_refused(&vec![Str::lit("--help"), Str::lit("--bad-flag")]));
assert!(cmd_refused(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("~"), Str::lit("v"), Str::lit("absent")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--comment"), Str::lit(",")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--quote"), Str::lit("\r")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--quote"), Str::lit(",")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("-q"), Str::lit("'"), Str::lit("-d"), Str::lit("'")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--tsv"), Str::lit("--delimiter"), Str::lit(",")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--bom"), Str::lit("--keep-bom")]));
assert!(cmd_refused(&vec![Str::lit("slice"), Str::lit("--len"), Str::lit("1"), Str::lit("--len"), Str::lit("2")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--max-field-bytes"), Str::lit("-1")]));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("=="), Str::lit("--"), Str::lit("--unknown")], b"k\n--unknown\n")?, "k\n--unknown\n");
Ok(())
});
}

#[test]
fn write_failures_propagate_on_final_and_midstream_flushes() {
rt::testing::check(|| {
{
let _layer_126 = rt::sim::SimDisk::provide();

{
let _layer_123 = rt::sys::SimFs::provide();
let _layer_124 = rt::sys::stdio::Full::provide();
let _layer_125 = StreamOnly::provide();

rt::sys::write_text("small", "h\nv\n")?;
let mut data = Bytes::new();
for _ in 0u64..10000 {
rt::push_bytes(&mut data, "alpha,beta\n".as_bytes());
}
rt::sys::write_text("large", &bytes_to_str(&data)?)?;
assert_eq!(exec_words(&vec![Str::lit("count"), Str::lit("small")]), 2);
assert_eq!(exec_words(&vec![Str::lit("dump"), Str::lit("large")]), 2);
Ok(())
}
}
});
}

#[test]
fn stats_excludes_headers_and_nonnumbers_decodes_quotes_and_includes_row_one_without_headers() {
rt::testing::check(|| {
let expected = "count,sum,min,max,mean,stddev\n2,6.0,2.0,4.0,3.0,1.0\n";
let input: &[u8] = b"id,n\n1,2\n2,\"4.0\"\n3,\n4,NaN\n5\n6,\"a\"\"3\"";
assert_eq!(&*run_stream_chunked(&vec![Str::lit("stats"), Str::lit("n")], input, 3)?, AsRef::<str>::as_ref(&expected));
assert_eq!(&*run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("stats"), Str::lit("2")], b"first,2\nnext,4")?, AsRef::<str>::as_ref(&expected));
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("x")], b"x\ninf\nabc")?, "count,sum,min,max,mean,stddev\n0,0,,,,\n");
Ok(())
});
}

#[test]
fn plain_projections_skip_whole_masks_but_keep_ragged_and_empty_cells() {
rt::testing::check(|| {
let mut input = Bytes::new();
let mut selected = Bytes::new();
for i in 0u64..200 {
if i > 0 {
rt::push_byte(&mut input, b',');
}
rt::bytes::bytes_::push_u64(&mut input, i);
}
rt::push_bytes(&mut input, "\nx,,z\n\n,,\n".as_bytes());
rt::push_bytes(&mut selected, "0,99,199\nx,,\n,,\n,,\n".as_bytes());
for _i in 0u64..5 {
for i in 0u64..200 {
if i > 0 {
rt::push_byte(&mut input, b',');
}
rt::bytes::bytes_::push_u64(&mut input, i);
}
rt::push_byte(&mut input, b'\n');
rt::push_bytes(&mut selected, "0,99,199\n".as_bytes());
}
let want = bytes_to_str(&selected)?;
for &size in [7u64, 129, 513, 8192].iter() {
assert_eq!(&*run_stream_chunked(&vec![Str::lit("select"), Str::lit("1,100,200")], &input, size)?, &*want);
assert_eq!(&*run_stream_chunked(&vec![Str::lit("filter"), Str::lit("100"), Str::lit("=="), Str::new()], &input, size)?, &*run_stream_chunked(&vec![Str::lit("filter"), Str::lit("100"), Str::lit("=="), Str::new()], &input, 11)?);
}
Ok(())
});
}

#[test]
fn json_transcodes_doubled_and_permissive_quotes_including_split_utf_8_and_controls() {
rt::testing::check(|| {
let data = "k,v\nA,\"he \"\"said\"\"\n\"\"yes\"\"\"\nB,a\"bc\nC,é\\x\nD,tab\tend\n".as_bytes();
let want = "{\"k\":\"A\",\"v\":\"he \\\"said\\\"\\n\\\"yes\\\"\"}\n{\"k\":\"B\",\"v\":\"a\\\"bc\"}\n{\"k\":\"C\",\"v\":\"é\\\\x\"}\n{\"k\":\"D\",\"v\":\"tab\\tend\"}\n";
for &size in [1u64, 9, 25, 32, 128].iter() {
assert_eq!(&*run_stream_chunked(&vec![Str::lit("to-json")], data, size)?, AsRef::<str>::as_ref(&want));
}
Ok(())
});
}

#[test]
fn blank_header_keeps_json_objects_only_no_headers_emits_arrays() {
rt::testing::check(|| {
for &size in [1u64, 64].iter() {
assert_eq!(&*run_stream_chunked(&vec![Str::lit("to-json")], b"\n1\n2,3\n", size)?, "{\"_extra_1\":\"1\"}\n{\"_extra_1\":\"2\",\"_extra_2\":\"3\"}\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--no-headers"), Str::lit("to-json")], b"\n1\n2,3\n", size)?, "[\"1\"]\n[\"2\",\"3\"]\n");
}
Ok(())
});
}

pub struct StreamOnly;
impl StreamOnly {
pub fn provide() -> rt::service::Provided {
FILE_JOBS.provide_fixed(&(&Self as &dyn FileJobs))
}
}
impl FileJobs for StreamOnly {
fn reduce(&self, _fd: Fd, _st: &mut StreamState) -> bool {
false
}
fn index_parallel(&self, _fd: Fd, _opts: heme_csv_lib::Options, _data_start: u64, _cols_count: u64, _jobs: u64, _stride: u64, _offsets: &mut Vec<u64>) -> ParallelIndex {
ParallelIndex::Fallback
}
fn stamp(&self, _fd: Fd) -> Option<SourceStamp> {
None
}
}

#[test]
fn eight_scoped_reads_count_each_complete_stripe_once() {
rt::testing::check(|| {
let mut st = stream_new(parse_words(&vec![Str::lit("--jobs"), Str::lit("8"), Str::lit("count"), Str::lit("in")])?)?;
{
let _layer_136 = rt::sys::SystemEnv::provide();
let _layer_137 = rt::sys::SystemFs::provide();
let _layer_138 = rt::sys::stdio::Null::provide();

let root = fresh_dir("eight_csv")?;
let end_133__ = 'defer_133: {
let path = rt::text(&[&root, &"/parallel.csv"]);
let mut batch = Bytes::new();
rt::push_bytes(&mut batch, "key,amount\n".as_bytes());
for _i in 0u64..32768 {
rt::push_bytes(&mut batch, "\"two\nlines\",2\nx,4\n".as_bytes());
}
match rt::sys::fs::write(&path, &batch) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
let end_135__ = 'defer_135: {
let _ = match stream_feed(&mut st, b"key,amount\n") { Ok(v) => v, Err(e) => break 'defer_135 Err(e.into()) };
assert!(reduce_file(fd, &mut st));
assert!(matches!(st.sink, ActiveSink::Count { rows: 65536, .. }));
Ok(())
};
let _ = rt::sys::fs::close(fd);
end_135__
};
let _ = rt::sys::fs::remove_tree(&root);
end_133__
}
});
}

#[test]
fn parallel_summaries_commit_complete_records_in_order_and_reject_a_torn_quoted_stripe() {
rt::testing::check(|| {
assert!(cmd_refused(&vec![Str::lit("--jobs"), Str::lit("0"), Str::lit("count"), Str::lit("in")]));
assert!(cmd_refused(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("select"), Str::lit("1"), Str::lit("in")]));
assert!(cmd_refused(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("count"), Str::lit("-")]));
let o = parse_words(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("stats"), Str::lit("amount"), Str::lit("in")])?;
let mut st = stream_new(o)?;
{
let _layer_142 = rt::tasks::deterministic();
let _layer_143 = rt::sys::SystemEnv::provide();
let _layer_144 = rt::sys::SystemFs::provide();
let _layer_145 = rt::sys::stdio::Null::provide();

let root = fresh_dir("parallel_csv")?;
let end_139__ = 'defer_139: {
let path = rt::text(&[&root, &"/parallel.csv"]);
let mut batch = Bytes::new();
rt::push_bytes(&mut batch, "key,amount\n".as_bytes());
for _i in 0u64..8192 {
rt::push_bytes(&mut batch, "\"two\nlines\",2\nx,4\n".as_bytes());
}
let len = batch.len() as u64;
match rt::sys::fs::write(&path, &batch) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let end_141__ = 'defer_141: {
let _ = match stream_feed(&mut st, b"key,amount\n") { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let split = Stripe { start: 11, end: 16 };
assert!(matches!(reduce_stripe(fd, split, len, st.opts, Cmd::Count, 0), None));
assert!(reduce_file(fd, &mut st));
let ActiveSink::Stats { stats, .. } = &st.sink else {
assert!(false);
break 'defer_141 Ok(());
};
assert_eq!(stats.values.n, 16384);
assert!(stats.values.total_sum() == 49152.0);
assert!(stats.values.mean_val() == 3.0);
assert!(stats.values.m2 == 16384.0);
Ok(())
};
let _ = rt::sys::fs::close(fd);
end_141__
};
let _ = rt::sys::fs::remove_tree(&root);
end_139__
}
});
}

pub(crate) fn stream_err_msg(words: &Vec<Str>, input: &[u8]) -> Result<Str, rt::OneOf4<BadUtf8, heme_csv_lib::Error, IoError, Malformed>> {
Ok(match 'try_146: {
let _ = match run_stream_text(words, input) { Ok(v) => v, Err(e) => break 'try_146 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(rt::OneOf5::C(Fault::Usage(msg))) => msg, Err(e) => {
let e = match e { rt::OneOf5::A(e) => rt::OneOf4::A(e), rt::OneOf5::B(e) => rt::OneOf4::B(e), rt::OneOf5::C(_) => unreachable!(), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e)
}, })
}

pub(crate) fn assert_serial_eq_parallel_stats(path: &str, col: &str) -> Result<(), Malformed> {
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("1"), Str::lit("stats"), rt::owned(&col), rt::owned(&path)]), 0);
let serial = rt::sys::stdio::Capture::stdout_text()?;
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("8"), Str::lit("stats"), rt::owned(&col), rt::owned(&path)]), 0);
let parallel = rt::sys::stdio::Capture::stdout_text()?;
assert!(serial == parallel && serial.starts_with("count,sum,min,max,mean,stddev\n"));
Ok(())
}

#[test]
fn stats_and_filter_resolve_one_decoded_header_while_select_supports_rfc_4180_quoting_for_commas() {
rt::testing::check(|| {
let comma_csv: &[u8] = b"\"Cost, USD\",other\n12.5,x\n7.5,y\n";
let want_stats = "count,sum,min,max,mean,stddev\n2,20.0,7.5,12.5,10.0,2.5\n";
for &size in [1u64, 7, 64].iter() {
assert_eq!(&*run_stream_chunked(&vec![Str::lit("stats"), Str::lit("Cost, USD")], comma_csv, size)?, AsRef::<str>::as_ref(&want_stats));
assert_eq!(&*run_stream_chunked(&vec![Str::lit("filter"), Str::lit("Cost, USD"), Str::lit(">"), Str::lit("10")], comma_csv, size)?, "\"Cost, USD\",other\n12.5,x\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("select"), Str::lit("\"Cost, USD\",other")], comma_csv, size)?, "\"Cost, USD\",other\n12.5,x\n7.5,y\n");
}
let ambig: &[u8] = b"a,b,\"a,b\"\n1,2,3\n4,5,6\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("a,b")], ambig)?, "count,sum,min,max,mean,stddev\n2,9.0,3.0,6.0,4.5,1.5\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("a,b"), Str::lit("=="), Str::lit("3")], ambig)?, "a,b,\"a,b\"\n1,2,3\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("a,b")], ambig)?, "a,b\n1,2\n4,5\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("\"a,b\"")], ambig)?, "\"a,b\"\n3\n6\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("a,\"a,b\",b")], ambig)?, "a,\"a,b\",b\n1,3,2\n4,6,5\n");
Ok(())
});
}

#[test]
fn headers_stats_filter_and_select_handle_exact_quotes_multiline_breaks_tabs_backslashes_and_numeric_or_empty_names() {
rt::testing::check(|| {
let tricky: &[u8] = b"\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",\"Tab\tCol\",\"Back\\Slash\",plain\n10,20,30,40,50,60,70,80\n";
let want_headers = "1\tNote \"A\"\n2\t\"exact\"\n3\t\"open\n4\tMulti\\nLine\n5\tCR\\rLF\\r\\nEnd\n6\tTab\\tCol\n7\tBack\\\\Slash\n8\tplain\n";
for &size in [1u64, 5, 64].iter() {
assert_eq!(&*run_stream_chunked(&vec![Str::lit("headers")], tricky, size)?, AsRef::<str>::as_ref(&want_headers));
}
// Single-column stats and filter take the exact decoded field bytes without CSV double-quoting.
let want_tricky = "\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",Tab\tCol,Back\\Slash,plain\n10,20,30,40,50,60,70,80\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("Note \"A\""), Str::lit("=="), Str::lit("10")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("\"exact\""), Str::lit("=="), Str::lit("20")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("\"open"), Str::lit("=="), Str::lit("30")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("Multi\nLine"), Str::lit("=="), Str::lit("40")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("CR\rLF\r\nEnd"), Str::lit("=="), Str::lit("50")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("Tab\tCol"), Str::lit("=="), Str::lit("60")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("Back\\Slash"), Str::lit("=="), Str::lit("70")], tricky)?, AsRef::<str>::as_ref(&want_tricky));
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("Multi\nLine")], tricky)?, "count,sum,min,max,mean,stddev\n1,40.0,40.0,40.0,40.0,0.0\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("\"open")], tricky)?, "count,sum,min,max,mean,stddev\n1,30.0,30.0,30.0,30.0,0.0\n");
// select parses its comma list via pkg/csv RFC 4180 quoting.
assert_eq!(&*run_stream_chunked(&vec![Str::lit("select"), Str::lit("\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",Tab\tCol,\"Back\\Slash\"")], tricky, 3)?, "\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",Tab\tCol,Back\\Slash\n10,20,30,40,50,60,70\n");
// Custom input dialect (-d ';' -q '\'') decodes headers and still accepts comma-list select.
let custom: &[u8] = b"'Cost, USD;EUR';'it''s';'Multi\nLine'\n15;ok;9\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("-d"), Str::lit(";"), Str::lit("-q"), Str::lit("'"), Str::lit("headers")], custom)?, "1\tCost, USD;EUR\n2\tit's\n3\tMulti\\nLine\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("-d"), Str::lit(";"), Str::lit("-q"), Str::lit("'"), Str::lit("select"), Str::lit("\"Cost, USD;EUR\",it's,\"Multi\nLine\"")], custom)?, "'Cost, USD;EUR';'it''s';'Multi\nLine'\n15;ok;9\n");
// Non-UTF-8 bytes in headers remain byte-transparent for `headers`.
{
let _layer_152 = rt::sim::SimDisk::provide();

{
let _layer_149 = rt::sys::SimFs::provide();
let _layer_150 = rt::sys::stdio::Capture::provide();
let _layer_151 = StreamOnly::provide();

rt::sys::fs::write("latin1.csv", &vec![0xe9, b',', b'v', b'\t', b'1', b'\n', b'1', b',', b'2', b'\n'])?;
assert_eq!(exec_words(&vec![Str::lit("headers"), Str::lit("latin1.csv")]), 0);
assert!(rt::sys::stdio::Capture::stdout_bytes() == vec![b'1', b'\t', 0xe9, b'\n', b'2', b'\t', b'v', b'\\', b't', b'1', b'\n']);
}
}
// Quoted numeric and empty header names in select disambiguate from 1-based indices and empty tokens.
let num_hdr: &[u8] = b"0,100\n7,9\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("2,1")], num_hdr)?, "100,0\n9,7\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("\"100\",\"0\"")], num_hdr)?, "100,0\n9,7\n");
assert!(stream_err_msg(&vec![Str::lit("select"), Str::lit("0")], num_hdr)?.contains("1-based"));
assert_eq!(&*stream_err_msg(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("\"1\"")], num_hdr)?, "cannot reference column '1' by name with --no-headers");
let empty_hdr: &[u8] = b",b\n7,9\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("headers")], empty_hdr)?, "1\t\n2\tb\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("\"\",b")], empty_hdr)?, ",b\n7,9\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("headers")], b"\"\"\n7\n")?, "1\t\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("\"\"")], b"\"\"\n7\n")?, "\"\"\n7\n");
// Blank header row (0 columns) preserves ded68495c semantics across headers, select, stats, filter, and to-json.
let blank_hdr: &[u8] = b"\n1\n2,3\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("headers")], blank_hdr)?, "");
assert_eq!(&*run_stream_text(&vec![Str::lit("count")], blank_hdr)?, "2\t0\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("to-json")], blank_hdr)?, "{\"_extra_1\":\"1\"}\n{\"_extra_1\":\"2\",\"_extra_2\":\"3\"}\n");
assert_eq!(&*stream_err_msg(&vec![Str::lit("select"), Str::lit("1")], blank_hdr)?, "column index 1 out of range (0 columns)");
assert_eq!(&*stream_err_msg(&vec![Str::lit("stats"), Str::lit("1")], blank_hdr)?, "column index 1 out of range (0 columns)");
assert_eq!(&*stream_err_msg(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("=="), Str::lit("1")], blank_hdr)?, "column index 1 out of range (0 columns)");
assert_eq!(&*stream_err_msg(&vec![Str::lit("select"), Str::lit("\"\"")], blank_hdr)?, "no column named ''");
Ok(())
});
}

#[test]
fn selector_diagnostics_refuse_malformed_csv_lists_preserve_tabs_and_newlines_and_never_break_stderr_line_framing() {
rt::testing::check(|| {
let plain: &[u8] = b"Col,Tab\n1,2\n";
// Control whitespace (LF, CR, TAB) is never stripped to match a plain column name.
let e_lf = stream_err_msg(&vec![Str::lit("stats"), Str::lit("Col\n")], plain)?;
assert!(e_lf == "no column named 'Col\\n'" && !e_lf.contains("\n"));
let e_tab = stream_err_msg(&vec![Str::lit("filter"), Str::lit("\tTab"), Str::lit("=="), Str::lit("2")], plain)?;
assert!(e_tab == "no column named '\\tTab'" && !e_tab.contains("\t"));
// Quoted spaces in select demand an exact match rather than trimming.
let spaced: &[u8] = b" a ,b\n1,2\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit(" a , b")], spaced)?, " a ,b\n1,2\n");
assert_eq!(&*stream_err_msg(&vec![Str::lit("select"), Str::lit("\" b\"")], spaced)?, "no column named ' b'");
// Malformed select lists fail cleanly on a single line.
let opts = heme_csv_lib::Options::rfc4180();
let hdr = spans_of(plain);
for &bad in ["", ",a", "a,", "a,,b", "   ", "\"unclosed", "a\"b,c", "\"a\"b,c", "a\nb", "a\n", "\n", "\"a\"\n"].iter() {
let msg = match 'try_155: {
let _ = match resolve_cols(bad, plain, &hdr, Some(2), true, opts) { Ok(v) => v, Err(e) => break 'try_155 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(err)) => err, };
assert!(!msg.is_empty() && !msg.contains("\n") && !msg.contains("\r") && !msg.contains("\t"));
}
assert_eq!(&*stream_err_msg(&vec![Str::lit("select"), Str::lit("\"unclosed")], plain)?, "unclosed quote in column selector '\"unclosed'");
assert!(stream_err_msg(&vec![Str::lit("select"), Str::lit("a\nb")], plain)?.contains("a\\nb"));
let no_hdr_ml = stream_err_msg(&vec![Str::lit("--no-headers"), Str::lit("stats"), Str::lit("bad\ncol\tname")], plain)?;
assert_eq!(&*no_hdr_ml, "cannot reference column 'bad\\ncol\\tname' by name with --no-headers");
Ok(())
});
}

#[test]
fn parallel_jobs_8_stats_matches_serial_jobs_1_across_bom_crlf_missing_final_lf_and_comma_quote_multiline_tab_headers() {
rt::testing::check(|| {
{
let _layer_159 = rt::sys::SystemEnv::provide();
let _layer_160 = rt::sys::SystemFs::provide();
let _layer_161 = rt::sys::stdio::Capture::provide();
let _layer_162 = SystemJobs::provide();

let root = fresh_dir("special_hdr_jobs")?;
let end_156__ = 'defer_156: {
let path = rt::text(&[&root, &"/special.csv"]);
let mut batch = Bytes::with_capacity(900000);
rt::push_byte(&mut batch, 0xef);
rt::push_byte(&mut batch, 0xbb);
rt::push_byte(&mut batch, 0xbf);
rt::push_bytes(&mut batch, "\"Multi\r\nLine\",\"Cost, USD\",\"Note \"\"A\"\"\",\"Tab\tCol\"\r\n".as_bytes());
for i in 0u64..32000 {
rt::push_bytes(&mut batch, "\"row\r\n".as_bytes());
rt::bytes::bytes_::push_u64(&mut batch, i);
rt::push_bytes(&mut batch, "\",1.5,2.25,-0.5".as_bytes());
if i + 1 < 32000 {
rt::push_bytes(&mut batch, "\r\n".as_bytes());
}
}
match rt::sys::fs::write(&path, &batch) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
// Prove the 8-worker stripe reducer itself succeeds after the multiline BOM+CRLF header.
{
let mut st = match stream_new(match parse_words(&vec![Str::lit("--jobs"), Str::lit("8"), Str::lit("stats"), Str::lit("Cost, USD"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) }) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let end_158__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_158: {
rt::Flow::Value({
let _ = match stream_feed(&mut st, &[0xef, 0xbb, 0xbf]) { Ok(v) => v, Err(e) => break 'defer_158 rt::Flow::Return(Err(e.into())) };
let _ = match stream_feed(&mut st, b"\"Multi\r\nLine\",\"Cost, USD\",\"Note \"\"A\"\"\",\"Tab\tCol\"\r\n") { Ok(v) => v, Err(e) => break 'defer_158 rt::Flow::Return(Err(e.into())) };
assert!(matches!(st.sink, ActiveSink::Stats { .. }));
assert!(reduce_file(fd, &mut st));
let ActiveSink::Stats { stats, .. } = &st.sink else {
assert!(false);
break 'defer_158 rt::Flow::Return(Ok(()));
};
assert!(stats.values.n == 32000 && stats.values.total_sum() == 48000.0);
})
};
let _ = rt::sys::fs::close(fd);
match end_158__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_156 v,
}
}
// Replay full CLI exec_words end-to-end: serial (--jobs 1) vs parallel (--jobs 8).
match assert_serial_eq_parallel_stats(&path, "Cost, USD") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match assert_serial_eq_parallel_stats(&path, "Note \"A\"") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match assert_serial_eq_parallel_stats(&path, "Multi\r\nLine") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match assert_serial_eq_parallel_stats(&path, "Tab\tCol") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_156__
}
});
}

#[test]
fn comment_markers_are_quoted_only_at_the_start_of_an_output_record() {
rt::testing::check(|| {
for &size in [1u64, 7, 65536].iter() {
let input = "a,#b\r\n1,#x\r\n2,mid#x\r\n";
let selected = run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("select"), Str::lit("2,1,2")], input.as_bytes(), size)?;
assert_eq!(&*selected, "\"#b\",a,#b\n\"#x\",1,#x\nmid#x,2,mid#x\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("count")], selected.as_bytes(), size)?, "2\t3\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("select"), Str::lit("2")], input.as_bytes(), size)?, "\"#b\"\n\"#x\"\nmid#x\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("select"), Str::lit("2,1")], input.as_bytes(), size)?, "#b,a\n#x,1\nmid#x,2\n");
let rows = "\"#head\",b\n#skip\n\"#x\",1\n\"#two\n#lines\",2\n";
let keep = "\"#head\",b\n\"#x\",1\n\"#two\n#lines\",2\n";
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("slice")], rows.as_bytes(), size)?, AsRef::<str>::as_ref(&keep));
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("filter"), Str::lit("1"), Str::lit("contains"), Str::lit("#")], rows.as_bytes(), size)?, AsRef::<str>::as_ref(&keep));
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("filter"), Str::lit("2"), Str::lit(">"), Str::lit("0")], rows.as_bytes(), size)?, AsRef::<str>::as_ref(&keep));
let tsv = run_stream_chunked(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("to-tsv")], rows.as_bytes(), size)?;
assert_eq!(&*tsv, "\"#head\"\tb\n\"#x\"\t1\n\"#two\n#lines\"\t2\n");
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--tsv"), Str::lit("--comment"), Str::lit("#"), Str::lit("count")], tsv.as_bytes(), size)?, "2\t2\n");
let custom = "a,b\n';x',;y\n';it''s',2\n";
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit(";"), Str::lit("-q"), Str::lit("'"), Str::lit("slice")], custom.as_bytes(), size)?, AsRef::<str>::as_ref(&custom));
assert_eq!(&*run_stream_chunked(&vec![Str::lit("--comment"), Str::lit(";"), Str::lit("-q"), Str::lit("'"), Str::lit("to-tsv")], custom.as_bytes(), size)?, "a\tb\n\";x\"\t;y\n\";it's\"\t2\n");
}
Ok(())
});
}

#[test]
fn bcsv_index_builds_exact_serial_parallel_sidecar_indexes_and_accelerates_count_and_slice_byte_identically() {
rt::testing::check(|| {
{
let _layer_168 = rt::sys::SystemEnv::provide();
let _layer_169 = rt::sys::SystemFs::provide();
let _layer_170 = rt::sys::stdio::Capture::provide();
let _layer_171 = SystemJobs::provide();

let root = fresh_dir("bcsv_index_e2e")?;
let end_164__ = 'defer_164: {
// 1. Quoted + multiline + escaped + BOM CSV large enough to exercise 8-worker parallel index.
let path = rt::text(&[&root, &"/data.csv"]);
let mut b = Bytes::with_capacity(400000);
rt::push_byte(&mut b, 0xef);
rt::push_byte(&mut b, 0xbb);
rt::push_byte(&mut b, 0xbf);
rt::push_bytes(&mut b, "id,region,amount,note\n".as_bytes());
for i in 0..8000u64 {
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, ",\"us-east\",".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, (i % 100) + 1);
if i % 10 == 0 {
rt::push_bytes(&mut b, ",\"line1 \"\"q\"\"\nline2 #".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, "\"\n".as_bytes());
} else {
rt::push_bytes(&mut b, ",\"plain, note ".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, "\"\n".as_bytes());
}
}
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
// Capture unindexed baselines.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
let unidx_count = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert_eq!(&*unidx_count, "8000\t4\n");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("4095"), Str::lit("--len"), Str::lit("17"), path.clone()]), 0);
let unidx_slice_mid = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("4096"), Str::lit("--len"), Str::lit("5"), path.clone()]), 0);
let unidx_slice_exact = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("7998"), Str::lit("--len"), Str::lit("10"), path.clone()]), 0);
let unidx_slice_tail = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("9000"), Str::lit("--len"), Str::lit("5"), path.clone()]), 0);
let unidx_slice_past = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
// Build index serial (-o .idx1) and parallel --jobs 8 (default .idx) -> must be byte-identical.
let idx1_path = rt::text(&[&root, &"/data.idx1"]);
let idx_path = rt::text(&[&root, &"/data.csv.idx"]);
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("64"), Str::lit("-o"), idx1_path.clone(), path.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("8"), Str::lit("index"), Str::lit("--stride"), Str::lit("64"), path.clone()]), 0);
let raw1 = match rt::sys::fs::read(&idx1_path) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let raw8 = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert!(raw1.len() == raw8.len() && &raw1 == &raw8);
// Indexed count & slice must match unindexed byte-for-byte across every boundary.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_count);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("4095"), Str::lit("--len"), Str::lit("17"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_slice_mid);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("4096"), Str::lit("--len"), Str::lit("5"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_slice_exact);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("7998"), Str::lit("--len"), Str::lit("10"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_slice_tail);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("9000"), Str::lit("--len"), Str::lit("5"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_slice_past);
// Dialect mismatch (--no-headers against a headered index) must ignore the index cleanly.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--no-headers"), Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), "8001\t4\n");
// Corrupt / truncated index must fail closed (never trap) and fall back to exact results.
match rt::sys::fs::write(&idx_path, &vec![66, 67, 83, 86, 88, 49, 0, 0, 1]) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_count);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("4095"), Str::lit("--len"), Str::lit("17"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*unidx_slice_mid);
// Rebuild fresh index, then mutate file (same size, different header) -> header_hash catches staleness!
assert_eq!(exec_words(&vec![Str::lit("index"), path.clone()]), 0);
let orig = match rt::sys::fs::read(&path) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let orig_st = match rt::sys::fs::stat(&path) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let idx_raw = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let cnt_opts = match parse_words(&vec![Str::lit("count"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let src_fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let stamp = source_stamp(src_fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
match rt::sys::fs::close(src_fd) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert!(matches!(decode_index_checked(&idx_raw, &cnt_opts, orig_st.len, orig_st.modified.ns as u64, stamp, rt::hash::fnv1a(&(&orig)[..4096])), Some(_)));
// Same size + same mtime but different header hash -> refused!
assert!(matches!(decode_index_checked(&idx_raw, &cnt_opts, orig_st.len, orig_st.modified.ns as u64, stamp, 12345), None));
// Same size, mtime and header, but a different change time or inode -> refused.
let moved = SourceStamp { ctime_ns: stamp.ctime_ns + 1, inode: stamp.inode };
assert!(matches!(decode_index_checked(&idx_raw, &cnt_opts, orig_st.len, orig_st.modified.ns as u64, moved, rt::hash::fnv1a(&(&orig)[..4096])), None));
let copied = SourceStamp { ctime_ns: stamp.ctime_ns, inode: stamp.inode + 1 };
assert!(matches!(decode_index_checked(&idx_raw, &cnt_opts, orig_st.len, orig_st.modified.ns as u64, copied, rt::hash::fnv1a(&(&orig)[..4096])), None));
// Grow file -> stale index ignored automatically.
let mut grown = Bytes::with_capacity(orig.len() + 32);
rt::push_bytes(&mut grown, &orig);
rt::push_bytes(&mut grown, "8000,\"us-west\",9,\"added\"\n".as_bytes());
match rt::sys::fs::write(&path, &grown) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), "8001\t4\n");
// --comment, --no-headers, empty file, single-row file, and usage rejections.
let cpath = rt::text(&[&root, &"/comments.csv"]);
let ctxt = "# lead\n\"#h\",v\n# skip\n\"#r0\",10\n2,20\n# mid\n3,30\n";
let mut cb = Bytes::new();
rt::push_bytes(&mut cb, ctxt.as_bytes());
match rt::sys::fs::write(&cpath, &cb) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), cpath.clone()]), 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("count"), cpath.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), "3\t2\n");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), Str::lit("2"), cpath.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), "\"#h\",v\n2,20\n3,30\n");
let epath = rt::text(&[&root, &"/empty.csv"]);
match rt::sys::fs::write(&epath, &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("index"), epath.clone()]), 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), epath.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), "0\t0\n");
// QuotedSink chunk-boundary rollback parity: stats/select/filter must never double-count
// a row that straddles a chunk boundary after the target column was already parsed.
let mut qbuf = Bytes::with_capacity(200000);
rt::push_bytes(&mut qbuf, "id,region,amount,note\n".as_bytes());
for i in 0..2500u64 {
rt::bytes::bytes_::push_u64(&mut qbuf, i);
rt::push_bytes(&mut qbuf, ",\"us-east\",".as_bytes());
rt::bytes::bytes_::push_u64(&mut qbuf, (i % 50) + 1);
rt::push_bytes(&mut qbuf, ",\"quoted, note padding to force straddling chunk cuts ".as_bytes());
rt::bytes::bytes_::push_u64(&mut qbuf, i);
rt::push_bytes(&mut qbuf, "\"\n".as_bytes());
}
let qdata = &qbuf[..];
let stats_whole = match run_stream_chunked(&vec![Str::lit("stats"), Str::lit("amount")], qdata, qdata.len() as u64) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
for &sz in [129u64, 513u64, 4096u64, 65536u64].iter() {
assert_eq!(&*(match run_stream_chunked(&vec![Str::lit("stats"), Str::lit("amount")], qdata, sz) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*stats_whole);
}
let sel_whole = match run_stream_chunked(&vec![Str::lit("select"), Str::lit("2,3")], qdata, qdata.len() as u64) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert_eq!(&*(match run_stream_chunked(&vec![Str::lit("select"), Str::lit("2,3")], qdata, 513) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*sel_whole);
let flt_whole = match run_stream_chunked(&vec![Str::lit("filter"), Str::lit("region"), Str::lit("=="), Str::lit("us-east")], qdata, qdata.len() as u64) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert_eq!(&*(match run_stream_chunked(&vec![Str::lit("filter"), Str::lit("region"), Str::lit("=="), Str::lit("us-east")], qdata, 513) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), &*flt_whole);
// Usage errors for index.
assert!(cmd_refused(&vec![Str::lit("index"), Str::lit("-")]));
assert!(cmd_refused(&vec![Str::lit("index")]));
assert!(cmd_refused(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("0"), path.clone()]));
assert!(cmd_refused(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("-1"), path.clone()]));
assert!(cmd_refused(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("1000001"), path.clone()]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--stride"), Str::lit("16"), path.clone()]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("-o"), idx1_path, path]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_164__
}
});
}

pub(crate) fn assert_e15_stats(out: &str) {
let want_prefix = "count,sum,min,max,mean,stddev\n65536,6.553600000000003e19,1000000000000000.0,1000000000000001.0,1000000000000000.5,";
assert!(out.starts_with(want_prefix));
let tail = &out[want_prefix.len()..out.len() - 1];
let Some(NumVal::Float(sd)) = parse_num_range(tail.as_bytes(), 0, tail.len() as u64) else {
assert!(false);
return;
};
assert!((sd - 0.5).abs() < 1e-12);
}

#[test]
fn bcsv_stats_shifted_anchor_welford_and_chan_merge_stay_exact_at_2_51_and_10_15_across_serial_parallel_and_indexed_paths() {
rt::testing::check(|| {
// 1. Unit check: 2^51 * 4 + (2^51 + 1) * 4
let mut m1 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for _ in 0..4u64 {
m1.add_f64(2251799813685248.0);
}
for _ in 0..4u64 {
m1.add_f64(2251799813685249.0);
}
assert_eq!(m1.n, 8);
assert!(m1.mean_val() == 2251799813685248.5);
assert!((m1.m2 / m1.n as f64).sqrt() == 0.5);
// Parallel split merge across 4 shards (including single-value shards with distinct anchors).
let mut s0 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
s0.add_f64(2251799813685248.0);
s0.add_f64(2251799813685248.0);
let mut s1 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
s1.add_f64(2251799813685248.0);
s1.add_f64(2251799813685248.0);
let mut s2 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
s2.add_f64(2251799813685249.0);
s2.add_f64(2251799813685249.0);
let mut s3 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
s3.add_f64(2251799813685249.0);
s3.add_f64(2251799813685249.0);
s0.merge(s1);
s0.merge(s2);
s0.merge(s3);
assert_eq!(s0.n, 8);
assert!(s0.mean_val() == 2251799813685248.5);
assert!((s0.m2 / s0.n as f64).sqrt() == 0.5);
// 2. End-to-end CLI checks for both 2^51 (--jobs 1, --jobs 4) and 10^15 (--jobs 1, --jobs 8 unindexed & indexed).
{
let _layer_179 = rt::sys::SystemEnv::provide();
let _layer_180 = rt::sys::SystemFs::provide();
let _layer_181 = rt::sys::stdio::Capture::provide();
let _layer_182 = SystemJobs::provide();

let root = fresh_dir("bcsv_stats_stability")?;
let end_174__ = 'defer_174: {
// Repro 2: 2^51 * 4 + (2^51 + 1) * 4
let p51 = rt::text(&[&root, &"/pow51.csv"]);
let mut b51 = Bytes::new();
rt::push_bytes(&mut b51, "x\n".as_bytes());
for _ in 0..4u64 {
rt::push_bytes(&mut b51, "2251799813685248\n".as_bytes());
}
for _ in 0..4u64 {
rt::push_bytes(&mut b51, "2251799813685249\n".as_bytes());
}
match rt::sys::fs::write(&p51, &b51) { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) };
let want51 = "count,sum,min,max,mean,stddev\n8,1.8014398509481988e16,2251799813685248.0,2251799813685249.0,2251799813685248.5,0.5\n";
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("stats"), Str::lit("x"), p51.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }), AsRef::<str>::as_ref(&want51));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("4"), Str::lit("stats"), Str::lit("x"), p51.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }), AsRef::<str>::as_ref(&want51));
// Repro 1: 10^15 * 32768 + (10^15 + 1) * 32768 (~1.1 MiB -> exercises 8-stripe parallel unindexed & indexed)
let p15 = rt::text(&[&root, &"/e15.csv"]);
let mut b15 = Bytes::with_capacity(1200000);
rt::push_bytes(&mut b15, "x\n".as_bytes());
for _ in 0..32768u64 {
rt::push_bytes(&mut b15, "1000000000000000\n".as_bytes());
}
for _ in 0..32768u64 {
rt::push_bytes(&mut b15, "1000000000000001\n".as_bytes());
}
match rt::sys::fs::write(&p15, &b15) { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("stats"), Str::lit("x"), p15.clone()]), 0);
assert_e15_stats(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }));
// Parallel --jobs 8 unindexed must preserve exact mean and <=1e-12 stddev.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("8"), Str::lit("stats"), Str::lit("x"), p15.clone()]), 0);
assert_e15_stats(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }));
// Build sidecar index, then parallel --jobs 8 indexed must preserve exact mean and <=1e-12 stddev.
assert_eq!(exec_words(&vec![Str::lit("index"), p15.clone()]), 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("8"), Str::lit("stats"), Str::lit("x"), p15.clone()]), 0);
assert_e15_stats(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }));
// Repro 3: large mixed-sign cancellation [4e15, -4e15, 1] and reversed [1, 4e15, -4e15]
let pmix = rt::text(&[&root, &"/mixed.csv"]);
let mut bmix = Bytes::new();
rt::push_bytes(&mut bmix, "x\n4000000000000000\n-4000000000000000\n1\n".as_bytes());
match rt::sys::fs::write(&pmix, &bmix) { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) };
let want_mix_prefix = "count,sum,min,max,mean,stddev\n3,1.0,-4000000000000000.0,4000000000000000.0,0.3333333333333333,";
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("stats"), Str::lit("x"), pmix.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }).starts_with(want_mix_prefix));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("4"), Str::lit("stats"), Str::lit("x"), pmix.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }).starts_with(want_mix_prefix));
let prev = rt::text(&[&root, &"/mixed_rev.csv"]);
let mut brev = Bytes::new();
rt::push_bytes(&mut brev, "x\n1\n4000000000000000\n-4000000000000000\n".as_bytes());
match rt::sys::fs::write(&prev, &brev) { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("stats"), Str::lit("x"), prev.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }).starts_with(want_mix_prefix));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("4"), Str::lit("stats"), Str::lit("x"), prev.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_174 Err(e.into()) }).starts_with(want_mix_prefix));
// Direct unit merge check across separate shards for [4e15], [-4e15], [1] and [1], [4e15], [-4e15].
let mut ma = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
ma.add_f64(4000000000000000.0);
let mut mb = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
mb.add_f64(-4000000000000000.0);
let mut mc = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
mc.add_f64(1.0);
ma.merge(mb);
ma.merge(mc);
assert!(ma.total_sum() == 1.0 && ma.mean_val() == 1.0 / 3.0);
let mut ra = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
ra.add_f64(1.0);
let mut rb = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
rb.add_f64(4000000000000000.0);
let mut rc = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
rc.add_f64(-4000000000000000.0);
ra.merge(rb);
ra.merge(rc);
assert!(ra.total_sum() == 1.0 && ra.mean_val() == 1.0 / 3.0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_174__
}
});
}

#[test]
fn bcsv_index_enforces_max_field_bytes_cap_and_writes_idx_atomically_without_leftover_temp_files() {
rt::testing::check(|| {
{
let _layer_184 = rt::sys::SystemEnv::provide();
let _layer_185 = rt::sys::SystemFs::provide();
let _layer_186 = rt::sys::stdio::Capture::provide();
let _layer_187 = SystemJobs::provide();

let root = fresh_dir("bcsv_index_polish")?;
let end_183__ = 'defer_183: {
let path = rt::text(&[&root, &"/wide.csv"]);
let mut b = Bytes::new();
rt::push_bytes(&mut b, "id,val\n1,short\n2,this_field_is_longer_than_twelve_bytes\n3,ok\n".as_bytes());
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) };
// 1. Building with default --max-field-bytes succeeds; subsequent query with stricter
//    --max-field-bytes 12 MUST ignore the index and fail with FieldTooLarge (exit 2).
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]), 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) }), "3\t2\n");
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--max-field-bytes"), Str::lit("12"), Str::lit("count"), path.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) }).contains("field"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--max-field-bytes"), Str::lit("12"), Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("1"), path.clone()]), 2);
// 2. Building with --max-field-bytes 12 fails immediately (no index written for invalid cap).
let strict_idx = rt::text(&[&root, &"/strict.idx"]);
assert_eq!(exec_words(&vec![Str::lit("--max-field-bytes"), Str::lit("12"), Str::lit("index"), Str::lit("-o"), strict_idx.clone(), path.clone()]), 2);
assert!(!(match rt::sys::fs::exists(&strict_idx) { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) }));
// 3. Re-indexing over existing .idx atomically replaces it with zero leftover temp files,
//    and failing to write over an existing directory leaves zero temp files behind.
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("2"), path.clone()]), 0);
let entries_after = match rt::sys::fs::list(&root) { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) };
assert_eq!(entries_after.len() as u64, 2);
let blocker = rt::text(&[&root, &"/dir_target"]);
match rt::sys::fs::create_dir(&blocker) { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), blocker, path]), 2);
let entries_fail = match rt::sys::fs::list(&root) { Ok(v) => v, Err(e) => break 'defer_183 Err(e.into()) };
assert_eq!(entries_fail.len() as u64, 3);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_183__
}
});
}

#[test]
fn bcsv_index_is_ignored_after_a_same_size_edit_past_the_header_sample_that_keeps_the_mtime() {
rt::testing::check(|| {
{
let _layer_194 = rt::sys::SystemEnv::provide();
let _layer_195 = rt::sys::SystemFs::provide();
let _layer_196 = rt::sys::stdio::Capture::provide();
let _layer_197 = SystemJobs::provide();

let root = fresh_dir("bcsv_index_stamp")?;
let end_188__ = 'defer_188: {
let nine: &[u8] = b"9";
// Turn the newline at byte 6007 into a digit, merging two rows without changing the
// size or the first 4 KiB: once in place (same inode) and once by replacing the file.
for &replace in [false, true].iter() {
let path = rt::text(&[&root, &"/rows-", &replace, &".csv"]);
let idx_path = rt::text(&[&path, &".idx"]);
let mut b = Bytes::new();
rt::push_bytes(&mut b, "n\n".as_bytes());
for _i in 0u64..3000 {
rt::push_bytes(&mut b, "12345\n".as_bytes());
}
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]), 0);
if replace {
let mut edited = Bytes::new();
rt::push_bytes(&mut edited, "n\n".as_bytes());
for _i in 0u64..3000 {
rt::push_bytes(&mut edited, "12345\n".as_bytes());
}
edited[6007] = b'9';
match rt::sys::fs::write(&path, &edited) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
} else {
let fd = match rt::sys::fs::open(&path, OpenHow::ReadWrite) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
let end_192__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_192: {
rt::Flow::Value({
assert_eq!(match rt::sys::fs::write_at(fd, 6007, nine) { Ok(v) => v, Err(e) => break 'defer_192 rt::Flow::Return(Err(e.into())) }, 1);
})
};
let _ = match 'try_193: {
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_193 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
match end_192__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_188 v,
}
}
// Equivalent to `touch -r` restoring the old mtime: store the new mtime in the index.
let raw = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
let mut patched = Bytes::new();
rt::push_bytes(&mut patched, &raw);
store_u64_le(&mut patched, 24, (match rt::sys::fs::stat(&path) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) }).modified.ns as u64);
reseal_index_checksum(&mut patched);
match rt::sys::fs::write(&idx_path, &patched) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) }), "2999\t1\n");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("2998"), Str::lit("--len"), Str::lit("5"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) }), "n\n12345\n");
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_188__
}
});
}

pub(crate) fn reseal_index_checksum(buf: &mut Bytes) {
let body_len = buf.len() as u64 - INDEX_CHECKSUM_BYTES;
let sum = index_checksum(&buf[..body_len as usize]);
store_u64_le(buf, body_len, sum);
}

pub(crate) fn flip_index_byte(raw: &[u8], at: u64) -> Vec<u8> {
let mut buf = Bytes::with_capacity(raw.len());
rt::push_bytes(&mut buf, raw);
let b: u8 = buf[at as usize] ^ 1;
buf[at as usize] = b;
buf
}

pub(crate) fn set_mtime_after(idx_path: &str, ctime_ns: u64) -> Result<(), rt::OneOf2<Errno, IoError>> {
let sec: i64 = (ctime_ns / 1_000_000_000 + 10) as i64;
let fd = rt::sys::fs::open(idx_path, OpenHow::ReadWrite).map_err(rt::OneOf2::B)?;
let end_198__ = 'defer_198: {
match rt::os::futimens(fd.raw, FileTimes { access: Timespec { sec: 0, nsec: rt::os::UTIME_OMIT }, modified: Timespec { sec, nsec: 0 } }) { Ok(v) => v, Err(e) => break 'defer_198 Err(rt::OneOf2::A(e)) };
Ok(())
};
rt::sys::close_quiet(fd);
end_198__
}

#[test]
fn bcsv_index_rejects_single_bit_header_and_offset_corruption_and_falls_back_to_streaming() {
rt::testing::check(|| {
{
let _layer_201 = rt::sys::SystemEnv::provide();
let _layer_202 = rt::sys::SystemFs::provide();
let _layer_203 = rt::sys::stdio::Capture::provide();
let _layer_204 = SystemJobs::provide();

let root = fresh_dir("bcsv_index_checksum")?;
let end_199__ = 'defer_199: {
let path = rt::text(&[&root, &"/two.csv"]);
let idx_path = rt::text(&[&path, &".idx"]);
let csv_bytes = "a,b\n1,2\n3,4\n".as_bytes().to_vec();
match rt::sys::fs::write(&path, &csv_bytes) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("index"), path.clone()]), 0);
let idx_raw = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
let src_st = match rt::sys::fs::stat(&path) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
let src_fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
let _src_fd_guard = Scoped::new(src_fd, rt::sys::close_quiet);
let cnt_opts = match parse_words(&vec![Str::lit("count"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
let stamp = source_stamp(src_fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
let hdr_hash = rt::hash::fnv1a(&csv_bytes);
assert_eq!(idx_raw.len() as u64, INDEX_MIN_BYTES + 8);
assert_eq!(idx_raw[8], INDEX_VERSION);
assert_eq!(load_u64_le(&idx_raw, 40), 2);
assert!(matches!(decode_index_checked(&idx_raw, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), Some(_)));
{
match set_mtime_after(&idx_path, stamp.ctime_ns) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
assert!(matches!(try_load_sidecar_index(src_fd, &cnt_opts, stamp), Some(_)));
}
// Flip the low bit of total_rows (2 -> 3 at byte 40); both counts share one checkpoint at stride 256.
let flipped_rows = flip_index_byte(&idx_raw, 40);
assert_eq!(load_u64_le(&flipped_rows, 40), 3);
assert!(matches!(decode_index_checked(&flipped_rows, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), None));
match rt::sys::fs::write(&idx_path, &flipped_rows) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
{
match set_mtime_after(&idx_path, stamp.ctime_ns) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
assert!(matches!(try_load_sidecar_index(src_fd, &cnt_opts, stamp), None));
}
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("count"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) }), "2\t2\n");
// Flip a bit in the trailing checksum and downgrade the version byte even after resealing.
let flipped_sum = flip_index_byte(&idx_raw, idx_raw.len() as u64 - 1);
assert!(matches!(decode_index_checked(&flipped_sum, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), None));
let mut old_ver = Bytes::with_capacity(idx_raw.len());
rt::push_bytes(&mut old_ver, &idx_raw);
old_ver[8] = 3;
reseal_index_checksum(&mut old_ver);
assert!(matches!(decode_index_checked(&old_ver, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), None));
// With stride 1, flip offsets[1] from 8 to 9 (still strictly increasing and < source_size 12).
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path]), 0);
let s1_raw = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_199 Err(e.into()) };
assert_eq!(s1_raw.len() as u64, INDEX_MIN_BYTES + 16);
assert!(matches!(decode_index_checked(&s1_raw, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), Some(_)));
let flipped_off = flip_index_byte(&s1_raw, INDEX_HDR_BYTES + 8);
assert!(matches!(decode_index_checked(&flipped_off, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), None));
Ok(())
};
let _ = match 'try_200: {
match rt::sys::fs::remove_tree(&root) { Ok(v) => v, Err(e) => break 'try_200 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_199__
}
});
}

pub struct TooLargeParallelJobs;
impl TooLargeParallelJobs {
pub fn provide() -> rt::service::Provided {
FILE_JOBS.provide_fixed(&(&Self as &dyn FileJobs))
}
}
impl FileJobs for TooLargeParallelJobs {
fn reduce(&self, _fd: Fd, _st: &mut StreamState) -> bool {
false
}
fn index_parallel(&self, _fd: Fd, _opts: heme_csv_lib::Options, _data_start: u64, _cols_count: u64, _jobs: u64, _stride: u64, _offsets: &mut Vec<u64>) -> ParallelIndex {
ParallelIndex::TooLarge
}
fn stamp(&self, _fd: Fd) -> Option<SourceStamp> {
None
}
}

pub struct OversizedCountJobs;
impl OversizedCountJobs {
pub fn provide() -> rt::service::Provided {
FILE_JOBS.provide_fixed(&(&Self as &dyn FileJobs))
}
}
impl FileJobs for OversizedCountJobs {
fn reduce(&self, _fd: Fd, _st: &mut StreamState) -> bool {
false
}
fn index_parallel(&self, _fd: Fd, _opts: heme_csv_lib::Options, _data_start: u64, _cols_count: u64, _jobs: u64, _stride: u64, _offsets: &mut Vec<u64>) -> ParallelIndex {
ParallelIndex::Done(INDEX_MAX_CHECKPOINTS + 1)
}
fn stamp(&self, _fd: Fd) -> Option<SourceStamp> {
None
}
}

pub(crate) fn index_limit_err(checkpoints: u64, stride: u64) -> Str {
match 'try_205: {
match check_index_checkpoints(checkpoints, "big.csv", stride) { Ok(v) => v, Err(e) => break 'try_205 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg, }
}

#[test]
fn bcsv_index_shares_checkpoint_limit_between_writer_and_reader_and_rejects_oversized_builds_before_publishing() {
rt::testing::check(|| {
assert_eq!(INDEX_MIN_BYTES, 112);
assert_eq!(INDEX_MAX_FILE_BYTES, 134_217_728);
assert_eq!(INDEX_MAX_CHECKPOINTS, 16_777_202);
// v3 (no 8-byte trailer) fit 16,777,203 checkpoints in 128 MiB; v4 encodes that as 134,217,736 bytes.
assert_eq!((INDEX_MAX_FILE_BYTES - INDEX_HDR_BYTES) / 8, 16_777_203);
assert_eq!(INDEX_MIN_BYTES + 16_777_202 * 8, 134_217_728);
assert_eq!(INDEX_MIN_BYTES + 16_777_203 * 8, 134_217_736);
assert_eq!(index_checkpoints_for(0, 1), 0);
assert_eq!(index_checkpoints_for(1, 1), 1);
assert_eq!(index_checkpoints_for(16_777_202, 1), INDEX_MAX_CHECKPOINTS);
assert_eq!(index_checkpoints_for(16_777_203, 1), INDEX_MAX_CHECKPOINTS + 1);
assert_eq!(index_checkpoints_for(16_777_203, 2), 8_388_602);
assert_eq!(index_checkpoints_for(INDEX_MAX_CHECKPOINTS * 256, 256), INDEX_MAX_CHECKPOINTS);
assert_eq!(index_checkpoints_for(INDEX_MAX_CHECKPOINTS * 256 + 1, 256), INDEX_MAX_CHECKPOINTS + 1);
assert_eq!(index_checkpoints_for(0xffff_ffff_ffff_ffff, 1), 0xffff_ffff_ffff_ffff);
assert!(index_encoded_bytes(0) == Some(INDEX_MIN_BYTES));
assert!(index_encoded_bytes(INDEX_MAX_CHECKPOINTS) == Some(INDEX_MAX_FILE_BYTES));
assert!(matches!(index_encoded_bytes(INDEX_MAX_CHECKPOINTS + 1), None));
assert!(matches!(index_encoded_bytes(0xffff_ffff_ffff_ffff), None));
assert!(index_encoded_bytes(index_checkpoints_for(16_777_203, 2)) == Some(67_108_928));
assert_eq!(&*index_limit_err(INDEX_MAX_CHECKPOINTS, 1), "");
let err_s1 = index_limit_err(INDEX_MAX_CHECKPOINTS + 1, 1);
assert!(err_s1.contains("134217728") && err_s1.contains("16777202") && err_s1.contains("increase --stride"));
assert!(err_s1.contains(&*rt::text(&[&INDEX_MAX_STRIDE])) && !err_s1.contains("\n"));
let err_max = index_limit_err(INDEX_MAX_CHECKPOINTS + 1, INDEX_MAX_STRIDE);
assert!(err_max.contains("maximum --stride") && !err_max.contains("increase --stride"));
assert!(index_limit_err(0xffff_ffff_ffff_ffff, 1).contains("16777202"));
{
let _layer_214 = rt::sys::SystemEnv::provide();
let _layer_215 = rt::sys::SystemFs::provide();

let dir = fresh_dir("bcsv_index_limit")?;
let end_206__ = 'defer_206: {
let path = rt::text(&[&dir, &"/one.csv"]);
let idx_path = rt::text(&[&path, &".idx"]);
let csv_bytes = "a\n1\n".as_bytes().to_vec();
let sentinel = "keep".as_bytes().to_vec();
match rt::sys::fs::write(&path, &csv_bytes) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
{
let _layer_207 = rt::sys::stdio::Capture::provide();
let _layer_208 = TooLargeParallelJobs::provide();

rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]), 2);
let msg = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
assert!(msg.contains("increase --stride") && msg.contains("16777202") && msg.contains("134217728"));
assert!(!(match rt::sys::fs::exists(&idx_path) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) }));
match rt::sys::fs::write(&idx_path, &sentinel) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]), 2);
assert!(&match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) } == &sentinel);
}
{
let _layer_209 = rt::sys::stdio::Capture::provide();
let _layer_210 = OversizedCountJobs::provide();

rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]), 2);
let msg = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
assert!(msg.contains("increase --stride") && msg.contains("16777202"));
assert!(&match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) } == &sentinel);
}
{
let _layer_211 = rt::sys::stdio::Capture::provide();
let _layer_212 = StreamOnly::provide();

assert_eq!(exec_words(&vec![Str::lit("index"), path.clone()]), 0);
let valid_raw = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
assert_eq!(valid_raw.len() as u64, INDEX_MIN_BYTES + 8);
let mut claimed = Bytes::with_capacity(valid_raw.len());
rt::push_bytes(&mut claimed, &valid_raw);
let fake_src_size: u64 = 33_554_410;
store_u64_le(&mut claimed, 16, fake_src_size);
store_u64_le(&mut claimed, 32, 1);
store_u64_le(&mut claimed, 40, INDEX_MAX_CHECKPOINTS + 1);
reseal_index_checksum(&mut claimed);
let src_st = match rt::sys::fs::stat(&path) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let cnt_opts = match parse_words(&vec![Str::lit("count"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let hdr_hash = rt::hash::fnv1a(&csv_bytes);
let zero_stamp = SourceStamp { ctime_ns: 0, inode: 0 };
assert!(matches!(decode_index_checked(&claimed, &cnt_opts, fake_src_size, src_st.modified.ns as u64, zero_stamp, hdr_hash), None));
Ok(())
}
};
let _ = match 'try_213: {
match rt::sys::fs::remove_tree(&dir) { Ok(v) => v, Err(e) => break 'try_213 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_206__
}
});
}

// ---------------------------------------------------------------------------------------------
// one typed verb, parsed once
// ---------------------------------------------------------------------------------------------
#[test]
fn parse_cmd_maps_each_verb_once_and_rejects_every_other_word() {
rt::testing::check(|| {
assert!(matches!(parse_cmd(b"count"), Some(Cmd::Count)));
assert!(matches!(parse_cmd(b"index"), Some(Cmd::Index)));
assert!(matches!(parse_cmd(b"stats"), Some(Cmd::Stats)));
assert!(matches!(parse_cmd(b"headers"), Some(Cmd::Headers)));
assert!(matches!(parse_cmd(b"select"), Some(Cmd::Select)));
assert!(matches!(parse_cmd(b"filter"), Some(Cmd::Filter)));
assert!(matches!(parse_cmd(b"slice"), Some(Cmd::Slice)));
assert!(matches!(parse_cmd(b"to-tsv"), Some(Cmd::ToTsv)));
assert!(matches!(parse_cmd(b"to-json"), Some(Cmd::ToJson)));
assert!(matches!(parse_cmd(b"dump"), Some(Cmd::Dump)));
assert!(matches!(parse_cmd(b"Count"), None));
assert!(matches!(parse_cmd(b"to_json"), None));
assert!(matches!(parse_cmd(b""), None));
// Name, arity and file slot come from the same variant, so they cannot drift from the words.
assert!(Cmd::Count.name() == "count" && Cmd::ToTsv.name() == "to-tsv" && Cmd::ToJson.name() == "to-json");
assert!(Cmd::Stats.name() == "stats" && Cmd::Filter.name() == "filter" && Cmd::Dump.name() == "dump");
assert!(Cmd::Filter.arity() == 3 && Cmd::Stats.arity() == 1 && Cmd::Select.arity() == 1);
assert!(Cmd::Count.arity() == 0 && Cmd::Index.arity() == 0 && Cmd::Headers.arity() == 0);
assert!(Cmd::Count.file_slot() == 1 && Cmd::Select.file_slot() == 2 && Cmd::Filter.file_slot() == 4);
// Every word `Cmd.name` prints parses back to the same variant.
assert!(matches!(parse_cmd(Cmd::Slice.name().as_bytes()), Some(Cmd::Slice)));
assert!(matches!(parse_cmd(Cmd::ToTsv.name().as_bytes()), Some(Cmd::ToTsv)));
assert!(matches!(parse_cmd(Cmd::ToJson.name().as_bytes()), Some(Cmd::ToJson)));
assert!(matches!(parse_cmd(Cmd::Dump.name().as_bytes()), Some(Cmd::Dump)));
Ok(())
});
}

#[test]
fn the_verb_word_is_validated_by_parsing_itself_and_version_must_stand_alone() {
rt::testing::check(|| {
assert!(words_message(&vec![Str::lit("nope"), Str::lit("f.csv")]).contains("unknown command 'nope'"));
assert_eq!(&*words_message(&vec![Str::lit("count"), Str::lit("--version")]), "use --version on its own");
assert_eq!(&*words_message(&vec![Str::lit("-V"), Str::lit("count")]), "use --version on its own");
// A parsed line carries the typed verb, not the word that spelled it.
match parse_ok(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("1"), Str::lit("--len"), Str::lit("2"), Str::lit("f.csv")]) {
Some(o) => {
assert!(matches!(o.action, Action::Run(Cmd::Slice)));
assert!(o.start == Some(1) && o.len == Some(2));
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_predicate_value_owns_its_slot_without_a_placeholder_and_a_later_flag_still_parses() {
rt::testing::check(|| {
// A dash-prefixed predicate in slot 4 is data even when it spells one of our short flags.
let two_d: Opts = parse_words(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("-d"), Str::lit("-d"), Str::lit(";"), Str::lit("f.csv")])?;
assert!(matches!(two_d.action, Action::Run(Cmd::Filter)) && two_d.args[2] == "-d");
assert!(two_d.delim == b';' && two_d.input.display() == "f.csv");
let neg: Opts = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("-7"), Str::lit("--no-headers"), Str::lit("f.csv")])?;
assert!(neg.args[2] == "-7" && !neg.headers);
// The predicate never reaches the option parser, so a header name that looks like a
// placeholder cannot come back as one.
let dotted: Opts = parse_words(&vec![Str::lit("filter"), Str::lit("v"), Str::lit("<"), Str::lit("-.5"), Str::lit("f.csv")])?;
assert_eq!(&*dotted.args[2], "-.5");
Ok(())
});
}

#[test]
fn output_paths_and_stride_belong_to_index_and_an_empty_path_is_refused_once() {
rt::testing::check(|| {
assert_eq!(&*cmd_message(&vec![Str::lit("index"), Str::lit("--output="), Str::lit("f.csv")]), "invalid empty --output path");
assert_eq!(&*cmd_message(&vec![Str::lit("index"), Str::lit("-o"), Str::new(), Str::lit("f.csv")]), "invalid empty --output path");
assert_eq!(&*words_message(&vec![Str::lit("index"), Str::lit("-o/tmp/x.idx"), Str::lit("--stride"), Str::lit("4"), Str::lit("f.csv")]), "");
let o: Opts = parse_words(&vec![Str::lit("index"), Str::lit("-o/tmp/x.idx"), Str::lit("--stride"), Str::lit("4"), Str::lit("f.csv")])?;
assert!(matches!(&o.index_out, Some(p) if p.view_of() == b"/tmp/x.idx"));
assert!(o.index_stride == Some(4));
let eq: Opts = parse_words(&vec![Str::lit("index"), Str::lit("--output=/tmp/y.idx"), Str::lit("f.csv")])?;
assert!(matches!(&eq.index_out, Some(p) if p.view_of() == b"/tmp/y.idx"));
assert!(matches!(eq.index_stride, None));
assert_eq!(&*cmd_message(&vec![Str::lit("count"), Str::lit("-o"), Str::lit("x.idx"), Str::lit("f.csv")]), "'--output' and '--stride' only apply to 'index'");
assert_eq!(&*cmd_message(&vec![Str::lit("count"), Str::lit("--stride"), Str::lit("4"), Str::lit("f.csv")]), "'--output' and '--stride' only apply to 'index'");
assert_eq!(&*cmd_message(&vec![Str::lit("count"), Str::lit("--stride"), Str::lit("256"), Str::lit("f.csv")]), "'--output' and '--stride' only apply to 'index'");
assert_eq!(&*cmd_message(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("0"), Str::lit("f.csv")]), &*rt::text(&[&"--stride must be in 1..", &INDEX_MAX_STRIDE]));
Ok(())
});
}

#[test]
fn opts_phase_enums_and_option_fields_cover_start_len_stdin_and_help_version_precedence() {
rt::testing::check(|| {
// --start / --len Option states (including explicit 0 vs absent).
let none = parse_words(&vec![Str::lit("slice")])?;
assert!(matches!(none.start, None) && matches!(none.len, None));
let s0 = parse_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0")])?;
assert!(s0.start == Some(0) && matches!(s0.len, None));
let l0 = parse_words(&vec![Str::lit("slice"), Str::lit("--len"), Str::lit("0")])?;
assert!(matches!(l0.start, None) && l0.len == Some(0));
let both = parse_words(&vec![Str::lit("slice"), Str::lit("--start=3"), Str::lit("--len=5"), Str::lit("-")])?;
assert!(both.start == Some(3) && both.len == Some(5) && matches!(both.input, Input::ExplicitStdin));
assert_eq!(&*cmd_message(&vec![Str::lit("count"), Str::lit("--len"), Str::lit("0")]), "'--start' and '--len' only apply to 'slice'");
// Implicit stdin vs explicit `-` vs literal file.
assert!(matches!(parse_words(&vec![Str::lit("count")])?.input, Input::ImplicitStdin));
assert!(matches!(parse_words(&vec![Str::lit("count"), Str::lit("-")])?.input, Input::ExplicitStdin));
assert!(matches!(parse_words(&vec![Str::lit("count"), Str::lit("--"), Str::lit("-")])?.input, Input::File(..)));
assert!(parse_words(&vec![Str::lit("count")])?.input.is_stdin());
assert!(parse_words(&vec![Str::lit("count"), Str::lit("-")])?.input.is_stdin());
assert!(!parse_words(&vec![Str::lit("count"), Str::lit("--"), Str::lit("-")])?.input.is_stdin());
// --help beats --version when both appear; --version alone prints Version, otherwise refused.
assert!(matches!(parse_words(&vec![Str::lit("--help-all")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("--help"), Str::lit("--version")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("--version"), Str::lit("--help")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("-Vh")])?.action, Action::Help));
assert!(matches!(parse_words(&vec![Str::lit("-V")])?.action, Action::Version));
assert!(matches!(parse_words(&vec![Str::lit("--version")])?.action, Action::Version));
assert_eq!(&*words_message(&vec![Str::lit("-V"), Str::lit("--no-headers")]), "use --version on its own");
assert_eq!(&*words_message(&vec![Str::lit("-Vd"), Str::lit(";"), Str::lit("count")]), "use --version on its own");
assert!(cmd_refused(&vec![Str::lit("--help"), Str::lit("--jobs"), Str::lit("0")]));
Ok(())
});
}

#[test]
fn derived_cli_help_lists_every_verb_and_flag_and_cli_arity_rejects_missing_extra_args() {
rt::testing::check(|| {
let text = usage();
assert!(text.contains("Commands:") && text.contains("Options:"));
for &cmd in ALL_CMDS.iter() {
assert!(text.contains(&*cmd.name()));
}
let flags: [Str; 21] = [Str::lit("-d"), Str::lit("--delimiter"), Str::lit("--tsv"), Str::lit("-q"), Str::lit("--quote"), Str::lit("--comment"), Str::lit("--max-field-bytes"), Str::lit("--jobs"), Str::lit("--start"), Str::lit("--len"), Str::lit("-o"), Str::lit("--output"), Str::lit("--stride"), Str::lit("--no-headers"), Str::lit("--strict"), Str::lit("--bom"), Str::lit("--keep-bom"), Str::lit("-h"), Str::lit("--help"), Str::lit("-V"), Str::lit("--version")];
for fl in flags.iter() {
assert!(text.contains(&**fl));
}
{
let _layer_218 = rt::sys::SystemFs::provide();
let _layer_219 = rt::sys::stdio::Capture::provide();
let _layer_220 = StreamOnly::provide();

assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*text);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*text);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&TOOL, &" ", &VERSION_TRIPLE, &"\n"]));
}
// Missing and extra command operands, plus missing option values and negative integer flags.
assert!(words_message(&vec![Str::lit("stats")]).contains("'stats' requires COL"));
assert!(words_message(&vec![Str::lit("select")]).contains("'select' requires a column list"));
assert!(words_message(&vec![Str::lit("filter"), Str::lit("1"), Str::lit("==")]).contains("'filter' requires COL OP VAL"));
assert!(words_message(&vec![Str::lit("count"), Str::lit("a.csv"), Str::lit("b.csv")]).contains("unexpected argument 'b.csv' for 'count'"));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("-d")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--delimiter")]));
assert!(cmd_refused(&vec![Str::lit("slice"), Str::lit("--start")]));
assert!(cmd_refused(&vec![Str::lit("slice"), Str::lit("--len")]));
assert!(cmd_refused(&vec![Str::lit("index"), Str::lit("-o")]));
assert!(cmd_refused(&vec![Str::lit("count"), Str::lit("--completions")]));
assert!(words_message(&vec![Str::lit("slice"), Str::lit("--len=-2")]).contains("non-negative"));
assert!(words_message(&vec![Str::lit("index"), Str::lit("--stride=-3"), Str::lit("f.csv")]).contains("non-negative"));
assert!(words_message(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("-4"), Str::lit("f.csv")]).contains("non-negative"));
// Option value consuming `-` or `-h` must not leak into operands or help.
assert!(words_message(&vec![Str::lit("count"), Str::lit("-d"), Str::lit("-h")]).contains("delimiter must be one byte"));
let dash_delim = parse_words(&vec![Str::lit("count"), Str::lit("-d"), Str::lit("-")])?;
assert!(dash_delim.delim == b'-' && matches!(dash_delim.input, Input::ImplicitStdin));
// `std/cli` stops a short cluster at unknown `-x`, so `--len=-1` is rejected (not swallowed by `-d`).
assert!(words_message(&vec![Str::lit("-hxd"), Str::lit("--len=-1")]).contains("non-negative"));
{
let _layer_221 = rt::sys::SystemFs::provide();
let _layer_222 = rt::sys::stdio::Capture::provide();
let _layer_223 = StreamOnly::provide();

// Bundled `-ho<raw>` and `-Vo<raw>` are not exempted from UTF-8 validation.
assert_eq!(exec_raw(&[heme_cli::raw_arg("-ho", &[0xff])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(1, 3, 0xff)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("-Vo", &[0xff])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(1, 3, 0xff)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("-hxd", &[]), heme_cli::raw_arg("--len=-1", &[])]), 2);
// Standalone `-o<raw>` and `--output=<raw>` remain raw `OsPath` bytes on POSIX.
{
let raw_o = heme_cli::raw_arg("-o", &[0xff]);
let parsed_o = parse_raw(&[heme_cli::raw_arg("index", &[]), rt::clone_vec(&raw_o), heme_cli::raw_arg("f.csv", &[])])?;
assert!(matches!(&parsed_o.index_out, Some(p) if p.view_of() == b"\xff"));
let raw_eq = heme_cli::raw_arg("--output=", &[0xfe]);
let parsed_eq = parse_raw(&[heme_cli::raw_arg("index", &[]), raw_eq, heme_cli::raw_arg("f.csv", &[])])?;
assert!(matches!(&parsed_eq.index_out, Some(p) if p.view_of() == b"\xfe"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[raw_o, heme_cli::raw_arg("--help", &[])]), 0);
Ok(())
}
}
});
}

pub(crate) fn fmt_field(col: u64, data: &[u8], quoting: heme_csv_lib::Quoting, in_opts: heme_csv_lib::Options, out_opts: heme_csv_lib::Options, comment: Option<u8>) -> Result<Str, Malformed> {
let mut out = Out::empty();
out.comment = comment;
write_field_for(&mut out, col, data, quoting, in_opts, out_opts);
bytes_to_str(out.view())
}

pub(crate) fn fmt_norm_row(raw: &[u8], opts: heme_csv_lib::Options, comment: Option<u8>) -> Result<Str, Malformed> {
let mut out = Out::empty();
out.comment = comment;
emit_normalized_lf_row(&mut out, raw, opts);
bytes_to_str(out.view())
}

#[test]
fn unified_csv_quote_emission_handles_delimiters_quotes_cr_lf_custom_dialects_comments_and_empty_fields() {
rt::testing::check(|| {
let rfc = heme_csv_lib::Options::rfc4180();
let strict = heme_csv_lib::Options { strict_quotes: true, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };
let tsv = heme_csv_lib::Options::tsv();
let semi = heme_csv_lib::Options { delimiter: b';', quote: b'\'', strict_quotes: true, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };
let hash: Option<u8> = Some(b'#');
// write_field_for across plain, quoted, escaped, and cross-dialect rewrites.
assert_eq!(&*fmt_field(0, b"plain", heme_csv_lib::Quoting::Plain, rfc, rfc, None)?, "plain");
assert_eq!(&*fmt_field(0, b"", heme_csv_lib::Quoting::Plain, rfc, rfc, None)?, "");
assert_eq!(&*fmt_field(0, b"a,b", heme_csv_lib::Quoting::Quoted, rfc, rfc, None)?, "\"a,b\"");
assert_eq!(&*fmt_field(0, b"a\nb", heme_csv_lib::Quoting::Quoted, rfc, rfc, None)?, "\"a\nb\"");
assert_eq!(&*fmt_field(0, b"a\rb", heme_csv_lib::Quoting::Quoted, rfc, rfc, None)?, "\"a\rb\"");
assert_eq!(&*fmt_field(0, b"a\r\nb", heme_csv_lib::Quoting::Quoted, rfc, rfc, None)?, "\"a\r\nb\"");
assert_eq!(&*fmt_field(0, b"unneeded", heme_csv_lib::Quoting::Quoted, rfc, rfc, None)?, "unneeded");
assert_eq!(&*fmt_field(0, b"a\"\"b", heme_csv_lib::Quoting::Escaped, rfc, rfc, None)?, "\"a\"\"b\"");
assert_eq!(&*fmt_field(0, b"a\"b", heme_csv_lib::Quoting::Plain, rfc, rfc, None)?, "\"a\"\"b\"");
assert_eq!(&*fmt_field(0, b"a\tb", heme_csv_lib::Quoting::Plain, strict, tsv, None)?, "\"a\tb\"");
assert_eq!(&*fmt_field(0, b"a\"b", heme_csv_lib::Quoting::Plain, semi, tsv, None)?, "\"a\"\"b\"");
assert_eq!(&*fmt_field(0, b"a;b", heme_csv_lib::Quoting::Quoted, semi, semi, None)?, "'a;b'");
assert_eq!(&*fmt_field(0, b"it''s", heme_csv_lib::Quoting::Escaped, semi, semi, None)?, "'it''s'");
assert_eq!(&*fmt_field(0, b"it's", heme_csv_lib::Quoting::Plain, heme_csv_lib::Options { delimiter: b';', quote: b'\'', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, heme_csv_lib::Options { delimiter: b';', quote: b'\'', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, None)?, "'it''s'");
assert_eq!(&*fmt_field(0, b"#note", heme_csv_lib::Quoting::Plain, rfc, rfc, hash)?, "\"#note\"");
assert_eq!(&*fmt_field(1, b"#note", heme_csv_lib::Quoting::Plain, rfc, rfc, hash)?, "#note");
// emit_normalized_lf_row shares the same quoting, comment-guard, and single-empty-row rules.
assert_eq!(&*fmt_norm_row(b"\n", rfc, None)?, "\n");
assert_eq!(&*fmt_norm_row(b"\"\"\n", rfc, None)?, "\"\"\n");
assert_eq!(&*fmt_norm_row(b"\"\",b\n", rfc, None)?, ",b\n");
assert_eq!(&*fmt_norm_row(b"a,\"\"\n", rfc, None)?, "a,\n");
assert_eq!(&*fmt_norm_row(b"\"abc\",\"d,e\",\"f\"\"g\",\"h\ni\"\n", rfc, None)?, "abc,\"d,e\",\"f\"\"g\",\"h\ni\"\n");
assert_eq!(&*fmt_norm_row(b"#c,#d\n", rfc, hash)?, "\"#c\",#d\n");
assert_eq!(&*fmt_norm_row(b"\"#c\",\"#d\"\n", rfc, hash)?, "\"#c\",#d\n");
assert_eq!(&*fmt_norm_row(b"'x';'y;z';'it''s'\n", semi, None)?, "x;'y;z';'it''s'\n");
assert_eq!(&*fmt_norm_row(b"''\n", semi, None)?, "''\n");
// Place escaped, multiline, empty, padded, and NUL-bearing rows before >= 128 B of filler so
// `visit_quoted`'s 64-byte SIMD scanner (which keeps a 65-byte lookahead) processes them directly.
let mut big = Str::lit("k,v,w\n");
big.push_str("1,\"x\"\"y\",\"m\nn\"\n");
big.push_str("1,\"\",\"\"\n");
big.push_str("1, lead ,\" trail \"\n");
big.push_str("1,\"a\x00b\",\"c\x00d,e\"\n");
for _ in 0u64..10 {
big.push_str("1,\"plain\",\"a,b\"\n");
}
let mut want_flt = Str::lit("k,v,w\n");
want_flt.push_str("1,\"x\"\"y\",\"m\nn\"\n");
want_flt.push_str("1,,\n");
want_flt.push_str("1, lead , trail \n");
want_flt.push_str("1,a\x00b,\"c\x00d,e\"\n");
for _ in 0u64..10 {
want_flt.push_str("1,plain,\"a,b\"\n");
}
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("1")], big.as_bytes())?, &*want_flt);
let mut want_sel = Str::lit("w,v,w\n");
want_sel.push_str("\"m\nn\",\"x\"\"y\",\"m\nn\"\n");
want_sel.push_str(",,\n");
want_sel.push_str(" trail , lead , trail \n");
want_sel.push_str("\"c\x00d,e\",a\x00b,\"c\x00d,e\"\n");
for _ in 0u64..10 {
want_sel.push_str("\"a,b\",plain,\"a,b\"\n");
}
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("3,2,3")], big.as_bytes())?, &*want_sel);
Ok(())
});
}

pub(crate) fn assert_chunk_parity(words: &Vec<Str>, data: &[u8]) -> Result<(), rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let want = run_stream_text(words, data)?;
let sizes: [u64; 5] = [1, 7, 63, 64, 65536];
for si in 0u64..5 {
let got = run_stream_chunked(words, data, sizes[si as usize])?;
assert_eq!(&*got, &*want);
}
Ok(())
}

#[test]
fn crlf_fast_paths_cover_every_64_byte_shift_offset_multi_cr_blocks_tabs_quotes_and_bare_cr_bailout() {
rt::testing::check(|| {
// Each 65-byte body row steps CR by 1 mod 64 (gcd(65, 64) == 1) with > 64 B between CRs,
// so every single-CR 64-byte block offset 0..=63 is exercised; tail adds multi-CR blocks.
let mut buf = Bytes::new();
rt::push_bytes(&mut buf, "a,b,n\r\n".as_bytes());
for r in 10u64..80 {
let mut pad = Bytes::new();
for _ in 0u64..57 {
rt::push_byte(&mut pad, b'x');
}
rt::push_bytes(&mut buf, &pad);
rt::push_bytes(&mut buf, rt::text(&[&",ok,", &r, &"\r\n"]).as_bytes());
}
for _ in 0u64..8 {
rt::push_bytes(&mut buf, "\r\n1,2,3\r\n".as_bytes());
}
rt::push_bytes(&mut buf, "4,5\r\n6,7,8\r\n".as_bytes());
let crlf = &buf[..];
let mut seen_offs: u64 = 0;
let mut multi_cr: u64 = 0;
let mut blk: u64 = 7;
while blk + 64 <= crlf.len() as u64 {
let mut cnt: u64 = 0;
let mut off: u64 = 0;
for j in 0u64..64 {
if crlf[(blk + j) as usize] == 13 {
cnt += 1;
off = j;
}
}
if cnt == 1 {
seen_offs = seen_offs | (1u64 << off);
} else if cnt > 1 {
multi_cr += 1;
}
blk += 64;
}
assert!(seen_offs == u64::MAX && multi_cr > 0);
assert_chunk_parity(&vec![Str::lit("to-tsv"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("0"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("3"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("10"), Str::lit("--len"), Str::lit("25"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("72"), Str::lit("--len"), Str::lit("10"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("999"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("stats"), Str::lit("n"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("stats"), Str::lit("a"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("b"), Str::lit("=="), Str::lit("ok"), Str::lit("-")], crlf)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("n"), Str::lit(">"), Str::lit("35"), Str::lit("-")], crlf)?;
// TSV-to-TSV CRLF and embedded-tab bailout.
let mut tsv = Bytes::new();
rt::push_bytes(&mut tsv, "k\tv\r\n".as_bytes());
for i in 0u64..40 {
rt::push_bytes(&mut tsv, rt::text(&[&"row_", &i, &"\tval_", &i, &"\r\n"]).as_bytes());
}
assert_chunk_parity(&vec![Str::lit("--tsv"), Str::lit("to-tsv"), Str::lit("-")], &tsv)?;
let mut with_tab = Bytes::new();
rt::push_bytes(&mut with_tab, "k,v\r\n".as_bytes());
for i in 0u64..30 {
rt::push_bytes(&mut with_tab, rt::text(&[&"r", &i, &",a\tb\r\n"]).as_bytes());
}
assert_chunk_parity(&vec![Str::lit("to-tsv"), Str::lit("-")], &with_tab)?;
// Bare CR and quote after CR must bail out without corrupting output or stats Moments.
let mut bare = Bytes::new();
rt::push_bytes(&mut bare, "k,n\r\n".as_bytes());
for i in 0u64..20 {
rt::push_bytes(&mut bare, rt::text(&[&"p", &i, &",", &i, &"\r\n"]).as_bytes());
}
rt::push_bytes(&mut bare, "q,100\rraw,200\r\n".as_bytes());
assert_chunk_parity(&vec![Str::lit("to-tsv"), Str::lit("-")], &bare)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("5"), Str::lit("--len"), Str::lit("20"), Str::lit("-")], &bare)?;
assert_chunk_parity(&vec![Str::lit("stats"), Str::lit("n"), Str::lit("-")], &bare)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("k"), Str::lit("=="), Str::lit("p5"), Str::lit("-")], &bare)?;
let mut qafter = Bytes::new();
rt::push_bytes(&mut qafter, "k,n\r\n".as_bytes());
for i in 0u64..30 {
rt::push_bytes(&mut qafter, rt::text(&[&"p", &i, &",10\r\n"]).as_bytes());
}
rt::push_bytes(&mut qafter, "q,\"20\"\r\n".as_bytes());
assert_chunk_parity(&vec![Str::lit("stats"), Str::lit("n"), Str::lit("-")], &qafter)?;
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("n"), Str::lit("-")], &qafter)?, "count,sum,min,max,mean,stddev\n31,320.0,10.0,20.0,10.32258064516129,1.7668469596940843\n");
Ok(())
});
}

#[test]
fn filter_plain_fast_path_handles_sparse_needle_skip_dense_bailout_2_53_boundary_and_impossible_needles() {
rt::testing::check(|| {
let mut buf = Bytes::new();
rt::push_bytes(&mut buf, "id,tag,email,amt\n".as_bytes());
for i in 0u64..400 {
let tag = if i % 2 == 0 {
"US"
} else if i == 37 {
"rare_tag"
} else {
"USD"
};
let em = if i % 11 == 0 {
Str::lit("ab@xy_xy.org")
} else {
rt::text(&[&"u", &i, &"@other.net"])
};
rt::push_bytes(&mut buf, rt::text(&[&"row_", &i, &",", &tag, &",", &em, &",", &i, &".5\n"]).as_bytes());
}
rt::push_bytes(&mut buf, "rare_tag,other,x@y,1\n".as_bytes());
rt::push_bytes(&mut buf, "\n".as_bytes());
rt::push_bytes(&mut buf, "ragged_only\n".as_bytes());
rt::push_bytes(&mut buf, "id_e,,e@f,\n".as_bytes());
let data = &buf[..];
// Sparse ==, false-positive substring (USD vs US), wrong column, col 0, repeated contains on one row.
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::lit("rare_tag"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("id"), Str::lit("=="), Str::lit("rare_tag"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::lit("US"), Str::lit("-")], data)?; // triggers dense Mode A -> Mode B handoff
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("!="), Str::lit("US"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("email"), Str::lit("contains"), Str::lit("xy"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("email"), Str::lit("contains"), Str::lit("@other.net"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::new(), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("id"), Str::lit("=="), Str::new(), Str::lit("-")], data)?;
// Needles containing delimiter/LF/CR cannot match any plain cell.
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::lit("a,b"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("contains"), Str::lit("a\nb"), Str::lit("-")], data)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("!="), Str::lit("a,b"), Str::lit("-")], data)?;
// Exact i64 vs f64 boundary around 2^53 (15-digit vs 16-digit).
let mut nbuf = Bytes::new();
rt::push_bytes(&mut nbuf, "k,v\n".as_bytes());
for i in 0u64..16 {
rt::push_bytes(&mut nbuf, rt::text(&[&"p", &i, &",0\n"]).as_bytes());
}
let vals: [Str; 12] = [Str::lit("-9007199254740993"), Str::lit("-9007199254740992"), Str::lit("-0.0"), Str::lit("0"), Str::lit("999999999999999"), Str::lit("9007199254740992"), Str::lit("9007199254740993"), Str::lit("1e20"), Str::lit("nan"), Str::lit("inf"), Str::lit("abc"), Str::new()];
for i in 0u64..12 {
rt::push_bytes(&mut nbuf, rt::text(&[&"n", &i, &",", &vals[i as usize], &"\n"]).as_bytes());
}
let nd = &nbuf[..];
for &op in [">", ">=", "<", "<="].iter() {
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("v"), rt::owned(&op), Str::lit("9007199254740992"), Str::lit("-")], nd)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("v"), rt::owned(&op), Str::lit("-9007199254740992"), Str::lit("-")], nd)?;
assert_chunk_parity(&vec![Str::lit("filter"), Str::lit("v"), rt::owned(&op), Str::lit("0"), Str::lit("-")], nd)?;
}
let gt = run_stream_text(&vec![Str::lit("filter"), Str::lit("v"), Str::lit(">"), Str::lit("9007199254740992"), Str::lit("-")], nd)?;
assert_eq!(&*gt, "k,v\nn6,9007199254740993\nn7,1e20\n");
Ok(())
});
}

#[test]
fn to_json_and_dump_utf_8_plain_and_quoted_fast_paths_match_slow_path_and_report_exact_badutf8() {
rt::testing::check(|| {
let mut ubuf = Bytes::new();
rt::push_bytes(&mut ubuf, "id,name,city,this_is_a_very_long_header_key_over_32_bytes\n".as_bytes());
for i in 0u64..20 {
rt::push_bytes(&mut ubuf, rt::text(&[&i, &",René_", &i, &",東京,café_\x7f_", &i, &"\n"]).as_bytes());
}
assert_chunk_parity(&vec![Str::lit("to-json"), Str::lit("-")], &ubuf)?;
assert_chunk_parity(&vec![Str::lit("dump"), Str::lit("-")], &ubuf)?;
// Quoted UTF-8 + escaped quotes + multiline + blank lines + >32B header.
let mut qbuf = Bytes::new();
rt::push_bytes(&mut qbuf, "id,note,this_is_a_very_long_header_key_over_32_bytes\n".as_bytes());
for i in 0u64..20 {
rt::push_bytes(&mut qbuf, rt::text(&[&i, &",\"café, \"\"", &i, &"\"\"\n東京\",\"plain_", &i, &"\"\n"]).as_bytes());
}
rt::push_bytes(&mut qbuf, "\n\"\"\n99,\"a_very_long_field_value_exceeding_thirty_two_bytes_total\",z\n".as_bytes());
assert_chunk_parity(&vec![Str::lit("to-json"), Str::lit("-")], &qbuf)?;
assert_chunk_parity(&vec![Str::lit("--no-headers"), Str::lit("to-json"), Str::lit("-")], &qbuf)?;
assert_chunk_parity(&vec![Str::lit("dump"), Str::lit("-")], &qbuf)?;
assert_chunk_parity(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("5"), Str::lit("--len"), Str::lit("18"), Str::lit("-")], &qbuf)?;
// Backslash and control byte bailout.
let mut esc = Bytes::new();
rt::push_bytes(&mut esc, "k,v\r\n".as_bytes());
for i in 0u64..20 {
rt::push_bytes(&mut esc, rt::text(&[&i, &",a\\b\tc\r\n"]).as_bytes());
}
assert_chunk_parity(&vec![Str::lit("to-json"), Str::lit("-")], &esc)?;
// Invalid UTF-8 in plain >=128B chunk reports exact 1-based line and field byte.
let mut bad = Bytes::new();
rt::push_bytes(&mut bad, "k,v\n".as_bytes());
for i in 0u64..20 {
rt::push_bytes(&mut bad, rt::text(&[&i, &",café_ok\n"]).as_bytes());
}
rt::push_bytes(&mut bad, "99,ab".as_bytes());
rt::push_byte(&mut bad, 0xff);
rt::push_bytes(&mut bad, "cd\n".as_bytes());
let err_line: u64 = match 'try_245: {
let _ = match run_stream_text(&vec![Str::lit("to-json"), Str::lit("-")], &bad) { Ok(v) => v, Err(e) => break 'try_245 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf5::A(BadUtf8::Invalid { line, at })) => {
assert_eq!(at, 2);
line
}, Err(e) => {
let e = match e { rt::OneOf5::A(_) => unreachable!(), rt::OneOf5::B(e) => rt::OneOf4::A(e), rt::OneOf5::C(e) => rt::OneOf4::B(e), rt::OneOf5::D(e) => rt::OneOf4::C(e), rt::OneOf5::E(e) => rt::OneOf4::D(e) };
return Err(e.into())
}, };
assert_eq!(err_line, 22);
// json_ascii delegates to scan_json_chunk cleanly.
assert!(json_ascii(b"hello\n\x7f"));
assert!(!json_ascii(b"hello\r\n"));
assert!(!json_ascii(b"hello\\world"));
assert!(!json_ascii(b"hello\tworld"));
assert!(!json_ascii("café".as_bytes()));
assert_eq!(scan_json_chunk("café\n".as_bytes(), 6, 34), 4);
assert_eq!(scan_json_chunk("café\r\n".as_bytes(), 7, 34), 5);
assert_eq!(scan_json_chunk("\"café\"\n".as_bytes(), 8, 34), 6);
Ok(())
});
}

#[test]
fn resolve_selector_core_matches_across_indexed_wide_headers_spaces_quotes_and_errors() {
rt::testing::check(|| {
let hdr_s = " a ,c1,c2,c3,c4,c5,c6,c7,c8,\"Cost, USD\",\"q\"\"h\"\n";
let mut spans: Vec<heme_csv_lib::FieldSpan> = Vec::new();
let opts = heme_csv_lib::Options::rfc4180();
let _ = heme_csv_lib::parse_row(hdr_s.as_bytes(), 0, opts, 1, &mut spans)?;
// 10 items (> 8) on 11 headers (> 8) activates hdr_map; compare with single-column linear lookup.
let spec = " a ,c2,c3,c4,c5,c6,c7,c8,\"Cost, USD\",\"q\"\"h\"";
let got = resolve_cols(spec, hdr_s.as_bytes(), &spans, Some(spans.len() as u64), true, opts)?;
assert_eq!(got.len() as u64, 10);
assert!(got[0] == 0 && got[8] == 9 && got[9] == 10);
assert_eq!(resolve_col("Cost, USD", hdr_s.as_bytes(), &spans, Some(spans.len() as u64), true, opts)?, 9);
let no_hdr_err = match 'try_246: {
let _ = match resolve_cols(spec, hdr_s.as_bytes(), &spans, Some(spans.len() as u64), false, opts) { Ok(v) => v, Err(e) => break 'try_246 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, };
assert!(no_hdr_err);
Ok(())
});
}

#[test]
fn indexed_slice_plain_lf_and_crlf_fast_path_matches_streaming_across_64_kib_and_unterminated_tail() {
rt::testing::check(|| {
{
let _layer_250 = rt::sys::SystemEnv::provide();
let _layer_251 = rt::sys::SystemFs::provide();
let _layer_252 = rt::sys::stdio::Capture::provide();
let _layer_253 = SystemJobs::provide();

let root = fresh_dir("bcsv_idx_plain")?;
let end_247__ = 'defer_247: {
for mode in 0u64..2 {
let eol = if mode == 0 {
"\n"
} else {
"\r\n"
};
let path = rt::text(&[&root, &"/plain_", &mode, &".csv"]);
let mut b = Bytes::with_capacity(140000);
rt::push_bytes(&mut b, rt::text(&[&"id,val,tag", &eol]).as_bytes());
for i in 0u64..4000 {
rt::push_bytes(&mut b, rt::text(&[&"r", &i, &",value_", &i, &",tag_", &(i % 17), &eol]).as_bytes());
}
rt::push_bytes(&mut b, "last,unterminated,tail".as_bytes());
let hdr_hash = rt::hash::fnv1a(&(&b)[..4096]);
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("300"), Str::lit("--len"), Str::lit("3000"), path.clone()]), 0);
let want_mid = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("3995"), Str::lit("--len"), Str::lit("20"), path.clone()]), 0);
let want_tail = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("--stride"), Str::lit("128"), path.clone()]), 0);
let idx_path = rt::text(&[&path, &".idx"]);
let idx_raw = match rt::sys::fs::read(&idx_path) { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
let src_st = match rt::sys::fs::stat(&path) { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
let src_fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
let _src_fd_guard = Scoped::new(src_fd, rt::sys::close_quiet);
let slc_opts = match parse_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("300"), Str::lit("--len"), Str::lit("3000"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
let stamp = source_stamp(src_fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
assert!(matches!(decode_index_checked(&idx_raw, &slc_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash), Some(_)));
{
match set_mtime_after(&idx_path, stamp.ctime_ns) { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) };
assert!(matches!(try_load_sidecar_index(src_fd, &slc_opts, stamp), Some(_)));
}
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("300"), Str::lit("--len"), Str::lit("3000"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) }), &*want_mid);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("slice"), Str::lit("--start"), Str::lit("3995"), Str::lit("--len"), Str::lit("20"), path.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_247 Err(e.into()) }), &*want_tail);
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_247__
}
});
}

#[test]
fn filter_plain_fast_path_bails_out_linearly_on_dense_post_8_kib_hits_and_long_non_matching_prefixes() {
rt::testing::check(|| {
// 1. Long col-0 prefix starting at 8192 with 56,000 'a's, flanked by matching rows in one 64 KiB chunk.
let mut b1 = Bytes::with_capacity(65000);
rt::push_bytes(&mut b1, "a,b\np,aa\n".as_bytes());
for _ in 0u64..8192 {
rt::push_byte(&mut b1, b'x');
}
for _ in 0u64..56000 {
rt::push_byte(&mut b1, b'a');
}
rt::push_bytes(&mut b1, ",z\nq,aa\ny,nope\naa,end\n".as_bytes());
let d1 = &b1[..];
let want1 = "a,b\np,aa\nq,aa\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("b"), Str::lit("contains"), Str::lit("aa"), Str::lit("-")], d1)?, AsRef::<str>::as_ref(&want1));
assert_eq!(&*run_stream_chunked(&vec![Str::lit("filter"), Str::lit("b"), Str::lit("contains"), Str::lit("aa"), Str::lit("-")], d1, 63)?, AsRef::<str>::as_ref(&want1));
assert_eq!(&*run_stream_chunked(&vec![Str::lit("filter"), Str::lit("b"), Str::lit("contains"), Str::lit("aa"), Str::lit("-")], d1, 65536)?, AsRef::<str>::as_ref(&want1));
// 2. High-column exact match after 8 KiB prefix (no match in row, then a matching row in same chunk).
let mut b2 = Bytes::with_capacity(65000);
for _ in 0u64..8192 {
rt::push_byte(&mut b2, b'x');
}
for _ in 0u64..7999 {
rt::push_bytes(&mut b2, ",aa".as_bytes());
}
rt::push_bytes(&mut b2, ",no\n".as_bytes());
let match_start = b2.len() as u64;
rt::push_byte(&mut b2, b'y');
for _ in 0u64..8000 {
rt::push_bytes(&mut b2, ",aa".as_bytes());
}
rt::push_byte(&mut b2, b'\n');
let d2 = &b2[..];
let got2 = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("filter"), Str::lit("8001"), Str::lit("=="), Str::lit("aa"), Str::lit("-")], d2)?;
assert_eq!(&*got2, &*run_stream_chunked(&vec![Str::lit("--no-headers"), Str::lit("filter"), Str::lit("8001"), Str::lit("=="), Str::lit("aa"), Str::lit("-")], d2, 64)?);
assert_eq!(got2.len() as u64, d2.len() as u64 - match_start);
// 3. Very-high-column (20001) exact match after 8 KiB with 12,000 ',aa' hits (no matching row).
let mut b3 = Bytes::with_capacity(65000);
for _ in 0u64..20000 {
rt::push_byte(&mut b3, b',');
}
rt::push_byte(&mut b3, b'\n');
for _ in 0u64..8192 {
rt::push_byte(&mut b3, b'x');
}
for _ in 0u64..12000 {
rt::push_bytes(&mut b3, ",aa".as_bytes());
}
rt::push_byte(&mut b3, b'\n');
let d3 = &b3[..];
assert_eq!(&*run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("filter"), Str::lit("20001"), Str::lit("=="), Str::lit("aa"), Str::lit("-")], d3)?, "");
// 4. Sparse first 10 KiB (0 hits) followed by dense hits (> 1 per 342 B) triggering density bailout.
let mut b4 = Bytes::with_capacity(16000);
rt::push_bytes(&mut b4, "id,tag\n0,US\n".as_bytes());
for i in 0u64..1000 {
rt::push_bytes(&mut b4, rt::text(&[&i, &",OTHER_VAL\n"]).as_bytes());
}
for i in 0u64..100 {
rt::push_bytes(&mut b4, rt::text(&[&"m", &i, &",US\n"]).as_bytes());
}
let d4 = &b4[..];
let want4 = run_stream_chunked(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::lit("US"), Str::lit("-")], d4, 64)?;
assert_eq!(&*run_stream_text(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::lit("US"), Str::lit("-")], d4)?, &*want4);
assert_eq!(&*run_stream_chunked(&vec![Str::lit("filter"), Str::lit("tag"), Str::lit("=="), Str::lit("US"), Str::lit("-")], d4, 65536)?, &*want4);
Ok(())
});
}

pub(crate) fn verify_comment_index(root: &str, name: &str, data: &[u8], headers: bool, want_bom: u64, want_data_start: u64, want_rows: u64, want_cols: u64, want_offsets: &[u64], want_count: &str, slice_start: &str, slice_len: &str, want_slice: &str) -> Result<(), rt::OneOf4<Errno, Fault, IoError, Malformed>> {
let path = rt::text(&[&root, &"/", &name, &".csv"]);
let mut buf = Bytes::with_capacity(data.len());
rt::push_bytes(&mut buf, data);
let sample_len = if data.len() < 4096 {
data.len() as u64
} else {
4096
};
let hdr_hash = rt::hash::fnv1a(&data[..sample_len as usize]);
rt::sys::fs::write(&path, &buf).map_err(rt::OneOf4::C)?;
let idx_words: Vec<Str> = if headers {
vec![Str::lit("--comment"), Str::lit("#"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]
} else {
vec![Str::lit("--no-headers"), Str::lit("--comment"), Str::lit("#"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]
};
assert_eq!(exec_words(&idx_words), 0);
let idx_path = rt::text(&[&path, &".idx"]);
let idx_raw = rt::sys::fs::read(&idx_path).map_err(rt::OneOf4::C)?;
let src_st = rt::sys::fs::stat(&path).map_err(rt::OneOf4::C)?;
let src_fd = rt::sys::fs::open(&path, OpenHow::Read).map_err(rt::OneOf4::C)?;
let stamp = source_stamp(src_fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
rt::sys::close_quiet(src_fd);
let cnt_words: Vec<Str> = if headers {
vec![Str::lit("--comment"), Str::lit("#"), Str::lit("count"), path.clone()]
} else {
vec![Str::lit("--no-headers"), Str::lit("--comment"), Str::lit("#"), Str::lit("count"), path.clone()]
};
let cnt_opts = parse_words(&cnt_words).map_err(rt::OneOf4::B)?;
let Some(idx) = decode_index_checked(&idx_raw, &cnt_opts, src_st.len, src_st.modified.ns as u64, stamp, hdr_hash) else {
assert!(false);
return Ok(());
};
assert_eq!(idx.bom_bytes, want_bom);
assert_eq!(idx.data_start_offset, want_data_start);
assert_eq!(idx.total_rows, want_rows);
assert_eq!(idx.first_row_cols, want_cols);
assert_eq!(idx.offsets.len() as u64, want_offsets.len() as u64);
for i in 0u64..want_offsets.len() as u64 {
assert_eq!(idx.offsets[i as usize], want_offsets[i as usize]);
}
{
set_mtime_after(&idx_path, stamp.ctime_ns).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
let chk_fd = rt::sys::fs::open(&path, OpenHow::Read).map_err(rt::OneOf4::C)?;
let loaded = matches!(try_load_sidecar_index(chk_fd, &cnt_opts, stamp), Some(_));
rt::sys::close_quiet(chk_fd);
assert!(loaded);
}
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&cnt_words), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf4::D)?, AsRef::<str>::as_ref(&want_count));
let slc_words: Vec<Str> = if headers {
vec![Str::lit("--comment"), Str::lit("#"), Str::lit("slice"), Str::lit("--start"), rt::owned(&slice_start), Str::lit("--len"), rt::owned(&slice_len), path.clone()]
} else {
vec![Str::lit("--no-headers"), Str::lit("--comment"), Str::lit("#"), Str::lit("slice"), Str::lit("--start"), rt::owned(&slice_start), Str::lit("--len"), rt::owned(&slice_len), path.clone()]
};
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&slc_words), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf4::D)?, AsRef::<str>::as_ref(&want_slice));
Ok(())
}

#[test]
fn bcsv_index_records_data_start_offset_after_post_header_comments() {
rt::testing::check(|| {
{
let _layer_267 = rt::sys::SystemEnv::provide();
let _layer_268 = rt::sys::SystemFs::provide();
let _layer_269 = rt::sys::stdio::Capture::provide();
let _layer_270 = SystemJobs::provide();

let root = fresh_dir("bcsv_idx_comment")?;
let end_265__ = 'defer_265: {
let no_offs: Vec<u64> = Vec::new();
// Header + 0 comments + data.
match verify_comment_index(&root, "none", b"h1,h2\n1,2\n3,4\n", true, 0, 6, 2, 2, &[6, 10], "2\t2\n", "1", "1", "h1,h2\n3,4\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// Header + single post-header comment + data.
match verify_comment_index(&root, "one", b"h1,h2\n#note\n1,2\n", true, 0, 12, 1, 2, &[12], "1\t2\n", "0", "1", "h1,h2\n1,2\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// Header + multiple comments (LF, CRLF, unbalanced quote) + mid-file comment + data.
match verify_comment_index(&root, "multi", b"h1,h2\n#c1\n#c2 \"q\r\n#c3\n1,2\n#mid\n3,4\n", true, 0, 22, 2, 2, &[22, 31], "2\t2\n", "1", "1", "h1,h2\n3,4\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// Header + post-header comment + blank line (preserved as row 0) + data.
match verify_comment_index(&root, "blank", b"h1,h2\n#note\n\n1,2\n", true, 0, 12, 2, 2, &[12, 13], "2\t2\n", "1", "1", "h1,h2\n1,2\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// Header + comments + EOF (terminated and unterminated, 0 data rows).
match verify_comment_index(&root, "eof_term", b"h1,h2\n#c1\n#c2\n", true, 0, 14, 0, 2, &no_offs, "0\t2\n", "0", "5", "h1,h2\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
match verify_comment_index(&root, "eof_unterm", b"h1,h2\n#tail", true, 0, 11, 0, 2, &no_offs, "0\t2\n", "0", "5", "h1,h2\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// No header + leading comments + data, and comments-only EOF.
match verify_comment_index(&root, "nohdr", b"#lead1\n#lead2\n1,2\n#mid\n3,4\n", false, 0, 14, 2, 2, &[14, 23], "2\t2\n", "1", "1", "3,4\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
match verify_comment_index(&root, "nohdr_only", b"#only\n", false, 0, 6, 0, 0, &no_offs, "0\t0\n", "0", "5", "") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// UTF-8 BOM + header + post-header comment + data.
let mut bom_after = Bytes::new();
rt::push_byte(&mut bom_after, 0xef);
rt::push_byte(&mut bom_after, 0xbb);
rt::push_byte(&mut bom_after, 0xbf);
rt::push_bytes(&mut bom_after, "h1,h2\n#note\n1,2\n".as_bytes());
match verify_comment_index(&root, "bom_after", &bom_after, true, 3, 15, 1, 2, &[15], "1\t2\n", "0", "1", "h1,h2\n1,2\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// UTF-8 BOM + leading comment + quoted comment-marker header + post-header comment + data.
let mut bom_both = Bytes::new();
rt::push_byte(&mut bom_both, 0xef);
rt::push_byte(&mut bom_both, 0xbb);
rt::push_byte(&mut bom_both, 0xbf);
rt::push_bytes(&mut bom_both, "#lead\n\"#h\",v\n#skip\n\"#r0\",10\n2,20\n".as_bytes());
match verify_comment_index(&root, "bom_both", &bom_both, true, 3, 22, 2, 2, &[22, 31], "2\t2\n", "0", "1", "\"#h\",v\n\"#r0\",10\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
// Post-header comment crossing IN_CHUNK (65536) with CRLF split across bytes 65535 and 65536.
let mut big = Bytes::with_capacity(65544);
rt::push_bytes(&mut big, "h1,h2\n#".as_bytes());
for _ in 0u64..65528 {
rt::push_byte(&mut big, b'x');
}
rt::push_bytes(&mut big, "\r\n1,2\n".as_bytes());
match verify_comment_index(&root, "split_crlf", &big, true, 0, 65537, 1, 2, &[65537], "1\t2\n", "0", "1", "h1,h2\n1,2\n") { Ok(v) => v, Err(e) => break 'defer_265 Err(e.into()) };
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_265__
}
});
}

pub struct ForbidReadRangeFs {
lo: u64,
hi: u64,
}
impl ForbidReadRangeFs {
pub fn provide(lo: u64, hi: u64) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { lo, hi });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for ForbidReadRangeFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
/// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
/// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
/// have grown.
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
/// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
/// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
/// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
/// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
/// mode bits; creating a new file uses mode `0600` masked by `umask`.
///
/// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
/// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
/// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
/// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
/// [[std.os.SyncMode]] control.
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
/// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
/// by name.
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
/// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
/// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
/// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
/// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
/// spells the same guarantee for code where the `lstat` answer is the point.
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
/// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
/// A caller can compare its file_id with the path's without closing the descriptor.
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
/// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
/// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
/// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
/// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
/// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
/// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
/// Resolves `path` against the working directory, expanding symbolic links and folding `.`
/// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
/// path or a missing component before `..` fails `NotFound`, a non-directory parent
/// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
/// or a link in its final component ends in a separator or a `.` component, resolving
/// an existing non-directory fails `NotDir`.
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
/// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
/// entry, or a parent that is no directory, answers `false`; any other failure fails.
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
/// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
/// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
/// symlink and never following it. A `path` that is already gone is done, not a failure.
/// When removing an entry inside a directory fails, `IoError.path` names that entry.
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
/// Writes all of `bytes` to `fd`.
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
/// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
/// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
/// request replaces the previous whole-file mode for the same open file description; repeating
/// a held mode does not stack another lock. Conversion between shared and exclusive need not be
/// atomic: on Linux and Windows the previous lock may be released before the new mode is
/// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
/// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
/// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
/// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
/// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
/// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
/// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
/// holds it.
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
/// The size in bytes of the file open as `fd` (`fstat`).
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
if len > 0 && at < self.hi && (at >= self.lo || len > self.lo - at) {
return Err(IoError { kind: IoKind::Denied, path: Str::lit("forbidden read_at range") });
}
rt::sys::fs::read_at(fd, at, len, into)
}
/// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
/// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
/// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
/// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
/// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
/// extension reads back as zeros.
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
/// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
/// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
/// deterministic `(0, 0)` on virtual or simulated filesystems.
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
/// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
/// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
/// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
/// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
/// in-memory or simulated layers whose descriptors are not kernel file descriptors.
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
/// Whether the caller may create, write, rename and remove entries directly beneath
/// this directory and its pinned subdirectories using native descriptor-relative calls.
/// A reopened directory must match the still-open `dir` by file identity. Forwarding
/// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
/// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
/// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
/// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
/// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
/// Appends the whole file at lossless `OsPath` `path` to `into`.
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
/// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
/// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
/// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
/// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
/// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
/// Atomically renames lossless `OsPath` `from` over `to`.
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
/// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
/// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
/// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
/// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
/// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
/// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
/// Maps the regular file already open as `fd` read-only over that descriptor, without
/// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
/// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
/// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
/// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
/// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
/// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
/// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
/// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
/// EOF). On [[std.sys.SystemFs]], the single read requests
/// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
/// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
/// stream), reusing existing spare capacity without allocating when it already covers the
/// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
/// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
/// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
/// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
/// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
/// discard unread bytes from a non-seekable stream.
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
/// Atomically exchanges the directory entries at `from` and `to` without following a trailing
/// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
/// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
/// and may differ in kind (for example a regular file and a directory, or a file and a
/// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
/// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
/// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
/// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
/// override this op fail `std.os.ENOTSUP`.
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
/// Sets access and modification timestamps on `path`, following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
/// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
/// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
/// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
/// Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
/// Sets access and modification timestamps on `path` without following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
/// do not override this op.
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
/// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
/// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
/// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
/// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn bcsv_indexed_slice_bounds_header_reads_across_large_post_header_comments() {
rt::testing::check(|| {
{
let _layer_274 = rt::sys::SystemEnv::provide();
let _layer_275 = rt::sys::SystemFs::provide();
let _layer_276 = rt::sys::stdio::Capture::provide();
let _layer_277 = SystemJobs::provide();

let root = fresh_dir("bcsv_idx_hdr_bound")?;
let end_271__ = 'defer_271: {
let path = rt::text(&[&root, &"/huge_comment.csv"]);
let comment_body = IN_CHUNK * 3;
let data_start = 6u64 + 1 + comment_body + 1;
let mut buf = Bytes::with_capacity((data_start + 4) as usize);
rt::push_bytes(&mut buf, "h1,h2\n#".as_bytes());
for _ in 0u64..comment_body {
rt::push_byte(&mut buf, b'x');
}
rt::push_bytes(&mut buf, "\n1,2\n".as_bytes());
match rt::sys::fs::write(&path, &buf) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("index"), Str::lit("--stride"), Str::lit("1"), path.clone()]), 0);
{
let src_fd = match rt::sys::fs::open(&path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) };
let _src_fd_guard = Scoped::new(src_fd, rt::sys::close_quiet);
let stamp = source_stamp(src_fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
match set_mtime_after(&rt::text(&[&path, &".idx"]), stamp.ctime_ns) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) };
let slc0 = match parse_words(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("0"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) };
let slc1 = match parse_words(&vec![Str::lit("--comment"), Str::lit("#"), Str::lit("slice"), Str::lit("--start"), Str::lit("0"), Str::lit("--len"), Str::lit("1"), path.clone()]) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) };
{
let _layer_273 = ForbidReadRangeFs::provide(IN_CHUNK, data_start);

rt::sys::stdio::Capture::clear_stdout();
assert!((match try_indexed_slice(src_fd, &slc0) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) }));
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) }), "h1,h2\n");
rt::sys::stdio::Capture::clear_stdout();
assert!((match try_indexed_slice(src_fd, &slc1) { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) }));
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_271 Err(e.into()) }), "h1,h2\n1,2\n");
Ok(())
}
}
};
let _ = rt::sys::fs::remove_tree(&root);
end_271__
}
});
}

#[test]
fn bcsv_index_reports_physical_line_and_byte_offset_after_post_header_comments() {
rt::testing::check(|| {
{
let _layer_280 = rt::sys::SystemEnv::provide();
let _layer_281 = rt::sys::SystemFs::provide();
let _layer_282 = rt::sys::stdio::Capture::provide();
let _layer_283 = SystemJobs::provide();

let root = fresh_dir("bcsv_idx_err_line")?;
let end_278__ = 'defer_278: {
let path = rt::text(&[&root, &"/bad.csv"]);
match rt::sys::write_text(&path, "h\n#note\na\"b\n") { Ok(v) => v, Err(e) => break 'defer_278 Err(e.into()) };
let words: Vec<Str> = vec![Str::lit("--strict"), Str::lit("--comment"), Str::lit("#"), Str::lit("index"), path.clone()];
let raw = bcsv_raw_of_words(&words);
let loc: (u64, u64) = match 'try_279: {
let _ = match run_raw(&raw) { Ok(v) => v, Err(e) => break 'try_279 Err(e) };
Ok((0, 0))
} { Ok(v) => v, Err(rt::OneOf5::B(heme_csv_lib::Error::BareQuote { line, offset })) => (line, offset), Err(e) => break 'defer_278 Err(e.into()), };
assert!(loc == (3, 10));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&words), 2);
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_278 Err(e.into()) }), "hcsv: quote inside an unquoted field at line 3, byte 10\n");
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_278__
}
});
}

#[test]
fn w33bcsv_moments_stays_free_of_nan_when_sum_delta_or_merge_overflows_f64() {
rt::testing::check(|| {
let mut m1 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
m1.add_f64(1.0e308);
m1.add_f64(1.0e308);
assert!(m1.total_sum().is_infinite() && m1.total_sum() > 0.0);
assert!(m1.mean_val() == 1.0e308);
assert!(m1.m2 == 0.0);
let mut m2 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
m2.add_f64(-1.0e308);
m2.add_f64(-1.0e308);
assert!(m2.total_sum().is_infinite() && m2.total_sum() < 0.0);
assert!(m2.mean_val() == -1.0e308);
// Opposite-sign wide inputs overflow dx = x - anchor; mean and scaled stddev stay finite and exact.
let mut m3 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
m3.add_f64(1.5e308);
m3.add_f64(-1.5e308);
assert!(m3.total_sum() == 0.0);
assert!(m3.mean_val() == 0.0);
assert!(m3.m2.is_finite() && m3.m2 > 0.0);
assert!(m3.stddev_val() == 1.5e308);
// Overflowing sum followed by cancellation keeps mean_val positive, total_sum non-NaN, and stddev accurate.
let mut m4 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
m4.add_f64(1.0e308);
m4.add_f64(1.0e308);
m4.add_f64(-1.0e308);
assert!(!m4.total_sum().is_nan());
assert!(m4.mean_val().is_finite() && m4.mean_val() > 3.0e307 && m4.mean_val() < 3.5e307);
assert!(m4.m2.is_finite() && m4.m2 > 0.0);
let m4_sd = m4.stddev_val();
assert!(m4_sd.is_finite() && (m4_sd - 9.428090415820634e307).abs() < 1.0e293);
// Merge of opposite-sign overflowing buckets avoids inf - inf NaN and keeps stddev exact.
let mut merged = m1;
merged.merge(m2);
assert!(merged.mean_val() == 0.0);
assert!(merged.total_sum() == 0.0);
assert!(merged.m2.is_finite() && merged.m2 > 0.0);
assert!(merged.stddev_val() == 1.0e308);
// End-to-end CSV stats avoids NaN on overflowing same-sign column.
let rendered = run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\n1e308\n")?;
assert!(!rendered.contains("NaN") && !rendered.contains("nan"));
// Guard against ha rounding 1 ULP past HALF_MAX to 2^1023 after >= 2^53 merge doublings.
let mut big = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
big.add_f64(1.7976931348623157e308);
for _ in 0u64..55 {
let dup = big;
big.merge(dup);
}
let mut wide = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
wide.add_f64(2.9937604643020797e292);
wide.merge(big);
let mut wide_add = wide;
wide_add.add_f64(-1.7976931348623157e308);
assert!(wide_add.mean_val().is_finite() && wide_add.mean_val() > 1.7e308);
assert!(wide_add.m2.is_finite() && wide_add.m2 > 0.0);
assert_rel_close(wide_add.stddev_val(), 2.1177548319895424e300, 1e-14);
let mut neg_one = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
neg_one.add_f64(-1.7976931348623157e308);
let mut wide_merge = wide;
wide_merge.merge(neg_one);
assert!(wide_merge.mean_val().is_finite() && wide_merge.mean_val() > 1.7e308);
assert!(wide_merge.m2.is_finite() && wide_merge.m2 > 0.0);
assert_rel_close(wide_merge.stddev_val(), 2.1177548319895424e300, 1e-14);
Ok(())
});
}

pub(crate) fn assert_rel_close(got: f64, want: f64, rel: f64) {
assert!(got.is_finite() && !got.is_nan());
if want == 0.0 {
assert!(got == 0.0);
} else {
assert!((got - want).abs() <= want.abs() * rel);
}
}

#[test]
fn bcsv_stats_scales_second_moment_without_overflow_or_underflow() {
rt::testing::check(|| {
// End-to-end rendered CSV outputs for issue #2686 and extreme f64 scales.
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n0\n1e155\n")?, "count,sum,min,max,mean,stddev\n2,1e155,0.0,1e155,5e154,5e154\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n0\n1e-200\n")?, "count,sum,min,max,mean,stddev\n2,1e-200,0.0,1e-200,5e-201,5e-201\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n0\n1e308\n")?, "count,sum,min,max,mean,stddev\n2,1e308,0.0,1e308,5e307,5e307\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n0\n1e-308\n")?, "count,sum,min,max,mean,stddev\n2,1e-308,0.0,1e-308,5e-309,5e-309\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\n1.5e308\n")?, "count,sum,min,max,mean,stddev\n2,inf,1e308,1.5e308,1.25e308,2.5e307\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n-1e308\n1e308\n")?, "count,sum,min,max,mean,stddev\n2,0.0,-1e308,1e308,0.0,1e308\n");
// Exact extreme endpoints, shifted huge cluster, and subnormal pairs.
let mut ext = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
ext.add_f64(-f64::MAX);
ext.add_f64(f64::MAX);
assert!(ext.mean_val() == 0.0);
assert!(ext.stddev_val() == f64::MAX);
let mut adj = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
let step_hi = f64::from_bits(0x7ca0_0000_0000_0000); // 2^971
adj.add_f64(1.0e308);
adj.add_f64(1.0e308 + step_hi);
assert_rel_close(adj.stddev_val(), step_hi * 0.5, 1e-15);
let subs: [(f64, f64); 4] = [(1e-320f64, 5e-321f64), (2e-320f64, 1e-320f64), (1e-323f64, 5e-324f64), (f64::from_bits(1), 0.0f64)];
for &pair in subs.iter() {
let mut sub = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
sub.add_f64(0.0);
sub.add_f64(pair.0);
assert!(sub.stddev_val() == pair.1);
}
// Chan merge across extreme scales, mixed scales, and large counts.
let mut z = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
z.add_f64(0.0);
let mut hi155 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
hi155.add_f64(1e155);
for _ in 0u64..17 {
let dz = z;
z.merge(dz);
let dh = hi155;
hi155.merge(dh);
}
let mut m155 = z;
m155.merge(hi155);
assert!(m155.stddev_val() == 5e154);
let mut pos_max = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
pos_max.add_f64(f64::MAX);
let mut neg_max = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
neg_max.add_f64(-f64::MAX);
for _ in 0u64..20 {
let dp = pos_max;
pos_max.merge(dp);
let dn = neg_max;
neg_max.merge(dn);
}
let mut m_max = neg_max;
m_max.merge(pos_max);
assert_rel_close(m_max.stddev_val(), f64::MAX, 1e-14);
let mut tiny_z = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
tiny_z.add_f64(0.0);
tiny_z.add_f64(0.0);
let mut tiny_v = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
tiny_v.add_f64(1e-200);
tiny_v.add_f64(1e-200);
let mut m_tiny = tiny_z;
m_tiny.merge(tiny_v);
assert!(m_tiny.stddev_val() == 5e-201);
// Equal-mean merge of already-scaled buckets.
let mut eq_a = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
eq_a.add_f64(0.0);
eq_a.add_f64(1e155);
let eq_b = eq_a;
eq_a.merge(eq_b);
assert!(eq_a.stddev_val() == 5e154);
// Merging opposite extremes discards the negligible tiny m2 without shift overflow.
let mut mix_lo = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
mix_lo.add_f64(0.0);
mix_lo.add_f64(1e-320);
let mut mix_hi = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
mix_hi.add_f64(0.0);
mix_hi.add_f64(1e308);
mix_lo.merge(mix_hi);
assert_rel_close(mix_lo.stddev_val(), 4.330127018922193e307, 1e-14);
// Parallel --jobs 2 end-to-end CSV exceeding 2 * 64 KiB stripe threshold.
{
let _layer_291 = rt::sys::SystemEnv::provide();
let _layer_292 = rt::sys::SystemFs::provide();
let _layer_293 = rt::sys::stdio::Capture::provide();
let _layer_294 = SystemJobs::provide();

let root = fresh_dir("bcsv_stats_scaled")?;
let end_288__ = 'defer_288: {
let p = rt::text(&[&root, &"/wide.csv"]);
let mut buf = Bytes::with_capacity(400000);
rt::push_bytes(&mut buf, "v\n".as_bytes());
for _ in 0u64..40000 {
rt::push_bytes(&mut buf, "0\n".as_bytes());
}
for _ in 0u64..40000 {
rt::push_bytes(&mut buf, "1e155\n".as_bytes());
}
match rt::sys::fs::write(&p, &buf) { Ok(v) => v, Err(e) => break 'defer_288 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("stats"), Str::lit("v"), p.clone()]), 0);
let par_out = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_288 Err(e.into()) };
let want_prefix = "count,sum,min,max,mean,stddev\n80000,4e159,0.0,1e155,5e154,";
assert!(par_out.starts_with(want_prefix));
let tail = &par_out[want_prefix.len()..par_out.len() - 1];
let Some(NumVal::Float(sd)) = parse_num_range(tail.as_bytes(), 0, tail.len() as u64) else {
assert!(false);
break 'defer_288 Ok(());
};
assert_rel_close(sd, 5e154, 1e-14);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_288__
}
});
}

#[test]
fn bcsv_stats_keeps_finite_sum_and_mean_after_intermediate_overflow() {
rt::testing::check(|| {
let want_pos = "count,sum,min,max,mean,stddev\n5,1.0,-1e308,1e308,0.2,";
assert!(run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\n1e308\n1\n-1e308\n-1e308\n")?.starts_with(want_pos));
assert!(run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\n-1e308\n1\n1e308\n-1e308\n")?.starts_with(want_pos));
assert!(run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\n1e308\n-1e308\n-1e308\n1\n")?.starts_with(want_pos));
assert!(run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\ninf\n1e308\n-inf\n1\nNaN\n-1e308\n-1e308\n")?.starts_with(want_pos));
let want_neg = "count,sum,min,max,mean,stddev\n5,-1.0,-1e308,1e308,-0.2,";
assert!(run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n-1e308\n-1e308\n-1\n1e308\n1e308\n")?.starts_with(want_neg));
// True overflowing sums report signed infinity while keeping finite means.
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e308\n1e308\n")?, "count,sum,min,max,mean,stddev\n2,inf,1e308,1e308,1e308,0.0\n");
assert_eq!(&*run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n-1e308\n-1e308\n")?, "count,sum,min,max,mean,stddev\n2,-inf,-1e308,-1e308,-1e308,0.0\n");
let mut max3 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for _ in 0u64..3 {
max3.add_f64(f64::MAX);
}
assert!(max3.total_sum().is_infinite() && max3.total_sum() > 0.0);
assert!(max3.mean_val() == f64::MAX);
// Explicit non-finite add_f64 inputs terminate without scaling forever and propagate.
let mut pos_inf = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in [1.0e308f64, 1.0e308f64, f64::INFINITY].iter() {
pos_inf.add_f64(x);
}
assert!(pos_inf.total_sum().is_infinite() && pos_inf.total_sum() > 0.0);
assert!(pos_inf.mean_val().is_infinite() && pos_inf.mean_val() > 0.0);
let mut neg_inf = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in [1.0e308f64, 1.0e308f64, f64::NEG_INFINITY].iter() {
neg_inf.add_f64(x);
}
assert!(neg_inf.total_sum().is_infinite() && neg_inf.total_sum() < 0.0);
assert!(neg_inf.mean_val().is_infinite() && neg_inf.mean_val() < 0.0);
let mut nan_m = pos_inf;
nan_m.add_f64(f64::NEG_INFINITY);
assert!(nan_m.total_sum().is_nan() && nan_m.mean_val().is_nan());
let mut nan_in = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in [1.0e308f64, 1.0e308f64, f64::NAN].iter() {
nan_in.add_f64(x);
}
assert!(nan_in.total_sum().is_nan() && nan_in.mean_val().is_nan());
// Merge across distinct sum_scale values (0, 1, and 2) in both directions.
let mut p2 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
p2.add_f64(1.0e308);
p2.add_f64(1.0e308);
let mut p4 = p2;
p4.merge(p2);
let mut n2 = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
n2.add_f64(-1.0e308);
n2.add_f64(-1.0e308);
let mut unit = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
unit.add_f64(1.0);
let mut lo_hi = unit;
lo_hi.merge(p4);
lo_hi.merge(n2);
lo_hi.merge(n2);
assert!(lo_hi.total_sum() == 1.0 && lo_hi.mean_val() == 1.0 / 9.0);
let mut hi_lo = p4;
hi_lo.merge(n2);
hi_lo.merge(unit);
hi_lo.merge(n2);
assert!(hi_lo.total_sum() == 1.0 && hi_lo.mean_val() == 1.0 / 9.0);
// Rescale before dividing in mean_val so tiny residual sums avoid premature underflow.
let mut sub_mean = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in [1.0e308f64, 1.0e308f64, 3e-323f64, -1.0e308f64, -1.0e308f64].iter() {
sub_mean.add_f64(x);
}
assert!(sub_mean.total_sum() == 3e-323 && sub_mean.mean_val() == 5e-324);
let p1023 = f64::from_bits(0x7fe0_0000_0000_0000);
let mut deep_mean = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for _ in 0u64..1024 {
deep_mean.add_f64(p1023);
}
deep_mean.add_f64(1e-304);
for _ in 0u64..1024 {
deep_mean.add_f64(-p1023);
}
assert!(deep_mean.total_sum() == 1e-304 && deep_mean.mean_val() == 1e-304 / 2049.0);
// Exact cancellation (including non-zero `sum == -sum_comp`) resets `sum_scale` so later
// subnormals survive `add_f64` and both `merge` orders.
let cancel_seqs: Vec<Vec<f64>> = vec![vec![1.0e308f64, 1.0e308f64, -1.0e308f64, -1.0e308f64], vec![1.0e308f64, 1.0e308f64, 1.0, -1.0e308f64, -1.0e308f64, -1.0], vec![1.0e308f64, 1.0e308f64, 1e-323, -1.0e308f64, -1.0e308f64, -1e-323]];
let mut tiny = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
tiny.add_f64(5e-324);
for seq in cancel_seqs.iter() {
let mut cancel = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in seq.iter() {
cancel.add_f64(x);
}
assert!(cancel.sum == 0.0 && cancel.sum_comp == 0.0 && cancel.sum_scale == 0);
let mut after_cancel = cancel;
after_cancel.add_f64(5e-324);
assert!(after_cancel.total_sum() == 5e-324);
let mut cancel_tiny = cancel;
cancel_tiny.merge(tiny);
let mut tiny_cancel = tiny;
tiny_cancel.merge(cancel);
assert!(cancel_tiny.total_sum() == 5e-324 && tiny_cancel.total_sum() == 5e-324);
}
// Parallel --jobs 2 end-to-end CSV exceeding IN_CHUNK + 2 * 64 KiB stripe threshold.
{
let _layer_307 = rt::sys::SystemEnv::provide();
let _layer_308 = rt::sys::SystemFs::provide();
let _layer_309 = rt::sys::stdio::Capture::provide();
let _layer_310 = SystemJobs::provide();

let root = fresh_dir("bcsv_stats_scaled_sum")?;
let end_304__ = 'defer_304: {
let p = rt::text(&[&root, &"/cancel.csv"]);
let mut body = Str::lit("v\n1e308\n1e308\n");
for _ in 0u64..60000 {
body.push_str("0\n");
}
body.push_str("1\n");
for _ in 0u64..60000 {
body.push_str("0\n");
}
body.push_str("-1e308\n-1e308\n");
match rt::sys::write_text(&p, &body) { Ok(v) => v, Err(e) => break 'defer_304 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--jobs"), Str::lit("2"), Str::lit("stats"), Str::lit("v"), p.clone()]), 0);
let par_out = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_304 Err(e.into()) };
assert!(par_out.starts_with("count,sum,min,max,mean,stddev\n120005,1.0,-1e308,1e308,"));
Ok(())
};
rt::sys::fs::remove_tree(&root).unwrap_or_else(|_| ());
end_304__
}
});
}

#[test]
fn bcsv_stats_renormalizes_cancelling_compensated_sum_before_dividing_mean() {
rt::testing::check(|| {
let want = "count,sum,min,max,mean,stddev\n5,2.0,-1e100,1e100,0.4,";
let out = run_stream_text(&vec![Str::lit("stats"), Str::lit("v")], b"v\n1e100\n1e16\n-1e100\n2\n-1e16\n")?;
assert!(out.starts_with(want));
// Same cancellation after intermediate overflow (sum_scale != 0).
let mut scaled = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
let vals = [1.0e308f64, 1.0e308f64, 1.0e16f64, -1.0e308f64, -1.0e308f64, 2.0f64, -1.0e16f64];
for &x in vals.iter() {
scaled.add_f64(x);
}
assert!(scaled.total_sum() == 2.0 && scaled.mean_val() == 2.0 / 7.0);
// Low-order bit in sum_comp survives division ((2^53 + 1) / 3), and cancellation yields 0.
let mut half_ulp = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in [9007199254740992.0f64, 1.0f64, 0.0f64].iter() {
half_ulp.add_f64(x);
}
assert!(half_ulp.mean_val() == 3002399751580331.0);
let mut zero = Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
for &x in [1.0e100f64, 1.0e16f64, -1.0e100f64, -1.0e16f64].iter() {
zero.add_f64(x);
}
assert!(zero.mean_val() == 0.0);
// Same-sign overflow skips renormalization; near-MAX opposite-sign avoids subtraction overflow.
let same_ovf = Moments { n: 2, sum: 1.0e308, sum_comp: 1.0e308, anchor: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
assert!(same_ovf.mean_val() == 1.0e308);
let p970 = f64::from_bits(0x7c90_0000_0000_0000);
let near_max = Moments { n: 2, sum: 3.0 * p970, sum_comp: -f64::MAX, anchor: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 };
assert!(near_max.mean_val() == (-f64::MAX + 3.0 * p970) * 0.5);
Ok(())
});
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZeroFileIdMode {
All,
FdOnly,
LstatOnly,
FollowOnly,
}

pub struct ZeroFileIdFs {
mode: ZeroFileIdMode,
}
impl ZeroFileIdFs {
pub fn provide(mode: ZeroFileIdMode) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { mode });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for ZeroFileIdFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
let st = rt::sys::fs::stat_fd(fd)?;
if matches!(self.mode, ZeroFileIdMode::All | ZeroFileIdMode::FdOnly) {
Ok(Stat { inode: 0, inode_hi: 0, ..st })
} else {
Ok(st)
}
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
/// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
/// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
/// fewer than `len` only at end of file. A failure leaves `into` as it was.
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
let st = rt::sys::fs::stat_os(path)?;
if matches!(self.mode, ZeroFileIdMode::All | ZeroFileIdMode::LstatOnly) {
Ok(Stat { inode: 0, inode_hi: 0, ..st })
} else {
Ok(st)
}
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
let st = rt::sys::fs::stat_follow_os(path)?;
if matches!(self.mode, ZeroFileIdMode::All | ZeroFileIdMode::FollowOnly) {
Ok(Stat { inode: 0, inode_hi: 0, ..st })
} else {
Ok(st)
}
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn bcsv_index_refuses_o_and_default_sidecar_paths_that_alias_the_input_csv() {
rt::testing::check(|| {
{
let _layer_322 = rt::sys::SystemEnv::provide();
let _layer_323 = rt::sys::SystemFs::provide();
let _layer_324 = rt::sys::stdio::Capture::provide();
let _layer_325 = SystemJobs::provide();

let root = fresh_dir("bcsv_index_same_file")?;
let end_314__ = 'defer_314: {
let src = rt::text(&[&root, &"/data.csv"]);
let body = "id,val\n1,alpha\n2,beta\n";
match rt::sys::fs::write(&src, &body.as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
let dot_alias = rt::text(&[&root, &"/./data.csv"]);
let hard = rt::text(&[&root, &"/hard.csv"]);
match rt::sys::fs::link_os(&rt::OsPath::from_str(&src), &rt::OsPath::from_str(&hard)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
let sym = rt::text(&[&root, &"/sym.csv"]);
let mut cases: Vec<(Str, Str)> = vec![(src.clone(), src.clone()), (dot_alias.clone(), src.clone()), (hard.clone(), src.clone())];
{
match rt::sys::fs::symlink(&src, &sym) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
cases.push((sym.clone(), src.clone()));
cases.push((src.clone(), sym.clone()));
cases.push((rt::text(&[&root, &"/./sym.csv"]), sym.clone()));
}
for (out_p, in_p) in cases.iter() {
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), rt::owned(&out_p), rt::owned(&in_p)]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).contains("same file as input"));
assert_eq!(&*(match rt::sys::fs::read_text(&src) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }), AsRef::<str>::as_ref(&body));
assert_eq!(&*(match rt::sys::fs::read_text(&hard) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }), AsRef::<str>::as_ref(&body));
{
assert!(matches!((match rt::sys::fs::stat_os(&rt::OsPath::from_str(&sym)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).kind, FileKind::Symlink));
}
}
// Default sidecar hard-linked to the input is also refused without overwriting either.
let sidecar = rt::text(&[&root, &"/data.csv.idx"]);
match rt::sys::fs::link_os(&rt::OsPath::from_str(&src), &rt::OsPath::from_str(&sidecar)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("index"), src.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).contains("same file as input"));
assert_eq!(&*(match rt::sys::fs::read_text(&src) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }), AsRef::<str>::as_ref(&body));
assert_eq!(&*(match rt::sys::fs::read_text(&sidecar) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }), AsRef::<str>::as_ref(&body));
match rt::sys::fs::remove(&sidecar) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
// Positive controls: distinct -o, overwriting an existing .idx, and replacing a dangling symlink.
let out_idx = rt::text(&[&root, &"/custom.idx"]);
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), out_idx.clone(), src.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), out_idx.clone(), src.clone()]), 0);
assert!((match rt::sys::fs::exists(&out_idx) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }));
{
let dangling = rt::text(&[&root, &"/dangling.idx"]);
match rt::sys::fs::symlink(&rt::text(&[&root, &"/missing.idx"]), &dangling) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), dangling.clone(), src.clone()]), 0);
assert!(matches!((match rt::sys::fs::stat_os(&rt::OsPath::from_str(&dangling)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).kind, FileKind::File));
}
// Missing file identity fails closed for existing outputs and live symlinks, while missing
// outputs (and a dangling symlink when the input is a regular file) still succeed.
for &mode in [ZeroFileIdMode::All, ZeroFileIdMode::FdOnly, ZeroFileIdMode::LstatOnly].iter() {
{
let _layer_317 = ZeroFileIdFs::provide(mode);

rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), dot_alias.clone(), src.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).contains("file identity unavailable"));
assert_eq!(&*(match rt::sys::fs::read_text(&src) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }), AsRef::<str>::as_ref(&body));
}
}
{
for &mode in [ZeroFileIdMode::All, ZeroFileIdMode::FdOnly, ZeroFileIdMode::FollowOnly].iter() {
{
let _layer_319 = ZeroFileIdFs::provide(mode);

rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), sym.clone(), src.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).contains("file identity unavailable"));
assert!(matches!((match rt::sys::fs::stat_os(&rt::OsPath::from_str(&sym)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).kind, FileKind::Symlink));
}
}
let dangling_zero = rt::text(&[&root, &"/dangling_zero.idx"]);
match rt::sys::fs::symlink(&rt::text(&[&root, &"/missing_zero.idx"]), &dangling_zero) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
{
let _layer_320 = ZeroFileIdFs::provide(ZeroFileIdMode::All);

rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), dangling_zero.clone(), sym.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).contains("file identity unavailable"));
assert!(matches!((match rt::sys::fs::stat_os(&rt::OsPath::from_str(&dangling_zero)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).kind, FileKind::Symlink));
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), dangling_zero.clone(), src.clone()]), 0);
assert!(matches!((match rt::sys::fs::stat_os(&rt::OsPath::from_str(&dangling_zero)) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).kind, FileKind::File));
}
}
let fresh_zero = rt::text(&[&root, &"/fresh_zero.idx"]);
{
let _layer_321 = ZeroFileIdFs::provide(ZeroFileIdMode::All);

assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), fresh_zero.clone(), src.clone()]), 0);
assert!((match rt::sys::fs::exists(&fresh_zero) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("index"), Str::lit("-o"), fresh_zero.clone(), src.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }).contains("file identity unavailable"));
}
assert_eq!(&*(match rt::sys::fs::read_text(&src) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) }), AsRef::<str>::as_ref(&body));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_314__
}
});
}

#[test]
fn select_quotes_leading_utf_8_bom_in_first_output_field_so_downstream_keeps_it() {
rt::testing::check(|| {
let bom_col2: &[u8] = b"a,\xef\xbb\xbfb\n1,\xef\xbb\xbf2\n";
let out = run_stream_text(&vec![Str::lit("select"), Str::lit("2"), Str::lit("-")], bom_col2)?;
assert_eq!(&*out, &*bytes_to_str(b"\"\xef\xbb\xbfb\"\n\xef\xbb\xbf2\n")?);
// Round-trip through a second default-BOM select preserves the header and row bytes.
let rt = run_stream_text(&vec![Str::lit("select"), Str::lit("1"), Str::lit("-")], out.as_bytes())?;
assert_eq!(&*rt, &*out);
// Reordered and repeated projections quote only output column 0 of the first row.
let reord = run_stream_text(&vec![Str::lit("select"), Str::lit("2,1"), Str::lit("-")], b"a,\xef\xbb\xbfb\n1,2\n")?;
assert_eq!(&*reord, &*bytes_to_str(b"\"\xef\xbb\xbfb\",a\n2,1\n")?);
let rep = run_stream_text(&vec![Str::lit("select"), Str::lit("2,2"), Str::lit("-")], b"a,\xef\xbb\xbfb\n")?;
assert_eq!(&*rep, &*bytes_to_str(b"\"\xef\xbb\xbfb\",\xef\xbb\xbfb\n")?);
// --no-headers, originally quoted column 1, double BOM, escaped quote, and custom quote.
let nohdr = run_stream_text(&vec![Str::lit("--no-headers"), Str::lit("select"), Str::lit("2"), Str::lit("-")], b"a,\xef\xbb\xbfx\n")?;
assert_eq!(&*nohdr, &*bytes_to_str(b"\"\xef\xbb\xbfx\"\n")?);
let quoted = run_stream_text(&vec![Str::lit("select"), Str::lit("1,2"), Str::lit("-")], b"\"\xef\xbb\xbfa\",b\n1,2\n")?;
assert_eq!(&*quoted, &*bytes_to_str(b"\"\xef\xbb\xbfa\",b\n1,2\n")?);
let dbl = run_stream_text(&vec![Str::lit("select"), Str::lit("1"), Str::lit("-")], b"\xef\xbb\xbf\xef\xbb\xbfa,b\n")?;
assert_eq!(&*dbl, &*bytes_to_str(b"\"\xef\xbb\xbfa\"\n")?);
let esc = run_stream_text(&vec![Str::lit("select"), Str::lit("2"), Str::lit("-")], b"a,\"\xef\xbb\xbf\"\"x\"\n")?;
assert_eq!(&*esc, &*bytes_to_str(b"\"\xef\xbb\xbf\"\"x\"\n")?);
let bare = run_stream_text(&vec![Str::lit("select"), Str::lit("2"), Str::lit("-")], b"a,\xef\xbb\xbf\"x\n")?;
assert_eq!(&*bare, &*bytes_to_str(b"\"\xef\xbb\xbf\"\"x\"\n")?);
let sq = run_stream_text(&vec![Str::lit("-q"), Str::lit("'"), Str::lit("select"), Str::lit("2"), Str::lit("-")], b"a,\xef\xbb\xbfb\n")?;
assert_eq!(&*sq, &*bytes_to_str(b"'\xef\xbb\xbfb'\n")?);
let chunked = run_stream_chunked(&vec![Str::lit("select"), Str::lit("2"), Str::lit("-")], bom_col2, 1)?;
assert_eq!(&*chunked, &*out);
// --keep-bom keeps a raw byte-0 file BOM, while still quoting promoted/quoted/commented BOMs.
let raw_bom: &[u8] = b"\xef\xbb\xbfa,b\n1,2\n";
let kept = run_stream_text(&vec![Str::lit("--keep-bom"), Str::lit("select"), Str::lit("1,2"), Str::lit("-")], raw_bom)?;
assert_eq!(&*kept, &*bytes_to_str(raw_bom)?);
assert_eq!(&*run_stream_text(&vec![Str::lit("select"), Str::lit("a"), Str::lit("-")], kept.as_bytes())?, "a\n1\n");
let kept_nh = run_stream_text(&vec![Str::lit("--keep-bom"), Str::lit("--no-headers"), Str::lit("select"), Str::lit("1,2"), Str::lit("-")], raw_bom)?;
assert_eq!(&*kept_nh, &*kept);
let prom_in: &[u8] = b"a,\xef\xbb\xbfb\n1,2\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("--keep-bom"), Str::lit("select"), Str::lit("2,1"), Str::lit("-")], prom_in)?, &*reord);
let q_in: &[u8] = b"\"\xef\xbb\xbfa\",b\n1,2\n";
assert_eq!(&*run_stream_text(&vec![Str::lit("--keep-bom"), Str::lit("select"), Str::lit("1,2"), Str::lit("-")], q_in)?, &*quoted);
let after_cmt: &[u8] = b"# c\n\xef\xbb\xbfa,b\n1,2\n";
let kept_c = run_stream_text(&vec![Str::lit("--keep-bom"), Str::lit("--comment"), Str::lit("#"), Str::lit("select"), Str::lit("1,2"), Str::lit("-")], after_cmt)?;
assert_eq!(&*kept_c, &*quoted);
Ok(())
});
}

#[test]
fn filter_preserves_exact_unsigned_64_bit_integer_ordering() {
rt::testing::check(|| {
let mut csv_in = Str::lit("id\n9223372036854775807\n9223372036854775808\n9223372036854775809\n");
csv_in.push_str("18446744073709551614\n18446744073709551615\n18446744073709551616\n");
let gt = run_stream_text(&vec![Str::lit("filter"), Str::lit("id"), Str::lit(">"), Str::lit("18446744073709551614"), Str::lit("-")], csv_in.as_bytes())?;
assert_eq!(&*gt, "id\n18446744073709551615\n18446744073709551616\n");
let lt = run_stream_text(&vec![Str::lit("filter"), Str::lit("id"), Str::lit("<"), Str::lit("18446744073709551615"), Str::lit("-")], csv_in.as_bytes())?;
let mut want_lt = Str::lit("id\n9223372036854775807\n9223372036854775808\n");
want_lt.push_str("9223372036854775809\n18446744073709551614\n");
assert_eq!(&*lt, &*want_lt);
let ge = run_stream_text(&vec![Str::lit("filter"), Str::lit("id"), Str::lit(">="), Str::lit("9223372036854775809"), Str::lit("-")], csv_in.as_bytes())?;
let mut want_ge = Str::lit("id\n9223372036854775809\n18446744073709551614\n");
want_ge.push_str("18446744073709551615\n18446744073709551616\n");
assert_eq!(&*ge, &*want_ge);
let le_max = run_stream_text(&vec![Str::lit("filter"), Str::lit("id"), Str::lit("<="), Str::lit("18446744073709551615"), Str::lit("-")], csv_in.as_bytes())?;
let mut want_le = want_lt.clone();
want_le.push_str("18446744073709551615\n");
assert_eq!(&*le_max, &*want_le);
// Leading '+', leading zeros, quoted cells, and chunked streaming.
let q_in = "id\n\"+18446744073709551614\"\n\"0018446744073709551615\"\n";
let q_gt = run_stream_chunked(&vec![Str::lit("filter"), Str::lit("id"), Str::lit(">"), Str::lit("18446744073709551614"), Str::lit("-")], q_in.as_bytes(), 3)?;
assert_eq!(&*q_gt, "id\n0018446744073709551615\n");
// Plain fast path (>= 128 B body) compares short scientific-notation floats exactly vs u64.
let mut big = Str::lit("id,pad\n");
for _ in 0u64..8 {
big.push_str("1e19,xxxxxxxxxxxxxxxx\n");
}
big.push_str("10000000000000000001,ok\n");
let sci_ge = run_stream_text(&vec![Str::lit("filter"), Str::lit("id"), Str::lit(">="), Str::lit("10000000000000000001"), Str::lit("-")], big.as_bytes())?;
assert_eq!(&*sci_ge, "id,pad\n10000000000000000001,ok\n");
let sci_gt = run_stream_text(&vec![Str::lit("filter"), Str::lit("id"), Str::lit(">"), Str::lit("1e19"), Str::lit("-")], big.as_bytes())?;
assert_eq!(&*sci_gt, "id,pad\n10000000000000000001,ok\n");
// num_of_str, parse_f64_slow, and cmp_num across the full u64/i64/f64 range.
assert!(matches!(num_of_str("9223372036854775807"), Some(NumVal::Int(_))));
let Some(NumVal::Uint(u_lo)) = num_of_str("9223372036854775808") else {
assert!(false);
return Ok(());
};
assert_eq!(u_lo, 9223372036854775808);
let Some(NumVal::Uint(u_plus)) = num_of_str("+18446744073709551615") else {
assert!(false);
return Ok(());
};
assert_eq!(u_plus, u64::MAX);
let Some(NumVal::Uint(u_pad)) = num_of_str("00018446744073709551615") else {
assert!(false);
return Ok(());
};
assert_eq!(u_pad, u64::MAX);
assert!(matches!(num_of_str("18446744073709551616"), Some(NumVal::Float(_))));
assert!(matches!(num_of_str("-9223372036854775809"), Some(NumVal::Float(_))));
assert!(matches!(num_of_str("1234567890123456789+1"), None));
let max_s = "18446744073709551615";
assert!(parse_f64_slow(max_s.as_bytes(), 0, max_s.len() as u64) == 18446744073709551616.0);
assert_eq!(cmp_num(NumVal::Uint(0), NumVal::Int(-1)), 1);
assert_eq!(cmp_num(NumVal::Uint(0), NumVal::Int(0)), 0);
assert_eq!(cmp_num(NumVal::Uint(0), NumVal::Int(1)), -1);
assert_eq!(cmp_num(NumVal::Int(-1), NumVal::Uint(0)), -1);
assert_eq!(cmp_num(NumVal::Uint(0), NumVal::Float(-0.0)), 0);
assert_eq!(cmp_num(NumVal::Uint(0), NumVal::Float(-0.5)), 1);
assert_eq!(cmp_num(NumVal::Uint(5), NumVal::Float(5.5)), -1);
assert_eq!(cmp_num(NumVal::Uint(5), NumVal::Float(5.0)), 0);
assert_eq!(cmp_num(NumVal::Uint(u64::MAX), NumVal::Float(18446744073709549568.0)), 1);
assert_eq!(cmp_num(NumVal::Float(18446744073709549568.0), NumVal::Uint(18446744073709549568)), 0);
assert_eq!(cmp_num(NumVal::Uint(u64::MAX), NumVal::Float(18446744073709551616.0)), -1);
assert_eq!(cmp_num(NumVal::Uint(u64::MAX), NumVal::Float(f64::INFINITY)), -1);
assert_eq!(cmp_num(NumVal::Uint(0), NumVal::Float(f64::NEG_INFINITY)), 1);
Ok(())
});
}
