//! `apps/bgrep/matching_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

/// Test walk filter matching `pkg/walk` regular-file & `--glob` selection.
pub fn entry_allowed(e: &heme_walk::Entry, globs: &Vec<heme_walk::Glob>) -> bool {
if !matches!(e.kind, FileKind::File) {
return false;
}
e.depth == 0 || globs.is_empty() || heme_walk::allowed(globs, &e.rel.to_str_lossy(), heme_walk::EntryKind::File)
}

/// Collects every allowed file under `root` via `pkg/walk`, returning the first unreadable path.
pub fn collect_files(root: &str, opts: &Options, gitignore: heme_walk::GitIgnorePolicy, out: &mut Vec<Str>) -> Option<Str> {
let mut w: heme_walk::Walk = heme_walk::Walk::new(walk_opts(&vec![rt::owned(&root)], opts, gitignore));
loop {
match w.next() {
Some(e) => if entry_allowed(&e, &opts.globs) {
out.push(e.path.to_str_lossy());
},
None => break,
}
}
w.bad
}

pub fn text(s: &str) -> Vec<u8> {
s.as_bytes().to_vec()
}

/// Denies read access on `path` via `icacls` on Windows (for unreadable-file tests where POSIX uses `fchmod(0)`).
pub(crate) fn t_win_deny_read(path: &str) -> Result<(), IoError> {
let mut cmd: Command = rt::sys::command("icacls");
rt::sys::arg(&mut cmd, path);
rt::sys::arg(&mut cmd, "/deny");
rt::sys::arg(&mut cmd, "*S-1-1-0:(R)");
let outs: Vec<Output> = rt::sys::run_batch(&vec![cmd], 1)?;
if outs.len() != 1 || !matches!(outs[0].status, Exit::Code(0)) {
return Err(IoError { kind: IoKind::Other(1), path: rt::owned(&path) });
};
Ok(())
}

/// Removes the Windows deny-read ACE added by `t_win_deny_read`.
pub(crate) fn t_win_restore_read(path: &str) {
let mut cmd: Command = rt::sys::command("icacls");
rt::sys::arg(&mut cmd, path);
rt::sys::arg(&mut cmd, "/remove:d");
rt::sys::arg(&mut cmd, "*S-1-1-0");
let _ = match 'try_2: {
let _ = match rt::sys::run_batch(&vec![cmd], 1) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LoadTag {
Binary(u64),
Whole,
Huge,
Failed(i32),
}

pub(crate) fn close_load(load: Load) -> LoadTag {
match load {
Load::Binary { at, .. } => LoadTag::Binary(at),
Load::Whole => LoadTag::Whole,
Load::Huge { fd, size: _ } => {
rt::os::close_quiet(fd);
LoadTag::Huge
},
Load::HugeBom { fd, .. } => {
rt::os::close_quiet(fd);
LoadTag::Huge
},
Load::Failed(code) => LoadTag::Failed(code),
}
}

pub(crate) fn scan_literal(data: &[u8], needle: &[u8], flags: MatchFlags, limit: Option<u64>) -> Scan {
let mut s: CollectSink = CollectSink::new();
drive_literal_with(data, needle, &None, flags, limit, &mut s);
Scan { lines: s.lines, binary: false }
}

pub(crate) fn scan_alternation_plan(data: &[u8], plan: &AltPlan, flags: MatchFlags, limit: Option<u64>) -> Scan {
let mut s: CollectSink = CollectSink::new();
drive_alternation_plan(data, plan, flags, limit, &mut s);
Scan { lines: s.lines, binary: false }
}

pub(crate) fn count_alternation_plan(data: &[u8], plan: &AltPlan, flags: MatchFlags, limit: Option<u64>) -> u64 {
let mut s: CountSink = CountSink { count: 0 };
drive_alternation_plan(data, plan, flags, limit, &mut s);
s.count
}

pub(crate) fn literal_hints(query: &str) -> Result<Vec<Str>, heme_regex::Refused> {
Ok(heme_regex::analyze(query)?.lead_literals)
}

pub(crate) fn scan_regex_prefix(data: &[u8], m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, hint: &[u8], anchored: bool, flags: MatchFlags, limit: Option<u64>) -> Scan {
let mut s: CollectSink = CollectSink::new();
let slice: LineSlice = if anchored {
LineSlice::Anchored
} else if flags.word {
LineSlice::FullLine
} else {
LineSlice::Tail
};
drive_regex_prefix(data, m, ascii_m, &None, hint, slice, flags, limit, &mut s, &None);
Scan { lines: s.lines, binary: false }
}

pub(crate) fn scan_regex_prefilter(data: &[u8], m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, pf: heme_regex::Prefilter, flags: MatchFlags, limit: Option<u64>) -> Scan {
let mut s: CollectSink = CollectSink::new();
drive_regex_prefilter(data, m, ascii_m, &None, pf, flags, limit, &mut s);
Scan { lines: s.lines, binary: false }
}

pub(crate) fn scan_regex_all(data: &[u8], m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, limit: Option<u64>) -> Scan {
let mut s: CollectSink = CollectSink::new();
drive_regex_all(data, m, ascii_m, &None, flags, limit, &mut s);
Scan { lines: s.lines, binary: false }
}

pub(crate) fn scan_regex_lines(data: &[u8], m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, hints: &Vec<Vec<u8>>, hint_plan: &Option<AltPlan>, tail_ok: bool, flags: MatchFlags, limit: Option<u64>) -> Scan {
let mut s: CollectSink = CollectSink::new();
drive_regex_lines(data, m, ascii_m, &None, hints, hint_plan, tail_ok, flags, limit, &mut s);
Scan { lines: s.lines, binary: false }
}

/// The literal scan of a whole file: binary detection plus the SIMD search with no `-w` or `-m`.
pub(crate) fn search_whole(path: &str, opts: &Options, e: &Engine, color: bool, scratch: &Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
search_slice(path.as_bytes(), opts, e, color, scratch, BinaryCheck::Needed, sink, ctx, paint, shape)
}

pub fn lit_scan(data: &[u8], needle: &[u8], fold: bool) -> Scan {
let none: Option<u64> = None;
let out: Vec<LineMatch> = Vec::new();
if is_binary(data) {
return Scan { lines: out, binary: true };
}
scan_literal(data, needle, MatchFlags { fold, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none)
}

/// The human rendering of one whole-file scan.
pub(crate) fn t_fmt(color: bool, show_path: bool, show_line: bool) -> Format {
Format { color, show_path, show_line, null_sep: false, show_col: false, show_offset: false, max_columns: None, crlf: false, term: NL, trim: false, max_columns_preview: false, colors: ColorSpecs::default(), hyperlink: HyperlinkFormat::None }
}

pub(crate) fn t_paint(path: &str, field_sep: &str, color: bool, json: bool, only_matching: bool, show_path: bool, show_line: bool) -> Paint {
Paint { path: path_bytes(path.as_bytes()), field_sep: FieldSep { custom: true, bytes: path_bytes(field_sep.as_bytes()) }, fmt: t_fmt(color, show_path, show_line), json, only_matching, heading: false, replace: None, raw_path: Bytes::new(), ctx_field_sep: FieldSep { custom: false, bytes: Bytes::new() }, vimgrep: false, ctx_sep_on: true, ctx_sep: Str::lit("--"), with_filename: false, invert: false, word: false, ignore_case: false, fixed: false, no_unicode: false, query: Str::new(), patterns: Vec::new() }
}

pub(crate) fn t_empty_engine() -> Engine {
Engine::Literal { needle: Vec::new(), fold: false, fold_needle: None, probe: None, has_nl: false }
}

pub fn human_of(data: &[u8], scan: &Scan, sep: &str) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(256);
render_human(&mut out, b"a.txt", data, scan, 1, 0, sep.as_bytes(), t_fmt(false, true, true), &None, &t_empty_engine());
out
}

/// The complete `--json` records of one whole-file scan.
pub fn json_of(data: &[u8], scan: &Scan) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(512);
json_begin(&mut out, b"a.txt");
render_json_matches(&mut out, b"a.txt", true, data, scan, 1, 0, &None, &t_empty_engine());
json_end_stats(&mut out, b"a.txt", data.len() as u64, scan.lines.len() as u64, submatch_total(scan), None, 0, 0, true);
out
}

/// The context rendering of one whole-file scan, as `feed_lines` writes it into a fresh window.
pub fn context_of(data: &[u8], scan: &Scan, before: u64, after: u64, last_line: u64) -> Result<Bytes, NotFound> {
let mut out: Bytes = Bytes::with_capacity(256);
let mut ctx: Ctx = Ctx::new(before, after);
Ctx::begin_file(&mut ctx);
let paint: Paint = t_paint("a.txt", ":", false, false, false, true, true);
feed_lines(&mut ctx, &mut out, &paint, &t_empty_engine(), data, scan, 1, 0, last_line)?;
Ctx::finish_with(&mut ctx, &mut out, &paint, &t_empty_engine())?;
Ok(out)
}

#[test]
fn scan_reports_one_line_per_hit_with_relative_submatches_and_byte_offsets() {
rt::testing::check(|| {
let data: Vec<u8> = text("zero\nfoo bar foo\nfoo\n");
let needle: Vec<u8> = text("foo");
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 2);
assert_eq!(got.lines[0].number, 2);
assert_eq!(got.lines[0].start, 5);
assert_eq!(got.lines[0].matches.len() as u64, 2);
assert_eq!(got.lines[0].matches[1].start, 8);
assert_eq!(got.lines[1].number, 3);
assert_eq!(submatch_total(&got), 3);
Ok(())
});
}

#[test]
fn scan_folds_ascii_case_only_when_asked() {
rt::testing::check(|| {
let data: Vec<u8> = text("Foo fOO FOO\n");
let needle: Vec<u8> = text("foo");
assert_eq!(lit_scan(&data, &needle, false).lines.len() as u64, 0);
let folded: Scan = lit_scan(&data, &needle, true);
assert_eq!(folded.lines.len() as u64, 1);
assert_eq!(folded.lines[0].matches.len() as u64, 3);
Ok(())
});
}

#[test]
fn scan_handles_empty_files_and_a_last_line_without_a_newline() {
rt::testing::check(|| {
let empty: Vec<u8> = Vec::new();
let needle_x: Vec<u8> = text("x");
assert_eq!(lit_scan(&empty, &needle_x, false).lines.len() as u64, 0);
let data: Vec<u8> = text("foo\nbar");
let needle_bar: Vec<u8> = text("bar");
let got: Scan = lit_scan(&data, &needle_bar, false);
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 2);
assert_eq!(got.lines[0].start, 4);
assert_eq!(got.lines[0].text_end, 7);
assert_eq!(got.lines[0].full_end, 7);
Ok(())
});
}

#[test]
fn scan_counts_the_lines_a_skipped_file_body_passed() {
rt::testing::check(|| {
let data: Vec<u8> = text("a\nb\nc\nd\ne\ntarget\nf\n");
let needle: Vec<u8> = text("target");
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 6);
assert_eq!(got.lines[0].start, 10);
assert_eq!(got.lines[0].text_end, 16);
Ok(())
});
}

#[test]
fn scan_reports_one_line_per_hit_even_when_the_needle_appears_twice_on_it() {
rt::testing::check(|| {
let data: Vec<u8> = text("x\nfn a fn b fn c\nfn d\n");
let needle: Vec<u8> = text("fn ");
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 2);
assert_eq!(got.lines[0].matches.len() as u64, 3);
assert_eq!(got.lines[0].matches[2].start, 10);
assert_eq!(got.lines[1].number, 3);
assert_eq!(submatch_total(&got), 4);
Ok(())
});
}

#[test]
fn an_empty_line_matches_a_regex_like_any_other_line() {
rt::testing::check(|| {
let star: Scan = regex_scan("\n\nx\n", ".*")?;
assert_eq!(star.lines.len() as u64, 3);
assert!(star.lines[0].number == 1 && star.lines[0].start == 0);
assert_eq!(star.lines[1].number, 2);
assert_eq!(star.lines[2].number, 3);
let empty: Scan = regex_scan("\n\nx\n", "^$")?;
assert!(empty.lines.len() >= 2);
assert_eq!(empty.lines[0].number, 1);
assert!(empty.lines[0].matches[0].start == 0 && empty.lines[0].matches[0].end == 0);
assert_eq!(empty.lines[1].number, 2);
Ok(())
});
}

#[test]
fn a_metacharacter_inside_a_class_does_not_hide_an_alternation() {
rt::testing::check(|| {
let paren: Vec<Str> = literal_hints("a[(]b|c")?;
assert!(paren.len() == 2 && paren[0] == "a(b" && paren[1] == "c");
let bracket: Vec<Str> = literal_hints("a[\\[]b|c")?;
assert!(bracket.len() == 2 && bracket[0] == "a[b" && bracket[1] == "c");
let got: Scan = regex_scan("c\na[(]b\n", "a[(]b|c")?;
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 1);
assert_eq!(got.lines[0].matches[0].start, 0);
Ok(())
});
}

#[test]
fn an_inline_i_keeps_the_case_sensitive_prefilter_out_of_the_way() {
rt::testing::check(|| {
assert_eq!(literal_hints("foo(?i)|bar")?.len() as u64, 0);
assert!(literal_hints("foo(?i:bar)")? == vec![Str::lit("foo")]);
assert!(literal_hints("fn [a-z_]+\\(")? == vec![Str::lit("fn ")]);
let got: Scan = regex_scan("BAR\nbar\nfoo\n", "foo(?i)|bar")?;
assert_eq!(got.lines.len() as u64, 3);
assert_eq!(got.lines[0].number, 1);
Ok(())
});
}

#[test]
fn invert_matches_every_line_the_pattern_does_not() {
rt::testing::check(|| {
let data: Vec<u8> = text("foo\nbar\n\nbaz");
let needle: Vec<u8> = text("foo");
let none: Option<u64> = None;
let found: Scan = lit_scan(&data, &needle, false);
let got: Scan = invert(&data, &found, none);
assert_eq!(got.lines.len() as u64, 3);
assert!(got.lines[0].number == 2 && got.lines[0].matches.is_empty());
assert_eq!(got.lines[1].number, 3);
assert_eq!(got.lines[2].number, 4);
assert_eq!(got.lines[2].full_end, data.len() as u64);
let empty_data: Vec<u8> = Vec::new();
let empty_found: Scan = lit_scan(&empty_data, &needle, false);
assert_eq!(invert(&empty_data, &empty_found, none).lines.len() as u64, 0);
Ok(())
});
}

#[test]
fn word_matching_keeps_only_matches_whose_word_edges_are_bounded() {
rt::testing::check(|| {
let data: Vec<u8> = text("foo foobar x_foo _foo_ -foo- a-foo-b foo-foo\n");
let needle: Vec<u8> = text("foo");
let none: Option<u64> = None;
let loose: Scan = lit_scan(&data, &needle, false);
let strict: Scan = scan_literal(&data, &needle, MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert_eq!(submatch_total(&loose), 8);
assert_eq!(submatch_total(&strict), 5);
assert_eq!(strict.lines.len() as u64, 1);
assert!(!word_ok(&data, 4, 7));
assert!(word_ok(&data, 0, 3));
Ok(())
});
}

#[test]
fn a_max_count_budget_stops_at_the_nth_matching_line_but_keeps_its_submatches() {
rt::testing::check(|| {
let data: Vec<u8> = text("foo foo foo\nbar\nfoo\nbaz\n");
let needle: Vec<u8> = text("foo");
let one: Option<u64> = Some(1);
let got: Scan = scan_literal(&data, &needle, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, one);
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 1);
assert_eq!(got.lines[0].matches.len() as u64, 3);
let zero: Option<u64> = Some(0);
assert_eq!(scan_literal(&data, &needle, MatchFlags { fold: false, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, zero).lines.len() as u64, 0);
Ok(())
});
}

/// `s` scanned with regex pattern `p` through the production `Engine.new` / `AltPlan` path.
pub fn regex_scan(s: &str, p: &str) -> Result<Scan, rt::OneOf2<Errno, heme_regex::Refused>> {
regex_scan_flags(s, p, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })
}

/// Whether `p` is refused by the regex parser.
pub fn refused(p: &str) -> bool {
match 'try_3: {
match heme_regex::Matcher::compile_with_unicode(p, &heme_regex::ascii(), heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { from: _, to: _, why: _ }) => true, }
}

#[test]
fn regex_scans_find_exact_byte_spans_for_a_class_pattern() {
rt::testing::check(|| {
let got: Scan = regex_scan("fn foo(x)\nfn _bar_(\nstruct S {}\n", "fn [a-z_]+\\(")?;
assert_eq!(got.lines.len() as u64, 2);
assert_eq!(got.lines[0].number, 1);
assert_eq!(got.lines[0].matches.len() as u64, 1);
assert_eq!(got.lines[0].matches[0].start, 0);
assert_eq!(got.lines[0].matches[0].end, 7);
assert_eq!(got.lines[1].number, 2);
assert_eq!(got.lines[1].matches[0].start, 0);
assert_eq!(got.lines[1].matches[0].end, 9);
Ok(())
});
}

#[test]
fn regex_alternation_matches_either_branch() {
rt::testing::check(|| {
let got: Scan = regex_scan("struct S {}\nenum E {}\nfn structish()\n", "struct|enum")?;
assert_eq!(got.lines.len() as u64, 3);
assert_eq!(got.lines[0].matches[0].start, 0);
assert_eq!(got.lines[0].matches[0].end, 6);
assert_eq!(got.lines[1].matches[0].start, 0);
assert_eq!(got.lines[1].matches[0].end, 4);
assert_eq!(got.lines[2].matches[0].start, 3);
assert_eq!(got.lines[2].matches[0].end, 9);
Ok(())
});
}

#[test]
fn line_anchors_keep_at_line_starts_and_at_line_ends() {
rt::testing::check(|| {
let data: Str = Str::lit("fn a\nx fn b\nfn c;\n");
let start: Scan = regex_scan(&data, "^fn ")?;
assert_eq!(start.lines.len() as u64, 2);
assert_eq!(start.lines[0].number, 1);
assert_eq!(start.lines[1].number, 3);
assert_eq!(start.lines[1].matches[0].start, 0);
assert_eq!(start.lines[1].matches[0].end, 3);
let finish: Scan = regex_scan(&data, ";$")?;
assert_eq!(finish.lines.len() as u64, 1);
assert_eq!(finish.lines[0].number, 3);
assert_eq!(finish.lines[0].matches[0].start, 4);
assert_eq!(finish.lines[0].matches[0].end, 5);
Ok(())
});
}

#[test]
fn fixed_strings_treat_regex_syntax_literally() {
rt::testing::check(|| {
let data: Vec<u8> = text("x[abc]z\nabc\n");
let needle: Vec<u8> = text("[abc]");
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].matches[0].start, 1);
assert_eq!(got.lines[0].matches[0].end, 6);
Ok(())
});
}

#[test]
fn unsupported_regex_syntax_is_refused_instead_of_mismatched() {
rt::testing::check(|| {
assert!(refused("(?<=a)b"));
assert!(refused("(a)\\1"));
let emoji: Options = argv_opts(&[Str::lit("\\p{NotAProperty}")])?;
assert!((match 'try_4: {
let _ = match Engine::new(&emoji) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert!(!refused("a*?"));
assert!(!refused("fn [a-z_]+\\("));
// Lazy quantifiers route through PikeVM and return shortest leftmost-first spans under -o.
assert_eq!(&*whole_out("\"one\" and \"two\"\n", &argv_opts(&[Str::lit("-o"), Str::lit("\".*?\"")])?)?, "a.txt:1:\"one\"\na.txt:1:\"two\"\n");
assert_eq!(&*whole_out("axb ayb\n", &argv_opts(&[Str::lit("-o"), Str::lit("a.+?b")])?)?, "a.txt:1:axb\na.txt:1:ayb\n");
assert_eq!(&*whole_out("aab ab\n", &argv_opts(&[Str::lit("-o"), Str::lit("a*?b")])?)?, "a.txt:1:aab\na.txt:1:ab\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-o"), Str::lit("a*?")])?)?, "a.txt:1:\na.txt:1:\na.txt:1:\n");
assert_eq!(&*whole_out("\"x\" \"y\"\n", &argv_opts(&[Str::lit("-o"), Str::lit("(?U)\".*\"")])?)?, "a.txt:1:\"x\"\na.txt:1:\"y\"\n");
Ok(())
});
}

#[test]
fn regex_reports_every_non_overlapping_match_on_a_line() {
rt::testing::check(|| {
let got: Scan = regex_scan("fn a( fn b(\n", "fn [a-z_]+\\(")?;
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].matches.len() as u64, 2);
assert_eq!(got.lines[0].matches[0].start, 0);
assert_eq!(got.lines[0].matches[0].end, 5);
assert_eq!(got.lines[0].matches[1].start, 6);
assert_eq!(got.lines[1 - 1 + 1 - 1].matches[1].end, 11);
Ok(())
});
}

/// The rendered output of searching `s` as one whole file under `opts`.
pub fn whole_out(s: &str, opts: &Options) -> Result<Str, rt::OneOf4<Errno, Malformed, NotFound, heme_regex::Refused>> {
let data: Vec<u8> = text(s);
let mut scratch: Bytes = Bytes::with_capacity(s.len() + 1);
rt::push_bytes(&mut scratch, &data);
let e: Engine = Engine::new(opts).map_err(rt::OneOf4::D)?;
let mut sink: Bytes = Bytes::with_capacity(256);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = make_paint(b"a.txt", opts, false, file_shape(opts));
let _hit: FileHit = search_whole("a.txt", opts, &e, false, &scratch, &mut sink, &mut ctx, &paint, file_shape(opts)).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok(bytes_to_str(&sink).map_err(rt::OneOf4::B)?)
}

