//! `apps/bfd/tracked_tests.blood`.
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
use crate::tests_walk::*;

/// The `git` program: `GIT` when set, otherwise `git` from `PATH`.
pub fn trk_git_program() -> Str {
rt::sys::env::var("GIT").unwrap_or_else(|| Str::lit("git"))
}

/// The environment for `git`, without the settings of the user and the machine: a commit must not ask for the key of whoever runs the
/// tests, or run their hooks.
pub fn plain_git_env() -> Vec<Str> {
let mut env: Vec<Str> = std::env::vars_os()
.filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
.filter(|(k, _)| !k.starts_with("GIT_"))
.map(|(k, v)| rt::text(&[&k.as_str(), &"=", &v.as_str()]))
.collect();
for one in ["GIT_CONFIG_NOSYSTEM=1", "GIT_CONFIG_SYSTEM=/dev/null", "GIT_CONFIG_GLOBAL=/dev/null", "GIT_TERMINAL_PROMPT=0"] {
env.push(Str::lit(one));
}
env
}

/// Runs git in `dir`, answering its output whether it succeeded or not.
pub fn trk_git(dir: &str, words: &Vec<Str>) -> Result<Output, IoError> {
let mut cmd: Command = rt::sys::command(&trk_git_program());
cmd.env = Some(plain_git_env());
rt::sys::arg(&mut cmd, "-C");
rt::sys::arg(&mut cmd, dir);
for w in words.iter() {
rt::sys::arg(&mut cmd, w);
}
rt::sys::process::run_status(&cmd)
}

/// The exit code of an output's status, `None` for a signal or an unknown status.
pub fn trk_exit(status: Exit) -> Option<u8> {
match status {
Exit::Code(code) => Some(code),
Exit::Signal(..) => None,
Exit::Unknown => None,
}
}

/// Runs git and asserts a zero exit, printing stderr when it did not.
pub fn trk_ok(dir: &str, words: &Vec<Str>) -> Result<Output, IoError> {
let out: Output = trk_git(dir, words)?;
if trk_exit(out.status) != Some(0) {
rt::sys::stdio::eprintln(&rt::text(&[&"git failed: ", &out.stderr]));
}
assert!(trk_exit(out.status) == Some(0));
Ok(out)
}

/// Writes `text` to `dir/rel`, creating the parent directories.
pub fn trk_write(dir: &str, rel: &str, text: &str) -> Result<(), IoError> {
let path: Str = rt::path::join(dir, rel);
let parent: Str = rt::path::parent(&path.clone()).unwrap_or_else(|_| rt::owned(&dir));
rt::sys::fs::make_dir_all(&parent)?;
rt::sys::fs::write(&path, &text.as_bytes().to_vec())
}

