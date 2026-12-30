//! `apps/bfd/output_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_exec::*;
#[allow(unused_imports)]
use crate::tests_owner::*;
#[allow(unused_imports)]
use crate::tests_pattern::*;
#[allow(unused_imports)]
use crate::tests_tracked::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

pub fn mk_raw_path(dir: &str, prefix: &str, bad: u8, suffix: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(dir.len() + prefix.len() + suffix.len() + 2);
rt::push_bytes(&mut b, dir.as_bytes());
rt::push_byte(&mut b, b'/');
rt::push_bytes(&mut b, prefix.as_bytes());
rt::push_byte(&mut b, bad);
rt::push_bytes(&mut b, suffix.as_bytes());
b
}

pub fn raw_write_file(path: &[u8], body: &[u8]) -> bool {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_1__ = {
match 'try_2: {
let fd: Fd = match cwd.open_at_bytes(path, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 420) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
if !body.is_empty() {
match rt::os::write_all(fd, body) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
}
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
let _ = rt::DirFd::into_raw(cwd);
end_1__
}

pub fn raw_mkdir(path: &[u8]) -> bool {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_3__ = {
match 'try_4: {
match cwd.mkdir_at_bytes(path, 493) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
let _ = rt::DirFd::into_raw(cwd);
end_3__
}

pub fn raw_remove_child(parent: &str, leaf: &[u8]) {
let d: DirFd = match rt::DirFd::open_dir(parent) { Ok(v) => v, Err(Errno { .. }) => return, };
let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
let d = &mut *d_scope;
if matches!(d.unlink_at_bytes(leaf, 0), Err(_)) {
let _ = d.remove_tree_at_bytes(leaf);
}
}

pub fn search_raw_entries(raw_words: &Vec<Bytes>) -> Result<Vec<Bytes>, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
let mut opts: Options = parse_raw(raw_words).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
opts.print0 = true;
opts.color = ColorMode::Never;
let pat: Pattern = compile_pattern(&opts).map_err(rt::OneOf4::D)?;
let res: ParRunOutcome = serial_search_capture(&opts, &pat).map_err(rt::OneOf4::B)?;
let mut out: Vec<Bytes> = Vec::new();
{
let bv = &res.captured[..];
let mut lo: u64 = 0;
while lo < bv.len() as u64 {
let hi: u64 = rt::bytes::find_byte(bv, lo, bv.len() as u64, 0);
if hi > lo {
out.push(bytes_from_slice(&bv[lo as usize..hi as usize]));
}
if hi >= bv.len() as u64 {
break;
}
lo = hi + 1;
}
}
Ok(out)
}

pub fn has_raw_item(items: &Vec<Bytes>, needle: &[u8]) -> bool {
for i in 0..items.len() as u64 {
if &items[i as usize] == needle {
return true;
}
}
false
}

pub fn bfd_raw_walk_files(opts: &heme_walk::Options) -> Vec<Str> {
let mut w: heme_walk::Walk = heme_walk::Walk::new(opts.clone());
let mut out: Vec<Str> = Vec::new();
while let Some(e) = w.next_raw() {
if matches!(e.kind, FileKind::File) {
out.push(rt::text::from_utf8_lossy(e.rel.view_of()));
}
}
out
}

/// One command word rendered for `path`, for the placeholder tests that never spawn a child.
pub fn filter_test_render(word: &Word, path: &str) -> Str {
match word {
Word::Plain(t) => rt::text::from_utf8_lossy(t),
Word::Tokens(ts) => {
let raw: Bytes = render(ts, path.as_bytes(), &None);
rt::text::from_utf8_lossy(&raw)
},
}
}

/// Non-empty stdout lines, sorted, for a run that wrote through the memory tape.
pub fn filter_test_stdout_lines() -> Result<Vec<Str>, Malformed> {
let text: Str = rt::sys::stdio::Capture::stdout_text()?;
let all: Vec<Str> = rt::text::split(&text, "\n");
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if !all[i as usize].is_empty() {
out.push(all[i as usize].clone());
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
Ok(out)
}

/// `-X`'s one line, split into its arguments and sorted (the walk's order is not `fd`'s).
pub fn filter_test_batch_words() -> Result<Vec<Str>, Malformed> {
let text: Str = rt::sys::stdio::Capture::stdout_text()?;
let mut out: Vec<Str> = Vec::new();
for part in rt::text::split(&text, " ").iter() {
for line in rt::text::split(part, "\n").iter() {
if !line.is_empty() {
out.push(rt::owned(&line));
}
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
Ok(out)
}

/// How many b bytes equal needle.
pub fn count_byte_in(b: &[u8], needle: u8) -> u64 {
let mut n: u64 = 0;
let mut at: u64 = 0;
while at < b.len() as u64 {
let hit: u64 = rt::bytes::find_byte(b, at, b.len() as u64, needle);
if hit >= b.len() as u64 {
break;
}
n += 1;
at = hit + 1;
}
n
}

/// How many newline-ended records b holds.
pub fn line_count_in(b: &[u8]) -> u64 {
count_byte_in(b, b'\n')
}

/// Whether b holds the byte sequence needle.
pub fn holds_bytes(b: &[u8], needle: &[u8]) -> bool {
needle.is_empty() || rt::bytes::find(b, 0, b.len() as u64, needle) < b.len() as u64
}

/// The bytes stdout holds now, copied out of the tape so a later write cannot move them.
pub fn tape_out() -> Bytes {
let v: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let n: u64 = v.len() as u64;
let mut out: Bytes = Bytes::with_capacity(n as usize);
rt::push_bytes(&mut out, &v[..n as usize]);
out
}

/// The bytes stderr holds now, copied the same way.
pub fn tape_err() -> Bytes {
let v: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
let n: u64 = v.len() as u64;
let mut out: Bytes = Bytes::with_capacity(n as usize);
rt::push_bytes(&mut out, &v[..n as usize]);
out
}

/// Removes the raw name at path (which remove_tree cannot reach, since it takes text).
pub fn raw_unlink_test(path: &[u8]) -> bool {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_12__ = {
match 'try_13: {
let _ = match cwd.unlink_at_bytes(path, 0) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
let _ = rt::DirFd::into_raw(cwd);
end_12__
}

pub fn cli_test_clear() {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
}

pub(crate) fn exec_words_clean(words: &Vec<Str>) -> u8 {
cli_test_clear();
exec_words(words)
}

/// One command line over the memory tapes: its exit code, stdout and stderr.
pub fn cli_test_capture(words: &Vec<Str>) -> (u8, Bytes, Bytes) {
cli_test_clear();
let rc: u8 = exec_words(words);
(rc, tape_out(), tape_err())
}

#[test]
fn print0_ends_every_path_with_nul_and_quiet_keeps_nothing() {
rt::testing::check(|| {
{
let _layer_15 = rt::sys::SystemFs::provide();
let _layer_16 = rt::sys::env::Test::provide();
let _layer_17 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_14 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_out")?
};
fixture(&root)?;
let mut words: Vec<Str> = vec![Str::lit("-0"), Str::lit("-t"), Str::lit("f")];
words.push(Str::new());
words.push(root.clone());
let opts: Options = parse(&words)?;
let pat: Pattern = Pattern::compile(&opts.pattern, opts.kind, opts.case, opts.reach, rt::path::host_flavor())?;
let res: ParRunOutcome = serial_search_capture(&opts, &pat)?;
assert!(res.found);
assert!(!res.captured.is_empty());
assert_eq!((&res.captured)[res.captured.len() - 1], 0);
let data = &res.captured[..];
assert!(rt::bytes::find_byte(data, 0, data.len() as u64, 10) >= data.len() as u64);
let mut words: Vec<Str> = vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f")];
words.push(Str::new());
words.push(root.clone());
let quiet: Options = parse(&words)?;
let qp: Pattern = Pattern::compile(&quiet.pattern, quiet.kind, quiet.case, quiet.reach, rt::path::host_flavor())?;
let qres: ParRunOutcome = serial_search_capture(&quiet, &qp)?;
assert!(qres.found && qres.count == 1 && qres.captured.is_empty());
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn exec_words_handles_h_v_a_missing_root_exits_1_alone_and_0_beside_a_good_one_no_match_exit_1_quiet_epipe_0_and_enospc_2() {
rt::testing::check(|| {
{
let _layer_22 = rt::sys::SystemFs::provide();
let _layer_23 = rt::sys::env::Test::provide();
let _layer_24 = rt::sys::stdio::Null::provide();
let _layer_25 = rt::sys::clock::Live::provide();
let _layer_26 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_18 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_exec")?
};
rt::sys::fs::write(&rt::path::join(&root, "alpha.txt"), &bytes("x"))?;
assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--bogus")]), 2);
assert_eq!(exec_words(&vec![Str::lit("[unclosed")]), 2);
let missing_root: Str = rt::path::join(&{
let _layer_19 = rt::sys::SystemEnv::provide();

rt::test::tmp_root()?
}, "bfd-test-definitely-missing-root");
// `fd` exits 1 when no root could be searched, and 0 when a good root was: one bad root
// beside it only warns on stderr.
assert_eq!(exec_words(&vec![Str::new(), missing_root.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone(), missing_root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::lit("zzz_no_match"), root.clone(), missing_root]), 1);
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::lit("zzz_no_match"), root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::lit("zzz_no_match"), root.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::lit("alpha"), root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::lit("alpha"), root.clone()]), 0);
{
let _layer_20 = rt::sys::stdio::BrokenPipe::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
}
{
let _layer_21 = rt::sys::stdio::Full::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 2);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 2);
}
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn exec_words_warns_on_stderr_without_failing_exit_code_for_walk_errors_and_max_depth() {
rt::testing::check(|| {
{
let _layer_32 = rt::sys::SystemFs::provide();
let _layer_33 = rt::sys::env::Test::provide();
let _layer_34 = rt::sys::stdio::Capture::provide();
let _layer_35 = rt::sys::clock::Live::provide();
let _layer_36 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_27 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_walk_err")?
};
let end_28__ = 'defer_28: {
match rt::sys::fs::write(&rt::path::join(&root, "ok.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
// Directory in place of .gitignore warns on stderr and exits 0 (matching fd 10.5.2).
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".gitignore")) { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--show-errors"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
let ig_err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) };
assert!(ig_err.contains("could not be read"));
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::lit("zzz_no_match"), root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::lit("zzz_no_match"), root.clone()]), 1);
// A depth past the old 256 cap is no longer a diagnostic: 300 levels search cleanly and
// quietly, and nothing about them reaches stderr.
let deep: Str = {
let _layer_29 = rt::sys::SystemEnv::provide();

match fresh("b2_bfd_deep_err") { Ok(v) => v, Err(e) => break 'defer_28 Err(e.into()) }
};
let end_30__ = 'defer_30: {
let mut cur: Str = deep.clone();
for _i in 0..300u64 {
cur = rt::path::join(&cur, "d");
}
match rt::sys::fs::make_dir_all(&cur) { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--show-errors"), Str::lit("-I"), Str::lit("zzz_no_match"), deep.clone()]), 0);
let deep_err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
assert!(!deep_err.contains("maximum search depth") && !deep_err.contains("could not be read"));
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-I"), Str::new(), deep.clone()]), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&deep);
end_30__
};
let _ = rt::sys::fs::remove_tree(&root);
end_28__
}
});
}

#[test]
fn raw_non_utf_8_argv_never_aliases_u_fffd_twins_preserves_bundled_hie_flags_and_rejects_non_utf_8_regex_glob_e() {
rt::testing::check(|| {
{
let _layer_40 = rt::sys::SystemFs::provide();
let _layer_41 = rt::sys::SystemProcess::provide();
let _layer_42 = rt::sys::env::Test::provide();
let _layer_43 = rt::sys::stdio::Null::provide();
let _layer_44 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_37 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_raw_utf8")?
};
let end_38__ = 'defer_38: {
match rt::sys::fs::write(&rt::text(&[&root, &"/y\u{fffd}.txt"]), &bytes("decoy")) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
let raw_x: Bytes = mk_raw_path(&root, "x", 0xff, ".txt");
let raw_ext_file: Bytes = mk_raw_path(&root, ".hid", 0x61, "");
let mut raw_ext_path: Bytes = raw_ext_file;
rt::push_byte(&mut raw_ext_path, b'.');
rt::push_byte(&mut raw_ext_path, 0xee);
if raw_write_file(&raw_x, b"") {
let _ = raw_write_file(&raw_ext_path, b"");
// A raw PATH resolves by its own bytes: the existing x\xff directory is searched,
// while the missing y\xff directory never aliases the y\ufffd.txt decoy beside it
// (and, as in fd, a run with no searchable root exits 1).
let raw_x_dir: Bytes = mk_raw_path(&root, "x", 0xff, "");
let raw_y_dir: Bytes = mk_raw_path(&root, "y", 0xff, "");
assert!(raw_mkdir(&raw_x_dir));
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b""), raw_y_dir]), 1);
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b""), rt::clone_vec(&raw_x_dir)]), 0);
raw_remove_child(&root.clone(), b"x\xff");
// Raw literal pattern byte 0xFF matches inside fast walk.
let mut pat_ff: Bytes = Bytes::new();
rt::push_byte(&mut pat_ff, 0xff);
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b"-q"), bytes_from_slice(b"-u"), pat_ff, bytes_from_slice(root.clone().as_bytes())]), 0);
// Bundled `-HIe <non-utf8>` preserves `-H` (finds hidden `.hida.\xee`) and `-I`.
let mut ext_ee: Bytes = Bytes::new();
rt::push_byte(&mut ext_ee, 0xee);
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b"-q"), bytes_from_slice(b"-HIe"), ext_ee, bytes_from_slice(b""), bytes_from_slice(root.clone().as_bytes())]), 0);
// Clean up raw entries with unlink_at_bytes before remove_tree.
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
{
let _ = cwd.unlink_at_bytes(&raw_x, 0);
let _ = cwd.unlink_at_bytes(&raw_ext_path, 0);
}
let _ = rt::DirFd::into_raw(cwd);
}
// Non-UTF-8 regex, glob and -E / -HE excludes fail cleanly with exit 2.
let mut bad_re: Bytes = Bytes::new();
rt::push_byte(&mut bad_re, 0xff);
rt::push_bytes(&mut bad_re, ".*".as_bytes());
assert_eq!(exec_raw_words(&vec![bad_re, bytes_from_slice(root.clone().as_bytes())]), 2);
let mut bad_glob: Bytes = Bytes::new();
rt::push_byte(&mut bad_glob, 0xff);
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b"-g"), rt::clone_vec(&bad_glob), bytes_from_slice(root.clone().as_bytes())]), 2);
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b"-E"), bad_glob, bytes_from_slice(b""), bytes_from_slice(root.clone().as_bytes())]), 2);
let mut bad_he: Bytes = bytes_from_slice(b"-HE");
rt::push_byte(&mut bad_he, 0xff);
assert_eq!(exec_raw_words(&vec![bad_he, bytes_from_slice(b""), bytes_from_slice(root.clone().as_bytes())]), 2);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_38__
}
});
}

