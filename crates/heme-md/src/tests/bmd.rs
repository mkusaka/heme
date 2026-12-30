//! `apps/bmd/bmd_tests.blood`.
use crate::*;

pub(crate) fn word(s: &str) -> Bytes {
heme_cli::raw_arg(s, &[])
}

pub(crate) fn encode_words(words: &Vec<Str>) -> Vec<Bytes> {
words.iter().map(|w| word(w)).collect::<Vec<_>>()
}

pub(crate) fn render_args(raw: &[Bytes]) -> Result<Args, heme_cli::Usage> {
let Action::Render(args) = parse_raw_words(raw)? else {
return Err(heme_cli::refuse(Str::lit("expected a render action")));
};
Ok(args)
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Args, heme_cli::Usage> {
let raw = encode_words(words);
render_args(&raw)
}

pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
let raw = encode_words(words);
exec_raw_words(&raw)
}

pub(crate) fn set_tmp_env(dir: &str) {
rt::sys::env::Test::set("TMPDIR", &rt::owned(&dir));
rt::sys::env::Test::set("TEMP", &rt::owned(&dir));
rt::sys::env::Test::set("TMP", dir);
}

pub(crate) fn make_bytes(xs: &[u8]) -> Bytes {
let mut b = Bytes::with_capacity(xs.len());
rt::push_bytes(&mut b, xs);
b
}

pub(crate) fn raw_error(raw: &[Bytes]) -> Result<heme_cli::ParseError, heme_cli::Usage> {
match 'try_1: {
let _ = match parse_raw_words(raw) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(())
} { Ok(()) => {}, Err(heme_cli::Usage { kind, .. }) => {
if let heme_cli::UsageKind::Error(err) = &kind {
return Ok(err.clone());
}
}, };
Err(heme_cli::refuse(Str::lit("expected an argument error")))
}

pub(crate) fn parse_error(words: &Vec<Str>) -> Result<heme_cli::ParseError, heme_cli::Usage> {
let raw = encode_words(words);
raw_error(&raw)
}

#[test]
fn bmd_defaults_to_ansi_at_width_80_reading_stdin() {
rt::testing::check(|| {
let a = parse_words(&Vec::new())?;
assert!(matches!(a.output, Output::Ansi));
assert!(a.flavor == heme_md_lib::Flavor::Document);
assert_eq!(a.width, 80);
assert!(!a.unsafe_html);
assert!(matches!(a.file, None));
Ok(())
});
}

#[test]
fn the_last_output_and_dialect_flags_win_independently() {
rt::testing::check(|| {
let a = parse_words(&vec![Str::lit("--ansi"), Str::lit("--html"), Str::lit("--unsafe-html"), Str::lit("--width"), Str::lit("60"), Str::lit("doc.md")])?;
assert!(matches!(a.output, Output::Html));
assert!(a.unsafe_html);
assert_eq!(a.width, 60);
assert!(matches!(&a.file, Some(p) if p.eq_bytes(b"doc.md")));
let b = parse_words(&vec![Str::lit("--html"), Str::lit("--ansi"), Str::lit("--commonmark"), Str::lit("--gfm")])?;
assert!(matches!(b.output, Output::Ansi));
assert!(b.flavor == heme_md_lib::Flavor::Gfm);
let c = parse_words(&vec![Str::lit("--gfm"), Str::lit("--commonmark")])?;
assert!(c.flavor == heme_md_lib::Flavor::CommonMark);
assert!(matches!(c.output, Output::Html));
assert!(!c.unsafe_html);
Ok(())
});
}

#[test]
fn a_bare_dash_reads_stdin_and_double_dash_makes_every_file_literal() {
rt::testing::check(|| {
assert!(matches!(parse_words(&vec![Str::lit("-")])?.file, None));
for &name in ["-", "-notes.md", "-h", "-V", "--width=10"].iter() {
let a = render_args(&[word("--"), word(name)])?;
assert!(matches!(&a.file, Some(p) if p.eq_bytes(name.as_bytes())));
assert_eq!(a.width, 80);
}
assert!(matches!(parse_error(&vec![Str::lit("-"), Str::lit("other.md")])?, heme_cli::ParseError::UnexpectedArgument { .. }));
assert!(matches!(parse_error(&vec![Str::lit("other.md"), Str::lit("-")])?, heme_cli::ParseError::UnexpectedArgument { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--bogus")])?, heme_cli::ParseError::UnknownFlag { .. }));
Ok(())
});
}

#[test]
fn every_width_must_be_a_positive_decimal_and_the_last_wins() {
rt::testing::check(|| {
assert_eq!(parse_words(&vec![Str::lit("--width"), Str::lit("10"), Str::lit("--width=20")])?.width, 20);
assert_eq!(parse_words(&vec![Str::lit("--width=20"), Str::lit("--width"), Str::lit("010")])?.width, 10);
assert_eq!(parse_words(&vec![Str::lit("--width"), Str::lit("18446744073709551615")])?.width, u64::MAX);
assert!(matches!(parse_error(&vec![Str::lit("--width"), Str::lit("0")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width"), Str::lit("0"), Str::lit("--width=20")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width"), Str::lit("20"), Str::lit("--width=0")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width"), Str::lit("-")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width"), Str::lit("nope")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width=")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width=12px")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width=+10")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width=18446744073709551616")])?, heme_cli::ParseError::InvalidValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width")])?, heme_cli::ParseError::MissingValue { .. }));
assert!(matches!(parse_error(&vec![Str::lit("--width=20"), Str::lit("--width")])?, heme_cli::ParseError::MissingValue { .. }));
Ok(())
});
}

#[test]
fn help_version_and_completions_print_their_own_pages_before_width_validation() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::fs::Empty::provide();
let _layer_4 = rt::sys::env::Test::provide();
let _layer_5 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text("unread");
assert_eq!(exec_words(&vec![Str::lit("--help"), Str::lit("--width"), Str::lit("0")]), 0);
let help = rt::sys::stdio::Capture::stdout_text()?;
assert!(help.contains("--width"));
assert!(help.contains("--commonmark"));
assert!(help.contains("--unsafe-html"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--version"), Str::lit("--width"), Str::lit("0")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&"hmd ", &VERSION_TRIPLE, &"\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--completions"), Str::lit("bash")]), 0);
let script = rt::sys::stdio::Capture::stdout_text()?;
assert!(script.starts_with("# bash completion for hmd"));
assert!(script.contains("--width"));
assert_eq!(rt::sys::stdio::Capture::stdin_left(), 6);
}
assert!(matches!(parse_error(&vec![Str::lit("--version"), Str::lit("--width")])?, heme_cli::ParseError::MissingValue { .. }));
Ok(())
});
}