/// Runs one program to completion, answering whether it exited zero.
pub fn trk_run_proc(words: &Vec<Str>) -> bool {
let mut cmd: Command = rt::sys::command(&words[0].clone());
for i in 1..words.len() as u64 {
rt::sys::arg(&mut cmd, &words[i as usize].clone());
}
match 'try_3: {
let out: Output = match rt::sys::process::run_status(&cmd) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(trk_exit(out.status) == Some(0))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

/// `text`'s non-empty lines, sorted, so a comparison reads as a set.
pub fn trk_lines(text: &str) -> Vec<Str> {
let all: Vec<Str> = rt::text::split(text, "\n");
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if !all[i as usize].is_empty() {
out.push(all[i as usize].clone());
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
out
}

/// `text`'s lines with `prefix` and its separator cut off each, sorted: a root's records as the
/// repository names them.
pub fn trk_below(text: &str, prefix: &str) -> Vec<Str> {
let all: Vec<Str> = rt::text::split(text, "\n");
let cut: u64 = prefix.len() as u64 + 1;
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if all[i as usize].len() as u64 > cut {
out.push(norm_test_path(Str::from(&all[i as usize][cut as usize..all[i as usize].len()])));
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
out
}

/// The lines of `all` with `drop` removed, stable.
pub fn trk_without(all: &Vec<Str>, drop: &str) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
for i in 0..all.len() as u64 {
if all[i as usize] != *drop {
out.push(all[i as usize].clone());
}
}
out
}

/// Whether `all` names `want`.
pub fn trk_has(all: &Vec<Str>, want: &str) -> bool {
for i in 0..all.len() as u64 {
if all[i as usize] == *want {
return true;
}
}
false
}

/// A repository with tracked files three levels deep, a `.gitignore`, an ignored file and an
/// un-ignored untracked file, staged so the index names four paths.
pub fn trk_seed(repo: &str) -> Result<(), IoError> {
let _ = trk_ok(repo, &vec![Str::lit("init"), Str::lit("-q")])?;
trk_write(repo, "a.txt", "a\n")?;
trk_write(repo, "sub/b.rs", "bb\n")?;
trk_write(repo, "sub/deep/c.txt", "ccc\n")?;
trk_write(repo, ".gitignore", "*.log\n")?;
trk_write(repo, "ignored.log", "log\n")?;
trk_write(repo, "stray.txt", "stray\n")?;
let _ = trk_ok(repo, &vec![Str::lit("add"), Str::lit("-A")])?;
// `stray.txt` leaves the index again (`ignored.log` never entered it), so the index names
// exactly the four paths `git ls-files` prints.
let _ = trk_ok(repo, &vec![Str::lit("rm"), Str::lit("--cached"), Str::lit("-q"), Str::lit("stray.txt")])?;
Ok(())
}

/// A repository whose index names files under `dir`, `dir/deep`, `other` and the root itself, so
/// an `-E` rule naming a directory can be judged against the walk that prunes it.
pub fn trk_seed_dirs(repo: &str) -> Result<(), IoError> {
let _ = trk_ok(repo, &vec![Str::lit("init"), Str::lit("-q")])?;
trk_write(repo, "dir/a.txt", "a\n")?;
trk_write(repo, "dir/deep/b.txt", "b\n")?;
trk_write(repo, "other/c.txt", "c\n")?;
trk_write(repo, "top.txt", "t\n")?;
let _ = trk_ok(repo, &vec![Str::lit("add"), Str::lit("-A")])?;
Ok(())
}

/// Whether `-E glob` leaves the walk and `--tracked` with the same files under `root`, neither
/// holding a file from the `dir/` subtree and both keeping `top.txt`. A rule naming a directory
/// prunes it in a walk, and a tracked listing never yields that directory, so the entry's own
/// name and every ancestor directory's name are both judged — with the scratch reset between
/// checks, so no pattern reads a previous entry's joined path.
pub fn trk_excl_parity(glob: &str, root: &str) -> Result<bool, rt::OneOf2<IoError, Malformed>> {
rt::sys::stdio::Capture::clear_stdout();
if exec_words(&vec![Str::lit("-t"), Str::lit("f"), Str::lit("-E"), rt::owned(&glob), Str::new(), rt::owned(&root)]) != 0 {
return Ok(false);
}
let walked: Vec<Str> = trk_below(&rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf2::B)?, &rt::owned(&root));
rt::sys::stdio::Capture::clear_stdout();
if exec_words(&vec![Str::lit("--tracked"), Str::lit("-t"), Str::lit("f"), Str::lit("-E"), rt::owned(&glob), Str::new(), rt::owned(&root)]) != 0 {
return Ok(false);
}
let tracked: Vec<Str> = trk_below(&rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf2::B)?, &rt::owned(&root));
if !same(&tracked, &walked) {
return Ok(false);
}
if trk_has(&tracked, "dir/a.txt") || trk_has(&tracked, "dir/deep/b.txt") {
return Ok(false);
}
Ok(trk_has(&tracked, "top.txt"))
}

#[test]
fn tracked_lists_exactly_what_git_ls_files_names_no_untracked_file_ignored_or_not() {
rt::testing::check(|| {
{
let _layer_10 = rt::sys::SystemFs::provide();
let _layer_11 = rt::sys::SystemProcess::provide();
let _layer_12 = rt::sys::env::Test::provide();
let _layer_13 = rt::sys::stdio::Capture::provide();
let _layer_14 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_8 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_ls")?
};
let end_9__ = 'defer_9: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
// A staged intent-to-add entry has no worktree copy of its blob but is still tracked.
match trk_write(&root, "new.txt", "n\n") { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let _ = match trk_ok(&root, &vec![Str::lit("add"), Str::lit("-N"), Str::lit("new.txt")]) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let listed: Vec<Str> = trk_lines(&(match trk_ok(&root, &vec![Str::lit("ls-files")]) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) }).stdout);
assert!(trk_has(&listed, "new.txt"));
assert!(trk_has(&listed, ".gitignore"));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::new(), root.clone()]), 0);
let all: Vec<Str> = trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) }), &root.clone());
assert!(same(&all, &listed));
assert!(!trk_has(&all, "stray.txt"));
assert!(!trk_has(&all, "ignored.log"));
// `-H` off: the dot-entry goes, everything else stays.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::new(), root.clone()]), 0);
let shown: Vec<Str> = trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) }), &root.clone());
assert!(same(&shown, &trk_without(&rt::clone_vec(&listed), ".gitignore")));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_9__
}
});
}

