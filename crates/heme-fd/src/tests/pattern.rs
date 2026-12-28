//! `apps/bfd/pattern_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_exec::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_owner::*;
#[allow(unused_imports)]
use crate::tests_tracked::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

pub fn ext_ok(exts: &Vec<Str>, leaf: &str) -> bool {
ext_ok_bytes(exts, &Vec::new(), leaf.as_bytes())
}

pub fn complains(args: &Vec<Str>) -> bool {
match 'try_1: {
let _ = match parse(args) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage) => true, Err(Fault::Message(..)) => true, Err(Fault::Help | Fault::Version | Fault::NeedsFullPath) => false, }
}

/// The size range a valid spec names, or a test failure for one `fd` accepts but bfd does not.
pub fn filter_test_range(spec: &str) -> Result<SizeRange, Malformed> {
match parse_size(spec) {
Some(r) => Ok(r),
None => Err(Malformed { at: 0 }),
}
}

/// The span a valid duration names.
pub fn filter_test_span(text: &str) -> Result<ChangeSpan, Malformed> {
match parse_span(text) {
Some(s) => Ok(s),
None => Err(Malformed { at: 0 }),
}
}

/// Deterministic `Clock` fixed two hours east of UTC, for testing zone-less local dates.
pub struct PlusTwoTestClock;
impl PlusTwoTestClock {
pub fn provide() -> rt::service::Provided {
rt::sys::CLOCK.provide_fixed(&(&Self as &dyn rt::sys::Clock))
}
}
impl rt::sys::Clock for PlusTwoTestClock {
fn now(&self) -> u64 {
0
}
fn wall(&self) -> Timestamp {
Timestamp { ns: 0 }
}
fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
Ok(7_200)
}
fn sleep(&self, _d: Duration) {

}
}

/// Deterministic `Clock` pinned to 2026-07-01T12:00:00-04:00 (2026-07-01T16:00:00Z) with
/// America/New_York's 2026 DST rules (EDT -04:00 on [2026-03-08T07:00Z, 2026-11-01T06:00Z),
/// EST -05:00 otherwise).
pub struct NewYorkJulyClock;
impl NewYorkJulyClock {
pub fn provide() -> rt::service::Provided {
rt::sys::CLOCK.provide_fixed(&(&Self as &dyn rt::sys::Clock))
}
}
impl rt::sys::Clock for NewYorkJulyClock {
fn now(&self) -> u64 {
0
}
fn wall(&self) -> Timestamp {
Timestamp { ns: 1_782_921_600_000_000_000 }
}
fn zone_offset(&self, t: Timestamp) -> Result<i64, IoError> {
if t.ns >= 1_772_953_200_000_000_000 && t.ns < 1_793_512_800_000_000_000 {
Ok(-14_400)
} else {
Ok(-18_000)
}
}
fn sleep(&self, _d: Duration) {

}
}

/// The instant a valid date names under the active `std.sys.Clock`.
pub fn filter_test_date(text: &str) -> Result<i64, Malformed> {
match parse_date(text) {
Some(ns) => Ok(ns),
None => Err(Malformed { at: 0 }),
}
}

/// Whether `text` resolves to exactly `want` at `now` under the active `std.sys.Clock`.
pub fn filter_test_cutoff_is(text: &str, now: i64, want: i64) -> bool {
match changed_cutoff(text, now) {
Some(c) => c == want,
None => false,
}
}

pub fn filter_test_opt_is(o: Option<u64>, want: u64) -> bool {
match o {
Some(v) => v == want,
None => false,
}
}

/// Parses `args` + `pattern` + `root`, resolves any `--changed-*` specs against the active
/// clock, optionally resolves `opts.color`, and compiles the pattern.
pub(crate) fn filter_test_prepare(args: &mut Vec<Str>, pattern: &str, root: &str, resolve_color: bool) -> Result<(Options, Pattern), rt::OneOf2<Fault, heme_regex::Refused>> {
args.push(rt::owned(&pattern));
args.push(rt::owned(&root));
let mut opts: Options = parse(args).map_err(rt::OneOf2::A)?;
if resolve_color {
opts.color = resolve_color_mode(opts.color);
}
if matches!(opts.changed_within_spec, Some(_)) || matches!(opts.changed_before_spec, Some(_)) {
let now: i64 = rt::time::wall_ns();
let bad: Option<Str> = resolve_changed(&mut opts, now);
assert!(matches!(bad, None));
}
let pat: Pattern = compile_pattern(&opts).map_err(rt::OneOf2::B)?;
Ok((opts, pat))
}

/// Strips `root/` from each captured output line and returns the sorted relative paths.
pub(crate) fn filter_test_finish(res: &ParRunOutcome, root: &str) -> Result<Vec<Str>, Malformed> {
let text: Str = bytes_to_str(&res.captured)?;
let all: Vec<Str> = rt::text::split(&text, "\n");
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if all[i as usize].len() > root.len() {
out.push(Str::from(&all[i as usize][root.len() + 1..all[i as usize].len()]));
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
Ok(out)
}

/// The serial engine's answers for one search, with `root` cut off and sorted. Time specs are
/// resolved here against the machine clock, the way the walk's own entry point resolves them.
pub fn filter_test_search(args: &mut Vec<Str>, pattern: &str, root: &str) -> Result<Vec<Str>, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
let (opts, pat) = filter_test_prepare(args, pattern, root, false).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::D(e) })?;
Ok(filter_test_finish(&serial_search_capture(&opts, &pat).map_err(rt::OneOf4::B)?, root).map_err(rt::OneOf4::C)?)
}

/// The parallel walkers' answers for one search, sorted with `root` cut off.
pub fn filter_test_par_search(args: &mut Vec<Str>, pattern: &str, root: &str) -> Result<Vec<Str>, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
let (opts, pat) = filter_test_prepare(args, pattern, root, true).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::D(e) })?;
let plan: heme_walk::FdPlan = resolve_par_plan(opts.threads);
Ok(filter_test_finish(&par_search_capture(&opts, &pat, plan).map_err(rt::OneOf4::B)?, root).map_err(rt::OneOf4::C)?)
}

/// Whether `p` compiles as a regex leaf pattern, the acceptance `fd` gives it.
pub fn pattern_test_regex_ok(p: &str) -> bool {
match 'try_3: {
let _ = match Pattern::compile(p, Kind::Regex, Case::Exact, Reach::Leaf) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => false, }
}

#[test]
fn excludes_preserve_trailing_slash_dir_only_and_leading_slash_root_anchors() {
rt::testing::check(|| {
let globs: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("build/")];
assert!(heme_walk::excluded(&globs, "build", heme_walk::EntryKind::Dir));
assert!(heme_walk::excluded(&globs, "src/build", heme_walk::EntryKind::Dir));
assert!(!heme_walk::excluded(&globs, "build", heme_walk::EntryKind::File));
assert!(!heme_walk::excluded(&globs, "build.rs", heme_walk::EntryKind::Dir));
let keep: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("build/"), heme_walk::Glob::parse("!build")];
assert!(!heme_walk::excluded(&keep, "build", heme_walk::EntryKind::Dir));
let rooted: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("/build")];
assert!(heme_walk::excluded(&rooted, "build", heme_walk::EntryKind::Dir));
assert!(!heme_walk::excluded(&rooted, "src/build", heme_walk::EntryKind::Dir));
Ok(())
});
}

#[test]
fn a_depth_or_result_count_too_large_for_u64_is_a_usage_error_not_a_trap() {
rt::testing::check(|| {
assert!(complains(&vec![Str::lit("--max-depth"), Str::lit("99999999999999999999")]));
assert!(complains(&vec![Str::lit("--min-depth"), Str::lit("99999999999999999999")]));
assert!(complains(&vec![Str::lit("--max-results"), Str::lit("99999999999999999999")]));
assert!(!complains(&vec![Str::lit("--max-depth"), Str::lit("18446744073709551615")]));
Ok(())
});
}

#[test]
fn literal_fixed_glob_full_path_and_regex_patterns_agree_with_smart_case() {
rt::testing::check(|| {
{
let _layer_5 = rt::sys::SystemFs::provide();
let _layer_6 = rt::sys::env::Test::provide();
let _layer_7 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_4 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_match")?
};
fixture(&root)?;
assert_eq!(search(&mut vec![Str::lit("-t"), Str::lit("f")], "readme", &root)?.len() as u64, 1);
assert_eq!(search(&mut vec![Str::lit("-s"), Str::lit("-t"), Str::lit("f")], "readme", &root)?.len() as u64, 0);
assert_eq!(search(&mut vec![Str::lit("-t"), Str::lit("f")], "README", &root)?.len() as u64, 1);
assert_eq!(search(&mut vec![Str::lit("-F"), Str::lit("-t"), Str::lit("f")], "main.rs", &root)?.len() as u64, 1);
assert_eq!(search(&mut vec![Str::lit("-g"), Str::lit("-t"), Str::lit("f")], "*.md", &root)?.len() as u64, 1);
assert_eq!(search(&mut vec![Str::lit("-p"), Str::lit("-t"), Str::lit("f")], "nested", &root)?.len() as u64, 1);
assert_eq!(search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root)?.len() as u64, 4);
assert!(same(&search(&mut vec![Str::lit("-F"), Str::lit("-t"), Str::lit("f")], ".md", &root)?, &vec![Str::lit("README.md")]));
assert_eq!(search(&mut vec![Str::lit("-t"), Str::lit("f")], "[a-z]+\\.rs", &root)?.len() as u64, 1);
assert_eq!(search(&mut vec![Str::lit("-E"), Str::lit("*.md"), Str::lit("-t"), Str::lit("f")], "", &root)?.len() as u64, 3);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn parsing_reads_short_bundles_attached_values_values_and_long_names() {
rt::testing::check(|| {
let o: Options = parse(&vec![Str::lit("-HIu"), Str::lit("-e"), Str::lit(".rs"), Str::lit("-d"), Str::lit("2"), Str::lit("--min-depth=1"), Str::lit("foo"), Str::lit("src")])?;
assert!(o.hidden && o.no_ignore && matches!(o.max_depth, Some(2)) && o.min_depth == 1);
assert!(o.exts.len() == 1 && o.exts[0] == "rs");
assert!(o.pattern == "foo" && o.roots.len() == 1 && o.roots[0] == "src");
assert!(matches!(o.kind, Kind::Literal) && matches!(o.case, Case::Folded));
let g: Options = parse(&vec![Str::lit("-g"), Str::lit("-0"), Str::lit("-d"), Str::lit("9"), Str::lit("-d"), Str::lit("4"), Str::lit("--min-depth=3"), Str::lit("--min-depth=2"), Str::lit("--max-results"), Str::lit("7"), Str::lit("--max-results=3"), Str::lit("-c"), Str::lit("never"), Str::lit("-c"), Str::lit("always"), Str::lit("*.rs")])?;
assert!(matches!(g.kind, Kind::Glob) && g.print0 && matches!(g.color, ColorMode::Always));
assert!(matches!(g.max_depth, Some(4)) && g.min_depth == 2 && g.max_results == 3);
assert_eq!(&*g.roots[0], ".");
let r: Options = parse(&vec![Str::lit("^fn +[a-z]"), Str::lit("-t"), Str::lit("f")])?;
assert!(matches!(r.kind, Kind::Regex) && matches!(r.case, Case::Folded));
let u: Options = parse(&vec![Str::lit("^Fn +[a-z]")])?;
assert!(matches!(u.kind, Kind::Regex) && matches!(u.case, Case::Exact));
let p: Options = parse(&vec![Str::lit("-p")])?;
assert!(matches!(p.reach, Reach::Path));
assert!(complains(&vec![Str::lit("--nope")]) && complains(&vec![Str::lit("-Z")]) && complains(&vec![Str::lit("-d")]) && complains(&vec![Str::lit("-t"), Str::lit("q")]));
Ok(())
});
}

#[test]
fn boolean_long_flags_honor_false_and_reject_bogus_inline_values() {
rt::testing::check(|| {
let o: Options = parse(&vec![Str::lit("--hidden=false"), Str::lit("--no-ignore=false"), Str::lit("--quiet=false"), Str::lit("--print0=false"), Str::lit("--absolute-path=false")])?;
assert!(!o.hidden && !o.no_ignore && !o.quiet && !o.print0 && !o.absolute && matches!(o.strip, StripCwd::Auto));
let toggled: Options = parse(&vec![Str::lit("-HIq"), Str::lit("--hidden=false"), Str::lit("--no-ignore=false"), Str::lit("--quiet=false"), Str::lit("--full-path"), Str::lit("--full-path=false")])?;
assert!(!toggled.hidden && !toggled.no_ignore && !toggled.quiet && matches!(toggled.reach, Reach::Leaf));
let unres: Options = parse(&vec![Str::lit("-u"), Str::lit("--unrestricted=false")])?;
assert!(!unres.hidden && !unres.no_ignore);
let on: Options = parse(&vec![Str::lit("--hidden=true"), Str::lit("--quiet=true")])?;
assert!(on.hidden && on.quiet);
assert!(complains(&vec![Str::lit("--hidden=maybe")]) && complains(&vec![Str::lit("--help=true")]) && complains(&vec![Str::lit("--version=false")]));
Ok(())
});
}

#[test]
fn resolve_color_mode_honors_no_color_force_color_and_stdout_tty_for_auto() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::env::Test::provide();
let _layer_9 = rt::sys::stdio::Null::provide();

rt::sys::env::Test::set("FORCE_COLOR", "1");
assert!(matches!(resolve_color_mode(ColorMode::Auto), ColorMode::Always));
assert!(matches!(resolve_color_mode(ColorMode::Never), ColorMode::Never));
assert!(matches!(resolve_color_mode(ColorMode::Always), ColorMode::Always));
rt::sys::env::Test::set("FORCE_COLOR", "0");
assert!(matches!(resolve_color_mode(ColorMode::Auto), ColorMode::Never));
assert!(matches!(resolve_color_mode(ColorMode::Always), ColorMode::Always));
rt::sys::env::Test::unset("FORCE_COLOR");
assert!(matches!(resolve_color_mode(ColorMode::Auto), ColorMode::Never));
assert!(matches!(resolve_color_mode(ColorMode::Always), ColorMode::Always));
}
{
let _layer_10 = rt::sys::env::Test::provide();
let _layer_11 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::set_tty(true);
assert!(matches!(resolve_color_mode(ColorMode::Auto), ColorMode::Always));
assert!(matches!(resolve_color_mode(ColorMode::Never), ColorMode::Never));
rt::sys::env::Test::set("NO_COLOR", "1");
assert!(matches!(resolve_color_mode(ColorMode::Auto), ColorMode::Never));
assert!(matches!(resolve_color_mode(ColorMode::Always), ColorMode::Always));
Ok(())
}
});
}