#[test]
fn after_max_count_pcre2_context_crosses_a_read_boundary_without_counting_hits() {
rt::testing::check(|| {
let mut first: Vec<u8> = vec![b'x'; (READ_BLOCK - 8) as usize];
first.extend_from_slice(b"\nimport\n");
assert_eq!(first.len() as u64, READ_BLOCK);
let rest: &[u8] = b"import\nimport\nimport\n";
let (hit, st, out) = stream_two(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A2"), Str::lit("import")], &first, rest)?;
assert_eq!(&*out, "2:import\n3-import\n4-import\n");
assert!(st.done && hit.matched_lines == 1);
let (stats, _, _) = stream_two(&[Str::lit("-I"), Str::lit("-P"), Str::lit("--stats"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A2"), Str::lit("import")], &first, rest)?;
assert!(stats.matched_lines == 1 && stats.matches == 1 && stats.searched == READ_BLOCK + 14);
let (count, _, summary) = stream_two(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A2"), Str::lit("import")], &first, rest)?;
assert!(count.matched_lines == 1 && summary == "1\n");
Ok(())
});
}

/// The options of a fixed-string search for `query`.
pub fn fixed_query(query: &str) -> Options {
let mut o: Options = Options::new();
o.query = rt::owned(&query);
o.fixed = true;
o
}

/// `s` scanned with pattern `p` under `flags` through the production `Engine.new` path.
pub fn regex_scan_flags(s: &str, p: &str, flags: MatchFlags) -> Result<Scan, rt::OneOf2<Errno, heme_regex::Refused>> {
let data: Vec<u8> = text(s);
let mut o: Options = Options::new();
o.query = rt::owned(&p);
o.ignore_case = flags.fold;
o.word = flags.word;
let e: Engine = Engine::new(&o).map_err(rt::OneOf2::B)?;
let none: Option<u64> = None;
Ok(scan_block(&data, &o, &e, none, flags.spans).map_err(rt::OneOf2::A)?)
}

#[test]
fn i_folds_the_required_literal_filter_too() {
rt::testing::check(|| {
let mut o: Options = Options::new();
o.query = Str::lit("fn main\\(req\\)");
o.ignore_case = true;
assert_eq!(&*whole_out("FN MAIN(REQ)\nFN MAIN(OTHER)\n", &o)?, "a.txt:1:FN MAIN(REQ)\n");
Ok(())
});
}

#[test]
fn word_matching_steps_whole_scalars_and_keeps_at_the_line_start() {
rt::testing::check(|| {
// Under default Unicode semantics, `é` is a word scalar, so `éx` has no 1-scalar `-w` match.
let uni_word: Scan = regex_scan_flags("éx\n", ".", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(uni_word.lines.len() as u64, 0);
// Em-dash `—` (3-byte UTF-8) is non-word; `-w` steps the whole scalar and matches `x` at 3..4.
let wide: Scan = regex_scan_flags("—x\n", ".", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(wide.lines.len() as u64, 1);
assert_eq!(wide.lines[0].matches.len() as u64, 1);
assert_eq!(wide.lines[0].matches[0].start, 3);
assert_eq!(wide.lines[0].matches[0].end, 4);
let anchored: Scan = regex_scan_flags("abc ab\n", "^.{2}", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(anchored.lines.len() as u64, 0);
let once: Scan = regex_scan_flags("foo foo\n", "^foo", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(once.lines.len() as u64, 1);
assert_eq!(once.lines[0].matches.len() as u64, 1);
Ok(())
});
}

#[test]
fn a_literal_probes_two_distinct_rare_bytes_never_one_byte_twice() {
rt::testing::check(|| {
let needle: Vec<u8> = text("\"status\":500");
let (k1, k2) = rt::bytes::find_pair_offsets(&needle);
assert!(needle[k1 as usize] != needle[k2 as usize]);
let data: Vec<u8> = text("{\"status\":200}\n{\"status\":500}\n{\"status\":500}\n");
assert_eq!(rt::bytes::find(&data, 0, data.len() as u64, &needle), 16);
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 2);
assert_eq!(got.lines[0].number, 2);
assert_eq!(got.lines[0].matches.len() as u64, 1);
assert_eq!(got.lines[0].matches[0].start, 1);
assert_eq!(got.lines[0].matches[0].end, 13);
let missing: Vec<u8> = text("\"status\":501");
assert_eq!(rt::bytes::find(&data, 0, data.len() as u64, &missing), data.len() as u64);
Ok(())
});
}

#[test]
fn the_distinct_pair_scan_finds_a_needle_past_its_first_mask_block() {
rt::testing::check(|| {
let mut data: Vec<u8> = vec![120; 300];
data.push(10);
let tail: Vec<u8> = text("\"status\":500\n");
data.extend_from_slice(&tail);
let needle: Vec<u8> = text("\"status\":500");
assert_eq!(rt::bytes::find(&data, 0, data.len() as u64, &needle), 301);
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 2);
// a probe at a later offset must still keep its block inside the buffer
let mut big: Vec<u8> = vec![120; 700000];
let hit: Vec<u8> = text("nn{\"status\":500}\n");
big.extend_from_slice(&hit);
let found: Vec<u8> = text("{\"status\":500}");
assert_eq!(rt::bytes::find(&big, 0, big.len() as u64, &found), 700002);
let counted: Scan = lit_scan(&big, &found, false);
assert_eq!(counted.lines.len() as u64, 1);
assert_eq!(counted.lines[0].number, 1);
Ok(())
});
}

#[test]
fn a_needle_of_one_repeated_byte_still_matches_once_per_run() {
rt::testing::check(|| {
let data: Vec<u8> = text("xxaaaaxx\n");
let needle: Vec<u8> = text("aaaa");
assert!(matches!(lit_probe_fold(&needle), None));
let got: Scan = lit_scan(&data, &needle, false);
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].matches[0].start, 2);
assert_eq!(got.lines[0].matches[0].end, 6);
let once: Vec<u8> = text("xa\n");
let single: Vec<u8> = text("a");
assert_eq!(lit_scan(&once, &single, false).lines.len() as u64, 1);
Ok(())
});
}

#[test]
fn an_eight_way_alternation_is_swept_once_and_reports_every_branch() {
rt::testing::check(|| {
let got: Scan = regex_scan("INFO ok\nWARN low\nERROR bad\nFATAL dead\nPANIC now\nTIMEOUT slow\nREFUSED no\nCORRUPT bits\nDENIED sure\nplain\n", "ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED")?;
assert_eq!(got.lines.len() as u64, 8);
assert_eq!(got.lines[0].number, 2);
assert_eq!(got.lines[0].matches[0].start, 0);
assert_eq!(got.lines[0].matches[0].end, 4);
assert_eq!(got.lines[4].number, 6);
assert_eq!(got.lines[4].matches[0].end, 7);
assert_eq!(got.lines[7].number, 9);
Ok(())
});
}

#[test]
fn an_alternation_takes_the_leftmost_first_branch_at_one_start() {
rt::testing::check(|| {
let got: Scan = regex_scan("foobar\nfoo\n", "foo|foobar")?;
assert_eq!(got.lines.len() as u64, 2);
assert_eq!(got.lines[0].matches.len() as u64, 1);
assert_eq!(got.lines[0].matches[0].end, 3);
assert_eq!(got.lines[1].matches[0].end, 3);
let rev: Scan = regex_scan("foobar\nfoo\n", "foobar|foo")?;
assert_eq!(rev.lines[0].matches[0].end, 6);
assert_eq!(rev.lines[1].matches[0].end, 3);
Ok(())
});
}

#[test]
fn one_line_reports_every_branch_occurrence() {
rt::testing::check(|| {
let got: Scan = regex_scan("WARN then ERR\n", "ERR|WARN")?;
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].matches.len() as u64, 2);
assert_eq!(got.lines[0].matches[0].start, 0);
assert_eq!(got.lines[0].matches[0].end, 4);
assert_eq!(got.lines[0].matches[1].start, 10);
assert_eq!(got.lines[0].matches[1].end, 13);
Ok(())
});
}

#[test]
fn an_alternation_folds_both_cases_under_i() {
rt::testing::check(|| {
let got: Scan = regex_scan_flags("warn\nWARN\nError\nok\n", "err|warn", MatchFlags { fold: true, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(got.lines.len() as u64, 3);
assert_eq!(got.lines[0].number, 1);
assert_eq!(got.lines[0].matches[0].end, 4);
assert_eq!(got.lines[2].number, 3);
assert_eq!(got.lines[2].matches[0].end, 3);
Ok(())
});
}

#[test]
fn an_alternation_drops_a_branch_whose_edge_sits_inside_a_word() {
rt::testing::check(|| {
let got: Scan = regex_scan_flags("error\nwarned\nthe warn\nERROR\n", "err|warn", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 3);
assert_eq!(got.lines[0].matches[0].start, 4);
Ok(())
});
}

#[test]
fn an_alternation_sweeps_past_its_first_mask_block() {
rt::testing::check(|| {
let mut s: Str = Str::with_capacity(200);
let mut i: u64 = 0;
while i < 10 {
s.push_str("0123456789");
i = i + 1;
}
s.push_str("\nWARN here\n");
let got: Scan = regex_scan(&s, "ERR|WARN")?;
assert_eq!(got.lines.len() as u64, 1);
assert_eq!(got.lines[0].number, 2);
assert_eq!(got.lines[0].matches[0].start, 0);
Ok(())
});
}

#[test]
fn an_alternation_stops_at_its_max_count_budget() {
rt::testing::check(|| {
let mut o: Options = Options::new();
o.query = Str::lit("ERR|WARN");
o.limit = Some(1);
assert_eq!(&*whole_out("WARN one\nERR two\nWARN three\n", &o)?, "a.txt:1:WARN one\n");
Ok(())
});
}

#[test]
fn a_pair_sitting_at_the_end_of_a_block_is_still_found() {
rt::testing::check(|| {
let mut data: Vec<u8> = vec![120; 320000];
let needle: Vec<u8> = text("needle");
data[0] = 110;
data[1] = 101;
data[2] = 101;
data[3] = 100;
data[4] = 108;
data[5] = 101;
data[32000] = 110;
data[32001] = 101;
data[32002] = 101;
data[32003] = 100;
data[32004] = 108;
data[32005] = 101;
assert_eq!(rt::bytes::find(&data, 0, data.len() as u64, &needle), 0);
assert_eq!(rt::bytes::find(&data, 6, data.len() as u64, &needle), 32000);
Ok(())
});
}

#[test]
fn streamed_m_a_matches_whole_file_when_post_limit_lines_also_match_across_a_chunk_boundary() {
rt::testing::check(|| {
{
let _layer_9 = rt::tasks::deterministic();
let _layer_10 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_mctx")?;
let path: Str = rt::path::join(&root, "big.log");
let mut filler: Vec<u8> = vec![120; 63];
filler.push(10);
let mut hit_line: Vec<u8> = text("hit here");
for _i in 0u64..55 {
hit_line.push(32);
}
hit_line.push(10);
let mut body: Vec<u8> = Vec::with_capacity(5000000);
for _i in 0u64..65663 {
body.extend_from_slice(&filler);
}
body.extend_from_slice(&hit_line);
let ctx_hits: Vec<u8> = text("hit here c1\nhit here c2\nhit here c3\n");
body.extend_from_slice(&ctx_hits);
while body.len() < 4500000 {
body.extend_from_slice(&filler);
}
rt::sys::fs::write(&path, &body)?;
let mut opts: Options = fixed_query("hit here");
opts.limit = Some(1);
opts.after = 2;
let e: Engine = Engine::new(&opts)?;
let mut scratch: Bytes = Bytes::with_capacity(65536);
let mut sink: Bytes = Bytes::with_capacity(65536);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer)?;
let streamed: Str = bytes_to_str(&sink)?;
assert_eq!(hit.matched_lines, 3);
assert!(streamed.contains(":65664:hit here"));
assert!(streamed.contains(":65665:hit here c1"));
assert!(streamed.contains(":65666:hit here c2"));
assert!(!streamed.contains("c3"));
let data: Vec<u8> = rt::sys::fs::read(&path)?;
let mut want_scratch: Bytes = Bytes::with_capacity(data.len() + 1);
rt::push_bytes(&mut want_scratch, &data);
let mut want: Bytes = Bytes::with_capacity(65536);
let mut want_ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = t_paint(&path, ":", false, false, false, true, true);
let whole: FileHit = search_whole(&path, &opts, &e, false, &want_scratch, &mut want, &mut want_ctx, &paint, file_shape(&opts))?;
assert_eq!(&*streamed, &*bytes_to_str(&want)?);
assert_eq!(whole.matched_lines, 3);
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn read_lean_loops_on_short_head_reads_until_8_kib_or_true_eof() {
rt::testing::check(|| {
{
let _layer_11 = rt::tasks::deterministic();
let _layer_12 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_short")?;
let big: Str = rt::path::join(&root, "big.txt");
let mut body: Vec<u8> = vec![65; 12000];
body[11999] = 90;
rt::sys::fs::write(&big, &body)?;
let mut into: Bytes = Bytes::with_capacity(64);
let load: Load = read_lean_step(big.as_bytes(), &mut into, 100, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!(matches!(close_load(load), LoadTag::Whole));
assert_eq!(into.len() as u64, 12000);
assert_eq!((&into)[11999], 90);
let small: Str = rt::path::join(&root, "small.txt");
let mut sbody: Vec<u8> = vec![66; 250];
sbody[249] = 89;
rt::sys::fs::write(&small, &sbody)?;
let sload: Load = read_lean_step(small.as_bytes(), &mut into, 100, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!(matches!(close_load(sload), LoadTag::Whole));
assert_eq!(into.len() as u64, 250);
assert_eq!((&into)[249], 89);
let bin: Str = rt::path::join(&root, "late.bin");
let mut bbody: Vec<u8> = vec![67; 20000];
bbody[5000] = 0;
rt::sys::fs::write(&bin, &bbody)?;
let bload: Load = read_lean_step(bin.as_bytes(), &mut into, 1000, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!(matches!(close_load(bload), LoadTag::Binary(..)));
assert_eq!(into.len() as u64, 8192);
rt::os::remove_all(&root)?;
Ok(())
}
});
}

/// Whether operand `i` of `o` is exactly text `want` (operands are raw bytes now).
pub(crate) fn root_is(o: &Options, i: u64, want: &str) -> bool {
&o.roots[i as usize] == want.as_bytes()
}

/// Whole-file output with colour control for `-o` tests.
pub fn whole_out_color(s: &str, opts: &Options, color: bool) -> Result<Str, rt::OneOf4<Errno, Malformed, NotFound, heme_regex::Refused>> {
let data: Vec<u8> = text(s);
let mut scratch: Bytes = Bytes::with_capacity(s.len() + 1);
rt::push_bytes(&mut scratch, &data);
let e: Engine = Engine::new(opts).map_err(rt::OneOf4::D)?;
let mut sink: Bytes = Bytes::with_capacity(256);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = make_paint(b"a.txt", opts, color, file_shape(opts));
let _hit: FileHit = search_whole("a.txt", opts, &e, color, &scratch, &mut sink, &mut ctx, &paint, file_shape(opts)).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok(bytes_to_str(&sink).map_err(rt::OneOf4::B)?)
}

/// Test `Stdio` stub returning `true` for stdout so `color_on` is tested without a pty.
pub struct FakeTty;
impl FakeTty {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for FakeTty {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
let _n: u64 = into.len() as u64;
Ok(0)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
let _n: u64 = bytes.len() as u64;
Ok(())
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
let _n: u64 = bytes.len() as u64;
Ok(())
}
fn eprintln(&self, s: &str) {
let _n: u64 = s.len() as u64;

}
fn is_tty(&self, fd: i32) -> bool {
fd == 1
}
}

pub struct FakePipe;
impl FakePipe {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for FakePipe {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
let _n: u64 = into.len() as u64;
Ok(0)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
let _n: u64 = bytes.len() as u64;
Ok(())
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
let _n: u64 = bytes.len() as u64;
Ok(())
}
fn eprintln(&self, s: &str) {
let _n: u64 = s.len() as u64;

}
fn is_tty(&self, fd: i32) -> bool {
let _f: i32 = fd;
false
}
}

pub(crate) fn bgrep_env_map(pairs: &[(Str, Str)]) -> EnvMap {
rt::EnvMap::from_in(EnvCase::Exact, pairs).ok().unwrap_or_else(|| rt::EnvMap::empty_in(EnvCase::Exact))
}

pub(crate) fn bgrep_env_map_xtermenv() -> EnvMap {
bgrep_env_map(&[(Str::lit("TERM"), Str::lit("xterm-256color"))])
}

pub struct XtermEnv;
impl XtermEnv {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for XtermEnv {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_xtermenv().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_xtermenv().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_xtermenv().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

pub(crate) fn bgrep_env_map_envnocolor() -> EnvMap {
bgrep_env_map(&[(Str::lit("NO_COLOR"), Str::lit("1")), (Str::lit("TERM"), Str::lit("xterm-256color"))])
}

pub struct EnvNoColor;
impl EnvNoColor {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EnvNoColor {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_envnocolor().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_envnocolor().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_envnocolor().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

pub(crate) fn bgrep_env_map_envnocolorempty() -> EnvMap {
bgrep_env_map(&[(Str::lit("NO_COLOR"), Str::new()), (Str::lit("TERM"), Str::lit("xterm-256color"))])
}

pub struct EnvNoColorEmpty;
impl EnvNoColorEmpty {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EnvNoColorEmpty {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_envnocolorempty().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_envnocolorempty().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_envnocolorempty().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

pub(crate) fn bgrep_env_map_envclicolorzero() -> EnvMap {
bgrep_env_map(&[(Str::lit("CLICOLOR"), Str::lit("0")), (Str::lit("TERM"), Str::lit("xterm-256color"))])
}

pub struct EnvCliColorZero;
impl EnvCliColorZero {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EnvCliColorZero {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_envclicolorzero().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_envclicolorzero().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_envclicolorzero().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

pub(crate) fn bgrep_env_map_envclicolorforce() -> EnvMap {
bgrep_env_map(&[(Str::lit("CLICOLOR_FORCE"), Str::lit("1")), (Str::lit("TERM"), Str::lit("xterm-256color"))])
}

pub struct EnvCliColorForce;
impl EnvCliColorForce {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EnvCliColorForce {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_envclicolorforce().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_envclicolorforce().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_envclicolorforce().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

#[test]
fn inner_literal_prefilter_matches_exact_spans_o_w_v_m_crlf_and_early_short_anchors() {
rt::testing::check(|| {
// Fixed-gap pair `[0-9]{4}-[0-9]{2}-[0-9]{2}`: early short anchor `12-2026-01-01`, markdown
// dashed rules `|---|---|`, multiple dates on one line, CRLF, and non-matching line.
let body: Str = Str::lit("|---|---|---|\n12-2026-01-01 and 2025-12-31\r\nno date 99-99-99\n2024-02-29");
let o_plain: Options = argv_opts(&[Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?;
assert_eq!(&*whole_out(&body, &o_plain)?, "a.txt:2:12-2026-01-01 and 2025-12-31\r\na.txt:4:2024-02-29\n");
let o_only: Options = argv_opts(&[Str::lit("-o"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?;
assert_eq!(&*whole_out(&body, &o_only)?, "a.txt:2:2026-01-01\na.txt:2:2025-12-31\na.txt:4:2024-02-29\n");
let o_inv: Options = argv_opts(&[Str::lit("-v"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?;
assert_eq!(&*whole_out(&body, &o_inv)?, "a.txt:1:|---|---|---|\na.txt:3:no date 99-99-99\n");
let o_lim: Options = argv_opts(&[Str::lit("-m"), Str::lit("1"), Str::lit("-o"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?;
assert_eq!(&*whole_out(&body, &o_lim)?, "a.txt:2:2026-01-01\na.txt:2:2025-12-31\n");
let o_cnt: Options = argv_opts(&[Str::lit("-c"), Str::lit("-o"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?;
assert_eq!(&*whole_out(&body, &o_cnt)?, "a.txt:3\n");
let o_word: Options = argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?;
assert_eq!(&*whole_out("x2026-01-01 2026-01-02 2026-01-03y\n", &o_word)?, "a.txt:1:2026-01-02\n");
// Rare single byte + trailing byte `\w+@\w+\.\w+`: skips decorator `@inline`, rejects `a@b`
// without dot, finds second `@` on a line when first has no dot (`foo@bar x@y.z`).
let emails: Str = Str::lit("@inline\nfn f() {}\nfoo@bar\nfoo@bar x@y.z\ncafé a_1@b2.io end\n");
let e_only: Options = argv_opts(&[Str::lit("-o"), Str::lit("\\w+@\\w+\\.\\w+")])?;
assert_eq!(&*whole_out(&emails, &e_only)?, "a.txt:4:x@y.z\na.txt:5:a_1@b2.io\n");
// Adjacent-class guarded single byte `[a-f0-9]{8}-[a-f0-9]{4}`: rejects `->` and `--`.
let uuids: Str = Str::lit("fn go() -> u64 { 1 - 2 }\nlet id = \"deadbeef-cafe\";\n1234567-1234\n");
let u_only: Options = argv_opts(&[Str::lit("-o"), Str::lit("[a-f0-9]{8}-[a-f0-9]{4}")])?;
assert_eq!(&*whole_out(&uuids, &u_only)?, "a.txt:2:deadbeef-cafe\n");
// Case-insensitive inner-literal prefilter and optional byte before anchor (`[0-9]{4}x?-[0-9]{2}`).
let fold_in: Str = Str::lit("nope\n123FOO456\n789foo012\n");
let f_only: Options = argv_opts(&[Str::lit("-i"), Str::lit("-o"), Str::lit("[0-9]+foo[0-9]+")])?;
assert_eq!(&*whole_out(&fold_in, &f_only)?, "a.txt:2:123FOO456\na.txt:3:789foo012\n");
let opt_in: Str = Str::lit("2026-12\n2026x-12\n2026y-12\n");
let opt_o: Options = argv_opts(&[Str::lit("-o"), Str::lit("[0-9]{4}x?-[0-9]{2}")])?;
assert_eq!(&*whole_out(&opt_in, &opt_o)?, "a.txt:1:2026-12\na.txt:2:2026x-12\n");
// Valid UTF-8 span on a line containing invalid UTF-8 matches cleanly (T1.6 ripgrep parity).
let mut bad: Vec<u8> = text("2026-12-07 ");
bad.push(0xff);
bad.push(10);
let m: heme_regex::Matcher = heme_regex::Matcher::compile_with_unicode("[0-9]{4}-[0-9]{2}-[0-9]{2}", &heme_regex::ascii(), heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let none: Option<u64> = None;
assert_eq!(scan_regex_prefilter(&bad, &m, &None, m.prefilter(), MatchFlags { fold: false, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none).lines.len() as u64, 1);
Ok(())
});
}

#[test]
fn inner_literal_prefilter_scans_past_256_byte_simd_block_boundaries() {
rt::testing::check(|| {
let mut buf_s: Bytes = Bytes::with_capacity(1200);
for _i in 0u64..300 {
rt::push_byte(&mut buf_s, 120);
}
rt::push_bytes(&mut buf_s, "\n2026-12-07\n".as_bytes());
for _i in 0u64..300 {
rt::push_bytes(&mut buf_s, "-> ".as_bytes());
}
rt::push_bytes(&mut buf_s, "\n0123abcd-ef45\n".as_bytes());
for _i in 0u64..300 {
rt::push_bytes(&mut buf_s, "@tag ".as_bytes());
}
rt::push_bytes(&mut buf_s, "\nhi user@example.org\n".as_bytes());
let data: Str = bytes_to_str(&buf_s)?;
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-o"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}")])?)?, "a.txt:2:2026-12-07\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-o"), Str::lit("[a-f0-9]{8}-[a-f0-9]{4}")])?)?, "a.txt:4:0123abcd-ef45\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-o"), Str::lit("\\w+@\\w+\\.\\w+")])?)?, "a.txt:6:user@example.org\n");
Ok(())
});
}

#[test]
fn find_fold_distinct_pair_search_matches_across_256_byte_blocks_mixed_case_digits_and_utf_8() {
rt::testing::check(|| {
let mut b: Bytes = Bytes::with_capacity(800);
for _i in 0u64..270 {
rt::push_bytes(&mut b, "café ".as_bytes());
}
rt::push_bytes(&mut b, "WaRnInG: ok\n".as_bytes());
for _i in 0u64..70 {
rt::push_byte(&mut b, 119);
}
rt::push_bytes(&mut b, "status:500\nAAA\n".as_bytes());
let d = &b[..];
let n1: Vec<u8> = text("warning");
let p1: u64 = find_fold(d, 0, d.len() as u64, &n1);
assert!(p1 < d.len() as u64 && d[p1 as usize] == 87);
let n2: Vec<u8> = text("STATUS:500");
let p2: u64 = find_fold(d, 0, d.len() as u64, &n2);
assert!(p2 < d.len() as u64 && d[p2 as usize] == 115);
let n3: Vec<u8> = text("aaa");
let p3: u64 = find_fold(d, 0, d.len() as u64, &n3);
assert!(p3 < d.len() as u64 && d[p3 as usize] == 65);
Ok(())
});
}

#[test]
fn adaptive_multi_literal_alternation_matches_past_info_heavy_utf_8_blocks_and_shared_first_bytes() {
rt::testing::check(|| {
let mut b: Bytes = Bytes::with_capacity(4096);
for _i in 0u64..24 {
rt::push_bytes(&mut b, "{\"ts\":\"2026-12-07T12:00:00Z\",\"level\":\"INFO\",\"msg\":\"café — ok\"}\n".as_bytes());
}
rt::push_bytes(&mut b, "{\"level\":\"FATAL\",\"msg\":\"REFUSED\"}\n".as_bytes());
rt::push_bytes(&mut b, "{\"level\":\"WARN\",\"msg\":\"DENIED\"}\n".as_bytes());
let data: Str = bytes_to_str(&b)?;
let o_only: Options = argv_opts(&[Str::lit("-o"), Str::lit("ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED")])?;
assert_eq!(&*whole_out(&data, &o_only)?, "a.txt:25:FATAL\na.txt:25:REFUSED\na.txt:26:WARN\na.txt:26:DENIED\n");
let o_cnt: Options = argv_opts(&[Str::lit("-c"), Str::lit("ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED")])?;
assert_eq!(&*whole_out(&data, &o_cnt)?, "a.txt:2\n");
// Shared first bytes (`FA`, `FE`, `FO`, `FI`, `FU` + `BA`) exercise slot sentinel 255.
let shared: Options = argv_opts(&[Str::lit("-o"), Str::lit("FALL|FELL|FILL|FOLL|FULL|BALL")])?;
assert_eq!(&*whole_out("ok FULL and FALL and BALL\n", &shared)?, "a.txt:1:FULL\na.txt:1:FALL\na.txt:1:BALL\n");
Ok(())
});
}

/// Compares two `Scan` results line-for-line (and span-for-span when `check_spans` is true).
pub fn scans_equal(a: &Scan, b: &Scan, check_spans: bool) -> bool {
if a.binary != b.binary || a.lines.len() != b.lines.len() {
return false;
}
for i in 0..a.lines.len() as u64 {
let la = &a.lines[i as usize];
let lb = &b.lines[i as usize];
if la.number != lb.number || la.start != lb.start || la.text_end != lb.text_end || la.full_end != lb.full_end {
return false;
}
if check_spans {
if la.matches.len() != lb.matches.len() {
return false;
}
for k in 0..la.matches.len() as u64 {
if la.matches[k as usize].start != lb.matches[k as usize].start || la.matches[k as usize].end != lb.matches[k as usize].end {
return false;
}
}
}
}
true
}

#[test]
fn p0_2_p0_3_and_class_repeat_patterns_never_suffer_string_scraped_false_negatives() {
rt::testing::check(|| {
// P0-2: \x41 must match 'A', not require literal "41".
assert_eq!(&*whole_out("aA\na41\n", &argv_opts(&[Str::lit("a\\x41")])?)?, "a.txt:1:aA\n");
assert_eq!(&*whole_out("aA\na41\n", &argv_opts(&[Str::lit("-o"), Str::lit("a\\x41")])?)?, "a.txt:1:aA\n");
// P0-3: ')' inside [^)] must not close the outer group and promote optional "bar" to required.
assert_eq!(&*whole_out("foo\nfoo(xbar)\nbar\n", &argv_opts(&[Str::lit("foo([^)]+bar)?")])?)?, "a.txt:1:foo\na.txt:2:foo(xbar)\n");
assert_eq!(&*whole_out("foo\nfoo(xbar)\n", &argv_opts(&[Str::lit("-o"), Str::lit("foo([^)]+bar)?")])?)?, "a.txt:1:foo\na.txt:2:foo(xbar\n");
// Non-nested '[' inside character class and bounded repeat.
assert_eq!(&*whole_out("[\na\nb\n", &argv_opts(&[Str::lit("[a\\[]")])?)?, "a.txt:1:[\na.txt:2:a\n");
assert_eq!(&*whole_out("a\naa\naaa\nb\n", &argv_opts(&[Str::lit("-o"), Str::lit("a{1,2}")])?)?, "a.txt:1:a\na.txt:2:aa\na.txt:3:aa\na.txt:3:a\n");
Ok(())
});
}

#[test]
fn p1_12_w_alternation_picks_the_longest_word_valid_branch_instead_of_skipping_shorter_valid_ones() {
rt::testing::check(|| {
// Small alternation (alt_next_each, <= 3 branches), both branch orders.
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("foo|foo-")])?)?, "a.txt:1:foo-bar\n");
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo-|foo")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("foo- bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("foo- bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo-|foo")])?)?, "a.txt:1:foo-\n");
assert_eq!(&*whole_out("xfoo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("foo|foo-")])?)?, "");
// Larger alternation (alt_next_dispatch -> alt_at, >= 4 branches, shared 'f' slot = 255).
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-|bar|baz|qux|quux")])?)?, "a.txt:1:foo\na.txt:1:bar\n");
assert_eq!(&*whole_out("foo- bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-|bar|baz|qux|quux")])?)?, "a.txt:1:foo\na.txt:1:bar\n");
assert_eq!(&*whole_out("foo- bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo-|foo|bar|baz|qux|quux")])?)?, "a.txt:1:foo-\na.txt:1:bar\n");
assert_eq!(&*whole_out("foo-nope\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-|bar|baz|qux|quux")])?)?, "a.txt:1:foo\n");
// Case-folded -i -w alternation across both orders.
assert_eq!(&*whole_out("FOO-bar\n", &argv_opts(&[Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-")])?)?, "a.txt:1:FOO\n");
Ok(())
});
}

#[test]
fn smart_case_decodes_hex_escapes_xhh_and_x_h_instead_of_checking_hex_digit_case() {
rt::testing::check(|| {
assert!(argv_opts(&[Str::lit("-S"), Str::lit("\\x6A")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("\\x{6A}")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x4A")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x4a")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x{4A}")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("-F"), Str::lit("\\x6A")])?.ignore_case);
// Malformed hex escapes are refused by regex.analyze, keeping -S case-sensitive so Engine.new reports exact byte offsets.
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x4G")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x{6G}")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x{4g}")])?.ignore_case);
let bad_hex: Options = argv_opts(&[Str::lit("-S"), Str::lit("\\x{4g}")])?;
assert!((match 'try_21: {
let _ = match Engine::new(&bad_hex) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
// Note: pkg/regex does not case-fold \xHH atoms themselves, so pair with literal 'a' to verify
// that -S keeps folding enabled for \x6A and disables it for \x4A.
assert_eq!(&*whole_out("jA\nja\n", &argv_opts(&[Str::lit("-S"), Str::lit("\\x6Aa")])?)?, "a.txt:1:jA\na.txt:2:ja\n");
assert_eq!(&*whole_out("JA\nJa\n", &argv_opts(&[Str::lit("-S"), Str::lit("\\x4Aa")])?)?, "a.txt:2:Ja\n");
Ok(())
});
}

#[test]
fn folded_next_byte_hit_after_fold_and_altplan_set_range_mode_2_promotion_across_256b_blocks() {
rt::testing::check(|| {
// 1. Folded single-byte prefilter (anchor.fold == true) and after_fold == true past 256B blocks.
let mq: heme_regex::Matcher = heme_regex::Matcher::compile_with_unicode("(?i)[0-9]+q[0-9]+", &heme_regex::ascii(), heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
match mq.prefilter() {
heme_regex::Prefilter::Byte { anchor, .. } => { assert!(anchor.fold); },
_ => { assert!(false); },
}
let ma: heme_regex::Matcher = heme_regex::Matcher::compile_with_unicode("(?i)[0-9]+@[0-9]+z", &heme_regex::ascii(), heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
match ma.prefilter() {
heme_regex::Prefilter::Byte { has_after, after_fold, .. } => { assert!(has_after && after_fold); },
_ => { assert!(false); },
}
let mut b: Bytes = Bytes::with_capacity(1400);
for _i in 0u64..300 {
rt::push_byte(&mut b, 120);
}
rt::push_bytes(&mut b, "\n9Q8\n".as_bytes());
for _i in 0u64..270 {
rt::push_bytes(&mut b, "a@b ".as_bytes());
}
rt::push_bytes(&mut b, "\n1@2Z\n3@4z\n5@6w\n".as_bytes());
let d = &b[..];
let none: Option<u64> = None;
let fl: MatchFlags = MatchFlags { fold: true, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX };
assert!(scans_equal(&scan_regex_prefilter(d, &mq, &None, mq.prefilter(), fl, none), &scan_regex_all(d, &mq, &None, fl, none), true));
assert!(scans_equal(&scan_regex_prefilter(d, &ma, &None, ma.prefilter(), fl, none), &scan_regex_all(d, &ma, &None, fl, none), true));
assert_eq!(scan_regex_prefilter(d, &mq, &None, mq.prefilter(), fl, none).lines.len() as u64, 1);
assert_eq!(scan_regex_prefilter(d, &ma, &None, ma.prefilter(), fl, none).lines.len() as u64, 2);
// 2. AltPlan 2-column (block_set5_range, has_rng2 == false) and 3-column (block_set5_range2,
// has_rng2 == true) flooded past 16 x 256B false-positive blocks to trigger mode 0 -> 1 -> 2.
let p2: AltPlan = AltPlan::build(&vec![text("QA"), text("QB"), text("QC"), text("QD"), text("RA"), text("RB")], false);
match p2.set_range {
Some(sr) => { assert!(!sr.has_rng2); },
None => { assert!(false); },
}
let p3: AltPlan = AltPlan::build(&vec![text("ERR"), text("WARN"), text("FATAL"), text("PANIC"), text("TIMEOUT"), text("REFUSED"), text("CORRUPT"), text("DENIED")], false);
match p3.set_range {
Some(sr) => { assert!(sr.has_rng2); },
None => { assert!(false); },
}
let mut flood: Bytes = Bytes::with_capacity(6000);
// Repeated "QE" collides with set {Q,R} + range [A..D]? Use "QD" avoided via "Q@" / "RC" (R in {Q,R}, C in [A..D] but RC not a needle!)
for _i in 0u64..1600 {
rt::push_bytes(&mut flood, "RC ".as_bytes());
}
rt::push_bytes(&mut flood, "\nhit QA and RB\n".as_bytes());
let fd = &flood[..];
let r2: Scan = scan_alternation_plan(fd, &p2, MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(r2.lines.len() == 1 && r2.lines[0].matches.len() == 2);
let mut flood3: Bytes = Bytes::with_capacity(6000);
for _i in 0u64..80 {
rt::push_bytes(&mut flood3, "INFO AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO\n".as_bytes());
}
rt::push_bytes(&mut flood3, "end FATAL and DENIED!\n".as_bytes());
let fd3 = &flood3[..];
let r3: Scan = scan_alternation_plan(fd3, &p3, MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(r3.lines.len() == 1 && r3.lines[0].matches.len() == 2);
Ok(())
});
}

#[test]
fn differential_scan_regex_prefilter_and_engine_match_scan_regex_all_on_256b_haystacks() {
rt::testing::check(|| {
let mut hb: Bytes = Bytes::with_capacity(4096);
for _i in 0u64..64 {
rt::push_byte(&mut hb, 97);
}
rt::push_bytes(&mut hb, "\naA a41 foo foo(xbar) foo(x)bar foo-bar foo- bar\r\n".as_bytes());
for _i in 0u64..90 {
rt::push_bytes(&mut hb, "café -> @tag ".as_bytes());
}
rt::push_bytes(&mut hb, "\n12-2026-01-01 x2026-01-02y 2025-12-31\n".as_bytes());
for _i in 0u64..120 {
rt::push_bytes(&mut hb, "INFO RC ".as_bytes());
}
rt::push_bytes(&mut hb, "\nuser@example.org a@b 9Q8 1q2 7@8Z 7@8z 123FOO456 789foo012\n".as_bytes());
rt::push_bytes(&mut hb, "deadbeef-cafe xdeadbeef-cafey QA RB FATAL DENIED J j [ a aa aaa".as_bytes());
let data = &hb[..];
let pats: [Str; 12] = [Str::lit("a\\x41"), Str::lit("foo([^)]+bar)?"), Str::lit("foo|foo-"), Str::lit("foo-|foo"), Str::lit("foo|foo-|bar|baz|qux|quux"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}"), Str::lit("\\w+@\\w+\\.\\w+"), Str::lit("[a-f0-9]{8}-[a-f0-9]{4}"), Str::lit("[0-9]+foo[0-9]+"), Str::lit("[0-9]+q[0-9]+"), Str::lit("[0-9]+@[0-9]+z"), Str::lit("ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED")];
let none: Option<u64> = None;
for pi in 0u64..12 {
let pat = &pats[pi as usize];
for fi in 0u64..2 {
let fold: bool = fi == 1;
for wi in 0u64..2 {
let word: bool = wi == 1;
let m: heme_regex::Matcher = if fold {
heme_regex::Matcher::compile_with_unicode(&rt::text(&[&"(?i)", &pat]), &heme_regex::ascii(), heme_regex::CompileOptions { word, unicode: true, ucp: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?
} else {
heme_regex::Matcher::compile_with_unicode(pat, &heme_regex::ascii(), heme_regex::CompileOptions { word, unicode: true, ucp: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?
};
for si in 0u64..2 {
let spans: bool = si == 1;
let flags: MatchFlags = MatchFlags { fold, word, spans, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX };
let oracle_dfa: Scan = scan_regex_all(data, &m, &None, flags, none);
let pf_got: Scan = scan_regex_prefilter(data, &m, &None, m.prefilter(), flags, none);
assert!(scans_equal(&pf_got, &oracle_dfa, spans));
let mut o: Options = Options::new();
o.query = rt::owned(&pat);
o.ignore_case = fold;
o.word = word;
let eng: Engine = Engine::new(&o)?;
let eng_got: Scan = scan_block(data, &o, &eng, none, spans)?;
let lf_flags: MatchFlags = MatchFlags { fold, word, spans, pike_spans: spans && pattern_needs_pike_spans(pat), crlf: false, ascii_fold: false, anchor_hit: u64::MAX };
let oracle_lf: Scan = scan_regex_all(data, &m, &None, lf_flags, none);
assert!(scans_equal(&eng_got, &oracle_lf, spans));
}
}
}
}
Ok(())
});
}

#[test]
fn non_literal_regex_w_keeps_longest_word_valid_match_when_longest_fails_right_edge() {
rt::testing::check(|| {
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("foo|foo-?")])?)?, "a.txt:1:foo-bar\n");
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-?")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("foo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo-?|foo")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("foo-\n", &argv_opts(&[Str::lit("-w"), Str::lit("foo|foo-?")])?)?, "a.txt:1:foo-\n");
assert_eq!(&*whole_out("foo-\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-?")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("foo-\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo-?|foo")])?)?, "a.txt:1:foo-\n");
assert_eq!(&*whole_out("foo-baz foo\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-?")])?)?, "a.txt:1:foo\na.txt:1:foo\n");
assert_eq!(&*whole_out("abc-def\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("[a-z]+-?")])?)?, "a.txt:1:abc\na.txt:1:def\n");
assert_eq!(&*whole_out("aaa-b\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("a+|a+-")])?)?, "a.txt:1:aaa\n");
assert_eq!(&*whole_out("foo(xbarz\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("foo([^)]+bar)?")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("a-b-c\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("a|a-|a-b|a-b-")])?)?, "a.txt:1:a\n");
assert_eq!(&*whole_out("a-b-c\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("a-b-|a-b|a-|a")])?)?, "a.txt:1:a-b\n");
assert_eq!(&*whole_out("foo-bar foo\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("^foo-?")])?)?, "a.txt:1:foo\n");
assert_eq!(&*whole_out("xfoo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("foo|foo-?")])?)?, "");
assert_eq!(&*whole_out("FOO-bar\n", &argv_opts(&[Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foo-?")])?)?, "a.txt:1:FOO\n");
let no_spans: Scan = regex_scan_flags("foo-bar\n", "foo|foo-?", MatchFlags { fold: false, word: true, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert!(no_spans.lines.len() == 1 && no_spans.lines[0].matches.is_empty());
let empty_ok: Scan = regex_scan_flags("-bar\n", "-?", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert!(empty_ok.lines.len() == 1 && empty_ok.lines[0].matches.len() == 1 && empty_ok.lines[0].matches[0].start == 0 && empty_ok.lines[0].matches[0].end == 0);
let empty_no: Scan = regex_scan_flags("ab\n", "a*", MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX })?;
assert_eq!(empty_no.lines.len() as u64, 0);
Ok(())
});
}

#[test]
fn altplan_skips_empty_needles_without_out_of_bounds_read_in_alt_at() {
rt::testing::check(|| {
let none: Option<u64> = None;
let plan: AltPlan = AltPlan::build(&vec![text(""), text("foo"), text("foo-"), text("bar"), text("baz")], false);
assert!(!plan.each);
let data: Vec<u8> = text("foo-bar foo- baz\n");
let r_plain: Scan = scan_alternation_plan(&data, &plan, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(r_plain.lines.len() == 1 && r_plain.lines[0].matches.len() == 4);
let r_word: Scan = scan_alternation_plan(&data, &plan, MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(r_word.lines.len() == 1 && r_word.lines[0].matches.len() == 4);
assert!(r_word.lines[0].matches[0].start == 0 && r_word.lines[0].matches[0].end == 3);
assert!(r_word.lines[0].matches[1].start == 4 && r_word.lines[0].matches[1].end == 7);
assert!(r_word.lines[0].matches[2].start == 8 && r_word.lines[0].matches[2].end == 11);
assert!(r_word.lines[0].matches[3].start == 13 && r_word.lines[0].matches[3].end == 16);
let plan_fold: AltPlan = AltPlan::build(&vec![text(""), text("foo"), text("foo-"), text("bar"), text("baz")], true);
let df: Vec<u8> = text("FOO-bar FOO- BAZ\n");
let r_fold: Scan = scan_alternation_plan(&df, &plan_fold, MatchFlags { fold: true, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(r_fold.lines.len() == 1 && r_fold.lines[0].matches.len() == 4);
let all_empty: AltPlan = AltPlan::build(&vec![text(""), text("")], false);
assert_eq!(scan_alternation_plan(&data, &all_empty, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none).lines.len() as u64, 0);
Ok(())
});
}

pub(crate) fn spy_bad() -> IoError {
rt::sys::io(IoKind::Invalid, "")
}

pub(crate) fn spy_inc(c: &std::sync::Arc<rt::sync::Mutex<[u64; 4]>>, i: u64) {
(|a: &mut [u64; 4]| -> ()  {
a[i as usize] = a[i as usize] + 1;
})(&mut *c.lock());
}

pub(crate) fn spy_fmt(c: &std::sync::Arc<rt::sync::Mutex<[u64; 4]>>) -> Str {
let mut a: [u64; 4] = [0, 0, 0, 0];
(|x: &mut [u64; 4]| -> ()  {
a = [x[0], x[1], x[2], x[3]];
})(&mut *c.lock());
rt::text(&[&a[0], &",", &a[1], &",", &a[2], &",", &a[3]])
}

pub(crate) fn build_spy_memfs() -> MemFs {
let mut fs: MemFs = rt::MemFs::new();
let _ = match 'try_33: {
for &d in ["/r/.git", "/r/a", "/r/b/sub", "/r/empty", "/a", "/b/dir"].iter() {
match rt::MemFs::make_dir_all(&mut fs, d) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
}
match rt::MemFs::write(&mut fs, "/r/.gitignore", &text("*.tmp\n")) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
match rt::MemFs::write(&mut fs, "/r/a/.gitignore", &text("drop.txt\n")) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
for &f in ["/r/a/drop.txt", "/r/a/keep.txt", "/r/b/z.txt", "/r/b/a.txt", "/r/b/skip.tmp", "/r/b/sub/m.txt", "/b/real.txt", "/b/dir/inner.txt"].iter() {
match rt::MemFs::write(&mut fs, f, &text("needle\n")) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
}
for ln in [(Str::lit("/b/link2"), Str::lit("real.txt")), (Str::lit("/a/chain"), Str::lit("../b/link2")), (Str::lit("/link_dir"), Str::lit("/b/dir")), (Str::lit("/b/dir/nested_file"), Str::lit("/b/real.txt")), (Str::lit("/b/dir/nested_cycle"), Str::lit("/b")), (Str::lit("/broken"), Str::lit("/missing")), (Str::lit("/loop_a"), Str::lit("/loop_b")), (Str::lit("/loop_b"), Str::lit("/loop_a"))].iter() {
match rt::MemFs::symlink(&mut fs, &ln.0, &ln.1) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
}
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
fs
}

/// Read-only in-memory `Fs` fixture: follows symlinks on `list`/`read_text` (sorted `list`), keeps
/// `lstat` on `stat`, and exposes `(list, stat, exists, read_text)` counts via `read_link("@counts")`.
pub struct WalkSpyFs {
fs: MemFs,
c: std::sync::Arc<rt::sync::Mutex<[u64; 4]>>,
}
impl WalkSpyFs {
pub fn provide() -> rt::service::Provided {
let fs = build_spy_memfs();
let c = std::sync::Arc::new(rt::sync::Mutex::new([0, 0, 0, 0]));
let layer = std::sync::Arc::new(Self { fs, c });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for WalkSpyFs {
fn read(&self, _p: &str) -> Result<Vec<u8>, IoError> {
Err(spy_bad())
}
fn read_into(&self, _p: &str, _into: &mut Bytes) -> Result<(), IoError> {
Err(spy_bad())
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
spy_inc(&self.c, 3);
rt::MemFs::read_text(&self.fs, &rt::MemFs::resolve(&self.fs, path).map_err(rt::OneOf2::A)?)
}
fn write(&self, _p: &str, _b: &Vec<u8>) -> Result<(), IoError> {
Err(spy_bad())
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
spy_inc(&self.c, 0);
let mut out: Vec<DirEntry> = rt::MemFs::list(&self.fs, &rt::MemFs::resolve(&self.fs, dir)?)?;
rt::sure(rt::vec_::sort_by(&mut out, |a: &DirEntry, b: &DirEntry| -> Result<_, std::convert::Infallible> { Ok(a.name.cmp(&b.name)) }));
Ok(out)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
spy_inc(&self.c, 1);
rt::MemFs::stat(&self.fs, path)
}
fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
Err(spy_bad())
}
fn remove(&self, _p: &str) -> Result<(), IoError> {
Err(spy_bad())
}
fn rename(&self, _f: &str, _t: &str) -> Result<(), IoError> {
Err(spy_bad())
}
fn create_dir_mode(&self, _p: &str, _m: u32) -> Result<(), IoError> {
Err(spy_bad())
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
if path == "@counts" {
Ok(spy_fmt(&self.c))
} else {
rt::MemFs::read_link(&self.fs, path)
}
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::MemFs::resolve(&self.fs, path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
spy_inc(&self.c, 2);
rt::MemFs::exists(&self.fs, path)
}
fn make_dir_all(&self, _p: &str) -> Result<(), IoError> {
Err(spy_bad())
}
fn remove_tree(&self, _p: &str) -> Result<(), IoError> {
Err(spy_bad())
}
fn open(&self, _p: &str, _h: OpenHow) -> Result<Fd, IoError> {
Err(spy_bad())
}
fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
Err(spy_bad())
}
fn write_all(&self, _fd: Fd, _b: &[u8]) -> Result<(), IoError> {
Err(spy_bad())
}
fn sync(&self, _fd: Fd, _h: SyncMode) -> Result<(), IoError> {
Err(spy_bad())
}
fn lock(&self, _fd: Fd, _h: FlockMode) -> Result<(), IoError> {
Err(spy_bad())
}
fn size(&self, _fd: Fd) -> Result<u64, IoError> {
Err(spy_bad())
}
fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
Err(spy_bad())
}
fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
Err(spy_bad())
}
fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
Err(spy_bad())
}
fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
(0, 0)
}
fn copy_file_with(&self, _from: &str, _to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
Err(spy_bad())
}
fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
None
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
let _ = rt::os::into_raw(fd);
Err(spy_bad())
}
fn open_mode_os(&self, _p: &OsPath, _h: OpenHow, _m: u32) -> Result<Fd, IoError> {
Err(spy_bad())
}
fn read_into_os(&self, _p: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
Err(spy_bad())
}
fn write_os(&self, _p: &OsPath, _b: &Vec<u8>) -> Result<(), IoError> {
Err(spy_bad())
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
spy_inc(&self.c, 1);
rt::MemFs::stat(&self.fs, &rt::sys::os_path_vkey(path)?)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
spy_inc(&self.c, 1);
rt::MemFs::stat(&self.fs, &rt::MemFs::resolve(&self.fs, &rt::sys::os_path_vkey(path)?)?)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
spy_inc(&self.c, 2);
rt::MemFs::exists(&self.fs, &rt::sys::os_path_vkey(path)?)
}
fn remove_os(&self, _p: &OsPath) -> Result<(), IoError> {
Err(spy_bad())
}
fn rename_os(&self, _f: &OsPath, _t: &OsPath) -> Result<(), IoError> {
Err(spy_bad())
}
fn link_os(&self, _f: &OsPath, _t: &OsPath) -> Result<(), IoError> {
Err(spy_bad())
}
fn create_dir_mode_os(&self, _p: &OsPath, _m: u32) -> Result<(), IoError> {
Err(spy_bad())
}
fn sync_dir_os(&self, _d: &OsPath) -> Result<(), IoError> {
Err(spy_bad())
}
fn mmap_ro_os(&self, _p: &OsPath) -> Result<ReadMap, IoError> {
Err(spy_bad())
}
fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
Err(spy_bad())
}
fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
Err(spy_bad())
}
}

/// Runs sequential `pkg/walk` + `search_one_seq` over `root` as the `-j1` reference oracle.
pub(crate) fn run_seq_dir(root: &str, opts: &Options, color: bool) -> Result<(bool, bool, Totals, Str), rt::OneOf4<Errno, Malformed, NotFound, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf4::D)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut scratch: Bytes = Bytes::with_capacity(4096);
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let mut st_run: RunResult = RunResult { matched: false, had_error: false, quiet: opts.quiet };
let wo: heme_walk::Options = {
let _layer_37 = EmptyEnv::provide();

walk_opts(&vec![rt::owned(&root)], opts, heme_walk::GitIgnorePolicy::RepoOnly)
};
let mut w: heme_walk::Walk = heme_walk::Walk::new(wo);
loop {
let next_ev: Option<heme_walk::Entry> = w.next();
if matches!(w.bad, Some(_)) {
st_run.had_error = true;
w.bad = None;
}
let ev: heme_walk::Entry = match next_ev {
Some(x) => x,
None => break,
};
if !entry_allowed(&ev, &opts.globs) {
continue;
}
if search_one_seq(ev.path.to_str_lossy().as_bytes(), opts, &e, color, PathOrigin::Walked, &mut totals, &mut st_run, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })? {
st_run.matched = true;
if opts.stop_on_match() {
break;
}
}
}
if matches!(w.bad, Some(_)) {
st_run.had_error = true;
w.bad = None;
}
Ok((st_run.matched, st_run.had_error, totals, bytes_to_str(&sink).map_err(rt::OneOf4::B)?))
}

/// Runs the production `DirFd` + `scope`/`fork` parallel tree walker over `root` with `workers`.
pub(crate) fn run_par_dir(root: &str, opts: &Options, color: bool, workers: u64) -> Result<(bool, bool, Totals, Str), rt::OneOf3<Errno, Malformed, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf3::C)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let excludes: Vec<heme_walk::Glob> = walk_excludes(&opts.globs);
let out: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &excludes, opts, &e, color, workers, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((out.matched, out.had_error, totals, bytes_to_str(&sink).map_err(rt::OneOf3::B)?))
}

pub(crate) fn totals_eq(a: Totals, b: Totals) -> bool {
a.searches == b.searches && a.matched_files == b.matched_files && a.bytes == b.bytes && a.lines == b.lines && a.matches == b.matches
}

pub(crate) fn par_parity_ok(root: &str, argv: &Vec<Str>) -> Result<bool, rt::OneOf5<Errno, Fault, Malformed, NotFound, heme_regex::Refused>> {
let mut opts: Options = parse_argv(argv).map_err(rt::OneOf5::B)?;
if matches!(opts.sort_mode, SortMode::None) {
opts.sort_mode = SortMode::Path;
}
let color: bool = matches!(opts.color, ColorMode::Always);
let (m1, err1, t1, o1) = run_seq_dir(root, &opts, color).map_err(|e| match e { rt::OneOf4::A(e) => rt::OneOf5::A(e), rt::OneOf4::B(e) => rt::OneOf5::C(e), rt::OneOf4::C(e) => rt::OneOf5::D(e), rt::OneOf4::D(e) => rt::OneOf5::E(e) })?;
let widths: [u64; 4] = [1, 2, 4, 8];
for k in 0u64..4 {
let w: u64 = widths[k as usize];
let (mw, errw, tw, ow) = run_par_dir(root, &opts, color, w).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::A(e), rt::OneOf3::B(e) => rt::OneOf5::C(e), rt::OneOf3::C(e) => rt::OneOf5::E(e) })?;
let out_same: bool = if opts.json {
strip_json_elapsed(&ow).map_err(rt::OneOf5::C)? == strip_json_elapsed(&o1).map_err(rt::OneOf5::C)?
} else {
ow == o1
};
if mw != m1 || !out_same {
return Ok(false);
}
if !opts.stop_on_match() && errw != err1 {
return Ok(false);
}
if !opts.stop_on_match() {
if !opts.json && (matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)) {
if tw.searches != t1.searches || tw.matched_files != t1.matched_files || tw.lines != t1.lines || t1.bytes > tw.bytes {
return Ok(false);
}
} else if !totals_eq(tw, t1) {
return Ok(false);
}
}
}
Ok(true)
}

pub(crate) fn window_out_for(data: &[u8], opts: &Options, color: bool, workers: u64) -> Result<(StreamState, Str), rt::OneOf4<Errno, Malformed, NotFound, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf4::D)?;
let shape: Shape = file_shape(opts);
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::with_capacity(4096);
if workers == 1 {
let mut ctx: Ctx = Ctx::new(0, 0);
let paint: Paint = make_paint(b"big.log", opts, color, shape);
stream_part(b"big.log", opts, &e, &mut st, &mut sink, &mut ctx, &paint, shape, data).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
} else {
for part in stream_window_par(b"big.log", opts, &e, workers, &mut st, &mut sink, HeadingGap::First, color, shape, data).map_err(rt::OneOf4::A)?.iter() {
if !part.is_empty() {
rt::push_bytes(&mut sink, part);
}
}
}
if !matches!(shape, Shape::Quiet) {
if opts.json {
if st.started {
json_end_stats(&mut sink, b"big.log", hit_search(st, data.len() as u64), st.matched_lines, st.matches, None, 0, 0, true);
}
} else if matches!(opts.mode, Mode::Count) {
if st.matched_lines > 0 {
push_count(&mut sink, b"big.log", count_value_for(opts, st.matched_lines, st.matches), opts, false);
}
} else if matches!(opts.mode, Mode::List) {
if st.matched_lines > 0 {
push_path(&mut sink, b"big.log", opts, false);
}
}
}
Ok((st, bytes_to_str(&sink).map_err(rt::OneOf4::B)?))
}

pub(crate) fn huge_file_run(path: &str, argv: &Vec<Str>, threads: u64) -> Result<(FileHit, Str), rt::OneOf5<Errno, Fault, Malformed, NotFound, heme_regex::Refused>> {
let mut opts: Options = parse_argv(argv).map_err(rt::OneOf5::B)?;
opts.threads = threads;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf5::E)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut carry: Bytes = Bytes::new();
let load: Load = read_lean(path.as_bytes(), &mut carry, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = make_paint(path.as_bytes(), &opts, color, file_shape(&opts));
match load {
Load::Huge { fd, size } => {
let hit: FileHit = search_huge(path.as_bytes(), &opts, &e, fd, size, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, shape, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf5::A(e), rt::OneOf2::B(e) => rt::OneOf5::D(e) })?;
Ok((hit, bytes_to_str(&sink).map_err(rt::OneOf5::C)?))
},
Load::HugeBom { fd, .. } => {
rt::os::close_quiet(fd);
Err(rt::OneOf5::D(NotFound {  }))
},
Load::Binary { .. } | Load::Whole | Load::Failed(..) => Err(rt::OneOf5::D(NotFound {  })),
}
}

/// Normalizes `"elapsed":{...}` objects inside JSON streams so byte-for-byte parity tests compare
/// every field (including exact `bytes_printed`, `binary_offset`, and submatches) across runs.
pub(crate) fn strip_json_elapsed(s: &str) -> Result<Str, Malformed> {
let needle: Str = Str::lit("\"elapsed\":{");
let mut out: Bytes = Bytes::with_capacity(s.len());
let mut i: u64 = 0;
while i < s.len() as u64 {
let hit: u64 = rt::bytes::find(s.as_bytes(), i, s.len() as u64, needle.as_bytes());
if hit >= s.len() as u64 {
rt::push_bytes(&mut out, (&s[i as usize..s.len()]).as_bytes());
break;
}
rt::push_bytes(&mut out, (&s[i as usize..(hit + needle.len() as u64) as usize]).as_bytes());
let close: u64 = rt::bytes::find_byte(s.as_bytes(), hit + needle.len() as u64, s.len() as u64, 125);
if close >= s.len() as u64 {
rt::push_bytes(&mut out, (&s[(hit + needle.len() as u64) as usize..s.len()]).as_bytes());
break;
}
rt::push_byte(&mut out, 125);
i = close + 1;
}
bytes_to_str(&out)
}

/// Checks that every non-empty line in a `--json` per-file stream parses as JSON, starts with
/// `begin`, and ends with `end` (never a raw count or path tail).
pub(crate) fn valid_json_stream(out: &str) -> bool {
let lines: Vec<Str> = rt::text::split(out, "\n");
let mut non_empty: Vec<Str> = Vec::new();
for i in 0..lines.len() as u64 {
if !lines[i as usize].is_empty() {
non_empty.push(lines[i as usize].clone());
}
}
if non_empty.len() < 3 {
return false;
}
if !non_empty[0].contains("\"type\":\"begin\"") {
return false;
}
if !non_empty[non_empty.len() - 1].contains("\"type\":\"end\"") {
return false;
}
for i in 0..non_empty.len() as u64 {
let ok: bool = match 'try_44: {
let _ = match rt::json::decode::<Value>(&non_empty[i as usize]) { Ok(v) => v, Err(e) => break 'try_44 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Bad { .. }) => false, };
if !ok {
return false;
}
}
true
}

#[test]
fn read_lean_at_and_read_lean_step_clear_into_on_load_failed() {
rt::testing::check(|| {
{
let _layer_47 = rt::sys::SystemFs::provide();

let tmp_root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_lean_dir")?;
let end_45__ = 'defer_45: {
let tmp_dir: DirFd = match rt::DirFd::open_dir(&tmp_root) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
let mut tmp_dir_scope = Scoped::new(tmp_dir, rt::DirFd::close_quiet);
let tmp_dir = &mut *tmp_dir_scope;
let mut buf: Bytes = Bytes::new();
rt::push_bytes(&mut buf, "stale".as_bytes());
// Opening "." with O_RDONLY succeeds on Linux, then read() fails with EISDIR.
let dot_cstr: Bytes = heme_walk::new_cstr(".");
let load: Load = read_lean_in_dir(tmp_dir, &dot_cstr, 0, 1, &mut buf, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!(matches!(close_load(load), LoadTag::Failed(..)) && buf.is_empty());
let mut buf2: Bytes = Bytes::new();
rt::push_bytes(&mut buf2, "stale".as_bytes());
let load2: Load = read_lean_step(tmp_root.as_bytes(), &mut buf2, 64, ReadPolicy { binary: BinaryScan::Check, encoding: Encoding::Auto, known_size: None, expect_reg: false });
assert!(matches!(close_load(load2), LoadTag::Failed(..)) && buf2.is_empty());
Ok(())
};
{
let _ = match 'try_46: {
match rt::sys::fs::remove_tree(&tmp_root) { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_45__
}
});
}

#[test]
fn default_unicode_regex_matches_mixed_utf_8_emails_digits_spaces_and_respects_u() {
rt::testing::check(|| {
let sample: Str = Str::lit("café@résumé.fr\nnaïve@über.de\nиван@пример.рф\n太郎@日本.jp\nplain@example.com\nfoo²@bar.io\n");
let uni: Str = whole_out(&sample, &argv_opts(&[Str::lit("-o"), Str::lit("\\w+@\\w+\\.\\w+")])?)?;
assert_eq!(&*uni, "a.txt:1:café@résumé.fr\na.txt:2:naïve@über.de\na.txt:3:иван@пример.рф\na.txt:4:太郎@日本.jp\na.txt:5:plain@example.com\n");
// `(?-u)` restricts `\\w` to ASCII `[A-Za-z0-9_]`.
let asc: Str = whole_out(&sample, &argv_opts(&[Str::lit("-o"), Str::lit("(?-u)\\w+@\\w+\\.\\w+")])?)?;
assert_eq!(&*asc, "a.txt:5:plain@example.com\n");
// Verify dual ASCII fast-path matcher is built for ASCII-safe Unicode regexes, and omitted for `(?-u)` (already flat).
match Engine::new(&argv_opts(&[Str::lit("\\w+@\\w+\\.\\w+")])?)? {
Engine::Regex { matcher, ascii_matcher, .. } => {
assert!(!matcher.has_fast_wide_class());
assert!(matches!(ascii_matcher, Some(_)));
},
_ => { assert!(false); },
}
match Engine::new(&argv_opts(&[Str::lit("(?-u)\\w+@\\w+\\.\\w+")])?)? {
Engine::Regex { matcher, ascii_matcher, .. } => {
assert!(matcher.has_fast_wide_class());
assert!(matches!(ascii_matcher, None));
},
_ => { assert!(false); },
}
// Unicode \\d and \\s + `(?-u)` variants.
assert_eq!(&*whole_out("num=٠١٢٣\nnum=42\n", &argv_opts(&[Str::lit("-o"), Str::lit("\\d+")])?)?, "a.txt:1:٠١٢٣\na.txt:2:42\n");
assert_eq!(&*whole_out("num=٠١٢٣\nnum=42\n", &argv_opts(&[Str::lit("-o"), Str::lit("(?-u)\\d+")])?)?, "a.txt:2:42\n");
assert_eq!(&*whole_out("a\u{00a0}b\nc\u{3000}d\ne f\n", &argv_opts(&[Str::lit("-c"), Str::lit("\\s")])?)?, "a.txt:3\n");
assert_eq!(&*whole_out("a\u{00a0}b\nc\u{3000}d\ne f\n", &argv_opts(&[Str::lit("-c"), Str::lit("(?-u)\\s")])?)?, "a.txt:1\n");
// Non-ASCII literal with `-i` (`ſ` matching ASCII `s`) must NOT take the naive ASCII bypass.
assert_eq!(&*whole_out("status\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("ſ")])?)?, "a.txt:1:status\n");
assert_eq!(&*whole_out("status\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("(?u)ſ")])?)?, "a.txt:1:status\n");
// Unicode 16.0 scripts match cleanly; unknown properties and `(?-u)\\p{...}` refuse cleanly.
assert_eq!(&*whole_out("hi αβγ world\nplain\nΣωκράτης!\n", &argv_opts(&[Str::lit("-o"), Str::lit("\\p{Greek}+")])?)?, "a.txt:1:αβγ\na.txt:3:Σωκράτης\n");
let bo1: Options = argv_opts(&[Str::lit("\\p{NotAProperty}")])?;
let bo2: Options = argv_opts(&[Str::lit("(?-u)\\p{Lu}")])?;
let bad_prop: bool = match 'try_48: {
let _ = match Engine::new(&bo1) { Ok(v) => v, Err(e) => break 'try_48 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, };
let bad_prop_u: bool = match 'try_49: {
let _ = match Engine::new(&bo2) { Ok(v) => v, Err(e) => break 'try_49 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, };
assert!(bad_prop && bad_prop_u);
Ok(())
});
}

#[test]
fn unicode_i_folding_long_s_kelvin_greek_sigma_accented_latin_w_boundaries_and_s_smart_case() {
rt::testing::check(|| {
// Simple CaseFolding.txt C/S matches on literals (`-F -i` and plain `-i`), exact multi-byte `-o` spans.
assert_eq!(&*whole_out("ſtep\nstep\nSTEP\n", &argv_opts(&[Str::lit("-i"), Str::lit("-o"), Str::lit("s")])?)?, "a.txt:1:ſ\na.txt:2:s\na.txt:3:S\n");
assert_eq!(&*whole_out("300K\n300k\n300K\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("-o"), Str::lit("k")])?)?, "a.txt:1:K\na.txt:2:k\na.txt:3:K\n");
assert_eq!(&*whole_out("CAFÉ\ncafé\ncafe\n", &argv_opts(&[Str::lit("-i"), Str::lit("café")])?)?, "a.txt:1:CAFÉ\na.txt:2:café\n");
assert_eq!(&*whole_out("Σ\nσ\nς\nα\n", &argv_opts(&[Str::lit("-i"), Str::lit("σ")])?)?, "a.txt:1:Σ\na.txt:2:σ\na.txt:3:ς\n");
assert_eq!(&*whole_out("ſtatus\nstatus\nother\n", &argv_opts(&[Str::lit("-i"), Str::lit("status")])?)?, "a.txt:1:ſtatus\na.txt:2:status\n");
// Multi-literal `-e` with `-i` over non-ASCII / long-s.
assert_eq!(&*whole_out("ſafe\nCAFÉ\nnope\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("-e"), Str::lit("safe"), Str::lit("-e"), Str::lit("café")])?)?, "a.txt:1:ſafe\na.txt:2:CAFÉ\n");
// Regex `-i` with `s` in leading literal hint still finds `ſ` on mixed UTF-8 lines.
assert_eq!(&*whole_out("ſtatus9\nstatus1\n", &argv_opts(&[Str::lit("-i"), Str::lit("status\\d+")])?)?, "a.txt:1:ſtatus9\na.txt:2:status1\n");
// Inline `(?-u)` disables `ſ` / `K` folding even with `-i`.
assert_eq!(&*whole_out("ſ\nS\ns\n", &argv_opts(&[Str::lit("-i"), Str::lit("(?-u)s")])?)?, "a.txt:2:S\na.txt:3:s\n");
// Unicode `-w` word boundaries.
assert_eq!(&*whole_out("café\ncaf!\n", &argv_opts(&[Str::lit("-w"), Str::lit("caf")])?)?, "a.txt:2:caf!\n");
assert_eq!(&*whole_out("café!\ncaféx\n", &argv_opts(&[Str::lit("-w"), Str::lit("café")])?)?, "a.txt:1:café!\n");
assert_eq!(&*whole_out("fooé\nfoo—\n", &argv_opts(&[Str::lit("-F"), Str::lit("-w"), Str::lit("foo")])?)?, "a.txt:2:foo—\n");
assert_eq!(&*whole_out("CAFÉ!\nCAFÉя\n", &argv_opts(&[Str::lit("-i"), Str::lit("-w"), Str::lit("café")])?)?, "a.txt:1:CAFÉ!\n");
// Unicode `-S` smart-case (matches `rg`: uppercase `É` and `K` keep sensitive, lowercase `é` and `ſ` fold).
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("É")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("é")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("ſ")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("K")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("\\x{00C9}")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("\\x{00E9}")])?.ignore_case);
Ok(())
});
}

#[test]
fn ascii_skip_folded_long_s_and_kelvin_repeats_still_find_pure_ascii_lines() {
rt::testing::check(|| {
// `(?i)` closes `ſ` over `s`/`S` and `K` over `k`/`K`, so `ſ{2}` matches `ss`
// and `K{2}` matches `kk`: the engine must not claim `non_ascii_req` and skip the file.
assert!(!heme_regex::analyze("\\n")?.required_non_ascii_atom);
assert!(!heme_regex::analyze_options("ſ{2}", true)?.required_non_ascii_atom);
assert!(!heme_regex::analyze_options("K{2}", true)?.required_non_ascii_atom);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("ſ{2}")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("K{2}")])?.ignore_case);
let e_long_s: Engine = Engine::new(&argv_opts(&[Str::lit("-i"), Str::lit("ſ{2}")])?)?;
assert!(matches!(e_long_s, Engine::Regex { whole_buf_ok: true, non_ascii_req: false, .. }));
let e_kelvin: Engine = Engine::new(&argv_opts(&[Str::lit("-i"), Str::lit("K{2}")])?)?;
assert!(matches!(e_kelvin, Engine::Regex { whole_buf_ok: true, non_ascii_req: false, .. }));
let e_han: Engine = Engine::new(&argv_opts(&[Str::lit("\\p{Han}{2}")])?)?;
assert!(matches!(e_han, Engine::Regex { whole_buf_ok: true, non_ascii_req: true, .. }));
assert_eq!(&*whole_out("miss\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("ſ{2}")])?)?, "a.txt:1:miss\n");
assert_eq!(&*whole_out("MISS\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("ſ{2}")])?)?, "a.txt:1:MISS\n");
assert_eq!(&*whole_out("BOOKKEEPER\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("K{2}")])?)?, "a.txt:1:BOOKKEEPER\n");
assert_eq!(&*whole_out("miss\nplain\n", &argv_opts(&[Str::lit("(?i)ſ{2}")])?)?, "a.txt:1:miss\n");
assert_eq!(&*whole_out("miss\nplain\n", &argv_opts(&[Str::lit("-S"), Str::lit("ſ{2}")])?)?, "a.txt:1:miss\n");
assert_eq!(&*whole_out("miss\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("(?:ſ){2}")])?)?, "a.txt:1:miss\n");
assert_eq!(&*whole_out("MISS\nplain\n", &argv_opts(&[Str::lit("-i"), Str::lit("[ſ]{2}")])?)?, "a.txt:1:MISS\n");
// The skip itself still fires for a genuinely non-ASCII atom at the same repeat count.
assert_eq!(&*whole_out("plain ascii\n漢字\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("\\p{Han}{2}")])?)?, "漢字\n");
Ok(())
});
}

#[test]
fn std_bytes_is_ascii_matches_byte_by_byte_across_lengths_0_100_and_every_high_byte_position() {
rt::testing::check(|| {
let mut b: Bytes = Bytes::new();
assert!(rt::bytes::is_ascii(&b));
for n in 1u64..80 {
b.clear();
for i in 0..n {
rt::push_byte(&mut b, ((i % 95) + 32) as u8);
}
assert!(rt::bytes::is_ascii(&b));
let mut dirty: Vec<u8> = Vec::with_capacity(n as usize);
for i in 0..n {
dirty.push((&b)[i as usize]);
}
dirty[0] = 0x80;
assert!(!rt::bytes::is_ascii(&dirty));
dirty[0] = 65;
dirty[(n - 1) as usize] = 0xFF;
assert!(!rt::bytes::is_ascii(&dirty));
dirty[(n - 1) as usize] = 65;
dirty[(n / 2) as usize] = 0xC3;
assert!(!rt::bytes::is_ascii(&dirty));
}
Ok(())
});
}

#[test]
fn zero_alloc_count_block_matches_scan_block_across_c_l_q_v_m_w_i_alt_regex_and_utf_8() {
rt::testing::check(|| {
let corpus: Str = Str::lit("fn alpha() {}\nfn beta() {}\nlet x = 1\nCAFÉ fn gamma()\nſtep café@résumé.fr\nstruct Foo\nenum Bar\ntrail no newline");
let data: Vec<u8> = corpus.as_bytes().to_vec();
let dv = &data[..];
let queries: Vec<Vec<Str>> = vec![vec![Str::lit("fn ")], vec![Str::lit("-w"), Str::lit("fn")], vec![Str::lit("-i"), Str::lit("café")], vec![Str::lit("-i"), Str::lit("s")], vec![Str::lit("fn [a-z_]+\\(")], vec![Str::lit("\\w+@\\w+\\.\\w+")], vec![Str::lit("(?-u)\\w+@\\w+\\.\\w+")], vec![Str::lit("struct|enum|trait|layer")], vec![Str::lit("struct|enum")], vec![Str::new()], vec![Str::lit("absent_xyz")], vec![Str::lit("-v"), Str::lit("fn ")], vec![Str::lit("-v"), Str::lit("absent_xyz")], vec![Str::lit("-v"), Str::lit("\\w+@\\w+\\.\\w+")], vec![Str::lit("-F"), Str::lit("-i"), Str::lit("-e"), Str::lit("step"), Str::lit("-e"), Str::lit("café")]];
let limits: [Option<u64>; 4] = [None, Some(0), Some(1), Some(2)];
for qi in 0..queries.len() as u64 {
let o: Options = argv_opts(&rt::clone_vec(&queries[qi as usize]))?;
let e: Engine = Engine::new(&o)?;
for li in 0u64..4 {
let got: u64 = count_block(dv, &o, &e, limits[li as usize])?;
let exp: u64 = scan_block(dv, &o, &e, limits[li as usize], false)?.lines.len() as u64;
assert_eq!(got, exp);
}
}
// Empty input and `-c -o` submatch counting (stays on full span path).
let empty_o: Options = argv_opts(&[Str::lit("-c"), Str::lit("-v"), Str::lit("fn")])?;
let empty_buf: Vec<u8> = "".as_bytes().to_vec();
let empty_eng: Engine = Engine::new(&empty_o)?;
assert_eq!(count_block(&empty_buf, &empty_o, &empty_eng, None)?, 0);
assert_eq!(&*whole_out("foo foo\nfoo\n", &argv_opts(&[Str::lit("-c"), Str::lit("-o"), Str::lit("foo")])?)?, "a.txt:3\n");
assert_eq!(&*whole_out("foo foo\nfoo\n", &argv_opts(&[Str::lit("-c"), Str::lit("foo")])?)?, "a.txt:2\n");
assert_eq!(&*whole_out("foo foo\nfoo\n", &argv_opts(&[Str::lit("-l"), Str::lit("foo")])?)?, "a.txt\n");
assert_eq!(&*whole_out("foo foo\nfoo\n", &argv_opts(&[Str::lit("-l"), Str::lit("-o"), Str::lit("foo")])?)?, "a.txt\n");
assert_eq!(&*whole_out("foo foo\nfoo\n", &argv_opts(&[Str::lit("-q"), Str::lit("foo")])?)?, "");
assert_eq!(&*whole_out("a\nb\nc\n", &argv_opts(&[Str::lit("-c"), Str::lit("-v"), Str::lit("-m"), Str::lit("2"), Str::lit("a")])?)?, "a.txt:2\n");
// Parallel window parity on `-c`, `-l`, `-q`, `-v -c` for literal, regex, and Unicode email.
let mut big_txt: Bytes = Bytes::new();
for i in 0u64..400 {
if i % 10 == 0 {
rt::push_bytes(&mut big_txt, "fn hit_one() { café@résumé.fr }\n".as_bytes());
} else if i % 7 == 0 {
rt::push_bytes(&mut big_txt, "ſtep struct Item\n".as_bytes());
} else {
rt::push_bytes(&mut big_txt, "plain filler line 12345\n".as_bytes());
}
}
let bv = &big_txt[..];
let win_cases: Vec<Vec<Str>> = vec![vec![Str::lit("-c"), Str::lit("fn ")], vec![Str::lit("-c"), Str::lit("fn [a-z_]+\\(")], vec![Str::lit("-c"), Str::lit("\\w+@\\w+\\.\\w+")], vec![Str::lit("-c"), Str::lit("(?-u)\\w+@\\w+\\.\\w+")], vec![Str::lit("-c"), Str::lit("-i"), Str::lit("step")], vec![Str::lit("-c"), Str::lit("-v"), Str::lit("fn ")], vec![Str::lit("-l"), Str::lit("\\w+@\\w+\\.\\w+")], vec![Str::lit("-q"), Str::lit("-i"), Str::lit("step")]];
{
let _layer_57 = rt::tasks::deterministic();

for ci in 0..win_cases.len() as u64 {
let wo: Options = argv_opts(&rt::clone_vec(&win_cases[ci as usize]))?;
let (s1, o1) = window_out_for(bv, &wo, false, 1)?;
let (s4, o4) = window_out_for(bv, &wo, false, 4)?;
assert!(s4.matched_lines == s1.matched_lines && o4 == o1);
}
Ok(())
}
});
}

#[test]
fn multi_needle_i_unicode_fold_preserves_exact_overlapping_spans_and_scales_linearly() {
rt::testing::check(|| {
// 1. Overlapping multi-needle UTF-8 case folding: long s (`ſ` = U+017F, 2B), Kelvin (`K` = U+212A, 3B),
//    accented Latin (`CAFÉ`/`café`), tie-breaking to leftmost-first (matching rg), `-o`, `-w`, and `-c`.
let sample: Str = Str::lit("ſtep ſtop Kelvin K CAFÉ cafés ſ\nplain line\nSTep kELVIN café\n");
let o_spans: Options = argv_opts(&[Str::lit("-i"), Str::lit("-o"), Str::lit("-e"), Str::lit("cafés"), Str::lit("-e"), Str::lit("café"), Str::lit("-e"), Str::lit("kelvin"), Str::lit("-e"), Str::lit("k"), Str::lit("-e"), Str::lit("step"), Str::lit("-e"), Str::lit("st"), Str::lit("-e"), Str::lit("s")])?;
assert_eq!(&*whole_out(&sample, &o_spans)?, "a.txt:1:ſtep\na.txt:1:ſt\na.txt:1:Kelvin\na.txt:1:K\na.txt:1:CAFÉ\na.txt:1:cafés\na.txt:1:ſ\na.txt:3:STep\na.txt:3:kELVIN\na.txt:3:café\n");
// Earlier shorter pattern wins at equal start offset (leftmost-first).
let o_short: Options = argv_opts(&[Str::lit("-i"), Str::lit("-o"), Str::lit("-e"), Str::lit("s"), Str::lit("-e"), Str::lit("st"), Str::lit("-e"), Str::lit("step"), Str::lit("-e"), Str::lit("k"), Str::lit("-e"), Str::lit("kelvin"), Str::lit("-e"), Str::lit("café"), Str::lit("-e"), Str::lit("cafés")])?;
assert_eq!(&*whole_out("ſtep Kelvin cafés\n", &o_short)?, "a.txt:1:ſ\na.txt:1:K\na.txt:1:café\na.txt:1:s\n");
// Word-boundary `-w` + `-i` + `-o` skips partial prefixes (picks whole `K` and `ſ`, rejects `ſt` inside `ſtop`).
let o_word: Options = argv_opts(&[Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("-e"), Str::lit("s"), Str::lit("-e"), Str::lit("st"), Str::lit("-e"), Str::lit("step"), Str::lit("-e"), Str::lit("k"), Str::lit("-e"), Str::lit("café")])?;
assert_eq!(&*whole_out(&sample, &o_word)?, "a.txt:1:ſtep\na.txt:1:K\na.txt:1:CAFÉ\na.txt:1:ſ\na.txt:3:STep\na.txt:3:café\n");
// `count_block` matches `scan_block` with and without `-w` and `-m`.
let dv: Vec<u8> = text(&sample);
let e_spans: Engine = Engine::new(&o_spans)?;
assert_eq!(count_block(&dv, &o_spans, &e_spans, None)?, 2);
assert_eq!(count_block(&dv, &o_spans, &e_spans, Some(1))?, 1);
let o_word_nomatch: Options = argv_opts(&[Str::lit("-i"), Str::lit("-w"), Str::lit("-e"), Str::lit("st"), Str::lit("-e"), Str::lit("kel")])?;
let e_wnm: Engine = Engine::new(&o_word_nomatch)?;
assert_eq!(count_block(&dv, &o_word_nomatch, &e_wnm, None)?, 0);
// 2. Linear-time scaling on anchorless multi-needle `-i` UTF-8 (`ss` hits every line; `kkkkkk`
//    never hits). Quadratic `next_uni_fold_any` scales ~64x for 8x input (300 -> 2400 lines);
//    cached per-needle scanning scales ~8x.
let mut small_b: Bytes = Bytes::with_capacity(12000);
rt::push_bytes(&mut small_b, "café header\n".as_bytes());
for _i in 0u64..300 {
rt::push_bytes(&mut small_b, "row ſs alpha beta gamma delta 012345\n".as_bytes());
}
let mut big_b: Bytes = Bytes::with_capacity(96000);
rt::push_bytes(&mut big_b, "café header\n".as_bytes());
for _i in 0u64..2400 {
rt::push_bytes(&mut big_b, "row ſs alpha beta gamma delta 012345\n".as_bytes());
}
let q_opts: Options = argv_opts(&[Str::lit("-i"), Str::lit("-e"), Str::lit("ss"), Str::lit("-e"), Str::lit("kkkkkk"), Str::lit("-e"), Str::lit("ſkſkſk")])?;
let q_eng: Engine = Engine::new(&q_opts)?;
let sv = &small_b[..];
let bv = &big_b[..];
let t0: u64 = now_ns();
let c_small: u64 = count_block(sv, &q_opts, &q_eng, None)?;
let s_small: u64 = scan_block(sv, &q_opts, &q_eng, None, true)?.lines.len() as u64;
let dt_small: u64 = now_ns() - t0;
let t1: u64 = now_ns();
let c_big: u64 = count_block(bv, &q_opts, &q_eng, None)?;
let s_big: u64 = scan_block(bv, &q_opts, &q_eng, None, true)?.lines.len() as u64;
let dt_big: u64 = now_ns() - t1;
assert!(c_small == 300 && s_small == 300);
assert!(c_big == 2400 && s_big == 2400);
// Floor denominator at 100us to avoid tiny-timer jitter; 8x input must stay well under 28x.
let base_ns: u64 = if dt_small > 100000 {
dt_small
} else {
100000
};
assert!(dt_big < base_ns * 28);
Ok(())
});
}

#[test]
fn altplan_pairset_covers_mixed_case_8_way_crypto_no_range_pairs_folded_pairs_and_8_set8_fallback() {
rt::testing::check(|| {
let none: Option<u64> = None;
// 1. Two-stage exact (has_fast && has_pair): 8-way mixed-case crypto alt (>5 bytes in every column).
let crypto: Vec<Vec<u8>> = vec![text("HalfConn"), text("ChaCha"), text("Poly1305"), text("X25519"), text("Ed25519"), text("Sha256"), text("Hkdf"), text("AesGcm")];
let pc: AltPlan = AltPlan::build(&crypto, false);
assert!(matches!(pc.set_range, None));
match pc.pair_set {
Some(ps) => { assert!(ps.has_fast && ps.has_pair && ps.n_set <= 6); },
None => { assert!(false); },
}
let mut hay: Bytes = Bytes::with_capacity(2400);
// Flood with Stage-1 false positives ("Axxf", "Bxx2", "OxxC") plus real hits across 256B blocks.
for _i in 0u64..160 {
rt::push_bytes(&mut hay, "Option Vec Axxf Bxx2 ".as_bytes());
}
rt::push_bytes(&mut hay, "\nuse Ed25519 and Hkdf\n".as_bytes());
for _i in 0u64..90 {
rt::push_bytes(&mut hay, "Result Some None ".as_bytes());
}
rt::push_bytes(&mut hay, "\ntail X25519 Sha256".as_bytes());
let sc: Scan = scan_alternation_plan(&hay, &pc, MatchFlags { fold: false, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(sc.lines.len() == 2 && sc.lines[0].matches.len() == 2 && sc.lines[1].matches.len() == 2);
assert_eq!(count_alternation_plan(&hay, &pc, MatchFlags { fold: false, word: true, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none), 2);
// 2. Folded PairSet (has_pair && !has_fast) under -i.
let pcf: AltPlan = AltPlan::build(&crypto, true);
assert!(matches!(pcf.pair_set, Some(_)));
let mut fhay: Bytes = Bytes::with_capacity(1200);
for _i in 0u64..80 {
rt::push_bytes(&mut fhay, "plain ascii padding ".as_bytes());
}
rt::push_bytes(&mut fhay, "\nhalfconn and chacha\n".as_bytes());
let scf: Scan = scan_alternation_plan(&fhay, &pcf, MatchFlags { fold: true, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(scf.lines.len() == 1 && scf.lines[0].matches.len() == 2);
// 3. No-range mixed symbols + case (>32 span in every column) still gets PairSet.
let mix: AltPlan = AltPlan::build(&vec![text("0!"), text("1~"), text("A0"), text("B~"), text("~A"), text("!z")], false);
match mix.pair_set {
Some(ps) => { assert!(!ps.has_fast && ps.has_pair); },
None => { assert!(false); },
}
let mut mhay: Bytes = Bytes::with_capacity(900);
for _i in 0u64..100 {
rt::push_bytes(&mut mhay, "0a 1b Aa ".as_bytes());
}
rt::push_bytes(&mut mhay, "\nhit ~A end\n".as_bytes());
assert_eq!(scan_alternation_plan(&mhay, &mix, MatchFlags { fold: false, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none).lines.len() as u64, 1);
// 4. data_has_ascii_fold_twin skips unrelated UTF-8 (→, é) and catches ſ (U+017F) / K (U+212A).
let plain: Vec<u8> = text("plain ascii");
let utf8_ok: Vec<u8> = text("café → dash — ok");
let long_s: Vec<u8> = vec![0xC5, 0xBF];
let kelvin: Vec<u8> = vec![0x61, 0xE2, 0x84, 0xAA, 0x62];
assert!(!data_has_ascii_fold_twin(&plain));
assert!(!data_has_ascii_fold_twin(&utf8_ok));
assert!(data_has_ascii_fold_twin(&long_s));
assert!(data_has_ascii_fold_twin(&kelvin));
Ok(())
});
}

pub(crate) fn wants_par_argv(argv: &Vec<Str>) -> Result<bool, rt::OneOf2<Fault, heme_regex::Refused>> {
let o: Options = parse_argv(argv).map_err(rt::OneOf2::A)?;
Ok(engine_wants_par(&o, &Engine::new(&o).map_err(rt::OneOf2::B)?))
}

#[test]
fn engine_wants_par_skips_fast_simd_literals_alternations_and_fans_out_complex_regexes() {
rt::testing::check(|| {
assert!(!wants_par_argv(&vec![Str::lit("status:500")])?);
assert!(!wants_par_argv(&vec![Str::lit("HalfConn|ChaCha|Poly1305|X25519|Ed25519|Sha256|Hkdf|AesGcm")])?);
assert!(!wants_par_argv(&vec![Str::lit("status:5[0-9]{2}")])?);
assert!(wants_par_argv(&vec![Str::lit("--json"), Str::lit("status:500")])?);
assert!(wants_par_argv(&vec![Str::lit("-v"), Str::lit("status:500")])?);
assert!(wants_par_argv(&vec![Str::lit("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")])?);
assert!(!wants_par_argv(&vec![Str::lit("caf\\w+")])?);
assert!(!wants_par_argv(&vec![Str::lit("-o"), Str::lit("caf\\w+")])?);
assert!(wants_par_argv(&vec![Str::lit("-o"), Str::lit("[0-9]{4,}")])?);
Ok(())
});
}

#[test]
fn leading_i_hoisting_preserves_case_semantics_fold_twins_and_engine_wants_par() {
rt::testing::check(|| {
let none: Option<u64> = None;
assert!(!wants_par_argv(&vec![Str::lit("(?i)caf\\w+")])?);
assert!(!wants_par_argv(&vec![Str::lit("-i"), Str::lit("HalfConn|ChaCha|Poly1305|X25519|Ed25519|Sha256|Hkdf|AesGcm")])?);
assert!(!wants_par_argv(&vec![Str::lit("-i"), Str::lit("status")])?);
let o1: Options = argv_opts(&[Str::lit("(?i)caf\\w+")])?;
let d1: Vec<u8> = text("plain\nCAFÉ\ncafé_nord\n");
let s1: Scan = scan_block(&d1, &o1, &Engine::new(&o1)?, none, false)?;
assert_eq!(s1.lines.len() as u64, 2);
let o2: Options = argv_opts(&[Str::lit("(?i)foo(?-i)bar")])?;
let d2: Vec<u8> = text("FOObar\nFOOBAR\n");
let s2: Scan = scan_block(&d2, &o2, &Engine::new(&o2)?, none, false)?;
assert!(s2.lines.len() == 1 && s2.lines[0].number == 1);
let o3: Options = argv_opts(&[Str::lit("(?i)status[0-9]+")])?;
let d3: Vec<u8> = text("ſTATUS500\n");
let s3: Scan = scan_block(&d3, &o3, &Engine::new(&o3)?, none, false)?;
assert_eq!(s3.lines.len() as u64, 1);
let o4: Options = argv_opts(&[Str::lit("(?i)foo|bar")])?;
let d4: Vec<u8> = text("FOO\nbAr\n");
let s4: Scan = scan_block(&d4, &o4, &Engine::new(&o4)?, none, false)?;
assert_eq!(s4.lines.len() as u64, 2);
Ok(())
});
}

#[test]
fn p1_5c_alt_at_enforces_unicode_word_boundaries_for_4_way_alternations() {
rt::testing::check(|| {
assert_eq!(&*whole_out("café\ncaf!\nécaf\n—caf\n", &argv_opts(&[Str::lit("-w"), Str::lit("caf|tea|milk|oat")])?)?, "a.txt:2:caf!\na.txt:4:—caf\n");
assert_eq!(&*whole_out("CAFÉ\nCAF!\nÉCAF\n—CAF\n", &argv_opts(&[Str::lit("-iw"), Str::lit("caf|tea|milk|oat")])?)?, "a.txt:2:CAF!\na.txt:4:—CAF\n");
assert_eq!(&*whole_out("fooé\nfoo_\nfoo—\n", &argv_opts(&[Str::lit("-w"), Str::lit("foo|foobar|baz|qux|quux")])?)?, "a.txt:3:foo—\n");
Ok(())
});
}

#[test]
fn ctx_fixed_ring_buffer_bounds_slots_to_before_1_and_reuses_storage_across_files() {
rt::testing::check(|| {
let mut ctx: Ctx = Ctx::new(2, 1);
let paint: Paint = t_paint("f.txt", ":", false, false, false, true, true);
let mut out: Bytes = Bytes::new();
let line_b: Vec<u8> = text("plain\n");
let hit_b: Vec<u8> = text("MATCH\n");
Ctx::begin_file(&mut ctx);
for i in 1u64..201 {
let is_hit: bool = i == 50 || i == 150;
let subs: Vec<Submatch> = if is_hit {
vec![Submatch { start: 0, end: 5 }]
} else {
Vec::new()
};
Ctx::push_with(&mut ctx, &mut out, &paint, &t_empty_engine(), i, (i - 1) * 6, if is_hit {
&hit_b[..]
} else {
&line_b[..]
}, is_hit, &subs)?;
}
Ctx::finish_with(&mut ctx, &mut out, &paint, &t_empty_engine())?;
assert_eq!(ctx.ring.len() as u64, 3);
assert!(ctx.count == 0 && ctx.match_in_ring == 0);
let rendered: Str = bytes_to_str(&out)?;
assert!(rendered.contains("f.txt-48-plain\nf.txt-49-plain\nf.txt:50:MATCH\nf.txt-51-plain\n--\nf.txt-148-plain\nf.txt-149-plain\nf.txt:150:MATCH\nf.txt-151-plain\n"));
Ctx::begin_file(&mut ctx);
assert!(ctx.ring.len() == 3 && ctx.count == 0);
Ok(())
});
}

#[test]
fn non_ascii_i_literal_simd_anchor_matches_exact_unicode_simple_case_folding() {
rt::testing::check(|| {
// 1. Every CaseFolding.txt C/S entry in regex.ucd agrees with fold_u32.
let folds: Vec<heme_regex::Fold> = heme_regex::simple_folds();
for i in 0..folds.len() as u64 {
let f: heme_regex::Fold = folds[i as usize];
assert_eq!(fold_u32(f.plain as u32) as u64, f.folded);
}
// 2. Exact fixed-width single-bit-masked anchor (`café`) picks non-ASCII byte and matches all cases.
let cafe_b: Vec<u8> = text("café");
let fn_opt: Option<FoldNeedle> = build_fold_needle(&cafe_b);
assert!(matches!(fn_opt, Some(_)));
if let Some(fn_cafe) = &fn_opt {
assert!(fn_cafe.has_anchor && fn_cafe.anchor_b0 >= 128 && fn_cafe.exact_val.len() == 5);
}
assert_eq!(&*whole_out("CAFÉ\ncafé\nCafÉ\ncafe\nrésumé\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("café")])?)?, "a.txt:1:CAFÉ\na.txt:2:café\na.txt:3:CafÉ\n");
assert_eq!(&*whole_out("cafécafÉ\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("-o"), Str::lit("café")])?)?, "a.txt:1:café\na.txt:1:cafÉ\n");
assert_eq!(&*whole_out("xCAFÉ CAFÉ!\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("café")])?)?, "a.txt:1:CAFÉ\n");
let mut big_uni: Bytes = Bytes::with_capacity(420);
for _i in 0u64..45 {
rt::push_bytes(&mut big_uni, "résumé ".as_bytes());
}
rt::push_bytes(&mut big_uni, "CafÉ\n".as_bytes());
assert_eq!(&*whole_out(&bytes_to_str(&big_uni)?, &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("-o"), Str::lit("café")])?)?, "a.txt:1:CafÉ\n");
// 3. Tricky variable-width / 3-way simple case fold classes match ripgrep 15.2.0 exactly.
assert_eq!(&*whole_out("ß\nẞ\nss\nSS\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("ß")])?)?, "a.txt:1:ß\na.txt:2:ẞ\n");
assert_eq!(&*whole_out("İ\ni\nI\nı\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("İ")])?)?, "a.txt:1:İ\n");
assert_eq!(&*whole_out("μ\nΜ\nµ\nm\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("μ")])?)?, "a.txt:1:μ\na.txt:2:Μ\na.txt:3:µ\n");
assert_eq!(&*whole_out("σ\nς\nΣ\ns\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("σ")])?)?, "a.txt:1:σ\na.txt:2:ς\na.txt:3:Σ\n");
assert_eq!(&*whole_out("å\nÅ\nÅ\na\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("å")])?)?, "a.txt:1:å\na.txt:2:Å\na.txt:3:Å\n");
assert_eq!(&*whole_out("ω\nΩ\nΩ\nw\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("ω")])?)?, "a.txt:1:ω\na.txt:2:Ω\na.txt:3:Ω\n");
assert_eq!(&*whole_out("RÉSUMÉ\nréſumé\nresume\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("résumé")])?)?, "a.txt:1:RÉSUMÉ\na.txt:2:réſumé\n");
assert_eq!(&*whole_out("skafé\nſKafÉ\nſkafe\n", &argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("skafé")])?)?, "a.txt:1:skafé\na.txt:2:ſKafÉ\n");
// 4. Multi-column varying scalar (`я` = D1 8F, `Я` = D0 AF) must NEVER match cross-product D0 8F or D1 AF.
let cross: Vec<u8> = vec![0xD0, 0x8F, 10, 0xD1, 0xAF, 10, 0xD0, 0xAF, 10];
let o_ya: Options = argv_opts(&[Str::lit("-F"), Str::lit("-i"), Str::lit("я")])?;
let e_ya: Engine = Engine::new(&o_ya)?;
assert_eq!(count_block(&cross, &o_ya, &e_ya, None)?, 1);
let _ = cross.len() as u64;
Ok(())
});
}

#[test]
fn parenthesized_alternation_prefix_hints_accelerate_foo_bar_0_9_2_5_soundly() {
rt::testing::check(|| {
assert!(literal_hints("(foo|bar)[0-9]{2,5}")? == vec![Str::lit("foo"), Str::lit("bar")]);
assert!(literal_hints("(?:foo|bar|baz)\\d+")? == vec![Str::lit("foo"), Str::lit("bar"), Str::lit("baz")]);
assert!(literal_hints("^(foo|bar)x")? == vec![Str::lit("foox"), Str::lit("barx")]);
assert!(literal_hints("(foo|bar[a|b])[0-9]+")? == vec![Str::lit("foo"), Str::lit("bar")]);
assert_eq!(literal_hints("(foo|bar)?[0-9]+")?.len() as u64, 0);
assert_eq!(literal_hints("(foo|bar)*[0-9]+")?.len() as u64, 0);
assert_eq!(literal_hints("(foo|bar){0,3}[0-9]+")?.len() as u64, 0);
assert!(matches!(heme_regex::analyze("(foo|bar){,3}[0-9]+"), Err(_)));
assert_eq!(literal_hints("(|foo)[0-9]+")?.len() as u64, 0);
assert_eq!(literal_hints("(?i:foo|bar)[0-9]+")?.len() as u64, 0);
assert!(literal_hints("(^foo|bar)[0-9]+")? == vec![Str::lit("foo"), Str::lit("bar")]);
let sample: Str = Str::lit("no hit foo1\nprefix foo42 end\nbar99999\nqux12\nbaz77\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-o"), Str::lit("(foo|bar)[0-9]{2,5}")])?)?, "a.txt:2:foo42\na.txt:3:bar99999\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-c"), Str::lit("(foo|bar)[0-9]{2,5}")])?)?, "a.txt:2\n");
// 4-branch & 6-branch parenthesized alternations cover cached find_lit and AltPlan hint_plan paths.
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-o"), Str::lit("(foo|bar|baz|qux)[0-9]{2,5}")])?)?, "a.txt:2:foo42\na.txt:3:bar99999\na.txt:4:qux12\na.txt:5:baz77\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-o"), Str::lit("(foo|bar|baz|qux|zap|wob)[0-9]{2,5}")])?)?, "a.txt:2:foo42\na.txt:3:bar99999\na.txt:4:qux12\na.txt:5:baz77\n");
assert_eq!(&*whole_out("xxx foo99\nfoo99\nbar88\n", &argv_opts(&[Str::lit("^(foo|bar)[0-9]{2}")])?)?, "a.txt:2:foo99\na.txt:3:bar88\n");
// Mixed-anchor `(^foo|bar)[0-9]+` keeps FullLine slicing so mid-line `foo` never falsely triggers `^`.
assert_eq!(&*whole_out("foo42\nxxx foo42\nxxx bar99\nxxx foo42 bar7\n", &argv_opts(&[Str::lit("-o"), Str::lit("(^foo|bar)[0-9]+")])?)?, "a.txt:1:foo42\na.txt:3:bar99\na.txt:4:bar7\n");
assert_eq!(&*whole_out("foo\nxxx foo\nxxx bar\n", &argv_opts(&[Str::lit("-o"), Str::lit("^foo|bar")])?)?, "a.txt:1:foo\na.txt:3:bar\n");
Ok(())
});
}

#[test]
fn smart_case_disables_folding_for_uppercase_properties_p_lu_p_lt_p_lu_via_regex_analyze() {
rt::testing::check(|| {
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Lu}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Lt}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[\\P{Lu}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[]\\p{Lu}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[^]\\p{Lu}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("foo[\\p{Lu}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("foo\\p{Lu}")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Ll}]")])?.ignore_case);
// POSIX bracket classes and `\\p{Uppercase}` compile and feed smart-case accurately.
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Uppercase}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("[[:upper:]]")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("[[:lower:]]")])?.ignore_case);
assert_eq!(&*whole_out("abc\nABC\né\nÉ\n", &argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Uppercase}]")])?)?, "a.txt:2:ABC\na.txt:4:É\n");
assert_eq!(&*whole_out("abc\nABC\n", &argv_opts(&[Str::lit("-S"), Str::lit("[[:upper:]]")])?)?, "a.txt:2:ABC\n");
assert_eq!(&*whole_out("abc\nABC\n", &argv_opts(&[Str::lit("-s"), Str::lit("[[:lower:]]")])?)?, "a.txt:1:abc\n");
assert_eq!(&*whole_out("abc\nABC\n", &argv_opts(&[Str::lit("-S"), Str::lit("[[:lower:]]")])?)?, "a.txt:1:abc\na.txt:2:ABC\n");
let bad_px: Options = argv_opts(&[Str::lit("[[:bogus:]]")])?;
assert!((match 'try_67: {
let _ = match Engine::new(&bad_px) { Ok(v) => v, Err(e) => break 'try_67 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
// End-to-end match proof: -S '[\p{Lu}]' matches "ABC"/"É" and does NOT match "abc"/"é".
let sample: Str = Str::lit("abc\nABC\né\nÉ\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Lu}]")])?)?, "a.txt:2:ABC\na.txt:4:É\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Lu}]")])?)?, "");
assert_eq!(&*whole_out("ABC\n", &argv_opts(&[Str::lit("-S"), Str::lit("[\\p{Lu}]")])?)?, "a.txt:1:ABC\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-S"), Str::lit("-c"), Str::lit("[\\p{Lu}]")])?)?, "a.txt:2\n");
assert_eq!(&*whole_out("fooA\nFOOA\nfooa\nFOOa\n", &argv_opts(&[Str::lit("-S"), Str::lit("foo\\p{Lu}")])?)?, "a.txt:1:fooA\n");
Ok(())
});
}

#[test]
fn smart_case_matches_rg_16_0_0_on_inline_i_uppercase_literals() {
rt::testing::check(|| {
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("(?i:FOO)bar")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("(?i)[\\p{Lu}]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("(?i:foo)Bar")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("(?i:a(?-i:B))")])?.ignore_case);
assert_eq!(&*whole_out("foobar\nFOObar\nFOOBAR\nfooBAR\n", &argv_opts(&[Str::lit("-S"), Str::lit("(?i:FOO)bar")])?)?, "a.txt:1:foobar\na.txt:2:FOObar\n");
assert_eq!(&*whole_out("fooBar\nFOOBar\nfoobar\n", &argv_opts(&[Str::lit("-S"), Str::lit("(?i:foo)Bar")])?)?, "a.txt:1:fooBar\na.txt:2:FOOBar\n");
Ok(())
});
}

#[test]
fn ast_lead_literals_avoids_false_tail_slice_hits_on_b_b_and_supports_anchored_groups_multi_e() {
rt::testing::check(|| {
assert!(literal_hints("\\bcafé\\b")? == vec![Str::lit("café")]);
assert_eq!(&*whole_out("xcafé\ncafé\nxx café!\ncaféx\n", &argv_opts(&[Str::lit("\\bcafé\\b")])?)?, "a.txt:2:café\na.txt:3:xx café!\n");
assert_eq!(&*whole_out("xcafé café\n", &argv_opts(&[Str::lit("-o"), Str::lit("\\bcafé\\b")])?)?, "a.txt:1:café\n");
assert_eq!(&*whole_out("xcafé\ncafé\n", &argv_opts(&[Str::lit("-c"), Str::lit("\\bcafé\\b")])?)?, "a.txt:1\n");
assert_eq!(&*whole_out("foo\nxfoo\n", &argv_opts(&[Str::lit("\\Bfoo")])?)?, "a.txt:2:xfoo\n");
assert_eq!(&*whole_out("xfoo\nfoo\n", &argv_opts(&[Str::lit("(^foo)")])?)?, "a.txt:2:foo\n");
assert_eq!(&*whole_out("foo1\nbarz\nbaz9\n", &argv_opts(&[Str::lit("-e"), Str::lit("foo[0-9]+"), Str::lit("-e"), Str::lit("bar[a-z]+")])?)?, "a.txt:1:foo1\na.txt:2:barz\n");
// Literal alternation with branches > 64 bytes must never truncate to the 64-byte hint cap.
let long_a: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa1");
let long_b: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa2");
let long_x: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa3");
assert_eq!(&*whole_out(&rt::text(&[&long_x, &"\n", &long_a, &"\n"]), &argv_opts(&[rt::text(&[&long_a, &"|", &long_b])])?)?, &*rt::text(&[&"a.txt:2:", &long_a, &"\n"]));
Ok(())
});
}

// ---------------------------------------------------------------------------
// Parity regressions (ripgrep 15.2.0 drop-in blockers, silent wrong answers,
// streaming -q/-l/-m1, flags, headings, replacements)
// ---------------------------------------------------------------------------
pub(crate) fn usage_msg(argv: &Vec<Str>) -> Str {
match 'try_68: {
let _ = match parse_argv(argv) { Ok(v) => v, Err(e) => break 'try_68 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg, Err(Fault::Help) => Str::lit("<help>"), Err(Fault::Version) => Str::lit("<version>"), Err(Fault::TypeList) => Str::lit("<type-list>"), }
}

#[test]
fn q_with_error_and_match_returns_exit_code_0_matching_rg_15_2_0() {
rt::testing::check(|| {
assert_eq!(exit_code_for(RunResult { matched: true, had_error: true, quiet: true }), 0);
assert_eq!(exit_code_for(RunResult { matched: false, had_error: true, quiet: true }), 2);
assert_eq!(exit_code_for(RunResult { matched: false, had_error: false, quiet: true }), 1);
assert_eq!(exit_code_for(RunResult { matched: true, had_error: true, quiet: false }), 2);
assert_eq!(exit_code_for(RunResult { matched: true, had_error: false, quiet: false }), 0);
Ok(())
});
}

pub(crate) fn t_make_dir_link(target: &str, link: &str) -> Result<(), IoError> {
rt::test::make_dir_link(link, target)
}

pub(crate) fn t_try_make_file_link(target: &str, link: &str) -> Result<bool, IoError> {
rt::test::try_make_file_link(link, target)
}

#[test]
fn regression_lazy_dfa_presence_keeps_exact_pikevm_lazy_spans_and_w_r() {
rt::testing::check(|| {
let sample_v: Vec<u8> = "aa123bb456cc789\nno digits here\n".as_bytes().to_vec();
let sample = &sample_v[..];
let o_line: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("[a-z]+.*?[0-9]{3}")])?;
let e_line: Engine = Engine::new(&o_line)?;
assert!(matches!(e_line, Engine::Regex { has_lazy: true, .. }));
assert_eq!(count_block(sample, &o_line, &e_line, None)?, 1);
let o_only: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("[a-z]+.*?[0-9]{3}")])?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"x", &o_only, &Engine::new(&o_only)?, false, sample, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &o_only, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "aa123\nbb456\ncc789\n");
let o_rep: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("[a-z]+.*?[0-9]{3}")])?;
sink.clear();
let _ = search_slice(b"x", &o_rep, &Engine::new(&o_rep)?, false, sample, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &o_rep, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "[aa123][bb456][cc789]\n");
let abc_v: Vec<u8> = "abc\n".as_bytes().to_vec();
let o_ungr: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("(?U)[a-z]+")])?;
sink.clear();
let _ = search_slice(b"x", &o_ungr, &Engine::new(&o_ungr)?, false, &abc_v, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &o_ungr, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "a\nb\nc\n");
Ok(())
});
}

#[test]
fn regression_parenthesized_128_way_alternation_and_unicode_i_literal_fold() {
rt::testing::check(|| {
let mut pat_b: Bytes = Bytes::new();
rt::push_byte(&mut pat_b, b'(');
for i in 0u64..128 {
if i > 0 {
rt::push_byte(&mut pat_b, b'|');
}
rt::push_bytes(&mut pat_b, "tok_".as_bytes());
rt::bytes::bytes_::push_u64(&mut pat_b, i);
rt::push_bytes(&mut pat_b, "_end".as_bytes());
}
rt::push_byte(&mut pat_b, b')');
let pat: Str = bytes_to_str(&pat_b)?;
let o128: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat])?;
let e128: Engine = Engine::new(&o128)?;
assert!(matches!(e128, Engine::Literals { .. }));
let hay_v: Vec<u8> = "miss\nhit tok_127_end here\ntok_0_end\n".as_bytes().to_vec();
assert_eq!(count_block(&hay_v, &o128, &e128, None)?, 2);
// Non-ASCII case-folded literals including width-changing ß/ẞ/ſ and Greek ϑ/µ/ς.
let uhay_v: Vec<u8> = "CAFÉ\nSTRAẞE\nſtraße\nΑΘΉΝΑ\nΜΌΣΧΑ\nαϑήνα\nµόσχα\nmiss\n".as_bytes().to_vec();
let uhay = &uhay_v[..];
let ou1: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("café|straße")])?;
let eu1: Engine = Engine::new(&ou1)?;
assert!(matches!(eu1, Engine::Literals { .. }));
assert_eq!(count_block(uhay, &ou1, &eu1, None)?, 3);
let ou2: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("(?:αθήνα|μόσχα)")])?;
let eu2: Engine = Engine::new(&ou2)?;
assert!(matches!(eu2, Engine::Literals { .. }));
assert_eq!(count_block(uhay, &ou2, &eu2, None)?, 4);
// Leftmost-first tie-break on overlapping Unicode-folded needles.
let cafeau_v: Vec<u8> = "CAFÉAU\n".as_bytes().to_vec();
let ou3: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-o"), Str::lit("café|caféau")])?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"x", &ou3, &Engine::new(&ou3)?, false, &cafeau_v, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &ou3, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "CAFÉ\n");
// Common-letter 32-way alternation exercises FatTeddy cleanly.
let mut cpat: Bytes = Bytes::new();
let alpha_v: Vec<u8> = "abcdefghiklmnoprstuv".as_bytes().to_vec();
let alpha = &alpha_v[..];
for i in 0u64..32 {
if i > 0 {
rt::push_byte(&mut cpat, b'|');
}
for j in 0u64..6 {
rt::push_byte(&mut cpat, alpha[((i * 7 + j * 11 + 3) % alpha.len() as u64) as usize]);
}
}
let oc: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), bytes_to_str(&cpat)?])?;
let ec: Engine = Engine::new(&oc)?;
let mut hit_word: Bytes = Bytes::new();
for j in 0u64..6 {
rt::push_byte(&mut hit_word, alpha[((25 * 7 + j * 11 + 3) % alpha.len() as u64) as usize]);
}
let mut ch: Bytes = Bytes::new();
for _ in 0u64..10 {
rt::push_bytes(&mut ch, "ordinary filler text without a match\n".as_bytes());
}
rt::push_bytes(&mut ch, &hit_word);
rt::push_byte(&mut ch, 10);
assert_eq!(count_block(&ch, &oc, &ec, None)?, 1);
Ok(())
});
}

#[test]
fn regression_pattern_needs_pike_spans_soundness_and_dfa_o_parity() {
rt::testing::check(|| {
assert!(!pattern_needs_pike_spans("[a-z]+"));
assert!(!pattern_needs_pike_spans("\\w+"));
assert!(!pattern_needs_pike_spans("\\p{Greek}+"));
assert!(!pattern_needs_pike_spans("a*"));
assert!(!pattern_needs_pike_spans("[a-z]{4}[0-9]{2}"));
assert!(!pattern_needs_pike_spans(r"error \d+\n"));
assert!(!pattern_needs_pike_spans(r"\d+\r\n"));
assert!(!pattern_needs_pike_spans(r"\w+\t"));
assert!(pattern_needs_pike_spans("\n+\\n"));
assert!(pattern_needs_pike_spans("\r+\\r"));
assert!(pattern_needs_pike_spans("\t+\\t"));
assert!(pattern_needs_pike_spans(r"\d+?\n"));
assert_eq!(&*whole_out("b\ta1\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::from(r"b+\t([[:a]]|a[[:digit:]])")])?)?, "b\ta\n");
assert!(pattern_needs_pike_spans("a?(ab)?"));
assert!(pattern_needs_pike_spans("a+(a+b)?"));
assert!(pattern_needs_pike_spans("a|ab"));
assert!(pattern_needs_pike_spans("[a-z]+?"));
assert!(pattern_needs_pike_spans("(?U)[a-z]+"));
let ab_v: Vec<u8> = "ab\n".as_bytes().to_vec();
let o_trap: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("a?(ab)?")])?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"x", &o_trap, &Engine::new(&o_trap)?, false, &ab_v, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &o_trap, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "a\n\n");
let aab_v: Vec<u8> = "aab\n".as_bytes().to_vec();
let o_trap2: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("a+(a+b)?")])?;
sink.clear();
let _ = search_slice(b"x", &o_trap2, &Engine::new(&o_trap2)?, false, &aab_v, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &o_trap2, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "aa\n");
Ok(())
});
}

#[test]
fn regression_litanchor_crlf_eof_invalid_utf_8_and_w_boundary_checks() {
rt::testing::check(|| {
// abc999\r\n (must NOT match 999$)
// xyz999\n   (match)
// \xff999\n  (match)
// foo_s\n    (must NOT match -w ^foo)
// foo x\n    (match -w ^foo)
// end_999    (match 999$ at EOF)
let raw_v: Vec<u8> = vec![97, 98, 99, 57, 57, 57, 13, 10, 120, 121, 122, 57, 57, 57, 10, 255, 57, 57, 57, 10, 102, 111, 111, 95, 115, 10, 102, 111, 111, 32, 120, 10, 101, 110, 100, 95, 57, 57, 57];
let raw = &raw_v[..];
let o_end: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("999$")])?;
let e_end: Engine = Engine::new(&o_end)?;
assert!(matches!(e_end, Engine::Regex { lit_anchor: Some(_), .. }));
assert_eq!(count_block(raw, &o_end, &e_end, None)?, 3);
let o_ws: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("^foo")])?;
let e_ws: Engine = Engine::new(&o_ws)?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"x", &o_ws, &e_ws, false, raw, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"x", &o_ws, false, Shape::Plain), Shape::Plain)?;
assert_eq!(&*bytes_to_str(&sink)?, "foo x\n");
let we_v: Vec<u8> = "a999\n 999\n999\r\n999".as_bytes().to_vec();
let o_we: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("999$")])?;
assert_eq!(count_block(&we_v, &o_we, &Engine::new(&o_we)?, None)?, 2);
Ok(())
});
}

pub(crate) fn push_s(v: &mut Vec<u8>, s: &str) {
let tmp: Vec<u8> = text(s);
v.extend_from_slice(&tmp);
}

#[test]
fn altplan_shared_regex_teddy_covers_slim_4_8_fat_9_64_1_byte_empty_needle_filter_i_and_w_shared_prefix() {
rt::testing::check(|| {
// 1. Mixed empty + 4 non-empty needles still build regex.Teddy without out-of-bounds reads.
let plan_emp: AltPlan = AltPlan::build(&vec![text(""), text("foo"), text("foo-"), text("bar"), text("baz")], false);
match &plan_emp.teddy {
Some(td) => { assert!(!td.is_fat() && td.len() == 4); },
None => { assert!(false); },
}
let hay_emp: Vec<u8> = text("xx foo- bar baz\n");
let sc_emp: Scan = scan_alternation_plan(&hay_emp, &plan_emp, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None);
assert!(sc_emp.lines.len() == 1 && sc_emp.lines[0].matches.len() == 3);
assert_eq!(sc_emp.lines[0].matches[0].end - sc_emp.lines[0].matches[0].start, 3);
// 2. -w shared-prefix where earlier branch fails right edge ("foo" vs "foobar") still finds later word-valid branch.
assert_eq!(&*whole_out("foobar xfoobar foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foobar|baz|qux|quux")])?)?, "foobar\nfoo\n");
assert_eq!(&*whole_out("FOOBAR XFOOBAR FOO\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("foo|foobar|baz|qux|quux")])?)?, "FOOBAR\nFOO\n");
// 3. 1-byte Slim (5 needles) and 1-byte Fat (10 needles) through shared regex.Teddy.
let plan_s1: AltPlan = AltPlan::build(&vec![text("a"), text("b"), text("c"), text("d"), text("e")], false);
match &plan_s1.teddy {
Some(td) => { assert!(!td.is_fat() && td.min_len() == 1); },
None => { assert!(false); },
}
let hay_s1: Vec<u8> = text("xyz a1b c\n");
let sc_s1: Scan = scan_alternation_plan(&hay_s1, &plan_s1, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None);
assert!(sc_s1.lines.len() == 1 && sc_s1.lines[0].matches.len() == 3);
let plan_f1: AltPlan = AltPlan::build(&vec![text("a"), text("b"), text("c"), text("d"), text("e"), text("f"), text("g"), text("h"), text("i"), text("j")], true);
match &plan_f1.teddy {
Some(td) => { assert!(td.is_fat() && td.min_len() == 1 && td.is_folded()); },
None => { assert!(false); },
}
let hay_f1: Vec<u8> = text("xyz J1A\n");
let sc_f1: Scan = scan_alternation_plan(&hay_f1, &plan_f1, MatchFlags { fold: true, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None);
assert!(sc_f1.lines.len() == 1 && sc_f1.lines[0].matches.len() == 2);
// 4. 10-way FatTeddy regex hint_plan exercises alt_next_dispatch -> alt_next_teddy.
assert_eq!(&*whole_out("noise\nfoxtrot42 and juliet9\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("(alpha|bravo|charlie|delta|echo|foxtrot|golf|hotel|india|juliet)[0-9]+")])?)?, "foxtrot42\njuliet9\n");
Ok(())
});
}

#[test]
fn p0_1_p0_2_p0_3_crlf_empty_alt_crlf_cr_refusal_win_hi_clamp_and_long_line_i_long_s_kelvin() {
rt::testing::check(|| {
// P0-1: merge_empty_lines strips \r under --crlf so empty-alt never traps OOB or emits past \r.
let crlf_foo: Str = Str::lit("foo\r\n");
assert_eq!(&*whole_out(&crlf_foo, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-r"), Str::lit("X"), Str::lit("-e"), Str::lit("zzz"), Str::lit("-e"), Str::new()])?)?, "XfXoXoX\r\n");
assert_eq!(&*whole_out(&crlf_foo, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-M"), Str::lit("20"), Str::lit("-r"), Str::lit("X"), Str::lit("-e"), Str::lit("zzz"), Str::lit("-e"), Str::new()])?)?, "XfXoXoX\r\n");
assert_eq!(&*whole_out(&crlf_foo, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-o"), Str::lit("-e"), Str::lit("zzz"), Str::lit("-e"), Str::new()])?)?, "\r\n\r\n\r\n\r\n");
let js_emp: Str = whole_out(&crlf_foo, &argv_opts(&[Str::lit("--crlf"), Str::lit("-F"), Str::lit("--json"), Str::lit("-e"), Str::lit("zzz"), Str::lit("-e"), Str::new()])?)?;
assert!(js_emp.contains("\"matches\":4") && !js_emp.contains("\"start\":4"));
// P0-2: --crlf rejects literal \r in fixed & regex patterns, allows [^\r]+, \s, (?x) raw CR, \\r.
let bad_crlf_pats: &[Str] = &[Str::lit("\\r"), Str::lit("[\\r]"), Str::lit("\\x0d"), Str::lit("\\x{0d}"), Str::lit("\\u000d"), Str::lit("\\u{d}"), Str::lit("\\U0000000d"), Str::lit("[a-z]+Z\\r"), Str::lit("[\\x0b-\\x0f]")];
let o_fcr: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-F"), Str::lit("\r")])?;
assert!((match 'try_74: {
let _ = match Engine::new(&o_fcr) { Ok(v) => v, Err(e) => break 'try_74 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
for pat in bad_crlf_pats.iter() {
let o: Options = argv_opts(&[Str::lit("--crlf"), rt::owned(&pat)])?;
assert!((match 'try_76: {
let _ = match Engine::new(&o) { Ok(v) => v, Err(e) => break 'try_76 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
}
let ok_crlf_pats: &[Str] = &[Str::lit("[^\\r]+"), Str::lit("\\s"), Str::lit("(?x)a\rb"), Str::lit("a\\\\rb")];
for pat in ok_crlf_pats.iter() {
let o: Options = argv_opts(&[Str::lit("--crlf"), rt::owned(&pat)])?;
let _ = Engine::new(&o)?;
}
// Defensive win_hi clamp in anchor_line_is_match_from / anchor_line_spans_from when preset sits at tail edge.
let Some(aw) = try_build_anchor_window("[a-z]+Z\\r", false) else {
assert!(false);
return Ok(());
};
let m_cr: heme_regex::Matcher = heme_regex::Matcher::from_parsed(&heme_regex::parse_unicode("[a-z]+Z\\r")?, heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let mut long_cr: Vec<u8> = Vec::with_capacity(1031);
for _i in 0u64..1030 {
long_cr.push(97);
}
long_cr.push(90);
assert!(!anchor_line_is_match_from(&long_cr, &aw, 1030, &m_cr, &None));
assert_eq!(anchor_line_spans_from(&long_cr, &aw, 1030, &m_cr, &None, false).len() as u64, 0);
// P0-3: -i with ſ (U+017F) or K (U+212A) on >= 1024-byte lines never misses or truncates spans.
let mut pad: Str = Str::new();
for _i in 0u64..1050 {
pad.push_str(" ");
}
let long_s: Str = rt::text(&[&pad, &"sssNEEDLE\n"]);
let long_k: Str = rt::text(&[&pad, &"kkkNEEDLE\n"]);
let long_us: Str = rt::text(&[&pad, &"ſNEEDLE\n"]);
let long_uk: Str = rt::text(&[&pad, &"KNEEDLE\n"]);
assert_eq!(&*whole_out(&long_s, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("ſ+NEEDLE")])?)?, "sssNEEDLE\n");
assert_eq!(&*whole_out(&long_s, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("[ſ]+NEEDLE")])?)?, "sssNEEDLE\n");
assert_eq!(&*whole_out(&long_s, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("ſ*NEEDLE")])?)?, "sssNEEDLE\n");
assert_eq!(&*whole_out(&long_k, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("K+NEEDLE")])?)?, "kkkNEEDLE\n");
assert_eq!(&*whole_out(&long_k, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("[K]+NEEDLE")])?)?, "kkkNEEDLE\n");
assert_eq!(&*whole_out(&long_us, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("s+NEEDLE")])?)?, "ſNEEDLE\n");
assert_eq!(&*whole_out(&long_uk, &argv_opts(&[Str::lit("-i"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("k+NEEDLE")])?)?, "KNEEDLE\n");
Ok(())
});
}

#[test]
fn pass_4_p0_p1_p2_regressions_p4_p0_1_4_p4_p1_1_3_and_p4_p2_1() {
rt::testing::check(|| {
{
let _layer_86 = rt::sys::SystemProcess::provide();
let _layer_87 = rt::sys::SystemFs::provide();
let _layer_88 = rt::sys::SystemEnv::provide();
let _layer_89 = rt::sys::SystemStdio::provide();
let _layer_90 = rt::sys::clock::Live::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_pass4")?;
let end_80__ = 'defer_80: {
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
// 1. P4-P0-1: -U on transcoded binary files (UTF-16LE/BE, -E latin1, -E utf-8) containing NUL.
let p_u16: Str = rt::path::join(&root, "u16.bin");
let u16_bytes: Vec<u8> = vec![0xFF, 0xFE, 102, 0, 111, 0, 111, 0, 0, 0, 98, 0, 97, 0, 114, 0, 10, 0, 122, 0, 10, 0];
match rt::sys::fs::write(&p_u16, &u16_bytes) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
for &pat in ["bar", "bar\nz"].iter() {
sink.clear();
let o1: Options = match argv_opts(&[Str::lit("-U"), rt::owned(&pat)]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h1: FileHit = match search_file(p_u16.as_bytes(), &o1, &(match Engine::new(&o1) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h1.matched && rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "binary file matches"));
}
let p_lat1: Str = rt::path::join(&root, "lat1.bin");
let mut lat1_b: Vec<u8> = text("foo");
lat1_b.push(0);
push_s(&mut lat1_b, "caf");
lat1_b.push(0xE9);
push_s(&mut lat1_b, "\nnext\n");
match rt::sys::fs::write(&p_lat1, &lat1_b) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
for &pat in ["café", "café\nnext"].iter() {
sink.clear();
let o_l1: Options = match argv_opts(&[Str::lit("-E"), Str::lit("latin1"), Str::lit("-U"), rt::owned(&pat)]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h_l1: FileHit = match search_file(p_lat1.as_bytes(), &o_l1, &(match Engine::new(&o_l1) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h_l1.matched && rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "binary file matches"));
}
let p_u8s: Str = rt::path::join(&root, "u8strict.bin");
let mut u8s_b: Vec<u8> = text("foo");
u8s_b.push(0);
u8s_b.push(0x80);
push_s(&mut u8s_b, "bar\nnext\n");
match rt::sys::fs::write(&p_u8s, &u8s_b) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
for &pat in ["\u{FFFD}bar", "\u{FFFD}bar\nnext"].iter() {
sink.clear();
let o_u8: Options = match argv_opts(&[Str::lit("-E"), Str::lit("utf-8"), Str::lit("-U"), rt::owned(&pat)]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h_u8: FileHit = match search_file(p_u8s.as_bytes(), &o_u8, &(match Engine::new(&o_u8) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h_u8.matched && rt::text::contains(&(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "binary file matches"));
}
// 2. P4-P0-2: -P variable-width lookbehind branch priority + backreference & -r capture expansion.
assert_eq!(&*(match whole_out("abcdbc\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("(?<=(bc)|(abc))d\\1")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "abcdbc\n");
assert_eq!(&*(match whole_out("abcdabc\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("(?<=(bc)|(abc))d\\1")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "");
assert_eq!(&*(match whole_out("abcd\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-r"), Str::lit("[$1:$2]"), Str::lit("(?<=(bc)|(abc))d")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "abc[bc:]\n");
assert_eq!(&*(match whole_out("abcd\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-r"), Str::lit("[$1:$2]"), Str::lit("(?<=(?:(bc)|(abc)))d")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "abc[:abc]\n");
// 3. P4-P0-3: -U on 0-byte empty file for nullable patterns must exit 1 with 0 matches.
let p_emp: Str = rt::path::join(&root, "empty.txt");
match rt::sys::fs::write(&p_emp, &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
for &pat in ["^$", ".*", "^", "$", "a*"].iter() {
sink.clear();
let oe: Options = match argv_opts(&[Str::lit("-U"), rt::owned(&pat)]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let he: FileHit = match search_file(p_emp.as_bytes(), &oe, &(match Engine::new(&oe) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(!he.matched && sink.is_empty());
sink.clear();
let oec: Options = match argv_opts(&[Str::lit("-U"), Str::lit("-c"), rt::owned(&pat)]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let hec: FileHit = match search_file(p_emp.as_bytes(), &oec, &(match Engine::new(&oec) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(!hec.matched && sink.is_empty());
sink.clear();
let oej: Options = match argv_opts(&[Str::lit("-U"), Str::lit("--json"), rt::owned(&pat)]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let hej: FileHit = match search_file(p_emp.as_bytes(), &oej, &(match Engine::new(&oej) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(!hej.matched && sink.is_empty());
}
// 4. P4-P0-4: walked -l -v on < 2 MiB file with inverted match in first 64 KiB and NUL at >= 64 KiB.
let p4_dir: Str = rt::path::join(&root, "walk_lv");
match rt::sys::fs::make_dir_all(&p4_dir) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let mut lv_buf: Vec<u8> = text("KEEP\n");
for _i in 0u64..65536 {
lv_buf.push(46);
}
lv_buf.push(0);
match rt::sys::fs::write(&rt::path::join(&p4_dir, "f.bin"), &lv_buf) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let (mlv1, elv1, _, olv1) = match run_par_dir(&p4_dir, &(match argv_opts(&[Str::lit("-l"), Str::lit("-v"), Str::lit("NOMATCH")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let (mlv4, elv4, _, olv4) = match run_par_dir(&p4_dir, &(match argv_opts(&[Str::lit("-l"), Str::lit("-v"), Str::lit("NOMATCH")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let (mlvu, elvu, _, olvu) = match run_par_dir(&p4_dir, &(match argv_opts(&[Str::lit("--sort"), Str::lit("none"), Str::lit("-l"), Str::lit("-v"), Str::lit("NOMATCH")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(mlv1 && !elv1 && mlv4 && !elv4 && mlvu && !elvu);
assert!(olv1 == olv4 && olv1 == olvu && olv1.contains("f.bin\n"));
// 5. P4-P1-1: -U uses leftmost-first PikeVM spans on single-pattern alternations.
assert_eq!(&*(match whole_out("ab\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-o"), Str::lit("a|ab")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "a\n");
assert_eq!(&*(match whole_out("ab\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-o"), Str::lit("a|ab|a\n")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "a\n");
assert_eq!(&*(match whole_out("L1_HIT_a\nL2_HIT_b\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-m"), Str::lit("1"), Str::lit("HIT_[a-z]|HIT_[a-z]\nL2_HIT_b")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "L1_HIT_a\n");
// 6. P4-P1-2: -U with single-line patterns uses line-mode binary semantics while preserving P3-P2-3.
let p_2h: Str = rt::path::join(&root, "2h.bin");
let mut b_2h: Vec<u8> = text("hit");
b_2h.push(0);
push_s(&mut b_2h, "hit\n");
match rt::sys::fs::write(&p_2h, &b_2h) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
sink.clear();
let o_2hc: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-c"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h_2hc: FileHit = match search_file(p_2h.as_bytes(), &o_2hc, &(match Engine::new(&o_2hc) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h_2hc.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }) == "1\n");
sink.clear();
let o_2hdc: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-c"), Str::lit(".+")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h_2hdc: FileHit = match search_file(p_2h.as_bytes(), &o_2hdc, &(match Engine::new(&o_2hdc) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h_2hdc.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }) == "1\r\n");
sink.clear();
let o_2hvc: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-v"), Str::lit("-c"), Str::lit("zzz")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h_2hvc: FileHit = match search_file(p_2h.as_bytes(), &o_2hvc, &(match Engine::new(&o_2hvc) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h_2hvc.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }) == "1\n");
sink.clear();
let o_2hj: Options = match argv_opts(&[Str::lit("-U"), Str::lit("--json"), Str::lit("hit")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let h_2hj: FileHit = match search_file(p_2h.as_bytes(), &o_2hj, &(match Engine::new(&o_2hj) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
let out_2hj: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(h_2hj.matched && out_2hj.contains("\\u0000") && out_2hj.contains("\"matched_lines\":1"));
// Walked late-NUL (>= 64 KiB) file under -U 'KEEP' streams pre-NUL match + binary notice.
let (mu_k, eu_k, _, ou_k) = match run_par_dir(&p4_dir, &(match argv_opts(&[Str::lit("-U"), Str::lit("KEEP")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(mu_k && !eu_k && ou_k.contains("KEEP\n") && ou_k.contains("WARNING: stopped searching binary file after match"));
// 7. P4-P1-3: line-mode -P --crlf and --crlf honor bare \r line boundaries.
assert_eq!(&*(match whole_out("bare\rcr\r\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("--crlf"), Str::lit("(?m)^[a-z]+$")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "bare\rcr\r\n");
assert_eq!(&*(match whole_out("bare\rcr\r\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("--crlf"), Str::lit("^[a-z]+$")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "bare\rcr\r\n");
assert_eq!(&*(match whole_out("bare\rcr\r\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--crlf"), Str::lit("^[a-z]+$")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "bare\rcr\r\n");
assert_eq!(&*(match whole_out("bare\rcr\r\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("--crlf"), Str::lit("(?-m)^[a-z]+$")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "");
assert_eq!(&*(match whole_out("a\rb\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("--crlf"), Str::lit(".")]) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) }), "a\r\nb\r\n");
// 8. P4-P2-1: -m 0 short-circuits before regex compilation error.
let r_m0: RunResult = match run_with_args(&[Str::lit("-m"), Str::lit("0"), Str::lit("(abc"), p_emp.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_80 Err(e.into()) };
assert!(!r_m0.matched && !r_m0.had_error);
Ok(())
};
t_cleanup(&root);
end_80__
}
});
}

pub(crate) fn bgrep_env_map_envtermdumb() -> EnvMap {
bgrep_env_map(&[(Str::lit("TERM"), Str::lit("dumb"))])
}

pub struct EnvTermDumb;
impl EnvTermDumb {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EnvTermDumb {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_envtermdumb().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_envtermdumb().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_envtermdumb().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

pub(crate) fn bgrep_env_map_envtermdumbforced() -> EnvMap {
bgrep_env_map(&[(Str::lit("TERM"), Str::lit("dumb")), (Str::lit("FORCE_COLOR"), Str::lit("1"))])
}

pub struct EnvTermDumbForced;
impl EnvTermDumbForced {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for EnvTermDumbForced {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_envtermdumbforced().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_envtermdumbforced().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_envtermdumbforced().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

pub(crate) fn dir_search_out(root: &str, opts: &Options) -> Result<Str, rt::OneOf3<Errno, Malformed, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf3::C)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let _out: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], opts, &e, false, 1, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok(bytes_to_str(&sink).map_err(rt::OneOf3::B)?)
}

#[test]
fn p_p_greek_reaches_script_extensions_combining_marks_that_p_script_greek_skips() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("\\p{Greek}+")])?;
assert_eq!(&*whole_out("漢 \u{1F600} \u{0342} α\n日本語\n", &o)?, "漢 \u{1F600} \u{0342} α\n");
let explicit: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("\\p{Script=Greek}+")])?;
assert_eq!(&*whole_out("漢 \u{1F600} \u{0342}\n", &explicit)?, "");
Ok(())
});
}

pub(crate) fn bgrep_env_map_userprofileonlyenv() -> EnvMap {
bgrep_env_map(&[(Str::lit("USERPROFILE"), Str::lit("C:/Users/Alice"))])
}

pub struct UserProfileOnlyEnv;
impl UserProfileOnlyEnv {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for UserProfileOnlyEnv {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_userprofileonlyenv().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_userprofileonlyenv().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_userprofileonlyenv().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Err(rt::sys::io(IoKind::Other(0), ""))
}
}

/// `RootIgnore.custom` verdict for one walked entry when `--ignore-file` rules are loaded at the
/// walked root's cwd-relative `prefix` (empty for `.` or the cwd itself).
pub(crate) fn t_ig_verdict(ig_path: &str, prefix: &str, parent: &[u8], name: &[u8], is_dir: bool) -> Result<Option<bool>, Fault> {
let mut r: heme_walk::RootIgnore = heme_walk::RootIgnore::empty();
load_custom_ignore_files(&mut r, &argv_opts(&[Str::lit("--ignore-file"), rt::owned(&ig_path), Str::lit("needle")])?, prefix);
let dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(false);
let mut sc: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
Ok(r.entry_verdict(&dig, parent, name, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, &mut sc))
}

#[test]
fn regression_default_engine_resolves_scx_script_extensions_age_like_ripgrep() {
rt::testing::check(|| {
{
let _layer_91 = rt::sys::SystemFs::provide();

// U+03B1 is Script=Greek; U+0342 is Script=Inherited but Script_Extensions=Greek.
assert_eq!(&*whole_out("α\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{scx=Greek}")])?)?, "α\n");
assert_eq!(&*whole_out("α\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Script_Extensions=Greek}")])?)?, "α\n");
assert_eq!(&*whole_out("\u{0342}\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{scx=Greek}")])?)?, "\u{0342}\n");
assert_eq!(&*whole_out("\u{0342}\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Script=Greek}")])?)?, "");
// Age is cumulative: 'A' (1.1) counts through 3.0, U+1D56C (3.1) does not.
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=3.0}")])?)?, "A\n");
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=V3_0}")])?)?, "A\n");
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=v30}")])?)?, "A\n");
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=1.1}")])?)?, "A\n");
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=v160}")])?)?, "A\n");
assert_eq!(&*whole_out("\u{1d56c}\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=3.0}")])?)?, "");
assert_eq!(&*whole_out("\u{1d56c}\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\p{Age=3.1}")])?)?, "\u{1d56c}\n");
// LM3 folds case and drops `_`/`-`/space only: the dot and a leading `v` stay significant,
// so these spellings name no version (`rg` rejects every one of them too).
assert!(Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("\\p{Age=11}")])?).is_err());
assert!(Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("\\p{Age=30}")])?).is_err());
assert!(Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("\\p{Age=1.2.0}")])?).is_err());
assert!(Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("\\p{Age=3v0}")])?).is_err());
// `-P` keeps PCRE2's bare-name Script_Extensions meaning and rejects Age.
assert_eq!(&*whole_out("\u{0342}\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("\\p{Greek}")])?)?, "\u{0342}\n");
assert!(Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("\\p{Age=3.0}")])?).is_err());
Ok(())
}
});
}

/// Scans `root` for every file while ignore file `name` is chmod-unreadable, restoring and
/// removing it afterwards (a 000 file cannot be reopened, so the descriptor stays open throughout).
pub(crate) fn t_scan_with_unreadable_ignore(root: &str, name: &str) -> Result<(bool, bool, Str), rt::OneOf5<Errno, Fault, IoError, Malformed, heme_regex::Refused>> {
let p: Str = t_host_join(root, name);
rt::sys::fs::write(&p, &text("*.log\n")).map_err(rt::OneOf5::C)?;
let fd: Fd = rt::os::open(&p, rt::os::O_RDONLY, 0).map_err(rt::OneOf5::A)?;
let end_92__ = 'defer_92: {
match rt::os::fchmod(fd.raw, 0) { Ok(v) => v, Err(e) => break 'defer_92 Err(rt::OneOf5::A(e)) };
let (m, err, _t, out) = match run_par_dir(&rt::owned(&root), &(match argv_opts(&[Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_92 Err(rt::OneOf5::B(e)) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_92 Err(match e { rt::OneOf3::A(e) => rt::OneOf5::A(e), rt::OneOf3::B(e) => rt::OneOf5::D(e), rt::OneOf3::C(e) => rt::OneOf5::E(e) }) };
match rt::os::fchmod(fd.raw, 420) { Ok(v) => v, Err(e) => break 'defer_92 Err(rt::OneOf5::A(e)) };
rt::os::unlink_quiet(&p);
Ok((m, err, out))
};
rt::os::close_quiet(fd);
end_92__
}

/// One raw argv token of plain text, for `check_argv_utf8` tests.
pub(crate) fn raw_str(text: &str) -> Bytes {
text.as_bytes().to_vec()
}

/// One raw argv token: `text` followed by `tail`, a byte that is never valid UTF-8 (0xFD..0xFF).
pub(crate) fn raw_token(text: &str, tail: u8) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(text.len() + 1);
rt::push_bytes(&mut b, text.as_bytes());
rt::push_byte(&mut b, tail);
b
}

/// The `Fault.Usage` message `check_argv_utf8` raises for raw argv `raw`, or `<ok>`.
pub(crate) fn argv_utf8_msg(raw: &Vec<Bytes>) -> Str {
match 'try_93: {
match check_argv_utf8(raw) { Ok(v) => v, Err(e) => break 'try_93 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg, Err(Fault::Help) => Str::lit("<help>"), Err(Fault::Version) => Str::lit("<version>"), Err(Fault::TypeList) => Str::lit("<type-list>"), }
}

/// The `Fault.Usage` message `run_with_args` raises, or `<ok>`.
pub(crate) fn run_usage_msg(argv: &Vec<Str>) -> Str {
match 'try_94: {
let _r: RunResult = match run_with_args(argv, &Vec::new()) { Ok(v) => v, Err(e) => break 'try_94 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(rt::OneOf6::B(Fault::Usage(msg))) => msg, Err(rt::OneOf6::B(Fault::Help)) => Str::lit("<help>"), Err(rt::OneOf6::B(Fault::Version)) => Str::lit("<version>"), Err(rt::OneOf6::B(Fault::TypeList)) => Str::lit("<type-list>"), Err(rt::OneOf6::C(IoError { .. })) => Str::lit("<io-error>"), Err(rt::OneOf6::A(Errno { .. })) => Str::lit("<errno>"), Err(rt::OneOf6::D(Malformed { .. })) => Str::lit("<malformed>"), Err(rt::OneOf6::F(heme_regex::Refused { .. })) => Str::lit("<regex-refused>"), Err(rt::OneOf6::E(NotFound {  })) => Str::lit("<not-found>"), }
}

#[test]
fn end_to_end_e_g_and_f_equal_forms_search_the_same_text_as_their_spaced_forms() {
rt::testing::check(|| {
{
let _layer_96 = rt::tasks::deterministic();
let _layer_97 = rt::sys::SystemProcess::provide();
let _layer_98 = rt::sys::SystemFs::provide();
let _layer_99 = rt::sys::SystemEnv::provide();
let _layer_100 = FakePipe::provide();
let _layer_101 = rt::sys::clock::Live::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_eq")?;
let end_95__ = 'defer_95: {
let only_rs: Str = rt::path::join(&root, "only.rs");
let pf: Str = rt::path::join(&root, "pat.pat");
match rt::sys::fs::write(&only_rs, &text("alpha rs\n")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
match rt::sys::fs::write(&pf, &text("alpha\n")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
assert!((match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("-e=alpha"), root.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("-e=zzz"), root.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) }).matched);
// -g=*.txt excludes the only .rs file; -g=*.rs keeps it. A literal "=*.txt" glob matches neither.
assert!(!(match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("-e=alpha"), Str::lit("-g=*.txt"), root.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) }).matched);
assert!((match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("-e=alpha"), Str::lit("-g=*.rs"), root.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) }).matched);
// -f=FILE opens the file the '=' prefixes rather than a file literally named "=...".
assert!((match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), rt::text(&[&"-f=", &pf]), root.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) }).matched);
Ok(())
};
t_cleanup(&root);
end_95__
}
});
}

#[test]
fn invalid_utf_8_in_a_f_pattern_file_fails_closed_with_exit_code_2_even_under_f_and_e_none() {
rt::testing::check(|| {
{
let _layer_103 = rt::tasks::deterministic();
let _layer_104 = rt::sys::SystemProcess::provide();
let _layer_105 = rt::sys::SystemFs::provide();
let _layer_106 = rt::sys::SystemEnv::provide();
let _layer_107 = FakePipe::provide();
let _layer_108 = rt::sys::clock::Live::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_badpat")?;
let end_102__ = 'defer_102: {
let target: Str = rt::path::join(&root, "t.txt");
let pf: Str = rt::path::join(&root, "pf2.txt");
let good: Str = rt::path::join(&root, "good.txt");
match rt::sys::fs::write(&target, &text("alpha\nbravo\n")) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
match rt::sys::fs::write(&good, &text("alpha\nbravo\n")) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let mut bad: Bytes = Bytes::with_capacity(24);
rt::push_bytes(&mut bad, "alpha\n".as_bytes());
rt::push_byte(&mut bad, 0xFF);
rt::push_byte(&mut bad, 0xFE);
rt::push_bytes(&mut bad, " bravo\n".as_bytes());
match rt::sys::fs::write(&pf, &bad) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
assert!(run_usage_msg(&vec![Str::lit("--no-config"), Str::lit("-f"), pf.clone(), target.clone()]).contains("found invalid UTF-8 in pattern"));
assert!(run_usage_msg(&vec![Str::lit("--no-config"), Str::lit("-F"), Str::lit("-f"), pf.clone(), target.clone()]).contains("found invalid UTF-8 in pattern"));
assert!(run_usage_msg(&vec![Str::lit("--no-config"), Str::lit("-E"), Str::lit("none"), Str::lit("-f"), pf.clone(), target.clone()]).contains("found invalid UTF-8 in pattern"));
// A well-formed pattern file still loads and searches.
assert!((match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("-f"), good, target], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) }).matched);
Ok(())
};
t_cleanup(&root);
end_102__
}
});
}

#[test]
fn altplan_option_planning_distinguishes_some_0_from_none_and_handles_empty_needle_sets() {
rt::testing::check(|| {
assert!(improves(0, None));
assert!(improves(u64::MAX, None));
assert!(!improves(0, Some(0)));
assert!(!improves(1, Some(0)));
assert!(improves(0, Some(1)));
let needles: Vec<Vec<u8>> = vec![text("QA"), text("QB"), text("QC"), text("QD"), text("RA"), text("RB")];
let Some(sr_none) = best_set_range(&needles, 2, false, None) else {
assert!(false);
return Ok(());
};
assert_eq!(sr_none.set_col, 0);
let Some(sr_skip0) = best_set_range(&needles, 2, false, Some(0)) else {
assert!(false);
return Ok(());
};
assert_eq!(sr_skip0.set_col, 1);
let Some(sr_skip1) = best_set_range(&needles, 2, false, Some(1)) else {
assert!(false);
return Ok(());
};
assert_eq!(sr_skip1.set_col, 0);
let plan: AltPlan = AltPlan::build(&needles, false);
assert_eq!(plan.min_len, 2);
let Some(p_sr) = plan.set_range else {
assert!(false);
return Ok(());
};
let Some(p_alt) = plan.set_range_alt else {
assert!(false);
return Ok(());
};
assert!(p_sr.set_col == 0 && p_alt.set_col == 1);
let empty_plan: AltPlan = AltPlan::build(&Vec::new(), false);
assert!(empty_plan.min_len == 0 && matches!(empty_plan.set_range, None) && matches!(empty_plan.set_range_alt, None));
let blanks: AltPlan = AltPlan::build(&vec![text(""), text("")], false);
assert!(blanks.min_len == 0 && matches!(blanks.set_range, None) && matches!(blanks.set_range_alt, None));
let shared: Vec<Vec<u8>> = vec![text("zzx"), text("zzy")];
let Some(cp) = best_common_pair(&shared, 3, false, 2) else {
assert!(false);
return Ok(());
};
assert!(cp.k1 == 0 && cp.k2 == 1);
let small: Vec<Vec<u8>> = vec![text("zxa"), text("zxb")];
let Some(sp) = best_small_pair(&small, 3, false, 2, false) else {
assert!(false);
return Ok(());
};
assert!(sp.has_c2 && sp.c2 != sp.c0 && sp.c2 != sp.c1);
Ok(())
});
}

#[test]
fn w4_smallquad_and_lazy_c2_trip3_parity_adaptive_bailout_cap_16_and_direct_guards() {
rt::testing::check(|| {
let empty: &[u8] = b"";
let umax: u64 = u64::MAX;
// best_small_quad construction guards.
assert!(matches!(best_small_quad(&Vec::new(), 4, 0), None));
assert!(matches!(best_small_quad(&vec![text("aa"), text("bb"), text("cc")], 2, 3), None));
assert!(matches!(best_small_quad(&vec![text("a"), text("b"), text("c"), text("d")], 1, 4), None));
assert!(matches!(best_small_quad(&vec![text("aa"), text("bb"), text("cc"), text("dd"), text("ee")], 2, 5), None));
assert!(matches!(best_small_quad(&vec![text("aa"), text("bb"), text("cc"), text("dd"), text("ee")], 2, 4), None));
assert!(matches!(best_small_quad(&vec![text("aa"), text("b"), text("cc"), text("dd")], 2, 4), None));
// Rare-c0 4-branch plan (GOMAXPROCS|FIXME|HACK|SAFETY) picks rare_c0 = true.
let rare_plan: AltPlan = AltPlan::build(&vec![text("GOMAXPROCS"), text("FIXME"), text("HACK"), text("SAFETY")], false);
let Some(rq) = rare_plan.small_quad else {
assert!(false);
return Ok(());
};
assert!(rq.rare_c0 && rq.has_c2);
// Folded 4-branch plan leaves small_quad = .None.
let fold_plan: AltPlan = AltPlan::build(&vec![text("GOMAXPROCS"), text("FIXME"), text("HACK"), text("SAFETY")], true);
assert!(matches!(fold_plan.small_quad, None));
// Common-c0 4-branch plan (dictionary|algorithm|compressor|function) picks rare_c0 = false, has_c2 = true.
let com_plan: AltPlan = AltPlan::build(&vec![text("dictionary"), text("algorithm"), text("compressor"), text("function")], false);
let Some(cq) = com_plan.small_quad else {
assert!(false);
return Ok(());
};
assert!(!cq.rare_c0 && cq.has_c2);
// min_len == 2 leaves has_c2 = false.
let two_plan: AltPlan = AltPlan::build(&vec![text("ax"), text("by"), text("cz"), text("dw")], false);
let Some(tq) = two_plan.small_quad else {
assert!(false);
return Ok(());
};
assert!(!tq.has_c2);
// Direct upfront guards on next_quad1_hit128, next_quad2_hit64, quad_c2_first_bit, alt_next_quad_exact, next_trip3_hit64, trip3_c2_first_bit.
assert_eq!(next_quad1_hit128(empty, 0, rq), 0);
assert_eq!(next_quad1_hit128(b"abc", 3, rq), 3);
assert_eq!(next_quad1_hit128(b"abc", umax, rq), 3);
assert_eq!(next_quad2_hit64(empty, empty, empty, 0, cq), 0);
assert_eq!(next_quad2_hit64(b"abcd", b"ab", b"abcd", 0, cq), 4);
assert_eq!(next_quad2_hit64(b"abcd", b"abcd", b"ab", 0, cq), 4);
assert_eq!(next_quad2_hit64(b"abcd", b"abcd", b"abcd", umax, cq), 4);
assert_eq!(quad_c2_first_bit(empty, empty, empty, 0, 1, cq), 64);
assert_eq!(quad_c2_first_bit(b"abcd", b"abcd", b"abcd", 0, 0, cq), 64);
assert_eq!(quad_c2_first_bit(b"abcd", b"abcd", b"abcd", 0, 1, tq), 64);
assert_eq!(quad_c2_first_bit(b"abcd", b"ab", b"abcd", 0, 1, cq), 64);
assert_eq!(quad_c2_first_bit(b"abcd", b"abcd", b"abcd", 4, 1, cq), 64);
assert!(matches!(alt_next_quad_exact(empty, 0, cq, &com_plan, false), None));
assert!(matches!(alt_next_quad_exact(b"short", 0, cq, &com_plan, false), None));
assert!(matches!(alt_next_quad_exact(b"dictionary", 3, cq, &com_plan, false), None));
assert!(matches!(alt_next_quad_exact(b"dictionary", umax, cq, &com_plan, false), None));
let bad_sq: SmallQuad = SmallQuad { c0: 99, ..cq };
assert!(matches!(alt_next_quad_exact(b"dictionary", 0, bad_sq, &com_plan, false), None));
let bad_sq2: SmallQuad = SmallQuad { c2: 99, ..cq };
assert!(matches!(alt_next_quad_exact(b"dictionary", 0, bad_sq2, &com_plan, false), None));
let empty_plan: AltPlan = AltPlan::build(&Vec::new(), false);
assert!(matches!(alt_next_quad_exact(b"dictionary", 0, cq, &empty_plan, false), None));
let trip_plan: AltPlan = AltPlan::build(&vec![text("dictionary"), text("algorithm"), text("compressor")], false);
let Some(sp) = trip_plan.small_pair else {
assert!(false);
return Ok(());
};
assert_eq!(next_trip3_hit64(empty, empty, empty, 0, sp), 0);
assert_eq!(next_trip3_hit64(b"abcd", b"ab", b"abcd", 0, sp), 4);
assert_eq!(next_trip3_hit64(b"abcd", b"abcd", b"ab", 0, sp), 4);
assert_eq!(next_trip3_hit64(b"abcd", b"abcd", b"abcd", umax, sp), 4);
assert_eq!(trip3_c2_first_bit(empty, empty, empty, 0, 1, sp), 64);
assert_eq!(trip3_c2_first_bit(b"abcd", b"abcd", b"abcd", 0, 0, sp), 64);
assert_eq!(trip3_c2_first_bit(b"abcd", b"ab", b"abcd", 0, 1, sp), 64);
assert_eq!(trip3_c2_first_bit(b"abcd", b"abcd", b"abcd", 4, 1, sp), 64);
// cap = 16 in best_small_pair reaches rare columns at index >= 8 when prefix 0..8 is shared/common.
let long3: Vec<Vec<u8>> = vec![text("aaaaaaaaaaaa!x"), text("aaaaaaaaaaaa!y"), text("aaaaaaaaaaaa!z")];
let Some(lsp) = best_small_pair(&long3, 14, false, 3, false) else {
assert!(false);
return Ok(());
};
assert!((lsp.c0 >= 8 || lsp.c1 >= 8));
// Adaptive bailout in alt_next_quad_exact: flood rq's c0 bytes without full matches, then place a real match.
let mut flood: Bytes = Bytes::with_capacity(4096);
for _ in 0u64..128 {
rt::push_byte(&mut flood, rq.a0);
rt::push_byte(&mut flood, rq.a1);
rt::push_byte(&mut flood, rq.a2);
rt::push_byte(&mut flood, rq.a3);
rt::push_bytes(&mut flood, b"____");
}
let match_pos: u64 = flood.len() as u64;
rt::push_bytes(&mut flood, b"SAFETY\n");
let Some(found_r) = alt_next_quad_exact(&flood, 0, rq, &rare_plan, false) else {
assert!(false);
return Ok(());
};
assert!(found_r.start == match_pos && found_r.end == match_pos + 6);
// Boundary-offset parity (0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129) for 3-branch and 4-branch alternations.
let offs: &[u64] = &[0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129];
let mut hay: Bytes = Bytes::new();
for oi in 0u64..offs.len() as u64 {
hay.clear();
for _ in 0u64..offs[oi as usize] {
rt::push_byte(&mut hay, b'.');
}
rt::push_bytes(&mut hay, b"dictxx algxxx funcxx function\n");
for _ in 0u64..40 {
rt::push_byte(&mut hay, b'.');
}
rt::push_bytes(&mut hay, b"dictionary and compressor\n");
let s_hay: Str = bytes_to_str(&hay)?;
assert_eq!(&*whole_out(&s_hay, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), Str::lit("dictionary|algorithm|compressor|function")])?)?, "2\n");
assert_eq!(&*whole_out(&s_hay, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("dictionary|algorithm|compressor|function")])?)?, "function\ndictionary\ncompressor\n");
assert_eq!(&*whole_out(&s_hay, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), Str::lit("dictionary|algorithm|compressor")])?)?, "1\n");
assert_eq!(&*whole_out(&s_hay, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("dictionary|algorithm|compressor")])?)?, "dictionary\ncompressor\n");
}
// Word boundary (-w) and 2-byte quad (has_c2 = false).
assert_eq!(&*whole_out("xfunction function myax ax\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("-o"), Str::lit("dictionary|algorithm|compressor|function")])?)?, "function\n");
assert_eq!(&*whole_out("00 ax 11 by 22 cz 33 dw\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("ax|by|cz|dw")])?)?, "ax\nby\ncz\ndw\n");
// Overlapping prefix with 4 branches picks leftmost.
assert_eq!(&*whole_out("xx foobar baz qux\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("foo|foobar|baz|qux")])?)?, "foo\nbaz\nqux\n");
Ok(())
});
}

/// The first AST required-literal alternation set for `q`, or empty when none.
pub(crate) fn inner_req_alts(q: &str) -> Result<Vec<Str>, heme_regex::Refused> {
let p: heme_regex::Parsed = heme_regex::parse_runtime(q)?;
let ss: Vec<Vec<Str>> = p.required_literal_sets();
if !ss.is_empty() {
Ok(rt::clone_vec(&ss[0]))
} else {
Ok(Vec::new())
}
}

#[test]
fn bgrep_w6_count_byte_avx2_pike_span_relaxation_suffix_check_sk_teddy_and_inner_req_alts() {
rt::testing::check(|| {
// 1. count_byte_avx2 boundary sizes (0..=16384)
let sizes: &[u64] = &[0, 1, 31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 255, 256, 8191, 8192, 8193, 16384];
let mut b: Bytes = Bytes::new();
for si in 0u64..sizes.len() as u64 {
b.clear();
let mut want: u64 = 0;
for i in 0u64..sizes[si as usize] {
if (i % 7) == 0 || i == sizes[si as usize] - 1 {
rt::push_byte(&mut b, b'\n');
want += 1;
} else {
rt::push_byte(&mut b, b'a');
}
}
assert_eq!(count_byte_avx2(&b, b'\n'), want);
}
// 2. pattern_needs_pike_spans_fold soundness
assert!(!pattern_needs_pike_spans("\\w+@\\w+\\.\\w+"));
assert!(!pattern_needs_pike_spans("[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}"));
assert!(!pattern_needs_pike_spans("[a-z.]+\\.[a-z]{2,}"));
assert!(pattern_needs_pike_spans("[a-z.]+\\.[a-z]{2,}\\b"));
assert!(pattern_needs_pike_spans("a{1,2}(?:aa)?"));
assert!(pattern_needs_pike_spans("a+a"));
assert!(pattern_needs_pike_spans("[a-z]+a{0}[a-z]+"));
assert!(!pattern_needs_pike_spans_fold("a+b+", true));
assert!(pattern_needs_pike_spans_fold("a+a", true));
// 3. try_build_suffix_check exact vs non-exact and Unicode \d
let Some(sc1) = try_build_suffix_check("[0-9]{4}ms", false) else {
assert!(false);
return Ok(());
};
assert!(sc1.exact && sc1.min_len == 6);
let Some(sc2) = try_build_suffix_check("[1-9][0-9]{2,}", false) else {
assert!(false);
return Ok(());
};
assert!(sc2.exact && sc2.min_len == 3);
let Some(sc3) = try_build_suffix_check("[A-Z]+\"", false) else {
assert!(false);
return Ok(());
};
assert!(!sc3.exact);
assert!(matches!(try_build_suffix_check("\\d{4}", false), None));
let Some(sc4) = try_build_suffix_check("\\d{4}", true) else {
assert!(false);
return Ok(());
};
assert!(sc4.exact);
// 4. build_sk_teddy orbit expansion + 64-literal cap + -w overlap parity
assert!(matches!(build_sk_teddy(&vec![text("sherlock"), text("holmes"), text("watson")]), Some(_)));
assert!(matches!(build_sk_teddy(&vec![text("sssssss"), text("a")]), None));
assert_eq!(&*whole_out("as ash a\u{017f} a\u{017f}h\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("as|ash")])?)?, "as\nash\na\u{017f}\na\u{017f}h\n");
assert_eq!(&*whole_out("x\u{017f}herloc\u{212a}x \u{017f}herloc\u{212a} \u{212a}elvin\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-w"), Str::lit("-o"), Str::lit("sherlock|kelvin|holmes")])?)?, "\u{017f}herloc\u{212a}\n\u{212a}elvin\n");
// 5. inner_req_alts (AST required_literal_sets) mandatory vs optional groups
assert_eq!(inner_req_alts("\"msg\":\"[^\"]*(?:failed|timeout|error)[^\"]*\"")?.len() as u64, 3);
assert_eq!(inner_req_alts("foo(?:bar|baz)?")?.len() as u64, 0);
assert_eq!(inner_req_alts("foo(?:bar|baz){0,1}")?.len() as u64, 0);
assert!(matches!(heme_regex::parse_runtime("foo(?:bar|baz){,2}"), Err(_)));
assert_eq!(inner_req_alts("foo(?:bar|baz){0,2}")?.len() as u64, 0);
// 6. q_scan_flags + direct -o -m1 + -n + field separator
assert_eq!(q_scan_flags("foo(?:bar|baz)"), 0);
assert!((q_scan_flags("foo|bar") & 1) != 0);
assert!((q_scan_flags("(?i)foo") & 2) != 0);
assert_eq!(&*whole_out("foo bar foo\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("-m1"), Str::lit("foo")])?)?, "foo\nfoo\n");
assert_eq!(&*whole_out("miss\nfoo bar foo\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-o"), Str::lit("-m1"), Str::lit("foo")])?)?, "2:foo\n2:foo\n");
// 7. best_small_pair prefers differing column when prefer_diff is true
let Some(spd) = best_small_pair(&vec![text("\"level\":\"error\""), text("\"level\":\"warn\"")], 14, false, 2, true) else {
assert!(false);
return Ok(());
};
assert!((spd.a0 != spd.a1 || spd.b0 != spd.b1));
Ok(())
});
}

#[test]
fn bgrep_w6_r2_suffix_check_range_stacked_quant_nested_posix_class_scan_spaced_bounds_and_stacked_repeat_pike_spans() {
rt::testing::check(|| {
// 1. try_build_suffix_check rejects leading/trailing '-' and set-op range endpoints, stacked repeats, and spaced bounds.
assert!(matches!(try_build_suffix_check("[--a]", false), None));
assert!(matches!(try_build_suffix_check("[--z]", false), None));
assert!(matches!(try_build_suffix_check("[!--]", false), None));
assert!(matches!(try_build_suffix_check("[&-&]", false), None));
assert!(matches!(try_build_suffix_check("[~-~]", false), None));
assert!(matches!(try_build_suffix_check("[0-9]{2}*", false), None));
assert!(matches!(try_build_suffix_check("[0-9]+*", false), None));
assert!(matches!(try_build_suffix_check("c{2}{0}", false), None));
assert!(matches!(try_build_suffix_check("[0-9]{2}+Z", false), None));
assert!(matches!(try_build_suffix_check("[0-9]{ 0,1}", false), None));
assert!(matches!(try_build_suffix_check("[0-9]{2}??", false), None));
assert_eq!(&*whole_out("ab0\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[--a]")])?)?, "");
assert_eq!(&*whole_out("ab-\naba\nab0\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[--a]")])?)?, "ab-\naba\n");
assert_eq!(&*whole_out("ab\"\nab-\nab!\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[!--]")])?)?, "ab!\n");
assert_eq!(&*whole_out("fooa\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("foo[--z]")])?)?, "");
assert_eq!(&*whole_out("foo-\nfooz\nfooa\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("foo[--z]")])?)?, "foo-\nfooz\n");
assert_eq!(&*whole_out("ab\nabx\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[0-9]{2}*")])?)?, "ab\nabx\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[0-9]+*")])?)?, "ab\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("abc{2}{0}")])?)?, "ab\n");
assert_eq!(&*whole_out("foo12Z\nfoo123Z\nfoo1234Z\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("foo[0-9]{2}+Z")])?)?, "foo12Z\nfoo1234Z\n");
assert_eq!(&*whole_out("ab\nab5\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[0-9]{ 0,1}")])?)?, "ab\nab5\n");
// 2. q_scan_flags & inner_req_alts track leading ']', POSIX [:...:], nested [...], spaced bounds, and stacked repeats.
assert!((q_scan_flags(".*ab[[:digit:](](?:foo|bar)|.*abQ") & 1) != 0);
assert_eq!(q_scan_flags("ab[[:digit:]"), 3);
assert_eq!(inner_req_alts("ab[](?:foo|bar)]")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab[^](?:foo|bar)]")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab[[:digit:](?:foo|bar)]")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab[[a-z](?:foo|bar)]")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab(?:[[:digit:])]x|(?:foo|bar))")?.len() as u64, 0);
assert_eq!(inner_req_alts("foo[[:alpha:](bar|baz)]")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab[[:digit:]](?:foo|bar)")?.len() as u64, 2);
assert_eq!(inner_req_alts("ab(?:foo|bar){ 0,1}z")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab(?:foo|bar){\u{00a0}0,1}z")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab(?:foo|bar)+*z")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab(?:foo|bar){2}{0}z")?.len() as u64, 0);
assert_eq!(inner_req_alts("ab(?:foo|bar){2}+z")?.len() as u64, 4);
assert_eq!(inner_req_alts("ab(?:foo|bar)+??z")?.len() as u64, 0);
let mut abx64: Bytes = Bytes::new();
let mut abr64: Bytes = Bytes::new();
let mut ab064: Bytes = Bytes::new();
let mut foo064: Bytes = Bytes::new();
let mut foo65: Bytes = Bytes::new();
for _ in 0u64..64 {
rt::push_bytes(&mut abx64, "abx\n".as_bytes());
rt::push_bytes(&mut abr64, "ab]\n".as_bytes());
rt::push_bytes(&mut ab064, "ab0\n".as_bytes());
rt::push_bytes(&mut foo064, "foo0\n".as_bytes());
rt::push_bytes(&mut foo65, "foo\n".as_bytes());
}
rt::push_bytes(&mut foo65, "foo\n".as_bytes());
let px: Str = bytes_to_str(&abx64)?;
let pr: Str = bytes_to_str(&abr64)?;
let p0: Str = bytes_to_str(&ab064)?;
let pf0: Str = bytes_to_str(&foo064)?;
let pf65: Str = bytes_to_str(&foo65)?;
assert_eq!(&*whole_out(&rt::text(&[&px, &"abf\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[](?:foo|bar)]")])?)?, "abf\n");
assert_eq!(&*whole_out(&rt::text(&[&pr, &"abx\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[^](?:foo|bar)]")])?)?, "abx\n");
assert_eq!(&*whole_out(&rt::text(&[&px, &"ab1\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[[:digit:](?:foo|bar)]")])?)?, "ab1\n");
assert_eq!(&*whole_out(&rt::text(&[&p0, &"aba\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab[[a-z](?:foo|bar)]")])?)?, "aba\n");
assert_eq!(&*whole_out(&rt::text(&[&px, &"ab1x\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab(?:[[:digit:])]x|(?:foo|bar))")])?)?, "ab1x\n");
assert_eq!(&*whole_out(&rt::text(&[&pf0, &"fooa\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("foo[[:alpha:](bar|baz)]")])?)?, "fooa\n");
assert_eq!(&*whole_out(&rt::text(&[&px, &"abz\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab(?:foo|bar){ 0,1}z")])?)?, "abz\n");
assert_eq!(&*whole_out(&rt::text(&[&px, &"abz\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab(?:foo|bar){\u{00a0}0,1}z")])?)?, "abz\n");
assert_eq!(&*whole_out(&rt::text(&[&px, &"abz\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab(?:foo|bar)+*z")])?)?, "abz\n");
assert_eq!(&*whole_out(&rt::text(&[&px, &"abz\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("ab(?:foo|bar){2}{0}z")])?)?, "abz\n");
assert_eq!(&*whole_out(&pf65, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("foo(?:bar|baz){ 0,1}")])?)?, &*pf65);
// 3. pattern_needs_pike_spans rejects stacked quantifiers (including '+') so -o matches PikeVM leftmost-first.
assert!(pattern_needs_pike_spans("a+b?[ac]{2}+"));
assert!(pattern_needs_pike_spans("c+a{2}+a{3}+"));
assert!(pattern_needs_pike_spans("a++"));
assert!(pattern_needs_pike_spans("a{2}{0}"));
assert_eq!(&*whole_out("aaccc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("a+b?[ac]{2}+")])?)?, "aacc\n");
assert_eq!(&*whole_out("caaaaaaaaaa\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("c+a{2}+a{3}+")])?)?, "caaaaaaaaa\n");
Ok(())
});
}

#[test]
fn bgrep_adaptive_multi_hint_alt_req_plan_switch_and_trial_revert() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::with_capacity((220 * 32 + 32) as usize);
for i in 0u64..220 {
if i % 2 == 1 {
if i % 10 == 3 {
rt::push_bytes(&mut buf, "svc-20 host=node-01 ms=850\n".as_bytes());
} else {
rt::push_bytes(&mut buf, "svc-20 host=node-01 ms=100\n".as_bytes());
}
} else if i == 0 || i == 126 || i == 128 || i == 200 {
rt::push_bytes(&mut buf, "svc-01 host=node-01 ms=850\n".as_bytes());
} else {
rt::push_bytes(&mut buf, "svc-01 host=node-01 ms=100\n".as_bytes());
}
}
rt::push_bytes(&mut buf, "svc-15 host=node-01 ms=999".as_bytes());
let data: Str = bytes_to_str(&buf)?;
// Normal alt_req_plan path: switch after 64 primary hits (line 127 / i==126 is the 64th
// svc-01 line), with matches before, at, and after the switch plus the no-newline EOF line.
let pat_a: Str = Str::lit("svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_a.clone()])?)?, "svc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-15 host=node-01 ms=999\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_a.clone()])?)?, "5\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_a.clone()])?)?, "1:svc-01 host=node-01 ms=850\n127:svc-01 host=node-01 ms=850\n129:svc-01 host=node-01 ms=850\n201:svc-01 host=node-01 ms=850\n221:svc-15 host=node-01 ms=999\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-m"), Str::lit("3"), pat_a.clone()])?)?, "svc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), pat_a.clone()])?)?, "svc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-15 host=node-01 ms=999\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), Str::lit("-v"), pat_a.clone()])?)?, "216\n");
// Dense 100% alt literal (host=node-0/1 hits every line): the 64-hit trial starts at line
// 128 and reverts around line 192, still matching every even svc-01 line plus svc-15.
let pat_b: Str = Str::lit("svc-(0[0-9]|1[0-5]).*host=node-[01]");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_b.clone()])?)?, "111\n");
let b_n: Str = whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_b.clone()])?)?;
assert!(b_n.contains("127:svc-01 host=node-01 ms=850\n"));
assert!(!b_n.contains("128:"));
assert!(b_n.contains("129:svc-01 host=node-01 ms=850\n"));
assert!(b_n.contains("191:svc-01 host=node-01 ms=100\n"));
assert!(!b_n.contains("192:"));
assert!(b_n.contains("193:svc-01 host=node-01 ms=100\n"));
assert!(b_n.contains("221:svc-15 host=node-01 ms=999\n"));
// Optional class: must not drop ms=100 lines (no required-literal set, so normal hint scan).
let pat_opt: Str = Str::lit("svc-(0[0-9]|1[0-5]).*ms=[89]?");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_opt.clone()])?)?, "111\n");
let opt_n: Str = whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_opt.clone()])?)?;
assert!(opt_n.contains("1:svc-01 host=node-01 ms=850\n"));
assert!(opt_n.contains("221:svc-15 host=node-01 ms=999\n"));
// Unicode long-s fold inside an inline (?i:...) group must still match.
let pat_fold: Str = Str::lit("svc-(0[0-9]|1[0-5]).*(?i:ms)=[89]");
assert_eq!(&*whole_out("svc-01 m\u{017f}=8\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_fold])?)?, "svc-01 m\u{017f}=8\n");
// AST required-literal sets and plan ranking choose ms=8/ms=9 over the svc hint prefix.
let want_a: Vec<Str> = inner_req_alts(&pat_a)?;
assert!(want_a.len() == 2 && want_a[0] == "ms=8" && want_a[1] == "ms=9");
let eng_a: Engine = Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_a.clone()])?)?;
match eng_a {
Engine::Regex { alt_req_plan, .. } => {
let Some(ap) = &alt_req_plan else {
assert!(false);
return Ok(());
};
assert_eq!(ap.needles.len() as u64, 2);
assert!(&ap.needles[0] == b"ms=8");
assert!(&ap.needles[1] == b"ms=9");
},
_ => { assert!(false); },
}
let first_set: Vec<Str> = vec![Str::lit("svc-0"), Str::lit("svc-1")];
let second_set: Vec<Str> = vec![Str::lit("ms=8"), Str::lit("ms=9")];
let cand_sets: Vec<Vec<Str>> = vec![first_set, second_set];
let req_hints: Vec<Vec<u8>> = vec![text("svc-")];
let picked: Option<AltPlan> = pick_alt_req_plan(&cand_sets, &req_hints);
let Some(picked_ap) = &picked else {
assert!(false);
return Ok(());
};
assert_eq!(picked_ap.needles.len() as u64, 2);
assert!(&picked_ap.needles[0] == b"ms=8");
assert!(&picked_ap.needles[1] == b"ms=9");
Ok(())
});
}