#[test]
fn default_bfd_finds_non_utf_8_files_and_honors_gitignore_ancestor_gitignore_info_exclude_global_ignore_and_e_inside_non_ut() {
rt::testing::check(|| {
{
let _layer_51 = rt::sys::SystemFs::provide();
let _layer_52 = rt::sys::env::Test::provide();
let _layer_53 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_45 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p1_4_raw")?
};
let xdg: Str = rt::path::join(&root, "xdg");
let repo: Str = rt::path::join(&root, "repo");
let repo2: Str = rt::path::join(&root, "repo2");
rt::sys::fs::make_dir_all(&rt::path::join(&xdg, "git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git/info"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo2, ".git/info"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".git/info/exclude"), &bytes("*.excl\n"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &bytes("*.ign\n"))?;
rt::sys::fs::write(&rt::path::join(&repo2, ".git/info/exclude"), &bytes("*.excl\n"))?;
rt::sys::fs::write(&rt::path::join(&repo2, ".gitignore"), &bytes("*.ign\n"))?;
rt::sys::fs::write(&rt::path::join(&repo2, "drop2.ign"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&repo2, "drop2.excl"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&repo2, "keep2.txt"), &bytes("ok"))?;
let mut bad_dir_leaf: Bytes = bytes_from_slice(b"dir_");
rt::push_byte(&mut bad_dir_leaf, 0xfe);
let bad_dir_path: Bytes = heme_walk::join_path_bytes(repo.as_bytes(), &bad_dir_leaf);
if !raw_mkdir(&bad_dir_path) {
rt::sys::fs::remove_tree(&root)?;
return Ok(());
}
let end_46__ = {
// Local .gitignore inside non-UTF-8 dir + kept non-UTF-8 files + ignored files across all tiers.
let p_gi: Bytes = heme_walk::join_path_bytes(&bad_dir_path, b".gitignore");
assert!(raw_write_file(&p_gi, b"*.loc\n"));
let mut keep_leaf: Bytes = bytes_from_slice(b"keep_");
rt::push_byte(&mut keep_leaf, 0xfd);
rt::push_bytes(&mut keep_leaf, ".txt".as_bytes());
let keep_path: Bytes = heme_walk::join_path_bytes(&bad_dir_path, &keep_leaf);
assert!(raw_write_file(&keep_path, b"ok"));
let mut root_bad_leaf: Bytes = bytes_from_slice(b"top_");
rt::push_byte(&mut root_bad_leaf, 0xfb);
rt::push_bytes(&mut root_bad_leaf, ".txt".as_bytes());
let root_bad_path: Bytes = heme_walk::join_path_bytes(repo.as_bytes(), &root_bad_leaf);
assert!(raw_write_file(&root_bad_path, b"ok"));
let end_47__ = 'defer_47: {
let p_ign: Bytes = heme_walk::join_path_bytes(&bad_dir_path, b"drop.ign");
let p_excl: Bytes = heme_walk::join_path_bytes(&bad_dir_path, b"drop.excl");
let p_loc: Bytes = heme_walk::join_path_bytes(&bad_dir_path, b"drop.loc");
let p_ex: Bytes = heme_walk::join_path_bytes(&bad_dir_path, b"drop.ex");
assert!(raw_write_file(&p_ign, b"x"));
assert!(raw_write_file(&p_excl, b"x"));
assert!(raw_write_file(&p_loc, b"x"));
assert!(raw_write_file(&p_ex, b"x"));
let mut bad_loc_leaf: Bytes = bytes_from_slice(b"bad_");
rt::push_byte(&mut bad_loc_leaf, 0xfc);
rt::push_bytes(&mut bad_loc_leaf, ".loc".as_bytes());
let p_bad_loc: Bytes = heme_walk::join_path_bytes(&bad_dir_path, &bad_loc_leaf);
assert!(raw_write_file(&p_bad_loc, b"x"));
// (a) Default `bfd` (no `-I`, UTF-8 root `repo`) finds BOTH non-UTF-8 files while ignoring
//     `.gitignore`, `.git/info/exclude`, local `.gitignore` inside `dir_\xfe`, and `-E *.ex`!
let got_def: Vec<Bytes> = match search_raw_entries(&vec![bytes_from_slice(b"-t"), bytes_from_slice(b"f"), bytes_from_slice(b"-E"), bytes_from_slice(b"*.ex"), bytes_from_slice(b""), bytes_from_slice(repo.clone().as_bytes())]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert_eq!(got_def.len() as u64, 2);
assert!(has_raw_item(&got_def, &keep_path));
assert!(has_raw_item(&got_def, &root_bad_path));
// (b) Passing the non-UTF-8 CLI root `repo/dir_\xfe` alongside UTF-8 `repo2` STILL honors
//     ancestor `.gitignore`, `.git/info/exclude`, local `.gitignore`, and `-E` on BOTH roots!
let got_mixed: Vec<Bytes> = match search_raw_entries(&vec![bytes_from_slice(b"-t"), bytes_from_slice(b"f"), bytes_from_slice(b"-E"), bytes_from_slice(b"*.ex"), bytes_from_slice(b""), rt::clone_vec(&bad_dir_path), bytes_from_slice(repo2.clone().as_bytes())]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let keep2_path: Bytes = bytes_from_slice(rt::path::join(&repo2, "keep2.txt").as_bytes());
assert_eq!(got_mixed.len() as u64, 2);
assert!(has_raw_item(&got_mixed, &keep_path));
assert!(has_raw_item(&got_mixed, &keep2_path));
// (c) Global gitignore + ancestor `.gitignore` + `.git/info/exclude` + `GitIgnorePolicy.RepoOnly` vs `Always`
//     verified end-to-end on `walk.Walk.next_raw` with non-UTF-8 CLI root!
let gfile: Str = rt::path::join(&xdg, "git/ignore");
match rt::sys::fs::write(&gfile, &bytes("*.glob\n")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let p_glob: Bytes = heme_walk::join_path_bytes(&bad_dir_path, b"drop.glob");
assert!(raw_write_file(&p_glob, b"x"));
match rt::sys::fs::write(&rt::path::join(&repo2, "drop2.glob"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut ro: heme_walk::Options = heme_walk::Options::new(vec![rt::OsPath::from_bytes(&bad_dir_path), rt::OsPath::from_str(&repo2)]);
ro.gitignore = heme_walk::GitIgnorePolicy::RepoOnly;
ro.global_ignore = Some(gfile.clone());
ro.excludes = vec![heme_walk::Glob::parse("*.ex")];
let mut rw: heme_walk::Walk = heme_walk::Walk::new(ro);
let mut rfiles: Vec<Bytes> = Vec::new();
loop {
match rw.next_raw() {
Some(e) => if matches!(e.kind, FileKind::File) {
rfiles.push(e.path.into_bytes());
},
None => break,
}
}
assert_eq!(rfiles.len() as u64, 2);
assert!(has_raw_item(&rfiles, &keep_path));
assert!(has_raw_item(&rfiles, &keep2_path));
// Outside a git repo: `GitIgnorePolicy.RepoOnly` skips `.gitignore`, `GitIgnorePolicy.Always` applies it.
let plain: Str = rt::path::join(&root, "plain");
match rt::sys::fs::make_dir_all(&plain) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&plain, ".gitignore"), &bytes("*.ign\n")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&plain, "a.ign"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&plain, "b.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut p_ro: heme_walk::Options = heme_walk::Options::from_strs(&[plain.clone()]);
p_ro.gitignore = heme_walk::GitIgnorePolicy::RepoOnly;
let mut w_ro: heme_walk::Walk = heme_walk::Walk::new(p_ro);
let mut n_ro: u64 = 0;
loop {
match w_ro.next_raw() {
Some(e) => if matches!(e.kind, FileKind::File) {
n_ro += 1;
},
None => break,
}
}
assert_eq!(n_ro, 2);
let mut p_alw: heme_walk::Options = heme_walk::Options::from_strs(&[plain.clone()]);
p_alw.gitignore = heme_walk::GitIgnorePolicy::Always;
let mut w_alw: heme_walk::Walk = heme_walk::Walk::new(p_alw);
let mut n_alw: u64 = 0;
loop {
match w_alw.next_raw() {
Some(e) => if matches!(e.kind, FileKind::File) {
n_alw += 1;
},
None => break,
}
}
assert_eq!(n_alw, 1);
Ok(())
};
raw_remove_child(&repo, &root_bad_leaf);
end_47__
};
{
raw_remove_child(&repo, &bad_dir_leaf);
let _ = rt::sys::fs::remove_tree(&root);
}
end_46__
}
});
}

#[test]
fn the_x_splitter_fills_a_child_to_its_byte_budget_or_argument_cap_and_loses_no_result() {
rt::testing::check(|| {
let spec: Exec = match Exec::parse(&vec![Str::lit("echo"), Str::lit("{}")], true) {
Some(s) => s,
None => {
assert!(false);
return Ok(());
},
};
let words = &spec.words[..];
let mut paths: Vec<Bytes> = Vec::new();
for i in 0..8000u64 {
let mut one: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut one, rt::text(&[&"results/path_", &i, &"/abcdefghijklmnopqrstuvwxyz0123456789"]).as_bytes());
paths.push(one);
}
let view = &paths[..];
// Windows' 24,000-byte command line and POSIX's 128,000-byte one split the same set
// differently, and every result lands in exactly one child.
for &budget in [BATCH_BYTES_WINDOWS, BATCH_BYTES_POSIX].iter() {
let mut start: u64 = 0;
let mut chunks: u64 = 0;
let mut total: u64 = 0;
while start < view.len() as u64 {
let last: u64 = batch_end_with(words, view, start, budget, BATCH_MAX_ARGS, &None);
assert!(last > start);
let argv: Vec<Bytes> = argv_batch(words, view, start, last, &None);
let mut bytes: u64 = 0;
for j in 0..argv.len() as u64 {
bytes += argv[j as usize].len() as u64 + 1;
}
// Every child fits the budget, unless one path alone cannot (it runs alone).
assert!(((bytes <= budget) || (last - start == 1)));
chunks += 1;
total += last - start;
start = last;
}
assert_eq!(total, 8000);
assert!(chunks >= 2);
}
// Short paths hit the 4,096-result cap before either byte budget does.
let mut short: Vec<Bytes> = Vec::new();
for _i in 0..8000u64 {
let mut one: Bytes = Bytes::with_capacity(1);
rt::push_bytes(&mut one, "p".as_bytes());
short.push(one);
}
assert_eq!(batch_end_with(words, &short, 0, BATCH_BYTES_WINDOWS, BATCH_MAX_ARGS, &None), BATCH_MAX_ARGS);
assert_eq!(batch_end_with(words, &short, 0, BATCH_BYTES_POSIX, BATCH_MAX_ARGS, &None), BATCH_MAX_ARGS);
Ok(())
});
}

#[test]
fn x_runs_one_child_per_argv_budget_covering_every_result_and_exiting_0() {
rt::testing::check(|| {
{
let _layer_65 = rt::sys::SystemFs::provide();
let _layer_66 = rt::sys::SystemProcess::provide();
let _layer_67 = rt::sys::env::Test::provide();
let _layer_68 = rt::sys::stdio::Capture::provide();
let _layer_69 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_59 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_exec_batch")?
};
let end_60__ = 'defer_60: {
// 600 names of 200 bytes: one child's argv would pass the POSIX 128,000-byte budget, so
// `-X` has to run the results as several children.
let mut tail: Str = Str::new();
for _i in 0..200u64 {
tail.push_str("n");
}
for i in 0..600u64 {
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"f", &i, &"_", &tail])), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
}
cli_test_clear();
// No placeholder: the results are appended. `printf '%s\n' "$@"` writes one line per
// positional argument, so the line count is the number of results that reached a child.
assert_eq!(exec_words(&vec![Str::lit("-u"), Str::new(), root.clone(), Str::lit("-X"), Str::lit("sh"), Str::lit("-c"), Str::lit("printf '%s\\n' \"$@\""), Str::lit("_")]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) }), "");
let named: Vec<Str> = rt::text::split(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) }), "\n");
let mut reached: u64 = 0;
for i in 0..named.len() as u64 {
if !named[i as usize].is_empty() {
reached += 1;
}
}
assert_eq!(reached, 600);
// Each child prints one line of its own, so the batch split itself is visible.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-u"), Str::new(), root.clone(), Str::lit("-X"), Str::lit("sh"), Str::lit("-c"), Str::lit("echo chunk"), Str::lit("_")]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) }), "");
let lines: Vec<Str> = rt::text::split(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) }), "\n");
let mut chunks: u64 = 0;
for i in 0..lines.len() as u64 {
if !lines[i as usize].is_empty() {
chunks += 1;
}
}
assert!(chunks >= 2);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_60__
}
});
}