#[test]
fn last_flag_wins_for_case_and_pattern_kind_end_of_flags_and_non_letter_fold_search() {
rt::testing::check(|| {
let ci: Options = parse(&vec![Str::lit("-s"), Str::lit("-i"), Str::lit("Foo")])?;
assert!(matches!(ci.case, Case::Folded));
let cs: Options = parse(&vec![Str::lit("-i"), Str::lit("-s"), Str::lit("foo")])?;
assert!(matches!(cs.case, Case::Exact));
let back: Options = parse(&vec![Str::lit("-s"), Str::lit("-i"), Str::lit("--ignore-case=false"), Str::lit("foo")])?;
assert!(matches!(back.case, Case::Exact));
let fx: Options = parse(&vec![Str::lit("-g"), Str::lit("-F"), Str::lit("*.rs")])?;
assert!(matches!(fx.kind, Kind::Literal));
let gl: Options = parse(&vec![Str::lit("-F"), Str::lit("-g"), Str::lit("*.rs")])?;
assert!(matches!(gl.kind, Kind::Glob));
let dash: Options = parse(&vec![Str::lit("--"), Str::lit("-weird"), Str::lit("--root")])?;
assert!(dash.pattern == "-weird" && dash.roots.len() == 1 && dash.roots[0] == "--root");
let help_lit: Options = parse(&vec![Str::lit("--"), Str::lit("--help")])?;
assert_eq!(&*help_lit.pattern, "--help");
// Non-letter leading byte (`.` and `_`) under folded search scans once and finds exact span.
let dot_pat: Pattern = Pattern::compile(".md", Kind::Literal, Case::Folded, Reach::Leaf)?;
assert!(matches!(dot_pat.span_one_bytes(b"README.MD"), Some(Span { lo: 6, hi: 9 })));
let under_pat: Pattern = Pattern::compile("_x", Kind::Literal, Case::Folded, Reach::Leaf)?;
assert!(matches!(under_pat.span_one_bytes(b"abc"), None));
Ok(())
});
}

#[test]
fn e_extension_handles_repeatable_flags_leading_dots_ascii_case_folding_compound_exts_and_dotfiles() {
rt::testing::check(|| {
{
let _layer_16 = rt::sys::SystemFs::provide();
let _layer_17 = rt::sys::env::Test::provide();
let _layer_18 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_12 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_ext")?
};
let end_13__ = 'defer_13: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) };
for &f in ["a.rs", "b.RS", "c.blood", "d.BLOOD", "e.tar.gz", "f.TAR.GZ", ".hidden.rs", ".rs", "..rs", ".a.tar.gz", ".tar.gz", "..tar.gz", "nodot", "café.rs", "foo.é", "café", "sub/g.Rs"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) };
}
{
for &f in ["trailing.", ".a.", "..."].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) };
}
}
// Multiple -e flags + leading dots + multiple leading dots + ASCII case insensitivity (even under -s).
let rs_all: Vec<Str> = vec![Str::lit("..rs"), Str::lit(".hidden.rs"), Str::lit("a.rs"), Str::lit("b.RS"), Str::lit("café.rs"), Str::lit("sub/g.Rs")];
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("rs")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &rs_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("RS")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &rs_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit(".rs")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &rs_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("..rs")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &rs_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-s"), Str::lit("-e"), Str::lit("rs")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &rs_all));
assert!(same(&(match search(&mut vec![Str::lit("-H"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("rs")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &rs_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("rs"), Str::lit("-e"), Str::lit(".blood")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &vec![Str::lit("..rs"), Str::lit(".hidden.rs"), Str::lit("a.rs"), Str::lit("b.RS"), Str::lit("c.blood"), Str::lit("café.rs"), Str::lit("d.BLOOD"), Str::lit("sub/g.Rs")]));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("--extension=RS"), Str::lit("--extension=.BLOOD")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &vec![Str::lit("..rs"), Str::lit(".hidden.rs"), Str::lit("a.rs"), Str::lit("b.RS"), Str::lit("c.blood"), Str::lit("café.rs"), Str::lit("d.BLOOD"), Str::lit("sub/g.Rs")]));
// Compound extensions + dotfiles.
let tgz_all: Vec<Str> = vec![Str::lit("..tar.gz"), Str::lit(".a.tar.gz"), Str::lit("e.tar.gz"), Str::lit("f.TAR.GZ")];
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("tar.gz")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &tgz_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit(".tar.gz")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &tgz_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("TAR.GZ")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &tgz_all));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("a.tar.gz")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &Vec::new()));
// Empty and dot-only extensions match trailing-dot names only (not "." or "..").
{
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::new()], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &vec![Str::lit("..."), Str::lit(".a."), Str::lit("trailing.")]));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit(".")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &vec![Str::lit("..."), Str::lit(".a."), Str::lit("trailing.")]));
}
// Non-ASCII UTF-8 extensions slice cleanly on the ASCII '.' boundary without trapping.
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("é")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_13 Err(e.into()) }), &vec![Str::lit("foo.é")]));
assert_eq!(&*ext_of("...rs"), "rs");
assert_eq!(&*ext_of(".."), "");
assert!(!ext_ok(&vec![Str::new()], "."));
assert!(!ext_ok(&vec![Str::new()], ".."));
assert!(ext_ok(&vec![Str::new()], "..."));
assert!(ext_ok(&vec![Str::new()], ".a."));
assert!(ext_ok(&vec![Str::new()], "trailing."));
assert!(!ext_ok(&vec![Str::lit("rs")], ".rs"));
assert!(ext_ok(&vec![Str::lit("rs")], "..rs"));
assert!(ext_ok(&vec![Str::lit("rs")], ".hidden.rs"));
assert!(ext_ok(&vec![Str::lit("tar.gz")], "archive.TAR.GZ"));
assert!(!ext_ok(&vec![Str::lit("tar.gz")], ".tar.gz"));
assert!(!ext_ok(&vec![Str::lit("a")], "café"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_13__
}
});
}

#[test]
fn regex_error_spans_compensate_for_smart_case_i_prefix_and_a_file_path_is_refused_at_every_depth() {
rt::testing::check(|| {
let span_ok: bool = match 'try_19: {
let _ = match Pattern::compile("[unclosed", Kind::Regex, Case::Folded, Reach::Leaf) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { from, to, .. }) => from == 0 && to == 9, };
assert!(span_ok);
{
let _layer_23 = rt::sys::SystemFs::provide();
let _layer_24 = rt::sys::env::Test::provide();
let _layer_25 = rt::sys::stdio::Capture::provide();
let _layer_26 = rt::sys::clock::Live::provide();
let _layer_27 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_20 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_file_root")?
};
let end_21__ = 'defer_21: {
let file: Str = rt::path::join(&root, "one.txt");
match rt::sys::fs::write(&file.clone(), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
// `fd 10.5.2` refuses a PATH that is a regular file (`Search path ... is not a directory`):
// a root is a directory to search, never a single entry. bfd says why on stderr and exits
// 1 for every depth spelling and both engines, since the check runs before any walk.
let cases: Vec<Vec<Str>> = vec![vec![Str::new(), file.clone()], vec![Str::lit("-j"), Str::lit("1"), Str::new(), file.clone()], vec![Str::lit("-d"), Str::lit("0"), Str::new(), file.clone()], vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("0"), Str::new(), file.clone()], vec![Str::lit("--min-depth"), Str::lit("1"), Str::new(), file.clone()], vec![Str::lit("-q"), Str::new(), file.clone()]];
for args in cases.iter() {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&rt::clone_vec(args)), 1);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
let err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
assert!(err.contains("is not a directory"));
}
// One bad file root beside a good directory still searches, as `fd` does: the refusal is
// a warning when another root could run, and only "no root at all" is the exit 1 above.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), file.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }).contains("one.txt"));
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) }).contains("is not a directory"));
// A root that does not exist reports its own reason, never a placeholder message.
let missing: Str = rt::path::join(&root, "missing.txt");
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::new(), missing.clone()]), 1);
let miss: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_21 Err(e.into()) };
assert!(miss.contains("missing.txt") && !miss.contains("undefined"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_21__
}
});
}

#[test]
fn a_leaf_only_pattern_holding_is_refused_and_fd_s_prefix_follows_the_root_form() {
rt::testing::check(|| {
let implicit: Options = parse(&vec![Str::lit("x")])?;
assert!(!keeps_cwd_prefix(&implicit));
assert!(keeps_cwd_prefix(&parse(&vec![Str::lit("x"), Str::lit(".")])?));
assert!(keeps_cwd_prefix(&parse(&vec![Str::lit("-0"), Str::lit("x")])?));
assert!(!keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("-0"), Str::lit("x")])?));
assert!(keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix=never"), Str::lit("x")])?));
assert!(!keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix=always"), Str::lit("x")])?));
// fd refuses every form of `--strip-cwd-prefix` beside an explicit path, since that path's
// prefix is the thing that would have to go.
assert!(complains(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("x"), Str::lit(".")]));
assert!(complains(&vec![Str::lit("--strip-cwd-prefix=auto"), Str::lit("x"), Str::lit(".")]));
assert!(!complains(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("x")]));
assert!(!complains(&vec![Str::lit("--strip-cwd-prefix=never"), Str::lit("x")]));
{
let _layer_30 = rt::sys::SystemFs::provide();
let _layer_31 = rt::sys::env::Test::provide();
let _layer_32 = rt::sys::stdio::Capture::provide();
let _layer_33 = rt::sys::clock::Live::provide();
let _layer_34 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_28 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_parity")?
};
let end_29__ = 'defer_29: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "src")) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "src/main.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "alpha.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
// A leaf-only pattern with a separator can never match, so fd refuses it and exits 1.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("src/main"), root.clone()]), 1);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) }).contains("holds a path separator"));
// `-p` accepts the same pattern, and a search that finds nothing exits 0 like fd (1 only
// for -q and its --has-results alias).
assert_eq!(exec_words(&vec![Str::lit("-p"), Str::new(), root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("zzz_no"), root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("--has-results"), Str::lit("zzz_no"), root.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("zzz_no"), root.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("--has-results"), Str::lit("alpha"), root.clone()]), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_29__
}
});
}

#[test]
fn p_reads_the_whole_printed_path_so_a_rooted_pattern_matches_below_it() {
rt::testing::check(|| {
{
let _layer_37 = rt::sys::SystemFs::provide();
let _layer_38 = rt::sys::env::Test::provide();
let _layer_39 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_35 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fullpath")?
};
let end_36__ = 'defer_36: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "src/nested")) { Ok(v) => v, Err(e) => break 'defer_36 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "src/main.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_36 Err(e.into()) };
assert!(same(&(match search(&mut vec![Str::lit("-p"), Str::lit("-t"), Str::lit("f")], "/src/main", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_36 Err(e.into()) }), &vec![Str::lit("src/main.rs")]));
assert!(same(&(match search(&mut vec![Str::lit("-p"), Str::lit("-t"), Str::lit("d")], "nested$", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_36 Err(e.into()) }), &vec![Str::lit("src/nested/")]));
assert!(same(&(match search(&mut vec![Str::lit("-p"), Str::lit("-t"), Str::lit("d")], "nested", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_36 Err(e.into()) }), &vec![Str::lit("src/nested/")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("d")], "nested", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_36 Err(e.into()) }), &vec![Str::lit("src/nested/")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_36__
}
});
}

#[test]
fn j_threads_and_l_follow_no_follow_parse_all_flag_forms_cleanly() {
rt::testing::check(|| {
let d: Options = parse(&vec![Str::lit("pat")])?;
assert!(d.threads == 0 && !d.follow);
assert_eq!(parse(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("pat")])?.threads, 1);
assert_eq!(parse(&vec![Str::lit("-j4"), Str::lit("pat")])?.threads, 4);
assert_eq!(parse(&vec![Str::lit("--threads"), Str::lit("8"), Str::lit("pat")])?.threads, 8);
assert_eq!(parse(&vec![Str::lit("--threads=12"), Str::lit("pat")])?.threads, 12);
assert_eq!(parse(&vec![Str::lit("-HIj"), Str::lit("3"), Str::lit("pat")])?.threads, 3);
assert_eq!(parse(&vec![Str::lit("-j"), Str::lit("2"), Str::lit("-j"), Str::lit("6"), Str::lit("pat")])?.threads, 6);
assert!(parse(&vec![Str::lit("-L"), Str::lit("pat")])?.follow);
assert!(parse(&vec![Str::lit("--follow"), Str::lit("pat")])?.follow);
assert!(!parse(&vec![Str::lit("-L"), Str::lit("--no-follow"), Str::lit("pat")])?.follow);
assert!(parse(&vec![Str::lit("--no-follow"), Str::lit("-L"), Str::lit("pat")])?.follow);
assert!(!parse(&vec![Str::lit("-L"), Str::lit("--follow=false"), Str::lit("pat")])?.follow);
assert!(parse(&vec![Str::lit("--no-follow=false"), Str::lit("pat")])?.follow);
assert!(complains(&vec![Str::lit("-j")]));
assert!(complains(&vec![Str::lit("--threads")]));
assert!(complains(&vec![Str::lit("--threads=abc")]));
assert!(complains(&vec![Str::lit("--threads=99999999999999999999")]));
Ok(())
});
}

#[test]
fn windows_p_normalizes_separators_1_to_1_for_ansi_color_spans_over_multibyte_utf_8_without_regex_fallback() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
let body: Str = Str::lit("日本語\\café.rs");
let leaf: Str = Str::lit("café.rs");
let mut scratch: Bytes = Bytes::new();
// Literal with '/' highlights across native '\' after multibyte UTF-8 with exact byte offsets.
let pat_lit_slash: Pattern = Pattern::compile_in(win, "語/caf", Kind::Literal, Case::Exact, Reach::Path)?;
let sp1: Option<Span> = pattern_span_in(win, &pat_lit_slash, body.as_bytes(), leaf.as_bytes(), &mut scratch);
assert!(matches!(sp1, Some(_)));
let Some(s1) = sp1 else {
assert!(false);
return Ok(());
};
let mut opts: Options = parse(&vec![Str::lit("-c"), Str::lit("always"), Str::lit("-p"), Str::lit("語/caf")])?;
opts.color = ColorMode::Always;
let mut sink: Sink = Sink::new(&opts);
sink.record(b"", body.as_bytes(), s1.lo, s1.hi, false);
assert_eq!(&*bytes_to_str(&sink.buf)?, "日本\x1b[1;32m語\\caf\x1b[0mé.rs\n");
// Literal with '\' (Exact & Folded) normalizes to '/' under Windows and hits the same span.
let pat_lit_bs: Pattern = Pattern::compile_in(win, "語\\CAF", Kind::Literal, Case::Folded, Reach::Path)?;
let sp2: Option<Span> = pattern_span_in(win, &pat_lit_bs, body.as_bytes(), leaf.as_bytes(), &mut scratch);
assert!(matches!(sp2, Some(_)));
let Some(s2) = sp2 else {
assert!(false);
return Ok(());
};
assert!(s2.lo == s1.lo && s2.hi == s1.hi);
// Raw literal with '\' also normalizes under Windows.
let pat_raw_bs: Pattern = Pattern::compile_raw_literal_in(win, b"\xe8\xaa\x9e\\caf", Case::Exact, Reach::Path);
let sp_raw: Option<Span> = pattern_span_in(win, &pat_raw_bs, body.as_bytes(), leaf.as_bytes(), &mut scratch);
assert!(matches!(sp_raw, Some(_)));
let Some(sr) = sp_raw else {
assert!(false);
return Ok(());
};
assert!(sr.lo == s1.lo && sr.hi == s1.hi);
// Glob with '/' and '\' both match native '\' paths under Windows.
let pat_glob_slash: Pattern = Pattern::compile_in(win, "*本語/*é.rs", Kind::Glob, Case::Exact, Reach::Path)?;
assert!(matches!(pattern_span_in(win, &pat_glob_slash, body.as_bytes(), leaf.as_bytes(), &mut scratch), Some(_)));
let pat_glob_bs: Pattern = Pattern::compile_in(win, "*本語\\*é.RS", Kind::Glob, Case::Folded, Reach::Path)?;
assert!(matches!(pattern_span_in(win, &pat_glob_bs, body.as_bytes(), leaf.as_bytes(), &mut scratch), Some(_)));
// Regex with '/' matches normalized view and preserves native '\' in ANSI output.
let pat_re_slash: Pattern = Pattern::compile_in(win, "本語/café\\.rs$", Kind::Regex, Case::Exact, Reach::Path)?;
let sp_re: Option<Span> = pattern_span_in(win, &pat_re_slash, body.as_bytes(), leaf.as_bytes(), &mut scratch);
assert!(matches!(sp_re, Some(_)));
let Some(sre) = sp_re else {
assert!(false);
return Ok(());
};
let mut sink2: Sink = Sink::new(&opts);
sink2.record(b"", body.as_bytes(), sre.lo, sre.hi, false);
assert_eq!(&*bytes_to_str(&sink2.buf)?, "日\x1b[1;32m本語\\café.rs\x1b[0m\n");
// Regex matching literal backslash MUST NOT fall back to un-normalized raw body on .None!
let pat_re_bs: Pattern = Pattern::compile_in(win, "\\\\", Kind::Regex, Case::Exact, Reach::Path)?;
assert!(matches!(pattern_span_in(win, &pat_re_bs, body.as_bytes(), leaf.as_bytes(), &mut scratch), None));
// POSIX flavor never translates '\' in body or literal/glob patterns.
let posix: PathFlavor = PathFlavor::Posix;
let pat_posix_lit: Pattern = Pattern::compile_in(posix, "語\\caf", Kind::Literal, Case::Exact, Reach::Path)?;
assert!(matches!(pattern_span_in(posix, &pat_posix_lit, body.as_bytes(), leaf.as_bytes(), &mut scratch), Some(_)));
assert!(matches!(pattern_span_in(posix, &pat_lit_slash, body.as_bytes(), leaf.as_bytes(), &mut scratch), None));
Ok(())
});
}

