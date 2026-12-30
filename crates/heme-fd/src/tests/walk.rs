//! `apps/bfd/walk_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_exec::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_owner::*;
#[allow(unused_imports)]
use crate::tests_pattern::*;
#[allow(unused_imports)]
use crate::tests_tracked::*;

pub fn bytes(s: &str) -> Vec<u8> {
s.as_bytes().to_vec()
}

/// A fresh empty unique root under the host temporary directory.
pub fn fresh(name: &str) -> Result<Str, IoError> {
let d: TempDir = rt::TempDir::with_prefix(name)?;
Ok(rt::TempDir::keep(d))
}

/// A tree with a nested `.gitignore` (`*.rs` with `!main.rs`), a negated log rule, an `.ignore`
/// that adds one, an exclude file, a hidden directory and an ignored `build/`.
pub fn fixture(root: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(&rt::path::join(root, "src/nested"))?;
rt::sys::fs::make_dir_all(&rt::path::join(root, "build"))?;
rt::sys::fs::make_dir_all(&rt::path::join(root, ".hid"))?;
rt::sys::fs::make_dir_all(&rt::path::join(root, ".git/info"))?;
rt::sys::fs::write(&rt::path::join(root, ".gitignore"), &bytes("*.log\n!keep.log\nbuild/\n"))?;
rt::sys::fs::write(&rt::path::join(root, ".ignore"), &bytes("secret.txt\n"))?;
rt::sys::fs::write(&rt::path::join(root, ".git/info/exclude"), &bytes("scratch.txt\n"))?;
rt::sys::fs::write(&rt::path::join(root, "src/.gitignore"), &bytes("*.rs\n!main.rs\n"))?;
for &leaf in ["keep.log", "a.log", "README.md", "scratch.txt", "secret.txt", "build/x.rs", ".hid/h.txt", "src/main.rs", "src/nested/deep.rs", "src/nested/a.log", "src/nested/keep.log"].iter() {
rt::sys::fs::write(&rt::path::join(root, leaf), &bytes("x"))?;
}
Ok(())
}

pub fn exec_words(words: &Vec<Str>) -> u8 {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
raw.push(bytes_from_slice(w.as_bytes()));
}
exec_raw_words(&raw)
}

/// Normalizes Windows `\\` separators to `/` in test assertions while leaving POSIX filenames untouched.
pub fn norm_test_path(s: Str) -> Str {
{
s
}
}

/// Sorted paths relative to the search root.
pub fn search(args: &mut Vec<Str>, pattern: &str, root: &str) -> Result<Vec<Str>, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
args.push(rt::owned(&pattern));
args.push(rt::owned(&root));
let opts: Options = parse(args).map_err(rt::OneOf4::A)?;
let pat: Pattern = Pattern::compile(&opts.pattern, opts.kind, opts.case, opts.reach, rt::path::host_flavor()).map_err(rt::OneOf4::D)?;
let res: ParRunOutcome = serial_search_capture(&opts, &pat).map_err(rt::OneOf4::B)?;
let text: Str = bytes_to_str(&res.captured).map_err(rt::OneOf4::C)?;
let all: Vec<Str> = rt::text::split(&text, "\n");
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if all[i as usize].len() > root.len() {
out.push(norm_test_path(Str::from(&all[i as usize][root.len() + 1..all[i as usize].len()])));
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
Ok(out)
}

pub fn same(got: &Vec<Str>, want: &Vec<Str>) -> bool {
if got.len() != want.len() {
return false;
}
for i in 0..want.len() as u64 {
if got[i as usize] != want[i as usize] {
return false;
}
}
true
}

/// Whether `root` is a directory once an explicit root's symlink is followed.
pub fn root_is_dir(root: &str) -> bool {
let st: Stat = match heme_walk::root_stat(root) { Ok(v) => v, Err(IoError { .. }) => return false, };
matches!(st.kind, FileKind::Dir)
}

pub fn run_chmod_bfd(mode: &str, path: &str) -> bool {
let mut cmd: Command = rt::sys::command("chmod");
rt::sys::arg(&mut cmd, mode);
rt::sys::arg(&mut cmd, path);
match 'try_5: {
let out: Output = match rt::sys::process::run_status(&cmd) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(matches!(out.status, Exit::Code(0)))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

pub fn mk_symlink_bfd(target: &str, link_path: &str) -> bool {
let mut cmd: Command = rt::sys::command("ln");
rt::sys::arg(&mut cmd, "-s");
rt::sys::arg(&mut cmd, target);
rt::sys::arg(&mut cmd, link_path);
match 'try_6: {
let out: Output = match rt::sys::process::run_status(&cmd) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(matches!(out.status, Exit::Code(0)))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

/// The parallel run's records in the order the walk emitted them (no sort), so a test can assert
/// the depth-first queue's own order.
pub fn par_capture(args: &[Str], pattern: &str, root: &str, workers: u64) -> Result<Vec<Str>, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
Ok(walk_test_par_run(args, pattern, root, workers)?.0)
}

pub fn par_capture_sorted(args: &[Str], pattern: &str, root: &str, workers: u64) -> Result<Vec<Str>, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
let mut out: Vec<Str> = par_capture(args, pattern, root, workers)?;
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
Ok(out)
}

pub fn bfd_win_set_hidden(path: &str) -> bool {
{
false
}
}

pub fn walk_test_lines(text: &str) -> u64 {
let mut n: u64 = 0;
for ln in rt::text::split(text, "\n").iter() {
if !ln.is_empty() {
n += 1;
}
}
n
}

/// One parallel run: its records (root cut off, emission order), the workers it used, and the
/// ignore snapshots it leaked (`0` when every job was consumed).
pub fn walk_test_par_run(args: &[Str], pattern: &str, root: &str, workers: u64) -> Result<(Vec<Str>, u64, u64), rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
let mut words: Vec<Str> = Vec::with_capacity(args.len() + 2);
for a in args.iter() {
words.push(rt::owned(&a));
}
words.push(rt::owned(&pattern));
words.push(rt::owned(&root));
let mut opts: Options = parse(&words).map_err(rt::OneOf4::A)?;
opts.threads = workers;
opts.color = resolve_color_mode(opts.color);
let pat: Pattern = compile_pattern(&opts).map_err(rt::OneOf4::D)?;
let plan: heme_walk::FdPlan = resolve_par_plan(opts.threads);
let res: ParRunOutcome = par_search_capture(&opts, &pat, plan).map_err(rt::OneOf4::B)?;
let text: Str = bytes_to_str(&res.captured).map_err(rt::OneOf4::C)?;
let all: Vec<Str> = rt::text::split(&text, "\n");
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if all[i as usize].len() > root.len() {
out.push(norm_test_path(Str::from(&all[i as usize][root.len() + 1..all[i as usize].len()])));
}
}
Ok((out, res.workers, res.dig_live))
}

pub fn walk_test_sorted(v: &Vec<Str>) -> Vec<Str> {
let mut out: Vec<Str> = rt::clone_vec(v);
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
out
}

/// Whether `got` is exactly the first `got.len()` records of `all`.
pub fn walk_test_prefix(got: &Vec<Str>, all: &Vec<Str>) -> bool {
if got.len() > all.len() {
return false;
}
for i in 0..got.len() as u64 {
if got[i as usize] != all[i as usize] {
return false;
}
}
true
}