#[test]
fn a_literal_invalid_non_utf8_name_is_ordinary_text_as_a_pattern_and_as_a_path() {
rt::testing::check(|| {
{
let _layer_72 = rt::sys::SystemFs::provide();
let _layer_73 = rt::sys::SystemProcess::provide();
let _layer_74 = rt::sys::env::Test::provide();
let _layer_75 = rt::sys::stdio::Null::provide();
let _layer_76 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_70 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_flagword_text")?
};
let end_71__ = 'defer_71: {
let flag_word: Str = Str::lit("--__invalid_non_utf8__");
match rt::sys::fs::write(&rt::path::join(&root, &flag_word), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
// After `--` a flag-looking word is a pattern, and it matches the file it names.
let pos: Vec<Bytes> = vec![bytes_from_slice(b"-F"), bytes_from_slice(b"--"), bytes_from_slice(flag_word.as_bytes()), bytes_from_slice(root.clone().as_bytes())];
let found: Vec<Bytes> = match search_raw_entries(&pos) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
assert!(found.len() == 1 && (match bytes_to_str(&found[0]) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) }) == rt::path::join_in(rt::path::host_flavor(), &root, &flag_word));
// The same word as an explicit root (after an empty pattern) is an ordinary path, so the
// run reaches the file-PATH refusal (exit 1), never the unknown-flag refusal (exit 2).
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::new(), rt::path::join(&root, &flag_word)]), 1);
// Before `--` it is an unknown long option, exactly as `fd` refuses it.
let flagged: Vec<Bytes> = vec![bytes_from_slice(flag_word.as_bytes()), bytes_from_slice(root.clone().as_bytes())];
assert_eq!(exec_raw_words(&flagged), 2);
// A non-UTF-8 pattern ending in the same suffix is different bytes: no sentinel collision.
let mut raw_pat: Bytes = Bytes::new();
rt::push_byte(&mut raw_pat, 0xff);
rt::push_bytes(&mut raw_pat, "__invalid_non_utf8__".as_bytes());
let neg: Vec<Bytes> = vec![bytes_from_slice(b"-I"), raw_pat, bytes_from_slice(root.clone().as_bytes())];
let none: Vec<Bytes> = match search_raw_entries(&neg) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
assert_eq!(none.len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_71__
}
});
}