#[test]
fn bgrep_adaptive_trial_eof_committed_handoff_past_32_kib_and_long_line_anchor_window() {
rt::testing::check(|| {
let pat_a: Str = Str::lit("svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}");
// Trial EOF: no alt hits after dense primary lines exits cleanly without rescanning the tail.
let mut eof_buf: Bytes = Bytes::with_capacity((80 * 27) as usize);
for _i in 0u64..80 {
rt::push_bytes(&mut eof_buf, "svc-01 host=node-01 ms=100\n".as_bytes());
}
let eof_data: Str = bytes_to_str(&eof_buf)?;
assert_eq!(&*whole_out(&eof_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_a.clone()])?)?, "");
// Committed keep_alt handoff past 32 KiB: line 1451 is found by the sparse alt plan,
// line 1452 (svc-20) is skipped by the handoff, and line 1453 is found by the handoff.
let mut handoff_buf: Bytes = Bytes::with_capacity((1500 * 27) as usize);
for i in 0u64..1500 {
if i == 1451 {
rt::push_bytes(&mut handoff_buf, "svc-20 host=node-01 ms=850\n".as_bytes());
} else if i == 10 || i == 1450 || i == 1452 {
rt::push_bytes(&mut handoff_buf, "svc-01 host=node-01 ms=850\n".as_bytes());
} else {
rt::push_bytes(&mut handoff_buf, "svc-01 host=node-01 ms=100\n".as_bytes());
}
}
let handoff_data: Str = bytes_to_str(&handoff_buf)?;
assert_eq!(&*whole_out(&handoff_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_a.clone()])?)?, "11:svc-01 host=node-01 ms=850\n1451:svc-01 host=node-01 ms=850\n1453:svc-01 host=node-01 ms=850\n");
assert_eq!(&*whole_out(&handoff_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_a.clone()])?)?, "3\n");
// Long-line stacked quantifier AnchorWindow regression: `try_build_anchor_window` declines
// stacked quantifiers (b1923), so adaptive verification keeps sound `AnchorWindow` enabled
// and the 1034-byte line still emits in full.
let mut long_buf: Bytes = Bytes::with_capacity((64 * 7 + 1024 + 11) as usize);
for _i in 0u64..64 {
rt::push_bytes(&mut long_buf, "aafooa\n".as_bytes());
}
for _i in 0u64..1024 {
rt::push_byte(&mut long_buf, 120);
}
rt::push_bytes(&mut long_buf, "aafooaaz8x\n".as_bytes());
let long_data: Str = bytes_to_str(&long_buf)?;
let mut expected_long_buf: Bytes = Bytes::with_capacity(1024 + 11);
for _i in 0u64..1024 {
rt::push_byte(&mut expected_long_buf, 120);
}
rt::push_bytes(&mut expected_long_buf, "aafooaaz8x\n".as_bytes());
let expected_long_line: Str = bytes_to_str(&expected_long_buf)?;
assert_eq!(&*whole_out(&long_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--no-unicode"), Str::lit("(aa|bb)fooa{1}+z[89]x")])?)?, &*expected_long_line.clone());
assert_eq!(&*whole_out(&long_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa{1}+z[89]x")])?)?, &*expected_long_line.clone());
assert_eq!(&*whole_out(&long_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--no-unicode"), Str::lit("aafooa{1}+z[89]x")])?)?, &*expected_long_line.clone());
assert_eq!(&*whole_out(&long_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("aafooa{1}+z[89]x")])?)?, "aafooaaz8x\n");
// Committed keep_alt handoff on a long line: the 34,850 B trial ends on the harmless "z8x"
// trigger, and the handoff must still emit the trailing 1034-byte line in full.
let mut handoff_long_buf: Bytes = Bytes::with_capacity((64 * 7 + 850 * 41 + 4 + 1024 + 11) as usize);
for _i in 0u64..64 {
rt::push_bytes(&mut handoff_long_buf, "aafooa\n".as_bytes());
}
for _i in 0u64..850 {
rt::push_bytes(&mut handoff_long_buf, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n".as_bytes());
}
rt::push_bytes(&mut handoff_long_buf, "z8x\n".as_bytes());
for _i in 0u64..1024 {
rt::push_byte(&mut handoff_long_buf, 120);
}
rt::push_bytes(&mut handoff_long_buf, "aafooaaz8x\n".as_bytes());
let handoff_long: Str = bytes_to_str(&handoff_long_buf)?;
assert_eq!(&*whole_out(&handoff_long.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--no-unicode"), Str::lit("(aa|bb)fooa{1}+z[89]x")])?)?, &*expected_long_line.clone());
// Lazy-stacked quantifier also traverses `on_regex_line` across the 64-line adaptive handoff.
assert_eq!(&*whole_out(&long_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa{1}+?z[89]x")])?)?, &*expected_long_line);
// Sound variable-count patterns (`{1,2}` keeps leading hints `aafooa` / `bbfooa` so 64 warmup
// lines trigger all 4 restored `AnchorWindow` handoffs, with `alt_req_plan` = `{"z8x","z9x"}`).
match Engine::new(&argv_opts(&[Str::lit("aafooa{1,2}z[89]x")])?)? {
Engine::Regex { hints, alt_req_plan, anchor, .. } => {
assert!(hints.len() == 1 && &hints[0] == b"aafooa");
assert!(matches!(alt_req_plan, Some(_)));
let Some(aw) = &anchor else {
assert!(false);
return Ok(());
};
assert!(&aw.lit == b"aafooa");
},
_ => { assert!(false); },
}
match Engine::new(&argv_opts(&[Str::lit("(aa|bb)fooa{1,2}z[89]x")])?)? {
Engine::Regex { hints, alt_req_plan, anchor, .. } => {
assert_eq!(hints.len() as u64, 2);
assert!(matches!(alt_req_plan, Some(_)));
let Some(aw) = &anchor else {
assert!(false);
return Ok(());
};
assert!(&aw.lit == b"fooa");
},
_ => { assert!(false); },
}
// Sites 1 & 2 (`drive_regex_prefix_anchored` plain, `drive_regex_prefix` `-o`),
// site 3 (`drive_regex_lines_adaptive` trial plain & `-o` with `pike_spans`),
// and site 4 (`drive_regex_lines_adaptive` committed `keep_alt`).
assert_eq!(&*whole_out(&long_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa{1,2}z[89]x")])?)?, &*expected_long_line);
assert_eq!(&*whole_out(&long_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("aafooa{1,2}z[89]x")])?)?, "aafooaaz8x\n");
assert_eq!(&*whole_out(&long_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(aa|bb)fooa{1,2}z[89]x")])?)?, &*expected_long_line);
assert_eq!(&*whole_out(&long_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("(aa|bb)fooa{1,2}z[89]x")])?)?, "aafooaaz8x\n");
assert_eq!(&*whole_out(&handoff_long, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(aa|bb)fooa{1,2}z[89]x")])?)?, &*expected_long_line);
// Negative >= 1 KiB line traversing `alt_req_plan` + restored `AnchorWindow` (`aaa` > `{1,2}`).
let mut miss_buf: Bytes = Bytes::with_capacity((64 * 7 + 1024 + 12) as usize);
for _i in 0u64..64 {
rt::push_bytes(&mut miss_buf, "aafooa\n".as_bytes());
}
for _i in 0u64..1024 {
rt::push_byte(&mut miss_buf, 120);
}
rt::push_bytes(&mut miss_buf, "aafooaaaz8x\n".as_bytes());
let miss_data: Str = bytes_to_str(&miss_buf)?;
assert_eq!(&*whole_out(&miss_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa{1,2}z[89]x")])?)?, "");
assert_eq!(&*whole_out(&miss_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(aa|bb)fooa{1,2}z[89]x")])?)?, "");
// Negated high-byte hex range (`[^\x80-\xff]`) must not drop literal `-` across handoffs.
let mut hex_buf: Bytes = Bytes::with_capacity((64 * 7 + 1024 + 11) as usize);
for _i in 0u64..64 {
rt::push_bytes(&mut hex_buf, "aafooa\n".as_bytes());
}
for _i in 0u64..1024 {
rt::push_byte(&mut hex_buf, 120);
}
rt::push_bytes(&mut hex_buf, "aafooa-z8x\n".as_bytes());
let hex_data: Str = bytes_to_str(&hex_buf)?;
let mut hex_line_buf: Bytes = Bytes::with_capacity(1024 + 11);
for _i in 0u64..1024 {
rt::push_byte(&mut hex_line_buf, 120);
}
rt::push_bytes(&mut hex_line_buf, "aafooa-z8x\n".as_bytes());
let hex_line: Str = bytes_to_str(&hex_line_buf)?;
assert_eq!(&*whole_out(&hex_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa[^\\x80-\\xff]z[89]x")])?)?, &*hex_line);
assert_eq!(&*whole_out(&hex_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("aafooa[^\\x80-\\xff]z[89]x")])?)?, "aafooa-z8x\n");
// Nested bracket class + `(?P<` must be declined by `AnchorWindow` and match across handoffs.
let mut nest_buf: Bytes = Bytes::with_capacity((64 * 7 + 1024 + 13) as usize);
for _i in 0u64..64 {
rt::push_bytes(&mut nest_buf, "aaQfoo\n".as_bytes());
}
for _i in 0u64..1024 {
rt::push_byte(&mut nest_buf, 32);
}
rt::push_bytes(&mut nest_buf, "aaQfooa>0z8x\n".as_bytes());
let nest_data: Str = bytes_to_str(&nest_buf)?;
let mut nest_line_buf: Bytes = Bytes::with_capacity(1024 + 13);
for _i in 0u64..1024 {
rt::push_byte(&mut nest_line_buf, 32);
}
rt::push_bytes(&mut nest_line_buf, "aaQfooa>0z8x\n".as_bytes());
let nest_line: Str = bytes_to_str(&nest_line_buf)?;
assert_eq!(&*whole_out(&nest_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aaQfoo([[a])(?P<]>)[0-9]z[89]x")])?)?, &*nest_line);
assert_eq!(&*whole_out(&nest_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("aaQfoo([[a])(?P<]>)[0-9]z[89]x")])?)?, "aaQfooa>0z8x\n");
assert_eq!(&*whole_out(&nest_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(aa|bb)Qfoo([[a])(?P<]>)[0-9]z[89]x")])?)?, &*nest_line);
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AdaptiveSpySink {
pub tail_calls: u64,
pub line_calls: u64,
}

impl MatchSink for AdaptiveSpySink {
fn on_span(&mut self, _data: &[u8], _at: u64, _end: u64, _spans: bool, _limit: Option<u64>) -> u64 {
0
}
fn on_empty(&mut self, _data: &[u8], _spans: bool, _byte_mode: bool, _limit: Option<u64>) {
}
fn on_regex_line(&mut self, _data: &[u8], _start: u64, _line_end: u64, _m: &heme_regex::Matcher, _ascii_m: &Option<heme_regex::Matcher>, _anchor: &Option<AnchorWindow>, _flags: MatchFlags, _limit: Option<u64>) -> bool {
self.line_calls += 1;
false
}
fn on_regex_tail(&mut self, _data: &[u8], _from: u64, _p: u64, _line_end: u64, _m: &heme_regex::Matcher, _ascii_m: &Option<heme_regex::Matcher>, _flags: MatchFlags, _limit: Option<u64>) -> bool {
self.tail_calls += 1;
false
}
}

#[test]
fn bgrep_adaptive_unplanned_hints_tail_ok_false_ratio_win_plain_v_and_pick_alt_req_plan_tie_breakers() {
rt::testing::check(|| {
let pat_a: Str = Str::lit("svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}");
// 1. Cached fallback when hint_plan.each is true, plus revert to cached primary scanning.
let pat_ab: Str = Str::lit("(?:a|b).*ms=[89]");
match Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_ab.clone()])?)? {
Engine::Regex { hint_plan, alt_req_plan, .. } => {
match &hint_plan {
None => {},
Some(hp) => { assert!(hp.each); },
}
let Some(ap) = &alt_req_plan else {
assert!(false);
return Ok(());
};
assert!(!ap.each);
},
_ => { assert!(false); },
}
let mut ab_buf: Bytes = Bytes::with_capacity((201 * 22) as usize);
for i in 0u64..200 {
let mut line: Str = Str::lit("a host=node-01 ms=100\n");
if i % 2 == 1 {
line = Str::lit("b host=node-01 ms=100\n");
}
if i == 0 || i == 63 || i == 64 || i == 150 || i == 199 {
if i % 2 == 0 {
line = Str::lit("a host=node-01 ms=850\n");
} else {
line = Str::lit("b host=node-01 ms=850\n");
}
}
rt::push_bytes(&mut ab_buf, line.as_bytes());
}
rt::push_bytes(&mut ab_buf, "b host=node-01 ms=999".as_bytes());
let ab_data: Str = bytes_to_str(&ab_buf)?;
assert_eq!(&*whole_out(&ab_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_ab])?)?, "1:a host=node-01 ms=850\n64:b host=node-01 ms=850\n65:a host=node-01 ms=850\n151:a host=node-01 ms=850\n200:b host=node-01 ms=850\n201:b host=node-01 ms=999\n");
let pat_rev: Str = Str::lit("(?:a|b).*host=node-[01]");
match Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_rev.clone()])?)? {
Engine::Regex { hint_plan, alt_req_plan, .. } => {
match &hint_plan {
None => {},
Some(hp) => { assert!(hp.each); },
}
let Some(ap) = &alt_req_plan else {
assert!(false);
return Ok(());
};
assert!(!ap.each);
},
_ => { assert!(false); },
}
let mut rev_buf: Bytes = Bytes::with_capacity((201 * 22) as usize);
let mut rev_exp: Bytes = Bytes::with_capacity((201 * 22) as usize);
let mut rev_num: u64 = 1;
for i in 0u64..200 {
let mut line: Str = Str::lit("a host=node-01 ms=100\n");
if i % 2 == 1 {
line = Str::lit("b host=node-01 ms=100\n");
}
rt::push_bytes(&mut rev_buf, line.as_bytes());
rt::push_bytes(&mut rev_exp, rt::text(&[&rev_num, &":"]).as_bytes());
rt::push_bytes(&mut rev_exp, line.as_bytes());
rev_num += 1;
}
rt::push_bytes(&mut rev_buf, "b host=node-01 ms=999".as_bytes());
rt::push_bytes(&mut rev_exp, rt::text(&[&rev_num, &":b host=node-01 ms=999\n"]).as_bytes());
let rev_data: Str = bytes_to_str(&rev_buf)?;
let rev_want: Str = bytes_to_str(&rev_exp)?;
assert_eq!(&*whole_out(&rev_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_rev])?)?, &*rev_want);
// 2. tail_ok == false primary loop: anchored ^ and word-bounded -w.
let pat_anc: Str = Str::lit("^(svc-0|svc-1).*ms=[89]");
match Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_anc.clone()])?)? {
Engine::Regex { slice, alt_req_plan, .. } => {
assert!(!matches!(slice, LineSlice::Tail));
assert!(matches!(alt_req_plan, Some(_)));
},
_ => { assert!(false); },
}
let mut anc_buf: Bytes = Bytes::with_capacity((161 * 26) as usize);
for i in 0u64..160 {
if i == 10 || i == 64 || i == 141 {
rt::push_bytes(&mut anc_buf, "x svc-0 ms=850\n".as_bytes());
} else if i == 65 {
rt::push_bytes(&mut anc_buf, "svc-1 host=node-01 ms=850\n".as_bytes());
} else if i == 0 || i == 63 || i == 140 {
rt::push_bytes(&mut anc_buf, "svc-0 host=node-01 ms=850\n".as_bytes());
} else {
rt::push_bytes(&mut anc_buf, "svc-0 host=node-01 ms=100\n".as_bytes());
}
}
rt::push_bytes(&mut anc_buf, "svc-1 ms=900".as_bytes());
let anc_data: Str = bytes_to_str(&anc_buf)?;
assert_eq!(&*whole_out(&anc_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_anc])?)?, "1:svc-0 host=node-01 ms=850\n64:svc-0 host=node-01 ms=850\n66:svc-1 host=node-01 ms=850\n141:svc-0 host=node-01 ms=850\n161:svc-1 ms=900\n");
let pat_w: Str = Str::lit("svc-(0[0-9]|1[0-5]).*ms=[89]");
match Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), pat_w.clone()])?)? {
Engine::Regex { slice, alt_req_plan, .. } => {
assert!(!matches!(slice, LineSlice::Tail));
assert!(matches!(alt_req_plan, Some(_)));
},
_ => { assert!(false); },
}
// -w needs a non-word edge after [89], so positives use ms=8/ms=9 while ms=850 lines reject.
assert_eq!(&*whole_out("xsvc-01 ms=850\nsvc-01x ms=850\nsvc-01 ms=8\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("-n"), pat_w.clone()])?)?, "3:svc-01 ms=8\n");
let mut w_buf: Bytes = Bytes::with_capacity((161 * 20) as usize);
for i in 0u64..160 {
if i == 0 || i == 63 || i == 140 {
rt::push_bytes(&mut w_buf, "svc-01 ms=8\n".as_bytes());
} else if i == 65 {
rt::push_bytes(&mut w_buf, "svc-01 ms=9\n".as_bytes());
} else if i == 10 || i == 70 {
rt::push_bytes(&mut w_buf, "xsvc-01 ms=850\n".as_bytes());
} else if i == 11 || i == 71 {
rt::push_bytes(&mut w_buf, "svc-01x ms=850\n".as_bytes());
} else {
rt::push_bytes(&mut w_buf, "svc-01 ms=100\n".as_bytes());
}
}
rt::push_bytes(&mut w_buf, "svc-01 ms=9".as_bytes());
let w_data: Str = bytes_to_str(&w_buf)?;
assert_eq!(&*whole_out(&w_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("-n"), pat_w])?)?, "1:svc-01 ms=8\n64:svc-01 ms=8\n66:svc-01 ms=9\n141:svc-01 ms=8\n161:svc-01 ms=9\n");
// 3. Ratio win: alt_hits == 64 with span 3429 < 32768 and 3429*4 >= 27*64*5.
let mut ratio_buf: Bytes = Bytes::with_capacity((211 * 27) as usize);
let mut ratio_v: Bytes = Bytes::with_capacity((211 * 27) as usize);
let mut ratio_num: u64 = 1;
for i in 0u64..210 {
let mut line: Str = Str::lit("svc-01 host=node-01 ms=100\n");
let mut matched: bool = false;
if i < 64 {
if i == 0 || i == 63 {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
}
} else if i < 192 {
if i % 2 == 0 {
if i == 64 || i == 190 {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
} else {
line = Str::lit("svc-20 host=node-01 ms=850\n");
}
}
} else {
if i == 195 {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
} else if i == 200 {
line = Str::lit("svc-20 host=node-01 ms=850\n");
}
}
rt::push_bytes(&mut ratio_buf, line.as_bytes());
if !matched {
rt::push_bytes(&mut ratio_v, rt::text(&[&ratio_num, &":"]).as_bytes());
rt::push_bytes(&mut ratio_v, line.as_bytes());
}
ratio_num += 1;
}
rt::push_bytes(&mut ratio_buf, "svc-15 host=node-01 ms=999".as_bytes());
let ratio_data: Str = bytes_to_str(&ratio_buf)?;
let ratio_v_want: Str = bytes_to_str(&ratio_v)?;
assert_eq!(&*whole_out(&ratio_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_a.clone()])?)?, "1:svc-01 host=node-01 ms=850\n64:svc-01 host=node-01 ms=850\n65:svc-01 host=node-01 ms=850\n191:svc-01 host=node-01 ms=850\n196:svc-01 host=node-01 ms=850\n211:svc-15 host=node-01 ms=999\n");
assert_eq!(&*whole_out(&ratio_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_a.clone()])?)?, "6\n");
// Tight ratio boundary: 80 lines (16 ms=100 + 64 ms=850) gives span 2160 -> 2160*4 == 27*64*5 (keep), 79 lines reverts.
let mut eq_buf: Bytes = Bytes::with_capacity((145 * 27) as usize);
for _i in 0u64..80 {
rt::push_bytes(&mut eq_buf, "svc-01 host=node-01 ms=100\n".as_bytes());
}
for _i in 0u64..64 {
rt::push_bytes(&mut eq_buf, "svc-01 host=node-01 ms=850\n".as_bytes());
}
rt::push_bytes(&mut eq_buf, "svc-01 host=node-01 ms=850".as_bytes());
let eq_data: Str = bytes_to_str(&eq_buf)?;
assert_eq!(&*whole_out(&eq_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_a.clone()])?)?, "65\n");
let mut eq_want_buf: Bytes = Bytes::with_capacity((65 * 28) as usize);
let mut eq_line: u64 = 81;
for _i in 0u64..65 {
rt::push_bytes(&mut eq_want_buf, rt::text(&[&eq_line, &":svc-01 host=node-01 ms=850\n"]).as_bytes());
eq_line += 1;
}
let eq_want: Str = bytes_to_str(&eq_want_buf)?;
let eq_n: Str = whole_out(&eq_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_a.clone()])?)?;
assert_eq!(&*eq_n, &*eq_want);
let mut lo_buf: Bytes = Bytes::with_capacity((144 * 27) as usize);
for _i in 0u64..79 {
rt::push_bytes(&mut lo_buf, "svc-01 host=node-01 ms=100\n".as_bytes());
}
for _i in 0u64..64 {
rt::push_bytes(&mut lo_buf, "svc-01 host=node-01 ms=850\n".as_bytes());
}
rt::push_bytes(&mut lo_buf, "svc-01 host=node-01 ms=850".as_bytes());
let lo_data: Str = bytes_to_str(&lo_buf)?;
assert_eq!(&*whole_out(&lo_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), pat_a.clone()])?)?, "65\n");
let mut lo_want_buf: Bytes = Bytes::with_capacity((65 * 28) as usize);
let mut lo_line: u64 = 80;
for _i in 0u64..65 {
rt::push_bytes(&mut lo_want_buf, rt::text(&[&lo_line, &":svc-01 host=node-01 ms=850\n"]).as_bytes());
lo_line += 1;
}
let lo_want: Str = bytes_to_str(&lo_want_buf)?;
let lo_n: Str = whole_out(&lo_data.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), pat_a.clone()])?)?;
assert_eq!(&*lo_n, &*lo_want);
// Spy the sink to prove the 64-call ratio boundary switches (keep_alt) at 80 lines and reverts at 79.
match Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_a.clone()])?)? {
Engine::Regex { matcher, ascii_matcher, anchor, hints, hint_plan, alt_req_plan, slice, hint_fold, .. } => {
assert!(matches!(slice, LineSlice::Tail));
assert!(matches!(alt_req_plan, Some(_)));
let eq_bytes: Vec<u8> = eq_data.as_bytes().to_vec();
let mut eq_spy: AdaptiveSpySink = AdaptiveSpySink { tail_calls: 0, line_calls: 0 };
drive_regex_lines_adaptive(&eq_bytes, &matcher, &ascii_matcher, &anchor, &hints, &hint_plan, &alt_req_plan, true, MatchFlags { fold: hint_fold, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut eq_spy);
assert!(eq_spy.tail_calls == 64 && eq_spy.line_calls == 65);
},
_ => { assert!(false); },
}
match Engine::new(&argv_opts(&[Str::lit("-I"), Str::lit("-N"), pat_a.clone()])?)? {
Engine::Regex { matcher, ascii_matcher, anchor, hints, hint_plan, alt_req_plan, hint_fold, .. } => {
let lo_bytes: Vec<u8> = lo_data.as_bytes().to_vec();
let mut lo_spy: AdaptiveSpySink = AdaptiveSpySink { tail_calls: 0, line_calls: 0 };
drive_regex_lines_adaptive(&lo_bytes, &matcher, &ascii_matcher, &anchor, &hints, &hint_plan, &alt_req_plan, true, MatchFlags { fold: hint_fold, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None, &mut lo_spy);
assert!(lo_spy.tail_calls == 65 && lo_spy.line_calls == 64);
},
_ => { assert!(false); },
}
// 4. Streaming plain -v across switch and revert boundaries.
assert_eq!(&*whole_out(&ratio_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), Str::lit("-v"), pat_a.clone()])?)?, &*ratio_v_want);
let mut rev2_buf: Bytes = Bytes::with_capacity((211 * 27) as usize);
let mut rev2_v: Bytes = Bytes::with_capacity((211 * 27) as usize);
let mut rev2_num: u64 = 1;
for i in 0u64..210 {
let mut line: Str = Str::lit("svc-01 host=node-01 ms=100\n");
let mut matched: bool = false;
if i < 64 {
if i == 0 || i == 63 {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
}
} else if i < 192 {
if i % 2 == 0 {
if i == 64 || i == 190 {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
} else {
line = Str::lit("svc-20 host=node-01 ms=850\n");
}
} else {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
}
} else {
if i == 195 {
line = Str::lit("svc-01 host=node-01 ms=850\n");
matched = true;
} else if i == 200 {
line = Str::lit("svc-20 host=node-01 ms=850\n");
}
}
rt::push_bytes(&mut rev2_buf, line.as_bytes());
if !matched {
rt::push_bytes(&mut rev2_v, rt::text(&[&rev2_num, &":"]).as_bytes());
rt::push_bytes(&mut rev2_v, line.as_bytes());
}
rev2_num += 1;
}
rt::push_bytes(&mut rev2_buf, "svc-99 host=node-01 ms=999".as_bytes());
rt::push_bytes(&mut rev2_v, rt::text(&[&rev2_num, &":svc-99 host=node-01 ms=999\n"]).as_bytes());
let rev2_data: Str = bytes_to_str(&rev2_buf)?;
let rev2_v_want: Str = bytes_to_str(&rev2_v)?;
assert_eq!(&*whole_out(&rev2_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-n"), Str::lit("-v"), pat_a.clone()])?)?, &*rev2_v_want);
// 5. pick_alt_req_plan: alts_equal, arm count, worst-arm frequency, and each rejection.
let s_ms: Vec<Str> = vec![Str::lit("ms=8"), Str::lit("ms=9")];
let s_err: Vec<Str> = vec![Str::lit("err"), Str::lit("wrn")];
let h_ms: Vec<Vec<u8>> = vec![text("ms=8"), text("ms=9")];
let eq_cands: Vec<Vec<Str>> = vec![rt::clone_vec(&s_ms)];
assert!(matches!(pick_alt_req_plan(&eq_cands, &h_ms), None));
let drop_cands: Vec<Vec<Str>> = vec![rt::clone_vec(&s_ms), s_err];
let Some(ap_drop) = pick_alt_req_plan(&drop_cands, &h_ms) else {
assert!(false);
return Ok(());
};
assert_eq!(ap_drop.needles.len() as u64, 2);
assert!(&ap_drop.needles[0] == b"err" && &ap_drop.needles[1] == b"wrn");
let h_zzz: Vec<Vec<u8>> = vec![text("zzz")];
let s_abc: Vec<Str> = vec![Str::lit("aaa"), Str::lit("bbb"), Str::lit("ccc")];
let s_ett: Vec<Str> = vec![Str::lit("eee"), Str::lit("ttt")];
let c32: Vec<Vec<Str>> = vec![rt::clone_vec(&s_abc), rt::clone_vec(&s_ett)];
let Some(ap32) = pick_alt_req_plan(&c32, &h_zzz) else {
assert!(false);
return Ok(());
};
assert_eq!(ap32.needles.len() as u64, 2);
assert!(&ap32.needles[0] == b"eee" && &ap32.needles[1] == b"ttt");
let c23: Vec<Vec<Str>> = vec![s_ett, s_abc];
let Some(ap23) = pick_alt_req_plan(&c23, &h_zzz) else {
assert!(false);
return Ok(());
};
assert_eq!(ap23.needles.len() as u64, 2);
assert!(&ap23.needles[0] == b"eee" && &ap23.needles[1] == b"ttt");
let lq8: Vec<u8> = text("ms=8");
let lq9: Vec<u8> = text("ms=9");
let lee: Vec<u8> = text("ee");
let ltt: Vec<u8> = text("tt");
let (q8f, _q8s) = lit_min_freqs(&lq8, false);
let (q9f, _q9s) = lit_min_freqs(&lq9, false);
let (eef, _ees) = lit_min_freqs(&lee, false);
let (ttf, _tts) = lit_min_freqs(&ltt, false);
let w_ms: u64 = if q8f > q9f {
q8f
} else {
q9f
};
let w_et: u64 = if eef > ttf {
eef
} else {
ttf
};
assert!(w_ms < w_et);
let s_ee: Vec<Str> = vec![Str::lit("ee"), Str::lit("tt")];
let frc: Vec<Vec<Str>> = vec![rt::clone_vec(&s_ms), rt::clone_vec(&s_ee)];
let Some(ap_frc) = pick_alt_req_plan(&frc, &h_zzz) else {
assert!(false);
return Ok(());
};
assert_eq!(ap_frc.needles.len() as u64, 2);
assert!(&ap_frc.needles[0] == b"ms=8" && &ap_frc.needles[1] == b"ms=9");
let fcr: Vec<Vec<Str>> = vec![s_ee, s_ms];
let Some(ap_fcr) = pick_alt_req_plan(&fcr, &h_zzz) else {
assert!(false);
return Ok(());
};
assert_eq!(ap_fcr.needles.len() as u64, 2);
assert!(&ap_fcr.needles[0] == b"ms=8" && &ap_fcr.needles[1] == b"ms=9");
let each_plan: AltPlan = AltPlan::build(&vec![text("a"), text("b")], false);
assert!(each_plan.each);
let s_each: Vec<Str> = vec![Str::lit("a"), Str::lit("b")];
let each_only: Vec<Vec<Str>> = vec![rt::clone_vec(&s_each)];
assert!(matches!(pick_alt_req_plan(&each_only, &h_zzz), None));
let s3: Vec<Str> = vec![Str::lit("err"), Str::lit("wrn"), Str::lit("ftl")];
let each_after: Vec<Vec<Str>> = vec![s3, s_each];
let Some(ap_each) = pick_alt_req_plan(&each_after, &h_zzz) else {
assert!(false);
return Ok(());
};
assert_eq!(ap_each.needles.len() as u64, 3);
assert!(&ap_each.needles[0] == b"err" && &ap_each.needles[1] == b"wrn" && &ap_each.needles[2] == b"ftl");
Ok(())
});
}

