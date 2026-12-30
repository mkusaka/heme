//! `apps/bgrep/compression_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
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
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

/// Encodes `body` as a pure-Blood gzip member and writes it to `root/name`.
pub(crate) fn archive_write_gz(root: &str, name: &str, body: &[u8]) -> Result<Str, IoError> {
let p: Str = t_host_join(root, name);
rt::sys::fs::write(&p, &heme_compress::gzip::compress(body))?;
Ok(p.clone())
}

/// Encodes `body` as a pure-Blood zstd frame and writes it to `root/name`.
pub(crate) fn archive_write_zst(root: &str, name: &str, body: &[u8]) -> Result<Str, IoError> {
let p: Str = t_host_join(root, name);
rt::sys::fs::write(&p, &heme_compress::zstd::compress(body))?;
Ok(p.clone())
}

/// Formats `"path":{"text":<json-escaped path>}` via `std.json.push_str`, matching `output.blood`.
pub(crate) fn archive_json_path(path: &str) -> Str {
let mut b: Bytes = Bytes::new();
rt::push_bytes(&mut b, "\"path\":{\"text\":".as_bytes());
rt::json::push_str(&mut b, path);
rt::push_bytes(&mut b, "}".as_bytes());
rt::text::from_utf8_lossy(&b)
}

/// Runs `tool flags -- src` with stdout captured into `out_path`; whether it succeeded.
pub(crate) fn compress_with(tool: &str, flags: &[Str], src: &str, out_path: &str) -> bool {
let mut cmd: Command = rt::sys::command(tool);
for a in flags.iter() {
rt::sys::arg(&mut cmd, a);
}
rt::sys::arg(&mut cmd, "--");
rt::sys::arg(&mut cmd, src);
cmd.stdout = Stream::File { path: rt::owned(&out_path), append: false };
cmd.stderr = Stream::Null;
match 'try_2: {
let out = match rt::sys::process::run_status(&cmd) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(match out.status {
Exit::Code(code) => {
assert_eq!(code, 0);
true
},
_ => {
assert!(false);
false
},
})
} { Ok(v) => v, Err(IoError { kind: IoKind::NotFound, .. }) => false, Err(IoError { .. }) => {
assert!(false);
false
}, }
}

