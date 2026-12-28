//! `apps/bbat/detect_git_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bbat_cli_render::*;
#[allow(unused_imports)]
use crate::tests_bbat_lex::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_io_pager::*;


pub fn test_setenv(name: &str, value: &str) -> bool {
match 'try_1: {
let cn: CStr = match rt::CStr::from_str(name) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
let cv: CStr = match rt::CStr::from_str(value) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(crate::raw::git_env_test_sys::setenv(cn, cv, 1) == 0)
} { Ok(v) => v, Err(Malformed { .. }) => false, }
}

pub fn test_unsetenv(name: &str) -> bool {
match 'try_2: {
let cn: CStr = match rt::CStr::from_str(name) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(crate::raw::git_env_test_sys::unsetenv(cn) == 0)
} { Ok(v) => v, Err(Malformed { .. }) => false, }
}

/// Clear inherited `GIT_*` variables and disable global/system Git config inside a forked child so
/// caller hooks (`GIT_INDEX_FILE`, `GIT_DIR`, `GIT_WORK_TREE`) and user config cannot interfere.
pub fn isolate_child_git_env() -> bool {
let mut keys: Vec<Str> = Vec::new();
for entry in rt::sys::inherited_env().iter() {
let eq: u64 = rt::text::find_byte_in(entry, 0, entry.len() as u64, b'=');
if eq > 0 && eq < entry.len() as u64 {
let key = &entry[..eq as usize];
if key.starts_with("GIT_") {
keys.push(rt::owned(&key));
}
}
}
for key in keys.iter() {
if !test_unsetenv(key) {
return false;
}
}
test_setenv("GIT_CONFIG_NOSYSTEM", "1") && test_setenv("GIT_CONFIG_GLOBAL", "/dev/null") && test_setenv("GIT_TERMINAL_PROMPT", "0")
}

/// Explicit minimal environment for fixture `git` commands so inherited `GIT_*` variables (such as
/// `GIT_INDEX_FILE` in Git hooks or `GIT_DIR`/`GIT_WORK_TREE`) cannot escape the fixture directory.
pub fn isolated_git_env(root: &str, home: &str, host_path: &str) -> Vec<Str> {
vec![rt::text(&[&"PATH=", &host_path]), rt::text(&[&"HOME=", &home]), Str::lit("GIT_CONFIG_NOSYSTEM=1"), Str::lit("GIT_CONFIG_GLOBAL=/dev/null"), Str::lit("GIT_TERMINAL_PROMPT=0"), rt::text(&[&"GIT_CEILING_DIRECTORIES=", &root])]
}

/// Run `git` in `dir` with an isolated environment, failing if it cannot start or exits non-zero.
pub fn dg_git_ok(dir: &str, env: &Vec<Str>, args: &[Str]) -> Result<(), rt::OneOf2<IoError, Nonzero>> {
let mut cmd: Command = rt::sys::command("git");
rt::sys::in_dir(&mut cmd, dir);
cmd.env = Some(rt::clone_vec(env));
for a in args.iter() {
rt::sys::arg(&mut cmd, a);
}
let _out: Output = rt::sys::process::run(&cmd)?;
Ok(())
}

/// Create a repository under `root` with `*.txt` and `sibling.txt` staged (no commit needed: plain
/// `git diff` compares the working tree to the staged index) and `sibling.txt` modified afterward.
pub fn setup_staged_fixture(root: &str, host_path: &str) -> Result<(Str, Str), rt::OneOf2<IoError, Nonzero>> {
let repo: Str = rt::text(&[&root, &"/repo"]);
let home: Str = rt::text(&[&root, &"/home"]);
rt::sys::fs::make_dir_all(&repo).map_err(rt::OneOf2::A)?;
rt::sys::fs::make_dir_all(&home).map_err(rt::OneOf2::A)?;
let env: Vec<Str> = isolated_git_env(root, &home, host_path);
dg_git_ok(&repo, &env, &[Str::lit("init"), Str::lit("-q")])?;
let star: Str = rt::text(&[&repo, &"/*.txt"]);
let sibling: Str = rt::text(&[&repo, &"/sibling.txt"]);
rt::sys::write_text(&star, "keep\n").map_err(rt::OneOf2::A)?;
rt::sys::write_text(&sibling, "orig\n").map_err(rt::OneOf2::A)?;
dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("*.txt"), Str::lit("sibling.txt")])?;
rt::sys::write_text(&sibling, "edited\n").map_err(rt::OneOf2::A)?;
Ok((star, sibling))
}

