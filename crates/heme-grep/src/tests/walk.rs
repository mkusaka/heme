//! `apps/bgrep/walk_tests.blood`.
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
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

#[test]
fn colour_writes_ripgrep_s_escapes_around_the_path_line_number_and_match() {
rt::testing::check(|| {
let data: Vec<u8> = text("x\nfoo foo\n");
let needle: Vec<u8> = text("foo");
let got: Scan = lit_scan(&data, &needle, false);
let mut out: Bytes = Bytes::with_capacity(256);
render_human(&mut out, b"a.txt", &data, &got, 1, 0, b":", t_fmt(true, true, true), &None, &t_empty_engine());
assert_eq!(&*bytes_to_str(&out)?, "\x1b[0m\x1b[35ma.txt\x1b[0m:\x1b[0m\x1b[32m2\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m \x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\n");
Ok(())
});
}

#[test]
fn the_walk_reads_gitignore_git_info_exclude_and_ignore_with_ignore_winning() {
rt::testing::check(|| {
{
let _layer_1 = rt::tasks::deterministic();
let _layer_2 = rt::sys::SystemFs::provide();
let _layer_3 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_walk")?;
rt::os::mkdir_all(&rt::path::join(&root, "src"))?;
rt::os::mkdir_all(&rt::path::join(&root, "build"))?;
rt::os::mkdir_all(&rt::path::join(&root, ".hid"))?;
rt::os::mkdir_all(&rt::path::join(&root, ".git/info"))?;
rt::sys::write_text(&rt::path::join(&root, "a.log"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "keep.log"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "excluded.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "any.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "build/x.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "src/c.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "src/d.log"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "src/keep.log"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, ".hid/h.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, ".gitignore"), "*.log\n!keep.log\nbuild/\nsrc/c.txt\n")?;
rt::sys::write_text(&rt::path::join(&root, ".git/info/exclude"), "excluded.txt\n")?;
rt::sys::write_text(&rt::path::join(&root, ".ignore"), "any.txt\n!src/c.txt\n")?;
let mut out: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &Options::new(), heme_walk::GitIgnorePolicy::ForceRepo, &mut out), None));
assert_eq!(out.len() as u64, 3);
assert!(out[0].ends_with(&*t_host_path("/keep.log")));
assert!(out[1].ends_with(&*t_host_path("/src/c.txt")));
assert!(out[2].ends_with(&*t_host_path("/src/keep.log")));
let mut plain: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &Options::new(), heme_walk::GitIgnorePolicy::Never, &mut plain), None));
assert_eq!(plain.len() as u64, 7);
let g: heme_walk::Glob = heme_walk::Glob::parse("!**/skip.me");
assert!(g.matches("a/skip.me", heme_walk::EntryKind::File));
assert!(!g.matches("a/skip.me.not", heme_walk::EntryKind::File));
let only: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("*.txt"), heme_walk::Glob::parse("!no.txt")];
assert!(heme_walk::allowed(&only, "a.txt", heme_walk::EntryKind::File));
assert!(!heme_walk::allowed(&only, "a.md", heme_walk::EntryKind::File));
assert!(!heme_walk::allowed(&only, "no.txt", heme_walk::EntryKind::File));
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn metacharacter_free_patterns_stay_on_the_literal_simd_path() {
rt::testing::check(|| {
assert!(!needs_regex("fn main"));
assert!(!needs_regex("hello world"));
assert!(needs_regex("fn [a-z_]+\\("));
assert!(needs_regex("struct|enum"));
assert!(needs_regex("a.b"));
assert!(needs_regex("^fn "));
let fn_hints: Vec<Str> = literal_hints("fn [a-z_]+\\(")?;
assert!(fn_hints.len() == 1 && fn_hints[0] == "fn ");
let anchor_hints: Vec<Str> = literal_hints("^fn ")?;
assert!(anchor_hints.len() == 1 && anchor_hints[0] == "fn ");
let alt_hints: Vec<Str> = literal_hints("struct|enum")?;
assert!(alt_hints.len() == 2 && alt_hints[0] == "struct" && alt_hints[1] == "enum");
let grp_hints: Vec<Str> = literal_hints("(foo|bar)")?;
assert!(grp_hints.len() == 2 && grp_hints[0] == "foo" && grp_hints[1] == "bar");
assert_eq!(literal_hints("(foo|bar)?")?.len() as u64, 0);
Ok(())
});
}