#[test]
fn tracked_applies_e_d_min_depth_exact_depth_and_a_path_pattern() {
rt::testing::check(|| {
{
let _layer_17 = rt::sys::SystemFs::provide();
let _layer_18 = rt::sys::SystemProcess::provide();
let _layer_19 = rt::sys::env::Test::provide();
let _layer_20 = rt::sys::stdio::Capture::provide();
let _layer_21 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_15 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_filters")?
};
let end_16__ = 'defer_16: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-e"), Str::lit("rs"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) }), &root.clone()), &vec![Str::lit("sub/b.rs")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-d"), Str::lit("1"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) }), &root.clone()), &vec![Str::lit(".gitignore"), Str::lit("a.txt")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("--min-depth"), Str::lit("2"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) }), &root.clone()), &vec![Str::lit("sub/b.rs"), Str::lit("sub/deep/c.txt")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("--exact-depth"), Str::lit("2"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) }), &root.clone()), &vec![Str::lit("sub/b.rs")]));
// A leaf pattern never reaches a directory name; `-p` does.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-p"), Str::lit("deep/"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) }), &root.clone()), &vec![Str::lit("sub/deep/c.txt")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-E"), Str::lit("*.rs"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_16 Err(e.into()) }), &root.clone()), &vec![Str::lit(".gitignore"), Str::lit("a.txt"), Str::lit("sub/deep/c.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_16__
}
});
}

#[test]
fn tracked_from_a_subdirectory_lists_that_subtree_named_under_the_root_given() {
rt::testing::check(|| {
{
let _layer_24 = rt::sys::SystemFs::provide();
let _layer_25 = rt::sys::SystemProcess::provide();
let _layer_26 = rt::sys::env::Test::provide();
let _layer_27 = rt::sys::stdio::Capture::provide();
let _layer_28 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_22 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_sub")?
};
let end_23__ = 'defer_23: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_23 Err(e.into()) };
let sub: Str = rt::path::join(&root, "sub");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::new(), sub.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_23 Err(e.into()) }), &sub.clone()), &vec![Str::lit("b.rs"), Str::lit("deep/c.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_23__
}
});
}

#[test]
fn tracked_reads_only_the_index_a_deleted_path_still_lists_until_a_filter_stats_it() {
rt::testing::check(|| {
{
let _layer_31 = rt::sys::SystemFs::provide();
let _layer_32 = rt::sys::SystemProcess::provide();
let _layer_33 = rt::sys::env::Test::provide();
let _layer_34 = rt::sys::stdio::Capture::provide();
let _layer_35 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_29 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_del")?
};
let end_30__ = 'defer_30: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
match rt::sys::fs::remove(&rt::path::join(&root, "sub/b.rs")) { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
// The index still names it, and plain `--tracked` never asks the worktree.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::new(), root.clone()]), 0);
let all: Vec<Str> = trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) }), &root.clone());
assert!(trk_has(&all, "sub/b.rs"));
// `-S` asks the worktree, so a missing file is not a match.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-S"), Str::lit("+0b"), Str::new(), root.clone()]), 0);
let sized: Vec<Str> = trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) }), &root.clone());
assert!(!trk_has(&sized, "sub/b.rs"));
assert!(trk_has(&sized, "a.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_30__
}
});
}

#[test]
fn tracked_answers_t_f_t_l_t_x_t_e_and_t_d_from_the_index_s_own_kinds() {
rt::testing::check(|| {
{
let _layer_38 = rt::sys::SystemFs::provide();
let _layer_39 = rt::sys::SystemProcess::provide();
let _layer_40 = rt::sys::env::Test::provide();
let _layer_41 = rt::sys::stdio::Capture::provide();
let _layer_42 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_36 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_types")?
};
let end_37__ = 'defer_37: {
// `ln -s` and `chmod +x` are POSIX programs, so Windows creates neither a symlink entry
// nor an execute bit and the expectations below follow what the host can hold.
let posix: bool = true;
let _ = match trk_ok(&root.clone(), &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
match trk_write(&root.clone(), "a.txt", "a\n") { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
match trk_write(&root.clone(), "empty.txt", "") { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
match trk_write(&root.clone(), "run.sh", "#!/bin/sh\n") { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
let _ = match trk_ok(&root.clone(), &vec![Str::lit("add"), Str::lit("-A")]) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
{
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), Str::lit("a.txt"), rt::path::join(&root.clone(), "link.txt")]));
let _ = match trk_ok(&root.clone(), &vec![Str::lit("add"), Str::lit("-A")]) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
assert!(trk_run_proc(&vec![Str::lit("chmod"), Str::lit("+x"), rt::path::join(&root.clone(), "run.sh")]));
}
// A submodule entry: the index names a commit at `vendor/lib`, a directory in the worktree.
let _ = match trk_ok(&root.clone(), &vec![Str::lit("update-index"), Str::lit("--add"), Str::lit("--cacheinfo"), Str::lit("160000,1111111111111111111111111111111111111111,vendor/lib")]) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) };
assert!(same(&trk_lines(&(match trk_ok(&root.clone(), &vec![Str::lit("ls-files")]) { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }).stdout), &trk_lines({
"a.txt\nempty.txt\nlink.txt\nrun.sh\nvendor/lib\n"
})));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-t"), Str::lit("l"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &root.clone()), &trk_lines({
"link.txt\n"
})));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-t"), Str::lit("x"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &root.clone()), &trk_lines({
"run.sh\n"
})));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-t"), Str::lit("e"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &root.clone()), &vec![Str::lit("empty.txt")]));
// The submodule entry is the one directory the index can name, and a printed directory
// keeps the separator `bfd` puts on every directory.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-t"), Str::lit("d"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &root.clone()), &vec![Str::lit("vendor/lib/")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-t"), Str::lit("f"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_37 Err(e.into()) }), &root.clone()), &vec![Str::lit("a.txt"), Str::lit("empty.txt"), Str::lit("run.sh")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_37__
}
});
}