/// Append one UTF-8 word to `raw` as an OS argv entry.
pub fn dg_push_word(raw: &mut Vec<Bytes>, w: &str) {
let mut b: Bytes = Bytes::with_capacity(w.len());
rt::push_bytes(&mut b, w.as_bytes());
raw.push(b);
}

/// Run `bbat` with `flags` plus `path` against a piped in-memory stdout and return its text.
pub fn dg_run(flags: &[Str], path: &str) -> Result<Str, Malformed> {
let mut raw: Vec<Bytes> = Vec::with_capacity(flags.len() + 1);
for w in flags.iter() {
dg_push_word(&mut raw, w);
}
dg_push_word(&mut raw, path);
rt::sys::stdio::Capture::set_tty(false);
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_raw_words(&raw), 0);
rt::sys::stdio::Capture::stdout_text()
}

pub fn check_staged_diff_outputs(star: &str, sibling: &str) -> bool {
if !compute_git_changes(star).is_empty() {
return false;
}
let sib_changes: Vec<ChangeKind> = compute_git_changes(sibling);
if sib_changes.len() != 2 || sib_changes[1] != ChangeKind::Modified {
return false;
}
match 'try_7: {
let star_gutter: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--decorations=always"), Str::lit("--style=changes")], star) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
let star_diff: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--diff")], star) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
let star_both: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--decorations=always"), Str::lit("--style=changes"), Str::lit("--diff")], star) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
let sib_gutter: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--decorations=always"), Str::lit("--style=changes")], sibling) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
let sib_diff: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--diff")], sibling) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(star_gutter == "keep\n" && star_diff == "" && star_both == "" && sib_gutter == "~ edited\n" && sib_diff == "edited\n")
} { Ok(v) => v, Err(Malformed { .. }) => false, }
}