#[test]
fn parse_raw_words_keeps_non_utf_8_paths_and_diagnoses_non_utf_8_widths() {
rt::testing::check(|| {
let invalid = heme_cli::raw_arg("", &[0xff]);
assert!(matches!(raw_error(&[word("--width"), invalid, word("--width=20")])?, heme_cli::ParseError::InvalidValue { raw, .. } if raw == "\\xff"));
assert!(matches!(raw_error(&[heme_cli::raw_arg("--width=12", &[0xff])])?, heme_cli::ParseError::InvalidValue { raw, .. } if raw == "12\\xff"));
let file = heme_cli::raw_arg("x", &[0xff, b'.', b'm', b'd']);
let a = render_args(&[word("--width"), word("120"), rt::clone_vec(&file)])?;
assert_eq!(a.width, 120);
assert!(matches!(&a.file, Some(p) if p.eq_bytes(&file)));
let dash = heme_cli::raw_arg("-", &[0xfe]);
let literal = render_args(&[word("--"), rt::clone_vec(&dash)])?;
assert!(matches!(&literal.file, Some(p) if p.eq_bytes(&dash)));
{
let _layer_6 = rt::sys::fs::Empty::provide();
let _layer_7 = rt::sys::env::Test::provide();
let _layer_8 = rt::sys::stdio::Capture::provide();

assert_eq!(exec_raw_words(&[heme_cli::raw_arg("--", &[0xff])]), 2);
heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 1);
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw_words(&[word("--width"), heme_cli::raw_arg("", &[0xff])]), 2);
let msg = rt::sys::stdio::Capture::stderr_text()?;
assert!(msg.contains("--width"));
assert!(msg.contains("\\xff"));
assert!(!msg.contains("\u{fffd}"));
Ok(())
}
});
}

#[test]
fn non_utf_8_files_never_alias_a_replacement_character_sibling() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_9 = rt::sys::SystemFs::provide();
let _layer_10 = rt::sys::SystemEnv::provide();
let _layer_11 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bmd-raw")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir = td.path();
let file = heme_cli::raw_arg(&rt::text(&[&dir, &"/input-"]), &[0xff]);
let doc = "# Raw heading\n\nA paragraph that wraps well beyond twenty cells.\n";
heme_cli::seed_sibling(&file, doc.as_bytes(), &rt::text(&[&dir, &"/input-\u{fffd}"]), b"decoy\n")?;
let path = rt::OsPath::from_bytes(&file);
assert_eq!(exec_raw_words(&[word("--width=40"), word("--width"), word("20"), rt::clone_vec(&file)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*heme_md_lib::to_ansi(doc, 20));
rt::sys::fs::remove_os(&path)?;
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_raw_words(&[word("--html"), file]), 2);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("input-\\xff"));
Ok(())
}
});
}

#[test]
fn exec_words_exits_0_on_valid_files_stdin_help_version_epipe_and_2_on_missing_file_bad_utf_8_or_disk_full() {
rt::testing::check(|| {
{
let _layer_12 = rt::sys::SystemFs::provide();
let _layer_13 = rt::sys::SystemEnv::provide();
let _layer_14 = rt::sys::stdio::Null::provide();

let td = rt::TempDir::with_prefix("bmd-exec")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = td.path();
let doc = rt::text(&[&root, &"/-note.md"]);
rt::sys::write_text(&doc, "# Hello\n")?;
assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--html"), Str::lit("-")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--html"), Str::lit("--"), doc]), 0);
assert_eq!(exec_words(&vec![rt::text(&[&root, &"/missing.md"])]), 2);
assert_eq!(exec_words(&vec![Str::new()]), 2);
assert_eq!(exec_words(&vec![Str::lit("--width"), Str::lit("0")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--bogus")]), 2);
}
{
let _layer_15 = rt::sys::fs::Empty::provide();
let _layer_16 = rt::sys::env::Test::provide();
let _layer_17 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed(&[0xff]);
assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
}
{
let _layer_18 = rt::sys::fs::Empty::provide();
let _layer_19 = rt::sys::env::Test::provide();
let _layer_20 = StdinEpipeStdio::provide();

assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
}
{
let _layer_21 = rt::sys::fs::Empty::provide();
let _layer_22 = rt::sys::env::Test::provide();
let _layer_23 = rt::sys::stdio::BrokenPipe::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--html"), Str::lit("-")]), 0);
}
{
let _layer_24 = rt::sys::fs::Empty::provide();
let _layer_25 = rt::sys::env::Test::provide();
let _layer_26 = rt::sys::stdio::Full::provide();

assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
Ok(())
}
});
}

