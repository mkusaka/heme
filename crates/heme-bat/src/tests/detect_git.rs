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

#[test]
fn compute_git_changes_and_diff_treat_wildcard_filenames_literally() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_9 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_10 = rt::sys::SystemFs::provide();
let _layer_11 = rt::sys::env::Test::provide();
let _layer_12 = rt::sys::SystemProcess::provide();
let _layer_13 = rt::sys::signals::Live::provide();
let _layer_14 = rt::sys::tty::Live::provide();
let _layer_15 = rt::sys::stdio::Capture::provide();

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

pub(crate) fn verify_markers_child(root: &str, host_path: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
let repo: Str = rt::text(&[&root, &"/repo"]);
let sub: Str = rt::text(&[&repo, &"/sub"]);
let home: Str = rt::text(&[&root, &"/home"]);
let ok: bool = match 'try_16: {
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'try_16 Err(rt::OneOf2::A(e)) };
match rt::sys::fs::make_dir_all(&home) { Ok(v) => v, Err(e) => break 'try_16 Err(rt::OneOf2::A(e)) };
let env: Vec<Str> = isolated_git_env(root, &home, host_path);
match dg_git_ok(&repo, &env, &[Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
let file: Str = rt::text(&[&sub, &"/sample.txt"]);
match rt::sys::write_text(&file, "drop-top\nkeep1\nold\nkeep2\ndrop-mid\nkeep3\n") { Ok(v) => v, Err(e) => break 'try_16 Err(rt::OneOf2::A(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("sub/sample.txt")]) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
// Commit and pack the object so packed-blob lookup is exercised alongside the index.
match dg_git_ok(&repo, &env, &[Str::lit("-c"), Str::lit("user.name=Test"), Str::lit("-c"), Str::lit("user.email=test@example.invalid"), Str::lit("commit"), Str::lit("-q"), Str::lit("-m"), Str::lit("init")]) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
match dg_git_ok(&repo, &env, &[Str::lit("repack"), Str::lit("-q"), Str::lit("-a"), Str::lit("-d")]) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
match rt::sys::write_text(&file, "keep1\nnew\nkeep2\nkeep3\nadded\n") { Ok(v) => v, Err(e) => break 'try_16 Err(rt::OneOf2::A(e)) };
let c: Vec<ChangeKind> = compute_git_changes(&file);
let untracked: Str = rt::text(&[&sub, &"/untracked.txt"]);
match rt::sys::write_text(&untracked, "hello\n") { Ok(v) => v, Err(e) => break 'try_16 Err(rt::OneOf2::A(e)) };
let u: Vec<ChangeKind> = compute_git_changes(&untracked);
Ok(c.len() == 6 && c[1] == ChangeKind::RemovedAbove && c[2] == ChangeKind::Modified && c[3] == ChangeKind::RemovedBelow && c[4] == ChangeKind::None && c[5] == ChangeKind::Added && u.is_empty())
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => false, Err(rt::OneOf2::B(Nonzero { .. })) => false, };
if ok {
0
} else {
2
}
}

pub(crate) fn verify_empty_path_child(root: &str, sibling: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
let empty_bin: Str = rt::text(&[&root, &"/empty-bin"]);
let made: bool = match 'try_17: {
match rt::sys::fs::make_dir_all(&empty_bin) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !made {
return 2;
}
if !test_setenv("PATH", &empty_bin) {
return 3;
}
let c: Vec<ChangeKind> = compute_git_changes(sibling);
if c.len() == 2 && c[1] == ChangeKind::Modified {
0
} else {
4
}
}

pub(crate) fn verify_crlf_child(root: &str, host_path: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
let repo: Str = rt::text(&[&root, &"/repo"]);
let home: Str = rt::text(&[&root, &"/home"]);
match 'try_18: {
match rt::sys::fs::make_dir_all(&repo) { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
match rt::sys::fs::make_dir_all(&home) { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
let env: Vec<Str> = isolated_git_env(root, &home, host_path);
match dg_git_ok(&repo, &env, &[Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
// (i) LF-in-index / CRLF-in-worktree (including racy same-second mtime) has 0 markers.
let file: Str = rt::text(&[&repo, &"/lines.txt"]);
match rt::sys::write_text(&file, "alpha\nbeta\ngamma\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("lines.txt")]) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
match rt::sys::write_text(&file, "alpha\r\nbeta\r\ngamma\r\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
if !compute_git_changes(&file).is_empty() {
return 2;
}
// (ii) 1-line edit on LF-in-index / CRLF-in-worktree marks only the edited line.
match rt::sys::write_text(&file, "alpha\r\nBETA\r\ngamma\r\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
let edited: Vec<ChangeKind> = compute_git_changes(&file);
if edited.len() != 3 || edited[1] != ChangeKind::None || edited[2] != ChangeKind::Modified {
return 3;
}
// (iii) Bare CR in index or worktree keeps byte-for-byte comparison.
let bare: Str = rt::text(&[&repo, &"/bare_cr.txt"]);
match rt::sys::write_text(&bare, "one\rtwo\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("bare_cr.txt")]) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
match rt::sys::write_text(&bare, "one\rtwo\r\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
let bare_c: Vec<ChangeKind> = compute_git_changes(&bare);
if bare_c.len() != 2 || bare_c[1] != ChangeKind::Modified {
return 4;
}
let bare_wt: Str = rt::text(&[&repo, &"/bare_wt.txt"]);
match rt::sys::write_text(&bare_wt, "one\ntwo\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("bare_wt.txt")]) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
match rt::sys::write_text(&bare_wt, "one\rx\r\ntwo\r\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
let bare_wt_c: Vec<ChangeKind> = compute_git_changes(&bare_wt);
if bare_wt_c.len() != 3 || bare_wt_c[1] != ChangeKind::Modified || bare_wt_c[2] != ChangeKind::Modified {
return 5;
}
// (iv) CRLF-in-index -> LF-in-worktree stays marked.
let crlf_idx: Str = rt::text(&[&repo, &"/crlf_idx.txt"]);
match rt::sys::write_text(&crlf_idx, "one\r\ntwo\r\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("crlf_idx.txt")]) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
match rt::sys::write_text(&crlf_idx, "one\ntwo\n") { Ok(v) => v, Err(e) => break 'try_18 Err(rt::OneOf2::A(e)) };
let crlf_c: Vec<ChangeKind> = compute_git_changes(&crlf_idx);
if crlf_c.len() != 3 || crlf_c[1] != ChangeKind::Modified || crlf_c[2] != ChangeKind::Modified {
return 6;
}
Ok(0)
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => 7, Err(rt::OneOf2::B(Nonzero { .. })) => 8, }
}

pub(crate) fn verify_lfs_child(root: &str, host_path: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
let repo: Str = rt::text(&[&root, &"/repo"]);
let home: Str = rt::text(&[&root, &"/home"]);
match 'try_19: {
match rt::sys::fs::make_dir_all(&repo) { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
match rt::sys::fs::make_dir_all(&home) { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
let env: Vec<Str> = isolated_git_env(root, &home, host_path);
match dg_git_ok(&repo, &env, &[Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
let file: Str = rt::text(&[&repo, &"/asset.bin"]);
let ptr: Str = Str::lit("version https://git-lfs.github.com/spec/v1\noid sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824\nsize 5\n");
match rt::sys::write_text(&file, &ptr) { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("--literal-pathspecs"), Str::lit("add"), Str::lit("--"), Str::lit("asset.bin")]) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match dg_git_ok(&repo, &env, &[Str::lit("-c"), Str::lit("user.name=Test"), Str::lit("-c"), Str::lit("user.email=test@example.invalid"), Str::lit("commit"), Str::lit("-q"), Str::lit("-m"), Str::lit("lfs")]) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match dg_git_ok(&repo, &env, &[Str::lit("repack"), Str::lit("-q"), Str::lit("-a"), Str::lit("-d")]) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::write_text(&rt::text(&[&repo, &"/.gitattributes"]), "*.bin filter=lfs\n") { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
// Clean smudged payload matching the staged canonical LFS v1 pointer.
match rt::sys::write_text(&file, "hello") { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
if !(match compute_git_changes_inner(&file) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 2;
}
// Modified smudged payload (new_oid is None) does not diff raw bytes against the pointer.
match rt::sys::write_text(&file, "hello world") { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
if !(match compute_git_changes_inner(&file) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 3;
}
// Positive control: without filter=lfs, the same pointer and payload produce gutter markers.
match rt::sys::fs::remove(&rt::text(&[&repo, &"/.gitattributes"])) { Ok(v) => v, Err(e) => break 'try_19 Err(rt::OneOf3::B(e)) };
if (match compute_git_changes_inner(&file) { Ok(v) => v, Err(e) => break 'try_19 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 6;
}
Ok(0)
} { Ok(v) => v, Err(rt::OneOf3::B(IoError { .. })) => 4, Err(rt::OneOf3::C(Nonzero { .. })) => 5, Err(rt::OneOf3::A(GitReadError::Index)) => 7, Err(rt::OneOf3::A(_)) => 8, }
}

#[test]
fn compute_git_changes_reports_added_modified_and_removed_markers() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_20 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_21 = rt::sys::SystemFs::provide();
let _layer_22 = rt::sys::env::Test::provide();
let _layer_23 = rt::sys::SystemProcess::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-marks")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
// SAFETY: the harness thread only waits and holds no lock needed by the child.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(15);
rt::host::sys::proc_sys::_exit(verify_markers_child(&root, &host_path));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}

#[test]
fn compute_git_changes_works_without_a_git_executable_on_path() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_24 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_25 = rt::sys::SystemFs::provide();
let _layer_26 = rt::sys::env::Test::provide();
let _layer_27 = rt::sys::SystemProcess::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-nopath")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let (_star, sibling) = setup_staged_fixture(&root, &host_path)?;
// SAFETY: the harness thread only waits and holds no lock needed by the child.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(15);
rt::host::sys::proc_sys::_exit(verify_empty_path_child(&root, &sibling));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
let code: i32 = (status >> 8) & 255;
assert_eq!(code, 0);
Ok(())
}
});
}

#[test]
fn compute_git_changes_ignores_crlf_on_lf_only_index_text_and_keeps_bare_cr_and_crlf_index_diffs() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_28 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_29 = rt::sys::SystemFs::provide();
let _layer_30 = rt::sys::env::Test::provide();
let _layer_31 = rt::sys::SystemProcess::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-crlf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
// SAFETY: the harness thread only waits and holds no lock needed by the child.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(15);
rt::host::sys::proc_sys::_exit(verify_crlf_child(&root, &host_path));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
let code: i32 = (status >> 8) & 255;
assert_eq!(code, 0);
Ok(())
}
});
}

#[test]
fn compute_git_changes_returns_empty_gutter_for_clean_and_modified_lfs_entries() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_32 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_33 = rt::sys::SystemFs::provide();
let _layer_34 = rt::sys::env::Test::provide();
let _layer_35 = rt::sys::SystemProcess::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-lfs")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
// SAFETY: the harness thread only waits and holds no lock needed by the child.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(15);
rt::host::sys::proc_sys::_exit(verify_lfs_child(&root, &host_path));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
let code: i32 = (status >> 8) & 255;
assert_eq!(code, 0);
Ok(())
}
});
}

pub(crate) fn verify_gating_child(root: &str, host_path: &str) -> i32 {
if !isolate_child_git_env() {
return 1;
}
let repo: Str = rt::text(&[&root, &"/repo"]);
let home: Str = rt::text(&[&root, &"/home"]);
match 'try_36: {
match rt::sys::fs::make_dir_all(&repo) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match rt::sys::fs::make_dir_all(&home) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
let env: Vec<Str> = isolated_git_env(root, &home, host_path);
match dg_git_ok(&repo, &env, &[Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
// POSIX filename containing a literal backslash must not split on '\\' into a nested repo
// at "$repo/sub\\" tracking "b.txt" (which would diff two different files).
let bs_file: Str = rt::text(&[&repo, &"/sub\\b.txt"]);
match rt::sys::write_text(&bs_file, "untracked\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
let decoy: Str = rt::text(&[&repo, &"/sub\\"]);
match rt::sys::fs::make_dir_all(&decoy) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&decoy, &env, &[Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::write_text(&rt::text(&[&decoy, &"/b.txt"]), "one\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&decoy, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("b.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::write_text(&rt::text(&[&decoy, &"/b.txt"]), "two\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
// Positive control: the decoy repo's own b.txt is modified, while $repo/sub\b.txt is untracked.
if (match compute_git_changes_inner(&rt::text(&[&decoy, &"/b.txt"])) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 2;
}
// Seed $repo's index with a tracked file so open_with succeeds and looks up "sub\b.txt".
let mode_file: Str = rt::text(&[&repo, &"/mode.txt"]);
match rt::sys::write_text(&mode_file, "same\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("mode.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
if !(match compute_git_changes_inner(&bs_file) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 3;
}
// Trailing separator returns empty without calling lstat.
if !(match compute_git_changes_inner(&rt::text(&[&mode_file, &"/"])) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 4;
}
// Intent-to-add (git add -N): empty yields no markers; non-empty marks lines added.
let ita_empty: Str = rt::text(&[&repo, &"/ita_empty.txt"]);
let ita_full: Str = rt::text(&[&repo, &"/ita_full.txt"]);
match rt::sys::write_text(&ita_empty, "") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match rt::sys::write_text(&ita_full, "one\ntwo\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("-N"), Str::lit("--"), Str::lit("ita_empty.txt"), Str::lit("ita_full.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
if !(match compute_git_changes_inner(&ita_empty) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 5;
}
let ita_changes = match compute_git_changes_inner(&ita_full) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) };
if ita_changes.len() < 3 || !matches!(ita_changes[1], ChangeKind::Added) || !matches!(ita_changes[2], ChangeKind::Added) {
return 6;
}
// --assume-unchanged and --skip-worktree suppress markers; clearing restores them.
let flagged: Str = rt::text(&[&repo, &"/flagged.txt"]);
match rt::sys::write_text(&flagged, "base\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("flagged.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::write_text(&flagged, "edited\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("update-index"), Str::lit("--assume-unchanged"), Str::lit("--"), Str::lit("flagged.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
if !(match compute_git_changes_inner(&flagged) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 7;
}
match dg_git_ok(&repo, &env, &[Str::lit("update-index"), Str::lit("--no-assume-unchanged"), Str::lit("--"), Str::lit("flagged.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match dg_git_ok(&repo, &env, &[Str::lit("update-index"), Str::lit("--skip-worktree"), Str::lit("--"), Str::lit("flagged.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
if !(match compute_git_changes_inner(&flagged) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 8;
}
match dg_git_ok(&repo, &env, &[Str::lit("update-index"), Str::lit("--no-skip-worktree"), Str::lit("--"), Str::lit("flagged.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
if (match compute_git_changes_inner(&flagged) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 9;
}
// Mode-only change (100755 in index vs 100644 in worktree, same bytes) yields no markers.
match dg_git_ok(&repo, &env, &[Str::lit("update-index"), Str::lit("--chmod=+x"), Str::lit("--"), Str::lit("mode.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
if !(match compute_git_changes_inner(&mode_file) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 10;
}
// Worktree symlink replacing a tracked regular file yields no markers.
let wt_link: Str = rt::text(&[&repo, &"/wt_link.txt"]);
match rt::sys::write_text(&wt_link, "orig\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("wt_link.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::fs::remove(&wt_link) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match rt::sys::fs::symlink("mode.txt", &wt_link) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
if !(match compute_git_changes_inner(&wt_link) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 11;
}
// Indexed symlink replaced by a regular file yields no markers.
let ix_link: Str = rt::text(&[&repo, &"/ix_link.txt"]);
match rt::sys::fs::symlink("mode.txt", &ix_link) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("ix_link.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::fs::remove(&ix_link) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match rt::sys::write_text(&ix_link, "now regular\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
if !(match compute_git_changes_inner(&ix_link) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 12;
}
// GIT_DIFF_LIMIT: oversized worktree file returns empty; oversized staged blob fails ObjectTooLarge.
let big: Str = rt::text(&[&repo, &"/big.txt"]);
match rt::sys::write_text(&big, "small\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("big.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
let big_bytes: Vec<u8> = vec![b'a'; (GIT_DIFF_LIMIT + 1) as usize];
match rt::sys::fs::write(&big, &big_bytes) { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
if !(match compute_git_changes_inner(&big) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) }).is_empty() {
return 13;
}
match dg_git_ok(&repo, &env, &[Str::lit("add"), Str::lit("--"), Str::lit("big.txt")]) { Ok(v) => v, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
match rt::sys::write_text(&big, "small\n") { Ok(v) => v, Err(e) => break 'try_36 Err(rt::OneOf3::B(e)) };
let staged_too_large: bool = match 'try_37: {
let _ = match compute_git_changes_inner(&big) { Ok(v) => v, Err(e) => break 'try_37 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::A(GitReadError::ObjectTooLarge)) => true, Err(e) => break 'try_36 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }), };
if !staged_too_large {
return 14;
}
if !compute_git_changes(&big).is_empty() {
return 15;
}
Ok(0)
} { Ok(v) => v, Err(rt::OneOf3::B(IoError { .. })) => 20, Err(rt::OneOf3::C(Nonzero { .. })) => 21, Err(rt::OneOf3::A(GitReadError::Index)) => 22, Err(rt::OneOf3::A(_)) => 23, }
}

#[test]
fn compute_git_changes_handles_posix_backslashes_index_flags_symlinks_and_size_limits() {
rt::testing::check(|| {
let host_path: Str = ({
let _layer_38 = rt::sys::SystemEnv::provide();

rt::sys::env::var("PATH")
}).unwrap_or_else(|| Str::lit("/usr/bin:/bin"));
{
let _layer_39 = rt::sys::SystemFs::provide();
let _layer_40 = rt::sys::env::Test::provide();
let _layer_41 = rt::sys::SystemProcess::provide();

let td: TempDir = rt::TempDir::with_prefix("bbat-git-gate")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
// SAFETY: the harness thread only waits and holds no lock needed by the child.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(30);
rt::host::sys::proc_sys::_exit(verify_gating_child(&root, &host_path));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
let code: i32 = (status >> 8) & 255;
assert_eq!(code, 0);
Ok(())
}
});
}