#[test]
fn live_p_c_always_preserves_host_separator_inside_ansi_color_span_after_multibyte_utf_8() {
rt::testing::check(|| {
{
let _layer_79 = rt::sys::SystemFs::provide();
let _layer_80 = rt::sys::env::Test::provide();
let _layer_81 = rt::sys::stdio::Capture::provide();
let _layer_82 = rt::sys::clock::Live::provide();
let _layer_83 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_77 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_ansi_utf8")?
};
let end_78__ = 'defer_78: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "日本語")) { Ok(v) => v, Err(e) => break 'defer_78 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "日本語/café.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_78 Err(e.into()) };
let sep: Str = if matches!(rt::path::host_flavor(), PathFlavor::Windows) {
Str::lit("\\")
} else {
Str::lit("/")
};
let want: Str = rt::text(&[&root, &sep, &"日本\x1b[1;32m語", &sep, &"caf\x1b[0mé.rs\n"]);
// Serial walk (-j 1)
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-u"), Str::lit("-j"), Str::lit("1"), Str::lit("-p"), Str::lit("-c"), Str::lit("always"), Str::lit("語/caf"), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_78 Err(e.into()) }), &*want);
// Parallel walk (-j 2)
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-u"), Str::lit("-j"), Str::lit("2"), Str::lit("-p"), Str::lit("-c"), Str::lit("always"), Str::lit("語/caf"), root.clone()]), 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_78 Err(e.into()) }), &*want);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_78__
}
});
}

#[test]
fn a_stripped_path_beginning_with_a_dash_keeps_its_so_it_never_reads_as_a_flag() {
rt::testing::check(|| {
// fd's stripped_path: strip "./", unless that leaves a leading dash, then keep the original.
let dash: Vec<u8> = bytes("./-weird.txt");
let plain: Vec<u8> = bytes("./plain.txt");
let want_plain: Vec<u8> = bytes("plain.txt");
assert!(strip_cwd_display(&dash) == &dash);
assert!(strip_cwd_display(&plain) == &want_plain);
Ok(())
});
}

#[test]
fn descendants_of_a_dash_prefixed_folder_under_a_stripped_root_keep() {
rt::testing::check(|| {
assert!(SerialWalk::dir_rel(b"./-rf/", 0) == b"-rf");
assert!(SerialWalk::dir_rel(b"./-rf/sub/", 0) == b"-rf/sub");
assert!(SerialWalk::dir_rel(b"ok/", 0) == b"ok");
assert!(SerialWalk::dir_rel(b"-rf/sub/", 4) == b"sub");
{
let _layer_87 = rt::sys::SystemFs::provide();
let _layer_88 = rt::sys::SystemProcess::provide();
let _layer_89 = rt::sys::env::Test::provide();
let _layer_90 = rt::sys::stdio::Capture::provide();
let _layer_91 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_84 = rt::sys::SystemEnv::provide();

fresh("bfd_dash_subdir")?
};
let end_85__ = 'defer_85: {
match trk_write(&root, "-n", "") { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) };
match trk_write(&root, "-rf/a", "") { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) };
match trk_write(&root, "-rf/skip", "") { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) };
match trk_write(&root, "-rf/sub/b", "") { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) };
match trk_write(&root, "ok/-x", "") { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) };
match trk_write(&root, ".fdignore", "/-rf/skip\n") { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) };
let s: Str = if matches!(rt::path::host_flavor(), PathFlavor::Windows) {
Str::lit("\\")
} else {
Str::lit("/")
};
let want: Vec<Str> = vec![Str::lit("./-n"), rt::text(&[&"./-rf", &s]), rt::text(&[&"./-rf", &s, &"a"]), rt::text(&[&"./-rf", &s, &"sub", &s]), rt::text(&[&"./-rf", &s, &"sub", &s, &"b"]), rt::text(&[&"ok", &s]), rt::text(&[&"ok", &s, &"-x"])];
let want_all: Vec<Str> = vec![Str::lit("./-n"), rt::text(&[&"./-rf", &s]), rt::text(&[&"./-rf", &s, &"a"]), rt::text(&[&"./-rf", &s, &"skip"]), rt::text(&[&"./-rf", &s, &"sub", &s]), rt::text(&[&"./-rf", &s, &"sub", &s, &"b"]), rt::text(&[&"ok", &s]), rt::text(&[&"ok", &s, &"-x"])];
let want_explicit: Vec<Str> = vec![rt::text(&[&"-rf", &s, &"a"]), rt::text(&[&"-rf", &s, &"skip"]), rt::text(&[&"-rf", &s, &"sub", &s]), rt::text(&[&"-rf", &s, &"sub", &s, &"b"])];
for &j in ["1", "2"].iter() {
let (rc, out, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-c"), Str::lit("never"), Str::lit("-j"), rt::owned(&j), Str::new()]);
assert!(rc == 0 && same(&trk_lines(&(match bytes_to_str(&out) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) })), &want));
let (rci, outi, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-j"), rt::owned(&j), Str::new()]);
assert!(rci == 0 && same(&trk_lines(&(match bytes_to_str(&outi) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) })), &want_all));
let (rce, oute, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-j"), rt::owned(&j), Str::lit("--"), Str::new(), Str::lit("-rf")]);
assert!(rce == 0 && same(&trk_lines(&(match bytes_to_str(&oute) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) })), &want_explicit));
let (rcp, outp, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), rt::owned(&j), Str::lit("-p"), Str::lit("-c"), Str::lit("always"), Str::lit("--"), Str::lit("-rf/a")]);
assert!(rcp == 0 && (match bytes_to_str(&outp) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) }) == rt::text(&[&"./\x1b[1;32m-rf", &s, &"a\x1b[0m\n"]));
let (rcs, outs, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-j"), rt::owned(&j), Str::lit("--path-separator"), Str::lit("|"), Str::lit("^b$")]);
assert!(rcs == 0 && (match bytes_to_str(&outs) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) }) == ".|-rf|sub|b\n");
let (rcf, outf, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-j"), rt::owned(&j), Str::lit("--format"), Str::lit("{}|{.}"), Str::lit("^a$")]);
assert!(rcf == 0 && (match bytes_to_str(&outf) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) }) == rt::text(&[&"./-rf", &s, &"a|-rf", &s, &"a\n"]));
let (rch, outh, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-j"), rt::owned(&j), Str::lit("--hyperlink=always"), Str::lit("^a$")]);
assert!(rch == 0 && (match bytes_to_str(&outh) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) }).contains(&*rt::text(&[&"/-rf/a\x1b\\./-rf", &s, &"a\x1b]8;;\x1b\\"])));
let (rc0, out0, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), rt::owned(&j), Str::lit("-0"), Str::lit("^a$")]);
assert!(rc0 == 0 && (match bytes_to_str(&out0) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) }) == rt::text(&[&"./-rf", &s, &"a\0"]));
let (rc0s, out0s, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), rt::owned(&j), Str::lit("-0"), Str::lit("--strip-cwd-prefix=always"), Str::lit("^a$")]);
assert!(rc0s == 0 && (match bytes_to_str(&out0s) { Ok(v) => v, Err(e) => break 'defer_85 Err(e.into()) }) == rt::text(&[&"./-rf", &s, &"a\0"]));
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_85__
}
});
}

#[test]
fn command_words_read_fd_s_placeholders_escapes_and_the_batch_shape() {
rt::testing::check(|| {
let base: Str = filter_test_render(&parse_word("{/}"), "./a.tar.gz");
assert_eq!(&*base, "a.tar.gz");
assert_eq!(&*filter_test_render(&parse_word("{//}"), "./a.tar.gz"), ".");
assert_eq!(&*filter_test_render(&parse_word("{.}"), "./a.tar.gz"), "a.tar");
assert_eq!(&*filter_test_render(&parse_word("{/.}"), "./a.tar.gz"), "a.tar");
assert_eq!(&*filter_test_render(&parse_word("{}"), "./a.tar.gz"), "./a.tar.gz");
assert_eq!(&*filter_test_render(&parse_word("X{}Y"), "./a.tar.gz"), "X./a.tar.gzY");
assert_eq!(&*filter_test_render(&parse_word("{/.}.ext"), "./a.tar.gz"), "a.tar.ext");
// `{.}` of a nested path drops the `./` prefix and preserves the input's own separator.
assert_eq!(&*filter_test_render(&parse_word("{.}"), "./sub/deep/f.rs"), "sub/deep/f");
assert_eq!(&*filter_test_render(&parse_word("{.}"), "C:/root/sub/deep/file.tar.gz"), "C:/root/sub/deep/file.tar");
assert_eq!(&*filter_test_render(&parse_word("{//}"), "./sub/deep/f.rs"), "./sub/deep");
assert_eq!(&*filter_test_render(&parse_word("{//}"), "./sub/deep"), "./sub");
assert_eq!(&*filter_test_render(&parse_word("{}"), "sub/deep/f.rs"), "sub/deep/f.rs");
assert_eq!(&*filter_test_render(&parse_word("{//}"), "sub"), ".");
assert_eq!(&*filter_test_render(&parse_word("{/.}"), ".hidden.rs"), ".hidden");
// A stem of `.` is fd's current-directory component, which normalizes away: `{.}` of
// `..dots` is "", not ".", and a nested one keeps only its parent.
assert_eq!(&*filter_test_render(&parse_word("{.}"), "..dots"), "");
assert_eq!(&*filter_test_render(&parse_word("{/.}"), "..dots"), "");
assert_eq!(&*filter_test_render(&parse_word("{.}"), "./dir/..dots"), "dir");
assert_eq!(&*filter_test_render(&parse_word("{.}"), "..a.b"), "..a");
assert_eq!(&*filter_test_render(&parse_word("{.}"), "a..b"), "a.");
// Literal braces, and a placeholder whose closing brace is escaped.
assert_eq!(&*filter_test_render(&parse_word("{{}}"), "x"), "{}");
assert_eq!(&*filter_test_render(&parse_word("{.}}"), "x"), "{.}");
assert_eq!(&*filter_test_render(&parse_word("a{{b"), "x"), "a{b");
// `-x` needs an executable; `-X` needs a fixed one and at most one placeholder word.
assert!(matches!(Exec::parse(&vec![Str::lit("echo"), Str::lit("{}")], false), Some(_)));
assert!(matches!(Exec::parse(&vec![Str::lit("echo"), Str::lit("{}"), Str::lit("{/}")], false), Some(_)));
assert!(matches!(Exec::parse(&Vec::new(), false), None));
assert!(matches!(Exec::parse(&vec![Str::lit("echo"), Str::lit("{}")], true), Some(_)));
assert!(matches!(Exec::parse(&Vec::new(), true), None));
assert!(matches!(Exec::parse(&vec![Str::lit("{}")], true), None));
assert!(matches!(Exec::parse(&vec![Str::lit("echo"), Str::lit("{}"), Str::lit("{/}")], true), None));
Ok(())
});
}