#[test]
fn tracked_t_x_probes_a_worktree_path_past_the_256_byte_stack_buffer() {
rt::testing::check(|| {
{
let _layer_46 = rt::sys::SystemFs::provide();
let _layer_47 = rt::sys::SystemProcess::provide();
let _layer_48 = rt::sys::env::Test::provide();
let _layer_49 = rt::sys::stdio::Capture::provide();
let _layer_50 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_43 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_longpath")?
};
let end_44__ = 'defer_44: {
let _ = match trk_ok(&root.clone(), &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
// `--tracked` joins the root with the index path, so nesting real directories until the
// worktree path itself is past 256 bytes makes the `-t x` probe take `access_bytes`'s
// heap branch; that buffer must stay live through `faccessat`.
let mut rel: Str = Str::lit("d0123456789abcdef0123456789abcdef");
while rel.len() < 280 {
rel = rt::path::join(&rel, "d0123456789abcdef0123456789abcdef");
}
let rel_exec: Str = rt::path::join(&rel.clone(), "exec_target");
let rel_plain: Str = rt::path::join(&rel.clone(), "plain_target");
match trk_write(&root.clone(), &rel_exec.clone(), "") { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
match trk_write(&root.clone(), &rel_plain.clone(), "") { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
let abs_exec: Str = rt::path::join(&root.clone(), &rel_exec.clone());
let abs_plain: Str = rt::path::join(&root.clone(), &rel_plain.clone());
assert!(abs_exec.len() >= 256);
assert!(trk_run_proc(&vec![Str::lit("chmod"), Str::lit("0755"), abs_exec.clone()]));
assert!(trk_run_proc(&vec![Str::lit("chmod"), Str::lit("0644"), abs_plain.clone()]));
let _ = match trk_ok(&root.clone(), &vec![Str::lit("add"), Str::lit("-A")]) { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-t"), Str::lit("x"), Str::new(), root.clone()]), 0);
let listed: Str = match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_44 Err(e.into()) };
assert!(listed.contains("exec_target") && !listed.contains("plain_target"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_44__
}
});
}

#[test]
fn tracked_honours_0_max_results_1_q_a_and_strip_cwd_prefix() {
rt::testing::check(|| {
{
let _layer_54 = rt::sys::SystemFs::provide();
let _layer_55 = rt::sys::SystemProcess::provide();
let _layer_56 = rt::sys::env::Test::provide();
let _layer_57 = rt::sys::stdio::Capture::provide();
let _layer_58 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_51 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_output")?
};
let end_52__ = 'defer_52: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-0"), Str::new(), root.clone()]), 0);
let nul: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert!(!nul.is_empty());
let mut commas: u64 = 0;
for i in 0..nul.len() as u64 {
if nul[i as usize] == 0 {
commas += 1;
}
}
assert_eq!(commas, 4);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("--max-results"), Str::lit("2"), Str::new(), root.clone()]), 0);
assert_eq!(trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) })).len() as u64, 2);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-1"), Str::new(), root.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) }), &root.clone()), &vec![Str::lit(".gitignore")]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-q"), Str::new(), root.clone()]), 0);
assert_eq!(trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) })).len() as u64, 0);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-q"), Str::lit("no-such-name"), root.clone()]), 1);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-a"), Str::lit("-d"), Str::lit("1"), Str::new(), root.clone()]), 0);
let abs: Vec<Str> = trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_52 Err(e.into()) }));
assert!(trk_has(&abs, &rt::path::join(&root.clone(), "a.txt")));
// The prefix rule is the walk's own: `--strip-cwd-prefix` beside an explicit PATH is
// refused, because the PATH's prefix is the one that would have to go.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("--strip-cwd-prefix=never"), Str::new(), root.clone()]), 2);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_52__
}
});
}

#[test]
fn tracked_changed_within_and_changed_before_ask_the_worktree_s_clock() {
rt::testing::check(|| {
{
let _layer_61 = rt::sys::SystemFs::provide();
let _layer_62 = rt::sys::SystemProcess::provide();
let _layer_63 = rt::sys::env::Test::provide();
let _layer_64 = rt::sys::stdio::Capture::provide();
let _layer_65 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_59 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_time")?
};
let end_60__ = 'defer_60: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("--changed-within"), Str::lit("1h"), Str::new(), root.clone()]), 0);
assert_eq!(trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) }), &root.clone()).len() as u64, 4);
// Every file here was just written, so none predates an hour ago.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("--changed-before"), Str::lit("1h"), Str::new(), root.clone()]), 0);
assert_eq!(trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) }), &root.clone()).len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_60__
}
});
}