#[test]
fn bgrep_anchorwindow_declines_stacked_quantifiers_including_trailing_plus_b1923() {
rt::testing::check(|| {
let rejected: &[Str] = &[Str::lit("aafooa{1}+z[89]x"), Str::lit("(aa|bb)fooa{1}+z[89]x"), Str::lit("aafooa{1,2}+z[89]x"), Str::lit("aafooa{0}+z[89]x"), Str::lit("aafooa{1}?+z[89]x"), Str::lit("aafooa{1}??z[89]x"), Str::lit("aafooa{1}*z[89]x"), Str::lit("aafooa{1}{2}z[89]x"), Str::lit("aafooa?+z[89]x"), Str::lit("aafooa*+z[89]x"), Str::lit("aafooa++z[89]x"), Str::lit("aafooa+?+z[89]x"), Str::lit("[a-z]{1}+NEEDLE"), Str::lit("(ab){1}+NEEDLE"), Str::lit("[xy]aafooa{1}+z[89]x"), Str::lit("aafooa{1}+?z[89]x"), Str::lit("aafooa[^\\x80-\\xff]z[89]x"), Str::lit("aafooa[\\d-a]z[89]x"), Str::lit("aafooa[a-[b]]z[89]x"), Str::lit("aafooa[a---b]z[89]x"), Str::lit("aafooa[0-[b]z[89]x"), Str::lit("aafooa[!-&&b]z[89]x"), Str::lit("aafooa[a-~~b]z[89]x"), Str::lit("aaQfoo([[a])(?P<]>)[0-9]z[89]x"), Str::lit("aafoo(?P<bad!>a)z[89]x"), Str::lit("aafoo(?P<>a)z[89]x")];
for pat in rejected.iter() {
assert!(matches!(try_build_anchor_window(pat, false), None));
assert!(matches!(try_build_anchor_window(pat, true), None));
}
for &pat in ["aafooa[0-Z]z[89]x", "aafooa[!-&]z[89]x", "aafooa[a-~]z[89]x"].iter() {
assert!(matches!(try_build_anchor_window(pat, false), Some(_)));
assert!(matches!(try_build_anchor_window(pat, true), Some(_)));
}
// Non-stacked exact, repeated, and lazy quantifiers keep their sound anchor window.
let Some(aw_exact) = try_build_anchor_window("aafooa{1}z[89]x", false) else {
assert!(false);
return Ok(());
};
assert!(&aw_exact.lit == b"aafooaz");
let Some(aw_lazy) = try_build_anchor_window("aafooa{1}?z[89]x", false) else {
assert!(false);
return Ok(());
};
assert!(&aw_lazy.lit == b"aafooaz");
let Some(aw_rep) = try_build_anchor_window("aafooa{2}z[89]x", false) else {
assert!(false);
return Ok(());
};
assert!(&aw_rep.lit == b"aafooa");
assert!(matches!(try_build_anchor_window("aafooa+?z[89]x", false), Some(_)));
assert!(matches!(try_build_anchor_window("aafooa*?z[89]x", false), Some(_)));
assert!(matches!(try_build_anchor_window("aafooa??z[89]x", false), Some(_)));
assert!(matches!(try_build_anchor_window("(ab)+z[89]x", false), Some(_)));
// Direct >= 1 KiB single-line match (no 64-line adaptive warmup) must not miss stacked `a{1}+`.
let mut pad_buf: Bytes = Bytes::with_capacity(1040);
for _i in 0u64..1024 {
rt::push_byte(&mut pad_buf, 120);
}
rt::push_bytes(&mut pad_buf, "aafooaaz8x\n".as_bytes());
let line_aa: Str = bytes_to_str(&pad_buf)?;
assert_eq!(&*whole_out(&line_aa.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa{1}+z[89]x")])?)?, &*line_aa.clone());
assert_eq!(&*whole_out(&line_aa.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--no-unicode"), Str::lit("aafooa{1}+z[89]x")])?)?, &*line_aa.clone());
assert_eq!(&*whole_out(&line_aa.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("aafooa{1}+z[89]x")])?)?, "aafooaaz8x\n");
assert_eq!(&*whole_out(&line_aa.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(?:aa|bb)fooa{1}+z[89]x")])?)?, &*line_aa.clone());
assert_eq!(&*whole_out(&line_aa, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("[xy]aafooa{1}+z[89]x")])?)?, &*line_aa);
assert_eq!(&*whole_out(&line_aa, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("[xy]aafooa{1}+z[89]x")])?)?, "xaafooaaz8x\n");
assert_eq!(&*whole_out(&line_aa, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("[xy]aafooa{1}+?z[89]x")])?)?, &*line_aa);
assert!(matches!(try_build_anchor_window("aafooa[\\x80-]z[89]x", false), Some(_)));
assert_eq!(&*whole_out(&line_aa.clone(), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("aafooa{1}?z[89]x")])?)?, "");
Ok(())
});
}