pub fn check_star_edited_outputs(star: &str) -> bool {
match 'try_8: {
match rt::sys::write_text(star, "keep edited\n") { Ok(v) => v, Err(e) => break 'try_8 Err(rt::OneOf2::A(e)) };
let star_changes: Vec<ChangeKind> = compute_git_changes(star);
let gutter: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--decorations=always"), Str::lit("--style=changes")], star) { Ok(v) => v, Err(e) => break 'try_8 Err(rt::OneOf2::B(e)) };
let diff: Str = match dg_run(&[Str::lit("--color=never"), Str::lit("--paging=never"), Str::lit("--diff")], star) { Ok(v) => v, Err(e) => break 'try_8 Err(rt::OneOf2::B(e)) };
Ok(star_changes.len() == 2 && star_changes[1] == ChangeKind::Modified && gutter == "~ keep edited\n" && diff == "keep edited\n")
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => false, Err(rt::OneOf2::B(Malformed { .. })) => false, }
}

pub fn verify_wildcard_child(star: &str, sibling: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
if !check_staged_diff_outputs(star, sibling) {
return 2;
}
// Editing the literal wildcard file itself still reports its own change.
if !check_star_edited_outputs(star) {
return 3;
}
0
}

pub(crate) fn check_staged_with_pathspec_env(vars: &[Str], star: &str, sibling: &str) -> bool {
let mut patch: EnvPatch = rt::EnvPatch::new();
for v in vars.iter() {
patch = match patch.set(v, "1") { Ok(v) => v, Err(Malformed { .. }) => return false, };
}
{
let _layer_10 = rt::sys::env::Overlay::provide(patch.clone());

check_staged_diff_outputs(star, sibling)
}
}

pub fn verify_pathspec_env_child(root: &str, star: &str, sibling: &str, host_path: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
// Poisoned repo/index/pathspec env must not leak out of `dg_git_ok`'s isolated `cmd.env`.
let poison_repo: Str = rt::text(&[&root, &"/iso-repo"]);
let poison_home: Str = rt::text(&[&root, &"/iso-home"]);
let poison_idx: Str = rt::text(&[&root, &"/caller.index"]);
let poison_git: Str = rt::text(&[&root, &"/caller.git"]);
if !test_setenv("GIT_INDEX_FILE", &poison_idx) {
return 2;
}
if !test_setenv("GIT_DIR", &poison_git) {
return 3;
}
if !test_setenv("GIT_WORK_TREE", &rt::text(&[&root, &"/caller-wt"])) {
return 4;
}
if !test_setenv("GIT_GLOB_PATHSPECS", "1") {
return 5;
}
if !test_setenv("GIT_ICASE_PATHSPECS", "1") {
return 6;
}
let iso_ok: bool = match 'try_11: {
match rt::sys::fs::make_dir_all(&poison_repo) { Ok(v) => v, Err(e) => break 'try_11 Err(rt::OneOf3::A(e)) };
match rt::sys::fs::make_dir_all(&poison_home) { Ok(v) => v, Err(e) => break 'try_11 Err(rt::OneOf3::A(e)) };
match rt::sys::write_text(&poison_idx, "sentinel\n") { Ok(v) => v, Err(e) => break 'try_11 Err(rt::OneOf3::A(e)) };
let iso_env: Vec<Str> = isolated_git_env(root, &poison_home, host_path);
match dg_git_ok(&poison_repo, &iso_env, &[Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'try_11 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::write_text(&rt::text(&[&poison_repo, &"/a.txt"]), "ok\n") { Ok(v) => v, Err(e) => break 'try_11 Err(rt::OneOf3::A(e)) };
match dg_git_ok(&poison_repo, &iso_env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("a.txt")]) { Ok(v) => v, Err(e) => break 'try_11 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
let idx_text: Str = match rt::sys::fs::read_text(&poison_idx) { Ok(v) => v, Err(e) => break 'try_11 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) };
let git_exists: bool = match rt::sys::fs::exists(&poison_git) { Ok(v) => v, Err(e) => break 'try_11 Err(rt::OneOf3::A(e)) };
Ok(idx_text == "sentinel\n" && !git_exists)
} { Ok(v) => v, Err(rt::OneOf3::A(IoError { .. })) => false, Err(rt::OneOf3::C(Nonzero { .. })) => false, Err(rt::OneOf3::B(Malformed { .. })) => false, };
if !iso_ok {
return 7;
}
if !test_unsetenv("GIT_INDEX_FILE") {
return 8;
}
if !test_unsetenv("GIT_DIR") {
return 9;
}
if !test_unsetenv("GIT_WORK_TREE") {
return 10;
}
// Both `GIT_GLOB_PATHSPECS=1` and `GIT_ICASE_PATHSPECS=1` together.
if !check_staged_with_pathspec_env(&[Str::lit("GIT_GLOB_PATHSPECS"), Str::lit("GIT_ICASE_PATHSPECS")], star, sibling) {
return 11;
}
// `GIT_GLOB_PATHSPECS=1` alone.
if !test_unsetenv("GIT_ICASE_PATHSPECS") {
return 12;
}
if !check_staged_with_pathspec_env(&[Str::lit("GIT_GLOB_PATHSPECS")], star, sibling) {
return 13;
}
// `GIT_ICASE_PATHSPECS=1` alone.
if !test_unsetenv("GIT_GLOB_PATHSPECS") {
return 14;
}
if !test_setenv("GIT_ICASE_PATHSPECS", "1") {
return 15;
}
if !check_staged_with_pathspec_env(&[Str::lit("GIT_ICASE_PATHSPECS")], star, sibling) {
return 16;
}
// All three conflicting pathspec variables set at once.
if !test_setenv("GIT_GLOB_PATHSPECS", "1") {
return 17;
}
if !test_setenv("GIT_NOGLOB_PATHSPECS", "1") {
return 18;
}
if !check_staged_with_pathspec_env(&[Str::lit("GIT_GLOB_PATHSPECS"), Str::lit("GIT_NOGLOB_PATHSPECS"), Str::lit("GIT_ICASE_PATHSPECS")], star, sibling) {
return 19;
}
0
}

#[test]
fn git_diff_child_env_strips_only_conflicting_pathspec_keys_and_skips_malformed_entries() {
rt::testing::check(|| {
assert!(matches!(git_diff_child_env(&vec![Str::lit("PATH=/usr/bin"), Str::lit("GIT_DIR=/repo/.git")], false), None));
let Some(posix) = git_diff_child_env(&vec![Str::lit("PATH=/usr/bin"), Str::lit("GIT_GLOB_PATHSPECS=1"), Str::lit("GIT_NOGLOB_PATHSPECS=1"), Str::lit("GIT_ICASE_PATHSPECS=1"), Str::lit("GIT_LITERAL_PATHSPECS=0"), Str::lit("GIT_GLOB_PATHSPECS_EXTRA=keep"), Str::lit("git_glob_pathspecs=lower"), Str::lit("GIT_DIR=/repo/.git"), Str::lit("=C:=C:\\"), Str::lit("NOEQUALS")], false) else {
assert!(false);
return Ok(());
};
assert_eq!(posix.len() as u64, 5);
assert_eq!(&*posix[0], "PATH=/usr/bin");
assert_eq!(&*posix[1], "GIT_LITERAL_PATHSPECS=0");
assert_eq!(&*posix[2], "GIT_GLOB_PATHSPECS_EXTRA=keep");
assert_eq!(&*posix[3], "git_glob_pathspecs=lower");
assert_eq!(&*posix[4], "GIT_DIR=/repo/.git");
let Some(win) = git_diff_child_env(&vec![Str::lit("Path=C:\\bin"), Str::lit("git_glob_pathspecs=1"), Str::lit("Git_Icase_Pathspecs=1"), Str::lit("GIT_NOGLOB_PATHSPECS=1"), Str::lit("=C:=C:\\")], true) else {
assert!(false);
return Ok(());
};
assert_eq!(win.len() as u64, 1);
assert_eq!(&*win[0], "Path=C:\\bin");
Ok(())
});
}

#[test]
fn compute_git_changes_and_diff_treat_wildcard_filenames_literally() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_12 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_13 = rt::sys::SystemFs::provide();
let _layer_14 = rt::sys::env::Test::provide();
let _layer_15 = rt::sys::SystemProcess::provide();
let _layer_16 = rt::sys::signals::Live::provide();
let _layer_17 = rt::sys::tty::Live::provide();
let _layer_18 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-lit")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let (star, sibling) = setup_staged_fixture(&root, &host_path)?;
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(15);
let code: i32 = verify_wildcard_child(&star, &sibling);
rt::host::sys::proc_sys::_exit(code);
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}

#[test]
fn compute_git_changes_and_diff_neutralize_conflicting_git_pathspec_env_vars_and_isolate_fixture_git() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_19 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_20 = rt::sys::SystemFs::provide();
let _layer_21 = rt::sys::env::Test::provide();
let _layer_22 = rt::sys::SystemProcess::provide();
let _layer_23 = rt::sys::signals::Live::provide();
let _layer_24 = rt::sys::tty::Live::provide();
let _layer_25 = rt::sys::stdio::Capture::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-env")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let (star, sibling) = setup_staged_fixture(&root, &host_path)?;
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(15);
let code: i32 = verify_pathspec_env_child(&root, &star, &sibling, &host_path);
rt::host::sys::proc_sys::_exit(code);
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}