#[test]
fn a_streamed_file_prints_exactly_what_the_whole_buffer_path_prints() {
rt::testing::check(|| {
{
let _layer_5 = rt::tasks::deterministic();
let _layer_6 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_huge")?;
let path: Str = rt::path::join(&root, "big.log");
let needle_line: Vec<u8> = text("needle here\n");
let filler_line: Vec<u8> = text("lorem ipsum dolor sit amet consectetur\n");
let mut body: Vec<u8> = Vec::with_capacity(5400000);
let mut i: u64 = 0;
while body.len() < 5300000 {
if i % 1000 == 0 {
body.extend_from_slice(&needle_line);
} else {
body.extend_from_slice(&filler_line);
}
i = i + 1;
}
rt::sys::fs::write(&path, &body)?;
let data: Vec<u8> = rt::sys::fs::read(&path)?;
assert!(data.len() > 4194304);
let mut opts: Options = Options::new();
opts.query = Str::lit("needle");
opts.fixed = true;
let e: Engine = Engine::new(&opts)?;
let mut scratch: Bytes = Bytes::with_capacity(65536);
let mut sink: Bytes = Bytes::with_capacity(65536);
let mut ctx: Ctx = Ctx::new(0, 0);
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer)?;
let streamed: Str = bytes_to_str(&sink)?;
let none: Option<u64> = None;
let found: Scan = scan_whole(&data, &opts, &e, none, false)?;
let mut want: Bytes = Bytes::with_capacity(65536);
render_human(&mut want, path.as_bytes(), &data, &found, 1, 0, b":", t_fmt(false, true, true), &None, &t_empty_engine());
assert_eq!(&*streamed, &*bytes_to_str(&want)?);
assert_eq!(hit.matched_lines, found.lines.len() as u64);
assert_eq!(hit.searched, data.len() as u64);
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn a_gitignore_glob_matches_a_prefix_at_any_depth() {
rt::testing::check(|| {
assert!(heme_walk::glob_at("**/*.log", 0, "x.log", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**/*.log", 0, "a/x.log", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**/*.log", 0, "a/b/x.log", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**/*.log", 0, "a/b/c/x.log", 0, heme_walk::CaseMode::Sensitive));
assert!(!heme_walk::glob_at("**/*.log", 0, "x.log/y", 0, heme_walk::CaseMode::Sensitive));
assert!(!heme_walk::glob_at("**/*.log", 0, "a/b/x.log.keep", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**/foo", 0, "foo", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**/foo", 0, "a/foo", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**/foo", 0, "a/b/foo", 0, heme_walk::CaseMode::Sensitive));
assert!(!heme_walk::glob_at("**/foo", 0, "a/xfoo", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("a/**/b", 0, "a/b", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("a/**/b", 0, "a/x/b", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("a/**/b", 0, "a/x/y/b", 0, heme_walk::CaseMode::Sensitive));
assert!(!heme_walk::glob_at("a/**/b", 0, "a/b/c", 0, heme_walk::CaseMode::Sensitive));
assert!(!heme_walk::glob_at("a/**/b", 0, "ab", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("a/**", 0, "a/b", 0, heme_walk::CaseMode::Sensitive));
assert!(!heme_walk::glob_at("a/**", 0, "a", 0, heme_walk::CaseMode::Sensitive));
assert!(heme_walk::glob_at("**", 0, "anything/at/all", 0, heme_walk::CaseMode::Sensitive));
Ok(())
});
}

#[test]
fn an_empty_negation_or_slash_line_in_an_ignore_file_is_skipped() {
rt::testing::check(|| {
let mut ig: heme_walk::Ignore = heme_walk::Ignore::empty();
ig.add("", "!\n/\n!/\n**/*.log\n");
assert_eq!(ig.mark().1, 1);
assert!(ig.ignored("a/b/x.log", heme_walk::EntryKind::File));
assert!(!ig.ignored("a/b/x.txt", heme_walk::EntryKind::File));
Ok(())
});
}

#[test]
fn bgrep_walk_surfaces_bad_ignore_files_prunes_negated_dirs_and_honors_glob_order() {
rt::testing::check(|| {
{
let _layer_9 = rt::tasks::deterministic();
let _layer_10 = rt::sys::SystemFs::provide();
let _layer_11 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_wbad")?;
rt::os::mkdir_all(&rt::path::join(&root, "drop"))?;
rt::os::mkdir_all(&rt::path::join(&root, "sub/drop"))?;
// A non-UTF-8 byte makes `drop/.gitignore` unreadable, which is what a *directory* named
// `.gitignore` used to be: `ripgrep` parity now walks such a directory quietly.
let mut drop_gi: Vec<u8> = "*.none\n".as_bytes().to_vec();
drop_gi.push(0xff);
rt::sys::fs::write(&rt::path::join(&root, "drop/.gitignore"), &drop_gi)?;
rt::sys::write_text(&rt::path::join(&root, "drop/x.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "sub/drop/y.txt"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "a.log"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "keep.log"), "x\n")?;
rt::sys::write_text(&rt::path::join(&root, "plain.txt"), "x\n")?;
// !/drop/ prunes root drop/ (so its bad .gitignore is never read, even with
// `report_non_utf8 = true`) but keeps sub/drop/.
let mut prune: Options = Options::new();
prune.globs.push(heme_walk::Glob::parse("!/drop/"));
let mut pfiles: Vec<Str> = Vec::new();
let pbad: Option<Str> = collect_files(&root, &prune, heme_walk::GitIgnorePolicy::ForceRepo, &mut pfiles);
assert!(matches!(pbad, None));
assert_eq!(pfiles.len() as u64, 4);
let mut pwo: heme_walk::Options = walk_opts(&vec![root.clone()], &prune, heme_walk::GitIgnorePolicy::ForceRepo);
pwo.ignore.report_non_utf8 = true;
let mut pw: heme_walk::Walk = heme_walk::Walk::new(pwo);
while matches!(pw.next(), Some(_)) {}
assert!(matches!(pw.bad, None));
// Without pruning, default `report_non_utf8 = false` stays quiet (ripgrep parity), while
// opting in via `report_non_utf8 = true` surfaces `drop/.gitignore` via `w.bad`.
let mut all: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &Options::new(), heme_walk::GitIgnorePolicy::ForceRepo, &mut all), None));
let mut rwo: heme_walk::Options = walk_opts(&vec![root.clone()], &Options::new(), heme_walk::GitIgnorePolicy::ForceRepo);
rwo.ignore.report_non_utf8 = true;
let mut rw: heme_walk::Walk = heme_walk::Walk::new(rwo);
while matches!(rw.next(), Some(_)) {}
assert!(matches!(rw.bad, Some(_)));
// Last-match-wins glob order: !*.log then keep.log keeps keep.log only.
let mut order: Options = Options::new();
order.globs.push(heme_walk::Glob::parse("!*.log"));
order.globs.push(heme_walk::Glob::parse("keep.log"));
let mut ofiles: Vec<Str> = Vec::new();
let _obad: Option<Str> = collect_files(&root, &order, heme_walk::GitIgnorePolicy::Never, &mut ofiles);
assert!(ofiles.len() == 1 && ofiles[0].ends_with(&*t_host_path("/keep.log")));
// walk.root_stat follows symlinked roots (e.g. /tmp on macOS, or an allocated temp root).
let st: Stat = heme_walk::root_stat(&root)?;
assert!(matches!(st.kind, FileKind::Dir));
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn parse_argv_supports_g_gpat_glob_and_glob() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-g"), Str::lit("*.blood"), Str::lit("-g!*.tmp"), Str::lit("--glob"), Str::lit("src/**"), Str::lit("--glob=!target/**"), Str::lit("needle"), Str::lit("dir")])?;
assert_eq!(o.globs.len() as u64, 4);
assert!(o.globs[0].pattern == "*.blood" && !o.globs[0].negated);
assert!(o.globs[1].pattern == "*.tmp" && o.globs[1].negated);
assert!(o.globs[2].pattern == "src/**" && !o.globs[2].negated);
assert!(o.globs[3].pattern == "target/**" && o.globs[3].negated);
assert_eq!(&*o.query, "needle");
assert!(o.roots.len() == 1 && root_is(&o, 0, "dir"));
assert!(parse_fails(&vec![Str::lit("-g")]));
assert!(parse_fails(&vec![Str::lit("--glob")]));
Ok(())
});
}

#[test]
fn e_and_regexp_collect_multiple_patterns_and_treat_all_positionals_as_paths() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("dir1"), Str::lit("-e"), Str::lit("foo"), Str::lit("-ebar"), Str::lit("--regexp"), Str::lit("baz"), Str::lit("--regexp=qux"), Str::lit("dir2")])?;
assert_eq!(o.patterns.len() as u64, 4);
assert!(o.patterns[0] == "foo" && o.patterns[1] == "bar" && o.patterns[2] == "baz" && o.patterns[3] == "qux");
assert!(o.roots.len() == 2 && root_is(&o, 0, "dir1") && root_is(&o, 1, "dir2"));
let dash: Options = argv_opts(&[Str::lit("-e"), Str::lit("-foo")])?;
assert!(dash.patterns.len() == 1 && dash.patterns[0] == "-foo");
assert!(dash.roots.len() == 1 && root_is(&dash, 0, "."));
assert!(parse_fails(&vec![Str::lit("-e")]));
assert!(parse_fails(&vec![Str::lit("--regexp")]));
let empty: Vec<Str> = Vec::new();
assert!(parse_fails(&empty));
// Inline (?i) in one -e pattern must not leak into sibling patterns.
let scoped: Options = argv_opts(&[Str::lit("-e"), Str::lit("(?i)foo"), Str::lit("-e"), Str::lit("bar")])?;
assert_eq!(&*whole_out("FOO\nBAR\nbar\n", &scoped)?, "a.txt:1:FOO\na.txt:3:bar\n");
// Multi -e with -F treats regex metacharacters literally and handles empty/newline entries.
let fixed: Options = argv_opts(&[Str::lit("-F"), Str::lit("-e"), Str::lit("a+b"), Str::lit("-e"), Str::lit("c*d")])?;
assert_eq!(&*whole_out("a+b\naab\nc*d\n", &fixed)?, "a.txt:1:a+b\na.txt:3:c*d\n");
let fixed_word_empty: Options = argv_opts(&[Str::lit("-F"), Str::lit("-w"), Str::lit("-e"), Str::new(), Str::lit("-e"), Str::lit("foo")])?;
assert_eq!(&*whole_out("foobar\nfoo bar\n", &fixed_word_empty)?, "a.txt:2:foo bar\n");
let fixed_nl: Options = argv_opts(&[Str::lit("-F"), Str::lit("-e"), Str::lit("a\nb"), Str::lit("-e"), Str::lit("ok")])?;
let nl_refused: bool = match 'try_12: {
let _e: Engine = match Engine::new(&fixed_nl) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, };
assert!(nl_refused);
Ok(())
});
}

#[test]
fn walk_skips_per_dir_exists_stat_probes_and_preserves_deterministic_sorted_order() {
rt::testing::check(|| {
{
let _layer_13 = WalkSpyFs::provide();
let _layer_14 = EmptyEnv::provide();

let mut got: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/r", &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut got), None));
assert!(got == vec![Str::lit("/r/a/keep.txt"), Str::lit("/r/b/a.txt"), Str::lit("/r/b/sub/m.txt"), Str::lit("/r/b/z.txt")]);
assert_eq!(&*rt::sys::fs::read_link("@counts")?, "5,1,0,3");
Ok(())
}
});
}

#[test]
fn walk_respects_target_via_gitignore_and_no_ignore_without_hardcoded_skip() {
rt::testing::check(|| {
{
let _layer_17 = rt::tasks::deterministic();
let _layer_18 = rt::sys::SystemFs::provide();
let _layer_19 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_target")?;
for &d in [".git", "target", "drivers/target", "src"].iter() {
rt::os::mkdir_all(&rt::path::join(&root, d))?;
}
for &f in ["target/hit.txt", "drivers/target/t.c", "src/hit.txt"].iter() {
rt::sys::write_text(&rt::path::join(&root, f), "needle\n")?;
}
let mut plain: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut plain), None));
assert!(plain.len() == 3 && plain[0].ends_with(&*t_host_path("/drivers/target/t.c")) && plain[1].ends_with(&*t_host_path("/src/hit.txt")) && plain[2].ends_with(&*t_host_path("/target/hit.txt")));
rt::sys::write_text(&rt::path::join(&root, ".gitignore"), "target/\n")?;
let mut ig: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut ig), None) && ig.len() == 1 && ig[0].ends_with(&*t_host_path("/src/hit.txt")));
let mut no_ig_o: Options = Options::new();
no_ig_o.no_ignore = true;
let mut no_ig: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &no_ig_o, heme_walk::GitIgnorePolicy::RepoOnly, &mut no_ig), None) && no_ig.len() == 3);
rt::sys::write_text(&rt::path::join(&root, ".gitignore"), "/target/\n")?;
let mut anc: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&root, &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut anc), None) && anc.len() == 2 && anc[0].ends_with(&*t_host_path("/drivers/target/t.c")) && anc[1].ends_with(&*t_host_path("/src/hit.txt")));
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn explicit_cli_root_symlinks_are_followed_nested_symlinks_skipped_and_explicit_files_bypass_glob() {
rt::testing::check(|| {
{
let _layer_22 = WalkSpyFs::provide();
let _layer_23 = EmptyEnv::provide();

let mut go: Options = Options::new();
go.globs.push(heme_walk::Glob::parse("*.blood"));
go.globs.push(heme_walk::Glob::parse("!*.txt"));
let mut fc: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/a/chain", &go, heme_walk::GitIgnorePolicy::RepoOnly, &mut fc), None) && fc == vec![Str::lit("/a/chain")]);
let mut fr: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/b/real.txt", &go, heme_walk::GitIgnorePolicy::RepoOnly, &mut fr), None) && fr == vec![Str::lit("/b/real.txt")]);
let mut dd: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/link_dir", &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut dd), None) && dd == vec![Str::lit("/link_dir/inner.txt")]);
let mut ds: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/link_dir/", &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut ds), None) && ds == vec![Str::lit("/link_dir/inner.txt")]);
let mut bo: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/broken", &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut bo), Some(text_20) if text_20 == "/broken") && bo.is_empty());
let mut lo: Vec<Str> = Vec::new();
assert!(matches!(collect_files("/loop_a", &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut lo), Some(text_21) if text_21 == "/loop_a") && lo.is_empty());
Ok(())
}
});
}

#[test]
fn pairset_3_4_col_triple_filter_handles_adaptive_swap_min_len_3_and_ascii_fold_twin_fast_path() {
rt::testing::check(|| {
let none: Option<u64> = None;
let crypto: Vec<Vec<u8>> = vec![text("HalfConn"), text("ChaCha"), text("Poly1305"), text("X25519"), text("Ed25519"), text("Sha256"), text("Hkdf"), text("AesGcm")];
let pc: AltPlan = AltPlan::build(&crypto, true);
match pc.pair_set {
Some(ps) => { assert!(!ps.has_fast && ps.has_pair && ps.has_trip && ps.c3 != ps.c2); },
None => { assert!(false); },
}
let mut hay: Bytes = Bytes::with_capacity(4096);
for _i in 0u64..240 {
rt::push_bytes(&mut hay, "region check status ".as_bytes());
}
rt::push_bytes(&mut hay, "\nhkdf and AESGCM and x25519\n".as_bytes());
let sc: Scan = scan_alternation_plan(&hay, &pc, MatchFlags { fold: true, word: true, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none);
assert!(sc.lines.len() == 1 && sc.lines[0].matches.len() == 3);
let log8: Vec<Vec<u8>> = vec![text("ERR"), text("WARN"), text("FATAL"), text("PANIC"), text("TIMEOUT"), text("REFUSED"), text("CORRUPT"), text("DENIED")];
let pl: AltPlan = AltPlan::build(&log8, true);
match pl.pair_set {
Some(ps) => { assert!(ps.has_trip && ps.c3 == ps.c2); },
None => { assert!(false); },
}
let mut lhay: Bytes = Bytes::with_capacity(1200);
for _i in 0u64..80 {
rt::push_bytes(&mut lhay, "info ok pass ".as_bytes());
}
rt::push_bytes(&mut lhay, "\ndenied and err\n".as_bytes());
assert_eq!(count_alternation_plan(&lhay, &pl, MatchFlags { fold: true, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, none), 1);
let mut thay: Bytes = Bytes::with_capacity(1024);
for _i in 0u64..40 {
rt::push_bytes(&mut thay, "plain line no hits\n".as_bytes());
}
rt::push_bytes(&mut thay, "hKdf then hkdf\nſha256 and chacha\n".as_bytes());
let o_ic: Options = argv_opts(&[Str::lit("-i"), Str::lit("HalfConn|ChaCha|Poly1305|X25519|Ed25519|Sha256|Hkdf|AesGcm")])?;
let e_ic: Engine = Engine::new(&o_ic)?;
let tsc: Scan = scan_block(&thay, &o_ic, &e_ic, none, true)?;
assert!(tsc.lines.len() == 2 && tsc.lines[0].matches.len() == 2 && tsc.lines[1].matches.len() == 2);
assert!(tsc.lines[0].matches[0].start == 0 && tsc.lines[0].matches[0].end == 6);
assert_eq!(count_block(&thay, &o_ic, &e_ic, none)?, 2);
Ok(())
});
}

#[test]
fn unsorted_walk_options_for_q_yields_exact_same_file_set_as_sorted_walk() {
rt::testing::check(|| {
{
let _layer_30 = rt::tasks::deterministic();
let _layer_31 = rt::sys::SystemFs::provide();
let _layer_32 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_raw")?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/.git"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"]))?;
rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/ignored_dir"]))?;
rt::sys::fs::write(&rt::text(&[&root, &"/.gitignore"]), &text("*.tmp\nignored_dir/\n"))?;
rt::sys::fs::write(&rt::text(&[&root, &"/a.txt"]), &text("alpha\n"))?;
rt::sys::fs::write(&rt::text(&[&root, &"/skip.tmp"]), &text("nope\n"))?;
rt::sys::fs::write(&rt::text(&[&root, &"/.hidden"]), &text("nope\n"))?;
rt::sys::fs::write(&rt::text(&[&root, &"/sub/b.txt"]), &text("beta\n"))?;
rt::sys::fs::write(&rt::text(&[&root, &"/ignored_dir/c.txt"]), &text("nope\n"))?;
let o_sorted: Options = argv_opts(&[Str::lit("--sort=path"), Str::lit("beta"), root.clone()])?;
let o_quiet: Options = argv_opts(&[Str::lit("--sort=path"), Str::lit("-q"), Str::lit("beta"), root.clone()])?;
let wo_sorted: heme_walk::Options = walk_opts(&vec![root.clone()], &o_sorted, heme_walk::GitIgnorePolicy::RepoOnly);
let wo_quiet: heme_walk::Options = walk_opts(&vec![root.clone()], &o_quiet, heme_walk::GitIgnorePolicy::RepoOnly);
assert!(wo_sorted.sorted && !wo_quiet.sorted);
let mut ws_sorted: heme_walk::Walk = heme_walk::Walk::new(wo_sorted);
let mut ws_raw: heme_walk::Walk = heme_walk::Walk::new(wo_quiet);
let mut a: Vec<Str> = Vec::new();
let mut b: Vec<Str> = Vec::new();
loop {
match ws_sorted.next() {
Some(e) => if entry_allowed(&e, &o_sorted.globs) {
a.push(e.rel.to_str_lossy());
},
None => break,
}
}
loop {
match ws_raw.next() {
Some(e) => if entry_allowed(&e, &o_quiet.globs) {
b.push(e.rel.to_str_lossy());
},
None => break,
}
}
rt::sys::fs::remove_tree(&root)?;
rt::sure(rt::vec_::sort_by(&mut b, |x: &Str, y: &Str| -> Result<_, std::convert::Infallible> { Ok(x.cmp(y)) }));
assert!(a.len() == b.len() && a.len() == 2);
for i in 0..a.len() as u64 {
assert_eq!(&*a[i as usize], &*b[i as usize]);
}
Ok(())
}
});
}

#[test]
fn p1_5b_newline_pattern_rejection_ignores_hint_with_nl_and_refuses_embedded_newlines() {
rt::testing::check(|| {
let m: heme_regex::Matcher = heme_regex::Matcher::compile("foo", heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let bad_hint: Vec<u8> = text("foo\nbar");
let data: Vec<u8> = text("foo\nbar\nfoo\n");
let flags: MatchFlags = MatchFlags { fold: false, word: false, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX };
assert_eq!(scan_regex_prefix(&data, &m, &None, &bad_hint, false, flags, None).lines.len() as u64, 0);
assert!(matches!(heme_regex::analyze("a\nb")?.literal_newline_at, Some(1)));
assert!(matches!(heme_regex::analyze("a\\nb")?.literal_newline_at, Some(1)));
assert!(matches!(heme_regex::analyze("a\\x0ab")?.literal_newline_at, Some(1)));
assert!(matches!(heme_regex::analyze("a\\x{0a}b")?.literal_newline_at, Some(1)));
assert!(matches!(heme_regex::analyze("[\\n]")?.literal_newline_at, Some(1)));
assert!(matches!(heme_regex::analyze("[^\\n]+")?.literal_newline_at, None));
assert!(matches!(heme_regex::analyze("a\\\\nb")?.literal_newline_at, None));
assert!(matches!(heme_regex::analyze("\\s+")?.literal_newline_at, None));
assert!(matches!(heme_regex::analyze("(?x)a\nb # comment\nc")?.literal_newline_at, None));
let ro1: Options = argv_opts(&[Str::lit("a\\nb")])?;
let ro2: Options = argv_opts(&[Str::lit("-F"), Str::lit("a\nb")])?;
let ro3: Options = argv_opts(&[Str::lit("a\nb")])?;
let ro4: Options = argv_opts(&[Str::lit("[\\n]")])?;
assert!((match 'try_33: {
let _ = match Engine::new(&ro1) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert!((match 'try_34: {
let _ = match Engine::new(&ro2) { Ok(v) => v, Err(e) => break 'try_34 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert!((match 'try_35: {
let _ = match Engine::new(&ro3) { Ok(v) => v, Err(e) => break 'try_35 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert!((match 'try_36: {
let _ = match Engine::new(&ro4) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert_eq!(&*whole_out("a\\nb\n", &argv_opts(&[Str::lit("-F"), Str::lit("a\\nb")])?)?, "a.txt:1:a\\nb\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-o"), Str::lit("[^\\n]+")])?)?, "a.txt:1:abc\n");
Ok(())
});
}

#[test]
fn missing_path_records_had_error_true_on_both_seq_and_par_search_dir_paths() {
rt::testing::check(|| {
{
let _layer_37 = rt::tasks::deterministic();
let _layer_38 = rt::sys::SystemProcess::provide();
let _layer_39 = rt::sys::SystemFs::provide();
let _layer_40 = FakePipe::provide();

let opts: Options = argv_opts(&[Str::lit("--no-messages"), Str::lit("foo")])?;
let e: Engine = Engine::new(&opts)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut st_seq: RunResult = RunResult { matched: false, had_error: false, quiet: false };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let hit: bool = search_one_seq(b"/no/such/bgrep_test_file_1", &opts, &e, false, PathOrigin::Explicit, &mut totals, &mut st_seq, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer)?;
assert!(!hit && st_seq.had_error);
let dir_out: ParDirOutcome = par_search_dir(b"/no/such/bgrep_test_dir_2", RootPrefix::Keep, &None, &[], &opts, &e, false, 4, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx)?;
assert!(!dir_out.matched && dir_out.had_error);
Ok(())
}
});
}

#[test]
fn walk_opts_wires_walk_resolve_global_ignore_via_home_and_xdg_config_home_and_skips_on_no_ignore() {
rt::testing::check(|| {
{
let _layer_43 = rt::tasks::deterministic();
let _layer_44 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_global_ig")?;
let end_41__ = 'defer_41: {
let repo: Str = rt::path::join(&root, "repo");
let home: Str = rt::path::join(&root, "home");
let xdg: Str = rt::path::join(&root, "xdg");
match rt::sys::fs::make_dir_all(&rt::text(&[&repo, &"/.git"])) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&home, &"/.config/git"])) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::text(&[&xdg, &"/git"])) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&repo, &"/keep.txt"]), &text("hit\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&repo, &"/home.swp"]), &text("hit\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&repo, &"/xdg.bak"]), &text("hit\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&repo, &"/cfg.tmp"]), &text("hit\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&home, &"/.config/git/ignore"]), &text("*.swp\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&xdg, &"/git/ignore"]), &text("*.bak\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&home, &"/.custom_ignore"]), &text("*.tmp\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
{
let _layer_42 = rt::sys::env::Test::provide();

// 1. HOME fallback (~/.config/git/ignore) + -q unsorted path both honour global ignore.
rt::sys::env::Test::set("HOME", &home);
let mut f_home: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&repo, &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut f_home), None));
assert!(f_home.len() == 3 && !f_home[0].ends_with(".swp") && !f_home[1].ends_with(".swp") && !f_home[2].ends_with(".swp"));
let mut f_q: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&repo, &(match argv_opts(&[Str::lit("-q"), Str::lit("hit"), repo.clone()]) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) }), heme_walk::GitIgnorePolicy::RepoOnly, &mut f_q), None));
assert_eq!(f_q.len() as u64, 3);
// 2. XDG_CONFIG_HOME/git/ignore overrides HOME fallback.
rt::sys::env::Test::set("XDG_CONFIG_HOME", &xdg);
let mut f_xdg: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&repo, &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut f_xdg), None));
assert!(f_xdg.len() == 3 && !f_xdg[0].ends_with(".bak") && !f_xdg[1].ends_with(".bak") && !f_xdg[2].ends_with(".bak"));
// 3. ~/.gitconfig [core] excludesFile overrides XDG_CONFIG_HOME; --no-ignore skips all.
match rt::sys::fs::write(&rt::text(&[&home, &"/.gitconfig"]), &text("[core]\n\texcludesFile = ~/.custom_ignore\n")) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
let mut f_cfg: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&repo, &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly, &mut f_cfg), None));
assert!(f_cfg.len() == 3 && !f_cfg[0].ends_with(".tmp") && !f_cfg[1].ends_with(".tmp") && !f_cfg[2].ends_with(".tmp"));
let no_ig: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("hit"), repo.clone()]) { Ok(v) => v, Err(e) => break 'defer_41 Err(e.into()) };
let wo_no: heme_walk::Options = walk_opts(&vec![repo.clone()], &no_ig, heme_walk::GitIgnorePolicy::RepoOnly);
assert!(matches!(wo_no.global_ignore, None));
let mut f_all: Vec<Str> = Vec::new();
assert!(matches!(collect_files(&repo, &no_ig, heme_walk::GitIgnorePolicy::RepoOnly, &mut f_all), None));
assert_eq!(f_all.len() as u64, 4);
Ok(())
}
};
t_cleanup(&root);
end_41__
}
});
}

#[test]
fn engine_literals_single_needle_arm_honours_plan_fold_even_when_opts_ignore_case_is_false() {
rt::testing::check(|| {
let plan: AltPlan = AltPlan::build(&vec![text("Foo")], true);
let e: Engine = Engine::Literals { plan, fold_needles: Vec::new(), has_empty: true, probe: None, has_nl: false, sk_teddy: None };
let mut o: Options = Options::new();
o.ignore_case = false;
o.word = true;
let d: Vec<u8> = text("foo\nbar\n");
assert_eq!(scan_block(&d, &o, &e, None, false)?.lines.len() as u64, 1);
assert_eq!(count_block(&d, &o, &e, None)?, 1);
Ok(())
});
}

#[test]
fn heading_emits_path_header_with_blank_line_between_files_and_within_files() {
rt::testing::check(|| {
let opts: Options = argv_opts(&[Str::lit("--heading"), Str::lit("-n"), Str::lit("-C1"), Str::lit("foo")])?;
let e: Engine = Engine::new(&opts)?;
let shape: Shape = file_shape(&opts);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let d1: Vec<u8> = text("foo\n");
let d2: Vec<u8> = text("1\nfoo\n3\n4\n5\n6\nfoo\n8\n");
Ctx::begin_file(&mut ctx);
let _ = search_slice(b"h.txt", &opts, &e, false, &d1, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"h.txt", &opts, false, shape), shape)?;
Ctx::begin_file(&mut ctx);
let _ = search_slice(b"g.txt", &opts, &e, false, &d2, BinaryCheck::Checked, &mut sink, &mut ctx, &make_paint(b"g.txt", &opts, false, shape), shape)?;
assert_eq!(&*bytes_to_str(&sink)?, "h.txt\n1:foo\n\ng.txt\n1-1\n2:foo\n3-3\n--\n6-6\n7:foo\n8-8\n");
// Plain heading mode (no context): blank line separates files.
let p_opts: Options = argv_opts(&[Str::lit("--heading"), Str::lit("-n"), Str::lit("foo")])?;
let p_shape: Shape = file_shape(&p_opts);
let mut p_sink: Bytes = Bytes::new();
let mut p_ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"h.txt", &p_opts, &e, false, &d1, BinaryCheck::Checked, &mut p_sink, &mut p_ctx, &make_paint(b"h.txt", &p_opts, false, p_shape), p_shape)?;
let _ = search_slice(b"g.txt", &p_opts, &e, false, &d2, BinaryCheck::Checked, &mut p_sink, &mut p_ctx, &make_paint(b"g.txt", &p_opts, false, p_shape), p_shape)?;
assert_eq!(&*bytes_to_str(&p_sink)?, "h.txt\n1:foo\n\ng.txt\n2:foo\n7:foo\n");
Ok(())
});
}

#[test]
fn x_u_uu_uuu_0_count_matches_files_without_match_column_b_and_m() {
rt::testing::check(|| {
// -x / --line-regexp
assert_eq!(&*whole_out("foo\nfoobar\nbar\n", &argv_opts(&[Str::lit("-x"), Str::lit("foo|bar")])?)?, "a.txt:1:foo\na.txt:3:bar\n");
assert_eq!(&*whole_out("a.b\naxb\n", &argv_opts(&[Str::lit("-F"), Str::lit("-x"), Str::lit("a.b")])?)?, "a.txt:1:a.b\n");
assert_eq!(&*whole_out("a\n\nb\n", &argv_opts(&[Str::lit("-x"), Str::new()])?)?, "a.txt:2:\n");
// -u / -uu / -uuu
let u1: Options = argv_opts(&[Str::lit("-u"), Str::lit("p")])?;
assert!(u1.no_ignore && !u1.hidden && !u1.text && !u1.binary);
let u2: Options = argv_opts(&[Str::lit("-uu"), Str::lit("p")])?;
assert!(u2.no_ignore && u2.hidden && !u2.text && !u2.binary);
let u3: Options = argv_opts(&[Str::lit("-uuu"), Str::lit("p")])?;
assert!(u3.no_ignore && u3.hidden && u3.binary && !u3.text);
// -0 / --null
let n_list: Str = whole_out("foo\n", &argv_opts(&[Str::lit("-0"), Str::lit("-l"), Str::lit("foo")])?)?;
assert!(n_list.len() == 6 && n_list.as_bytes()[5] == 0);
let n_line: Str = whole_out("foo\n", &argv_opts(&[Str::lit("-0"), Str::lit("-N"), Str::lit("foo")])?)?;
assert!(n_line.as_bytes()[5] == 0 && &n_line[6..n_line.len()] == "foo\n");
// --count-matches
assert_eq!(&*whole_out("foo foo\nbar\nfoo foo foo\n", &argv_opts(&[Str::lit("--count-matches"), Str::lit("-I"), Str::lit("foo")])?)?, "5\n");
assert_eq!(&*whole_out("foo foo\nbar\nfoo foo foo\n", &argv_opts(&[Str::lit("--count-matches"), Str::lit("-I"), Str::lit("-m1"), Str::lit("foo")])?)?, "2\n");
assert_eq!(&*whole_out("foo foo\nbar\nfoo foo foo\n", &argv_opts(&[Str::lit("--count-matches"), Str::lit("-I"), Str::lit("-v"), Str::lit("foo")])?)?, "1\n");
// --files-without-match
assert_eq!(&*whole_out("alpha\n", &argv_opts(&[Str::lit("--files-without-match"), Str::lit("foo")])?)?, "a.txt\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("--files-without-match"), Str::lit("foo")])?)?, "");
// --column and -b
assert_eq!(&*whole_out("alpha\nfoo bar foo\nbaz\n", &argv_opts(&[Str::lit("-I"), Str::lit("--column"), Str::lit("-b"), Str::lit("foo")])?)?, "2:1:6:foo bar foo\n");
assert_eq!(&*whole_out("alpha\nfoo bar foo\nbaz\n", &argv_opts(&[Str::lit("-I"), Str::lit("--column"), Str::lit("-b"), Str::lit("-o"), Str::lit("foo")])?)?, "2:1:6:foo\n2:9:14:foo\n");
assert_eq!(&*whole_out("alpha\nfoo bar foo\nbaz\n", &argv_opts(&[Str::lit("-I"), Str::lit("--column"), Str::lit("-A1"), Str::lit("foo")])?)?, "2:1:foo bar foo\n3-baz\n");
assert_eq!(&*whole_out("alpha\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("--column"), Str::lit("-v"), Str::lit("foo")])?)?, "1:alpha\n");
// -M / --max-columns
assert_eq!(&*whole_out("123456789\nfoo12345\n123456789\n", &argv_opts(&[Str::lit("-I"), Str::lit("-M5"), Str::lit("-C1"), Str::lit("foo")])?)?, "1-[Omitted long context line]\n2:[Omitted long matching line]\n3-[Omitted long context line]\n");
assert_eq!(&*whole_out("123456789foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-M0"), Str::lit("foo")])?)?, "1:123456789foo\n");
Ok(())
});
}

#[test]
fn sort_path_sortr_path_and_sort_none_cli_flags_parse_default_sortmode_none_and_reject_invalid_modes() {
rt::testing::check(|| {
assert!(argv_opts(&[Str::lit("needle")])?.sort_mode == SortMode::None);
assert!(!argv_opts(&[Str::lit("needle")])?.is_sorted());
assert!(argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?.sort_mode == SortMode::Path);
assert!(argv_opts(&[Str::lit("--sort=path"), Str::lit("needle")])?.is_sorted());
assert!(argv_opts(&[Str::lit("--sortr"), Str::lit("path"), Str::lit("needle")])?.sort_mode == SortMode::PathRev);
assert!(argv_opts(&[Str::lit("--sortr=path"), Str::lit("needle")])?.is_sorted());
assert!(argv_opts(&[Str::lit("--sort"), Str::lit("none"), Str::lit("needle")])?.sort_mode == SortMode::None);
assert!(argv_opts(&[Str::lit("--sort=none"), Str::lit("needle")])?.sort_mode == SortMode::None);
assert!(argv_opts(&[Str::lit("--sortr=none"), Str::lit("needle")])?.sort_mode == SortMode::None);
assert!(argv_opts(&[Str::lit("--sort=none"), Str::lit("--sort=path"), Str::lit("needle")])?.sort_mode == SortMode::Path);
assert!(argv_opts(&[Str::lit("--sort=path"), Str::lit("--sortr=path"), Str::lit("needle")])?.sort_mode == SortMode::PathRev);
assert!(argv_opts(&[Str::lit("--sortr=path"), Str::lit("--sort=none"), Str::lit("needle")])?.sort_mode == SortMode::None);
assert!(parse_fails(&vec![Str::lit("--sort")]));
assert!(parse_fails(&vec![Str::lit("--sortr")]));
assert!(parse_fails(&vec![Str::lit("--sort="), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("--sort=size"), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("--sortr=size"), Str::lit("needle")]));
assert!(argv_opts(&[Str::lit("--sort"), Str::lit("modified"), Str::lit("needle")])?.sort_mode == SortMode::Modified);
Ok(())
});
}

#[test]
fn par_search_dir_multi_level_walk_honors_gitignore_ignore_rgignore_nested_git_hidden_glob_and_symlinks() {
rt::testing::check(|| {
{
let _layer_48 = rt::tasks::deterministic();
let _layer_49 = rt::sys::SystemFs::provide();
let _layer_50 = rt::sys::SystemProcess::provide();
let _layer_51 = EmptyEnv::provide();
let _layer_52 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_ig")?;
let end_45__ = 'defer_45: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info")) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &"excl.txt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &"*.gen.txt\nignored_dir/\nparent_only.txt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &"!keep.gen.txt\ndrop_by_ignore.txt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &"!rescue_by_rgignore.gen.txt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "excl.txt"), &"TARGET excl\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "skip.gen.txt"), &"TARGET skip_gen\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.gen.txt"), &"TARGET keep_gen\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "drop_by_ignore.txt"), &"TARGET drop_ig\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "rescue_by_rgignore.gen.txt"), &"TARGET rescue_rg\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hidden.txt"), &"TARGET hidden_root\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "ignored_dir")) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "ignored_dir/inside.txt"), &"TARGET ignored_dir\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
// Nested git repo hides parent's .gitignore ("parent_only.txt" is NOT ignored inside subrepo/)
let subrepo: Str = rt::path::join(&root, "subrepo");
match rt::sys::fs::make_dir_all(&rt::path::join(&subrepo, ".git")) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&subrepo, "parent_only.txt"), &"TARGET nested_repo_visible\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&subrepo, ".gitignore"), &"local_sub.txt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&subrepo, "local_sub.txt"), &"TARGET local_sub_ignored\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
// Symlinked directory and symlinked file inside walked tree are not traversed
let outside: Str = match rt::os::temp_dir("/tmp", "b2_bgrep_sym") { Ok(v) => v, Err(e) => break 'defer_45 Err(e.into()) };
let end_46__ = 'defer_46: {
match rt::sys::fs::write(&rt::path::join(&outside, "sym.txt"), &"TARGET outside_sym\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
match t_make_dir_link(&outside, &t_host_join(&root, "link_dir")) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
let _ = match t_try_make_file_link(&t_host_join(&outside, "sym.txt"), &t_host_join(&root, "link_file.txt")) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) };
assert!((match par_parity_ok(&root, &vec![Str::lit("TARGET")]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--hidden"), Str::lit("TARGET")]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--no-ignore"), Str::lit("TARGET")]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-uu"), Str::lit("TARGET")]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-g"), Str::lit("*.gen.txt"), Str::lit("TARGET")]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-g"), Str::lit("!**/subrepo/**"), Str::lit("TARGET")]) { Ok(v) => v, Err(e) => break 'defer_46 Err(e.into()) }));
Ok(())
};
{
let _ok: bool = match 'try_47: {
match rt::sys::fs::remove_tree(&outside) { Ok(v) => v, Err(e) => break 'try_47 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_46__
};
t_cleanup(&root);
end_45__
}
});
}

#[test]
fn par_search_dir_reorder_gate_bounds_memory_under_16_kib_flood_cap_while_keeping_exact_j1_order_and_sort_none_totals() {
rt::testing::check(|| {
{
let _layer_57 = rt::tasks::deterministic();
let _layer_58 = rt::sys::SystemProcess::provide();
let _layer_59 = rt::sys::SystemFs::provide();
let _layer_60 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_flood")?;
let end_53__ = 'defer_53: {
for d in 0u64..5 {
let dir: Str = rt::path::join(&root, &rt::text(&[&"dir_0", &d]));
match rt::sys::fs::make_dir_all(&dir) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
for f in 0u64..8 {
let p: Str = rt::path::join(&dir, &rt::text(&[&"file_0", &f, &".txt"]));
let mut body: Vec<u8> = Vec::with_capacity(2560);
for ln in 0u64..32 {
let row: Vec<u8> = rt::text(&[&"FLOOD_TOKEN d=", &d, &" f=", &f, &" line=", &ln, &" payload=0123456789abcdef0123456789abcdef\n"]).as_bytes().to_vec();
body.extend_from_slice(&row);
}
match rt::sys::fs::write(&p, &body) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
}
}
let opts_sorted: Options = match argv_opts(&[Str::lit("--sort=path"), Str::lit("-H"), Str::lit("-n"), Str::lit("FLOOD_TOKEN")]) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
let (_, _, t_seq, out_seq) = match run_seq_dir(&root, &opts_sorted, false) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
assert!(out_seq.len() > 81920);
let e: Engine = match Engine::new(&opts_sorted) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
let tight_caps: ReorderCaps = ReorderCaps { soft_cap: 12288, hard_cap: 16384, flush_bytes: 4096 };
let mut t_par: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink_par: Bytes = Bytes::new();
let mut ctx_par: Ctx = Ctx::new(0, 0);
let res_par: ParDirOutcome = match par_search_dir_with_caps(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts_sorted, &e, false, 8, tight_caps, SinkMode::Buffer, &mut t_par, &mut sink_par, &mut ctx_par) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
assert!(res_par.matched && !res_par.had_error);
assert!(totals_eq(t_par, t_seq));
assert_eq!(&*(match bytes_to_str(&sink_par) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) }), &*out_seq);
// Single 8-file batch is ~20 KiB, so soft admission prevents unbounded accumulation across all 5 dirs (~100 KiB).
assert!(res_par.peak_buffered_bytes < out_seq.len() as u64);
// --sort=none produces identical totals and byte length without reorder buffering
let opts_unsorted: Options = match argv_opts(&[Str::lit("--sort=none"), Str::lit("-H"), Str::lit("-n"), Str::lit("FLOOD_TOKEN")]) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
let mut t_unsorted: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink_unsorted: Bytes = Bytes::new();
let mut ctx_unsorted: Ctx = Ctx::new(0, 0);
let res_unsorted: ParDirOutcome = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts_unsorted, &(match Engine::new(&opts_unsorted) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) }), false, 8, SinkMode::Buffer, &mut t_unsorted, &mut sink_unsorted, &mut ctx_unsorted) { Ok(v) => v, Err(e) => break 'defer_53 Err(e.into()) };
assert!(res_unsorted.matched && !res_unsorted.had_error);
assert!(totals_eq(t_unsorted, t_seq));
assert_eq!(sink_unsorted.len() as u64, out_seq.len() as u64);
assert_eq!(res_unsorted.peak_buffered_bytes, 0);
Ok(())
};
t_cleanup(&root);
end_53__
}
});
}

#[test]
fn par_search_dir_traverses_30_level_deep_directory_tree_within_14_permit_fd_budget_without_leaking_descriptors() {
rt::testing::check(|| {
{
let _layer_63 = rt::tasks::deterministic();
let _layer_64 = rt::sys::SystemProcess::provide();
let _layer_65 = rt::sys::SystemFs::provide();
let _layer_66 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_deep30")?;
let end_61__ = 'defer_61: {
let mut cur: Str = root.clone();
for lvl in 0u64..30 {
cur = rt::path::join(&cur, &rt::text(&[&"lvl_", &lvl]));
match rt::sys::fs::make_dir_all(&cur) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
if lvl % 5 == 0 || lvl == 29 {
match rt::sys::fs::write(&rt::path::join(&cur, &rt::text(&[&"hit_", &lvl, &".txt"])), &rt::text(&[&"DEEP_NEEDLE level=", &lvl, &"\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
}
}
let probe_path: Str = Str::lit(rt::os::NULL_DEVICE);
let probe_fd_before: Fd = match rt::os::open(&probe_path.clone(), rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let probe_before: i32 = probe_fd_before.raw;
rt::os::close_quiet(probe_fd_before);
let opts: Options = match argv_opts(&[Str::lit("-H"), Str::lit("-n"), Str::lit("DEEP_NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let (m1, e1, t1, o1) = match run_seq_dir(&root, &opts, false) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let (m16, e16, t16, o16) = match run_par_dir(&root, &opts, false, 16) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let probe_fd_after: Fd = match rt::os::open(&probe_path, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_61 Err(e.into()) };
let probe_after: i32 = probe_fd_after.raw;
rt::os::close_quiet(probe_fd_after);
assert!(m1 && !e1 && t1.matched_files == 7);
assert!(m16 == m1 && e16 == e1 && totals_eq(t16, t1) && o16 == o1);
assert!({
probe_after == probe_before
});
Ok(())
};
t_cleanup(&root);
end_61__
}
});
}

#[test]
fn bgrep_overhaul_p0_p1_sort_none_walk_errors_flush_bytes_0_clamp_1_subdir_j8_hidden_git_nested_worktree_git_global_ignore() {
rt::testing::check(|| {
// 1. 8-way SlimTeddy, 64-way FatTeddy (via shared `pkg/regex` `Teddy`), and 80-way fallback +
//    shared-prefix leftmost-first verification.
let hay80: Vec<u8> = text("noise line\npub structure and static ReceiptBank\n");
let plan8: AltPlan = AltPlan::build(&vec![text("alpha0"), text("bravo1"), text("charlie2"), text("delta3"), text("struct"), text("structure"), text("static"), text("ReceiptBank")], false);
match &plan8.teddy {
Some(td) => { assert!(!td.is_fat() && td.len() == 8); },
None => { assert!(false); },
}
let sc8: Scan = scan_alternation_plan(&hay80, &plan8, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None);
assert!(sc8.lines.len() == 1 && sc8.lines[0].matches.len() == 3);
assert_eq!(sc8.lines[0].matches[0].end - sc8.lines[0].matches[0].start, 6);
let mut needles64: Vec<Vec<u8>> = Vec::with_capacity(64);
for k in 0u64..60 {
needles64.push(text(&rt::text(&[&"zz_unused_kw_", &k, &"_end"])));
}
needles64.push(text("struct"));
needles64.push(text("structure"));
needles64.push(text("static"));
needles64.push(text("ReceiptBank"));
let plan64: AltPlan = AltPlan::build(&needles64, false);
match &plan64.teddy {
Some(td) => { assert!(td.is_fat() && td.len() == 64); },
None => { assert!(false); },
}
let sc64: Scan = scan_alternation_plan(&hay80, &plan64, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None);
assert!(sc64.lines.len() == 1 && sc64.lines[0].matches.len() == 3);
assert_eq!(sc64.lines[0].matches[0].end - sc64.lines[0].matches[0].start, 6);
let mut needles80: Vec<Vec<u8>> = Vec::with_capacity(80);
for k in 0u64..76 {
needles80.push(text(&rt::text(&[&"zz_unused_kw_", &k, &"_end"])));
}
needles80.push(text("struct"));
needles80.push(text("structure"));
needles80.push(text("static"));
needles80.push(text("ReceiptBank"));
let plan80: AltPlan = AltPlan::build(&needles80, false);
assert!(matches!(plan80.wide, Some(_)));
assert!(matches!(plan80.teddy, None));
assert!(matches!(plan80.set_range, None));
assert!(matches!(plan80.range0, None));
let mut alt80: Str = Str::new();
for i in 0..needles80.len() as u64 {
if i > 0 {
alt80.push_str("|");
}
alt80.push_str(&bytes_to_str(&needles80[i as usize])?);
}
assert!(wants_par_argv(&vec![alt80.clone()])?);
assert!(!wants_par_argv(&vec![Str::lit("-U"), alt80])?);
// Non-UTF-8 needle forces build_wide to return .None, so narrow-plan fallback tables still build.
needles80.push(vec![b'z', b'z', b'_', b'u', b'n', b'u', b's', b'e', b'd', 0xff]);
let raw_plan81: AltPlan = AltPlan::build(&needles80, false);
assert!(matches!(raw_plan81.wide, None));
assert!(matches!(raw_plan81.teddy, None));
assert!(matches!(raw_plan81.set_range, Some(_)));
let sc80: Scan = scan_alternation_plan(&hay80, &plan80, MatchFlags { fold: false, word: false, spans: true, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX }, None);
assert!(sc80.lines.len() == 1 && sc80.lines[0].matches.len() == 3);
// Earlier branch ("struct", len 6) wins over later shared-prefix "structure" (len 9) — leftmost-first!
assert_eq!(sc80.lines[0].matches[0].end - sc80.lines[0].matches[0].start, 6);
// 2. -i regex hint with 's'/'k' on UTF-8 text containing em-dash (no fold twin) uses AltPlan fast path.
let sk_opts: Options = argv_opts(&[Str::lit("-i"), Str::lit("(status|kind)[0-9]+")])?;
assert_eq!(&*whole_out("note — header\nSTATUS404 and Kind7\n", &sk_opts)?, "a.txt:2:STATUS404 and Kind7\n");
{
let _layer_83 = rt::tasks::deterministic();
let _layer_84 = rt::sys::SystemFs::provide();
let _layer_85 = rt::sys::SystemProcess::provide();
let _layer_86 = FakePipe::provide();

// 3. --sort=none emits walk_errors (malformed .gitignore) and sets had_error = true;
//    ReorderCaps { flush_bytes: 0 } clamps cleanly without stalling.
let err_root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_p01")?;
let end_70__ = 'defer_70: {
match rt::sys::fs::make_dir_all(&rt::path::join(&err_root, ".git")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&err_root, "only_sub")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
// A file that cannot be read is a real per-file walk error under `--sort=none` (also
// exercises a 1-subdir root at -j8!). A *directory* named .gitignore is walked quietly.
let locked: Str = t_host_join(&err_root, "only_sub/locked.txt");
match rt::sys::fs::write(&locked, &text("LOCKED_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&err_root, "only_sub/.ignore"), &text("*.skip\n")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&err_root, "only_sub/hit.txt"), &text("ONE_SUB_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&err_root, "only_sub/drop.skip"), &text("ONE_SUB_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let o_unsorted: Options = match argv_opts(&[Str::lit("--sort=none"), Str::lit("--no-messages"), Str::lit("ONE_SUB_HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let mut t_u: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut s_u: Bytes = Bytes::new();
let mut c_u: Ctx = Ctx::new(0, 0);
let out_u: ParDirOutcome = {
let lfd: Fd = match rt::os::open(&locked, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let raw_lfd: i32 = lfd.raw;
let _lfd_guard = Scoped::new(lfd, rt::os::close_quiet);
match rt::os::fchmod(raw_lfd, 0) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let end_71__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_71: {
rt::Flow::Value({
match par_search_dir_with_caps(err_root.as_bytes(), RootPrefix::Keep, &None, &[], &o_unsorted, &(match Engine::new(&o_unsorted) { Ok(v) => v, Err(e) => break 'defer_71 rt::Flow::Return(Err(e.into())) }), false, 8, ReorderCaps { soft_cap: 0, hard_cap: 0, flush_bytes: 0 }, SinkMode::Buffer, &mut t_u, &mut s_u, &mut c_u) { Ok(v) => v, Err(e) => break 'defer_71 rt::Flow::Return(Err(e.into())) }
})
};
let _ = rt::os::fchmod(raw_lfd, 420);
match end_71__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_70 v,
}
};
assert!(out_u.matched && out_u.had_error && t_u.matched_files == 1);
// 4. --hidden / -uu enters .git/ unless excluded via -g '!.git/**' (matching rg 15.2.0).
match rt::sys::fs::write(&t_host_join(&err_root, ".git/HEAD_TOKEN"), &text("GIT_INTERNAL_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let o_def: Options = match argv_opts(&[Str::lit("GIT_INTERNAL_HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let (m_def, _, _, _) = match run_par_dir(&err_root, &o_def, false, 4) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
assert!(!m_def);
assert!((match par_parity_ok(&err_root, &vec![Str::lit("--hidden"), Str::lit("GIT_INTERNAL_HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) }));
let (m_hid, _, _, txt_hid) = match run_par_dir(&err_root, &(match argv_opts(&[Str::lit("--hidden"), Str::lit("GIT_INTERNAL_HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
assert!(m_hid && txt_hid.contains(&*t_host_path(".git/HEAD_TOKEN")));
let o_excl_git: Options = match argv_opts(&[Str::lit("--hidden"), Str::lit("-g"), Str::lit("!**/.git/**"), Str::lit("GIT_INTERNAL_HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let w_ex: Vec<heme_walk::Glob> = walk_excludes(&o_excl_git.globs);
let mut t_eg: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut s_eg: Bytes = Bytes::new();
let mut c_eg: Ctx = Ctx::new(0, 0);
let out_eg: ParDirOutcome = match par_search_dir(err_root.as_bytes(), RootPrefix::Keep, &None, &w_ex, &o_excl_git, &(match Engine::new(&o_excl_git) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) }), false, 4, SinkMode::Buffer, &mut t_eg, &mut s_eg, &mut c_eg) { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
assert!(!out_eg.matched);
// 5. Non-repo parent with nested worktree (.git FileKind.File + commondir info/exclude) & global gitignore.
let ws_root: Str = match rt::os::temp_dir("/tmp", "b2_bgrep_wt") { Ok(v) => v, Err(e) => break 'defer_70 Err(e.into()) };
let end_72__ = 'defer_72: {
let glob_ig: Str = rt::path::join(&ws_root, "global_ig");
match rt::sys::fs::write(&glob_ig, &text("*.glob_ignored\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let common_git: Str = rt::path::join(&ws_root, "real_git");
let wt_git: Str = rt::path::join(&common_git, "worktrees/sub");
match rt::sys::fs::make_dir_all(&rt::path::join(&common_git, "info")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::make_dir_all(&wt_git) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&common_git, "info/exclude"), &text("commondir_excl.txt\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&wt_git, "commondir"), &text("../..\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let nested_wt: Str = rt::path::join(&ws_root, "workspace/nested_wt");
match rt::sys::fs::make_dir_all(&nested_wt) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&nested_wt, ".git"), &text(&rt::text(&[&"gitdir: ", &wt_git, &"\n"]))) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&nested_wt, "commondir_excl.txt"), &text("WT_NEEDLE\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&nested_wt, "skip.glob_ignored"), &text("WT_NEEDLE\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&nested_wt, "keep.txt"), &text("WT_NEEDLE\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
// Outside nested_wt (not in any git repo), global gitignore must NOT ignore top.glob_ignored!
match rt::sys::fs::write(&rt::path::join(&ws_root, "workspace/top.glob_ignored"), &text("WT_NEEDLE\n")) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let o_wt: Options = match argv_opts(&[Str::lit("WT_NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let mut t_wt: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut s_wt: Bytes = Bytes::new();
let mut c_wt: Ctx = Ctx::new(0, 0);
let out_wt: ParDirOutcome = match par_search_dir(rt::path::join(&ws_root, "workspace").as_bytes(), RootPrefix::Keep, &Some(glob_ig), &[], &o_wt, &(match Engine::new(&o_wt) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) }), false, 4, SinkMode::Buffer, &mut t_wt, &mut s_wt, &mut c_wt) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
assert!(out_wt.matched && !out_wt.had_error && t_wt.matched_files == 2);
let txt_wt: Str = match bytes_to_str(&s_wt) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
assert!(txt_wt.contains("keep.txt") && txt_wt.contains("top.glob_ignored"));
assert!(!txt_wt.contains("commondir_excl.txt") && !txt_wt.contains("skip.glob_ignored"));
// 6. Explicit binary file with match in first 64 KiB, late NUL at ~70 KiB, and no matches
//    after NUL must still emit `binary file matches (found "\0" byte around offset ...)`!
let p03_path: Str = rt::path::join(&ws_root, "late_nul_explicit.bin");
let mut p03_buf: Vec<u8> = Vec::with_capacity(80000);
rt::append_move(&mut p03_buf, text("EARLY_HIT_ONLY\n"));
let pad64: Vec<u8> = text("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n");
while p03_buf.len() < 70000 {
p03_buf.extend_from_slice(&pad64);
}
let p03_nul: u64 = p03_buf.len() as u64;
p03_buf.push(0);
rt::append_move(&mut p03_buf, text("no_more_hits_in_tail\n"));
match rt::sys::fs::write(&p03_path, &p03_buf) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let o_p03: Options = match argv_opts(&[Str::lit("-H"), Str::lit("EARLY_HIT_ONLY")]) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let mut scr_p03: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut snk_p03: Bytes = Bytes::new();
let mut ctx_p03: Ctx = Ctx::new(0, 0);
let h_p03: FileHit = match search_file(p03_path.as_bytes(), &o_p03, &(match Engine::new(&o_p03) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) }), false, PathOrigin::Explicit, &mut scr_p03, &mut snk_p03, &mut ctx_p03, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let txt_p03: Str = match bytes_to_str(&snk_p03) { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
assert!(h_p03.matched && txt_p03.contains("EARLY_HIT_ONLY"));
assert!(txt_p03.contains(&*rt::text(&[&"binary file matches (found \"\\0\" byte around offset ", &p03_nul, &")"])));
// 7. >256-level deep tree (265 levels) AND >REL_HOP_LIMIT (>896 B) relative path tree both succeed at -j1 and -j8.
//    Built via descriptor-relative DirFd so even > Darwin PATH_MAX (1024 B) creates and cleans up cleanly.
let deep_root: Str = match rt::os::temp_dir("/tmp", "b2_dp") { Ok(v) => v, Err(e) => break 'defer_72 Err(e.into()) };
let end_74__ = 'defer_74: {
{
let rfd: DirFd = match rt::DirFd::open_dir_nofollow(&deep_root) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let leaf265: DirFd = {
let (mut cur, mut lvl): (DirFd, u64) = (rfd, 0);
loop {
if lvl == 265 {
break cur;
}
let nxt: DirFd = match 'try_76: {
match cur.mkdir_at_bytes(b"d0", 493) { Ok(v) => v, Err(e) => break 'try_76 Err(e) };
Ok(match cur.open_dir_at_nofollow_bytes(b"d0") { Ok(v) => v, Err(e) => break 'try_76 Err(e) })
} { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(cur);
break 'defer_74 Err(Errno { code }.into());
}, };
rt::DirFd::close_quiet(cur);
{
(cur, lvl) = (nxt, lvl + 1);
continue;
};
}
};
let mut leaf265_scope = Scoped::new(leaf265, rt::DirFd::close_quiet);
let leaf265 = &mut *leaf265_scope;
let f1: Fd = match leaf265.open_at_bytes(b"h.txt", rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let _f1_guard = Scoped::new(f1, rt::os::close_quiet);
match rt::os::write_all(f1, b"BEYOND_256_AND_HOP_LIMIT\n") { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
}
{
let rfd2: DirFd = match rt::DirFd::open_dir_nofollow(&deep_root) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let seg58_b: [u8; 58] = *b"s0123456789abcdef0123456789abcdef0123456789abcdef012345678";
let leafhop: DirFd = {
let (mut cur, mut lvl): (DirFd, u64) = (rfd2, 0);
loop {
if lvl == 16 {
break cur;
}
let nxt: DirFd = match 'try_78: {
match cur.mkdir_at_bytes(&seg58_b, 493) { Ok(v) => v, Err(e) => break 'try_78 Err(e) };
Ok(match cur.open_dir_at_nofollow_bytes(&seg58_b) { Ok(v) => v, Err(e) => break 'try_78 Err(e) })
} { Ok(v) => v, Err(Errno { code }) => {
rt::DirFd::close_quiet(cur);
break 'defer_74 Err(Errno { code }.into());
}, };
rt::DirFd::close_quiet(cur);
{
(cur, lvl) = (nxt, lvl + 1);
continue;
};
}
};
let mut leafhop_scope = Scoped::new(leafhop, rt::DirFd::close_quiet);
let leafhop = &mut *leafhop_scope;
let f2: Fd = match leafhop.open_at_bytes(b"hop_leaf.txt", rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let _f2_guard = Scoped::new(f2, rt::os::close_quiet);
match rt::os::write_all(f2, b"BEYOND_256_AND_HOP_LIMIT\n") { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
}
let o_deep: Options = match argv_opts(&[Str::lit("--sort=path"), Str::lit("BEYOND_256_AND_HOP_LIMIT")]) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let (md1, ed1, td1, od1) = match run_par_dir(&deep_root, &o_deep, false, 1) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let (md8, ed8, td8, od8) = match run_par_dir(&deep_root, &o_deep, false, 8) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
assert!(md1 && !ed1 && td1.matched_files == 2);
assert!(md8 && !ed8 && td8.matched_files == 2 && od8 == od1);
// 8. >= 2 MiB single-file parallel pread (-j4 / -j8) matches -j1 across fast literal and Slim Teddy.
let p2m: Str = rt::path::join(&ws_root, "two_mib.txt");
let mut b2m: Vec<u8> = Vec::with_capacity((PAR_HUGE_MIN + 131072) as usize);
let noise64: Vec<u8> = text("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
let mut ln_i: u64 = 0;
while (b2m.len() as u64) < PAR_HUGE_MIN + 65536 {
if ln_i % 4096 == 0 {
rt::append_move(&mut b2m, text(&rt::text(&[&"row ", &ln_i, &" ReceiptBank SegStore\n"])));
} else {
b2m.extend_from_slice(&noise64);
}
ln_i += 1;
}
match rt::sys::fs::write(&p2m, &b2m) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let (h2m_1, o2m_1) = match huge_file_run(&p2m, &vec![Str::lit("-I"), Str::lit("ReceiptBank")], 1) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
let (h2m_8, o2m_8) = match huge_file_run(&p2m, &vec![Str::lit("-I"), Str::lit("ReceiptBank")], 8) { Ok(v) => v, Err(e) => break 'defer_74 Err(e.into()) };
assert!(h2m_8.matched && h2m_8.matched_lines == h2m_1.matched_lines && o2m_8 == o2m_1);
Ok(())
};
{
let _ok: bool = match 'try_80: {
match rt::sys::fs::remove_tree(&deep_root) { Ok(v) => v, Err(e) => break 'try_80 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_74__
};
{
let _ok: bool = match 'try_81: {
match rt::sys::fs::remove_tree(&ws_root) { Ok(v) => v, Err(e) => break 'try_81 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_72__
};
{
let _ok: bool = match 'try_82: {
match rt::sys::fs::remove_tree(&err_root) { Ok(v) => v, Err(e) => break 'try_82 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_70__
}
});
}

#[test]
fn drop_in_walk_parity_d_l_loops_broken_max_filesize_iglob_no_ignore_vcs_ignore_file_latin_1_gitignore() {
rt::testing::check(|| {
{
let _layer_93 = rt::tasks::deterministic();
let _layer_94 = rt::sys::SystemFs::provide();
let _layer_95 = rt::sys::SystemProcess::provide();
let _layer_96 = EmptyEnv::provide();
let _layer_97 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_dropin")?;
let end_87__ = 'defer_87: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/deep")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "TOP.TXT"), &text("hello top\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/mid.txt"), &text("hello sub\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/deep/leaf.txt"), &text("hello deep\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "git_ign.txt"), &text("hello git\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "dot_ign.txt"), &text("hello dot\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "custom_ign.txt"), &text("hello custom\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &text("git_ign.txt\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &text("dot_ign.txt\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let custom_ig_path: Str = rt::path::join(&root, "extra.ignore");
match rt::sys::fs::write(&custom_ig_path, &text("custom_ign.txt\n")) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
// 1. -d / --max-depth across -j1, -j4, and --sort=none
let (md1, ed1, td1, od1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("-d"), Str::lit("1"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(md1 && !ed1 && td1.matched_files == 2 && od1.contains("TOP.TXT") && !od1.contains("mid.txt"));
let (md1_1, ed1_1, td1_1, od1_1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("-d"), Str::lit("1"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(md1_1 == md1 && ed1_1 == ed1 && totals_eq(td1_1, td1) && od1_1 == od1);
let (md2_1, ed2_1, td2_1, od2_1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--max-depth"), Str::lit("2"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let (md2_4, ed2_4, td2_4, od2_4) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--max-depth"), Str::lit("2"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(md2_1 && !ed2_1 && md2_1 == md2_4 && ed2_1 == ed2_4 && totals_eq(td2_1, td2_4) && od2_1 == od2_4);
assert!(od2_4.contains("mid.txt") && !od2_4.contains("leaf.txt"));
let (md0, ed0, td0, _) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("-d"), Str::lit("0"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(!md0 && !ed0 && td0.searches == 0);
// 2. --max-filesize skips walked files strictly larger than limit (including --files)
let mut big_buf: Vec<u8> = text("hello ");
for _i in 0u64..2048 {
big_buf.push(120);
}
big_buf.push(10);
match rt::sys::fs::write(&rt::path::join(&root, "big.dat"), &big_buf) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let (mf_m1, mf_e1, mf_t1, mf_o1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--max-filesize"), Str::lit("1K"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let (mf_m4, mf_e4, mf_t4, mf_o4) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--max-filesize"), Str::lit("1K"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(mf_m4 && !mf_e4 && !mf_o4.contains("big.dat") && mf_o4.contains("TOP.TXT"));
assert!(mf_m1 == mf_m4 && mf_e1 == mf_e4 && totals_eq(mf_t1, mf_t4) && mf_o1 == mf_o4);
let (mff_1, mffe_1, _, mff_o1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--max-filesize"), Str::lit("1K"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let (mff_4, mffe_4, _, mff_o4) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--max-filesize"), Str::lit("1K"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(mff_1 && !mffe_1 && mff_1 == mff_4 && mffe_1 == mffe_4 && mff_o1 == mff_o4 && !mff_o4.contains("big.dat"));
// 3. --iglob case-insensitive positive and negative matching
let o_ig: Options = match argv_opts(&[Str::lit("--iglob"), Str::lit("*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let ex_ig: Vec<heme_walk::Glob> = walk_excludes(&o_ig.globs);
let mut t_ig: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut s_ig: Bytes = Bytes::new();
let mut c_ig: Ctx = Ctx::new(0, 0);
let out_ig: ParDirOutcome = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &ex_ig, &o_ig, &(match Engine::new(&o_ig) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4, SinkMode::Buffer, &mut t_ig, &mut s_ig, &mut c_ig) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let txt_ig: Str = match bytes_to_str(&s_ig) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(out_ig.matched && !out_ig.had_error && txt_ig.contains("TOP.TXT") && txt_ig.contains("mid.txt") && !txt_ig.contains("big.dat"));
// 4. --no-ignore-vcs ignores .gitignore but still respects .ignore
let (nv_m1, nv_e1, nv_t1, nv_o1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--no-ignore-vcs"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let (nv_m4, nv_e4, nv_t4, nv_o4) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--no-ignore-vcs"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(nv_m4 && !nv_e4 && nv_o4.contains("git_ign.txt") && !nv_o4.contains("dot_ign.txt"));
assert!(nv_m1 == nv_m4 && nv_e1 == nv_e4 && totals_eq(nv_t1, nv_t4) && nv_o1 == nv_o4);
// 5. --ignore-file applies extra ignore file even under --no-ignore
let (if_m1, if_e1, if_t1, if_o1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--no-ignore"), Str::lit("--ignore-file"), custom_ig_path.clone(), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let (if_m4, if_e4, if_t4, if_o4) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("--no-ignore"), Str::lit("--ignore-file"), custom_ig_path, Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(if_m4 && !if_e4 && !if_o4.contains("custom_ign.txt") && if_o4.contains("git_ign.txt") && if_o4.contains("dot_ign.txt"));
assert!(if_m1 == if_m4 && if_e1 == if_e4 && totals_eq(if_t1, if_t4) && if_o1 == if_o4);
// 6. -L / --follow resolves file & dir symlinks, catches ancestor loops & broken symlinks cleanly
let lroot: Str = match rt::os::temp_dir("/tmp", "b2_bgrep_follow") { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let end_89__ = 'defer_89: {
match rt::sys::fs::make_dir_all(&rt::path::join(&lroot, "a")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&lroot, "b")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&lroot, "a/fa.txt"), &text("FOLLOW_HIT a\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&lroot, "b/fb.txt"), &text("FOLLOW_HIT b\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match t_make_dir_link(&t_host_join(&lroot, "b"), &t_host_join(&lroot, "a/link_b")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match t_make_dir_link(&t_host_join(&lroot, "a"), &t_host_join(&lroot, "a/loop_a")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
let _ = match t_try_make_file_link(&t_host_join(&lroot, "missing_x"), &t_host_join(&lroot, "broken")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
let (fl_m1, fl_e1, _, fl_o1) = match run_par_dir(&lroot, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("-L"), Str::lit("--no-messages"), Str::lit("FOLLOW_HIT")]) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
let (fl_m4, fl_e4, _, fl_o4) = match run_par_dir(&lroot, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("-L"), Str::lit("--no-messages"), Str::lit("FOLLOW_HIT")]) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(fl_m1 && fl_e1 && fl_m4 && fl_e4 && fl_o1 == fl_o4);
assert!(fl_o4.contains(&*t_host_path("a/link_b/fb.txt")) && fl_o4.contains(&*t_host_path("a/fa.txt")));
let (fl_mu, fl_eu, _, _) = match run_par_dir(&lroot, &(match argv_opts(&[Str::lit("-L"), Str::lit("--sort=none"), Str::lit("--no-messages"), Str::lit("FOLLOW_HIT")]) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(fl_mu && fl_eu);
// 7. Byte-tolerant non-UTF-8 / Latin-1 .gitignore never sets had_error and still ignores both raw and UTF-8 rules
let nroot: Str = match rt::os::temp_dir("/tmp", "b2_bgrep_latin1") { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
let end_90__ = 'defer_90: {
match rt::sys::fs::make_dir_all(&rt::path::join(&nroot, ".git")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let mut lgi: Vec<u8> = text("caf");
lgi.push(0xe9);
push_s(&mut lgi, ".txt\n*.skip\n");
match rt::sys::fs::write(&rt::path::join(&nroot, ".gitignore"), &lgi) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&nroot, "ok.txt"), &text("LATIN1_HIT ok\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&nroot, "drop.skip"), &text("LATIN1_HIT skip\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let (la_m1, la_e1, la_t1, la_o1) = match run_par_dir(&nroot, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("LATIN1_HIT")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
let (la_m4, la_e4, la_t4, la_o4) = match run_par_dir(&nroot, &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("LATIN1_HIT")]) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(la_m4 && !la_e4 && la_t4.matched_files == 1 && la_o4.contains("ok.txt") && !la_o4.contains("drop.skip"));
assert!(la_m1 == la_m4 && la_e1 == la_e4 && totals_eq(la_t1, la_t4) && la_o1 == la_o4);
Ok(())
};
{
let _ = match 'try_91: {
match rt::sys::fs::remove_tree(&nroot) { Ok(v) => v, Err(e) => break 'try_91 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_90__
};
{
let _ = match 'try_92: {
match rt::sys::fs::remove_tree(&lroot) { Ok(v) => v, Err(e) => break 'try_92 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_89__
};
t_cleanup(&root);
end_87__
}
});
}

#[test]
fn rss_speed_paths_multi_root_par_search_dirs_unsorted_non_ascii_req_whole_buf_ok_regex_and_j1_huge_streaming() {
rt::testing::check(|| {
// 1. `PatternInfo.required_non_ascii_atom` & whole_buf_ok soundness across Greek, Latin, negated, and -i.
let e_grk: Engine = Engine::new(&argv_opts(&[Str::lit("\\p{Greek}+")])?)?;
assert!(matches!(e_grk, Engine::Regex { whole_buf_ok: true, non_ascii_req: true, .. }));
let e_lat: Engine = Engine::new(&argv_opts(&[Str::lit("\\p{Latin}+")])?)?;
assert!(matches!(e_lat, Engine::Regex { whole_buf_ok: true, non_ascii_req: false, .. }));
let e_neg: Engine = Engine::new(&argv_opts(&[Str::lit("\\p{^Greek}+")])?)?;
assert!(matches!(e_neg, Engine::Regex { whole_buf_ok: false, non_ascii_req: false, .. }));
assert_eq!(&*whole_out("plain ascii only\nsecond line\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("\\p{Greek}+")])?)?, "");
assert_eq!(&*whole_out("plain ascii\nhello αβγ world\nplain\nΩ\n", &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("\\p{Greek}+")])?)?, "2:hello αβγ world\n4:Ω\n");
assert_eq!(&*whole_out("plain ascii\nhello αβγ world\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("\\p{Greek}+")])?)?, "plain ascii\n");
assert_eq!(&*whole_out("plain ascii\nhello αβγ world\n", &argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("\\p{Greek}+")])?)?, "1\n");
assert_eq!(&*whole_out("plain ascii\r\nhello αβγ\r\n", &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("\\p{Greek}+")])?)?, "hello αβγ\r\n");
// 2. par_search_dirs_unsorted matches per-root sorted output set-for-set across multiple dirs + >16-file batches.
{
let _layer_101 = rt::sys::SystemFs::provide();
let _layer_102 = rt::sys::SystemEnv::provide();
let _layer_103 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_rss_spd")?;
let end_98__ = 'defer_98: {
let d1: Str = rt::path::join(&root, "r1");
let d2: Str = rt::path::join(&root, "r2");
let d2sub: Str = rt::path::join(&d2, "nested");
match rt::sys::fs::make_dir_all(&d1) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
match rt::sys::fs::make_dir_all(&d2sub) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
for i in 0u64..36 {
match rt::sys::fs::write(&rt::path::join(&d1, &rt::text(&[&"f_", &i, &".txt"])), &text(&rt::text(&[&"line alpha HIT_", &i, &"\n"]))) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
}
match rt::sys::fs::write(&rt::path::join(&d2, "top.txt"), &text("HIT_top\n")) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&d2sub, "deep.txt"), &text("HIT_deep\n")) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
let opts_u: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("none"), Str::lit("-H"), Str::lit("-N"), Str::lit("HIT_")]) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
let eng_u: Engine = match Engine::new(&opts_u) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
let mut tot_u: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink_u: Bytes = Bytes::new();
let mut ctx_u: Ctx = Ctx::new(0, 0);
let rpaths: Vec<Bytes> = vec![path_bytes(d1.as_bytes()), path_bytes(d2.as_bytes())];
let out_u: ParDirOutcome = match par_search_dirs_unsorted(&rpaths, RootPrefix::Keep, &opts_u, &eng_u, false, 4, SinkMode::Buffer, &mut tot_u, &mut sink_u, &mut ctx_u) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
assert!(out_u.matched && !out_u.had_error);
assert!(tot_u.searches == 38 && tot_u.lines == 38 && tot_u.matched_files == 38);
let txt_u: Str = match bytes_to_str(&sink_u) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
assert!(txt_u.contains("HIT_0\n") && txt_u.contains("HIT_35\n"));
assert!(txt_u.contains("HIT_top\n") && txt_u.contains("HIT_deep\n"));
// 3. -j1 huge streaming (>= 2 MiB) exact count + boolean skip-NUL fast paths.
let p_big: Str = rt::path::join(&root, "big_stream.txt");
let mut big: Vec<u8> = Vec::with_capacity(2300000);
for _i in 0u64..48000 {
push_s(&mut big, "filler line 0123456789 abcdefghijklmnopqrstuvwxyz\n");
}
push_s(&mut big, "TAIL_STREAM_NEEDLE\n");
match rt::sys::fs::write(&p_big, &big) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
let mut sc: Bytes = Bytes::new();
let mut sk: Bytes = Bytes::new();
let mut cx: Ctx = Ctx::new(0, 0);
let o_bl: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-l"), Str::lit("TAIL_STREAM_NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
let h_bl: FileHit = match search_file(p_big.as_bytes(), &o_bl, &(match Engine::new(&o_bl) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut sk, &mut cx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
assert!(h_bl.matched && (match bytes_to_str(&sk) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) }) == rt::text(&[&p_big, &"\n"]));
sk.clear();
let o_bc: Options = match argv_opts(&[Str::lit("-j1"), Str::lit("-I"), Str::lit("-c"), Str::lit("TAIL_STREAM_NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
let h_bc: FileHit = match search_file(p_big.as_bytes(), &o_bc, &(match Engine::new(&o_bc) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) }), false, PathOrigin::Explicit, &mut sc, &mut sk, &mut cx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) };
assert!(h_bc.matched && h_bc.matched_lines == 1 && (match bytes_to_str(&sk) { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) }) == "1\n");
Ok(())
};
t_cleanup(&root);
end_98__
}
});
}

#[test]
fn s_tier_wave_1_regressions_new_bug_1_6_cliff_1_a14_p1_3_4_sortmode_none_default_and_sortr_path() {
rt::testing::check(|| {
// `-x '[]|^a]'` and `-x '[]$|a]'` preserve leading `]` inside bracket classes.
assert_eq!(&*whole_out("]\n|\n^\n$\na\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("[]|^a]")])?)?, "]\n|\n^\na\n");
assert_eq!(&*whole_out("]\n|\n^\n$\na\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("[]$|a]")])?)?, "]\n|\n$\na\n");
// `-S -P` smart-case matches `rg 16.0.0` regardless of lookarounds or escape letters.
assert_eq!(&*whole_out("fooBAR\nfoobar\nFOOBAR\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-S"), Str::lit("-P"), Str::lit("foo(?=BAR)")])?)?, "fooBAR\n");
assert_eq!(&*whole_out("fooBAR\nfoobar\nFOOBAR\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-S"), Str::lit("-P"), Str::lit("FOO(?=bar)")])?)?, "");
assert_eq!(&*whole_out("fooBAR\nfoobar\nFOOBAR\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-S"), Str::lit("-P"), Str::lit("foo(?=bar)")])?)?, "fooBAR\nfoobar\nFOOBAR\n");
assert_eq!(&*whole_out("_Foo\n_foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-S"), Str::lit("-P"), Str::lit("\\Dfoo")])?)?, "_Foo\n_foo\n");
assert_eq!(&*whole_out("afoo\nAFOO\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-S"), Str::lit("-P"), Str::lit("\\p{Ll}foo")])?)?, "afoo\n");
assert_eq!(&*whole_out("afoo\naFOO\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-S"), Str::lit("-P"), Str::lit("\\p{lower}foo")])?)?, "afoo\naFOO\n");
// TTY stdout suppresses default `-n` on `sole_stdin` (unless explicit `-n` or `--column`),
// and `TERM=dumb` disables `ColorMode.Auto` on TTY (force-color vars do not override it; `--color=always` does).
let mut o_stdin_tty: Options = argv_opts(&[Str::lit("hello")])?;
apply_output_defaults(&mut o_stdin_tty, OutputEnv { stdout_tty: true, single_file: true, sole_stdin: true });
assert!(!o_stdin_tty.line_number && !o_stdin_tty.with_filename);
let mut o_stdin_n: Options = argv_opts(&[Str::lit("-n"), Str::lit("hello")])?;
apply_output_defaults(&mut o_stdin_n, OutputEnv { stdout_tty: true, single_file: true, sole_stdin: true });
assert!(o_stdin_n.line_number);
let mut o_file_tty: Options = argv_opts(&[Str::lit("hello"), Str::lit("f.txt")])?;
apply_output_defaults(&mut o_file_tty, OutputEnv { stdout_tty: true, single_file: true, sole_stdin: false });
assert!(o_file_tty.line_number);
let mut o_col: Options = Options::new();
o_col.color = ColorMode::Auto;
assert!(!({
let _layer_104 = EnvTermDumb::provide();
let _layer_105 = FakeTty::provide();

color_on(&o_col)
}));
assert!(!({
let _layer_106 = EnvTermDumbForced::provide();
let _layer_107 = FakeTty::provide();

color_on(&o_col)
}));
o_col.color = ColorMode::Always;
assert!({
let _layer_108 = EnvTermDumb::provide();
let _layer_109 = FakeTty::provide();

color_on(&o_col)
});
// >1024 DFA states (-> Pike), >64 character classes / >4096 bytes / >64 captures
// (-> Pcre fallback),
// while default dialect still refuses lookarounds and backreferences.
assert_eq!(&*whole_out("000100000000000\n000000000000000\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("[01]*1[01]{11}")])?)?, "000100000000000\n");
assert_eq!(&*whole_out("xx 100000000000 yy\nxx_100000000000_yy\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("[01]*1[01]{11}")])?)?, "xx 100000000000 yy\n");
let mut cls70: Str = Str::with_capacity(640);
for ci in 0u64..70 {
if ci > 0 {
cls70.push_str("|");
}
cls70.push_str("[");
if ci < 26 {
rt::text::push_byte(&mut cls70, (65 + ci) as u8);
} else if ci < 52 {
rt::text::push_byte(&mut cls70, (97 + (ci - 26)) as u8);
} else if ci < 62 {
rt::text::push_byte(&mut cls70, (48 + (ci - 52)) as u8);
} else {
let d: u8 = (48 + (ci - 62)) as u8;
cls70.push_str("\\x{010");
rt::text::push_byte(&mut cls70, d);
cls70.push_str("}");
}
cls70.push_str("]Z");
}
assert_eq!(&*whole_out("AZ\nno\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), cls70])?)?, "AZ\n");
let mut caps70: Str = Str::with_capacity(320);
for _k in 0u64..70 {
caps70.push_str("(a?)");
}
caps70.push_str("TARGET");
assert_eq!(&*whole_out("TARGET\nmiss\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), caps70])?)?, "TARGET\n");
assert!(Engine::new(&argv_opts(&[Str::lit("foo(?=bar)")])?).is_err());
assert!(Engine::new(&argv_opts(&[Str::lit("(a)\\1")])?).is_err());
// Cliff #1: `-U -P` scratch reuse across multi-match buffers + `-P 'RARE_ALPHA(?= RARE_BETA)'`.
assert_eq!(&*whole_out("a\nb1\na\nb2\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-o"), Str::lit("(a)\n(?=b[0-9])")])?)?, "a\na\n");
assert_eq!(&*whole_out("RARE_ALPHA NOPE\nRARE_ALPHA RARE_BETA\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("RARE_ALPHA(?= RARE_BETA)")])?)?, "RARE_ALPHA RARE_BETA\n");
// On-disk regressions (UTF-16LE late NUL, hidden dotfiles, .git globs, unreadable
// ignore files, and --sortr=path):
{
let _layer_117 = rt::tasks::deterministic();
let _layer_118 = rt::sys::SystemFs::provide();
let _layer_119 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_w1")?;
let end_112__ = 'defer_112: {
// > 64 KiB raw UTF-16LE binary file with late NUL and NO trailing newline:
// streams pre-NUL matches + binary notice, and finds post-NUL untitled tail match without `-U`.
let p_u16_late: Str = rt::path::join(&root, "late_u16le.bin");
let mut u16_buf: Vec<u8> = vec![0xFF, 0xFE];
let row_bytes: Vec<u8> = "alpha line\n".as_bytes().to_vec();
for _ln in 0u64..4500 {
for &b in row_bytes.iter() {
u16_buf.push(b);
u16_buf.push(0);
}
}
u16_buf.push(0);
u16_buf.push(0);
for &b in "TAIL_NO_NL".as_bytes().to_vec().iter() {
u16_buf.push(b);
u16_buf.push(0);
}
match rt::sys::fs::write(&p_u16_late, &u16_buf) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let o_pre: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("alpha")]) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let h_pre: FileHit = match search_file(p_u16_late.clone().as_bytes(), &o_pre, &(match Engine::new(&o_pre) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let out_pre: Str = match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
assert!(h_pre.matched && h_pre.matched_lines == 4468);
assert!(out_pre.starts_with("alpha line\n"));
assert!(out_pre.contains("binary file matches (found \"\\0\" byte around offset 49500)"));
sink.clear();
let o_tail: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("TAIL_NO_NL")]) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let h_tail: FileHit = match search_file(p_u16_late.as_bytes(), &o_tail, &(match Engine::new(&o_tail) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
assert!(h_tail.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }) == "binary file matches (found \"\\0\" byte around offset 49500)\n");
// `--sort=none --no-ignore --ignore-file <empty / comment-only>` still drops hidden
// dotfiles.
let hid_dir: Str = rt::path::join(&root, "hid_a14");
match rt::sys::fs::make_dir_all(&hid_dir) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&hid_dir, ".secret"), &text("FIND_HID\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&hid_dir, "visible.txt"), &text("FIND_HID\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let ig_empty: Str = rt::path::join(&root, "empty.ig");
let ig_comment: Str = rt::path::join(&root, "comment.ig");
match rt::sys::fs::write(&ig_empty, &text("")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&ig_comment, &text("# comment only\n   \n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
for igf in [ig_empty, ig_comment].iter() {
let (mh, eh, th, oh) = match run_par_dir(&hid_dir, &(match argv_opts(&[Str::lit("--sort=none"), Str::lit("--no-ignore"), Str::lit("--ignore-file"), rt::owned(&igf), Str::lit("FIND_HID")]) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
assert!(mh && !eh && th.matched_files == 1 && oh.contains("visible.txt") && !oh.contains(".secret"));
}
// `-g '.git/**'` + `.gitignore` `!.git/` walks `.git` monotonically.
let git_dir: Str = rt::path::join(&root, "git_a14");
match rt::sys::fs::make_dir_all(&rt::path::join(&git_dir, ".git")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&git_dir, ".git/HEAD"), &text("GIT_HEAD_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&git_dir, ".gitignore"), &text("!.git/\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let o_gw: Options = match argv_opts(&[Str::lit("-g"), Str::lit("**/.git/**"), Str::lit("GIT_HEAD_HIT")]) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let ex_gw: Vec<heme_walk::Glob> = walk_excludes(&o_gw.globs);
let mut t_gw: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut s_gw: Bytes = Bytes::new();
let mut c_gw: Ctx = Ctx::new(0, 0);
let r_gw: ParDirOutcome = match par_search_dir(git_dir.as_bytes(), RootPrefix::Keep, &None, &ex_gw, &o_gw, &(match Engine::new(&o_gw) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), false, 2, SinkMode::Buffer, &mut t_gw, &mut s_gw, &mut c_gw) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
assert!(r_gw.matched && !r_gw.had_error && rt::text::contains(&(match bytes_to_str(&s_gw) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), &t_host_path(".git/HEAD")));
// `--sortr=path` reverses deterministic walk order identically at `-j 1` and `-j 4`.
let sr_dir: Str = t_host_join(&root, "sortr_tree");
match rt::sys::fs::make_dir_all(&t_host_join(&sr_dir, "a")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&sr_dir, "b")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&sr_dir, "a/1.txt"), &text("SR_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&sr_dir, "a/2.txt"), &text("SR_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&sr_dir, "b/1.txt"), &text("SR_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&sr_dir, "c.txt"), &text("SR_HIT\n")) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let (_, _, _, sr_o1) = match run_par_dir(&sr_dir, &(match argv_opts(&[Str::lit("--sortr=path"), Str::lit("-I"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let (_, _, _, sr_o4) = match run_par_dir(&sr_dir, &(match argv_opts(&[Str::lit("--sortr=path"), Str::lit("-I"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) }), false, 4) { Ok(v) => v, Err(e) => break 'defer_112 Err(e.into()) };
let sr_c: Str = t_host_join(&sr_dir, "c.txt");
let sr_b1: Str = t_host_join(&sr_dir, "b/1.txt");
let sr_a2: Str = t_host_join(&sr_dir, "a/2.txt");
let sr_a1: Str = t_host_join(&sr_dir, "a/1.txt");
let want_sr: Str = rt::text(&[&sr_c, &"\n", &sr_b1, &"\n", &sr_a2, &"\n", &sr_a1, &"\n"]);
assert!(sr_o1 == want_sr && sr_o4 == want_sr);
// `resolve_walk_errors` turns raw unreadable ignore-file paths into exact OS `errno`
// messages.
let missing_ig: Str = rt::path::join(&root, "no_such_dir/.gitignore");
let mut raw_werrs: Vec<Str> = vec![missing_ig.clone()];
resolve_walk_errors(&mut raw_werrs);
assert!(raw_werrs[0].starts_with("hgrep: "));
assert!(!raw_werrs[0].contains("could not be read"));
Ok(())
};
t_cleanup(&root);
end_112__
}
});
}

#[test]
fn bgrep_config_path_and_ripgrep_config_path_prepend_config_args_unless_no_config_is_passed() {
rt::testing::check(|| {
// Pure config parser: BOM, comments, indented comments, blank lines, CRLF, and whitespace trimming.
let parsed_cfg: Vec<Str> = parse_config_bytes(b"\xef\xbb\xbf# top comment\n  # indented\r\n\n  --ignore-case  \r\n-g\n  *.txt  \n");
assert_eq!(parsed_cfg.len() as u64, 3);
assert!(parsed_cfg[0] == "--ignore-case" && parsed_cfg[1] == "-g" && parsed_cfg[2] == "*.txt");
// `--no-config` detection ignores occurrences after `--` or consumed as a flag value.
assert!(argv_has_no_config(&[Str::lit("--no-config"), Str::lit("ALPHA"), Str::lit("f.txt")]));
assert!(argv_has_no_config(&[Str::lit("-ePAT"), Str::lit("--no-config"), Str::lit("f.txt")]));
assert!(!argv_has_no_config(&[Str::lit("--"), Str::lit("--no-config"), Str::lit("f.txt")]));
assert!(!argv_has_no_config(&[Str::lit("-e"), Str::lit("--no-config"), Str::lit("f.txt")]));
assert!(!argv_has_no_config(&[Str::lit("-ie"), Str::lit("--no-config"), Str::lit("f.txt")]));
{
let _layer_121 = rt::tasks::deterministic();
let _layer_122 = rt::sys::SystemFs::provide();
let _layer_123 = rt::sys::SystemProcess::provide();
let _layer_124 = rt::sys::env::Test::provide();
let _layer_125 = rt::sys::stdio::Capture::provide();
let _layer_126 = rt::sys::clock::Live::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_cfg")?;
let end_120__ = 'defer_120: {
let target: Str = rt::path::join(&root, "sample.txt");
let rgrc: Str = rt::path::join(&root, "rgrc");
let bgrc: Str = rt::path::join(&root, "bgrc");
match rt::sys::fs::write(&target, &"alpha line\n--no-config\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) };
match rt::sys::fs::write(&rgrc, &"# comment\n\n--ignore-case\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) };
match rt::sys::fs::write(&bgrc, &"--case-sensitive\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) };
// 1. RIPGREP_CONFIG_PATH enables --ignore-case, CLI -s overrides it, and --no-config skips it.
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &rgrc);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("ALPHA"), target.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("-s"), Str::lit("ALPHA"), target.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("ALPHA"), target.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).matched);
// `-- --no-config` searches for literal `--no-config` and STILL applies RIPGREP_CONFIG_PATH!
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("--"), Str::lit("--NO-CONFIG"), target.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).matched);
// 2. Non-empty BGREP_CONFIG_PATH takes precedence over RIPGREP_CONFIG_PATH; empty falls back.
rt::sys::env::Test::set("BGREP_CONFIG_PATH", &bgrc);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("ALPHA"), target.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).matched);
rt::sys::env::Test::set("BGREP_CONFIG_PATH", "");
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("ALPHA"), target.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).matched);
// 3. Missing config file logs warning to stderr and continues searching cleanly (matching rg).
rt::sys::stdio::Capture::clear_stderr();
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &rt::path::join(&root, "missing_rgrc"));
let res_miss: RunResult = match run_with_args(&[Str::lit("-q"), Str::lit("alpha"), target], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) };
assert!(res_miss.matched && !res_miss.had_error);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_120 Err(e.into()) }).contains("RIPGREP_CONFIG_PATH"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_120__
}
});
}

#[test]
fn glob_case_insensitive_makes_every_g_glob_match_case_insensitively_in_any_flag_order() {
rt::testing::check(|| {
let before: Options = argv_opts(&[Str::lit("--glob-case-insensitive"), Str::lit("-g"), Str::lit("*.TXT"), Str::lit("pat"), Str::lit("d")])?;
assert!(before.glob_case_insensitive && before.globs.len() == 1);
assert!(before.globs[0].matches("a.txt", heme_walk::EntryKind::File) && before.globs[0].matches("A.TXT", heme_walk::EntryKind::File));
let after: Options = argv_opts(&[Str::lit("-g"), Str::lit("*.txt"), Str::lit("--glob-case-insensitive"), Str::lit("pat"), Str::lit("d")])?;
assert!(after.globs[0].matches("A.TXT", heme_walk::EntryKind::File));
let iglob: Options = argv_opts(&[Str::lit("--iglob"), Str::lit("*.MD"), Str::lit("pat"), Str::lit("d")])?;
assert!(iglob.globs[0].matches("readme.md", heme_walk::EntryKind::File));
let plain: Options = argv_opts(&[Str::lit("-g"), Str::lit("*.txt"), Str::lit("pat"), Str::lit("d")])?;
assert!(plain.globs[0].matches("a.txt", heme_walk::EntryKind::File) && !plain.globs[0].matches("A.TXT", heme_walk::EntryKind::File));
Ok(())
});
}

#[test]
fn no_require_git_applies_gitignore_outside_a_repository_roots_keep_their_own_rules() {
rt::testing::check(|| {
{
let _layer_128 = rt::tasks::deterministic();
let _layer_129 = rt::sys::SystemFs::provide();
let _layer_130 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_noreq")?;
let end_127__ = 'defer_127: {
match rt::sys::fs::make_dir_all(&root) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &"*.skip\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.skip"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/.git")) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/nested.skip"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/nested.txt"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
let mut o: Options = match argv_opts(&[Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
o.sort_mode = SortMode::Path;
o.with_filename = true;
o.line_number = false;
let sub: Str = rt::path::join(&root, "sub");
let kskip: Str = rt::path::join(&root, "keep.skip");
let ktxt: Str = rt::path::join(&root, "keep.txt");
let nskip: Str = rt::path::join(&sub, "nested.skip");
let ntxt: Str = rt::path::join(&sub, "nested.txt");
assert_eq!(&*(match dir_search_out(&root, &o) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &*rt::text(&[&kskip, &":needle\n", &ktxt, &":needle\n", &nskip, &":needle\n", &ntxt, &":needle\n"]));
o.no_require_git = true;
assert_eq!(&*(match dir_search_out(&root, &o) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &*rt::text(&[&ktxt, &":needle\n", &ntxt, &":needle\n"]));
Ok(())
};
t_cleanup(&root);
end_127__
}
});
}

#[test]
fn no_ignore_parent_skips_ancestor_ignore_files_but_keeps_the_root_s_own_gitignore() {
rt::testing::check(|| {
{
let _layer_132 = rt::tasks::deterministic();
let _layer_133 = rt::sys::SystemFs::provide();
let _layer_134 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_noparent")?;
let end_131__ = 'defer_131: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &"*.skip\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.skip"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/keep.skip"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/keep.txt"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
let mut o: Options = match argv_opts(&[Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
o.sort_mode = SortMode::Path;
o.with_filename = false;
o.line_number = false;
// Walking `sub/`: the parent repo's .gitignore hides sub/keep.skip by default.
assert_eq!(&*(match dir_search_out(&rt::path::join(&root, "sub"), &o) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) }), "needle\n");
o.no_ignore_parent = true;
assert_eq!(&*(match dir_search_out(&rt::path::join(&root, "sub"), &o) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) }), "needle\nneedle\n");
// Walking the repo root: its own .gitignore still applies (and covers sub/keep.skip too).
assert_eq!(&*(match dir_search_out(&root, &o) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) }), "needle\n");
Ok(())
};
t_cleanup(&root);
end_131__
}
});
}

#[test]
fn t_0_1_2_u_line_mode_fast_path_keeps_trim_context_separator_and_ignore_glob_flags() {
rt::testing::check(|| {
let mut o: Options = Options::new();
o.trim = true;
o.context_separator = None;
o.no_ignore_parent = true;
o.no_require_git = true;
o.glob_case_insensitive = true;
let f: Options = opts_without_multiline(&o);
assert!(f.trim && f.no_ignore_parent && f.no_require_git && f.glob_case_insensitive);
assert!(matches!(f.context_separator, None));
let mut custom: Options = Options::new();
custom.context_separator = Some(Str::lit("~~"));
let fc: Options = opts_without_multiline(&custom);
assert!((match &fc.context_separator {
Some(s) => s == "~~",
None => false,
}));
Ok(())
});
}

#[test]
fn u_trim_without_o_cannot_bypass_trimming_through_the_plain_multiline_fast_path() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--trim"), Str::lit("alpha\n +beta")])?;
assert_eq!(&*whole_out("   alpha\n   beta\n", &o)?, "alpha\nbeta\n");
Ok(())
});
}

#[test]
fn mapped_huge_line_human_path_trims_before_the_64_kib_branch() {
rt::testing::check(|| {
let mut data: Vec<u8> = Vec::with_capacity((OUT_CHUNK + 8) as usize);
for _i in 0..OUT_CHUNK {
data.push(32);
}
data.push(97);
data.push(10);
let opts: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("a")])?;
let e: Engine = Engine::new(&opts)?;
let mut sink: Bytes = Bytes::new();
let hit: FileHit = stream_human_mapped(b"a.txt", &opts, &e, &data, None, &mut sink)?;
assert!(hit.matched);
assert_eq!(&*bytes_to_str(&sink)?, "a\n");
Ok(())
});
}

#[test]
fn regression_sort_path_u_matches_across_a_newline_in_a_walked_320_kib_file() {
rt::testing::check(|| {
{
let _layer_139 = rt::tasks::deterministic();
let _layer_140 = rt::sys::SystemFs::provide();
let _layer_141 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_walked_u")?;
let end_136__ = 'defer_136: {
let sub: Str = rt::path::join(&root, "sub");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_136 Err(e.into()) };
let path: Str = rt::path::join(&sub, "big.txt");
let pad: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
let mut b: Bytes = Bytes::with_capacity(340_000);
while b.len() < 300_000 {
rt::push_bytes(&mut b, pad.as_bytes());
}
rt::push_bytes(&mut b, "HEADTAIL\nNEXTLINE\n".as_bytes());
while b.len() < 327_680 {
rt::push_bytes(&mut b, pad.as_bytes());
}
match rt::sys::fs::write(&path, &b) { Ok(v) => v, Err(e) => break 'defer_136 Err(e.into()) };
// The file is walked (>= WALKED_WHOLE_MAX) and must still see the cross-line match.
let opts: Options = match argv_opts(&[Str::lit("--sort"), Str::lit("path"), Str::lit("-U"), Str::lit("HEADTAIL\nNEXTLINE")]) { Ok(v) => v, Err(e) => break 'defer_136 Err(e.into()) };
let (m, _, _, out) = match run_par_dir(&root, &opts, false, 2) { Ok(v) => v, Err(e) => break 'defer_136 Err(e.into()) };
assert!(m);
assert!(out.contains("big.txt"));
assert!(out.contains("HEADTAIL"));
Ok(())
};
t_cleanup(&root);
end_136__
}
});
}

#[test]
fn walk_opts_falls_back_from_home_to_userprofile_for_global_gitignore() {
rt::testing::check(|| {
{
let _layer_142 = rt::sys::SystemFs::provide();
let _layer_143 = UserProfileOnlyEnv::provide();

let wo: heme_walk::Options = walk_opts(&vec![Str::lit(".")], &Options::new(), heme_walk::GitIgnorePolicy::RepoOnly);
assert!(matches!(&wo.global_ignore, Some(p) if p.ends_with(".config/git/ignore")));
Ok(())
}
});
}

#[test]
fn regression_ignore_file_leading_slash_rules_anchor_at_the_cwd_for_relative_and_absolute_roots() {
rt::testing::check(|| {
{
let _layer_145 = rt::tasks::deterministic();
let _layer_146 = rt::sys::SystemFs::provide();
let _layer_147 = rt::sys::SystemStdio::provide();
let _layer_148 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_iganchor")?;
let end_144__ = 'defer_144: {
let ig: Str = rt::path::join(&root, "ig");
match rt::sys::fs::write(&ig, &text("/root.txt\n/sub/x.txt\nsub/x.txt\n/sub/deep/\n")) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) };
// The four root spellings bgrep accepts map to two cwd-relative prefixes: '.' and $PWD are
// empty, 'sub' and $PWD/sub are 'sub'. A leading '/' left on the base breaks every anchored
// rule, so `--ignore-file` must anchor on these prefixes, exactly like ripgrep.
let p_dot: Str = glob_prefix_with_cwd(&t_msp(b".", RootPrefix::Keep), "", rt::path::host_flavor());
let p_sub: Str = glob_prefix_with_cwd(&t_msp(b"sub", RootPrefix::Keep), "", rt::path::host_flavor());
let p_pwd: Str = glob_prefix_with_cwd(&t_msp(root.as_bytes(), RootPrefix::Keep), &root, rt::path::host_flavor());
let p_pwd_sub: Str = glob_prefix_with_cwd(&t_msp(rt::path::join(&root, "sub").as_bytes(), RootPrefix::Keep), &root, rt::path::host_flavor());
assert!(p_dot == "" && p_sub == "sub" && p_pwd == "" && p_pwd_sub == "sub");
// Walking '.' or $PWD (prefix ""): every anchored rule hides its cwd-relative path.
assert!(matches!((match t_ig_verdict(&ig, &p_dot, b"", b"root.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
assert!(matches!((match t_ig_verdict(&ig, &p_pwd, b"", b"root.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
assert!(matches!((match t_ig_verdict(&ig, &p_dot, b"sub", b"x.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
assert!(matches!((match t_ig_verdict(&ig, &p_dot, b"sub", b"deep", true) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
assert!(matches!((match t_ig_verdict(&ig, &p_dot, b"", b"x.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), None));
// Walking 'sub' or $PWD/sub (prefix "sub"): '/sub/x.txt' still hides, '/root.txt' no longer.
assert!(matches!((match t_ig_verdict(&ig, &p_sub, b"", b"x.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
assert!(matches!((match t_ig_verdict(&ig, &p_pwd_sub, b"", b"x.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
assert!(matches!((match t_ig_verdict(&ig, &p_sub, b"", b"root.txt", false) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), None));
assert!(matches!((match t_ig_verdict(&ig, &p_sub, b"", b"deep", true) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) }), Some(true)));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_144__
}
});
}

#[test]
fn regression_unreadable_gitignore_ignore_rgignore_are_skipped_without_an_error_exit() {
rt::testing::check(|| {
{
let _layer_150 = rt::tasks::deterministic();
let _layer_151 = rt::sys::SystemFs::provide();
let _layer_152 = rt::sys::SystemStdio::provide();
let _layer_153 = rt::sys::SystemProcess::provide();
let _layer_154 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_badign")?;
let end_149__ = 'defer_149: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &text("needle\n")) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "b.log"), &text("needle\n")) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
// Each unreadable ignore file contributes no rules and no error: nothing is silenced and
// the walk still succeeds (ripgrep warns or skips and exits 0; bgrep skips silently).
let (m_gi, err_gi, out_gi) = match t_scan_with_unreadable_ignore(&root, ".gitignore") { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(m_gi && !err_gi && out_gi.contains("a.txt") && out_gi.contains("b.log"));
let (m_ig, err_ig, out_ig) = match t_scan_with_unreadable_ignore(&root, ".ignore") { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(m_ig && !err_ig && out_ig.contains("a.txt") && out_ig.contains("b.log"));
let (m_rg, err_rg, out_rg) = match t_scan_with_unreadable_ignore(&root, ".rgignore") { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(m_rg && !err_rg && out_rg.contains("a.txt") && out_rg.contains("b.log"));
// A readable ignore file still hides as before (the fix only skips unreadable ones).
let gi: Str = rt::path::join(&root, ".ignore");
match rt::sys::fs::write(&gi, &text("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (m_ok, err_ok, _t2, out_ok) = match run_par_dir(&root.clone(), &(match argv_opts(&[Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(m_ok && !err_ok && out_ok.contains("a.txt") && !out_ok.contains("b.log"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_149__
}
});
}

#[test]
fn rg_parity_aliases_sort_files_no_sort_files_maxdepth_mmap_no_mmap_no_hidden() {
rt::testing::check(|| {
let s: Options = argv_opts(&[Str::lit("--sort-files"), Str::lit("x"), Str::lit("d")])?;
assert!(s.is_sorted() && matches!(s.sort_mode, SortMode::Path));
let ns: Options = argv_opts(&[Str::lit("--sort-files"), Str::lit("--no-sort-files"), Str::lit("x"), Str::lit("d")])?;
assert!(!ns.is_sorted() && matches!(ns.sort_mode, SortMode::None));
let back: Options = argv_opts(&[Str::lit("--no-sort-files"), Str::lit("--sort-files"), Str::lit("x"), Str::lit("d")])?;
assert!(back.is_sorted());
let md: Options = argv_opts(&[Str::lit("--maxdepth"), Str::lit("2"), Str::lit("x"), Str::lit("d")])?;
assert!((match md.max_depth {
Some(v) => v == 2,
None => false,
}));
let mde: Options = argv_opts(&[Str::lit("--maxdepth=3"), Str::lit("x"), Str::lit("d")])?;
assert!((match mde.max_depth {
Some(v) => v == 3,
None => false,
}));
// --maxdepth is the same knob as -d, and the last one on the line wins.
let both: Options = argv_opts(&[Str::lit("-d"), Str::lit("5"), Str::lit("--maxdepth=2"), Str::lit("x")])?;
assert!((match both.max_depth {
Some(v) => v == 2,
None => false,
}));
assert_eq!(&*argv_opts(&[Str::lit("--mmap"), Str::lit("x")])?.query, "x");
assert_eq!(&*argv_opts(&[Str::lit("--no-mmap"), Str::lit("x")])?.query, "x");
assert!(!argv_opts(&[Str::lit("--hidden"), Str::lit("--no-hidden"), Str::lit("x")])?.hidden);
assert!(argv_opts(&[Str::lit("--no-hidden"), Str::lit("--hidden"), Str::lit("x")])?.hidden);
// A later --no-hidden beats -uu: each -u level lands in argv order, not after the loop.
assert!(!argv_opts(&[Str::lit("-uu"), Str::lit("--no-hidden"), Str::lit("x")])?.hidden);
assert!(argv_opts(&[Str::lit("--no-hidden"), Str::lit("-uu"), Str::lit("x")])?.hidden);
assert!(argv_opts(&[Str::lit("-uu"), Str::lit("x")])?.hidden);
Ok(())
});
}

#[test]
fn lisp_globs_match_rg_and_version_help_share_one_0_1_6_constant() {
rt::testing::check(|| {
let tl: Str = format_type_list();
assert!(tl.contains("\nlisp: *.el, *.jl, *.lisp, *.lsp\n"));
assert!(!tl.contains("\nlisp: *.el, *.jl, *.lisp, *.lsp, *.sc"));
assert!(tl.contains("\nscheme: *.sc, *.scm, *.sld, *.ss\n"));
let defs: Vec<TypeDef> = type_defs_builtin();
let mut tf: TypeFilter = TypeFilter::empty();
type_filter_add_from(&defs, &mut tf, "lisp", true)?;
assert!(type_filter_allows_bytes(&tf, b"a.el") && type_filter_allows_bytes(&tf, b"a.lsp"));
assert!(type_filter_allows_bytes(&tf, b"a.jl") && !type_filter_allows_bytes(&tf, b"a.sc"));
assert!(!type_filter_allows_bytes(&tf, b"a.scm"));
assert_eq!(VERSION_TEXT, &*rt::text(&[&"hgrep ", &VERSION_TRIPLE]));
assert!(help_text().starts_with(&*rt::text(&[&VERSION_TEXT, &"\n"])));
assert!(help_text().contains("\n  -V, --version"));
assert!(help_text().contains("\n  -., --hidden"));
let ver: bool = match 'try_155: {
let _ = match parse_argv(&[Str::lit("--version")]) { Ok(v) => v, Err(e) => break 'try_155 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Version) => true, Err(Fault::Help) => false, Err(Fault::Usage(..)) => false, Err(Fault::TypeList) => false, };
assert!(ver);
Ok(())
});
}

#[test]
fn pathflavor_matrix_glob_prefix_with_cwd_anchors_windows_posix_roots_and_emits_slash_separated_relative_keys() {
rt::testing::check(|| {
let posix: PathFlavor = PathFlavor::Posix;
let win: PathFlavor = PathFlavor::Windows;
// POSIX: exact matching, trailing slash stripping without destroying '/', repo vs repo2, literal '\' preserved.
assert_eq!(&*glob_prefix_with_cwd("/work/repo/sub/deep/", "/work/repo", posix), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("/work/repo/", "/work/repo", posix), "");
assert_eq!(&*glob_prefix_with_cwd("/work/repo", "/work/repo/", posix), "");
assert_eq!(&*glob_prefix_with_cwd("/work/repo2/sub/", "/work/repo", posix), "/work/repo2/sub");
assert_eq!(&*glob_prefix_with_cwd("/other/dir/", "/work/repo", posix), "/other/dir");
assert_eq!(&*glob_prefix_with_cwd("/", "/work/repo", posix), "/");
assert_eq!(&*glob_prefix_with_cwd("/sub/deep", "/", posix), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("././sub/deep/", "", posix), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("./", "", posix), "");
assert_eq!(&*glob_prefix_with_cwd(".", "", posix), "");
assert_eq!(&*glob_prefix_with_cwd("sub\\deep/", "", posix), "sub\\deep");
assert_eq!(&*glob_prefix_with_cwd("/work/repo/a\\b/", "/work/repo", posix), "a\\b");
// Windows: drive-letter CI, '/' vs '\' equivalence, UNC volume CI, verbatim drive/UNC, trailing sep preservation,
// ./ and .\ runs, repo vs repo2 boundary, bare C: untouched, no ../ for outside roots, and '/' output.
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo\\sub\\deep\\", "C:\\work\\repo", win), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("c:/work/repo/sub\\deep/", "C:\\work\\repo\\", win), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("C:\\Work\\Repo\\", "c:/work/repo", win), "");
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo2\\sub\\", "C:\\work\\repo", win), "C:/work/repo2/sub");
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\", "C:\\work\\repo", win), "C:/work");
assert_eq!(&*glob_prefix_with_cwd("D:\\other\\dir\\", "C:\\work\\repo", win), "D:/other/dir");
assert_eq!(&*glob_prefix_with_cwd("C:\\\\", "D:\\work", win), "C:/");
assert_eq!(&*glob_prefix_with_cwd("C:\\sub\\deep\\", "c:\\", win), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("C:\\", "c:/", win), "");
assert_eq!(&*glob_prefix_with_cwd("\\\\SERVER\\Share\\sub\\deep\\", "//server/share", win), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("//server/share/sub/", "\\\\SERVER\\Share\\", win), "sub");
assert_eq!(&*glob_prefix_with_cwd("\\\\SERVER\\Share\\", "//server/share", win), "");
assert_eq!(&*glob_prefix_with_cwd("\\\\server\\share\\", "C:\\work", win), "//server/share");
assert_eq!(&*glob_prefix_with_cwd("\\\\?\\C:\\work\\repo\\sub\\", "C:\\work\\repo", win), "sub");
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo\\sub\\", "\\\\?\\C:\\work\\repo", win), "sub");
assert_eq!(&*glob_prefix_with_cwd(".\\.\\.\\sub\\deep\\", "", win), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd("./.\\sub/deep\\", "", win), "sub/deep");
assert_eq!(&*glob_prefix_with_cwd(".\\", "", win), "");
assert_eq!(&*glob_prefix_with_cwd(".", "", win), "");
assert_eq!(&*glob_prefix_with_cwd("C:", "C:\\work", win), "C:");
assert_eq!(&*glob_prefix_with_cwd("C:sub\\deep\\", "", win), "C:sub/deep");
// The slash-separated Windows relative prefix feeds BaseKind.Ancestor custom ignore rules cleanly.
let pfx_win: Str = glob_prefix_with_cwd("C:\\work\\repo\\sub\\deep\\", "C:\\work\\repo", win);
assert_eq!(&*pfx_win, "sub/deep");
let mut rig: heme_walk::RootIgnore = heme_walk::RootIgnore::empty();
rig.add_custom_ignore_bytes(pfx_win.as_bytes(), b"/sub/deep/hit.txt\n/other.txt\n");
let mut sc: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
assert!(matches!(rig.entry_verdict(&heme_walk::DirIgnore::root(false), b"", b"hit.txt", heme_walk::EntryKind::File, &mut sc), Some(true)));
sc.reset();
assert!(matches!(rig.entry_verdict(&heme_walk::DirIgnore::root(false), b"", b"other.txt", heme_walk::EntryKind::File, &mut sc), None));
Ok(())
});
}

/// Text form of [[shown_path_bytes]] for the parity tests; the pipeline writes bytes.
pub(crate) fn shown_path_in(flavor: PathFlavor, path: &[u8], sep: Option<u8>) -> Str {
let b = shown_path_bytes(path, sep, flavor);
path_lossy(&b)
}

#[test]
fn pathflavor_matrix_display_path_joining_and_shown_path_in_keep_posix_windows_parity() {
rt::testing::check(|| {
let posix: PathFlavor = PathFlavor::Posix;
let win: PathFlavor = PathFlavor::Windows;
// needs_path_sep_in: empty, bare drive, existing sep, normal path.
assert!(!needs_path_sep_in(posix, b""));
assert!(!needs_path_sep_in(posix, b"/tmp/"));
assert!(needs_path_sep_in(posix, b"/tmp"));
assert!(needs_path_sep_in(posix, b"C:"));
assert!(!needs_path_sep_in(win, b""));
assert!(!needs_path_sep_in(win, b"C:"));
assert!(!needs_path_sep_in(win, b"C:\\"));
assert!(!needs_path_sep_in(win, b"C:/"));
assert!(!needs_path_sep_in(win, b"C:\\dir\\"));
assert!(needs_path_sep_in(win, b"C:\\dir"));
// make_shown_prefix_bytes + join_root_rel + format_shown_leaf.
assert_eq!(&*t_msp_in(b".", RootPrefix::StripDot, posix), "");
assert_eq!(&*t_msp_in(b".", RootPrefix::Keep, posix), "./");
assert_eq!(&*t_msp_in(b"/tmp/dir", RootPrefix::Keep, posix), "/tmp/dir/");
assert_eq!(&*t_msp_in(b"/tmp/dir/", RootPrefix::Keep, posix), "/tmp/dir/");
assert_eq!(&*t_msp_in(b".", RootPrefix::StripDot, win), "");
assert_eq!(&*t_msp_in(b".", RootPrefix::Keep, win), ".\\");
assert_eq!(&*t_msp_in(b"C:\\dir", RootPrefix::Keep, win), "C:\\dir\\");
assert_eq!(&*t_msp_in(b"C:\\dir\\", RootPrefix::Keep, win), "C:\\dir\\");
assert_eq!(&*t_msp_in(b"C:/dir/", RootPrefix::Keep, win), "C:/dir/");
assert_eq!(&*t_msp_in(b"C:", RootPrefix::Keep, win), "C:");
assert_eq!(&*t_msp_in(b"", RootPrefix::Keep, win), "");
assert_eq!(&*join_root_rel(b"a", b"b", posix), "a/b");
assert_eq!(&*join_root_rel(b"", b"b", posix), "b");
assert_eq!(&*join_root_rel(b"a", b"b", win), "a\\b");
assert_eq!(&*join_root_rel(b"a\\b", b"c", win), "a\\b\\c");
assert_eq!(&*join_root_rel(b"", b"b", win), "b");
assert_eq!(&*join_root_rel(b"/tmp/dir", b"a/b", posix), "/tmp/dir/a/b");
assert_eq!(&*join_root_rel(b"/tmp/dir/", b"a/b", posix), "/tmp/dir/a/b");
assert_eq!(&*join_root_rel(b"C:\\dir", b"a\\b", win), "C:\\dir\\a\\b");
assert_eq!(&*join_root_rel(b"C:\\dir\\", b"a\\b", win), "C:\\dir\\a\\b");
assert_eq!(&*join_root_rel(b"C:", b"a\\b", win), "C:a\\b");
assert_eq!(&*t_fsl_in(b"/tmp/dir/", b"a/b", b"c.txt", true, posix), "/tmp/dir/a/b/c.txt");
assert_eq!(&*t_fsl_in(b"C:\\dir\\", b"a\\b", b"c.txt", true, win), "C:\\dir\\a\\b\\c.txt");
assert_eq!(&*t_fsl_in(b"C:", b"a\\b", b"c.txt", true, win), "C:a\\b\\c.txt");
assert_eq!(&*t_fsl_in(b"", b"a\\b", b"c.txt", true, win), "a\\b\\c.txt");
assert_eq!(&*t_fsl_in(b"", b"", b"c.txt", true, win), "c.txt");
assert_eq!(&*t_fsl_in(b"C:\\dir\\", b"a\\b", b"c.txt", false, win), "");
// shown_path_in applies --path-separator only in output formatting, honoring host flavor.
assert_eq!(&*shown_path_in(posix, b"a/b\\c/d.txt", Some(58)), "a:b\\c:d.txt");
assert_eq!(&*shown_path_in(win, b"C:\\dir\\a\\b.txt", Some(47)), "C:/dir/a/b.txt");
assert_eq!(&*shown_path_in(win, b"C:\\dir/a\\b.txt", Some(92)), "C:\\dir\\a\\b.txt");
assert_eq!(&*shown_path_in(win, b"C:\\dir\\a\\b.txt", None), "C:\\dir\\a\\b.txt");
Ok(())
});
}

/// Unicode path bytes must never reach `std.text.push_byte` (which refuses every byte >= 128):
/// the display joiners, the Windows slashers, the `-E` ASCII fold, and `--path-separator` all
/// copy valid UTF-8 slices and touch only ASCII separator/letter bytes.
#[test]
fn unicode_paths_display_join_windows_slashing_ascii_lower_and_path_separator_keep_utf_8_whole() {
rt::testing::check(|| {
let posix: PathFlavor = PathFlavor::Posix;
let win: PathFlavor = PathFlavor::Windows;
let rel: Str = Str::lit("日本語/café");
let leaf: Vec<u8> = text("🔥.txt");
// Windows display joins the internal '/'-separated rel with '\', multi-byte scalars intact.
assert_eq!(&*t_fsl_in(b"C:\\dir\\", rel.as_bytes(), &leaf, true, win), "C:\\dir\\日本語\\café\\🔥.txt");
assert_eq!(&*t_fsl_in(b"", rel.as_bytes(), &leaf, true, win), "日本語\\café\\🔥.txt");
// POSIX display keeps '/' and passes the rel through untouched.
assert_eq!(&*t_fsl_in(b"/tmp/dir/", rel.as_bytes(), &leaf, true, posix), "/tmp/dir/日本語/café/🔥.txt");
assert_eq!(&*t_msp_in("C:\\日本語".as_bytes(), RootPrefix::Keep, win), "C:\\日本語\\");
// win_rel_to_posix rewrites '\' to '/', collapses separator runs, keeps every scalar whole.
let wrel: Str = Str::lit("日本語\\café\\🔥\\sub\\file.txt");
assert_eq!(&*win_rel_to_posix(&wrel, 0, wrel.len() as u64), "日本語/café/🔥/sub/file.txt");
let wdup: Str = Str::lit("日本語\\\\café");
assert_eq!(&*win_rel_to_posix(&wdup, 0, wdup.len() as u64), "日本語/café");
// win_slashed_prefix rewrites a UNC header without collapsing its leading '//'.
let unc: Str = Str::lit("\\\\server\\日本語\\café");
assert_eq!(&*win_slashed_prefix(&unc, unc.len() as u64), "//server/日本語/café");
// Both helpers drive the cwd-relative glob anchor through public behavior.
assert_eq!(&*glob_prefix_with_cwd("C:\\日本語\\café\\src", "C:\\日本語\\café", PathFlavor::Windows), "src");
// shown_path_in swaps separators around multi-byte scalars, byte for byte.
assert_eq!(&*shown_path_in(posix, "日本語/café/🔥.txt".as_bytes(), Some(58)), "日本語:café:🔥.txt");
assert_eq!(&*shown_path_in(win, "C:\\日本語\\café\\🔥.txt".as_bytes(), Some(47)), "C:/日本語/café/🔥.txt");
assert_eq!(&*shown_path_in(posix, "日本語/café/🔥.txt".as_bytes(), Some(47)), "日本語/café/🔥.txt");
assert_eq!(&*shown_path_in(posix, "日本語/café/🔥.txt".as_bytes(), None), "日本語/café/🔥.txt");
// ascii_lower_str folds A..Z only; every other scalar (including É and 🔥) is preserved.
assert_eq!(&*rt::text::ascii_lower_str("CAFÉ/Ünïcode/A-Bc.TXT"), "cafÉ/Ünïcode/a-bc.txt");
assert_eq!(&*rt::text::ascii_lower_str("日本語/🔥"), "日本語/🔥");
// `-E` folds its value with the same helper, so a Unicode encoding name fails cleanly.
assert!(t_parse_fails(&[Str::lit("-E"), Str::lit("UTF-8CAFÉ"), Str::lit("x")]));
Ok(())
});
}

#[test]
fn unicode_directories_bgrep_walks_caf_names_and_path_separator_keeps_them() {
rt::testing::check(|| {
{
let _layer_157 = rt::tasks::deterministic();
let _layer_158 = rt::sys::SystemFs::provide();
let _layer_159 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_unicode")?;
let end_156__ = 'defer_156: {
match rt::os::mkdir_all(&rt::path::join(&root, "日本語/café")) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let p: Str = match t_text(&root, "日本語/café/hit.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
// The default POSIX walk finds the file under multi-byte directory names.
let (m, out) = match t_walk_hits(&root, &[Str::lit("-l"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
assert!(m && out.contains(&*p));
// `--path-separator /` rewrites separators in a Unicode path without splitting scalars.
let (m_sep, out_sep) = match t_walk_hits(&root, &[Str::lit("--path-separator"), Str::lit("/"), Str::lit("-l"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
// Host output uses '\\' on Windows, so compare against the '/'-separated form, not `out`.
assert!(m_sep && out_sep.contains(&*shown_path_in(rt::path::host_flavor(), p.as_bytes(), Some(47))));
// `--files` lists the same Unicode path.
let (m_files, out_files) = match t_walk_hits(&root, &[Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
assert!(m_files && out_files.contains(&*p));
// A case-insensitive ignore stack folds a multi-byte UTF-8 rule and excludes the dir.
match rt::sys::write_text(&rt::path::join(&root, ".ignore"), "日本語/\n") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let (_m_ig, out_ig) = match t_walk_hits(&root, &[Str::lit("--ignore-file-case-insensitive"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
assert!(!out_ig.contains(&*p));
Ok(())
};
t_cleanup(&root);
end_156__
}
});
}

#[test]
fn top8_1_type_add_type_clear_include_negated_globs_and_built_in_blood_type() {
rt::testing::check(|| {
// Built-in blood type + custom type-add / type-clear in format_type_list_for_argv.
let tl_custom: Str = format_type_list_for_argv(&[Str::lit("--type-add"), Str::lit("myfoo:*.foo"), Str::lit("--type-add"), Str::lit("myfoo:*.bar"), Str::lit("--type-add"), Str::lit("combo:include:rust"), Str::lit("--type-add"), Str::lit("combo:*.blood"), Str::lit("--type-clear"), Str::lit("zig"), Str::lit("--type-list")]);
assert!(tl_custom.contains("blood: *.blood"));
assert!(tl_custom.contains("myfoo: *.bar, *.foo"));
assert!(tl_custom.contains("combo: *.blood, *.rs"));
assert!(!tl_custom.contains("zig: *.zig"));
// Malformed --type-add specs and unknown include targets fail with Fault.Usage.
let bad1: bool = match 'try_160: {
let _ = match argv_opts(&[Str::lit("--type-add"), Str::lit("missingcolon"), Str::lit("pat")]) { Ok(v) => v, Err(e) => break 'try_160 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad1);
let bad2: bool = match 'try_161: {
let _ = match argv_opts(&[Str::lit("--type-add"), Str::lit(":*.foo"), Str::lit("pat")]) { Ok(v) => v, Err(e) => break 'try_161 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad2);
let bad3: bool = match 'try_162: {
let _ = match argv_opts(&[Str::lit("--type-add"), Str::lit("myfoo:include:nonexistent_xyz"), Str::lit("pat")]) { Ok(v) => v, Err(e) => break 'try_162 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad3);
let bad4: bool = match 'try_163: {
let _ = match argv_opts(&[Str::lit("--type-clear"), Str::lit("rust"), Str::lit("-t"), Str::lit("rust"), Str::lit("pat")]) { Ok(v) => v, Err(e) => break 'try_163 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad4);
// Walked directory filtering: built-in blood, repeated --type-add, include:, -t before --type-add, --type-clear + re-add.
{
let _layer_165 = rt::tasks::deterministic();
let _layer_166 = rt::sys::SystemFs::provide();
let _layer_167 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_top8_types")?;
let end_164__ = 'defer_164: {
match rt::sys::fs::write(&rt::path::join(&root, "a.blood"), &"HIT blood\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "b.foo"), &"HIT foo\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "c.bar"), &"HIT bar\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "d.rs"), &"HIT rs\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "skip.foo"), &"HIT skip\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
// Built-in blood type
let mut o_bl: Options = match argv_opts(&[Str::lit("-t"), Str::lit("blood"), Str::lit("HIT"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
apply_output_defaults(&mut o_bl, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
let mut tb: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sb: Bytes = Bytes::new();
let mut cb: Ctx = Ctx::new(0, 0);
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_bl, &(match Engine::new(&o_bl) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tb, &mut sb, &mut cb) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let out_bl: Str = rt::text::from_utf8_lossy(&sb);
assert!(out_bl.contains("a.blood:HIT blood\n") && !out_bl.contains("b.foo") && !out_bl.contains("d.rs"));
// -t before --type-add + repeated --type-add + include:
let mut o_inc: Options = match argv_opts(&[Str::lit("-t"), Str::lit("mycode"), Str::lit("--type-add"), Str::lit("mycode:include:rust"), Str::lit("--type-add"), Str::lit("mycode:*.bar"), Str::lit("HIT"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
apply_output_defaults(&mut o_inc, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
let mut ti: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut si: Bytes = Bytes::new();
let mut ci: Ctx = Ctx::new(0, 0);
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_inc, &(match Engine::new(&o_inc) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut ti, &mut si, &mut ci) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let out_inc: Str = rt::text::from_utf8_lossy(&si);
assert!(out_inc.contains("c.bar:HIT bar\n") && out_inc.contains("d.rs:HIT rs\n") && !out_inc.contains("a.blood"));
// --type-add with negated glob
let mut o_neg: Options = match argv_opts(&[Str::lit("--type-add"), Str::lit("myf:*.foo"), Str::lit("--type-add"), Str::lit("myf:!skip.foo"), Str::lit("-t"), Str::lit("myf"), Str::lit("HIT"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
apply_output_defaults(&mut o_neg, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
let mut tn: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sn: Bytes = Bytes::new();
let mut cn: Ctx = Ctx::new(0, 0);
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_neg, &(match Engine::new(&o_neg) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tn, &mut sn, &mut cn) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let out_neg: Str = rt::text::from_utf8_lossy(&sn);
assert!(out_neg.contains("b.foo:HIT foo\n") && !out_neg.contains("skip.foo"));
// --type-clear + re-add
let mut o_clr: Options = match argv_opts(&[Str::lit("--type-clear"), Str::lit("rust"), Str::lit("--type-add"), Str::lit("rust:*.bar"), Str::lit("-t"), Str::lit("rust"), Str::lit("HIT"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
apply_output_defaults(&mut o_clr, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
let mut tc: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sc: Bytes = Bytes::new();
let mut cc: Ctx = Ctx::new(0, 0);
let _ = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &o_clr, &(match Engine::new(&o_clr) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tc, &mut sc, &mut cc) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let out_clr: Str = rt::text::from_utf8_lossy(&sc);
assert!(out_clr.contains("c.bar:HIT bar\n") && !out_clr.contains("d.rs"));
Ok(())
};
t_cleanup(&root);
end_164__
}
});
}

#[test]
fn top8_hidden_dotfiles_re_included_by_gitignore_negations_match_rg_under_bgrep_l() {
rt::testing::check(|| {
{
let _layer_169 = rt::tasks::deterministic();
let _layer_170 = rt::sys::SystemFs::provide();
let _layer_171 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_top8_hidden_neg")?;
let end_168__ = 'defer_168: {
match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/.git"])) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/.env"]), &"KEY ignored\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/.env.example"]), &"KEY example\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/.other_hidden"]), &"KEY other\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/visible.txt"]), &"KEY visible\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/.gitignore"]), &"KEY\n*.env\n!.env.example\n!.gitignore\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
let p_env: Str = t_host_join(&root, ".env");
let p_env_ex: Str = t_host_join(&root, ".env.example");
let p_gi: Str = t_host_join(&root, ".gitignore");
let p_other: Str = t_host_join(&root, ".other_hidden");
let p_vis: Str = t_host_join(&root, "visible.txt");
let p_key: Str = t_host_join(&root, ".git/KEYFILE");
// `!.env.example` beats the hidden filter, while `.env` and unrelated dotfiles stay out.
let (hit_a, out_a) = match cli_dir_list(&root, &[Str::lit("-l"), Str::lit("KEY"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
assert!(hit_a);
assert!(out_a.contains(&*rt::text(&[&p_env_ex, &"\n"])));
assert!(out_a.contains(&*rt::text(&[&p_gi, &"\n"])));
assert!(!out_a.contains(&*rt::text(&[&p_env, &"\n"])));
assert!(!out_a.contains(&*rt::text(&[&p_other, &"\n"])));
assert!(out_a.contains(&*rt::text(&[&p_vis, &"\n"])));
// `!.gitignore` whitelists the ignore file itself when no other rule matches it.
match rt::sys::fs::write(&rt::text(&[&root, &"/.gitignore"]), &"KEY\n!.gitignore\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
let (hit_b, out_b) = match cli_dir_list(&root, &[Str::lit("-l"), Str::lit("KEY"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
assert!(hit_b);
assert!(out_b.contains(&*rt::text(&[&p_gi, &"\n"])));
assert!(!out_b.contains(&*rt::text(&[&p_env_ex, &"\n"])));
// `.git` stays hidden unless `--hidden`, and `--no-ignore` drops the whitelist source.
match rt::sys::fs::write(&rt::text(&[&root, &"/.git/KEYFILE"]), &"KEY internal\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
match rt::sys::fs::write(&rt::text(&[&root, &"/.gitignore"]), &"KEY\n*.env\n!.env.example\n!.gitignore\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
let (_, out_plain) = match cli_dir_list(&root, &[Str::lit("-l"), Str::lit("KEY"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
assert!(!out_plain.contains(&*rt::text(&[&p_key, &"\n"])));
let (_, out_hidden) = match cli_dir_list(&root, &[Str::lit("-l"), Str::lit("--hidden"), Str::lit("KEY"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
assert!(out_hidden.contains(&*rt::text(&[&p_key, &"\n"])));
assert!(out_hidden.contains(&*rt::text(&[&p_other, &"\n"])));
// `--hidden` does not defeat `*.env`: ignore rules still apply to dotfiles.
assert!(!out_hidden.contains(&*rt::text(&[&p_env, &"\n"])));
let (_, out_noig) = match cli_dir_list(&root, &[Str::lit("-l"), Str::lit("--no-ignore"), Str::lit("KEY"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_168 Err(e.into()) };
assert!(out_noig.contains(&*rt::text(&[&p_vis, &"\n"])));
assert!(!out_noig.contains(&*rt::text(&[&p_env_ex, &"\n"])));
Ok(())
};
t_cleanup(&root);
end_168__
}
});
}

/// Creates the directory link `link -> target` (`ln -s` on POSIX, NTFS junction on Windows).
pub(crate) fn walk_link_symlink(target: &str, link: &str) -> bool {
match 'try_172: {
match rt::test::make_dir_link(link, target) { Ok(v) => v, Err(e) => break 'try_172 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

/// `par/pear/up -> ..` where `par/sibling.txt` sits *outside* `par/pear`.
pub(crate) fn walk_link_loop_fixture(root: &str) -> Result<bool, IoError> {
rt::sys::fs::make_dir_all(&t_host_join(root, "par/pear"))?;
rt::sys::fs::make_dir_all(&t_host_join(root, "other"))?;
rt::sys::fs::write(&t_host_join(root, "par/sibling.txt"), &text("SIBLINGHIT outside\n"))?;
rt::sys::fs::write(&t_host_join(root, "par/pear/p.txt"), &text("PEARHIT inside\n"))?;
rt::sys::fs::write(&t_host_join(root, "other/o.txt"), &text("OTHERHIT\n"))?;
Ok(walk_link_symlink("..", &t_host_join(root, "par/pear/up")))
}

#[test]
fn p0_2_l_reports_an_ancestor_symlink_above_the_root_and_searches_nothing_outside_it() {
rt::testing::check(|| {
{
let _layer_174 = rt::tasks::deterministic();
let _layer_175 = rt::sys::SystemFs::provide();
let _layer_176 = rt::sys::SystemProcess::provide();
let _layer_177 = EmptyEnv::provide();
let _layer_178 = rt::sys::stdio::Capture::provide();

let root: Str = t_fresh("b2_bgrep_p02")?;
let end_173__ = 'defer_173: {
assert!((match walk_link_loop_fixture(&root) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }));
let sub: Str = t_host_join(&root, "par/pear");
let up: Str = t_host_join(&sub, "up");
let inside: Str = t_host_join(&sub, "p.txt");
let outside: Str = t_host_join(&root, "par/sibling.txt");
// 1. Search: every walker (`-j 1` seq, sorted par, unsorted par) exits with a walk error,
//    prints NOTHING, and names the loop at `up` — not one level too late at `up/pear`.
rt::sys::stdio::Capture::clear_stderr();
let (m1, e1, o1) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("-L"), Str::lit("SIBLINGHIT")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
let s1: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(!m1 && e1 && o1 == "");
assert!(s1.contains("File system loop found") && s1.contains("points to an ancestor"));
assert!(s1.contains(&*up));
rt::sys::stdio::Capture::clear_stderr();
let (m4, e4, o4) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("-L"), Str::lit("SIBLINGHIT")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
let s4: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(!m4 && e4 && o4 == "");
assert!(s4.contains("File system loop found") && s4.contains("points to an ancestor"));
assert!(s4.contains(&*up));
rt::sys::stdio::Capture::clear_stderr();
let (mu, eu, ou) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("--sort"), Str::lit("none"), Str::lit("-L"), Str::lit("SIBLINGHIT")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
let su: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(!mu && eu && ou == "");
assert!(su.contains("File system loop found") && su.contains("points to an ancestor"));
assert!(su.contains(&*up));
// 2. `--files` lists only what is inside the root: nothing from `par/` leaks out, and the
//    plain sibling symlink (`link_other`) is still followed.
match rt::sys::fs::make_dir_all(&t_host_join(&root, "other")) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(walk_link_symlink(&t_host_join(&root, "other"), &t_host_join(&sub, "link_other")));
rt::sys::stdio::Capture::clear_stderr();
let (fm1, fe1, fo1) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-L")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(fm1 && fe1);
assert!(fo1.contains(&*inside) && fo1.contains(&*t_host_join(&sub, "link_other/o.txt")));
assert!(!fo1.contains(&*outside) && !fo1.contains("sibling.txt"));
rt::sys::stdio::Capture::clear_stderr();
let (fm4, fe4, fo4) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-L"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(fm4 && fe4);
assert!(fo4.contains(&*inside) && fo4.contains(&*t_host_join(&sub, "link_other/o.txt")));
assert!(!fo4.contains(&*outside) && !fo4.contains("sibling.txt"));
rt::sys::stdio::Capture::clear_stderr();
let (fmu, feu, fou) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-L"), Str::lit("--sort"), Str::lit("none")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(fmu && feu);
assert!(fou.contains(&*inside) && fou.contains(&*t_host_join(&sub, "link_other/o.txt")));
assert!(!fou.contains(&*outside) && !fou.contains("sibling.txt"));
assert!(rt::text::contains(&(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), "File system loop found"));
// 3. Without `-L` the symlink is not followed at all and nothing is an error.
rt::sys::stdio::Capture::clear_stderr();
let (rm, re, ro) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(rm && !re);
assert!(ro.contains(&*inside));
assert!(!ro.contains("sibling.txt") && !ro.contains("link_other"));
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), "");
// 4. A self-loop (`self -> .`) and a two-level hop (`deep -> ../..`) join `up`, and all
//    three are caught because the seeded chain reaches every parent up to root.
assert!(walk_link_symlink(".", &t_host_join(&sub, "self")));
assert!(walk_link_symlink("../..", &t_host_join(&sub, "deep")));
rt::sys::stdio::Capture::clear_stderr();
let (lm, le, lo) = match t_parallel_walk(&sub.clone(), &(match argv_opts(&[Str::lit("-L"), Str::lit("SIBLINGHIT")]) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
let ls: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
assert!(!lm && le && lo == "");
assert!(ls.contains(&*t_host_join(&sub, "self")));
assert!(ls.contains(&*t_host_join(&sub, "deep")));
assert!(ls.contains(&*up));
assert_eq!(rt::text::count(&ls, "File system loop found"), 3);
Ok(())
};
t_cleanup(&root);
end_173__
}
});
}

#[test]
fn p0_3_posix_bracket_classes_match_in_g_iglob_and_gitignore() {
rt::testing::check(|| {
{
let _layer_181 = rt::tasks::deterministic();
let _layer_182 = rt::sys::SystemFs::provide();
let _layer_183 = rt::sys::SystemProcess::provide();
let _layer_184 = EmptyEnv::provide();
let _layer_185 = rt::sys::stdio::Capture::provide();

let root: Str = t_fresh("b2_bgrep_p03")?;
let end_179__ = 'defer_179: {
let names: &[Str] = &[Str::lit("a.txt"), Str::lit("B.txt"), Str::lit("DEAD.txt"), Str::lit("abd.txt"), Str::lit("1.txt"), Str::lit("_x.txt"), Str::lit("x1.txt")];
for n in names.iter() {
match rt::sys::fs::write(&t_host_join(&root, n), &text("HIT\n")) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
}
let one: Str = rt::str_concat(&t_host_join(&root, "1.txt"), "\n");
// 1. `-g '[[:alpha:]]*'` keeps letter-initial names (rc 0), never `1.txt` or `_x.txt`.
let (m_a, e_a, out_a) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[[:alpha:]]*")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_a && !e_a);
assert!(out_a.contains(&*t_host_join(&root, "a.txt")));
assert!(out_a.contains(&*t_host_join(&root, "B.txt")));
assert!(out_a.contains(&*t_host_join(&root, "DEAD.txt")));
assert!(out_a.contains(&*t_host_join(&root, "x1.txt")));
assert!(!out_a.contains(&*t_host_join(&root, "1.txt")));
assert!(!out_a.contains(&*t_host_join(&root, "_x.txt")));
// 2. The other classes and both negations over the same fixture.
let (m_u, e_u, out_u) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[[:upper:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_u && !e_u);
assert!(out_u.contains(&*t_host_join(&root, "B.txt")) && out_u.contains(&*t_host_join(&root, "DEAD.txt")));
assert!(!out_u.contains(&*t_host_join(&root, "a.txt")));
let (m_d, e_d, out_d) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[[:digit:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_d && !e_d && out_d == one);
let (m_x, e_x, out_x) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[[:xdigit:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_x && !e_x);
assert!(out_x.contains(&*t_host_join(&root, "a.txt")) && out_x.contains(&*t_host_join(&root, "B.txt")));
assert!(out_x.contains(&*t_host_join(&root, "1.txt")));
assert!(!out_x.contains(&*t_host_join(&root, "_x.txt")) && !out_x.contains(&*t_host_join(&root, "x1.txt")));
let (m_n, e_n, out_n) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[![:digit:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_n && !e_n);
assert!(!out_n.contains(&*t_host_join(&root, "1.txt")) && out_n.contains(&*t_host_join(&root, "_x.txt")));
let (m_c, e_c, out_c) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[^[:alpha:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_c && !e_c);
assert!(out_c.contains(&*t_host_join(&root, "1.txt")) && out_c.contains(&*t_host_join(&root, "_x.txt")));
assert!(!out_c.contains(&*t_host_join(&root, "a.txt")));
let (m_p, e_p, out_p) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-g"), Str::lit("[[:word:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_p && !e_p);
assert!(out_p.contains(&*t_host_join(&root, "_x.txt")) && out_p.contains(&*t_host_join(&root, "x1.txt")));
// 3. `--iglob` folds the class: `[[:upper:]]*` also takes lowercase names.
let (m_i, e_i, out_i) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("--iglob"), Str::lit("[[:upper:]]*"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_i && !e_i);
assert!(out_i.contains(&*t_host_join(&root, "a.txt")) && out_i.contains(&*t_host_join(&root, "DEAD.txt")));
assert!(out_i.contains(&*t_host_join(&root, "x1.txt")));
assert!(!out_i.contains(&*t_host_join(&root, "1.txt")));
// 4. `.gitignore` runs through the same matcher.
match rt::sys::fs::make_dir_all(&t_host_join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, ".gitignore"), &text("[[:upper:]]*\n")) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
let (m_g, e_g, out_g) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_g && !e_g);
assert!(!out_g.contains("DEAD.txt") && !out_g.contains("B.txt"));
assert!(out_g.contains("abd.txt") && out_g.contains("a.txt"));
assert!(out_g.contains("1.txt") && out_g.contains("_x.txt") && out_g.contains("x1.txt"));
match rt::sys::fs::write(&t_host_join(&root, ".gitignore"), &text("[![:digit:]]*\n")) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
let (m_g2, e_g2, out_g2) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_179 Err(e.into()) };
assert!(m_g2 && !e_g2 && out_g2 == one);
Ok(())
};
t_cleanup(&root);
end_179__
}
});
}

#[test]
fn p1_6_directories_named_ignore_gitignore_rgignore_are_walked_quietly_rc_0() {
rt::testing::check(|| {
{
let _layer_187 = rt::tasks::deterministic();
let _layer_188 = rt::sys::SystemFs::provide();
let _layer_189 = rt::sys::SystemProcess::provide();
let _layer_190 = EmptyEnv::provide();
let _layer_191 = rt::sys::stdio::Capture::provide();

let root: Str = t_fresh("b2_bgrep_p16")?;
let end_186__ = 'defer_186: {
match rt::sys::fs::make_dir_all(&t_host_join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&root, ".ignore")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&root, ".gitignore")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&root, ".rgignore")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, ".ignore/kept.txt"), &text("HIT ignored-dir\n")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, ".gitignore/gi.txt"), &text("HIT gitignore-dir\n")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, ".rgignore/rg.txt"), &text("HIT rgignore-dir\n")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, "ok.txt"), &text("HIT plain\n")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
// `--files` succeeds quietly in every walker and still walks the three directories.
rt::sys::stdio::Capture::clear_stderr();
let (m1, e1, o1) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-."), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
assert!(m1 && !e1);
assert!(o1.contains("ok.txt") && o1.contains(&*t_host_path(".ignore/kept.txt")));
assert!(o1.contains(&*t_host_path(".gitignore/gi.txt")) && o1.contains(&*t_host_path(".rgignore/rg.txt")));
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), "");
rt::sys::stdio::Capture::clear_stderr();
let (m4, e4, o4) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-."), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
assert!(m4 && !e4 && o4.contains(&*t_host_path(".ignore/kept.txt")));
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), "");
rt::sys::stdio::Capture::clear_stderr();
let (mu, eu, ou) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("-."), Str::lit("--sort"), Str::lit("none")]) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
assert!(mu && !eu && ou.contains(&*t_host_path(".gitignore/gi.txt")));
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), "");
// A real search over the same tree is equally quiet.
rt::sys::stdio::Capture::clear_stderr();
let (ms, es, os) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("-."), Str::lit("--sort=path"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
assert!(ms && !es);
assert!(os.contains(&*t_host_path(".ignore/kept.txt")) && os.contains(&*t_host_path(".gitignore/gi.txt")));
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), "");
// A *file* named `.ignore` is still a rule source: its rule hides `hidden.txt`.
match rt::sys::fs::remove_tree(&rt::path::join(&root, ".ignore")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &text("hidden.txt\n")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "hidden.txt"), &text("HIT hidden\n")) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
let (mf, ef, of) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_186 Err(e.into()) };
assert!(mf && !ef);
assert!(!of.contains("hidden.txt") && of.contains("ok.txt"));
Ok(())
};
t_cleanup(&root);
end_186__
}
});
}

#[test]
fn v0_1_5_r1_path_separator_rewrites_every_printed_path() {
rt::testing::check(|| {
{
let _layer_193 = rt::tasks::deterministic();
let _layer_194 = rt::sys::SystemFs::provide();
let _layer_195 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sep")?;
let end_192__ = 'defer_192: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/b")) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
let p: Str = match t_text(&root, "a/b/c.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
let shown: Str = shown_path_in(rt::path::host_flavor(), p.as_bytes(), Some("\\".as_bytes()[0]));
assert!(shown.contains("a\\b\\c.txt"));
assert!(!shown.contains("a/b"));
// Normal output, `-l`, `--vimgrep`, and `--json` all carry the separator form.
let (h, out) = match t_search(&p, &[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("-H"), Str::lit("-n"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h.matched && out.len() as u64 == shown.len() as u64 + 10);
assert!(out.starts_with(&*shown));
assert!(out.contains(":1:needle\n"));
let (h_l, out_l) = match t_search(&p, &[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("-l"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_l.matched && out_l.starts_with(&*shown));
let (h_v, out_v) = match t_search(&p, &[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("--vimgrep"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_v.matched && out_v.starts_with(&*shown));
assert!(out_v.contains(":1:1:needle\n"));
// JSON keeps the file's real path: `--path-separator` is display-only there.
let (h_j, out_j) = match t_search(&p, &[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("--json"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_j.matched && out_j.contains(&*rt::text(&[&"\"path\":{\"text\":\"", &p, &"\"}"])));
assert!(!out_j.contains("a\\\\b\\\\c.txt"));
// A walked directory prints the same form for `-l` and `--files`.
let (m, out_dir) = match t_walk_hits(&root, &[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("-l"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(m && out_dir.contains(&*shown));
let (m_f, out_files) = match t_walk_hits(&root, &[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(m_f && out_files.contains(&*shown));
// `rg` takes exactly one byte: a longer separator is a usage error, while the empty value
// unsets a custom separator and restores `/` (rc 0).
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("ab"), Str::lit("needle")]));
let o_reset: Options = match t_opts(&[Str::lit("--path-separator"), Str::lit("\\"), Str::lit("--path-separator"), Str::new(), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
let reset_none: bool = match o_reset.path_separator {
None => true,
Some(_s) => false,
};
assert!(reset_none);
// `-U` block output and `--passthru --json` `begin`/`match` records carry the separator too.
let p_ml: Str = match t_text(&root, "a/b/ml.txt", "foo\nbar\n") { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
let shown_ml: Str = shown_path_in(rt::path::host_flavor(), p_ml.as_bytes(), Some("\\".as_bytes()[0]));
let (h_ml, out_ml) = match t_search(&p_ml, &[Str::lit("-U"), Str::lit("--path-separator"), Str::lit("\\"), Str::lit("-H"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_ml.matched && out_ml.starts_with(&*shown_ml));
let (h_pj, out_pj) = match t_search(&p, &[Str::lit("--passthru"), Str::lit("--json"), Str::lit("--path-separator"), Str::lit("\\"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_pj.matched && out_pj.contains(&*rt::text(&[&"\"path\":{\"text\":\"", &p, &"\"}"])));
assert!(!out_pj.contains("a\\\\b\\\\c.txt"));
// The default leaves every `/` alone.
let (h_d, out_d) = match t_search(&p, &[Str::lit("-H"), Str::lit("-n"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_192 Err(e.into()) };
assert!(h_d.matched && out_d == rt::text(&[&p, &":1:needle\n"]));
Ok(())
};
t_cleanup(&root);
end_192__
}
});
}

#[test]
fn v0_1_5_r1_sort_path_composes_with_path_separator() {
rt::testing::check(|| {
{
let _layer_197 = rt::tasks::deterministic();
let _layer_198 = rt::sys::SystemFs::provide();
let _layer_199 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sepsort")?;
let end_196__ = 'defer_196: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "z")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "a")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
let pb: Str = match t_text(&root, "z/b.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
let pa: Str = match t_text(&root, "a/a.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
let shown_a: Str = shown_path_in(rt::path::host_flavor(), pa.as_bytes(), Some("\\".as_bytes()[0]));
let shown_b: Str = shown_path_in(rt::path::host_flavor(), pb.as_bytes(), Some("\\".as_bytes()[0]));
// Sorting and path rewriting must agree on one order, and both must print the same bytes.
let (m, out) = match t_walk_hits(&root, &[Str::lit("--sort"), Str::lit("path"), Str::lit("--path-separator"), Str::lit("\\"), Str::lit("-l"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert!(m && out == rt::text(&[&shown_a, &"\n", &shown_b, &"\n"]));
let (mf, out_f) = match t_walk_hits(&root, &[Str::lit("--sort"), Str::lit("path"), Str::lit("--path-separator"), Str::lit("\\"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert!(mf && out_f == rt::text(&[&shown_a, &"\n", &shown_b, &"\n"]));
Ok(())
};
t_cleanup(&root);
end_196__
}
});
}

#[test]
fn v0_1_5_r1_sort_sortr_modified_order_files_by_mtime_ties_broken_by_path() {
rt::testing::check(|| {
{
let _layer_201 = rt::tasks::deterministic();
let _layer_202 = rt::sys::SystemFs::provide();
let _layer_203 = rt::sys::SystemProcess::provide();
let _layer_204 = rt::sys::SystemEnv::provide();
let _layer_205 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sort")?;
let end_200__ = 'defer_200: {
let pa: Str = match t_text(&root, "a.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let pb: Str = match t_text(&root, "b.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let pc: Str = match t_text(&root, "c.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
match flags_touch(&pa, "202001010000") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
match flags_touch(&pb, "202101010000") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
match flags_touch(&pc, "202201010000") { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
let opts: Options = match t_opts(&[Str::lit("--sort"), Str::lit("modified"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(matches!(opts.sort_mode.key(), SortKey::Modified));
assert!(!opts.sort_mode.reverse() && opts.is_sorted() && opts.sorts_by_time());
let opts_r: Options = match t_opts(&[Str::lit("--sortr"), Str::lit("modified"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(matches!(opts_r.sort_mode.key(), SortKey::Modified) && opts_r.sort_mode.reverse());
let opts_a: Options = match t_opts(&[Str::lit("--sort"), Str::lit("accessed"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(matches!(opts_a.sort_mode.key(), SortKey::Accessed));
let opts_c: Options = match t_opts(&[Str::lit("--sort=created"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(matches!(opts_c.sort_mode.key(), SortKey::Created));
assert!(t_parse_fails(&[Str::lit("--sort"), Str::lit("size"), Str::lit("needle")]));
let (m, out) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(m && out == rt::text(&[&pa, &":needle\n", &pb, &":needle\n", &pc, &":needle\n"]));
let (mr, out_r) = match flags_sorted(&vec![Str::lit("--sortr"), Str::lit("modified"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(mr && out_r == rt::text(&[&pc, &":needle\n", &pb, &":needle\n", &pa, &":needle\n"]));
// `--files` takes the same order and prints each path once.
let (mf, out_f) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("--files"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_200 Err(e.into()) };
assert!(mf && out_f == rt::text(&[&pa, &"\n", &pb, &"\n", &pc, &"\n"]));
Ok(())
};
t_cleanup(&root);
end_200__
}
});
}

#[test]
fn v0_1_5_r1_stat_time_and_sort_sortr_accessed_created_order_by_distinct_non_lexical_timestamps() {
rt::testing::check(|| {
// 1. Unit check: stat_time reads distinct (atime, mtime, created) slots on every target.
let n: StatLayout = rt::sys::stat_layout();
let mut st: CStat = rt::sys::zero_stat();
st.words[n.atime_at as usize] = 1_100;
st.words[(n.atime_at + 1) as usize] = 111;
st.words[n.mtime_at as usize] = 2_200;
st.words[(n.mtime_at + 1) as usize] = 222;
st.words[n.ctime_at as usize] = 3_300;
st.words[(n.ctime_at + 1) as usize] = 333;
if cfg!(target_os = "macos") {
st.words[(n.mtime_at + 4) as usize] = 4_400;
st.words[(n.mtime_at + 5) as usize] = 444;
}
let (as_, an) = stat_time(st, SortKey::Accessed);
let (ms, mn) = stat_time(st, SortKey::Modified);
let (cs, cn) = stat_time(st, SortKey::Created);
assert!(as_ == 1_100 && an == 111);
assert!(ms == 2_200 && mn == 222);
let want_cs: i64 = if cfg!(target_os = "macos") {
4_400
} else {
3_300
};
let want_cn: i64 = if cfg!(target_os = "macos") {
444
} else {
333
};
assert!(cs == want_cs && cn == want_cn);
assert!(as_ != ms && ms != cs && as_ != cs);
// 2. Live filesystem sort with three mutually distinct orders:
//    created:  b (2020) < c (2021) < a (2022)
//    modified: a (2023) < b (2024) < c (2025)
//    accessed: c (2020) < a (2021) < b (2022)
{
let _layer_207 = rt::tasks::deterministic();
let _layer_208 = rt::sys::SystemFs::provide();
let _layer_209 = rt::sys::SystemProcess::provide();
let _layer_210 = rt::sys::SystemEnv::provide();
let _layer_211 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sort_ac")?;
let end_206__ = 'defer_206: {
let pa: Str = match t_text(&root, "a.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let pb: Str = match t_text(&root, "b.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let pc: Str = match t_text(&root, "c.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
match flags_stamp_times(&pa, "202201010000", "202301010000", "202106010000") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
match flags_stamp_times(&pb, "202001010000", "202401010000", "202206010000") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
match flags_stamp_times(&pc, "202101010000", "202501010000", "202006010000") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let (ma, out_a) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("accessed"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
assert!(ma && out_a == rt::text(&[&pc, &":needle\n", &pa, &":needle\n", &pb, &":needle\n"]));
// Re-stamp before --sortr so filesystems with relatime/strict atime cannot drift after reading.
match flags_stamp_times(&pa, "202201010000", "202301010000", "202106010000") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
match flags_stamp_times(&pb, "202001010000", "202401010000", "202206010000") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
match flags_stamp_times(&pc, "202101010000", "202501010000", "202006010000") { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let (mar, out_ar) = match flags_sorted(&vec![Str::lit("--sortr"), Str::lit("accessed"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
assert!(mar && out_ar == rt::text(&[&pb, &":needle\n", &pa, &":needle\n", &pc, &":needle\n"]));
// Verify --sort created & --sortr created on platforms with writable birth/creation time (macOS & Windows).
let created_ok: bool = if cfg!(target_os = "linux") {
true
} else {
let (mc, out_c) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("created"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
let (mcr, out_cr) = match flags_sorted(&vec![Str::lit("--sortr"), Str::lit("created"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_206 Err(e.into()) };
mc && out_c == rt::text(&[&pb, &":needle\n", &pc, &":needle\n", &pa, &":needle\n"]) && mcr && out_cr == rt::text(&[&pa, &":needle\n", &pc, &":needle\n", &pb, &":needle\n"])
};
assert!(created_ok);
Ok(())
};
t_cleanup(&root);
end_206__
}
});
}

#[test]
fn v0_1_5_r1_time_sort_compares_sec_nsec_and_does_not_follow_symlinks_without_l() {
rt::testing::check(|| {
{
let _layer_213 = rt::tasks::deterministic();
let _layer_214 = rt::sys::SystemFs::provide();
let _layer_215 = rt::sys::SystemProcess::provide();
let _layer_216 = rt::sys::SystemEnv::provide();
let _layer_217 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sort2")?;
let end_212__ = 'defer_212: {
let pa: Str = match t_text(&root, "a.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
let pb: Str = match t_text(&root, "b.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
let pl: Str = t_host_join(&root, "link.txt");
let has_link: bool = match t_link_file(&pa, &pl) { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
match flags_touch(&pa, "202001010000") { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
match flags_touch(&pb, "202201010000") { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
// `(sec, nsec)` is two `i64`s: the same seconds order by nanoseconds, never by overflow.
let e1: SortEntry = SortEntry { path: path_bytes(b"a"), origin: PathOrigin::Walked, when_sec: 5, when_nsec: 900_000_000 };
let e2: SortEntry = SortEntry { path: path_bytes(b"b"), origin: PathOrigin::Walked, when_sec: 6, when_nsec: 1 };
let e3: SortEntry = SortEntry { path: path_bytes(b"c"), origin: PathOrigin::Walked, when_sec: 6, when_nsec: 0 };
assert!(matches!(time_entry_cmp(&e1, &e2), Ordering::Less));
assert!(matches!(time_entry_cmp(&e2, &e3), Ordering::Greater));
// Without `-L` the walker never yields the symlink, so the time sort never stats or lists it.
let (m, out) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
assert!(m && out == rt::text(&[&pa, &":needle\n", &pb, &":needle\n"]));
assert!(!out.contains("link.txt"));
let link_ok: bool = if has_link {
let (ml, out_l) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("-L"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
ml && out_l.contains(&*pl) && out_l.contains(&*pa)
} else {
true
};
assert!(link_ok);
Ok(())
};
t_cleanup(&root);
end_212__
}
});
}

#[test]
fn v0_1_5_r1_no_glob_case_insensitive_field_context_separator_and_hyperlink_format() {
rt::testing::check(|| {
{
let _layer_219 = rt::tasks::deterministic();
let _layer_220 = rt::sys::SystemFs::provide();
let _layer_221 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_glob")?;
let end_218__ = 'defer_218: {
// `--glob-case-insensitive` then `--no-glob-case-insensitive`: the last flag wins.
let o_ci: Options = match t_opts(&[Str::lit("--glob-case-insensitive"), Str::lit("-g"), Str::lit("*.TXT"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(o_ci.globs[0].case_insensitive);
let o_cs: Options = match t_opts(&[Str::lit("--glob-case-insensitive"), Str::lit("--no-glob-case-insensitive"), Str::lit("-g"), Str::lit("*.TXT"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(!o_cs.globs[0].case_insensitive && o_cs.no_glob_case_insensitive);
let o_back: Options = match t_opts(&[Str::lit("--no-glob-case-insensitive"), Str::lit("--glob-case-insensitive"), Str::lit("-g"), Str::lit("*.TXT"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(o_back.globs[0].case_insensitive);
// `--field-context-separator` replaces the `-` on context lines only (rg: `3|three`).
let p: Str = match t_text(&root, "fcs.txt", "one\ntwo needle\nthree\n") { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
let (h, out) = match t_search(&p, &[Str::lit("-I"), Str::lit("-n"), Str::lit("-A1"), Str::lit("--field-context-separator"), Str::lit("|"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(h.matched && out == "2:two needle\n3|three\n");
let (h_both, out_both) = match t_search(&p, &[Str::lit("-I"), Str::lit("-n"), Str::lit("-A1"), Str::lit("--field-context-separator"), Str::lit("|"), Str::lit("--field-match-separator"), Str::lit("#"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(h_both.matched && out_both == "2#two needle\n3|three\n");
// `--hyperlink-format none` adds nothing; `default` wraps the path in OSC-8 `file://`.
let (h_n, out_n) = match t_search(&p, &[Str::lit("--color"), Str::lit("always"), Str::lit("--hyperlink-format"), Str::lit("none"), Str::lit("-l"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(h_n.matched && !out_n.contains("8;;"));
let (h_hl, out_hl) = match t_search(&p, &[Str::lit("--color"), Str::lit("always"), Str::lit("--hyperlink-format"), Str::lit("default"), Str::lit("-l"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_218 Err(e.into()) };
assert!(h_hl.matched && out_hl.contains("file://"));
assert!(out_hl.contains("8;;"));
Ok(())
};
t_cleanup(&root);
end_218__
}
});
}

pub(crate) fn t_search_bytes(path: &str, args: &[Str], origin: PathOrigin) -> Result<(FileHit, Bytes), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
if matches!(shape, Shape::Context) {
Ctx::begin_file(&mut ctx);
}
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, color, origin, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, sink))
}

pub(crate) fn assert_unescape_sep(raw: &str, want: &[u8]) {
let got: Bytes = unescape_field_sep(raw);
assert!(&got == want);
let (last, n): (u8, u64) = unescape_sep(raw);
assert_eq!(n, want.len() as u64);
assert_eq!(last, (if want.is_empty() {
0
} else {
want[want.len() - 1]
}));
}

pub(crate) fn assert_slice_bytes(args: &[Str], data: &[u8], path: &str, want: &[u8]) -> Result<(), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
if matches!(shape, Shape::Context) {
Ctx::begin_file(&mut ctx);
}
let mut sink: Bytes = Bytes::new();
let paint: Paint = make_paint(path.as_bytes(), &opts, color, shape);
let _ = search_slice(path.as_bytes(), &opts, &e, color, data, BinaryCheck::Checked, &mut sink, &mut ctx, &paint, shape).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
assert!(&sink == want);
Ok(())
}

pub(crate) fn check_bad_utf8_fails(args: &[Bytes]) -> bool {
match 'try_222: {
match check_argv_utf8_cli(args, 0) { Ok(v) => v, Err(e) => break 'try_222 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, }
}

#[test]
fn issue_999_field_match_separator_and_field_context_separator_unescape_like_ripgrep() {
rt::testing::check(|| {
// 1. Escapes, literals, raw hex bytes (including invalid UTF-8), and malformed \x rules.
assert_unescape_sep("", b"");
assert_unescape_sep(" :: ", b" :: ");
assert_unescape_sep("\\t", b"\t");
assert_unescape_sep("\\n", b"\n");
assert_unescape_sep("\\r", b"\r");
assert_unescape_sep("\\0", b"\x00");
assert_unescape_sep("\\\\", b"\\");
assert_unescape_sep("\\\\t", b"\\t");
assert_unescape_sep("\\\\\\t", b"\\\t");
assert_unescape_sep("\\", b"\\");
assert_unescape_sep("\\x3b", b";");
assert_unescape_sep("\\x3B", b";");
assert_unescape_sep("\\x00", b"\x00");
assert_unescape_sep("\\x7f", b"\x7f");
assert_unescape_sep("\\x80", b"\x80");
assert_unescape_sep("\\xff", b"\xff");
assert_unescape_sep("\\xFF", b"\xff");
assert_unescape_sep("\\xc3\\xa9", b"\xc3\xa9");
assert_unescape_sep("\\xc3x", b"\xc3x");
assert_unescape_sep("\\t\\x80\\x3b", b"\t\x80;");
assert_unescape_sep("\\07", b"\x007");
assert_unescape_sep("\\00", b"\x000");
assert_unescape_sep("\\a\\b\\e\\f\\v\\q\\X3b\\u003b\\u{3b}\\:\\-", b"\\a\\b\\e\\f\\v\\q\\X3b\\u003b\\u{3b}\\:\\-");
assert_unescape_sep("\\é", b"\\\xc3\xa9");
// Malformed \x consumes failed nibble byte(s) before resuming (bstr::unescape_bytes).
assert_unescape_sep("\\x", b"\\x");
assert_unescape_sep("\\x3", b"\\x3");
assert_unescape_sep("\\x3g", b"\\x3g");
assert_unescape_sep("\\xg3", b"\\xg3");
assert_unescape_sep("\\x\\t", b"\\x\\t");
assert_unescape_sep("\\x\\\\", b"\\x\\\\");
assert_unescape_sep("\\x\\\\t", b"\\x\\\t");
assert_unescape_sep("\\x\\\\\\t", b"\\x\\\\t");
assert_unescape_sep("\\x\\x3b", b"\\x\\x3b");
assert_unescape_sep("\\x\\\\x3b", b"\\x\\;");
assert_unescape_sep("\\x3\\t", b"\\x3\\t");
assert_unescape_sep("\\x3\\\\", b"\\x3\\\\");
assert_unescape_sep("\\x3\\\\t", b"\\x3\\\t");
assert_unescape_sep("\\x3\\x3b", b"\\x3\\x3b");
assert_unescape_sep("\\x3\\\\x3b", b"\\x3\\;");
assert_unescape_sep("\\xg\\t", b"\\xg\t");
assert_unescape_sep("\\xg\\x3b", b"\\xg;");
assert_unescape_sep("\\xé\\t", b"\\x\xc3\xa9\t");
assert_unescape_sep("\\x3é\\t", b"\\x3\xc3\xa9\t");
let bad_ps1: Result<Options, Fault> = t_opts(&[Str::lit("--path-separator"), Str::lit("\\x\\t"), Str::lit("x")]);
match bad_ps1 {
Err(Fault::Usage(msg)) => { assert!(msg.contains("4 bytes")); },
_ => { assert!(false); },
}
let bad_ps2: Result<Options, Fault> = t_opts(&[Str::lit("--path-separator"), Str::lit("\\x3\\t"), Str::lit("x")]);
match bad_ps2 {
Err(Fault::Usage(msg)) => { assert!(msg.contains("5 bytes")); },
_ => { assert!(false); },
}
// 2. Raw non-UTF-8 argv bytes are rejected (only escape sequences produce invalid UTF-8).
assert!(check_bad_utf8_fails(&[heme_cli::raw_arg("--field-match-separator", &[]), heme_cli::raw_arg("", &[0x80]), heme_cli::raw_arg("x", &[])]));
assert!(check_bad_utf8_fails(&[heme_cli::raw_arg("--field-match-separator=", &[0x80]), heme_cli::raw_arg("x", &[])]));
assert!(check_bad_utf8_fails(&[heme_cli::raw_arg("--field-context-separator", &[]), heme_cli::raw_arg("", &[0xff]), heme_cli::raw_arg("x", &[])]));
assert!(check_bad_utf8_fails(&[heme_cli::raw_arg("--field-context-separator=", &[0xff]), heme_cli::raw_arg("x", &[])]));
// 3. Defaults, empty, last-wins, `=` syntax, and copy_options preservation.
let o_def: Options = t_opts(&[Str::lit("x")])?;
assert!(!o_def.field_sep.custom && !o_def.field_context_sep.custom);
assert!(field_sep_bytes(&o_def) == b":");
assert!(field_context_sep_bytes(&o_def) == b"-");
let o_empty: Options = t_opts(&[Str::lit("--field-match-separator"), Str::lit("\\t"), Str::lit("--field-match-separator="), Str::lit("--field-context-separator="), Str::lit("x")])?;
assert!(o_empty.field_sep.custom && o_empty.field_context_sep.custom);
assert!(field_sep_bytes(&o_empty) == b"");
assert!(field_context_sep_bytes(&o_empty) == b"");
let o_raw: Options = t_opts(&[Str::lit("--field-match-separator=\\t\\x80"), Str::lit("--field-context-separator"), Str::lit("\\xff"), Str::lit("x")])?;
let o_cp: Options = copy_options(&o_raw);
assert!(field_sep_bytes(&o_cp) == b"\t\x80");
assert!(field_context_sep_bytes(&o_cp) == b"\xff");
// 4. Byte-exact rendering across output modes (never coerced through UTF-8 `str`).
assert_slice_bytes(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-B1"), Str::lit("x")], b"a\nx\n", "F", b"1-a\n2:x\n")?;
assert_slice_bytes(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-B1"), Str::lit("--field-context-separator"), Str::lit("\\x3b"), Str::lit("--field-match-separator"), Str::lit("\\t"), Str::lit("x")], b"a\nx\n", "F", b"1;a\n2\tx\n")?;
assert_slice_bytes(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-B1"), Str::lit("--field-context-separator="), Str::lit("--field-match-separator="), Str::lit("x")], b"a\nx\n", "F", b"1a\n2x\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("-C1"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("--field-context-separator"), Str::lit("\\xff"), Str::lit("x")], b"a\nx\nb\n", "F", b"F\xff1\xffa\nF\x802\x80x\nF\xff3\xffb\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("x")], b"a\nx\n", "F", b"F\x802\x80x\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("--field-match-separator"), Str::lit("\\0"), Str::lit("x")], b"a\nx\n", "F", b"F\x002\x00x\n")?;
assert_slice_bytes(&[Str::lit("-I"), Str::lit("-n"), Str::lit("--field-match-separator"), Str::lit("\\x00"), Str::new()], b"a\nb\n", "F", b"1\x00a\n2\x00b\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("-o"), Str::lit("--field-match-separator"), Str::lit("\\x00"), Str::lit("x")], b"a\nx\n", "F", b"F\x002\x00x\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("-o"), Str::lit("-C1"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("--field-context-separator"), Str::lit("\\xff"), Str::lit("x")], b"a\nx\nb\n", "F", b"F\xff1\xffa\nF\x802\x80x\nF\xff3\xffb\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("-v"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("x")], b"a\nx\nb\n", "F", b"F\x801\x80a\nF\x803\x80b\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("-v"), Str::lit("--field-match-separator"), Str::lit("\\t\\x80"), Str::lit("xx")], b"a\nxx\nb\n", "F", b"F\t\x801\t\x80a\nF\t\x803\t\x80b\n")?;
assert_slice_bytes(&[Str::lit("--vimgrep"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("x")], b"a\nx\n", "F", b"F\x802\x801\x80x\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("--passthru"), Str::lit("--field-match-separator"), Str::lit("\\t"), Str::lit("--field-context-separator"), Str::lit("\\x3b"), Str::lit("x")], b"a\nx\nb\n", "F", b"F;1;a\nF\t2\tx\nF;3;b\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("-U"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("x")], b"a\nx\n", "F", b"F\x802\x80x\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-0"), Str::lit("-n"), Str::lit("-C1"), Str::lit("--field-match-separator"), Str::lit("\\t"), Str::lit("--field-context-separator"), Str::lit("\\x3b"), Str::lit("x")], b"a\nx\nb\n", "F", b"F\x001;a\nF\x002\tx\nF\x003;b\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("--heading"), Str::lit("-C1"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("--field-context-separator"), Str::lit("\\xff"), Str::lit("x")], b"a\nx\nb\n", "F", b"F\n1\xffa\n2\x80x\n3\xffb\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-c"), Str::lit("--field-match-separator"), Str::lit("\\t"), Str::lit("x")], b"a\nx\n", "F", b"F:1\n")?;
assert_slice_bytes(&[Str::lit("-H"), Str::lit("-n"), Str::lit("--color"), Str::lit("always"), Str::lit("--field-match-separator"), Str::lit("\\x80"), Str::lit("x")], b"a\nx\n", "F", b"\x1b[0m\x1b[35mF\x1b[0m\x80\x1b[0m\x1b[32m2\x1b[0m\x80\x1b[0m\x1b[1m\x1b[31mx\x1b[0m\n")?;
assert_slice_bytes(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-B1"), Str::lit("--field-context-separator"), Str::lit("\\x3\\t"), Str::lit("--field-match-separator"), Str::lit("\\x\\\\"), Str::lit("x")], b"a\nx\n", "F", b"1\\x3\\ta\n2\\x\\\\x\n")?;
// 5. File search path and unescaped length bound in explicit parallel gate.
{
let _layer_225 = rt::tasks::deterministic();
let _layer_226 = rt::sys::SystemFs::provide();
let _layer_227 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "bgrep_issue999")?;
let end_223__ = 'defer_223: {
let p: Str = match t_text(&root, "in.txt", "a\nx\nb\n") { Ok(v) => v, Err(e) => break 'defer_223 Err(e.into()) };
let (hf, outf) = match t_search_bytes(&p, &[Str::lit("-I"), Str::lit("-n"), Str::lit("-C1"), Str::lit("--field-context-separator"), Str::lit("\\x3b"), Str::lit("--field-match-separator"), Str::lit("\\t\\x80"), Str::lit("x")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_223 Err(e.into()) };
assert!(hf.matched && &outf == b"1;a\n2\t\x80x\n3;b\n");
let mut roots: Vec<Bytes> = Vec::with_capacity(16);
for _ in 0u64..16 {
roots.push(path_bytes(p.as_bytes()));
}
let mut ok8: Options = match t_opts(&[Str::lit("-H"), Str::lit("--no-messages"), Str::lit("--no-ignore"), Str::lit("--field-match-separator"), Str::lit("\\t\\t\\t\\t\\t\\t\\t\\t"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_223 Err(e.into()) };
ok8.roots = rt::clone_vec(&roots);
assert!(can_par_explicit_roots(&ok8, false, 4, SinkMode::Buffer));
let mut bad9: Options = match t_opts(&[Str::lit("-H"), Str::lit("--no-messages"), Str::lit("--no-ignore"), Str::lit("--field-match-separator"), Str::lit("\\t\\t\\t\\t\\t\\t\\t\\t\\t"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_223 Err(e.into()) };
bad9.roots = roots;
assert!(!can_par_explicit_roots(&bad9, false, 4, SinkMode::Buffer));
Ok(())
};
t_cleanup(&root);
end_223__
}
});
}

#[test]
fn v0_1_5_r1_stats_prints_nothing_under_files_and_counts_pre_inversion_for_files_without_match() {
rt::testing::check(|| {
{
let _layer_229 = rt::tasks::deterministic();
let _layer_230 = rt::sys::SystemFs::provide();
let _layer_231 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_stats")?;
let end_228__ = 'defer_228: {
let p_hit: Str = match t_text(&root, "hit.txt", "needle\nneedle\n") { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
let p_miss: Str = match t_text(&root, "miss.txt", "nothing\n") { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
// `rg --files --stats` lists files and prints no totals block.
let o_files: Options = match t_opts(&[Str::lit("--files"), Str::lit("--stats"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
let mut sink_files: Bytes = Bytes::new();
push_run_summary(&mut sink_files, &o_files, Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, 1000);
assert_eq!(sink_files.len() as u64, 0);
// A file that held matches is still one that "contained matches".
let (h_hit, out_hit) = match t_search(&p_hit, &[Str::lit("-I"), Str::lit("--files-without-match"), Str::lit("--stats"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
assert!(!h_hit.matched && h_hit.matched_lines == 2 && out_hit.is_empty());
let (h_miss, out_miss) = match t_search(&p_miss, &[Str::lit("--files-without-match"), Str::lit("--stats"), Str::lit("needle")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
assert!(h_miss.matched && out_miss.len() as u64 == p_miss.len() as u64 + 1);
assert!(out_miss.starts_with(&*p_miss));
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let _ = record_hit(&mut totals, h_hit);
let _ = record_hit(&mut totals, h_miss);
assert_eq!(totals.matched_files, 1);
assert_eq!(totals.lines, 2);
assert_eq!(totals.searches, 2);
let o_wo: Options = match t_opts(&[Str::lit("--files-without-match"), Str::lit("--stats"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
let mut sink: Bytes = Bytes::new();
push_run_summary(&mut sink, &o_wo, totals, 1000);
let stats: Str = rt::text::from_utf8_lossy(&sink);
assert!(stats.contains("1 files contained matches"));
assert!(stats.contains("2 files searched"));
// `--files-without-match` without `--stats` still prints only the missing path.
let (m, out) = match t_walk_hits(&root, &[Str::lit("--files-without-match"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
assert!(m && out.len() as u64 == p_miss.len() as u64 + 1);
assert!(out.starts_with(&*p_miss));
Ok(())
};
t_cleanup(&root);
end_228__
}
});
}

#[test]
fn v0_1_5_r1_r3_sort_modified_keeps_the_walk_s_globs_same_filters_as_a_search() {
rt::testing::check(|| {
{
let _layer_233 = rt::tasks::deterministic();
let _layer_234 = rt::sys::SystemFs::provide();
let _layer_235 = rt::sys::SystemProcess::provide();
let _layer_236 = rt::sys::SystemEnv::provide();
let _layer_237 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sortglob")?;
let end_232__ = 'defer_232: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "keep")) { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
let p_top: Str = match t_text(&root, "top.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
let p_sub: Str = match t_text(&root, "sub/inner.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
let p_keep: Str = match t_text(&root, "keep/inner.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
match flags_touch(&p_top, "202001010000") { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
match flags_touch(&p_sub, "202101010000") { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
match flags_touch(&p_keep, "202201010000") { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
// A time sort collects through a `--files` walk, so `-g '!sub/'` has to drop `sub/` there.
let (ms, out_s) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("-g"), Str::lit("!sub/"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
assert!(ms && out_s.contains(&*p_top) && out_s.contains(&*p_keep));
assert!(!out_s.contains(&*p_sub));
// The plain walk filters the same set, so sorted and walked runs agree on what was searched.
let (mw, out_w) = match flags_dir_filtered(&root, &vec![Str::lit("-g"), Str::lit("!sub/"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
assert!(mw && out_w.contains(&*p_top) && out_w.contains(&*p_keep));
assert!(!out_w.contains(&*p_sub));
let (mf, out_f) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("--files"), Str::lit("-g"), Str::lit("!sub/"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_232 Err(e.into()) };
assert!(mf && out_f.contains(&*p_keep) && !out_f.contains(&*p_sub));
Ok(())
};
t_cleanup(&root);
end_232__
}
});
}

#[test]
fn v0_1_5_r1_r4_sort_modified_keeps_t_positive_g_and_ignore_file() {
rt::testing::check(|| {
{
let _layer_239 = rt::tasks::deterministic();
let _layer_240 = rt::sys::SystemFs::provide();
let _layer_241 = rt::sys::SystemProcess::provide();
let _layer_242 = rt::sys::SystemEnv::provide();
let _layer_243 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_sortkeep")?;
let end_238__ = 'defer_238: {
let p_rs: Str = match t_text(&root, "a.rs", "needle\n") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
let p_txt: Str = match t_text(&root, "b.txt", "needle\n") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
let p_skip: Str = match t_text(&root, "skip.rs", "needle\n") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
match flags_touch(&p_rs, "202001010000") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
match flags_touch(&p_txt, "202101010000") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
match flags_touch(&p_skip, "202201010000") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
// A time sort collects through `--files` mode, so its `Options` copy must carry the walk
// filters: `-t rs` and a positive `-g '*.rs'` both drop the `.txt` file there.
let (m_t, out_t) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("-t"), Str::lit("rs"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
assert!(m_t && out_t == rt::text(&[&p_rs, &":needle\n", &p_skip, &":needle\n"]));
let (m_g, out_g) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("-g"), Str::lit("*.rs"), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
assert!(m_g && out_g == rt::text(&[&p_rs, &":needle\n", &p_skip, &":needle\n"]));
// `--ignore-file` has to reach the collect walk too, exactly as it does a plain search.
let ig: Str = match t_text(&root, "ig", "skip.rs\n") { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
let (m_i, out_i) = match flags_sorted(&vec![Str::lit("--sort"), Str::lit("modified"), Str::lit("--ignore-file"), ig.clone(), Str::lit("needle"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
assert!(m_i && out_i == rt::text(&[&p_rs, &":needle\n", &p_txt, &":needle\n"]));
// Sorted, because an unsorted walk answers in readdir order (this box's is not alphabetical)
// and the assertion pins the filter's effect, not the filesystem's entry order.
let (m_w, out_w) = match flags_dir_filtered(&root, &vec![Str::lit("--sort"), Str::lit("path"), Str::lit("--ignore-file"), ig, Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_238 Err(e.into()) };
assert!(m_w && out_w == rt::text(&[&p_rs, &":needle\n", &p_txt, &":needle\n"]));
Ok(())
};
t_cleanup(&root);
end_238__
}
});
}

#[test]
fn p1_no_ignore_dot_exclude_global_files_reach_every_walker() {
rt::testing::check(|| {
{
let _layer_248 = rt::tasks::deterministic();
let _layer_249 = rt::sys::SystemFs::provide();
let _layer_250 = rt::sys::SystemProcess::provide();
let _layer_251 = rt::sys::SystemStdio::provide();
let _layer_252 = JFHome::provide();

let home: Str = Str::lit("/tmp/b2_bgrep_jf_home");
let _ = match 'try_244: {
match rt::sys::fs::remove_tree(&home) { Ok(v) => v, Err(e) => break 'try_244 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
let end_245__ = 'defer_245: {
match rt::sys::fs::make_dir_all(&t_host_join(&home, ".config/git")) { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) };
match config_put(&t_host_join(&home, ".config/git/ignore"), "d.txt\n") { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) };
let root: Str = match t_fresh("b2_bgrep_jf_ign") { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) };
let end_246__ = 'defer_246: {
match rt::sys::fs::make_dir_all(&t_host_join(&root, ".git/info")) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
match config_put(&t_host_join(&root, ".git/info/exclude"), "c.txt\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
match config_put(&t_host_join(&root, ".ignore"), "b.txt\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
let a: Str = t_host_join(&root, "a.txt");
let b: Str = t_host_join(&root, "b.txt");
let c: Str = t_host_join(&root, "c.txt");
let d: Str = t_host_join(&root, "d.txt");
match config_put(&a, "x\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
match config_put(&b, "x\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
match config_put(&c, "x\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
match config_put(&d, "x\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
// Default: .ignore hides b, .git/info/exclude hides c, the global gitignore hides d.
let def: Str = match config_files_par(&root, &vec![Str::lit("--files")], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(def.contains(&*a));
assert!(!def.contains(&*b) && !def.contains(&*c) && !def.contains(&*d));
// Each switch revives exactly its own source, on the parallel walk...
let nodot: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-dot")], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(nodot.contains(&*b) && !nodot.contains(&*c) && !nodot.contains(&*d));
let noexcl: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-exclude")], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(noexcl.contains(&*c) && !noexcl.contains(&*b) && !noexcl.contains(&*d));
let noglob: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-global")], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(noglob.contains(&*d) && !noglob.contains(&*b) && !noglob.contains(&*c));
// ...on the sequential (-j 1) walk...
let seq: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-dot")], 1) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(seq.contains(&*b) && !seq.contains(&*c) && !seq.contains(&*d));
// ...on the unsorted multi-root walk...
let uns: Str = match config_files_unsorted(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-exclude")]) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(uns.contains(&*c) && !uns.contains(&*b) && !uns.contains(&*d));
// ...and on the --sort modified collection that feeds the time-sorted search.
let tmod: Str = match config_files_time(&root, &vec![Str::lit("--files"), Str::lit("--sort=modified"), Str::lit("--no-ignore-global"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(tmod.contains(&*d) && !tmod.contains(&*b) && !tmod.contains(&*c));
// --no-ignore-files drops --ignore-file rules even when the rule arrives first.
let rules: Str = t_host_join(&root, "custom.ign");
match config_put(&rules, "a.txt\n") { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
let with_rules: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-dot"), Str::lit("--no-ignore-exclude"), Str::lit("--no-ignore-global"), Str::lit("--ignore-file"), rules.clone()], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(with_rules.contains(&*b) && !with_rules.contains(&*a));
let no_rules: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-dot"), Str::lit("--no-ignore-exclude"), Str::lit("--no-ignore-global"), Str::lit("--no-ignore-files"), Str::lit("--ignore-file"), rules.clone()], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(no_rules.contains(&*a) && no_rules.contains(&*b));
// `--no-ignore-parent` rebuilds the root ignore state: the `--ignore-file` switches ride
// along, so the rules still apply and `--no-ignore-files` still drops them.
let np_on: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-dot"), Str::lit("--no-ignore-exclude"), Str::lit("--no-ignore-global"), Str::lit("--no-ignore-parent"), Str::lit("--ignore-file"), rules.clone()], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(np_on.contains(&*b) && !np_on.contains(&*a));
let np_off: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-dot"), Str::lit("--no-ignore-exclude"), Str::lit("--no-ignore-global"), Str::lit("--no-ignore-parent"), Str::lit("--no-ignore-files"), Str::lit("--ignore-file"), rules.clone()], 2) { Ok(v) => v, Err(e) => break 'defer_246 Err(e.into()) };
assert!(np_off.contains(&*a) && np_off.contains(&*b));
Ok(())
};
t_cleanup(&root);
end_246__
};
{
let _ = match 'try_247: {
match rt::sys::fs::remove_tree(&home) { Ok(v) => v, Err(e) => break 'try_247 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_245__
}
});
}

#[test]
fn p1_no_ignore_files_never_opens_a_named_ignore_file() {
rt::testing::check(|| {
{
let _layer_254 = rt::tasks::deterministic();
let _layer_255 = rt::sys::SystemFs::provide();
let _layer_256 = EmptyEnv::provide();
let _layer_257 = rt::sys::stdio::Capture::provide();

let root: Str = t_fresh("b2_bgrep_jf_noigf")?;
let end_253__ = 'defer_253: {
let a: Str = t_host_join(&root, "a.txt");
match config_put(&a, "x\n") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
let missing: Str = t_host_join(&root, "MISSING");
// `rg --no-ignore-files --ignore-file MISSING` opens nothing, so nothing is reported.
rt::sys::stdio::Capture::clear_stderr();
let quiet: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--no-ignore-files"), Str::lit("--ignore-file"), missing.clone()], 2) { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert!(quiet.contains(&*a));
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "");
// Without the switch the same path reports its errno, so the pin above is not vacuous.
rt::sys::stdio::Capture::clear_stderr();
let _loud: Str = match config_files_par(&root, &vec![Str::lit("--files"), Str::lit("--ignore-file"), missing.clone()], 2) { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert!(rt::text::contains(&(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "No such file or directory"));
Ok(())
};
t_cleanup(&root);
end_253__
}
});
}

#[test]
fn p2_plain_literal_f_e_sets_take_the_wide_aho_corasick_path_with_identical_semantics() {
rt::testing::check(|| {
{
let _layer_261 = rt::tasks::deterministic();
let _layer_262 = rt::sys::SystemFs::provide();
let _layer_263 = rt::sys::SystemStdio::provide();

let root: Str = t_fresh("b2_bgrep_jf_wide")?;
let end_258__ = 'defer_258: {
let h: Str = t_host_join(&root, "h.txt");
match config_put(&h, "abc abc\nABC abc\nword swords words\nfoo-bar foo\n") { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
// A second haystack isolates leftmost-first arm order from the other patterns.
let h_small: Str = t_host_join(&root, "h2.txt");
match config_put(&h_small, "abc abc\n") { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
// Two pattern files differing only in alternation order; both cross Teddy's 64-arm cap.
let p_abc: Str = t_host_join(&root, "p_abc");
let p_ab: Str = t_host_join(&root, "p_ab");
let mut abc_text: Str = Str::lit("abc\nab\nword\nfoo-bar\n");
let mut ab_text: Str = Str::lit("ab\nabc\nword\nfoo-bar\n");
for i in 0u64..70 {
let mut filler: Str = Str::lit("zf");
rt::text::push_u64(&mut filler, i);
abc_text.push_str(&filler);
abc_text.push_str("\n");
ab_text.push_str(&filler);
ab_text.push_str("\n");
}
match config_put(&p_abc, &abc_text) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
match config_put(&p_ab, &ab_text) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
// Leftmost-first: alternation order decides which arm wins at the same start.
let (h1, out1) = match config_search(&h_small, &vec![Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(h1.matched && out1 == "abc\nabc\n");
let (h2, out2) = match config_search(&h_small, &vec![Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_ab.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(h2.matched && out2 == "ab\nab\n");
// -f without -F answers exactly what -F -f answers for -o, -c, -w and -i.
let (hn1, plain1) = match config_search(&h, &vec![Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
let (hf1, fixed1) = match config_search(&h, &vec![Str::lit("-F"), Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(hn1.matched == hf1.matched && plain1 == fixed1);
let (hn2, plain2) = match config_search(&h, &vec![Str::lit("-c"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
let (hf2, fixed2) = match config_search(&h, &vec![Str::lit("-F"), Str::lit("-c"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(hn2.matched_lines == hf2.matched_lines && plain2 == fixed2);
let (hn3, plain3) = match config_search(&h, &vec![Str::lit("-w"), Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
let (hf3, fixed3) = match config_search(&h, &vec![Str::lit("-F"), Str::lit("-w"), Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(hn3.matched == hf3.matched && plain3 == fixed3);
let (hn4, plain4) = match config_search(&h, &vec![Str::lit("-i"), Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
let (hf4, fixed4) = match config_search(&h, &vec![Str::lit("-F"), Str::lit("-i"), Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(hn4.matched == hf4.matched && plain4 == fixed4);
let (hn5, plain5) = match config_search(&h, &vec![Str::lit("-i"), Str::lit("-c"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
let (hf5, fixed5) = match config_search(&h, &vec![Str::lit("-F"), Str::lit("-i"), Str::lit("-c"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(hn5.matched_lines == hf5.matched_lines && plain5 == fixed5);
// Multi -e takes the same path (74 arms), keeping CLI order.
let mut ev: Vec<Str> = vec![Str::lit("-o"), Str::lit("-N"), Str::lit("-I"), Str::lit("-e"), Str::lit("abc"), Str::lit("-e"), Str::lit("ab")];
for i in 0u64..70 {
let mut filler: Str = Str::lit("ze");
rt::text::push_u64(&mut filler, i);
ev.push(Str::lit("-e"));
ev.push(filler);
}
let (he, oute) = match config_search(&h_small, &ev, PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(he.matched && oute == "abc\nabc\n");
// --json reports the same match texts from both spellings.
let (hj1, j1) = match config_search(&h, &vec![Str::lit("--json"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
let (hj2, j2) = match config_search(&h, &vec![Str::lit("--json"), Str::lit("-F"), Str::lit("-f"), p_abc.clone()], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_258 Err(e.into()) };
assert!(hj1.matches == hj2.matches && hj1.matched_lines == hj2.matched_lines);
assert!(j1.contains("\"match\":{\"text\":\"abc\"}"));
assert!(j2.contains("\"match\":{\"text\":\"abc\"}"));
Ok(())
};
t_cleanup(&root);
end_258__
}
});
}

#[test]
fn p4_path_separator_rewrites_displayed_paths_never_json_path_text() {
rt::testing::check(|| {
{
let _layer_265 = rt::tasks::deterministic();
let _layer_266 = rt::sys::SystemFs::provide();
let _layer_267 = rt::sys::SystemStdio::provide();

let root: Str = t_fresh("b2_bgrep_jf_jsonpath")?;
let end_264__ = 'defer_264: {
let p: Str = t_host_join(&root, "a.txt");
match config_put(&p, "foo\n") { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
let (hj, outj) = match config_search(&p, &vec![Str::lit("--path-separator"), Str::lit("|"), Str::lit("--json"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
assert!(hj.matched);
assert!(outj.contains(&*rt::text(&[&"\"path\":{\"text\":\"", &p, &"\"}"])));
assert!(!outj.contains("|"));
// The human path still uses the requested separator.
let (hh, outh) = match config_search(&p, &vec![Str::lit("--path-separator"), Str::lit("|"), Str::lit("-H"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
assert!(hh.matched && outh.contains("|"));
// Context JSON goes through the paint's real path too.
match config_put(&p, "x\ny\n") { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
let (hc, outc) = match config_search(&p, &vec![Str::lit("--path-separator"), Str::lit("|"), Str::lit("--json"), Str::lit("-A1"), Str::lit("x")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_264 Err(e.into()) };
assert!(hc.matched);
assert!(outc.contains(&*rt::text(&[&"\"path\":{\"text\":\"", &p, &"\"}"])));
assert!(!outc.contains("|"));
Ok(())
};
t_cleanup(&root);
end_264__
}
});
}

#[test]
fn v0_1_5_ignore_file_root_anchoring_strips_any_absolute_root_posix_or_windows() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
let px: PathFlavor = PathFlavor::Posix;
// 1. POSIX absolute roots keep their pre-existing behavior (cwd stripping, repeated `./`).
assert_eq!(&*glob_prefix_with_cwd("/work/repo/apps/bgrep/", "/work/repo", px), "apps/bgrep");
assert_eq!(&*glob_prefix_with_cwd("/work/repo/", "/work/repo", px), "");
assert_eq!(&*glob_prefix_with_cwd("/work/repo", "/work/repo", px), "");
assert_eq!(&*glob_prefix_with_cwd("/other/dir/apps/bgrep/", "/work/repo", px), "/other/dir/apps/bgrep");
assert_eq!(&*glob_prefix_with_cwd("/repo/sub", "/", px), "repo/sub");
assert_eq!(&*glob_prefix_with_cwd("././apps/bgrep/", "", px), "apps/bgrep");
// 2. Windows drive/UNC roots are absolute and mix separators, so a cwd prefix strips however
//    either side is spelled; the drive letter's case is irrelevant; and every returned prefix
//    is `/`-separated, the form ignore bases and globs speak (`\` and `/` are one identity).
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo\\sub\\", "C:\\work\\repo", win), "sub");
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo", "C:\\work\\repo", win), "");
assert_eq!(&*glob_prefix_with_cwd("C:/work/repo/sub", "C:\\work\\repo", win), "sub");
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo\\sub", "c:/work/repo", win), "sub");
assert_eq!(&*glob_prefix_with_cwd("C:\\work\\repo\\sub", "C:\\", win), "work/repo/sub");
assert_eq!(&*glob_prefix_with_cwd("C:\\other\\dir", "C:\\work\\repo", win), "C:/other/dir");
assert_eq!(&*glob_prefix_with_cwd("\\\\srv\\share\\sub", "\\\\srv\\share", win), "sub");
assert_eq!(&*glob_prefix_with_cwd("\\\\srv\\share", "\\\\srv\\share", win), "");
assert_eq!(&*glob_prefix_with_cwd(".\\sub\\", "", win), "sub");
assert_eq!(&*glob_prefix_with_cwd(".\\a\\b\\", "", win), "a/b");
Ok(())
});
}

#[test]
fn v0_1_5_l_suppresses_filtered_dangling_symlinks_and_diagnoses_kept_ones_rg_16() {
rt::testing::check(|| {
{
let _layer_271 = rt::tasks::deterministic();
let _layer_272 = rt::sys::SystemFs::provide();
let _layer_273 = rt::sys::SystemStdio::provide();
let _layer_274 = rt::sys::SystemProcess::provide();
let _layer_275 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_dangling")?;
let end_268__ = 'defer_268: {
let d_dir: Str = t_host_join(&root, "d");
match rt::sys::fs::make_dir_all(&d_dir) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&d_dir, ".ok"), &"hidden\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&d_dir, "plain.txt"), &"plain\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
// The tree without `-L` never stats links: silent, no error, hidden entry skipped.
let (o_nofollow, out_nofollow) = match t_walk_result(&d_dir, &[Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
assert!(!o_nofollow.had_error && o_nofollow.matched);
assert!(!out_nofollow.contains(".ok"));
// `d/.x -> nowhere` is hidden, so rg 16 drops it without `--hidden`. `d_dir` is flat, so
// `--sort=none` takes the small-tree sequential fallback; unsorted-pool coverage is on the
// multi-directory `n` tree in the `--files -L` test below.
let has_sym: bool = match t_link_file("nowhere", &t_host_join(&d_dir, ".x")) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
let sym_checks_ok: bool = if has_sym {
let (o_dangle, out_dangle) = match t_walk_result(&d_dir, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
let (o_raw, out_raw) = match t_walk_result(&d_dir, &[Str::lit("--no-ignore"), Str::lit("-L"), Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
let (o_hidden, _out_hidden) = match t_walk_result(&d_dir, &[Str::lit("-L"), Str::lit("--hidden"), Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
let (o_nf2, out_nf2) = match t_walk_result(&d_dir, &[Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
let root_t: Str = match rt::os::temp_dir("/tmp", "b2_bgrep_v015_dangling_t") { Ok(v) => v, Err(e) => break 'defer_268 Err(e.into()) };
let end_269__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_269: {
rt::Flow::Value({
// Isolate each type-filter case: `dt` has only `.x` and `y` (so `-t py` keeps nothing),
// `dt_hid` owns `.hidden.py` (positive `-t py` keeps hidden entries), and `dt_vis` owns
// `z.py` (so `-t py` diagnoses it without `.hidden.py`, and `-T py` suppresses it).
let dt: Str = t_host_join(&root_t, "d");
match rt::sys::fs::make_dir_all(&dt) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let _ = match t_link_file("nowhere", &t_host_join(&dt, ".x")) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let _ = match t_link_file("nowhere", &t_host_join(&dt, "y")) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_typed, _out_typed) = match t_walk_result(&dt, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-t"), Str::lit("py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_typed_neg, _out_typed_neg) = match t_walk_result(&dt, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-T"), Str::lit("py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let dt_hid: Str = t_host_join(&root_t, "hid");
match rt::sys::fs::make_dir_all(&dt_hid) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let _ = match t_link_file("nowhere", &t_host_join(&dt_hid, ".hidden.py")) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_typed_hid, _out_typed_hid) = match t_walk_result(&dt_hid, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-t"), Str::lit("py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let dt_vis: Str = t_host_join(&root_t, "vis");
match rt::sys::fs::make_dir_all(&dt_vis) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let _ = match t_link_file("nowhere", &t_host_join(&dt_vis, "z.py")) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_typed2, _out_typed2) = match t_walk_result(&dt_vis, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-t"), Str::lit("py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_typed_neg_supp, _out_typed_neg_supp) = match t_walk_result(&dt_vis, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-T"), Str::lit("py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let dt_git: Str = t_host_join(&root_t, "git");
match rt::sys::fs::make_dir_all(&t_host_join(&dt_git, ".git")) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&t_host_join(&dt_git, ".gitignore"), &"ignored.py\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let _ = match t_link_file("nowhere", &t_host_join(&dt_git, "ignored.py")) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_ig, _out_ig) = match t_walk_result(&dt_git, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_ig_typed, _out_ig_typed) = match t_walk_result(&dt_git, &[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-t"), Str::lit("py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (o_ig_raw, _out_ig_raw) = match t_walk_result(&dt_git, &[Str::lit("-L"), Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
let (_m_ig_glob, e_ig_glob, _t_ig_glob, _out_ig_glob) = match run_par_dir(&dt_git, &(match argv_opts(&[Str::lit("-L"), Str::lit("--sort=path"), Str::lit("-g"), Str::lit("*.py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
// `--no-ignore` keeps `.gitignore` from masking `ignored.py`, so `!e_ig_glob_neg`
// proves the negative glob itself excludes the dangling link.
let (_m_ig_glob_neg, e_ig_glob_neg, _t_ig_glob_neg, _out_ig_glob_neg) = match run_par_dir(&dt_git, &(match argv_opts(&[Str::lit("-L"), Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-g"), Str::lit("!ignored.py"), Str::lit("plain")]) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_269 rt::Flow::Return(Err(e.into())) };
!o_dangle.had_error && o_dangle.matched && out_dangle.contains("plain.txt:plain\n") && !out_dangle.contains(".ok") && !o_raw.had_error && !out_raw.contains(".ok") && o_hidden.had_error && !o_nf2.had_error && o_nf2.matched && !out_nf2.contains(".ok") && !o_typed.had_error && o_typed_hid.had_error && o_typed2.had_error && o_typed_neg.had_error && !o_typed_neg_supp.had_error && !o_ig.had_error && !o_ig_typed.had_error && o_ig_raw.had_error && e_ig_glob && !e_ig_glob_neg
})
};
{
let _ok: bool = match 'try_270: {
match rt::sys::fs::remove_tree(&root_t) { Ok(v) => v, Err(e) => break 'try_270 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
match end_269__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_268 v,
}
} else {
true
};
assert!(sym_checks_ok);
Ok(())
};
t_cleanup(&root);
end_268__
}
});
}

/// Non-overlapping occurrences of `needle` in `hay`, so a diagnostic can be pinned to exactly once.
pub(crate) fn filtered_count(hay: &str, needle: &str) -> u64 {
if needle.is_empty() {
return 0;
}
let mut n: u64 = 0;
let mut at: u64 = 0;
while (at + needle.len() as u64) <= hay.len() as u64 {
if &hay[at as usize..(at + needle.len() as u64) as usize] == needle {
n += 1;
at += needle.len() as u64;
} else {
at += 1;
}
}
n
}

#[test]
fn v0_1_5_files_l_diagnoses_a_dangling_link_once_on_stderr_and_never_lists_it() {
rt::testing::check(|| {
{
let _layer_278 = rt::tasks::deterministic();
let _layer_279 = rt::sys::SystemFs::provide();
let _layer_280 = rt::sys::SystemProcess::provide();
let _layer_281 = EmptyEnv::provide();
let _layer_282 = rt::sys::stdio::Capture::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_files_dangling")?;
let end_277__ = 'defer_277: {
// `f` is flat (the sequential fallback re-walks it); `n` has a subdirectory, so its
// root-level links hit `seed_listed_root` and `n/sub` links hit `run_unsorted_worker`.
let f: Str = t_host_join(&root, "f");
let n: Str = t_host_join(&root, "n");
match rt::sys::fs::make_dir_all(&f) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&n, "sub")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&f, "plain.txt"), &"plain\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&f, ".ok"), &"hidden\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&n, "sub/plain.txt"), &"plain\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&n, "sub/.ok"), &"hidden\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let has_sym: bool = match t_link_file("nowhere", &t_host_join(&f, "y")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let files_checks_ok: bool = if has_sym {
let _ = match t_link_file("nowhere", &t_host_join(&f, ".x")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let _ = match t_link_file("nowhere", &t_host_join(&n, "y")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let _ = match t_link_file("nowhere", &t_host_join(&n, ".x")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let _ = match t_link_file("nowhere", &t_host_join(&n, "sub/y")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let _ = match t_link_file("nowhere", &t_host_join(&n, "sub/.x")) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let fy: Str = t_host_join(&f, "y");
let fx: Str = t_host_join(&f, ".x");
let ny: Str = t_host_join(&n, "y");
let nx: Str = t_host_join(&n, ".x");
let nsy: Str = t_host_join(&n, "sub/y");
let nsx: Str = t_host_join(&n, "sub/.x");
let y_msg: Str = rt::text(&[&fy, &": No such file or directory"]);
let x_msg: Str = rt::text(&[&fx, &": No such file or directory"]);
let ny_msg: Str = rt::text(&[&ny, &": No such file or directory"]);
let nx_msg: Str = rt::text(&[&nx, &": No such file or directory"]);
let sy_msg: Str = rt::text(&[&nsy, &": No such file or directory"]);
let sx_msg: Str = rt::text(&[&nsx, &": No such file or directory"]);
rt::sys::stdio::Capture::clear_stderr();
let (o_f, out_f) = match t_walk_result(&f, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let err_f: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
let (o_fh, out_fh) = match t_walk_result(&f, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--hidden"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let err_fh: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
let (o_n, out_n) = match t_walk_result(&n, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let err_n: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
let (o_nh, out_nh) = match t_walk_result(&n, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--hidden"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let err_nh: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
// `--sort=none` on `n` has a subdirectory, so it routes to `par_walk_unsorted_listed`
// (exercising `seed_listed_root` on `n/y` and `run_unsorted_worker` on `n/sub/y`).
rt::sys::stdio::Capture::clear_stderr();
let (o_nu, out_nu) = match t_walk_result(&n, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--sort=none")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let err_nu: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
let (o_nuh, out_nuh) = match t_walk_result(&n, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--hidden"), Str::lit("--sort=none")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
let err_nuh: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
o_f.had_error && out_f.contains(&*t_host_path("/plain.txt\n")) && filtered_count(&out_f, "\n") == 1 && filtered_count(&err_f, &y_msg) == 1 && filtered_count(&err_f, &x_msg) == 0 && o_fh.had_error && out_fh.contains(&*t_host_path("/plain.txt\n")) && out_fh.contains(&*t_host_path("/.ok\n")) && filtered_count(&out_fh, "\n") == 2 && filtered_count(&err_fh, &y_msg) == 1 && filtered_count(&err_fh, &x_msg) == 1 && o_n.had_error && out_n.contains(&*t_host_path("/sub/plain.txt\n")) && filtered_count(&out_n, "\n") == 1 && filtered_count(&err_n, &ny_msg) == 1 && filtered_count(&err_n, &nx_msg) == 0 && filtered_count(&err_n, &sy_msg) == 1 && filtered_count(&err_n, &sx_msg) == 0 && o_nh.had_error && out_nh.contains(&*t_host_path("/sub/plain.txt\n")) && out_nh.contains(&*t_host_path("/sub/.ok\n")) && filtered_count(&out_nh, "\n") == 2 && filtered_count(&err_nh, &ny_msg) == 1 && filtered_count(&err_nh, &nx_msg) == 1 && filtered_count(&err_nh, &sy_msg) == 1 && filtered_count(&err_nh, &sx_msg) == 1 && o_nu.had_error && out_nu.contains(&*t_host_path("/sub/plain.txt\n")) && filtered_count(&out_nu, "\n") == 1 && filtered_count(&err_nu, &ny_msg) == 1 && filtered_count(&err_nu, &nx_msg) == 0 && filtered_count(&err_nu, &sy_msg) == 1 && filtered_count(&err_nu, &sx_msg) == 0 && o_nuh.had_error && out_nuh.contains(&*t_host_path("/sub/plain.txt\n")) && out_nuh.contains(&*t_host_path("/sub/.ok\n")) && filtered_count(&out_nuh, "\n") == 2 && filtered_count(&err_nuh, &ny_msg) == 1 && filtered_count(&err_nuh, &nx_msg) == 1 && filtered_count(&err_nuh, &sy_msg) == 1 && filtered_count(&err_nuh, &sx_msg) == 1
} else {
let (o_plain, out_plain) = match t_walk_result(&f, &[Str::lit("-L"), Str::lit("--files"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
!o_plain.had_error && out_plain.contains(&*t_host_path("/plain.txt\n"))
};
assert!(files_checks_ok);
Ok(())
};
t_cleanup(&root);
end_277__
}
});
}

#[test]
fn v0_1_5_walked_large_file_b3_and_a1_b3_separators_match_a_direct_file_byte_for_byte() {
rt::testing::check(|| {
{
let _layer_284 = rt::tasks::deterministic();
let _layer_285 = rt::sys::SystemFs::provide();
let _layer_286 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_ctx")?;
let end_283__ = 'defer_283: {
let p: Str = match flags_big_file(&root) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
let st = match rt::sys::fs::stat(&p) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
assert!(st.len > 400 * 1024);
let (done_b, walked_b, _tb) = match flags_walk(&root, &[Str::lit("-H"), Str::lit("-B3"), Str::lit("MATCH")]) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
assert!(done_b);
let (_hb, direct_b) = match t_search(&p, &[Str::lit("-H"), Str::lit("-B3"), Str::lit("MATCH")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
assert_eq!(&*walked_b, &*direct_b);
let (done_a, walked_a, _ta) = match flags_walk(&root, &[Str::lit("-H"), Str::lit("-A1"), Str::lit("-B3"), Str::lit("MATCH")]) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
assert!(done_a);
let (_ha, direct_a) = match t_search(&p, &[Str::lit("-H"), Str::lit("-A1"), Str::lit("-B3"), Str::lit("MATCH")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) };
assert_eq!(&*walked_a, &*direct_a);
assert_eq!(rt::text::count(&walked_b, "--\n"), rt::text::count(&direct_b, "--\n"));
Ok(())
};
t_cleanup(&root);
end_283__
}
});
}

#[test]
fn v0_1_5_cli_1_liners_hidden_help_no_bogus_debug_hint_invert_probe_flags() {
rt::testing::check(|| {
assert!(HELP_TEXT.contains("-., --hidden"));
assert!(!HELP_TEXT.contains("-.  --hidden"));
assert!(!HELP_TEXT.contains("--debug"));
let paint: Paint = Paint { path: path_bytes(b"p"), field_sep: FieldSep { custom: true, bytes: path_bytes(b":") }, ctx_field_sep: FieldSep { custom: true, bytes: path_bytes(b"-") }, fmt: fmt_for(&Options::new(), false), json: false, only_matching: false, heading: false, invert: true, query: Str::lit("q"), no_unicode: true, replace: None, raw_path: Bytes::new(), vimgrep: false, ctx_sep_on: true, ctx_sep: Str::lit("--"), with_filename: false, word: false, ignore_case: false, fixed: false, patterns: Vec::new() };
let probe: Options = make_inv_probe_opts(&paint);
assert!(probe.no_unicode);
Ok(())
});
}

pub struct W15Env;
impl W15Env {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for W15Env {
fn var(&self, _name: &str) -> Option<Str> {
None
}
fn var_bytes(&self, _name: &str) -> Option<Bytes> {
None
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
Vec::new()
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

/// The `st_dev` of `path`, or `None` when it cannot be stat'ed.
pub(crate) fn traversal_dev(path: &str) -> Option<u64> {
match 'try_287: {
let st: CStat = match rt::os::lstat(path) { Ok(v) => v, Err(e) => break 'try_287 Err(e) };
Ok(Some(rt::sys::stat_dev(st)))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

#[test]
fn one_file_system_stops_at_a_child_directory_whose_st_dev_differs_from_the_root_s() {
rt::testing::check(|| {
{
let _layer_288 = rt::sys::SystemFs::provide();

let mut boundary: bool = false;
match traversal_dev("/dev") {
Some(r) => match traversal_dev("/dev/pts") {
Some(c) => if r != c {
boundary = true;
},
None => {},
},
None => {},
}
let mut plain: heme_walk::Options = heme_walk::Options::from_strs(&[Str::lit("/dev")]);
plain.max_depth = Some(2);
let mut crossed: heme_walk::Options = heme_walk::Options::from_strs(&[Str::lit("/dev")]);
crossed.one_file_system = true;
crossed.max_depth = Some(2);
if !boundary {
// /dev/pts is not a separate mount on this host (macOS has none), so -x has nothing
// to stop and must answer exactly what the plain walk does.
assert!(traversal_crosses_pts(&mut crossed) == traversal_crosses_pts(&mut plain));
return Ok(());
}
assert!(!traversal_crosses_pts(&mut crossed));
// Without the flag the same walk does cross, so the boundary stopped it.
assert!(traversal_crosses_pts(&mut plain));
Ok(())
}
});
}

/// Whether a raw walk of `/dev` at depth 2 yields any entry under the `/dev/pts` mount.
pub(crate) fn traversal_crosses_pts(opts: &mut heme_walk::Options) -> bool {
let mut w: heme_walk::Walk = heme_walk::Walk::new(opts.clone());
loop {
match w.next_raw() {
Some(e) => {
if rt::text::from_utf8_lossy(e.rel.view_of()).starts_with("pts/") {
return true;
}
},
None => return false,
}
}
}

#[test]
fn no_ignore_files_drops_ignore_file_rules_the_default_applies_and_folds_them() {
rt::testing::check(|| {
{
let _layer_291 = rt::sys::SystemFs::provide();

let root: Str = t_fresh("b2_bgrep_no_ignore_files")?;
let end_290__ = 'defer_290: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_290 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "custom.txt"), &traversal_bytes("x")) { Ok(v) => v, Err(e) => break 'defer_290 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "CUSTOM.TXT"), &traversal_bytes("x")) { Ok(v) => v, Err(e) => break 'defer_290 Err(e.into()) };
let croot: Bytes = heme_walk::new_cstr(&root);
let dir: DirFd = match open_dir_cstr(&croot, true) { Ok(v) => v, Err(e) => break 'defer_290 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let dots: heme_walk::DirMeta = heme_walk::DirMeta { local_git: Some(FileKind::Dir), has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut e1: Vec<Str> = Vec::new();
let mut keep: heme_walk::RootIgnore = heme_walk::build_root_ignore_options(&croot, dir, dots, heme_walk::GitIgnorePolicy::RepoOnly, &None, heme_walk::IgnoreOptions::default(), &mut e1);
let rule_bytes: Vec<u8> = traversal_bytes("custom.txt\n");
keep.add_custom_ignore_bytes(b"", &rule_bytes);
assert!(keep.custom.has_any_rules());
let mut folded_opts: heme_walk::IgnoreOptions = heme_walk::IgnoreOptions::default();
folded_opts.ignore_file_case_insensitive = true;
let mut e2: Vec<Str> = Vec::new();
let mut folded: heme_walk::RootIgnore = heme_walk::build_root_ignore_options(&croot, dir, dots, heme_walk::GitIgnorePolicy::RepoOnly, &None, folded_opts, &mut e2);
let rule_fold: Vec<u8> = traversal_bytes("custom.txt\n");
folded.add_custom_ignore_bytes(b"", &rule_fold);
let mut s2: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
// The folded custom rule hides both spellings.
assert!(matches!(folded.entry_verdict(&heme_walk::DirIgnore::root(true), b"", b"CUSTOM.TXT", heme_walk::EntryKind::File, &mut s2), Some(true)));
let mut off_opts: heme_walk::IgnoreOptions = heme_walk::IgnoreOptions::default();
off_opts.no_ignore_files = true;
let mut e3: Vec<Str> = Vec::new();
let mut off: heme_walk::RootIgnore = heme_walk::build_root_ignore_options(&croot, dir, dots, heme_walk::GitIgnorePolicy::RepoOnly, &None, off_opts, &mut e3);
let rule_off: Vec<u8> = traversal_bytes("custom.txt\n");
off.add_custom_ignore_bytes(b"", &rule_off);
assert!(!off.custom.has_any_rules());
let mut s3: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
assert!(matches!(off.entry_verdict(&heme_walk::DirIgnore::root(true), b"", b"custom.txt", heme_walk::EntryKind::File, &mut s3), None));
Ok(())
};
t_cleanup(&root);
end_290__
}
});
}

#[test]
fn the_sorted_walker_s_ignore_snapshots_come_from_the_one_walk_digbank_nested_gitignore_at_j_4() {
rt::testing::check(|| {
{
let _layer_293 = rt::tasks::deterministic();
let _layer_294 = rt::sys::SystemFs::provide();
let _layer_295 = W15Env::provide();
let _layer_296 = rt::sys::stdio::Capture::provide();

let root: Str = t_fresh("b2_bgrep_digbank_share")?;
let end_292__ = 'defer_292: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &traversal_bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/.gitignore"), &traversal_bytes("!keep.log\n")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a.log"), &traversal_bytes("HIT a\n")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/keep.log"), &traversal_bytes("HIT keep\n")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/b.log"), &traversal_bytes("HIT b\n")) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
let (m, e, out) = match t_parallel_walk(&root.clone(), &(match argv_opts(&[Str::lit("--sort=path"), Str::lit("-j"), Str::lit("4"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_292 Err(e.into()) };
assert!(m && !e);
assert!(out.contains(&*t_host_path("sub/keep.log")));
assert!(!out.contains("a.log") && !out.contains(&*t_host_path("sub/b.log")));
// The bank itself is `walk.DigBank`: one publish/take round trip hands the rules back.
let mut bank: heme_walk::DigBank = heme_walk::DigBank::new();
let ig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(true);
let id: u64 = heme_walk::DigBank::publish(&mut bank, ig.clone_state(), 1);
assert_eq!(heme_walk::DigBank::live_slots(&bank), 1);
let _taken: heme_walk::DirIgnore = heme_walk::DigBank::take(&mut bank, id);
assert_eq!(heme_walk::DigBank::live_slots(&bank), 0);
Ok(())
};
t_cleanup(&root);
end_292__
}
});
}

/// Runs one real `bgrep` walk of `root` at `workers` and returns whether it printed `probe`
/// (an absolute path under a separate mount).
pub(crate) fn traversal_walk_prints(root: &str, argv: &Vec<Str>, workers: u64, probe: &str) -> Result<bool, rt::OneOf4<Errno, Fault, Malformed, heme_regex::Refused>> {
let opts: Options = argv_opts(argv).map_err(rt::OneOf4::B)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(0, 0);
let excludes: Vec<heme_walk::Glob> = walk_excludes(&opts.globs);
let _out: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &excludes, &opts, &Engine::new(&opts).map_err(rt::OneOf4::D)?, false, workers, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf4::A)?;
Ok(rt::text::contains(&bytes_to_str(&sink).map_err(rt::OneOf4::C)?, probe))
}

#[test]
fn one_file_system_skips_a_mount_boundary_in_every_search_walker_seq_sorted_unsorted() {
rt::testing::check(|| {
{
let _layer_298 = rt::tasks::deterministic();
let _layer_299 = rt::sys::SystemFs::provide();
let _layer_300 = rt::sys::SystemProcess::provide();
let _layer_301 = rt::sys::SystemStdio::provide();

// A real mount boundary: on Linux `/dev/shm` is a tmpfs whose `st_dev` differs from `/dev`'s.
let mut boundary: bool = false;
if let Some(rd) = traversal_dev("/dev") {
if let Some(cd) = traversal_dev("/dev/shm") {
boundary = rd != cd;
}
}
if !boundary {
return Ok(());
}
let probe: Str = rt::text(&[&"/dev/shm/b2_bgrep_one_fs_probe_", &rt::perf::thread_id(), &"_", &now_ns()]);
rt::sys::fs::write(&probe, &"needle\n".as_bytes().to_vec())?;
let end_297__ = 'defer_297: {
// Without the flag the sequential walker does cross the mount, so the skips below mean something.
assert!((match traversal_walk_prints("/dev", &vec![Str::lit("--files")], 1, &probe) { Ok(v) => v, Err(e) => break 'defer_297 Err(e.into()) }));
// Sequential (`-j 1`), the sorted parallel walker, the listed unsorted walker, and the fast
// unsorted walker each stop at a child directory whose `st_dev` differs from its parent's.
assert!(!(match traversal_walk_prints("/dev", &vec![Str::lit("--files"), Str::lit("--one-file-system")], 1, &probe) { Ok(v) => v, Err(e) => break 'defer_297 Err(e.into()) }));
assert!(!(match traversal_walk_prints("/dev", &vec![Str::lit("--files"), Str::lit("--one-file-system"), Str::lit("--sort=path")], 2, &probe) { Ok(v) => v, Err(e) => break 'defer_297 Err(e.into()) }));
assert!(!(match traversal_walk_prints("/dev", &vec![Str::lit("--files"), Str::lit("--one-file-system")], 2, &probe) { Ok(v) => v, Err(e) => break 'defer_297 Err(e.into()) }));
assert!(!(match traversal_walk_prints("/dev", &vec![Str::lit("--files"), Str::lit("--one-file-system"), Str::lit("--no-ignore")], 2, &probe) { Ok(v) => v, Err(e) => break 'defer_297 Err(e.into()) }));
Ok(())
};
let _ = rt::sys::fs::remove(&probe);
end_297__
}
});
}

pub(crate) fn bgrep_win_set_hidden(path: &str) -> bool {
{
false
}
}

#[test]
fn bgrep_keep_dir_entry_respects_rawdiritem_hidden_hides_by_default_shows_with_hidden() {
rt::testing::check(|| {
let opts_def: Options = argv_opts(&[Str::lit("HIT")])?;
let opts_hid: Options = argv_opts(&[Str::lit("--hidden"), Str::lit("HIT")])?;
let rig: heme_walk::RootIgnore = heme_walk::RootIgnore::empty();
let dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(false);
let mut ig_s: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let mut gl_s: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let hidden_file: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 0, len: 10, kind: FileKind::File, hidden: true, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } };
let plain_file: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 0, len: 9, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } };
let hidden_dir: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 0, len: 4, kind: FileKind::Dir, hidden: true, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } };
assert!(!keep_dir_entry(&opts_def, &[], &rig, &dig, b"", b"", b"secret.txt", hidden_file, &mut ig_s, &mut gl_s));
assert!(!keep_dir_entry(&opts_def, &[], &rig, &dig, b"", b"", b"hdir", hidden_dir, &mut ig_s, &mut gl_s));
assert!(keep_dir_entry(&opts_def, &[], &rig, &dig, b"", b"", b"plain.txt", plain_file, &mut ig_s, &mut gl_s));
assert!(keep_dir_entry(&opts_hid, &[], &rig, &dig, b"", b"", b"secret.txt", hidden_file, &mut ig_s, &mut gl_s));
assert!(keep_dir_entry(&opts_hid, &[], &rig, &dig, b"", b"", b"hdir", hidden_dir, &mut ig_s, &mut gl_s));
Ok(())
});
}

pub(crate) fn bgrep_only_plain_hit(s: &str) -> bool {
s.contains("NEEDLE plain") && !s.contains("NEEDLE secret") && !s.contains("NEEDLE inside") && !s.contains("NEEDLE ignored")
}

#[test]
fn windows_bgrep_hides_file_attribute_hidden_files_and_dirs_by_default_shows_with_h_while_honoring_gitignore_and_keeps_expl() {
rt::testing::check(|| {
{
let _layer_302 = rt::tasks::deterministic();
let _layer_303 = rt::sys::SystemFs::provide();
let _layer_304 = W15Env::provide();
let _layer_305 = rt::sys::stdio::Capture::provide();

// Default (seq -j 1, sorted -j 2, unsorted -j 2): only plain.txt matches.
// --no-ignore alone (fast_no_ig path): STILL hides secret.txt and hdir/inside.txt!
// --hidden alone: shows secret.txt and hdir/inside.txt, STILL honors .gitignore (*.log)!
// --hidden --no-ignore: shows all four.
// Explicit hidden root (depth == 0): still searches inside.txt!
let win_ok: bool = {
true
};
assert!(win_ok);
Ok(())
}
});
}

#[test]
fn v0_1_6_path_separator_unescapes_c_escapes_and_measures_unescaped_bytes() {
rt::testing::check(|| {
{
let _layer_306 = rt::tasks::deterministic();
let _layer_307 = rt::sys::SystemFs::provide();
let _layer_308 = rt::sys::SystemStdio::provide();

assert_eq!(&*stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("\\t"), Str::lit("x")])?), "\t");
assert_eq!(&*stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("\\n"), Str::lit("x")])?), "\n");
assert_eq!(&*stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("\\r"), Str::lit("x")])?), "\r");
assert_eq!(&*stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("\\\\"), Str::lit("x")])?), "\\");
assert_eq!(&*stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("\\x41"), Str::lit("x")])?), "A");
assert_eq!(&*stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("?"), Str::lit("x")])?), "?");
// `\0` and `\x00` name the one-byte NUL separator; the empty value unsets it.
let nul_sep: Str = stream_sep(&t_opts(&[Str::lit("--path-separator"), Str::lit("\\x00"), Str::lit("x")])?);
assert!(nul_sep.len() == 1 && nul_sep.as_bytes()[0] == 0);
let o_none: Options = t_opts(&[Str::lit("--path-separator"), Str::new(), Str::lit("x")])?;
assert!(matches!(o_none.path_separator, None));
// Unknown escapes stay literal, so they are more than one byte and are refused (rg: 2..4).
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("\\a"), Str::lit("x")]));
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("\\xZZ"), Str::lit("x")]));
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("ab"), Str::lit("x")]));
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("é"), Str::lit("x")]));
// Every `/` in a printed path becomes the escape's byte.
let tab: Options = t_opts(&[Str::lit("--path-separator"), Str::lit("\\t"), Str::lit("x")])?;
assert_eq!(&*stream_sep(&tab), "\t");
assert_eq!(&*shown_path_in(rt::path::host_flavor(), b"d1/sub/f.txt", tab.path_separator), "d1\tsub\tf.txt");
// A byte at or above 0x80 is refused: a Blood str holds valid UTF-8 only, so it can never
// be widened silently into the two-byte scalar of the same value.
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("\\x80"), Str::lit("x")]));
assert!(t_parse_fails(&[Str::lit("--path-separator"), Str::lit("\\xff"), Str::lit("x")]));
Ok(())
}
});
}

/// Concatenates `parts`, terminating each with `term` (a NUL for `--null-data` records).
pub(crate) fn join_records(parts: &[Str], term: u8) -> Str {
let mut b: Bytes = Bytes::with_capacity(64);
for p in parts.iter() {
rt::push_bytes(&mut b, p.as_bytes());
rt::push_byte(&mut b, term);
}
rt::text::from_utf8_lossy(&b)
}

/// Creates the directory link `link -> target` (`ln -s` on POSIX, a junction on Windows).
/// An 135_594-byte `--null-data` file: a 65_530-byte record, then a 70_000-byte record that
/// crosses two `READ_BLOCK` boundaries, then the short records `alpha` through `omega`.
pub(crate) fn stream_null_fixture(root: &str, name: &str) -> Result<Str, IoError> {
let mut v: Vec<u8> = vec![65; 65530];
v.push(0);
let big: Vec<u8> = vec![66; 70000];
v.extend_from_slice(&big);
v.push(0);
let tail: Str = join_records(&[Str::lit("alpha"), Str::lit("hit one"), Str::lit("beta"), Str::lit("hit two"), Str::lit("gamma\nwith newline"), Str::lit("hit three"), Str::lit("omega")], 0);
let tb: Vec<u8> = tail.as_bytes().to_vec();
v.extend_from_slice(&tb);
let p: Str = t_host_join(root, name);
rt::sys::fs::write(&p, &v)?;
Ok(p.clone())
}

/// Whether `-C 2`, `-B 2`, and `--passthru` all miss `match` in the explicit binary `path`.
pub(crate) fn stream_binary_miss(path: &str) -> Result<bool, rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let (h_c, o_c) = t_search(path, &[Str::lit("-C"), Str::lit("2"), Str::lit("match")], PathOrigin::Explicit)?;
let (h_b, o_b) = t_search(path, &[Str::lit("-B"), Str::lit("2"), Str::lit("match")], PathOrigin::Explicit)?;
let (h_p, o_p) = t_search(path, &[Str::lit("--passthru"), Str::lit("match")], PathOrigin::Explicit)?;
Ok(!h_c.matched && o_c == "" && !h_b.matched && o_b == "" && !h_p.matched && o_p == "")
}

/// Whether `-C 2`, `-B 2`, and `--passthru` all report `binary file matches` for `path`.
pub(crate) fn stream_binary_hit(path: &str) -> Result<bool, rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let (h_c, o_c) = t_search(path, &[Str::lit("-C"), Str::lit("2"), Str::lit("match")], PathOrigin::Explicit)?;
let (h_b, o_b) = t_search(path, &[Str::lit("-B"), Str::lit("2"), Str::lit("match")], PathOrigin::Explicit)?;
let (h_p, o_p) = t_search(path, &[Str::lit("--passthru"), Str::lit("match")], PathOrigin::Explicit)?;
Ok(h_c.matched && o_c.contains("binary file matches") && h_b.matched && o_b.contains("binary file matches") && h_p.matched && o_p.contains("binary file matches"))
}

#[test]
fn p0_z_refuses_a_fifo_root_as_not_a_regular_file_instead_of_blocking() {
rt::testing::check(|| {
{
let _layer_312 = rt::sys::SystemFs::provide();
let _layer_313 = rt::sys::SystemProcess::provide();
let _layer_314 = rt::sys::SystemEnv::provide();

let root: Str = t_fresh("b2_bgrep_v016_fifo")?;
let end_310__ = 'defer_310: {
let fifo: Str = t_host_join(&root, "p.gz");
assert!(t_mkfifo(&fifo));
// A real FIFO with no writer: the non-blocking open plus `fstat` must answer at once,
// never decoding a pipe (which would block forever).
let o: Options = match t_opts(&[Str::lit("-z"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_310 Err(e.into()) };
let e: Engine = match Engine::new(&o) { Ok(v) => v, Err(e) => break 'defer_310 Err(e.into()) };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let code: i32 = match 'try_311: {
let _h: FileHit = match search_compressed_path(fifo.as_bytes(), &o, &e, false, Shape::Plain, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_311 Err(e) };
Ok(-1)
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => code, Err(rt::OneOf2::B(NotFound {  })) => -2, };
assert_eq!(code, ZIP_ERR_NOT_REGULAR);
assert_eq!(&*zip_err_message(code), "not a regular file");
assert_eq!(&*fmt_errno_msg(fifo.as_bytes(), code), &*rt::text(&[&"hgrep: ", &fifo, &": not a regular file"]));
Ok(())
};
t_cleanup(&root);
end_310__
}
});
}

#[test]
fn p1_a_symlinked_directory_root_walks_at_1_2_and_4_workers_unsorted_sorted_files_d_1() {
rt::testing::check(|| {
{
let _layer_316 = rt::tasks::deterministic();
let _layer_317 = rt::sys::SystemFs::provide();
let _layer_318 = rt::sys::SystemProcess::provide();
let _layer_319 = rt::sys::SystemEnv::provide();
let _layer_320 = rt::sys::SystemStdio::provide();

let root: Str = t_fresh("b2_bgrep_v016_symroot")?;
let end_315__ = 'defer_315: {
let d: Str = t_host_join(&root, "d");
match rt::sys::fs::make_dir_all(&t_host_join(&d, "sub")) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&d, "a"), &"hi\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&d, "sub/b"), &"hi\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
let l: Str = t_host_join(&root, "l");
assert!(walk_link_symlink(&d, &l));
let pa: Str = t_host_join(&l, "a");
let pb: Str = t_host_join(&l, "sub/b");
// Every worker count reaches both files under the symlink (the root batch must follow it).
let (m1, e1, out1) = match t_parallel_walk(&l, &(match t_opts(&[Str::lit("hi")]) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
assert!(m1 && !e1 && out1.contains(&*pa) && out1.contains(&*pb));
let (m2, e2, out2) = match t_parallel_walk(&l, &(match t_opts(&[Str::lit("hi")]) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) }), 2) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
assert!(m2 && !e2 && out2.contains(&*pa) && out2.contains(&*pb));
let (m4, e4, out4) = match t_parallel_walk(&l, &(match t_opts(&[Str::lit("hi")]) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) }), 4) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
assert!(m4 && !e4 && out4.contains(&*pa) && out4.contains(&*pb));
let (ms, es, outs) = match t_parallel_walk(&l.clone(), &(match t_opts(&[Str::lit("--sort=path"), Str::lit("hi")]) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) }), 2) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
assert!(ms && !es && outs.contains(&*pa) && outs.contains(&*pb));
let (mf, ef, outf) = match t_parallel_walk(&l.clone(), &(match t_opts(&[Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) }), 2) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
assert!(mf && !ef && outf.contains(&*pa) && outf.contains(&*pb));
// -d 1 lists the root's own file without opening `l` itself as a failed directory.
let (md, ed, outd) = match t_parallel_walk(&l, &(match t_opts(&[Str::lit("-d"), Str::lit("1"), Str::lit("hi")]) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) }), 2) { Ok(v) => v, Err(e) => break 'defer_315 Err(e.into()) };
assert!(md && !ed);
assert!(outd.contains(&*pa) && !outd.contains(&*pb));
Ok(())
};
t_cleanup(&root);
end_315__
}
});
}

#[test]
fn p1_u_m_limits_matches_not_the_single_coalesced_block() {
rt::testing::check(|| {
let o2: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-m"), Str::lit("2"), Str::lit(".*\\n.*")])?;
assert_eq!(&*whole_out("aa\naaaaaa\nb\naaa foo", &o2)?, "aa\naaaaaa\nb\n");
let o1: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-m"), Str::lit("1"), Str::lit(".*\\n.*")])?;
assert_eq!(&*whole_out("aa\naaaaaa\nb\naaa foo", &o1)?, "aa\naaaaaa\n");
Ok(())
});
}

#[test]
fn p1_s_matches_rg_16_0_0_across_i_i_x_comments_and_lu_only_uppercase() {
rt::testing::check(|| {
assert!(!resolve_case(CaseMode::Smart, &[Str::lit("(?i)İ"), Str::lit("a\\b")], false, RegexEngine::Default));
assert!(!resolve_case(CaseMode::Smart, &[Str::lit("(?i:FOO)bar")], false, RegexEngine::Default));
assert!(!resolve_case(CaseMode::Smart, &[Str::lit("(?i)(?m:BAR)"), Str::lit("baz")], false, RegexEngine::Default));
assert!(resolve_case(CaseMode::Smart, &[Str::lit("(?x)foo\n# TODO\nbar")], false, RegexEngine::Default));
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-S"), Str::lit("-e"), Str::lit("(?i)İ"), Str::lit("-e"), Str::lit("a\\b"), Str::lit("-I"), Str::lit("-N")])?)?, "");
assert_eq!(&*whole_out("BAR\n", &argv_opts(&[Str::lit("-S"), Str::lit("-e"), Str::lit("(?i)FOO"), Str::lit("-e"), Str::lit("bar"), Str::lit("-I"), Str::lit("-N")])?)?, "");
assert_eq!(&*whole_out("BAZ\n", &argv_opts(&[Str::lit("-S"), Str::lit("-e"), Str::lit("(?i)(?m:BAR)"), Str::lit("-e"), Str::lit("baz"), Str::lit("-I"), Str::lit("-N")])?)?, "");
assert_eq!(&*whole_out("fooBAR\n", &argv_opts(&[Str::lit("-S"), Str::lit("(?i:FOO)bar"), Str::lit("-I"), Str::lit("-N")])?)?, "");
assert_eq!(&*whole_out("FOOBAR\n", &argv_opts(&[Str::lit("-S"), Str::lit("(?x)foo\n# TODO\nbar"), Str::lit("-I"), Str::lit("-N")])?)?, "FOOBAR\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-S"), Str::lit("(?i)FOO"), Str::lit("-I"), Str::lit("-N")])?)?, "foo\n");
assert_eq!(&*whole_out("BAR\n", &argv_opts(&[Str::lit("-S"), Str::lit("(?P<FOO>bar)"), Str::lit("-I"), Str::lit("-N")])?)?, "BAR\n");
assert_eq!(&*whole_out("FOO\n", &argv_opts(&[Str::lit("-S"), Str::lit("\\bfoo\\b"), Str::lit("-I"), Str::lit("-N")])?)?, "FOO\n");
// Titlecase ǅ is Lt, not Lu, so it keeps folding on and `a` matches `A`.
assert_eq!(&*whole_out("A\n", &argv_opts(&[Str::lit("-S"), Str::lit("-e"), Str::lit("(?i)ǅ"), Str::lit("-e"), Str::lit("a"), Str::lit("-I"), Str::lit("-N")])?)?, "A\n");
Ok(())
});
}

#[test]
fn p0_z_refuses_a_suffix_less_fifo_through_search_one_seq_without_blocking() {
rt::testing::check(|| {
{
let _layer_322 = rt::tasks::deterministic();
let _layer_323 = rt::sys::SystemFs::provide();
let _layer_324 = rt::sys::SystemStdio::provide();
let _layer_325 = rt::sys::SystemProcess::provide();
let _layer_326 = rt::sys::SystemEnv::provide();

let root: Str = t_fresh("b2_bgrep_v016_fifo_nolit")?;
let end_321__ = 'defer_321: {
let fifo: Str = t_host_join(&root, "plain_pipe");
assert!(t_mkfifo(&fifo));
assert!(zip_file_is_compressed(fifo.as_bytes()));
let opts: Options = match t_opts(&[Str::lit("-z"), Str::lit("--no-messages"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_321 Err(e.into()) };
let e: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_321 Err(e.into()) };
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut status: RunResult = RunResult { matched: false, had_error: false, quiet: false };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let hit: bool = match search_one_seq(fifo.as_bytes(), &opts, &e, false, PathOrigin::Explicit, &mut totals, &mut status, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_321 Err(e.into()) };
assert!(!hit && status.had_error);
Ok(())
};
t_cleanup(&root);
end_321__
}
});
}

#[test]
fn p0_medium_600_kib_walked_j_1_and_2_mib_vimgrep_n_match_buffered_output() {
rt::testing::check(|| {
{
let _layer_330 = rt::tasks::deterministic();
let _layer_331 = rt::sys::SystemFs::provide();
let _layer_332 = rt::sys::SystemStdio::provide();

let root: Str = t_fresh("b2_bgrep_v016_vim_paths")?;
let end_327__ = 'defer_327: {
// 1. 600 KiB explicit file (Load.Whole >= 512 KiB, workers > 1): must keep exact line/col.
let med: Str = t_host_join(&root, "med.txt");
let mut filler: Vec<u8> = vec![98; 63];
filler.push(10);
let mut med_buf: Vec<u8> = Vec::with_capacity(620000);
for _i in 0u64..9600 {
med_buf.extend_from_slice(&filler);
}
let hit_line: Vec<u8> = "xyz\n".as_bytes().to_vec();
med_buf.extend_from_slice(&hit_line);
match rt::sys::fs::write(&med, &med_buf) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
let (hm, om) = match t_search(&med, &[Str::lit("--vimgrep"), Str::lit("-j"), Str::lit("4"), Str::lit("y")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
assert!(hm.matched && hm.matched_lines == 1);
assert_eq!(&*om, &*rt::text(&[&med, &":9601:2:xyz\n"]));
// 2. Walked < 256 KiB file under -j 1 (seq_walk .Whole -> search_slice_live).
let wdir: Str = t_host_join(&root, "wdir");
match rt::sys::fs::make_dir_all(&wdir) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
let wf: Str = t_host_join(&wdir, "small.txt");
match rt::sys::fs::write(&wf, &"alpha\nabc\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
let (mw, ew, ow) = match t_parallel_walk(&wdir, &(match t_opts(&[Str::lit("--vimgrep"), Str::lit("b")]) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) }), 1) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
assert!(mw && !ew && ow == rt::text(&[&wf, &":2:2:abc\n"]));
// 3. >= 2 MiB file with --vimgrep -N (par_pread_file keep_scan, not render_in_worker).
let big: Str = t_host_join(&root, "big.txt");
let mut big_buf: Vec<u8> = Vec::with_capacity(2200000);
for _i in 0u64..34000 {
big_buf.extend_from_slice(&filler);
}
big_buf.extend_from_slice(&hit_line);
match rt::sys::fs::write(&big, &big_buf) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
let (hb, ob) = match t_search(&big, &[Str::lit("--vimgrep"), Str::lit("-N"), Str::lit("-j"), Str::lit("4"), Str::lit("y")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_327 Err(e.into()) };
assert!(hb.matched && hb.matched_lines == 1);
assert_eq!(&*ob, &*rt::text(&[&big, &":2:xyz\n"]));
Ok(())
};
t_cleanup(&root);
end_327__
}
});
}

/// One raw filename's bytes as an owned buffer (argv words, expected output).
pub(crate) fn raw_path_b(s: &[u8]) -> Bytes {
path_bytes(s)
}

/// Writes `body` to `name` under the open directory `dir`.
pub(crate) fn raw_path_put(dir: &DirFd, name: &[u8], body: &[u8]) -> Result<(), Errno> {
let fd: Fd = dir.open_at_bytes(name, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420)?;
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
rt::os::write_all(fd, body)
}

/// Whether `hay` holds `needle` as a contiguous byte run.
pub(crate) fn raw_path_has(hay: &[u8], needle: &[u8]) -> bool {
rt::bytes::find(hay, 0, hay.len() as u64, needle) < hay.len() as u64
}

/// The base64 of `raw` in the standard alphabet ripgrep's JSON uses.
pub(crate) fn raw_path_b64(raw: &[u8]) -> Str {
let mut out: Str = Str::new();
rt::enc::push_base64(&mut out, raw, raw.len() as u64, Base64::Standard);
out
}

/// One raw path `parent` + `/` + `leaf`.
pub(crate) fn raw_path_join(parent: &[u8], leaf: &[u8]) -> Bytes {
let mut out: Bytes = path_bytes(parent);
rt::push_byte(&mut out, 47);
rt::push_bytes(&mut out, leaf);
out
}

/// The first index where `a` and `b` differ, or `a.len` when one runs out first.
pub(crate) fn raw_path_diff(a: &[u8], b: &[u8]) -> u64 {
let n: u64 = if a.len() < b.len() {
a.len() as u64
} else {
b.len() as u64
};
let mut i: u64 = 0;
while i < n && a[i as usize] == b[i as usize] {
i += 1;
}
i
}

/// Prints a search of `opts` over `path` (whose bytes are raw) into a fresh sink.
pub(crate) fn raw_path_search(path: &[u8], opts: &Options) -> Result<Bytes, rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let e: Engine = Engine::new(opts).map_err(rt::OneOf4::D)?;
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let _hit: FileHit = search_file(path, opts, &e, false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok(sink)
}

#[test]
fn issue_118_an_explicit_non_utf_8_path_argument_opens_argv_and_prints_its_exact_bytes() {
rt::testing::check(|| {
{
let _layer_335 = rt::tasks::deterministic();
let _layer_336 = rt::sys::SystemFs::provide();
let _layer_337 = rt::sys::SystemStdio::provide();
let _layer_338 = rt::sys::SystemProcess::provide();
let _layer_339 = rt::sys::SystemEnv::provide();
let _layer_340 = rt::sys::clock::Live::provide();

if !cfg!(target_os = "linux") {
return Ok(());
}
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_i118_argv")?;
let end_334__ = 'defer_334: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_334 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
match raw_path_put(dir, b"caf\xe9.log", b"TARGET here\n") { Ok(v) => v, Err(e) => break 'defer_334 Err(e.into()) };
let raw_path: Bytes = raw_path_join(root.as_bytes(), b"caf\xe9.log");
// The CLI path: lossy text words for the flag parser, exact bytes for the operand. The
// run proves the operand resolved and opened (a lossy rewrite would hit ENOENT).
let words: Vec<Bytes> = vec![raw_path_b(b"--no-config"), raw_path_b(b"-H"), raw_path_b(b"TARGET"), rt::clone_vec(&raw_path)];
let r: RunResult = match run_with_args(&[Str::lit("--no-config"), Str::lit("-H"), Str::lit("TARGET"), path_lossy(&raw_path)], &words) { Ok(v) => v, Err(e) => break 'defer_334 Err(e.into()) };
let opened: bool = r.matched && !r.had_error;
assert!(opened);
// The rendering pipeline over the same raw bytes: the path crosses unchanged.
let mut o: Options = Options::new();
o.mode = Mode::Lines;
o.with_filename = true;
o.line_number = false;
o.color = ColorMode::Never;
o.query = Str::lit("TARGET");
o.patterns = vec![Str::lit("TARGET")];
let got: Bytes = match raw_path_search(&raw_path, &o) { Ok(v) => v, Err(e) => break 'defer_334 Err(e.into()) };
let mut want: Bytes = rt::clone_vec(&raw_path);
rt::push_bytes(&mut want, b":TARGET here\n");
let gl: u64 = got.len() as u64;
let wl: u64 = want.len() as u64;
assert_eq!(gl, wl);
let at: u64 = raw_path_diff(&got, &want);
assert_eq!(at, gl);
Ok(())
};
t_cleanup(&root);
end_334__
}
});
}

#[test]
fn issue_118_walked_non_utf_8_names_stay_distinct_in_l_and_files_0() {
rt::testing::check(|| {
{
let _layer_342 = rt::tasks::deterministic();
let _layer_343 = rt::sys::SystemFs::provide();
let _layer_344 = rt::sys::SystemStdio::provide();
let _layer_345 = rt::sys::SystemProcess::provide();
let _layer_346 = rt::sys::SystemEnv::provide();

if !cfg!(target_os = "linux") {
return Ok(());
}
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_i118_walk")?;
let end_341__ = 'defer_341: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
match raw_path_put(dir, b"a\xffb.txt", b"TARGET ff\n") { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
match raw_path_put(dir, b"a\xfeb.txt", b"TARGET fe\n") { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
match raw_path_put(dir, b"bad\xffname.txt", b"TARGET bad\n") { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
match raw_path_put(dir, b"caf\xe9.log", b"TARGET cafe\n") { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
match raw_path_put(dir, b"plain.txt", b"TARGET plain\n") { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
let root_b: Bytes = path_bytes(root.as_bytes());
// `--files -0`: one raw NUL-terminated name per walked file.
let mut o: Options = Options::new();
o.mode = Mode::Files;
o.null_sep = true;
o.color = ColorMode::Never;
o.sort_mode = SortMode::None;
let mut sink: Bytes = Bytes::new();
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut ctx: Ctx = Ctx::new(0, 0);
let e: Engine = match Engine::new(&o) { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
let _out: ParDirOutcome = match par_search_dir(&root_b, RootPrefix::Keep, &None, &[], &o, &e, false, 1, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
let names = &sink[..];
let pair_names: bool = raw_path_has(names, b"a\xffb.txt") && raw_path_has(names, b"a\xfeb.txt");
assert!(pair_names);
let rest_names: bool = raw_path_has(names, b"bad\xffname.txt") && raw_path_has(names, b"caf\xe9.log");
assert!(rest_names);
// Never the lossy rewrite (U+FFFD), and all five files are distinct entries.
let clean_names: bool = !raw_path_has(names, b"\xef\xbf\xbd");
assert!(clean_names);
let five_names: bool = rt::bytes::count_byte(names, 0) == 5;
assert!(five_names);
// `-l`: only the matching names, raw bytes intact.
let mut l: Options = Options::new();
l.mode = Mode::List;
l.color = ColorMode::Never;
l.sort_mode = SortMode::None;
l.query = Str::lit("TARGET");
l.patterns = vec![Str::lit("TARGET")];
let mut lsink: Bytes = Bytes::new();
let mut ltotals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut lctx: Ctx = Ctx::new(0, 0);
let le: Engine = match Engine::new(&l) { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
let _lout: ParDirOutcome = match par_search_dir(&root_b, RootPrefix::Keep, &None, &[], &l, &le, false, 1, SinkMode::Buffer, &mut ltotals, &mut lsink, &mut lctx) { Ok(v) => v, Err(e) => break 'defer_341 Err(e.into()) };
let listed = &lsink[..];
let pair_listed: bool = raw_path_has(listed, b"a\xffb.txt") && raw_path_has(listed, b"a\xfeb.txt");
assert!(pair_listed);
let rest_listed: bool = raw_path_has(listed, b"bad\xffname.txt") && raw_path_has(listed, b"caf\xe9.log");
assert!(rest_listed);
let clean_listed: bool = !raw_path_has(listed, b"\xef\xbf\xbd");
assert!(clean_listed);
Ok(())
};
t_cleanup(&root);
end_341__
}
});
}

#[test]
fn issue_118_json_names_a_non_utf_8_path_with_base64_bytes_and_a_utf_8_path_with_text() {
rt::testing::check(|| {
{
let _layer_348 = rt::tasks::deterministic();
let _layer_349 = rt::sys::SystemFs::provide();
let _layer_350 = rt::sys::SystemStdio::provide();
let _layer_351 = rt::sys::SystemProcess::provide();
let _layer_352 = rt::sys::SystemEnv::provide();

if !cfg!(target_os = "linux") {
return Ok(());
}
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_i118_json")?;
let end_347__ = 'defer_347: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_347 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
match raw_path_put(dir, b"a\xffb.txt", b"TARGET bad\n") { Ok(v) => v, Err(e) => break 'defer_347 Err(e.into()) };
let raw_path: Bytes = raw_path_join(root.as_bytes(), b"a\xffb.txt");
let mut o: Options = Options::new();
o.json = true;
o.with_filename = true;
o.color = ColorMode::Never;
o.query = Str::lit("TARGET");
o.patterns = vec![Str::lit("TARGET")];
let got: Bytes = match raw_path_search(&raw_path, &o) { Ok(v) => v, Err(e) => break 'defer_347 Err(e.into()) };
let body = &got[..];
let jclean: bool = !raw_path_has(body, b"\xef\xbf\xbd");
assert!(jclean);
// The exact base64 ripgrep emits, in begin/match/end records.
let obj: Str = rt::text(&[&"{\"path\":{\"bytes\":\"", &raw_path_b64(&raw_path), &"\"}"]);
let jbytes: bool = raw_path_has(body, obj.as_bytes());
assert!(jbytes);
let jbegin: bool = raw_path_has(body, b"{\"type\":\"begin\",\"data\":{\"path\":{\"bytes\":\"");
assert!(jbegin);
let jmatch: bool = raw_path_has(body, b"{\"type\":\"match\",\"data\":{\"path\":{\"bytes\":\"");
assert!(jmatch);
let jend: bool = raw_path_has(body, b"{\"type\":\"end\",\"data\":{\"path\":{\"bytes\":\"");
assert!(jend);
// A valid UTF-8 name keeps ripgrep's text form.
match raw_path_put(dir, b"plain.txt", b"TARGET ok\n") { Ok(v) => v, Err(e) => break 'defer_347 Err(e.into()) };
let ok_path: Bytes = raw_path_join(root.as_bytes(), b"plain.txt");
let mut j: Options = Options::new();
j.json = true;
j.with_filename = true;
j.color = ColorMode::Never;
j.query = Str::lit("TARGET");
j.patterns = vec![Str::lit("TARGET")];
let got_ok: Bytes = match raw_path_search(&ok_path, &j) { Ok(v) => v, Err(e) => break 'defer_347 Err(e.into()) };
let ok_obj: Str = rt::text(&[&"{\"path\":{\"text\":\"", &path_lossy(&ok_path), &"\"}"]);
let jtext: bool = raw_path_has(&got_ok, ok_obj.as_bytes());
assert!(jtext);
Ok(())
};
t_cleanup(&root);
end_347__
}
});
}

#[test]
fn issue_118_an_implicit_root_searches_even_with_raw_positional_words() {
rt::testing::check(|| {
{
let _layer_353 = rt::tasks::deterministic();
let _layer_354 = rt::sys::SystemFs::provide();
let _layer_355 = rt::sys::SystemStdio::provide();
let _layer_356 = rt::sys::SystemProcess::provide();
let _layer_357 = rt::sys::SystemEnv::provide();
let _layer_358 = rt::sys::clock::Live::provide();

// `bgrep PATTERN` with no PATH keeps the implicit root `.`. The raw CLI words must never
// replace it, or the pattern is stat'ed as a path and the run dies with ENOENT.
let words: Vec<Bytes> = vec![raw_path_b(b"--no-config"), raw_path_b(b"-q"), raw_path_b(b"namespace")];
let r: RunResult = run_with_args(&[Str::lit("--no-config"), Str::lit("-q"), Str::lit("namespace")], &words)?;
assert!(r.matched);
assert!(!r.had_error);
assert_eq!(exit_code_for(r), 0);
Ok(())
}
});
}

#[test]
fn issue_118_heading_and_u_print_a_non_utf_8_path_as_raw_bytes() {
rt::testing::check(|| {
{
let _layer_360 = rt::tasks::deterministic();
let _layer_361 = rt::sys::SystemFs::provide();
let _layer_362 = rt::sys::SystemStdio::provide();
let _layer_363 = rt::sys::SystemProcess::provide();
let _layer_364 = rt::sys::SystemEnv::provide();

if !cfg!(target_os = "linux") {
return Ok(());
}
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_i118_render")?;
let end_359__ = 'defer_359: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_359 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
match raw_path_put(dir, b"a\xffb.txt", b"TARGET bad\n") { Ok(v) => v, Err(e) => break 'defer_359 Err(e.into()) };
let raw_path: Bytes = raw_path_join(root.as_bytes(), b"a\xffb.txt");
// `--heading`: the heading is the file's exact bytes, never U+FFFD.
let mut h: Options = Options::new();
h.heading = true;
h.with_filename = true;
h.line_number = false;
h.color = ColorMode::Never;
h.query = Str::lit("TARGET");
h.patterns = vec![Str::lit("TARGET")];
let got_h: Bytes = match raw_path_search(&raw_path, &h) { Ok(v) => v, Err(e) => break 'defer_359 Err(e.into()) };
let hb = &got_h[..];
assert!(raw_path_has(hb, b"a\xffb.txt"));
let hclean: bool = !raw_path_has(hb, b"\xef\xbf\xbd");
assert!(hclean);
// `-U`: the multiline prefix carries the same exact bytes.
let mut m: Options = Options::new();
m.multiline = true;
m.with_filename = true;
m.line_number = false;
m.color = ColorMode::Never;
m.query = Str::lit("TARGET");
m.patterns = vec![Str::lit("TARGET")];
let got_m: Bytes = match raw_path_search(&raw_path, &m) { Ok(v) => v, Err(e) => break 'defer_359 Err(e.into()) };
let mb = &got_m[..];
assert!(raw_path_has(mb, b"a\xffb.txt"));
let mclean: bool = !raw_path_has(mb, b"\xef\xbf\xbd");
assert!(mclean);
Ok(())
};
t_cleanup(&root);
end_359__
}
});
}

#[test]
fn issue_118_l_ancestor_ids_walk_non_utf_8_parent_names_by_raw_bytes() {
rt::testing::check(|| {
{
let _layer_366 = rt::tasks::deterministic();
let _layer_367 = rt::sys::SystemFs::provide();

if !cfg!(target_os = "linux") {
return Ok(());
}
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_i118_anc")?;
let end_365__ = 'defer_365: {
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_365 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
match dir.mkdir_at_bytes(b"par\xff", 493) { Ok(v) => v, Err(e) => break 'defer_365 Err(e.into()) };
let child: Bytes = raw_path_join(root.as_bytes(), b"par\xff");
let ids: Vec<FileId> = follow_ancestor_ids(&child);
// Both the non-UTF-8 directory and its parent are in the chain: the old lossy decode
// turned \xff into U+FFFD, so `lstat` missed the directory and `-L` loop detection
// could not see an ancestor above a non-UTF-8 root.
let self_ok: bool = match path_dev_ino_bytes(&child) {
Some(id) => ancestors_contain(&ids, id),
None => false,
};
assert!(self_ok);
let root_ok: bool = match path_dev_ino_bytes(root.as_bytes()) {
Some(id) => ancestors_contain(&ids, id),
None => false,
};
assert!(root_ok);
Ok(())
};
t_cleanup(&root);
end_365__
}
});
}

#[test]
fn issue_118_l_ancestor_ids_chain_a_relative_non_utf_8_root_into_cwd() {
rt::testing::check(|| {
{
let _layer_368 = rt::tasks::deterministic();
let _layer_369 = rt::sys::SystemFs::provide();

// A relative root's raw parent chain ends at its first component, so everything it is
// nested under is above the cwd: without chaining there, a symlink inside a relative
// `pear\xff` could point above the root and escape `-L` loop detection.
let ids: Vec<FileId> = follow_ancestor_ids(b"pear\xff");
let cwd: Str = rt::sys::fs::resolve(".")?;
let cwd_ok: bool = match path_dev_ino_bytes(cwd.as_bytes()) {
Some(id) => ancestors_contain(&ids, id),
None => false,
};
assert!(cwd_ok);
let root_ok: bool = match path_dev_ino_bytes(b"/") {
Some(id) => ancestors_contain(&ids, id),
None => false,
};
assert!(root_ok);
Ok(())
}
});
}

#[test]
fn homebrew_tap_36_a_fifo_or_dev_fd_pipe_keeps_bgrep_s_own_stream_never_seeking_or_mapping_it() {
rt::testing::check(|| {
{
let _layer_371 = rt::tasks::deterministic();
let _layer_372 = rt::sys::SystemFs::provide();
let _layer_373 = rt::sys::SystemProcess::provide();

// Windows has no FIFOs to build.
let declined: bool = {
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_fifo")?;
let end_370__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_370: {
rt::Flow::Value({
let fifo: Str = rt::path::join(&root, "late.fifo");
let mut mk = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk, "mkfifo");
rt::sys::arg(&mut mk, &fifo);
let _ = match rt::sys::process::run_status(&mk) { Ok(v) => v, Err(e) => break 'defer_370 rt::Flow::Return(Err(e.into())) };
// Non-blocking, so no writer is needed: only the descriptor's kind matters.
let fd: Fd = match rt::os::open(&fifo, rt::os::O_RDONLY | rt::os::O_NONBLOCK, 0) { Ok(v) => v, Err(e) => break 'defer_370 rt::Flow::Return(Err(e.into())) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let o: Options = named_opts(MmapMode::Always);
let e: Engine = match Engine::new(&o) { Ok(v) => v, Err(e) => break 'defer_370 rt::Flow::Return(Err(e.into())) };
let paint: Paint = make_paint(fifo.as_bytes(), &o, false, Shape::Plain);
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: None, matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut carry: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let at: u64 = 118898;
let left: bool = matches!(match finish_late_nul(fifo.as_bytes(), &o, &e, at, &mut st, &mut carry, &mut sink, &mut ctx, &paint, Shape::Plain, fd, SinkMode::Buffer, PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_370 rt::Flow::Return(Err(e.into())) }, None);
left && sink.is_empty() && st.base == 0
})
};
t_cleanup(&root);
match end_370__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => return v,
}
};
assert!(declined);
Ok(())
}
});
}

pub(crate) fn assert_word_wins(argv: &[Str]) -> Result<(), Fault> {
let o: Options = argv_opts(argv)?;
assert!(o.word && !o.line_regexp);
Ok(())
}

pub(crate) fn assert_line_wins(argv: &[Str]) -> Result<(), Fault> {
let o: Options = argv_opts(argv)?;
assert!(!o.word && o.line_regexp);
Ok(())
}

pub(crate) fn cfg_opts(argv: &[Str]) -> Result<Options, Fault> {
let raw: Vec<Bytes> = roots_from_text(argv);
let eff: Vec<Bytes> = expand_config_argv_bytes(&raw);
parse_argv_bytes(&eff)
}

#[test]
fn issue_1379_w_word_regexp_and_x_line_regexp_obey_last_flag_wins() {
rt::testing::check(|| {
let sample: Str = Str::lit("foo\nfoo bar\nxfoo\n");
// Singles, short pairs, repeats, long forms, and mixed short/long forms.
assert_word_wins(&[Str::lit("-w"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("--word-regexp"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-w"), Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-x"), Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("--line-regexp"), Str::lit("--word-regexp"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("--line-regexp"), Str::lit("-w"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-x"), Str::lit("--word-regexp"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-x"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("--line-regexp"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-x"), Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-w"), Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("--word-regexp"), Str::lit("--line-regexp"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("--word-regexp"), Str::lit("-x"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-w"), Str::lit("--line-regexp"), Str::lit("foo")])?;
// Clustered short flags, repeated clusters, and trailing value flags.
assert_word_wins(&[Str::lit("-xw"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-xwxw"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-xxw"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-xwe"), Str::lit("foo")])?;
assert_word_wins(&[Str::lit("-xwefoo")])?;
let ixw: Options = argv_opts(&[Str::lit("-ixw"), Str::lit("foo")])?;
assert!(ixw.word && !ixw.line_regexp && ixw.ignore_case);
assert_line_wins(&[Str::lit("-wx"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-wxwx"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-wwx"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-wxe"), Str::lit("foo")])?;
assert_line_wins(&[Str::lit("-wxefoo")])?;
let iwx: Options = argv_opts(&[Str::lit("-iwx"), Str::lit("foo")])?;
assert!(!iwx.word && iwx.line_regexp && iwx.ignore_case);
// Flags after the positional pattern override earlier ones; `--` and `-e` keep `-w`/`-x` as data.
assert_word_wins(&[Str::lit("-x"), Str::lit("foo"), Str::lit("-w")])?;
assert_line_wins(&[Str::lit("-w"), Str::lit("foo"), Str::lit("-x")])?;
let dd_w: Options = argv_opts(&[Str::lit("-x"), Str::lit("--"), Str::lit("-w")])?;
assert!(!dd_w.word && dd_w.line_regexp && dd_w.query == "-w");
let opt_w: Options = argv_opts(&[Str::lit("-x"), Str::lit("-e"), Str::lit("-w")])?;
assert!(!opt_w.word && opt_w.line_regexp && opt_w.query == "-w");
let dd_x: Options = argv_opts(&[Str::lit("-w"), Str::lit("--"), Str::lit("-x")])?;
assert!(dd_x.word && !dd_x.line_regexp && dd_x.query == "-x");
// ripgrep 15.2.0 rejects --no-word-regexp and --no-line-regexp.
assert!(parse_fails(&vec![Str::lit("--no-word-regexp"), Str::lit("foo")]));
assert!(parse_fails(&vec![Str::lit("--no-line-regexp"), Str::lit("foo")]));
assert!(parse_fails(&vec![Str::lit("-x"), Str::lit("--no-line-regexp"), Str::lit("foo")]));
assert!(parse_fails(&vec![Str::lit("-w"), Str::lit("--no-word-regexp"), Str::lit("foo")]));
// Live search output matches ripgrep across default, -F, -P, and -U paths.
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-xw"), Str::lit("foo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-wx"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--line-regexp"), Str::lit("--word-regexp"), Str::lit("foo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--word-regexp"), Str::lit("--line-regexp"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-xwefoo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-wxefoo")])?)?, "foo\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("foo"), Str::lit("-w")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out("-w\n-w x\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("--"), Str::lit("-w")])?)?, "-w\n");
assert_eq!(&*whole_out("-w\n-w x\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("-e"), Str::lit("-w")])?)?, "-w\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out("-foo-\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-w"), Str::lit("-x"), Str::lit("--"), Str::lit("-foo-")])?)?, "-foo-\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-x"), Str::lit("-w"), Str::lit("foo")])?)?, "foo\nfoo bar\n");
assert_eq!(&*whole_out(&sample, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-w"), Str::lit("-x"), Str::lit("foo")])?)?, "foo\n");
// Config precedence: config args prepend CLI args, so CLI overrides config and later config lines win.
{
let _layer_375 = rt::tasks::deterministic();
let _layer_376 = rt::sys::SystemFs::provide();
let _layer_377 = rt::sys::SystemProcess::provide();
let _layer_378 = rt::sys::env::Test::provide();
let _layer_379 = rt::sys::stdio::Capture::provide();
let _layer_380 = rt::sys::clock::Live::provide();

let root: Str = t_fresh("bgrep_1379_cfg")?;
let end_374__ = 'defer_374: {
let word_only: Str = match t_text(&root, "word.txt", "foo bar\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let sub_only: Str = match t_text(&root, "sub.txt", "xfoo\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let dash_w: Str = match t_text(&root, "dash_w.txt", "-w x\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let cfg_x: Str = match t_text(&root, "cfg_x", "-x\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let cfg_w: Str = match t_text(&root, "cfg_w", "-w\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let cfg_xw: Str = match t_text(&root, "cfg_xw", "-x\n-w\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let cfg_wx: Str = match t_text(&root, "cfg_wx", "-w\n-x\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
let cfg_lr: Str = match t_text(&root, "cfg_lr", "--line-regexp\n") { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &cfg_x);
let c_xw: Options = match cfg_opts(&[Str::lit("-w"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
assert!(c_xw.word && !c_xw.line_regexp);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("-w"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("-w"), Str::lit("foo"), sub_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
let c_cl_xw: Options = match cfg_opts(&[Str::lit("-xw"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
assert!(c_cl_xw.word && !c_cl_xw.line_regexp);
let c_cl_wx: Options = match cfg_opts(&[Str::lit("-wx"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
assert!(!c_cl_wx.word && c_cl_wx.line_regexp);
let c_nocfg: Options = match cfg_opts(&[Str::lit("--no-config"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
assert!(!c_nocfg.word && !c_nocfg.line_regexp);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("--no-config"), Str::lit("foo"), sub_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("--"), Str::lit("-w"), dash_w.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("-e"), Str::lit("-w"), dash_w], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &cfg_w);
let c_wx: Options = match cfg_opts(&[Str::lit("-x"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
assert!(!c_wx.word && c_wx.line_regexp);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("-x"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &cfg_xw);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &cfg_wx);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &cfg_lr);
let c_long: Options = match cfg_opts(&[Str::lit("--word-regexp"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) };
assert!(c_long.word && !c_long.line_regexp);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("--word-regexp"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
// BGREP_CONFIG_PATH overrides RIPGREP_CONFIG_PATH; CLI still overrides BGREP_CONFIG_PATH.
rt::sys::env::Test::set("RIPGREP_CONFIG_PATH", &cfg_w);
rt::sys::env::Test::set("BGREP_CONFIG_PATH", &cfg_x);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
assert!((match run_with_args(&[Str::lit("-q"), Str::lit("-w"), Str::lit("foo"), word_only.clone()], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
rt::sys::env::Test::set("BGREP_CONFIG_PATH", "");
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("-x"), Str::lit("foo"), word_only], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
assert!(!(match run_with_args(&[Str::lit("-q"), Str::lit("foo"), sub_only], &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_374 Err(e.into()) }).matched);
Ok(())
};
t_cleanup(&root);
end_374__
}
});
}

#[test]
fn follow_child_check_refuses_unavailable_and_cyclic_ancestor_fileids_and_preserves_high_word() {
rt::testing::check(|| {
let zero_id = rt::sys::stat_meta(rt::sys::zero_stat()).file_id();
assert!(matches!(zero_id, None));
assert!(matches!(follow_child_check(&[], zero_id), Err(FollowRefusal::NoFileId)));
let a = FileId { dev: 7, low: 0, high: 1 };
let b = FileId { dev: 7, low: 0, high: 2 };
assert!(matches!(follow_child_check(&[a], Some(a)), Err(FollowRefusal::Loop)));
assert!(matches!(follow_child_check(&[a], Some(b)), Ok(_)));
assert!(fmt_follow_refusal(FollowRefusal::NoFileId, b"sub").contains("unavailable"));
assert!(fmt_follow_refusal(FollowRefusal::Loop, b"sub").contains("loop"));
assert_eq!(&*fmt_follow_refusal(FollowRefusal::StatFailed(libc::EACCES), b"sub"), &*fmt_errno_msg(b"sub", libc::EACCES));
{
let bad: DirFd = rt::DirFd::from_raw(-1);
let res = follow_dir_check(&[], &bad);
let _ = rt::DirFd::into_raw(bad);
assert!((match res {
Err(FollowRefusal::StatFailed(code)) => code == libc::EBADF,
_ => false,
}));
Ok(())
}
});
}

#[test]
fn fmt_follow_refusal_escapes_control_separator_bidi_and_ill_formed_utf_8_path_bytes() {
rt::testing::check(|| {
let raw: &[u8] = b"dir/\x1b[31m\n\x7f\xc2\x9b\xe2\x80\xa8\xe2\x80\xae\xff";
let want = "dir/\\x1b[31m\\n\\x7f\\u{009b}\\u{2028}\\u{202e}\\xff";
assert_eq!(&*fmt_follow_refusal(FollowRefusal::NoFileId, raw), &*rt::text(&[&"hgrep: ", &want, &": skipping directory under -L because its file identity is unavailable"]));
assert_eq!(&*fmt_follow_refusal(FollowRefusal::Loop, raw), &*rt::text(&[&"hgrep: File system loop found: ", &want, &" points to an ancestor"]));
assert!(fmt_follow_refusal(FollowRefusal::StatFailed(libc::EACCES), raw).starts_with(&*rt::text(&[&"hgrep: ", &want, &": "])));
assert!(fmt_errno_msg(raw, libc::EACCES).starts_with(&*rt::text(&[&"hgrep: ", &want, &": "])));
assert_eq!(&*fmt_walk_err("d\x1b[31m\nx"), "hgrep: d\\x1b[31m\\nx: could not be read");
assert_eq!(&*fmt_walk_err("hgrep: d\x1b[31m\nx"), "hgrep: d\\x1b[31m\\nx");
assert!(fmt_follow_refusal(FollowRefusal::Loop, b"up\xff") != fmt_follow_refusal(FollowRefusal::Loop, "up\u{fffd}".as_bytes()));
assert_eq!(&*fmt_follow_refusal(FollowRefusal::NoFileId, "caf\u{e9}/ok".as_bytes()), "hgrep: caf\u{e9}/ok: skipping directory under -L because its file identity is unavailable");
Ok(())
});
}