#[test]
fn chunk_end_delegates_to_std_bytes_utf8_safe_prefix_len_across_valid_and_invalid_tails() {
rt::testing::check(|| {
assert_eq!(chunk_end(&make_bytes(&[]), 0), 0);
assert_eq!(chunk_end(&make_bytes(&[]), 1), 0);
assert_eq!(chunk_end(&make_bytes(&[b'a', b'b']), 2), 2);
// Complete 2-, 3-, and 4-byte scalars.
assert_eq!(chunk_end(&make_bytes(&[0xc3, 0xa9]), 2), 2);
assert_eq!(chunk_end(&make_bytes(&[0xe2, 0x9c, 0x93]), 3), 3);
assert_eq!(chunk_end(&make_bytes(&[0xf0, 0x9f, 0x8c, 0xbf]), 4), 4);
// Incomplete valid prefixes held back while bytes_read > 0, flushed at EOF.
assert_eq!(chunk_end(&make_bytes(&[b'a', 0xc3]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[b'a', 0xc3]), 0), 2);
assert_eq!(chunk_end(&make_bytes(&[0xe2, 0x9c]), 2), 0);
assert_eq!(chunk_end(&make_bytes(&[0xe2, 0x9c]), 0), 2);
assert_eq!(chunk_end(&make_bytes(&[b'x', 0xf0]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[b'x', 0xf0, 0x9f]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[b'x', 0xf0, 0x9f, 0x8c]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[b'x', 0xf0, 0x9f, 0x8c]), 0), 4);
// Invalid leads, lone continuations, overlongs, surrogates, and > U+10FFFF release immediately.
assert_eq!(chunk_end(&make_bytes(&[0x80]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[0xc0]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[0xc1]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[0xf5]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[0xff]), 1), 1);
assert_eq!(chunk_end(&make_bytes(&[0xe0, 0x9f]), 2), 2);
assert_eq!(chunk_end(&make_bytes(&[0xed, 0xa0]), 2), 2);
assert_eq!(chunk_end(&make_bytes(&[0xf4, 0x90]), 2), 2);
Ok(())
});
}

pub(crate) fn render_chunked(doc: &str, words: &Vec<Str>) -> Result<Str, rt::OneOf4<ClosedOutput, IoError, Malformed, heme_cli::Usage>> {
{
let _layer_28 = rt::sys::stdio::Capture::provide();

let mut r = renderer(&parse_words(words).map_err(rt::OneOf4::D)?);
let mut out: Vec<u8> = Vec::with_capacity(256);
let mut raw = Bytes::new();
let bytes = doc.as_bytes();
let mut at: u64 = 0;
while at < bytes.len() as u64 {
let end = if at + 16 < bytes.len() as u64 {
at + 16
} else {
bytes.len() as u64
};
rt::push_bytes(&mut raw, &bytes[at as usize..end as usize]);
let accepted = chunk_end(&raw, end - at);
accept_chunk(&mut r, &mut raw, accepted, &mut out).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf4::A(e), rt::OneOf3::B(e) => rt::OneOf4::B(e), rt::OneOf3::C(e) => rt::OneOf4::C(e) })?;
at = end;
}
let last = chunk_end(&raw, 0);
accept_chunk(&mut r, &mut raw, last, &mut out).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf4::A(e), rt::OneOf3::B(e) => rt::OneOf4::B(e), rt::OneOf3::C(e) => rt::OneOf4::C(e) })?;
finish(&mut r, &mut out).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::B(e) })?;
Ok(rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf4::C)?)
}
}

#[test]
fn stdout_receives_complete_blocks_before_a_later_malformed_stdin_chunk() {
rt::testing::check(|| {
{
let _layer_29 = rt::sys::fs::Empty::provide();
let _layer_30 = rt::sys::env::Test::provide();
let _layer_31 = rt::sys::stdio::Capture::provide();

let start = "# Ready\n\n";
let padding = rt::text::repeat("\n", rt::sys::READ_SPARE - start.len() as u64);
rt::sys::stdio::Capture::feed_text(&rt::text(&[&start, &padding]));
rt::sys::stdio::Capture::feed(&[0xff]);
assert_eq!(exec_words(&vec![Str::lit("--html")]), 2);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "<h1 id=\"ready\">Ready</h1>\n");
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("not UTF-8"));
Ok(())
}
});
}

#[test]
fn streamed_bytes_match_whole_document_md_rendering_across_tricky_block_boundaries() {
rt::testing::check(|| {
let cases: Vec<Str> = vec![Str::lit("# Title\n\nParagraph with **bold** and `code`.\n\n## Two\n\n- a\n- b\n\n- loose 1\n\n- loose 2\n\n> quote\n\n>\n\n# After empty quote\n\n| A | B |\n| --- | ---: |\n| 1 | 2 |\n\n```rust\n# not a heading\n\nlet x = 1\n```\n\n~~~\n\n# also not a heading\n~~~\n\n````\n```\n\n# inside 4-tick\n````\n\nSetext\n======\n\n---\n\n<b>raw</b> & caf\u{e9}\n"), Str::lit("123456789012345🌿 split scalar and unterminated tail"), Str::lit("# CRLF\r\n\r\nBody one.\r\n\r\n```\r\n# fenced\r\n\r\nline\r\n```\r\n\r\n# Tail\r\n"), Str::lit("# Lone CR\r\rParagraph\r\r# End\r"), Str::lit("- item\n  ```\n  indented unclosed\n\n```\n# inside top fence\n```\n\n# After\n"), Str::lit("```info`tick\nnot a fence\n\n# Real heading\n"), Str::lit("   \n\n# Only after blanks\n\n   \n"), Str::lit("1. first\n\n2. second\n\nParagraph after ordered list.\n"), Str::lit("# Dup\n\nParagraph one spanning past sixteen bytes.\n\n# Dup\n\n# Dup 1\n\n# Dup\n")];
for doc in cases.iter() {
assert_eq!(&*render_chunked(doc, &vec![Str::lit("--html")])?, &*heme_md_lib::to_html_with(doc, heme_md_lib::Options { unsafe_html: false, heading_ids: true, flavor: heme_md_lib::Flavor::Document }));
assert_eq!(&*render_chunked(doc, &vec![Str::lit("--html"), Str::lit("--unsafe-html")])?, &*heme_md_lib::to_html_with(doc, heme_md_lib::Options { unsafe_html: true, heading_ids: true, flavor: heme_md_lib::Flavor::Document }));
assert_eq!(&*render_chunked(doc, &vec![Str::lit("--width=40")])?, &*heme_md_lib::to_ansi(doc, 40));
}
Ok(())
});
}