pub(crate) fn assert_ascii_fast_engine(eng: &Engine) {
match eng {
Engine::Regex { ascii_matcher, .. } => {
let Some(am) = ascii_matcher else {
assert!(false);
return;
};
assert!(!am.uses_pike() && am.has_fast_wide_class() && am.has_flat_dfa());
},
_ => { assert!(false); },
}
}

#[test]
fn bgrep_compile_ascii_matcher_uses_budgetmode_runtime_across_all_branches_b1972() {
rt::testing::check(|| {
// 1. Default branch (word=false, has_lazy=false): stacked `a{1}+` and `(?x)` class whitespace.
let am_def: heme_regex::Matcher = compile_ascii_matcher("\\da{1}+z", false, false)?;
assert!(!am_def.uses_pike() && am_def.has_fast_wide_class());
assert!(heme_regex::is_match_bytes(&am_def, b"1az"));
assert!(heme_regex::is_match_bytes(&am_def, b"1aaz"));
assert!(!heme_regex::is_match_bytes(&am_def, b"1z"));
// End-to-end with `Prefilter.None` so `want_whole_ascii_check` actually dispatches to `ascii_matcher`.
match Engine::new(&argv_opts(&[Str::lit("\\d[ab]{1}+[cd]")])?)? {
Engine::Regex { matcher, ascii_matcher, .. } => {
assert!(matches!(matcher.prefilter(), heme_regex::Prefilter::None));
let Some(am) = &ascii_matcher else {
assert!(false);
return Ok(());
};
assert!(!am.uses_pike() && am.has_fast_wide_class());
assert!(heme_regex::is_match_bytes(am, b"1aac"));
},
_ => { assert!(false); },
}
assert_eq!(&*whole_out("1aac\n1c\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("\\d[ab]{1}+[cd]")])?)?, "1aac\n");
let am_x: heme_regex::Matcher = compile_ascii_matcher("(?x)\\d[a b]", false, false)?;
assert!(!heme_regex::is_match_bytes(&am_x, b"1 "));
assert!(heme_regex::is_match_bytes(&am_x, b"1a"));
assert!(heme_regex::is_match_bytes(&am_x, b"1b"));
assert_eq!(&*whole_out("1 \n1a\n1b\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(?x)\\d[a b]")])?)?, "1a\n1b\n");
// 2. Whole-word branch (word=true).
let am_w: heme_regex::Matcher = compile_ascii_matcher("(?:\\da{1}+z)", true, false)?;
assert!(!am_w.uses_pike() && am_w.has_fast_wide_class());
assert!(heme_regex::is_match_bytes(&am_w, b"1aaz"));
assert!(!heme_regex::is_match_bytes(&am_w, b"1aaz9"));
match Engine::new(&argv_opts(&[Str::lit("-w"), Str::lit("\\d[ab]{1}+[cd]")])?)? {
Engine::Regex { matcher, ascii_matcher, .. } => {
assert!(matches!(matcher.prefilter(), heme_regex::Prefilter::None));
let Some(am) = &ascii_matcher else {
assert!(false);
return Ok(());
};
assert!(!am.uses_pike() && am.has_fast_wide_class());
},
_ => { assert!(false); },
}
assert_eq!(&*whole_out("1aac\n1aac9\n1c\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("\\d[ab]{1}+[cd]")])?)?, "1aac\n");
let am_wx: heme_regex::Matcher = compile_ascii_matcher("(?:(?x)\\d[a b])", true, false)?;
assert!(!heme_regex::is_match_bytes(&am_wx, b"1 "));
assert!(heme_regex::is_match_bytes(&am_wx, b"1a"));
// 3. Lazy branch (has_lazy=true): \d+? cannot consume `a`, so `12aaz` requires stacked `(a{1})+`.
let am_l: heme_regex::Matcher = compile_ascii_matcher("\\d+?a{1}+z", false, true)?;
assert!(!am_l.uses_pike() && am_l.has_fast_wide_class());
assert!(heme_regex::is_match_bytes(&am_l, b"1az"));
assert!(heme_regex::is_match_bytes(&am_l, b"12aaz"));
assert!(!heme_regex::is_match_bytes(&am_l, b"12z"));
match Engine::new(&argv_opts(&[Str::lit("\\d+?[ab]{1}+[cd]")])?)? {
Engine::Regex { matcher, ascii_matcher, .. } => {
assert!(matches!(matcher.prefilter(), heme_regex::Prefilter::None));
let Some(am) = &ascii_matcher else {
assert!(false);
return Ok(());
};
assert!(!am.uses_pike() && am.has_fast_wide_class());
assert!(heme_regex::is_match_bytes(am, b"12aac"));
},
_ => { assert!(false); },
}
assert_eq!(&*whole_out("12aac\n12c\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("\\d+?[ab]{1}+[cd]")])?)?, "12aac\n");
let am_lx: heme_regex::Matcher = compile_ascii_matcher("(?x)\\d+?[a b]", false, true)?;
assert!(!heme_regex::is_match_bytes(&am_lx, b"12 "));
assert!(heme_regex::is_match_bytes(&am_lx, b"12a"));
assert_eq!(&*whole_out("12 \n12a\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(?x)\\d+?[a b]")])?)?, "12a\n");
// 4. Lazy patterns with `.`, negated classes, and negated shorthands keep a flat ASCII DFA
//    (parse_runtime_with_unicode keeps `flags.unicode = true` so `raw_bytes` stays false).
match Engine::new(&argv_opts(&[Str::lit("a\\db.*?")])?)? {
Engine::Regex { ascii_matcher, .. } => {
let Some(am) = &ascii_matcher else {
assert!(false);
return Ok(());
};
assert!(!am.uses_pike() && am.has_fast_wide_class() && am.has_flat_dfa() && matches!(am.prefilter(), heme_regex::Prefilter::Pair { .. }));
},
_ => { assert!(false); },
}
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("(?i)s.*?k")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("\\w+?\\W+\\w+")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("\\d+?[^0-9]+\\d")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("\\d+?.+?\\d")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("\\w+?[[:^digit:]]+")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("\\d+?.a{1}+z")])?)?);
let am_dot: heme_regex::Matcher = compile_ascii_matcher("\\d+?.a{1}+z", false, true)?;
assert!(heme_regex::is_match_bytes(&am_dot, b"12xaaz"));
assert!(!heme_regex::is_match_bytes(&am_dot, b"12xz"));
// 5. Inline `(?u)` stays on caller-pinned `regex.ascii()` tables (never leaks builtin Unicode).
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("(?u)\\d+?a{1}+z")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("(?u)\\d+?[a b]")])?)?);
assert_ascii_fast_engine(&Engine::new(&argv_opts(&[Str::lit("\\b\\d+?(?u)\\b")])?)?);
assert_eq!(&*whole_out("12aaz\n12z\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(?u)\\d+?a{1}+z")])?)?, "12aaz\n");
assert_eq!(&*whole_out("12 \n12a\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(?x)(?u)\\d+?[a b]")])?)?, "12a\n");
Ok(())
});
}