#[test]
fn tracked_x_hands_the_tracked_paths_to_one_command_run_per_result() {
rt::testing::check(|| {
{
let _layer_69 = rt::sys::SystemFs::provide();
let _layer_70 = rt::sys::SystemProcess::provide();
let _layer_71 = rt::sys::env::Test::provide();
let _layer_72 = rt::sys::stdio::Capture::provide();
let _layer_73 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_66 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_exec")?
};
let end_67__ = 'defer_67: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_67 Err(e.into()) };
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-d"), Str::lit("1"), Str::new(), root.clone(), Str::lit("-x"), Str::lit("touch"), Str::lit("{}.hit")]), 0);
// The command owns the records, so nothing is printed, and one run per result touched it.
assert_eq!(trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_67 Err(e.into()) })).len() as u64, 0);
let hit: Stat = match rt::sys::fs::stat(&rt::path::join(&root.clone(), "a.txt.hit")) { Ok(v) => v, Err(e) => break 'defer_67 Err(e.into()) };
assert!(matches!(hit.kind, FileKind::File));
// Only the depth-one results ran, so nothing deeper was touched.
let deeper: bool = match 'try_68: {
let _ = match rt::sys::fs::stat(&rt::path::join(&root.clone(), "sub/b.rs.hit")) { Ok(v) => v, Err(e) => break 'try_68 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
assert!(!deeper);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_67__
}
});
}

#[test]
fn tracked_outside_a_repository_fails_with_a_clear_message_and_exit_1() {
rt::testing::check(|| {
{
let _layer_76 = rt::sys::SystemFs::provide();
let _layer_77 = rt::sys::env::Test::provide();
let _layer_78 = rt::sys::stdio::Capture::provide();
let _layer_79 = rt::sys::clock::Live::provide();
let _layer_80 = rt::sys::SystemProcess::provide();

let root: Str = {
let _layer_74 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_norepo")?
};
let end_75__ = 'defer_75: {
match trk_write(&root.clone(), "a.txt", "a\n") { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) };
assert_eq!(exec_words_clean(&vec![Str::lit("--tracked"), Str::new(), root.clone()]), 1);
assert_eq!((match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }).len() as u64, 0);
assert!((match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_75 Err(e.into()) }).contains("not a git repository"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_75__
}
});
}

#[test]
fn tracked_x_and_x_exit_1_outside_a_repository_and_0_with_no_matches_inside_one() {
rt::testing::check(|| {
{
let _layer_85 = rt::sys::SystemFs::provide();
let _layer_86 = rt::sys::SystemProcess::provide();
let _layer_87 = rt::sys::env::Test::provide();
let _layer_88 = rt::sys::stdio::Capture::provide();
let _layer_89 = rt::sys::clock::Live::provide();

let norepo: Str = {
let _layer_81 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_norepo_exec")?
};
let end_82__ = 'defer_82: {
match trk_write(&norepo.clone(), "a.txt", "a\n") { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) };
let (rc_x, out_x, err_x): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::new(), norepo.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]);
assert!(rc_x == 1 && out_x.is_empty());
assert!(holds_bytes(&err_x, b"not a git repository"));
assert!(!holds_bytes(&err_x, b"could not run"));
let (rc_batch, out_batch, err_batch): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::new(), norepo.clone(), Str::lit("-X"), Str::lit("echo"), Str::lit("{}")]);
assert!(rc_batch == 1 && out_batch.is_empty());
assert!(holds_bytes(&err_batch, b"not a git repository"));
assert!(!holds_bytes(&err_batch, b"could not run"));
let repo: Str = {
let _layer_83 = rt::sys::SystemEnv::provide();

match fresh("b2_bfd_tracked_nomatch_exec") { Ok(v) => v, Err(e) => break 'defer_82 Err(e.into()) }
};
let end_84__ = 'defer_84: {
let _ = match trk_ok(&repo.clone(), &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
// Fresh repository with no staged entries yet: searched, zero matches, exit 0.
let (rc_ex, out_ex, err_ex): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::new(), repo.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]);
assert!(rc_ex == 0 && out_ex.is_empty() && err_ex.is_empty());
let (rc_eb, out_eb, err_eb): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::new(), repo.clone(), Str::lit("-X"), Str::lit("echo"), Str::lit("{}")]);
assert!(rc_eb == 0 && out_eb.is_empty() && err_eb.is_empty());
// Populated repository whose index has no entries matching the pattern: exit 0.
match trk_write(&repo.clone(), "a.txt", "a\n") { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let _ = match trk_ok(&repo.clone(), &vec![Str::lit("add"), Str::lit("-A")]) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let (rc_0, out_0, err_0): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::lit("no-such-name"), repo.clone()]);
assert!(rc_0 == 0 && out_0.is_empty() && err_0.is_empty());
let (rc_0x, out_0x, err_0x): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::lit("no-such-name"), repo.clone(), Str::lit("-x"), Str::lit("echo"), Str::lit("{}")]);
assert!(rc_0x == 0 && out_0x.is_empty() && err_0x.is_empty());
let (rc_0b, out_0b, err_0b): (u8, Bytes, Bytes) = cli_test_capture(&vec![Str::lit("--tracked"), Str::lit("no-such-name"), repo.clone(), Str::lit("-X"), Str::lit("echo"), Str::lit("{}")]);
assert!(rc_0b == 0 && out_0b.is_empty() && err_0b.is_empty());
Ok(())
};
let _ = rt::sys::fs::remove_tree(&repo.clone());
end_84__
};
let _ = rt::sys::fs::remove_tree(&norepo.clone());
end_82__
}
});
}