pub struct StdinEpipeStdio;
impl StdinEpipeStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for StdinEpipeStdio {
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
fn commonmark_escapes_raw_html_and_leaves_gfm_strikethrough_literal() {
rt::testing::check(|| {
{
let _layer_33 = rt::sys::fs::Empty::provide();
let _layer_34 = rt::sys::env::Test::provide();
let _layer_35 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text("# One\n\n~~Hi~~\n\n<script>alert(1)</script>\n");
assert_eq!(exec_words(&vec![Str::lit("--commonmark")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "<h1>One</h1>\n<p>~~Hi~~</p>\n<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n");
Ok(())
}
});
}

#[test]
fn file_rendering_and_directory_missing_and_bad_utf_8_errors_route_through_memfs() {
rt::testing::check(|| {
{
let _layer_36 = rt::sys::MemFs::provide();
let _layer_37 = rt::sys::env::Test::provide();
let _layer_38 = rt::sys::stdio::Capture::provide();

rt::sys::fs::create_dir("/docs")?;
rt::sys::write_text("/docs/hi.md", "# Caf\u{e9} 🌿\n")?;
rt::sys::fs::write("/docs/bad.md", &vec![0xff, b'\n'])?;
assert_eq!(exec_words(&vec![Str::lit("--html"), Str::lit("/docs/hi.md")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*heme_md_lib::to_html_with("# Caf\u{e9} 🌿\n", heme_md_lib::Options { unsafe_html: false, heading_ids: true, flavor: heme_md_lib::Flavor::Document }));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("/docs/missing.md")]), 2);
let miss = rt::sys::stdio::Capture::stderr_text()?;
assert!(miss.contains("hmd:") && miss.contains("/docs/missing.md"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("/docs")]), 2);
let is_dir = rt::sys::stdio::Capture::stderr_text()?;
assert!(is_dir.contains("hmd:") && is_dir.contains("/docs"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("/docs/bad.md")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("not UTF-8"));
Ok(())
}
});
}

#[test]
fn file_replay_resolves_late_definitions_across_a_split_utf_8_scalar() {
rt::testing::check(|| {
{
let _layer_39 = rt::sys::SystemFs::provide();
let _layer_40 = rt::sys::SystemEnv::provide();
let _layer_41 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bmd-replay")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = td.path();
let path = rt::text(&[&root, &"/replay.md"]);
// Cross the deferral threshold before the split scalar, so the
// bookmark starts at a nonzero byte offset with one byte held back.
let rules = rt::text::repeat("---\n", 2048);
let prefix = rt::text(&[&"[a]\n\n", &rules]);
let padding = rt::text::repeat("x", READ_CHUNK - prefix.len() as u64 - 1);
rt::sys::write_text(&path, &rt::text(&[&prefix, &padding, &"🌿\r\n\r\n[a]: /path\r\n"]))?;
assert_eq!(exec_words(&vec![Str::lit("--commonmark"), path]), 0);
let html = rt::text::repeat("<hr />\n", 2048);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&"<p><a href=\"/path\">a</a></p>\n", &html, &"<p>", &padding, &"🌿</p>\n"]));
Ok(())
}
});
}

pub(crate) fn deferred_gfm_doc() -> Str {
let start = "# Ready\n\n| [early] | right |\n| --- | ---: |\n| ü | ✓ |\n\n";
let rules = rt::text::repeat("---\n", 20000);
rt::text(&[&start, &rules, &"\n[early]: /last"])
}

#[test]
fn stdin_replay_includes_a_pending_table_and_the_final_unterminated_definition() {
rt::testing::check(|| {
{
let _layer_42 = rt::sys::MemFs::provide();
let _layer_43 = rt::sys::env::Test::provide();
let _layer_44 = rt::sys::stdio::Capture::provide();

rt::sys::fs::create_dir("/scratch")?;
set_tmp_env("/scratch");
let doc = deferred_gfm_doc();
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 0);
let rendered = rt::sys::stdio::Capture::stdout_text()?;
assert!(rendered.contains("<th><a href=\"/last\">early</a></th>"));
assert_eq!(&*rendered, &*heme_md_lib::to_html_with(&doc, heme_md_lib::Options::gfm()));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 0);
Ok(())
}
});
}