#[test]
fn a_windows_full_path_glob_matches_backslash_paths_the_p_g_separator_fold() {
rt::testing::check(|| {
let p: Pattern = Pattern::compile("src/**/foo.rs", Kind::Glob, Case::Exact, Reach::Path)?;
// Before the fold this was `src\\sub\\foo.rs` against a matcher that only knows `/`.
assert!(matches!(span_as(PathFlavor::Windows, &p, "src\\sub\\foo.rs"), Some(_)));
assert!(matches!(span_as(PathFlavor::Windows, &p, "src\\sub\\deep\\foo.rs"), Some(_)));
assert!(matches!(span_as(PathFlavor::Windows, &p, "src/sub/foo.rs"), Some(_)));
assert!(matches!(span_as(PathFlavor::Windows, &p, "other\\foo.rs"), None));
// A POSIX name keeps every byte: `\\` is an ordinary filename byte there.
assert!(matches!(span_as(PathFlavor::Posix, &p, "src\\sub\\foo.rs"), None));
// A leaf glob never sees a separator, so the fold cannot widen it.
let leaf: Pattern = Pattern::compile("foo.rs", Kind::Glob, Case::Exact, Reach::Leaf)?;
assert!(matches!(span_as(PathFlavor::Windows, &leaf, "foo.rs"), Some(_)));
assert!(matches!(span_as(PathFlavor::Windows, &leaf, "sub\\foo.rs"), None));
// Under Windows `-p`, a full-path literal pattern normalizes `\` to `/` and matches through `pattern_span_in`.
let lit: Pattern = Pattern::compile_in(PathFlavor::Windows, "src\\sub", Kind::Literal, Case::Exact, Reach::Path)?;
let mut scratch: Bytes = Bytes::new();
assert!(matches!(pattern_span_in(PathFlavor::Windows, &lit, b"src\\sub\\foo.rs", b"foo.rs", &mut scratch), Some(_)));
Ok(())
});
}

#[test]
fn strip_cwd_prefix_reads_bare_auto_always_never_and_refuses_every_other_spelling() {
rt::testing::check(|| {
assert!(matches!(parse(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("x")])?.strip, StripCwd::Always));
assert!(matches!(parse(&vec![Str::lit("--strip-cwd-prefix=auto"), Str::lit("x")])?.strip, StripCwd::Auto));
assert!(matches!(parse(&vec![Str::lit("--strip-cwd-prefix=always"), Str::lit("x")])?.strip, StripCwd::Always));
assert!(matches!(parse(&vec![Str::lit("--strip-cwd-prefix=never"), Str::lit("x")])?.strip, StripCwd::Never));
// `fd` takes its value only inline, so the bare flag leaves the next word as the PATTERN.
assert_eq!(&*parse(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("x")])?.pattern, "x");
assert!(complains(&vec![Str::lit("--strip-cwd-prefix=false"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--strip-cwd-prefix=Always"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--strip-cwd-prefix="), Str::lit("x")]));
// Every form is refused beside an explicit PATH, whose own prefix is the one in question.
assert!(complains(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("x"), Str::lit(".")]));
assert!(complains(&vec![Str::lit("--strip-cwd-prefix=auto"), Str::lit("x"), Str::lit(".")]));
assert!(complains(&vec![Str::lit("--strip-cwd-prefix=never"), Str::lit("x"), Str::lit(".")]));
// The prefix decision itself: `never` keeps `./`, `always` and the default drop it.
assert!(keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix=never"), Str::lit("x")])?));
assert!(!keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix=always"), Str::lit("x")])?));
assert!(keeps_cwd_prefix(&parse(&vec![Str::lit("-0"), Str::lit("--strip-cwd-prefix=auto"), Str::lit("x")])?));
assert!(!keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix"), Str::lit("x")])?));
Ok(())
});
}

#[test]
fn t_1_is_max_results_1_read_in_argv_order_with_no_one_result_long_form() {
rt::testing::check(|| {
assert_eq!(parse(&vec![Str::lit("-1"), Str::lit("x")])?.max_results, 1);
// The later spelling wins, exactly as `fd` reads them.
assert_eq!(parse(&vec![Str::lit("-1"), Str::lit("--max-results"), Str::lit("5"), Str::lit("x")])?.max_results, 5);
assert_eq!(parse(&vec![Str::lit("--max-results"), Str::lit("5"), Str::lit("-1"), Str::lit("x")])?.max_results, 1);
assert_eq!(parse(&vec![Str::lit("--max-results=7"), Str::lit("-1"), Str::lit("x")])?.max_results, 1);
assert_eq!(parse(&vec![Str::lit("--max-results=5"), Str::lit("--max-results"), Str::lit("7"), Str::lit("x")])?.max_results, 7);
// `fd` spells this switch `-1` only, so the derived `--one-result` long is refused.
assert!(complains(&vec![Str::lit("--one-result"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--one-result=1"), Str::lit("x")]));
{
let _layer_43 = rt::sys::SystemFs::provide();
let _layer_44 = rt::sys::env::Test::provide();
let _layer_45 = rt::sys::stdio::Capture::provide();
let _layer_46 = rt::sys::clock::Live::provide();
let _layer_47 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_40 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_one")?
};
let end_41__ = 'defer_41: {
for k in 0..8u64 {
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"f_", &k, &".txt"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
}
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert_eq!(walk_test_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) })), 1);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("8"), Str::lit("-1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert_eq!(walk_test_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) })), 1);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_41__
}
});
}