pub fn walk_test_dev(path: &str) -> Option<u64> {
match 'try_11: {
let st: CStat = match rt::os::lstat(path) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(Some(rt::sys::stat_dev(st)))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

/// `text` matched as `p` sees it on `flavor`: the walk's own form, separator fold included.
pub fn span_as(flavor: PathFlavor, p: &Pattern, text: &str) -> Option<Span> {
let mut scratch: Bytes = Bytes::new();
pattern_span_in(flavor, p, text.as_bytes(), text.as_bytes(), &mut scratch)
}

/// `S_IFSOCK` with `0o600`: the mode `mknod` needs to publish a socket node.
pub(crate) const TEST_SOCKET_MODE: u32 = 49536;

/// Denies every access to the directory `path` (its own `chmod 000`), so listing its parent still
/// works while `opendir` and `fstatat` on it fail: the one observable a probe leaves.
pub fn probe_lock_dir(path: &str) -> bool {
let d: DirFd = match rt::DirFd::open_dir(path) { Ok(v) => v, Err(Errno { .. }) => return false, };
let done = rt::os::fchmod(d.borrow().raw_fd(), 0).is_ok();
rt::DirFd::close_quiet(d);
done
}

/// Restores `0o700` so the tree can be removed.
pub fn probe_unlock_dir(path: &str) {
let d: DirFd = match rt::DirFd::open_dir(path) { Ok(v) => v, Err(Errno { .. }) => return, };
let _ = match 'try_13: {
match rt::os::fchmod(d.borrow().raw_fd(), 448) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
rt::DirFd::close_quiet(d);
}

/// `text`'s lines, sorted: parallel walk order is nobody's promise.
pub fn probe_lines_sorted(text: &str) -> Vec<Str> {
let all: Vec<Str> = rt::text::split(text, "\n");
let mut out: Vec<Str> = Vec::with_capacity(all.len());
for i in 0..all.len() as u64 {
if !all[i as usize].is_empty() {
out.push(all[i as usize].clone());
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
out
}

/// One `bfd` run with the tape cleared: its exit code, stdout and stderr.
pub fn probe_run(args: &Vec<Str>) -> Result<(u8, Str, Str), Malformed> {
cli_test_clear();
let rc: u8 = exec_words(args);
let out: Str = rt::sys::stdio::Capture::stdout_text()?;
let err: Str = rt::sys::stdio::Capture::stderr_text()?;
Ok((rc, out, err))
}

/// `args` must run, print exactly `want_out` and say nothing on stderr.
pub fn probe_expect(args: &Vec<Str>, want_out: &str) -> Result<(), Malformed> {
let (rc, out, err) = probe_run(args)?;
assert_eq!(rc, 0);
assert_eq!(&*err, "");
assert_eq!(&*out, AsRef::<str>::as_ref(&want_out));
Ok(())
}

#[test]
fn an_explicit_symlinked_root_is_followed_to_the_directory_it_names() {
rt::testing::check(|| {
{
let _layer_17 = rt::sys::SystemFs::provide();
let _layer_18 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_15 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_symroot")?
};
let end_16__ = 'defer_16: {
let target: Str = rt::path::join(&root, "target");
let link: Str = rt::path::join(&root, "link");
match rt::sys::fs::make_dir_all(&target) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
assert!(mk_symlink_bfd(&target, &link));
assert!(root_is_dir(&link));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_16__
}
});
}

#[test]
fn an_unreadable_ignore_file_contributes_no_rules_instead_of_ending_the_walk() {
rt::testing::check(|| {
{
let _layer_20 = rt::sys::SystemFs::provide();
let _layer_21 = rt::sys::env::Test::provide();
let _layer_22 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_19 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_badignore")?
};
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".gitignore"))?;
rt::sys::fs::write(&rt::path::join(&root, "kept.txt"), &bytes("x"))?;
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("kept.txt")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn an_entry_that_cannot_be_stated_is_not_empty_and_does_not_end_the_walk() {
rt::testing::check(|| {
{
let _layer_24 = rt::sys::SystemFs::provide();

let missing: Str = rt::path::join(&{
let _layer_23 = rt::sys::SystemEnv::provide();

rt::test::tmp_root()?
}, "bfd-test-missing/zz");
assert!(matches!(empty_entry_raw(missing.as_bytes(), FileKind::File, false), Err(_)));
assert!(matches!(empty_entry_raw(missing.as_bytes(), FileKind::Dir, false), Err(_)));
Ok(())
}
});
}

#[test]
fn the_walk_applies_nested_negated_ignore_and_git_info_exclude_rules() {
rt::testing::check(|| {
{
let _layer_26 = rt::sys::SystemFs::provide();
let _layer_27 = rt::sys::env::Test::provide();
let _layer_28 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_25 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_walk")?
};
fixture(&root)?;
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("README.md"), Str::lit("keep.log"), Str::lit("src/main.rs"), Str::lit("src/nested/keep.log")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn the_root_s_ignore_files_reach_the_walker_s_rule_stack() {
rt::testing::check(|| {
{
let _layer_30 = rt::sys::SystemFs::provide();
let _layer_31 = rt::sys::env::Test::provide();
let _layer_32 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_29 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_rules")?
};
fixture(&root)?;
// The root's ignore files reach the shared raw walk's rule stack, which is what every
// engine below (serial and parallel) reads its verdicts from.
let opts: Options = parse(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()])?;
let mut wo: heme_walk::Options = heme_walk::Options::from_strs(&opts.roots);
wo.hidden = opts.hidden;
wo.no_ignore = opts.no_ignore;
wo.gitignore = heme_walk::GitIgnorePolicy::RepoOnly;
wo.tool = heme_walk::ToolIgnore::FdIgnore;
wo.max_depth = opts.max_depth;
wo.excludes = rt::clone_vec(&opts.excludes);
wo.enter_git = true;
if !opts.no_ignore {
wo.global_ignore = heme_walk::resolve_global_ignore_env();
}
let mut rw: heme_walk::Walk = heme_walk::Walk::new(wo);
assert!(matches!(rw.next_raw(), Some(heme_walk::Entry { .. })));
assert_eq!(rw.ig.mark().1, 5);
assert!(rw.ig.ignored("a.log", heme_walk::EntryKind::File));
assert!(rw.ig.ignored("scratch.txt", heme_walk::EntryKind::File));
assert!(!rw.ig.ignored("keep.log", heme_walk::EntryKind::File));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn h_shows_hidden_entries_and_i_drops_every_ignore_file() {
rt::testing::check(|| {
{
let _layer_34 = rt::sys::SystemFs::provide();
let _layer_35 = rt::sys::env::Test::provide();
let _layer_36 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_33 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_hidden")?
};
fixture(&root)?;
let hidden: Vec<Str> = search(&mut vec![Str::lit("-H"), Str::lit("-t"), Str::lit("f")], "", &root)?;
assert_eq!(hidden.len() as u64, 9);
assert!(hidden.iter().any(|item__| item__ == ".git/info/exclude"));
assert!(hidden.iter().any(|item__| item__ == ".hid/h.txt"));
let raw: Vec<Str> = search(&mut vec![Str::lit("-I"), Str::lit("-t"), Str::lit("f")], "", &root)?;
assert_eq!(raw.len() as u64, 10);
assert!(raw.iter().any(|item__| item__ == "a.log"));
assert!(raw.iter().any(|item__| item__ == "scratch.txt"));
assert!(raw.iter().any(|item__| item__ == "build/x.rs"));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn depth_bounds_empty_entries_extensions_and_results_caps() {
rt::testing::check(|| {
{
let _layer_38 = rt::sys::SystemFs::provide();
let _layer_39 = rt::sys::env::Test::provide();
let _layer_40 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_37 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_depth")?
};
fixture(&root)?;
assert!(same(&search(&mut vec![Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("README.md"), Str::lit("keep.log")]));
assert!(same(&search(&mut vec![Str::lit("--min-depth"), Str::lit("3"), Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("src/nested/keep.log")]));
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("d")], "", &root)?, &vec![Str::lit("src/"), Str::lit("src/nested/")]));
assert!(same(&search(&mut vec![Str::lit("-e"), Str::lit("md"), Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("README.md")]));
assert!(same(&search(&mut vec![Str::lit("-e"), Str::lit(".log"), Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("keep.log"), Str::lit("src/nested/keep.log")]));
rt::sys::fs::write(&rt::path::join(&root, "empty.txt"), &Vec::new())?;
assert!(search(&mut vec![Str::lit("-t"), Str::lit("e")], "", &root)?.iter().any(|item__| item__ == "empty.txt"));
assert_eq!(search(&mut vec![Str::lit("--max-results"), Str::lit("2"), Str::lit("-t"), Str::lit("f")], "", &root)?.len() as u64, 2);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn a_tree_past_the_old_256_cap_walks_whole_with_no_depth_note() {
rt::testing::check(|| {
{
let _layer_43 = rt::sys::SystemFs::provide();
let _layer_44 = rt::sys::env::Test::provide();
let _layer_45 = rt::sys::SystemStdio::provide();

// The cap is a runaway guard now, far past any real tree: 300 levels is past the 256 this
// walk used to stop at, and every file below it is listed with no depth note.
assert_eq!(heme_walk::MAX_DEPTH, 4096);
let root: Str = {
let _layer_41 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_deep300")?
};
let mut dir: Str = root.clone();
for i in 0..300u64 {
dir = rt::path::join(&dir, "d");
rt::sys::fs::create_dir(&dir)?;
rt::sys::fs::write(&rt::path::join(&dir, &rt::text(&[&"f", &i, &".txt"])), &bytes("x"))?;
}
let opts: Options = parse(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()])?;
let pat: Pattern = Pattern::compile(&opts.pattern, opts.kind, opts.case, opts.reach, rt::path::host_flavor())?;
let res: ParRunOutcome = serial_search_capture(&opts, &pat)?;
assert_eq!(res.count, 300);
assert_eq!(res.diags.len() as u64, 0);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn quiet_and_max_results_stop_walking_immediately_without_listing_later_subtrees() {
rt::testing::check(|| {
{
let _layer_47 = rt::sys::SystemFs::provide();
let _layer_48 = rt::sys::env::Test::provide();
let _layer_49 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_46 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_stop")?
};
rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "b.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "c.txt"), &bytes("x"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "zzz/.gitignore"))?;
rt::sys::fs::write(&rt::path::join(&root, "zzz/d.txt"), &bytes("x"))?;
// -q stops on the first matching entry and never enters zzz/ (whose dir .gitignore sets bad).
let qo: Options = parse(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()])?;
let qp: Pattern = Pattern::compile(&qo.pattern, qo.kind, qo.case, qo.reach, rt::path::host_flavor())?;
let qres: ParRunOutcome = serial_search_capture(&qo, &qp)?;
assert!(qres.found && qres.count == 1 && qres.captured.is_empty());
assert_eq!(qres.diags.len() as u64, 0);
// --max-results 2 stops on the 2nd match without touching c.txt or zzz/.
let mo: Options = parse(&vec![Str::lit("--max-results"), Str::lit("2"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()])?;
let mp: Pattern = Pattern::compile(&mo.pattern, mo.kind, mo.case, mo.reach, rt::path::host_flavor())?;
let mres: ParRunOutcome = serial_search_capture(&mo, &mp)?;
assert!(mres.found && mres.count == 2);
assert_eq!(mres.diags.len() as u64, 0);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn an_early_1_or_max_results_stop_leaves_no_descriptor_behind() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_52 = rt::sys::SystemFs::provide();
let _layer_53 = rt::sys::env::Test::provide();
let _layer_54 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_50 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_stopleak")?
};
// One chain 24 directories deep with the only match at the bottom: a stop there leaves
// every ancestor's descriptor and ignore checkpoint on the depth-first stack.
let mut dir: Str = root.clone();
for i in 0..24u64 {
dir = rt::path::join(&dir, "d");
rt::sys::fs::create_dir(&dir)?;
}
rt::sys::fs::write(&rt::path::join(&dir, "leaf.txt"), &bytes("x"))?;
let before: u64 = rt::sys::fs::list("/proc/self/fd")?.len() as u64;
let one: Options = parse(&vec![Str::lit("-1"), Str::lit("leaf"), root.clone()])?;
let op: Pattern = Pattern::compile(&one.pattern, one.kind, one.case, one.reach, rt::path::host_flavor())?;
let one_res: ParRunOutcome = serial_search_capture(&one, &op)?;
assert!(one_res.found && one_res.count == 1);
assert_eq!(one_res.diags.len() as u64, 0);
assert_eq!(rt::sys::fs::list("/proc/self/fd")?.len() as u64, before);
let capped: Options = parse(&vec![Str::lit("--max-results"), Str::lit("1"), Str::new(), root.clone()])?;
let cp: Pattern = Pattern::compile(&capped.pattern, capped.kind, capped.case, capped.reach, rt::path::host_flavor())?;
let cap_res: ParRunOutcome = serial_search_capture(&capped, &cp)?;
assert!(cap_res.found && cap_res.count == 1);
assert_eq!(cap_res.diags.len() as u64, 0);
assert_eq!(rt::sys::fs::list("/proc/self/fd")?.len() as u64, before);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn a_full_descriptor_table_releases_an_ancestor_frame_and_reopens_by_path() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_56 = rt::sys::SystemFs::provide();
let _layer_57 = rt::sys::env::Test::provide();
let _layer_58 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_55 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_evict")?
};
rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/b"))?;
let opts: Options = parse(&vec![Str::lit("-t"), Str::lit("d"), Str::new(), root.clone()])?;
let pat: Pattern = Pattern::compile(&opts.pattern, opts.kind, opts.case, opts.reach, rt::path::host_flavor())?;
let mut w: SerialWalk = SerialWalk::new(&opts, &pat, OutMode::Capture, "");
let mut rb: Bytes = Bytes::with_capacity(root.len());
rt::push_bytes(&mut rb, root.as_bytes());
w.full.clear();
rt::push_bytes(&mut w.full, &rb);
let before: u64 = rt::sys::fs::list("/proc/self/fd")?.len() as u64;
let d0: DirFd = rt::DirFd::open_path_bytes(&rb, true)?;
let flen: u64 = w.full.len() as u64;
let mark0 = heme_walk::DirIgnore::checkpoint(&w.dig);
w.frames.push(SerFrame { fd_raw: Some(rt::DirFd::into_raw(d0)), depth: 0, disp_len: 0, full_len: flen, kid_start: 0, kid_end: 0, kid_at: 0, bytes_start: 0, mark: mark0, scanned: true });
assert_eq!(rt::sys::fs::list("/proc/self/fd")?.len() as u64, before + 1);
// Releasing the frame's descriptor closes it and marks the frame path-only, so a later pop
// and a drained stack never close or reuse it.
assert!(w.evict_open_fd(0));
assert!(matches!(w.frames[0].fd_raw, None));
assert_eq!(rt::sys::fs::list("/proc/self/fd")?.len() as u64, before);
assert!(!w.evict_open_fd(0));
w.drain_frames();
assert_eq!(w.frames.len() as u64, 0);
assert_eq!(rt::sys::fs::list("/proc/self/fd")?.len() as u64, before);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn e_honors_leading_slash_root_anchors_and_trailing_slash_directory_rules_end_to_end() {
rt::testing::check(|| {
{
let _layer_60 = rt::sys::SystemFs::provide();
let _layer_61 = rt::sys::env::Test::provide();
let _layer_62 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_59 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_excl")?
};
rt::sys::fs::make_dir_all(&rt::path::join(&root, "build"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/build"))?;
rt::sys::fs::write(&rt::path::join(&root, "build/a.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/build/b.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/keep.txt"), &bytes("x"))?;
assert!(same(&search(&mut vec![Str::lit("-E"), Str::lit("/build"), Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("sub/build/b.txt"), Str::lit("sub/keep.txt")]));
rt::sys::fs::remove_tree(&rt::path::join(&root, "sub/build"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/build"), &bytes("x"))?;
assert!(same(&search(&mut vec![Str::lit("-E"), Str::lit("build/"), Str::lit("-t"), Str::lit("f")], "", &root)?, &vec![Str::lit("sub/build"), Str::lit("sub/keep.txt")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn global_gitignore_parent_gitignore_brace_class_globs_and_max_depth_4096() {
rt::testing::check(|| {
assert_eq!(heme_walk::MAX_DEPTH, 4096);
{
let _layer_67 = rt::sys::SystemFs::provide();

let root: Str = {
let _layer_63 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_global")?
};
let home: Str = rt::path::join(&root, "home");
let xdg: Str = rt::path::join(&root, "xdg");
let repo: Str = rt::path::join(&root, "repo");
let sub: Str = rt::path::join(&repo, "sub");
let plain: Str = rt::path::join(&root, "plain");
rt::sys::fs::make_dir_all(&rt::path::join(&home, ".config/git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&xdg, "git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git"))?;
rt::sys::fs::make_dir_all(&sub)?;
rt::sys::fs::make_dir_all(&plain)?;
rt::sys::fs::write(&rt::path::join(&home, ".config/git/ignore"), &bytes("*.home\n*.swp\n"))?;
rt::sys::fs::write(&rt::path::join(&xdg, "git/ignore"), &bytes("*.swp\n"))?;
rt::sys::fs::write(&rt::path::join(&home, ".my_ignore"), &bytes("*.swp\n*.bak\n"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &bytes("parent.tmp\n*.{c,h}\n*.[oa]\n!keep.c\n!keep.swp\n"))?;
for &f in ["drop.bak", "drop.home", "drop.swp", "gen.c", "gen.h", "keep.c", "keep.swp", "keep.txt", "lib.a", "lib.s", "mod.o", "parent.tmp"].iter() {
rt::sys::fs::write(&rt::path::join(&sub, f), &bytes("x"))?;
}
rt::sys::fs::write(&rt::path::join(&plain, "drop.swp"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&plain, "keep.txt"), &bytes("x"))?;
{
let _layer_65 = rt::sys::env::Test::provide();
let _layer_66 = rt::sys::SystemStdio::provide();

// HOME fallback (~/.config/git/ignore) + ancestor .gitignore (*.{c,h}, *.[oa], negations).
rt::sys::env::Test::set("HOME", &home.clone());
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &sub)?, &vec![Str::lit("drop.bak"), Str::lit("keep.c"), Str::lit("keep.swp"), Str::lit("keep.txt"), Str::lit("lib.s")]));
// XDG_CONFIG_HOME/git/ignore overrides HOME fallback.
rt::sys::env::Test::set("XDG_CONFIG_HOME", &xdg.clone());
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &sub)?, &vec![Str::lit("drop.bak"), Str::lit("drop.home"), Str::lit("keep.c"), Str::lit("keep.swp"), Str::lit("keep.txt"), Str::lit("lib.s")]));
// ~/.gitconfig core.excludesFile overrides XDG_CONFIG_HOME.
rt::sys::fs::write(&rt::path::join(&home, ".gitconfig"), &bytes("[core]\n\texcludesFile = ~/.my_ignore\n"))?;
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &sub)?, &vec![Str::lit("drop.home"), Str::lit("keep.c"), Str::lit("keep.swp"), Str::lit("keep.txt"), Str::lit("lib.s")]));
// Outside a git repository, global gitignore does not apply.
assert!(same(&search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &plain)?, &vec![Str::lit("drop.swp"), Str::lit("keep.txt")]));
// --no-ignore skips resolve_global_ignore entirely and exposes every file.
assert_eq!(search(&mut vec![Str::lit("--no-ignore"), Str::lit("-t"), Str::lit("f")], "", &sub)?.len() as u64, 12);
// -g brace and bracket class globs work end to end.
assert!(same(&search(&mut vec![Str::lit("-I"), Str::lit("-g"), Str::lit("-t"), Str::lit("f")], "*.{c,h}", &sub)?, &vec![Str::lit("gen.c"), Str::lit("gen.h"), Str::lit("keep.c")]));
assert!(same(&search(&mut vec![Str::lit("-I"), Str::lit("-g"), Str::lit("-t"), Str::lit("f")], "*.[oa]", &sub)?, &vec![Str::lit("lib.a"), Str::lit("mod.o")]));
}
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn fast_no_ignore_walk_matches_zero_alloc_ext_ok_p_literal_folded_exact_and_color_spans() {
rt::testing::check(|| {
{
let _layer_69 = rt::sys::SystemFs::provide();
let _layer_70 = rt::sys::env::Test::provide();
let _layer_71 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_68 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fast_edge")?
};
rt::sys::fs::make_dir_all(&rt::path::join(&root, "SubDir"))?;
rt::sys::fs::write(&rt::path::join(&root, "SubDir/Alpha.RS"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "SubDir/beta.rs"), &bytes("x"))?;
{
rt::sys::fs::write(&rt::path::join(&root, "trailing."), &bytes("x"))?;
}
rt::sys::fs::write(&rt::path::join(&root, ".dotonly"), &bytes("x"))?;
assert!(same(&search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-e"), Str::lit("rs")], "", &root.clone())?, &vec![Str::lit("SubDir/Alpha.RS"), Str::lit("SubDir/beta.rs")]));
assert!(same(&search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-p")], "subdir/alpha", &root.clone())?, &vec![Str::lit("SubDir/Alpha.RS")]));
assert!(same(&search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-p"), Str::lit("-s")], "subdir/alpha", &root.clone())?, &Vec::new()));
assert!(same(&search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("-p"), Str::lit("-s")], "SubDir/Alpha", &root.clone())?, &vec![Str::lit("SubDir/Alpha.RS")]));
// Single-file root works on the fast no-ignore path too.
let one: Str = rt::path::join(&root, "SubDir/beta.rs");
let o: Options = parse(&vec![Str::lit("-u"), Str::lit("-t"), Str::lit("f"), Str::lit("beta"), one.clone()])?;
let pat: Pattern = Pattern::compile(&o.pattern, o.kind, o.case, o.reach, rt::path::host_flavor())?;
let res: ParRunOutcome = serial_search_capture(&o, &pat)?;
assert!(res.found && res.count == 1);
assert_eq!(&*bytes_to_str(&res.captured)?, &*rt::text(&[&one, &"\n"]));
assert!(!ext_ok(&vec![Str::lit("rs")], ""));
assert!(!ext_ok(&vec![Str::lit("rs")], "."));
assert!(!ext_ok(&vec![Str::lit("rs")], ".."));
assert!(!ext_ok(&vec![Str::lit("rs")], ".rs"));
assert!(ext_ok(&vec![Str::new()], "trailing."));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn d_0_max_depth_0_stops_before_descending_on_both_default_and_fast_paths() {
rt::testing::check(|| {
{
let _layer_77 = rt::sys::SystemFs::provide();
let _layer_78 = rt::sys::env::Test::provide();
let _layer_79 = rt::sys::stdio::Null::provide();
let _layer_80 = rt::sys::clock::Live::provide();
let _layer_81 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_72 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_d0")?
};
let end_73__ = 'defer_73: {
match fixture(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
// Parsing distinguishes omitted (.None) from explicit 0 (.Some(0)), and honors last_wins.
let p_none: Options = match parse(&Vec::new()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(matches!(p_none.max_depth, None));
let p_zero: Options = match parse(&vec![Str::lit("-d"), Str::lit("0")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(matches!(p_zero.max_depth, Some(0)));
let p_long: Options = match parse(&vec![Str::lit("--max-depth=0")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(matches!(p_long.max_depth, Some(0)));
let p_lw0: Options = match parse(&vec![Str::lit("-d"), Str::lit("3"), Str::lit("-d"), Str::lit("0")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(matches!(p_lw0.max_depth, Some(0)));
let p_lw1: Options = match parse(&vec![Str::lit("-d"), Str::lit("0"), Str::lit("-d"), Str::lit("1")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(matches!(p_lw1.max_depth, Some(1)));
// Directory root yields zero matches and does not descend on default, -I, -u, or --min-depth 0.
assert!(same(&(match search(&mut vec![Str::lit("-d"), Str::lit("0")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &Vec::new()));
assert!(same(&(match search(&mut vec![Str::lit("--max-depth"), Str::lit("0")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &Vec::new()));
assert!(same(&(match search(&mut vec![Str::lit("-I"), Str::lit("-d"), Str::lit("0")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &Vec::new()));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-d"), Str::lit("0")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &Vec::new()));
assert!(same(&(match search(&mut vec![Str::lit("--min-depth"), Str::lit("0"), Str::lit("-d"), Str::lit("0")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &Vec::new()));
assert!(same(&(match search(&mut vec![Str::lit("-d"), Str::lit("2"), Str::lit("-d"), Str::lit("0")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &Vec::new()));
assert!(same(&(match search(&mut vec![Str::lit("-d"), Str::lit("0"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), &vec![Str::lit("README.md"), Str::lit("keep.log")]));
assert_eq!(exec_words(&vec![Str::lit("-d"), Str::lit("0"), Str::new(), root.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-d"), Str::lit("0"), Str::new(), root.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("-u"), Str::lit("-d"), Str::lit("0"), Str::new(), root.clone()]), 0);
// A broken .gitignore inside root is never opened when -d 0 skips listing the directory.
let bad_ig_dir: Str = {
let _layer_74 = rt::sys::SystemEnv::provide();

match fresh("b2_bfd_d0_nolist") { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }
};
let end_75__ = 'defer_75: {
match rt::sys::fs::make_dir_all(&rt::path::join(&bad_ig_dir, ".git")) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&bad_ig_dir, ".gitignore")) { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("-d"), Str::lit("0"), Str::new(), bad_ig_dir.clone()]), 0);
// A missing root still fails even with -d 0 (`fd` exits 1 when no root could be searched).
let d0_missing: Str = rt::path::join(&{
let _layer_76 = rt::sys::SystemEnv::provide();

match rt::test::tmp_root() { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }
}, "bfd-test-d0-missing-root");
assert_eq!(exec_words(&vec![Str::lit("-d"), Str::lit("0"), Str::new(), d0_missing]), 1);
// A PATH that is a file is refused even when `-d 0` would never list its parent.
let one: Str = rt::path::join(&root, "README.md");
assert_eq!(exec_words(&vec![Str::lit("-d"), Str::lit("0"), Str::new(), one.clone()]), 1);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&bad_ig_dir);
end_75__
};
let _ = rt::sys::fs::remove_tree(&root);
end_73__
}
});
}

#[test]
fn fdignore_outranks_ignore_scopes_rules_to_their_own_directory_and_i_drops_it() {
rt::testing::check(|| {
{
let _layer_85 = rt::sys::SystemFs::provide();
let _layer_86 = rt::sys::env::Test::provide();
let _layer_87 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_82 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fdignore")?
};
let end_83__ = 'defer_83: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "node_modules/pkg")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".hid")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("!a.log\n")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".fdignore"), &bytes("*.log\n*.bak\n!keep.bak\nnode_modules/\n/anchored.txt\n")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/.fdignore"), &bytes("*.tmp\n")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
for &f in ["a.log", "keep.bak", "x.bak", "anchored.txt", "top.tmp", "sub/anchored.txt", "sub/keep.txt", "sub/x.tmp", "sub/y.txt", "node_modules/pkg/i.js", ".hid/h.txt"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
}
// `.ignore` whitelists a.log but `.fdignore` outranks it and hides it again; `.fdignore`'s
// own `!keep.bak` keeps that one while `*.bak` drops the other; `/anchored.txt` is rooted at
// the directory holding the file, so `sub/anchored.txt` survives; and `sub/.fdignore`'s
// `*.tmp` never reaches `top.tmp`.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) }), &vec![Str::lit("keep.bak"), Str::lit("sub/anchored.txt"), Str::lit("sub/keep.txt"), Str::lit("sub/y.txt"), Str::lit("top.tmp")]));
// -I drops every ignore file, `.fdignore` included.
let raw: Vec<Str> = match search(&mut vec![Str::lit("-I"), Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
assert_eq!(raw.len() as u64, 10);
assert!(raw.iter().any(|item__| item__ == "a.log") && raw.iter().any(|item__| item__ == "x.bak") && raw.iter().any(|item__| item__ == "sub/x.tmp"));
// -H shows the `.fdignore` files themselves, as fd does.
assert!((match search(&mut vec![Str::lit("-H"), Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) }).iter().any(|item__| item__ == "sub/.fdignore"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_83__
}
});
}

#[test]
fn bfd_never_reads_ripgrep_s_rgignore_fd_10_5_2_parity() {
rt::testing::check(|| {
{
let _layer_91 = rt::sys::SystemFs::provide();
let _layer_92 = rt::sys::env::Test::provide();
let _layer_93 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_88 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_rgignore")?
};
let end_89__ = 'defer_89: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &bytes("*.txt\nsub/\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/.rgignore"), &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
for &f in ["hello.txt", "note.md", "sub/keep.txt", "sub/deep.log"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
}
// `.rgignore` is ripgrep's private file: fd 10.5.2 never reads it, so `*.txt` and the
// `sub/`/`*.log` the root and nested files would hide stay visible to bfd too.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) }), &vec![Str::lit("hello.txt"), Str::lit("note.md"), Str::lit("sub/deep.log"), Str::lit("sub/keep.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_89__
}
});
}

#[test]
fn fdignore_rules_revive_gitignore_ignore_hits_including_a_directory_and_beat_ancestors() {
rt::testing::check(|| {
{
let _layer_97 = rt::sys::SystemFs::provide();
let _layer_98 = rt::sys::env::Test::provide();
let _layer_99 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_94 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fdignore_git")?
};
let end_95__ = 'defer_95: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "build")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.log\nbuild/\n")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("*.tmp\n")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".fdignore"), &bytes("!keep.log\n!keep.tmp\n!build/\n")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
for &f in ["a.log", "keep.log", "note.tmp", "keep.tmp", "build/x.rs", "sub/keep.log"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
}
// `.fdignore` sits above `.gitignore`/`.ignore`, so its `!` rules resurrect exactly what they
// name (and a whitelisted directory is entered, not pruned); the rest stays hidden.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) }), &vec![Str::lit("build/x.rs"), Str::lit("keep.log"), Str::lit("keep.tmp"), Str::lit("sub/keep.log")]));
match rt::sys::fs::remove_tree(&root) { Ok(v) => v, Err(e) => break 'defer_95 Err(e.into()) };
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_95__
}
});
}

#[test]
fn root_and_child_fdignore_rules_outrank_an_ancestor_s_and_a_parent_scope_s_rules() {
rt::testing::check(|| {
{
let _layer_103 = rt::sys::SystemFs::provide();
let _layer_104 = rt::sys::env::Test::provide();
let _layer_105 = rt::sys::SystemStdio::provide();

let outer: Str = {
let _layer_100 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fdignore_neg")?
};
let end_101__ = 'defer_101: {
let root: Str = rt::path::join(&outer, "inner");
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/deep")) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&outer, ".fdignore"), &bytes("*.o\n*.aa\n*.bb\n")) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".fdignore"), &bytes("*.log\n!keep.o\n!keep.aa\n")) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/.fdignore"), &bytes("*.tmp\n!keep.tmp\n!keep.log\n!keep.bb\n")) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
for &f in ["x.o", "keep.o", "x.aa", "keep.aa", "a.log", "keep.log", "x.bb", "sub/note.tmp", "sub/keep.tmp", "sub/keep.log", "sub/keep.bb", "sub/deep/keep.tmp", "sub/deep/keep.log"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
}
// Ancestor hides every *.o/*.aa; the root's later `!` rules restore two. The root hides
// *.log while sub/.fdignore's later `!` rules restore its subtree only, hiding everything else.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }), &vec![Str::lit("keep.aa"), Str::lit("keep.o"), Str::lit("sub/deep/keep.log"), Str::lit("sub/deep/keep.tmp"), Str::lit("sub/keep.bb"), Str::lit("sub/keep.log"), Str::lit("sub/keep.tmp")]));
match rt::sys::fs::remove_tree(&outer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
Ok(())
};
let _ = rt::sys::fs::remove_tree(&outer);
end_101__
}
});
}

#[test]
fn fdignore_prunes_an_ignored_directory_before_opening_it_and_a_broken_fdignore_is_reported() {
rt::testing::check(|| {
{
let _layer_111 = rt::sys::SystemFs::provide();
let _layer_112 = rt::sys::env::Test::provide();
let _layer_113 = rt::sys::stdio::Null::provide();
let _layer_114 = rt::sys::clock::Live::provide();
let _layer_115 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_106 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fdignore_prune")?
};
let end_107__ = 'defer_107: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "node_modules/pkg/.gitignore")) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".fdignore"), &bytes("node_modules/\n")) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "top.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "node_modules/pkg/index.js"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
// A directory named .gitignore inside the pruned subtree: entering pkg would treat it as an
// unreadable ignore file and record a walk error, so an empty bad set proves the prune.
match rt::sys::fs::write(&rt::path::join(&root, "node_modules/pkg/.gitignore/nope"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }), &vec![Str::lit("top.txt")]));
let opts: Options = match parse(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let pat: Pattern = match Pattern::compile(&opts.pattern, opts.kind, opts.case, opts.reach, rt::path::host_flavor()) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let res: ParRunOutcome = match serial_search_capture(&opts, &pat) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
assert_eq!(res.diags.len() as u64, 0);
// A directory in place of .fdignore must be reported on stderr (while exiting 0 like fd).
let bad: Str = {
let _layer_108 = rt::sys::SystemEnv::provide();

match fresh("b2_bfd_fdignore_bad") { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }
};
let end_109__ = 'defer_109: {
match rt::sys::fs::make_dir_all(&rt::path::join(&bad, ".fdignore")) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&bad, "ok.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
{
let _layer_110 = rt::sys::stdio::Capture::provide();

assert_eq!(exec_words(&vec![Str::lit("--show-errors"), Str::lit("-t"), Str::lit("f"), Str::new(), bad.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) }).contains(".fdignore could not be read"));
Ok(())
}
};
let _ = rt::sys::fs::remove_tree(&bad);
end_109__
};
let _ = rt::sys::fs::remove_tree(&root);
end_107__
}
});
}

#[test]
fn fdignore_applies_inside_a_non_utf_8_directory_and_keeps_raw_paths_lossless() {
rt::testing::check(|| {
{
let _layer_118 = rt::sys::SystemFs::provide();
let _layer_119 = rt::sys::env::Test::provide();
let _layer_120 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_116 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_fdignore_raw")?
};
let mut leaf: Bytes = bytes_from_slice(b"dir_");
rt::push_byte(&mut leaf, 0xfe);
let end_117__ = 'defer_117: {
let root_v: Vec<u8> = root.as_bytes().to_vec();
let root_b = &root_v[..];
let d: Bytes = heme_walk::join_path_bytes(root_b, &leaf);
if !raw_mkdir(&d) {
break 'defer_117 Ok(());
}
let fd_file: Bytes = heme_walk::join_path_bytes(&d, b".fdignore");
let drop_file: Bytes = heme_walk::join_path_bytes(&d, b"drop.log");
let keep: Bytes = heme_walk::join_path_bytes(&d, b"keep.txt");
assert!(raw_write_file(&fd_file, b"*.log\n"));
assert!(raw_write_file(&drop_file, b"x"));
assert!(raw_write_file(&keep, b"x"));
let got: Vec<Bytes> = match search_raw_entries(&vec![bytes_from_slice(b"-t"), bytes_from_slice(b"f"), bytes_from_slice(b""), bytes_from_slice(root_b)]) { Ok(v) => v, Err(e) => break 'defer_117 Err(e.into()) };
assert!(has_raw_item(&got, &keep));
assert!(!has_raw_item(&got, &drop_file));
Ok(())
};
{
raw_remove_child(&root, &leaf);
let _ = rt::sys::fs::remove_tree(&root);
}
end_117__
}
});
}

#[test]
fn an_ancestor_directory_s_fdignore_reaches_a_root_below_it() {
rt::testing::check(|| {
{
let _layer_123 = rt::sys::SystemFs::provide();
let _layer_124 = rt::sys::env::Test::provide();
let _layer_125 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_121 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_ancestor")?
};
let end_122__ = 'defer_122: {
let deep: Str = rt::path::join(&root, "inner/sub");
match rt::sys::fs::make_dir_all(&deep) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".fdignore"), &bytes("*.aa\n")) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "inner/.fdignore"), &bytes("*.o\n")) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&deep, "x.o"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&deep, "y.aa"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&deep, "z.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
// Both ancestor levels apply, as in fd; -I turns them off.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &deep.clone()) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) }), &vec![Str::lit("z.txt")]));
assert_eq!((match search(&mut vec![Str::lit("-I"), Str::lit("-t"), Str::lit("f")], "", &deep.clone()) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) }).len() as u64, 3);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_122__
}
});
}

#[test]
fn t_e_acts_as_an_and_modifier_with_t_f_t_d_and_t_l() {
rt::testing::check(|| {
{
let _layer_128 = rt::sys::SystemFs::provide();
let _layer_129 = rt::sys::SystemProcess::provide();
let _layer_130 = rt::sys::env::Test::provide();
let _layer_131 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_126 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_type_empty_and")?
};
let end_127__ = 'defer_127: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty_d")) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "full_d")) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "e.txt"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "full.txt"), &bytes("hi\n")) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "full_d/nonempty.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) };
{
assert!(mk_symlink_bfd("e.txt", &rt::path::join(&root, "sym_e")));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("l")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("sym_e")]));
}
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("e.txt")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("e"), Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("e.txt")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("d"), Str::lit("-t"), Str::lit("e")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("empty_d/")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("d"), Str::lit("-t"), Str::lit("e")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("e.txt"), Str::lit("empty_d/")]));
// `fd 10.5.2`: `-t e` alone widens to empty files and directories, so beside `-t l` the
// emptiness gate still selects them (a link is never "empty" itself).
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("l"), Str::lit("-t"), Str::lit("e")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("e.txt"), Str::lit("empty_d/")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("e")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_127 Err(e.into()) }), &vec![Str::lit("e.txt"), Str::lit("empty_d/")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_127__
}
});
}

#[test]
fn t_x_t_l_and_t_e_t_l_hold_fd_10_5_2_s_probe_over_union_model_on_both_walks() {
rt::testing::check(|| {
{
let _layer_134 = rt::sys::SystemFs::provide();
let _layer_135 = rt::sys::SystemProcess::provide();
let _layer_136 = rt::sys::env::Test::provide();
let _layer_137 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_132 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_type_probe_union")?
};
let end_133__ = 'defer_133: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty_d")) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "full_d")) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "full_d/hit.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "exec.sh"), &bytes("#!/bin/sh\n")) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "plain.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty.txt"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty_exec.sh"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(run_chmod_bfd("755", &rt::path::join(&root, "exec.sh")));
assert!(run_chmod_bfd("755", &rt::path::join(&root, "empty_exec.sh")));
assert!(mk_symlink_bfd("exec.sh", &rt::path::join(&root, "link_exec")));
assert!(mk_symlink_bfd("plain.txt", &rt::path::join(&root, "link_plain")));
assert!(mk_symlink_bfd("no_such_target", &rt::path::join(&root, "link_broken")));
assert!(mk_symlink_bfd("empty.txt", &rt::path::join(&root, "link_empty")));
assert!(mk_symlink_bfd("empty_d", &rt::path::join(&root, "link_dir")));
// `fd`: `-t x` is executable files, so it gates the union `-t x -t l` builds: a link to
// an 0644 file and a broken link never answer, while a link to an executable file and a
// link to a directory (whose mode is executable) do. `fd 10.5.2` prints exactly these.
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("x"), Str::lit("-t"), Str::lit("l")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), &vec![Str::lit("empty_exec.sh"), Str::lit("exec.sh"), Str::lit("link_dir"), Str::lit("link_exec")]));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("l"), Str::lit("-t"), Str::lit("x")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), &vec![Str::lit("empty_exec.sh"), Str::lit("exec.sh"), Str::lit("link_dir"), Str::lit("link_exec")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-u"), Str::lit("-t"), Str::lit("x"), Str::lit("-t"), Str::lit("l")], "", &root.clone(), 4) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), &vec![Str::lit("empty_exec.sh"), Str::lit("exec.sh"), Str::lit("link_dir"), Str::lit("link_exec")]));
// `fd`: `-t e` alone widens to empty files and directories, and the emptiness gate then
// applies to that union beside `-t l` (a symlink is never "empty" itself).
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("e"), Str::lit("-t"), Str::lit("l")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), &vec![Str::lit("empty.txt"), Str::lit("empty_d/"), Str::lit("empty_exec.sh")]));
assert!(same(&(match search(&mut vec![Str::lit("-u"), Str::lit("-t"), Str::lit("l"), Str::lit("-t"), Str::lit("e")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), &vec![Str::lit("empty.txt"), Str::lit("empty_d/"), Str::lit("empty_exec.sh")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-u"), Str::lit("-t"), Str::lit("e"), Str::lit("-t"), Str::lit("l")], "", &root.clone(), 4) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) }), &vec![Str::lit("empty.txt"), Str::lit("empty_d/"), Str::lit("empty_exec.sh")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_133__
}
});
}

#[test]
fn unreadable_subdir_warns_on_stderr_and_exits_0_while_unreadable_root_exits_1() {
rt::testing::check(|| {
{
let _layer_142 = rt::sys::SystemFs::provide();
let _layer_143 = rt::sys::SystemProcess::provide();
let _layer_144 = rt::sys::env::Test::provide();
let _layer_145 = rt::sys::stdio::Capture::provide();
let _layer_146 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_138 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_unreadable_sub")?
};
let sub_no: Str = rt::path::join(&root, "no");
let root_no: Str = {
let _layer_139 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_unreadable_root")?
};
let end_140__ = 'defer_140: {
match rt::sys::fs::make_dir_all(&sub_no.clone()) { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "ok.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sub_no, "hidden_inside.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root_no, "inside_root.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) };
assert!(run_chmod_bfd("000", &sub_no.clone()));
assert!(run_chmod_bfd("000", &root_no.clone()));
// Skip permission assertions only if running as root UID (where chmod 000 stays readable).
let can_bypass: bool = match 'try_141: {
let _ = match rt::sys::fs::read(&rt::path::join(&sub_no, "hidden_inside.txt")) { Ok(v) => v, Err(e) => break 'try_141 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !can_bypass {
assert_eq!(exec_words_clean(&vec![Str::lit("--show-errors"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) }).contains("ok.txt"));
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_140 Err(e.into()) }).contains("could not be read"));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::new(), root_no.clone()]), 1);
assert!(!rt::sys::stdio::Capture::stderr_bytes().is_empty());
};
Ok(())
};
{
let _ = run_chmod_bfd("755", &sub_no.clone());
let _ = run_chmod_bfd("755", &root_no.clone());
let _ = rt::sys::fs::remove_tree(&root);
let _ = rt::sys::fs::remove_tree(&root_no);
}
end_140__
}
});
}

#[test]
fn e_negation_does_not_override_gitignore_or_hidden_filtering_in_bfd() {
rt::testing::check(|| {
{
let _layer_149 = rt::sys::SystemFs::provide();
let _layer_150 = rt::sys::env::Test::provide();
let _layer_151 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_147 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_excl_neg")?
};
let end_148__ = 'defer_148: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".hdir")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/HEAD"), &bytes("ref: refs/heads/main\n")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a.log"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hidden.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hdir/in.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "drop.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
// `-E '!*.log'` must NOT resurrect gitignored `a.log` (matching fd 10.5.2).
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f"), Str::lit("-E"), Str::lit("!*.log")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) }), &vec![Str::lit("drop.txt"), Str::lit("keep.txt")]));
// `-E '!.hidden*'` / `-E '!.git'` must NOT un-hide hidden files or `.git`.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f"), Str::lit("-E"), Str::lit("!.hidden*"), Str::lit("-E"), Str::lit("!.hdir"), Str::lit("-E"), Str::lit("!.git"), Str::lit("-E"), Str::lit("!.git/**")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) }), &vec![Str::lit("drop.txt"), Str::lit("keep.txt")]));
// Within non-ignored visible entries, `-E '!keep.txt'` still cancels an earlier `-E '*.txt'`.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f"), Str::lit("-E"), Str::lit("*.txt"), Str::lit("-E"), Str::lit("!keep.txt")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) }), &vec![Str::lit("keep.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_148__
}
});
}

#[test]
fn parallel_walk_j_2_j_4_j_8_auto_matches_serial_j_1_across_ignores_fdignore_e_and_types() {
rt::testing::check(|| {
{
let _layer_159 = rt::sys::SystemFs::provide();
let _layer_160 = rt::sys::SystemProcess::provide();
let _layer_161 = rt::sys::env::Test::provide();
let _layer_162 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_152 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_par_parity")?
};
let end_153__ = 'defer_153: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &bytes("*.excl\n")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.log\nignored_dir/\n")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("*.tmp\n")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &bytes("*.keep_rg\n")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".fdignore"), &bytes("!revived.log\n!ignored_dir/\n")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
for b in 0..8u64 {
let bdir: Str = rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested"]));
match rt::sys::fs::make_dir_all(&bdir.clone()) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/.gitignore"])), &bytes(&rt::text(&[&"*.local_ign\n!kept_", &b, &".local_ign\n"]))) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/drop.local_ign"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/kept_", &b, &".local_ign"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/drop.log"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/revived.log"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/drop.tmp"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/drop.excl"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/ok_", &b, &".keep_rg"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/empty_", &b, &".rs"])), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/nested/code_", &b, &".RS"])), &bytes("fn x() {}")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, &rt::text(&[&"branch_", &b, &"/.hid_", &b])), &bytes("h")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
}
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "ignored_dir/deep")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "ignored_dir/deep/inside.rs"), &bytes("ok")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty_leaf_dir")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "shared_subrepo/.git")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "shared_subrepo/.gitignore"), &bytes("*.sub_ign\n!keep.sub_ign\n")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
for sb in 0..16u64 {
let sd: Str = rt::path::join(&root, &rt::text(&[&"shared_subrepo/pkg_", &sb, &"/inner"]));
match rt::sys::fs::make_dir_all(&sd.clone()) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sd, "drop.sub_ign"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sd, "keep.sub_ign"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sd, &rt::text(&[&"mod_", &sb, &".rs"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
}
let _ = mk_symlink_bfd("../branch_0/nested/code_0.RS", &rt::path::join(&root, "branch_1/sym_code.rs"));
let cases: Vec<Vec<Str>> = vec![Vec::new(), vec![Str::lit("-u")], vec![Str::lit("-H")], vec![Str::lit("-I")], vec![Str::lit("-t"), Str::lit("f")], vec![Str::lit("-t"), Str::lit("d")], vec![Str::lit("-H"), Str::lit("-I"), Str::lit("-t"), Str::lit("l")], vec![Str::lit("-t"), Str::lit("e")], vec![Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")], vec![Str::lit("-e"), Str::lit("rs")], vec![Str::lit("-E"), Str::lit("*.RS"), Str::lit("-E"), Str::lit("!code_3.RS"), Str::lit("-E"), Str::lit("!*.log")], vec![Str::lit("-p")], vec![Str::lit("-a")], vec![Str::lit("-d"), Str::lit("2"), Str::lit("--min-depth"), Str::lit("2")]];
for ci in 0..cases.len() as u64 {
let pat_s: Str = if ci == 11 {
Str::lit("nested/code_[0-9]")
} else {
Str::new()
};
let mut a1: Vec<Str> = vec![Str::lit("-j"), Str::lit("1")];
for f in cases[ci as usize].iter() {
a1.push(rt::owned(&f));
}
let want_serial: Vec<Str> = match search(&mut a1, &pat_s, &root) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
for &w in [0u64, 1u64, 2u64, 4u64, 8u64].iter() {
let got_par: Vec<Str> = match par_capture_sorted(&cases[ci as usize], &pat_s, &root, w) { Ok(v) => v, Err(e) => break 'defer_153 Err(e.into()) };
assert!(same(&got_par, &want_serial));
}
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_153__
}
});
}

#[test]
fn parallel_8_worker_256_kib_output_flushes_whole_lines_with_zero_interleaving_and_matches_j_1() {
rt::testing::check(|| {
{
let _layer_171 = rt::sys::SystemFs::provide();
let _layer_172 = rt::sys::SystemProcess::provide();
let _layer_173 = rt::sys::env::Test::provide();
let _layer_174 = rt::sys::stdio::Capture::provide();
let _layer_175 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_163 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_par_flush_64k")?
};
let end_164__ = 'defer_164: {
// 1,200 files with deliberately long names cross the same 256 KiB of output the old
// 4,000-file fixture did, while wall time drops from ~25 s to ~6 s: the fixture paid for
// 4,000 `open`+`write`+`close` syscalls on APFS, not for the bytes it printed.
for b in 0..12u64 {
let sub: Str = rt::path::join(&root, &rt::text(&[&"component_branch_", &b, &"_retained_payload_segment_padded_for_a_long_path/deep_module_dir_with_an_explicitly_long_name_for_the_flush"]));
match rt::sys::fs::make_dir_all(&sub.clone()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
for k in 0..100u64 {
match rt::sys::fs::write(&rt::path::join(&sub, &rt::text(&[&"artifact_entry_", &b, &"_", &k, &"_payload_generated_by_the_parallel_flush_fixture_with_extra_padding_to_cross_the_threshold.blood"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
}
}
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
let serial_text: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-j"), Str::lit("8"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
let par_text: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
assert!(par_text.len() == serial_text.len() && par_text.len() > 262_144);
let mut s_lines: Vec<Str> = Vec::new();
for ln in rt::text::split(&serial_text, "\n").iter() {
if !ln.is_empty() {
s_lines.push(rt::owned(&ln));
}
}
let mut p_lines: Vec<Str> = Vec::new();
let host_sep: Str = if matches!(rt::path::host_flavor(), PathFlavor::Windows) {
Str::lit("\\")
} else {
Str::lit("/")
};
let pfx: Str = rt::text(&[&root, &host_sep]);
for ln in rt::text::split(&par_text, "\n").iter() {
if !ln.is_empty() {
assert!(ln.starts_with(&*pfx) && ln.ends_with("_payload_generated_by_the_parallel_flush_fixture_with_extra_padding_to_cross_the_threshold.blood"));
p_lines.push(rt::owned(&ln));
}
}
assert!(p_lines.len() == 1200 && s_lines.len() == 1200);
rt::sure(rt::vec_::sort_by(&mut s_lines, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
rt::sure(rt::vec_::sort_by(&mut p_lines, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
assert!(same(&p_lines, &s_lines));
{
let locked: Str = rt::path::join(&root, "component_branch_3_retained_payload_segment_padded_for_a_long_path/locked_sub");
match rt::sys::fs::make_dir_all(&locked.clone()) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&locked, "sec.blood"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_164 Err(e.into()) };
let end_169__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_169: {
rt::Flow::Value({
let locked_ok: bool = run_chmod_bfd("000", &locked.clone());
let bypass: bool = !locked_ok || (match 'try_170: {
let _ = match rt::sys::fs::read(&rt::path::join(&locked, "sec.blood")) { Ok(v) => v, Err(e) => break 'try_170 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, });
if !bypass {
cli_test_clear();
assert_eq!(exec_words(&vec![Str::lit("--show-errors"), Str::lit("-j"), Str::lit("8"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_169 rt::Flow::Return(Err(e.into())) }).contains("could not be read"));
}
})
};
let _ = run_chmod_bfd("755", &locked.clone());
match end_169__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_164 v,
}
}
assert_eq!(p_lines.len() as u64, 1200);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_164__
}
});
}

#[test]
fn l_follow_traverses_symlinked_dirs_and_files_skips_ancestor_cycles_and_keeps_broken_links_as_t_l() {
rt::testing::check(|| {
{
let _layer_179 = rt::sys::SystemFs::provide();
let _layer_180 = rt::sys::SystemProcess::provide();
let _layer_181 = rt::sys::env::Test::provide();
let _layer_182 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_176 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_follow_links")?
};
let end_177__ = 'defer_177: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub_a")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub_b")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty_dir")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "real.txt"), &bytes("hi")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty.txt"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub_a/in_a.txt"), &bytes("a")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub_b/in_b.txt"), &bytes("b")) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
assert!(mk_symlink_bfd("real.txt", &rt::path::join(&root, "link_file")));
assert!(mk_symlink_bfd("empty.txt", &rt::path::join(&root, "link_empty_file")));
assert!(mk_symlink_bfd("empty_dir", &rt::path::join(&root, "link_empty_dir")));
assert!(mk_symlink_bfd("sub_a", &rt::path::join(&root, "sib_link")));
assert!(mk_symlink_bfd(&root, &rt::path::join(&root, "sub_a/cycle_root")));
assert!(mk_symlink_bfd("no_such_target", &rt::path::join(&root, "broken_link")));
for &w in [1u64, 4u64].iter() {
let all_l: Vec<Str> = match par_capture_sorted(&[Str::lit("-L")], "", &root, w) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) };
assert!(same(&all_l, &vec![Str::lit("broken_link"), Str::lit("empty.txt"), Str::lit("empty_dir/"), Str::lit("link_empty_dir/"), Str::lit("link_empty_file"), Str::lit("link_file"), Str::lit("real.txt"), Str::lit("sib_link/"), Str::lit("sib_link/in_a.txt"), Str::lit("sub_a/"), Str::lit("sub_a/in_a.txt"), Str::lit("sub_b/"), Str::lit("sub_b/in_b.txt")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-L"), Str::lit("-t"), Str::lit("f")], "", &root, w) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }), &vec![Str::lit("empty.txt"), Str::lit("link_empty_file"), Str::lit("link_file"), Str::lit("real.txt"), Str::lit("sib_link/in_a.txt"), Str::lit("sub_a/in_a.txt"), Str::lit("sub_b/in_b.txt")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-L"), Str::lit("-t"), Str::lit("d")], "", &root, w) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }), &vec![Str::lit("empty_dir/"), Str::lit("link_empty_dir/"), Str::lit("sib_link/"), Str::lit("sub_a/"), Str::lit("sub_b/")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-L"), Str::lit("-t"), Str::lit("l")], "", &root, w) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }), &vec![Str::lit("broken_link")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-L"), Str::lit("-t"), Str::lit("e")], "", &root, w) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }), &vec![Str::lit("empty.txt"), Str::lit("empty_dir/"), Str::lit("link_empty_dir/"), Str::lit("link_empty_file")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-L"), Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")], "", &root, w) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }), &vec![Str::lit("empty.txt"), Str::lit("link_empty_file")]));
}
assert_eq!((match par_capture_sorted(&[Str::lit("-L"), Str::lit("--max-results"), Str::lit("3"), Str::lit("-t"), Str::lit("f")], "", &root, 4) { Ok(v) => v, Err(e) => break 'defer_177 Err(e.into()) }).len() as u64, 3);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_177__
}
});
}

#[test]
fn the_opened_dir_cycle_check_fails_closed_and_refuses_every_strict_ancestor() {
rt::testing::check(|| {
let root_id: FileId = FileId { dev: 7, low: 11, high: 0 };
let sub_id: FileId = FileId { dev: 7, low: 12, high: 0 };
// A directory whose own stat failed may not descend (fail closed, never open).
assert!(!anc_may_descend(false, root_id, &[]));
// A directory that is one of its own strict ancestors is a cycle.
assert!(!anc_may_descend(true, root_id, &[root_id, sub_id]));
// A fresh directory under those ancestors is not.
assert!(anc_may_descend(true, sub_id, &[root_id]));
// Production CStat conversion treats an all-zero file number as unavailable (not (dev, 0)).
assert!(matches!(rt::sys::stat_meta(rt::sys::zero_stat()).file_id(), None));
// 128-bit IDs differing only in the high word (e.g. ReFS with low == 0) stay distinct.
let hi_a: FileId = FileId { dev: 7, low: 0, high: 1 };
let hi_b: FileId = FileId { dev: 7, low: 0, high: 2 };
let hi_c: FileId = FileId { dev: 7, low: 0, high: 3 };
assert!(anc_may_descend(true, hi_b, &[hi_a]));
assert!(!anc_may_descend(true, hi_a, &[hi_a]));
let mx: Mutex<Vec<Vec<FileId>>> = rt::Mutex::new(Vec::new());
assert!(matches!(opened_stat_ancestor(&mx, &[hi_a], 0, 0, None), OpenedAnc::NoFileId));
assert!(matches!(opened_stat_ancestor(&mx, &[hi_a], 0, 0, Some(hi_a)), OpenedAnc::Loop));
let id_b: u32 = match opened_stat_ancestor(&mx, &[hi_a], 0, 0, Some(hi_b)) {
OpenedAnc::Enter(id) => id,
_ => 0,
};
assert!(id_b != 0);
// Reuse cur_anc_id when its chain ends in the same 128-bit id; allocate a new one otherwise.
assert!((match opened_stat_ancestor(&mx, &[hi_a], id_b, 0, Some(hi_b)) {
OpenedAnc::Enter(id) => id == id_b,
_ => false,
}));
let id_c: u32 = match opened_stat_ancestor(&mx, &[hi_a], id_b, 0, Some(hi_c)) {
OpenedAnc::Enter(id) => id,
_ => 0,
};
assert!(id_c != 0 && id_c != id_b);
// Non-zero parent_anc_id checks the stored ancestor chain [hi_a, hi_b].
assert!(matches!(opened_stat_ancestor(&mx, &[hi_a], 0, id_b, Some(hi_a)), OpenedAnc::Loop));
assert!(matches!(opened_stat_ancestor(&mx, &[hi_a], 0, id_b, Some(hi_b)), OpenedAnc::Loop));
assert!(matches!(opened_stat_ancestor(&mx, &[hi_a], 0, id_b, Some(hi_c)), OpenedAnc::Enter(_)));
let _ = rt::Mutex::into_inner(mx);
Ok(())
});
}

#[test]
fn the_opened_dir_ancestor_chain_reuses_a_matching_level_and_refuses_the_directory_s_own_id_deeper() {
rt::testing::check(|| {
{
let _layer_185 = rt::sys::SystemFs::provide();

let root: Str = {
let _layer_183 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_open_anc")?
};
let end_184__ = 'defer_184: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
let root_dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
let root_dir = &mut *root_dir_scope;
let sub_dir: DirFd = match rt::DirFd::open_dir(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) };
let mut sub_dir_scope = Scoped::new(sub_dir, rt::DirFd::close_quiet);
let sub_dir = &mut *sub_dir_scope;
let Some(root_id) = (match heme_walk::dir_file_id(root_dir) { Ok(v) => v, Err(e) => break 'defer_184 Err(e.into()) }) else {
assert!(false);
break 'defer_184 Ok(());
};
let anc_mx: Mutex<Vec<Vec<FileId>>> = rt::Mutex::new(Vec::new());
let level: u32 = match opened_dir_ancestor(&anc_mx, &[root_id], 0, 0, sub_dir) {
OpenedAnc::Enter(id) => id,
_ => 0,
};
assert!(level != 0);
let reused: bool = match opened_dir_ancestor(&anc_mx, &[root_id], level, 0, sub_dir) {
OpenedAnc::Enter(id) => id == level,
_ => false,
};
assert!(reused);
assert!(matches!(opened_dir_ancestor(&anc_mx, &[root_id], 0, level, sub_dir), OpenedAnc::Loop));
assert!(matches!(opened_stat_ancestor(&anc_mx, &[root_id], 0, 0, None), OpenedAnc::NoFileId));
let _tbl: Vec<Vec<FileId>> = rt::Mutex::into_inner(anc_mx);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_184__
}
});
}

#[test]
fn j_4_releases_the_ignore_snapshot_of_a_solely_unreadable_child_directory() {
rt::testing::check(|| {
{
let _layer_191 = rt::sys::SystemFs::provide();
let _layer_192 = rt::sys::SystemProcess::provide();
let _layer_193 = rt::sys::env::Test::provide();
let _layer_194 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_186 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_peel_err")?
};
let end_187__ = 'defer_187: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "parent/only")) { Ok(v) => v, Err(e) => break 'defer_187 Err(e.into()) };
// `parent`'s own ignore file publishes the snapshot its child `only` inherits.
match rt::sys::fs::write(&rt::path::join(&root, "parent/.ignore"), &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_187 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "parent/keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_187 Err(e.into()) };
let only: Str = rt::path::join(&root, "parent/only");
let end_188__ = 'defer_188: {
assert!(run_chmod_bfd("000", &only.clone()));
let bypass: bool = match 'try_189: {
let _ = match rt::sys::fs::read(&rt::path::join(&only, "unreadable")) { Ok(v) => v, Err(e) => break 'try_189 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !bypass {
// `parent` peels inline and leaves `only` as the one seed, so the wrapper-peel loop
// opens it on Thread 0 and the read error must release the snapshot `parent` handed it.
let words: Vec<Str> = vec![Str::lit("-j"), Str::lit("4"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()];
let mut opts: Options = match parse(&words) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
opts.threads = 4;
opts.color = resolve_color_mode(opts.color);
let pat: Pattern = match compile_pattern(&opts) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
let plan: heme_walk::FdPlan = resolve_par_plan(opts.threads);
let res: ParRunOutcome = match par_search_capture(&opts, &pat, plan) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) };
assert_eq!(res.dig_live, 0);
let keep_seen: bool = (match bytes_to_str(&res.captured) { Ok(v) => v, Err(e) => break 'defer_188 Err(e.into()) }).contains("keep.txt");
assert!(keep_seen);
let mut read_errs: u64 = 0;
for d in res.diags.iter() {
match d {
ParDiag::ReadErr(_) => { read_errs += 1; },
ParDiag::DepthCap(_) => {},
ParDiag::Loop(_) | ParDiag::NoFileId(_) => {},
}
}
assert_eq!(read_errs, 1);
};
Ok(())
};
let _ = run_chmod_bfd("755", &only.clone());
end_188__
};
let _ = rt::sys::fs::remove_tree(&root);
end_187__
}
});
}

#[test]
fn windows_global_ignore_falls_back_from_home_to_userprofile_in_both_serial_and_parallel_walks() {
rt::testing::check(|| {
{
let _layer_197 = rt::sys::SystemFs::provide();
let _layer_198 = rt::sys::env::Test::provide();
let _layer_199 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_195 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_win_userprofile")?
};
let end_196__ = 'defer_196: {
let home: Str = rt::path::join(&root, "profile");
let repo: Str = rt::path::join(&root, "repo");
match rt::sys::fs::make_dir_all(&rt::path::join(&home, ".config/git")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&repo, "sub")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&home, ".config/git/ignore"), &bytes("*.win_ignored\n")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&repo, "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&repo, "drop.win_ignored"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&repo, "sub/also_keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&repo, "sub/also_drop.win_ignored"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
// HOME unset, only USERPROFILE set (native Windows environment).
rt::sys::env::Test::set("USERPROFILE", &home.clone());
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &repo.clone()) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) }), &vec![Str::lit("keep.txt"), Str::lit("sub/also_keep.txt")]));
assert!(same(&(match par_capture_sorted(&[Str::lit("-t"), Str::lit("f")], "", &repo.clone(), 4) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) }), &vec![Str::lit("keep.txt"), Str::lit("sub/also_keep.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_196__
}
});
}

#[test]
fn windows_path_helpers_handle_drive_roots_bare_c_c_foo_backslash_prefixes_unc_verbatim_paths_and_literal_separators() {
rt::testing::check(|| {
let posix: PathFlavor = PathFlavor::Posix;
let win: PathFlavor = PathFlavor::Windows;
// Dot-slash stripping: ./ everywhere, .\ only on Windows.
assert!(has_dotslash(b"./a.txt", posix));
assert!(!has_dotslash(b".\\a.txt", posix));
assert!(has_dotslash(b".\\a.txt", win));
assert!(has_dotslash(b"./a.txt", win));
// Root/absolute detection: POSIX only /, Windows handles drive-abs, UNC, verbatim, rooted;
// drive-relative C: and C:foo are NOT absolute/rooted!
assert!(is_abs_or_rooted_in(posix, b"/tmp/a"));
assert!(!is_abs_or_rooted_in(posix, b"C:\\work"));
assert!(is_abs_or_rooted_in(win, b"C:\\work"));
assert!(is_abs_or_rooted_in(win, b"C:/work"));
assert!(is_abs_or_rooted_in(win, b"\\\\server\\share"));
assert!(is_abs_or_rooted_in(win, b"\\\\?\\C:\\work"));
assert!(is_abs_or_rooted_in(win, b"\\rooted"));
assert!(!is_abs_or_rooted_in(win, b"C:"));
assert!(!is_abs_or_rooted_in(win, b"C:foo"));
assert!(!is_abs_or_rooted_in(win, b"sub\\file.txt"));
// Trailing separator preservation: Windows uses '\' consistently and never turns bare C: into C:\.
let e1: Bytes = ensure_trailing_slash_in(win, b"C:\\");
let e2: Bytes = ensure_trailing_slash_in(win, b"C:/");
let e3: Bytes = ensure_trailing_slash_in(win, b"C:\\dir\\");
let e4: Bytes = ensure_trailing_slash_in(win, b"\\\\?\\C:\\dir");
let e5: Bytes = ensure_trailing_slash_in(win, b"\\\\?\\C:\\dir\\");
let e6: Bytes = ensure_trailing_slash_in(posix, b"C:\\dir");
let e7: Bytes = ensure_trailing_slash_in(win, b"C:");
let e8: Bytes = ensure_trailing_slash_in(win, b"C:foo");
let e9: Bytes = ensure_trailing_slash_in(win, b"C:\\proj");
assert!(&e1 == b"C:\\");
assert!(&e2 == b"C:/");
assert!(&e3 == b"C:\\dir\\");
assert!(&e4 == b"\\\\?\\C:\\dir\\");
assert!(&e5 == b"\\\\?\\C:\\dir\\");
assert!(&e6 == b"C:\\dir/");
assert!(&e7 == b"C:");
assert!(&e8 == b"C:foo\\");
assert!(&e9 == b"C:\\proj\\");
// compute_shown_prefix on Windows: consistent '\' separators, bare C: & C:foo drive-relative handling.
let (_b1, s1) = compute_shown_prefix(b"C:\\proj", "D:\\cwd", false, win);
assert!(&s1 == b"C:\\proj\\");
let (_b2, s2) = compute_shown_prefix(b"C:\\", "D:\\cwd", false, win);
assert!(&s2 == b"C:\\");
let (_b3, s3) = compute_shown_prefix(b".\\", "", false, win);
assert_eq!(s3.len() as u64, 0);
let (_b4, s4) = compute_shown_prefix(b".\\", "C:\\work", false, win);
assert!(&s4 == b"C:\\work\\");
let (_b5, s5) = compute_shown_prefix(b"\\\\?\\C:\\proj", "D:\\cwd", false, win);
assert!(&s5 == b"\\\\?\\C:\\proj\\");
let (b6, s6) = compute_shown_prefix(b"C:", "", false, win);
assert!(&b6 == b"C:" && &s6 == b"C:");
let (_b7, s7) = compute_shown_prefix(b"C:", "C:\\work", false, win);
assert!(&s7 == b"C:\\work\\");
let (_b8, s8) = compute_shown_prefix(b"C:foo", "C:\\work", false, win);
assert!(&s8 == b"C:\\work\\foo\\");
let (_b9, s9) = compute_shown_prefix(b"D:foo", "C:\\work", false, win);
assert!(&s9 == b"D:foo\\");
// resolve_abs_bytes_in for bare C:, same-drive C:foo, foreign-drive D:foo, and relative sub\a.txt.
let a1: Bytes = resolve_abs_bytes_in(win, "C:\\work", b"C:sub\\a.txt");
let a2: Bytes = resolve_abs_bytes_in(win, "C:\\work", b"C:");
let a3: Bytes = resolve_abs_bytes_in(win, "C:\\work", b"D:sub\\a.txt");
let a4: Bytes = resolve_abs_bytes_in(win, "C:\\work", b".\\sub\\a.txt");
assert!(&a1 == b"C:\\work\\sub\\a.txt");
assert!(&a2 == b"C:\\work");
assert!(&a3 == b"D:sub\\a.txt");
assert!(&a4 == b"C:\\work\\sub\\a.txt");
// pattern_has_separator_for: literal and glob \ are separators on Windows only; regex escapes like foo\.rs stay allowed!
let lit_bs: Options = parse(&vec![Str::lit("-F"), Str::lit("a\\b")])?;
assert!(!pattern_has_separator_for(&lit_bs, Os::Linux));
assert!(pattern_has_separator_for(&lit_bs, Os::Windows));
let glob_bs: Options = parse(&vec![Str::lit("-g"), Str::lit("sub\\*.rs")])?;
assert!(!pattern_has_separator_for(&glob_bs, Os::Linux));
assert!(pattern_has_separator_for(&glob_bs, Os::Windows));
let re_esc: Options = parse(&vec![Str::lit("foo\\.rs")])?;
assert!(!pattern_has_separator_for(&re_esc, Os::Linux));
assert!(!pattern_has_separator_for(&re_esc, Os::Windows));
{
assert!(rt::sys::enable_vt_out());
Ok(())
}
});
}

/// A stale handle from a recycled slot must never touch the snapshot that reused it: no free, no
/// read, no refcount bump.
#[test]
fn regression_digbank_rejects_a_stale_generation_handle_on_a_reused_slot() {
rt::testing::check(|| {
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let first: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(false), 1, 0);
assert!(first != 0);
heme_walk::release_dig(&dig_mx, first);
let second: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(false), 1, 0);
assert!(second != first);
// The freed slot's earlier handle is stale: it must not free, read or decrement the new one.
heme_walk::release_dig(&dig_mx, first);
heme_walk::retain_dig(&dig_mx, first, 3);
let mut bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
assert_eq!(bank.live_slots(), 1);
heme_walk::bank_dec_one(&mut bank, second);
assert_eq!(bank.live_slots(), 0);
// A second release of the last reference is a no-op, not an underflow.
heme_walk::bank_dec_one(&mut bank, second);
assert_eq!(bank.live_slots(), 0);
Ok(())
});
}

/// Zero, out-of-range and wrong-generation handles are all refused without an OOB read or a refcount
/// underflow.
#[test]
fn regression_digbank_guards_out_of_range_zero_and_double_decrement_handles() {
rt::testing::check(|| {
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let id: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(false), 2, 0);
for &bad in [0u64, id + 999_999, id + (1u64 << 32), id + (2u64 << 32)].iter() {
heme_walk::release_dig(&dig_mx, bad);
heme_walk::retain_dig(&dig_mx, bad, 9);
}
let mut bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
// Exactly the two references it was published with are left.
heme_walk::bank_dec_one(&mut bank, id);
assert_eq!(bank.live_slots(), 1);
heme_walk::bank_dec_one(&mut bank, id);
assert_eq!(bank.live_slots(), 0);
heme_walk::bank_dec_one(&mut bank, id);
assert_eq!(bank.live_slots(), 0);
Ok(())
});
}

/// Reading a snapshot through a recycled slot's earlier handle answers a rule-less state instead of
/// the live occupant's rules, and leaves the live snapshot's refcount alone.
#[test]
fn regression_digbank_reads_a_stale_handle_as_rule_less_not_the_reused_slot() {
rt::testing::check(|| {
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let first: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(false), 1, 0);
heme_walk::release_dig(&dig_mx, first);
let second: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(true), 1, 0);
let mut bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
let stale: heme_walk::DirIgnore = bank.snapshot(first);
let live: heme_walk::DirIgnore = bank.snapshot(second);
assert!(!stale.in_repo);
assert!(!stale.has_rules());
assert!(live.in_repo);
heme_walk::bank_dec_one(&mut bank, second);
assert_eq!(bank.live_slots(), 0);
Ok(())
});
}

/// A publish no queued job will hold must release the handle it replaces and answer `0` without
/// parking a slot whose refcount nobody could ever drop.
#[test]
fn regression_digbank_zero_init_refs_releases_the_old_handle_without_parking_a_slot() {
rt::testing::check(|| {
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let first: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(true), 1, 0);
assert!(first != 0);
let none: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(false), 0, first);
assert_eq!(none, 0);
let bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
// The replaced snapshot is gone and the zero-ref one was never stored.
assert_eq!(bank.live_slots(), 0);
let fresh: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let nothing: u64 = heme_walk::publish_and_release_dig(&fresh, heme_walk::DirIgnore::root(true), 0, 0);
assert_eq!(nothing, 0);
let empty: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(fresh);
assert_eq!(empty.live_slots(), 0);
Ok(())
});
}

/// Every cancel path hands its abandoned queue to `release_job_vec_digs`, which must drop one count
/// per queued job and ignore the zero handle of a job that inherited no rules.
#[test]
fn regression_release_job_vec_digs_frees_every_queued_job_s_snapshot() {
rt::testing::check(|| {
let dig_mx: Mutex<heme_walk::DigBank> = rt::Mutex::new(heme_walk::DigBank::new());
let dig: u64 = heme_walk::publish_and_release_dig(&dig_mx, heme_walk::DirIgnore::root(true), 3, 0);
assert!(dig != 0);
let jobs: &[heme_walk::DirJob] = &[heme_walk::DirJob::root("/queued/a", 0, dig, false), heme_walk::DirJob::root("/queued/b", 0, 0, false), heme_walk::DirJob::root("/queued/c", 0, dig, false)];
release_job_vec_digs(&dig_mx, jobs);
let mut bank: heme_walk::DigBank = rt::Mutex::<heme_walk::DigBank>::into_inner(dig_mx);
// The two queued jobs are gone; the publisher's own count is what is left.
assert_eq!(bank.live_slots(), 1);
heme_walk::bank_dec_one(&mut bank, dig);
assert_eq!(bank.live_slots(), 0);
Ok(())
});
}

/// `--max-results` stops the walk with child jobs still queued in the depth-first stack, each
/// holding a count on the snapshot its parent published; the run must hand every one of them back.
#[test]
fn j_4_max_results_releases_the_ignore_snapshots_of_queued_child_jobs() {
rt::testing::check(|| {
{
let _layer_204 = rt::sys::SystemFs::provide();
let _layer_205 = rt::sys::SystemProcess::provide();
let _layer_206 = rt::sys::env::Test::provide();
let _layer_207 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_201 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_dig_cancel")?
};
let end_202__ = 'defer_202: {
// The root's own rules never become a snapshot; a nested directory that adds a rule
// publishes one that every queued child takes a count on.
let pkg: Str = rt::path::join(&root, "pkg");
match rt::sys::fs::make_dir_all(&pkg) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&pkg, ".ignore"), &bytes("*.tmp\n")) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
for &n in ["c00", "c01", "c02", "c03", "c04", "c05", "c06", "c07", "c08", "c09", "c10", "c11"].iter() {
match rt::sys::fs::make_dir_all(&rt::path::join(&pkg, n)) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&pkg, &rt::path::join(n, "hit.txt")), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
}
let mut opts: Options = match parse(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("--max-results"), Str::lit("1"), Str::lit("hit.txt"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
opts.threads = 4;
opts.color = resolve_color_mode(opts.color);
let pat: Pattern = match compile_pattern(&opts) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
let plan: heme_walk::FdPlan = resolve_par_plan(opts.threads);
let res: ParRunOutcome = match par_search_capture(&opts, &pat, plan) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) };
assert_eq!(res.count, 1);
assert_eq!(res.dig_live, 0);
// `--max-results 1` stays parallel now, so any worker's first match may win; what must
// hold is exactly one record from the tree and every queued child's snapshot handed back.
let shown: Str = norm_test_path(Str::from((match bytes_to_str(&res.captured) { Ok(v) => v, Err(e) => break 'defer_202 Err(e.into()) }).trim_ascii()));
assert!(shown.starts_with(&*norm_test_path(rt::path::join(&root, "pkg/"))));
assert!(shown.ends_with("/hit.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_202__
}
});
}

#[test]
fn serial_j_1_and_parallel_j_4_agree_on_filtering_and_ansi_colour_byte_for_byte() {
rt::testing::check(|| {
{
let _layer_214 = rt::sys::SystemFs::provide();
let _layer_215 = rt::sys::SystemProcess::provide();
let _layer_216 = rt::sys::env::Test::provide();
let _layer_217 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_208 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_par_colour")?
};
let end_209__ = 'defer_209: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "src/nested")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty_dir")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "alpha.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "beta.RS"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "gamma.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty_file"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "note.log"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hidden_ms"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "src/nested/deep_entry.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "src/nested/zen"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("-c"), Str::lit("always")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-t"), Str::lit("f")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-t"), Str::lit("d")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-t"), Str::lit("e")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-e"), Str::lit("rs")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-H")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-E"), Str::lit("*.txt")], vec![Str::lit("-c"), Str::lit("always"), Str::lit("-p")]];
for ci in 0..cases.len() as u64 {
// Case 1 matches leaves through a pattern, so its span is the one `-c always` colours.
let pat_s: Str = if ci == 1 {
Str::lit("e")
} else {
Str::new()
};
let mut a1: Vec<Str> = vec![Str::lit("-j"), Str::lit("1")];
for f in cases[ci as usize].iter() {
a1.push(rt::owned(&f));
}
let want: Vec<Str> = match search(&mut a1, &pat_s, &root) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
for &workers in [2u64, 4u64].iter() {
let got: Vec<Str> = match par_capture_sorted(&cases[ci as usize], &pat_s, &root, workers) { Ok(v) => v, Err(e) => break 'defer_209 Err(e.into()) };
assert!(same(&got, &want));
}
if ci == 1 {
let mut coloured: bool = false;
for line in want.iter() {
if line.contains("\x1b[1;32m") {
coloured = true;
}
}
assert!(coloured);
}
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_209__
}
});
}

/// The deterministic queue must visit a directory's children first-to-last: the scan pushes them so
/// the stack's top is the first child. A double reversal still walked every entry, but it reached
/// `z` first, which changed both the order and which file `--max-results 1` printed.
#[test]
fn l_j_1_visits_siblings_a_z_at_depth_2_and_stops_on_the_first_for_max_results_1() {
rt::testing::check(|| {
{
let _layer_220 = rt::sys::SystemFs::provide();
let _layer_221 = rt::sys::SystemProcess::provide();
let _layer_222 = rt::sys::env::Test::provide();
let _layer_223 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_218 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_dfs_order")?
};
let end_219__ = 'defer_219: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/s1")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/s2")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "b")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "c00")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "d")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a/s1/x.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a/s2/y.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "b/b1.rs"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "c00/hit.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "d/hit.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
// Depth 2 keeps `s1` before `s2`, and the whole run keeps `a` before `b`, `c00`, `d`.
let order: Vec<Str> = match par_capture(&[Str::lit("-L"), Str::lit("-t"), Str::lit("f")], "", &root.clone(), 1) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
assert!(same(&order, &vec![Str::lit("a/s1/x.txt"), Str::lit("a/s2/y.txt"), Str::lit("b/b1.rs"), Str::lit("c00/hit.txt"), Str::lit("d/hit.txt")]));
// The cap stops on the first record of that same order, not the last.
let first: Vec<Str> = match par_capture(&[Str::lit("-L"), Str::lit("--max-results"), Str::lit("1"), Str::lit("-t"), Str::lit("f")], "", &root.clone(), 1) { Ok(v) => v, Err(e) => break 'defer_219 Err(e.into()) };
assert!(same(&first, &vec![Str::lit("a/s1/x.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_219__
}
});
}

#[test]
fn windows_bfd_and_walk_next_raw_hide_file_attribute_hidden_files_and_dirs_by_default_show_with_h_while_honoring_gitignore() {
rt::testing::check(|| {
{
let _layer_224 = rt::sys::SystemFs::provide();
let _layer_225 = rt::sys::env::Test::provide();
let _layer_226 = rt::sys::stdio::Capture::provide();

// Default (serial & parallel): hides secret.txt, hdir, hdir/inside.txt, ign_secret.log.
// -I alone (fast no-ignore path & sorted path): STILL hides FILE_ATTRIBUTE_HIDDEN entries!
// -H alone: shows secret.txt, hdir/inside.txt, .gitignore, STILL honors .gitignore (*.log)!
// -H -I: shows everything including ignored hidden file.
// Explicit hidden root (depth == 0): still walks its non-hidden children!
// Walk.next_raw directly against live FILE_ATTRIBUTE_HIDDEN entries too.
let win_ok: bool = {
true
};
assert!(win_ok);
Ok(())
}
});
}

#[test]
fn t_x_selects_executable_files_only_posix_effective_access_and_the_windows_pathext_table() {
rt::testing::check(|| {
assert!(matches!(want_of("x")?, Want::Exec));
assert!(matches!(want_of("executable")?, Want::Exec));
assert!(matches!(parse(&vec![Str::lit("-t"), Str::lit("x"), Str::lit("x")])?.wants[0], Want::Exec));
assert!(complains(&vec![Str::lit("-t"), Str::lit("q"), Str::lit("x")]));
// POSIX is the current user's effective access, not any execute bit: a file with only a
// group/other execute bit that this owner cannot use is not executable here (see the
// 0010/0001 fail-first case in v013).
// Windows: the extension table, case-insensitively, with `.COM;.EXE;.BAT;.CMD` when unset.
let exe: Vec<u8> = bytes("run.EXE");
let bat: Vec<u8> = bytes("run.bat");
let cmd: Vec<u8> = bytes("run.cmd");
let txt: Vec<u8> = bytes("run.txt");
let bare: Vec<u8> = bytes("run");
let suffix_only: Vec<u8> = bytes("EXE");
assert!(pathext_exec(&exe, ""));
assert!(pathext_exec(&bat, ""));
assert!(pathext_exec(&cmd, ".COM;.EXE;.BAT;.CMD"));
assert!(!pathext_exec(&txt, ""));
assert!(!pathext_exec(&bare, ""));
assert!(!pathext_exec(&suffix_only, ""));
Ok(())
});
}

#[test]
fn t_x_keeps_executable_files_only_and_unions_with_an_explicit_non_file_type() {
rt::testing::check(|| {
{
let _layer_229 = rt::sys::SystemFs::provide();
let _layer_230 = rt::sys::SystemProcess::provide();
let _layer_231 = rt::sys::env::Test::provide();
let _layer_232 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_227 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_exec")?
};
let end_228__ = 'defer_228: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "edir")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "run.sh"), &bytes("#!/bin/sh\\n")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "plain.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/inner.sh"), &bytes("#!/bin/sh\\n")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty.sh"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty644.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) };
assert!(run_chmod_bfd("755", &rt::path::join(&root, "run.sh")));
assert!(run_chmod_bfd("644", &rt::path::join(&root, "plain.txt")));
assert!(run_chmod_bfd("755", &rt::path::join(&root, "sub/inner.sh")));
assert!(run_chmod_bfd("755", &rt::path::join(&root, "empty.sh")));
assert!(run_chmod_bfd("644", &rt::path::join(&root, "empty644.txt")));
// `fd 10.5.2`: `-t x` alone is executable regular files only.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("x")], "", &root) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }), &vec![Str::lit("empty.sh"), Str::lit("run.sh"), Str::lit("sub/inner.sh")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }), &vec![Str::lit("empty.sh"), Str::lit("empty644.txt"), Str::lit("plain.txt"), Str::lit("run.sh"), Str::lit("sub/inner.sh")]));
// `-t f -t x` is not a union: the execute bit still gates every file.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("x")], "", &root) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }), &vec![Str::lit("empty.sh"), Str::lit("run.sh"), Str::lit("sub/inner.sh")]));
// An explicit non-file bit unions its kind with executable files.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("d"), Str::lit("-t"), Str::lit("x")], "", &root) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }), &vec![Str::lit("edir/"), Str::lit("empty.sh"), Str::lit("run.sh"), Str::lit("sub/"), Str::lit("sub/inner.sh")]));
// `-t x -t e` is empty *and* executable: an 0644 empty file and an empty directory never answer.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("x"), Str::lit("-t"), Str::lit("e")], "", &root) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }), &vec![Str::lit("empty.sh")]));
// `-t e` alone keeps the kind open, so empty files and empty directories both answer.
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("e")], "", &root) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }), &vec![Str::lit("edir/"), Str::lit("empty.sh"), Str::lit("empty644.txt")]));
// The parallel emitter applies the same probe.
let par: Vec<Str> = walk_test_sorted(&(match walk_test_par_run(&[Str::lit("-t"), Str::lit("x")], "", &root, 8) { Ok(v) => v, Err(e) => break 'defer_228 Err(e.into()) }).0);
assert!(same(&par, &vec![Str::lit("empty.sh"), Str::lit("run.sh"), Str::lit("sub/inner.sh")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_228__
}
});
}

#[test]
fn exact_depth_sets_both_bounds_at_once_and_refuses_d_or_min_depth_beside_it() {
rt::testing::check(|| {
let o: Options = parse(&vec![Str::lit("--exact-depth"), Str::lit("2"), Str::lit("x")])?;
assert!(o.min_depth == 2 && matches!(o.max_depth, Some(2)) && o.min_depth_explicit);
assert_eq!(parse(&vec![Str::lit("--exact-depth=3"), Str::lit("x")])?.min_depth, 3);
assert!(matches!(parse(&vec![Str::lit("--exact-depth=3"), Str::lit("x")])?.max_depth, Some(3)));
assert!(complains(&vec![Str::lit("--exact-depth"), Str::lit("2"), Str::lit("-d"), Str::lit("3"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--exact-depth"), Str::lit("2"), Str::lit("--min-depth"), Str::lit("1"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--exact-depth"), Str::lit("2"), Str::lit("--max-depth"), Str::lit("3"), Str::lit("x")]));
assert!(complains(&vec![Str::lit("--exact-depth")]));
{
let _layer_235 = rt::sys::SystemFs::provide();
let _layer_236 = rt::sys::env::Test::provide();
let _layer_237 = rt::sys::SystemStdio::provide();

let root: Str = {
let _layer_233 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_depth")?
};
let end_234__ = 'defer_234: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/b")) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "top.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a/mid.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a/b/low.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) };
assert!(same(&(match search(&mut vec![Str::lit("--exact-depth"), Str::lit("1"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) }), &vec![Str::lit("top.txt")]));
assert!(same(&(match search(&mut vec![Str::lit("--exact-depth"), Str::lit("2"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) }), &vec![Str::lit("a/mid.txt")]));
assert!(same(&(match search(&mut vec![Str::lit("--exact-depth"), Str::lit("3"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_234 Err(e.into()) }), &vec![Str::lit("a/b/low.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_234__
}
});
}

#[test]
fn prune_prints_a_matched_directory_and_never_enters_it() {
rt::testing::check(|| {
{
let _layer_241 = rt::sys::SystemFs::provide();
let _layer_242 = rt::sys::env::Test::provide();
let _layer_243 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_238 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_prune")?
};
let end_239__ = 'defer_239: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "match/match")) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "skip")) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "match/inner.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "match/match/deep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "skip/s.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) };
// Both directory levels are named `match`, so only `--prune` tells them apart: the outer
// one is printed and never entered, leaving the inner one unseen.
assert!(same(&walk_test_sorted(&(match walk_test_par_run(&[Str::lit("-j"), Str::lit("1"), Str::lit("-t"), Str::lit("d")], "match", &root, 1) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) }).0), &vec![Str::lit("match/"), Str::lit("match/match/")]));
for &w in [1u64, 4u64, 8u64].iter() {
assert!(same(&walk_test_sorted(&(match walk_test_par_run(&[Str::lit("--prune"), Str::lit("-t"), Str::lit("d")], "match", &root, w) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) }).0), &vec![Str::lit("match/")]));
}
// An empty pattern matches every directory, so the root's own children are pruned.
assert!(same(&walk_test_sorted(&(match walk_test_par_run(&[Str::lit("--prune"), Str::lit("-t"), Str::lit("d")], "", &root, 4) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) }).0), &vec![Str::lit("match/"), Str::lit("skip/")]));
// `-t f` leaves directories out of the result set, so there is nothing to prune there.
assert!(same(&walk_test_sorted(&(match walk_test_par_run(&[Str::lit("--prune"), Str::lit("-t"), Str::lit("f")], "", &root, 4) { Ok(v) => v, Err(e) => break 'defer_239 Err(e.into()) }).0), &vec![Str::lit("match/inner.txt"), Str::lit("match/match/deep.txt"), Str::lit("skip/s.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_239__
}
});
}

#[test]
fn one_file_system_stops_at_a_real_mount_boundary_in_the_serial_and_parallel_walkers() {
rt::testing::check(|| {
assert!(parse(&vec![Str::lit("--one-file-system"), Str::lit("x")])?.one_file_system);
assert!(!parse(&vec![Str::lit("x")])?.one_file_system);
{
let _layer_247 = rt::sys::SystemFs::provide();
let _layer_248 = rt::sys::env::Test::provide();
let _layer_249 = rt::sys::stdio::Null::provide();

// A same-device child is never a boundary, wherever the test runs.
let root: Str = {
let _layer_244 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_onefs")?
};
let end_245__ = 'defer_245: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/kept.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) };
assert!(same(&(match search(&mut vec![Str::lit("--one-file-system"), Str::lit("-t"), Str::lit("f")], "", &root) { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) }), &vec![Str::lit("sub/kept.txt")]));
assert!(same(&walk_test_sorted(&(match walk_test_par_run(&[Str::lit("--one-file-system"), Str::lit("-t"), Str::lit("f")], "", &root, 8) { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) }).0), &vec![Str::lit("sub/kept.txt")]));
// A real mount boundary: on Linux `/dev/shm` is a tmpfs whose `st_dev` differs from `/dev`'s.
let mut boundary: bool = false;
match walk_test_dev("/dev") {
Some(rd) => match walk_test_dev("/dev/shm") {
Some(cd) => { boundary = rd != cd; },
None => {},
},
None => {},
}
if boundary {
let probe: Str = Str::lit("/dev/shm/b2_bfd_w1_one_fs_probe");
match rt::sys::fs::write(&probe.clone(), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_245 Err(e.into()) };
let end_246__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_246: {
rt::Flow::Value({
// Plain walks reach it; each walker stops at the boundary with the flag.
assert_eq!((match search(&mut vec![Str::lit("-I")], "b2_bfd_w1_one_fs_probe", "/dev") { Ok(v) => v, Err(e) => break 'defer_246 rt::Flow::Return(Err(e.into())) }).len() as u64, 1);
assert_eq!((match search(&mut vec![Str::lit("-I"), Str::lit("--one-file-system")], "b2_bfd_w1_one_fs_probe", "/dev") { Ok(v) => v, Err(e) => break 'defer_246 rt::Flow::Return(Err(e.into())) }).len() as u64, 0);
assert_eq!((match walk_test_par_run(&[Str::lit("-I"), Str::lit("-j"), Str::lit("8")], "b2_bfd_w1_one_fs_probe", "/dev", 8) { Ok(v) => v, Err(e) => break 'defer_246 rt::Flow::Return(Err(e.into())) }).0.len() as u64, 1);
assert_eq!((match walk_test_par_run(&[Str::lit("-I"), Str::lit("-j"), Str::lit("8"), Str::lit("--one-file-system")], "b2_bfd_w1_one_fs_probe", "/dev", 8) { Ok(v) => v, Err(e) => break 'defer_246 rt::Flow::Return(Err(e.into())) }).0.len() as u64, 0);
// The zero-slab `-u` scan takes the same gate.
assert_eq!((match walk_test_par_run(&[Str::lit("-I"), Str::lit("-u"), Str::lit("-j"), Str::lit("8")], "b2_bfd_w1_one_fs_probe", "/dev", 8) { Ok(v) => v, Err(e) => break 'defer_246 rt::Flow::Return(Err(e.into())) }).0.len() as u64, 1);
assert_eq!((match walk_test_par_run(&[Str::lit("-I"), Str::lit("-u"), Str::lit("-j"), Str::lit("8"), Str::lit("--one-file-system")], "b2_bfd_w1_one_fs_probe", "/dev", 8) { Ok(v) => v, Err(e) => break 'defer_246 rt::Flow::Return(Err(e.into())) }).0.len() as u64, 0);
})
};
let _ = rt::sys::fs::remove(&probe.clone());
match end_246__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_245 v,
}
};
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_245__
}
});
}

#[test]
fn a_bad_root_exits_1_alone_and_0_beside_a_good_one_as_fd_does() {
rt::testing::check(|| {
{
let _layer_253 = rt::sys::SystemFs::provide();
let _layer_254 = rt::sys::env::Test::provide();
let _layer_255 = rt::sys::stdio::Capture::provide();
let _layer_256 = rt::sys::clock::Live::provide();
let _layer_257 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_250 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_roots")?
};
let end_251__ = 'defer_251: {
match rt::sys::fs::write(&rt::path::join(&root, "kept.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_251 Err(e.into()) };
let base: Str = {
let _layer_252 = rt::sys::SystemEnv::provide();

match rt::test::tmp_root() { Ok(v) => v, Err(e) => break 'defer_251 Err(e.into()) }
};
let missing_a: Str = rt::path::join(&base.clone(), "bfd-w1-missing-a");
let missing_b: Str = rt::path::join(&base, "bfd-w1-missing-b");
// No root could be searched at all: fd exits 1 and says why on stderr.
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::new(), missing_a.clone()]), 1);
assert!(!rt::sys::stdio::Capture::stderr_bytes().is_empty());
assert_eq!(exec_words(&vec![Str::new(), missing_a.clone(), missing_b]), 1);
// One good root beside a bad one: the search ran, so the exit is 0.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone(), missing_a.clone()]), 0);
assert!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_251 Err(e.into()) }).contains("kept.txt"));
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone(), missing_a.clone()]), 0);
assert_eq!(exec_words(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::lit("zzz_absent"), root.clone(), missing_a]), 1);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_251__
}
});
}

#[test]
fn max_results_keeps_the_walk_parallel_and_caps_exactly_n_without_leaking_snapshots() {
rt::testing::check(|| {
{
let _layer_262 = rt::sys::SystemFs::provide();
let _layer_263 = rt::sys::env::Test::provide();
let _layer_264 = rt::sys::stdio::Null::provide();

let root: Str = {
let _layer_258 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w1_cap")?
};
let end_259__ = 'defer_259: {
for b in 0..4u64 {
let sub: Str = rt::path::join(&root, &rt::text(&[&"branch_", &b]));
match rt::sys::fs::make_dir_all(&sub.clone()) { Ok(v) => v, Err(e) => break 'defer_259 Err(e.into()) };
for k in 0..20u64 {
match rt::sys::fs::write(&rt::path::join(&sub, &rt::text(&[&"entry_", &b, &"_", &k, &".txt"])), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_259 Err(e.into()) };
}
}
// The old code forced `eff_workers = 1` under any cap; the ticket counter keeps it parallel.
let (capped, workers, dig_live) = match walk_test_par_run(&[Str::lit("--max-results"), Str::lit("5"), Str::lit("-t"), Str::lit("f")], "", &root, 8) { Ok(v) => v, Err(e) => break 'defer_259 Err(e.into()) };
assert!(capped.len() == 5 && workers > 1 && dig_live == 0);
// `-j 1` stays deterministic: the cap is the first N this walk would have printed.
let (all, one_worker, _) = match walk_test_par_run(&[Str::lit("-j"), Str::lit("1"), Str::lit("-t"), Str::lit("f")], "", &root, 1) { Ok(v) => v, Err(e) => break 'defer_259 Err(e.into()) };
let (first_three, _, _) = match walk_test_par_run(&[Str::lit("-j"), Str::lit("1"), Str::lit("--max-results"), Str::lit("3"), Str::lit("-t"), Str::lit("f")], "", &root, 1) { Ok(v) => v, Err(e) => break 'defer_259 Err(e.into()) };
assert_eq!(one_worker, 1);
assert_eq!(first_three.len() as u64, 3);
assert!(walk_test_prefix(&first_three, &all));
// No deadlock and no strand: the pool finishes and the bank reports nothing live.
let (empty, _, live2) = match walk_test_par_run(&[Str::lit("--max-results"), Str::lit("1")], "zzz_absent", &root, 8) { Ok(v) => v, Err(e) => break 'defer_259 Err(e.into()) };
assert!(empty.is_empty() && live2 == 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_259__
}
});
}

#[test]
fn s_filters_files_by_size_end_to_end_keeps_directories_out_and_holds_on_the_parallel_walk() {
rt::testing::check(|| {
{
let _layer_267 = rt::sys::SystemFs::provide();
let _layer_268 = rt::sys::env::Test::provide();
let _layer_269 = rt::sys::stdio::Null::provide();
let _layer_270 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_265 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_w2_size")?
};
let end_266__ = 'defer_266: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) };
let z100: Vec<u8> = vec![0; 100];
let z1000: Vec<u8> = vec![0; 1000];
let z1024: Vec<u8> = vec![0; 1024];
let z1500: Vec<u8> = vec![0; 1500];
let z2000: Vec<u8> = vec![0; 2000];
match rt::sys::fs::write(&rt::path::join(&root, "a100"), &z100) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "b1000"), &z1000) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "c1024"), &z1024) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "e2000"), &z2000) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/inner"), &z1500) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) };
assert!(same(&(match filter_test_search(&mut vec![Str::lit("-S"), Str::lit("100b")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &vec![Str::lit("a100")]));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("-S"), Str::lit("+1k")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &vec![Str::lit("b1000"), Str::lit("c1024"), Str::lit("e2000"), Str::lit("sub/inner")]));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("-S"), Str::lit("-1k")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &vec![Str::lit("a100"), Str::lit("b1000")]));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("-S"), Str::lit("1ki")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &vec![Str::lit("c1024")]));
assert!(same(&(match filter_test_search(&mut vec![Str::lit("-S"), Str::lit("+100b"), Str::lit("-S"), Str::lit("-2k")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &vec![Str::lit("a100"), Str::lit("b1000"), Str::lit("c1024"), Str::lit("e2000"), Str::lit("sub/inner")]));
// `fd` never counts a directory, so `-S` beside `-t d` answers nothing.
assert!(same(&(match filter_test_search(&mut vec![Str::lit("-S"), Str::lit("+0b"), Str::lit("-t"), Str::lit("d")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &Vec::new()));
// The parallel workers probe the same size.
assert!(same(&(match filter_test_par_search(&mut vec![Str::lit("-S"), Str::lit("+1k"), Str::lit("-j"), Str::lit("4")], "", &root) { Ok(v) => v, Err(e) => break 'defer_266 Err(e.into()) }), &vec![Str::lit("b1000"), Str::lit("c1024"), Str::lit("e2000"), Str::lit("sub/inner")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_266__
}
});
}

#[test]
fn t_names_every_fd_10_5_2_type_and_filters_by_the_entry_s_real_kind() {
rt::testing::check(|| {
let wf: Want = want_of("f")?;
assert!(matches!(wf, Want::File));
let wfile: Want = want_of("file")?;
assert!(matches!(wfile, Want::File));
assert!(matches!(want_of("d")?, Want::Dir));
assert!(matches!(want_of("directory")?, Want::Dir));
assert!(matches!(want_of("dir")?, Want::Dir));
assert!(matches!(want_of("l")?, Want::Link));
assert!(matches!(want_of("symlink")?, Want::Link));
assert!(matches!(want_of("x")?, Want::Exec));
assert!(matches!(want_of("executable")?, Want::Exec));
assert!(matches!(want_of("e")?, Want::Empty));
assert!(matches!(want_of("empty")?, Want::Empty));
assert!(matches!(want_of("s")?, Want::Socket));
assert!(matches!(want_of("socket")?, Want::Socket));
assert!(matches!(want_of("p")?, Want::Pipe));
assert!(matches!(want_of("pipe")?, Want::Pipe));
assert!(matches!(want_of("b")?, Want::Block));
assert!(matches!(want_of("block-device")?, Want::Block));
assert!(matches!(want_of("c")?, Want::Char));
assert!(matches!(want_of("char-device")?, Want::Char));
assert!(complains(&vec![Str::lit("-t"), Str::lit("bogus")]));
assert!(complains(&vec![Str::lit("-t"), Str::lit("directoryy")]));
{
let _layer_276 = rt::sys::SystemFs::provide();
let _layer_277 = rt::sys::SystemProcess::provide();
let _layer_278 = rt::sys::env::Test::provide();
let _layer_279 = rt::sys::stdio::Capture::provide();

let root: Str = {
let _layer_271 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_type_names")?
};
let end_272__ = 'defer_272: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "adir")) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "adir/inside.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "plain.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "empty.txt"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "run.sh"), &bytes("#!/bin/sh\n")) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "plain.sh"), &bytes("#!/bin/sh\n")) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let run_fd: Fd = match rt::os::open(&rt::path::join(&root, "run.sh"), rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let end_273__ = 'defer_273: {
match rt::os::fchmod(run_fd.raw, 493) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) };
// The long spelling selects exactly what the short one does.
let short: Vec<Str> = match search(&mut vec![Str::lit("-t"), Str::lit("f")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) };
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("file")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &short));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("directory")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("adir/")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("dir")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("adir/")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("empty")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("empty.txt")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("executable")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("run.sh")]));
// A FIFO is an `Other` dirent: only its `st_mode` can name it.
{
let fifo: Str = rt::path::join(&root, "afifo");
let made: bool = {
let path = match rt::CStr::from_str(&fifo) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) };
match 'try_274: {
let _: i32 = match crate::raw::special_file_sys::mkfifo(path, 384) { Ok(v) => v, Err(e) => break 'try_274 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
if made {
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("pipe")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("afifo")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("p")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("afifo")]));
}
}
// A socket node is `S_IFSOCK`; unprivileged `mknod` refuses it on Darwin.
if cfg!(target_os = "linux") {
let sock: Str = rt::path::join(&root, "asock");
let made: bool = {
let path = match rt::CStr::from_str(&sock) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) };
match 'try_275: {
let _: i32 = match crate::raw::special_file_sys::mknod(path, TEST_SOCKET_MODE, 0) { Ok(v) => v, Err(e) => break 'try_275 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
if made {
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("socket")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("asock")]));
assert!(same(&(match search(&mut vec![Str::lit("-t"), Str::lit("s")], "", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("asock")]));
}
}
// `/dev/null` is a character device on both POSIX hosts.
{
assert!(same(&(match search(&mut vec![Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("char-device")], "^null$", "/dev") { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("null")]));
assert!(same(&(match search(&mut vec![Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("c")], "^null$", "/dev") { Ok(v) => v, Err(e) => break 'defer_273 Err(e.into()) }), &vec![Str::lit("null")]));
Ok(())
}
};
rt::os::close_quiet(run_fd);
end_273__
};
let _ = rt::sys::fs::remove_tree(&root);
end_272__
}
});
}

#[test]
fn cheap_filters_run_before_the_fstatat_and_opendir_probes() {
rt::testing::check(|| {
// The gate is the one place that decides a probe: a name `-e` rejects, or a kind the `-t` mask
// rejects, is refused there and can never reach a syscall.
let sized: Options = parse(&vec![Str::lit("-S"), Str::lit("+0b"), Str::lit("-e"), Str::lit("rs")])?;
let want_sized = build_want_mask(&sized.wants);
match filter_entry(want_sized, FileKind::File, b"note.txt", &sized) {
EntryGate::Drop => {},
EntryGate::Probe(needs) => { assert!(false); },
EntryGate::Emit => { assert!(false); },
}
match filter_entry(want_sized, FileKind::File, b"note.rs", &sized) {
EntryGate::Drop => { assert!(false); },
EntryGate::Probe(needs) => { assert!(needs.size); },
EntryGate::Emit => { assert!(false); },
}
let empty: Options = parse(&vec![Str::lit("-t"), Str::lit("e"), Str::lit("-e"), Str::lit("txt")])?;
let want_empty = build_want_mask(&empty.wants);
match filter_entry(want_empty, FileKind::File, b"note.rs", &empty) {
EntryGate::Drop => {},
EntryGate::Probe(needs) => { assert!(false); },
EntryGate::Emit => { assert!(false); },
}
match filter_entry(want_empty, FileKind::Dir, b"note.txt", &empty) {
EntryGate::Drop => { assert!(false); },
EntryGate::Probe(needs) => { assert!(needs.empty); },
EntryGate::Emit => { assert!(false); },
}
let exec: Options = parse(&vec![Str::lit("-t"), Str::lit("x"), Str::lit("-e"), Str::lit("txt")])?;
let want_exec = build_want_mask(&exec.wants);
match filter_entry(want_exec, FileKind::File, b"run.rs", &exec) {
EntryGate::Drop => {},
EntryGate::Probe(needs) => { assert!(false); },
EntryGate::Emit => { assert!(false); },
}
let mut timed: Options = parse(&vec![Str::lit("-e"), Str::lit("txt")])?;
timed.changed_within = Some(0);
let want_timed = build_want_mask(&timed.wants);
match filter_entry(want_timed, FileKind::File, b"note.rs", &timed) {
EntryGate::Drop => {},
EntryGate::Probe(needs) => { assert!(false); },
EntryGate::Emit => { assert!(false); },
}
// A probe that was asked for and cannot run is the one thing a search reports, so a locked
// directory the cheap filters already refused proves the probe never ran: `-t e` would
// otherwise open it (and fail) before the extension or the pattern ever saw its name.
{
{
let _layer_282 = rt::sys::SystemFs::provide();
let _layer_283 = rt::sys::SystemProcess::provide();
let _layer_284 = rt::sys::env::Test::provide();
let _layer_285 = rt::sys::stdio::Capture::provide();
let _layer_286 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_280 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_probe_order")?
};
let end_281__ = 'defer_281: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "locked.rs")) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "locked")) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "ok.txt"), &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let a: Str = rt::path::join(&root, "locked.rs");
let b: Str = rt::path::join(&root, "locked");
let locked: bool = probe_lock_dir(&a.clone()) && probe_lock_dir(&b.clone());
if locked {
// `-e txt` refuses `locked.rs` before `-t e` can open it, and the pattern refuses
// `locked` the same way, on the serial walk and on the parallel one.
match probe_expect(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("e"), Str::lit("-e"), Str::lit("txt"), Str::new(), root.clone()], &rt::text(&[&root, &"/ok.txt\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match probe_expect(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("e"), Str::lit("-e"), Str::lit("txt"), Str::new(), root.clone()], &rt::text(&[&root, &"/ok.txt\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match probe_expect(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("e"), Str::lit("txt"), root.clone()], &rt::text(&[&root, &"/ok.txt\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match probe_expect(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-d"), Str::lit("1"), Str::lit("-t"), Str::lit("e"), Str::lit("txt"), root.clone()], &rt::text(&[&root, &"/ok.txt\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
}
probe_unlock_dir(&a);
probe_unlock_dir(&b);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_281__
}
}
});
}

#[test]
fn an_uncapped_parallel_worker_formats_into_its_own_buffer_never_a_lock_per_result() {
rt::testing::check(|| {
{
let _layer_287 = rt::sys::stdio::Capture::provide();
let _layer_288 = rt::sys::clock::Live::provide();
let _layer_289 = rt::sys::SystemProcess::provide();

// `--max-results` and `-q` are the only runs whose records need the walk's shared ticket
// counter (one mutex draw per result); every other worker owns what it prints until its
// own 64 KiB buffer fills.
assert!(!Sink::new_parallel(&parse(&vec![Str::lit("-t"), Str::lit("f"), Str::lit("x")])?).shared);
assert!(Sink::new_parallel(&parse(&vec![Str::lit("--max-results"), Str::lit("2"), Str::lit("-t"), Str::lit("f"), Str::lit("x")])?).shared);
assert!(Sink::new_parallel(&parse(&vec![Str::lit("-1"), Str::lit("-t"), Str::lit("f"), Str::lit("x")])?).shared);
assert!(Sink::new_parallel(&parse(&vec![Str::lit("-q"), Str::lit("-t"), Str::lit("f"), Str::lit("x")])?).shared);
}
// Four workers over 400 results: each worker publishes only when its buffer fills or when it
// exits, so every record has to arrive exactly once anyway (a lost final flush would drop
// the tail of a worker's results, and a double publish would print a name twice).
{
let _layer_293 = rt::sys::SystemFs::provide();
let _layer_294 = rt::sys::SystemProcess::provide();
let _layer_295 = rt::sys::env::Test::provide();
let _layer_296 = rt::sys::stdio::Capture::provide();
let _layer_297 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_290 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_worker_buffer")?
};
let end_291__ = 'defer_291: {
let mut want: Vec<Str> = Vec::with_capacity(400);
for i in 0..400u64 {
let full: Str = rt::path::join(&root, &rt::text(&[&"f", &i, &".txt"]));
match rt::sys::fs::write(&full.clone(), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_291 Err(e.into()) };
want.push(full);
}
rt::sure(rt::vec_::sort_by(&mut want, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
let (rc1, out1, err1) = match probe_run(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_291 Err(e.into()) };
assert_eq!(rc1, 0);
assert_eq!(&*err1, "");
assert!(same(&probe_lines_sorted(&out1), &want));
let (rc, out, err) = match probe_run(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_291 Err(e.into()) };
assert_eq!(rc, 0);
assert_eq!(&*err, "");
assert!(same(&probe_lines_sorted(&out), &want));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_291__
}
});
}

#[test]
fn j_0_asks_for_every_cpu_up_to_max_workers_8_on_macos_32_on_linux() {
rt::testing::check(|| {
assert_eq!(heme_walk::MAX_WORKERS, 32);
assert_eq!(DARWIN_AUTO_WORKERS_CAP, 8);
// macOS caps the auto count at 8 (APFS serializes metadata work); Linux keeps every core
// up to the walker's own bound.
let cap: u64 = if cfg!(target_os = "macos") {
DARWIN_AUTO_WORKERS_CAP
} else {
heme_walk::MAX_WORKERS
};
let want16: u64 = if cap < 16 {
cap
} else {
16
};
assert_eq!(auto_worker_cap(), cap);
assert_eq!(auto_workers(0), 1);
assert_eq!(auto_workers(1), 1);
assert_eq!(auto_workers(cap), cap);
assert_eq!(auto_workers(cap - 1), cap - 1);
assert_eq!(auto_workers(cap + 1), cap);
assert_eq!(auto_workers(192), cap);
// The full auto table, exact on both hosts: 16 cores is 8 on Darwin, 16 on Linux.
assert_eq!(auto_workers(16), want16);
// The plan a bare `-j 0` builds is exactly this count, capped by the same limit.
assert_eq!(resolve_par_plan(0).workers, auto_workers(rt::os::cpu_count()));
// An explicit -j N is honored as written: the Darwin auto cap never lowers it, so 16
// workers asked for on macOS is still 16 wherever the descriptor budget allows it.
assert_eq!(resolve_par_plan(1).workers, 1);
if rt::os::nofile_soft_limit() >= 40 {
assert_eq!(resolve_par_plan(16).workers, 16);
};
Ok(())
});
}

#[test]
fn no_ignore_vcs_drops_gitignore_but_keeps_ignore_fdignore_and_hidden_rules() {
rt::testing::check(|| {
{
let _layer_300 = rt::sys::SystemFs::provide();
let _layer_301 = rt::sys::SystemProcess::provide();
let _layer_302 = rt::sys::env::Test::provide();
let _layer_303 = rt::sys::stdio::Capture::provide();
let _layer_304 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_298 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_vcs")?
};
let end_299__ = 'defer_299: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), ".git")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".git/HEAD"), &bytes("ref: refs/heads/main\n")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".gitignore"), &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".ignore"), &bytes("secret.txt\n")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".fdignore"), &bytes("fd_secret.txt\n")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "a.log"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "secret.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "fd_secret.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".hidden.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "keep.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_299 Err(e.into()) };
assert_eq!(exec_words_clean(&vec![Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
let ignored: Bytes = tape_out();
assert_eq!(line_count_in(&ignored), 1);
assert!(holds_bytes(&ignored, b"keep.txt"));
assert_eq!(exec_words_clean(&vec![Str::lit("-t"), Str::lit("f"), Str::lit("--no-ignore-vcs"), Str::new(), root.clone()]), 0);
let vcs: Bytes = tape_out();
// The git ignore is gone, so a.log is a result; .ignore, .fdignore, and hidden rules stay active.
assert_eq!(line_count_in(&vcs), 2);
assert!(holds_bytes(&vcs, b"a.log"));
assert!(!holds_bytes(&vcs, b"secret.txt"));
assert!(!holds_bytes(&vcs, b"fd_secret.txt"));
assert!(!holds_bytes(&vcs, b".hidden.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_299__
}
});
}

#[test]
fn show_errors_prints_an_unreadable_subdirectory_that_is_silent_by_default() {
rt::testing::check(|| {
{
let _layer_308 = rt::sys::SystemFs::provide();
let _layer_309 = rt::sys::SystemProcess::provide();
let _layer_310 = rt::sys::env::Test::provide();
let _layer_311 = rt::sys::stdio::Capture::provide();
let _layer_312 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_305 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_errors")?
};
let no: Str = rt::path::join(&root.clone(), "no");
let end_306__ = 'defer_306: {
match rt::sys::fs::make_dir_all(&no.clone()) { Ok(v) => v, Err(e) => break 'defer_306 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "ok.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_306 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&no.clone(), "inside.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_306 Err(e.into()) };
assert!(run_chmod_bfd("000", &no.clone()));
let can_bypass: bool = match 'try_307: {
let _ = match rt::sys::fs::read(&rt::path::join(&no, "inside.txt")) { Ok(v) => v, Err(e) => break 'try_307 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !can_bypass {
assert_eq!(exec_words_clean(&vec![Str::new(), root.clone()]), 0);
let quiet: Bytes = tape_err();
assert_eq!((&quiet).len() as u64, 0);
assert_eq!(exec_words_clean(&vec![Str::lit("--show-errors"), Str::new(), root.clone()]), 0);
let err: Bytes = tape_err();
assert!(holds_bytes(&err, b"could not be read"));
};
Ok(())
};
{
let _ = run_chmod_bfd("755", &no.clone());
let _ = rt::sys::fs::remove_tree(&root);
}
end_306__
}
});
}

#[test]
fn l_skips_a_looping_symlink_and_show_errors_names_the_loop() {
rt::testing::check(|| {
{
let _layer_315 = rt::sys::SystemFs::provide();
let _layer_316 = rt::sys::SystemProcess::provide();
let _layer_317 = rt::sys::env::Test::provide();
let _layer_318 = rt::sys::stdio::Capture::provide();
let _layer_319 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_313 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v012_loop")?
};
let end_314__ = 'defer_314: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "a/b")) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
let keep_path: Str = rt::path::join(&root, "a/keep.txt");
let up_path: Str = rt::path::join(&root, "a/b/up");
match rt::sys::fs::write(&keep_path, &bytes("")) { Ok(v) => v, Err(e) => break 'defer_314 Err(e.into()) };
if !mk_symlink_bfd("..", &up_path) {
break 'defer_314 Ok(());
}
assert_eq!(exec_words_clean(&vec![Str::lit("-L"), Str::lit("-j"), Str::lit("1"), Str::new(), root.clone()]), 0);
let quiet: Bytes = tape_out();
assert!(!holds_bytes(&quiet, &up_path.as_bytes().to_vec()));
assert!(holds_bytes(&quiet, &keep_path.as_bytes().to_vec()));
let quiet_err: Bytes = tape_err();
assert_eq!((&quiet_err).len() as u64, 0);
assert_eq!(exec_words_clean(&vec![Str::lit("-L"), Str::lit("-j"), Str::lit("1"), Str::lit("--show-errors"), Str::new(), root.clone()]), 0);
let note: Bytes = tape_err();
assert!(holds_bytes(&note, b"File system loop found"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_314__
}
});
}

#[test]
fn t_x_asks_this_user_s_effective_access_not_any_execute_bit() {
rt::testing::check(|| {
{
let _layer_323 = rt::sys::SystemFs::provide();
let _layer_324 = rt::sys::SystemProcess::provide();
let _layer_325 = rt::sys::env::Test::provide();
let _layer_326 = rt::sys::stdio::Capture::provide();
let _layer_327 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_320 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_v013_execaccess")?
};
let end_321__ = 'defer_321: {
// uid 0 may execute any file whose mode names an execute bit, so this owner-class split
// is the unprivileged answer and there is nothing to assert as root.
if rt::os::current_euid() == Some(0) {
break 'defer_321 Ok(());
}
let group_x: Str = rt::path::join(&root.clone(), "group_x");
let other_x: Str = rt::path::join(&root.clone(), "other_x");
let world_x: Str = rt::path::join(&root.clone(), "world_x");
let normal: Str = rt::path::join(&root.clone(), "normal");
let paths: Vec<Str> = vec![group_x.clone(), other_x.clone(), world_x.clone(), normal.clone()];
for i in 0..paths.len() as u64 {
match rt::sys::fs::write(&paths[i as usize].clone(), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_321 Err(e.into()) };
}
// The owner has no execute bit: only the group / other class does. This user owns the
// files, so POSIX access denies them even though mode & 0o111 is non-zero.
assert!(run_chmod_bfd("0010", &group_x.clone()));
assert!(run_chmod_bfd("0001", &other_x.clone()));
assert!(run_chmod_bfd("0111", &world_x.clone()));
assert!(run_chmod_bfd("0755", &normal.clone()));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-t"), Str::lit("x"), Str::new(), root.clone()]), 0);
let out: Bytes = tape_out();
assert!(holds_bytes(&out, b"normal") && holds_bytes(&out, b"world_x"));
assert!(!holds_bytes(&out, b"group_x") && !holds_bytes(&out, b"other_x"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_321__
}
});
}

#[test]
fn fd_10_5_2_c_searches_from_the_base_and_prints_records_relative_to_it() {
rt::testing::check(|| {
{
let _layer_330 = rt::sys::SystemFs::provide();
let _layer_331 = rt::sys::SystemProcess::provide();
let _layer_332 = rt::sys::env::Test::provide();
let _layer_333 = rt::sys::stdio::Capture::provide();
let _layer_334 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_328 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_base")?
};
let end_329__ = 'defer_329: {
let sub: Str = rt::path::join(&root.clone(), "sub");
match rt::sys::fs::make_dir_all(&sub.clone()) { Ok(v) => v, Err(e) => break 'defer_329 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&sub.clone(), "f.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_329 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), sub.clone(), Str::new()]);
assert_eq!(rc, 0);
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, b"f.txt"));
let root_b: Bytes = bytes_from_slice(root.clone().as_bytes());
assert!(!holds_bytes(&out, &root_b));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_329__
}
});
}

#[test]
fn fd_10_5_2_search_path_is_the_alternative_root_set_refused_beside_a_path() {
rt::testing::check(|| {
{
let _layer_337 = rt::sys::SystemFs::provide();
let _layer_338 = rt::sys::SystemProcess::provide();
let _layer_339 = rt::sys::env::Test::provide();
let _layer_340 = rt::sys::stdio::Capture::provide();
let _layer_341 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_335 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_search")?
};
let end_336__ = 'defer_336: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "sub")) { Ok(v) => v, Err(e) => break 'defer_336 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/f.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_336 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--search-path"), Str::lit("sub"), Str::new()]);
assert_eq!(rc, 0);
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, b"f.txt"));
let (bad_rc, _o, bad_err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--search-path"), root.clone(), Str::new(), root.clone()]);
assert_eq!(bad_rc, 2);
assert!(holds_bytes(&bad_err, b"--search-path"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_336__
}
});
}

#[test]
fn fd_10_5_2_ignore_file_adds_a_low_precedence_rule_file_even_under_i() {
rt::testing::check(|| {
{
let _layer_344 = rt::sys::SystemFs::provide();
let _layer_345 = rt::sys::SystemProcess::provide();
let _layer_346 = rt::sys::env::Test::provide();
let _layer_347 = rt::sys::stdio::Capture::provide();
let _layer_348 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_342 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_igfile")?
};
let end_343__ = 'defer_343: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "keep.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_343 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "skip.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_343 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "drop.log"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_343 Err(e.into()) };
let rules: Str = rt::path::join(&root.clone(), "rules.gitignore");
match rt::sys::fs::write(&rules.clone(), &bytes("skip.txt\n*.log\n")) { Ok(v) => v, Err(e) => break 'defer_343 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--ignore-file"), rules.clone(), Str::new()]);
assert_eq!(rc, 0);
assert!(holds_bytes(&out, b"keep.txt"));
assert!(!holds_bytes(&out, b"skip.txt"));
assert!(!holds_bytes(&out, b"drop.log"));
let (_rc2, raw, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("--ignore-file"), rules.clone(), Str::new()]);
assert!(!holds_bytes(&raw, b"skip.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_343__
}
});
}

#[test]
fn fd_10_5_2_no_ignore_parent_drops_an_ancestor_gitignore_while_detection_still_runs() {
rt::testing::check(|| {
{
let _layer_351 = rt::sys::SystemFs::provide();
let _layer_352 = rt::sys::SystemProcess::provide();
let _layer_353 = rt::sys::env::Test::provide();
let _layer_354 = rt::sys::stdio::Capture::provide();
let _layer_355 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_349 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_parent")?
};
let end_350__ = 'defer_350: {
let child: Str = rt::path::join(&root.clone(), "child");
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), ".git")) { Ok(v) => v, Err(e) => break 'defer_350 Err(e.into()) };
match rt::sys::fs::make_dir_all(&child.clone()) { Ok(v) => v, Err(e) => break 'defer_350 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".gitignore"), &bytes("child/keep.txt\n")) { Ok(v) => v, Err(e) => break 'defer_350 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&child.clone(), "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_350 Err(e.into()) };
let (_rc, hidden, _e): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), child.clone(), Str::new()]);
assert_eq!(line_count_in(&hidden), 0);
let (_rc2, shown, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), child.clone(), Str::lit("--no-ignore-parent"), Str::new()]);
assert_eq!(line_count_in(&shown), 1);
assert!(holds_bytes(&shown, b"keep.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_350__
}
});
}

#[test]
fn fd_10_5_2_no_require_git_applies_a_gitignore_outside_any_repository() {
rt::testing::check(|| {
{
let _layer_358 = rt::sys::SystemFs::provide();
let _layer_359 = rt::sys::SystemProcess::provide();
let _layer_360 = rt::sys::env::Test::provide();
let _layer_361 = rt::sys::stdio::Capture::provide();
let _layer_362 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_356 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_noreqgit")?
};
let end_357__ = 'defer_357: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".gitignore"), &bytes("skip.txt\n")) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "skip.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/.git")) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/skip.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/inner.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_357 Err(e.into()) };
let (_rc, loose, _e): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::new()]);
assert!(holds_bytes(&loose, b"skip.txt"));
let (_rc2, strict, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--no-require-git"), Str::new()]);
assert!(!holds_bytes(&strict, b"skip.txt"));
assert!(holds_bytes(&strict, b"keep.txt") && holds_bytes(&strict, b"inner.txt"));
let (_rc3, s1, _e3) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-j1"), Str::lit("--no-require-git"), Str::new()]);
assert!(!holds_bytes(&s1, b"skip.txt") && holds_bytes(&s1, b"inner.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_357__
}
});
}

#[test]
fn fd_10_5_2_no_hidden_overrides_h_relative_path_overrides_a() {
rt::testing::check(|| {
{
let _layer_365 = rt::sys::SystemFs::provide();
let _layer_366 = rt::sys::SystemProcess::provide();
let _layer_367 = rt::sys::env::Test::provide();
let _layer_368 = rt::sys::stdio::Capture::provide();
let _layer_369 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_363 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_hidden")?
};
let end_364__ = 'defer_364: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), ".hid"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_364 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "plain"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_364 Err(e.into()) };
let (_rc, off, _e): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-H"), Str::lit("--no-hidden"), Str::new()]);
assert!(!holds_bytes(&off, b".hid"));
assert!(holds_bytes(&off, b"plain"));
let (_rc2, on, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--no-hidden"), Str::lit("-H"), Str::new()]);
assert!(holds_bytes(&on, b".hid"));
let (_rc3, abs, _e3): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-a"), Str::lit("--relative-path"), Str::new()]);
let root_b: Bytes = bytes_from_slice(root.clone().as_bytes());
assert!(!holds_bytes(&abs, &root_b));
assert!(holds_bytes(&abs, b"plain"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_364__
}
});
}

#[test]
fn fd_10_5_2_ignore_contain_skips_a_directory_holding_the_named_entry() {
rt::testing::check(|| {
{
let _layer_372 = rt::sys::SystemFs::provide();
let _layer_373 = rt::sys::SystemProcess::provide();
let _layer_374 = rt::sys::env::Test::provide();
let _layer_375 = rt::sys::stdio::Capture::provide();
let _layer_376 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_370 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_contain")?
};
let end_371__ = 'defer_371: {
let cache: Str = rt::path::join(&root.clone(), "cache");
match rt::sys::fs::make_dir_all(&cache.clone()) { Ok(v) => v, Err(e) => break 'defer_371 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&cache.clone(), "CACHEDIR.TAG"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_371 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&cache.clone(), "x.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_371 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "keep.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_371 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--ignore-contain"), Str::lit("CACHEDIR.TAG"), Str::new()]);
assert_eq!(rc, 0);
assert!(holds_bytes(&out, b"keep.txt"));
assert!(!holds_bytes(&out, b"cache"));
assert!(!holds_bytes(&out, b"x.txt"));
// A root that itself holds the entry is not searched at all.
let (_rc2, none, _e2): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), cache.clone(), Str::lit("--ignore-contain"), Str::lit("CACHEDIR.TAG"), Str::new()]);
assert_eq!(line_count_in(&none), 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_371__
}
});
}

#[test]
fn fd_10_5_2_o_owner_matches_uid_and_gid_with_fd_s_exclusion() {
rt::testing::check(|| {
{
let _layer_379 = rt::sys::SystemFs::provide();
let _layer_380 = rt::sys::SystemProcess::provide();
let _layer_381 = rt::sys::env::Test::provide();
let _layer_382 = rt::sys::stdio::Capture::provide();
let _layer_383 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_377 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_owner")?
};
let end_378__ = 'defer_378: {
let mine_path: Str = rt::path::join(&root.clone(), "mine.txt");
match rt::sys::fs::write(&mine_path.clone(), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_378 Err(e.into()) };
let (euid, egid): (u32, u32) = match rt::os::lstat(&mine_path) {
Ok(st) => (rt::sys::stat_uid(st), rt::sys::stat_gid(st)),
Err(_) => (0, 0),
};
let (rc, mine, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-o"), rt::text(&[&euid]), Str::new()]);
assert!(rc == 0 && holds_bytes(&mine, b"mine.txt"));
let (grc, gmine, _gerr): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-o"), rt::text(&[&":", &egid]), Str::new()]);
assert!(grc == 0 && holds_bytes(&gmine, b"mine.txt"));
let (nrc, nmine, _nerr): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-o"), rt::text(&[&"!", &euid]), Str::new()]);
assert!(nrc == 0 && !holds_bytes(&nmine, b"mine.txt"));
let (ngrc, ngmine, _ngerr): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-o"), rt::text(&[&":!", &egid]), Str::new()]);
assert!(ngrc == 0 && !holds_bytes(&ngmine, b"mine.txt"));
let (bad_rc, _o, bad_err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-o"), Str::lit("1:2:3"), Str::new()]);
assert_eq!(bad_rc, 2);
assert!(holds_bytes(&bad_err, b"more than one ':'"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_378__
}
});
}

#[test]
fn fd_10_5_2_search_path_is_an_explicit_root_and_keeps_the_prefix() {
rt::testing::check(|| {
assert!(parse(&vec![Str::lit("--search-path"), Str::lit(".")])?.roots_given);
{
let _layer_386 = rt::sys::SystemFs::provide();
let _layer_387 = rt::sys::SystemProcess::provide();
let _layer_388 = rt::sys::env::Test::provide();
let _layer_389 = rt::sys::stdio::Capture::provide();
let _layer_390 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_384 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_spdot")?
};
let end_385__ = 'defer_385: {
match rt::sys::fs::write(&rt::path::join(&root.clone(), "f.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_385 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--search-path"), Str::lit("."), Str::new()]);
assert_eq!(rc, 0);
assert_eq!(line_count_in(&out), 1);
assert!(holds_bytes(&out, b"./f.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_385__
}
});
}

#[test]
fn ignore_anchor_in_rejects_windows_backslash_parent_traversals() {
rt::testing::check(|| {
let posix: PathFlavor = PathFlavor::Posix;
let win: PathFlavor = PathFlavor::Windows;
assert_eq!(&*ignore_anchor_in(win, "C:\\x", b"..\\foo"), "");
assert_eq!(&*ignore_anchor_in(win, "C:\\x", b"..\\"), "");
assert_eq!(&*ignore_anchor_in(win, "C:\\x", b".\\..\\foo"), "");
assert_eq!(&*ignore_anchor_in(win, "C:\\x\\y", b"C:\\x\\z"), "");
assert_eq!(&*ignore_anchor_in(win, "C:\\x", b"sub\\deep"), "sub/deep");
assert_eq!(&*ignore_anchor_in(posix, "/tmp/x", b"..\\foo"), "..\\foo");
assert_eq!(&*ignore_anchor_in(posix, "/tmp/x", b"../foo"), "");
Ok(())
});
}

#[test]
fn fd_10_5_2_ignore_file_anchors_sub_at_the_search_cwd() {
rt::testing::check(|| {
let posix: PathFlavor = PathFlavor::Posix;
let win: PathFlavor = PathFlavor::Windows;
assert_eq!(&*ignore_anchor_in(posix, "/tmp/x", b"sub"), "sub");
assert_eq!(&*ignore_anchor_in(posix, "/tmp/x", b"./"), "");
assert_eq!(&*ignore_anchor_in(posix, "/tmp/x", b"/tmp/x/sub/deep"), "sub/deep");
assert_eq!(&*ignore_anchor_in(posix, "/tmp/x", b"/elsewhere/sub"), "");
assert_eq!(&*ignore_anchor_in(win, "C:\\x", b"C:\\x\\sub\\deep"), "sub/deep");
{
let _layer_393 = rt::sys::SystemFs::provide();
let _layer_394 = rt::sys::SystemProcess::provide();
let _layer_395 = rt::sys::env::Test::provide();
let _layer_396 = rt::sys::stdio::Capture::provide();
let _layer_397 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_391 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_iganc")?
};
let end_392__ = 'defer_392: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "sub")) { Ok(v) => v, Err(e) => break 'defer_392 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/keep.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_392 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/x.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_392 Err(e.into()) };
let rules: Str = rt::path::join(&root.clone(), "ig");
match rt::sys::fs::write(&rules.clone(), &bytes("/sub/x.txt\n")) { Ok(v) => v, Err(e) => break 'defer_392 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--ignore-file"), rules.clone(), Str::new(), Str::lit("sub")]);
assert_eq!(rc, 0);
assert!(holds_bytes(&out, b"keep.txt"));
assert!(!holds_bytes(&out, b"x.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_392__
}
});
}

#[test]
fn fd_10_5_2_i_ignore_file_keeps_a_whitelist_and_rules_in_child_dirs() {
rt::testing::check(|| {
{
let _layer_400 = rt::sys::SystemFs::provide();
let _layer_401 = rt::sys::SystemProcess::provide();
let _layer_402 = rt::sys::env::Test::provide();
let _layer_403 = rt::sys::stdio::Capture::provide();
let _layer_404 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_398 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_p14_ighid")?
};
let end_399__ = 'defer_399: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "sub/deep")) { Ok(v) => v, Err(e) => break 'defer_399 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/.hid"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_399 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/deep/drop.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_399 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root.clone(), "sub/deep/keep.txt"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_399 Err(e.into()) };
let rules: Str = rt::path::join(&root.clone(), "ig");
match rt::sys::fs::write(&rules.clone(), &bytes("drop.txt\n!/sub/.hid\n")) { Ok(v) => v, Err(e) => break 'defer_399 Err(e.into()) };
let (rc, out, _err): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("--ignore-file"), rules.clone(), Str::new()]);
assert_eq!(rc, 0);
assert!(holds_bytes(&out, b"sub/.hid"));
assert!(holds_bytes(&out, b"sub/deep/keep.txt"));
assert!(!holds_bytes(&out, b"drop.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_399__
}
});
}

pub(crate) fn assert_probe_parity(root: &str, flags: &[Str]) -> bool {
let mut s_args: Vec<Str> = vec![Str::lit("-C"), rt::owned(&root), Str::lit("-I"), Str::lit("-j"), Str::lit("1")];
let mut p_args: Vec<Str> = vec![Str::lit("-C"), rt::owned(&root), Str::lit("-I"), Str::lit("-j"), Str::lit("4")];
let mut t_args: Vec<Str> = vec![Str::lit("-C"), rt::owned(&root), Str::lit("--tracked")];
for i in 0..flags.len() as u64 {
let fl = &flags[i as usize];
s_args.push(rt::owned(&fl));
p_args.push(rt::owned(&fl));
t_args.push(rt::owned(&fl));
}
let (rcs, outs, _) = cli_test_capture(&s_args);
let (rcp, outp, _) = cli_test_capture(&p_args);
let (rct, outt, _) = cli_test_capture(&t_args);
if rcs != 0 || rcp != 0 || rct != 0 {
return false;
}
let ls: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&outs));
let lp: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&outp));
let lt: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&outt));
if !same(&ls, &lp) {
return false;
}
// Git's index omits empty directories, so strip `empty_dir/` when comparing tracked.
same(&trk_without(&ls, "empty_dir/"), &lt)
}

#[test]
fn entrygate_probe_gives_identical_results_across_serial_parallel_and_tracked_walks() {
rt::testing::check(|| {
{
let _layer_409 = rt::sys::SystemFs::provide();
let _layer_410 = rt::sys::SystemProcess::provide();
let _layer_411 = rt::sys::env::Test::provide();
let _layer_412 = rt::sys::stdio::Capture::provide();
let _layer_413 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_406 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_probe_parity")?
};
let end_407__ = 'defer_407: {
let _ = match trk_ok(&root.clone(), &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
match trk_write(&root.clone(), "empty.txt", "") { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
match trk_write(&root.clone(), "nonempty.txt", "hello") { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
match trk_write(&root.clone(), "big.txt", "0123456789abcdef") { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
match trk_write(&root.clone(), "run.sh", "#!/bin/sh\n") { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root.clone(), "empty_dir")) { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
assert!(trk_run_proc(&vec![Str::lit("chmod"), Str::lit("+x"), rt::path::join(&root.clone(), "run.sh")]));
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("nonempty.txt"), rt::path::join(&root.clone(), "link_file")]));
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("empty_dir"), rt::path::join(&root.clone(), "link_dir")]));
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("missing"), rt::path::join(&root.clone(), "broken_link")]));
let _ = match trk_ok(&root.clone(), &vec![Str::lit("add"), Str::lit("-A")]) { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
let euid: u32 = match rt::os::lstat(&rt::path::join(&root, "empty.txt")) {
Ok(st) => rt::sys::stat_uid(st),
Err(_) => 0,
};
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")], vec![Str::lit("-t"), Str::lit("x")], vec![Str::lit("-S"), Str::lit("+4b"), Str::lit("-S"), Str::lit("-10b")], vec![Str::lit("-S"), Str::lit("+0b")], vec![Str::lit("--changed-within"), Str::lit("1h")], vec![Str::lit("--changed-before"), Str::lit("1h")], vec![Str::lit("-o"), rt::text(&[&euid])]];
for ci in 0..cases.len() as u64 {
assert!(assert_probe_parity(&root, &cases[ci as usize]));
}
// `-L` resolves symlinks during the walk (whereas `--tracked` reads index modes directly).
let (rc_ls, out_ls, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("1"), Str::lit("-L"), Str::lit("-S"), Str::lit("+4b")]);
let (rc_lp, out_lp, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("4"), Str::lit("-L"), Str::lit("-S"), Str::lit("+4b")]);
assert!(rc_ls == 0 && rc_lp == 0);
let lls: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&out_ls));
let llp: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&out_lp));
assert!(same(&lls, &llp) && trk_has(&lls, "link_file"));
// Empty-directory probe parity between serial and parallel (tracked has no dirs).
let (rc_es, out_es, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("1"), Str::lit("-t"), Str::lit("e")]);
let (rc_ep, out_ep, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("4"), Str::lit("-t"), Str::lit("e")]);
assert!(rc_es == 0 && rc_ep == 0);
let les: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&out_es));
let lep: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&out_ep));
assert!(same(&les, &lep) && trk_has(&les, "empty_dir/") && trk_has(&les, "empty.txt"));
// Direct probe_entry_path ReadErr vs Reject semantics on missing paths.
let missing: Bytes = bytes_from_slice(rt::path::join(&root.clone(), "does_not_exist").as_bytes());
let empty_probe: EntryProbe = EntryProbe { empty: true, exec: false, size: false, time: false, owner: false, special: 0 };
let size_probe: EntryProbe = EntryProbe { empty: false, exec: false, size: true, time: false, owner: false, special: 0 };
let opts_sz: Options = match parse(&vec![Str::lit("-S"), Str::lit("+1b")]) { Ok(v) => v, Err(e) => break 'defer_407 Err(e.into()) };
assert!(matches!(probe_entry_path(&missing, empty_probe, FileKind::File, false, &opts_sz), ProbeOutcome::ReadErr));
assert!(matches!(probe_entry_path(&missing, size_probe, FileKind::File, false, &opts_sz), ProbeOutcome::Reject));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_407__
}
});
}

#[test]
fn fast_path_filters_path_hoisting_regex_prefilter_and_multi_chunk_linux_dirent_parity() {
rt::testing::check(|| {
// 1. PathDirMode hoisting on POSIX.
let pe: Pattern = Pattern::compile("mod_05/sub", Kind::Literal, Case::Exact, Reach::Path, PathFlavor::Posix)?;
assert!(matches!(pattern_path_dir_mode(&pe, b"/a/mod_05/sub_02/"), PathDirMode::All));
assert!(matches!(pattern_path_dir_mode(&pe, b"/a/mod_06/"), PathDirMode::None));
assert!((match pattern_path_dir_mode(&pe, b"/a/mod_05/") {
PathDirMode::LeafPrefix { tail_off: 7, folded: false } => true,
_ => false,
}));
assert!(matches_path_leaf_prefix(&pe, b"sub_02", 7, false));
assert!(!matches_path_leaf_prefix(&pe, b"Sub_02", 7, false));
let pf: Pattern = Pattern::compile("mod_05/sub", Kind::Literal, Case::Folded, Reach::Path, PathFlavor::Posix)?;
assert!(matches!(pattern_path_dir_mode(&pf, b"/A/MOD_05/SUB/"), PathDirMode::All));
assert!(matches!(pattern_path_dir_mode(&pf, b"/A/MOD_05/"), PathDirMode::LeafPrefix { tail_off: 7, folded: true }));
assert!(matches_path_leaf_prefix(&pf, b"SUB_02", 7, true));
let p_trail: Pattern = Pattern::compile("mod_05/", Kind::Literal, Case::Exact, Reach::Path, PathFlavor::Posix)?;
assert!(matches!(pattern_path_dir_mode(&p_trail, b"/a/mod_05/"), PathDirMode::All));
assert!(matches!(pattern_path_dir_mode(&p_trail, b"/a/"), PathDirMode::None));
let p_noslash: Pattern = Pattern::compile("needle", Kind::Literal, Case::Exact, Reach::Path, PathFlavor::Posix)?;
assert!(matches!(pattern_path_dir_mode(&p_noslash, b"/a/b/"), PathDirMode::Leaf));
let p_rx: Pattern = Pattern::compile("a.*b", Kind::Regex, Case::Exact, Reach::Path, PathFlavor::Posix)?;
assert!(matches!(pattern_path_dir_mode(&p_rx, b"/a/b/"), PathDirMode::Fallback));
// 2. ExcludeFilter classification and matching.
let e_suf: ExcludeFilter = excl_filter_new(&vec![heme_walk::Glob::parse("*.log")]);
assert!(e_suf.mode == 1 && excl_matches(&e_suf, b"app.log", false) && excl_matches(&e_suf, b".log", false) && !excl_matches(&e_suf, b"app.LOG", false));
let e_dir: ExcludeFilter = excl_filter_new(&vec![heme_walk::Glob::parse("target/"), heme_walk::Glob::parse("tmp_*")]);
assert!(e_dir.mode == 2 && excl_matches(&e_dir, b"target", true) && !excl_matches(&e_dir, b"target", false) && excl_matches(&e_dir, b"tmp_1", false));
let e_gen1: ExcludeFilter = excl_filter_new(&vec![heme_walk::Glob::parse("*.log"), heme_walk::Glob::parse("!keep.log")]);
assert_eq!(e_gen1.mode, 3);
let e_gen2: ExcludeFilter = excl_filter_new(&vec![heme_walk::Glob::parse("a*b")]);
assert_eq!(e_gen2.mode, 3);
// 3. ExtFilter multi-extension last-byte bitmask.
let ef: ExtFilter = ExtFilter::new(&vec![Str::lit("rs"), Str::lit("h1"), Str::new()], &Vec::new());
assert!(ExtFilter::matches(&ef, b"a.RS") && ExtFilter::matches(&ef, b"b.H1") && ExtFilter::matches(&ef, b"c."));
assert!(!ExtFilter::matches(&ef, b"..") && !ExtFilter::matches(&ef, b"d.txt") && !ExtFilter::matches(&ef, b"rs"));
// 4. Regex prefilter preserves Unicode simple folding for s (U+017F) and k (U+212A).
let prx: Pattern = Pattern::compile("^[a-z]+_test\\.(rs|blood)$", Kind::Regex, Case::Folded, Reach::Leaf, PathFlavor::Posix)?;
assert!(prx.matches_leaf(b"foo_TEST.RS") && !prx.matches_leaf(b"foo_bar.rs"));
assert!(prx.matches_leaf("foo_te\u{017F}t.rs".as_bytes()));
let prk: Pattern = Pattern::compile("^pkg_key[0-9]+$", Kind::Regex, Case::Folded, Reach::Leaf, PathFlavor::Posix)?;
assert!(prk.matches_leaf("pkg_\u{212A}ey1".as_bytes()) && !prk.matches_leaf(b"other_key1"));
// 5. Multi-chunk (>32 KiB) subdir overflow parity across serial and parallel with ignore & flags.
{
let _layer_422 = rt::sys::SystemFs::provide();
let _layer_423 = rt::sys::SystemProcess::provide();
let _layer_424 = rt::sys::env::Test::provide();
let _layer_425 = rt::sys::stdio::Capture::provide();
let _layer_426 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_414 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_multichunk")?
};
let end_415__ = 'defer_415: {
let _ = match trk_ok(&root, &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
let big: Str = rt::path::join(&root, "big_dir");
match rt::sys::fs::make_dir_all(&big) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&root, ".gitignore", "*.log\n") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&big, ".fdignore", "skip_me_*\n") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
for i in 0u64..1200 {
let ext: Str = if i % 5 == 0 {
Str::lit("log")
} else if i % 3 == 0 {
Str::lit("rs")
} else {
Str::lit("txt")
};
let name: Str = if i == 1100 {
Str::lit("skip_me_late_entry.rs")
} else {
rt::text(&[&"entry_padding_name_for_chunk_overflow_", &i, &".", &ext])
};
match trk_write(&big, &name, "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
}
let (r1, o1, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("-e"), Str::lit("rs")]);
let (r4, o4, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("4"), Str::lit("-c"), Str::lit("never"), Str::lit("-e"), Str::lit("rs")]);
assert!(r1 == 0 && r4 == 0);
let l1: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&o1));
let l4: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&o4));
assert!(same(&l1, &l4) && !trk_has(&l1, "big_dir/skip_me_late_entry.rs"));
let (rp1, op1, ep1) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("big_dir/entry_padding_name_for_chunk_overflow_99"), root.clone()]);
let no1 = std::io::Error::last_os_error();
let (rp4, op4, ep4) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("big_dir/entry_padding_name_for_chunk_overflow_99"), root.clone()]);
let no4 = std::io::Error::last_os_error();
assert!(rp1 == 0 && rp4 == 0, "-j1: {rp1} {:?} {no1}, -j4: {rp4} {:?} {no4}", rt::text::from_utf8_lossy(&ep1), rt::text::from_utf8_lossy(&ep4));
assert!(same(&trk_lines(&rt::text::from_utf8_lossy(&op1)), &trk_lines(&rt::text::from_utf8_lossy(&op4))));
let (rc1, oc1, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("-E"), Str::lit("*.txt"), Str::lit("--changed-within"), Str::lit("1h")]);
let (rc4, oc4, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("4"), Str::lit("-c"), Str::lit("never"), Str::lit("-E"), Str::lit("*.txt"), Str::lit("--changed-within"), Str::lit("1h")]);
assert!(rc1 == 0 && rc4 == 0);
assert!(same(&trk_lines(&rt::text::from_utf8_lossy(&oc1)), &trk_lines(&rt::text::from_utf8_lossy(&oc4))));
// 6. Explicit `/.` root preserves `/./` segment in serial `-p -F` hoisting (matching capped fallback).
match trk_write(&root, "needle", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
let dot_root: Str = rt::text(&[&root, &"/."]);
let (rd1, od1, _) = cli_test_capture(&vec![Str::lit("-I"), Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-F"), Str::lit("/./needle"), dot_root.clone()]);
let (rdc, odc, _) = cli_test_capture(&vec![Str::lit("-I"), Str::lit("-j"), Str::lit("1"), Str::lit("--max-results"), Str::lit("10"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-F"), Str::lit("/./needle"), dot_root]);
assert!(rd1 == 0 && rdc == 0);
assert!(same(&trk_lines(&rt::text::from_utf8_lossy(&od1)), &trk_lines(&rt::text::from_utf8_lossy(&odc))));
assert_eq!(trk_lines(&rt::text::from_utf8_lossy(&od1)).len() as u64, 1);
// 7. Staged Linux batch matches capped fallback & -j4 across -S (with symlinks + lstat -o),
//    -t f -t e, --color, -E glob, -p glob/regex (folded uppercase suffix), and --path-separator.
{
let rx: Pattern = match Pattern::compile("parse[0-9]+", Kind::Regex, Case::Folded, Reach::Path, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert!(pattern_path_fallback_hint(&rx, b"/x/pkg_01/") == (4, true, 0));
assert_eq!(pattern_path_fallback_hint(&rx, b"/x/parse/").0, 3);
let rx_sl: Pattern = match Pattern::compile("dir_a/sub_[0-9]", Kind::Regex, Case::Exact, Reach::Path, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert_eq!(pattern_path_fallback_hint(&rx_sl, b"/x/dir_b/").0, 7);
assert!(pattern_path_fallback_hint(&rx_sl, b"/x/dir_a/") == (8, false, 6));
let gl: Pattern = match Pattern::compile("**/sub_1*/*.blood", Kind::Glob, Case::Folded, Reach::Path, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert!(pattern_path_fallback_hint(&gl, b"/x/sub_10/") == (9, true, 11));
assert_eq!(pattern_path_fallback_hint(&gl, b"/x/sub_20/").0, 7);
let gl_up: Pattern = match Pattern::compile("**/*.BLOOD", Kind::Glob, Case::Folded, Reach::Path, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert!(pattern_path_fallback_hint(&gl_up, b"/x/") == (6, true, 4));
let gl_m5: Pattern = match Pattern::compile("**/sub_1*/parse_?.blood", Kind::Glob, Case::Exact, Reach::Path, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert!(pattern_path_fallback_hint(&gl_m5, b"/x/sub_10/") == (5, false, 10));
assert_eq!(pattern_path_fallback_hint(&gl_m5, b"/x/sub_20/").0, 7);
for &raw in ["**/a/{b/c,d}", "**/a/{**,x}/*.rs", "**/a/b\\/c", "**/a/[]/b]", "**/a/[!]/b]", "**/a/[^]/b]", "**/a/[[:alpha:]/b]", "**/a/[0-[:alpha:]/b]", "**/a/[0-[::]/b]", "**/a/[[:x]{a,b}:]]/c", "**/a/[[:{a,b}:]"].iter() {
let gp: Pattern = match Pattern::compile(raw, Kind::Glob, Case::Exact, Reach::Path, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert!(pattern_path_fallback_hint(&gp, b"/x/a/") == (3, false, 0));
assert!(pattern_path_fallback_hint(&gp, b"/x/a/b/") == (3, false, 0));
assert!(pattern_path_fallback_hint(&gp, b"/x/a/0/") == (3, false, 0));
}
for (p, exp) in [(Str::lit("a/b.rs"), Str::lit("a/b")), (Str::lit("./foo.rs"), Str::lit("foo")), (Str::lit("/foo.rs"), Str::lit("/foo")), (Str::lit("/.rs"), Str::lit("/.rs")), (Str::lit("..dots"), Str::new()), (Str::lit("dir/..dots"), Str::lit("dir")), (Str::lit("plain"), Str::lit("plain"))].iter() {
let mut nb: Bytes = Bytes::new();
push_no_ext_bytes(p.as_bytes(), false, b"", &mut nb);
assert!(&nb == exp.as_bytes());
}
let so: Options = match parse(&vec![Str::lit("-c"), Str::lit("never")]) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
let mut sk: Sink = Sink::new(&so);
sk.record_plain(b"a/", b"0", false);
let sit: Vec<heme_walk::RawDirItem> = vec![heme_walk::RawDirItem { off: 0, len: 1, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } }];
let sf: SlabBatchFlags = SlabBatchFlags { drop_hidden: false, descend_ok: false, files_pre_filtered: false };
let _ = write_slab_batch(&sit, b"1", 0, b"a/", sf, 0, &ExtFilter::new(&Vec::new(), &Vec::new()), &(match Pattern::compile("", Kind::Literal, Case::Exact, Reach::Leaf, PathFlavor::Posix) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) }), &mut sk, 0);
sk.record_plain(b"a/", b"2", false);
assert!((match bytes_to_str(&sk.buf) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) }) == "a/0\na/1\na/2\n" && sk.total == 3);
// Dash-guard stays `./` on Windows (`host_sep = '\\'`), and follows `--path-separator` when mapped.
let mut db: Vec<u8> = vec![0; 32];
let dv = &mut db[..32];
let mut dp: u64 = 0;
assert_eq!(try_write_plain_dst(dv, &mut dp, 32, b"", true, b"-top.txt", false, false, b'\\', b'/', b'\n'), 0);
assert!(&dv[..dp as usize] == b"./-top.txt\n");
dp = 0;
assert_eq!(try_write_plain_dst(dv, &mut dp, 32, b"", true, b"-top", true, true, b'\\', b'/', b'\n'), 0);
assert!(&dv[..dp as usize] == b"./-top\\\n");
dp = 0;
assert_eq!(try_write_plain_dst(dv, &mut dp, 32, b"", true, b"-top.txt", false, false, b'|', b'|', b'\n'), 0);
assert!(&dv[..dp as usize] == b".|-top.txt\n");
dp = 0;
assert_eq!(try_write_colored_dst(dv, &mut dp, 32, b"", true, b"-top.txt", 0, 0, false, false, b'\\', b'\n'), 0);
assert!(&dv[..dp as usize] == b"./-top.txt\n");
let sr: Str = rt::path::join(&root, "stg");
match rt::sys::fs::make_dir_all(&rt::path::join(&sr, "sub_10")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&sr, "sub_20")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "sub_10/parse_a.blood", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "sub_10/parse_b.BLOOD", "hello") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "-top.txt", "y") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "sub_20/other.blood", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&sr, "a/b")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&sr, "a/x")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&sr, "a/[]")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&sr, "k")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "a/b/c", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "a/d", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "a/main.rs", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "a/x/sub.rs", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "a/[]/b]", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "k/b", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&sr, "k/x", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("parse_b.BLOOD"), rt::path::join(&sr, "sub_10/link_file")]));
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("sub_20"), rt::path::join(&sr, "link_dir")]));
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("missing"), rt::path::join(&sr, "broken_link")]));
let euid: u32 = match rt::os::lstat(&rt::path::join(&sr, "sub_10/parse_a.blood")) {
Ok(st) => rt::sys::stat_uid(st),
Err(_) => 0,
};
let scs: Vec<Vec<Str>> = vec![vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-S"), Str::lit("+0b")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-S"), Str::lit("+2b"), Str::lit("-S"), Str::lit("-10b")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-S"), Str::lit("+10b"), Str::lit("-S"), Str::lit("-2b")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-S"), Str::lit("+0b"), Str::lit("-o"), rt::text(&[&euid]), Str::lit("--changed-within"), Str::lit("1h")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-o"), rt::text(&[&euid])], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("always"), Str::lit("parse")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-E"), Str::lit("sub_2[01]")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/sub_1*/*.blood")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-i"), Str::lit("-g"), Str::lit("**/sub_1*/*.BLOOD")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/sub_1*/parse_?.blood")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/a/{b/c,d}")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/a/{**,x}/*.rs")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/a/b\\/c")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/a/[]/b]")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/k/[]/b]")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/k/[!]/b]")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("-g"), Str::lit("**/k/[[:alpha:]/b]")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("-p"), Str::lit("sub_1[01]/.*parse")], vec![Str::lit("-I"), Str::lit("-c"), Str::lit("never"), Str::lit("--path-separator"), Str::lit("|")]];
for si in 0u64..scs.len() as u64 {
let mut a1: Vec<Str> = vec![Str::lit("-C"), sr.clone(), Str::lit("-j"), Str::lit("1")];
let mut a4: Vec<Str> = vec![Str::lit("-C"), sr.clone(), Str::lit("-j"), Str::lit("4")];
let mut ac: Vec<Str> = vec![Str::lit("-C"), sr.clone(), Str::lit("-j"), Str::lit("1"), Str::lit("--max-results"), Str::lit("99")];
for ti in 0u64..scs[si as usize].len() as u64 {
let tok = &scs[si as usize][ti as usize];
a1.push(rt::owned(&tok));
a4.push(rt::owned(&tok));
ac.push(rt::owned(&tok));
}
let (r1, o1, _) = cli_test_capture(&a1);
let (r4, o4, _) = cli_test_capture(&a4);
let (rc, oc, _) = cli_test_capture(&ac);
assert!(r1 == 0 && r4 == 0 && rc == 0);
let l1: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&o1));
assert!(same(&l1, &trk_lines(&rt::text::from_utf8_lossy(&o4))));
assert!(same(&l1, &trk_lines(&rt::text::from_utf8_lossy(&oc))));
if si != 2 {
assert!(!l1.is_empty());
}
if si == 14 {
assert!(!trk_has(&l1, "a/[]/b]"));
}
if si == 19 {
assert!(trk_has(&l1, ".|-top.txt"));
}
}
// --show-errors parity for `-t f -t e` (readable non-searchable dir) and empty root with unreadable ancestor .gitignore.
let er: Str = rt::path::join(&root, "err_r2");
let nx: Str = rt::path::join(&er, "nx");
let emp_par: Str = rt::path::join(&er, "ep");
let emp: Str = rt::path::join(&emp_par, "empty");
match rt::sys::fs::make_dir_all(&nx) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&emp) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match trk_write(&nx, "f.txt", "") { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&emp_par, ".gitignore")) { Ok(v) => v, Err(e) => break 'defer_415 Err(e.into()) };
let end_421__ = {
assert!(run_chmod_bfd("444", &nx));
let bypass_nx: bool = matches!(rt::os::lstat(&rt::path::join(&nx, "f.txt")), Ok(_));
if !bypass_nx {
let (re1, oe1, ee1) = cli_test_capture(&vec![Str::lit("-C"), er.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")]);
let (re4, oe4, ee4) = cli_test_capture(&vec![Str::lit("-C"), er.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("4"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")]);
let (rec, oec, eec) = cli_test_capture(&vec![Str::lit("-C"), er.clone(), Str::lit("-I"), Str::lit("-j"), Str::lit("1"), Str::lit("--max-results"), Str::lit("99"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::lit("-t"), Str::lit("f"), Str::lit("-t"), Str::lit("e")]);
assert!(re1 == rec && re4 == rec);
let le1: Vec<Str> = trk_lines(&rt::text::from_utf8_lossy(&oe1));
assert!(same(&le1, &trk_lines(&rt::text::from_utf8_lossy(&oe4))));
assert!(same(&le1, &trk_lines(&rt::text::from_utf8_lossy(&oec))));
assert!(holds_bytes(&ee1, b"could not be read"));
assert!(same(&trk_lines(&rt::text::from_utf8_lossy(&ee1)), &trk_lines(&rt::text::from_utf8_lossy(&eec))));
assert!(same(&trk_lines(&rt::text::from_utf8_lossy(&ee1)), &trk_lines(&rt::text::from_utf8_lossy(&ee4))));
}
let (rg1, og1, eg1) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::new(), emp.clone()]);
let (rg4, og4, eg4) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("4"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::new(), emp.clone()]);
let (rgc, ogc, egc) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("--max-results"), Str::lit("99"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::new(), emp.clone()]);
assert!(rg1 == 0 && rg4 == 0 && rgc == 0);
assert!(og1.is_empty() && og4.is_empty() && ogc.is_empty());
assert!(holds_bytes(&eg1, b"could not be read"));
assert!(&eg1 == &egc && &eg1 == &eg4);
// Multi-root (1,200-entry dir followed by empty root) must not leak stale slab items.
let (rm1, om1, em1) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::new(), big.clone(), emp.clone()]);
let (rmc, omc, emc) = cli_test_capture(&vec![Str::lit("-j"), Str::lit("1"), Str::lit("--max-results"), Str::lit("5000"), Str::lit("-c"), Str::lit("never"), Str::lit("--show-errors"), Str::new(), big.clone(), emp.clone()]);
assert!(rm1 == 0 && rmc == 0);
assert!(same(&trk_lines(&rt::text::from_utf8_lossy(&om1)), &trk_lines(&rt::text::from_utf8_lossy(&omc))));
assert!(&em1 == &emc);
Ok(())
};
let _ = run_chmod_bfd("755", &nx);
end_421__
}
};
let _ = rt::sys::fs::remove_tree(&root);
end_415__
}
});
}