#[test]
fn run_seq_dir_and_par_parity_ok_follow_stop_on_match_for_quiet_summary_modes() {
rt::testing::check(|| {
{
let _layer_149 = rt::tasks::deterministic();
let _layer_150 = rt::sys::SystemProcess::provide();
let _layer_151 = rt::sys::SystemFs::provide();
let _layer_152 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_seq_stop_on_match")?;
let end_148__ = 'defer_148: {
match rt::sys::fs::write(&t_host_join(&root, "a.txt"), &"needle one\nneedle two\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, "b.txt"), &"plain\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&t_host_join(&root, "sub"), "c.txt"), &"needle three\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
// Plain -q stops on the first matching file (2 of 3 match, so at most 2 files searched).
let o_q: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-q"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(o_q.stop_on_match());
let (mq, eq, tq, out_q) = match run_seq_dir(&root, &o_q, false) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(mq && !eq && out_q == "" && tq.matched_files == 1 && tq.searches <= 2);
// -q --stats and -q --json suppress match output but must keep scanning for full totals.
let o_qs: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-q"), Str::lit("--stats"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(!o_qs.stop_on_match());
let (mqs, eqs, tqs, out_qs) = match run_seq_dir(&root, &o_qs, false) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(mqs && !eqs && out_qs == "" && tqs.searches == 3 && tqs.matched_files == 2 && tqs.lines == 3 && tqs.matches == 3);
let o_qj: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-q"), Str::lit("--json"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(!o_qj.stop_on_match());
let (mqj, eqj, tqj, out_qj) = match run_seq_dir(&root, &o_qj, false) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(mqj && !eqj && out_qj == "" && tqj.searches == 3 && tqj.matched_files == 2 && tqj.lines == 3 && tqj.matches == 3);
let o_miss: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("--stats"), Str::lit("absent_token")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
let (mm, em, tm, out_m) = match run_seq_dir(&root, &o_miss, false) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(!mm && !em && out_m == "" && tm.searches == 3 && tm.matched_files == 0 && tm.lines == 0 && tm.matches == 0);
// par_parity_ok enforces matching errors and totals when stop_on_match() is false,
// and still accepts plain -q early exit across worker widths.
assert!((match par_parity_ok(&root, &vec![Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("--stats"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("--json"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) }));
Ok(())
};
t_cleanup(&root);
end_148__
}
});
}

#[test]
fn case_folded_character_class_set_ops_and_nested_negations_keep_all_matches() {
rt::testing::check(|| {
let ab = "a\nA\nb\nB\n";
for &pat in ["[ab&&Ab]", "[ab--[^Ab]]", "[[a-b]&&[Ab]]", "[^[^ab][^Ab]]", "[^[^aB]\\P{Lu}]", "[^[^aB][:^upper:]]", "([ab&&Ab])", "[ab&&Ab]+"].iter() {
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), rt::owned(&pat)])?)?, AsRef::<str>::as_ref(&ab));
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), rt::text(&[&"(?i)", &pat])])?)?, AsRef::<str>::as_ref(&ab));
}
assert_eq!(&*whole_out("a\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("[ab&&Ab]")])?)?, "a\n");
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("--no-unicode"), Str::lit("[ab&&Ab]")])?)?, AsRef::<str>::as_ref(&ab));
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-x"), Str::lit("[ab&&Ab]")])?)?, AsRef::<str>::as_ref(&ab));
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-w"), Str::lit("[ab&&Ab]")])?)?, AsRef::<str>::as_ref(&ab));
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-c"), Str::lit("[ab&&Ab]")])?)?, "4\n");
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-v"), Str::lit("[ab&&Ab]")])?)?, "");
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("(?-i)[ab&&Ab]")])?)?, "b\n");
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("(?i:[ab&&Ab])")])?)?, AsRef::<str>::as_ref(&ab));
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("[ab~~Ab]")])?)?, "");
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("[^a&&A]")])?)?, "b\nB\n");
assert_eq!(&*whole_out(ab, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("[a-z--A]")])?)?, "b\nB\n");
assert_eq!(&*whole_out("a\nA\nb\nB\nc\nC\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("-e"), Str::lit("[ab&&Ab]"), Str::lit("-e"), Str::lit("c")])?)?, "a\nA\nb\nB\nc\nC\n");
assert_eq!(&*whole_out("fooa\nfoob\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("foo[ab&&Ab]")])?)?, "fooa\nfoob\n");
assert_eq!(&*whole_out("123a\n123b\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("123[ab&&Ab]")])?)?, "123a\n123b\n");
assert_eq!(&*whole_out("aa\nab\nbb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("[ab&&Ab]{2}")])?)?, "aa\nab\nbb\n");
assert_eq!(&*whole_out("a\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("[^[^a\\n][^A\\n]]")])?)?, "a\n");
// Unicode simple case-fold twins (Kelvin sign U+212A, long s U+017F) on ASCII and Unicode input.
let kelvin = rt::text::from_scalar(0x212a);
let long_s = rt::text::from_scalar(0x017f);
assert_eq!(&*whole_out("k\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), rt::text(&[&"[kb&&", &kelvin, &"b]"])])?)?, "k\n");
assert_eq!(&*whole_out("s\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), rt::text(&[&"[sb&&", &long_s, &"b]"])])?)?, "s\n");
assert_eq!(&*whole_out(&rt::text(&[&"k\nK\n", &kelvin, &"\nb\n"]), &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), rt::text(&[&"[kb&&", &kelvin, &"b]"])])?)?, &*rt::text(&[&"k\nK\n", &kelvin, &"\nb\n"]));
// --null-data must check NUL-only classes under the effective -i flag.
let o_nul = argv_opts(&[Str::lit("-i"), Str::lit("--null-data"), Str::lit("[a\\x00&&A\\x00]")])?;
let _ = Engine::new(&o_nul)?;
// Under --no-unicode, -i folds ASCII only so 0xE9 and 0xC9 stay distinct raw bytes.
let o_nu_ok = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-i"), Str::lit("--null-data"), Str::lit("--no-unicode"), Str::lit("[\\x00\\xe9--\\xc9]")])?;
let e_nu_ok = Engine::new(&o_nu_ok)?;
let mut raw = Bytes::with_capacity(4);
rt::push_bytes(&mut raw, &[0xe9, 0, 0xc9, 0]);
let mut sink = Bytes::with_capacity(16);
let mut ctx = Ctx::new(0, 0);
let shape = file_shape(&o_nu_ok);
let hit = search_whole("a.bin", &o_nu_ok, &e_nu_ok, false, &raw, &mut sink, &mut ctx, &make_paint(b"a.bin", &o_nu_ok, false, shape), shape)?;
assert!(hit.matched && sink.len() == 2 && (&sink)[0] == 0xe9 && (&sink)[1] == 0);
for (bad_pat, want_from) in [(Str::lit("[\\x00\\xe9&&\\x00\\xc9]"), 1u64), (Str::lit("[a\\x00--A]"), 2u64), (Str::lit("z|[a\\x00--A]"), 4u64)].iter() {
let o_bad = argv_opts(&[Str::lit("-i"), Str::lit("--null-data"), Str::lit("--no-unicode"), rt::owned(&bad_pat)])?;
assert!((match 'try_155: {
let _ = match Engine::new(&o_bad) { Ok(v) => v, Err(e) => break 'try_155 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { from, .. }) => from == *want_from, }));
}
Ok(())
});
}