#[test]
fn quiet_conflicts_with_max_results_while_preserving_q_1() {
rt::testing::check(|| {
assert!(complains(&vec![Str::lit("-q"), Str::lit("--max-results"), Str::lit("1"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--quiet"), Str::lit("--max-results"), Str::lit("5"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--quiet"), Str::lit("--max-results=1"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--max-results"), Str::lit("3"), Str::lit("-q"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("-Hq"), Str::lit("--max-results"), Str::lit("1"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--has-results"), Str::lit("--max-results"), Str::lit("1"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--max-results=0"), Str::lit("--has-results"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("-q"), Str::lit("--max-results"), Str::lit("0"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--quiet"), Str::lit("-1"), Str::lit("--max-results=2"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("-1"), Str::lit("-q"), Str::lit("--max-results"), Str::lit("1"), Str::lit("x")]));
let conflict_msg: Option<Str> = match 'try_48: {
let _ = match parse(&vec![Str::lit("-q"), Str::lit("--max-results"), Str::lit("1"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'try_48 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match conflict_msg {
Some(t) => { assert_eq!(&*t, "the argument '--quiet' cannot be used with '--max-results'"); },
None => { assert!(false); },
}
let q_one: Options = parse(&vec![Str::lit("-q"), Str::lit("-1"), Str::lit("x")])?;
assert!(q_one.quiet && q_one.max_results == 1);
assert!(parse(&vec![Str::lit("--quiet"), Str::lit("-1"), Str::lit("x")])?.quiet);
assert!(parse(&vec![Str::lit("--has-results"), Str::lit("-1"), Str::lit("x")])?.quiet);
assert!(parse(&vec![Str::lit("-1"), Str::lit("-q"), Str::lit("x")])?.quiet);
assert!(parse(&vec![Str::lit("-q1"), Str::lit("x")])?.quiet);
let overridden: Options = parse(&vec![Str::lit("-q"), Str::lit("--max-results=2"), Str::lit("-1"), Str::lit("x")])?;
assert!(overridden.quiet && overridden.max_results == 1);
let unquiet: Options = parse(&vec![Str::lit("--quiet=false"), Str::lit("--max-results"), Str::lit("2"), Str::lit("x")])?;
assert!(!unquiet.quiet && unquiet.max_results == 2);
{
let _layer_51 = rt::sys::SystemFs::provide();
let _layer_52 = rt::sys::env::Test::provide();
let _layer_53 = rt::sys::stdio::Capture::provide();
let _layer_54 = rt::sys::clock::Live::provide();
let _layer_55 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_49 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_quiet_cap")?
};
let end_50__ = 'defer_50: {
match rt::sys::fs::write(&rt::path::join(&root, "hit.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("--max-results"), Str::lit("1"), Str::lit("."), root.clone()]), 2);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) }), "");
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) }).contains("the argument '--quiet' cannot be used with '--max-results'"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-1"), Str::lit("hit"), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) }), "");
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-1"), Str::lit("no_such_match"), root.clone()]), 1);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_50__
}
});
}

#[test]
fn s_parses_fd_s_signs_decimal_and_binary_units_and_refuses_a_unit_less_number() {
rt::testing::check(|| {
let exact: SizeRange = filter_test_range("100b")?;
assert!(filter_test_opt_is(exact.min, 100) && filter_test_opt_is(exact.max, 100));
let min: SizeRange = filter_test_range("+1k")?;
assert!(filter_test_opt_is(min.min, 1000) && matches!(min.max, None));
let max: SizeRange = filter_test_range("-1KiB")?;
assert!(filter_test_opt_is(max.max, 1024) && matches!(max.min, None));
// Every `fd` spelling of a decimal/binary prefix and its optional trailing `b`.
assert!(filter_test_opt_is(filter_test_range("1kb")?.min, 1000));
assert!(filter_test_opt_is(filter_test_range("1K")?.min, 1000));
assert!(filter_test_opt_is(filter_test_range("1kib")?.min, 1024));
assert!(filter_test_opt_is(filter_test_range("1Mi")?.min, 1_048_576));
assert!(filter_test_opt_is(filter_test_range("2gi")?.min, 2_147_483_648));
assert!(filter_test_opt_is(filter_test_range("1t")?.min, 1_000_000_000_000));
assert!(filter_test_opt_is(filter_test_range("1Tb")?.min, 1_000_000_000_000));
assert!(filter_test_opt_is(filter_test_range("0b")?.min, 0));
// `fd` requires a unit and refuses every other shape.
assert!(matches!(parse_size("100"), None));
assert!(matches!(parse_size("+100"), None));
assert!(matches!(parse_size(""), None));
assert!(matches!(parse_size("+"), None));
assert!(matches!(parse_size("1.5k"), None));
assert!(matches!(parse_size("1bb"), None));
assert!(matches!(parse_size("1bib"), None));
assert!(matches!(parse_size("+50a"), None));
assert!(matches!(parse_size("99999999999999999999b"), None));
Ok(())
});
}

#[test]
fn s_is_a_conjunction_every_filter_must_admit_the_file_and_no_filter_admits_everything() {
rt::testing::check(|| {
let both: Vec<SizeRange> = vec![filter_test_range("+100b")?, filter_test_range("-2k")?];
assert!(size_ok(&both, 100));
assert!(size_ok(&both, 2000));
assert!(!size_ok(&both, 99));
assert!(!size_ok(&both, 2001));
let none: Vec<SizeRange> = Vec::new();
assert!(size_ok(&none, 0));
assert!(size_ok(&none, 10_000_000));
Ok(())
});
}

#[test]
fn s_is_read_by_the_raw_scanner_at_every_spelling_including_a_leading_sign_value() {
rt::testing::check(|| {
assert_eq!(parse(&vec![Str::lit("-S"), Str::lit("+1k"), Str::lit("x")])?.sizes.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("-S"), Str::lit("-1k"), Str::lit("x")])?.sizes.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("-S1k"), Str::lit("x")])?.sizes.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("--size=1ki"), Str::lit("x")])?.sizes.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("-S"), Str::lit("+1k"), Str::lit("--size"), Str::lit("-2k"), Str::lit("x")])?.sizes.len() as u64, 2);
assert!(complains(&vec![Str::lit("-S"), Str::lit("zz"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--size"), Str::lit("100"), Str::lit("x")]));
Ok(())
});
}

#[test]
fn durations_parse_one_or_more_terms_with_fd_s_units_a_missing_unit_is_refused() {
rt::testing::check(|| {
let ten: ChangeSpan = filter_test_span("10min")?;
assert!(ten.nanos == 600_000_000_000 && ten.days == 0 && ten.months == 0);
assert_eq!(filter_test_span("2h")?.nanos, 7_200_000_000_000);
assert_eq!(filter_test_span("2 hours")?.nanos, 7_200_000_000_000);
assert_eq!(filter_test_span("3d")?.days, 3);
assert_eq!(filter_test_span("1w")?.days, 7);
assert_eq!(filter_test_span("1mo")?.months, 1);
assert_eq!(filter_test_span("2months")?.months, 2);
assert_eq!(filter_test_span("1y")?.years, 1);
assert!(filter_test_span("1y2mo3d")?.years == 1 && filter_test_span("1y2mo3d")?.months == 2);
assert_eq!(filter_test_span("1h30m")?.nanos, 5_400_000_000_000);
assert_eq!(filter_test_span("30s")?.nanos, 30_000_000_000);
assert_eq!(filter_test_span("5ms")?.nanos, 5_000_000);
assert!(matches!(parse_span("xyz"), None));
assert!(matches!(parse_span("1"), None));
assert!(matches!(parse_span("1M"), None));
assert!(matches!(parse_span(""), None));
assert!(matches!(parse_span("h"), None));
Ok(())
});
}

#[test]
fn dates_parse_zone_less_local_zoned_rfc_3339_compact_and_seconds_forms() {
rt::testing::check(|| {
// 2020-01-01T00:00:00Z is 1577836800 seconds since the epoch.
{
let _layer_56 = rt::sys::clock::Fixed::provide();

assert_eq!(filter_test_date("2020-01-01")?, 1_577_836_800_000_000_000);
assert_eq!(filter_test_date("20200101")?, 1_577_836_800_000_000_000);
assert_eq!(filter_test_date("2020-01-01T00:00:00Z")?, 1_577_836_800_000_000_000);
assert_eq!(filter_test_date("2020-01-01T00:00:00+02:00")?, 1_577_836_800_000_000_000 - 7_200_000_000_000);
assert_eq!(filter_test_date("2020-01-01 12:00:00")?, 1_577_836_800_000_000_000 + 43_200_000_000_000);
assert!(filter_test_cutoff_is("@1000000000", 0, 1_000_000_000_000_000_000));
assert!(matches!(changed_cutoff("2020-13-01", 0), None));
assert!(matches!(changed_cutoff("2020-2-1", 0), None));
assert!(matches!(changed_cutoff("2020-02-30", 0), None));
assert!(matches!(changed_cutoff("nonsense", 0), None));
}
// A zone-less date is local: two hours east of UTC names an instant two hours earlier.
{
let _layer_57 = PlusTwoTestClock::provide();

assert_eq!(filter_test_date("2020-01-01 00:00:00")?, 1_577_836_800_000_000_000 - 7_200_000_000_000);
Ok(())
}
});
}

#[test]
fn local_dates_and_calendar_shifts_use_the_target_date_s_zone_offset_preserving_explicit_zones() {
rt::testing::check(|| {
{
let _layer_58 = NewYorkJulyClock::provide();

let july_now: i64 = rt::time::wall_ns();
let jan1_0430z: i64 = 1_767_241_800_000_000_000;
let jan1_0500z: i64 = 1_767_243_600_000_000_000;
let jan1_050001z: i64 = 1_767_243_601_000_000_000;
// With a July clock (EDT -04:00), January midnight is 05:00Z (EST -05:00), not 04:00Z.
assert!(parse_date("2026-01-01") == Some(jan1_0500z));
assert!(changed_cutoff("2026-01-01", july_now) == Some(jan1_0500z));
assert!(changed_cutoff("20260101", july_now) == Some(jan1_0500z));
let mut opts: Options = parse(&vec![Str::lit("--changed-within"), Str::lit("2026-01-01")])?;
assert!(matches!(resolve_changed(&mut opts, july_now), None));
assert!(opts.changed_within == Some(jan1_0500z));
let win: ChangedWindow = window_of(&opts);
assert!(!changed_ok(jan1_0430z, win));
assert!(!changed_ok(jan1_0500z, win));
assert!(changed_ok(jan1_050001z, win));
// Explicit zones stay pinned rather than being replaced by the target local offset.
assert!(parse_date("2026-01-01T00:00:00Z") == Some(1_767_225_600_000_000_000));
assert!(parse_date("2026-01-01T00:00:00-04:00") == Some(1_767_240_000_000_000_000));
assert!(parse_date("2026-01-01T00:00:00+0200") == Some(1_767_218_400_000_000_000));
// Calendar shifts keep local wall-clock time across DST: 2026-07-01 12:00 EDT minus 6mo
// is 2026-01-01 12:00 EST (17:00Z), and 2026-03-09 01:00 EDT minus 1d is 2026-03-08 01:00 EST (06:00Z).
assert!(changed_cutoff("6mo", july_now) == Some(1_767_286_800_000_000_000));
assert!(changed_cutoff("1d", 1_773_032_400_000_000_000) == Some(1_772_949_600_000_000_000));
// Explicit local dates choose the later instant in both gaps and folds (matching fd's
// AmbiguousZoned::later), while explicit offsets stay exact and calendar subtraction uses
// compatible disambiguation (earlier occurrence in a fold, pre-transition offset in a gap).
assert!(parse_date("2026-03-08 02:30:00") == Some(1_772_955_000_000_000_000));
assert!(changed_cutoff("1d", 1_773_037_800_000_000_000) == Some(1_772_955_000_000_000_000));
assert!(parse_date("2026-11-01 01:30:00") == Some(1_793_514_600_000_000_000));
assert!(parse_date("2026-11-01T01:30:00-04:00") == Some(1_793_511_000_000_000_000));
assert!(parse_date("2026-11-01T01:30:00-05:00") == Some(1_793_514_600_000_000_000));
assert!(changed_cutoff("1d", 1_793_601_000_000_000_000) == Some(1_793_511_000_000_000_000));
assert!(changed_cutoff("24h", 1_793_601_000_000_000_000) == Some(1_793_514_600_000_000_000));
let fold_file_0600z: i64 = 1_793_512_800_000_000_000;
let mut within_fold: Options = parse(&vec![Str::lit("--changed-within"), Str::lit("2026-11-01 01:30:00")])?;
assert!(matches!(resolve_changed(&mut within_fold, fold_file_0600z), None));
assert!(!changed_ok(fold_file_0600z, window_of(&within_fold)));
let mut before_fold: Options = parse(&vec![Str::lit("--changed-before"), Str::lit("2026-11-01 01:30:00")])?;
assert!(matches!(resolve_changed(&mut before_fold, fold_file_0600z), None));
assert!(changed_ok(fold_file_0600z, window_of(&before_fold)));
Ok(())
}
});
}

/// Deterministic `Clock` modeling Europe/Berlin's 2026 DST rules (CEST +02:00 on
/// [2026-03-29T01:00Z, 2026-10-25T01:00Z), CET +01:00 otherwise).
pub struct BerlinSummerClock;
impl BerlinSummerClock {
pub fn provide() -> rt::service::Provided {
rt::sys::CLOCK.provide_fixed(&(&Self as &dyn rt::sys::Clock))
}
}
impl rt::sys::Clock for BerlinSummerClock {
fn now(&self) -> u64 {
0
}
fn wall(&self) -> Timestamp {
Timestamp { ns: 1_782_907_200 * 1_000_000_000 }
}
fn zone_offset(&self, t: Timestamp) -> Result<i64, IoError> {
if t.ns >= (1_774_746_000 * 1_000_000_000) && t.ns < (1_792_890_000 * 1_000_000_000) {
Ok(7_200)
} else {
Ok(3_600)
}
}
fn sleep(&self, _d: Duration) {

}
}

/// Deterministic `Clock` modeling a midnight fall-back fold (01:00 -04:00 -> 00:00 -05:00 at
/// 2026-11-01T05:00:00Z, as in America/Havana), so date-only `2026-11-01` (`00:00:00`) is ambiguous.
pub struct MidnightFoldClock;
impl MidnightFoldClock {
pub fn provide() -> rt::service::Provided {
rt::sys::CLOCK.provide_fixed(&(&Self as &dyn rt::sys::Clock))
}
}
impl rt::sys::Clock for MidnightFoldClock {
fn now(&self) -> u64 {
0
}
fn wall(&self) -> Timestamp {
Timestamp { ns: 1_782_921_600 * 1_000_000_000 }
}
fn zone_offset(&self, t: Timestamp) -> Result<i64, IoError> {
if t.ns >= (1_772_949_600 * 1_000_000_000) && t.ns < (1_793_509_200 * 1_000_000_000) {
Ok(-14_400)
} else {
Ok(-18_000)
}
}
fn sleep(&self, _d: Duration) {

}
}

#[test]
fn dst_fold_disambiguation_covers_positive_offset_zones_midnight_date_only_folds_and_window_edges() {
rt::testing::check(|| {
// Europe/Berlin fall-back on 2026-10-25: 02:30 occurs at 00:30Z (CEST +02:00) and 01:30Z (CET +01:00).
{
let _layer_59 = BerlinSummerClock::provide();

let fold_earlier: i64 = 1_792_888_200 * 1_000_000_000;
let file_0100z: i64 = 1_792_890_000 * 1_000_000_000;
let fold_later: i64 = 1_792_891_800 * 1_000_000_000;
let next_day_0230_cet: i64 = 1_792_978_200 * 1_000_000_000;
assert!(parse_date("2026-10-25 02:30:00") == Some(fold_later));
assert!(parse_date("2026-10-25T02:30:00+02:00") == Some(fold_earlier));
assert!(parse_date("2026-10-25T02:30:00+01:00") == Some(fold_later));
let mut within_opts: Options = parse(&vec![Str::lit("--changed-within"), Str::lit("2026-10-25 02:30:00")])?;
assert!(matches!(resolve_changed(&mut within_opts, file_0100z), None));
assert!(!changed_ok(file_0100z, window_of(&within_opts)));
let mut before_opts: Options = parse(&vec![Str::lit("--changed-before"), Str::lit("2026-10-25 02:30:00")])?;
assert!(matches!(resolve_changed(&mut before_opts, file_0100z), None));
assert!(changed_ok(file_0100z, window_of(&before_opts)));
// Calendar 1d back from 2026-10-26 02:30 CET (01:30Z) picks the earlier fold (00:30Z).
assert!(changed_cutoff("1d", next_day_0230_cet) == Some(fold_earlier));
assert!(changed_cutoff("24h", next_day_0230_cet) == Some(fold_later));
}
// Midnight fall-back fold: date-only `2026-11-01` and compact `20261101` choose the later midnight (05:00Z).
{
let _layer_60 = MidnightFoldClock::provide();

let mid_earlier: i64 = 1_793_505_600 * 1_000_000_000;
let mid_later: i64 = 1_793_509_200 * 1_000_000_000;
let next_mid_cst: i64 = 1_793_595_600 * 1_000_000_000;
assert!(parse_date("2026-11-01") == Some(mid_later));
assert!(parse_date("20261101") == Some(mid_later));
assert!(changed_cutoff("1d", next_mid_cst) == Some(mid_earlier));
Ok(())
}
});
}

#[test]
fn t_1677_and_2262_boundary_instants_combine_days_time_and_offset_before_narrowing_to_i64() {
rt::testing::check(|| {
{
let _layer_61 = rt::sys::clock::Fixed::provide();

assert!(parse_date("1677-09-21T12:00:00Z") == Some(-9_223_329_600_000_000_000));
assert!(changed_cutoff("1677-09-21T12:00:00Z", 0) == Some(-9_223_329_600_000_000_000));
assert!(parse_date("1677-09-21 12:00:00") == Some(-9_223_329_600_000_000_000));
assert!(parse_date("1677-09-21T00:12:43.145224192Z") == Some(i64::MIN));
assert!(matches!(parse_date("1677-09-21T00:12:43.145224191Z"), None));
assert!(matches!(parse_date("1677-09-21T00:00:00Z"), None));
assert!(parse_date("1677-09-20T23:00:00-02:00") == Some(-9_223_369_200_000_000_000));
assert!(parse_date("2262-04-11T23:47:16.854775807Z") == Some(i64::MAX));
assert!(matches!(parse_date("2262-04-11T23:47:16.854775808Z"), None));
assert!(parse_date("2262-04-12T00:00:00+02:00") == Some(9_223_365_600_000_000_000));
// A calendar shift landing on 1677-09-21T12:00:00Z stays exact instead of saturating to i64.MIN.
assert!(changed_cutoff("106752d", 43_200_000_000_000) == Some(-9_223_329_600_000_000_000));
assert!(changed_cutoff("106752d 47min 16.9s", 3_600_500_000_000) == Some(-9_223_372_036_400_000_000));
}
// Midnight 1677-09-21 in EST (-05:00) is 1677-09-21T05:00:00Z, which fits i64.
{
let _layer_62 = NewYorkJulyClock::provide();

assert!(parse_date("1677-09-21") == Some(-9_223_354_800_000_000_000));
Ok(())
}
});
}

#[test]
fn a_duration_is_now_minus_its_span_a_calendar_month_shifts_the_local_civil_date() {
rt::testing::check(|| {
let now: i64 = 1_600_000_000_000_000_000;
{
let _layer_63 = rt::sys::clock::Fixed::provide();

assert!(filter_test_cutoff_is("2h", now, now - 7_200_000_000_000));
// 2020-09-13T12:26:40Z on a UTC clock: a calendar month back is 2020-08-13T12:26:40Z, keeping
// the day of month and the time of day.
match changed_cutoff("1mo", now) {
Some(c) => {
let dt: DateTime = rt::time::utc(Timestamp { ns: c });
assert!(dt.date.year == 2020 && dt.date.month == 8 && dt.date.day == 13);
assert!(dt.time.hour == 12 && dt.time.minute == 26 && dt.time.second == 40);
},
None => { assert!(false); },
}
let span: ChangeSpan = filter_test_span("1mo")?;
match span_cutoff(span, now) {
Some(c) => {
let dt: DateTime = rt::time::utc(Timestamp { ns: c });
assert!(dt.date.month == 8 && dt.date.day == 13);
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
}
});
}

#[test]
fn changed_ok_keeps_fd_s_strict_edges_newer_than_within_older_than_before() {
rt::testing::check(|| {
let w: ChangedWindow = ChangedWindow { within: Some(5), before: Some(10) };
assert!(changed_ok(6, w));
assert!(!changed_ok(5, w));
assert!(changed_ok(9, w));
assert!(!changed_ok(10, w));
let only_after: ChangedWindow = ChangedWindow { within: Some(5), before: None };
assert!(changed_ok(5, only_after) == false);
let open: ChangedWindow = ChangedWindow { within: None, before: None };
assert!(changed_ok(0, open));
Ok(())
});
}

#[test]
fn resolve_changed_fills_both_cutoffs_in_place_and_reports_the_first_bad_spec() {
rt::testing::check(|| {
let mut opts: Options = parse(&vec![Str::lit("--changed-within"), Str::lit("1h"), Str::lit("--changed-before"), Str::lit("2h")])?;
let now: i64 = 1_600_000_000_000_000_000;
{
let _layer_64 = rt::sys::clock::Fixed::provide();

let bad: Option<Str> = resolve_changed(&mut opts, now);
assert!(matches!(bad, None));
assert!(matches!(opts.changed_within, Some(_)));
assert!(matches!(opts.changed_before, Some(_)));
match (opts.changed_within, opts.changed_before) {
(Some(within), Some(before)) => { assert!(within > before); },
_ => { assert!(false); },
}
let mut bad_opts: Options = parse(&vec![Str::lit("--changed-within"), Str::lit("nope")])?;
match resolve_changed(&mut bad_opts, now) {
Some(spec) => { { assert_eq!(&*spec, "nope"); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
}
});
}

#[test]
fn changed_within_changed_before_filter_a_fresh_tree_exactly_as_fd_does() {
rt::testing::check(|| {
{
let _layer_67 = rt::sys::SystemFs::provide();
let _layer_68 = rt::sys::env::Test::provide();
let _layer_69 = rt::sys::stdio::Null::provide();
let _layer_70 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_65 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w2_time")?
};
let end_66__ = 'defer_66: {
match rt::sys::fs::write(&rt::path::join(&root, "fresh.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/inner.txt"), &bytes("y")) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
assert!(same(&(match filter_test_search(&mut vec![Str::lit("--changed-within"), Str::lit("1h"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) }), &vec![Str::lit("fresh.txt"), Str::lit("sub/inner.txt")]));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("--changed-before"), Str::lit("1h"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) }), &Vec::new()));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("--changed-within"), Str::lit("2000-01-01"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) }), &vec![Str::lit("fresh.txt"), Str::lit("sub/inner.txt")]));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("--changed-before"), Str::lit("2000-01-01"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) }), &Vec::new()));
// Directories carry a modification time too, and `fd` filters them by it.
assert!(same(&(match filter_test_search(&mut vec![Str::lit("--changed-within"), Str::lit("1h"), Str::lit("-t"), Str::lit("d")], "", &root) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) }), &vec![Str::lit("sub/")]));
assert!(same(&(match filter_test_par_search(&mut vec![Str::lit("--changed-within"), Str::lit("1h"), Str::lit("-t"), Str::lit("f"), Str::lit("-j"), Str::lit("4")], "", &root) { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) }), &vec![Str::lit("fresh.txt"), Str::lit("sub/inner.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_66__
}
});
}