#[test]
fn stdin_spool_creation_failure_exits_2_with_an_error_instead_of_swallowing_it() {
rt::testing::check(|| {
let doc = deferred_gfm_doc();
// Read-only std.sys.Fs.Empty rejects spool directory creation with Denied.
{
let _layer_45 = rt::sys::fs::Empty::provide();
let _layer_46 = rt::sys::env::Test::provide();
let _layer_47 = rt::sys::stdio::Capture::provide();

set_tmp_env("/tmp");
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 2);
let err = rt::sys::stdio::Capture::stderr_text()?;
assert!(err.contains("hmd:") && err.contains("/tmp"));
}
// Missing TMPDIR fails with NotFound naming the temp path.
{
let _layer_48 = rt::sys::MemFs::provide();
let _layer_49 = rt::sys::env::Test::provide();
let _layer_50 = rt::sys::stdio::Capture::provide();

set_tmp_env("/no-such-tmp");
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 2);
let err = rt::sys::stdio::Capture::stderr_text()?;
assert!(err.contains("hmd:") && err.contains("/no-such-tmp"));
}
// Regular file at TMPDIR fails with NotDir naming the temp path.
{
let _layer_51 = rt::sys::MemFs::provide();
let _layer_52 = rt::sys::env::Test::provide();
let _layer_53 = rt::sys::stdio::Capture::provide();

rt::sys::write_text("/not-a-dir", "x")?;
set_tmp_env("/not-a-dir");
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 2);
let err = rt::sys::stdio::Capture::stderr_text()?;
assert!(err.contains("hmd:") && err.contains("/not-a-dir"));
Ok(())
}
});
}