#[test]
fn x_runs_once_per_result_and_x_once_for_all_with_fd_s_path_forms_and_exit_codes() {
rt::testing::check(|| {
{
let _layer_94 = rt::sys::SystemFs::provide();
let _layer_95 = rt::sys::env::Test::provide();
let _layer_96 = rt::sys::stdio::Capture::provide();
let _layer_97 = rt::sys::clock::Live::provide();
let _layer_98 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_92 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w2_exec")?
};
let end_93__ = 'defer_93: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a.tar.gz"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "noext"), &bytes("y")) { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) };
let a: Str = rt::path::join(&root, "a.tar.gz");
let n: Str = rt::path::join(&root, "noext");
let s: Str = rt::path::join(&root, "sub");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("{/}")]), 0);
assert!(same(&(match filter_test_stdout_lines() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }), &vec![Str::lit("a.tar.gz"), Str::lit("noext"), Str::lit("sub")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]), 0);
assert!(same(&(match filter_test_stdout_lines() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }), &vec![a.clone(), n.clone(), s.clone()]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("pre{}post")]), 0);
assert!(same(&(match filter_test_stdout_lines() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }), &vec![rt::str_concat("pre", &rt::str_concat(&a.clone(), "post")), rt::str_concat("pre", &rt::str_concat(&n.clone(), "post")), rt::str_concat("pre", &rt::str_concat(&s.clone(), "post"))]));
// A directory reaches the command without its printed trailing slash.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("d"), Str::new(), root.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]), 0);
assert!(same(&(match filter_test_stdout_lines() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }), &vec![s.clone()]));
// `-X` runs one child with every path in the placeholder's word.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-X"), Str::lit("echo"), Str::lit("{}")]), 0);
assert!(same(&(match filter_test_batch_words() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }), &vec![a.clone(), n.clone(), s.clone()]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-X"), Str::lit("echo"), Str::lit("pre"), Str::lit("{}"), Str::lit("post")]), 0);
assert!(same(&(match filter_test_batch_words() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }), &vec![a.clone(), n.clone(), s.clone(), Str::lit("post"), Str::lit("pre")]));
// Any failing child, or a missing program, ends the search with `1`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-x"), Str::lit("false")]), 1);
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-X"), Str::lit("false")]), 1);
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-x"), Str::lit("bfd-no-such-program")]), 1);
assert!(!(match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_93 Err(e.into()) }).is_empty());
// Nothing matched: no child runs and the search still exits 0.
assert_eq!(exec_words(&vec![Str::lit("zzz"), root.clone(), Str::lit("-x"), Str::lit("false")]), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_93__
}
});
}

#[test]
fn x_exec_and_x_exec_batch_parse_into_options_and_refuse_fd_s_conflicts() {
rt::testing::check(|| {
assert_eq!(parse(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("{}")])?.exec.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("-X"), Str::lit("echo"), Str::lit("{}")])?.exec.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("--exec"), Str::lit("echo"), Str::lit("{}")])?.exec.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("--exec-batch"), Str::lit("echo"), Str::lit("{}")])?.exec.len() as u64, 1);
assert_eq!(parse(&vec![Str::lit("--exec=echo"), Str::lit("{}")])?.exec.len() as u64, 1);
// A repeated command stacks instead of replacing the first, as fd keeps every run.
assert_eq!(parse(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("a"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("b")])?.exec.len() as u64, 2);
assert_eq!(parse(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("a")])?.exec.len() as u64, 1);
// An open run at the end of argv is fd's command too; an -x with no word at all is refused.
assert!(complains(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("a"), Str::lit(";"), Str::lit("-x")]));
assert!(complains(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("a"), Str::lit(";"), Str::lit("-x"), Str::lit(";")]));
// Everything after `-x` is the command, until a lone `;` hands the words back.
assert!(parse(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("-H"), Str::lit("{}")])?.hidden == false);
assert!(parse(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("{}"), Str::lit(";"), Str::lit("-H")])?.hidden == true);
assert!(complains(&vec![Str::lit("-x")]));
assert!(complains(&vec![Str::lit("-q"), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]));
assert!(complains(&vec![Str::lit("--max-results"), Str::lit("2"), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]));
assert!(complains(&vec![Str::lit("-1"), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]));
assert!(complains(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("{}"), Str::lit(";"), Str::lit("-X"), Str::lit("echo"), Str::lit("{}")]));
// `fd` hands `-x`/`-X` the walk's own path form, so `auto` keeps `./` there.
assert!(keeps_cwd_prefix(&parse(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("{}")])?));
assert!(!keeps_cwd_prefix(&parse(&vec![Str::lit("--strip-cwd-prefix=always"), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")])?));
Ok(())
});
}

#[test]
fn repeated_x_runs_every_command_and_a_dangling_x_is_a_usage_error() {
rt::testing::check(|| {
{
let _layer_103 = rt::sys::SystemFs::provide();
let _layer_104 = rt::sys::env::Test::provide();
let _layer_105 = rt::sys::stdio::Capture::provide();
let _layer_106 = rt::sys::clock::Live::provide();
let _layer_107 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_99 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w2_exec_many")?
};
let end_100__ = 'defer_100: {
match rt::sys::fs::write(&rt::path::join(&root, "one"), &bytes("1")) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "two"), &bytes("2")) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::new(), root.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("first"), Str::lit("{/}"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("second"), Str::lit("{/}")]), 0);
// `fd 10.5.2` runs stacked `-x` commands one after another for each result and buffers that
// result's output together: first-then-second for one result, then first-then-second for
// the next. Sorted lines alone would hide that interleaving.
let text: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
let raw: Vec<Str> = rt::text::split(&text, "\n");
let mut lines: Vec<Str> = Vec::new();
for i in 0..raw.len() as u64 {
if !raw[i as usize].is_empty() {
lines.push(raw[i as usize].clone());
}
}
assert_eq!(lines.len() as u64, 4);
for i in 0..2u64 {
let a: Str = lines[(i * 2) as usize].clone();
let b: Str = lines[(i * 2 + 1) as usize].clone();
assert!(a.starts_with("first ") && b.starts_with("second "));
assert!(&a[6..a.len()] == &b[7..b.len()]);
}
assert!(same(&(match filter_test_stdout_lines() { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) }), &vec![Str::lit("first one"), Str::lit("first two"), Str::lit("second one"), Str::lit("second two")]));
// A run with no word at all is refused before anything is searched.
assert!(complains(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("a"), Str::lit(";"), Str::lit("-x")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_100__
}
});
}