#[test]
fn tracked_is_one_option_and_the_help_says_so() {
rt::testing::check(|| {
let on: Options = parse(&vec![Str::lit("--tracked"), Str::new()])?;
assert!(on.tracked);
let off: Options = parse(&vec![Str::new(), Str::new()])?;
assert!(!off.tracked);
assert!(USAGE.contains("--tracked"));
// A short bundle never invents a `-t`-style meaning for it.
let typed: Options = parse(&vec![Str::lit("--tracked"), Str::lit("-t"), Str::lit("f"), Str::new()])?;
assert!(typed.tracked && typed.wants.len() == 1);
Ok(())
});
}

#[test]
fn tracked_e_shuts_out_a_directory_s_files_exactly_as_the_walk_does() {
rt::testing::check(|| {
{
let _layer_92 = rt::sys::SystemFs::provide();
let _layer_93 = rt::sys::SystemProcess::provide();
let _layer_94 = rt::sys::env::Test::provide();
let _layer_95 = rt::sys::stdio::Capture::provide();
let _layer_96 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_90 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_excl")?
};
let end_91__ = 'defer_91: {
match trk_seed_dirs(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_91 Err(e.into()) };
assert!((match trk_excl_parity("dir", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_91 Err(e.into()) }));
assert!((match trk_excl_parity("/dir", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_91 Err(e.into()) }));
assert!((match trk_excl_parity("dir/", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_91 Err(e.into()) }));
assert!((match trk_excl_parity("{dir,other}", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_91 Err(e.into()) }));
assert!((match trk_excl_parity("dir/*", &root.clone()) { Ok(v) => v, Err(e) => break 'defer_91 Err(e.into()) }));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_91__
}
});
}

#[test]
fn tracked_follows_a_symlinked_directory_root_the_way_the_walk_does() {
rt::testing::check(|| {
{
let _layer_101 = rt::sys::SystemFs::provide();
let _layer_102 = rt::sys::SystemProcess::provide();
let _layer_103 = rt::sys::env::Test::provide();
let _layer_104 = rt::sys::stdio::Capture::provide();
let _layer_105 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_97 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_linkroot")?
};
let end_98__ = 'defer_98: {
let fence: Str = {
let _layer_99 = rt::sys::SystemEnv::provide();

match fresh("b2_bfd_tracked_linkfence") { Ok(v) => v, Err(e) => break 'defer_98 Err(e.into()) }
};
let end_100__ = 'defer_100: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
let link: Str = rt::path::join(&fence.clone(), "repo");
assert!(trk_run_proc(&vec![Str::lit("ln"), Str::lit("-s"), root.clone(), link.clone()]));
let listed: Vec<Str> = trk_lines(&(match trk_ok(&root.clone(), &vec![Str::lit("ls-files")]) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) }).stdout);
// `/tmp` is a symlink on macOS and so is this root: the PATH is a directory once its one
// link is followed, and the index above it is the repository it names.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::new(), link.clone()]), 0);
assert!(same(&trk_below(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) }), &link.clone()), &listed));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&fence);
end_100__
};
let _ = rt::sys::fs::remove_tree(&root);
end_98__
}
});
}