#[test]
fn stdin_spool_retries_an_existing_collision_and_cleans_up_its_temp_directory() {
rt::testing::check(|| {
{
let _layer_56 = rt::sys::MemFs::provide();
let _layer_57 = rt::sys::env::Test::provide();
let _layer_58 = rt::sys::stdio::Capture::provide();

rt::sys::fs::create_dir("/scratch")?;
set_tmp_env("/scratch");
let taken = rt::os::temp_name_in(rt::path::host_flavor(), "/scratch", "hmd", 0, 0);
rt::sys::write_text(&taken, "sentinel")?;
let doc = deferred_gfm_doc();
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*heme_md_lib::to_html_with(&doc, heme_md_lib::Options::gfm()));
let left = rt::sys::fs::list("/scratch")?;
assert_eq!(left.len() as u64, 1);
assert_eq!(&*rt::sys::fs::read_text(&taken)?, "sentinel");
// Place a 4-byte scalar across every READ_SPARE boundary so the
// read_stdin -> spool_stdin handoff occurs with 1 byte held back in raw.
let mut split_doc: Str = Str::lit("[k]\n\n");
for _ in 0u64..8 {
while (split_doc.len() as u64 % rt::sys::READ_SPARE) + 8 < rt::sys::READ_SPARE {
split_doc.push_str("---\n");
}
let pad = rt::sys::READ_SPARE - (split_doc.len() as u64 % rt::sys::READ_SPARE) - 1;
split_doc.push_str(&rt::text::repeat("x", pad));
split_doc.push_str("🌿\n\n");
}
split_doc.push_str("[k]: /split\n");
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::feed_text(&split_doc);
assert_eq!(exec_words(&vec![Str::lit("--commonmark"), Str::lit("-")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*heme_md_lib::to_html_with(&split_doc, heme_md_lib::Options { flavor: heme_md_lib::Flavor::CommonMark, heading_ids: false, unsafe_html: false }));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 1);
Ok(())
}
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProbeState {
pub(crate) open_calls: u32,
pub(crate) close_calls: u32,
pub(crate) write_calls: u32,
pub(crate) read_at_calls: u32,
pub(crate) first_read_at_pos: Option<u64>,
pub(crate) fail_open_on: u32,
pub(crate) fail_write_on: u32,
pub(crate) fail_read_at_on: u32,
pub(crate) read_at_cap: u32,
pub(crate) remove_calls: u32,
pub(crate) spoof_stat: u8,
pub(crate) corrupt_first_read_at: bool,
pub(crate) eof_first_read_at: bool,
}

pub(crate) fn default_probe() -> ProbeState {
ProbeState { open_calls: 0, close_calls: 0, write_calls: 0, read_at_calls: 0, first_read_at_pos: None, fail_open_on: 0, fail_write_on: 0, fail_read_at_on: 0, read_at_cap: 0, remove_calls: 0, spoof_stat: 0, corrupt_first_read_at: false, eof_first_read_at: false }
}

pub trait ProbeCtrl: Send + Sync {
fn reset(&self, st: ProbeState) {
rt::service::undefined("ProbeCtrl.reset")
}
fn snapshot(&self) -> ProbeState {
rt::service::undefined("ProbeCtrl.snapshot")
}
fn on_open(&self) -> bool {
rt::service::undefined("ProbeCtrl.on_open")
}
fn on_close(&self) {
rt::service::undefined("ProbeCtrl.on_close")
}
fn on_remove(&self) {
rt::service::undefined("ProbeCtrl.on_remove")
}
fn on_stat_fd(&self) -> u8 {
rt::service::undefined("ProbeCtrl.on_stat_fd")
}
fn on_write(&self) -> bool {
rt::service::undefined("ProbeCtrl.on_write")
}
fn on_read_at(&self, pos: u64) -> (bool, u32, bool, bool) {
rt::service::undefined("ProbeCtrl.on_read_at")
}
}
pub static PROBE_CTRL: rt::service::Service<dyn ProbeCtrl> = rt::service::Service::new();
pub mod probe_ctrl {
use super::*;
pub fn reset(st: ProbeState) {
match PROBE_CTRL.active() {
Some(layer) => layer.reset(st),
None => PROBE_CTRL.required("ProbeCtrl").reset(st),
}
}
pub fn snapshot() -> ProbeState {
match PROBE_CTRL.active() {
Some(layer) => layer.snapshot(),
None => PROBE_CTRL.required("ProbeCtrl").snapshot(),
}
}
pub fn on_open() -> bool {
match PROBE_CTRL.active() {
Some(layer) => layer.on_open(),
None => PROBE_CTRL.required("ProbeCtrl").on_open(),
}
}
pub fn on_close() {
match PROBE_CTRL.active() {
Some(layer) => layer.on_close(),
None => PROBE_CTRL.required("ProbeCtrl").on_close(),
}
}
pub fn on_remove() {
match PROBE_CTRL.active() {
Some(layer) => layer.on_remove(),
None => PROBE_CTRL.required("ProbeCtrl").on_remove(),
}
}
pub fn on_stat_fd() -> u8 {
match PROBE_CTRL.active() {
Some(layer) => layer.on_stat_fd(),
None => PROBE_CTRL.required("ProbeCtrl").on_stat_fd(),
}
}
pub fn on_write() -> bool {
match PROBE_CTRL.active() {
Some(layer) => layer.on_write(),
None => PROBE_CTRL.required("ProbeCtrl").on_write(),
}
}
pub fn on_read_at(pos: u64) -> (bool, u32, bool, bool) {
match PROBE_CTRL.active() {
Some(layer) => layer.on_read_at(pos),
None => PROBE_CTRL.required("ProbeCtrl").on_read_at(pos),
}
}
}

pub struct ProbeCtrlMem {
cell: std::sync::Arc<rt::sync::Mutex<ProbeState>>,
}
impl ProbeCtrlMem {
pub fn provide() -> rt::service::Provided {
let cell = std::sync::Arc::new(rt::sync::Mutex::new(default_probe()));
let layer = std::sync::Arc::new(Self { cell });
PROBE_CTRL.provide(layer)
}
}
impl ProbeCtrl for ProbeCtrlMem {
fn reset(&self, st: ProbeState) {
(|s: &mut ProbeState| -> ()  {
*s = st;
})(&mut *self.cell.lock());
}
fn snapshot(&self) -> ProbeState {
(|s: &mut ProbeState| *s)(&mut *self.cell.lock())
}
fn on_open(&self) -> bool {
(|s: &mut ProbeState| -> bool  {
s.open_calls += 1;
s.fail_open_on > 0 && s.open_calls == s.fail_open_on
})(&mut *self.cell.lock())
}
fn on_close(&self) {
(|s: &mut ProbeState| -> ()  {
s.close_calls += 1;
})(&mut *self.cell.lock());
}
fn on_remove(&self) {
(|s: &mut ProbeState| -> ()  {
s.remove_calls += 1;
})(&mut *self.cell.lock());
}
fn on_stat_fd(&self) -> u8 {
(|s: &mut ProbeState| s.spoof_stat)(&mut *self.cell.lock())
}
fn on_write(&self) -> bool {
(|s: &mut ProbeState| -> bool  {
s.write_calls += 1;
s.fail_write_on > 0 && s.write_calls == s.fail_write_on
})(&mut *self.cell.lock())
}
fn on_read_at(&self, pos: u64) -> (bool, u32, bool, bool) {
(|s: &mut ProbeState| -> (bool, u32, bool, bool)  {
s.read_at_calls += 1;
if matches!(s.first_read_at_pos, None) {
s.first_read_at_pos = Some(pos);
}
let fail_it = s.fail_read_at_on > 0 && s.read_at_calls == s.fail_read_at_on;
let corrupt = s.corrupt_first_read_at && s.read_at_calls == 1;
let eof_it = s.eof_first_read_at && s.read_at_calls == 1;
(fail_it, s.read_at_cap, corrupt, eof_it)
})(&mut *self.cell.lock())
}
}

pub struct ProbeFs;
impl ProbeFs {
pub fn provide() -> rt::service::Provided {
rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
}
}
impl rt::sys::Fs for ProbeFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
{
let _layer_59 = rt::sys::SimFs::provide();

rt::sys::fs::read(path)
}
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
{
let _layer_60 = rt::sys::SimFs::provide();

rt::sys::fs::read_into(path, into)
}
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
{
let _layer_61 = rt::sys::SimFs::provide();

rt::sys::fs::read_text(path)
}
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
{
let _layer_62 = rt::sys::SimFs::provide();

rt::sys::fs::write(path, bytes)
}
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
{
let _layer_63 = rt::sys::SimFs::provide();

rt::sys::fs::list(dir)
}
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
{
let _layer_64 = rt::sys::SimFs::provide();

rt::sys::fs::stat(path)
}
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
let mut st = {
let _layer_65 = rt::sys::SimFs::provide();

rt::sys::fs::stat_fd(fd)?
};
let spoof = probe_ctrl::on_stat_fd();
if spoof == 1 {
st.len = 7;
} else if spoof == 2 {
st.kind = FileKind::Other;
}
Ok(st)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
probe_ctrl::on_remove();
{
let _layer_66 = rt::sys::SimFs::provide();

rt::sys::fs::remove(path)
}
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
{
let _layer_67 = rt::sys::SimFs::provide();

rt::sys::fs::rename(from, to)
}
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
{
let _layer_68 = rt::sys::SimFs::provide();

rt::sys::fs::create_dir_mode(path, mode)
}
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
{
let _layer_69 = rt::sys::SimFs::provide();

rt::sys::fs::read_link(path)
}
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
{
let _layer_70 = rt::sys::SimFs::provide();

rt::sys::fs::resolve(path)
}
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
{
let _layer_71 = rt::sys::SimFs::provide();

rt::sys::fs::exists(path)
}
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
{
let _layer_72 = rt::sys::SimFs::provide();

rt::sys::fs::make_dir_all(path)
}
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
{
let _layer_73 = rt::sys::SimFs::provide();

rt::sys::fs::remove_tree(path)
}
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
if probe_ctrl::on_open() {
return Err(rt::sys::io(IoKind::Denied, path));
}
{
let _layer_74 = rt::sys::SimFs::provide();

rt::sys::fs::open(path, how)
}
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
{
let _layer_75 = rt::sys::SimFs::provide();

rt::sys::fs::read_some(fd, into)
}
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
if probe_ctrl::on_write() {
return Err(rt::sys::io_of(libc::ENOSPC, ""));
}
{
let _layer_76 = rt::sys::SimFs::provide();

rt::sys::fs::write_all(fd, bytes)
}
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
{
let _layer_77 = rt::sys::SimFs::provide();

rt::sys::fs::sync(fd, how)
}
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
{
let _layer_78 = rt::sys::SimFs::provide();

rt::sys::fs::lock(fd, how)
}
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
{
let _layer_79 = rt::sys::SimFs::provide();

rt::sys::fs::size(fd)
}
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
let (fail_it, cap, corrupt, eof_it) = probe_ctrl::on_read_at(at);
if fail_it {
return Err(rt::sys::io(IoKind::Other(libc::EIO), ""));
}
if eof_it {
return Ok(0);
}
let cap64 = cap as u64;
let take = if cap64 > 0 && cap64 < len {
cap64
} else {
len
};
let start = into.len() as u64;
let got = {
let _layer_80 = rt::sys::SimFs::provide();

rt::sys::fs::read_at(fd, at, take, into)?
};
if corrupt && got > 0 {
copy_bytes(into, start, &[0xff], 0, 1);
}
Ok(got)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
{
let _layer_81 = rt::sys::SimFs::provide();

rt::sys::fs::write_at(fd, at, bytes)
}
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
{
let _layer_82 = rt::sys::SimFs::provide();

rt::sys::fs::truncate(fd, len)
}
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
{
let _layer_83 = rt::sys::SimFs::provide();

rt::sys::fs::temp_seed(leaf)
}
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
{
let _layer_84 = rt::sys::SimFs::provide();

rt::sys::fs::copy_file_with(from, to, opts)
}
}
fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
None
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
probe_ctrl::on_close();
{
let _layer_85 = rt::sys::SimFs::provide();

rt::sys::fs::close(fd)
}
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
if probe_ctrl::on_open() {
return Err(rt::sys::io(IoKind::Denied, &path.display_safe()));
}
{
let _layer_86 = rt::sys::SimFs::provide();

rt::sys::fs::open_mode_os(path, how, mode)
}
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
{
let _layer_87 = rt::sys::SimFs::provide();

rt::sys::fs::read_into_os(path, into)
}
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
{
let _layer_88 = rt::sys::SimFs::provide();

rt::sys::fs::write_os(path, bytes)
}
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
{
let _layer_89 = rt::sys::SimFs::provide();

rt::sys::fs::stat_os(path)
}
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
{
let _layer_90 = rt::sys::SimFs::provide();

rt::sys::fs::stat_follow_os(path)
}
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
{
let _layer_91 = rt::sys::SimFs::provide();

rt::sys::fs::exists_os(path)
}
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
probe_ctrl::on_remove();
{
let _layer_92 = rt::sys::SimFs::provide();

rt::sys::fs::remove_os(path)
}
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
{
let _layer_93 = rt::sys::SimFs::provide();

rt::sys::fs::rename_os(from, to)
}
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
{
let _layer_94 = rt::sys::SimFs::provide();

rt::sys::fs::link_os(from, to)
}
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
{
let _layer_95 = rt::sys::SimFs::provide();

rt::sys::fs::create_dir_mode_os(path, mode)
}
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
{
let _layer_96 = rt::sys::SimFs::provide();

rt::sys::fs::sync_dir_os(dir)
}
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
{
let _layer_97 = rt::sys::SimFs::provide();

rt::sys::fs::mmap_ro_os(path)
}
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
{
let _layer_98 = rt::sys::SimFs::provide();

rt::sys::fs::mmap_ro_fd(fd)
}
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
{
let _layer_99 = rt::sys::SimFs::provide();

rt::sys::fs::mmap_shm_ro_fd(fd)
}
}
}