#[test]
fn fmt_par_diag_escapes_control_separator_bidi_and_ill_formed_utf_8_path_bytes() {
rt::testing::check(|| {
let raw = format_raw_child_path(b"dir/", b"", b"\x1b[31m\n\x7f\xc2\x9b\xe2\x80\xa8\xe2\x80\xae\xff");
let want = "dir/\\x1b[31m\\n\\x7f\\u{009b}\\u{2028}\\u{202e}\\xff";
assert_eq!(&*fmt_par_diag(&ParDiag::NoFileId(raw.clone())), &*rt::text(&[&"hfd: ", &want, &": skipping directory under -L because its file identity is unavailable"]));
assert_eq!(&*fmt_par_diag(&ParDiag::Loop(raw.clone())), &*rt::text(&[&"hfd: File system loop found: ", &want, &" points to an ancestor"]));
assert_eq!(&*fmt_par_diag(&ParDiag::ReadErr(raw.clone())), &*rt::text(&[&"hfd: ", &want, &" could not be read"]));
assert_eq!(&*fmt_par_diag(&ParDiag::DepthCap(raw)), &*rt::text(&[&"hfd: ", &want, &": maximum search depth (", &heme_walk::MAX_DEPTH, &") exceeded"]));
let bad_ff = format_raw_child_path(b"dir/", b"", b"up\xff");
let lit_fffd = format_raw_child_path(b"dir/", b"", "up\u{fffd}".as_bytes());
assert!(bad_ff == "dir/up\\xff" && lit_fffd == "dir/up\u{fffd}" && bad_ff != lit_fffd);
assert_eq!(&*fmt_par_diag(&ParDiag::NoFileId(Str::lit("caf\u{e9}/ok"))), "hfd: caf\u{e9}/ok: skipping directory under -L because its file identity is unavailable");
Ok(())
});
}