#[test]
fn p_matches_the_absolute_path_exactly_as_fd_10_5_2_does() {
rt::testing::check(|| {
{
let _layer_73 = rt::sys::SystemFs::provide();
let _layer_74 = rt::sys::SystemProcess::provide();
let _layer_75 = rt::sys::env::Test::provide();
let _layer_76 = rt::sys::stdio::Capture::provide();
let _layer_77 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_71 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fullpath_abs")?
};
let end_72__ = 'defer_72: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "src/nested")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "src/main.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "note.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
// An absolute root is printed absolutely, so its record and its subject agree.
match probe_expect(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-p"), Str::lit("-g"), rt::text(&[&root, &"/*/*.rs"]), root.clone()], &rt::text(&[&root, &"/src/main.rs\n"])) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match probe_expect(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-p"), Str::lit("-g"), rt::text(&[&root, &"/*/*.rs"]), root.clone()], &rt::text(&[&root, &"/src/main.rs\n"])) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
// The default root prints its records relative, while the subject `-p` matches is
// `$PWD/rel`: only a pattern rooted at the current directory reaches it. This is the
// shape `fd 10.5.2` answers (verified live), and the one the printed path cannot fit.
let cwd: Str = match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let (_, plain1, _) = match probe_run(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f")]) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let (_, plain4, _) = match probe_run(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f")]) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
assert!(!plain1.is_empty());
let (rc1, out1, err1) = match probe_run(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::lit("-p"), Str::lit("-F"), rt::text(&[&cwd, &"/"])]) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
assert!(rc1 == 0 && err1 == "" && same(&probe_lines_sorted(&out1), &probe_lines_sorted(&plain1)));
let (rc4, out4, err4) = match probe_run(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::lit("-p"), Str::lit("-F"), rt::text(&[&cwd, &"/"])]) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
assert!(rc4 == 0 && err4 == "" && same(&probe_lines_sorted(&out4), &probe_lines_sorted(&plain4)));
// A relative anchor that only the printed path could hold selects nothing.
match probe_expect(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::lit("-p"), Str::lit("^\\.")], "") { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match probe_expect(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::lit("-p"), Str::lit("^\\.")], "") { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
// The `**` spelling reaches the same file through the absolute prefix.
assert!(same(&(match search(&mut vec![Str::lit("-p"), Str::lit("-g")], "**/src/*.rs", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) }), &vec![Str::lit("src/main.rs")]));
// A leaf search is untouched: `-p` alone changes the reach.
assert!(same(&(match search(&mut vec![Str::lit("-g")], "*.rs", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) }), &vec![Str::lit("src/main.rs")]));
// Rooting the walk at a subdirectory walks from there; every record keeps that root.
// The records are compared as a set: no engine promises a listing order for a directory
// (bfd sorts only the parallel engine's single-worker pass), and the record's own text is
// what this assertion is about.
let sub: Str = rt::path::join(&root, "src");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-p"), Str::lit("-F"), sub.clone(), sub]), 0);
assert!(same(&probe_lines_sorted(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) })), &vec![rt::text(&[&root, &"/src/main.rs"]), rt::text(&[&root, &"/src/nested/"])]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_72__
}
});
}

#[test]
fn a_p_span_maps_onto_a_record_longer_than_its_subject_and_never_colours_the_it_kept() {
rt::testing::check(|| {
// `cwd` is `/`, so `-p`'s subject for `./-dash` is `/-dash` (6 bytes) while the record keeps
// the `./` a dash guard prints (7 bytes). Subtracting the two lengths panics on `u64`; the
// shared tail past `./` is what the span shifts by instead.
let kept: &[u8] = b"./-dash";
let matched: Span = span_in_printed(Span { lo: 1, hi: 6 }, 6, kept);
assert!(matched.lo == 2 && matched.hi == 7);
// The same record under a deeper current directory maps by that same tail.
let deeper: Span = span_in_printed(Span { lo: 10, hi: 15 }, 15, kept);
assert!(deeper.lo == 2 && deeper.hi == 7);
// A match that reached into the current directory's own prefix, which the record does not
// print, colours nothing rather than the `./`.
let crossing: Span = span_in_printed(Span { lo: 0, hi: 3 }, 6, kept);
assert!(crossing.lo == 0 && crossing.hi == 0);
// A record that is the subject itself (`-a`) maps every match onto itself.
let absolute: &[u8] = b"/tmp/x/-dash";
let identity: Span = span_in_printed(Span { lo: 7, hi: 12 }, absolute.len() as u64, absolute);
assert!(identity.lo == 7 && identity.hi == 12);
Ok(())
});
}

#[test]
fn regex_glob_and_p_patterns_match_raw_non_utf_8_names_never_skipping_a_file() {
rt::testing::check(|| {
{
let _layer_82 = rt::sys::SystemFs::provide();
let _layer_83 = rt::sys::SystemProcess::provide();
let _layer_84 = rt::sys::env::Test::provide();
let _layer_85 = rt::sys::stdio::Capture::provide();
let _layer_86 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_78 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_rawpat")?
};
let end_79__ = 'defer_79: {
let t: Str = rt::path::join(&root.clone(), "t");
match rt::sys::fs::make_dir_all(&t.clone()) { Ok(v) => v, Err(e) => break 'defer_79 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&t, "ok.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_79 Err(e.into()) };
let bare: Bytes = mk_raw_path(&t, "", 0xff, ".txt");
let prefixed: Bytes = mk_raw_path(&t, "a", 0xff, ".txt");
if raw_write_file(&bare, b"") && raw_write_file(&prefixed, b"") {
{
// Every pattern kind over the same three-file tree: fd prints all three, so a raw
// 0xff name may never be dropped because a UTF-8 decode failed.
// `-p` matches the absolute path, so a glob needs `**` to cross its separators
// (fd prints nothing for `-p -g '*.txt'`, and bfd agrees).
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("."), t.clone()], vec![Str::lit("^"), t.clone()], vec![Str::lit("-g"), Str::lit("*.txt"), t.clone()], vec![Str::lit("-p"), Str::lit("."), t.clone()], vec![Str::lit("-p"), Str::lit("-g"), Str::lit("**/*.txt"), t.clone()], vec![Str::lit("-g"), Str::lit("*"), t.clone()]];
for args in cases.iter() {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&rt::clone_vec(args)), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 3);
assert_eq!(count_byte_in(&out, 0xff), 2);
}
}
{
let _ = raw_unlink_test(&bare);
let _ = raw_unlink_test(&prefixed);
}
};
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_79__
}
});
}

#[test]
fn base_directory_searches_from_the_named_directory_and_restores_the_caller_s() {
rt::testing::check(|| {
{
let _layer_91 = rt::sys::SystemFs::provide();
let _layer_92 = rt::sys::SystemProcess::provide();
let _layer_93 = rt::sys::env::Test::provide();
let _layer_94 = rt::sys::stdio::Capture::provide();
let _layer_95 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_87 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_base")?
};
let end_88__ = 'defer_88: {
let sub: Str = rt::path::join(&root.clone(), "sub");
match rt::sys::fs::make_dir_all(&sub.clone()) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sub, "one.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "outside.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) };
let cwd_before: Str = {
let _layer_89 = rt::sys::SystemFs::provide();

match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) }
};
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
// No PATH: the search runs in the base directory, and its records are relative to it.
assert_eq!(exec_words(&vec![Str::lit("--base-directory"), sub.clone(), Str::lit("one")]), 0);
let out: Bytes = tape_out();
assert!(holds_bytes(&out, b"one.txt"));
assert!(!holds_bytes(&out, b"sub/"));
// An explicit `.` keeps the `./` fd prints, while the implicit root above prints bare names.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--base-directory"), sub.clone(), Str::new(), Str::lit(".")]), 0);
let dot_out: Bytes = tape_out();
assert!(holds_bytes(&dot_out, b"./one.txt"));
// The caller's own directory is exactly where it was: a run never leaks its chdir.
let cwd_after: Str = {
let _layer_90 = rt::sys::SystemFs::provide();

match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'defer_88 Err(e.into()) }
};
assert_eq!(&*cwd_before, &*cwd_after);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_88__
}
});
}