#[test]
fn stdin_spool_opens_one_fd_replays_via_read_at_from_0_across_split_utf_8_and_cleans_up_on_faults() {
rt::testing::check(|| {
{
let _layer_104 = rt::sim::SimDisk::provide();
let _layer_105 = ProbeCtrlMem::provide();
let _layer_106 = ProbeFs::provide();
let _layer_107 = rt::sys::env::Test::provide();

rt::sys::fs::create_dir("/scratch")?;
set_tmp_env("/scratch");
let head = "[k]\n\n";
let rules = rt::text::repeat("---\n", 18000);
let tail = rt::text::repeat("a🌿b\n\n", 200);
let doc = rt::text(&[&head, &rules, &tail, &"[k]: /ok\n"]);
// Cap read_at to 1009 bytes so replay splits 4-byte scalars across chunks.
{
let _layer_100 = rt::sys::stdio::Capture::provide();

let mut cfg = default_probe();
cfg.read_at_cap = 1009;
probe_ctrl::reset(cfg);
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--commonmark"), Str::lit("-")]), 0);
let snap = probe_ctrl::snapshot();
assert_eq!(snap.open_calls, 1);
assert_eq!(snap.close_calls, 1);
assert!(snap.read_at_calls > 1);
assert!(matches!(snap.first_read_at_pos, Some(p) if p == 0));
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*heme_md_lib::to_html_with(&doc, heme_md_lib::Options { flavor: heme_md_lib::Flavor::CommonMark, heading_ids: false, unsafe_html: false }));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 0);
}
// Open failure removes the freshly created temp directory.
{
let _layer_101 = rt::sys::stdio::Capture::provide();

let mut fail_open = default_probe();
fail_open.fail_open_on = 1;
probe_ctrl::reset(fail_open);
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--commonmark"), Str::lit("-")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("/scratch"));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 0);
}
// Write failure propagates an error naming the spool file and removes it.
{
let _layer_102 = rt::sys::stdio::Capture::provide();

let mut fail_write = default_probe();
fail_write.fail_write_on = 1;
probe_ctrl::reset(fail_write);
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--commonmark"), Str::lit("-")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("spool"));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 0);
}
// Replay read_at failure propagates an error naming the spool file and removes it.
{
let _layer_103 = rt::sys::stdio::Capture::provide();

let mut fail_read = default_probe();
fail_read.fail_read_at_on = 1;
probe_ctrl::reset(fail_read);
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--commonmark"), Str::lit("-")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("spool"));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 0);
}
}
// Unexpected stat_fd (non-zero size or non-regular kind) closes the fd without unlinking.
for &spoof in [1u8, 2u8].iter() {
{
let _layer_109 = rt::sim::SimDisk::provide();
let _layer_110 = ProbeCtrlMem::provide();
let _layer_111 = ProbeFs::provide();
let _layer_112 = rt::sys::env::Test::provide();
let _layer_113 = rt::sys::stdio::Capture::provide();

rt::sys::fs::create_dir("/scratch")?;
set_tmp_env("/scratch");
let mut cfg = default_probe();
cfg.spoof_stat = spoof;
probe_ctrl::reset(cfg);
rt::sys::stdio::Capture::feed_text(&deferred_gfm_doc());
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 2);
let snap = probe_ctrl::snapshot();
assert_eq!(snap.open_calls, 1);
assert_eq!(snap.close_calls, 1);
assert_eq!(snap.remove_calls, 0);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("spool"));
}
}
Ok(())
});
}