/// Searches `paths` in order through one [[Ctx]], as `main` does for explicit roots.
pub(crate) fn archive_zip_seq(paths: &Vec<Str>, argv: &[Str]) -> Result<(bool, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(argv).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let mut matched: bool = false;
for i in 0..paths.len() as u64 {
let hit: FileHit = search_compressed_path(paths[i as usize].as_bytes(), &opts, &e, color, file_shape(&opts), &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
if hit.matched {
matched = true;
}
}
Ok((matched, rt::text::from_utf8_lossy(&sink)))
}

/// Counts NUL bytes, so a raw binary dump cannot pass for text.
pub(crate) fn count_nuls(s: &str) -> u64 {
let mut n: u64 = 0;
for i in 0..s.len() as u64 {
if s.as_bytes()[i as usize] == 0 {
n = n + 1;
}
}
n
}

/// Runs a `-z` directory search through the live parallel walker: `(matched, had_error, stdout)`.
pub(crate) fn search_archive_dir(root: &str, argv: &[Str]) -> Result<(bool, bool, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let (res, out) = t_walk_result(root, argv)?;
Ok((res.matched, res.had_error, out))
}

/// One `-z` walk at `workers`, with the totals it accumulated. Two runs of the same tree differ
/// only in `elapsed_ns`, which callers never compare: everything else is what the pool must keep
/// identical however many workers split the directory.
pub(crate) fn archive_dir_at(root: &str, argv: &[Str], workers: u64) -> Result<(ParDirOutcome, Totals, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = t_opts(argv).map_err(rt::OneOf3::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf3::C)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let excludes: Vec<heme_walk::Glob> = walk_excludes(&opts.globs);
let out: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &excludes, &opts, &e, false, workers, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((out, totals, rt::text::from_utf8_lossy(&sink)))
}

/// `out`'s lines sorted, so an unsorted (`-j > 1`) run's batch interleaving can be compared with
/// `-j 1`: the default `--sort=none` stream promises the same lines, never one arrival order.
pub(crate) fn archive_lines_eq(a: &str, b: &str) -> bool {
let mut x: Vec<Str> = rt::text::split(a, "\n");
let mut y: Vec<Str> = rt::text::split(b, "\n");
rt::sure(rt::vec_::sort_by(&mut x, |p: &Str, q: &Str| -> Result<_, std::convert::Infallible> { Ok(p.cmp(q)) }));
rt::sure(rt::vec_::sort_by(&mut y, |p: &Str, q: &Str| -> Result<_, std::convert::Infallible> { Ok(p.cmp(q)) }));
if x.len() != y.len() {
return false;
}
for i in 0..x.len() as u64 {
if x[i as usize] != y[i as usize] {
return false;
}
}
true
}

/// Writes `body` twice: `name.gz` as a gzip member and `name.zst` as a zstd frame.
pub(crate) fn archive_write_both(root: &str, name: &str, body: &[u8]) -> Result<(), IoError> {
let _g: Str = archive_write_gz(root, &rt::text(&[&name, &".gz"]), body)?;
let _z: Str = archive_write_zst(root, &rt::text(&[&name, &".zst"]), body)?;
Ok(())
}

#[test]
fn z_and_search_zip_parse_in_every_spelling_and_no_search_zip_turns_it_back_off() {
rt::testing::check(|| {
assert!(t_opts(&[Str::lit("-z"), Str::lit("needle")])?.search_zip);
assert!(t_opts(&[Str::lit("--search-zip"), Str::lit("needle")])?.search_zip);
assert!(!t_opts(&[Str::lit("needle")])?.search_zip);
// Last flag wins, like every other bgrep boolean pair.
assert!(!t_opts(&[Str::lit("-z"), Str::lit("--no-search-zip"), Str::lit("needle")])?.search_zip);
assert!(t_opts(&[Str::lit("--no-search-zip"), Str::lit("-z"), Str::lit("needle")])?.search_zip);
assert!(help_text().contains("--search-zip"));
assert_eq!(VERSION_TEXT, &*rt::text(&[&"hgrep ", &VERSION_TRIPLE]));
Ok(())
});
}

#[test]
fn z_decodes_gzip_and_zstd_into_the_plain_slice_search_explicit_roots() {
rt::testing::check(|| {
{
let _layer_6 = rt::tasks::deterministic();
let _layer_7 = rt::sys::SystemFs::provide();
let _layer_8 = rt::sys::SystemProcess::provide();
let _layer_9 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-exp")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let body: Vec<u8> = "needle in gz\nsecond needle line\nplain\n".as_bytes().to_vec();
let gz: Str = archive_write_gz(&root, "a.txt.gz", &body)?;
let zst: Str = archive_write_zst(&root, "a.txt.zst", &body)?;
let (hg, outg) = t_zip(&gz, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hg.matched && hg.matched_lines == 2);
assert_eq!(&*outg, &*rt::text(&[&gz, &":needle in gz\n", &gz, &":second needle line\n"]));
let (hz, outz) = t_zip(&zst, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hz.matched && hz.matched_lines == 2);
assert_eq!(&*outz, &*rt::text(&[&zst, &":needle in gz\n", &zst, &":second needle line\n"]));
// `-c` and `-l` and `--json` ride the same slice matcher, so they need no `-z` knowledge.
let (hc, outc) = t_zip(&gz, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
assert!(hc.matched && outc == rt::text(&[&gz, &":2\n"]));
let (hl, outl) = t_zip(&gz, &[Str::lit("-z"), Str::lit("-l"), Str::lit("needle")])?;
assert!(hl.matched && outl == rt::text(&[&gz, &"\n"]));
let (hj, outj) = t_zip(&gz, &[Str::lit("-z"), Str::lit("--json"), Str::lit("needle")])?;
assert!(hj.matched && hj.matches == 2);
assert!(outj.contains(&*archive_json_path(&gz)));
assert!(outj.contains("needle in gz"));
assert!(outj.contains("\"type\":\"match\""));
Ok(())
}
});
}

#[test]
fn z_walks_a_directory_plain_files_pass_through_gzip_and_zstd_decode_l_and_json_agree() {
rt::testing::check(|| {
{
let _layer_10 = rt::tasks::deterministic();
let _layer_11 = rt::sys::SystemFs::provide();
let _layer_12 = rt::sys::SystemEnv::provide();
let _layer_13 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-dir")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let plain: Str = t_text(&root, "b_plain.txt", "needle plain\n")?;
let src: Str = t_text(&root, "a_src.txt", "needle compressed\n")?;
let comp_body: Vec<u8> = "needle compressed\n".as_bytes().to_vec();
let gz: Str = archive_write_gz(&root, "c_gz.txt.gz", &comp_body)?;
let zst: Str = archive_write_zst(&root, "d_zst.txt.zst", &comp_body)?;
let (matched, bad, out) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert!(matched && !bad);
assert_eq!(&*out, &*rt::text(&[&src, &":needle compressed\n", &plain, &":needle plain\n", &gz, &":needle compressed\n", &zst, &":needle compressed\n"]));
let (_m1, _b1, out_l) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("-l"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert_eq!(&*out_l, &*rt::text(&[&src, &"\n", &plain, &"\n", &gz, &"\n", &zst, &"\n"]));
let (_m2, _b2, out_c) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("-c"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert_eq!(&*out_c, &*rt::text(&[&src, &":1\n", &plain, &":1\n", &gz, &":1\n", &zst, &":1\n"]));
let (_m3, _b3, out_j) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("--json"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert!(out_j.contains(&*archive_json_path(&gz)));
assert!(out_j.contains("\"text\":\"needle compressed\\n\""));
// And the same tree without `-z` sees only the plain file's text.
let (_m4, _b4, out_off) = search_archive_dir(&root, &[Str::lit("--sort"), Str::lit("path"), Str::lit("needle"), Str::lit("-g"), Str::lit("*.txt")])?;
assert_eq!(&*out_off, &*rt::text(&[&src, &":needle compressed\n", &plain, &":needle plain\n"]));
Ok(())
}
});
}

// Issue #11: a flat directory of archives was ONE 64-file work item, so the pool started one
// worker and `-j 1`, `-j 8` and `-j 16` all measured the same wall time. `-z` now splits a
// directory's files at [[PAR_ZIP_BATCH_FILES]], and these tests hold every observable to the
// single-threaded answer.
#[test]
fn z_fans_a_flat_archive_tree_across_workers_with_identical_output_and_counts_issue_11() {
rt::testing::check(|| {
{
let _layer_15 = rt::tasks::deterministic();
let _layer_16 = rt::sys::SystemFs::provide();
let _layer_17 = rt::sys::SystemProcess::provide();
let _layer_18 = rt::sys::SystemEnv::provide();
let _layer_19 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-par")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// Eight names, each written as a gzip member and a zstd frame: 16 archives, two matching
// lines each, in ONE flat directory.
let mut k: u64 = 0;
while k < 8 {
let body: Vec<u8> = rt::text(&[&"needle one ", &k, &"\nfiller ", &k, &"\nneedle two ", &k, &"\n"]).as_bytes().to_vec();
archive_write_both(&root, &rt::text(&[&"w", &k]), &body)?;
k += 1;
}
// The fan-out rule itself: `-z` splits at [[PAR_ZIP_BATCH_FILES]] for both walkers, so a
// 16-archive directory is more work items than any test's worker count; a plain run keeps
// its plain batch sizes and this test could not observe the difference.
let zo: Options = t_opts(&[Str::lit("-z"), Str::lit("needle")])?;
let po: Options = t_opts(&[Str::lit("needle")])?;
assert_eq!(walk_batch_files(&zo, PAR_BATCH_FILES), PAR_ZIP_BATCH_FILES);
assert_eq!(walk_batch_files(&zo, SORT_BATCH_FILES), PAR_ZIP_BATCH_FILES);
assert_eq!(walk_batch_files(&po, PAR_BATCH_FILES), PAR_BATCH_FILES);
assert_eq!(walk_batch_files(&po, SORT_BATCH_FILES), SORT_BATCH_FILES);
assert!(16 / PAR_ZIP_BATCH_FILES >= 8);
// `--sort=path` is the deterministic order, so more workers must not move one byte.
let (s1, st1, sout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 1)?;
let (s8, st8, sout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 8)?;
assert!(s1.matched && !s1.had_error && s8.matched && !s8.had_error);
assert_eq!(&*sout8, &*sout1);
assert!(st1.searches == 16 && st8.searches == 16);
assert!(st1.matched_files == 16 && st8.matched_files == 16);
assert!(st1.lines == 32 && st8.lines == 32);
assert!(st1.bytes > 0 && st1.bytes == st8.bytes);
assert_eq!(st1.matches, st8.matches);
assert_eq!(st1.bytes_printed, st8.bytes_printed);
// The default `--sort=none` stream promises the same lines, never one arrival order.
let (u1, ut1, uout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("needle")], 1)?;
let (u8, ut8, uout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("needle")], 8)?;
assert!(u1.matched && !u1.had_error && u8.matched && !u8.had_error);
assert!(archive_lines_eq(&uout1, &uout8));
assert!(ut1.searches == ut8.searches && ut1.matched_files == ut8.matched_files);
assert!(ut1.lines == ut8.lines && ut1.bytes == ut8.bytes && ut1.matches == ut8.matches);
assert_eq!(ut1.bytes_printed, ut8.bytes_printed);
// -l, -c, -m 1 and -q keep their own contract at either pool size.
let (l1, _lt1, lout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-l"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 1)?;
let (l8, _lt8, lout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-l"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 8)?;
assert!(l1.matched && l8.matched && lout8 == lout1);
assert_eq!(rt::text::count(&lout1, "\n"), 16);
let (c1, ct1, cout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-c"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 1)?;
let (c8, ct8, cout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-c"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 8)?;
assert!(c1.matched && c8.matched && cout8 == cout1);
assert_eq!(rt::text::count(&cout1, "\n"), 16);
assert!(ct1.lines == 32 && ct8.lines == 32);
let (_m1, mt1, mout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-m"), Str::lit("1"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 1)?;
let (_m8, mt8, mout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-m"), Str::lit("1"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 8)?;
assert!(mout8 == mout1 && mt1.lines == 16 && mt8.lines == 16);
let (q1, _qt1, qout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-q"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 1)?;
let (q8, _qt8, qout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("-q"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 8)?;
assert!(q1.matched && q8.matched && !q1.had_error && !q8.had_error);
assert!(qout1 == "" && qout8 == "");
Ok(())
}
});
}

#[test]
fn z_multi_file_worker_parity_keeps_the_walked_binary_nul_rule_issue_11() {
rt::testing::check(|| {
{
let _layer_20 = rt::tasks::deterministic();
let _layer_21 = rt::sys::SystemFs::provide();
let _layer_22 = rt::sys::SystemProcess::provide();
let _layer_23 = rt::sys::SystemEnv::provide();
let _layer_24 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-par-bin")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// A walked compressed file stops at its first decoded NUL: the line before it is searched,
// the line after it never prints. A bigger pool must not change that verdict.
let mut body: Vec<u8> = "needle before\n".as_bytes().to_vec();
body.push(0);
let tail: Vec<u8> = "needle after\nmore\n".as_bytes().to_vec();
body.extend_from_slice(&tail);
archive_write_both(&root, "bin", &body)?;
let plain: Vec<u8> = "needle text\n".as_bytes().to_vec();
archive_write_both(&root, "txt", &plain)?;
let (b1, bt1, bout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 1)?;
let (b8, bt8, bout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")], 8)?;
assert!(b1.matched && b8.matched && !b1.had_error && !b8.had_error);
assert_eq!(&*bout8, &*bout1);
assert!(bt1.searches == bt8.searches && bt1.matched_files == bt8.matched_files);
assert!(bt1.lines == bt8.lines && bt1.bytes == bt8.bytes && bt1.matches == bt8.matches);
assert!(bout1.contains("needle before"));
assert!(!bout1.contains("needle after"));
let (_u1, _ut1, uout1) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("needle")], 1)?;
let (_u8, _ut8, uout8) = archive_dir_at(&root, &[Str::lit("-z"), Str::lit("needle")], 8)?;
assert!(archive_lines_eq(&uout1, &uout8));
Ok(())
}
});
}

#[test]
fn z_reports_a_corrupt_gzip_on_stderr_and_exits_2_and_a_walk_gets_a_clean_reason() {
rt::testing::check(|| {
{
let _layer_26 = rt::tasks::deterministic();
let _layer_27 = rt::sys::SystemFs::provide();
let _layer_28 = rt::sys::SystemProcess::provide();
let _layer_29 = rt::sys::SystemStdio::provide();
let _layer_30 = rt::sys::SystemEnv::provide();
let _layer_31 = rt::sys::clock::Live::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-bad")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let bad: Str = t_text(&root, "bad.txt.gz", "this is not gzip data\n")?;
let zopts: Options = t_opts(&[Str::lit("-z"), Str::lit("needle")])?;
let zeng: Engine = Engine::new(&zopts)?;
let mut zsink: Bytes = Bytes::new();
let mut zctx: Ctx = Ctx::new(0, 0);
let code: i32 = match 'try_25: {
let _h: FileHit = match search_compressed_path(bad.as_bytes(), &zopts, &zeng, false, Shape::Plain, &mut zsink, &mut zctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(-1)
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => code, Err(rt::OneOf2::B(NotFound {  })) => -2, };
assert!(is_zip_err(code));
assert_eq!(&*zip_err_message(code), "not a valid compressed file");
assert_eq!(&*fmt_errno_msg(bad.as_bytes(), code), &*rt::text(&[&"hgrep: ", &bad, &": not a valid compressed file"]));
// The CLI's own exit code: a decode refusal is `had_error`, never a silent miss.
let res: RunResult = run_with_args(&[Str::lit("-z"), Str::lit("needle"), bad.clone()], &Vec::new())?;
assert!(res.had_error && !res.matched);
assert_eq!(exit_code_for(RunResult { matched: res.matched, had_error: res.had_error, quiet: false }), 2);
// A walk diagnoses the same file and still searches its siblings.
let ok: Str = t_text(&root, "ok.txt", "needle fine\n")?;
// A walk diagnoses the corrupt file and still searches its sibling; the refusal is what
// reaches stderr (once) and forces exit 2.
let (matched, had_error, out) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert!(matched && had_error);
assert_eq!(&*out, &*rt::text(&[&ok, &":needle fine\n"]));
Ok(())
}
});
}

#[test]
fn z_walks_and_reads_bzip2_files_through_the_tool_fallback() {
rt::testing::check(|| {
{
let _layer_32 = rt::tasks::deterministic();
let _layer_33 = rt::sys::SystemFs::provide();
let _layer_34 = rt::sys::SystemProcess::provide();
let _layer_35 = rt::sys::SystemEnv::provide();
let _layer_36 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-bz2")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = t_text(&root, "src.txt", "needle bz2\n")?;
let bz: Str = t_host_join(&root, "a.txt.bz2");
let made: bool = compress_with("bzip2", &[Str::lit("-z"), Str::lit("-c")], &src, &bz);
if made {
// Explicit: the tool runs in process-list order and the decoded bytes are searched.
let (hit, out) = t_zip(&bz, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hit.matched && out == rt::text(&[&bz, &":needle bz2\n"]));
// Walked: the worker provides the process layer for this call, so the tool runs and the
// decoded bytes stream through the same search (this used to report a worker refusal).
let (matched, had_error, out_w) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert!(matched && !had_error);
assert_eq!(&*out_w, &*rt::text(&[&bz, &":needle bz2\n", &src, &":needle bz2\n"]));
};
Ok(())
}
});
}

#[test]
fn z_starts_a_fresh_a_b_c_window_for_every_explicit_compressed_file() {
rt::testing::check(|| {
{
let _layer_37 = rt::tasks::deterministic();
let _layer_38 = rt::sys::SystemFs::provide();
let _layer_39 = rt::sys::SystemProcess::provide();
let _layer_40 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-ctx")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let b1: Vec<u8> = "m1 needle\nm2\nm3\n".as_bytes().to_vec();
let b2: Vec<u8> = "m4\nneedle late\nm6\n".as_bytes().to_vec();
let g1: Str = archive_write_gz(&root, "a.txt.gz", &b1)?;
let g2: Str = archive_write_gz(&root, "b.txt.gz", &b2)?;
// Two explicit `.gz` roots through one `Ctx`: the second file's leading context line and
// its `--` gap survive, which they do not when the first file's window leaks into it.
let (m, out) = archive_zip_seq(&vec![g1.clone(), g2.clone()], &[Str::lit("-z"), Str::lit("-C"), Str::lit("1"), Str::lit("needle")])?;
assert!(m);
assert_eq!(&*out, &*rt::text(&[&g1, &":m1 needle\n", &g1, &"-m2\n--\n", &g2, &"-m4\n", &g2, &":needle late\n", &g2, &"-m6\n"]));
Ok(())
}
});
}

#[test]
fn z_runs_the_real_nul_check_on_decoded_bytes_instead_of_dumping_them() {
rt::testing::check(|| {
{
let _layer_41 = rt::tasks::deterministic();
let _layer_42 = rt::sys::SystemFs::provide();
let _layer_43 = rt::sys::SystemProcess::provide();
let _layer_44 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-bin")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// `BM\n` then a NUL then `xyz\n`: the explicit-binary fixture, gzipped.
let head: Vec<u8> = "BM\n".as_bytes().to_vec();
let tail: Vec<u8> = "xyz\n".as_bytes().to_vec();
let mut body: Vec<u8> = Vec::new();
body.extend_from_slice(&head);
body.push(0);
body.extend_from_slice(&tail);
let gz: Str = archive_write_gz(&root, "bin.txt.gz", &body)?;
// The decoded bytes are binary, so the matcher takes ripgrep's explicit-binary path: the
// notice (offset 3, right after `BM\n`) and no raw NUL byte in stdout.
let (hb, outb) = t_zip(&gz, &[Str::lit("-z"), Str::lit("BM")])?;
assert!(hb.matched);
assert!(outb.contains("binary file matches (found \"\\0\" byte around offset 3)"));
assert_eq!(count_nuls(&outb), 0);
assert!(!outb.contains("xyz"));
// The same file without `-z` is the existing plain-file verdict; `-a` still prints raw text.
let (ha, outa) = t_zip(&gz, &[Str::lit("-z"), Str::lit("-a"), Str::lit("BM")])?;
assert!(ha.matched && outa.contains("BM"));
// A pattern the decoded text never holds reports nothing at all, never NULs.
let (hm, outm) = t_zip(&gz, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(!hm.matched && outm.is_empty());
Ok(())
}
});
}

#[test]
fn z_counts_and_records_every_match_after_a_nul_in_the_decoded_stream() {
rt::testing::check(|| {
{
let _layer_48 = rt::tasks::deterministic();
let _layer_49 = rt::sys::SystemFs::provide();
let _layer_50 = rt::sys::SystemProcess::provide();
let _layer_51 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zw-nul-count")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// Eight NUL bytes then two matching lines, gzipped. The decoded bytes are binary, and every
// match past the NUL must still count: the plain explicit-binary file of the same bytes
// answers 2, so `-z` answers 2 too (the old single binary hit said 1).
let src: Str = rt::path::join(&root, "zero.txt");
let mut body: Vec<u8> = Vec::with_capacity(64);
let mut z: u64 = 0;
while z < 8 {
body.push(0);
z = z + 1;
}
let two: Vec<u8> = "needle\nneedle\n".as_bytes().to_vec();
body.extend_from_slice(&two);
rt::sys::fs::write(&src, &body)?;
let gz: Str = rt::path::join(&root, "zero.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &src, &gz));
let (hc, outc) = t_zip(&gz, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
assert!(hc.matched && hc.matched_lines == 2);
assert_eq!(&*outc, &*rt::text(&[&gz, &":2\n"]));
let (hcm, outcm) = t_zip(&gz, &[Str::lit("-z"), Str::lit("--count-matches"), Str::lit("needle")])?;
assert!(hcm.matched && outcm == rt::text(&[&gz, &":2\n"]));
let (hl, outl) = t_zip(&gz, &[Str::lit("-z"), Str::lit("-l"), Str::lit("needle")])?;
assert!(hl.matched && outl == rt::text(&[&gz, &"\n"]));
let (hj, outj) = t_zip(&gz, &[Str::lit("-z"), Str::lit("--json"), Str::lit("needle")])?;
assert!(hj.matched && hj.matched_lines == 2 && hj.matches == 2);
assert!(outj.contains("\"binary_offset\":0"));
assert!(outj.contains("\"type\":\"match\""));
let (hd, outd) = t_zip(&gz, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hd.matched && count_nuls(&outd) == 0);
assert!(outd.contains("binary file matches (found \"\\0\" byte around offset 0)"));
// 199 needles: nothing is lost to the old single-hit shortcut.
let many: Str = rt::path::join(&root, "many.txt");
let mut big: Vec<u8> = Vec::with_capacity(4096);
let mut i: u64 = 0;
while i < 8 {
big.push(0);
i = i + 1;
}
let line: Vec<u8> = "needle\n".as_bytes().to_vec();
let mut j: u64 = 0;
while j < 199 {
big.extend_from_slice(&line);
j = j + 1;
}
rt::sys::fs::write(&many, &big)?;
let mgz: Str = rt::path::join(&root, "many.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &many, &mgz));
let (hm, outm) = t_zip(&mgz, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
assert!(hm.matched && outm == rt::text(&[&mgz, &":199\n"]));
Ok(())
}
});
}

/// Writes `body` verbatim and returns its path.
pub(crate) fn compressed_write(root: &str, name: &str, body: &str) -> Result<Str, IoError> {
let p: Str = rt::path::join(root, name);
rt::sys::fs::write(&p, &body.as_bytes().to_vec())?;
Ok(p.clone())
}

/// Writes raw `bytes` and returns their path.
pub(crate) fn compressed_write_bytes(root: &str, name: &str, bytes: &Vec<u8>) -> Result<Str, IoError> {
let p: Str = rt::path::join(root, name);
rt::sys::fs::write(&p, bytes)?;
Ok(p.clone())
}

/// A body of repeated `needle` lines at least `size` bytes long.
pub(crate) fn compressed_needle_body(size: u64) -> Vec<u8> {
let line: Str = Str::lit("needle line with some padding text\n");
let mut block: Vec<u8> = Vec::with_capacity(4096);
while block.len() < 4096 {
for i in 0..line.len() as u64 {
block.push(line.as_bytes()[i as usize]);
}
}
let mut body: Vec<u8> = Vec::with_capacity(size as usize);
while (body.len() as u64) < size {
let room: u64 = size - body.len() as u64;
if room >= block.len() as u64 {
body.extend_from_slice(&block);
} else {
body.extend_from_slice(&(&block)[..room as usize]);
}
}
body
}

#[test]
fn v016_z_streams_a_large_gzip_and_a_zero_bomb_in_o_1_memory() {
rt::testing::check(|| {
{
let _layer_55 = rt::sys::SystemFs::provide();
let _layer_56 = rt::sys::SystemProcess::provide();
let _layer_57 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-mem")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let big: Str = compressed_write_bytes(&root, "big.txt", &compressed_needle_body(8_388_608))?;
let big_gz: Str = rt::path::join(&root, "big.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &big, &big_gz));
// The old path decoded the whole file into one Vec (>= the 8 MiB of output). Streaming
// through 64 KiB chunks must stay far below that.
let h0: u64 = rt::perf::heap_bytes();
let (hit, _out) = t_zip(&big_gz, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
let h1: u64 = rt::perf::heap_bytes();
assert!(hit.matched);
assert!(hit.matched_lines > 200_000);
assert!((if h1 >= h0 {
h1 - h0
} else {
0
}) < 4_194_304);
// A zero bomb decodes no line at all: binary detection stops at the first NUL in the first
// chunk, so even a huge member costs one chunk of memory.
let zeros: Bytes = vec![0; 8_388_608];
let bomb: Str = compressed_write_bytes(&root, "bomb.bin", &zeros)?;
let bomb_gz: Str = rt::path::join(&root, "bomb.bin.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &bomb, &bomb_gz));
let b0: u64 = rt::perf::heap_bytes();
let (bhit, bout) = t_zip(&bomb_gz, &[Str::lit("-z"), Str::lit("needle")])?;
let b1: u64 = rt::perf::heap_bytes();
assert!(!bhit.matched && bout.is_empty());
assert!((if b1 >= b0 {
b1 - b0
} else {
0
}) < 2_097_152);
Ok(())
}
});
}

#[test]
fn v016_z_emits_matches_decoded_before_a_late_truncation_or_crc_failure_and_l_still_lists() {
rt::testing::check(|| {
{
let _layer_62 = rt::sys::SystemFs::provide();
let _layer_63 = rt::sys::SystemProcess::provide();
let _layer_64 = rt::sys::SystemEnv::provide();
let _layer_65 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-late")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let body: Vec<u8> = compressed_needle_body(262_144);
let src: Str = compressed_write_bytes(&root, "src.txt", &body)?;
let full: Str = rt::path::join(&root, "full.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &src, &full));
let gz: Vec<u8> = rt::sys::fs::read(&full)?;
assert!(gz.len() > 8);
// Drop the 4-byte ISIZE: every line decoded before it must still reach the sink.
let mut cut: Vec<u8> = Vec::with_capacity(gz.len() - 4);
cut.extend_from_slice(&(&gz)[..gz.len() - 4]);
let trunc: Str = compressed_write_bytes(&root, "trunc.txt.gz", &cut)?;
let mut tsink: Bytes = Bytes::new();
let mut tctx: Ctx = Ctx::new(0, 0);
let topts: Options = t_opts(&[Str::lit("-z"), Str::lit("needle")])?;
let teng: Engine = Engine::new(&topts)?;
match 'try_58: {
let _h: FileHit = match search_compressed_path(trunc.as_bytes(), &topts, &teng, false, file_shape(&topts), &mut tsink, &mut tctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
Ok(())
} { Ok(()) => {}, Err(rt::OneOf2::A(Errno { code })) => { assert!(is_zip_err(code)); }, Err(rt::OneOf2::B(NotFound {  })) => { assert!(false); }, };
// The complete first line is real output, not an error: the old whole-file decode lost it.
assert!(!tsink.is_empty());
assert!(rt::text::contains(&rt::text::from_utf8_lossy(&tsink), "needle line with some padding text\n"));
// `-l` still lists the path when the match came before the failure, and exits 2.
let mut lsink: Bytes = Bytes::new();
let mut lctx: Ctx = Ctx::new(0, 0);
let lopts: Options = t_opts(&[Str::lit("-z"), Str::lit("-l"), Str::lit("needle")])?;
let leng: Engine = Engine::new(&lopts)?;
let lpath: Str = match 'try_59: {
let lh: FileHit = match search_compressed_path(trunc.as_bytes(), &lopts, &leng, false, file_shape(&lopts), &mut lsink, &mut lctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_59 Err(e) };
assert!(lh.matched);
Ok(Str::lit("ok"))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => if is_zip_err(code) {
Str::lit("ok")
} else {
Str::lit("bad")
}, Err(rt::OneOf2::B(NotFound {  })) => Str::lit("missing"), };
assert_eq!(&*lpath, "ok");
assert_eq!(&*rt::text::from_utf8_lossy(&lsink), &*rt::text(&[&trunc, &"\n"]));
// A flipped trailer byte (ISIZE) is the same contract for a checksum failure.
let mut bad: Vec<u8> = Vec::with_capacity(gz.len());
bad.extend_from_slice(&gz);
let at_60__ = bad.len() - 1;
bad[at_60__] = bad[bad.len() - 1] ^ 0xff;
let badpath: Str = compressed_write_bytes(&root, "badcrc.txt.gz", &bad)?;
let mut bsink: Bytes = Bytes::new();
let mut bctx: Ctx = Ctx::new(0, 0);
let bopts: Options = t_opts(&[Str::lit("-z"), Str::lit("needle")])?;
let beng: Engine = Engine::new(&bopts)?;
match 'try_61: {
let _h: FileHit = match search_compressed_path(badpath.as_bytes(), &bopts, &beng, false, file_shape(&bopts), &mut bsink, &mut bctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_61 Err(e) };
Ok(())
} { Ok(()) => {}, Err(rt::OneOf2::A(Errno { code })) => { assert!(is_zip_err(code)); }, Err(rt::OneOf2::B(NotFound {  })) => { assert!(false); }, };
assert!(!bsink.is_empty());
assert!(rt::text::contains(&rt::text::from_utf8_lossy(&bsink), "needle line with some padding text\n"));
Ok(())
}
});
}

#[test]
fn v016_z_sniffs_magic_so_uppercase_and_extensionless_compressed_files_decode_in_a_walk() {
rt::testing::check(|| {
{
let _layer_66 = rt::tasks::deterministic();
let _layer_67 = rt::sys::SystemFs::provide();
let _layer_68 = rt::sys::SystemProcess::provide();
let _layer_69 = rt::sys::SystemEnv::provide();
let _layer_70 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-magic")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write(&root, "src.txt", "needle magic\n")?;
let upper: Str = rt::path::join(&root, "B.GZ");
let plain: Str = rt::path::join(&root, "noext");
let xz: Str = rt::path::join(&root, "C.XZ");
assert!(compress_with("gzip", &[Str::lit("-c")], &src, &upper));
assert!(compress_with("gzip", &[Str::lit("-c")], &src, &plain));
let have_xz: bool = compress_with("xz", &[Str::lit("-c")], &src, &xz);
// The explicit gate and the walked gate both read the leading bytes, not a lowercase name.
assert!(zip_file_is_compressed(upper.as_bytes()));
assert!(zip_file_is_compressed(plain.as_bytes()));
let (matched, had_error, out) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert!(matched && !had_error);
assert!(out.contains(&*rt::text(&[&upper, &":needle magic\n"])));
assert!(out.contains(&*rt::text(&[&plain, &":needle magic\n"])));
if have_xz {
assert!(zip_file_is_compressed(xz.as_bytes()));
assert!(out.contains(&*rt::text(&[&xz, &":needle magic\n"])));
};
Ok(())
}
});
}

#[test]
fn v016_z_tolerates_zero_padding_after_a_complete_gzip_member() {
rt::testing::check(|| {
{
let _layer_71 = rt::sys::SystemFs::provide();
let _layer_72 = rt::sys::SystemProcess::provide();
let _layer_73 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-pad")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write(&root, "pad.txt", "needle padded\n")?;
let gz: Str = rt::path::join(&root, "pad.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &src, &gz));
let raw: Vec<u8> = rt::sys::fs::read(&gz)?;
let mut padded: Vec<u8> = Vec::with_capacity(raw.len() + 4);
padded.extend_from_slice(&raw);
padded.push(0);
padded.push(0);
padded.push(0);
let padpath: Str = compressed_write_bytes(&root, "pad2.txt.gz", &padded)?;
let (hit, out) = t_zip(&padpath, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hit.matched && out == rt::text(&[&padpath, &":needle padded\n"]));
Ok(())
}
});
}

#[test]
fn v016_z_applies_e_and_bom_transcoding_to_the_decoded_bytes() {
rt::testing::check(|| {
{
let _layer_76 = rt::sys::SystemFs::provide();
let _layer_77 = rt::sys::SystemProcess::provide();
let _layer_78 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-enc")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let text: Str = Str::lit("needle utf16 line\n");
let mut le: Vec<u8> = Vec::with_capacity((text.len() as u64 * 2 + 2) as usize);
le.push(0xff);
le.push(0xfe);
for i in 0..text.len() as u64 {
le.push(text.as_bytes()[i as usize]);
le.push(0);
}
let mut be: Vec<u8> = Vec::with_capacity((text.len() as u64 * 2 + 2) as usize);
be.push(0xfe);
be.push(0xff);
for i in 0..text.len() as u64 {
be.push(0);
be.push(text.as_bytes()[i as usize]);
}
let le_src: Str = compressed_write_bytes(&root, "le.txt", &le)?;
let be_src: Str = compressed_write_bytes(&root, "be.txt", &be)?;
let le_gz: Str = rt::path::join(&root, "le.txt.gz");
let be_gz: Str = rt::path::join(&root, "be.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &le_src, &le_gz));
assert!(compress_with("gzip", &[Str::lit("-c")], &be_src, &be_gz));
let (hle, ole) = t_zip(&le_gz, &[Str::lit("-z"), Str::lit("-E"), Str::lit("auto"), Str::lit("needle")])?;
assert!(hle.matched && ole.contains("needle utf16 line"));
let (hbe, obe) = t_zip(&be_gz, &[Str::lit("-z"), Str::lit("-E"), Str::lit("auto"), Str::lit("needle")])?;
assert!(hbe.matched && obe.contains("needle utf16 line"));
Ok(())
}
});
}

#[test]
fn v016_z_decodes_bzip2_and_xz_inside_a_directory_walk_and_on_stdin() {
rt::testing::check(|| {
{
let _layer_80 = rt::tasks::deterministic();
let _layer_81 = rt::sys::SystemFs::provide();
let _layer_82 = rt::sys::SystemProcess::provide();
let _layer_83 = rt::sys::SystemEnv::provide();
let _layer_84 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-tools")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write(&root, "a_src.txt", "needle tool walk\n")?;
let bz: Str = rt::path::join(&root, "b.txt.bz2");
let xx: Str = rt::path::join(&root, "c.txt.xz");
let have_bz: bool = compress_with("bzip2", &[Str::lit("-z"), Str::lit("-c")], &src, &bz);
let have_xz: bool = compress_with("xz", &[Str::lit("-c")], &src, &xx);
if have_bz || have_xz {
let (matched, had_error, out) = search_archive_dir(&root, &[Str::lit("-z"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
assert!(matched && !had_error);
assert!(out.contains(&*rt::text(&[&src, &":needle tool walk\n"])));
if have_bz {
assert!(out.contains(&*rt::text(&[&bz, &":needle tool walk\n"])));
}
if have_xz {
assert!(out.contains(&*rt::text(&[&xx, &":needle tool walk\n"])));
}
}
// The stdin path wraps the same decoded stream: bytes already in memory, tool through a
// private temporary file, searched exactly like a piped plain stream.
if have_bz {
let bytes: Vec<u8> = rt::sys::fs::read(&bz)?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let opts: Options = t_opts(&[Str::lit("-z"), Str::lit("needle")])?;
let mut head: Vec<u8> = Vec::with_capacity(4);
for i in 0..4u64 {
head.push((&bytes)[i as usize]);
}
let h: FileHit = search_compressed_stdin(b"<stdin>", &opts, &Engine::new(&opts)?, false, file_shape(&opts), bytes, &head, &mut sink, &mut ctx, SinkMode::Buffer)?;
assert!(h.matched);
assert!(rt::text::contains(&rt::text::from_utf8_lossy(&sink), "needle tool walk\n"));
};
Ok(())
}
});
}

#[test]
fn v016_z_null_data_and_u_feed_the_decoded_bytes_through_the_plain_record_multiline_paths() {
rt::testing::check(|| {
{
let _layer_85 = rt::sys::SystemFs::provide();
let _layer_86 = rt::sys::SystemProcess::provide();
let _layer_87 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-record")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// NUL-separated records, one of which holds an inner newline: --null-data must match
// record by record across the decoded chunks, exactly as it does for a plain file.
let rec: Vec<u8> = "alpha\0beta\nneedle here\0gamma needle\0".as_bytes().to_vec();
let recpath: Str = compressed_write_bytes(&root, "rec.bin", &rec)?;
let rec_gz: Str = rt::path::join(&root, "rec.bin.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &recpath, &rec_gz));
let (hr, or) = t_zip(&rec_gz, &[Str::lit("-z"), Str::lit("--null-data"), Str::lit("needle")])?;
assert!(hr.matched && hr.matched_lines == 2);
assert!(or.contains("beta\nneedle here"));
assert!(or.contains("gamma needle"));
// A multiline pattern spans a decoded newline under -U.
let ml: Str = compressed_write(&root, "ml.txt", "first\nsecond\nthird\n")?;
let ml_gz: Str = rt::path::join(&root, "ml.txt.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &ml, &ml_gz));
let (hm, om) = t_zip(&ml_gz, &[Str::lit("-z"), Str::lit("-U"), Str::lit("first\nsecond")])?;
assert!(hm.matched);
assert!(om.contains("first"));
assert!(om.contains("second"));
Ok(())
}
});
}

#[test]
fn v016_z_explicit_binary_scans_nuls_whole_for_c_json_and_hides_post_nul_lines_otherwise() {
rt::testing::check(|| {
{
let _layer_88 = rt::sys::SystemFs::provide();
let _layer_89 = rt::sys::SystemProcess::provide();
let _layer_90 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-z16-nul")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let body: Vec<u8> = "\0\0needle\n".as_bytes().to_vec();
let src: Str = compressed_write_bytes(&root, "nul.bin", &body)?;
let gz: Str = rt::path::join(&root, "nul.bin.gz");
assert!(compress_with("gzip", &[Str::lit("-c")], &src, &gz));
// Default human output: the notice only, never a post-NUL line, never a raw NUL.
let (hd, od) = t_zip(&gz, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hd.matched);
assert_eq!(count_nuls(&od), 0);
assert!(!od.contains("needle\n"));
assert!(od.contains("binary file matches (found \"\\0\" byte around offset 0)"));
// -c counts the full decoded scan, not one synthetic binary hit.
let (hc, oc) = t_zip(&gz, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
assert!(hc.matched && hc.matched_lines == 1 && oc == rt::text(&[&gz, &":1\n"]));
// --json reports the first NUL and the whole decoded length as bytes_searched (9 bytes).
let (hj, oj) = t_zip(&gz, &[Str::lit("-z"), Str::lit("--json"), Str::lit("needle")])?;
assert!(hj.matched && hj.matches == 1);
assert!(oj.contains("\"binary_offset\":0"));
assert!(oj.contains("\"bytes_searched\":9"));
Ok(())
}
});
}

/// Whole `needle` lines per copy of [[ZL_BODY]] (`compressed_needle_body` repeats 35-byte lines in
/// 118-line, 4130-byte blocks, so 254 blocks end on a line break).
pub(crate) const ZL_LINES: u64 = 29_972;

pub(crate) const ZL_BODY: u64 = 1_049_020;

/// Copies of the one-stream archive concatenated into one multi-stream file: 130 MiB decoded,
/// past `std.sys.MAX_CAPTURE_BYTES` (128 MiB), which every tool-only `-z` read used to hit.
pub(crate) const ZL_COPIES: u64 = 130;

/// Writes `copies` back-to-back copies of the archive at `one` (xz and bzip2 both decode
/// concatenated streams as one) and returns the new path.
pub(crate) fn large_archive_concat(root: &str, name: &str, one: &str, copies: u64) -> Result<Str, IoError> {
let unit: Vec<u8> = rt::sys::fs::read(one)?;
let mut all: Vec<u8> = Vec::with_capacity((unit.len() as u64 * copies) as usize);
for _i in 0..copies {
all.extend_from_slice(&unit);
}
compressed_write_bytes(root, name, &all)
}

#[test]
fn zlarge_z_streams_a_tool_archive_past_the_capture_ceiling_on_every_path_in_bounded_memory() {
rt::testing::check(|| {
{
let _layer_92 = rt::tasks::deterministic();
let _layer_93 = rt::sys::SystemFs::provide();
let _layer_94 = rt::sys::SystemProcess::provide();
let _layer_95 = rt::sys::SystemEnv::provide();
let _layer_96 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-zlarge")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write_bytes(&root, "unit.txt", &compressed_needle_body(ZL_BODY))?;
let one: Str = rt::path::join(&root, "unit.xz");
if compress_with("xz", &[Str::lit("-c"), Str::lit("-1")], &src, &one) {
let sub: Str = rt::path::join(&root, "walk");
rt::sys::fs::create_dir(&sub)?;
let big: Str = large_archive_concat(&sub, "big.log.xz", &one, ZL_COPIES)?;
let want: u64 = ZL_LINES * ZL_COPIES;
// Explicit root: the old capture stopped at 128 MiB with `OutputTooLarge`; the pipe
// never holds more than one 64 KiB step of decoded output.
let h0: u64 = rt::perf::heap_bytes();
let (hit, out) = t_zip(&big, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
let h1: u64 = rt::perf::heap_bytes();
assert!(hit.matched && hit.matched_lines == want);
assert_eq!(&*out, &*rt::text(&[&big, &":", &want, &"\n"]));
assert!((if h1 >= h0 {
h1 - h0
} else {
0
}) < 4_194_304);
// Walk worker: the same archive found by the parallel walker.
let (matched, had_error, wout) = search_archive_dir(&sub, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
assert!(matched && !had_error);
assert_eq!(&*wout, &*rt::text(&[&big, &":", &want, &"\n"]));
// Stdin: the archive bytes are in memory and the tool reads a private temporary file.
let bytes: Vec<u8> = rt::sys::fs::read(&big)?;
let mut head: Vec<u8> = Vec::with_capacity(8);
head.extend_from_slice(&(&bytes)[..8]);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let opts: Options = t_opts(&[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
let sh: FileHit = search_compressed_stdin(b"<stdin>", &opts, &Engine::new(&opts)?, false, file_shape(&opts), bytes, &head, &mut sink, &mut ctx, SinkMode::Buffer)?;
assert_eq!(sh.matched_lines, want);
};
Ok(())
}
});
}

/// Concatenates four copies of the archive at `unit`, cuts the file inside the third stream, and
/// searches the cut: `(error code, decoded lines reported)`.
pub(crate) fn large_archive_cut_search(root: &str, unit: &str, name: &str, cutname: &str) -> Result<(i32, u64), rt::OneOf2<Fault, IoError>> {
let whole: Str = large_archive_concat(root, name, unit, 4).map_err(rt::OneOf2::B)?;
let all: Vec<u8> = rt::sys::fs::read(&whole).map_err(rt::OneOf2::B)?;
let keep: u64 = all.len() as u64 * 5 / 8;
let mut cut: Vec<u8> = Vec::with_capacity(keep as usize);
cut.extend_from_slice(&(&all)[..keep as usize]);
let cutpath: Str = compressed_write_bytes(root, cutname, &cut).map_err(rt::OneOf2::B)?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let opts: Options = t_opts(&[Str::lit("-z"), Str::lit("needle")]).map_err(rt::OneOf2::A)?;
let code: i32 = match 'try_97: {
let _h: FileHit = match search_compressed_path(cutpath.as_bytes(), &opts, &(match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'try_97 Err(rt::OneOf3::C(e)) }), false, file_shape(&opts), &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_97 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf3::A(Errno { code })) => code, Err(rt::OneOf3::B(NotFound {  })) => -1, Err(rt::OneOf3::C(heme_regex::Refused { .. })) => -1, };
Ok((code, rt::text::count(&rt::text::from_utf8_lossy(&sink), "\n")))
}

#[test]
fn zlarge_z_reports_the_prefix_of_a_truncated_tool_archive_and_refuses_it_as_a_tool_failure() {
rt::testing::check(|| {
{
let _layer_98 = rt::sys::SystemFs::provide();
let _layer_99 = rt::sys::SystemProcess::provide();
let _layer_100 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zlarge-cut")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write_bytes(&root, "unit.txt", &compressed_needle_body(ZL_BODY))?;
// A truncated archive is the tool's failure, never a size cap, and the lines it did decode
// before the cut (two whole copies at least) are real output: the old capture discarded
// them with the exit status.
let one: Str = rt::path::join(&root, "unit.xz");
if compress_with("xz", &[Str::lit("-c"), Str::lit("-1")], &src, &one) {
let (code, lines) = large_archive_cut_search(&root, &one, "many.xz", "cut.xz")?;
assert_eq!(code, zip_err_code(DecompressError::ToolFailed));
assert!(lines >= 2 * ZL_LINES && lines < 4 * ZL_LINES);
}
let one_bz: Str = rt::path::join(&root, "unit.bz2");
if compress_with("bzip2", &[Str::lit("-z"), Str::lit("-c")], &src, &one_bz) {
let (code, lines) = large_archive_cut_search(&root, &one_bz, "many.bz2", "cut.bz2")?;
assert_eq!(code, zip_err_code(DecompressError::ToolFailed));
assert!(lines >= 2 * ZL_LINES && lines < 4 * ZL_LINES);
};
Ok(())
}
});
}

#[test]
fn zlarge_a_tool_stream_stopped_early_is_killed_and_reaped() {
rt::testing::check(|| {
{
let _layer_102 = rt::sys::SystemFs::provide();
let _layer_103 = rt::sys::SystemProcess::provide();
let _layer_104 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zlarge-stop")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write_bytes(&root, "unit.txt", &compressed_needle_body(ZL_BODY))?;
let one: Str = rt::path::join(&root, "unit.xz");
if compress_with("xz", &[Str::lit("-c"), Str::lit("-1")], &src, &one) {
let big: Str = large_archive_concat(&root, "stop.xz", &one, 16)?;
let fd = rt::os::open(&big, 0, 0)?;
let end_101__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_101: {
rt::Flow::Value({
let mut head: Vec<u8> = "".as_bytes().to_vec();
head.extend_from_slice(&XZ_MAGIC);
let mut s: DecompressStream = match stream_from_fd(fd, &head, &big.clone(), 0) { Ok(v) => v, Err(e) => break 'defer_101 rt::Flow::Return(Err(e.into())) };
let mut out: Vec<u8> = Vec::new();
let first: Option<u64> = match stream_next(&mut s, &mut out, STREAM_CHUNK) { Ok(v) => v, Err(e) => break 'defer_101 rt::Flow::Return(Err(e.into())) };
assert!(matches!(first, Some(_)));
let pid: i32 = s.tool.pid;
assert!(pid > 0);
zip_stream_close(&mut s);
assert!(s.tool.pid == 0 && s.tool.pipe == -1);
// Reaped, not a zombie: signal 0 to the old pid finds no process.
let gone: bool = rt::host::sys::proc_sys::kill(pid, 0) != 0;
assert!(gone);
// Closing twice is harmless.
zip_stream_close(&mut s);
})
};
rt::os::close_quiet(fd);
match end_101__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
};
Ok(())
}
});
}

/// `n` bytes of deterministic SplitMix64 hex text in 64-byte lines, every 97th a `needle` line.
pub(crate) fn large_archive_noise(n: u64) -> Vec<u8> {
let hex: Str = Str::lit("0123456789abcdef");
let mut out: Vec<u8> = Vec::with_capacity(n as usize);
let mut rng: Rng = rt::rand::seeded(0x9e3779b97f4a7c15);
let mut line: u64 = 0;
let tag: Vec<u8> = "needle ".as_bytes().to_vec();
while out.len() as u64 + 64 <= n {
line += 1;
if line % 97 == 0 {
out.extend_from_slice(&tag);
for _i in 0..56u64 {
out.push(0x2e);
}
} else {
let mut word: u64 = 0;
for i in 0..63u64 {
let shift: u64 = (i & 15) * 4;
if shift == 0 {
word = rng.next();
}
out.push(hex.as_bytes()[((word >> shift) & 15) as usize]);
}
}
out.push(0x0a);
}
out
}

#[test]
fn zlarge_z_decodes_a_zstd_long_archive_whose_matches_reach_past_8_mib() {
rt::testing::check(|| {
{
let _layer_108 = rt::sys::SystemFs::provide();
let _layer_109 = rt::sys::SystemProcess::provide();
let _layer_110 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zlarge-long")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// 12 MiB of incompressible text written twice: the only way to shrink the second copy is a
// 12 MiB back-reference, which std's default 8 MiB window refuses as corrupt.
let unit: Vec<u8> = large_archive_noise(12_582_912);
let per: u64 = rt::text::count(&rt::text::from_utf8_lossy(&unit), "needle");
let mut twice: Vec<u8> = Vec::with_capacity((unit.len() as u64 * 2) as usize);
twice.extend_from_slice(&unit);
twice.extend_from_slice(&unit);
let src: Str = compressed_write_bytes(&root, "twice.txt", &twice)?;
let zst: Str = rt::path::join(&root, "twice.txt.zst");
if compress_with("zstd", &[Str::lit("-q"), Str::lit("-1"), Str::lit("--long=27"), Str::lit("-c")], &src, &zst) {
let packed: Vec<u8> = rt::sys::fs::read(&zst)?;
// The tool did find the long match (otherwise this test proves nothing).
assert!((packed.len() as u64) < unit.len() as u64 * 3 / 2);
let (hit, out) = t_zip(&zst, &[Str::lit("-z"), Str::lit("-c"), Str::lit("needle")])?;
assert_eq!(hit.matched_lines, 2 * per);
assert_eq!(&*out, &*rt::text(&[&zst, &":", &(2 * per), &"\n"]));
};
Ok(())
}
});
}

/// `fcntl`'s plain duplicate-at-or-above command (`F_DUPFD`, `0` on Linux and Darwin): with
/// descriptor `0` free, duplicating at or above `0` lands exactly there.
pub(crate) const ZL_F_DUPFD: i32 = 0;

/// Decodes `archive` with `kind`'s tool while the archive is open on descriptor `0`, the way a
/// parent run with stdin closed (`<&-`) hands bgrep its first opened file, then puts the runner's
/// own descriptor `0` back: the decoded text, or the refusal's name (`"raced"` if another thread
/// took the free slot first).
pub(crate) fn large_archive_decode_on_stdin(kind: Compression, archive: &str) -> Result<Str, Errno> {
let saved: i32 = match rt::host::os::libc::fcntl(0, F_DUPFD_CLOEXEC, 3) { Ok(v) => v, Err(Errno { .. }) => -1, };
let fd = rt::os::open(archive, 0, 0)?;
let end_111__ = 'defer_111: {
if saved >= 0 {
rt::sys::close_raw(0);
}
let low: i32 = match rt::host::os::libc::fcntl(fd.raw, ZL_F_DUPFD, 0) { Ok(v) => v, Err(e) => break 'defer_111 Err(e) };
let text: Str = if low != 0 {
Str::lit("raced")
} else {
match 'try_112: {
let child: ToolChild = match spawn_tool(kind, 0) { Ok(v) => v, Err(e) => break 'try_112 Err(rt::OneOf2::A(e)) };
let mut s: DecompressStream = tool_stream(kind, child, 0);
let mut out: Vec<u8> = Vec::new();
let _n: u64 = match stream_read_all(&mut s, &mut out) { Ok(v) => v, Err(e) => break 'try_112 Err(e) };
Ok(rt::text::from_utf8_lossy(&out))
} { Ok(v) => v, Err(rt::OneOf2::A(DecompressError::ToolMissing)) => Str::lit("missing"), Err(rt::OneOf2::A(DecompressError::ToolFailed)) => Str::lit("failed"), Err(rt::OneOf2::A(DecompressError::ToolRequired)) => Str::lit("required"), Err(rt::OneOf2::A(DecompressError::BadMagic)) => Str::lit("bad"), Err(rt::OneOf2::A(DecompressError::Corrupt)) => Str::lit("corrupt"), Err(rt::OneOf2::A(DecompressError::ChecksumMismatch)) => Str::lit("checksum"), Err(rt::OneOf2::A(DecompressError::Truncated)) => Str::lit("truncated"), Err(rt::OneOf2::A(DecompressError::OutputTooLarge)) => Str::lit("large"), Err(rt::OneOf2::B(Errno { .. })) => Str::lit("errno"), }
};
rt::sys::close_raw(low);
if saved >= 0 {
let _back: i32 = match rt::host::os::libc::fcntl(saved, ZL_F_DUPFD, 0) { Ok(v) => v, Err(e) => break 'defer_111 Err(e) };
rt::sys::close_raw(saved);
}
Ok(text)
};
rt::os::close_quiet(fd);
end_111__
}

#[test]
fn zlarge_a_tool_archive_opened_on_a_closed_stdio_descriptor_still_reaches_the_tool() {
rt::testing::check(|| {
{
let _layer_113 = rt::sys::SystemFs::provide();
let _layer_114 = rt::sys::SystemProcess::provide();
let _layer_115 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zlarge-fd0")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let want: Str = Str::lit("alpha\nneedle on fd zero\nomega\n");
let src: Str = compressed_write(&root, "low.txt", &want)?;
// The stdio actions used to open /dev/null over descriptor 0 before duplicating the
// archive from it: xz and bzip2 then refused, and lz4 decoded nothing and exited 0, a
// silent miss. Each tool here must decode the exact text.
let xz: Str = rt::path::join(&root, "low.txt.xz");
if compress_with("xz", &[Str::lit("-c")], &src, &xz) {
let got: Str = large_archive_decode_on_stdin(Compression::Xz, &xz)?;
assert!((got == want || got == "raced"));
}
let bz: Str = rt::path::join(&root, "low.txt.bz2");
if compress_with("bzip2", &[Str::lit("-z"), Str::lit("-c")], &src, &bz) {
let got: Str = large_archive_decode_on_stdin(Compression::Bzip2, &bz)?;
assert!((got == want || got == "raced"));
}
let lz: Str = rt::path::join(&root, "low.txt.lz4");
if compress_with("lz4", &[Str::lit("-q"), Str::lit("-c")], &src, &lz) {
let got: Str = large_archive_decode_on_stdin(Compression::Lz4, &lz)?;
assert!((got == want || got == "raced"));
};
Ok(())
}
});
}

#[test]
fn zlarge_z_decodes_a_z_archive_through_uncompress_on_stdin() {
rt::testing::check(|| {
{
let _layer_116 = rt::tasks::deterministic();
let _layer_117 = rt::sys::SystemFs::provide();
let _layer_118 = rt::sys::SystemProcess::provide();
let _layer_119 = rt::sys::SystemEnv::provide();
let _layer_120 = rt::sys::SystemStdio::provide();

let dir = rt::TempDir::with_prefix("bgrep-zlarge-dotz")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
let src: Str = compressed_write(&root, "s.txt", "alpha\nneedle dot z\nomega\n")?;
let sub: Str = rt::path::join(&root, "walk");
rt::sys::fs::create_dir(&sub)?;
let zp: Str = rt::path::join(&sub, "s.txt.Z");
// BSD uncompress appends `.Z` to any path operand (`/dev/fd/3.Z`), so the archive must
// arrive as stdin. Skipped where no `compress` exists to make the fixture.
if compress_with("compress", &[Str::lit("-c")], &src, &zp) {
let (hit, out) = t_zip(&zp, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(hit.matched && out == rt::text(&[&zp, &":needle dot z\n"]));
let (matched, had_error, wout) = search_archive_dir(&sub, &[Str::lit("-z"), Str::lit("needle")])?;
assert!(matched && !had_error && wout == rt::text(&[&zp, &":needle dot z\n"]));
};
Ok(())
}
});
}

pub(crate) const BIG_LEN: u64 = 1_320_000;

pub(crate) const ZSTD_HELLO: [u8; 24] = *b"\x28\xb5\x2f\xfd\x04\x58\x59\x00\x00\x68\x65\x6c\x6c\x6f\x20\x7a\x73\x74\x64\x0a\x6c\x57\xf9\x51";

pub(crate) const ZSTD_MULTI: [u8; 65] = *b"\x28\xb5\x2f\xfd\x04\x58\x59\x00\x00\x68\x65\x6c\x6c\x6f\x20\x7a\x73\x74\x64\x0a\x6c\x57\xf9\x51\x50\x2a\x4d\x18\x07\x00\x00\x00\x73\x6b\x69\x70\x20\x6d\x65\x28\xb5\x2f\xfd\x04\x58\x69\x00\x00\x73\x65\x63\x6f\x6e\x64\x20\x66\x72\x61\x6d\x65\x0a\x9e\x39\x73\xab";

pub(crate) const ZSTD_CORRUPT: [u8; 24] = *b"\x28\xb5\x2f\xfd\x04\x58\x59\x00\x00\x68\x65\x6c\x93\x6f\x20\x7a\x73\x74\x64\x0a\x6c\x57\xf9\x51";

pub(crate) const ZSTD_TRUNC: [u8; 20] = *b"\x28\xb5\x2f\xfd\x04\x58\x59\x00\x00\x68\x65\x6c\x6c\x6f\x20\x7a\x73\x74\x64\x0a";

pub(crate) const GZIP_HELLO: [u8; 31] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcb\x48\xcd\xc9\xc9\x57\x48\xaf\xca\x2c\xe0\x02\x00\x39\x7c\x63\x56\x0b\x00\x00\x00";

pub(crate) const GZIP_MULTI: [u8; 59] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x4b\xcb\x2c\x2a\x2e\x51\x48\xaf\xe2\x02\x00\x8b\xa5\x68\x24\x09\x00\x00\x00\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\x2b\x4e\x4d\xce\xcf\x4b\x51\x48\xaf\xe2\x02\x00\x0c\xbc\x79\x4d\x0a\x00\x00\x00";

pub(crate) const GZIP_CORRUPT: [u8; 31] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xcb\x48\xcd\xc9\xc9\x57\x48\xaf\xca\x2c\xe0\x02\x00\x39\x7c\x63\xa9\x0b\x00\x00\x00";

pub(crate) const BZIP2_HELLO: [u8; 55] = *b"\x42\x5a\x68\x39\x31\x41\x59\x26\x53\x59\xab\x6b\xa1\xf1\x00\x00\x02\xd9\x80\x00\x10\x40\x00\x10\x00\x12\x64\xc0\x10\x20\x00\x31\x00\xd3\x4d\x04\x00\x1e\xa3\xef\x4e\x51\xa2\x07\x8b\xb9\x22\x9c\x28\x48\x55\xb5\xd0\xf8\x80";

pub(crate) const XZ_HELLO: [u8; 76] = *b"\xfd\x37\x7a\x58\x5a\x00\x00\x04\xe6\xd6\xb4\x46\x04\xc0\x0d\x09\x21\x01\x16\x00\x00\x00\x00\x00\x00\x00\x00\x00\x5f\x4f\x33\xe4\x01\x00\x08\x68\x65\x6c\x6c\x6f\x20\x78\x7a\x0a\x00\x00\x00\x00\xc1\x49\x3a\xfa\x63\x52\x14\x5a\x00\x01\x29\x09\x64\x92\x1c\x1d\x1f\xb6\xf3\x7d\x01\x00\x00\x00\x00\x04\x59\x5a";

pub(crate) const LZ4_TEST_HEADER: [u8; 16] = *b"\x04\x22\x4d\x18\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";

pub(crate) const ZSTD_BIG: [u8; 175] = *b"\x28\xb5\x2f\xfd\x04\x58\x5c\x01\x00\x14\x02\x62\x67\x72\x65\x70\x20\x64\x65\x63\x6f\x6d\x70\x72\x65\x73\x73\x65\x73\x20\x74\x68\x69\x73\x20\x6c\x6f\x67\x20\x6c\x69\x6e\x65\x0a\x01\x00\xe1\xfe\x27\xb9\x7a\x02\x4c\x00\x00\x08\x69\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x6f\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x69\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x73\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x65\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x6f\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x20\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x67\x01\x00\xfc\xff\x39\x10\x02\x4c\x00\x00\x08\x6e\x01\x00\xfc\xff\x39\x10\x02\x45\x00\x00\x08\x67\x01\x00\x3c\x84\x07\x42\xc1\x3a\x2f\x5a";

pub(crate) const GZIP_BIG: [u8; 3904] = *b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03\xed\xca\xc1\x0d\x80\x20\x10\x00\xb0\xbf\x53\xdc\x6c\xe8\x45\x49\x50\x08\xb8\x7f\x5c\xc1\x01\xda\x77\xcb\x39\x73\xc4\x91\x7b\xbf\xc7\xcc\xb5\x72\xc5\x7b\xd5\x15\xad\x9f\xd1\xea\x93\x5b\x11\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\x10\x04\x41\xf8\x17\x3e\x57\x7b\x81\x86\x40\x24\x14\x00";

pub(crate) fn vec_of(v: &[u8]) -> Vec<u8> {
let mut out: Vec<u8> = Vec::new();
out.extend_from_slice(v);
out
}

pub(crate) fn text_of(v: &Vec<u8>) -> Str {
rt::text::from_utf8_lossy(v)
}

pub(crate) fn stream_read_all(s: &mut DecompressStream, out: &mut Vec<u8>) -> Result<u64, rt::OneOf2<DecompressError, Errno>> {
let mut total: u64 = 0;
loop {
match stream_next(s, out, STREAM_CHUNK)? {
Some(n) => {
total += n;
},
None => break,
}
}
Ok(total)
}

pub(crate) fn decode_mem(raw: &[u8], path: &str, max_out: u64) -> Result<Vec<u8>, rt::OneOf2<DecompressError, Errno>> {
if is_tool_kind(detect_compression(raw, path.as_bytes())) {
return Err(rt::OneOf2::A(DecompressError::ToolRequired));
}
let mut s = stream_from_bytes(vec_of(raw), raw, path, max_out).map_err(rt::OneOf2::A)?;
let end_122__ = 'defer_122: {
let mut out: Vec<u8> = Vec::new();
let _ = match stream_read_all(&mut s, &mut out) { Ok(v) => v, Err(e) => break 'defer_122 Err(e) };
Ok(out)
};
zip_stream_close(&mut s);
end_122__
}

#[test]
fn bgrep_detects_every_compression_by_magic_and_by_suffix() {
rt::testing::check(|| {
assert!(matches!(detect_compression(&GZIP_HELLO, b"x"), Compression::Gzip));
assert!(name_is_compressed(b"archive.Z") && !name_is_compressed(b"plain.z"));
assert!(matches!(detect_compression(b"plain", b"plain.z"), Compression::None));
assert!(matches!(detect_compression(b"plain", b"archive.Z"), Compression::Compress));
assert!(matches!(detect_compression(&ZSTD_HELLO, b"x"), Compression::Zstd));
assert!(matches!(detect_compression(&ZSTD_MULTI, b"x"), Compression::Zstd));
let skippable: [u8; 8] = [0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00];
assert!(matches!(detect_compression(&skippable, b"x"), Compression::Zstd));
assert!(matches!(detect_compression(&BZIP2_HELLO, b"x"), Compression::Bzip2));
assert!(matches!(detect_compression(&XZ_HELLO, b"x"), Compression::Xz));
assert!(matches!(detect_compression(&LZ4_TEST_HEADER, b"x"), Compression::Lz4));
assert!(matches!(detect_compression(b"\x1f\x9d", b"x"), Compression::Compress));
assert!(matches!(detect_compression(b"plain text", b"notes.txt"), Compression::None));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.gz"), Compression::Gzip));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.zst"), Compression::Zstd));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.zstd"), Compression::Zstd));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.bz2"), Compression::Bzip2));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.xz"), Compression::Xz));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.lz4"), Compression::Lz4));
assert!(matches!(detect_compression(&GZIP_HELLO[..0], b"a.Z"), Compression::Compress));
Ok(())
});
}

#[test]
fn bgrep_decompresses_gzip_and_zstd_in_process() {
rt::testing::check(|| {
{
let _layer_123 = rt::sys::fs::Empty::provide();
let _layer_124 = rt::sys::process::Test::provide();

let got = decode_mem(&GZIP_HELLO, "a.gz", 0)?;
assert_eq!(&*text_of(&got), "hello gzip\n");
let got2 = decode_mem(&ZSTD_HELLO, "a.zst", 0)?;
assert_eq!(&*text_of(&got2), "hello zstd\n");
Ok(())
}
});
}

#[test]
fn bgrep_decodes_concatenated_gzip_members_and_zstd_frames_with_a_skippable_frame() {
rt::testing::check(|| {
{
let _layer_125 = rt::sys::fs::Empty::provide();
let _layer_126 = rt::sys::process::Test::provide();

let got = decode_mem(&GZIP_MULTI, "a.gz", 0)?;
assert_eq!(&*text_of(&got), "first gz\nsecond gz\n");
let got2 = decode_mem(&ZSTD_MULTI, "a.zst", 0)?;
assert_eq!(&*text_of(&got2), "hello zstd\nsecond frame\n");
Ok(())
}
});
}

#[test]
fn bgrep_decompresses_a_large_gzip_and_zstd_payload_with_bounded_staging() {
rt::testing::check(|| {
{
let _layer_128 = rt::sys::fs::Empty::provide();
let _layer_129 = rt::sys::process::Test::provide();

let gz = decode_mem(&GZIP_BIG, "big.gz", 0)?;
assert_eq!(gz.len() as u64, BIG_LEN);
let zs = decode_mem(&ZSTD_BIG, "big.zst", 0)?;
assert_eq!(zs.len() as u64, BIG_LEN);
for i in 0u64..64 {
assert_eq!(gz[i as usize], zs[i as usize]);
}
assert_eq!(gz[0], b'b');
assert_eq!(gz[(BIG_LEN - 1) as usize], b'\n');
Ok(())
}
});
}

#[test]
fn bgrep_passes_plain_bytes_through() {
rt::testing::check(|| {
{
let _layer_130 = rt::sys::fs::Empty::provide();
let _layer_131 = rt::sys::process::Test::provide();

let got = decode_mem(b"plain text line\n", "notes.txt", 0)?;
assert_eq!(&*text_of(&got), "plain text line\n");
Ok(())
}
});
}

pub(crate) fn decode_fault(raw: &[u8], path: &str, max_out: u64) -> Result<Option<DecompressError>, Errno> {
Ok(match 'try_132: {
let _ = match decode_mem(raw, path, max_out) { Ok(v) => v, Err(e) => break 'try_132 Err(e) };
Ok(None)
} { Ok(v) => v, Err(rt::OneOf2::B(Errno { code })) => return Err(Errno { code }), Err(rt::OneOf2::A(DecompressError::BadMagic)) => Some(DecompressError::BadMagic), Err(rt::OneOf2::A(DecompressError::Corrupt)) => Some(DecompressError::Corrupt), Err(rt::OneOf2::A(DecompressError::Truncated)) => Some(DecompressError::Truncated), Err(rt::OneOf2::A(DecompressError::ChecksumMismatch)) => Some(DecompressError::ChecksumMismatch), Err(rt::OneOf2::A(DecompressError::OutputTooLarge)) => Some(DecompressError::OutputTooLarge), Err(rt::OneOf2::A(DecompressError::ToolMissing)) => Some(DecompressError::ToolMissing), Err(rt::OneOf2::A(DecompressError::ToolFailed)) => Some(DecompressError::ToolFailed), Err(rt::OneOf2::A(DecompressError::ToolRequired)) => Some(DecompressError::ToolRequired), })
}

#[test]
fn bgrep_refuses_corrupt_truncated_and_oversized_compressed_input() {
rt::testing::check(|| {
{
let _layer_133 = rt::sys::fs::Empty::provide();
let _layer_134 = rt::sys::process::Test::provide();

assert!(matches!(decode_fault(&GZIP_CORRUPT, "bad.gz", 0)?, Some(DecompressError::ChecksumMismatch)));
let zs = decode_fault(&ZSTD_CORRUPT, "bad.zst", 0)?;
assert!((matches!(zs, Some(DecompressError::Corrupt)) || matches!(zs, Some(DecompressError::ChecksumMismatch))));
assert!(matches!(decode_fault(&GZIP_HELLO[..14], "cut.gz", 0)?, Some(DecompressError::Truncated)));
assert!(matches!(decode_fault(&ZSTD_TRUNC, "cut.zst", 0)?, Some(DecompressError::Truncated)));
assert!(matches!(decode_fault(&GZIP_BIG, "bomb.gz", 1_000)?, Some(DecompressError::OutputTooLarge)));
Ok(())
}
});
}

#[test]
fn bgrep_streams_gzip_from_a_descriptor_in_bounded_chunks() {
rt::testing::check(|| {
{
let _layer_137 = rt::sys::SystemFs::provide();
let _layer_138 = rt::sys::SystemEnv::provide();
let _layer_139 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-zgz")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let path: Str = rt::path::join(&base, "big.gz");
rt::sys::fs::write(&path, &vec_of(&GZIP_BIG))?;
let fd = rt::os::open(&path, 0, 0)?;
let end_135__ = 'defer_135: {
let borrowed = fd;
let mut s = match stream_from_fd(borrowed, &GZIP_BIG, &path, 0) { Ok(v) => v, Err(e) => break 'defer_135 Err(e.into()) };
let mut out: Vec<u8> = Vec::new();
let mut total: u64 = 0;
loop {
out.clear();
match match stream_next(&mut s, &mut out, 4_096) { Ok(v) => v, Err(e) => break 'defer_135 Err(e.into()) } {
Some(n) => {
assert!(n > 0 && n <= 4_096);
total += n;
},
None => break,
}
}
assert_eq!(total, BIG_LEN);
Ok(())
};
rt::os::close_quiet(fd);
end_135__
}
});
}

#[test]
fn bgrep_streams_zstd_from_a_descriptor_in_bounded_chunks() {
rt::testing::check(|| {
{
let _layer_142 = rt::sys::SystemFs::provide();
let _layer_143 = rt::sys::SystemEnv::provide();
let _layer_144 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-zzs")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let path: Str = rt::path::join(&base, "big.zst");
rt::sys::fs::write(&path, &vec_of(&ZSTD_BIG))?;
let fd = rt::os::open(&path, 0, 0)?;
let end_140__ = 'defer_140: {
let borrowed = fd;
let mut s = match stream_from_fd(borrowed, &ZSTD_BIG, &path, 0) { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) };
let mut out: Vec<u8> = Vec::new();
let mut total: u64 = 0;
loop {
out.clear();
match match stream_next(&mut s, &mut out, 65_536) { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) } {
Some(n) => { total += n; },
None => break,
}
}
assert_eq!(total, BIG_LEN);
Ok(())
};
rt::os::close_quiet(fd);
end_140__
}
});
}

#[test]
fn bgrep_streams_a_plain_file_through_unchanged() {
rt::testing::check(|| {
{
let _layer_146 = rt::sys::SystemFs::provide();
let _layer_147 = rt::sys::SystemEnv::provide();
let _layer_148 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-plain")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let path: Str = rt::path::join(&base, "notes.txt");
let plain: Vec<u8> = b"plain text line\n".to_vec();
rt::sys::fs::write(&path, &plain)?;
let fd = rt::os::open(&path, 0, 0)?;
let end_145__ = 'defer_145: {
let borrowed = fd;
let mut s = match stream_from_fd(borrowed, b"plain text line\n", &path, 0) { Ok(v) => v, Err(e) => break 'defer_145 Err(e.into()) };
let mut out: Vec<u8> = Vec::new();
let _total: u64 = match stream_read_all(&mut s, &mut out) { Ok(v) => v, Err(e) => break 'defer_145 Err(e.into()) };
assert_eq!(&*text_of(&out), "plain text line\n");
Ok(())
};
rt::os::close_quiet(fd);
end_145__
}
});
}

/// A fallback kind's tool outcome as text: the decoded payload, or "missing"/"failed".
pub(crate) fn tool_text(fixture: &[u8], head: &[u8], path: &str) -> Result<Str, rt::OneOf3<DecompressError, Errno, IoError>> {
let bytes = vec_of(fixture);
rt::sys::fs::write(path, &bytes).map_err(rt::OneOf3::C)?;
let fd = rt::os::open(path, 0, 0).map_err(rt::OneOf3::B)?;
let end_149__ = 'defer_149: {
let mut s = match stream_from_fd(fd, head, path, 0) { Ok(v) => v, Err(e) => break 'defer_149 Err(rt::OneOf3::A(e)) };
let mut out: Vec<u8> = Vec::new();
let result: Str = match 'try_150: {
let _total: u64 = match stream_read_all(&mut s, &mut out) { Ok(v) => v, Err(e) => break 'try_150 Err(e) };
Ok(text_of(&out))
} { Ok(v) => v, Err(rt::OneOf2::A(DecompressError::ToolMissing)) => Str::lit("missing"), Err(rt::OneOf2::A(DecompressError::ToolFailed)) => Str::lit("failed"), Err(rt::OneOf2::A(DecompressError::ToolRequired)) => Str::lit("required"), Err(rt::OneOf2::A(DecompressError::BadMagic)) => Str::lit("bad"), Err(rt::OneOf2::A(DecompressError::Corrupt)) => Str::lit("corrupt"), Err(rt::OneOf2::A(DecompressError::ChecksumMismatch)) => Str::lit("checksum"), Err(rt::OneOf2::A(DecompressError::Truncated)) => Str::lit("truncated"), Err(rt::OneOf2::A(DecompressError::OutputTooLarge)) => Str::lit("large"), Err(rt::OneOf2::B(Errno { .. })) => Str::lit("errno"), };
Ok(result)
};
rt::os::close_quiet(fd);
end_149__
}

#[test]
fn bgrep_runs_bzip2_and_xz_fallbacks_when_their_tools_exist() {
rt::testing::check(|| {
{
let _layer_151 = rt::sys::SystemFs::provide();
let _layer_152 = rt::sys::SystemEnv::provide();
let _layer_153 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-tools")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let bz_path: Str = rt::path::join(&base, "a.bz2");
let bz_text: Str = match tool_text(&BZIP2_HELLO, &BZIP2_HELLO, &bz_path) { Ok(v) => v, Err(rt::OneOf3::A(DecompressError::ToolMissing)) => Str::lit("missing"), Err(rt::OneOf3::A(DecompressError::ToolFailed)) => Str::lit("failed"), Err(rt::OneOf3::A(DecompressError::ToolRequired)) => Str::lit("required"), Err(rt::OneOf3::A(DecompressError::BadMagic)) => Str::lit("bad"), Err(rt::OneOf3::A(DecompressError::Corrupt)) => Str::lit("corrupt"), Err(rt::OneOf3::A(DecompressError::ChecksumMismatch)) => Str::lit("checksum"), Err(rt::OneOf3::A(DecompressError::Truncated)) => Str::lit("truncated"), Err(rt::OneOf3::A(DecompressError::OutputTooLarge)) => Str::lit("large"), Err(rt::OneOf3::C(IoError { .. })) => Str::lit("io"), Err(rt::OneOf3::B(Errno { .. })) => Str::lit("errno"), };
assert!((bz_text == "hello bzip2\n" || bz_text == "missing"));
let xz_path: Str = rt::path::join(&base, "a.xz");
let xz_text: Str = match tool_text(&XZ_HELLO, &XZ_HELLO, &xz_path) { Ok(v) => v, Err(rt::OneOf3::A(DecompressError::ToolMissing)) => Str::lit("missing"), Err(rt::OneOf3::A(DecompressError::ToolFailed)) => Str::lit("failed"), Err(rt::OneOf3::A(DecompressError::ToolRequired)) => Str::lit("required"), Err(rt::OneOf3::A(DecompressError::BadMagic)) => Str::lit("bad"), Err(rt::OneOf3::A(DecompressError::Corrupt)) => Str::lit("corrupt"), Err(rt::OneOf3::A(DecompressError::ChecksumMismatch)) => Str::lit("checksum"), Err(rt::OneOf3::A(DecompressError::Truncated)) => Str::lit("truncated"), Err(rt::OneOf3::A(DecompressError::OutputTooLarge)) => Str::lit("large"), Err(rt::OneOf3::C(IoError { .. })) => Str::lit("io"), Err(rt::OneOf3::B(Errno { .. })) => Str::lit("errno"), };
assert!((xz_text == "hello xz\n" || xz_text == "missing"));
let lz_path: Str = rt::path::join(&base, "a.lz4");
let lz_text: Str = match tool_text(&LZ4_TEST_HEADER, &LZ4_TEST_HEADER, &lz_path) { Ok(v) => v, Err(rt::OneOf3::A(DecompressError::ToolMissing)) => Str::lit("missing"), Err(rt::OneOf3::A(DecompressError::ToolFailed)) => Str::lit("failed"), Err(rt::OneOf3::A(DecompressError::ToolRequired)) => Str::lit("required"), Err(rt::OneOf3::A(DecompressError::BadMagic)) => Str::lit("bad"), Err(rt::OneOf3::A(DecompressError::Corrupt)) => Str::lit("corrupt"), Err(rt::OneOf3::A(DecompressError::ChecksumMismatch)) => Str::lit("checksum"), Err(rt::OneOf3::A(DecompressError::Truncated)) => Str::lit("truncated"), Err(rt::OneOf3::A(DecompressError::OutputTooLarge)) => Str::lit("large"), Err(rt::OneOf3::C(IoError { .. })) => Str::lit("io"), Err(rt::OneOf3::B(Errno { .. })) => Str::lit("errno"), };
assert!((lz_text == "missing" || lz_text == "failed" || lz_text == "io"));
Ok(())
}
});
}

/// Appends `n` bits of `value` (LSB first) to an in-progress byte, flushing whole bytes.
pub(crate) fn bits_put(out: &mut Vec<u8>, acc0: u64, nb0: u64, value: u64, n: u64) -> (u64, u64) {
let mut acc: u64 = acc0;
let mut nb: u64 = nb0;
for k in 0..n {
acc |= ((value >> k) & 1) << nb;
nb += 1;
if nb == 8 {
out.push(acc as u8);
acc = 0;
nb = 0;
}
}
(acc, nb)
}

/// A gzip member whose body is one final fixed-Huffman block of `count` copies of 'a'. Each copy
/// costs its eight-bit code, so compressed bytes are about as many as decoded ones: the stream
/// spans many 64 KiB reads while a 4 KiB step consumes only a sliver of one read.
pub(crate) fn literal_gz(count: u64) -> Vec<u8> {
let mut out: Vec<u8> = Vec::new();
let head: [u8; 10] = [0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0x03];
out.extend_from_slice(&head);
let mut acc: u64 = 0;
let mut nb: u64 = 0;
let pair = bits_put(&mut out, acc, nb, 1 | (1u64 << 1), 3);
acc = pair.0;
nb = pair.1;
// 'a' is symbol 97, whose fixed code is 0x30 + 97 = 0x91; LSB-first that is 0x89.
let reversed: u64 = 0x89;
let mut payload: Vec<u8> = Vec::new();
for _i in 0..count {
payload.push(97);
}
let crc: u32 = rt::hash::crc32(&payload);
for _i in 0..count {
let next = bits_put(&mut out, acc, nb, reversed, 8);
acc = next.0;
nb = next.1;
}
let end = bits_put(&mut out, acc, nb, 0, 7);
acc = end.0;
nb = end.1;
if nb > 0 {
out.push(acc as u8);
}
let tail: [u8; 8] = [crc as u8, (crc >> 8) as u8, (crc >> 16) as u8, (crc >> 24) as u8, (count & 0xff) as u8, ((count >> 8) & 0xff) as u8, ((count >> 16) & 0xff) as u8, ((count >> 24) & 0xff) as u8];
out.extend_from_slice(&tail);
out
}

#[test]
fn bgrep_streams_small_gzip_members_under_a_tiny_step_cap_without_losing_a_byte() {
rt::testing::check(|| {
{
let _layer_160 = rt::sys::SystemFs::provide();
let _layer_161 = rt::sys::SystemEnv::provide();
let _layer_162 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-tiny")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let path: Str = rt::path::join(&base, "tiny.gz");
let mut encoded: Vec<u8> = Vec::new();
encoded.extend_from_slice(&GZIP_HELLO);
encoded.extend_from_slice(&GZIP_MULTI);
rt::sys::fs::write(&path, &encoded)?;
let fd = rt::os::open(&path, 0, 0)?;
let end_157__ = 'defer_157: {
let mut s = match stream_from_fd(fd, &GZIP_HELLO, &path, 0) { Ok(v) => v, Err(e) => break 'defer_157 Err(e.into()) };
let want: Str = Str::lit("hello gzip\nfirst gz\nsecond gz\n");
let mut got: Vec<u8> = Vec::new();
let mut steps: u64 = 0;
loop {
let mut chunk: Vec<u8> = Vec::new();
match match stream_next(&mut s, &mut chunk, 8) { Ok(v) => v, Err(e) => break 'defer_157 Err(e.into()) } {
Some(n) => {
assert!(n > 0 && n <= 8);
got.extend_from_slice(&chunk);
steps += 1;
},
None => break,
}
}
assert!(steps > 0);
assert_eq!(got.len() as u64, want.len() as u64);
for i in 0..got.len() as u64 {
assert_eq!(got[i as usize], want.as_bytes()[i as usize]);
}
Ok(())
};
rt::os::close_quiet(fd);
end_157__
}
});
}

#[test]
fn bgrep_keeps_the_gzip_decoder_s_staged_input_bounded_across_many_reads() {
rt::testing::check(|| {
{
let _layer_165 = rt::sys::SystemFs::provide();
let _layer_166 = rt::sys::SystemEnv::provide();
let _layer_167 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-staged")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let path: Str = rt::path::join(&base, "literal.gz");
let encoded: Vec<u8> = literal_gz(262_144);
assert!(encoded.len() as u64 > 3 * STREAM_CHUNK);
rt::sys::fs::write(&path, &encoded)?;
let fd = rt::os::open(&path, 0, 0)?;
let end_163__ = 'defer_163: {
let mut s = match stream_from_fd(fd, &GZIP_HELLO, &path, 0) { Ok(v) => v, Err(e) => break 'defer_163 Err(e.into()) };
let mut total: u64 = 0;
let mut peak: u64 = 0;
loop {
let mut chunk: Vec<u8> = Vec::new();
match match stream_next(&mut s, &mut chunk, 4_096) { Ok(v) => v, Err(e) => break 'defer_163 Err(e.into()) } {
Some(n) => {
assert!(n > 0 && n <= 4_096);
total += n;
let staged: u64 = s.gz.staged_input();
if staged > peak {
peak = staged;
}
},
None => break,
}
}
assert_eq!(total, 262_144);
assert!(peak <= 2 * STREAM_CHUNK);
Ok(())
};
rt::os::close_quiet(fd);
end_163__
}
});
}

/// Compresses `raw` to `out_path` with bzip2 (`-z -c` to stdout), answering whether the tool ran.
pub(crate) fn bzip2_into(raw: &str, out_path: &str) -> bool {
compress_with("bzip2", &[Str::lit("-z"), Str::lit("-c")], raw, out_path)
}

#[test]
fn bgrep_fallback_tools_keep_non_utf_8_bytes_byte_exact_cap_output_and_take_a_path_with() {
rt::testing::check(|| {
{
let _layer_173 = rt::sys::SystemFs::provide();
let _layer_174 = rt::sys::SystemEnv::provide();
let _layer_175 = rt::sys::SystemProcess::provide();

let dir = rt::TempDir::with_prefix("bgrep-bytes")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let base: Str = rt::TempDir::path(dir);
let raw_path: Str = rt::path::join(&base, "raw.bin");
let payload: [u8; 4] = [0xff, 0xfe, 0x00, 0x80];
let mut raw: Vec<u8> = Vec::new();
raw.extend_from_slice(&payload);
rt::sys::fs::write(&raw_path, &raw)?;
let bz_path: Str = rt::path::join(&base, "raw.bin.bz2");
let dash_name: Str = Str::lit("-f.bz2");
let dash_path: Str = rt::path::join(&base, &dash_name);
let have: bool = bzip2_into(&raw_path, &bz_path);
let have_dash: bool = bzip2_into(&raw_path, &dash_path);
if have {
// Exact bytes: a lossy UTF-8 decode would turn each of these into U+FFFD.
let fd = rt::os::open(&bz_path, 0, 0)?;
let end_168__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_168: {
rt::Flow::Value({
let mut s = match stream_from_fd(fd, &BZIP2_HELLO, &bz_path.clone(), 0) { Ok(v) => v, Err(e) => break 'defer_168 rt::Flow::Return(Err(e.into())) };
let mut out: Vec<u8> = Vec::new();
let _total: u64 = match stream_read_all(&mut s, &mut out) { Ok(v) => v, Err(e) => break 'defer_168 rt::Flow::Return(Err(e.into())) };
assert_eq!(out.len() as u64, 4);
for i in 0u64..4 {
assert_eq!(out[i as usize], payload[i as usize]);
}
let fd_cap = match rt::os::open(&bz_path, 0, 0) { Ok(v) => v, Err(e) => break 'defer_168 rt::Flow::Return(Err(e.into())) };
let end_170__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_170: {
rt::Flow::Value({
let capped = match 'try_171: {
let mut s2 = match stream_from_fd(fd_cap, &BZIP2_HELLO, &bz_path.clone(), 2) { Ok(v) => v, Err(e) => break 'try_171 Err(rt::OneOf2::A(e)) };
let mut out2: Vec<u8> = Vec::new();
let _ = match stream_read_all(&mut s2, &mut out2) { Ok(v) => v, Err(e) => break 'try_171 Err(e) };
Ok(0u64)
} { Ok(v) => v, Err(rt::OneOf2::A(DecompressError::OutputTooLarge)) => 5, Err(e) => break 'defer_170 rt::Flow::Return(Err(e.into())), };
assert_eq!(capped, 5);
})
};
rt::os::close_quiet(fd_cap);
match end_170__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_168 rt::Flow::Return(v),
}
})
};
rt::os::close_quiet(fd);
match end_168__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
if have_dash {
// The tool runs from the file's directory with the bare name "-f.bz2": without `--` as
// the end of options, bzip2 would read that name as flags.
let mut cmd: Command = tool_command(Compression::Bzip2, &dash_name);
rt::sys::in_dir(&mut cmd, &base);
cmd.stderr = Stream::Null;
let output: BytesOutput = rt::sys::run_bytes(&cmd, 0)?;
assert_eq!(output.stdout.len() as u64, 4);
for i in 0u64..4 {
assert_eq!(output.stdout[i as usize], payload[i as usize]);
}
};
Ok(())
}
});
}

#[test]
fn bgrep_pure_blood_gzip_and_zstd_throughput_stays_far_above_a_megabyte_per_second() {
rt::testing::check(|| {
{
let _layer_177 = rt::sys::fs::Empty::provide();
let _layer_178 = rt::sys::process::Test::provide();

let start = now_ns();
let mut total: u64 = 0;
for _round in 0u64..8 {
let gz = decode_mem(&GZIP_BIG, "big.gz", 0)?;
total += gz.len() as u64;
let zs = decode_mem(&ZSTD_BIG, "big.zst", 0)?;
total += zs.len() as u64;
}
let elapsed = now_ns() - start;
assert_eq!(total, BIG_LEN * 16);
assert!(elapsed > 0);
assert!(elapsed < 8_000_000_000);
Ok(())
}
});
}

#[test]
fn z_with_null_data_and_u_caps_decompressed_output_at_zip_whole_max_bytes_with_outputtoolarge() {
rt::testing::check(|| {
{
let _layer_182 = rt::sys::SystemFs::provide();
let _layer_183 = rt::sys::SystemProcess::provide();
let _layer_184 = rt::sys::SystemEnv::provide();

let dir = rt::TempDir::with_prefix("bgrep-zipcap")?;
let mut dir_scope = Scoped::new(dir, rt::TempDir::close_quiet);
let dir = &mut *dir_scope;
let root: Str = rt::TempDir::path(dir);
// A tiny multi-frame zstd bomb (~6 KiB) that expands to 130 MiB (> the 128 MiB cap).
let zeros: Vec<u8> = vec![0; 1_048_576];
let frame: Vec<u8> = heme_compress::zstd::compress(&zeros);
let mut bomb: Bytes = Bytes::with_capacity((frame.len() as u64 * 130) as usize);
for _i in 0..130u64 {
rt::push_bytes(&mut bomb, &frame);
}
let zst: Str = t_host_join(&root, "bomb.zst");
rt::sys::fs::write(&zst, &bomb)?;
let want_code: i32 = zip_err_code(DecompressError::OutputTooLarge);
for &flag in ["--null-data", "-U"].iter() {
let opts: Options = t_opts(&[Str::lit("-z"), rt::owned(&flag), Str::lit("zz\\nqq")])?;
let eng: Engine = Engine::new(&opts)?;
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let code: i32 = match 'try_181: {
let _ = match search_compressed_path(zst.as_bytes(), &opts, &eng, false, file_shape(&opts), &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_181 Err(e) };
Ok(0)
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => code, Err(rt::OneOf2::B(NotFound {  })) => -2, };
assert_eq!(code, want_code);
assert_eq!(&*zip_err_message(code), "decompressed output exceeds the size cap");
}
Ok(())
}
});
}

#[test]
fn walked_z_q_uses_the_directory_entry_name_for_compression_suffix_detection() {
rt::testing::check(|| {
{
let _layer_185 = rt::sys::SystemFs::provide();
let _layer_186 = rt::sys::clock::Live::provide();
let _layer_187 = rt::sys::SystemProcess::provide();
let _layer_188 = rt::sys::SystemEnv::provide();
let _layer_189 = rt::sys::SystemStdio::provide();

let td: TempDir = rt::TempDir::with_prefix("b2_bgrep_zq_bad")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let bad: Str = t_host_join(&root, "bad.gz");
rt::sys::fs::write(&bad, &"needle in plain text pretending to be gz\n".as_bytes().to_vec())?;
let opts: Options = t_opts(&[Str::lit("-z"), Str::lit("-q"), Str::lit("needle"), root.clone()])?;
let eng: Engine = Engine::new(&opts)?;
let mut out: Bytes = Bytes::new();
let dir: DirFd = rt::DirFd::open_dir(&root)?;
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut names: Bytes = Bytes::new();
rt::push_bytes(&mut names, "bad.gz".as_bytes());
rt::push_byte(&mut names, 0);
let fcfg: WalkFileCfg = WalkFileCfg { color: false, shape: file_shape(&opts), early_64k: false, sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
let mut scratch: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let mut log: FragmentLog = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
// Under -z -q, shown is empty b"", yet bad.gz must still be recognized as .gz and fail decode
// rather than falling through as plain text and returning a false-positive match.
match search_walked_in_dir(dir, &names, 0, 6, b"", &opts, &eng, fcfg, b"", &mut scratch, &mut out, &mut ctx, &mut log) {
WalkFileStep::Done(res) => match res {
Err(code) => { { assert!(code != 0); }; Ok(()) },
Ok(_) => { { assert!(false); }; Ok(()) },
},
WalkFileStep::Huge { fd: hfd, .. } => {
rt::os::close_quiet(hfd);
assert!(false);
Ok(())
},
}
}
});
}

#[test]
fn w33dec_detect_compression_distinguishes_lz4_and_zstd_after_skippable_frames() {
rt::testing::check(|| {
let skip_lz4: [u8; 12] = [0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00, 0x04, 0x22, 0x4d, 0x18];
assert!(matches!(detect_compression(&skip_lz4, b"x"), Compression::Lz4));
let skip2_lz4: [u8; 22] = [0x51, 0x2a, 0x4d, 0x18, 0x02, 0x00, 0x00, 0x00, 0xaa, 0xbb, 0x5f, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00, 0x04, 0x22, 0x4d, 0x18];
assert!(matches!(detect_compression(&skip2_lz4, b"x.zst"), Compression::Lz4));
let skip_zstd: [u8; 12] = [0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00, 0x28, 0xb5, 0x2f, 0xfd];
assert!(matches!(detect_compression(&skip_zstd, b"x.lz4"), Compression::Zstd));
let skip_long: [u8; 12] = [0x50, 0x2a, 0x4d, 0x18, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00];
assert!(matches!(detect_compression(&skip_long, b"data.lz4"), Compression::Lz4));
assert!(matches!(detect_compression(&skip_long, b"data.LZ4"), Compression::Lz4));
assert!(matches!(detect_compression(&skip_long, b"data.bin"), Compression::Zstd));
let skip_only: [u8; 8] = [0x50, 0x2a, 0x4d, 0x18, 0x00, 0x00, 0x00, 0x00];
assert!(matches!(detect_compression(&skip_only, b"x"), Compression::Zstd));
Ok(())
});
}