#[test]
fn j_4_colours_a_p_match_exactly_as_j_1_does_inside_the_root_prefix_too() {
rt::testing::check(|| {
// `apps/bfd` is a relative root whose own prefix the record prints: a match inside that prefix
// is visible in the record, so both engines must map the same span onto the same bytes.
let root: Str = Str::lit("src/tests");
{
let _layer_108 = rt::sys::SystemFs::provide();
let _layer_109 = rt::sys::SystemProcess::provide();
let _layer_110 = rt::sys::env::Test::provide();
let _layer_111 = rt::sys::stdio::Capture::provide();
let _layer_112 = rt::sys::clock::Live::provide();

let (rc1, out1, err1) = probe_run(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-p"), Str::lit("-F"), root.clone(), root.clone()])?;
let (rc4, out4, err4) = probe_run(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-p"), Str::lit("-F"), root.clone(), root.clone()])?;
assert!(rc1 == 0 && rc4 == 0 && err1 == "" && err4 == "");
assert!(!out1.is_empty());
assert_eq!(&*out1, &*out4);
assert!(out1.contains("walk.rs"));
// The same records with colour: the match lies in the root prefix the record prints, so
// it must be coloured there, and both engines must colour it identically.
let (crc1, cout1, cerr1) = probe_run(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-c"), Str::lit("always"), Str::lit("-p"), Str::lit("-F"), root.clone(), root.clone()])?;
let (crc4, cout4, cerr4) = probe_run(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-c"), Str::lit("always"), Str::lit("-p"), Str::lit("-F"), root.clone(), root.clone()])?;
assert!(crc1 == 0 && cerr1 == "" && crc4 == 0 && cerr4 == "");
assert_eq!(&*cout1, &*cout4);
assert!(cout1 != out1);
// A literal that spans the prefix and the leaf agrees byte for byte as well.
let leaf_pat: Str = Str::lit("src/tests/walk.rs");
let (grc1, gout1, _) = probe_run(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-c"), Str::lit("always"), Str::lit("-p"), Str::lit("-F"), leaf_pat.clone(), root.clone()])?;
let (grc4, gout4, _) = probe_run(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-c"), Str::lit("always"), Str::lit("-p"), Str::lit("-F"), leaf_pat.clone(), root.clone()])?;
assert!(grc1 == 0 && grc4 == 0);
assert_eq!(&*gout1, &*gout4);
assert!(!gout1.is_empty());
Ok(())
}
});
}

#[test]
fn x_and_x_hand_a_raw_non_utf_8_path_to_the_child_instead_of_refusing() {
rt::testing::check(|| {
{
let _layer_116 = rt::sys::SystemFs::provide();
let _layer_117 = rt::sys::SystemProcess::provide();
let _layer_118 = rt::sys::env::Test::provide();
let _layer_119 = rt::sys::stdio::Capture::provide();
let _layer_120 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_113 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_execraw")?
};
let end_114__ = 'defer_114: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.log"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_114 Err(e.into()) };
let raw: Bytes = mk_raw_path(&root, "", 0xff, ".log");
if raw_write_file(&raw, b"") {
{
// One child per result, then one child for the whole batch: both pass the path's own
// bytes, so echo writes two records and the raw 0xff byte survives the round trip.
assert_eq!(exec_words_clean(&vec![Str::lit("-e"), Str::lit("log"), Str::lit("-x"), Str::lit("echo"), Str::lit(";"), Str::new(), root.clone()]), 0);
let one: Bytes = tape_out();
assert_eq!(line_count_in(&one), 2);
assert_eq!(count_byte_in(&one, 0xff), 1);
assert_eq!(exec_words_clean(&vec![Str::lit("-e"), Str::lit("log"), Str::lit("-X"), Str::lit("echo"), Str::lit(";"), Str::new(), root.clone()]), 0);
let batch: Bytes = tape_out();
assert_eq!(line_count_in(&batch), 1);
assert!(holds_bytes(&batch, b"a.log"));
assert_eq!(count_byte_in(&batch, 0xff), 1);
}
let _ = raw_unlink_test(&raw);
};
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_114__
}
});
}

#[test]
fn x_runs_results_across_j_workers_instead_of_one_at_a_time() {
rt::testing::check(|| {
{
let _layer_124 = rt::sys::SystemFs::provide();
let _layer_125 = rt::sys::SystemProcess::provide();
let _layer_126 = rt::sys::clock::Live::provide();
let _layer_127 = rt::sys::env::Test::provide();
let _layer_128 = rt::sys::stdio::Capture::provide();

let root: Str = {
let _layer_121 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_parx")?
};
let end_122__ = 'defer_122: {
// 24 children of 100 ms each: 2.4 s one at a time, ~0.3 s across 8 workers.
for i in 0..24u64 {
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"f", &i, &".zz"])), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
}
cli_test_clear();
let before: i64 = rt::time::wall_ns();
assert_eq!(exec_words(&vec![Str::lit("-e"), Str::lit("zz"), Str::lit("-j"), Str::lit("8"), Str::lit("-x"), Str::lit("sh"), Str::lit("-c"), Str::lit("sleep 0.1"), Str::lit(";"), Str::new(), root.clone()]), 0);
let took_ms: i64 = (rt::time::wall_ns() - before) / 1_000_000;
assert!(took_ms < 1200);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_122__
}
});
}

#[test]
fn l_lists_details_through_ls_and_refuses_to_run_beside_x() {
rt::testing::check(|| {
{
let _layer_131 = rt::sys::SystemFs::provide();
let _layer_132 = rt::sys::SystemProcess::provide();
let _layer_133 = rt::sys::env::Test::provide();
let _layer_134 = rt::sys::stdio::Capture::provide();
let _layer_135 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_129 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_details")?
};
let end_130__ = 'defer_130: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "one.txt"), &bytes("xy")) { Ok(v) => v, Err(e) => break 'defer_130 Err(e.into()) };
assert_eq!(exec_words_clean(&vec![Str::lit("-l"), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert!(holds_bytes(&out, b"one.txt"));
assert!(holds_bytes(&out, b"-rw"));
// A command cannot share the listing, exactly as fd refuses --list-details with --exec.
assert_eq!(exec_words_clean(&vec![Str::lit("-l"), Str::lit("-x"), Str::lit("echo"), Str::lit(";"), Str::new(), root.clone()]), 2);
let err: Bytes = tape_err();
assert!(holds_bytes(&err, b"list-details"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_130__
}
});
}

#[test]
fn l_lists_a_directory_once_instead_of_expanding_it_and_survives_an_unreadable_one() {
rt::testing::check(|| {
{
let _layer_138 = rt::sys::SystemFs::provide();
let _layer_139 = rt::sys::SystemProcess::provide();
let _layer_140 = rt::sys::env::Test::provide();
let _layer_141 = rt::sys::stdio::Capture::provide();
let _layer_142 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_136 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_details_tree")?
};
let sub: Str = rt::path::join(&root.clone(), "sub");
let locked: Str = rt::path::join(&root.clone(), "locked");
let end_137__ = 'defer_137: {
match rt::sys::fs::make_dir_all(&sub.clone()) { Ok(v) => v, Err(e) => break 'defer_137 Err(e.into()) };
match rt::sys::fs::make_dir_all(&locked.clone()) { Ok(v) => v, Err(e) => break 'defer_137 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sub.clone(), "kid.txt"), &bytes("xy")) { Ok(v) => v, Err(e) => break 'defer_137 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "top.txt"), &bytes("z")) { Ok(v) => v, Err(e) => break 'defer_137 Err(e.into()) };
assert!(run_chmod_bfd("000", &locked.clone()));
cli_test_clear();
// `fd`'s -l is a batch `ls -l -h -d`: four matched entries, four rows. Without -d, `ls`
// opened sub/ and locked/, so the directory rows vanished, sub/kid.txt printed twice,
// `total N` headers leaked, and the unreadable directory made the run exit 1.
assert_eq!(exec_words(&vec![Str::lit("-l"), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 4);
assert!(!holds_bytes(&out, b"total "));
assert!(!holds_bytes(&out, b"dir:"));
assert!(holds_bytes(&out, b"kid.txt"));
assert!(holds_bytes(&out, b"locked"));
Ok(())
};
{
let _ = run_chmod_bfd("755", &locked.clone());
let _ = rt::sys::fs::remove_tree(&root.clone());
}
end_137__
}
});
}

#[test]
fn t_0_with_x_is_accepted_and_leaves_the_child_s_argv_alone_as_fd_does() {
rt::testing::check(|| {
{
let _layer_145 = rt::sys::SystemFs::provide();
let _layer_146 = rt::sys::SystemProcess::provide();
let _layer_147 = rt::sys::env::Test::provide();
let _layer_148 = rt::sys::stdio::Capture::provide();
let _layer_149 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_143 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_print0_exec")?
};
let end_144__ = 'defer_144: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "one"), &bytes("1")) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "two"), &bytes("2")) { Ok(v) => v, Err(e) => break 'defer_144 Err(e.into()) };
cli_test_clear();
// `fd 10.5.2` takes -0 beside -x and ignores it: the child still receives one plain path,
// and no NUL reaches either its argv or the forwarded output.
assert_eq!(exec_words(&vec![Str::lit("-0"), Str::lit("-x"), Str::lit("echo"), Str::lit("{/}"), Str::lit(";"), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 2);
assert_eq!(count_byte_in(&out, 0), 0);
assert!(holds_bytes(&out, b"one"));
assert!(holds_bytes(&out, b"two"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_144__
}
});
}

#[test]
fn x_hands_a_raw_leaf_to_the_child_and_traps_nothing() {
rt::testing::check(|| {
{
let _layer_153 = rt::sys::SystemFs::provide();
let _layer_154 = rt::sys::SystemProcess::provide();
let _layer_155 = rt::sys::env::Test::provide();
let _layer_156 = rt::sys::stdio::Capture::provide();
let _layer_157 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_150 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_rawleaf")?
};
let end_151__ = 'defer_151: {
let sub: Str = rt::path::join(&root.clone(), "dir");
match rt::sys::fs::make_dir_all(&sub.clone()) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sub.clone(), "ok.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_151 Err(e.into()) };
let raw: Bytes = mk_raw_path(&sub, "", 0xff, "");
if raw_write_file(&raw, b"") {
{
cli_test_clear();
// The leaf placeholder is the path's own bytes, so the child echoes 0xff as itself;
// no UTF-8 decode stands between the dirent and the child, and nothing traps.
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-x"), Str::lit("echo"), Str::lit("{/}"), Str::lit(";"), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert_eq!(line_count_in(&out), 3);
assert_eq!(count_byte_in(&out, 0xff), 1);
let err: Bytes = tape_err();
assert_eq!((&err).len() as u64, 0);
}
let _ = raw_unlink_test(&raw);
};
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_151__
}
});
}

#[test]
fn x_reports_a_command_that_cannot_start_and_the_run_exits_1() {
rt::testing::check(|| {
{
let _layer_160 = rt::sys::SystemFs::provide();
let _layer_161 = rt::sys::SystemProcess::provide();
let _layer_162 = rt::sys::env::Test::provide();
let _layer_163 = rt::sys::stdio::Capture::provide();
let _layer_164 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_158 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_spawnfail")?
};
let end_159__ = 'defer_159: {
// A plain file is no program: the path as a command cannot start, so the run says so and
// exits 1 instead of trapping or exiting 0.
match rt::sys::fs::write(&rt::path::join(&root.clone(), "plain.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_159 Err(e.into()) };
assert_eq!(exec_words_clean(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-x"), Str::lit("{}"), Str::lit(";"), Str::new(), root.clone()]), 1);
let err: Bytes = tape_err();
assert!(holds_bytes(&err, b"could not run"));
assert!(holds_bytes(&err, b"plain.txt"));
let silent: Bytes = tape_out();
assert_eq!((&silent).len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_159__
}
});
}

#[test]
fn x_x_command_words_preserve_multi_byte_utf_8_and_raw_non_utf_8_bytes_without_trapping() {
rt::testing::check(|| {
// Byte-level parse_word_bytes must never slice mid-UTF-8 or lose raw non-UTF-8 OS bytes.
let mut raw_plain: Bytes = Bytes::new();
rt::push_byte(&mut raw_plain, 0xff);
rt::push_byte(&mut raw_plain, 0xfe);
match parse_word_bytes(&raw_plain) {
Word::Plain(b) => { assert!(&b == &raw_plain); },
Word::Tokens(_) => { assert!(false); },
}
let mut raw_tpl: Bytes = Bytes::new();
rt::push_bytes(&mut raw_tpl, b"pre");
rt::push_byte(&mut raw_tpl, 0xff);
rt::push_bytes(&mut raw_tpl, b"{}post");
rt::push_byte(&mut raw_tpl, 0xfe);
match parse_word_bytes(&raw_tpl) {
Word::Plain(_) => { assert!(false); },
Word::Tokens(ts) => {
let rendered: Bytes = render(&ts, b"a.txt", &None);
let mut want: Bytes = Bytes::new();
rt::push_bytes(&mut want, b"pre");
rt::push_byte(&mut want, 0xff);
rt::push_bytes(&mut want, b"a.txtpost");
rt::push_byte(&mut want, 0xfe);
assert!(&rendered == &want);
},
}
match parse_word("café{}🔥") {
Word::Plain(_) => { assert!(false); },
Word::Tokens(ts) => {
let rendered: Bytes = render(&ts, b"a.txt", &None);
assert!(&rendered == "caféa.txt🔥".as_bytes());
},
}
{
let _layer_167 = rt::sys::SystemFs::provide();
let _layer_168 = rt::sys::SystemProcess::provide();
let _layer_169 = rt::sys::env::Test::provide();
let _layer_170 = rt::sys::stdio::Capture::provide();
let _layer_171 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_165 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_exec_raw_word")?
};
let end_166__ = 'defer_166: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_166 Err(e.into()) };
let mut raw_arg: Bytes = Bytes::new();
rt::push_byte(&mut raw_arg, 0xff);
cli_test_clear();
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b"-x"), bytes_from_slice(b"echo"), rt::clone_vec(&raw_arg), bytes_from_slice(b";"), bytes_from_slice(b""), bytes_from_slice(root.clone().as_bytes())]), 0);
let out_x: Bytes = tape_out();
assert_eq!(count_byte_in(&out_x, 0xff), 1);
cli_test_clear();
assert_eq!(exec_raw_words(&vec![bytes_from_slice(b"-X"), bytes_from_slice(b"echo"), rt::clone_vec(&raw_arg), bytes_from_slice(b";"), bytes_from_slice(b""), bytes_from_slice(root.clone().as_bytes())]), 0);
let out_xb: Bytes = tape_out();
assert_eq!(count_byte_in(&out_xb, 0xff), 1);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-x"), Str::lit("echo"), Str::lit("café"), Str::lit(";"), Str::new(), root.clone()]), 0);
let out_u8: Bytes = tape_out();
assert!(holds_bytes(&out_u8, "café".as_bytes()));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_166__
}
});
}

#[test]
fn a_template_word_is_os_bytes_so_a_placeholder_beside_a_raw_0xff_survives() {
rt::testing::check(|| {
let mut tpl: Bytes = Bytes::with_capacity(8);
rt::push_byte(&mut tpl, 0xff);
rt::push_bytes(&mut tpl, "{}".as_bytes());
let words: Vec<Bytes> = vec![tpl];
let spec_opt: Option<Exec> = Exec::parse_raw(&words, false);
assert!(matches!(spec_opt, Some(_)));
match spec_opt {
Some(spec) => {
assert_eq!(spec.words.len() as u64, 1);
match &spec.words[0] {
Word::Tokens(ts) => {
let out: Bytes = render(ts, b"a.txt", &None);
assert_eq!(count_byte_in(&out, 0xff), 1);
assert_eq!(out.len() as u64, 6);
Ok(())
},
Word::Plain(_) => { { assert!(false); }; Ok(()) },
}
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn x_and_x_carry_a_template_word_that_is_not_utf_8_to_the_child_even_with_no_match() {
rt::testing::check(|| {
{
let _layer_175 = rt::sys::SystemFs::provide();
let _layer_176 = rt::sys::SystemProcess::provide();
let _layer_177 = rt::sys::env::Test::provide();
let _layer_178 = rt::sys::stdio::Capture::provide();
let _layer_179 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_172 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_xtpl")?
};
let end_173__ = 'defer_173: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_173 Err(e.into()) };
// The command *template* is the caller's own bytes: `echo <0xff>` holds a byte no `str`
// can carry, so a parser reading it as text traps on the slice (a byte read never does).
let root_arg: Str = root.clone();
for &flag in ["-x", "-X"].iter() {
let mut words: Vec<Bytes> = Vec::with_capacity(6);
words.push(bytes_from_slice(flag.as_bytes()));
words.push(bytes_from_slice(b"echo"));
let mut tpl: Bytes = Bytes::with_capacity(1);
rt::push_byte(&mut tpl, 0xff);
words.push(tpl);
words.push(bytes_from_slice(b";"));
words.push(bytes_from_slice(b""));
words.push(bytes_from_slice(root_arg.as_bytes()));
cli_test_clear();
assert_eq!(exec_raw_words(&words), 0);
let out: Bytes = tape_out();
assert_eq!(count_byte_in(&out, 0xff), 1);
}
// A search that matches nothing still parses the command: no trap, exit 0, no output.
let mut bare: Vec<Bytes> = Vec::with_capacity(6);
bare.push(bytes_from_slice(b"-x"));
bare.push(bytes_from_slice(b"echo"));
let mut tpl2: Bytes = Bytes::with_capacity(1);
rt::push_byte(&mut tpl2, 0xff);
bare.push(tpl2);
bare.push(bytes_from_slice(b";"));
bare.push(bytes_from_slice(b"zzzz-no-such-name"));
bare.push(bytes_from_slice(root_arg.as_bytes()));
cli_test_clear();
assert_eq!(exec_raw_words(&bare), 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_173__
}
});
}

#[test]
fn serial_and_parallel_show_errors_escape_non_utf_8_unreadable_directory_bytes() {
rt::testing::check(|| {
assert_eq!(&*format_raw_path(b"dir/sub-\xff"), "dir/sub-\\xff");
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_184 = rt::sys::SystemFs::provide();
let _layer_185 = rt::sys::SystemProcess::provide();
let _layer_186 = rt::sys::env::Test::provide();
let _layer_187 = rt::sys::stdio::Capture::provide();
let _layer_188 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_180 = rt::sys::SystemEnv::provide();

fresh("bfd_raw_diag")?
};
let end_181__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_181: {
rt::Flow::Value({
let leaf: &[u8] = b"sub-\xff";
let root_fd: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_181 rt::Flow::Return(Err(e.into())) };
let end_182__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_182: {
rt::Flow::Value({
match root_fd.mkdir_at_bytes(leaf, 0) { Ok(v) => v, Err(e) => break 'defer_182 rt::Flow::Return(Err(e.into())) };
let can_bypass: bool = match root_fd.open_at_bytes(leaf, rt::os::O_RDONLY, 0) {
Ok(fd) => {
rt::os::close_quiet(fd);
true
},
Err(_) => false,
};
if can_bypass {
break 'defer_182 rt::Flow::Return(Ok(()));
}
for &jobs in ["1", "2"].iter() {
assert_eq!(exec_words_clean(&vec![Str::lit("--show-errors"), Str::lit("-j"), rt::owned(&jobs), Str::new(), root.clone()]), 0);
let err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_182 rt::Flow::Return(Err(e.into())) };
assert!(err.contains("sub-\\xff could not be read"));
assert!(!err.contains("sub-\u{fffd}"));
}
})
};
{
let _ = root_fd.unlink_at_bytes(leaf, rt::os::AT_REMOVEDIR);
rt::DirFd::close_quiet(root_fd);
}
match end_182__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_181 rt::Flow::Return(v),
}
})
};
let _ = rt::sys::fs::remove_tree(&root);
match end_181__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
assert_eq!(&*join_child_display(b"dir", b"sub-\xff"), "dir/sub-\\xff");
Ok(())
});
}

#[test]
fn stacked_x_runs_one_stage_per_result_short_circuits_a_failure_and_forwards_result_major() {
rt::testing::check(|| {
{
let _layer_192 = rt::sys::SystemFs::provide();
let _layer_193 = rt::sys::SystemProcess::provide();
let _layer_194 = rt::sys::env::Test::provide();
let _layer_195 = rt::sys::stdio::Capture::provide();
let _layer_196 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_189 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_execstage")?
};
let end_190__ = 'defer_190: {
let names: Vec<Str> = vec![Str::lit("one"), Str::lit("two"), Str::lit("three")];
for i in 0..names.len() as u64 {
match rt::sys::fs::write(&rt::text(&[&root, &"/", &names[i as usize]]), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
}
// Result-major and command order: one result's two lines print together.
cli_test_clear();
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-x"), Str::lit("echo"), Str::lit("first"), Str::lit("{/}"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("second"), Str::lit("{/}"), Str::lit(";"), Str::new(), root.clone()]), 0);
let text: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
assert!(text.contains("first one\nsecond one") && text.contains("first two\nsecond two"));
assert!(text.contains("first three\nsecond three"));
// A failed first command stops that result's later commands, but not its siblings'.
cli_test_clear();
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-x"), Str::lit("sh"), Str::lit("-c"), Str::lit("echo first-{/}; test {/} = one"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("second-{/}"), Str::lit(";"), Str::new(), root.clone()]), 1);
let cut: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
assert!(cut.contains("second-one"));
assert!(!cut.contains("second-two") && !cut.contains("second-three"));
// The second command must see the first one's side effect even with four workers: old
// flattened waves spawned both commands for a result at once and raced here.
cli_test_clear();
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-x"), Str::lit("sh"), Str::lit("-c"), Str::lit("sleep 0.2; echo hello > {}.txt"), Str::lit(";"), Str::lit("-x"), Str::lit("sh"), Str::lit("-c"), Str::lit("grep -q hello {}.txt"), Str::lit(";"), Str::new(), root.clone()]), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_190__
}
});
}

#[test]
fn fd_10_5_2_path_separator_rewrites_printed_separators_only() {
rt::testing::check(|| {
{
let _layer_199 = rt::sys::SystemFs::provide();
let _layer_200 = rt::sys::SystemProcess::provide();
let _layer_201 = rt::sys::env::Test::provide();
let _layer_202 = rt::sys::stdio::Capture::provide();
let _layer_203 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_197 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_sep")?
};
let end_198__ = 'defer_198: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "sub")) { Ok(v) => v, Err(e) => break 'defer_198 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/f.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_198 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--path-separator"), Str::lit(":"), Str::new()]);
assert_eq!(rc, 0);
assert!(holds_bytes(&out, b"sub:f.txt"));
assert!(!holds_bytes(&out, b"sub/f.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_198__
}
});
}

#[test]
fn fd_10_5_2_format_expands_and_honours_escapes() {
rt::testing::check(|| {
{
let _layer_206 = rt::sys::SystemFs::provide();
let _layer_207 = rt::sys::SystemProcess::provide();
let _layer_208 = rt::sys::env::Test::provide();
let _layer_209 = rt::sys::stdio::Capture::provide();
let _layer_210 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_204 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_format")?
};
let end_205__ = 'defer_205: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "sub")) { Ok(v) => v, Err(e) => break 'defer_205 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/file.tar.gz"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_205 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--format"), Str::lit("{/}|{//}|{.}|{/.}|{{x}}"), Str::lit("file")]);
assert_eq!(rc, 0);
assert!(holds_bytes(&out, b"file.tar.gz|sub|sub/file.tar|file.tar|{x}"));
let (_rc2, dirs, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--format"), Str::lit("X{}X"), Str::new()]);
assert!(holds_bytes(&dirs, b"XsubX"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_205__
}
});
}

#[test]
fn fd_10_5_2_batch_size_caps_the_results_one_x_child_receives() {
rt::testing::check(|| {
{
let _layer_215 = rt::sys::SystemFs::provide();
let _layer_216 = rt::sys::SystemProcess::provide();
let _layer_217 = rt::sys::env::Test::provide();
let _layer_218 = rt::sys::stdio::Capture::provide();
let _layer_219 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_211 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_batch")?
};
let end_212__ = 'defer_212: {
for &n in ["f0", "f1", "f2", "f3", "f4"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, n), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
}
let log: Str = rt::path::join(&root.clone(), "counts.log");
let script: Str = rt::text::join(&vec![Str::lit("echo $# >> "), log.clone()], "");
let (rc, _out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--batch-size"), Str::lit("2"), Str::lit("-X"), Str::lit("sh"), Str::lit("-c"), script.clone(), Str::lit("sh"), Str::lit("{}")]);
assert_eq!(rc, 0);
let counts: Str = match rt::sys::fs::read_text(&log.clone()) { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
let lines: Vec<Str> = rt::text::split(&counts.clone(), "\n");
assert_eq!(line_count_in(&bytes_from_slice(counts.clone().as_bytes())), 3);
// Children run in parallel, so the log's lines arrive in no fixed order: what the cap
// promises is three children, none over two results, together covering all five.
let mut total: u64 = 0;
for i in 0..3u64 {
let n: u64 = match rt::num::parse_u64(&lines[i as usize].clone()) { Ok(v) => v, Err(e) => break 'defer_212 Err(e.into()) };
assert!(n <= 2);
total += n;
}
assert_eq!(total, 5);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_212__
}
});
}

#[test]
fn fd_10_5_2_hyperlink_wraps_each_record_in_an_osc_8_file_link() {
rt::testing::check(|| {
{
let _layer_222 = rt::sys::SystemFs::provide();
let _layer_223 = rt::sys::SystemProcess::provide();
let _layer_224 = rt::sys::env::Test::provide();
let _layer_225 = rt::sys::stdio::Capture::provide();
let _layer_226 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_220 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_hyper")?
};
let end_221__ = 'defer_221: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_221 Err(e.into()) };
let (rc, linked, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--hyperlink=always"), Str::new()]);
assert_eq!(rc, 0);
assert!(holds_bytes(&linked, b"\x1b]8;;file://"));
assert!(holds_bytes(&linked, b"\x1b]8;;\x1b\\"));
// The bare flag is auto, and the tapes are not a terminal, so no link is drawn.
let (_rc2, plain, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--hyperlink"), Str::new()]);
assert!(!holds_bytes(&plain, b"\x1b]8;;"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_221__
}
});
}

#[test]
fn fd_10_5_2_hyperlink_drops_and_spells_a_windows_drive_with_three_slashes() {
rt::testing::check(|| {
let mut posix_link: Bytes = Bytes::new();
push_hyperlink_start_in(&mut posix_link, b"/roots", b"./", b"a.txt", false);
let mut posix_want: Bytes = Bytes::new();
rt::push_bytes(&mut posix_want, "\x1b]8;;file:///roots/a.txt\x1b\\".as_bytes());
assert!(&posix_link == &posix_want);
let mut win_link: Bytes = Bytes::new();
push_hyperlink_start_in(&mut win_link, b"C:\\roots", b"", b"a.txt", true);
let mut win_want: Bytes = Bytes::new();
rt::push_bytes(&mut win_want, "\x1b]8;;file:///C:/roots/a.txt\x1b\\".as_bytes());
assert!(&win_link == &win_want);
{
let _layer_229 = rt::sys::SystemFs::provide();
let _layer_230 = rt::sys::SystemProcess::provide();
let _layer_231 = rt::sys::env::Test::provide();
let _layer_232 = rt::sys::stdio::Capture::provide();
let _layer_233 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_227 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_hlink")?
};
let end_228__ = 'defer_228: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
let (rc, linked, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--hyperlink=always"), Str::new(), Str::lit(".")]);
assert_eq!(rc, 0);
assert!(holds_bytes(&linked, b"./a.txt"));
assert!(!holds_bytes(&linked, b"/./"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_228__
}
});
}

#[test]
fn fmttemplate_parse_and_parse_word_bytes_share_one_placeholder_parser_with_exact_parity() {
rt::testing::check(|| {
let templates: Vec<Str> = vec![Str::new(), Str::lit("plain"), Str::lit("{}"), Str::lit("{/}"), Str::lit("{//}"), Str::lit("{.}"), Str::lit("{/.}"), Str::lit("{}|{/}|{//}|{.}|{/.}"), Str::lit("{{}}"), Str::lit("{.}}"), Str::lit("{//}}"), Str::lit("{{}"), Str::lit("}}"), Str::lit("a{{b}}c"), Str::lit("{"), Str::lit("}"), Str::lit("{x}"), Str::lit("{{{}}}"), Str::lit("{/a}"), Str::lit("pre{}mid{/}post"), Str::lit("café{}🔥")];
let paths: Vec<Str> = vec![Str::lit("./sub/file.tar.gz"), Str::lit("a"), Str::lit(".hidden.rs"), Str::lit("..dots")];
for ti in 0..templates.len() as u64 {
let tpl = &templates[ti as usize];
let ft: FmtTemplate = FmtTemplate::parse(&rt::owned(&tpl));
let w: Word = parse_word(&rt::owned(&tpl));
match &w {
Word::Plain(b) => {
if b.is_empty() {
assert_eq!(ft.toks.len() as u64, 0);
} else {
assert_eq!(ft.toks.len() as u64, 1);
match &ft.toks[0] {
FmtTok::Text(tb) => { assert!(tb == b); },
_ => { assert!(false); },
}
}
},
Word::Tokens(ts) => { assert_eq!(ft.toks.len() as u64, ts.len() as u64); },
}
for pi in 0..paths.len() as u64 {
let p = &paths[pi as usize];
let mut rendered_fmt: Bytes = Bytes::new();
FmtTemplate::generate(&ft, p.as_bytes(), false, b"", &mut rendered_fmt);
let want: Str = filter_test_render(&parse_word(&rt::owned(&tpl)), &rt::owned(&p));
assert_eq!(&*rt::text::from_utf8_lossy(&rendered_fmt), &*want);
}
}
// Preserve caller-specific trailing-slash trimming on FmtTemplate.generate vs raw exec render.
let mut dir_fmt: Bytes = Bytes::new();
FmtTemplate::generate(&FmtTemplate::parse("{/}"), b"sub/dir/", false, b"", &mut dir_fmt);
assert!(&dir_fmt == b"dir");
assert_eq!(&*filter_test_render(&parse_word("{/}"), "sub/dir/"), "");
// Escaped closing brace beside raw non-UTF-8 stays Plain with exact bytes.
let mut raw_esc: Bytes = Bytes::new();
rt::push_byte(&mut raw_esc, 0xff);
rt::push_bytes(&mut raw_esc, b"{/.}}");
rt::push_byte(&mut raw_esc, 0xfe);
match parse_word_bytes(&raw_esc) {
Word::Plain(b) => {
let mut want: Bytes = Bytes::new();
rt::push_byte(&mut want, 0xff);
rt::push_bytes(&mut want, b"{/.}");
rt::push_byte(&mut want, 0xfe);
assert!(&b == &want);
Ok(())
},
Word::Tokens(_) => { { assert!(false); }; Ok(()) },
}
});
}