#[test]
fn and_requires_every_extra_pattern_in_every_matching_mode() {
rt::testing::check(|| {
{
let _layer_98 = rt::sys::SystemFs::provide();
let _layer_99 = rt::sys::SystemProcess::provide();
let _layer_100 = rt::sys::env::Test::provide();
let _layer_101 = rt::sys::stdio::Capture::provide();
let _layer_102 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_96 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_and")?
};
let end_97__ = 'defer_97: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "one.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "two.md"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "two.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--and"), Str::lit("two"), Str::new(), root.clone()]), 0);
let one: Bytes = tape_out();
assert_eq!(line_count_in(&one), 2);
assert!(holds_bytes(&one, b"two.md"));
assert!(holds_bytes(&one, b"two.txt"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--and"), Str::lit("two"), Str::lit("--and"), Str::lit("md"), Str::new(), root.clone()]), 0);
let two: Bytes = tape_out();
assert_eq!(line_count_in(&two), 1);
assert!(holds_bytes(&two, b"two.md"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_97__
}
});
}

#[test]
fn i_folds_unicode_case_so_caf_finds_caf_txt() {
rt::testing::check(|| {
{
let _layer_105 = rt::sys::SystemFs::provide();
let _layer_106 = rt::sys::SystemProcess::provide();
let _layer_107 = rt::sys::env::Test::provide();
let _layer_108 = rt::sys::stdio::Capture::provide();
let _layer_109 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_103 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_fold")?
};
let end_104__ = 'defer_104: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "café.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-i"), Str::lit("CAFÉ"), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, "café.txt".as_bytes()));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_104__
}
});
}

#[test]
fn a_bad_flag_value_and_an_unknown_flag_are_named_in_the_error_line() {
rt::testing::check(|| {
{
let _layer_112 = rt::sys::SystemFs::provide();
let _layer_113 = rt::sys::SystemProcess::provide();
let _layer_114 = rt::sys::env::Test::provide();
let _layer_115 = rt::sys::stdio::Capture::provide();
let _layer_116 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_110 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_badarg")?
};
let end_111__ = {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-S"), Str::lit("10x"), Str::new(), root.clone()]), 2);
let size_err: Bytes = tape_err();
assert!(holds_bytes(&size_err, b"invalid value '10x'"));
assert!(holds_bytes(&size_err, b"--size"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-d"), Str::lit("abc"), Str::new(), root.clone()]), 2);
let depth_err: Bytes = tape_err();
assert!(holds_bytes(&depth_err, b"invalid value 'abc'"));
assert!(holds_bytes(&depth_err, b"--max-depth"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--bogus-flag"), Str::new(), root.clone()]), 2);
let flag_err: Bytes = tape_err();
assert!(holds_bytes(&flag_err, b"unexpected argument"));
assert!(holds_bytes(&flag_err, b"--bogus-flag"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_111__
}
});
}

#[test]
fn p_reads_the_absolute_subject_for_and_when_the_pattern_is_empty() {
rt::testing::check(|| {
{
let _layer_119 = rt::sys::SystemFs::provide();
let _layer_120 = rt::sys::SystemProcess::provide();
let _layer_121 = rt::sys::env::Test::provide();
let _layer_122 = rt::sys::stdio::Capture::provide();
let _layer_123 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_117 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_andabs")?
};
let end_118__ = 'defer_118: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "sub")) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/one.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "top.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
// The root's own name appears in the absolute subject and in no relative path, so only the
// absolute read can match it: an empty primary pattern narrows nothing on its own.
let leaf: Str = rt::path::file_name(&root.clone()).unwrap_or_else(|_| root.clone());
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-p"), Str::lit("-F"), Str::lit("--and"), leaf.clone(), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 3);
assert!(holds_bytes(&out, b"top.txt") && holds_bytes(&out, b"one.txt"));
// A leaf that only the relative path holds still finds it: --and reads one subject.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-p"), Str::lit("-F"), Str::lit("--and"), Str::lit("sub"), Str::new(), root.clone()]), 0);
let sub_out: Bytes = tape_out();
assert_eq!(line_count_in(&sub_out), 2);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_118__
}
});
}

#[test]
fn i_folds_the_kelvin_sign_and_the_long_s_into_a_folded_literal() {
rt::testing::check(|| {
{
let _layer_126 = rt::sys::SystemFs::provide();
let _layer_127 = rt::sys::SystemProcess::provide();
let _layer_128 = rt::sys::env::Test::provide();
let _layer_129 = rt::sys::stdio::Capture::provide();
let _layer_130 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_124 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_widefold")?
};
let end_125__ = 'defer_125: {
// U+212A KELVIN SIGN folds to k, U+017F LATIN SMALL LETTER LONG S folds to s: a needle
// that starts with an ASCII letter must still find them.
match rt::sys::fs::write(&rt::path::join(&root.clone(), "\u{212A}\u{e9}.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "\u{17F}\u{e9}.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_125 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-i"), Str::lit("K\u{e9}"), Str::new(), root.clone()]), 0);
let kelvin: Bytes = tape_out();
assert_eq!(line_count_in(&kelvin), 1);
assert!(holds_bytes(&kelvin, "\u{212A}\u{e9}.txt".as_bytes()));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-i"), Str::lit("s\u{e9}"), Str::new(), root.clone()]), 0);
let long_s: Bytes = tape_out();
assert_eq!(line_count_in(&long_s), 1);
assert!(holds_bytes(&long_s, "\u{17F}\u{e9}.txt".as_bytes()));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_125__
}
});
}

#[test]
fn c_keeps_one_root_per_path_even_when_a_root_s_own_bytes_are_not_utf_8() {
rt::testing::check(|| {
{
let _layer_134 = rt::sys::SystemFs::provide();
let _layer_135 = rt::sys::SystemProcess::provide();
let _layer_136 = rt::sys::env::Test::provide();
let _layer_137 = rt::sys::stdio::Capture::provide();
let _layer_138 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_131 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_croots")?
};
let end_132__ = 'defer_132: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "plain")) { Ok(v) => v, Err(e) => break 'defer_132 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "plain/a.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_132 Err(e.into()) };
let raw_dir: Bytes = mk_raw_path(&root, "raw", 0xff, "");
if raw_mkdir(&raw_dir) {
{
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
// A text PATH beside a PATH whose own bytes are not UTF-8: the root set holds each
// one once, so the text PATH is searched once and its record printed once.
assert_eq!(exec_words(&vec![Str::lit("-C"), root.clone(), Str::lit("-t"), Str::lit("f"), Str::new(), Str::lit("plain")]), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, b"plain/a.txt"));
}
let _ = raw_unlink_test(&raw_dir);
};
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_132__
}
});
}

#[test]
fn a_dangling_s_or_e_refuses_with_exit_2_and_a_named_line() {
rt::testing::check(|| {
{
let _layer_141 = rt::sys::SystemFs::provide();
let _layer_142 = rt::sys::SystemProcess::provide();
let _layer_143 = rt::sys::env::Test::provide();
let _layer_144 = rt::sys::stdio::Capture::provide();
let _layer_145 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_139 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_dangling")?
};
let end_140__ = {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-S")]), 2);
let size_err: Bytes = tape_err();
assert!(holds_bytes(&size_err, b"a value is required for '--size <size>'"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-e")]), 2);
let ext_err: Bytes = tape_err();
assert!(holds_bytes(&ext_err, b"a value is required for '--extension <ext>'"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-e"), Str::lit("-x"), Str::lit("echo"), Str::lit(";"), Str::new(), root.clone()]), 2);
let bundle_err: Bytes = tape_err();
assert!(holds_bytes(&bundle_err, b"a value is required for '--extension <ext>'"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-E"), Str::lit("--size"), Str::lit("1k"), Str::new(), root.clone()]), 2);
let excl_err: Bytes = tape_err();
assert!(holds_bytes(&excl_err, b"a value is required for '--exclude <glob>'"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_140__
}
});
}

#[test]
fn huge_changed_durations_and_timestamps_reject_cleanly_without_trapping() {
rt::testing::check(|| {
let now: i64 = 1_765_400_000_000_000_000;
// Days/weeks/years past i64 nanosecond range must return None instead of trapping in
// std.time.civil_from_days; overflowing or bare @ timestamps must return None instead of
// trapping in date_number or silently becoming epoch 0.
{
let _layer_146 = rt::sys::clock::Fixed::provide();

assert!(matches!(changed_cutoff("999999999999d", now), None));
assert!(matches!(changed_cutoff("9223372036854775807d", now), None));
assert!(matches!(changed_cutoff("999999999999w", now), None));
assert!(matches!(changed_cutoff("999999999999y", now), None));
assert!(matches!(changed_cutoff("@99999999999999999999999", now), None));
assert!(matches!(changed_cutoff("@", now), None));
assert!(changed_cutoff("@0", now) == Some(0));
}
{
let _layer_149 = rt::sys::SystemFs::provide();
let _layer_150 = rt::sys::SystemProcess::provide();
let _layer_151 = rt::sys::env::Test::provide();
let _layer_152 = rt::sys::stdio::Capture::provide();
let _layer_153 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_147 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_changed_ovf")?
};
let end_148__ = 'defer_148: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), Str::lit("999999999999d"), Str::new(), root.clone()]), 1);
let e1: Bytes = tape_err();
assert!(holds_bytes(&e1, b"not a valid date or duration"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-before"), Str::lit("999999999999d"), Str::new(), root.clone()]), 1);
let e2: Bytes = tape_err();
assert!(holds_bytes(&e2, b"not a valid date or duration"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), Str::lit("@99999999999999999999999"), Str::new(), root.clone()]), 1);
let e3: Bytes = tape_err();
assert!(holds_bytes(&e3, b"not a valid date or duration"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_148__
}
});
}

#[test]
fn win_open_path_bytes_normalizes_relative_paths_for_windows_max_path_auto_prefix() {
rt::testing::check(|| {
let cwd: Str = Str::lit("C:\\Users\\dev\\work");
let p1: Bytes = win_open_path_bytes(&cwd, b"lp\\dir1\\dir2");
assert!(&p1 == b"C:\\Users\\dev\\work\\lp\\dir1\\dir2");
let p2: Bytes = win_open_path_bytes(&cwd, b".\\a\\b\\..\\c\\.\\d");
assert!(&p2 == b"C:\\Users\\dev\\work\\a\\c\\d");
let p3: Bytes = win_open_path_bytes(&cwd, b"..\\other\\leaf");
assert!(&p3 == b"C:\\Users\\dev\\other\\leaf");
let p4: Bytes = win_open_path_bytes(&cwd, b"\\sub\\deep");
assert!(&p4 == b"C:\\sub\\deep");
let p5: Bytes = win_open_path_bytes(&cwd, b"C:sub\\file");
assert!(&p5 == b"C:\\Users\\dev\\work\\sub\\file");
let p6: Bytes = win_open_path_bytes(&cwd, b"\\\\?\\C:\\keep\\.\\raw");
assert!(&p6 == b"\\\\?\\C:\\keep\\.\\raw");
let p7: Bytes = win_open_path_bytes(&cwd, b"\\\\srv\\share\\a\\..\\b");
assert!(&p7 == b"\\\\srv\\share\\b");
// A relative path longer than 260 bytes resolves to a dot-free drive-absolute path so
// std.sys.win_encode_wide_path_into automatically prepends \?.
let mut deep: Bytes = Bytes::new();
rt::push_bytes(&mut deep, b"lp");
for _i in 0..16u64 {
rt::push_bytes(&mut deep, b"\\dir_segment_xxxxxxxx");
}
let resolved: Bytes = win_open_path_bytes(&cwd, &deep);
assert!(resolved.len() > 300);
let rstr: Str = bytes_to_str(&resolved)?;
assert!(rstr.starts_with("C:\\Users\\dev\\work\\lp\\dir_segment_xxxxxxxx"));
Ok(())
});
}

#[test]
fn strip_cwd_prefix_with_explicit_path_and_x_with_caps_emit_named_fault_message() {
rt::testing::check(|| {
let msg1: Option<Str> = match 'try_155: {
let _ = match parse(&vec![Str::lit("--strip-cwd-prefix=always"), Str::lit("x"), Str::lit(".")]) { Ok(v) => v, Err(e) => break 'try_155 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text.clone()), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match msg1 {
Some(t) => { assert!(t.contains("--strip-cwd-prefix")); },
None => { assert!(false); },
}
let msg2: Option<Str> = match 'try_156: {
let _ = match parse(&vec![Str::lit("-1"), Str::lit("-x"), Str::lit("echo")]) { Ok(v) => v, Err(e) => break 'try_156 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match msg2 {
Some(t) => { { assert!(t.contains("--exec")); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_duration_no_civil_date_can_name_is_refused_never_trapped_in_the_calendar() {
rt::testing::check(|| {
let now: i64 = 1_700_000_000_000_000_000;
// `fd 10.5.2` answers these with "'X' is not a valid date or duration" and exit 1. A span of
// 999999999999 days is a representable number and an unrepresentable date, so the cutoff is
// refused here instead of being handed to a civil conversion that contracts on it.
{
let _layer_157 = rt::sys::clock::Fixed::provide();

assert!(matches!(changed_cutoff("999999999999d", now), None));
assert!(matches!(changed_cutoff("999999999999w", now), None));
assert!(matches!(changed_cutoff("999999999999mo", now), None));
assert!(matches!(changed_cutoff("999999999999y", now), None));
assert!(matches!(changed_cutoff("999999999999999999999d", now), None));
assert!(matches!(changed_cutoff("@99999999999999999999", now), None));
// The span itself still parses: what is refused is the date it would name.
assert!(matches!(parse_span("999999999999d"), Some(_)));
// fd accepts 10000y (year -7977) and 400y (year 1626), both before an `i64` of nanoseconds
// can hold: the cutoff saturates at that side, so every file is newer than it, as in fd.
assert_eq!(changed_cutoff("10000y", now).unwrap_or(0), i64::MIN);
assert_eq!(changed_cutoff("400y", now).unwrap_or(0), i64::MIN);
// A shift past jiff's own years (-9999..9999) is no duration fd accepts either.
assert!(matches!(changed_cutoff("20000y", now), None));
assert!(matches!(changed_cutoff("999999y", now), None));
// `@<seconds>` past the nanosecond range saturates at the far side rather than refusing.
assert_eq!(changed_cutoff("@99999999999", now).unwrap_or(0), i64::MAX);
// 4,000,000 days is year -8935 (inside jiff's window, so it saturates); 4,500,000 days is
// year -10297, past the window, and is no duration fd accepts either.
assert_eq!(changed_cutoff("4000000d", now).unwrap_or(0), i64::MIN);
assert!(matches!(changed_cutoff("4500000d", now), None));
Ok(())
}
});
}

#[test]
fn unix_cutoffs_accept_a_single_leading_plus_and_reject_malformed_signs_or_overflow() {
rt::testing::check(|| {
{
let _layer_158 = rt::sys::clock::Fixed::provide();

assert!(changed_cutoff("@+1", 0) == Some(1_000_000_000));
assert!(changed_cutoff("@+0", 0) == Some(0));
assert!(changed_cutoff("@+000", 0) == changed_cutoff("@0", 0));
assert!(changed_cutoff("@+1700000000", 0) == changed_cutoff("@1700000000", 0));
assert!(changed_cutoff("  @+42  ", 0) == Some(42_000_000_000));
assert_eq!(changed_cutoff("@+99999999999", 0).unwrap_or(0), i64::MAX);
assert!(matches!(changed_cutoff("@", 0), None));
assert!(matches!(changed_cutoff("@+", 0), None));
assert!(matches!(changed_cutoff("@-", 0), None));
assert!(matches!(changed_cutoff("@++1", 0), None));
assert!(matches!(changed_cutoff("@-1", 0), None));
assert!(matches!(changed_cutoff("@+-1", 0), None));
assert!(matches!(changed_cutoff("@-+1", 0), None));
assert!(matches!(changed_cutoff("@+ 1", 0), None));
assert!(matches!(changed_cutoff("@+1s", 0), None));
assert!(matches!(changed_cutoff("@+1.5", 0), None));
assert!(matches!(changed_cutoff("@+9223372036854775808", 0), None));
assert!(matches!(changed_cutoff("@+99999999999999999999", 0), None));
}
{
let _layer_162 = rt::sys::SystemFs::provide();
let _layer_163 = rt::sys::env::Test::provide();
let _layer_164 = rt::sys::stdio::Capture::provide();
let _layer_165 = rt::sys::clock::Live::provide();
let _layer_166 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_159 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_unix_plus")?
};
let end_160__ = 'defer_160: {
match rt::sys::fs::write(&rt::path::join(&root, "recent.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), Str::lit("@1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
let within_plain: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
assert_eq!(walk_test_lines(&within_plain), 1);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), Str::lit("@+1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }), &*within_plain);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--changed-before"), Str::lit("@+1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }), "");
for &bad in ["@++1", "@+", "@-", "@+-1", "@+99999999999999999999"].iter() {
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), rt::owned(&bad), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }).contains("is not a valid date or duration"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-before"), rt::owned(&bad), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }).contains("is not a valid date or duration"));
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_160__
}
});
}

#[test]
fn fractional_durations_follow_fd_a_time_unit_s_the_last_term_s_exact_to_a_nanosecond() {
rt::testing::check(|| {
let now: i64 = 1_700_000_000_000_000_000;
{
let _layer_167 = rt::sys::clock::Fixed::provide();

assert_eq!(changed_cutoff("1.5h", now).unwrap_or(0), now - 5_400_000_000_000);
assert_eq!(changed_cutoff("0.5s", now).unwrap_or(0), now - 500_000_000);
assert_eq!(changed_cutoff("1.25min", now).unwrap_or(0), now - 75_000_000_000);
assert_eq!(changed_cutoff("1.23456789s", now).unwrap_or(0), now - 1_234_567_890);
assert_eq!(changed_cutoff("2.5ms", now).unwrap_or(0), now - 2_500_000);
// A whole duration beside a fraction-free term keeps parsing as it always did.
assert_eq!(changed_cutoff("1h30m", now).unwrap_or(0), now - 5_400_000_000_000);
// `jiff` (what `fd` reads) refuses a fractional calendar unit, a fraction past the last
// term, a fraction finer than a nanosecond, and a missing digit on either side of the dot.
assert!(matches!(changed_cutoff("1.5d", now), None));
assert!(matches!(changed_cutoff("1.5w", now), None));
assert!(matches!(changed_cutoff("1.5mo", now), None));
assert!(matches!(changed_cutoff("1.5y", now), None));
assert!(matches!(changed_cutoff("1.5h30m", now), None));
assert!(matches!(changed_cutoff("1.2345678901s", now), None));
assert!(matches!(changed_cutoff("0.1ns", now), None));
assert!(matches!(changed_cutoff(".5h", now), None));
assert!(matches!(changed_cutoff("1.h", now), None));
Ok(())
}
});
}

#[test]
fn changed_within_changed_before_with_a_huge_span_exit_1_with_fd_s_words() {
rt::testing::check(|| {
{
let _layer_170 = rt::sys::SystemFs::provide();
let _layer_171 = rt::sys::clock::Live::provide();
let _layer_172 = rt::sys::env::Test::provide();
let _layer_173 = rt::sys::stdio::Capture::provide();
let _layer_174 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_168 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_span")?
};
let end_169__ = 'defer_169: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_169 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), Str::lit("999999999999d"), Str::new(), root.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_169 Err(e.into()) }).contains("'999999999999d' is not a valid date or duration"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-before"), Str::lit("999999999999d"), Str::new(), root.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_169 Err(e.into()) }).contains("'999999999999d' is not a valid date or duration"));
// The fractional form fd accepts searches the tree it names.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--changed-within"), Str::lit("1.5h"), Str::new(), root.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_169 Err(e.into()) }).contains("a.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_169__
}
});
}

#[test]
fn lookaround_is_refused_as_fd_refuses_it_never_quietly_matching_everything() {
rt::testing::check(|| {
// `fd 10.5.2`: "[fd error]: regex parse error ... look-around ... is not supported". This
// dialect can parse `(?!X)`, and as a bare pattern it matched every entry at offset 0.
let leaf_ok: bool = match 'try_175: {
let _ = match Pattern::compile("(?!a)", Kind::Regex, Case::Exact, Reach::Leaf) { Ok(v) => v, Err(e) => break 'try_175 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { from, .. }) => from == 0, };
assert!(leaf_ok);
// The `(?!` bytes are not an assertion when a class or an escape merely spells them: `fd`
// accepts `[(?!]` and `\(?!a`, and a raw byte scan must never refuse those valid regexes.
assert!(pattern_test_regex_ok("[(?!]"));
assert!(pattern_test_regex_ok("\\(?!a"));
// Both lookaround spellings stay refused: `(?!a)` parses as the assertion this dialect
// knows (refused by its recorded fact), and `(?=a)` the parser refuses itself.
assert!(!pattern_test_regex_ok("(?!a)"));
assert!(!pattern_test_regex_ok("(?=a)"));
{
let _layer_178 = rt::sys::SystemFs::provide();
let _layer_179 = rt::sys::clock::Live::provide();
let _layer_180 = rt::sys::env::Test::provide();
let _layer_181 = rt::sys::stdio::Capture::provide();
let _layer_182 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_176 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_look")?
};
let end_177__ = 'defer_177: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "ba.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("(?!a)"), root.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }).contains("lookaround is not supported"));
// `--and` reads the same compilers, so it refuses the same text.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--and"), Str::lit("(?!a)"), Str::lit("a"), root.clone()]), 2);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }).contains("lookaround is not supported"));
// A glob and a fixed string are literal text, where `(?!a)` is just the four bytes it
// spells: the search runs (exit 0) and matches nothing, as fd's `-g`/`-F` do.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-g"), Str::lit("(?!a)"), root.clone()]), 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-F"), Str::lit("(?!a)"), root.clone()]), 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_177__
}
});
}

#[test]
fn i_folds_d_s_w_and_w_d_over_unicode_as_fd_10_5_2_s_regex_crate() {
rt::testing::check(|| {
{
let _layer_186 = rt::sys::SystemFs::provide();
let _layer_187 = rt::sys::SystemProcess::provide();
let _layer_188 = rt::sys::env::Test::provide();
let _layer_189 = rt::sys::stdio::Capture::provide();
let _layer_190 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_183 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_unicode")?
};
let end_184__ = 'defer_184: {
let names: Vec<Str> = vec![Str::lit("café"), Str::lit("CAFÉ"), Str::lit("αβγ"), Str::lit("１２３"), Str::lit("plain"), Str::lit("hello world")];
for i in 0..names.len() as u64 {
match rt::sys::fs::write(&rt::text(&[&root, &"/", &names[i as usize]]), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
}
let nbsp: Str = rt::path::join(&root.clone(), "\u{00a0}");
match rt::sys::fs::write(&nbsp.clone(), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
let cafe: Vec<u8> = bytes("café");
let alpha: Vec<u8> = bytes("αβγ");
let full: Vec<u8> = bytes("１２３");
let nbsp_b: Vec<u8> = bytes("\u{00a0}");
// `\w` and `\d` are Unicode: café/αβγ/１２３ are words, and １２３ is all digits.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("^\\w+$"), Str::new(), root.clone()]), 0);
let w: Bytes = tape_out();
assert!(holds_bytes(&w, &cafe) && holds_bytes(&w, &alpha));
assert!(holds_bytes(&w, &full));
let spaced: Vec<u8> = bytes("hello world");
assert!(!holds_bytes(&w, &spaced));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("^\\d+$"), Str::new(), root.clone()]), 0);
let d: Bytes = tape_out();
assert!(holds_bytes(&d, &full) && !holds_bytes(&d, &cafe));
// `-i` must fold whole negated classes: a Unicode digit is not `\D`, and a Unicode word
// is not `\W`; `\S` excludes the NBSP-only name (Unicode White_Space).
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-i"), Str::lit("\\D"), Str::new(), root.clone()]), 0);
let nd: Bytes = tape_out();
assert!(holds_bytes(&nd, &cafe) && !holds_bytes(&nd, &full));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-i"), Str::lit("\\W"), Str::new(), root.clone()]), 0);
let nw: Bytes = tape_out();
assert!(holds_bytes(&nw, &spaced));
assert!(!holds_bytes(&nw, &cafe) && !holds_bytes(&nw, &alpha));
assert!(!holds_bytes(&nw, &full));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-i"), Str::lit("\\S"), Str::new(), root.clone()]), 0);
let ns: Bytes = tape_out();
let plain_b: Vec<u8> = bytes("plain");
assert!(holds_bytes(&ns, &plain_b) && !holds_bytes(&ns, &nbsp_b));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_184__
}
});
}

#[test]
fn a_malformed_g_glob_fails_with_fd_s_reason_and_exit_1_instead_of_printing_nothing() {
rt::testing::check(|| {
{
let _layer_193 = rt::sys::SystemFs::provide();
let _layer_194 = rt::sys::SystemProcess::provide();
let _layer_195 = rt::sys::env::Test::provide();
let _layer_196 = rt::sys::stdio::Capture::provide();
let _layer_197 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_191 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_glob")?
};
let end_192__ = 'defer_192: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "["), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-g"), Str::lit("["), Str::new(), root.clone()]), 1);
let err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(err.contains("unclosed character class") && err.contains("'['"));
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-g"), Str::lit("[z-a]"), Str::new(), root.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) }).contains("invalid range"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-g"), Str::lit("{"), Str::new(), root.clone()]), 1);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) }).contains("unclosed alternate group"));
// A valid class still runs; `[[]` matches the literal `[` name.
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("-g"), Str::lit("[[]"), Str::new(), root.clone()]), 0);
let got: Bytes = tape_out();
assert!(holds_bytes(&got, b"["));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_192__
}
});
}

#[test]
fn fd_10_5_2_every_added_option_parses_and_its_inverse_follows_argv_order() {
rt::testing::check(|| {
let o: Options = parse(&vec![Str::lit("--search-path"), Str::lit("x"), Str::lit("-t"), Str::lit("f")])?;
assert!(o.roots.len() == 1 && o.roots[0] == "x");
assert!(matches!(parse(&vec![Str::lit("--path-separator"), Str::lit(":"), Str::new()])?.path_separator, Some(_)));
assert!(matches!(parse(&vec![Str::lit("--exact"), Str::lit("foo")])?.kind, Kind::Exact));
assert!(matches!(parse(&vec![Str::lit("--regex"), Str::lit("foo")])?.kind, Kind::Regex));
assert!(matches!(parse(&vec![Str::lit("-g"), Str::lit("--regex"), Str::lit("foo")])?.kind, Kind::Regex));
assert!(matches!(parse(&vec![Str::lit("--regex"), Str::lit("-g"), Str::lit("foo")])?.kind, Kind::Glob));
assert!(matches!(parse(&vec![Str::lit("--format"), Str::lit("{/}"), Str::new()])?.format, Some(_)));
assert_eq!(parse(&vec![Str::lit("--ignore-file"), Str::lit("a.gitignore"), Str::lit("--ignore-file"), Str::lit("b")])?.ignore_files.len() as u64, 2);
assert_eq!(parse(&vec![Str::lit("--ignore-contain"), Str::lit("CACHEDIR.TAG")])?.ignore_contain.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("--batch-size"), Str::lit("2"), Str::lit("-X"), Str::lit("echo")])?.batch_size, 2);
assert!(matches!(parse(&vec![Str::lit("--hyperlink")])?.hyperlink_when, HyperlinkWhen::Auto));
assert!(matches!(parse(&vec![Str::lit("--hyperlink=always")])?.hyperlink_when, HyperlinkWhen::Always));
assert!(matches!(parse(&vec![Str::lit("--hyper=never")])?.hyperlink_when, HyperlinkWhen::Never));
assert!(parse(&vec![Str::lit("--no-hidden"), Str::lit("-H"), Str::new()])?.hidden);
assert!(!parse(&vec![Str::lit("-H"), Str::lit("--no-hidden"), Str::new()])?.hidden);
assert!(!parse(&vec![Str::lit("-a"), Str::lit("--relative-path"), Str::new()])?.absolute);
assert!(parse(&vec![Str::lit("--relative-path"), Str::lit("-a"), Str::new()])?.absolute);
assert!(!parse(&vec![Str::lit("--no-ignore-vcs"), Str::new()])?.ignore_vcs);
assert!(parse(&vec![Str::lit("--no-ignore-vcs"), Str::lit("--ignore-vcs"), Str::new()])?.ignore_vcs);
assert!(!parse(&vec![Str::lit("--no-ignore-parent"), Str::new()])?.ignore_parent);
assert!(parse(&vec![Str::lit("--no-ignore-parent"), Str::lit("--ignore-parent"), Str::new()])?.ignore_parent);
assert!(!parse(&vec![Str::lit("--no-require-git"), Str::new()])?.require_git);
assert!(parse(&vec![Str::lit("--no-require-git"), Str::lit("--require-git"), Str::new()])?.require_git);
assert!(parse(&vec![Str::lit("--show-errors"), Str::new()])?.show_errors);
match &parse(&vec![Str::lit("--newer"), Str::lit("2h")])?.changed_within_spec {
Some(v) => { assert_eq!(AsRef::<str>::as_ref(&v), "2h"); },
None => { assert!(false); },
}
match &parse(&vec![Str::lit("--older"), Str::lit("2h")])?.changed_before_spec {
Some(v) => { assert_eq!(AsRef::<str>::as_ref(&v), "2h"); },
None => { assert!(false); },
}
match &parse(&vec![Str::lit("--change-newer-than"), Str::lit("2020-01-01")])?.changed_within_spec {
Some(v) => { assert_eq!(AsRef::<str>::as_ref(&v), "2020-01-01"); },
None => { assert!(false); },
}
match &parse(&vec![Str::lit("--changed-after"), Str::lit("1d")])?.changed_within_spec {
Some(v) => { assert_eq!(AsRef::<str>::as_ref(&v), "1d"); },
None => { assert!(false); },
}
match &parse(&vec![Str::lit("--change-older-than"), Str::lit("1d")])?.changed_before_spec {
Some(v) => { assert_eq!(AsRef::<str>::as_ref(&v), "1d"); },
None => { assert!(false); },
}
match &parse(&vec![Str::lit("-o"), Str::lit("1000:1000"), Str::new()])?.owner_spec {
Some(v) => { { assert_eq!(AsRef::<str>::as_ref(&v), "1000:1000"); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn fd_10_5_2_contradictory_spellings_are_refused_with_exit_2_and_a_naming_line() {
rt::testing::check(|| {
let bad: Vec<Vec<Str>> = vec![vec![Str::lit("--exact"), Str::lit("-g"), Str::lit("x")], vec![Str::lit("--exact"), Str::lit("-F"), Str::lit("x")], vec![Str::lit("--batch-size"), Str::lit("2"), Str::new()], vec![Str::lit("--search-path"), Str::lit("a"), Str::new(), Str::lit("b")], vec![Str::lit("--strip-cwd-prefix"), Str::lit("--search-path"), Str::lit("a"), Str::new()], vec![Str::lit("-E"), Str::lit("["), Str::new()]];
for i in 0..bad.len() as u64 {
assert!(complains(&rt::clone_vec(&bad[i as usize])));
}
Ok(())
});
}

#[test]
fn fd_10_5_2_e_with_a_malformed_glob_exits_2_with_the_offending_pattern_named() {
rt::testing::check(|| {
{
let _layer_201 = rt::sys::SystemFs::provide();
let _layer_202 = rt::sys::SystemProcess::provide();
let _layer_203 = rt::sys::env::Test::provide();
let _layer_204 = rt::sys::stdio::Capture::provide();
let _layer_205 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_199 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_excl")?
};
let end_200__ = 'defer_200: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let (rc, _out, err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-E"), Str::lit("["), Str::new(), root.clone()]);
assert_eq!(rc, 2);
assert!(holds_bytes(&err, b"error parsing glob '['"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_200__
}
});
}

#[test]
fn fd_10_5_2_exact_matches_the_whole_name_f_a_substring_regex_undoes_g() {
rt::testing::check(|| {
{
let _layer_209 = rt::sys::SystemFs::provide();
let _layer_210 = rt::sys::SystemProcess::provide();
let _layer_211 = rt::sys::env::Test::provide();
let _layer_212 = rt::sys::stdio::Capture::provide();
let _layer_213 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_206 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_exact")?
};
let end_207__ = 'defer_207: {
for &n in ["foo", "foobar", "foo.txt"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, n), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_207 Err(e.into()) };
}
let (_rc, exact, _e): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--exact"), Str::lit("foo")]);
assert_eq!(line_count_in(&exact), 1);
assert!(holds_bytes(&exact, b"foo"));
let (_rc2, fixed, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-F"), Str::lit("foo")]);
assert_eq!(line_count_in(&fixed), 3);
let (_rc3, re, _e3): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-g"), Str::lit("--regex"), Str::lit("fo+bar")]);
assert_eq!(line_count_in(&re), 1);
assert!(holds_bytes(&re, b"foobar"));
let (_rc4, glob, _e4): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--regex"), Str::lit("-g"), Str::lit("fo+bar")]);
assert_eq!(line_count_in(&glob), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_207__
}
});
}

#[test]
fn fd_10_5_2_and_requires_every_extra_pattern() {
rt::testing::check(|| {
{
let _layer_217 = rt::sys::SystemFs::provide();
let _layer_218 = rt::sys::SystemProcess::provide();
let _layer_219 = rt::sys::env::Test::provide();
let _layer_220 = rt::sys::stdio::Capture::provide();
let _layer_221 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_214 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_and")?
};
let end_215__ = 'defer_215: {
for &n in ["a", "b", "ab", "ac"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, n), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
}
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--and"), Str::lit("b"), Str::lit("a")]);
assert_eq!(rc, 0);
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, b"ab"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_215__
}
});
}

#[test]
fn fd_10_5_2_changed_date_aliases_filter_exactly_like_the_flags_they_name() {
rt::testing::check(|| {
{
let _layer_224 = rt::sys::SystemFs::provide();
let _layer_225 = rt::sys::SystemProcess::provide();
let _layer_226 = rt::sys::env::Test::provide();
let _layer_227 = rt::sys::stdio::Capture::provide();
let _layer_228 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_222 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_dates")?
};
let end_223__ = 'defer_223: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "fresh.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_223 Err(e.into()) };
let (rc, newer, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--newer"), Str::lit("1h"), Str::new()]);
assert_eq!(rc, 0);
assert!(holds_bytes(&newer, b"fresh.txt"));
let (_rc2, older, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--older"), Str::lit("1h"), Str::new()]);
assert_eq!(line_count_in(&older), 0);
let (_rc3, after, _e3): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--changed-after"), Str::lit("1h"), Str::new()]);
assert!(holds_bytes(&after, b"fresh.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_223__
}
});
}

#[test]
fn fd_10_5_2_regex_keeps_and_on_the_regex_engine() {
rt::testing::check(|| {
assert!(matches!(parse(&vec![Str::lit("-g"), Str::lit("--regex"), Str::lit("--and"), Str::lit("b+"), Str::lit("a")])?.and_kind, Kind::Regex));
{
let _layer_231 = rt::sys::SystemFs::provide();
let _layer_232 = rt::sys::SystemProcess::provide();
let _layer_233 = rt::sys::env::Test::provide();
let _layer_234 = rt::sys::stdio::Capture::provide();
let _layer_235 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_229 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_andrx")?
};
let end_230__ = 'defer_230: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "ab"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "aq"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-g"), Str::lit("--regex"), Str::lit("--and"), Str::lit("b+"), Str::lit("a")]);
assert_eq!(rc, 0);
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, b"ab"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_230__
}
});
}

pub(crate) fn raw_words_of(words: &[Str]) -> Vec<Bytes> {
let mut out: Vec<Bytes> = Vec::new();
for w in words.iter() {
out.push(bytes_from_slice(w.as_bytes()));
}
out
}

#[test]
fn fast_paired_literal_matcher_and_push_mapped_colored_agree_with_exact_spans() {
rt::testing::check(|| {
let needles: Vec<Str> = vec![Str::lit("x"), Str::lit("aa"), Str::lit(".h"), Str::lit("abc"), Str::lit("test"), Str::lit("hello"), Str::lit("12345678"), Str::lit("123456789"), Str::lit("CMakeLists.txt")];
let hays: Vec<Str> = vec![Str::new(), Str::lit("x"), Str::lit("a"), Str::lit("aa"), Str::lit("baa"), Str::lit("foo.h"), Str::lit("foo.c"), Str::lit("mod_test_1.c"), Str::lit("12345678"), Str::lit("0123456789z"), Str::lit("CMakeLists.txt"), Str::lit("prefix_CMakeLists.txt_suffix"), Str::lit("abc"), Str::lit("zabc"), Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaCMakeLists.txt"), Str::lit("0123456789012345678901234567890123456789012345678901234567890123456789_test_end.h")];
for nd in needles.iter() {
let p_ex: Pattern = Pattern::compile(nd, Kind::Literal, Case::Exact, Reach::Leaf)?;
let p_fo: Pattern = Pattern::compile(nd, Kind::Literal, Case::Folded, Reach::Leaf)?;
for hy in hays.iter() {
let want_pos: u64 = rt::bytes::find(hy.as_bytes(), 0, hy.len() as u64, nd.as_bytes());
let want_hit: bool = want_pos < hy.len() as u64;
assert!(p_ex.matches_leaf(hy.as_bytes()) == want_hit);
match p_ex.span_one_bytes(hy.as_bytes()) {
Some(sp) => { assert!(want_hit && sp.lo == want_pos && sp.hi == want_pos + nd.len() as u64); },
None => { assert!(!want_hit); },
}
if want_hit {
assert!(p_fo.matches_leaf(hy.as_bytes()));
}
}
}
let p_case: Pattern = Pattern::compile("TeSt", Kind::Literal, Case::Folded, Reach::Leaf)?;
assert!(p_case.matches_leaf(b"mod_test_1.c"));
assert!(p_case.matches_leaf(b"MOD_TEST_1.C"));
assert!(!p_case.matches_leaf(b"mod_tes_1.c"));
let mut dst: Bytes = Bytes::new();
push_mapped_colored(&mut dst, b"hello", false, b"", 0, 0, false);
assert!(&dst == b"hello");
dst.clear();
push_mapped_colored(&mut dst, b"hello", false, b"", 1, 4, true);
assert!(&dst == b"h\x1b[1;32mell\x1b[0mo");
dst.clear();
push_mapped_colored(&mut dst, b"hello", false, b"", 0, 5, true);
assert!(&dst == b"\x1b[1;32mhello\x1b[0m");
dst.clear();
push_mapped_colored(&mut dst, b"hello", false, b"", 2, 9, true);
assert!(&dst == b"he\x1b[1;32mllo\x1b[0m");
Ok(())
});
}

#[test]
fn raw_argv_preserves_short_bundles_attached_values_and_literal_words_after() {
rt::testing::check(|| {
let basic = parse_raw(&raw_words_of(&[Str::lit("-j"), Str::lit("8"), Str::lit("-HI"), Str::lit("-t"), Str::lit("f"), Str::lit("-0sF"), Str::new(), Str::lit("src")]))?;
assert!(basic.threads == 8 && basic.hidden && basic.no_ignore && basic.print0);
assert!(basic.wants.len() == 1 && matches!(basic.wants[0], Want::File));
assert!(matches!(basic.kind, Kind::Literal) && matches!(basic.case, Case::Exact));
assert!(basic.pattern == "" && basic.roots_given && basic.roots[0] == "src");
let glob = parse_raw(&raw_words_of(&[Str::lit("-j08"), Str::lit("-tf"), Str::lit("-d2"), Str::lit("-e.rs"), Str::lit("-ig"), Str::lit("*.rs"), Str::lit("a"), Str::lit("b")]))?;
assert!(glob.threads == 8 && glob.max_depth == Some(2));
assert!(glob.exts.len() == 1 && glob.exts[0] == "rs");
assert!(matches!(glob.case, Case::Folded) && matches!(glob.kind, Kind::Glob));
assert!(glob.roots.len() == 2 && glob.roots[0] == "a" && glob.roots[1] == "b");
let flags = parse_raw(&raw_words_of(&[Str::lit("-usiFgpLaq1"), Str::lit("--"), Str::lit("-H"), Str::lit("-I")]))?;
assert!(flags.hidden && flags.no_ignore && flags.follow && flags.absolute);
assert!(flags.quiet && flags.max_results == 1 && matches!(flags.reach, Reach::Path));
assert!(matches!(flags.kind, Kind::Glob) && matches!(flags.case, Case::Folded));
assert!(flags.pattern == "-H" && flags.roots[0] == "-I");
Ok(())
});
}

#[test]
fn root_pre_open_matches_stat_stderr_on_file_file_and_file_sub() {
rt::testing::check(|| {
{
let _layer_242 = rt::sys::SystemFs::provide();
let _layer_243 = rt::sys::SystemProcess::provide();
let _layer_244 = rt::sys::env::Test::provide();
let _layer_245 = rt::sys::stdio::Capture::provide();
let _layer_246 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_239 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_root_enotdir")?
};
let end_240__ = 'defer_240: {
let file: Str = rt::path::join(&root.clone(), "plain.txt");
match rt::sys::fs::write(&file.clone(), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_240 Err(e.into()) };
let paths: Vec<Str> = vec![file.clone(), rt::text(&[&file, &"/"]), rt::text(&[&file, &"/sub"])];
for p in paths.iter() {
let (rc_open, out_open, err_open): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-HI"), Str::new(), rt::owned(&p)]);
let (rc_stat, out_stat, err_stat): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-HI"), Str::lit("-d"), Str::lit("0"), Str::new(), rt::owned(&p)]);
assert!(rc_open == 1 && rc_stat == 1);
assert!(out_open.is_empty() && out_stat.is_empty());
assert!(&err_open == &err_stat);
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_240__
}
});
}

pub(crate) fn is_cli_flag_byte(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'-'
}

#[test]
fn raw_argv_scanner_derives_every_long_and_short_option_arity_from_cli() {
rt::testing::check(|| {
let spec: heme_cli::Spec = cli_spec();
let mut long_vals: u64 = 0;
let mut long_flags: u64 = 0;
// Pin every non-positional Cli field's canonical long name and USAGE coverage.
for i in 0..spec.args.len() as u64 {
let f = &spec.args[i as usize].field;
if f == "pattern" || f == "roots" {
continue;
}
let long_name: Str = if f == "want_type" {
Str::lit("type")
} else {
heme_cli::kebab_name(f)
};
let tok: Str = rt::text(&[&"--", &long_name]);
let takes: bool = heme_cli::next_value_words_bytes(&spec, tok.as_bytes()) > 0;
assert!(long_takes_value(&spec, tok.as_bytes()) == takes);
if tok != "--one-result" {
assert!(USAGE.contains(&*tok));
}
if takes && tok != "--hyperlink" {
long_vals += 1;
let line: RawLine = scan_argv(&spec, &raw_words_of(&[tok.clone(), Str::lit("VAL"), Str::lit("PAT")]))?;
assert!(matches!(line.fault, LineFault::None) && line.pat.text == "PAT");
} else if !takes {
long_flags += 1;
let line: RawLine = scan_argv(&spec, &raw_words_of(&[tok.clone(), Str::lit("PAT")]))?;
assert!(matches!(line.fault, LineFault::None) && line.pat.text == "PAT");
}
}
assert!(long_vals >= 20 && long_flags >= 20);
// Also pin every long spelling emitted by Cli's derived help (including aliases).
let rendered: Str = heme_cli::help(&spec, heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long);
let rb = rendered.as_bytes();
let mut k: u64 = 0;
let mut alias_vals: u64 = 0;
while k + 2 < rb.len() as u64 {
let boundary: bool = k == 0 || rb[(k - 1) as usize] == b' ' || rb[(k - 1) as usize] == b'\n';
if boundary && rb[k as usize] == b'-' && rb[(k + 1) as usize] == b'-' && is_cli_flag_byte(rb[(k + 2) as usize]) {
let mut end: u64 = k + 2;
while end < rb.len() as u64 && is_cli_flag_byte(rb[end as usize]) {
end += 1;
}
let tok = &rb[k as usize..end as usize];
let takes: bool = heme_cli::next_value_words_bytes(&spec, tok) > 0;
assert!(long_takes_value(&spec, tok) == takes);
if takes && !(tok == b"--hyperlink") && !(tok == b"--hyper") {
alias_vals += 1;
}
k = end;
} else {
k += 1;
}
}
assert!(alias_vals >= long_vals);
// Aliases that take values are consumed without mistaking the value for the pattern.
for &al in ["--change-newer-than", "--newer", "--changed-after", "--change-older-than", "--older"].iter() {
assert!(long_takes_value(&spec, al.as_bytes()));
let line: RawLine = scan_argv(&spec, &raw_words_of(&[rt::owned(&al), Str::lit("1h"), Str::lit("PAT")]))?;
assert_eq!(&*line.pat.text, "PAT");
}
// Every ASCII short option's arity matches Cli.
let mut short_vals: u64 = 0;
for code in 33u64..127 {
let ch: u8 = code as u8;
let bare: [u8; 2] = [b'-', ch];
let takes: bool = heme_cli::next_value_words_bytes(&spec, &bare) > 0;
assert!(short_takes_value(&spec, ch) == takes);
let (exp, _ext_off) = short_bundle_expect(&spec, &bare);
if takes {
short_vals += 1;
assert!(!matches!(exp, ExpectVal::None));
let bundled: [u8; 3] = [b'-', b'H', ch];
assert!(!matches!(short_bundle_expect(&spec, &bundled).0, ExpectVal::None));
let inline_val: [u8; 3] = [b'-', ch, b'v'];
assert!(matches!(short_bundle_expect(&spec, &inline_val).0, ExpectVal::None));
} else {
assert!(matches!(exp, ExpectVal::None));
}
}
assert_eq!(short_vals, 8);
// Inline-only / leading-dash-tolerant flags keep their scanner rules.
assert_eq!(&*scan_argv(&spec, &raw_words_of(&[Str::lit("--hyperlink"), Str::lit("PAT")]))?.pat.text, "PAT");
assert_eq!(&*scan_argv(&spec, &raw_words_of(&[Str::lit("--hyperlink=always"), Str::lit("PAT")]))?.pat.text, "PAT");
assert_eq!(&*scan_argv(&spec, &raw_words_of(&[Str::lit("--strip-cwd-prefix"), Str::lit("PAT")]))?.pat.text, "PAT");
assert_eq!(&*scan_argv(&spec, &raw_words_of(&[Str::lit("--format"), Str::lit("-{/}"), Str::lit("PAT")]))?.pat.text, "PAT");
assert_eq!(&*scan_argv(&spec, &raw_words_of(&[Str::lit("--size"), Str::lit("-1k"), Str::lit("PAT")]))?.pat.text, "PAT");
// Non-UTF-8 short bundles classify `-E` as Malformed and stop at value-taking `-C`/`-o`
// so a trailing `E` inside their inline value never misclassifies them as `-E`.
let mut bad_e: Bytes = bytes_from_slice(b"-HE");
rt::push_byte(&mut bad_e, 0xff);
assert!(matches!(scan_argv(&spec, &vec![bad_e])?.fault, LineFault::Malformed));
let mut bad_c: Bytes = bytes_from_slice(b"-CE");
rt::push_byte(&mut bad_c, 0xff);
assert!(matches!(scan_argv(&spec, &vec![bad_c])?.fault, LineFault::Usage));
let mut bad_o: Bytes = bytes_from_slice(b"-oE");
rt::push_byte(&mut bad_o, 0xff);
assert!(matches!(scan_argv(&spec, &vec![bad_o])?.fault, LineFault::Usage));
Ok(())
});
}

#[test]
fn prune_rejects_size_and_exact_depth_while_permitting_type_and_independent_depth_bounds() {
rt::testing::check(|| {
assert!(complains(&vec![Str::lit("--prune"), Str::lit("--size"), Str::lit("+1b")]));
assert!(complains(&vec![Str::lit("--size"), Str::lit("+1b"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("--size=+1b")]));
assert!(complains(&vec![Str::lit("--size=+1b"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("-S"), Str::lit("+1b")]));
assert!(complains(&vec![Str::lit("-S"), Str::lit("+1b"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("-S+1b")]));
assert!(complains(&vec![Str::lit("-S+1b"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("-S"), Str::lit("+1b"), Str::lit("-S"), Str::lit("-10k")]));
assert!(complains(&vec![Str::lit("--prune=true"), Str::lit("--size"), Str::lit("+1b")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("--exact-depth"), Str::lit("1")]));
assert!(complains(&vec![Str::lit("--exact-depth"), Str::lit("1"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("--exact-depth"), Str::lit("2")]));
assert!(complains(&vec![Str::lit("--exact-depth"), Str::lit("2"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune"), Str::lit("--exact-depth=0")]));
assert!(complains(&vec![Str::lit("--exact-depth=0"), Str::lit("--prune")]));
assert!(complains(&vec![Str::lit("--prune=true"), Str::lit("--exact-depth"), Str::lit("1")]));
let size_msg: Option<Str> = match 'try_252: {
let _ = match parse(&vec![Str::lit("--prune"), Str::lit("-S"), Str::lit("+1b")]) { Ok(v) => v, Err(e) => break 'try_252 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text.clone()), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match size_msg {
Some(t) => { assert_eq!(&*t, "the argument '--prune' cannot be used with '--size'"); },
None => { assert!(false); },
}
let size_rev_msg: Option<Str> = match 'try_253: {
let _ = match parse(&vec![Str::lit("-S+1b"), Str::lit("--prune")]) { Ok(v) => v, Err(e) => break 'try_253 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text.clone()), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match size_rev_msg {
Some(t) => { assert_eq!(&*t, "the argument '--prune' cannot be used with '--size'"); },
None => { assert!(false); },
}
let depth_msg: Option<Str> = match 'try_254: {
let _ = match parse(&vec![Str::lit("--prune"), Str::lit("--exact-depth"), Str::lit("1")]) { Ok(v) => v, Err(e) => break 'try_254 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text.clone()), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match depth_msg {
Some(t) => { assert_eq!(&*t, "the argument '--prune' cannot be used with '--exact-depth'"); },
None => { assert!(false); },
}
let depth_rev_msg: Option<Str> = match 'try_255: {
let _ = match parse(&vec![Str::lit("--exact-depth=0"), Str::lit("--prune")]) { Ok(v) => v, Err(e) => break 'try_255 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Fault::Message(text)) => Some(text), Err(Fault::Usage | Fault::Help | Fault::Version | Fault::NeedsFullPath) => None, };
match depth_rev_msg {
Some(t) => { assert_eq!(&*t, "the argument '--prune' cannot be used with '--exact-depth'"); },
None => { assert!(false); },
}
let with_type: Options = parse(&vec![Str::lit("--prune"), Str::lit("-t"), Str::lit("d")])?;
assert!(with_type.prune && with_type.wants.len() == 1);
let with_short_d: Options = parse(&vec![Str::lit("--prune"), Str::lit("-d"), Str::lit("2")])?;
assert!(with_short_d.prune && filter_test_opt_is(with_short_d.max_depth, 2));
let with_max: Options = parse(&vec![Str::lit("--prune"), Str::lit("--max-depth"), Str::lit("2")])?;
assert!(with_max.prune && filter_test_opt_is(with_max.max_depth, 2));
let with_min: Options = parse(&vec![Str::lit("--min-depth"), Str::lit("1"), Str::lit("--prune")])?;
assert!(with_min.prune && with_min.min_depth == 1);
let with_both: Options = parse(&vec![Str::lit("--prune"), Str::lit("--min-depth"), Str::lit("1"), Str::lit("--max-depth"), Str::lit("1")])?;
assert!(with_both.prune && with_both.min_depth == 1 && filter_test_opt_is(with_both.max_depth, 1));
let unpruned_size: Options = parse(&vec![Str::lit("--prune=false"), Str::lit("--size"), Str::lit("+1b")])?;
assert!(!unpruned_size.prune && unpruned_size.sizes.len() == 1);
let unpruned_depth: Options = parse(&vec![Str::lit("--prune=false"), Str::lit("--exact-depth"), Str::lit("1")])?;
assert!(!unpruned_depth.prune && unpruned_depth.min_depth == 1);
{
let _layer_258 = rt::sys::SystemFs::provide();
let _layer_259 = rt::sys::env::Test::provide();
let _layer_260 = rt::sys::stdio::Capture::provide();
let _layer_261 = rt::sys::clock::Live::provide();
let _layer_262 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_256 = rt::sys::SystemEnv::provide();

fresh("bfd_prune_conflicts")?
};
let end_257__ = 'defer_257: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/b")) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a/file"), &bytes("abc")) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a/b/deep"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--prune"), Str::lit("-S"), Str::lit("+1b"), Str::lit("."), root.clone()]), 2);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }).contains("the argument '--prune' cannot be used with '--size'"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--size=+1b"), Str::lit("--prune"), Str::lit("."), root.clone()]), 2);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }).contains("the argument '--prune' cannot be used with '--size'"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--prune"), Str::lit("--exact-depth"), Str::lit("2"), Str::lit("."), root.clone()]), 2);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }).contains("the argument '--prune' cannot be used with '--exact-depth'"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--exact-depth=1"), Str::lit("--prune"), Str::lit("."), root.clone()]), 2);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }).contains("the argument '--prune' cannot be used with '--exact-depth'"));
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--prune"), Str::lit("-t"), Str::lit("d"), Str::lit("."), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert_eq!(walk_test_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) })), 1);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--prune"), Str::lit("--max-depth"), Str::lit("2"), Str::lit("."), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert_eq!(walk_test_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) })), 1);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--prune"), Str::lit("--min-depth"), Str::lit("1"), Str::lit("--max-depth"), Str::lit("1"), Str::lit("."), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) }), "");
assert_eq!(walk_test_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_257 Err(e.into()) })), 1);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_257__
}
});
}