#[test]
fn tracked_p_prints_the_relative_record_under_a_relative_root_not_an_absolute_one() {
rt::testing::check(|| {
{
let _layer_108 = rt::sys::SystemFs::provide();
let _layer_109 = rt::sys::SystemProcess::provide();
let _layer_110 = rt::sys::env::Test::provide();
let _layer_111 = rt::sys::stdio::Capture::provide();
let _layer_112 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_106 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_p_prefix")?
};
let end_107__ = 'defer_107: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
// `-p` resolves the current directory for its subject; that must never change what the
// record prints. A root named relatively is the shape that tells the two apart.
let cwd: Str = match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) };
let rel_root: Str = rt::path::relative(&cwd.clone(), &root.clone());
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-p"), Str::lit("-F"), rt::text(&[&cwd, &"/"]), rel_root.clone()]), 0);
let got: Vec<Str> = trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) }));
let mut want: Vec<Str> = Vec::with_capacity(4);
want.push(rt::path::join(&rel_root.clone(), ".gitignore"));
want.push(rt::path::join(&rel_root.clone(), "a.txt"));
want.push(rt::path::join(&rel_root.clone(), "sub/b.rs"));
want.push(rt::path::join(&rel_root.clone(), "sub/deep/c.txt"));
assert!(same(&got, &want));
// A pattern the printed path could hold but the absolute subject cannot selects nothing:
// the subject `-p` matches is still `$PWD/`-rooted under a relative root.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--tracked"), Str::lit("-H"), Str::lit("-p"), Str::lit("-g"), Str::lit("^\\."), rel_root.clone()]), 0);
assert_eq!(trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_107 Err(e.into()) })).len() as u64, 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_107__
}
});
}