#[test]
fn private_spool_replay_skips_utf_8_re_validation_while_regular_file_replay_validates() {
rt::testing::check(|| {
{
let _layer_118 = rt::sim::SimDisk::provide();
let _layer_119 = ProbeCtrlMem::provide();
let _layer_120 = ProbeFs::provide();
let _layer_121 = rt::sys::env::Test::provide();

rt::sys::fs::create_dir("/scratch")?;
set_tmp_env("/scratch");
let doc = deferred_gfm_doc();
rt::sys::write_text("/big.md", &doc)?;
// Invalid UTF-8 arriving during the spool indexing pass is still rejected.
{
let _layer_114 = rt::sys::stdio::Capture::provide();

probe_ctrl::reset(default_probe());
rt::sys::stdio::Capture::feed_text(&doc);
rt::sys::stdio::Capture::feed(&[0xff]);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("not UTF-8"));
assert_eq!(rt::sys::fs::list("/scratch")?.len() as u64, 0);
}
// Private spool replay skips UTF-8 re-validation (.Trusted).
{
let _layer_115 = rt::sys::stdio::Capture::provide();

let mut trusted = default_probe();
trusted.corrupt_first_read_at = true;
probe_ctrl::reset(trusted);
rt::sys::stdio::Capture::feed_text(&doc);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("-")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert!(probe_ctrl::snapshot().read_at_calls >= 1);
}
// Regular-file replay succeeds when unchanged and opens the file once.
{
let _layer_116 = rt::sys::stdio::Capture::provide();

probe_ctrl::reset(default_probe());
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("/big.md")]), 0);
let ok_snap = probe_ctrl::snapshot();
assert_eq!(ok_snap.open_calls, 1);
assert_eq!(ok_snap.close_calls, 1);
assert!(ok_snap.read_at_calls >= 1);
assert!(matches!(ok_snap.first_read_at_pos, Some(p) if p > 0));
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*heme_md_lib::to_html_with(&doc, heme_md_lib::Options::gfm()));
}
// Regular-file replay validates UTF-8 (.Validate), rejecting mid-replay corruption.
{
let _layer_117 = rt::sys::stdio::Capture::provide();

let mut corrupt = default_probe();
corrupt.corrupt_first_read_at = true;
probe_ctrl::reset(corrupt);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("/big.md")]), 2);
let fsnap = probe_ctrl::snapshot();
assert_eq!(fsnap.open_calls, 1);
assert_eq!(fsnap.close_calls, 1);
assert_eq!(fsnap.read_at_calls, 1);
assert!(matches!(fsnap.first_read_at_pos, Some(p) if p > 0));
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("not UTF-8"));
Ok(())
}
}
});
}

#[test]
fn regular_file_replay_rejects_early_eof_on_a_truncated_file() {
rt::testing::check(|| {
{
let _layer_122 = rt::sim::SimDisk::provide();
let _layer_123 = ProbeCtrlMem::provide();
let _layer_124 = ProbeFs::provide();
let _layer_125 = rt::sys::env::Test::provide();
let _layer_126 = rt::sys::stdio::Capture::provide();

rt::sys::write_text("/big.md", &deferred_gfm_doc())?;
let mut cfg = default_probe();
cfg.eof_first_read_at = true;
probe_ctrl::reset(cfg);
assert_eq!(exec_words(&vec![Str::lit("--gfm"), Str::lit("/big.md")]), 2);
let snap = probe_ctrl::snapshot();
assert_eq!(snap.open_calls, 1);
assert_eq!(snap.close_calls, 1);
assert_eq!(snap.read_at_calls, 1);
assert!(matches!(snap.first_read_at_pos, Some(p) if p > 0));
let err = rt::sys::stdio::Capture::stderr_text()?;
assert!(err.contains("hmd:") && err.contains("/big.md") && err.contains("Unexpected end of file"));
Ok(())
}
});
}