#[test]
fn tracked_prints_records_relative_to_base_directory_s_base_not_to_the_caller() {
rt::testing::check(|| {
{
let _layer_115 = rt::sys::SystemFs::provide();
let _layer_116 = rt::sys::SystemProcess::provide();
let _layer_117 = rt::sys::env::Test::provide();
let _layer_118 = rt::sys::stdio::Capture::provide();
let _layer_119 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_113 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_base")?
};
let end_114__ = 'defer_114: {
match trk_seed(&root.clone()) { Ok(v) => v, Err(e) => break 'defer_114 Err(e.into()) };
// The base is the repository itself, and PATH names a directory inside it: the index is
// read under the base and the record prints the way the walk prints it, `sub/b.rs`.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("-H"), Str::new(), Str::lit("sub")]), 0);
let shown: Vec<Str> = trk_lines(&(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_114 Err(e.into()) }));
assert!(same(&shown, &vec![Str::lit("sub/b.rs"), Str::lit("sub/deep/c.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_114__
}
});
}

#[test]
fn tracked_under_base_directory_keeps_on_dash_prefixed_paths_and_descendants() {
rt::testing::check(|| {
{
let _layer_122 = rt::sys::SystemFs::provide();
let _layer_123 = rt::sys::SystemProcess::provide();
let _layer_124 = rt::sys::env::Test::provide();
let _layer_125 = rt::sys::stdio::Capture::provide();
let _layer_126 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_120 = rt::sys::SystemEnv::provide();

fresh("bfd_tracked_dash")?
};
let end_121__ = 'defer_121: {
let _ = match trk_ok(&root, &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
match trk_write(&root, "-n", "") { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
match trk_write(&root, "-rf/a", "") { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
match trk_write(&root, "-rf/sub/b", "") { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
match trk_write(&root, "ok/-x", "") { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let _ = match trk_ok(&root, &vec![Str::lit("add"), Str::lit("-A")]) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) };
let (rc, out, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("-c"), Str::lit("never"), Str::new()]);
assert!(rc == 0 && same(&trk_lines(&(match bytes_to_str(&out) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) })), &vec![Str::lit("./-n"), Str::lit("./-rf/a"), Str::lit("./-rf/sub/b"), Str::lit("ok/-x")]));
let (rce, oute, _) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("-c"), Str::lit("never"), Str::lit("--"), Str::new(), Str::lit("-rf")]);
assert!(rce == 0 && same(&trk_lines(&(match bytes_to_str(&oute) { Ok(v) => v, Err(e) => break 'defer_121 Err(e.into()) })), &vec![Str::lit("-rf/a"), Str::lit("-rf/sub/b")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_121__
}
});
}

/// Counts non-empty lines prefixed with `pfx` in `raw`, ensuring zero NUL bytes or unprefixed
/// raw path dumps leaked into stdout.
pub fn trk_count_prefixed_lines(raw: &[u8], pfx: &[u8]) -> Option<u64> {
for i in 0..raw.len() as u64 {
if raw[i as usize] == 0 {
return None;
}
}
let mut count: u64 = 0;
let mut start: u64 = 0;
while start < raw.len() as u64 {
let end: u64 = rt::bytes::find_byte(raw, start, raw.len() as u64, b'\n');
if end == raw.len() as u64 {
return None;
}
let line = &raw[start as usize..end as usize];
if !bytes_starts_with(line, pfx) {
return None;
}
count += 1;
start = end + 1;
}
Some(count)
}

#[test]
fn tracked_x_x_captures_64_kib_without_leaking_to_stdout_and_routes_stacked_x_via_run_many() {
rt::testing::check(|| {
{
let _layer_132 = rt::sys::SystemFs::provide();
let _layer_133 = rt::sys::SystemProcess::provide();
let _layer_134 = rt::sys::env::Test::provide();
let _layer_135 = rt::sys::stdio::Capture::provide();
let _layer_136 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_129 = rt::sys::SystemEnv::provide();

fresh("b2_bfd_tracked_64k_exec")?
};
let end_130__ = 'defer_130: {
let seed: Str = Str::from(r#"set -e
cd "$1"
git init -q
blob=$(printf '' | git hash-object -w --stdin)
awk -v b="$blob" 'BEGIN {
  pad = "0123456789012345678901234567890123456789"
  for (i = 0; i < 2100; i++) printf "100644 blob %s\td_%s/entry_%04d.txt\n", b, pad, i
  xpad = pad pad pad pad "01234567890123456789"
  for (i = 0; i < 400; i++) printf "100644 blob %s\tx_%s_%04d.txt\n", b, xpad, i
  for (i = 1; i <= 3; i++) printf "100644 blob %s\ts_%d.txt\n", b, i
}' | git update-index --index-info
"#);
assert!(trk_run_proc(&vec![Str::lit("sh"), Str::lit("-c"), seed, Str::lit("sh"), root.clone()]));
// Zero matches: neither -x nor -X prints or fails.
let (rc0x, out0x, _e0x) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("^no_such_entry$"), Str::lit("-x"), Str::lit("echo"), Str::lit("M:{}")]);
assert!(rc0x == 0 && out0x.is_empty());
let (rc0X, out0X, _e0X) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("^no_such_entry$"), Str::lit("-X"), Str::lit("echo"), Str::lit("M:{}")]);
assert!(rc0X == 0 && out0X.is_empty());
// Single match: exact single invocation for both -x and -X (`-x`/`-X` keeps `./`).
let (rc1x, out1x, _e1x) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("^entry_0000\\.txt$"), Str::lit("-x"), Str::lit("echo"), Str::lit("M:{}")]);
assert!(rc1x == 0 && trk_count_prefixed_lines(&out1x, b"M:./d_") == Some(1));
let (rc1X, out1X, _e1X) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("^entry_0000\\.txt$"), Str::lit("-X"), Str::lit("echo"), Str::lit("M:{}")]);
assert!(rc1X == 0 && trk_count_prefixed_lines(&out1X, b"M:./d_") == Some(1));
// >= 64 KiB with -X: 2,100 entries (~121 KiB relative blob, well over 64 KiB std.io.STDOUT_BUFFER_BYTES).
// Every stdout line must be a `B:<count>` line from the child; zero raw paths or NULs leak.
let (rcX, outX, _eX) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("^entry_"), Str::lit("-X"), Str::lit("sh"), Str::lit("-c"), Str::from(r#"echo "B:$#""#), Str::lit("sh"), Str::lit("{}")]);
assert_eq!(rcX, 0);
assert!(matches!(trk_count_prefixed_lines(&outX, b"B:"), Some(_)));
let x_text: Str = rt::text::from_utf8_lossy(&outX);
let x_lines: Vec<Str> = trk_lines(&x_text);
let mut x_total: u64 = 0;
for i in 0..x_lines.len() as u64 {
let ln = &x_lines[i as usize];
x_total += match rt::num::parse_u64(&Str::from(&ln[2..ln.len()])) { Ok(v) => v, Err(e) => break 'defer_130 Err(e.into()) };
}
assert_eq!(x_total, 2100);
// >= 64 KiB with -x: 400 entries x ~192 bytes (~76.8 KiB relative blob, over 64 KiB).
let (rcx, outx, _ex) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("-j"), Str::lit("8"), Str::lit("^x_"), Str::lit("-x"), Str::lit("echo"), Str::lit("M:{}")]);
assert_eq!(rcx, 0);
assert!(trk_count_prefixed_lines(&outx, b"M:./x_") == Some(400));
// Stacked -x must run through Exec.run_many: result-major order and failure short-circuit.
let (rcs, outs, _es) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("-j"), Str::lit("1"), Str::lit("^s_"), Str::lit("-x"), Str::lit("echo"), Str::lit("1-{/}"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("2-{/}")]);
assert_eq!(rcs, 0);
let s_text: Str = rt::text::from_utf8_lossy(&outs);
assert_eq!(&*s_text, "1-s_1.txt\n2-s_1.txt\n1-s_2.txt\n2-s_2.txt\n1-s_3.txt\n2-s_3.txt\n");
let (rcf, outf, _ef) = cli_test_capture(&vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("-j"), Str::lit("2"), Str::lit("^s_"), Str::lit("-x"), Str::lit("sh"), Str::lit("-c"), Str::lit("echo 1-{/}; test {/} = s_1.txt"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("2-{/}")]);
assert_eq!(rcf, 1);
let f_text: Str = rt::text::from_utf8_lossy(&outf);
assert!(f_text.contains("1-s_1.txt\n2-s_1.txt"));
assert!(!f_text.contains("2-s_2.txt") && !f_text.contains("2-s_3.txt"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root.clone());
end_130__
}
});
}
