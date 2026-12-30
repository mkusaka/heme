//! `pkg/walk/walk_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_ignore_leaf::*;

pub fn bytes(s: &str) -> Vec<u8> {
s.as_bytes().to_vec()
}

/// A fresh empty root at `/tmp/walk-test-<name>`, with any tree a previous run left removed.
pub fn fresh(name: &str) -> Result<Str, IoError> {
let root: Str = rt::text(&[&"/tmp/walk-test-", &name]);
rt::sys::fs::remove_tree(&root)?;
rt::sys::fs::make_dir_all(&root)?;
Ok(root)
}

/// Drive-absolute variant of `fresh` for deep trees past Win32 `MAX_PATH`, so `pal_win_paths`
/// can attach the `\\?\` long-path prefix on Windows.
pub(crate) fn fresh_abs(name: &str) -> Result<Str, IoError> {
let root: Str = {
rt::text(&[&"/tmp/walk-test-", &name])
};
rt::sys::fs::remove_tree(&root)?;
rt::sys::fs::make_dir_all(&root)?;
Ok(root)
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
rt::sys::fs::write(&rt::path::join(root, "keep.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "a.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "README.md"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "scratch.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "secret.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "build/x.rs"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, ".hid/h.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "src/main.rs"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "src/nested/deep.rs"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "src/nested/a.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(root, "src/nested/keep.log"), &bytes("x"))
}

/// Every file a walk yields, as a root-relative path, sorted so a test can name them.
pub fn files(opts: &Options) -> Vec<Str> {
let mut w: Walk = Walk::new(opts.clone());
collect_walk_files(&mut w)
}

pub fn one_root(root: &str) -> Options {
Options::from_strs(&[rt::owned(&root)])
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

#[test]
fn the_glob_matcher_is_linear_on_many_stars_and_understands_and() {
rt::testing::check(|| {
let stars: Str = Str::lit("*a*a*a*a*a*a*a*a*a*b");
let long: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
assert!(!glob_at(&stars, 0, &long, 0, CaseMode::Sensitive));
assert!(glob_at(&stars, 0, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab", 0, CaseMode::Sensitive));
assert!(glob_at("*.log", 0, "x.log", 0, CaseMode::Sensitive));
assert!(!glob_at("*.log", 0, "a/x.log", 0, CaseMode::Sensitive));
assert!(glob_at("**/x.log", 0, "a/b/x.log", 0, CaseMode::Sensitive));
assert!(glob_at("a?c", 0, "abc", 0, CaseMode::Sensitive));
assert!(!glob_at("a?c", 0, "a/c", 0, CaseMode::Sensitive));
assert!(glob_at("ABC", 0, "abc", 0, CaseMode::Insensitive));
assert!(!glob_at("ABC", 0, "abc", 0, CaseMode::Sensitive));
Ok(())
});
}

#[test]
fn a_double_star_spans_zero_or_many_segments_at_any_depth() {
rt::testing::check(|| {
assert!(glob_at("**/*.log", 0, "x.log", 0, CaseMode::Sensitive));
assert!(glob_at("**/*.log", 0, "a/x.log", 0, CaseMode::Sensitive));
assert!(glob_at("**/*.log", 0, "a/b/c/x.log", 0, CaseMode::Sensitive));
assert!(!glob_at("**/*.log", 0, "a/b/c/x.log.gz", 0, CaseMode::Sensitive));
assert!(glob_at("**/x", 0, "x", 0, CaseMode::Sensitive));
assert!(glob_at("a/**/b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a/**/b", 0, "a/x/y/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a/*/b", 0, "a/x/y/b", 0, CaseMode::Sensitive));
assert!(glob_at("*", 0, "leaf", 0, CaseMode::Sensitive));
assert!(!glob_at("*", 0, "a/leaf", 0, CaseMode::Sensitive));
Ok(())
});
}

#[test]
fn character_classes_support_sets_ranges_negation_leading_dashes_escapes_and_unclosed() {
rt::testing::check(|| {
// Linux kernel *.[oa] and CPython *.py[cod]
assert!(glob_at("*.[oa]", 0, "foo.o", 0, CaseMode::Sensitive));
assert!(glob_at("*.[oa]", 0, "lib.a", 0, CaseMode::Sensitive));
assert!(!glob_at("*.[oa]", 0, "foo.c", 0, CaseMode::Sensitive));
assert!(!glob_at("*.[oa]", 0, "foo.oa", 0, CaseMode::Sensitive));
assert!(glob_at("*.py[cod]", 0, "mod.pyc", 0, CaseMode::Sensitive));
assert!(glob_at("*.py[cod]", 0, "mod.pyo", 0, CaseMode::Sensitive));
assert!(glob_at("*.py[cod]", 0, "mod.pyd", 0, CaseMode::Sensitive));
assert!(!glob_at("*.py[cod]", 0, "mod.py", 0, CaseMode::Sensitive));
// Ranges & negation [!...] / [^...]
assert!(glob_at("[a-z][0-9]", 0, "k7", 0, CaseMode::Sensitive));
assert!(!glob_at("[a-z][0-9]", 0, "K7", 0, CaseMode::Sensitive));
assert!(glob_at("[a-f]", 0, "C", 0, CaseMode::Insensitive));
assert!(glob_at("[A-F]", 0, "c", 0, CaseMode::Insensitive));
assert!(glob_at("n[!0-9].txt", 0, "na.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("n[!0-9].txt", 0, "n5.txt", 0, CaseMode::Sensitive));
assert!(glob_at("m[^0-9].txt", 0, "ma.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("m[^0-9].txt", 0, "m5.txt", 0, CaseMode::Sensitive));
// Leading literal ], leading/trailing literal -, escaped chars, inverted range
assert!(glob_at("r[]a].txt", 0, "r].txt", 0, CaseMode::Sensitive));
assert!(glob_at("r[]a].txt", 0, "ra.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("r[]a].txt", 0, "rb.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("[!]]", 0, "]", 0, CaseMode::Sensitive));
assert!(glob_at("[!]]", 0, "x", 0, CaseMode::Sensitive));
assert!(glob_at("d[!]-z].txt", 0, "d-.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("d[!]-z].txt", 0, "d].txt", 0, CaseMode::Sensitive));
assert!(!glob_at("d[!]-z].txt", 0, "da.txt", 0, CaseMode::Sensitive));
assert!(glob_at("a[-z].txt", 0, "a-.txt", 0, CaseMode::Sensitive));
assert!(glob_at("a[-z].txt", 0, "az.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("a[-z].txt", 0, "am.txt", 0, CaseMode::Sensitive));
assert!(glob_at("b[a-].txt", 0, "ba.txt", 0, CaseMode::Sensitive));
assert!(glob_at("b[a-].txt", 0, "b-.txt", 0, CaseMode::Sensitive));
assert!(glob_at("c[\\!a].txt", 0, "c!.txt", 0, CaseMode::Sensitive));
assert!(glob_at("c[\\!a].txt", 0, "ca.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("c[\\!a].txt", 0, "cb.txt", 0, CaseMode::Sensitive));
assert!(glob_at("[a\\]]", 0, "]", 0, CaseMode::Sensitive));
assert!(glob_at("[a\\]]", 0, "a", 0, CaseMode::Sensitive));
assert!(!glob_at("f[c-a].txt", 0, "fb.txt", 0, CaseMode::Sensitive));
// Unclosed [ treated literally without OOB or hang
assert!(glob_at("u[abc.txt", 0, "u[abc.txt", 0, CaseMode::Sensitive));
assert!(!glob_at("u[abc.txt", 0, "ua.txt", 0, CaseMode::Sensitive));
assert!(glob_at("u[", 0, "u[", 0, CaseMode::Sensitive));
assert!(glob_at("u[!", 0, "u[!", 0, CaseMode::Sensitive));
assert!(glob_at("u[]", 0, "u[]", 0, CaseMode::Sensitive));
assert!(glob_at("a[b-", 0, "a[b-", 0, CaseMode::Sensitive));
assert!(glob_at("a[b\\]", 0, "a[b]", 0, CaseMode::Sensitive));
assert!(!glob_at("a[b/c]d", 0, "a/d", 0, CaseMode::Sensitive));
Ok(())
});
}

#[test]
fn brace_expansion_handles_extensions_nesting_paths_escapes_and_enforces_the_dos_cap() {
rt::testing::check(|| {
// Fast extension path (*.{c,h}, *.{ts,tsx}, *.{tar.gz,zip})
assert!(glob_at("*.{c,h}", 0, "main.c", 0, CaseMode::Sensitive));
assert!(glob_at("*.{c,h}", 0, "defs.h", 0, CaseMode::Sensitive));
assert!(!glob_at("*.{c,h}", 0, "main.rs", 0, CaseMode::Sensitive));
assert!(!glob_at("*.{c,h}", 0, "src/main.c", 0, CaseMode::Sensitive));
assert!(glob_at("*.{c,h}", 0, "MAIN.C", 0, CaseMode::Insensitive));
assert!(glob_at("*.{c,h}", 0, ".c", 0, CaseMode::Sensitive));
assert!(!glob_at("*.{c,h}", 0, "c", 0, CaseMode::Sensitive));
assert!(glob_at("*.{tar.gz,zip}", 0, "pkg.tar.gz", 0, CaseMode::Sensitive));
assert!(glob_at("*.{tar.gz,zip}", 0, "pkg.zip", 0, CaseMode::Sensitive));
assert!(!glob_at("*.{tar.gz,zip}", 0, "pkg.gz", 0, CaseMode::Sensitive));
// Glob.parse + allowed/excluded (bgrep -g '*.{ts,tsx}')
let ts: Vec<Glob> = vec![Glob::parse("*.{ts,tsx}")];
assert!(allowed(&ts, "src/app.ts", EntryKind::File));
assert!(allowed(&ts, "src/view.tsx", EntryKind::File));
assert!(!allowed(&ts, "src/app.js", EntryKind::File));
// Multi-group with /, nested, single, empty alt, escaped, inside [...]
let dirs: Vec<Glob> = vec![Glob::parse("{src,inc}/*.{c,h}")];
assert!(allowed(&dirs, "src/a.c", EntryKind::File));
assert!(allowed(&dirs, "inc/b.h", EntryKind::File));
assert!(!allowed(&dirs, "lib/a.c", EntryKind::File));
assert!(!allowed(&dirs, "x/src/a.c", EntryKind::File));
assert!(glob_at("x.{a,{b,c}}", 0, "x.a", 0, CaseMode::Sensitive));
assert!(glob_at("x.{a,{b,c}}", 0, "x.b", 0, CaseMode::Sensitive));
assert!(glob_at("x.{a,{b,c}}", 0, "x.c", 0, CaseMode::Sensitive));
assert!(glob_at("x.{a}", 0, "x.a", 0, CaseMode::Sensitive));
assert!(glob_at("x.{a,}", 0, "x.a", 0, CaseMode::Sensitive));
assert!(!glob_at("x.{a,}", 0, "x.", 0, CaseMode::Sensitive));
assert!(glob_at("x.{}", 0, "x.{}", 0, CaseMode::Sensitive));
assert!(glob_at("x.{a,b", 0, "x.{a,b", 0, CaseMode::Sensitive));
assert!(glob_at("a\\{b,c\\}", 0, "a{b,c}", 0, CaseMode::Sensitive));
assert!(!glob_at("a\\{b,c\\}", 0, "ab", 0, CaseMode::Sensitive));
assert!(glob_at("[{a,b}]", 0, "{", 0, CaseMode::Sensitive));
assert!(glob_at("[{a,b}]", 0, ",", 0, CaseMode::Sensitive));
// Bounded DoS cap: 2^12 = 4096 variants capped at <= MAX_BRACE_VARIANTS (256)
let bomb: Str = Str::lit("{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}");
let expanded: Vec<Str> = expand_braces(&bomb);
assert!((expanded.len() as u64) <= MAX_BRACE_VARIANTS);
assert!(!glob_at(&bomb, 0, "aaaaaaaaaaaa", 0, CaseMode::Sensitive));
// Deeply nested single-branch braces terminate cleanly under MAX_BRACE_PASSES
let mut deep: Str = Str::lit("x");
for _i in 0u64..50 {
deep = rt::text(&[&"{", &deep, &"}"]);
}
let deep_out: Vec<Str> = expand_braces(&deep);
assert_eq!(deep_out.len() as u64, 1);
Ok(())
});
}

#[test]
fn brace_expansion_stays_under_max_brace_bytes_and_each_ignore_file_s_bracebudget() {
rt::testing::check(|| {
let mut lit: Str = Str::lit("x");
for _i in 0u64..18 {
lit = rt::str_concat(&lit, &lit);
}
let groups: Str = Str::lit("{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}");
// A long literal times 256 variants would copy it 256 times: the group stays literal instead.
let bomb: Str = rt::str_concat(&groups, &lit);
let out: Vec<Str> = expand_braces(&bomb);
assert!(out.len() == 1 && out[0] == bomb);
// A mid-size literal expands only as far as MAX_BRACE_BYTES allows.
let mid: Str = rt::str_concat(&groups, &lit[..300]);
let mut total: u64 = 0;
for v in expand_braces(&mid).iter() {
total = total + v.len() as u64;
}
assert!(total <= MAX_BRACE_BYTES);
assert_eq!(expand_braces("{a,b}{c,d}.x").len() as u64, 4);
// An ignore line over MAX_BRACE_BYTES becomes one rule on both the flat and nested paths.
let mut one: Ignore = Ignore::empty();
one.add("", &rt::str_concat(&bomb, "\n"));
assert_eq!(one.rules.len() as u64, 1);
let mut flat: Ignore = Ignore::empty();
flat.add("", &rt::str_concat(&rt::str_concat("{a,b,c}", &lit), "\n"));
assert_eq!(flat.rules.len() as u64, 1);
// 257 lines of 256 variants pass MAX_BRACE_FILE_VARIANTS: the 257th line and every brace line
// after it stay one literal rule each (like a group past MAX_BRACE_VARIANTS), while the lines
// inside the budget keep matching.
let mut text: Str = Str::new();
for _i in 0u64..257 {
text = rt::str_concat(&text, "{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}x\n");
}
text = rt::str_concat(&text, "{q,r}.log\n");
let mut ig: Ignore = Ignore::empty();
ig.add("", &text);
assert_eq!(ig.rules.len() as u64, MAX_BRACE_FILE_VARIANTS + 2);
assert_eq!(&*ig.rules[ig.rules.len() - 1].pattern, "{q,r}.log");
assert!(ig.ignored("ababababx", EntryKind::File) && ig.ignored("bbbbbbbbx", EntryKind::File) && !ig.ignored("cbbbbbbbx", EntryKind::File));
// The budget is per file: the next file expands again.
ig.add("", "{m,n}.tmp\n");
assert_eq!(ig.rules.len() as u64, MAX_BRACE_FILE_VARIANTS + 4);
assert!(ig.ignored("m.tmp", EntryKind::File) && ig.ignored("n.tmp", EntryKind::File));
Ok(())
});
}

#[test]
fn backslash_escapes_trailing_spaces_tabs_and_crlf_follow_gitignore_5() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
ig.add("", "a.tmp   \r\nb.tmp\\ \nb.more\\   \nr\\\\ \nc.tmp\t\n\\#hash\n\\!bang\n!\\#keephash\n!\\!keepbang\nd\\*star\ne\\?q\nf\\[br\n\\**\n*.{foo,bar}\n   \n\\ \n");
assert!(ig.ignored("a.tmp", EntryKind::File));
assert!(!ig.ignored("a.tmp   ", EntryKind::File));
assert!(ig.ignored("b.tmp ", EntryKind::File));
assert!(!ig.ignored("b.tmp", EntryKind::File));
assert!(ig.ignored("b.more ", EntryKind::File));
assert!(!ig.ignored("b.more   ", EntryKind::File));
assert!(ig.ignored("r\\", EntryKind::File));
assert!(!ig.ignored("r\\ ", EntryKind::File));
assert!(ig.ignored("c.tmp\t", EntryKind::File));
assert!(!ig.ignored("c.tmp", EntryKind::File));
assert!(ig.ignored("#hash", EntryKind::File));
assert!(ig.ignored("!bang", EntryKind::File));
assert!(!ig.ignored("#keephash", EntryKind::File));
assert!(!ig.ignored("!keepbang", EntryKind::File));
assert!(ig.ignored("d*star", EntryKind::File));
assert!(!ig.ignored("dxstar", EntryKind::File));
assert!(ig.ignored("e?q", EntryKind::File));
assert!(!ig.ignored("exq", EntryKind::File));
assert!(ig.ignored("f[br", EntryKind::File));
assert!(ig.ignored("*anything", EntryKind::File));
assert!(!ig.ignored("a/b", EntryKind::File));
assert!(ig.ignored("x.foo", EntryKind::File));
assert!(ig.ignored("x.bar", EntryKind::File));
assert!(!ig.ignored("x.baz", EntryKind::File));
assert!(ig.ignored(" ", EntryKind::File));
// Escaped negated hash/bang re-include previously ignored literals
let mut ig2: Ignore = Ignore::empty();
ig2.add("", "\\#*\n!\\#keep\n\\!*\n!\\!keep\n");
assert!(ig2.ignored("#drop", EntryKind::File));
assert!(!ig2.ignored("#keep", EntryKind::File));
assert!(ig2.ignored("!drop", EntryKind::File));
assert!(!ig2.ignored("!keep", EntryKind::File));
Ok(())
});
}

#[test]
fn an_ignore_line_that_is_only_a_bang_or_a_slash_is_skipped_not_read_past_its_end() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
ig.add("", "!\n/\n!/\n");
assert_eq!(ig.rules.len() as u64, 0);
ig.add("", "a.tmp\n!b.tmp\n");
assert_eq!(ig.rules.len() as u64, 2);
assert!(ig.ignored("a.tmp", EntryKind::File));
assert!(!ig.ignored("b.tmp", EntryKind::File));
Ok(())
});
}

#[test]
fn ignore_rules_cover_basenames_anchors_directories_and_negation() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
ig.add("", "*.tmp\n/root.txt\nsrc/*.x\nbuild/\n!keep.tmp\n");
assert!(ig.ignored("a/b.tmp", EntryKind::File));
assert!(!ig.ignored("a/keep.tmp", EntryKind::File));
assert!(ig.ignored("root.txt", EntryKind::File));
assert!(!ig.ignored("a/root.txt", EntryKind::File));
assert!(ig.ignored("src/one.x", EntryKind::File));
assert!(!ig.ignored("a/src/one.x", EntryKind::File));
assert!(ig.ignored("build", EntryKind::Dir));
assert!(!ig.ignored("build", EntryKind::File));
Ok(())
});
}

#[test]
fn globs_preserve_dir_only_leading_slash_anchors_and_last_match_wins_negation() {
rt::testing::check(|| {
let dir_only: Vec<Glob> = vec![Glob::parse("build/")];
assert!(excluded(&dir_only, "build", EntryKind::Dir));
assert!(excluded(&dir_only, "src/build", EntryKind::Dir));
assert!(!excluded(&dir_only, "build", EntryKind::File));
assert!(!excluded(&dir_only, "build.rs", EntryKind::Dir));
let keep: Vec<Glob> = vec![Glob::parse("build/"), Glob::parse("!build")];
assert!(!excluded(&keep, "build", EntryKind::Dir));
let rooted: Glob = Glob::parse("/build");
assert!(rooted.anchored && !rooted.dir_only && rooted.pattern == "build");
assert!(rooted.matches("build", EntryKind::Dir));
assert!(rooted.matches("build", EntryKind::File));
assert!(!rooted.matches("src/build", EntryKind::Dir));
let rooted_dir: Glob = Glob::parse("/build/");
assert!(rooted_dir.anchored && rooted_dir.dir_only && rooted_dir.pattern == "build");
assert!(rooted_dir.matches("build", EntryKind::Dir));
assert!(!rooted_dir.matches("build", EntryKind::File));
assert!(!rooted_dir.matches("src/build", EntryKind::Dir));
assert!(!Glob::parse("").matches("", EntryKind::File));
assert!(!Glob::parse("!").matches("", EntryKind::File));
assert!(!Glob::parse("/").matches("", EntryKind::Dir));
assert!(!Glob::parse("!/").matches("", EntryKind::Dir));
let only: Vec<Glob> = vec![Glob::parse("*.txt"), Glob::parse("!no.txt")];
assert!(allowed(&only, "a.txt", EntryKind::File));
assert!(!allowed(&only, "a.md", EntryKind::File));
assert!(!allowed(&only, "no.txt", EntryKind::File));
// Last match wins: a later positive re-includes what an earlier negation dropped.
let reopen: Vec<Glob> = vec![Glob::parse("!*.log"), Glob::parse("keep.log")];
assert!(allowed(&reopen, "keep.log", EntryKind::File));
assert!(allowed(&reopen, "sub/keep.log", EntryKind::File));
assert!(!allowed(&reopen, "a.log", EntryKind::File));
assert!(!allowed(&reopen, "a.txt", EntryKind::File));
let reclose: Vec<Glob> = vec![Glob::parse("keep.log"), Glob::parse("!*.log")];
assert!(!allowed(&reclose, "keep.log", EntryKind::File));
let neg_only: Vec<Glob> = vec![Glob::parse("!*.log")];
assert!(allowed(&neg_only, "a.txt", EntryKind::File));
assert!(!allowed(&neg_only, "a.log", EntryKind::File));
Ok(())
});
}

#[test]
fn a_walk_applies_nested_negated_ignore_and_git_info_exclude_rules() {
rt::testing::check(|| {
{
let _layer_6 = rt::sys::SystemFs::provide();

let root: Str = fresh("nested")?;
fixture(&root)?;
assert!(same(&files(&one_root(&root)), &vec![Str::lit("README.md"), Str::lit("keep.log"), Str::lit("src/main.rs"), Str::lit("src/nested/keep.log")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn walking_a_subdir_inherits_parent_git_gitignore_info_exclude_ignore_and_rgignore() {
rt::testing::check(|| {
{
let _layer_9 = rt::sys::SystemFs::provide();

let root: Str = fresh("ancestors")?;
let repo: Str = rt::path::join(&root, "repo");
let sub: Str = rt::path::join(&repo, "sub");
let deep: Str = rt::path::join(&sub, "deep");
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git/info"))?;
rt::sys::fs::make_dir_all(&deep)?;
// Outer dir above .git: .gitignore must NOT apply, .ignore & .rgignore MUST apply.
rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.outer_git\n"))?;
rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("*.outer_ig\n"))?;
rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &bytes("*.outer_rg\n"))?;
// Repo root: info/exclude + anchored & unanchored .gitignore + .ignore + .rgignore.
rt::sys::fs::write(&rt::path::join(&repo, ".git/info/exclude"), &bytes("*.excl\n"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &bytes("*.[oa]\n/sub/only_sub.txt\n/only_root.txt\nsub/deep/x.txt\n!keep.o\n"))?;
rt::sys::fs::write(&rt::path::join(&sub, ".gitignore"), &bytes("*.sub_drop\n!sub_keep.a\n"))?;
for &f in ["a.outer_git", "a.outer_ig", "a.outer_rg", "a.excl", "drop.o", "keep.o", "drop.a", "sub_keep.a", "only_sub.txt", "only_root.txt", "drop.sub_drop", "ok.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&sub, f), &bytes("x"))?;
}
for &f in ["only_sub.txt", "x.txt", "ok.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&deep, f), &bytes("x"))?;
}
let got: Vec<Str> = files(&one_root(&sub));
assert!(same(&got, &vec![Str::lit("a.outer_git"), Str::lit("deep/ok.txt"), Str::lit("deep/only_sub.txt"), Str::lit("keep.o"), Str::lit("ok.txt"), Str::lit("only_root.txt"), Str::lit("sub_keep.a")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn rgignore_overrides_ignore_overrides_gitignore_overrides_info_exclude_across_directories() {
rt::testing::check(|| {
{
let _layer_11 = rt::sys::SystemFs::provide();

let root: Str = fresh("precedence")?;
let sub: Str = rt::path::join(&root, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info"))?;
rt::sys::fs::make_dir_all(&sub)?;
// Same-dir chain: *.p ignored by .gitignore, kept by .ignore, re-ignored by .rgignore
rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &bytes("*.c\n!x.d\n"))?;
rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("!x.c\n*.d\n*.p\n*.q\n"))?;
rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("!*.p\n!*.q\n*.a\n"))?;
rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &bytes("*.p\n*.b\n"))?;
// Child lower-tier rules cannot override parent higher-tier rules
rt::sys::fs::write(&rt::path::join(&sub, ".gitignore"), &bytes("!x.a\n"))?;
rt::sys::fs::write(&rt::path::join(&sub, ".ignore"), &bytes("!x.b\n"))?;
for &f in ["x.a", "x.b", "x.c", "x.d", "x.p", "x.q"].iter() {
rt::sys::fs::write(&rt::path::join(&sub, f), &bytes("x"))?;
}
assert!(same(&files(&one_root(&root)), &vec![Str::lit("sub/x.c"), Str::lit("sub/x.q")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn git_worktree_pointer_files_gitdir_commondir_and_nested_submodules_isolate_properly() {
rt::testing::check(|| {
{
let _layer_14 = rt::sys::SystemFs::provide();

let root: Str = fresh("worktree")?;
let main_git: Str = rt::path::join(&root, "main/.git");
let wt_git: Str = rt::path::join(&main_git, "worktrees/wt1");
let wt_dir: Str = rt::path::join(&root, "wt1");
let wt_sub: Str = rt::path::join(&wt_dir, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&main_git, "info"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&wt_git, "info"))?;
rt::sys::fs::make_dir_all(&wt_sub)?;
rt::sys::fs::write(&rt::path::join(&main_git, "info/exclude"), &bytes("*.commexcl\n"))?;
rt::sys::fs::write(&rt::path::join(&wt_git, "info/exclude"), &bytes("*.wtexcl\n"))?;
rt::sys::fs::write(&rt::path::join(&wt_git, "commondir"), &bytes("../..\n"))?;
rt::sys::fs::write(&rt::path::join(&wt_dir, ".git"), &bytes(&rt::text(&[&"gitdir: ", &wt_git, &"\n"])))?;
for &f in ["a.commexcl", "b.wtexcl", "ok.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&wt_sub, f), &bytes("x"))?;
}
// Walking worktree root
let mut w1: Walk = Walk::new(one_root(&wt_dir));
let g1: Vec<Str> = collect_walk_files(&mut w1);
assert!(same(&g1, &vec![Str::lit("sub/b.wtexcl"), Str::lit("sub/ok.txt")]));
assert!(matches!(w1.bad, None));
// Walking worktree subdir
assert!(same(&files(&one_root(&wt_sub)), &vec![Str::lit("b.wtexcl"), Str::lit("ok.txt")]));
// Nested submodule using relative gitdir (no commondir): isolates parent .gitignore
let submod_git: Str = rt::path::join(&root, "outer/.git/modules/mod1");
let outer: Str = rt::path::join(&root, "outer");
let mod1: Str = rt::path::join(&outer, "mod1");
rt::sys::fs::make_dir_all(&rt::path::join(&submod_git, "info"))?;
rt::sys::fs::make_dir_all(&mod1)?;
rt::sys::fs::write(&rt::path::join(&outer, ".gitignore"), &bytes("*.outer\n"))?;
rt::sys::fs::write(&rt::path::join(&outer, ".ignore"), &bytes("*.outer_ig\n"))?;
rt::sys::fs::write(&rt::path::join(&mod1, ".git"), &bytes("gitdir: ../.git/modules/mod1\n"))?;
rt::sys::fs::write(&rt::path::join(&submod_git, "info/exclude"), &bytes("*.subexcl\n"))?;
rt::sys::fs::write(&rt::path::join(&mod1, ".gitignore"), &bytes("*.subgit\n"))?;
rt::sys::fs::write(&rt::path::join(&outer, "top.outer"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&outer, "z_after.outer"), &bytes("x"))?;
for &f in ["in.outer", "in.outer_ig", "in.subexcl", "in.subgit", "ok.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&mod1, f), &bytes("x"))?;
}
assert!(same(&files(&one_root(&outer)), &vec![Str::lit("mod1/in.outer"), Str::lit("mod1/ok.txt")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn resolve_global_ignore_and_global_gitignore_apply_inside_repos_with_gitconfig_xdg_and_home_precedence() {
rt::testing::check(|| {
let cfg: Str = Str::lit("# top comment\n[user]\n\texcludesFile = /wrong\n[core \"sub\"]\n\texcludesFile = /also_wrong\n[CORE]\n\tEXCLUDESFILE = ~/.first\n\texcludesFile = \"~/my dir/gi;1\" # inline comment\n");
assert!(matches!(parse_gitconfig_excludes(cfg.as_bytes(), "/home/user"), ExcludesFile::Set(Some(p)) if p == "/home/user/my dir/gi;1"));
assert!(matches!(parse_gitconfig_excludes(b"[core]\n\texcludesfile = ~other/gi\n", "/home/user"), ExcludesFile::Set(None)));
assert!(matches!(parse_gitconfig_excludes(b"[core]\n\texcludesfile = ~/gi\n", ""), ExcludesFile::Set(None)));
assert!(matches!(parse_gitconfig_excludes(b"[core]\n\texcludesfile = /a\n\texcludesfile = \n", "/home/user"), ExcludesFile::Set(None)));
assert!(matches!(parse_gitconfig_excludes(b"[core] excludesfile = /abs/ignore ; note\r\n", "/home/user"), ExcludesFile::Set(Some(p2)) if p2 == "/abs/ignore"));
{
let _layer_18 = rt::sys::SystemFs::provide();

let root: Str = fresh("globalig")?;
let home: Str = rt::path::join(&root, "home");
let xdg: Str = rt::path::join(&root, "xdg");
let repo: Str = rt::path::join(&root, "repo");
let plain: Str = rt::path::join(&root, "plain");
rt::sys::fs::make_dir_all(&rt::path::join(&home, ".config/git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&xdg, "git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git"))?;
rt::sys::fs::make_dir_all(&plain)?;
// Precedence of resolve_global_ignore: empty -> None, HOME -> ~/.config/git/ignore,
// XDG -> $XDG_CONFIG_HOME/git/ignore, ~/.gitconfig core.excludesFile -> overrides XDG.
assert!(matches!(resolve_global_ignore("", ""), None));
let want_home: Str = rt::path::join(&home, ".config/git/ignore");
assert!(matches!(resolve_global_ignore(&home, ""), Some(rh) if rh == want_home));
let want_xdg: Str = rt::path::join(&xdg, "git/ignore");
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(rx) if rx == want_xdg));
let custom_gi: Str = rt::path::join(&home, ".my_global_ignore");
rt::sys::fs::write(&rt::path::join(&home, ".gitconfig"), &bytes("[core]\n\texcludesFile = ~/.my_global_ignore\n"))?;
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(rc) if rc == custom_gi));
// Global file with valid rules + an invalid UTF-8 line still applies valid rules.
let mut gi_bytes: Vec<u8> = "*.swp\n".as_bytes().to_vec();
gi_bytes.push(0xff);
gi_bytes.push(10);
for &b in "!keep.swp\n*.bak\n".as_bytes().to_vec().iter() {
gi_bytes.push(b);
}
rt::sys::fs::write(&custom_gi, &gi_bytes)?;
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &bytes("!local.swp\n"))?;
for &f in ["drop.swp", "drop.bak", "keep.swp", "local.swp", "ok.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&repo, f), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&plain, f), &bytes("x"))?;
}
// Default Options.global_ignore is None -> no implicit global gitignore loaded.
assert!(same(&files(&Options::from_strs(&[repo.clone()])), &vec![Str::lit("drop.bak"), Str::lit("drop.swp"), Str::lit("keep.swp"), Str::lit("local.swp"), Str::lit("ok.txt")]));
// Wired via resolve_global_ignore(home, xdg) -> applies inside repos, overridden by .gitignore.
let mut in_repo: Options = Options::from_strs(&[repo.clone()]);
in_repo.global_ignore = resolve_global_ignore(&home, &xdg);
assert!(same(&files(&in_repo), &vec![Str::lit("keep.swp"), Str::lit("local.swp"), Str::lit("ok.txt")]));
// Outside a git repo, global gitignore must NOT apply.
let mut out_repo: Options = Options::from_strs(&[plain]);
out_repo.global_ignore = resolve_global_ignore(&home, &xdg);
assert!(same(&files(&out_repo), &vec![Str::lit("drop.bak"), Str::lit("drop.swp"), Str::lit("keep.swp"), Str::lit("local.swp"), Str::lit("ok.txt")]));
// Missing global gitignore does not set w.bad.
let mut missing: Options = Options::from_strs(&[repo]);
missing.global_ignore = Some(rt::path::join(&root, "does_not_exist"));
let mut wm: Walk = Walk::new(missing);
loop {
if matches!(wm.next(), None) {
break;
}
}
assert!(matches!(wm.bad, None));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn resolve_global_ignore_disables_default_fallback_on_explicit_empty_core_excludesfile() {
rt::testing::check(|| {
{
let _layer_23 = rt::sys::SystemEnv::provide();
let _layer_24 = rt::sys::SystemFs::provide();

let td = rt::TempDir::with_prefix("walk_globalig_empty")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = rt::TempDir::path(td);
let home: Str = rt::path::join(&root, "home");
let xdg: Str = rt::path::join(&root, "xdg");
let repo: Str = rt::path::join(&root, "repo");
let gitconfig: Str = rt::path::join(&home, ".gitconfig");
let want_home: Str = rt::path::join(&home, ".config/git/ignore");
let want_xdg: Str = rt::path::join(&xdg, "git/ignore");
let custom_ignore: Str = rt::path::join(&home, "custom_ignore");
rt::sys::fs::make_dir_all(&rt::path::join(&home, ".config/git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&xdg, "git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git"))?;
rt::sys::fs::write(&want_home, &bytes("*.secret\n"))?;
rt::sys::fs::write(&want_xdg, &bytes("*.xdg\n"))?;
rt::sys::fs::write(&custom_ignore, &bytes("*.custom\n"))?;
for &name in ["a.secret", "b.xdg", "c.custom", "keep.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&repo, name), &bytes("x"))?;
}
let disabled_configs = ["[core]\n\texcludesFile = \"\"\n", "[core]\n\texcludesFile =\n", "[core]\n\texcludesFile =   \t  \n", "[core]\n\texcludesFile = # comment\n", "[core]\n\texcludesFile = ; comment\n", "[core]\n\texcludesFile = \"\" # comment\n", "[core]\n\texcludesFile = \"\" \"\"\n", "[core]\n\texcludesFile = \"\"\t\"\" # comment\n", "\u{feff}[core]\n\texcludesFile = \"\"\n", "\u{feff}[core]\n\texcludesFile =\n", "[core]\r\n\texcludesFile =\r\n", "[core] excludesFile = \"\"", "[core]\n\texcludesFile = ~/custom_ignore\n\texcludesFile = \"\"\n", "[core]\n\texcludesFile = ~/custom_ignore\n[user]\n\tname = x\n[core]\n\texcludesFile =\n", "[core]\n\texcludesFile = \"\"\n[core \"sub\"]\n\texcludesFile = ~/custom_ignore\n", "[core]\n\texcludesFile = ~other/gi\n", "[core]\n\texcludesFile = \"\"\n\texcludesFile = ~other/gi\n"];
for &config in disabled_configs.iter() {
rt::sys::fs::write(&gitconfig, &bytes(config))?;
assert!(matches!(resolve_global_ignore(&home, ""), None));
assert!(matches!(resolve_global_ignore(&home, &xdg), None));
}
// Absent, unrelated-section, bare (missing `=`), unclosed-quote, and double-BOM configs keep the default.
let fallback_configs = ["", "[core]\n\tautocrlf = false\n", "[user]\n\texcludesFile = \"\"\n", "[core \"sub\"]\n\texcludesFile = \"\"\n", "[core]\n\texcludesFile\n", "[core]\n\texcludesFile = \"\n", "\u{feff}\u{feff}[core]\n\texcludesFile = \"\"\n"];
for &config in fallback_configs.iter() {
rt::sys::fs::write(&gitconfig, &bytes(config))?;
assert!(matches!(resolve_global_ignore(&home, ""), Some(rh) if rh == want_home));
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(rx) if rx == want_xdg));
}
let custom_configs = ["[core]\n\texcludesFile = \"\"\n\texcludesFile = ~/custom_ignore\n", "[core]\n\texcludesFile =\n\texcludesFile = ~/custom_ignore\n", "[core]\n\texcludesFile = ~/custom_ignore\n\texcludesFile = \"\n", "[core]\n\texcludesFile = \"\" ~/custom_ignore\n"];
for &config in custom_configs.iter() {
rt::sys::fs::write(&gitconfig, &bytes(config))?;
assert!(matches!(resolve_global_ignore(&home, ""), Some(rc1) if rc1 == custom_ignore));
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(rc2) if rc2 == custom_ignore));
}
// Quoted whitespace is a literal path in git, not an empty value.
rt::sys::fs::write(&gitconfig, &bytes("[core]\n\texcludesFile = \"   \"\n"))?;
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(spaces) if spaces == "   "));
rt::sys::fs::write(&gitconfig, &bytes("[core]\n\texcludesFile = \" \" \"\"\n"))?;
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(kept_space) if kept_space == "  "));
// End-to-end Walk: explicit empty disables both HOME and XDG default ignores.
rt::sys::fs::write(&gitconfig, &bytes("[core]\n\texcludesFile = \"\"\n"))?;
let mut cleared_xdg: Options = Options::from_strs(&[repo.clone()]);
cleared_xdg.global_ignore = resolve_global_ignore(&home, &xdg);
assert!(same(&files(&cleared_xdg), &vec![Str::lit("a.secret"), Str::lit("b.xdg"), Str::lit("c.custom"), Str::lit("keep.txt")]));
let mut cleared_home: Options = Options::from_strs(&[repo.clone()]);
cleared_home.global_ignore = resolve_global_ignore(&home, "");
assert!(same(&files(&cleared_home), &vec![Str::lit("a.secret"), Str::lit("b.xdg"), Str::lit("c.custom"), Str::lit("keep.txt")]));
rt::sys::fs::write(&gitconfig, &bytes("[core]\n\texcludesFile = \"\"\n\texcludesFile = ~/custom_ignore\n"))?;
let mut overridden: Options = Options::from_strs(&[repo.clone()]);
overridden.global_ignore = resolve_global_ignore(&home, &xdg);
assert!(same(&files(&overridden), &vec![Str::lit("a.secret"), Str::lit("b.xdg"), Str::lit("keep.txt")]));
rt::sys::fs::write(&gitconfig, &bytes("[core]\n\tautocrlf = false\n"))?;
let mut default_xdg: Options = Options::from_strs(&[repo.clone()]);
default_xdg.global_ignore = resolve_global_ignore(&home, &xdg);
assert!(same(&files(&default_xdg), &vec![Str::lit("a.secret"), Str::lit("c.custom"), Str::lit("keep.txt")]));
let mut default_home: Options = Options::from_strs(&[repo]);
default_home.global_ignore = resolve_global_ignore(&home, "");
assert!(same(&files(&default_home), &vec![Str::lit("b.xdg"), Str::lit("c.custom"), Str::lit("keep.txt")]));
Ok(())
}
});
}

#[test]
fn resolve_global_ignore_reads_xdg_git_config_with_gitconfig_precedence() {
rt::testing::check(|| {
{
let _layer_25 = rt::sys::SystemEnv::provide();
let _layer_26 = rt::sys::SystemFs::provide();

let td = rt::TempDir::with_prefix("walk_globalig_xdg")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
// Use forward slashes on Windows so unquoted gitconfig values do not strip `\`.
let root = rt::TempDir::path(td);
let home = rt::path::join(&root, "home");
let xdg = rt::path::join(&root, "xdg");
let xdg_empty = rt::path::join(&root, "xdg_empty");
let repo = rt::path::join(&root, "repo");
rt::sys::fs::make_dir_all(&rt::path::join(&home, ".config/git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&xdg, "git"))?;
rt::sys::fs::make_dir_all(&xdg_empty)?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git"))?;
let home_xdg_ig = rt::path::join(&root, "home_xdg.ignore");
let xdg_ig = rt::path::join(&root, "xdg.ignore");
let dot_ig = rt::path::join(&root, "dot.ignore");
let home_xdg_cfg = rt::path::join(&home, ".config/git/config");
let xdg_cfg = rt::path::join(&xdg, "git/config");
let dot_cfg = rt::path::join(&home, ".gitconfig");
rt::sys::fs::write(&home_xdg_cfg, &bytes(&rt::text(&[&"[core]\n\texcludesFile = ", &home_xdg_ig, &"\n"])))?;
rt::sys::fs::write(&xdg_cfg, &bytes(&rt::text(&[&"[core]\n\texcludesFile = ", &xdg_ig, &"\n"])))?;
rt::sys::fs::write(&xdg_ig, &bytes("*.secret\n"))?;
// Empty XDG_CONFIG_HOME reads ~/.config/git/config; non-empty reads $XDG_CONFIG_HOME/git/config only.
assert!(matches!(resolve_global_ignore(&home, ""), Some(p1) if p1 == home_xdg_ig));
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(p2) if p2 == xdg_ig));
assert!(matches!(resolve_global_ignore("", &xdg), Some(p3) if p3 == xdg_ig));
let want_empty_xdg = rt::path::join(&xdg_empty, "git/ignore");
assert!(matches!(resolve_global_ignore(&home, &xdg_empty), Some(p4) if p4 == want_empty_xdg));
// ~/.gitconfig without excludesFile still falls back to XDG git/config.
rt::sys::fs::write(&dot_cfg, &bytes("[user]\n\tname = Test\n"))?;
assert!(matches!(resolve_global_ignore(&home, ""), Some(p5) if p5 == home_xdg_ig));
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(p6) if p6 == xdg_ig));
// Walk applies the XDG git/config excludesFile inside a repo.
rt::sys::fs::write(&rt::path::join(&repo, "keep.txt"), &bytes("k\n"))?;
rt::sys::fs::write(&rt::path::join(&repo, "hide.secret"), &bytes("s\n"))?;
let mut opts = Options::from_strs(&[repo]);
opts.global_ignore = resolve_global_ignore(&home, &xdg);
assert!(same(&files(&opts), &vec![Str::lit("keep.txt")]));
// ~/.gitconfig with excludesFile overrides both XDG git/config files.
rt::sys::fs::write(&dot_cfg, &bytes(&rt::text(&[&"[core]\n\texcludesFile = ", &dot_ig, &"\n"])))?;
assert!(matches!(resolve_global_ignore(&home, ""), Some(p7) if p7 == dot_ig));
assert!(matches!(resolve_global_ignore(&home, &xdg), Some(p8) if p8 == dot_ig));
// Explicit empty excludesFile in ~/.gitconfig (including BOM-prefixed) stops before XDG git/config.
rt::sys::fs::write(&dot_cfg, &bytes("[core]\n\texcludesFile =\n"))?;
assert!(matches!(resolve_global_ignore(&home, ""), None) && matches!(resolve_global_ignore(&home, &xdg), None));
rt::sys::fs::write(&dot_cfg, &bytes("\u{feff}[core]\n\texcludesFile =\n"))?;
assert!(matches!(resolve_global_ignore(&home, ""), None) && matches!(resolve_global_ignore(&home, &xdg), None));
// Explicit empty excludesFile in XDG git/config stops before XDG git/ignore.
rt::sys::fs::write(&dot_cfg, &bytes("[user]\n\tname = Test\n"))?;
rt::sys::fs::write(&home_xdg_cfg, &bytes("[core]\n\texcludesFile =\n"))?;
rt::sys::fs::write(&xdg_cfg, &bytes("[core]\n\texcludesFile =\n"))?;
assert!(matches!(resolve_global_ignore(&home, ""), None) && matches!(resolve_global_ignore(&home, &xdg), None));
Ok(())
}
});
}

#[test]
fn hidden_entries_git_and_ignore_files_are_the_caller_s_choice() {
rt::testing::check(|| {
{
let _layer_27 = rt::sys::SystemFs::provide();

let root: Str = fresh("hidden")?;
fixture(&root)?;
let mut plain: Options = one_root(&root);
plain.hidden = true;
plain.no_ignore = true;
plain.enter_git = true;
let all: Vec<Str> = files(&plain);
assert_eq!(all.len() as u64, 15);
assert!(all.iter().any(|item__| item__ == ".git/info/exclude"));
assert!(all.iter().any(|item__| item__ == ".hid/h.txt"));
assert!(all.iter().any(|item__| item__ == "build/x.rs"));
assert!(all.iter().any(|item__| item__ == "a.log"));
let mut kept: Options = one_root(&root);
kept.hidden = true;
let shown: Vec<Str> = files(&kept);
assert_eq!(shown.len() as u64, 8);
assert!(shown.iter().any(|item__| item__ == ".gitignore"));
assert!(!shown.iter().any(|item__| item__ == ".git/info/exclude"));
assert!(shown.iter().any(|item__| item__ == ".hid/h.txt"));
assert!(!shown.iter().any(|item__| item__ == "a.log"));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn non_utf_8_ignore_bytes_record_w_bad_when_report_non_utf8_is_set_and_a_directory_named_gitignore_is_walked_quietly() {
rt::testing::check(|| {
{
let _layer_30 = rt::sys::SystemFs::provide();

// A *directory* wearing the ignore file's name is not a rule source: `ripgrep` walks it
// without a word, so nothing is recorded and the walk still yields every real file.
let root: Str = fresh("badignore")?;
let gi: Str = rt::path::join(&root, ".gitignore");
rt::sys::fs::make_dir_all(&gi)?;
rt::sys::fs::write(&rt::path::join(&root, "kept.txt"), &bytes("x"))?;
let mut opts: Options = one_root(&root);
opts.gitignore = GitIgnorePolicy::ForceRepo;
let mut w: Walk = Walk::new(opts);
let got: Vec<Str> = collect_walk_files(&mut w);
assert!(same(&got, &vec![Str::lit("kept.txt")]));
assert!(matches!(w.bad, None) && w.errors.is_empty());
rt::sys::fs::remove_tree(&root)?;
// Mixed valid & invalid UTF-8 lines: silent by default (report_non_utf8 = false),
// record w.bad when report_non_utf8 = true, and still honor valid rules in both modes.
let bad_utf8: Str = fresh("badutf8")?;
let ig: Str = rt::path::join(&bad_utf8, ".ignore");
let mut raw: Vec<u8> = "*.before\n".as_bytes().to_vec();
raw.push(0xff);
raw.push(0xfe);
raw.push(10);
for &b in "*.after\n".as_bytes().to_vec().iter() {
raw.push(b);
}
rt::sys::fs::write(&ig, &raw)?;
rt::sys::fs::write(&rt::path::join(&bad_utf8, "x.before"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&bad_utf8, "x.after"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&bad_utf8, "ok.txt"), &bytes("x"))?;
let mut w2_quiet: Walk = Walk::new(one_root(&bad_utf8));
let got2_quiet: Vec<Str> = collect_walk_files(&mut w2_quiet);
assert!(same(&got2_quiet, &vec![Str::lit("ok.txt")]));
assert!(matches!(w2_quiet.bad, None) && w2_quiet.errors.is_empty());
let mut opts2: Options = one_root(&bad_utf8);
opts2.ignore.report_non_utf8 = true;
let mut w2: Walk = Walk::new(opts2);
let got2: Vec<Str> = collect_walk_files(&mut w2);
assert!(same(&got2, &vec![Str::lit("ok.txt")]));
assert!(matches!(&w2.bad, Some(p) if *p == ig));
rt::sys::fs::remove_tree(&bad_utf8)?;
// A repository without .git/info/exclude must not falsely set w.bad.
let clean: Str = fresh("cleanrepo")?;
rt::sys::fs::make_dir_all(&rt::path::join(&clean, ".git"))?;
rt::sys::fs::write(&rt::path::join(&clean, "ok.txt"), &bytes("x"))?;
let mut w3: Walk = Walk::new(one_root(&clean));
loop {
if matches!(w3.next(), None) {
break;
}
}
assert!(matches!(w3.bad, None));
rt::sys::fs::remove_tree(&clean)?;
Ok(())
}
});
}

#[test]
fn an_explicit_file_root_is_one_entry_at_depth_zero() {
rt::testing::check(|| {
{
let _layer_31 = rt::sys::SystemFs::provide();

let root: Str = fresh("fileroot")?;
rt::sys::fs::write(&rt::path::join(&root, "one.txt"), &bytes("x"))?;
let mut w: Walk = Walk::new(one_root(&rt::path::join(&root, "one.txt")));
let first: Option<Entry> = w.next();
match first {
Some(e) => { assert!(e.depth == 0 && e.name.eq_bytes(b"one.txt") && matches!(e.kind, FileKind::File)); },
None => { assert!(false); },
}
assert!(matches!(w.next(), None));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn trees_deeper_than_64_walk_cleanly_and_max_depth_is_far_past_any_real_tree() {
rt::testing::check(|| {
assert_eq!(MAX_DEPTH, 4096);
{
let _layer_35 = rt::sys::SystemFs::provide();

let root70: Str = fresh_abs("deep70")?;
let mut d70: Str = root70.clone();
for i in 0..70u64 {
d70 = rt::text(&[&d70, &"/d"]);
rt::sys::fs::create_dir(&d70)?;
rt::sys::fs::write(&rt::text(&[&d70, &"/f", &i, &".txt"]), &bytes("x"))?;
}
let mut w70: Walk = Walk::new(one_root(&root70));
assert_eq!(collect_walk_files(&mut w70).len() as u64, 70);
assert!(matches!(w70.bad, None));
rt::sys::fs::remove_tree(&root70)?;
// Past the old 256 cap and inside MAX_DEPTH: every level is walked, and nothing is
// silently dropped (a path string stays far inside the host's PATH_MAX here).
let root: Str = fresh_abs("deep")?;
let mut dir: Str = root.clone();
for _ in 0..300u64 {
dir = rt::text(&[&dir, &"/d"]);
rt::sys::fs::create_dir(&dir)?;
rt::sys::fs::write(&rt::text(&[&dir, &"/f"]), &bytes("x"))?;
}
let mut wmax: Walk = Walk::new(one_root(&root));
assert_eq!(collect_walk_files(&mut wmax).len() as u64, 300);
assert!(matches!(wmax.bad, None));
// An explicit opts.max_depth cap must NOT record w.bad.
let mut bounded: Options = one_root(&root);
bounded.max_depth = Some(3);
let mut wb: Walk = Walk::new(bounded);
loop {
if matches!(wb.next(), None) {
break;
}
}
assert!(matches!(wb.bad, None));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn opts_sorted_false_skips_per_dir_sorting_while_yielding_the_exact_same_files() {
rt::testing::check(|| {
{
let _layer_36 = rt::sys::SystemFs::provide();

let root: Str = fresh("unsorted")?;
fixture(&root)?;
let mut u: Options = one_root(&root);
u.sorted = false;
assert!(same(&files(&u), &vec![Str::lit("README.md"), Str::lit("keep.log"), Str::lit("src/main.rs"), Str::lit("src/nested/keep.log")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn excludes_honor_trailing_slash_dir_only_and_leading_slash_root_anchors() {
rt::testing::check(|| {
{
let _layer_37 = rt::sys::SystemFs::provide();

let root: Str = fresh("exclude")?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "keep"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "drop"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "nested/drop"))?;
rt::sys::fs::write(&rt::path::join(&root, "keep/a.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "keep/drop"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "drop/b.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "nested/drop/c.txt"), &bytes("x"))?;
let mut shut: Options = one_root(&root);
shut.excludes.push(Glob::parse("drop/"));
assert!(same(&files(&shut), &vec![Str::lit("keep/a.txt"), Str::lit("keep/drop")]));
let mut anchored: Options = one_root(&root);
anchored.excludes.push(Glob::parse("/drop"));
assert!(same(&files(&anchored), &vec![Str::lit("keep/a.txt"), Str::lit("keep/drop"), Str::lit("nested/drop/c.txt")]));
let mut reopened: Options = one_root(&root);
reopened.excludes.push(Glob::parse("drop/"));
reopened.excludes.push(Glob::parse("!drop"));
assert!(same(&files(&reopened), &vec![Str::lit("drop/b.txt"), Str::lit("keep/a.txt"), Str::lit("keep/drop"), Str::lit("nested/drop/c.txt")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn a_repository_s_gitignore_waits_when_the_caller_says_it_is_not_one() {
rt::testing::check(|| {
{
let _layer_38 = rt::sys::SystemFs::provide();

let root: Str = fresh("repo")?;
rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.log\n"))?;
rt::sys::fs::write(&rt::path::join(&root, "a.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("x"))?;
let mut outside: Options = one_root(&root);
outside.gitignore = GitIgnorePolicy::Never;
assert!(same(&files(&outside), &vec![Str::lit("a.log"), Str::lit("keep.txt")]));
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git"))?;
let mut inside: Options = one_root(&root);
inside.gitignore = GitIgnorePolicy::RepoOnly;
assert!(same(&files(&inside), &vec![Str::lit("keep.txt")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn yielding_a_directory_defers_listing_its_children_until_the_next_pull() {
rt::testing::check(|| {
{
let _layer_39 = rt::sys::SystemFs::provide();

let root: Str = fresh("lazy")?;
// `sub/.ignore` holds a non-UTF-8 byte, so with `report_non_utf8 = true` *reading* it
// records `w.bad`; merely yielding `sub` must not have read it yet.
rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub"))?;
let mut bad_ig: Vec<u8> = bytes("*.skip\n");
bad_ig.push(0xff);
rt::sys::fs::write(&rt::path::join(&root, "sub/.ignore"), &bad_ig)?;
rt::sys::fs::write(&rt::path::join(&root, "sub/a.txt"), &bytes("x"))?;
let mut opts: Options = one_root(&root);
opts.gitignore = GitIgnorePolicy::Always;
opts.ignore.report_non_utf8 = true;
let mut w: Walk = Walk::new(opts);
let first: Option<Entry> = w.next();
match first {
Some(e) => { assert!(e.name.eq_bytes(b"sub") && matches!(e.kind, FileKind::Dir)); },
None => { assert!(false); },
}
// `sub` has not been listed yet, so its unreadable `.ignore` is untouched.
assert!(matches!(w.bad, None));
let second: Option<Entry> = w.next();
match second {
Some(e) => { assert!(e.rel.eq_bytes(b"sub/a.txt")); },
None => { assert!(false); },
}
assert!(matches!(w.bad, Some(_)));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn nested_git_inside_a_non_repo_root_enables_gitignore_only_for_that_subtree_and_handles_bad_git_files() {
rt::testing::check(|| {
{
let _layer_41 = rt::sys::SystemFs::provide();

let root: Str = fresh("nested_nonrepo")?;
let proj: Str = rt::path::join(&root, "proj");
let sib: Str = rt::path::join(&root, "sib");
let badg: Str = rt::path::join(&root, "badg");
rt::sys::fs::make_dir_all(&rt::path::join(&proj, ".git"))?;
rt::sys::fs::make_dir_all(&sib)?;
rt::sys::fs::make_dir_all(&badg)?;
rt::sys::fs::write(&rt::path::join(&proj, ".gitignore"), &bytes("*.tmp\n"))?;
rt::sys::fs::write(&rt::path::join(&sib, ".gitignore"), &bytes("*.tmp\n"))?;
rt::sys::fs::write(&rt::path::join(&badg, ".git"), &bytes("not a gitdir pointer\n"))?;
rt::sys::fs::write(&rt::path::join(&badg, ".gitignore"), &bytes("*.tmp\n"))?;
for d in [proj, sib, badg].iter() {
rt::sys::fs::write(&rt::path::join(d, "drop.tmp"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(d, "keep.txt"), &bytes("x"))?;
}
let mut w: Walk = Walk::new(one_root(&root));
let got: Vec<Str> = collect_walk_files(&mut w);
assert!(same(&got, &vec![Str::lit("badg/keep.txt"), Str::lit("proj/keep.txt"), Str::lit("sib/drop.tmp"), Str::lit("sib/keep.txt")]));
assert!(matches!(w.bad, None));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn multi_root_walk_rewinds_repo_status_and_ancestor_ignore_rules_between_roots() {
rt::testing::check(|| {
{
let _layer_42 = rt::sys::SystemFs::provide();

let root: Str = fresh("multiroot")?;
let repo_sub: Str = rt::path::join(&root, "repo/sub");
let plain: Str = rt::path::join(&root, "plain");
rt::sys::fs::make_dir_all(&rt::path::join(&root, "repo/.git"))?;
rt::sys::fs::make_dir_all(&repo_sub)?;
rt::sys::fs::make_dir_all(&plain)?;
rt::sys::fs::write(&rt::path::join(&root, "repo/.gitignore"), &bytes("*.log\n"))?;
rt::sys::fs::write(&rt::path::join(&plain, ".gitignore"), &bytes("*.log\n"))?;
rt::sys::fs::write(&rt::path::join(&repo_sub, "a.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&repo_sub, "ok.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&plain, "b.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&plain, "ok2.txt"), &bytes("x"))?;
assert!(same(&files(&Options::from_strs(&[repo_sub, plain])), &vec![Str::lit("b.log"), Str::lit("ok.txt"), Str::lit("ok2.txt")]));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

/// Reference `base_sub`: the byte length past a rule's base directory, comparing the base prefix
/// ASCII-case-insensitively under `fold`. Deliberately independent of `pkg/walk`'s matcher so the
/// folded-base parity pin fails on its own terms.
pub(crate) fn ref_base_sub(base: &[u8], rel: &[u8], fold: bool) -> u64 {
let blen: u64 = base.len() as u64;
if blen == 0 {
return 0;
}
if rel.len() as u64 > blen && rel[blen as usize] == 47 {
let mut i: u64 = 0;
while i < blen {
let ca: u8 = base[i as usize];
let cb: u8 = rel[i as usize];
let eq: bool = if fold {
ca.to_ascii_lowercase() == cb.to_ascii_lowercase()
} else {
ca == cb
};
if !eq {
return rel.len() as u64 + 1;
}
i = i + 1;
}
return blen + 1;
}
rel.len() as u64 + 1
}

/// Reference O(rules) linear scan used for differential parity checking against `Ignore.verdict`.
pub(crate) fn verdict_linear(ig: &Ignore, rel: &str, is_dir: bool) -> Option<bool> {
let mut best_tier: u8 = 0;
let mut matched: bool = false;
let mut state: bool = false;
for i in 0..ig.rules.len() as u64 {
let r = &ig.rules[i as usize];
if matched && r.tier < best_tier {
continue;
}
if (ig.meta[i as usize].score & SCORE_SEQ_MASK) <= ig.git_floor && (r.tier == 1 || r.tier == 2) {
continue;
}
if r.dir_only && !is_dir {
continue;
}
let base = &ig.bases[r.base as usize];
let fold: bool = ig.is_fold();
let case_mode: CaseMode = if fold {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
let hit: bool = if ig.is_ancestor[r.base as usize] {
if r.anchored {
match_ancestor_anchored(r.pattern.as_bytes(), base, rel.as_bytes(), case_mode)
} else {
glob_at_plain(r.pattern.as_bytes(), 0, rel.as_bytes(), leaf_start(rel, 0), case_mode, GlobstarMode::Double)
}
} else {
let sub: u64 = ref_base_sub(base, rel.as_bytes(), fold);
if sub > rel.len() as u64 {
continue;
}
let start: u64 = if r.anchored {
sub
} else {
leaf_start(rel, sub)
};
glob_at_plain(r.pattern.as_bytes(), 0, rel.as_bytes(), start, case_mode, GlobstarMode::Double)
};
if hit {
best_tier = r.tier;
matched = true;
state = !r.negated;
}
}
if matched {
Some(state)
} else {
None
}
}

pub(crate) fn same_verdict(a: Option<bool>, b: Option<bool>) -> bool {
match a {
None => matches!(b, None),
Some(av) => matches!(b, Some(bv) if av == bv),
}
}

pub(crate) fn check_parity(ig: &Ignore, paths: &[Str]) -> u64 {
let mut checks: u64 = 0;
for i in 0..paths.len() as u64 {
let p = &paths[i as usize];
assert!(same_verdict(ig.verdict(p, EntryKind::File), verdict_linear(ig, p, false)));
assert!(same_verdict(ig.verdict(p, EntryKind::Dir), verdict_linear(ig, p, true)));
checks = checks + 2;
}
checks
}

#[test]
fn bucketed_ignore_verdict_has_100_differential_parity_with_linear_scan_across_500_cases_and_rewinds() {
rt::testing::check(|| {
let paths: Vec<Str> = vec![Str::new(), Str::lit("a/"), Str::lit("src/"), Str::lit("/root_only"), Str::lit("main.rs"), Str::lit("lib.rs"), Str::lit("foo.rs"), Str::lit(".rs"), Str::lit("rs"), Str::lit("foo."), Str::lit("foo..rs"), Str::lit("a.o"), Str::lit("keep.o"), Str::lit("anc_keep.o"), Str::lit("excl_keep.o"), Str::lit("a.a"), Str::lit("a.c"), Str::lit("a.h"), Str::lit("x.log"), Str::lit("keep.log"), Str::lit("x.tmp"), Str::lit("x.swp"), Str::lit("global_keep.swp"), Str::lit("x.bak"), Str::lit("target"), Str::lit("node_modules"), Str::lit(".DS_Store"), Str::lit("root_only"), Str::lit("root_dir"), Str::lit("a.top"), Str::lit("sub/a.top"), Str::lit("sub/root_only"), Str::lit("sub/root_dir"), Str::lit("sub/target"), Str::lit("app.tar.gz"), Str::lit("special.tar.gz"), Str::lit("plain.gz"), Str::lit("keep.d"), Str::lit("drop.d"), Str::lit("alpha"), Str::lit("beta"), Str::lit("gamma"), Str::lit("mod.pyc"), Str::lit("na.pat"), Str::lit("n5.pat"), Str::lit("#hash"), Str::lit("!bang"), Str::lit("d*star"), Str::lit("sp "), Str::lit("f.tmp"), Str::lit("café.txt"), Str::lit("deep.hit"), Str::lit("x/y/deep.hit"), Str::lit("a/b"), Str::lit("a/x/y/b"), Str::lit("only_sub.txt"), Str::lit("anc_root_only"), Str::lit("anc_exact"), Str::lit("anc_dir"), Str::lit("anc_star.log"), Str::lit("sub/anc_star.log"), Str::lit("ign_exact"), Str::lit("x.ign_keep"), Str::lit("rg_force.ign_keep"), Str::lit("x.rg"), Str::lit("x.dup"), Str::lit("x.excl"), Str::lit("src/main.rs"), Str::lit("src/lib.rs"), Str::lit("src/other.rs"), Str::lit("src/local_only"), Str::lit("src/a.loc"), Str::lit("src/deep/local_only"), Str::lit("src/deep/a.loc"), Str::lit("src/sub_target"), Str::lit("src/one.x"), Str::lit("src/x.log"), Str::lit("src/src_ign.rs"), Str::lit("src/a.o"), Str::lit("src/.rs"), Str::lit("src2/main.rs"), Str::lit("src/inner/main.rs"), Str::lit("src/inner/lib.rs"), Str::lit("src/inner/z.inner"), Str::lit("src/inner/a.rs"), Str::lit("src/submod/a.rs"), Str::lit("src/submod/a.o"), Str::lit("src/submod/a.swp"), Str::lit("src/submod/x.rg"), Str::lit("src/submod/drop.submod"), Str::lit("src/submod/keep.submod"), Str::lit("src/submod/ign_exact"), Str::lit("a.d/plain"), Str::lit("foo]bar"), Str::lit("x.{}"), Str::lit("x.{a,b")];
let mut ig: Ignore = Ignore::empty();
let mut total: u64 = check_parity(&ig, &paths);
// Ancestor + all 5 tiers at root
ig.add_tiered("sub", BaseKind::Ancestor, "*.o\n!anc_keep.o\nanc_exact\n/anc_root_only\n/*.o\nsub/only_sub.txt\n**/anc_star.log\nanc_dir/\n", Tier::Gitignore);
ig.add_tiered("", BaseKind::UnderRoot, "*.swp\n.DS_Store\n*.bak\n!global_keep.swp\n", Tier::Global);
ig.add_tiered("", BaseKind::UnderRoot, "*.excl\n*.o\n!excl_keep.o\ntarget/\n", Tier::Exclude);
ig.add_tiered("", BaseKind::UnderRoot, "*.rs\n*.o\n*.log\n*.tmp\ntarget/\nnode_modules/\n.DS_Store\n/root_only\n/root_dir/\n/*.top\n!main.rs\n!keep.log\n!keep.o\n*.tar.gz\n*.gz\n!special.tar.gz\n*.{c,h}\n{alpha,beta}\n*.[oa]\n*.py[cod]\n[!0-9].pat\n\\#hash\n\\!bang\nd\\*star\nsp\\ \n*.t\\mp\n**/deep.hit\na/**/b\nsrc/*.x\ncafé.txt\n*.d/\n!keep.d/\n*.dup\n*.dup\n!*.dup\n*.dup\nfoo]bar\nx.{}\nx.{a,b\n", Tier::Gitignore);
ig.add_tiered("", BaseKind::UnderRoot, "!*.ign_keep\n*.o\nign_exact\n!target/\n", Tier::Ignore);
ig.add_tiered("", BaseKind::UnderRoot, "rg_force.ign_keep\n!ign_exact\n*.rg\n", Tier::Rgignore);
total = total + check_parity(&ig, &paths);
// Push subdir `src`
let m_root: (u64, u64) = ig.mark();
ig.add_tiered("src", BaseKind::UnderRoot, "*.rs\n!lib.rs\nmain.rs\n/local_only\n/*.loc\nsub_target/\n!*.log\n*.o\n", Tier::Gitignore);
ig.add_tiered("src", BaseKind::UnderRoot, "!src_ign.rs\n", Tier::Ignore);
total = total + check_parity(&ig, &paths);
// Push nested subdir `src/inner`
let m_src: (u64, u64) = ig.mark();
ig.add_tiered("src/inner", BaseKind::UnderRoot, "*.inner\n!main.rs\n*.rs\nlib.rs\n!*.dup\n", Tier::Gitignore);
total = total + check_parity(&ig, &paths);
// Rewind `src/inner`, push nested repo `src/submod` with git_floor isolation
ig.rewind(m_src);
assert!(!ig.ext.contains_str("inner"));
total = total + check_parity(&ig, &paths);
let prev_floor: u64 = ig.enter_repo();
ig.add_tiered("src/submod", BaseKind::UnderRoot, "*.submod\n!keep.submod\n", Tier::Gitignore);
total = total + check_parity(&ig, &paths);
// Restore repo & rewind back to root
ig.rewind(m_src);
assert!(!ig.ext.contains_str("submod") && !ig.exact.contains_str("keep.submod"));
ig.restore_repo(prev_floor);
ig.rewind(m_root);
total = total + check_parity(&ig, &paths);
// Re-add conflicting rules on top of root after rewind, then full rewind to (0, 0)
ig.add_tiered("", BaseKind::UnderRoot, "!*.rs\n!*.o\nkeep.log\n!target/\n", Tier::Rgignore);
total = total + check_parity(&ig, &paths);
ig.rewind((0, 0));
assert!(ig.rules.is_empty() && ig.exact.len() == 0 && ig.ext.len() == 0 && ig.general.is_empty());
total = total + check_parity(&ig, &paths);
assert!(total > 1000);
Ok(())
});
}

#[test]
fn non_utf_8_byte_in_gitignore_ignore_rgignore_gitconfig_skips_only_the_bad_line() {
rt::testing::check(|| {
{
let _layer_50 = rt::sys::SystemFs::provide();

let root: Str = fresh("latin1_ignore")?;
let repo: Str = rt::path::join(&root, "repo");
let home: Str = rt::path::join(&root, "home");
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git/info"))?;
rt::sys::fs::make_dir_all(&home)?;
// Exact `caf\xe9.txt\n*.tmp\n` in .gitignore (no trailing newline on final rule)
let mut gi: Vec<u8> = "caf".as_bytes().to_vec();
gi.push(0xe9);
for &b in ".txt\n*.tmp".as_bytes().to_vec().iter() {
gi.push(b);
}
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &gi)?;
// CRLF + non-UTF-8 + negation in .ignore
let mut ig_b: Vec<u8> = "*.log\r\nbad".as_bytes().to_vec();
ig_b.push(0xe9);
for &b in "\r\n!keep.log\r\n".as_bytes().to_vec().iter() {
ig_b.push(b);
}
rt::sys::fs::write(&rt::path::join(&repo, ".ignore"), &ig_b)?;
// Valid rule followed by non-UTF-8 last line with no trailing newline in .rgignore
let mut rg_b: Vec<u8> = "*.rg\nbad".as_bytes().to_vec();
rg_b.push(0xe9);
rt::sys::fs::write(&rt::path::join(&repo, ".rgignore"), &rg_b)?;
// Non-UTF-8 author line in ~/.gitconfig must not drop [core] excludesFile
let custom_gi: Str = rt::path::join(&home, ".gignore");
rt::sys::fs::write(&custom_gi, &bytes("*.glob\n"))?;
let mut cfg_b: Vec<u8> = "[user]\n\tname = Ren".as_bytes().to_vec();
cfg_b.push(0xe9);
for &b in "\n[core]\n\texcludesFile = ~/.gignore\n".as_bytes().to_vec().iter() {
cfg_b.push(b);
}
rt::sys::fs::write(&rt::path::join(&home, ".gitconfig"), &cfg_b)?;
assert!(matches!(resolve_global_ignore(&home, ""), Some(gpath) if gpath == custom_gi));
for &f in ["drop.tmp", "drop.log", "keep.log", "drop.rg", "drop.glob", "ok.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&repo, f), &bytes("x"))?;
}
let mut opts: Options = one_root(&repo);
opts.global_ignore = resolve_global_ignore(&home, "");
opts.ignore.report_non_utf8 = true;
let mut w: Walk = Walk::new(opts);
let got: Vec<Str> = collect_walk_files(&mut w);
assert!(same(&got, &vec![Str::lit("keep.log"), Str::lit("ok.txt")]));
// All 3 malformed ignore files are recorded in `errors`, with `bad` matching the first!
assert_eq!(w.errors.len() as u64, 3);
assert_eq!(w.all_errors().len() as u64, 3);
assert!(matches!(&w.bad, Some(first) if *first == w.errors[0]));
assert_eq!(&*w.errors[0], &*rt::path::join(&repo, ".gitignore"));
assert_eq!(&*w.errors[1], &*rt::path::join(&repo, ".ignore"));
assert_eq!(&*w.errors[2], &*rt::path::join(&repo, ".rgignore"));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn walk_errors_and_walk_all_errors_preserve_every_unreadable_path_in_encounter_order_while_keeping_walk_bad_as_first() {
rt::testing::check(|| {
{
let _layer_51 = rt::sys::SystemFs::provide();

let root: Str = fresh("multi_errors")?;
let miss1: Str = rt::path::join(&root, "missing_one");
let good: Str = rt::path::join(&root, "good");
let miss2: Str = rt::path::join(&root, "missing_two");
let sub_a: Str = rt::path::join(&good, "a");
let sub_b: Str = rt::path::join(&good, "b");
rt::sys::fs::make_dir_all(&sub_a.clone())?;
rt::sys::fs::make_dir_all(&sub_b.clone())?;
// Both ignore files carry a non-UTF-8 byte, so reading each records its path as unreadable.
let mut bad_gi: Vec<u8> = bytes("*.skip\n");
bad_gi.push(0xff);
let mut bad_ig: Vec<u8> = bytes("*.skip\n");
bad_ig.push(0xfe);
rt::sys::fs::write(&rt::path::join(&sub_a, ".gitignore"), &bad_gi)?;
rt::sys::fs::write(&rt::path::join(&sub_b, ".ignore"), &bad_ig)?;
rt::sys::fs::write(&rt::path::join(&sub_a, "ok_a.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&sub_b, "ok_b.txt"), &bytes("x"))?;
let mut opts: Options = Options::from_strs(&[miss1.clone(), good.clone(), miss2.clone()]);
opts.gitignore = GitIgnorePolicy::Always;
opts.ignore.report_non_utf8 = true;
let mut w: Walk = Walk::new(opts);
let got: Vec<Str> = collect_walk_files(&mut w);
assert!(same(&got, &vec![Str::lit("a/ok_a.txt"), Str::lit("b/ok_b.txt")]));
assert!(matches!(&w.bad, Some(first) if *first == miss1));
let errs = w.all_errors();
assert_eq!(errs.len() as u64, 4);
assert_eq!(&*errs[0], &*miss1);
assert_eq!(&*errs[1], &*rt::path::join(&sub_a, ".gitignore"));
assert_eq!(&*errs[2], &*rt::path::join(&sub_b, ".ignore"));
assert_eq!(&*errs[3], &*miss2);
assert_eq!(w.errors.len() as u64, 4);
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

pub(crate) fn split_parity_ok(ig: &Ignore, rel: &str, is_dir: bool) -> bool {
let kind: EntryKind = if is_dir {
EntryKind::Dir
} else {
EntryKind::File
};
let want: Option<bool> = verdict_linear(ig, rel, is_dir);
if !same_verdict(ig.verdict(rel, kind), want) {
return false;
}
let leaf: u64 = leaf_start(rel, 0);
let mut scratch: EntryScratch = EntryScratch::new();
if leaf == 0 {
same_verdict(ignore_verdict_entry(ig, b"", rel.as_bytes(), kind, &mut scratch, rt::path::host_flavor()), want)
} else if leaf <= rel.len() as u64 {
let parent = &rel[..(leaf - 1) as usize];
let name = &rel[leaf as usize..rel.len()];
same_verdict(ignore_verdict_entry(ig, parent.as_bytes(), name.as_bytes(), kind, &mut scratch, rt::path::host_flavor()), want)
} else {
true
}
}

#[test]
fn fast_rule_opcodes_bloom_rewinds_flat_braces_and_verdict_entry_match_linear_scan() {
rt::testing::check(|| {
let cases: Vec<Str> = vec![Str::new(), Str::lit("x"), Str::lit(".log"), Str::lit(".min.js"), Str::lit("a.min.js"), Str::lit("keep.min.js"), Str::lit("a.tar.gz"), Str::lit("foo."), Str::lit("temp_0"), Str::lit("temp_"), Str::lit("xtemp_0"), Str::lit("ast_gen.blood"), Str::lit("mod_001.blood"), Str::lit("core.dump"), Str::lit("snap_1.txt"), Str::lit("snap_.txt"), Str::lit("xsnap_1.txt"), Str::lit("draft-3.md"), Str::lit("final-3.md"), Str::lit("store.db-wal"), Str::lit("store.db-"), Str::lit("store.db"), Str::lit("a~"), Str::lit("~"), Str::lit("generated"), Str::lit("a/generated"), Str::lit("a/b/generated"), Str::lit("cache/x.bin"), Str::lit("a/cache/x.bin"), Str::lit("a/cache/x.meta"), Str::lit("docs/draft-1.md"), Str::lit("docs/sec/nested/draft-9.md"), Str::lit("docs/sec/final-9.md"), Str::lit("src/vendor/legacy"), Str::lit("src/vendor/legacy2"), Str::lit("x/src/vendor/legacy"), Str::lit("vendor"), Str::lit("vendor/a"), Str::lit("vendor/a/b"), Str::lit("vendor2/a"), Str::lit("a/b"), Str::lit("a/b/c"), Str::lit("a//b"), Str::lit("pkg/sub_02/x.dat"), Str::lit("pkg/sub_03/x.dat"), Str::lit("only_sub.txt"), Str::lit("deep/a.txt"), Str::lit("deep/sub/b.txt"), Str::lit("anc_temp_1"), Str::lit("anc.db-shm"), Str::lit("foo..bar"), Str::lit("foo.bar"), Str::lit("fooabar"), Str::lit("test_4.out"), Str::lit("test_a.out"), Str::lit("edit.swp"), Str::lit("edit.swo"), Str::lit("edit.orig"), Str::lit("pre_a_suf.rs"), Str::lit("pre_b_suf.rs"), Str::lit("alpha"), Str::lit("beta"), Str::lit("x.{}"), Str::lit("x.{a,b"), Str::lit("foo]bar"), Str::lit("f.tmp"), Str::lit("d/x.keep")];
let mut ig: Ignore = Ignore::empty();
ig.add_tiered("sub", BaseKind::Ancestor, "sub/only_sub.txt\nsub/deep/**\n**/anc_leaf\n*.min.js\nanc_temp_*\n*.db-*\n", Tier::Gitignore);
let m1: (u64, u64) = ig.mark();
ig.add_tiered("", BaseKind::UnderRoot, "**/generated/\n**/**/deep_leaf\n**/*.bin\n!cache/keep.bin\n*.tar.gz\n!keep.min.js\ntemp_*\n*_gen.blood\n*~\ncore.*\n**/snap_*.txt\ndocs/**/draft-*.md\nsrc/vendor/legacy\nvendor/**\na/b/**\na//b\nfoo\\..bar\nfoo[a.]bar\ntest_[0-9].out\n*.{swp,swo,orig}\npre_{a,b}_suf.rs\n{alpha,beta}\nx.{}\nx.{a,b\nfoo]bar\n*.t\\mp\n", Tier::Gitignore);
let m2: (u64, u64) = ig.mark();
ig.add_tiered("pkg", BaseKind::UnderRoot, "sub_02/*.dat\n!temp_0\n*.keep\n", Tier::Gitignore);
ig.add_tiered("", BaseKind::UnderRoot, "!docs/draft-1.md\n!a.tar.gz\n", Tier::Ignore);
for i in 0..cases.len() as u64 {
assert!(split_parity_ok(&ig, &cases[i as usize], false));
assert!(split_parity_ok(&ig, &cases[i as usize], true));
}
// Synthetic mid-base rewind exercises `rebuild_filters` fallback path.
let mid_rule: u64 = m2.1 + 1;
ig.rewind((m2.0 + 1, mid_rule));
for i in 0..cases.len() as u64 {
assert!(split_parity_ok(&ig, &cases[i as usize], false));
assert!(split_parity_ok(&ig, &cases[i as usize], true));
}
ig.rewind(m2);
for i in 0..cases.len() as u64 {
assert!(split_parity_ok(&ig, &cases[i as usize], false));
assert!(split_parity_ok(&ig, &cases[i as usize], true));
}
ig.rewind(m1);
for i in 0..cases.len() as u64 {
assert!(split_parity_ok(&ig, &cases[i as usize], false));
assert!(split_parity_ok(&ig, &cases[i as usize], true));
}
ig.rewind((0, 0));
assert_eq!(ig.rules.len() as u64, 0);
assert!(matches!(ig.verdict("a.min.js", EntryKind::File), None));
// Verify `excluded` / `allowed` / `glob_at` fast paths on edge patterns.
let globs: Vec<Glob> = vec![Glob::parse("*.blood"), Glob::parse("*.{rs,md,}"), Glob::parse("!*_gen.blood"), Glob::parse("!**/generated/"), Glob::parse("src/**/*.blood"), Glob::parse("a{b,c}d"), Glob::parse("Makefile")];
assert!(allowed(&globs, "foo.blood", EntryKind::File));
assert!(!allowed(&globs, "foo_gen.blood", EntryKind::File));
assert!(allowed(&globs, "src/x/foo_gen.blood", EntryKind::File));
assert!(allowed(&globs, "README.md", EntryKind::File));
assert!(!allowed(&globs, "a/generated", EntryKind::Dir));
assert!(allowed(&globs, "abd", EntryKind::File));
assert!(allowed(&globs, "acd", EntryKind::File));
assert!(!allowed(&globs, "aed", EntryKind::File));
assert!(!allowed(&globs, "abx", EntryKind::File));
assert!(allowed(&globs, "dir/Makefile", EntryKind::File));
assert!(!allowed(&globs, "dir/Makefile2", EntryKind::File));
assert!(excluded(&vec![Glob::parse("*.{c,h}"), Glob::parse("!keep.h")], "a.c", EntryKind::File));
assert!(!excluded(&vec![Glob::parse("*.{c,h}"), Glob::parse("!keep.h")], "keep.h", EntryKind::File));
assert!(!excluded(&vec![Glob::parse("*.{c,h}")], "a.rs", EntryKind::File));
assert!(glob_at("a/**/b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a/**/b", 0, "a/bc", 0, CaseMode::Sensitive));
assert!(glob_at("temp_*", 0, "temp_123456789", 0, CaseMode::Sensitive));
assert!(glob_at("*_gen.blood", 0, "x_gen.blood", 0, CaseMode::Sensitive));
assert!(!glob_at("*_gen.blood", 0, "gen.blood", 0, CaseMode::Sensitive));
assert!(glob_at("a\\d", 0, "ad", 0, CaseMode::Sensitive));
assert!(!glob_at("a\\d", 0, "a\\d", 0, CaseMode::Sensitive));
assert!(glob_at("a[b-d]e", 0, "ace", 0, CaseMode::Sensitive));
assert!(!glob_at("a[z-a]e", 0, "ace", 0, CaseMode::Sensitive));
Ok(())
});
}

#[test]
fn anchored_bare_globstar_matches_nested_paths_and_ancestor_bases() {
rt::testing::check(|| {
let paths: Vec<Str> = vec![Str::lit("top.txt"), Str::lit("sub/nested.txt"), Str::lit("sub/deep/keep.txt"), Str::lit("sub"), Str::lit("sub/deep"), Str::lit("other/x.rs")];
// UnderRoot: /** ignores nested paths too; /* and /*** stay single-segment.
let mut ig: Ignore = Ignore::empty();
ig.add_tiered("", BaseKind::UnderRoot, "/**\n!sub/\n!sub/deep/\n!keep.txt\n", Tier::Gitignore);
for p in paths.iter() {
assert!(split_parity_ok(&ig, p, false));
assert!(split_parity_ok(&ig, p, true));
}
assert!(matches!(ig.verdict("top.txt", EntryKind::File), Some(true)));
assert!(matches!(ig.verdict("sub/nested.txt", EntryKind::File), Some(true)));
assert!(matches!(ig.verdict("sub/deep/keep.txt", EntryKind::File), Some(false)));
// Negated !/** and directory-only /**/ across UnderRoot and Ancestor bases.
let mut ig_anc: Ignore = Ignore::empty();
ig_anc.add_tiered("parent/sub", BaseKind::Ancestor, "/**\n", Tier::Gitignore);
assert!(matches!(ig_anc.verdict("sub/nested.txt", EntryKind::File), Some(true)));
assert!(split_parity_ok(&ig_anc, "sub/nested.txt", false));
ig_anc.add_tiered("parent/sub", BaseKind::Ancestor, "!/**\n", Tier::Ignore);
assert!(matches!(ig_anc.verdict("sub/nested.txt", EntryKind::File), Some(false)));
assert!(split_parity_ok(&ig_anc, "sub/nested.txt", false));
let mut ig_dir: Ignore = Ignore::empty();
ig_dir.add_tiered("", BaseKind::UnderRoot, "/**/\n", Tier::Gitignore);
assert!(matches!(ig_dir.verdict("sub/nested.txt", EntryKind::File), None));
assert!(matches!(ig_dir.verdict("sub/deep", EntryKind::Dir), Some(true)));
assert!(split_parity_ok(&ig_dir, "sub/nested.txt", false));
assert!(split_parity_ok(&ig_dir, "sub/deep", true));
// Single-star /* and triple-star /*** remain single-segment anchored.
let mut ig_star: Ignore = Ignore::empty();
ig_star.add_tiered("", BaseKind::UnderRoot, "/*\n/***\n", Tier::Gitignore);
assert!(matches!(ig_star.verdict("top.txt", EntryKind::File), Some(true)));
assert!(matches!(ig_star.verdict("sub/nested.txt", EntryKind::File), None));
assert!(split_parity_ok(&ig_star, "top.txt", false));
assert!(split_parity_ok(&ig_star, "sub/nested.txt", false));
// End-to-end Walk.next with /** allowlist .gitignore.
{
let _layer_57 = rt::sys::SystemFs::provide();

let root: Str = fresh("anchored_globstar")?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/deep"))?;
rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("/**\n!sub/\n!sub/deep/\n!keep.txt\n"))?;
rt::sys::fs::write(&rt::path::join(&root, "drop.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/drop2.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/deep/keep.txt"), &bytes("x"))?;
let got: Vec<Str> = files(&one_root(&root));
rt::sys::fs::remove_tree(&root)?;
assert!(same(&got, &vec![Str::lit("keep.txt"), Str::lit("sub/deep/keep.txt")]));
Ok(())
}
});
}

#[test]
fn glob_at_rejects_out_of_bounds_pi_or_ti_without_trapping() {
rt::testing::check(|| {
assert!(!glob_at("*.{rs,md}", 0, "a", 10, CaseMode::Sensitive));
assert!(!glob_at("*.{rs,md}", 0, "", 1, CaseMode::Sensitive));
assert!(!glob_at("*.{rs,md}", 0, "a.rs", 10, CaseMode::Sensitive));
assert!(!glob_at("a{b,c}", 10, "ab", 0, CaseMode::Sensitive));
assert!(!glob_at("*.rs", 10, "a.rs", 0, CaseMode::Sensitive));
assert!(!glob_at("", 1, "", 1, CaseMode::Sensitive));
assert!(glob_at("a", 1, "b", 1, CaseMode::Sensitive));
assert!(glob_at("*", 0, "a", 1, CaseMode::Sensitive));
Ok(())
});
}

#[test]
fn negated_excludes_positive_g_override_hidden_and_ignore_rules_while_honoring_rule_order() {
rt::testing::check(|| {
{
let _layer_58 = rt::sys::SystemFs::provide();

let root: Str = fresh("posglob")?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".hidden"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub/ignored_dir"))?;
rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("skip.log\nignored_dir/\n.foo.txt\n"))?;
rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, ".foo.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, ".hidden/h.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/b.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/skip.log"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "sub/ignored_dir/c.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, ".git/config"), &bytes("x"))?;
// Positive `-g .gitignore` (flipped to `!.gitignore` in excludes) yields hidden `.gitignore`
// without opening `.hidden/` or `.git/` or yielding ignored files.
let mut g_gi: Options = one_root(&root);
g_gi.excludes.push(Glob::parse("!.gitignore"));
let got_gi: Vec<Str> = files(&g_gi);
assert!(got_gi.iter().any(|item__| item__ == ".gitignore"));
assert!(!got_gi.iter().any(|item__| item__ == ".hidden/h.txt"));
assert!(!got_gi.iter().any(|item__| item__ == ".git/config"));
assert!(!got_gi.iter().any(|item__| item__ == "sub/skip.log"));
// Positive `-g *.log` overrides `.gitignore` (`skip.log`).
let mut g_log: Options = one_root(&root);
g_log.excludes.push(Glob::parse("!*.log"));
assert!(files(&g_log).iter().any(|item__| item__ == "sub/skip.log"));
// Positive `-g *.txt` overrides both hidden and `.gitignore` (`.foo.txt`).
let mut g_txt: Options = one_root(&root);
g_txt.excludes.push(Glob::parse("!*.txt"));
assert!(files(&g_txt).iter().any(|item__| item__ == ".foo.txt"));
// Rule order wins: `-g *.log -g !skip.log` excludes `skip.log`; reversed order includes it.
let mut drop_last: Options = one_root(&root);
drop_last.excludes.push(Glob::parse("!*.log"));
drop_last.excludes.push(Glob::parse("skip.log"));
assert!(!files(&drop_last).iter().any(|item__| item__ == "sub/skip.log"));
let mut keep_last: Options = one_root(&root);
keep_last.excludes.push(Glob::parse("skip.log"));
keep_last.excludes.push(Glob::parse("!*.log"));
assert!(files(&keep_last).iter().any(|item__| item__ == "sub/skip.log"));
// Whitelisting an ignored dir enters it; without that, ignored dir stays pruned.
let mut no_dir: Options = one_root(&root);
no_dir.excludes.push(Glob::parse("!c.txt"));
assert!(!files(&no_dir).iter().any(|item__| item__ == "sub/ignored_dir/c.txt"));
let mut with_dir: Options = one_root(&root);
with_dir.excludes.push(Glob::parse("!ignored_dir/"));
with_dir.excludes.push(Glob::parse("!c.txt"));
assert!(files(&with_dir).iter().any(|item__| item__ == "sub/ignored_dir/c.txt"));
// `enter_git = false` still protects `.git` even under `-g *` (`!*`).
let mut star: Options = one_root(&root);
star.excludes.push(Glob::parse("!*"));
assert!(!files(&star).iter().any(|item__| item__ == ".git/config"));
assert!(files(&star).iter().any(|item__| item__ == ".hidden/h.txt"));
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

#[test]
fn opts_sorted_false_respects_virtual_memfs_and_never_reads_host_filesystem() {
rt::testing::check(|| {
let host_root: Str = {
let _layer_59 = rt::sys::SystemFs::provide();

let r: Str = fresh("memfs-isolation")?;
rt::sys::fs::write(&rt::path::join(&r, "host-secret.txt"), &bytes("host"))?;
r
};
let end_60__ = 'defer_60: {
{
let _layer_61 = rt::sys::MemFs::provide();

let vroot: Str = Str::lit("/virtual-unsorted");
match rt::sys::fs::make_dir_all(&rt::path::join(&vroot, "sub")) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&vroot, "z.txt"), &bytes("v")) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&vroot, "a.txt"), &bytes("v")) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&vroot, "sub/m.txt"), &bytes("v")) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&vroot, ".ignore"), &bytes("drop.txt\n")) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&vroot, "drop.txt"), &bytes("v")) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
let mut vu: Options = one_root(&vroot);
vu.sorted = false;
assert!(same(&files(&vu), &vec![Str::lit("a.txt"), Str::lit("sub/m.txt"), Str::lit("z.txt")]));
// Same path as a real host dir containing host-secret.txt stays isolated inside MemFs.
match rt::sys::fs::make_dir_all(&host_root) { Ok(v) => v, Err(e) => break 'defer_60 Err(e.into()) };
let mut hu: Options = one_root(&host_root);
hu.sorted = false;
assert_eq!(files(&hu).len() as u64, 0);
Ok(())
}
};
{
let _layer_62 = rt::sys::SystemFs::provide();

let _ = rt::sys::fs::remove_tree(&host_root);
}
end_60__
});
}

#[test]
fn opts_sorted_true_sorts_memfs_listings_before_dot_file_scan_and_yields_sorted_order() {
rt::testing::check(|| {
{
let _layer_65 = rt::sys::MemFs::provide();

let vroot: Str = Str::lit("/virtual-sorted-dots");
rt::sys::fs::make_dir_all(&rt::path::join(&vroot, "zzz"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&vroot, "aaa"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&vroot, ".git"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "z.txt"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "a.txt"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "!bang.txt"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "skip.log"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "drop.ig"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "drop.rg"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, ".gitignore"), &bytes("*.log\n"))?;
rt::sys::fs::write(&rt::path::join(&vroot, ".ignore"), &bytes("drop.ig\n"))?;
rt::sys::fs::write(&rt::path::join(&vroot, ".rgignore"), &bytes("drop.rg\n"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "aaa/z.txt"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "aaa/a.txt"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "aaa/skip.log"), &bytes("v"))?;
rt::sys::fs::write(&rt::path::join(&vroot, "zzz/b.txt"), &bytes("v"))?;
let raw: Vec<DirEntry> = rt::sys::fs::list(&vroot)?;
let mut aaa_idx: u64 = raw.len() as u64;
let mut gi_idx: u64 = raw.len() as u64;
for i in 0u64..raw.len() as u64 {
if raw[i as usize].name == "aaa" {
aaa_idx = i;
} else if raw[i as usize].name == ".gitignore" {
gi_idx = i;
}
}
assert!(aaa_idx < gi_idx);
let opts: Options = one_root(&vroot);
assert!(opts.sorted);
let mut w: Walk = Walk::new(opts);
let mut got: Vec<Str> = Vec::new();
loop {
match w.next() {
Some(e) => got.push(e.rel.to_str_lossy()),
None => break,
}
}
assert!(same(&got, &vec![Str::lit("!bang.txt"), Str::lit("a.txt"), Str::lit("aaa"), Str::lit("aaa/a.txt"), Str::lit("aaa/z.txt"), Str::lit("z.txt"), Str::lit("zzz"), Str::lit("zzz/b.txt")]));
Ok(())
}
});
}

#[test]
fn glob_derives_eq_show_clones_cleanly_and_excluded_bytes_runs_with_zero_heap_allocations() {
rt::testing::check(|| {
let g1: Glob = Glob::parse("*.tmp");
let g2: Glob = g1.clone();
let g3: Glob = Glob::parse("!keep.tmp");
let g4: Glob = Glob::parse("cache/build/*.o");
let g5: Glob = Glob::parse("**/node_modules/");
assert!(g1 == g2 && g1 != g3);
let shown: Str = rt::text(&[&g1]);
assert!(shown.contains("*.tmp"));
let globs: Vec<Glob> = vec![g1, g3, g4, g5];
let mut scratch: Bytes = Bytes::with_capacity(128);
// Warm check + exact zero-heap-allocation verification across leaf, globstar, negation, and anchored multi-segment rules.
let before_allocs: u64 = heap_allocs();
assert!(excluded_bytes(&globs, b"src", b"foo.tmp", EntryKind::File, &mut scratch));
assert!(!excluded_bytes(&globs, b"src", b"keep.tmp", EntryKind::File, &mut scratch));
assert!(excluded_bytes(&globs, b"cache/build", b"unit.o", EntryKind::File, &mut scratch));
assert!(!excluded_bytes(&globs, b"src/build", b"unit.o", EntryKind::File, &mut scratch));
assert!(excluded_bytes(&globs, b"packages/ui", b"node_modules", EntryKind::Dir, &mut scratch));
assert!(!excluded_bytes(&globs, b"packages/ui", b"node_modules", EntryKind::File, &mut scratch));
let bad_leaf: [u8; 6] = [b'x', 0xFF, b'.', b't', b'm', b'p'];
assert!(excluded_bytes(&globs, b"src", &bad_leaf, EntryKind::File, &mut scratch));
let after_allocs: u64 = heap_allocs();
assert_eq!(after_allocs, before_allocs);
Ok(())
});
}

#[test]
fn compute_fd_plan_for_obeys_prlimit_nofile_17_and_single_buffer_dirjob_packs_full_rel_leaf_views() {
rt::testing::check(|| {
let tight: FdPlan = compute_fd_plan_for(0, 16, 17);
assert!(tight.workers == 6 && tight.pin_budget == 0);
assert!(3 + tight.workers * 2 <= 17);
let roomy: FdPlan = compute_fd_plan_for(8, 16, 1024);
assert!(roomy.workers == 8 && roomy.pin_budget == 5);
let r: DirJob = DirJob::root("/usr", 42, 4096, false);
assert!(r.full_len() == 4 && r.leaf_len() == 0 && r.path_cstr[4] == 0);
let c1: DirJob = DirJob::child(&r, 1, 0, b"share", 42, 0, true);
assert!(c1.full_len() == 10 && c1.leaf_off == 5 && c1.rel_off == 5 && c1.leaf_len() == 5);
assert_eq!(c1.path_cstr[10], 0);
let c2: DirJob = DirJob::child(&c1, 2, 3, b"man", 42, 0, true);
assert!(c2.full_len() == 14 && c2.leaf_off == 11 && c2.rel_off == 5 && c2.leaf_len() == 3);
assert_eq!(c2.path_cstr[14], 0);
let slash_r: DirJob = DirJob::root("/", 1, 4096, false);
let sc1: DirJob = DirJob::child(&slash_r, 1, 0, b"etc", 1, 0, false);
assert!(sc1.full_len() == 4 && sc1.leaf_off == 1 && sc1.rel_off == 1 && sc1.leaf_len() == 3);
Ok(())
});
}

#[test]
fn utf_8_bom_is_stripped_only_on_line_1_across_gitignore_ignore_rgignore_and_raw_byte_fallback() {
rt::testing::check(|| {
// Direct Ignore.add (text path): rule, comment, negation, anchored, BOM-only, and line 2 BOM untouched.
let mut ig: Ignore = Ignore::empty();
ig.add("", "\u{feff}*.log\n\u{feff}*.tmp\n");
assert!(ig.ignored("a.log", EntryKind::File));
assert!(!ig.ignored("b.tmp", EntryKind::File));
let mut ig_comment: Ignore = Ignore::empty();
ig_comment.add("", "\u{feff}#comment\n*.tmp\n");
assert!(!ig_comment.ignored("#comment", EntryKind::File));
assert!(ig_comment.ignored("x.tmp", EntryKind::File));
let mut ig_neg: Ignore = Ignore::empty();
ig_neg.add("", "*.log\n");
ig_neg.add("", "\u{feff}!keep.log\n");
assert!(ig_neg.ignored("drop.log", EntryKind::File));
assert!(!ig_neg.ignored("keep.log", EntryKind::File));
let mut ig_anc: Ignore = Ignore::empty();
ig_anc.add("", "\u{feff}/top.txt\n");
assert!(ig_anc.ignored("top.txt", EntryKind::File));
assert!(!ig_anc.ignored("sub/top.txt", EntryKind::File));
let mut ig_only: Ignore = Ignore::empty();
ig_only.add("", "\u{feff}");
assert_eq!(ig_only.rules.len() as u64, 0);
// Raw-byte path with BOM on line 1 AND invalid UTF-8 on line 2.
let mut raw: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
for &b in "*.log\ncaf".as_bytes().to_vec().iter() {
raw.push(b);
}
raw.push(0xE9);
for &b in ".txt\n*.bak\n".as_bytes().to_vec().iter() {
raw.push(b);
}
let mut ig_bytes: Ignore = Ignore::empty();
ig_bytes.add_bytes_tiered("", BaseKind::UnderRoot, &raw, Tier::Gitignore);
assert!(ig_bytes.ignored("first.log", EntryKind::File));
assert!(ig_bytes.ignored("third.bak", EntryKind::File));
assert!(!ig_bytes.ignored("keep.txt", EntryKind::File));
// Truncated 2-byte pseudo-BOM does not overread.
let short_bom: [u8; 2] = [0xEF, 0xBB];
let mut ig_short: Ignore = Ignore::empty();
ig_short.add_bytes_tiered("", BaseKind::UnderRoot, &short_bom, Tier::Gitignore);
assert_eq!(ig_short.rules.len() as u64, 0);
// End-to-end walk over .gitignore, .ignore, .rgignore with leading UTF-8 BOM.
{
let _layer_70 = rt::sys::SystemFs::provide();

let root: Str = fresh("b2_walk_bom")?;
let end_68__ = 'defer_68: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &vec![0xEF, 0xBB, 0xBF, b'*', b'.', b'l', b'o', b'g', b'\n']) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &vec![0xEF, 0xBB, 0xBF, b'*', b'.', b'i', b'g', b'n', b'\n']) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &vec![0xEF, 0xBB, 0xBF, b'*', b'.', b'r', b'g', b'\n']) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
for &f in ["a.log", "b.ign", "c.rg", "keep.txt"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, f), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_68 Err(e.into()) };
}
assert!(same(&files(&one_root(&root)), &vec![Str::lit("keep.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_68__
}
});
}

#[test]
fn bracket_classes_containing_never_match_path_separators_and_match_other_members_per_gitignore_5() {
rt::testing::check(|| {
// glob_at parity with git wildmatch / ripgrep / glibc fnmatch(FNM_PATHNAME).
assert!(glob_at("a[/x]b", 0, "axb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/x]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/x]b", 0, "a[/x]b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/x]b", 0, "a/x]b", 0, CaseMode::Sensitive));
assert!(glob_at("a[x/]b", 0, "axb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[x/]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a[b/c]d", 0, "abd", 0, CaseMode::Sensitive));
assert!(glob_at("a[b/c]d", 0, "acd", 0, CaseMode::Sensitive));
assert!(!glob_at("a[b/c]d", 0, "a/d", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/]b", 0, "axb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[\\/]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[\\/]b", 0, "a\\b", 0, CaseMode::Sensitive));
// Range crossing '/' ('.' = 46, '/' = 47, '0' = 48) and negated classes never match '/'.
assert!(glob_at("a[.-0]b", 0, "a.b", 0, CaseMode::Sensitive));
assert!(glob_at("a[.-0]b", 0, "a0b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[.-0]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a[!x/y]b", 0, "azb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[!x/y]b", 0, "axb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[!x/y]b", 0, "ayb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[!x/y]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a[^/x]b", 0, "ayb", 0, CaseMode::Sensitive));
assert!(!glob_at("a[^/x]b", 0, "a/b", 0, CaseMode::Sensitive));
// Leading ']' with '/' and closed class followed by literal ']'.
assert!(glob_at("a[]/]b", 0, "a]b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[]/]b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/]]b", 0, "a]b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/]]b", 0, "a/b", 0, CaseMode::Sensitive));
// Unclosed '[' stays literal; escaped '\[' splits on '/'.
assert!(glob_at("a[/b", 0, "a[/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a\\[/x]b", 0, "a[/x]b", 0, CaseMode::Sensitive));
assert!(!glob_at("a\\[/x]b", 0, "axb", 0, CaseMode::Sensitive));
// Multi-segment and brace combinations with '/' inside '[...]'.
assert!(glob_at("sub/a[/x]b", 0, "sub/axb", 0, CaseMode::Sensitive));
assert!(!glob_at("sub/a[/x]b", 0, "sub/a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a[/x]b/c", 0, "axb/c", 0, CaseMode::Sensitive));
assert!(!glob_at("a[/x]b/c", 0, "a/b/c", 0, CaseMode::Sensitive));
assert!(glob_at("**/a[/x]b", 0, "sub/axb", 0, CaseMode::Sensitive));
assert!(!glob_at("**/a[/x]b", 0, "sub/a/b", 0, CaseMode::Sensitive));
assert!(glob_at("{a[/,x]b,c}", 0, "a,b", 0, CaseMode::Sensitive));
assert!(glob_at("{a[/,x]b,c}", 0, "axb", 0, CaseMode::Sensitive));
assert!(!glob_at("{a[/,x]b,c}", 0, "a/b", 0, CaseMode::Sensitive));
// Direct match_class rejects '/' even for explicit, range, or negated classes.
assert!(matches!(match_class(b"[/x]", 0, 4, 47, CaseMode::Sensitive), ClassStep::NoMatch));
assert!(matches!(match_class(b"[.-0]", 0, 5, 47, CaseMode::Sensitive), ClassStep::NoMatch));
assert!(matches!(match_class(b"[!x]", 0, 4, 47, CaseMode::Sensitive), ClassStep::NoMatch));
// Ignore bucketing + split-entry + linear-scan differential parity for '/' inside '[...]'.
let mut ig: Ignore = Ignore::empty();
ig.add("", "a[/x]b\nsub/a[y/z]b\na[/x]b/leaf.txt\na[/x]b.log\n");
assert!(ig.ignored("axb", EntryKind::File));
assert!(!ig.ignored("a/b", EntryKind::File));
assert!(!ig.ignored("a[/x]b", EntryKind::File));
assert!(!ig.ignored("sub/axb", EntryKind::File)); // anchored because pattern contains '/'
assert!(ig.ignored("sub/ayb", EntryKind::File));
assert!(ig.ignored("sub/azb", EntryKind::File));
assert!(!ig.ignored("sub/a/b", EntryKind::File));
assert!(ig.ignored("axb/leaf.txt", EntryKind::File));
assert!(!ig.ignored("a/b/leaf.txt", EntryKind::File));
assert!(ig.ignored("axb.log", EntryKind::File));
assert!(!ig.ignored("a/b.log", EntryKind::File));
assert!(!ig.ignored("sub/axb.log", EntryKind::File));
let cands: Vec<Str> = vec![Str::lit("axb"), Str::lit("a/b"), Str::lit("a[/x]b"), Str::lit("a/x]b"), Str::lit("sub/axb"), Str::lit("sub/ayb"), Str::lit("sub/azb"), Str::lit("sub/a/b"), Str::lit("axb/leaf.txt"), Str::lit("a/b/leaf.txt"), Str::lit("axb.log"), Str::lit("a/b.log"), Str::lit("sub/axb.log"), Str::lit("x]b")];
let _ = check_parity(&ig, &cands);
for i in 0..cands.len() as u64 {
assert!(split_parity_ok(&ig, &cands[i as usize], false));
assert!(split_parity_ok(&ig, &cands[i as usize], true));
}
// excluded_bytes parity with Glob.parse("a[/x]b").
let ex: Vec<Glob> = vec![Glob::parse("a[/x]b")];
let mut scratch: Bytes = Bytes::with_capacity(32);
assert!(excluded_bytes(&ex, b"", b"axb", EntryKind::File, &mut scratch));
assert!(!excluded_bytes(&ex, b"a", b"b", EntryKind::File, &mut scratch));
assert!(!excluded_bytes(&ex, b"a[", b"x]b", EntryKind::File, &mut scratch));
assert!(!excluded_bytes(&ex, b"sub", b"axb", EntryKind::File, &mut scratch));
Ok(())
});
}

#[test]
fn trailing_unescaped_backslash_matches_nothing_and_escaped_literals_work_across_globs_and_ignores() {
rt::testing::check(|| {
// Dangling unescaped backslash never panics, overreads, or matches literal '\'.
assert!(!glob_at("\\", 0, "\\", 0, CaseMode::Sensitive));
assert!(!glob_at("\\", 0, "", 0, CaseMode::Sensitive));
assert!(!glob_at("foo\\", 0, "foo\\", 0, CaseMode::Sensitive));
assert!(!glob_at("foo\\", 0, "foo", 0, CaseMode::Sensitive));
assert!(!glob_at("foo\\\\\\", 0, "foo\\", 0, CaseMode::Sensitive));
assert!(!glob_at("foo\\\\\\", 0, "foo\\\\", 0, CaseMode::Sensitive));
assert!(!glob_at("*\\", 0, "abc\\", 0, CaseMode::Sensitive));
assert!(!glob_at("*\\", 0, "\\", 0, CaseMode::Sensitive));
assert!(!glob_at("*\\", 0, "", 0, CaseMode::Sensitive));
assert!(!glob_at("?\\", 0, "a\\", 0, CaseMode::Sensitive));
assert!(!glob_at("a[b\\", 0, "a[b\\", 0, CaseMode::Sensitive));
assert!(!glob_at("a[b\\", 0, "a[b", 0, CaseMode::Sensitive));
assert!(!glob_at("a[b-\\", 0, "a[b-\\", 0, CaseMode::Sensitive));
assert!(!glob_at("{a,b}\\", 0, "a\\", 0, CaseMode::Sensitive));
assert!(!glob_at("sub/foo\\", 0, "sub/foo\\", 0, CaseMode::Sensitive));
// Properly escaped backslashes and escaped characters after '*' match cleanly.
assert!(glob_at("\\\\", 0, "\\", 0, CaseMode::Sensitive));
assert!(glob_at("foo\\\\", 0, "foo\\", 0, CaseMode::Sensitive));
assert!(glob_at("foo\\\\\\\\", 0, "foo\\\\", 0, CaseMode::Sensitive));
assert!(glob_at("*.t\\mp", 0, "x.tmp", 0, CaseMode::Sensitive));
assert!(glob_at("*\\a", 0, "a", 0, CaseMode::Sensitive));
assert!(glob_at("*\\a", 0, "zzza", 0, CaseMode::Sensitive));
assert!(glob_at("a\\/b", 0, "a/b", 0, CaseMode::Sensitive));
assert!(glob_at("a\\\\/b", 0, "a\\/b", 0, CaseMode::Sensitive));
assert!(!glob_at("a\\\\/b", 0, "a/b", 0, CaseMode::Sensitive));
// Ignore rules with trailing unescaped backslash are ignored cleanly (never mask prior rules).
let mut ig: Ignore = Ignore::empty();
ig.add("", "keep\\\n\\\n!\\\nfoo\\\\\\\nd\\/\n{x,y}\\\nbar\\\\\nspc\\ \ntwo\\\\ \nthree\\\\\\ \nok\\\\/\na\\/b\n");
assert!(!ig.ignored("keep", EntryKind::File));
assert!(!ig.ignored("keep\\", EntryKind::File));
assert!(!ig.ignored("\\", EntryKind::File));
assert!(!ig.ignored("foo\\", EntryKind::File));
assert!(!ig.ignored("foo\\\\", EntryKind::File));
assert!(!ig.ignored("d", EntryKind::Dir));
assert!(!ig.ignored("d\\", EntryKind::Dir));
assert!(!ig.ignored("x\\", EntryKind::File));
assert!(ig.ignored("bar\\", EntryKind::File));
assert!(ig.ignored("spc ", EntryKind::File));
assert!(ig.ignored("two\\", EntryKind::File));
assert!(!ig.ignored("two\\ ", EntryKind::File));
assert!(ig.ignored("three\\ ", EntryKind::File));
assert!(ig.ignored("ok\\", EntryKind::Dir));
assert!(!ig.ignored("ok\\", EntryKind::File));
assert!(ig.ignored("a/b", EntryKind::File));
assert!(!ig.ignored("ab", EntryKind::File));
let cands: Vec<Str> = vec![Str::lit("keep"), Str::lit("keep\\"), Str::lit("\\"), Str::lit("foo\\"), Str::lit("foo\\\\"), Str::lit("d"), Str::lit("d\\"), Str::lit("bar\\"), Str::lit("spc "), Str::lit("two\\"), Str::lit("two\\ "), Str::lit("three\\ "), Str::lit("ok\\"), Str::lit("a/b"), Str::lit("ab")];
let _ = check_parity(&ig, &cands);
for i in 0..cands.len() as u64 {
assert!(split_parity_ok(&ig, &cands[i as usize], false));
assert!(split_parity_ok(&ig, &cands[i as usize], true));
}
Ok(())
});
}

pub(crate) fn walk_ext_brace_zero_alloc(pat: &str, text: &str, fold: bool) -> bool {
let _budget = AllocBudget::new(0);
glob_at(pat, 0, text, 0, if fold {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
})
}

#[test]
fn try_ext_brace_match_takes_zero_alloc_fast_path_on_closed_ext_and_rejects_unclosed_ext() {
rt::testing::check(|| {
// Closed brace lists hit the single-pass fast path with zero heap allocations.
assert!(matches!(try_ext_brace_match("*.{c,h}", 0, b"foo.c", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{c,h}", 0, b"foo.h", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{c,h}", 0, b"foo.rs", 0, CaseMode::Sensitive, true), Some(false)));
assert!(matches!(try_ext_brace_match("*.{tar.gz,zip}", 0, b"pkg.tar.gz", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{c,h}", 0, b"FOO.C", 0, CaseMode::Insensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{c,h}", 0, b"dir/foo.c", 0, CaseMode::Sensitive, false), Some(false)));
assert!(walk_ext_brace_zero_alloc("*.{ts,tsx}", "app.tsx", false));
assert!(!walk_ext_brace_zero_alloc("*.{ts,tsx}", "app.js", false));
assert!(walk_ext_brace_zero_alloc("*.{ts,tsx}", "APP.TS", true));
// Unclosed brace lists must return None and match literally, never dropping the trailing byte.
assert!(matches!(try_ext_brace_match("*.{c,h", 0, b"foo.c", 0, CaseMode::Sensitive, true), None));
assert!(!glob_at("*.{c,h", 0, "foo.c", 0, CaseMode::Sensitive));
assert!(!glob_at("*.{c,h", 0, "foo.h", 0, CaseMode::Sensitive));
assert!(glob_at("*.{c,h", 0, "foo.{c,h", 0, CaseMode::Sensitive));
assert!(!Glob::parse("*.{c,h").matches("foo.c", EntryKind::File));
assert!(Glob::parse("*.{c,h").matches("foo.{c,h", EntryKind::File));
Ok(())
});
}

#[test]
fn ignore_verdict_bytes_and_exclude_verdict_entry_handle_non_utf_8_bases_ancestors_and_leaves_uniformly() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
let mut bad_base: Bytes = Bytes::new();
rt::push_bytes(&mut bad_base, "dir_".as_bytes());
rt::push_byte(&mut bad_base, 0xff);
ig.add_tiered_bytes(&bad_base, BaseKind::UnderRoot, "*.o\nsub/skip.txt\n!keep.o\n", Tier::Gitignore);
let mut anc_pfx: Bytes = Bytes::new();
rt::push_bytes(&mut anc_pfx, "top_".as_bytes());
rt::push_byte(&mut anc_pfx, 0xfe);
ig.add_tiered_bytes(&anc_pfx, BaseKind::Ancestor, "*.anc\n/top_*/sub/anc_hit.txt\n", Tier::Gitignore);
let mut f_ign: Bytes = rt::clone_vec(&bad_base);
rt::push_bytes(&mut f_ign, "/a.o".as_bytes());
let mut f_bad_ext: Bytes = rt::clone_vec(&bad_base);
rt::push_bytes(&mut f_bad_ext, "/bad_".as_bytes());
rt::push_byte(&mut f_bad_ext, 0xfd);
rt::push_bytes(&mut f_bad_ext, ".o".as_bytes());
let mut f_keep: Bytes = rt::clone_vec(&bad_base);
rt::push_bytes(&mut f_keep, "/keep.o".as_bytes());
let mut f_sub: Bytes = rt::clone_vec(&bad_base);
rt::push_bytes(&mut f_sub, "/sub/skip.txt".as_bytes());
let mut f_anc_ext: Bytes = rt::clone_vec(&bad_base);
rt::push_bytes(&mut f_anc_ext, "/x.anc".as_bytes());
let mut f_anc_path: Bytes = Bytes::new();
rt::push_bytes(&mut f_anc_path, "sub/anc_hit.txt".as_bytes());
let mut f_out: Bytes = Bytes::new();
rt::push_bytes(&mut f_out, "other/a.o".as_bytes());
assert!(ig.ignored_bytes(&f_ign, EntryKind::File));
assert!(ig.ignored_bytes(&f_bad_ext, EntryKind::File));
assert!(!ig.ignored_bytes(&f_keep, EntryKind::File));
assert!(ig.ignored_bytes(&f_sub, EntryKind::File));
assert!(ig.ignored_bytes(&f_anc_ext, EntryKind::File));
assert!(ig.ignored_bytes(&f_anc_path, EntryKind::File));
assert!(!ig.ignored_bytes(&f_out, EntryKind::File));
// Split `(parent_rel, name)` entry evaluation under non-UTF-8 parent_rel matches full verdict_bytes.
let mut scratch: EntryScratch = EntryScratch::new();
let mut bad_leaf_o: Bytes = Bytes::new();
rt::push_bytes(&mut bad_leaf_o, "bad_".as_bytes());
rt::push_byte(&mut bad_leaf_o, 0xfd);
rt::push_bytes(&mut bad_leaf_o, ".o".as_bytes());
assert!(matches!(ignore_verdict_entry(&ig, &bad_base, &bad_leaf_o, EntryKind::File, &mut scratch, rt::path::host_flavor()), Some(true)));
scratch.reset();
assert!(matches!(ignore_verdict_entry(&ig, &bad_base, b"keep.o", EntryKind::File, &mut scratch, rt::path::host_flavor()), Some(false)));
// `-E` excludes (including `!G` re-inclusion) apply inside non-UTF-8 subtrees.
let globs: Vec<Glob> = vec![Glob::parse("*.o"), Glob::parse("!keep.o")];
scratch.reset();
assert!(matches!(exclude_verdict_entry(&globs, &bad_base, &bad_leaf_o, EntryKind::File, &mut scratch), Some(true)));
scratch.reset();
assert!(matches!(exclude_verdict_entry(&globs, &bad_base, b"keep.o", EntryKind::File, &mut scratch), Some(false)));
Ok(())
});
}

#[test]
fn ancestor_anchored_matcher_reuses_its_joined_buffer_across_fold_globstar_and_first_segment_reject() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
// The joined buffer holds exactly `prefix + "/" + rel` bytes.
assert!(match_ancestor_anchored_into(b"repo/sub/x/y.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"repo/sub/x/y.txt");
// A non-matching first segment rejects without touching the scratch bytes.
assert!(!match_ancestor_anchored_into(b"other/sub/x/y.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"repo/sub/x/y.txt");
// Matching and non-matching `**` rules reuse the same buffer across calls.
assert!(match_ancestor_anchored_into(b"repo/sub/**/y.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"repo/sub/x/y.txt");
assert!(!match_ancestor_anchored_into(b"repo/sub/**/z.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"repo/sub/x/y.txt");
// A leading `**` skips the first-segment check and matches the joined path.
assert!(match_ancestor_anchored_into(b"**/x/y.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"repo/sub/x/y.txt");
assert!(!match_ancestor_anchored_into(b"**/x/z.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive, &mut buf));
// Single-segment patterns are not anchored ancestor matches.
assert!(!match_ancestor_anchored_into(b"repo", b"repo", b"x", CaseMode::Sensitive, &mut buf));
// Fold folds literals on both sides while keeping the joined bytes exact.
assert!(!match_ancestor_anchored_into(b"src/a/**/b.txt", b"SRC", b"a/deep/B.TXT", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"repo/sub/x/y.txt");
assert!(match_ancestor_anchored_into(b"src/a/**/b.txt", b"SRC", b"a/deep/B.TXT", CaseMode::Insensitive, &mut buf));
assert!(&buf == b"SRC/a/deep/B.TXT");
assert!(!match_ancestor_anchored_into(b"src/x", b"SRC", b"x", CaseMode::Sensitive, &mut buf));
assert!(&buf == b"SRC/a/deep/B.TXT");
assert!(match_ancestor_anchored_into(b"src/x", b"SRC", b"x", CaseMode::Insensitive, &mut buf));
assert!(&buf == b"SRC/x");
// The allocating wrapper matches the same paths byte for byte.
assert!(match_ancestor_anchored(b"repo/sub/**/y.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive));
assert!(!match_ancestor_anchored(b"other/**/y.txt", b"repo/sub", b"x/y.txt", CaseMode::Sensitive));
assert!(match_ancestor_anchored(b"src/a/**/b.txt", b"SRC", b"a/deep/B.TXT", CaseMode::Insensitive));
Ok(())
});
}

#[test]
fn ancestor_anchored_ignore_entry_verdicts_reuse_scratch_across_calls_with_fold_and_globstar() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
ig.set_fold(CaseMode::Insensitive);
ig.add_tiered("REPO/Sub", BaseKind::Ancestor, "REPO/Sub/**/Drop*\n**/Sub/**/Anc*\n[Oo]ther/**/Gone*\n", Tier::Gitignore);
let mut es: EntryScratch = EntryScratch::new();
// Warm both reusable buffers across fold, globstar, zero-segment `**`, and first-segment rejects,
// using the longest paths measured below so the first call's growth is not counted.
assert!(matches!(ignore_verdict_entry(&ig, b"deep/nested", b"drop.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"", b"drop.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"x/y/z", b"anc.log", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"deep", b"gone.txt", EntryKind::File, &mut es, rt::path::host_flavor()), None));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"deep", b"keep.txt", EntryKind::File, &mut es, rt::path::host_flavor()), None));
es.reset();
let before_allocs: u64 = heap_allocs();
assert!(matches!(ignore_verdict_entry(&ig, b"deep/nested", b"drop.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"", b"drop.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"x/y/z", b"anc.log", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"deep", b"gone.txt", EntryKind::File, &mut es, rt::path::host_flavor()), None));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"deep", b"keep.txt", EntryKind::File, &mut es, rt::path::host_flavor()), None));
let after_allocs: u64 = heap_allocs();
assert_eq!(after_allocs, before_allocs);
// Without fold the same ancestor patterns only match exact case.
let mut plain: Ignore = Ignore::empty();
plain.add_tiered("repo", BaseKind::Ancestor, "repo/**/drop*\n", Tier::Gitignore);
es.reset();
assert!(matches!(ignore_verdict_entry(&plain, b"sub", b"drop.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&plain, b"sub", b"DROP.txt", EntryKind::File, &mut es, rt::path::host_flavor()), None));
es.reset();
assert!(matches!(ignore_verdict_entry(&plain, b"sub", b"drop.txt", EntryKind::Dir, &mut es, rt::path::host_flavor()), Some(true)));
Ok(())
});
}

#[test]
fn compiled_brace_globs_match_anchored_multi_segment_paths_through_full_and_entry_checks() {
rt::testing::check(|| {
let globs: Vec<Glob> = vec![Glob::parse("{src,inc}/**/*.{c,h}")];
assert!(excluded(&globs, "src/a/x.c", EntryKind::File));
assert!(excluded(&globs, "inc/b/y.h", EntryKind::File));
assert!(!excluded(&globs, "lib/a/x.c", EntryKind::File));
let mut es: EntryScratch = EntryScratch::new();
assert!(matches!(exclude_verdict_entry(&globs, b"src/a", b"x.c", EntryKind::File, &mut es), Some(true)));
es.reset();
assert!(matches!(exclude_verdict_entry(&globs, b"inc/b", b"y.h", EntryKind::File, &mut es), Some(true)));
es.reset();
assert!(matches!(exclude_verdict_entry(&globs, b"lib/a", b"x.c", EntryKind::File, &mut es), None));
let folded: Vec<Glob> = vec![Glob::parse_case_insensitive("{SRC,INC}/**/*.{C,H}")];
assert!(excluded(&folded, "src/a/x.c", EntryKind::File));
assert!(excluded(&folded, "Inc/B/Y.H", EntryKind::Dir));
assert!(!excluded(&folded, "lib/a/x.c", EntryKind::File));
// Field-wise literals (how external packages construct `Glob`) still fall back to expanding.
let literal: Glob = Glob { pattern: Str::lit("{src,inc}/**/*.{c,h}"), negated: false, dir_only: false, anchored: true, case_insensitive: false, brace_pattern: Str::new(), brace_variants: Vec::new() };
assert!(literal.matches("src/a/x.c", EntryKind::File));
assert!(!literal.matches("lib/a/x.c", EntryKind::File));
assert!(globs[0] == literal);
// Mutating `pattern` in place invalidates the variant cache instead of serving stale variants.
let mut mut_g: Glob = Glob::parse("{a,b}/x.c");
mut_g.pattern = Str::lit("{c,d}/x.c");
assert!(mut_g.matches("c/x.c", EntryKind::File) && !mut_g.matches("a/x.c", EntryKind::File));
// Variants are expanded at parse time: repeated full and entry matches allocate nothing.
es.reset();
let before_allocs: u64 = heap_allocs();
assert!(excluded(&globs, "src/a/x.c", EntryKind::File));
assert!(excluded(&globs, "inc/b/y.h", EntryKind::File));
assert!(!excluded(&globs, "lib/a/x.c", EntryKind::File));
assert!(matches!(exclude_verdict_entry(&globs, b"src/a", b"x.c", EntryKind::File, &mut es), Some(true)));
es.reset();
assert!(matches!(exclude_verdict_entry(&globs, b"inc/b", b"y.h", EntryKind::File, &mut es), Some(true)));
es.reset();
assert!(matches!(exclude_verdict_entry(&globs, b"lib/a", b"x.c", EntryKind::File, &mut es), None));
let after_allocs: u64 = heap_allocs();
assert_eq!(after_allocs, before_allocs);
Ok(())
});
}

#[test]
fn rewinding_a_child_keeps_a_parent_s_trailing_non_utf_8_raw_rule() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
let mut rules: Bytes = Bytes::new();
rt::push_bytes(&mut rules, "*.o\n".as_bytes());
rt::push_bytes(&mut rules, "caf".as_bytes());
rt::push_byte(&mut rules, 0xe9);
rt::push_bytes(&mut rules, ".txt\n".as_bytes());
ig.add_bytes_tiered("", BaseKind::UnderRoot, &rules, Tier::Gitignore);
let mut cafe: Bytes = Bytes::new();
rt::push_bytes(&mut cafe, "caf".as_bytes());
rt::push_byte(&mut cafe, 0xe9);
rt::push_bytes(&mut cafe, ".txt".as_bytes());
assert!(matches!(ig.verdict_bytes(&cafe, EntryKind::File), Some(true)));
let parent_mark: (u64, u64) = ig.mark();
// A child directory's own ignore file appends one UTF-8 rule; when its subtree ends, the
// rewind must drop only that rule, never the parent's trailing raw rule (which shares the
// parent's rule index).
ig.add_tiered("child", BaseKind::UnderRoot, "!keep.txt\n", Tier::Gitignore);
assert!(matches!(ig.verdict_bytes(b"child/keep.txt", EntryKind::File), Some(false)));
ig.rewind(parent_mark);
assert!(matches!(ig.verdict_bytes(b"child/keep.txt", EntryKind::File), None));
assert!(matches!(ig.verdict_bytes(&cafe, EntryKind::File), Some(true)));
assert!(ig.ignored("a.o", EntryKind::File));
Ok(())
});
}

#[test]
fn walk_path_helpers_preserve_non_utf_8_bytes_through_normalization_ancestor_discovery_lossy_diagnostics_and_sorting() {
rt::testing::check(|| {
let mut raw: Bytes = Bytes::new();
rt::push_bytes(&mut raw, "/tmp/repo/a/../dir_".as_bytes());
rt::push_byte(&mut raw, 0xff);
rt::push_bytes(&mut raw, "/./sub/".as_bytes());
let norm: Bytes = normalize_raw_path(&raw, rt::path::host_flavor());
let mut want_norm: Bytes = Bytes::new();
rt::push_bytes(&mut want_norm, "/tmp/repo/dir_".as_bytes());
rt::push_byte(&mut want_norm, 0xff);
rt::push_bytes(&mut want_norm, "/sub".as_bytes());
assert!(&norm == &want_norm);
let ancs: Vec<RawAncestor> = collect_ancestors_bytes(&norm, rt::path::host_flavor());
assert_eq!(ancs.len() as u64, 3);
let mut want_a0: Bytes = Bytes::new();
rt::push_bytes(&mut want_a0, "/tmp/repo/dir_".as_bytes());
rt::push_byte(&mut want_a0, 0xff);
assert!(&ancs[0].dir == &want_a0);
assert!(&ancs[0].prefix == b"sub");
assert!(&ancs[1].dir == b"/tmp/repo");
let mut want_p1: Bytes = Bytes::new();
rt::push_bytes(&mut want_p1, "dir_".as_bytes());
rt::push_byte(&mut want_p1, 0xff);
rt::push_bytes(&mut want_p1, "/sub".as_bytes());
assert!(&ancs[1].prefix == &want_p1);
assert!(&ancs[2].dir == b"/tmp");
assert_eq!(&*lossy_path_bytes(&want_p1), "dir_\u{fffd}/sub");
assert!(leaf_of_bytes(&want_a0) == &(&want_p1)[..5]);
// Options defaults use GitIgnorePolicy.RepoOnly and preserve all raw roots.
let ro: Options = Options::new(vec![rt::OsPath::from_owned_bytes(rt::clone_vec(&want_a0))]);
assert!(ro.gitignore == GitIgnorePolicy::RepoOnly && ro.sorted && matches!(ro.max_depth, None));
assert!(ro.roots.len() == 1 && ro.roots[0].view_of() == &want_a0);
Ok(())
});
}

pub(crate) fn build_symlink_loop_memfs() -> MemFs {
let mut fs: MemFs = rt::MemFs::new();
match 'try_73: {
match rt::MemFs::make_dir_all(&mut fs, "/repo/sub") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/real.txt", &vec![111, 107]) { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/sub/leaf.txt", &vec![120]) { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
// Parent cycle, self cycle, mutual cycle, .git symlink cycle, and explicit root cycle.
match rt::MemFs::symlink(&mut fs, "/repo/sub/back", "/repo") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::symlink(&mut fs, "/repo/self", "/repo/self") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::symlink(&mut fs, "/repo/a", "/repo/b") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::symlink(&mut fs, "/repo/b", "/repo/a") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::symlink(&mut fs, "/repo/.git", "/repo/.git") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
match rt::MemFs::symlink(&mut fs, "/loop_root", "/loop_root") { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
Ok(fs)
} { Ok(v) => v, Err(IoError { .. }) => rt::MemFs::new(), }
}

/// Read-only `std.sys.Fs` layer backed by a pre-seeded `std.r#test.MemFs` containing symlink
/// cycles deterministically with zero host syscalls.
pub struct SymlinkLoopFs {
tree: MemFs,
}
impl SymlinkLoopFs {
pub fn provide() -> rt::service::Provided {
let tree = build_symlink_loop_memfs();
let layer = std::sync::Arc::new(Self { tree });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for SymlinkLoopFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
Err(rt::sys::io(IoKind::Invalid, path))
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::MemFs::read_into(&self.tree, path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::MemFs::read_text(&self.tree, path)
}
fn write(&self, path: &str, _bytes: &Vec<u8>) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::MemFs::list(&self.tree, dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::MemFs::stat(&self.tree, path)
}
fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn remove(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn rename(&self, from: &str, _to: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, from))
}
fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::MemFs::read_link(&self.tree, path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::MemFs::resolve(&self.tree, path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::MemFs::exists(&self.tree, path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn open(&self, path: &str, _how: OpenHow) -> Result<Fd, IoError> {
Err(rt::sys::io(IoKind::Invalid, path))
}
fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn write_all(&self, _fd: Fd, _bytes: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn sync(&self, _fd: Fd, _how: SyncMode) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn lock(&self, _fd: Fd, _how: FlockMode) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn size(&self, _fd: Fd) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
(0, 0)
}
fn copy_file_with(&self, _from: &str, to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Denied, to))
}
fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
None
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
let _ = rt::os::into_raw(fd);
Ok(())
}
fn open_mode_os(&self, path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
Err(rt::sys::io(IoKind::Invalid, &path.display_safe()))
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::MemFs::read_into(&self.tree, &rt::sys::os_path_vkey(path)?, into)
}
fn write_os(&self, path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::MemFs::stat(&self.tree, &rt::sys::os_path_vkey(path)?)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::MemFs::stat(&self.tree, &rt::MemFs::resolve(&self.tree, &rt::sys::os_path_vkey(path)?)?)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::MemFs::exists(&self.tree, &rt::sys::os_path_vkey(path)?)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn rename_os(&self, from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &from.display_safe()))
}
fn link_os(&self, _from: &OsPath, to: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &to.display_safe()))
}
fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &dir.display_safe()))
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, &path.display_safe()))
}
fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
}

#[test]
fn hostile_symlink_loops_in_tree_git_and_explicit_root_terminate_cleanly_without_looping() {
rt::testing::check(|| {
{
let _layer_76 = SymlinkLoopFs::provide();

let mut w: Walk = Walk::new(Options::from_strs(&[Str::lit("/repo"), Str::lit("/loop_root")]));
let mut seen: Vec<Str> = Vec::new();
let mut symlinks: u64 = 0;
while let Some(e) = w.next() {
seen.push(e.rel.to_str_lossy());
if matches!(e.kind, FileKind::Symlink) {
symlinks = symlinks + 1;
}
assert!(seen.len() < 32);
}
assert!(seen.iter().any(|item__| item__ == "real.txt") && seen.iter().any(|item__| item__ == "sub") && seen.iter().any(|item__| item__ == "sub/leaf.txt"));
assert!(seen.iter().any(|item__| item__ == "sub/back") && seen.iter().any(|item__| item__ == "self") && seen.iter().any(|item__| item__ == "a") && seen.iter().any(|item__| item__ == "b"));
assert_eq!(symlinks, 4);
assert!(matches!(w.bad, Some(text_75) if text_75 == "/loop_root"));
Ok(())
}
});
}

#[test]
fn hostile_nul_roots_malformed_gitignore_brace_dos_and_directory_as_gitignore() {
rt::testing::check(|| {
// 1. Malformed .gitignore rules (NUL, lone !/slash, odd trailing backslash, unclosed classes/braces, DoS braces).
let mut ig: Ignore = Ignore::empty();
let mut evil_ig: Bytes = Bytes::new();
rt::push_bytes(&mut evil_ig, "!\n/\n!/\n///\n   \n# comment\n".as_bytes());
rt::push_bytes(&mut evil_ig, "bad\\\n".as_bytes());
rt::push_bytes(&mut evil_ig, "[unclosed\n[^unclosed\n[z-a]\n".as_bytes());
rt::push_bytes(&mut evil_ig, "{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}\n".as_bytes());
rt::push_bytes(&mut evil_ig, "{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{a}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}\n".as_bytes());
rt::push_bytes(&mut evil_ig, "nul".as_bytes());
rt::push_byte(&mut evil_ig, 0);
rt::push_bytes(&mut evil_ig, "line\n".as_bytes());
rt::push_bytes(&mut evil_ig, "*.tmp\r\n!keep.tmp\n".as_bytes());
ig.add_bytes_tiered("", BaseKind::UnderRoot, &evil_ig, Tier::Gitignore);
assert!(ig.ignored("x.tmp", EntryKind::File));
assert!(!ig.ignored("keep.tmp", EntryKind::File));
assert!(!ig.ignored("normal.rs", EntryKind::File));
assert!(ig.ignored("[unclosed", EntryKind::File));
assert!(!ig.ignored("m", EntryKind::File)); // inverted [z-a] matches nothing
// 2. NUL in root path fails cleanly without trapping; a directory named `.gitignore` is
// walked quietly as a directory (ripgrep never opens it as a rule source).
{
let _layer_77 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/hroot/.gitignore")?;
rt::sys::fs::write("/hroot/good.txt", &vec![49])?;
let mut opts: Options = Options::from_strs(&[Str::lit("/bad\0root"), Str::lit("/hroot")]);
opts.gitignore = GitIgnorePolicy::Always;
let mut w: Walk = Walk::new(opts);
let files: Vec<Str> = collect_walk_files(&mut w);
assert!(files.len() == 1 && files[0] == "good.txt");
assert_eq!(w.errors.len() as u64, 1);
assert_eq!(&*w.errors[0], "/bad\0root");
}
// 3. SystemFs rejects NUL root paths cleanly, and lossy_path_bytes handles edge UTF-8.
{
let _layer_79 = rt::sys::SystemFs::provide();

let mut w_sys: Walk = Walk::new(Options::from_strs(&[Str::lit("/tmp/walk-bad\0root")]));
assert!(matches!(w_sys.next(), None));
assert!(matches!(w_sys.bad, Some(text_78) if text_78 == "/tmp/walk-bad\0root"));
}
assert_eq!(&*lossy_path_bytes(b"plain/utf8"), "plain/utf8");
let mut bad_seq: Bytes = Bytes::new();
rt::push_bytes(&mut bad_seq, "a".as_bytes());
rt::push_byte(&mut bad_seq, 0xe2);
rt::push_byte(&mut bad_seq, 0x82); // truncated 3-byte
rt::push_byte(&mut bad_seq, 0x80); // stray continuation
rt::push_bytes(&mut bad_seq, "b".as_bytes());
assert!(rt::bytes::is_valid_utf8(lossy_path_bytes(&bad_seq).as_bytes()));
Ok(())
});
}

#[test]
fn case_insensitive_glob_raw_non_utf_8_ignore_lines_rootignore_custom_and_rawlistconfig_follow() {
rt::testing::check(|| {
// 1. Glob.parse_case_insensitive matches mixed-case paths and honors negation/dir_only/anchored.
let g_ext: Glob = Glob::parse_case_insensitive("*.TXT");
assert!(g_ext.case_insensitive);
assert!(g_ext.matches("README.txt", EntryKind::File));
assert!(g_ext.matches("sub/NOTES.Txt", EntryKind::File));
assert!(!g_ext.matches("sub/notes.md", EntryKind::File));
let g_anch: Glob = Glob::parse_case_insensitive("/Src/**/*.Blood");
assert!(g_anch.matches("src/a/Main.BLOOD", EntryKind::File));
assert!(!g_anch.matches("other/src/a/Main.blood", EntryKind::File));
let g_neg: Glob = Glob::parse_case_insensitive("!*.TMP");
assert!(g_neg.negated && g_neg.case_insensitive);
assert!(g_neg.matches("foo.tmp", EntryKind::File));
// 2. Byte-tolerant non-UTF-8 / Latin-1 ignore lines match raw filenames without failing UTF-8 rules.
let mut ig: Ignore = Ignore::empty();
let mut latin1_ig: Bytes = Bytes::new();
rt::push_bytes(&mut latin1_ig, "caf".as_bytes());
rt::push_byte(&mut latin1_ig, 0xe9);
rt::push_bytes(&mut latin1_ig, ".txt\n".as_bytes());
rt::push_bytes(&mut latin1_ig, "*.skip\n".as_bytes());
rt::push_bytes(&mut latin1_ig, "!keep".as_bytes());
rt::push_byte(&mut latin1_ig, 0xe9);
rt::push_bytes(&mut latin1_ig, ".skip\n".as_bytes());
ig.add_bytes_tiered("", BaseKind::UnderRoot, &latin1_ig, Tier::Gitignore);
assert!(ig.has_any_rules());
assert!(ig.ignored("drop.skip", EntryKind::File));
let mut cafe_name: Bytes = Bytes::new();
rt::push_bytes(&mut cafe_name, "caf".as_bytes());
rt::push_byte(&mut cafe_name, 0xe9);
rt::push_bytes(&mut cafe_name, ".txt".as_bytes());
assert!(matches!(ig.verdict_bytes(&cafe_name, EntryKind::File), Some(true)));
let mut keep_name: Bytes = Bytes::new();
rt::push_bytes(&mut keep_name, "keep".as_bytes());
rt::push_byte(&mut keep_name, 0xe9);
rt::push_bytes(&mut keep_name, ".skip".as_bytes());
assert!(matches!(ig.verdict_bytes(&keep_name, EntryKind::File), Some(false)));
assert!(matches!(ig.verdict_bytes(b"normal.txt", EntryKind::File), None));
// 3. RootIgnore.custom applies custom ignore rules even when root/dir ignore are empty.
let mut rig: RootIgnore = RootIgnore::empty();
rig.add_custom_ignore_bytes(b"", b"*.custom\n!keep.custom\n");
assert!(rig.custom.has_any_rules());
let dig: DirIgnore = DirIgnore::root(false);
let mut sc: EntryScratch = EntryScratch::new();
assert!(rig.is_ignored_entry(&dig, b"", b"a.custom", EntryKind::File, &mut sc));
sc.reset();
assert!(!rig.is_ignored_entry(&dig, b"", b"keep.custom", EntryKind::File, &mut sc));
sc.reset();
assert!(!rig.is_ignored_entry(&dig, b"", b"other.txt", EntryKind::File, &mut sc));
// 4. Case-insensitive excludes work end-to-end inside Walk.
{
let _layer_80 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/ci/sub")?;
rt::sys::fs::write("/ci/TOP.TXT", &vec![49])?;
rt::sys::fs::write("/ci/sub/mid.txt", &vec![49])?;
rt::sys::fs::write("/ci/sub/other.dat", &vec![49])?;
let mut wo: Options = Options::from_strs(&[Str::lit("/ci")]);
wo.excludes = vec![Glob::parse_case_insensitive("*.DAT")];
let found: Vec<Str> = files(&wo);
assert!(same(&found, &vec![Str::lit("TOP.TXT"), Str::lit("sub/mid.txt")]));
Ok(())
}
});
}

#[test]
fn brace_expanded_dir_only_and_anchored_rules_resolve_trailing_and_leading_slashes_per_variant() {
rt::testing::check(|| {
// 1. Flat brace `{foo/,bar}` in Ignore: dir `foo` matches at any depth, file `foo` does not, `bar` matches both.
let mut ig: Ignore = Ignore::empty();
ig.add("", "{foo/,bar}\n{target/,dist/}\n");
assert!(ig.ignored("foo", EntryKind::Dir));
assert!(ig.ignored("sub/foo", EntryKind::Dir));
assert!(!ig.ignored("foo", EntryKind::File));
assert!(!ig.ignored("sub/foo", EntryKind::File));
assert!(ig.ignored("bar", EntryKind::File));
assert!(ig.ignored("sub/bar", EntryKind::File));
assert!(ig.ignored("bar", EntryKind::Dir));
assert!(ig.ignored("target", EntryKind::Dir));
assert!(ig.ignored("sub/target", EntryKind::Dir));
assert!(!ig.ignored("target", EntryKind::File));
assert!(ig.ignored("dist", EntryKind::Dir));
assert!(!ig.ignored("dist", EntryKind::File));
let flat_cands: Vec<Str> = vec![Str::lit("foo"), Str::lit("sub/foo"), Str::lit("bar"), Str::lit("sub/bar"), Str::lit("target"), Str::lit("sub/target"), Str::lit("dist"), Str::lit("sub/dist"), Str::lit("other")];
let _ = check_parity(&ig, &flat_cands);
for i in 0..flat_cands.len() as u64 {
assert!(split_parity_ok(&ig, &flat_cands[i as usize], false));
assert!(split_parity_ok(&ig, &flat_cands[i as usize], true));
}
// 2. Leading slash per variant `{/foo/,bar}` vs outer leading slash `/{foo/,bar}`, negation, nested braces, degenerate `{/,bar}`.
let mut ig_anc: Ignore = Ignore::empty();
ig_anc.add("", "{/rootdir/,anyfile}\n/{out_dir/,out_file}\n{a/{b/,c},d/}\n{/,ok}\n{bad\\/,good}\n");
assert!(ig_anc.ignored("rootdir", EntryKind::Dir));
assert!(!ig_anc.ignored("rootdir", EntryKind::File));
assert!(!ig_anc.ignored("sub/rootdir", EntryKind::Dir));
assert!(ig_anc.ignored("anyfile", EntryKind::File));
assert!(ig_anc.ignored("sub/anyfile", EntryKind::File));
assert!(ig_anc.ignored("out_dir", EntryKind::Dir));
assert!(!ig_anc.ignored("out_dir", EntryKind::File));
assert!(!ig_anc.ignored("sub/out_dir", EntryKind::Dir));
assert!(ig_anc.ignored("out_file", EntryKind::File));
assert!(!ig_anc.ignored("sub/out_file", EntryKind::File));
assert!(ig_anc.ignored("a/b", EntryKind::Dir));
assert!(!ig_anc.ignored("a/b", EntryKind::File));
assert!(!ig_anc.ignored("x/a/b", EntryKind::Dir));
assert!(ig_anc.ignored("a/c", EntryKind::File));
assert!(!ig_anc.ignored("x/a/c", EntryKind::File));
assert!(ig_anc.ignored("d", EntryKind::Dir));
assert!(ig_anc.ignored("sub/d", EntryKind::Dir));
assert!(!ig_anc.ignored("d", EntryKind::File));
assert!(ig_anc.ignored("ok", EntryKind::File));
assert!(ig_anc.ignored("good", EntryKind::File));
assert!(!ig_anc.ignored("bad\\", EntryKind::Dir));
let anc_cands: Vec<Str> = vec![Str::lit("rootdir"), Str::lit("sub/rootdir"), Str::lit("anyfile"), Str::lit("sub/anyfile"), Str::lit("out_dir"), Str::lit("sub/out_dir"), Str::lit("out_file"), Str::lit("sub/out_file"), Str::lit("a/b"), Str::lit("x/a/b"), Str::lit("a/c"), Str::lit("x/a/c"), Str::lit("d"), Str::lit("sub/d"), Str::lit("ok"), Str::lit("good"), Str::lit("bad\\")];
let _ = check_parity(&ig_anc, &anc_cands);
for i in 0..anc_cands.len() as u64 {
assert!(split_parity_ok(&ig_anc, &anc_cands[i as usize], false));
assert!(split_parity_ok(&ig_anc, &anc_cands[i as usize], true));
}
// 3. Negated `!{foo/,bar}` re-includes dir `foo` (not file `foo`) and file `bar`.
let mut ig_neg: Ignore = Ignore::empty();
ig_neg.add("", "*\n!{foo/,bar}\n");
assert!(!ig_neg.ignored("foo", EntryKind::Dir));
assert!(ig_neg.ignored("foo", EntryKind::File));
assert!(!ig_neg.ignored("bar", EntryKind::File));
assert!(ig_neg.ignored("other", EntryKind::File));
// 4. Glob.parse / matches / excluded / allowed / exclude_verdict_entry / allowed_entry (`-g` / `--iglob`).
let g: Glob = Glob::parse("{foo/,bar}");
assert!(g.matches("foo", EntryKind::Dir));
assert!(g.matches("sub/foo", EntryKind::Dir));
assert!(!g.matches("foo", EntryKind::File));
assert!(!g.matches("sub/foo", EntryKind::File));
assert!(g.matches("bar", EntryKind::File));
assert!(g.matches("sub/bar", EntryKind::File));
assert!(g.matches("bar", EntryKind::Dir));
let g_lead: Glob = Glob::parse("{/foo/,bar}");
assert!(g_lead.matches("foo", EntryKind::Dir));
assert!(!g_lead.matches("foo", EntryKind::File));
assert!(!g_lead.matches("sub/foo", EntryKind::Dir));
assert!(g_lead.matches("sub/bar", EntryKind::File));
let g_outer: Glob = Glob::parse("/{foo/,bar}");
assert!(g_outer.matches("foo", EntryKind::Dir));
assert!(!g_outer.matches("foo", EntryKind::File));
assert!(!g_outer.matches("sub/foo", EntryKind::Dir));
assert!(g_outer.matches("bar", EntryKind::File));
assert!(!g_outer.matches("sub/bar", EntryKind::File));
let g_ci: Glob = Glob::parse_case_insensitive("{Foo/,Bar}");
assert!(g_ci.matches("sub/FOO", EntryKind::Dir));
assert!(!g_ci.matches("sub/FOO", EntryKind::File));
assert!(g_ci.matches("sub/BAR", EntryKind::File));
let g_gs: Glob = Glob::parse("**/{foo/,bar}");
assert!(g_gs.matches("foo", EntryKind::Dir));
assert!(g_gs.matches("sub/foo", EntryKind::Dir));
assert!(!g_gs.matches("foo", EntryKind::File));
assert!(g_gs.matches("sub/bar", EntryKind::File));
let ex_list: Vec<Glob> = vec![Glob::parse("{foo/,bar}")];
let mut sc: EntryScratch = EntryScratch::new();
assert!(excluded(&ex_list, "foo", EntryKind::Dir));
assert!(!excluded(&ex_list, "foo", EntryKind::File));
assert!(excluded(&ex_list, "sub/foo", EntryKind::Dir));
assert!(!excluded(&ex_list, "sub/foo", EntryKind::File));
assert!(excluded(&ex_list, "bar", EntryKind::File));
assert!(excluded(&ex_list, "sub/bar", EntryKind::File));
assert!(matches!(exclude_verdict_entry(&ex_list, b"", b"foo", EntryKind::Dir, &mut sc), Some(true)));
sc.reset();
assert!(matches!(exclude_verdict_entry(&ex_list, b"", b"foo", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(exclude_verdict_entry(&ex_list, b"sub", b"foo", EntryKind::Dir, &mut sc), Some(true)));
sc.reset();
assert!(matches!(exclude_verdict_entry(&ex_list, b"sub", b"foo", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(exclude_verdict_entry(&ex_list, b"sub", b"bar", EntryKind::File, &mut sc), Some(true)));
let allow_list: Vec<Glob> = vec![Glob::parse("!{foo/,bar}")];
assert!(!allowed(&allow_list, "foo", EntryKind::Dir));
assert!(allowed(&allow_list, "foo", EntryKind::File));
assert!(!allowed(&allow_list, "bar", EntryKind::File));
sc.reset();
assert!(!allowed_entry(&allow_list, b"sub", b"foo", EntryKind::Dir, &mut sc));
sc.reset();
assert!(allowed_entry(&allow_list, b"sub", b"foo", EntryKind::File, &mut sc));
sc.reset();
assert!(!allowed_entry(&allow_list, b"sub", b"bar", EntryKind::File, &mut sc));
// 5. End-to-end Walk over `.gitignore`, `.ignore`, and `-g` excludes with `{dir/,file}`.
{
let _layer_84 = rt::sys::SystemFs::provide();

let root: Str = fresh("brace_dir_only")?;
let end_83__ = 'defer_83: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "foo")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "target")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "skipd")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("{foo/,bar}\n")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("{target/,dist/}\n")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "foo/inside.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/foo"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "bar"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/bar"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "target/bin.o"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/target"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "skipd/drop.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/skipd"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "skipf"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
let mut wo: Options = one_root(&root);
wo.excludes = vec![Glob::parse("{skipd/,skipf}")];
assert!(same(&files(&wo), &vec![Str::lit("keep.txt"), Str::lit("sub/foo"), Str::lit("sub/skipd"), Str::lit("sub/target")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_83__
}
});
}

#[test]
fn expand_tilde_expands_bare_and_to_home_and_rejects_empty_home_or_user() {
rt::testing::check(|| {
assert!(matches!(expand_tilde("~", "/home/alice", rt::path::host_flavor()), Some(text_85) if text_85 == "/home/alice"));
assert!(matches!(expand_tilde("~/", "/home/alice", rt::path::host_flavor()), Some(text_86) if text_86 == "/home/alice"));
assert!(matches!(expand_tilde("~/.gitignore", "/home/alice", rt::path::host_flavor()), Some(text_87) if text_87 == "/home/alice/.gitignore"));
assert!(matches!(expand_tilde("~", "", rt::path::host_flavor()), None));
assert!(matches!(expand_tilde("~/", "", rt::path::host_flavor()), None));
assert!(matches!(expand_tilde("~/.gitignore", "", rt::path::host_flavor()), None));
assert!(matches!(expand_tilde("~bob/.gitignore", "/home/alice", rt::path::host_flavor()), None));
assert!(matches!(expand_tilde("/abs/ignore", "", rt::path::host_flavor()), Some(text_88) if text_88 == "/abs/ignore"));
assert!(matches!(expand_tilde("", "/home/alice", rt::path::host_flavor()), None));
assert!(matches!(parse_gitconfig_excludes(b"[core]\n\texcludesFile = ~\n", "/home/alice"), ExcludesFile::Set(Some(home_path)) if home_path == "/home/alice"));
Ok(())
});
}

#[test]
fn ignore_negations_re_include_hidden_dot_entries_exactly_like_ripgrep_hidden_filter_vs_whitelist() {
rt::testing::check(|| {
{
let _layer_91 = rt::sys::SystemFs::provide();

let root: Str = fresh("hidden_neg")?;
let end_89__ = 'defer_89: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".hdir")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "visible.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".env"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".env.example"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".other_hidden"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".hdir/inside.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
// `*.env` ignores `.env` while `!.env.example` beats the hidden filter for exactly that
// name; `.other_hidden` and the un-whitelisted hidden directory stay out.
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.env\n!.env.example\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(same(&files(&one_root(&root)), &vec![Str::lit(".env.example"), Str::lit("visible.txt")]));
// A bare `!` rule whitelists `!.gitignore` itself and `!.hdir/` reaches the directory's
// children; a rule naming a child (`!.hdir/inside.txt`) cannot bypass the hidden parent.
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("!.gitignore\n!.hdir/\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(same(&files(&one_root(&root)), &vec![Str::lit(".gitignore"), Str::lit(".hdir/inside.txt"), Str::lit("visible.txt")]));
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("!.hdir/inside.txt\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(same(&files(&one_root(&root)), &vec![Str::lit("visible.txt")]));
// `.git` stays out of the walk unless it is explicitly whitelisted (or `--hidden` is set).
match rt::sys::fs::write(&rt::path::join(&root, ".git/KEYFILE"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("# key\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(same(&files(&one_root(&root)), &vec![Str::lit("visible.txt")]));
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("!.git/\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
assert!(same(&files(&one_root(&root)), &vec![Str::lit(".git/KEYFILE"), Str::lit("visible.txt")]));
// `--no-ignore` removes the whitelist source, so the hidden filter wins again.
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.env\n!.env.example\n")) { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
let mut ni: Options = one_root(&root);
ni.no_ignore = true;
assert!(same(&files(&ni), &vec![Str::lit("visible.txt")]));
// `--hidden` shows dotfiles but ignore rules stay in force.
let mut hid: Options = one_root(&root);
hid.hidden = true;
assert!(same(&files(&hid), &vec![Str::lit(".env.example"), Str::lit(".gitignore"), Str::lit(".hdir/inside.txt"), Str::lit(".other_hidden"), Str::lit("visible.txt")]));
// `.ignore` and `.rgignore` negations whitelist hidden files outside a repository too.
let plain: Str = match fresh("hidden_neg_ignore") { Ok(v) => v, Err(e) => break 'defer_89 Err(e.into()) };
let end_90__ = 'defer_90: {
match rt::sys::fs::write(&rt::path::join(&plain, "visible.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&plain, ".env.example"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&plain, ".ignore"), &bytes("!.env.example\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(same(&files(&one_root(&plain)), &vec![Str::lit(".env.example"), Str::lit("visible.txt")]));
match rt::sys::fs::write(&rt::path::join(&plain, ".ignore"), &bytes("")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&plain, ".rgignore"), &bytes("!.env.example\n")) { Ok(v) => v, Err(e) => break 'defer_90 Err(e.into()) };
assert!(same(&files(&one_root(&plain)), &vec![Str::lit(".env.example"), Str::lit("visible.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&plain);
end_90__
};
let _ = rt::sys::fs::remove_tree(&root);
end_89__
}
});
}

#[test]
fn a14_p1_4_git_whitelisted_by_both_options_excludes_and_gitignore_git_stays_monotonically_included() {
rt::testing::check(|| {
{
let _layer_93 = rt::sys::SystemFs::provide();

let root: Str = fresh("a14_p1_4_git_mono")?;
let end_92__ = 'defer_92: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/refs")) { Ok(v) => v, Err(e) => break 'defer_92 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/HEAD"), &bytes("ref: refs/heads/main\n")) { Ok(v) => v, Err(e) => break 'defer_92 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/refs/main"), &bytes("deadbeef\n")) { Ok(v) => v, Err(e) => break 'defer_92 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "src.txt"), &bytes("ok\n")) { Ok(v) => v, Err(e) => break 'defer_92 Err(e.into()) };
// Baseline (`enter_git == false`): `.gitignore` has `!.git/`, so `.git` is entered.
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("!.git/\n")) { Ok(v) => v, Err(e) => break 'defer_92 Err(e.into()) };
let o1: Options = one_root(&root);
assert!(same(&files(&o1), &vec![Str::lit(".git/HEAD"), Str::lit(".git/refs/main"), Str::lit("src.txt")]));
// Adding `Glob.parse("!.git/")` / `Glob.parse("!.git/**")` to `Options.excludes` must be monotonic
// and never skip `core_entry_verdict` or drop `.git` when `enter_git == false`.
let mut o2: Options = one_root(&root);
o2.excludes = vec![Glob::parse("!.git/"), Glob::parse("!.git/**")];
assert!(same(&files(&o2), &vec![Str::lit(".git/HEAD"), Str::lit(".git/refs/main"), Str::lit("src.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_92__
}
});
}

#[test]
fn max_workers_32_scales_fdplan_across_18_32_cores_and_stealshared_tickets() {
rt::testing::check(|| {
assert_eq!(MAX_WORKERS, 32);
let m18: FdPlan = compute_fd_plan_for(0, 18, 1024);
assert!(m18.workers == 18 && m18.pin_budget == 4);
let m32: FdPlan = compute_fd_plan_for(0, 32, 1024);
assert!(m32.workers == 32 && m32.pin_budget == 4);
let capped: FdPlan = compute_fd_plan_for(64, 64, 4096);
assert!(capped.workers == MAX_WORKERS && capped.pin_budget == 4);
let mut seeds: Vec<DirJob> = vec![DirJob::root("/a", 1, 0, false), DirJob::root("/b", 1, 0, false)];
let sh = StealShared::new(&mut seeds, 2, 18, 0);
assert_eq!(StealShared::alloc_tickets(&sh, 5), 2);
assert_eq!(StealShared::alloc_tickets(&sh, 3), 7);
let (ftk, rem) = StealShared::finish(sh);
assert!(ftk == 10 && rem.len() == 2);
Ok(())
});
}

pub(crate) fn walk_test_env_map(pairs: &[(Str, Str)]) -> EnvMap {
rt::EnvMap::from_in(EnvCase::Exact, pairs).ok().unwrap_or_else(|| rt::EnvMap::empty_in(EnvCase::Exact))
}

pub(crate) fn walk_test_env_map_userprofile() -> EnvMap {
walk_test_env_map(&[(Str::lit("USERPROFILE"), Str::lit("C:/Users/Alice"))])
}

pub struct WalkUserProfileEnv;
impl WalkUserProfileEnv {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for WalkUserProfileEnv {
fn var(&self, name: &str) -> Option<Str> {
walk_test_env_map_userprofile().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
walk_test_env_map_userprofile().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
walk_test_env_map_userprofile().entries_bytes()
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

pub(crate) fn walk_test_env_map_homebeats() -> EnvMap {
walk_test_env_map(&[(Str::lit("HOME"), Str::lit("/home/alice")), (Str::lit("USERPROFILE"), Str::lit("C:/Users/Alice"))])
}

pub struct WalkHomeBeatsProfileEnv;
impl WalkHomeBeatsProfileEnv {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for WalkHomeBeatsProfileEnv {
fn var(&self, name: &str) -> Option<Str> {
walk_test_env_map_homebeats().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
walk_test_env_map_homebeats().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
walk_test_env_map_homebeats().entries_bytes()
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

#[test]
fn windows_backslash_separators_drive_prefixes_unc_verbatim_paths_posix_literal_safety_and_userprofile() {
rt::testing::check(|| {
// POSIX flavor must NEVER treat `\` or `C:` as path separators or drive roots!
assert!(leaf_of_bytes_in(b"a\\b", PathFlavor::Posix) == b"a\\b");
assert!(leaf_of_bytes_in(b"/dir/a\\b", PathFlavor::Posix) == b"a\\b");
assert!(leaf_of_bytes_in(b"C:foo", PathFlavor::Posix) == b"C:foo");
let px_norm: Bytes = normalize_raw_path(b"/tmp/a\\b/./c", PathFlavor::Posix);
assert!(&px_norm == b"/tmp/a\\b/c");
let px_join: Bytes = join_path_bytes_in(b"/dir", b"C:foo", PathFlavor::Posix);
assert!(&px_join == b"/dir/C:foo");
// Windows flavor: join_path_bytes_in uses '\', avoids doubling after C:\, and skips sep after bare C:.
let wj1: Bytes = join_path_bytes_in(b"C:\\dir", b"sub", PathFlavor::Windows);
assert!(&wj1 == b"C:\\dir\\sub");
let wj2: Bytes = join_path_bytes_in(b"C:\\", b"sub", PathFlavor::Windows);
assert!(&wj2 == b"C:\\sub");
let wj3: Bytes = join_path_bytes_in(b"C:", b"foo", PathFlavor::Windows);
assert!(&wj3 == b"C:foo");
let wj4: Bytes = join_path_bytes_in(b"C:foo", b"bar", PathFlavor::Windows);
assert!(&wj4 == b"C:foo\\bar");
let wj5: Bytes = join_path_bytes_in(b"\\\\?\\C:\\dir", b"sub", PathFlavor::Windows);
assert!(&wj5 == b"\\\\?\\C:\\dir\\sub");
// Virtual forward-slash roots (/... or foo/bar without \) preserve '/' under Windows flavor,
// while backslash relative roots and UNC shares keep '\'.
let wj6: Bytes = join_path_bytes_in(b"/hroot", b".gitignore", PathFlavor::Windows);
assert!(&wj6 == b"/hroot/.gitignore");
let wj7: Bytes = join_path_bytes_in(b"foo/bar", b"baz", PathFlavor::Windows);
assert!(&wj7 == b"foo/bar/baz");
let wj8: Bytes = join_path_bytes_in(b"foo\\bar", b"baz", PathFlavor::Windows);
assert!(&wj8 == b"foo\\bar\\baz");
let wj9: Bytes = join_path_bytes_in(b"\\\\server\\share", b"sub", PathFlavor::Windows);
assert!(&wj9 == b"\\\\server\\share\\sub");
// Windows flavor: leaf_of_bytes handles `\`, drive roots, UNC shares, and `\\?\` verbatim paths.
assert!(leaf_of_bytes_in(b"C:\\Users\\Alice\\file.txt", PathFlavor::Windows) == b"file.txt");
assert!(leaf_of_bytes_in(b"C:\\Users\\Alice\\", PathFlavor::Windows) == b"Alice");
assert!(leaf_of_bytes_in(b"C:\\", PathFlavor::Windows) == b"C:\\");
assert!(leaf_of_bytes_in(b"C:\\\\", PathFlavor::Windows) == b"C:\\");
assert!(leaf_of_bytes_in(b"a\\b\\c", PathFlavor::Windows) == b"c");
assert!(leaf_of_bytes_in(b"\\\\?\\C:\\Users\\Alice\\file.txt", PathFlavor::Windows) == b"file.txt");
assert!(leaf_of_bytes_in(b"\\\\server\\share", PathFlavor::Windows) == b"\\\\server\\share");
// Windows flavor: normalize_raw_path preserves drive prefixes, UNC shares (`\\` and `//`), and verbatim `\\?\`.
let n1: Bytes = normalize_raw_path(b"C:\\Users\\Alice\\..\\Bob\\.\\repo\\", PathFlavor::Windows);
assert!(&n1 == b"C:/Users/Bob/repo");
let n2: Bytes = normalize_raw_path(b"C:\\..\\..\\foo", PathFlavor::Windows);
assert!(&n2 == b"C:/foo");
let n3: Bytes = normalize_raw_path(b"C:\\", PathFlavor::Windows);
assert!(&n3 == b"C:/");
let n4: Bytes = normalize_raw_path(b"a\\b\\..\\c", PathFlavor::Windows);
assert!(&n4 == b"a/c");
let n5: Bytes = normalize_raw_path(b"\\\\server\\share\\a\\..\\b", PathFlavor::Windows);
assert!(&n5 == b"//server/share/b");
let n6: Bytes = normalize_raw_path(b"//server/share/../../b", PathFlavor::Windows);
assert!(&n6 == b"//server/share/b");
let n7: Bytes = normalize_raw_path(b"\\\\?\\C:\\Users\\Alice\\repo", PathFlavor::Windows);
assert!(&n7 == b"\\\\?\\C:\\Users\\Alice\\repo");
// collect_ancestors_bytes preserves C:/... prefixes and never emits bare "C:".
let ancs_fwd: Vec<RawAncestor> = collect_ancestors_bytes(b"C:/Users/Alice/repo", PathFlavor::Windows);
assert_eq!(ancs_fwd.len() as u64, 2);
assert!(&ancs_fwd[0].dir == b"C:/Users/Alice");
assert!(&ancs_fwd[0].prefix == b"repo");
assert!(&ancs_fwd[1].dir == b"C:/Users");
assert!(&ancs_fwd[1].prefix == b"Alice/repo");
let ancs_bs: Vec<RawAncestor> = collect_ancestors_bytes(b"C:\\Users\\Alice\\repo", PathFlavor::Windows);
assert_eq!(ancs_bs.len() as u64, 2);
assert!(&ancs_bs[0].dir == b"C:\\Users\\Alice");
assert!(&ancs_bs[1].dir == b"C:\\Users");
assert_eq!(collect_ancestors_bytes(b"C:/repo", PathFlavor::Windows).len() as u64, 0);
assert_eq!(collect_ancestors_bytes(b"C:/", PathFlavor::Windows).len() as u64, 0);
// UNC ancestors stop at \\server\share (or //server/share) and NEVER emit \\server or //server!
let ancs_unc: Vec<RawAncestor> = collect_ancestors_bytes(b"\\\\server\\share\\repo\\sub", PathFlavor::Windows);
assert_eq!(ancs_unc.len() as u64, 2);
assert!(&ancs_unc[0].dir == b"\\\\server\\share\\repo");
assert!(&ancs_unc[1].dir == b"\\\\server\\share");
assert_eq!(collect_ancestors_bytes(b"\\\\server\\share", PathFlavor::Windows).len() as u64, 0);
let ancs_unc_fwd: Vec<RawAncestor> = collect_ancestors_bytes(b"//server/share/repo/sub", PathFlavor::Windows);
assert_eq!(ancs_unc_fwd.len() as u64, 2);
assert!(&ancs_unc_fwd[0].dir == b"//server/share/repo");
assert!(&ancs_unc_fwd[1].dir == b"//server/share");
// Verbatim \\?\C:\... ancestors preserve verbatim prefix and never emit \\?\C: or \\?\.
let ancs_verb: Vec<RawAncestor> = collect_ancestors_bytes(b"\\\\?\\C:\\Users\\Alice\\repo", PathFlavor::Windows);
assert_eq!(ancs_verb.len() as u64, 2);
assert!(&ancs_verb[0].dir == b"\\\\?\\C:\\Users\\Alice");
assert!(&ancs_verb[1].dir == b"\\\\?\\C:\\Users");
// Absolute Windows gitdir worktree pointer resolves cleanly instead of joining onto base.
let gd: Bytes = resolve_rel_dir_bytes(b"D:\\wt", "D:\\repo\\.git\\worktrees\\wt", PathFlavor::Windows);
assert!(&gd == b"D:/repo/.git/worktrees/wt");
assert!(matches!(expand_tilde("~\\.gitignore", "C:/Users/Alice", PathFlavor::Windows), Some(ex) if ex == "C:/Users/Alice/.gitignore"));
assert!(matches!(expand_tilde("~\\.gitignore", "/home/alice", PathFlavor::Posix), None));
// resolve_global_ignore_env falls back HOME -> USERPROFILE while preferring HOME when set.
{
let _layer_96 = rt::sys::SystemFs::provide();

{
let _layer_94 = WalkUserProfileEnv::provide();

assert!(matches!(resolve_global_ignore_env(), Some(p1) if p1 == "C:/Users/Alice/.config/git/ignore"));
}
{
let _layer_95 = WalkHomeBeatsProfileEnv::provide();

assert!(matches!(resolve_global_ignore_env(), Some(p2) if p2 == "/home/alice/.config/git/ignore"));
Ok(())
}
}
});
}

#[test]
fn dirjob_child_in_and_excluded_bytes_in_handle_windows_separators_drive_roots_unc_roots_and_posix_literal_backslashes() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
let posix: PathFlavor = PathFlavor::Posix;
// Windows DirJob.child_in uses '\\', avoids doubling after C:\ or \\server\share\, and skips sep after bare C:.
let r_drv: DirJob = DirJob::root("C:\\", 1, 0, false);
let c_drv: DirJob = DirJob::child_in(win, &r_drv, 1, 0, b"Users", 1, 0, false);
assert!(&c_drv.path_cstr[..c_drv.full_len() as usize] == b"C:\\Users");
let gc_drv: DirJob = DirJob::child_in(win, &c_drv, 2, 0, b"demo", 1, 0, false);
assert!(&gc_drv.path_cstr[..gc_drv.full_len() as usize] == b"C:\\Users\\demo");
assert!(&gc_drv.path_cstr[gc_drv.rel_off as u64 as usize..gc_drv.full_len() as usize] == b"Users\\demo");
// join_path_cstr_in shares the exact PathFlavor separator rule (Posix '/', Windows '\', bare C:, existing sep, empty).
let jp_posix: Bytes = join_path_cstr_in(posix, &new_cstr("/tmp/dir"), b"sub");
assert!(&jp_posix == b"/tmp/dir/sub\0");
let jp_posix_s: Bytes = join_path_cstr_in(posix, &new_cstr("/tmp/dir/"), b"sub");
assert!(&jp_posix_s == b"/tmp/dir/sub\0");
let jp_win: Bytes = join_path_cstr_in(win, &new_cstr("C:\\dir"), b"sub");
assert!(&jp_win == b"C:\\dir\\sub\0");
let jp_win_s: Bytes = join_path_cstr_in(win, &new_cstr("C:\\dir\\"), b"sub");
assert!(&jp_win_s == b"C:\\dir\\sub\0");
let jp_win_f: Bytes = join_path_cstr_in(win, &new_cstr("C:/dir/"), b"sub");
assert!(&jp_win_f == b"C:/dir/sub\0");
let jp_win_bare: Bytes = join_path_cstr_in(win, &new_cstr("C:"), b"sub");
assert!(&jp_win_bare == b"C:sub\0");
let jp_win_empty: Bytes = join_path_cstr_in(win, &new_cstr(""), b"sub");
assert!(&jp_win_empty == b"sub\0");
let r_unc: DirJob = DirJob::root("\\\\server\\share\\", 1, 0, false);
let c_unc: DirJob = DirJob::child_in(win, &r_unc, 1, 0, b"logs", 1, 0, false);
assert!(&c_unc.path_cstr[..c_unc.full_len() as usize] == b"\\\\server\\share\\logs");
let r_rel: DirJob = DirJob::root("C:", 1, 0, false);
let c_rel: DirJob = DirJob::child_in(win, &r_rel, 1, 0, b"work", 1, 0, false);
assert!(&c_rel.path_cstr[..c_rel.full_len() as usize] == b"C:work");
let r_posix: DirJob = DirJob::root("/usr", 1, 0, false);
let c_posix: DirJob = DirJob::child_in(posix, &r_posix, 1, 0, b"bin", 1, 0, false);
assert!(&c_posix.path_cstr[..c_posix.full_len() as usize] == b"/usr/bin");
// excluded_bytes_in normalizes '\\' -> '/' in parent_rel on Windows while keeping literal '\\' on POSIX.
let globs: Vec<Glob> = vec![Glob::parse("sub/nested/*.tmp"), Glob::parse("sub/{a,b}/*.log")];
let mut scratch: Bytes = Bytes::new();
assert!(excluded_bytes_in(win, &globs, b"sub\\nested", b"x.tmp", EntryKind::File, &mut scratch));
assert!(!excluded_bytes_in(win, &globs, b"sub\\other", b"x.tmp", EntryKind::File, &mut scratch));
assert!(excluded_bytes_in(win, &globs, b"sub\\a", b"app.log", EntryKind::File, &mut scratch));
assert!(!excluded_bytes_in(posix, &globs, b"sub\\nested", b"x.tmp", EntryKind::File, &mut scratch));
assert!(excluded_bytes_in(posix, &globs, b"sub/nested", b"x.tmp", EntryKind::File, &mut scratch));
Ok(())
});
}

#[test]
fn nested_gitignore_and_mk_path_prefix_rules_match_backslash_parent_rel_under_windows_while_keeping_posix_literal() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
let posix: PathFlavor = PathFlavor::Posix;
// base_sub_parent_in treats \ and / equivalently on Windows, strictly '/' on POSIX.
assert_eq!(base_sub_parent_in(win, b"src", b"src\\nested", CaseMode::Sensitive), 4);
assert_eq!(base_sub_parent_in(win, b"src\\nested", b"src\\nested\\deep", CaseMode::Sensitive), 11);
assert_eq!(base_sub_parent_in(win, b"src/nested", b"src\\nested", CaseMode::Sensitive), 11);
assert_eq!(base_sub_parent_in(posix, b"src", b"src\\nested", CaseMode::Sensitive), NO_SUB);
assert_eq!(base_sub_parent_in(posix, b"src", b"src/nested", CaseMode::Sensitive), 4);
// Folding compares the base prefix case-insensitively while keeping separators per flavor.
assert_eq!(base_sub_parent_in(win, b"src", b"SRC\\nested", CaseMode::Insensitive), 4);
assert_eq!(base_sub_parent_in(posix, b"Sub", b"sub/nested", CaseMode::Insensitive), 4);
assert_eq!(base_sub_parent_in(posix, b"Sub", b"sub/nested", CaseMode::Sensitive), NO_SUB);
// Nested src/.gitignore (*.rs, !keep.rs, nested/deep/**, sub/*.log) + root MK_PATH_PREFIX (build/out/**).
let mut ig: Ignore = Ignore::empty();
ig.add("", "build/out/**\n");
ig.add("src", "*.rs\n!keep.rs\nnested/deep/**\nsub/*.log\n");
ig.add("src\\mod", "*.tmp\n");
let mut es: EntryScratch = EntryScratch::new();
// Windows: src/.gitignore applies to src\nested\deep.rs, negation !keep.rs revives, MK_PATH_PREFIX matches.
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\nested", b"deep.rs", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\nested", b"keep.rs", EntryKind::File, &mut es, win), Some(false)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\nested\\deep", b"file.txt", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\nested\\deep\\inner", b"file.txt", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"build\\out", b"a.bin", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"build\\out\\x", b"a.bin", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\sub", b"app.log", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\mod\\leaf", b"x.tmp", EntryKind::File, &mut es, win), Some(true)));
// POSIX: literal backslash in parent_rel does NOT act as a directory separator.
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\nested", b"deep.rs", EntryKind::File, &mut es, posix), None));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src\\nested\\deep", b"file.txt", EntryKind::File, &mut es, posix), None));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"build\\out", b"a.bin", EntryKind::File, &mut es, posix), None));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src/nested", b"deep.rs", EntryKind::File, &mut es, posix), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"src/nested/deep", b"file.txt", EntryKind::File, &mut es, posix), Some(true)));
// MK_PATH_CONTAINS (**/seg/**), degenerate **///**, ancestor base, and CI fast opcodes.
let mut igm: Ignore = Ignore::empty();
igm.add("", "**/cache/**\n**/a/b/**\n**///**\n!**/cache/keep\n*~\npre*suf\n*q*\n");
igm.add("sub", "**/deep/**\n");
assert!(matches!(igm.verdict("cache", EntryKind::Dir), None));
assert!(matches!(igm.verdict("cache/f", EntryKind::File), Some(true)));
assert!(matches!(igm.verdict("p/cache/keep", EntryKind::File), Some(false)));
assert!(matches!(igm.verdict("p/xcache/f", EntryKind::File), None));
assert!(matches!(igm.verdict("a//b", EntryKind::File), None));
assert!(matches!(igm.verdict("a///b", EntryKind::File), Some(true)));
assert!(matches!(igm.verdict("sub/deep/f", EntryKind::File), Some(true)));
assert!(matches!(igm.verdict("other/deep/f", EntryKind::File), None));
assert!(matches!(igm.verdict("foo~", EntryKind::File), Some(true)));
assert!(matches!(igm.verdict("pre_1_suf", EntryKind::File), Some(true)));
assert!(matches!(igm.verdict("aqb", EntryKind::File), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&igm, b"p\\a\\b", b"c", EntryKind::File, &mut es, win), Some(true)));
es.reset();
assert!(matches!(ignore_verdict_entry(&igm, b"p\\a\\b", b"c", EntryKind::File, &mut es, posix), None));
let mut ig_anc: Ignore = Ignore::empty();
ig_anc.add_tiered("anc/cache", BaseKind::Ancestor, "**/cache/**\n", Tier::Gitignore);
assert!(matches!(ig_anc.verdict("leaf.txt", EntryKind::File), Some(true)));
let mut igc: Ignore = Ignore::empty();
igc.set_fold(CaseMode::Insensitive);
igc.add("", "Foo*\n*Bar\nPre*Suf\n*Mid*\nBuild/Out/**\n**/Cache/**\nExact/Path.RS\n");
assert!(matches!(igc.verdict("fOo_1", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("xBAR", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("PRE_SUF", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("xMiDy", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("BUILD/OUT/a", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("X/CACHE/Y", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("EXACT/PATH.RS", EntryKind::File), Some(true)));
assert!(matches!(igc.verdict("other/file.txt", EntryKind::File), None));
Ok(())
});
}

#[test]
fn posix_bracket_classes_feed_globs_ignore_rules_and_folded_iglob_alike() {
rt::testing::check(|| {
// Every class covers exactly its C-locale byte set.
assert!(glob_at("[[:alpha:]]*", 0, "abc", 0, CaseMode::Sensitive));
assert!(glob_at("[[:alpha:]]*", 0, "Z9", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:alpha:]]*", 0, "9ab", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:alpha:]]*", 0, "_ab", 0, CaseMode::Sensitive));
assert!(glob_at("[[:upper:]]*", 0, "ABC", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:upper:]]*", 0, "abc", 0, CaseMode::Sensitive));
assert!(glob_at("[[:lower:]]*", 0, "abc", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:lower:]]*", 0, "ABC", 0, CaseMode::Sensitive));
assert!(glob_at("[[:digit:]]*", 0, "7x", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:digit:]]*", 0, "x7", 0, CaseMode::Sensitive));
assert!(glob_at("[[:xdigit:]]*", 0, "f0", 0, CaseMode::Sensitive));
assert!(glob_at("[[:xdigit:]]*", 0, "F9", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:xdigit:]]*", 0, "g0", 0, CaseMode::Sensitive));
assert!(glob_at("[[:alnum:]_]*", 0, "_x", 0, CaseMode::Sensitive));
assert!(glob_at("[[:word:]]*", 0, "_x", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:word:]]*", 0, "-x", 0, CaseMode::Sensitive));
assert!(glob_at("[[:punct:]]*", 0, "-x", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:punct:]]*", 0, "ax", 0, CaseMode::Sensitive));
assert!(glob_at("[[:blank:]]x", 0, "\tx", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:blank:]]x", 0, "\nx", 0, CaseMode::Sensitive));
assert!(glob_at("[[:space:]]x", 0, "\nx", 0, CaseMode::Sensitive));
assert!(glob_at("[[:cntrl:]]x", 0, "\tx", 0, CaseMode::Sensitive));
assert!(glob_at("[[:print:]]x", 0, " x", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:print:]]x", 0, "\tx", 0, CaseMode::Sensitive));
assert!(glob_at("[[:graph:]]x", 0, "!x", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:graph:]]x", 0, " x", 0, CaseMode::Sensitive));
assert!(glob_at("[[:ascii:]]x", 0, "ax", 0, CaseMode::Sensitive));
// `--iglob` widens `[:upper:]`/`[:lower:]` under ASCII fold, exactly like a folded class.
assert!(glob_at("[[:upper:]]*", 0, "abc", 0, CaseMode::Insensitive));
assert!(glob_at("[[:lower:]]*", 0, "ABC", 0, CaseMode::Insensitive));
assert!(!glob_at("[![:upper:]]*", 0, "abc", 0, CaseMode::Insensitive));
// Negation in both spellings, mixed with plain members and ranges.
assert!(glob_at("[![:digit:]]*", 0, "abc", 0, CaseMode::Sensitive));
assert!(!glob_at("[![:digit:]]*", 0, "1bc", 0, CaseMode::Sensitive));
assert!(glob_at("[^[:space:]]*", 0, "abc", 0, CaseMode::Sensitive));
assert!(!glob_at("[^[:space:]]*", 0, " abc", 0, CaseMode::Sensitive));
assert!(glob_at("[a[:digit:]]*", 0, "a9", 0, CaseMode::Sensitive));
assert!(glob_at("[a[:digit:]]*", 0, "9a", 0, CaseMode::Sensitive));
assert!(!glob_at("[a[:digit:]]*", 0, "bb", 0, CaseMode::Sensitive));
assert!(glob_at("[[:alpha:][:digit:]]*", 0, "7z", 0, CaseMode::Sensitive));
// `[[:alpha:]]` closes at its second `]`, so a following literal still matches; a bare `[`
// inside a class stays a literal member. A class never takes a path separator.
assert!(glob_at("[[:alpha:]]x", 0, "ax", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:alpha:]]x", 0, "a]", 0, CaseMode::Sensitive));
assert!(glob_at("[x[a]", 0, "[", 0, CaseMode::Sensitive));
assert!(!glob_at("[[:punct:]]x", 0, "/x", 0, CaseMode::Sensitive));
assert!(glob_at("src/[[:upper:]]*", 0, "src/Main.blood", 0, CaseMode::Sensitive));
assert!(!glob_at("src/[[:upper:]]*", 0, "src/main.blood", 0, CaseMode::Sensitive));
// The same matcher backs `.gitignore` rules and `-g`/`--iglob` globs.
let mut ig: Ignore = Ignore::empty();
ig.add("", "[[:upper:]]*\n!Keep.txt\n");
assert!(ig.ignored("ABC.txt", EntryKind::File));
assert!(ig.ignored("B.txt", EntryKind::File));
assert!(!ig.ignored("abc.txt", EntryKind::File));
assert!(!ig.ignored("1.txt", EntryKind::File));
assert!(!ig.ignored("Keep.txt", EntryKind::File));
let mut ig2: Ignore = Ignore::empty();
ig2.add("", "[![:digit:]]*\n");
assert!(ig2.ignored("abc.txt", EntryKind::File));
assert!(!ig2.ignored("1.txt", EntryKind::File));
let g: Vec<Glob> = vec![Glob::parse("[[:alpha:]]*")];
assert!(allowed(&g, "abc.txt", EntryKind::File));
assert!(!allowed(&g, "1.txt", EntryKind::File));
let g_fold: Vec<Glob> = vec![Glob::parse_case_insensitive("[[:upper:]]*")];
assert!(allowed(&g_fold, "abc.txt", EntryKind::File));
assert!(allowed(&g_fold, "ABC.txt", EntryKind::File));
assert!(!allowed(&g_fold, "1.txt", EntryKind::File));
Ok(())
});
}

#[test]
fn a_directory_named_ignore_gitignore_or_rgignore_is_walked_quietly_as_plain_directories() {
rt::testing::check(|| {
{
let _layer_97 = rt::sys::SystemFs::provide();

let root: Str = fresh("ignoredirs")?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".ignore"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".gitignore"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".rgignore"))?;
rt::sys::fs::write(&rt::path::join(&root, ".ignore/kept.txt"), &bytes("x"))?;
rt::sys::fs::write(&rt::path::join(&root, "ok.txt"), &bytes("x"))?;
let mut opts: Options = one_root(&root);
opts.hidden = true;
let mut w: Walk = Walk::new(opts);
let got: Vec<Str> = collect_walk_files(&mut w);
// The three directories are walked (so their contents appear), never opened as rules.
assert!(got.iter().any(|item__| item__ == ".ignore/kept.txt"));
assert!(got.iter().any(|item__| item__ == "ok.txt"));
assert!(matches!(w.bad, None) && w.errors.is_empty());
rt::sys::fs::remove_tree(&root)?;
Ok(())
}
});
}

/// How many of `rels` begin with `prefix`.
pub fn count_prefix(rels: &Vec<Str>, prefix: &str) -> u64 {
let mut n: u64 = 0;
for r in rels.iter() {
if r.starts_with(prefix) {
n += 1;
}
}
n
}

#[test]
fn granular_ignore_options_drop_exactly_one_source_each_dot_files_global_git_info_exclude() {
rt::testing::check(|| {
{
let _layer_104 = rt::sys::SystemFs::provide();

let root: Str = fresh("granular_ignore")?;
let end_99__ = 'defer_99: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info")) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("git.txt\n")) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &bytes("excluded.txt\n")) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".ignore"), &bytes("dotignore.txt\n")) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".rgignore"), &bytes("rgignore.txt\n")) { Ok(v) => v, Err(e) => break 'defer_99 Err(e.into()) };
// The global ignore file lives outside the root (as a real global ignore does).
let global: Str = rt::text(&[&root, &"-global"]);
let end_100__ = 'defer_100: {
match rt::sys::fs::write(&global, &bytes("global.txt\n")) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
for &n in ["git.txt", "excluded.txt", "dotignore.txt", "rgignore.txt", "global.txt", "keep.txt"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, n), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
}
let mut base: Options = one_root(&root);
base.global_ignore = Some(global.clone());
assert!(same(&files(&base.clone()), &vec![Str::lit("keep.txt")]));
let mut no_dot: Options = base.clone();
no_dot.ignore.no_ignore_dot = true;
assert!(same(&files(&no_dot), &vec![Str::lit("dotignore.txt"), Str::lit("keep.txt"), Str::lit("rgignore.txt")]));
let mut no_excl: Options = base.clone();
no_excl.ignore.no_ignore_exclude = true;
assert!(same(&files(&no_excl), &vec![Str::lit("excluded.txt"), Str::lit("keep.txt")]));
let mut no_global: Options = base.clone();
no_global.ignore.no_ignore_global = true;
assert!(same(&files(&no_global), &vec![Str::lit("global.txt"), Str::lit("keep.txt")]));
// --no-ignore-dot keeps .gitignore in force: git.txt never returns.
let mut no_dot_all: Options = no_dot.clone();
no_dot_all.ignore.no_ignore_exclude = true;
no_dot_all.ignore.no_ignore_global = true;
assert!(same(&files(&no_dot_all), &vec![Str::lit("dotignore.txt"), Str::lit("excluded.txt"), Str::lit("global.txt"), Str::lit("keep.txt"), Str::lit("rgignore.txt")]));
// --require-git restores the default after --no-require-git: `Always` applies a
// .gitignore outside a repository, and `RepoOnly` (passed again) stops applying it.
let loose: Str = match fresh("granular_require_git") { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
let end_102__ = 'defer_102: {
match rt::sys::fs::write(&rt::path::join(&loose, ".gitignore"), &bytes("loose.txt\n")) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&loose, "loose.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&loose, "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_102 Err(e.into()) };
let mut no_git: Options = one_root(&loose);
no_git.gitignore = GitIgnorePolicy::Always;
assert!(same(&files(&no_git), &vec![Str::lit("keep.txt")]));
let require_git: Options = one_root(&loose);
assert!(same(&files(&require_git), &vec![Str::lit("keep.txt"), Str::lit("loose.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&loose);
end_102__
};
{
let _ = match 'try_103: {
match rt::sys::fs::remove(&global) { Ok(v) => v, Err(e) => break 'try_103 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };

}
end_100__
};
let _ = rt::sys::fs::remove_tree(&root);
end_99__
}
});
}

#[test]
fn ignore_file_case_insensitive_folds_every_ignore_rule_while_the_default_stays_case_sensitive() {
rt::testing::check(|| {
{
let _layer_107 = rt::sys::SystemFs::provide();

let root: Str = fresh("fold_ignore")?;
let end_105__ = 'defer_105: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("*.TXT\nSub/*.LOG\n")) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
for &n in ["lower.txt", "upper.TXT", "keep.md", "sub/a.log", "sub/B.LOG"].iter() {
match rt::sys::fs::write(&rt::path::join(&root, n), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_105 Err(e.into()) };
}
// Case-sensitive: `*.TXT` hides exactly `upper.TXT`; the anchored `Sub/*.LOG` matches no
// directory named `sub`.
assert!(same(&files(&one_root(&root)), &vec![Str::lit("keep.md"), Str::lit("lower.txt"), Str::lit("sub/B.LOG"), Str::lit("sub/a.log")]));
let mut folded: Options = one_root(&root);
folded.ignore.ignore_file_case_insensitive = true;
assert!(same(&files(&folded), &vec![Str::lit("keep.md")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_105__
}
});
}

#[test]
fn ignore_file_case_insensitive_never_rewrites_entry_paths_case_survives_a_folded_rule_scan() {
rt::testing::check(|| {
{
let _layer_109 = rt::sys::SystemFs::provide();

let root: Str = fresh("fold_rel_case")?;
let end_108__ = 'defer_108: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git")) { Ok(v) => v, Err(e) => break 'defer_108 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "Sub")) { Ok(v) => v, Err(e) => break 'defer_108 Err(e.into()) };
// A multi-segment rule forces the walk to materialize the joined relative path; it does
// not match, so the emitted path must still be the caller's exact bytes.
match rt::sys::fs::write(&rt::path::join(&root, ".gitignore"), &bytes("other/foo.txt\n")) { Ok(v) => v, Err(e) => break 'defer_108 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "Sub/Keep.MD"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_108 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "Sub/other.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_108 Err(e.into()) };
let mut folded: Options = one_root(&root);
folded.ignore.ignore_file_case_insensitive = true;
// `files` records `Entry.rel`, so the exact-case list is the scratch-leak pin: a folded
// scratch would emit "sub/keep.md" here.
assert!(same(&files(&folded), &vec![Str::lit("Sub/Keep.MD"), Str::lit("Sub/other.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_108__
}
});
}

#[test]
fn ignore_file_case_insensitive_keeps_bracket_classes_intact_upper_and_a_match_either_case() {
rt::testing::check(|| {
let mut upper: Ignore = Ignore::empty();
upper.set_fold(CaseMode::Insensitive);
upper.add("", "[[:upper:]]*\n");
assert!(upper.ignored("ABC.txt", EntryKind::File));
assert!(upper.ignored("abc.txt", EntryKind::File));
assert!(!upper.ignored("1.txt", EntryKind::File));
// A cross-case range written as `A-_` stays a range over A.._ (not the inverted `a-_`),
// and fold lets it take lowercase letters too, exactly like rg's case-insensitive globset.
let mut range: Ignore = Ignore::empty();
range.set_fold(CaseMode::Insensitive);
range.add("", "[A-_]*\n");
assert!(range.ignored("ABC.txt", EntryKind::File));
assert!(range.ignored("abc.txt", EntryKind::File));
assert!(range.ignored("_note.md", EntryKind::File));
assert!(!range.ignored("1.txt", EntryKind::File));
// Without fold both keep their case-sensitive reading.
let mut plain: Ignore = Ignore::empty();
plain.add("", "[[:upper:]]*\n[A-_]*\n");
assert!(plain.ignored("ABC.txt", EntryKind::File));
assert!(!plain.ignored("abc.txt", EntryKind::File));
Ok(())
});
}

#[test]
fn ignore_file_case_insensitive_leaf_prefixes_and_folded_bases_match_the_linear_oracle() {
rt::testing::check(|| {
// 1. A leaf rule written with a leading `**/` must strip that prefix before the folded
//    single-segment matcher runs, exactly like `verdict_linear`'s `glob_at_plain`.
let star_paths: Vec<Str> = vec![Str::lit("foo.txt"), Str::lit("FOO.txt"), Str::lit("x/y/Foo.md"), Str::lit("deep/a/b/FOO"), Str::lit("bar.txt"), Str::lit("abc"), Str::lit("ABC"), Str::lit("sub/Abc"), Str::lit("1.txt"), Str::lit("a.log"), Str::lit("A.LOG"), Str::lit("d/b/zzLog"), Str::lit("a.txt"), Str::lit("x.tar.gz"), Str::lit("X.TAR.GZ"), Str::lit("d/e/y.Tar.Gz"), Str::lit("plain.gz")];
// Each pattern on its own, so a negative control cannot be swallowed by another rule.
let mut p_foo: Ignore = Ignore::empty();
p_foo.set_fold(CaseMode::Insensitive);
p_foo.add("", "**/FOO*\n");
assert!(p_foo.ignored("foo.txt", EntryKind::File) && p_foo.ignored("x/y/Foo.md", EntryKind::File));
assert!(p_foo.ignored("deep/a/b/FOO", EntryKind::File));
assert!(!p_foo.ignored("bar.txt", EntryKind::File));
let mut p_upper: Ignore = Ignore::empty();
p_upper.set_fold(CaseMode::Insensitive);
p_upper.add("", "**/[[:upper:]]*\n");
assert!(p_upper.ignored("abc.txt", EntryKind::File) && p_upper.ignored("sub/ABC", EntryKind::File));
assert!(!p_upper.ignored("1.txt", EntryKind::File));
let mut p_log: Ignore = Ignore::empty();
p_log.set_fold(CaseMode::Insensitive);
p_log.add("", "**/*LOG\n");
assert!(p_log.ignored("a.log", EntryKind::File) && p_log.ignored("d/b/zzLog", EntryKind::File));
assert!(!p_log.ignored("a.txt", EntryKind::File));
let mut p_tar: Ignore = Ignore::empty();
p_tar.set_fold(CaseMode::Insensitive);
p_tar.add("", "**/*.tar.gz\n");
assert!(p_tar.ignored("x.tar.gz", EntryKind::File) && p_tar.ignored("d/e/y.Tar.Gz", EntryKind::File));
assert!(!p_tar.ignored("plain.gz", EntryKind::File));
// And all four together: differential parity over the combined stack and its buckets.
let mut star: Ignore = Ignore::empty();
star.set_fold(CaseMode::Insensitive);
star.add("", "**/FOO*\n**/[[:upper:]]*\n**/*LOG\n**/*.tar.gz\n");
let _ = check_parity(&star, &star_paths);
assert!(star.ignored("x/y/Foo.md", EntryKind::File) && star.ignored("a.log", EntryKind::File) && star.ignored("x.tar.gz", EntryKind::File));
assert!(!star.ignored("1.txt", EntryKind::File));
// 2. A folded base matches a differently-cased walked directory, both on the full-path
//    verdict and through the split `(parent_rel, name)` entry scan the walk uses.
let mut base_ig: Ignore = Ignore::empty();
base_ig.set_fold(CaseMode::Insensitive);
base_ig.add("Sub", "*.txt\n");
let base_paths: Vec<Str> = vec![Str::lit("sub/a.txt"), Str::lit("Sub/A.TXT"), Str::lit("sub/deep/b.txt"), Str::lit("sub/a.md"), Str::lit("other/c.txt")];
let _ = check_parity(&base_ig, &base_paths);
assert!(base_ig.ignored("sub/a.txt", EntryKind::File));
assert!(base_ig.ignored("Sub/A.TXT", EntryKind::File));
assert!(!base_ig.ignored("sub/a.md", EntryKind::File));
assert!(!base_ig.ignored("other/c.txt", EntryKind::File));
let mut es: EntryScratch = EntryScratch::new();
assert!(matches!(ignore_verdict_entry(&base_ig, b"sub", b"a.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
assert!(matches!(ignore_verdict_entry(&base_ig, b"sub/deep", b"b.txt", EntryKind::File, &mut es, rt::path::host_flavor()), Some(true)));
assert!(matches!(ignore_verdict_entry(&base_ig, b"sub", b"a.md", EntryKind::File, &mut es, rt::path::host_flavor()), None));
// Default stays case-sensitive on both axes.
let mut plain: Ignore = Ignore::empty();
plain.add("Sub", "*.txt\n");
plain.add("", "**/FOO*\n");
let plain_paths: Vec<Str> = vec![Str::lit("sub/a.txt"), Str::lit("Sub/a.txt"), Str::lit("foo.txt"), Str::lit("FOO.txt")];
let _ = check_parity(&plain, &plain_paths);
assert!(!plain.ignored("sub/a.txt", EntryKind::File));
assert!(plain.ignored("Sub/a.txt", EntryKind::File));
assert!(!plain.ignored("foo.txt", EntryKind::File));
assert!(plain.ignored("FOO.txt", EntryKind::File));
Ok(())
});
}

#[test]
fn ignore_file_case_insensitive_folds_git_info_exclude_and_the_global_gitignore_through_walk() {
rt::testing::check(|| {
{
let _layer_112 = rt::sys::SystemFs::provide();

let root: Str = fresh("fold_exclude")?;
let end_110__ = 'defer_110: {
let global: Str = match fresh("fold_global_ignore") { Ok(v) => v, Err(e) => break 'defer_110 Err(e.into()) };
let end_111__ = 'defer_111: {
match rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info")) { Ok(v) => v, Err(e) => break 'defer_111 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &bytes("BUILD.LOG\n")) { Ok(v) => v, Err(e) => break 'defer_111 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&global, "ignore"), &bytes("GLOBAL.TMP\n")) { Ok(v) => v, Err(e) => break 'defer_111 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "build.log"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_111 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "global.tmp"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_111 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_111 Err(e.into()) };
let mut plain: Options = one_root(&root);
plain.global_ignore = Some(rt::path::join(&global, "ignore"));
assert!(same(&files(&plain), &vec![Str::lit("build.log"), Str::lit("global.tmp"), Str::lit("keep.txt")]));
// `Walk`'s root stack and the shared global stack are both folded before any rule lands.
let mut folded: Options = one_root(&root);
folded.global_ignore = Some(rt::path::join(&global, "ignore"));
folded.ignore.ignore_file_case_insensitive = true;
assert!(same(&files(&folded), &vec![Str::lit("keep.txt")]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&global);
end_111__
};
let _ = rt::sys::fs::remove_tree(&root);
end_110__
}
});
}

#[test]
fn an_explicit_non_regular_root_operand_is_yielded_matching_rg_files_dev_null() {
rt::testing::check(|| {
{
let _layer_114 = rt::sys::SystemFs::provide();

let present: bool = rt::sys::fs::exists("/dev/null")?;
if !present {
return Ok(());
}
// Walk yields the operand once, relative path empty, and never as a directory.
let mut w: Walk = Walk::new(one_root("/dev/null"));
let mut seen: u64 = 0;
loop {
match w.next() {
Some(e) => {
seen += 1;
assert!(!matches!(e.kind, FileKind::Dir) && e.rel.len() == 0 && e.name.eq_bytes(b"null"));
},
None => break,
}
}
assert_eq!(seen, 1);
Ok(())
}
});
}

#[test]
fn darwin_s_bulk_listing_names_every_entry_from_the_kernel_record_and_keeps_s_ifmt_whole() {
rt::testing::check(|| {
{
let _layer_117 = rt::sys::SystemFs::provide();

let root: Str = fresh("bulk-meta")?;
let end_115__ = 'defer_115: {
match rt::sys::fs::write(&rt::path::join(&root, "a.bin"), &bytes("12345")) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "sub/inner.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let cfg: RawListConfig = RawListConfig { sort_entries: true, want_meta: true, scan_ignore_dots: true, files_and_dirs_only: false, drop_hidden: false, drop_hidden_dirs: false, nul_terminate: false, filter_files: false, follow: false };
let mut names: Bytes = Bytes::new();
let mut items: Vec<RawDirItem> = Vec::new();
let mut dent: Bytes = vec![0; RAW_BULK_CHUNK as usize];
let _ = match list_dir_raw(dir, cfg, |_leaf| true, &mut dent, &mut names, &mut items) { Ok(v) => v, Err(e) => break 'defer_115 Err(e.into()) };
let mut saw_file: bool = false;
let mut saw_dir: bool = false;
for i in 0..items.len() as u64 {
let it: RawDirItem = items[i as usize];
let leaf = &names[it.off as u64 as usize..(it.off as u64 + it.len as u64) as usize];
if leaf == b"a.bin" {
saw_file = true;
assert!(matches!(it.kind, FileKind::File));
if cfg!(target_os = "macos") {
// The record itself answers size, mtime and mode: no entry is left empty.
assert!(it.meta.present && it.meta.size == 5 && it.meta.mtime_ns != 0);
assert_eq!((it.meta.mode & 0xF000), 0x8000);
}
} else if leaf == b"sub" {
saw_dir = true;
assert!(matches!(it.kind, FileKind::Dir));
if cfg!(target_os = "macos") {
assert!(it.meta.present && (it.meta.mode & 0xF000) == 0x4000);
}
}
}
assert!(saw_file && saw_dir);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_115__
}
});
}

#[test]
fn walk_digbank_reuses_a_freed_slot_and_a_zero_ref_publish_parks_nothing() {
rt::testing::check(|| {
let mut bank: DigBank = DigBank::new();
let root: DirIgnore = DirIgnore::root(false);
let a: u64 = DigBank::publish(&mut bank, root.clone_state(), 1);
assert_eq!(DigBank::live_slots(&bank), 1);
let got: DirIgnore = DigBank::take(&mut bank, a);
assert!(DigBank::live_slots(&bank) == 0 && !got.has_rules());
let b: u64 = DigBank::publish(&mut bank, root.clone_state(), 1);
// The freed slot is reused with a fresh generation, so `a` cannot read `b`'s rules.
assert!(b != a && !DigBank::snapshot(&bank, a).has_rules());
DigBank::release(&mut bank, b);
assert_eq!(DigBank::live_slots(&bank), 0);
let shared: u64 = DigBank::publish(&mut bank, DirIgnore::root(true), 2);
assert!(DigBank::take(&mut bank, shared).in_repo && DigBank::live_slots(&bank) == 1);
assert!(DigBank::take(&mut bank, shared).in_repo && DigBank::live_slots(&bank) == 0 && !DigBank::take(&mut bank, shared).in_repo);
// init_refs == 0 drops the rules and answers 0 instead of parking a slot nobody releases.
let mx: Mutex<DigBank> = rt::Mutex::new(DigBank::new());
let none: u64 = publish_dig(&mx, root.clone_state(), 0);
assert_eq!(none, 0);
let empty: DigBank = rt::Mutex::<DigBank>::into_inner(mx);
assert_eq!(DigBank::live_slots(&empty), 0);
Ok(())
});
}

pub(crate) fn build_hidden_tag_memfs() -> MemFs {
match 'try_118: {
let mut fs: MemFs = rt::MemFs::new();
match rt::MemFs::make_dir_all(&mut fs, "/repo/.git") { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
match rt::MemFs::make_dir_all(&mut fs, "/repo/hdir") { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/.gitignore", &bytes("*.log\n")) { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/plain.txt", &bytes("x")) { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/secret.txt", &bytes("x")) { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/ign_secret.log", &bytes("x")) { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
match rt::MemFs::write(&mut fs, "/repo/hdir/inside.txt", &bytes("x")) { Ok(v) => v, Err(e) => break 'try_118 Err(e) };
Ok(fs)
} { Ok(v) => v, Err(IoError { .. }) => rt::MemFs::new(), }
}

/// Pure in-memory `std.sys.Fs` layer tagging `secret.txt`, `hdir`, `ign_secret.log`, and
/// `.gitignore` as OS-hidden (`DirEntry.hidden = true`) for cross-platform `Walk` unit tests.
pub struct HiddenTagFs {
tree: MemFs,
}
impl HiddenTagFs {
pub fn provide() -> rt::service::Provided {
let tree = build_hidden_tag_memfs();
let layer = std::sync::Arc::new(Self { tree });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for HiddenTagFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
let mut b: Bytes = Bytes::new();
rt::MemFs::read_into(&self.tree, path, &mut b)?;
Ok(b)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::MemFs::read_into(&self.tree, path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::MemFs::read_text(&self.tree, path)
}
fn write(&self, path: &str, _data: &Vec<u8>) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
let raw: Vec<DirEntry> = rt::MemFs::list(&self.tree, dir)?;
let mut out: Vec<DirEntry> = Vec::with_capacity(raw.len());
for e in raw.iter() {
let tag_hidden: bool = e.hidden || e.name == "secret.txt" || e.name == "hdir" || e.name == "ign_secret.log" || e.name == ".gitignore";
out.push(DirEntry { name: e.name.clone(), kind: e.kind, hidden: tag_hidden });
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &DirEntry, b: &DirEntry| -> Result<_, std::convert::Infallible> { Ok(a.name.cmp(&b.name)) }));
Ok(out)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::MemFs::stat(&self.tree, path)
}
fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn remove(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn rename(&self, from: &str, _to: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, from))
}
fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::MemFs::read_link(&self.tree, path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::MemFs::resolve(&self.tree, path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::MemFs::exists(&self.tree, path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn open(&self, path: &str, _how: OpenHow) -> Result<Fd, IoError> {
Err(rt::sys::io(IoKind::Invalid, path))
}
fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn write_all(&self, _fd: Fd, _data: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn sync(&self, _fd: Fd, _how: SyncMode) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn lock(&self, _fd: Fd, _how: FlockMode) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn size(&self, _fd: Fd) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn write_at(&self, _fd: Fd, _at: u64, _data: &[u8]) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
(0, 0)
}
fn copy_file_with(&self, _from: &str, to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Denied, to))
}
fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
None
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
let _ = rt::os::into_raw(fd);
Ok(())
}
fn open_mode_os(&self, path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
Err(rt::sys::io(IoKind::Invalid, &path.display_safe()))
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::MemFs::read_into(&self.tree, &rt::sys::os_path_vkey(path)?, into)
}
fn write_os(&self, path: &OsPath, _data: &Vec<u8>) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::MemFs::stat(&self.tree, &rt::sys::os_path_vkey(path)?)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::MemFs::stat(&self.tree, &rt::MemFs::resolve(&self.tree, &rt::sys::os_path_vkey(path)?)?)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::MemFs::exists(&self.tree, &rt::sys::os_path_vkey(path)?)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn rename_os(&self, from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &from.display_safe()))
}
fn link_os(&self, _from: &OsPath, to: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &to.display_safe()))
}
fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &dir.display_safe()))
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
let mut b: Bytes = Bytes::new();
rt::MemFs::read_into(&self.tree, &rt::sys::os_path_vkey(path)?, &mut b)?;
Ok(rt::ReadMap::from_bytes(b))
}
fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
}

#[test]
fn walk_honors_direntry_hidden_hides_by_default_shows_with_hidden_true_while_respecting_gitignore_keeps_explicit_root() {
rt::testing::check(|| {
{
let _layer_120 = HiddenTagFs::provide();

assert!(same(&files(&one_root("/repo")), &vec![Str::lit("plain.txt")]));
let mut no_ig: Options = one_root("/repo");
no_ig.no_ignore = true;
assert!(same(&files(&no_ig), &vec![Str::lit("plain.txt")]));
let mut with_h: Options = one_root("/repo");
with_h.hidden = true;
assert!(same(&files(&with_h), &vec![Str::lit(".gitignore"), Str::lit("hdir/inside.txt"), Str::lit("plain.txt"), Str::lit("secret.txt")]));
let mut with_hi: Options = one_root("/repo");
with_hi.hidden = true;
with_hi.no_ignore = true;
assert!(same(&files(&with_hi), &vec![Str::lit(".gitignore"), Str::lit("hdir/inside.txt"), Str::lit("ign_secret.log"), Str::lit("plain.txt"), Str::lit("secret.txt")]));
// Explicit root named `hdir` at depth 0 is still walked.
assert!(same(&files(&one_root("/repo/hdir")), &vec![Str::lit("inside.txt")]));
Ok(())
}
});
}

#[test]
fn unicode_lower_ascii_str_folds_only_ascii_and_a_folded_stack_indexes_utf_8_rule_keys() {
rt::testing::check(|| {
// Slice-run copy keeps multi-byte scalars whole; only A..Z folds.
assert_eq!(&*lower_ascii_str("CAFÉ/Ünïcode/A-Bc.TXT"), "cafÉ/Ünïcode/a-bc.txt");
assert_eq!(&*lower_ascii_str("日本語/🔥/café"), "日本語/🔥/café");
assert_eq!(&*lower_ascii_str("MiXeD"), "mixed");
assert_eq!(&*lower_ascii_str(""), "");
// A case-insensitive stack (--ignore-file-case-insensitive) folds the key on insert and on
// lookup, so a multi-byte UTF-8 rule loads instead of tripping push_byte's `b < 128`.
let mut ig: Ignore = Ignore::empty();
ig.set_fold(CaseMode::Insensitive);
let rules: Vec<u8> = bytes("日本語/café.TXT\n!keep🔥.TXT\n");
ig.add_bytes_tiered("", BaseKind::UnderRoot, &rules, Tier::Gitignore);
assert!(ig.has_any_rules());
let hit: Vec<u8> = bytes("日本語/café.txt");
assert!(matches!(ig.verdict_bytes(&hit, EntryKind::File), Some(true)));
let kept: Vec<u8> = bytes("keep🔥.txt");
assert!(matches!(ig.verdict_bytes(&kept, EntryKind::File), Some(false)));
let other: Vec<u8> = bytes("plain.txt");
assert!(matches!(ig.verdict_bytes(&other, EntryKind::File), None));
Ok(())
});
}

#[test]
fn ignore_files_skip_fifos_dev_zero_symlinks_and_oversized_files_without_hanging_or_oom_while_still_following_valid_symlink() {
rt::testing::check(|| {
{
let _layer_123 = rt::sys::SystemFs::provide();
let _layer_124 = rt::sys::SystemEnv::provide();
let _layer_125 = rt::sys::SystemProcess::provide();

let td: TempDir = rt::TempDir::with_prefix("walk-ignore-hostile")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
// 1. FIFO named .gitignore / .ignore / .rgignore must never hang Walk.next or Walk.next_raw.
let fifo_dir: Str = rt::path::join(&root, "fifo_case");
rt::sys::fs::make_dir_all(&fifo_dir.clone())?;
rt::sys::write_text(&rt::path::join(&fifo_dir, "keep.c"), "int a;\n")?;
for &name in [".gitignore", ".ignore", ".rgignore", ".fdignore"].iter() {
let mut cmd = rt::sys::command("mkfifo");
rt::sys::arg(&mut cmd, &rt::path::join(&fifo_dir, name));
let _ = rt::sys::process::run(&cmd)?;
}
let mut wo_fifo: Options = one_root(&fifo_dir.clone());
wo_fifo.gitignore = GitIgnorePolicy::Always;
assert!(same(&files(&wo_fifo), &vec![Str::lit("keep.c")]));
let mut rw_fifo: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&fifo_dir.clone()))], gitignore: GitIgnorePolicy::Always, tool: ToolIgnore::Rgignore, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_fifo), &vec![Str::lit("keep.c")]));
assert!(matches!(read_ignore_file_fs(&rt::path::join(&fifo_dir, ".gitignore")), IgnoreRead::Skipped));
assert!(matches!(read_ignore_path_bytes(rt::path::join(&fifo_dir, ".gitignore").as_bytes())?, None));
// 2. Symlink to /dev/zero as .gitignore must never OOM or trap Walk.next or Walk.next_raw.
let zero_dir: Str = rt::path::join(&root, "zero_case");
rt::sys::fs::make_dir_all(&zero_dir.clone())?;
rt::sys::write_text(&rt::path::join(&zero_dir, "keep.c"), "int b;\n")?;
let mut ln_zero = rt::sys::command("ln");
rt::sys::arg(&mut ln_zero, "-s");
rt::sys::arg(&mut ln_zero, "/dev/zero");
rt::sys::arg(&mut ln_zero, &rt::path::join(&zero_dir, ".gitignore"));
let _ = rt::sys::process::run(&ln_zero)?;
let mut wo_zero: Options = one_root(&zero_dir.clone());
wo_zero.gitignore = GitIgnorePolicy::Always;
assert!(same(&files(&wo_zero), &vec![Str::lit("keep.c")]));
let mut rw_zero: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&zero_dir.clone()))], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_zero), &vec![Str::lit("keep.c")]));
assert!(matches!(read_ignore_file_fs(&rt::path::join(&zero_dir, ".gitignore")), IgnoreRead::Skipped));
assert!(matches!(read_ignore_path_bytes(rt::path::join(&zero_dir, ".gitignore").as_bytes())?, None));
// 3. Oversized sparse regular .gitignore (> MAX_IGNORE_FILE_BYTES) is skipped cleanly.
let big_dir: Str = rt::path::join(&root, "big_case");
rt::sys::fs::make_dir_all(&big_dir.clone())?;
rt::sys::write_text(&rt::path::join(&big_dir, "keep.c"), "int c;\n")?;
let big_ig: Str = rt::path::join(&big_dir, ".gitignore");
{
let bfd: Fd = rt::sys::fs::open(&big_ig.clone(), OpenHow::Truncate)?;
let end_122__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_122: {
rt::Flow::Value({
match rt::sys::fs::truncate(bfd, MAX_IGNORE_FILE_BYTES + 4096) { Ok(v) => v, Err(e) => break 'defer_122 rt::Flow::Return(Err(e.into())) };
})
};
let _ = rt::sys::fs::close(bfd);
match end_122__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
assert!(matches!(read_ignore_file_fs(&big_ig.clone()), IgnoreRead::Skipped));
assert!(matches!(read_ignore_path_bytes(big_ig.as_bytes())?, None));
let mut wo_big: Options = one_root(&big_dir);
wo_big.gitignore = GitIgnorePolicy::Always;
assert!(same(&files(&wo_big), &vec![Str::lit("keep.c")]));
// 4. Symlink to a valid regular .gitignore still loads and applies its rules.
let sym_dir: Str = rt::path::join(&root, "sym_case");
rt::sys::fs::make_dir_all(&sym_dir.clone())?;
let shared_ig: Str = rt::path::join(&root, "shared.gitignore");
rt::sys::write_text(&shared_ig.clone(), "*.log\n")?;
rt::sys::write_text(&rt::path::join(&sym_dir, "keep.c"), "int d;\n")?;
rt::sys::write_text(&rt::path::join(&sym_dir, "drop.log"), "skip\n")?;
let mut ln_ok = rt::sys::command("ln");
rt::sys::arg(&mut ln_ok, "-s");
rt::sys::arg(&mut ln_ok, &shared_ig);
rt::sys::arg(&mut ln_ok, &rt::path::join(&sym_dir, ".gitignore"));
let _ = rt::sys::process::run(&ln_ok)?;
let mut wo_sym: Options = one_root(&sym_dir.clone());
wo_sym.gitignore = GitIgnorePolicy::Always;
assert!(same(&files(&wo_sym), &vec![Str::lit("keep.c")]));
let mut rw_sym: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&sym_dir))], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_sym), &vec![Str::lit("keep.c")]));
Ok(())
}
});
}

#[test]
fn later_utf_8_rules_outrank_earlier_raw_non_utf_8_rules_in_the_same_tier() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
let mut rules: Bytes = Bytes::new();
rt::push_bytes(&mut rules, "a".as_bytes());
rt::push_byte(&mut rules, 0xe9);
rt::push_bytes(&mut rules, ".txt\n".as_bytes());
rt::push_bytes(&mut rules, "caf".as_bytes());
rt::push_byte(&mut rules, 0xe9);
rt::push_bytes(&mut rules, ".txt\n".as_bytes());
rt::push_bytes(&mut rules, "!*.txt\n".as_bytes());
ig.add_bytes_tiered("", BaseKind::UnderRoot, &rules, Tier::Gitignore);
let mut cafe: Bytes = Bytes::new();
rt::push_bytes(&mut cafe, "caf".as_bytes());
rt::push_byte(&mut cafe, 0xe9);
rt::push_bytes(&mut cafe, ".txt".as_bytes());
assert!(matches!(ig.verdict_bytes(&cafe, EntryKind::File), Some(false)));
let mut sc: EntryScratch = EntryScratch::new();
assert!(matches!(ignore_verdict_entry(&ig, b"", &cafe, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(false)));
// A later raw rule overrides the UTF-8 negation again, a subsequent child UTF-8 rule overrides
// that raw rule, and rewind restores the prior verdict and sequence state.
let mark: (u64, u64) = ig.mark();
let mut later_raw: Bytes = Bytes::new();
rt::push_bytes(&mut later_raw, "caf".as_bytes());
rt::push_byte(&mut later_raw, 0xe9);
rt::push_bytes(&mut later_raw, ".txt\n".as_bytes());
ig.add_bytes_tiered("", BaseKind::UnderRoot, &later_raw, Tier::Gitignore);
assert!(matches!(ig.verdict_bytes(&cafe, EntryKind::File), Some(true)));
ig.add_tiered("sub", BaseKind::UnderRoot, "!*\n", Tier::Gitignore);
let mut sub_cafe: Bytes = Bytes::new();
rt::push_bytes(&mut sub_cafe, "sub/caf".as_bytes());
rt::push_byte(&mut sub_cafe, 0xe9);
rt::push_bytes(&mut sub_cafe, ".txt".as_bytes());
assert!(matches!(ig.verdict_bytes(&sub_cafe, EntryKind::File), Some(false)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"sub", &cafe, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(false)));
ig.rewind(mark);
assert!(matches!(ig.verdict_bytes(&cafe, EntryKind::File), Some(false)));
Ok(())
});
}

pub(crate) fn collect_raw_files(w: &mut Walk) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
while let Some(e) = w.next_raw() {
if matches!(e.kind, FileKind::File) {
out.push(lossy_path_bytes(e.rel.view_of()));
}
}
out
}

#[test]
fn walkcfg_defaults_tool_to_rgignore_and_walk_honors_options_tool_without_sync_tool() {
rt::testing::check(|| {
let default_cfg = WalkCfg { hidden: false, no_ignore: false, max_depth: None, enter_git: false, tool: ToolIgnore::Rgignore };
assert!(matches!(default_cfg.tool, ToolIgnore::Rgignore));
{
let _layer_127 = rt::sys::SystemFs::provide();
let _layer_128 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("walk-tool-cfg")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = rt::TempDir::path(td);
rt::sys::write_text(&rt::path::join(&root, ".gitignore"), "*.log\n")?;
rt::sys::write_text(&rt::path::join(&root, "a.log"), "x")?;
rt::sys::write_text(&rt::path::join(&root, ".hidden.log"), "x")?;
rt::sys::write_text(&rt::path::join(&root, "keep.txt"), "x")?;
let rg_opts = Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&root))], gitignore: GitIgnorePolicy::Always, excludes: vec![Glob::parse("!*.log")], sorted: true, hidden: false, no_ignore: false, max_depth: None, enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false };
let mut rw_rg = Walk::new(rg_opts);
assert!(same(&collect_raw_files(&mut rw_rg), &vec![Str::lit(".hidden.log"), Str::lit("a.log"), Str::lit("keep.txt")]));
let fd_opts = Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&root))], gitignore: GitIgnorePolicy::Always, excludes: vec![Glob::parse("!*.log")], tool: ToolIgnore::FdIgnore, sorted: true, hidden: false, no_ignore: false, max_depth: None, enter_git: false, global_ignore: None, ignore: IgnoreOptions::default(), one_file_system: false };
let mut rw_fd = Walk::new(fd_opts);
assert!(same(&collect_raw_files(&mut rw_fd), &vec![Str::lit("keep.txt")]));
let mut rw_mut = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&root))], gitignore: GitIgnorePolicy::Always, excludes: vec![Glob::parse("!*.log")], sorted: true, hidden: false, no_ignore: false, max_depth: None, enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
rw_mut.opts.tool = ToolIgnore::FdIgnore;
assert!(same(&collect_raw_files(&mut rw_mut), &vec![Str::lit("keep.txt")]));
Ok(())
}
});
}

#[test]
fn core_entry_verdict_skips_empty_global_ignore_and_applies_raw_non_utf_8_rules() {
rt::testing::check(|| {
let mut local_ig: Ignore = Ignore::empty();
let mut global_ig: Ignore = Ignore::empty();
let mut cafe: Bytes = Bytes::new();
rt::push_bytes(&mut cafe, "caf".as_bytes());
rt::push_byte(&mut cafe, 0xe9);
rt::push_bytes(&mut cafe, ".tmp".as_bytes());
let mut sc: EntryScratch = EntryScratch::new();
assert!(!global_ig.has_any_rules());
assert!(matches!(core_entry_verdict(&local_ig, &global_ig, true, b"", &cafe, EntryKind::File, &mut sc), None));
sc.reset();
let mut raw: Bytes = Bytes::new();
rt::push_bytes(&mut raw, "caf".as_bytes());
rt::push_byte(&mut raw, 0xe9);
rt::push_bytes(&mut raw, ".tmp\n".as_bytes());
global_ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &raw, Tier::Global);
assert!(global_ig.rules.is_empty() && global_ig.has_any_rules());
assert!(matches!(core_entry_verdict(&local_ig, &global_ig, false, b"", &cafe, EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(core_entry_verdict(&local_ig, &global_ig, true, b"", &cafe, EntryKind::File, &mut sc), Some(true)));
sc.reset();
assert!(matches!(core_entry_verdict(&local_ig, &global_ig, true, b"", b"other.tmp", EntryKind::File, &mut sc), None));
local_ig.add_tiered("", BaseKind::UnderRoot, "!*.tmp\n", Tier::Gitignore);
sc.reset();
assert!(matches!(core_entry_verdict(&local_ig, &global_ig, true, b"", &cafe, EntryKind::File, &mut sc), Some(false)));
Ok(())
});
}

pub(crate) fn raw_byte_name(prefix: &str, b: u8, suffix: &str) -> Bytes {
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, prefix.as_bytes());
rt::push_byte(&mut out, b);
rt::push_bytes(&mut out, suffix.as_bytes());
out
}

pub(crate) fn dig_with_git_rule(pat: &str) -> DirIgnore {
let mut ig: Ignore = Ignore::empty();
ig.add_tiered("", BaseKind::UnderRoot, pat, Tier::Gitignore);
DirIgnore { in_repo: true, hide_root_git: false, ig_slot: vec![ig] }
}

pub(crate) fn close_active_opt(act_opt: Option<ActiveDirJob>) -> Option<DirJob> {
match act_opt {
Some(act) => {
let ActiveDirJob { job, parent_dir } = act;
if let Some(d) = parent_dir {
rt::DirFd::close_quiet(d);
}
Some(job)
},
None => None,
}
}

#[test]
fn enter_repo_masks_raw_only_and_trailing_non_utf_8_outer_git_rules_across_nested_repos_and_rewind() {
rt::testing::check(|| {
let mut sc: EntryScratch = EntryScratch::new();
let cafe: Bytes = raw_byte_name("caf", 0xe9, ".tmp");
let sub_cafe: Bytes = raw_byte_name("sub/caf", 0xe9, ".tmp");
let inner_leaf: Bytes = raw_byte_name("in", 0xe9, ".tmp");
let sub_inner: Bytes = raw_byte_name("sub/in", 0xe9, ".tmp");
// (a) Raw-only outer .gitignore (0 UTF-8 rules, 1 raw rule).
let mut ig_only: Ignore = Ignore::empty();
let outer_raw_only: Bytes = raw_byte_name("caf", 0xe9, ".tmp\n");
ig_only.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &outer_raw_only, Tier::Gitignore);
assert!(ig_only.rules.is_empty() && ig_only.raw_rules.len() == 1);
assert!(matches!(ig_only.verdict_bytes(&cafe, EntryKind::File), Some(true)));
assert!(matches!(ignore_verdict_entry(&ig_only, b"sub", &cafe, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
let m_only: (u64, u64) = ig_only.mark();
let prev_only: u64 = ig_only.enter_repo();
assert!(prev_only == 0 && ig_only.peek_repo() == 1);
assert!(matches!(ig_only.verdict_bytes(&sub_cafe, EntryKind::File), None));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig_only, b"sub", &cafe, EntryKind::File, &mut sc, rt::path::host_flavor()), None));
let inner_raw: Bytes = raw_byte_name("in", 0xe9, ".tmp\n");
ig_only.add_bytes_tiered_raw(b"sub", BaseKind::UnderRoot, &inner_raw, Tier::Gitignore);
assert!(matches!(ig_only.verdict_bytes(&sub_inner, EntryKind::File), Some(true)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig_only, b"sub", &inner_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
assert!(matches!(ig_only.verdict_bytes(&sub_cafe, EntryKind::File), None));
ig_only.rewind(m_only);
ig_only.restore_repo(prev_only);
assert!(ig_only.peek_repo() == 0 && ig_only.raw_rules.len() == 1);
assert!(matches!(ig_only.verdict_bytes(&cafe, EntryKind::File), Some(true)));
assert!(matches!(ig_only.verdict_bytes(&sub_inner, EntryKind::File), None));
// (b) UTF-8 rule + trailing raw rule, nested-inside-nested repos, and non-git tiers.
let mut ig: Ignore = Ignore::empty();
let trail: Bytes = raw_byte_name("trail", 0xe9, ".tmp");
let mid_trail: Bytes = raw_byte_name("mid/trail", 0xe9, ".tmp");
let mid_leaf: Bytes = raw_byte_name("mid", 0xe9, ".tmp");
let mid_path: Bytes = raw_byte_name("mid/mid", 0xe9, ".tmp");
let deep_mid_path: Bytes = raw_byte_name("mid/deep/mid", 0xe9, ".tmp");
let deep_path: Bytes = raw_byte_name("mid/deep/deep", 0xe9, ".tmp");
let excl_leaf: Bytes = raw_byte_name("excl", 0xe9, ".tmp");
let glob_leaf: Bytes = raw_byte_name("glob", 0xe9, ".tmp");
let dot_leaf: Bytes = raw_byte_name("dot", 0xe9, ".tmp");
let rg_leaf: Bytes = raw_byte_name("rg", 0xe9, ".tmp");
let fd_leaf: Bytes = raw_byte_name("fd", 0xe9, ".tmp");
let mut outer_mix: Bytes = Bytes::new();
rt::push_bytes(&mut outer_mix, "*.outer\ntrail".as_bytes());
rt::push_byte(&mut outer_mix, 0xe9);
rt::push_bytes(&mut outer_mix, ".tmp\n".as_bytes());
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &outer_mix, Tier::Gitignore);
let excl_raw: Bytes = raw_byte_name("excl", 0xe9, ".tmp\n");
let glob_raw: Bytes = raw_byte_name("glob", 0xe9, ".tmp\n");
let dot_raw: Bytes = raw_byte_name("dot", 0xe9, ".tmp\n");
let rg_raw: Bytes = raw_byte_name("rg", 0xe9, ".tmp\n");
let fd_raw: Bytes = raw_byte_name("fd", 0xe9, ".tmp\n");
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &excl_raw, Tier::Exclude);
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &glob_raw, Tier::Global);
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &dot_raw, Tier::Ignore);
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &rg_raw, Tier::Rgignore);
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &fd_raw, Tier::FdIgnore);
// skip_git masks Gitignore and Exclude raw rules even at git_floor == 0, keeping non-git tiers.
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"", &trail, EntryKind::File, true, &mut sc, rt::path::host_flavor()), None));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"", &excl_leaf, EntryKind::File, true, &mut sc, rt::path::host_flavor()), None));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"", &dot_leaf, EntryKind::File, true, &mut sc, rt::path::host_flavor()), Some((3, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"", &glob_leaf, EntryKind::File, true, &mut sc, rt::path::host_flavor()), Some((0, true))));
let m_outer: (u64, u64) = ig.mark();
let prev_mid: u64 = ig.enter_repo();
assert!(prev_mid == 0 && ig.peek_repo() == 7);
assert!(matches!(ig.verdict_bytes(b"mid/a.outer", EntryKind::File), None));
assert!(matches!(ig.verdict_bytes(&mid_trail, EntryKind::File), None));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"mid", &excl_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), None));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"mid", &glob_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"mid", &dot_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"mid", &rg_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"mid", &fd_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
let mut mid_mix: Bytes = Bytes::new();
rt::push_bytes(&mut mid_mix, "*.mid\nmid".as_bytes());
rt::push_byte(&mut mid_mix, 0xe9);
rt::push_bytes(&mut mid_mix, ".tmp\n".as_bytes());
ig.add_bytes_tiered_raw(b"mid", BaseKind::UnderRoot, &mid_mix, Tier::Gitignore);
assert!(matches!(ig.verdict_bytes(b"mid/a.mid", EntryKind::File), Some(true)));
assert!(matches!(ig.verdict_bytes(&mid_path, EntryKind::File), Some(true)));
let m_mid: (u64, u64) = ig.mark();
let prev_deep: u64 = ig.enter_repo();
assert!(prev_deep == 7 && ig.peek_repo() == 9);
assert!(matches!(ig.verdict_bytes(b"mid/deep/a.mid", EntryKind::File), None));
assert!(matches!(ig.verdict_bytes(&deep_mid_path, EntryKind::File), None));
let deep_raw: Bytes = raw_byte_name("deep", 0xe9, ".tmp\n");
ig.add_bytes_tiered_raw(b"mid/deep", BaseKind::UnderRoot, &deep_raw, Tier::Gitignore);
assert!(matches!(ig.verdict_bytes(&deep_path, EntryKind::File), Some(true)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"mid/deep", &mid_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), None));
// Rewind + restore back to mid: mid rules return, outer git rules remain masked.
ig.rewind(m_mid);
ig.restore_repo(prev_deep);
assert_eq!(ig.peek_repo(), 7);
assert!(matches!(ig.verdict_bytes(&deep_path, EntryKind::File), None));
assert!(matches!(ig.verdict_bytes(b"mid/a.mid", EntryKind::File), Some(true)));
assert!(matches!(ig.verdict_bytes(&mid_path, EntryKind::File), Some(true)));
assert!(matches!(ig.verdict_bytes(b"mid/a.outer", EntryKind::File), None));
assert!(matches!(ig.verdict_bytes(&mid_trail, EntryKind::File), None));
// Rewind + restore back to outer: both outer UTF-8 and trailing raw rules apply again.
ig.rewind(m_outer);
ig.restore_repo(prev_mid);
assert_eq!(ig.peek_repo(), 0);
assert!(matches!(ig.verdict_bytes(b"a.outer", EntryKind::File), Some(true)));
assert!(matches!(ig.verdict_bytes(&trail, EntryKind::File), Some(true)));
sc.reset();
assert!(matches!(ignore_verdict_entry(&ig, b"", &excl_leaf, EntryKind::File, &mut sc, rt::path::host_flavor()), Some(true)));
// Rewinding past an active floor clamps git_floor to the remaining combined count.
let _ = ig.enter_repo();
ig.rewind((0, 0));
assert!(ig.peek_repo() == 0 && ig.rules.is_empty() && ig.raw_rules.is_empty());
ig.restore_repo(99);
assert_eq!(ig.peek_repo(), 0);
Ok(())
});
}

#[test]
fn extend_dir_ignore_with_tool_options_reports_change_and_isolates_raw_only_outer_git_rules_across_rollback() {
rt::testing::check(|| {
{
let _layer_130 = rt::sys::SystemFs::provide();
let _layer_131 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("walk-raw-floor-dig")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let dir_a: Str = rt::path::join(&root, "a");
let dir_sub: Str = rt::path::join(&dir_a, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&dir_sub, ".git"))?;
let mut raw_gi: Vec<u8> = "caf".as_bytes().to_vec();
raw_gi.push(0xe9);
for &b in ".tmp\n".as_bytes().to_vec().iter() {
raw_gi.push(b);
}
rt::sys::fs::write(&rt::path::join(&dir_a, ".gitignore"), &raw_gi)?;
let fd_a: DirFd = rt::DirFd::open_dir(&dir_a)?;
let mut fd_a_scope = Scoped::new(fd_a, rt::DirFd::close_quiet);
let fd_a = &mut *fd_a_scope;
let fd_sub: DirFd = rt::DirFd::open_dir(&dir_sub)?;
let mut fd_sub_scope = Scoped::new(fd_sub, rt::DirFd::close_quiet);
let fd_sub = &mut *fd_sub_scope;
let root_ig: RootIgnore = RootIgnore::empty();
let mut dig: DirIgnore = DirIgnore::root(true);
let mut errs: Vec<Str> = Vec::new();
let dots_a: DirMeta = DirMeta { local_git: None, has_gitignore: true, has_ignore: false, has_rgignore: false, has_fdignore: false };
assert!(extend_dir_ignore_with_tool_options(&mut dig, fd_a, dir_a.as_bytes(), b"a", dots_a, GitIgnorePolicy::RepoOnly, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut errs));
let cafe: Bytes = raw_byte_name("caf", 0xe9, ".tmp");
let mut sc: EntryScratch = EntryScratch::new();
assert!(matches!(root_ig.entry_verdict(&dig, b"a", &cafe, EntryKind::File, &mut sc), Some(true)));
// Nested repo has only `.git/` (no `.gitignore`); `extend_dir_ignore_with_tool_options` must
// still report `true` because `git_floor` advanced past the raw-only outer rule.
let cp: DirIgnoreMark = dig.checkpoint();
let dots_sub: DirMeta = DirMeta { local_git: Some(FileKind::Dir), has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
assert!(extend_dir_ignore_with_tool_options(&mut dig, fd_sub, dir_sub.as_bytes(), b"a/sub", dots_sub, GitIgnorePolicy::RepoOnly, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut errs));
sc.reset();
assert!(matches!(root_ig.entry_verdict(&dig, b"a/sub", &cafe, EntryKind::File, &mut sc), None));
dig.rollback(cp);
sc.reset();
assert!(matches!(root_ig.entry_verdict(&dig, b"a", &cafe, EntryKind::File, &mut sc), Some(true)));
Ok(())
}
});
}

#[test]
fn std_tasks_run_workers_handles_zero_one_concurrent_ordering_past_max_workers_indexing_and_error_cancellation() {
rt::testing::check(|| {
let calls = rt::Atomic::<u64>::new(0);
let empty: Vec<u64> = rt::tasks::run_workers::<u64>(0, |wi| {
let _ = calls.fetch_add(1, rt::sync::Ordering::AcqRel);
wi
});
assert!(empty.is_empty() && calls.load(rt::sync::Ordering::Acquire) == 0);
let one: Vec<u64> = rt::tasks::run_workers::<u64>(1, |wi| {
let _ = calls.fetch_add(1, rt::sync::Ordering::AcqRel);
wi + 7
});
let total_calls: u64 = rt::Atomic::<u64>::into_inner(calls);
assert!(total_calls == 1 && one.len() == 1 && one[0] == 7);
// Concurrent barrier across 4 workers and exact index-preserving output order.
let entered = rt::Atomic::<u64>::new(0);
let go = rt::WaitFlag::new();
let outs: Vec<u64> = rt::tasks::run_workers::<u64>(4, |wi| {
let n: u64 = entered.fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
if n == 4 {
go.notify_all();
}
let _ = go.wait_timeout(2_000_000_000);
wi * 10 + 3
});
let got_entered: u64 = rt::Atomic::<u64>::into_inner(entered);
rt::WaitFlag::close(go);
assert!(got_entered == 4 && outs.len() == 4);
assert!(outs[0] == 3 && outs[1] == 13 && outs[2] == 23 && outs[3] == 33);
// Failure result propagation + cooperative sibling cancellation via WaitFlag/Atomic.
let cancelled = rt::Atomic::<bool>::new(false);
let fail_flag = rt::WaitFlag::new();
let results: Vec<Result<u64, u64>> = rt::tasks::run_workers::<Result<u64, u64>>(4, |wi| if wi == 2 {
cancelled.store(true, rt::sync::Ordering::Release);
fail_flag.notify_all();
Err(402)
} else if wi == 3 {
if !cancelled.load(rt::sync::Ordering::Acquire) {
let _ = fail_flag.wait_timeout(2_000_000_000);
}
if cancelled.load(rt::sync::Ordering::Acquire) {
Err(999)
} else {
Ok(3)
}
} else {
Ok(wi + 100)
});
let was_cancelled: bool = rt::Atomic::<bool>::into_inner(cancelled);
rt::WaitFlag::close(fail_flag);
assert!(was_cancelled && results.len() == 4);
assert!(matches!(results[0], Ok(100)));
assert!(matches!(results[1], Ok(101)));
assert!(matches!(results[2], Err(402)));
assert!(matches!(results[3], Err(999)));
// Requests past MAX_WORKERS run every index in order without dropping work.
let want: u64 = MAX_WORKERS + 5;
let wide: Vec<u64> = rt::tasks::run_workers::<u64>(want, |wi| wi * 2 + 1);
assert_eq!(wide.len() as u64, want);
for i in 0u64..want {
assert_eq!(wide[i as usize], i * 2 + 1);
}
Ok(())
});
}

pub(crate) fn take_active_dir_info(act_opt: Option<ActiveDirJob>) -> Option<(DirJob, bool)> {
match act_opt {
Some(act) => {
let ActiveDirJob { job, parent_dir } = act;
let had_dir: bool = match parent_dir {
Some(d) => {
rt::DirFd::close_quiet(d);
true
},
None => false,
};
Some((job, had_dir))
},
None => None,
}
}

#[test]
fn stealworker_handles_pin_budget_detach_on_donation_broadcast_and_finish_failed_dir() {
rt::testing::check(|| {
{
let _layer_135 = rt::sys::SystemFs::provide();
let _layer_136 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("walk-steal-unit")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let rjob: DirJob = DirJob::root(&root, 1, 0, false);
// 1. Pin budget = 1 pins first multi-child dir and falls back to inline parent_dir when full.
let fd_a: DirFd = rt::DirFd::open_dir(&root)?;
let mut seeds1: Vec<DirJob> = vec![DirJob::root(&root, 1, 0, false)];
let sh1 = StealShared::new(&mut seeds1, 10, 1, 0);
let mut w1: StealWorker = StealWorker::new(1);
let waited1 = rt::Atomic::<u64>::new(0);
let j0_opt: Option<DirJob> = close_active_opt(w1.next_job(&sh1, None, || {
let _ = waited1.fetch_add(1, rt::sync::Ordering::AcqRel);
}));
assert!(matches!(j0_opt, Some(_)) && waited1.load(rt::sync::Ordering::Acquire) == 1);
let base_tk: u32 = StealShared::alloc_tickets(&sh1, 3);
assert_eq!(base_tk, 10);
let mut kids_a: Vec<DirJob> = vec![DirJob::child(&rjob, 10, 0, b"a0", 1, 0, false), DirJob::child(&rjob, 11, 1, b"a1", 1, 0, false), DirJob::child(&rjob, 12, 2, b"a2", 1, 0, false)];
let (stop_a, next_a) = w1.dispatch_children(&sh1, 2, fd_a, &mut kids_a);
assert!(!stop_a && w1.pins.pinned_count() == 1 && sh1.1.load(rt::sync::Ordering::Acquire) == 3);
let mut info_a: Option<(DirJob, bool)> = take_active_dir_info(next_a);
assert!(matches!(info_a, Some(_)));
if let Some((self_a, had_dir_a)) = &mut info_a {
assert!(!*had_dir_a && matches!(self_a.parent_pin, Some(_)));
detach_job_pin(self_a, &w1.pins);
assert!(matches!(self_a.parent_pin, None) && w1.pins.pinned_count() == 1);
}
// Second dispatch while budget (1) is full keeps parent_dir inline without pinning.
let saw_inline: bool = match rt::DirFd::open_dir(&root) {
Ok(fd_b) => {
let mut kids_b: Vec<DirJob> = vec![DirJob::child(&rjob, 20, 0, b"b0", 1, 0, false), DirJob::child(&rjob, 21, 1, b"b1", 1, 0, false)];
let (stop_b, next_b) = w1.dispatch_children(&sh1, 2, fd_b, &mut kids_b);
let info_b: Option<(DirJob, bool)> = take_active_dir_info(next_b);
if !stop_b && w1.pins.pinned_count() == 1 {
match info_b {
Some((jb, had_dir_b)) => had_dir_b && matches!(jb.parent_pin, None),
None => false,
}
} else {
false
}
},
Err(_) => false,
};
assert!(saw_inline);
// Single-child dispatch forwards parent_dir inline without changing outstanding count.
let before_one: u64 = sh1.1.load(rt::sync::Ordering::Acquire);
let saw_one: bool = match rt::DirFd::open_dir(&root) {
Ok(fd_one) => {
let mut kids_one: Vec<DirJob> = vec![DirJob::child(&rjob, 22, 0, b"only", 1, 0, false)];
let (stop_one, next_one) = w1.dispatch_children(&sh1, 2, fd_one, &mut kids_one);
let info_one: Option<(DirJob, bool)> = take_active_dir_info(next_one);
!stop_one && sh1.1.load(rt::sync::Ordering::Acquire) == before_one && matches!(info_one, Some((_, true)))
},
Err(_) => false,
};
assert!(saw_one);
// Closing worker drains local_stack and detaches all pins.
let left1: Vec<DirJob> = w1.close(None);
assert_eq!(left1.len() as u64, 3);
for i in 0u64..left1.len() as u64 {
assert!(matches!(left1[i as usize].parent_pin, None));
}
let _ = rt::Atomic::<u64>::into_inner(waited1);
let (ftk1, rem1) = StealShared::finish(sh1);
assert!(ftk1 == 13 && rem1.is_empty());
// 2. Depth-0 eager broadcast & pinned shallow-half donation detaches pins before send.
let fd_top: DirFd = rt::DirFd::open_dir(&root)?;
let mut seeds2: Vec<DirJob> = vec![DirJob::root(&root, 1, 0, false)];
let sh2 = StealShared::new(&mut seeds2, 1, 4, 0);
let mut w2: StealWorker = StealWorker::new(1);
let _ = close_active_opt(w2.next_job(&sh2, None, || {}));
let mut kids_top: Vec<DirJob> = vec![DirJob::child(&rjob, 1, 0, b"t0", 1, 0, false), DirJob::child(&rjob, 2, 1, b"t1", 1, 0, false), DirJob::child(&rjob, 3, 2, b"t2", 1, 0, false)];
let (stop_top, next_top) = w2.dispatch_children(&sh2, 0, fd_top, &mut kids_top);
assert!(!stop_top && sh2.0.len() == 2);
let _ = close_active_opt(next_top);
// Dispatch 3 pinned children at depth 2 with no idle sibling, then signal idle and donate half.
let kept_d: Option<ActiveDirJob> = match rt::DirFd::open_dir(&root) {
Ok(fd_deep) => {
let mut kids_deep: Vec<DirJob> = vec![DirJob::child(&rjob, 4, 0, b"d0", 1, 0, false), DirJob::child(&rjob, 5, 1, b"d1", 1, 0, false), DirJob::child(&rjob, 6, 2, b"d2", 1, 0, false)];
let (_stop_d, next_d) = w2.dispatch_children(&sh2, 2, fd_deep, &mut kids_deep);
assert_eq!(w2.pins.pinned_count(), 1);
let _ = sh2.2.fetch_add(1, rt::sync::Ordering::AcqRel);
let kept: Option<ActiveDirJob> = w2.next_job(&sh2, next_d, || {});
let _ = sh2.2.fetch_sub(1, rt::sync::Ordering::AcqRel);
kept
},
Err(_) => None,
};
// 2 local jobs -> give (2 + 1) / 2 = 1 to channel (total 3 in channel), keep 1 local + 1 active.
let left2: Vec<DirJob> = w2.close(kept_d);
let (_ftk2, rem2) = StealShared::finish(sh2);
assert!(left2.len() == 2 && rem2.len() == 3);
for i in 0u64..rem2.len() as u64 {
assert!(matches!(rem2[i as usize].parent_pin, None));
}
// 3. finish_failed_dir and empty dispatch_children close sh.0 only when outstanding hits 0.
let fd_leaf1: DirFd = rt::DirFd::open_dir(&root)?;
let mut seeds3: Vec<DirJob> = vec![DirJob::root(&root, 1, 0, false), DirJob::root(&root, 1, 0, false), DirJob::root(&root, 1, 0, false)];
let sh3 = StealShared::new(&mut seeds3, 1, 2, 0);
let mut w3: StealWorker = StealWorker::new(0);
assert!(!StealWorker::finish_failed_dir(&sh3));
assert!(!sh3.0.is_closed() && sh3.1.load(rt::sync::Ordering::Acquire) == 2);
let mut empty_k1: Vec<DirJob> = Vec::new();
let (done1, act1) = w3.dispatch_children(&sh3, 1, fd_leaf1, &mut empty_k1);
let act1_none: bool = matches!(close_active_opt(act1), None);
assert!(!done1 && act1_none && !sh3.0.is_closed());
assert!(StealWorker::finish_failed_dir(&sh3));
assert!(sh3.0.is_closed() && sh3.1.load(rt::sync::Ordering::Acquire) == 0);
let _ = w3.close(None);
let _ = StealShared::finish(sh3);
Ok(())
}
});
}

#[test]
fn stealworker_deadline_drains_active_and_local_pinned_jobs_and_closes_shared_channel() {
rt::testing::check(|| {
{
let _layer_138 = rt::sys::SystemFs::provide();
let _layer_139 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("walk-steal-deadline")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let rjob: DirJob = DirJob::root(&root, 1, 0, false);
// Past monotonic deadline (`1u64`): triggers immediately when `next_job` is called.
let fd: DirFd = rt::DirFd::open_dir(&root)?;
let mut seeds: Vec<DirJob> = vec![DirJob::root(&root, 1, 0, false), DirJob::root(&root, 1, 0, false)];
let sh = StealShared::new(&mut seeds, 1, 2, 1);
let mut w: StealWorker = StealWorker::new(1);
// Pin 3 children (1 active + 2 local) while 2 seeds remain in sh.0 (outstanding = 4).
let mut kids: Vec<DirJob> = vec![DirJob::child(&rjob, 1, 0, b"k0", 1, 0, false), DirJob::child(&rjob, 2, 1, b"k1", 1, 0, false), DirJob::child(&rjob, 3, 2, b"k2", 1, 0, false)];
let (_stop, active) = w.dispatch_children(&sh, 2, fd, &mut kids);
assert!(w.pins.pinned_count() == 1 && sh.1.load(rt::sync::Ordering::Acquire) == 4);
let waited = rt::Atomic::<u64>::new(0);
let got: Option<ActiveDirJob> = w.next_job(&sh, active, || {
let _ = waited.fetch_add(1, rt::sync::Ordering::AcqRel);
});
assert!(matches!(close_active_opt(got), None));
assert_eq!(rt::Atomic::<u64>::into_inner(waited), 0);
assert_eq!(w.pins.pinned_count(), 0);
assert!(sh.0.is_closed());
assert_eq!(sh.1.load(rt::sync::Ordering::Acquire), 1);
// Dispatching onto an already-closed channel sends siblings straight to leftover.
let saw_late: bool = match rt::DirFd::open_dir(&root) {
Ok(fd_late) => {
let mut kids_late: Vec<DirJob> = vec![DirJob::child(&rjob, 4, 0, b"l0", 1, 0, false), DirJob::child(&rjob, 5, 1, b"l1", 1, 0, false)];
let (_stop_l, active_l) = w.dispatch_children(&sh, 0, fd_late, &mut kids_late);
matches!(close_active_opt(active_l), Some(_))
},
Err(_) => false,
};
assert!(saw_late);
let leftover: Vec<DirJob> = w.close(None);
let (_ftk, chan_rem) = StealShared::finish(sh);
assert!(leftover.len() == 4 && chan_rem.len() == 2);
for i in 0u64..leftover.len() as u64 {
assert!(matches!(leftover[i as usize].parent_pin, None));
}
Ok(())
}
});
}

pub(crate) fn run_steal_test_worker(root: &str, sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig), mask: &Atomic<u64>, visits: &Atomic<u64>, waits: &Atomic<u64>) -> u64 {
let mut w: StealWorker = StealWorker::new(2);
let mut cur: Option<ActiveDirJob> = None;
let mut local_n: u64 = 0;
loop {
match w.next_job(sh, cur, || {
let _ = waits.fetch_add(1, rt::sync::Ordering::AcqRel);
}) {
Some(act) => {
let ActiveDirJob { mut job, parent_dir } = act;
if let Some(pd) = parent_dir {
rt::DirFd::close_quiet(pd);
}
detach_job_pin(&mut job, &w.pins);
let bit: u64 = 1u64 << job.ticket as u64;
let _ = mask.fetch_or(bit, rt::sync::Ordering::AcqRel);
let _ = visits.fetch_add(1, rt::sync::Ordering::AcqRel);
local_n += 1;
let opened: Option<DirFd> = rt::DirFd::open_dir(root).ok();
match opened {
Some(d) => {
let mut kids: Vec<DirJob> = Vec::new();
if job.ticket == 0 {
let bt: u32 = StealShared::alloc_tickets(sh, 6);
for k in 0u32..6 {
kids.push(DirJob::child(&job, bt + k, k, b"sub", 1, 0, false));
}
}
let (done, next_a) = w.dispatch_children(sh, job.depth, d, &mut kids);
cur = next_a;
if done {
break;
}
},
None => {
cur = None;
if StealWorker::finish_failed_dir(sh) {
break;
}
},
}
},
None => {
cur = None;
break;
},
}
}
let _ = w.close(cur);
local_n
}

#[test]
fn stealworker_concurrent_two_worker_steal_visits_every_ticket_once() {
rt::testing::check(|| {
{
let _layer_143 = rt::sys::SystemFs::provide();
let _layer_144 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("walk-steal-par")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let mut seeds: Vec<DirJob> = vec![DirJob::root(&root, 1, 0, false)];
let sh = StealShared::new(&mut seeds, 1, 2, 0);
let mask = rt::Atomic::<u64>::new(0);
let visits = rt::Atomic::<u64>::new(0);
let waits = rt::Atomic::<u64>::new(0);
let counts: (u64, u64) = rt::tasks::scope(|scope_142__| {
let t1 = {
let mask = &mask;
let root = &root;
let sh = &sh;
let visits = &visits;
let waits = &waits;
scope_142__.fork(move || -> Result<_, std::convert::Infallible> { Ok(run_steal_test_worker(root, sh, mask, visits, waits)) })
};
let c0: u64 = run_steal_test_worker(&root, &sh, &mask, &visits, &waits);
let c1: u64 = match t1.join() {
Ok(v) => v,
Err(_) => 0,
};
(c0, c1)
});
let got_mask: u64 = rt::Atomic::<u64>::into_inner(mask);
let got_visits: u64 = rt::Atomic::<u64>::into_inner(visits);
let got_waits: u64 = rt::Atomic::<u64>::into_inner(waits);
let (ftk, rem) = StealShared::finish(sh);
assert!(got_mask == 0x7f && got_visits == 7 && counts.0 + counts.1 == 7);
assert!(got_waits >= 2 && ftk == 7 && rem.is_empty());
Ok(())
}
});
}

#[test]
fn digbank_enforces_stale_handle_isolation_malformed_handles_ref_lifecycle_and_concurrency() {
rt::testing::check(|| {
let root_ig: RootIgnore = RootIgnore::empty();
let mut sc: EntryScratch = EntryScratch::new();
let mut bank: DigBank = DigBank::new();
// Malformed handles (zero, a slot never handed out, an out-of-range slot) are safe no-ops.
assert!(!bank.snapshot(0).has_rules());
assert!(!bank.snapshot(1u64 << 32u64).has_rules());
assert!(!bank.snapshot((1u64 << 32u64) | 99).has_rules());
bank.release(0);
bank.release(1u64 << 32u64);
bank.release((1u64 << 32u64) | 99);
assert_eq!(bank.live_slots(), 0);
// Slot reuse with distinct rules: stale handle sees neither the recycled rules nor decrements them.
let id_a: u64 = bank.publish(dig_with_git_rule("*.a\n"), 2);
assert_eq!(bank.live_slots(), 1);
let snap_a: DirIgnore = bank.take(id_a);
assert!(matches!(root_ig.entry_verdict(&snap_a, b"", b"x.a", EntryKind::File, &mut sc), Some(true)));
assert_eq!(bank.live_slots(), 1);
bank.release(id_a);
bank.release(id_a); // double-release ignored
assert_eq!(bank.live_slots(), 0);
let id_b: u64 = bank.publish(dig_with_git_rule("*.b\n"), 1);
assert!(id_b != id_a && id_b & 0xffff_ffff == id_a & 0xffff_ffff);
assert!(!bank.snapshot(id_a).has_rules());
bank_dec_one(&mut bank, id_a); // stale handle must not free `id_b`
assert_eq!(bank.live_slots(), 1);
let snap_b: DirIgnore = bank.snapshot(id_b);
sc.reset();
assert!(matches!(root_ig.entry_verdict(&snap_b, b"", b"x.b", EntryKind::File, &mut sc), Some(true)));
sc.reset();
assert!(matches!(root_ig.entry_verdict(&snap_b, b"", b"x.a", EntryKind::File, &mut sc), None));
bank.release(id_b);
assert_eq!(bank.live_slots(), 0);
// Mutex helpers: retain_dig, publish_and_release_dig (nonzero & zero refs), stale retain no-op.
let mx: Mutex<DigBank> = rt::Mutex::new(DigBank::new());
let h1: u64 = publish_dig(&mx, dig_with_git_rule("*.one\n"), 2);
retain_dig(&mx, h1, 2);
let r1: DirIgnore = resolve_dig(&mx, h1);
assert!(r1.has_rules());
release_dig(&mx, h1);
release_dig(&mx, h1);
let h2: u64 = publish_and_release_dig(&mx, dig_with_git_rule("*.two\n"), 1, h1);
assert!(h2 != h1);
retain_dig(&mx, h1, 10); // stale retain ignored
assert_eq!(publish_and_release_dig(&mx, dig_with_git_rule("*.drop\n"), 0, h2), 0);
assert!(!resolve_dig(&mx, h2).has_rules());
// Concurrent retain/resolve/publish_and_release/release leaves zero leaked slots.
{
let shared_id: u64 = publish_dig(&mx, dig_with_git_rule("*.shared\n"), 4);
let ok_counts: Vec<u64> = rt::tasks::run_workers::<u64>(4, |_wi| {
let mut lsc: EntryScratch = EntryScratch::new();
let mut hits: u64 = 0;
let sd: DirIgnore = resolve_dig(&mx, shared_id);
if matches!(root_ig.entry_verdict(&sd, b"", b"a.shared", EntryKind::File, &mut lsc), Some(true)) {
hits += 1;
}
for _iter in 0u64..32 {
let p: u64 = publish_dig(&mx, dig_with_git_rule("*.tmp\n"), 1);
retain_dig(&mx, p, 1);
let p2: u64 = publish_and_release_dig(&mx, dig_with_git_rule("*.tmp2\n"), 1, p);
let d1: DirIgnore = resolve_dig(&mx, p);
let d2: DirIgnore = resolve_dig(&mx, p2);
lsc.reset();
let m1: bool = matches!(root_ig.entry_verdict(&d1, b"", b"z.tmp", EntryKind::File, &mut lsc), Some(true));
lsc.reset();
let m2: bool = matches!(root_ig.entry_verdict(&d2, b"", b"z.tmp2", EntryKind::File, &mut lsc), Some(true));
if m1 && m2 {
hits += 1;
}
}
hits
});
for i in 0u64..4 {
assert_eq!(ok_counts[i as usize], 33);
}
}
let final_bank: DigBank = rt::Mutex::<DigBank>::into_inner(mx);
assert_eq!(final_bank.live_slots(), 0);
Ok(())
});
}

pub(crate) fn write_always_anc_fixture(root: &str) -> Result<(), IoError> {
let parent: Str = rt::path::join(root, "parent");
let sub: Str = rt::path::join(&parent, "sub");
rt::sys::fs::make_dir_all(&sub)?;
rt::sys::write_text(&rt::path::join(root, ".gitignore"), "*.outer\n*.log\n")?;
rt::sys::write_text(&rt::path::join(&parent, ".gitignore"), "*.tmp\n!keep.log\n")?;
rt::sys::write_text(&rt::path::join(&sub, "x.tmp"), "x")?;
rt::sys::write_text(&rt::path::join(&sub, "keep.log"), "x")?;
rt::sys::write_text(&rt::path::join(&sub, "drop.outer"), "x")?;
rt::sys::write_text(&rt::path::join(&sub, "ok.txt"), "x")?;
let outer: Str = rt::path::join(root, "outer");
let repo_dir: Str = rt::path::join(&outer, "repo");
let repo_sub: Str = rt::path::join(&repo_dir, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&outer, ".git/info"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&repo_dir, ".git/info"))?;
rt::sys::fs::make_dir_all(&repo_sub)?;
rt::sys::write_text(&rt::path::join(&outer, ".git/info/exclude"), "*.ex\n")?;
rt::sys::write_text(&rt::path::join(&outer, ".gitignore"), "*.gi_ex\n")?;
rt::sys::write_text(&rt::path::join(&repo_dir, ".git/info/exclude"), "*.iex\n!keep.ex\n!keep.gi_ex\n")?;
rt::sys::write_text(&rt::path::join(&repo_dir, ".gitignore"), "!keep.outer\n")?;
for &f in ["top.outer", "top.ex", "top.ok"].iter() {
rt::sys::write_text(&rt::path::join(&repo_dir, f), "x")?;
}
for &f in ["sub.outer", "keep.outer", "sub.ex", "keep.ex", "keep.gi_ex", "sub.iex", "ok.txt"].iter() {
rt::sys::write_text(&rt::path::join(&repo_sub, f), "x")?;
}
Ok(())
}

pub(crate) fn root_ignore_job_tags(jobs: &Vec<RootIgnoreJob>) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
for job in jobs.iter() {
match job {
RootIgnoreJob::File { path, base, bkind, tier } => {
if matches!(*bkind, BaseKind::Ancestor) && matches!(*tier, Tier::Gitignore) {
let p: Str = lossy_path_bytes(path);
let b: Str = lossy_path_bytes(base);
out.push(rt::text(&[&p, &"|", &b]));
} else {
out.push(Str::lit("other-file"));
}
},
RootIgnoreJob::GitExclude { dir, base, .. } => {
let d: Str = lossy_path_bytes(dir);
let b: Str = lossy_path_bytes(base);
out.push(rt::text(&[&"excl:", &d, &"|", &b]));
},
}
}
out
}

#[test]
fn walking_a_subdir_under_always_loads_ancestor_gitignores_without_a_git_repo() {
rt::testing::check(|| {
let all_files: Vec<Str> = vec![Str::lit("drop.outer"), Str::lit("keep.log"), Str::lit("ok.txt"), Str::lit("x.tmp")];
let kept_files: Vec<Str> = vec![Str::lit("keep.log"), Str::lit("ok.txt")];
// Pure planner coverage: independent of host filesystem and TMPDIR.
let empty_ancs: Vec<RawAncestor> = Vec::new();
let no_gits: Vec<(u64, FileKind)> = Vec::new();
let (root_repo, root_jobs) = plan_root_ignores(b"/", &empty_ancs, None, &no_gits, GitIgnorePolicy::Always, ToolIgnore::Rgignore, IgnoreOptions::default());
assert!(root_repo && root_jobs.is_empty());
let git_only: IgnoreOptions = IgnoreOptions { no_ignore_dot: true, no_ignore_exclude: true, no_ignore_global: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false, report_non_utf8: false };
let no_dot: IgnoreOptions = IgnoreOptions { no_ignore_dot: true, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false, report_non_utf8: false };
let sub_ancs: Vec<RawAncestor> = collect_ancestors_bytes(b"/outer/parent/sub", PathFlavor::Posix);
assert_eq!(sub_ancs.len() as u64, 2);
for &pol in [GitIgnorePolicy::Always, GitIgnorePolicy::ForceRepo].iter() {
let (no_git_repo, no_git_jobs) = plan_root_ignores(b"/outer/parent/sub", &sub_ancs, None, &no_gits, pol, ToolIgnore::Rgignore, no_dot);
assert!(no_git_repo);
assert!(same(&root_ignore_job_tags(&no_git_jobs), &vec![Str::lit("/outer/.gitignore|parent/sub"), Str::lit("/outer/parent/.gitignore|sub")]));
let (np_repo, np_jobs) = plan_root_ignores(b"/outer/parent/sub", &sub_ancs, None, &no_gits, pol, ToolIgnore::Rgignore, IgnoreOptions { no_ignore_parent: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, report_non_utf8: false });
assert!(np_repo && np_jobs.is_empty());
}
let (ro_repo, ro_jobs) = plan_root_ignores(b"/outer/parent/sub", &sub_ancs, None, &no_gits, GitIgnorePolicy::RepoOnly, ToolIgnore::Rgignore, git_only);
assert!(!ro_repo && ro_jobs.is_empty());
let two_gits: Vec<(u64, FileKind)> = vec![(0, FileKind::Dir), (1, FileKind::Dir)];
let (anc_repo, anc_jobs) = plan_root_ignores(b"/outer/parent/sub", &sub_ancs, None, &two_gits, GitIgnorePolicy::Always, ToolIgnore::Rgignore, no_dot);
assert!(anc_repo && same(&root_ignore_job_tags(&anc_jobs), &vec![Str::lit("excl:/outer|parent/sub"), Str::lit("/outer/.gitignore|parent/sub"), Str::lit("excl:/outer/parent|sub"), Str::lit("/outer/parent/.gitignore|sub")]));
for &pol in [GitIgnorePolicy::RepoOnly, GitIgnorePolicy::ForceRepo].iter() {
let (iso_repo, iso_jobs) = plan_root_ignores(b"/outer/parent/sub", &sub_ancs, None, &two_gits, pol, ToolIgnore::Rgignore, no_dot);
assert!(iso_repo && same(&root_ignore_job_tags(&iso_jobs), &vec![Str::lit("excl:/outer/parent|sub"), Str::lit("/outer/parent/.gitignore|sub")]));
}
let ancs: Vec<RawAncestor> = collect_ancestors_bytes(b"/outer/repo", PathFlavor::Posix);
let one_git: Vec<(u64, FileKind)> = vec![(0, FileKind::Dir)];
let (local_repo, local_jobs) = plan_root_ignores(b"/outer/repo", &ancs, Some(FileKind::Dir), &one_git, GitIgnorePolicy::Always, ToolIgnore::Rgignore, no_dot);
assert!(local_repo && same(&root_ignore_job_tags(&local_jobs), &vec![Str::lit("excl:/outer|repo"), Str::lit("/outer/.gitignore|repo"), Str::lit("excl:/outer/repo|")]));
for &pol in [GitIgnorePolicy::RepoOnly, GitIgnorePolicy::ForceRepo].iter() {
let (local_iso, local_iso_jobs) = plan_root_ignores(b"/outer/repo", &ancs, Some(FileKind::Dir), &one_git, pol, ToolIgnore::Rgignore, no_dot);
assert!(local_iso && same(&root_ignore_job_tags(&local_iso_jobs), &vec![Str::lit("excl:/outer/repo|")]));
}
let (local_np, local_np_jobs) = plan_root_ignores(b"/outer/repo", &ancs, Some(FileKind::Dir), &one_git, GitIgnorePolicy::Always, ToolIgnore::Rgignore, IgnoreOptions { no_ignore_dot: true, no_ignore_parent: true, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, report_non_utf8: false });
assert!(local_np && same(&root_ignore_job_tags(&local_np_jobs), &vec![Str::lit("excl:/outer/repo|")]));
let repo_kept: Vec<Str> = vec![Str::lit("sub/keep.ex"), Str::lit("sub/keep.outer"), Str::lit("sub/ok.txt"), Str::lit("top.ok")];
let repo_iso: Vec<Str> = vec![Str::lit("sub/keep.ex"), Str::lit("sub/keep.gi_ex"), Str::lit("sub/keep.outer"), Str::lit("sub/ok.txt"), Str::lit("sub/sub.ex"), Str::lit("sub/sub.outer"), Str::lit("top.ex"), Str::lit("top.ok"), Str::lit("top.outer")];
let repo_sub_kept: Vec<Str> = vec![Str::lit("keep.ex"), Str::lit("keep.outer"), Str::lit("ok.txt")];
let repo_sub_iso: Vec<Str> = vec![Str::lit("keep.ex"), Str::lit("keep.gi_ex"), Str::lit("keep.outer"), Str::lit("ok.txt"), Str::lit("sub.ex"), Str::lit("sub.outer")];
let repo_sub_all: Vec<Str> = vec![Str::lit("keep.ex"), Str::lit("keep.gi_ex"), Str::lit("keep.outer"), Str::lit("ok.txt"), Str::lit("sub.ex"), Str::lit("sub.iex"), Str::lit("sub.outer")];
// Isolate Walk in MemFs so host .git/.gitignore and TMPDIR can never affect ancestor discovery.
{
let _layer_153 = rt::sys::MemFs::provide();

let root: Str = Str::lit("/walk-always-anc");
write_always_anc_fixture(&root)?;
let sub: Str = rt::path::join(&rt::path::join(&root, "parent"), "sub");
let repo_dir: Str = rt::path::join(&rt::path::join(&root, "outer"), "repo");
let repo_sub: Str = rt::path::join(&repo_dir, "sub");
// Always applies ancestor .gitignore outer-to-inner when no .git exists (parent's !keep.log wins).
let mut w_always: Options = one_root(&sub);
w_always.gitignore = GitIgnorePolicy::Always;
assert!(same(&files(&w_always), &kept_files));
// RepoOnly skips ancestor .gitignore when no .git exists.
assert!(same(&files(&one_root(&sub)), &all_files));
// no_ignore_parent skips ancestor .gitignore even under Always.
let mut w_np: Options = one_root(&sub);
w_np.gitignore = GitIgnorePolicy::Always;
w_np.ignore.no_ignore_parent = true;
assert!(same(&files(&w_np), &all_files));
// Under Always, a local or ancestor .git does not mask outer .gitignore or .git/info/exclude;
// RepoOnly and no_ignore_parent still stop at the repo / root boundary.
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&repo_dir)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }), &repo_kept));
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&repo_dir)], gitignore: GitIgnorePolicy::RepoOnly, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }), &repo_iso));
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&repo_dir)], gitignore: GitIgnorePolicy::Always, ignore: IgnoreOptions { no_ignore_parent: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, report_non_utf8: false }, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, one_file_system: false }), &repo_iso));
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&repo_sub)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }), &repo_sub_kept));
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&repo_sub)], gitignore: GitIgnorePolicy::RepoOnly, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }), &repo_sub_iso));
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&repo_sub)], gitignore: GitIgnorePolicy::Always, ignore: IgnoreOptions { no_ignore_parent: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, report_non_utf8: false }, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, one_file_system: false }), &repo_sub_all));
}
// Exercise Walk.next_raw under a fixed /tmp base without SystemEnv so TMPDIR inside a checkout is ignored.
{
let _layer_155 = rt::sys::SystemFs::provide();

let tmp_base: Str = {
Str::lit("/tmp")
};
let td: TempDir = rt::TempDir::new_in(&tmp_base, "walk-always-anc")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
write_always_anc_fixture(&root)?;
let sub: Str = rt::path::join(&rt::path::join(&root, "parent"), "sub");
let repo_dir: Str = rt::path::join(&rt::path::join(&root, "outer"), "repo");
let repo_sub: Str = rt::path::join(&repo_dir, "sub");
let mut rw_always: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&sub))], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_always), &kept_files));
let mut rw_repo: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&sub))], gitignore: GitIgnorePolicy::RepoOnly, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_repo), &all_files));
let mut rw_np: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&sub))], gitignore: GitIgnorePolicy::Always, ignore: IgnoreOptions { no_ignore_parent: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, report_non_utf8: false }, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_np), &all_files));
let mut rw_local: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&repo_dir)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_local), &repo_kept));
let mut rw_local_ro: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&repo_dir)], gitignore: GitIgnorePolicy::RepoOnly, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_local_ro), &repo_iso));
let mut rw_anc_git: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&repo_sub)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_anc_git), &repo_sub_kept));
// Multi-root Always walk reuses AncestorCache across nested .git boundaries.
let mut rw_multi: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&repo_dir), rt::OsPath::from_str(&repo_sub)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_multi), &vec![Str::lit("sub/keep.ex"), Str::lit("sub/keep.outer"), Str::lit("sub/ok.txt"), Str::lit("top.ok"), Str::lit("keep.ex"), Str::lit("keep.outer"), Str::lit("ok.txt")]));
assert!(rw_multi.core.anc.git_excludes.len() >= 2);
let mut rw_anc_np: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&repo_sub)], gitignore: GitIgnorePolicy::Always, ignore: IgnoreOptions { no_ignore_parent: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, report_non_utf8: false }, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_anc_np), &repo_sub_all));
// Also check par_walk's shared RootIgnore builder when rooted at repo_sub.
let fd_sub: DirFd = rt::DirFd::open_dir(&repo_sub)?;
let mut fd_sub_scope = Scoped::new(fd_sub, rt::DirFd::close_quiet);
let fd_sub = &mut *fd_sub_scope;
let dots_none: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut errs: Vec<Str> = Vec::new();
let rig: RootIgnore = build_root_ignore_with_tool_options(repo_sub.as_bytes(), fd_sub, dots_none, GitIgnorePolicy::Always, &None, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut errs);
let dig: DirIgnore = DirIgnore::root(rig.in_repo);
let mut sc: EntryScratch = EntryScratch::new();
assert!(errs.is_empty() && rig.in_repo);
for (name, expect) in [(Str::lit("sub.outer"), true), (Str::lit("sub.ex"), true), (Str::lit("keep.gi_ex"), true), (Str::lit("sub.iex"), true), (Str::lit("keep.ex"), false), (Str::lit("keep.outer"), false), (Str::lit("ok.txt"), false)].iter() {
sc.reset();
assert!(rig.is_ignored_entry(&dig, b"", name.as_bytes(), EntryKind::File, &mut sc) == *expect);
}
Ok(())
}
});
}

#[test]
fn always_keeps_outer_gitignore_and_exclude_rules_across_nested_git_repos() {
rt::testing::check(|| {
{
let _layer_160 = rt::sys::SystemFs::provide();

let tmp_base: Str = {
Str::lit("/tmp")
};
let td: TempDir = rt::TempDir::new_in(&tmp_base, "walk-always-nested")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let dir_a: Str = rt::path::join(&root, "a");
let sub: Str = rt::path::join(&dir_a, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&sub, ".git/info"))?;
rt::sys::write_text(&rt::path::join(&root, ".gitignore"), "*.log\n")?;
rt::sys::write_text(&rt::path::join(&dir_a, ".gitignore"), "*.mid\n")?;
rt::sys::write_text(&rt::path::join(&sub, ".gitignore"), "!keep.log\n!keep.ex\n*.sub\n")?;
rt::sys::write_text(&rt::path::join(&sub, ".git/info/exclude"), "*.subex\n")?;
for &rel in ["x.log", "ok.txt", "a/sub/x.log", "a/sub/keep.log", "a/sub/x.mid", "a/sub/x.sub", "a/sub/x.subex", "a/sub/ok.txt"].iter() {
rt::sys::write_text(&rt::path::join(&root, rel), "x")?;
}
// Without a root .git, Always still applies outer and intermediate .gitignore inside a/sub.
let want_plain: Vec<Str> = vec![Str::lit("a/sub/keep.log"), Str::lit("a/sub/ok.txt"), Str::lit("ok.txt")];
assert!(same(&files(&Options { roots: vec![rt::OsPath::from_str(&root)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }), &want_plain));
let mut rw_plain: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&root)], gitignore: GitIgnorePolicy::Always, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_plain), &want_plain));
// With a root .git/info/exclude, Always keeps outer git rules while RepoOnly/ForceRepo isolate a/sub.
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info"))?;
rt::sys::write_text(&rt::path::join(&root, ".git/info/exclude"), "*.ex\n")?;
for &rel in ["x.ex", "a/sub/x.ex", "a/sub/keep.ex"].iter() {
rt::sys::write_text(&rt::path::join(&root, rel), "x")?;
}
let want_always: Vec<Str> = vec![Str::lit("a/sub/keep.ex"), Str::lit("a/sub/keep.log"), Str::lit("a/sub/ok.txt"), Str::lit("ok.txt")];
let want_iso: Vec<Str> = vec![Str::lit("a/sub/keep.ex"), Str::lit("a/sub/keep.log"), Str::lit("a/sub/ok.txt"), Str::lit("a/sub/x.ex"), Str::lit("a/sub/x.log"), Str::lit("a/sub/x.mid"), Str::lit("ok.txt")];
let fd_root: DirFd = rt::DirFd::open_dir(&root)?;
let mut fd_root_scope = Scoped::new(fd_root, rt::DirFd::close_quiet);
let fd_root = &mut *fd_root_scope;
let fd_a: DirFd = rt::DirFd::open_dir(&dir_a)?;
let mut fd_a_scope = Scoped::new(fd_a, rt::DirFd::close_quiet);
let fd_a = &mut *fd_a_scope;
let fd_sub: DirFd = rt::DirFd::open_dir(&sub)?;
let mut fd_sub_scope = Scoped::new(fd_sub, rt::DirFd::close_quiet);
let fd_sub = &mut *fd_sub_scope;
let dots_git: DirMeta = DirMeta { local_git: Some(FileKind::Dir), has_gitignore: true, has_ignore: false, has_rgignore: false, has_fdignore: false };
let dots_a: DirMeta = DirMeta { local_git: None, has_gitignore: true, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut sc: EntryScratch = EntryScratch::new();
for &policy in [GitIgnorePolicy::Always, GitIgnorePolicy::RepoOnly, GitIgnorePolicy::ForceRepo].iter() {
let iso: bool = !matches!(policy, GitIgnorePolicy::Always);
let got_fs: Vec<Str> = files(&Options { roots: vec![rt::OsPath::from_str(&root)], gitignore: policy, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
let mut rw: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_str(&root)], gitignore: policy, sorted: true, hidden: false, no_ignore: false, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false });
let got_raw: Vec<Str> = collect_raw_files(&mut rw);
assert!((if iso {
same(&got_fs, &want_iso) && same(&got_raw, &want_iso)
} else {
same(&got_fs, &want_always) && same(&got_raw, &want_always)
}));
let mut errs: Vec<Str> = Vec::new();
let rig: RootIgnore = build_root_ignore_with_tool_options(root.as_bytes(), fd_root, dots_git, policy, &None, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut errs);
let mut dig: DirIgnore = DirIgnore::root(rig.in_repo);
let _ = extend_dir_ignore_with_tool_options(&mut dig, fd_a, dir_a.as_bytes(), b"a", dots_a, policy, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut errs);
let _ = extend_dir_ignore_with_tool_options(&mut dig, fd_sub, sub.as_bytes(), b"a/sub", dots_git, policy, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut errs);
assert!(errs.is_empty() && dig.in_repo && dig.hide_root_git == iso);
let cases: Vec<(Str, bool)> = vec![(Str::lit("x.log"), !iso), (Str::lit("x.ex"), !iso), (Str::lit("x.mid"), !iso), (Str::lit("x.sub"), true), (Str::lit("x.subex"), true), (Str::lit("keep.log"), false), (Str::lit("keep.ex"), false), (Str::lit("ok.txt"), false)];
for (name, expect) in cases.iter() {
sc.reset();
assert!(rig.is_ignored_entry(&dig, b"a/sub", name.as_bytes(), EntryKind::File, &mut sc) == *expect);
}
}
Ok(())
}
});
}

pub(crate) fn bad_utf8_ignore(rule: &str, bad_byte: u8) -> Vec<u8> {
let mut raw: Vec<u8> = rule.as_bytes().to_vec();
raw.push(10);
raw.push(bad_byte);
raw.push(10);
raw
}

pub(crate) fn norm_slash_str(s: &str) -> Str {
let mut out: Str = Str::with_capacity(s.len());
let mut run_start: u64 = 0;
for i in 0u64..s.len() as u64 {
if s.as_bytes()[i as usize] == 92 {
if i > run_start {
out.push_str(&s[run_start as usize..i as usize]);
}
rt::text::push_byte(&mut out, 47);
run_start = i + 1;
}
}
if run_start < s.len() as u64 {
out.push_str(&s[run_start as usize..s.len()]);
}
out
}

pub(crate) fn norm_errs(xs: &[Str]) -> Vec<Str> {
let mut out: Vec<Str> = Vec::with_capacity(xs.len());
for i in 0u64..xs.len() as u64 {
out.push(norm_slash_str(&xs[i as usize]));
}
out
}

pub(crate) fn write_report_utf8_fixture(root: &str, include_fdignore: bool) -> Result<(), IoError> {
let parent: Str = rt::path::join(root, "parent");
let repo: Str = rt::path::join(&parent, "repo");
let nested: Str = rt::path::join(&repo, "nested");
let sub: Str = rt::path::join(&repo, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git/info"))?;
rt::sys::fs::make_dir_all(&rt::path::join(&nested, ".git/info"))?;
rt::sys::fs::make_dir_all(&sub)?;
rt::sys::fs::write(&rt::path::join(&parent, ".ignore"), &bad_utf8_ignore("*.anc", 0xff))?;
rt::sys::fs::write(&rt::path::join(&repo, ".git/info/exclude"), &bad_utf8_ignore("*.excl", 0xfe))?;
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &bad_utf8_ignore("*.gi", 0xff))?;
rt::sys::fs::write(&rt::path::join(&nested, ".git/info/exclude"), &bad_utf8_ignore("*.nexcl", 0xfe))?;
rt::sys::fs::write(&rt::path::join(&sub, ".ignore"), &bad_utf8_ignore("*.ig", 0xfe))?;
rt::sys::fs::write(&rt::path::join(&sub, ".rgignore"), &bad_utf8_ignore("*.rg", 0xff))?;
if include_fdignore {
rt::sys::fs::write(&rt::path::join(&sub, ".fdignore"), &bad_utf8_ignore("*.fd", 0xff))?;
rt::sys::fs::write(&rt::path::join(&sub, "a.fd"), &bytes("x"))?;
}
for &rel in ["a.anc", "a.excl", "a.gi", "nested/a.nexcl", "sub/a.ig", "sub/a.rg", "keep.txt"].iter() {
rt::sys::fs::write(&rt::path::join(&repo, rel), &bytes("x"))?;
}
Ok(())
}

pub(crate) fn collect_walk_files(w: &mut Walk) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
while let Some(e) = w.next() {
if matches!(e.kind, FileKind::File) {
out.push(e.rel.to_str_lossy());
}
}
rt::sure(rt::vec_::sort_by(&mut out, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
out
}

pub(crate) fn want_report_utf8_paths(root: &str, tool_file: &str, include_nested: bool) -> Vec<Str> {
let base: Str = norm_slash_str(root);
let mut out: Vec<Str> = vec![rt::text(&[&base, &"/parent/.ignore"]), rt::text(&[&base, &"/parent/repo/.git/info/exclude"]), rt::text(&[&base, &"/parent/repo/.gitignore"])];
if include_nested {
out.push(rt::text(&[&base, &"/parent/repo/nested/.git/info/exclude"]));
}
out.push(rt::text(&[&base, &"/parent/repo/sub/.ignore"]));
out.push(rt::text(&[&base, &"/parent/repo/sub/", &tool_file]));
out
}

#[test]
fn walk_next_and_walk_next_raw_honor_ignoreoptions_report_non_utf8_and_toolignore_fdignore_matching_parwalk() {
rt::testing::check(|| {
// 1. Walk over isolated MemFs covers ancestor .ignore, root & nested .git/info/exclude,
//    .gitignore, .ignore, and .rgignore.
{
let _layer_165 = rt::sys::MemFs::provide();

let root: Str = Str::lit("/walk-report-utf8");
write_report_utf8_fixture(&root, false)?;
let repo: Str = rt::text(&[&root, &"/parent/repo"]);
let want_rg: Vec<Str> = want_report_utf8_paths(&root, ".rgignore", true);
// `MemFs` lists subdirectories before files (`std.sim.mem_tree_list`), so `sorted = false`
// keeps `fs_walk_push` from stopping its dotfile scan at `nested`.
let mut opts_q: Options = one_root(&repo);
opts_q.sorted = false;
let mut quiet: Walk = Walk::new(opts_q);
assert!(same(&collect_walk_files(&mut quiet), &vec![Str::lit("keep.txt")]));
assert!(matches!(quiet.bad, None) && quiet.errors.is_empty() && quiet.all_errors().is_empty());
let mut opts_on: Options = one_root(&repo);
opts_on.sorted = false;
opts_on.ignore.report_non_utf8 = true;
let mut loud: Walk = Walk::new(opts_on);
assert!(same(&collect_walk_files(&mut loud), &vec![Str::lit("keep.txt")]));
let mut le: Vec<Str> = norm_errs(loud.all_errors());
rt::sure(rt::vec_::sort_by(&mut le, |a: &Str, b: &Str| -> Result<_, std::convert::Infallible> { Ok(a.cmp(b)) }));
assert!(same(&le, &want_rg));
assert!(matches!(&loud.bad, Some(first) if *first == loud.errors[0]));
}
// 2. Walk + ParWalk root/dir helpers over real TempDir (no SystemEnv).
{
let _layer_166 = rt::sys::SystemFs::provide();

let tmp_base: Str = match rt::sys::fs::resolve("/tmp") { Ok(v) => v, Err(IoError { .. }) => Str::lit("/tmp"), };
let td: TempDir = rt::TempDir::new_in(&tmp_base, "walk-report-utf8")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
write_report_utf8_fixture(&root, true)?;
let repo: Str = rt::path::join(&rt::path::join(&root, "parent"), "repo");
let sub: Str = rt::path::join(&repo, "sub");
let want_rg: Vec<Str> = want_report_utf8_paths(&root, ".rgignore", true);
let want_fd: Vec<Str> = want_report_utf8_paths(&root, ".fdignore", true);
// Default Rgignore + report_non_utf8 = false: silent, valid rules still apply.
let mut rw_quiet: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&repo))], tool: ToolIgnore::Rgignore, sorted: true, hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_quiet), &vec![Str::lit("keep.txt"), Str::lit("sub/a.fd")]));
assert!(matches!(rw_quiet.bad, None) && rw_quiet.errors.is_empty() && rw_quiet.all_errors().is_empty());
// Rgignore + report_non_utf8 = true: all 6 non-UTF-8 ignore files reported.
let mut rw_loud: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&repo))], tool: ToolIgnore::Rgignore, ignore: IgnoreOptions { report_non_utf8: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false }, sorted: true, hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_loud), &vec![Str::lit("keep.txt"), Str::lit("sub/a.fd")]));
assert!(same(&norm_errs(rw_loud.all_errors()), &want_rg));
assert!(matches!(&rw_loud.bad, Some(first_rg) if *first_rg == rw_loud.errors[0]));
// FdIgnore + report_non_utf8 = false: reported automatically (matches ParWalk).
let mut rw_fd: Walk = Walk::new(Options { roots: vec![rt::OsPath::from_owned_bytes(raw_bytes_from_str(&repo))], tool: ToolIgnore::FdIgnore, sorted: true, hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, global_ignore: None, ignore: IgnoreOptions::default(), one_file_system: false });
assert!(same(&collect_raw_files(&mut rw_fd), &vec![Str::lit("keep.txt"), Str::lit("sub/a.rg")]));
assert!(same(&norm_errs(rw_fd.all_errors()), &want_fd));
assert!(matches!(&rw_fd.bad, Some(first_fd) if *first_fd == rw_fd.errors[0]));
// Cross-check against ParWalk's root + dir helpers on the same tree.
let fd_repo: DirFd = rt::DirFd::open_dir(&repo)?;
let mut fd_repo_scope = Scoped::new(fd_repo, rt::DirFd::close_quiet);
let fd_repo = &mut *fd_repo_scope;
let fd_sub: DirFd = rt::DirFd::open_dir(&sub)?;
let mut fd_sub_scope = Scoped::new(fd_sub, rt::DirFd::close_quiet);
let fd_sub = &mut *fd_sub_scope;
let dots_repo: DirMeta = DirMeta { local_git: Some(FileKind::Dir), has_gitignore: true, has_ignore: false, has_rgignore: false, has_fdignore: false };
let dots_sub: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: true, has_rgignore: true, has_fdignore: true };
let mut pe_quiet: Vec<Str> = Vec::new();
let _ = build_root_ignore_with_tool_options(repo.as_bytes(), fd_repo, dots_repo, GitIgnorePolicy::RepoOnly, &None, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut pe_quiet);
let mut pd_quiet: DirIgnore = DirIgnore::root(true);
let _ = extend_dir_ignore_with_tool_options(&mut pd_quiet, fd_sub, sub.as_bytes(), b"sub", dots_sub, GitIgnorePolicy::RepoOnly, ToolIgnore::Rgignore, IgnoreOptions::default(), &mut pe_quiet);
assert_eq!(pe_quiet.len() as u64, 0);
let mut pe_loud: Vec<Str> = Vec::new();
let _ = build_root_ignore_with_tool_options(repo.as_bytes(), fd_repo, dots_repo, GitIgnorePolicy::RepoOnly, &None, ToolIgnore::Rgignore, IgnoreOptions { report_non_utf8: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false }, &mut pe_loud);
let mut pd_loud: DirIgnore = DirIgnore::root(true);
let _ = extend_dir_ignore_with_tool_options(&mut pd_loud, fd_sub, sub.as_bytes(), b"sub", dots_sub, GitIgnorePolicy::RepoOnly, ToolIgnore::Rgignore, IgnoreOptions { report_non_utf8: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false }, &mut pe_loud);
assert!(same(&norm_errs(&pe_loud), &want_report_utf8_paths(&root, ".rgignore", false)));
let mut pe_fd: Vec<Str> = Vec::new();
let _ = build_root_ignore_with_tool_options(repo.as_bytes(), fd_repo, dots_repo, GitIgnorePolicy::RepoOnly, &None, ToolIgnore::FdIgnore, IgnoreOptions::default(), &mut pe_fd);
let mut pd_fd: DirIgnore = DirIgnore::root(true);
let _ = extend_dir_ignore_with_tool_options(&mut pd_fd, fd_sub, sub.as_bytes(), b"sub", dots_sub, GitIgnorePolicy::RepoOnly, ToolIgnore::FdIgnore, IgnoreOptions::default(), &mut pe_fd);
assert!(same(&norm_errs(&pe_fd), &want_report_utf8_paths(&root, ".fdignore", false)));
Ok(())
}
});
}

pub(crate) fn walk_glob_bytes_with_zero_alloc(pat: &str, text: &[u8], options: GlobOptions) -> bool {
let _budget = AllocBudget::new(0);
glob_at_bytes_with(pat, text, options)
}

#[test]
fn glob_at_bytes_with_default_preserves_single_segment_contract_and_matches_glob_at_bytes() {
rt::testing::check(|| {
let def: GlobOptions = GlobOptions { case_insensitive: false, cross_separator: false };
assert!(def == GlobOptions::default());
assert!(GlobOptions { cross_separator: true, case_insensitive: false } != def);
assert!(glob_at_bytes("*.blood", b"a.blood", CaseMode::Sensitive));
assert!(!glob_at_bytes("*.blood", b"dir/a.blood", CaseMode::Sensitive));
assert!(glob_at_bytes_with("*.blood", b"a.blood", def));
assert!(!glob_at_bytes_with("*.blood", b"dir/a.blood", def));
assert!(glob_at_bytes_with("a?c", b"abc", def));
assert!(!glob_at_bytes_with("a?c", b"a/c", def));
assert!(!glob_at_bytes_with("a[/]c", b"a/c", def));
assert!(glob_at_bytes("*.min.{js,css}", b"app.min.js", CaseMode::Sensitive));
assert!(!glob_at_bytes("*.min.{js,css}", b"x/app.min.js", CaseMode::Sensitive));
assert!(glob_at_bytes_with("*.min.{js,css}", b"x/app.min.js", GlobOptions { case_insensitive: false, cross_separator: true }));
assert!(glob_at_bytes("*.min.{js,css}", b"APP.MIN.JS", CaseMode::Insensitive));
assert!(glob_at_bytes("*.{,js,}", b"a.js", CaseMode::Sensitive));
assert!(!glob_at_bytes("*.{}", b"a.", CaseMode::Sensitive) && glob_at_bytes("*.{}", b"a.{}", CaseMode::Sensitive));
let ex: &[Glob] = &[Glob::parse("**/mid/**"), Glob::parse("a/b/**"), Glob::parse("*.min.{js,css}"), Glob::parse("dir/")];
let mut sc: EntryScratch = EntryScratch::new();
assert!(matches!(exclude_verdict_entry_in(PathFlavor::Windows, ex, b"x\\mid\\y", b"f.txt", EntryKind::File, &mut sc), Some(true)));
sc.reset();
assert!(matches!(exclude_verdict_entry_in(PathFlavor::Posix, ex, b"x\\mid\\y", b"f.txt", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(exclude_verdict_entry_in(PathFlavor::Posix, ex, b"a/b", b"f.txt", EntryKind::File, &mut sc), Some(true)));
sc.reset();
assert!(matches!(exclude_verdict_entry_in(PathFlavor::Posix, ex, b"", b"dir", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(exclude_verdict_entry_in(PathFlavor::Posix, ex, b"", b"dir", EntryKind::Dir, &mut sc), Some(true)));
assert!(!glob_at_bytes_with("a[!b]c", b"a/c", def));
assert!(glob_at_bytes_with("a[!b]c", b"axc", def));
assert!(!glob_at_bytes_with("a[^b]c", b"a/c", def));
assert!(!glob_at_bytes_with("a[.-0]c", b"a/c", def));
assert!(!glob_at_bytes_with("a[[:punct:]]c", b"a/c", def));
assert!(glob_at_bytes_with("*.{blood,rs}", b"a.blood", def));
assert!(!glob_at_bytes_with("*.{blood,rs}", b"dir/a.blood", def));
assert!(glob_at_bytes_with("a/**/b", b"a/b", def));
assert!(glob_at_bytes_with("a/**/b", b"a/x/b", def));
assert!(glob_at_bytes_with("**/b", b"b", def));
assert!(glob_at_bytes_with("**/b", b"a/b", def));
assert!(glob_at_bytes_with("a/**", b"a/b", def));
assert!(!glob_at_bytes_with("a/**", b"a", def));
let ci: GlobOptions = GlobOptions { case_insensitive: true, cross_separator: false };
assert!(glob_at_bytes_with("*.BLOOD", b"a.blood", ci));
assert!(!glob_at_bytes_with("*.BLOOD", b"dir/a.blood", ci));
Ok(())
});
}

#[test]
fn glob_at_bytes_with_cross_separator_matches_slashes_across_wildcards_classes_and_braces() {
rt::testing::check(|| {
let flat: GlobOptions = GlobOptions { cross_separator: true, case_insensitive: false };
let flat_ci: GlobOptions = GlobOptions { case_insensitive: true, cross_separator: true };
// Empty and star wildcards.
assert!(glob_at_bytes_with("", b"", flat));
assert!(!glob_at_bytes_with("", b"/", flat));
assert!(!glob_at_bytes_with("", b"a", flat));
assert!(glob_at_bytes_with("*", b"", flat));
assert!(glob_at_bytes_with("*", b"a", flat));
assert!(glob_at_bytes_with("*", b"a/b/c", flat));
assert!(glob_at_bytes_with("*", b"/", flat));
assert!(glob_at_bytes_with("*", b".hidden", flat));
assert!(glob_at_bytes_with("*.blood", b"a.blood", flat));
assert!(glob_at_bytes_with("*.blood", b"dir/a.blood", flat));
assert!(glob_at_bytes_with("*.blood", b"a/b/c.blood", flat));
assert!(glob_at_bytes_with("*.blood", b".hidden/a.blood", flat));
assert!(!glob_at_bytes_with("*.blood", b"a.bloodx", flat));
assert!(!glob_at_bytes_with("*.blood", b"dir/a.rs", flat));
assert!(glob_at_bytes_with("a*d", b"a/b/c/d", flat));
assert!(glob_at_bytes_with("a*d", b"a/d", flat));
assert!(glob_at_bytes_with("a*d", b"ad", flat));
assert!(!glob_at_bytes_with("a*d", b"a/b/c", flat));
assert!(glob_at_bytes_with("a*", b"a/", flat));
assert!(glob_at_bytes_with("a*", b"a/b/c", flat));
assert!(glob_at_bytes_with("*/", b"/", flat));
assert!(glob_at_bytes_with("*/", b"a/b/", flat));
assert!(!glob_at_bytes_with("*/", b"", flat));
assert!(!glob_at_bytes_with("*/", b"a/b", flat));
// Single-byte `?` matches `'/'`.
assert!(glob_at_bytes_with("a?c", b"a/c", flat));
assert!(glob_at_bytes_with("a?c", b"abc", flat));
assert!(!glob_at_bytes_with("a?c", b"ac", flat));
assert!(!glob_at_bytes_with("a?c", b"a//c", flat));
assert!(glob_at_bytes_with("?", b"/", flat));
assert!(!glob_at_bytes_with("?", b"", flat));
// Character classes, ranges, negations, and POSIX classes allow `'/'`.
assert!(glob_at_bytes_with("a[!x]c", b"a/c", flat));
assert!(!glob_at_bytes_with("a[!x]c", b"axc", flat));
assert!(glob_at_bytes_with("a[^x]c", b"a/c", flat));
assert!(!glob_at_bytes_with("a[^x]c", b"axc", flat));
assert!(glob_at_bytes_with("a[/]c", b"a/c", flat));
assert!(!glob_at_bytes_with("a[/]c", b"axc", flat));
assert!(glob_at_bytes_with("a[\\/]c", b"a/c", flat));
assert!(!glob_at_bytes_with("a[\\/]c", b"a\\c", flat));
assert!(glob_at_bytes_with("a[b/c]d", b"a/d", flat));
assert!(glob_at_bytes_with("a[.-0]c", b"a/c", flat));
assert!(glob_at_bytes_with("a[[:punct:]]c", b"a/c", flat));
assert!(!glob_at_bytes_with("a[[:alpha:]]c", b"a/c", flat));
assert!(glob_at_bytes_with("a[![:alpha:]]c", b"a/c", flat));
assert!(glob_at_bytes_with("a[]/]c", b"a]c", flat));
assert!(glob_at_bytes_with("a[]/]c", b"a/c", flat));
assert!(!glob_at_bytes_with("a[z-a]c", b"a/c", flat));
assert!(glob_at_bytes_with("*[a/b]c", b"x/y/c", flat));
assert!(!glob_at_bytes_with("*[a/b]c", b"x/ydc", flat));
// In flat mode, `**` collapses to `*` and `'/'` is an ordinary literal byte.
assert!(!glob_at_bytes_with("a/**/b", b"a/b", flat));
assert!(glob_at_bytes_with("a/**/b", b"a//b", flat));
assert!(glob_at_bytes_with("a/**/b", b"a/x/b", flat));
assert!(glob_at_bytes_with("a/**/b", b"a/x/y/b", flat));
assert!(!glob_at_bytes_with("a/**/b", b"ab", flat));
assert!(!glob_at_bytes_with("**/b", b"b", flat));
assert!(glob_at_bytes_with("**/b", b"/b", flat));
assert!(glob_at_bytes_with("**/b", b"a/b", flat));
assert!(glob_at_bytes_with("**/b", b"a/x/b", flat));
assert!(!glob_at_bytes_with("a/**", b"a", flat));
assert!(glob_at_bytes_with("a/**", b"a/", flat));
assert!(glob_at_bytes_with("a/**", b"a/b/c", flat));
assert!(glob_at_bytes_with("**", b"", flat));
assert!(glob_at_bytes_with("**", b"a/b/c", flat));
// Escaped literals and malformed/unclosed brackets.
assert!(glob_at_bytes_with("a\\*b", b"a*b", flat));
assert!(!glob_at_bytes_with("a\\*b", b"a/b", flat));
assert!(glob_at_bytes_with("a\\?b", b"a?b", flat));
assert!(!glob_at_bytes_with("a\\?b", b"a/b", flat));
assert!(glob_at_bytes_with("a\\\\b", b"a\\b", flat));
assert!(!glob_at_bytes_with("a\\\\b", b"ab", flat));
assert!(glob_at_bytes_with("a\\/b", b"a/b", flat));
assert!(!glob_at_bytes_with("a\\/b", b"a\\/b", flat));
assert!(glob_at_bytes_with("a\\\\", b"a\\", flat));
assert!(!glob_at_bytes_with("a\\", b"a\\", flat));
assert!(!glob_at_bytes_with("a\\", b"a", flat));
assert!(!glob_at_bytes_with("*\\", b"a/b\\", flat));
assert!(glob_at_bytes_with("*\\a", b"x/y/a", flat));
assert!(glob_at_bytes_with("*\\a", b"a", flat));
assert!(glob_at_bytes_with("*\\]b", b"x/y]b", flat));
assert!(glob_at_bytes_with("a[/c", b"a[/c", flat));
assert!(!glob_at_bytes_with("a[/c", b"a/c", flat));
assert!(glob_at_bytes_with("a[b\\]", b"a[b]", flat));
assert!(!glob_at_bytes_with("a[b\\]", b"ab", flat));
assert!(glob_at_bytes_with("a\\[/]c", b"a[/]c", flat));
assert!(!glob_at_bytes_with("a\\[/]c", b"a/c", flat));
// Braces (zero-alloc extension fast path and general expansion).
assert!(glob_at_bytes_with("*.{blood,rs}", b"a/b/c.blood", flat));
assert!(glob_at_bytes_with("*.{blood,rs}", b"dir/x.rs", flat));
assert!(glob_at_bytes_with("*.{blood,rs}", b"dir/.blood", flat));
assert!(!glob_at_bytes_with("*.{blood,rs}", b"a/b/c.txt", flat));
assert!(glob_at_bytes_with("{src,pkg}/*.blood", b"src/a/b/c.blood", flat));
assert!(glob_at_bytes_with("{src,pkg}/*.blood", b"pkg/x.blood", flat));
assert!(!glob_at_bytes_with("{src,pkg}/*.blood", b"apps/x.blood", flat));
assert!(glob_at_bytes_with("a{[/x],y}b", b"a/b", flat));
assert!(glob_at_bytes_with("a{[/x],y}b", b"axb", flat));
assert!(glob_at_bytes_with("a{[/x],y}b", b"ayb", flat));
assert!(glob_at_bytes_with("*.{blood,rs", b"dir/x.{blood,rs", flat));
assert!(!glob_at_bytes_with("*.{blood,rs", b"dir/x.blood", flat));
// Case folding combined with cross_separator.
assert!(glob_at_bytes_with("*.BLOOD", b"Dir/Sub/Main.blood", flat_ci));
assert!(glob_at_bytes_with("SRC/*.[CH]", b"src/a/b/foo.h", flat_ci));
assert!(glob_at_bytes_with("A?C", b"a/c", flat_ci));
assert!(glob_at_bytes_with("A[!x]B", b"a/b", flat_ci));
assert!(!glob_at_bytes_with("A[!x]B", b"aXb", flat_ci));
assert!(glob_at_bytes_with("A[/]B", b"a/b", flat_ci));
assert!(glob_at_bytes_with("*.{BLOOD,RS}", b"Dir/Main.rs", flat_ci));
Ok(())
});
}

#[test]
fn glob_at_bytes_with_cross_separator_handles_raw_bytes_offsets_zero_alloc_and_multi_star() {
rt::testing::check(|| {
let flat: GlobOptions = GlobOptions { cross_separator: true, case_insensitive: false };
let flat_ci: GlobOptions = GlobOptions { case_insensitive: true, cross_separator: true };
// Arbitrary non-UTF-8 and NUL bytes.
let mut raw: Bytes = Bytes::new();
rt::push_bytes(&mut raw, "dir/".as_bytes());
rt::push_byte(&mut raw, 0xff);
rt::push_byte(&mut raw, b'/');
rt::push_byte(&mut raw, 0x00);
rt::push_bytes(&mut raw, ".blood".as_bytes());
let raw_v = &raw[..];
assert!(glob_at_bytes_with("*.blood", raw_v, flat));
assert!(!glob_at_bytes_with("*.blood", raw_v, GlobOptions { case_insensitive: false, cross_separator: false }));
assert!(glob_at_bytes_with("dir/?/*.blood", raw_v, flat));
assert!(glob_at_bytes_with("DIR/?/*.BLOOD", raw_v, flat_ci));
// Non-zero sub-slices and direct internal offsets (including out-of-bounds).
let path: &[u8] = b"pre/src/a/b.blood";
assert!(glob_at_bytes_with("src/*.blood", &path[4..path.len()], flat));
assert!(!glob_at_bytes_with("src/*.blood", &path[4..path.len()], GlobOptions { case_insensitive: false, cross_separator: false }));
assert!(glob_at_flat("xx*.blood", 2, b"yy/a/b.blood", 2, CaseMode::Sensitive));
assert!(glob_at_flat("xx*.{blood,rs}", 2, b"yy/a/b.rs", 2, CaseMode::Sensitive));
assert!(glob_at_flat("a", 1, b"b", 1, CaseMode::Sensitive));
assert!(!glob_at_flat("*.blood", 99, b"a/b.blood", 0, CaseMode::Sensitive));
assert!(!glob_at_flat("*.blood", 0, b"a/b.blood", 99, CaseMode::Sensitive));
// Zero heap allocations on no-brace patterns and literal extension brace lists.
assert!(walk_glob_bytes_with_zero_alloc("*.blood", b"a/b/c.blood", flat));
assert!(!walk_glob_bytes_with_zero_alloc("*.blood", b"a/b/c.blood", GlobOptions { case_insensitive: false, cross_separator: false }));
assert!(walk_glob_bytes_with_zero_alloc("a[!x]c", b"a/c", flat));
assert!(walk_glob_bytes_with_zero_alloc("*.{blood,rs}", b"a/b/c.blood", flat));
assert!(walk_glob_bytes_with_zero_alloc("*.BLOOD", b"A/B/C.blood", flat_ci));
// Adversarial multi-star pattern with slashes must finish in polynomial time without alloc.
let pat: Str = Str::lit("*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*b");
let mut hay: Bytes = Bytes::new();
for _i in 0..200u64 {
rt::push_bytes(&mut hay, "a/".as_bytes());
}
assert!(!walk_glob_bytes_with_zero_alloc(&pat, &hay, flat));
rt::push_byte(&mut hay, b'b');
assert!(walk_glob_bytes_with_zero_alloc(&pat, &hay, flat));
Ok(())
});
}

pub(crate) fn walk_glob_plain_bytes_zero_alloc(pat: &[u8], text: &[u8], case_mode: CaseMode, globstar: GlobstarMode) -> bool {
let _budget = AllocBudget::new(0);
glob_at_plain_bytes(pat, text, case_mode, globstar)
}

#[test]
fn glob_at_plain_bytes_matches_literal_braces_raw_non_utf_8_bytes_and_opt_in_multi_star_globstar() {
rt::testing::check(|| {
// Literal braces never expand and never allocate on the heap.
assert!(walk_glob_plain_bytes_zero_alloc(b"{a,b}", b"{a,b}", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(b"{a,b}", b"a", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(b"{a,b}", b"b", CaseMode::Sensitive, GlobstarMode::Double));
assert!(walk_glob_plain_bytes_zero_alloc(b"*.{x,y}", b"t.{x,y}", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(b"*.{x,y}", b"t.x", CaseMode::Sensitive, GlobstarMode::Double));
assert!(walk_glob_plain_bytes_zero_alloc(b"a\\{b,c\\}d", b"a{b,c}d", CaseMode::Sensitive, GlobstarMode::Double));
assert!(walk_glob_plain_bytes_zero_alloc(b"dir/{a,b}/*.bin", b"dir/{a,b}/k.bin", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(b"dir/{a,b}/*.bin", b"dir/a/k.bin", CaseMode::Sensitive, GlobstarMode::Double));
assert!(walk_glob_plain_bytes_zero_alloc(b"*.{X,Y}", b"t.{x,y}", CaseMode::Insensitive, GlobstarMode::Double));
assert!(walk_glob_plain_bytes_zero_alloc(b"[{a}]", b"{", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(b"[{a}]", b"b", CaseMode::Sensitive, GlobstarMode::Double));
// Default globstar parameter is .Double (exact ** only; *** stays single-segment).
assert!(glob_at_plain_bytes(b"{a,b}", b"{a,b}", CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain_bytes(b"***", b"top.txt", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain_bytes(b"***", b"sub/nested.txt", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain_bytes(b"***/*.bin", b"x.bin", CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain_bytes(b"***/*.bin", b"a/x.bin", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain_bytes(b"***/*.bin", b"a/b/x.bin", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain_bytes(b"a/***/b", b"a/b", CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain_bytes(b"a/***/b", b"a/x/b", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain_bytes(b"a/***/b", b"a/x/y/b", CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain_bytes(b"a/**/b", b"a/b", CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain_bytes(b"a/**/b", b"a/x/y/b", CaseMode::Sensitive, GlobstarMode::Double));
// Opt-in .MultiStar treats whole-segment runs of 2+ unescaped '*' as recursive globstars.
assert!(walk_glob_plain_bytes_zero_alloc(b"***", b"top.txt", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"***", b"sub/nested.txt", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"***/*.bin", b"x.bin", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"***/*.bin", b"a/b/x.bin", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/***/b", b"a/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/***/b", b"a/x/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/***/b", b"a/x/y/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/***/b", b"ab", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/****/b", b"a/x/y/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/***", b"a/b/c", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/***", b"a", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"**/a/***", b"x/a/y/z", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"**/a/***", b"x/a", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"**/***/x", b"x", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"**/***/x", b"a/b/x", CaseMode::Sensitive, GlobstarMode::MultiStar));
// Partial-segment and escaped-star runs stay single-segment even under .MultiStar.
assert!(!walk_glob_plain_bytes_zero_alloc(b"a***", b"a/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a***", b"ax", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/**\\*/b", b"a/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/**\\*/b", b"a/x*/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/**\\*/b", b"a/x/*/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
// Under .MultiStar, a globstar before an escaped '\/' stays recursive but consumes >= 1 segment;
// under .Double it stays single-segment.
assert!(!walk_glob_plain_bytes_zero_alloc(b"pkg/***\\/lfs.blood", b"pkg/lfs.blood", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"pkg/***\\/lfs.blood", b"pkg/a/lfs.blood", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"pkg/***\\/lfs.blood", b"pkg/git/diff/lfs.blood", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/**\\/b", b"a/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/**\\/b", b"a/x/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/**\\/b", b"a/x/y/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"***\\/b", b"b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"***\\/b", b"x/y/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"**/a/**\\/b", b"x/a/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"**/a/**\\/b", b"x/a/y/z/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/**\\\\/b", b"a/x\\/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/**\\\\/b", b"a/x/y\\/b", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/***\\/", b"a/", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/***\\/", b"a/x/y/", CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(b"a/**\\/b", b"a/x/b", CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(b"a/**\\/b", b"a/x/y/b", CaseMode::Sensitive, GlobstarMode::Double));
// Arbitrary non-UTF-8 bytes in both pattern and text match verbatim with zero allocation.
let raw_pat: [u8; 5] = [0xFF, b'.', b'b', b'i', b'n'];
let raw_hit: [u8; 5] = [0xFF, b'.', b'b', b'i', b'n'];
let raw_miss: [u8; 5] = [0xFE, b'.', b'b', b'i', b'n'];
let raw_upper: [u8; 5] = [0xFF, b'.', b'B', b'I', b'N'];
let raw_range: [u8; 5] = [b'[', 0x80, b'-', 0xFE, b']'];
let b_80: [u8; 1] = [0x80];
let b_ff: [u8; 1] = [0xFF];
assert!(walk_glob_plain_bytes_zero_alloc(&raw_pat, &raw_hit, CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(!walk_glob_plain_bytes_zero_alloc(&raw_pat, &raw_miss, CaseMode::Sensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(&raw_pat, &raw_upper, CaseMode::Insensitive, GlobstarMode::MultiStar));
assert!(walk_glob_plain_bytes_zero_alloc(&raw_range, &b_80, CaseMode::Sensitive, GlobstarMode::Double));
assert!(!walk_glob_plain_bytes_zero_alloc(&raw_range, &b_ff, CaseMode::Sensitive, GlobstarMode::Double));
Ok(())
});
}

pub(crate) fn lower_ascii_str_sso_budget(s: &str) -> Str {
let _budget = AllocBudget::new(0);
lower_ascii_str(s)
}

#[test]
fn lower_ascii_into_simd_paths_and_lower_ascii_str_sso_across_boundaries_and_reuse() {
rt::testing::check(|| {
assert_eq!(&*lower_ascii_str_sso_budget("Src/Main/App.Bld"), "src/main/app.bld");
assert_eq!(&*lower_ascii_str_sso_budget("Src/Main/App/Module.Bld"), "src/main/app/module.bld");
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, "stale_prefix_to_clear".as_bytes());
lower_ascii_into(&mut out, b"");
assert_eq!(out.len() as u64, 0);
let lens: [u64; 12] = [1, 7, 15, 16, 17, 31, 32, 33, 48, 63, 64, 65];
for &n in lens.iter() {
let mut src: Bytes = Bytes::with_capacity(n as usize);
for k in 0u64..n {
// Mix '@'(64), 'A'(65), 'Z'(90), '['(91), 'a', and 0xC3 (high byte).
let r: u64 = k % 6;
let b: u8 = if r == 0 {
64
} else if r == 1 {
65
} else if r == 2 {
90
} else if r == 3 {
91
} else if r == 4 {
97
} else {
0xc3
};
rt::push_byte(&mut src, b);
}
lower_ascii_into(&mut out, &src);
assert_eq!(out.len() as u64, n);
let got = &out[..];
let sv = &src[..];
for k in 0u64..n {
let exp: u8 = if sv[k as usize] >= 65 && sv[k as usize] <= 90 {
sv[k as usize] + 32
} else {
sv[k as usize]
};
assert_eq!(got[k as usize], exp);
}
// Also verify all-lowercase input leaves bytes intact (and no trailing stale byte from prior longer call).
let mut low_in: Bytes = Bytes::with_capacity(n as usize);
rt::push_bytes(&mut low_in, got);
lower_ascii_into(&mut out, &low_in);
assert!(out.len() as u64 == n && &out == &low_in);
}
// Exercise all 256 byte values (0x00..=0xFF) across SIMD lanes.
let mut all_b: Bytes = Bytes::with_capacity(256);
for k in 0u64..256 {
rt::push_byte(&mut all_b, k as u8);
}
lower_ascii_into(&mut out, &all_b);
assert_eq!(out.len() as u64, 256);
let ag = &out[..];
for k in 0u64..256 {
let exp: u8 = if k >= 65 && k <= 90 {
(k + 32) as u8
} else {
k as u8
};
assert_eq!(ag[k as usize], exp);
}
Ok(())
});
}

#[test]
fn pure_fast_paths_has_seg_seq_in_glob_at_plain_try_ext_brace_match_and_sort_raw_items() {
rt::testing::check(|| {
assert!(!has_seg_seq_in(PathFlavor::Posix, b"cache", 0, 0, b"cache", 0, 5, b'e', CaseMode::Sensitive));
assert!(has_seg_seq_in(PathFlavor::Posix, b"p/cache", 0, 7, b"cache", 0, 5, b'e', CaseMode::Sensitive));
assert!(!has_seg_seq_in(PathFlavor::Posix, b"p/xcache", 0, 8, b"cache", 0, 5, b'e', CaseMode::Sensitive));
assert!(!has_seg_seq_in(PathFlavor::Posix, b"p/cachex", 0, 8, b"cache", 0, 5, b'e', CaseMode::Sensitive));
assert!(has_seg_seq_in(PathFlavor::Windows, b"p\\a\\b", 0, 5, b"a/b", 0, 3, b'b', CaseMode::Sensitive));
assert!(!has_seg_seq_in(PathFlavor::Posix, b"p\\a\\b", 0, 5, b"a/b", 0, 3, b'b', CaseMode::Sensitive));
assert!(has_seg_seq_in(PathFlavor::Posix, b"X/CACHE", 0, 7, b"Cache", 0, 5, b'e', CaseMode::Insensitive));
assert_eq!(classify_rule("**/cache/**", true).match_kind, MK_PATH_CONTAINS);
assert_eq!(classify_rule("**///**", true).match_kind, MK_GLOB);
assert!(!glob_at_plain(b"**///**", 0, b"a//b", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"**///**", 0, b"a///b", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain(b"**/a/**", 0, b"a", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"**/a/**", 0, b"x/a/y", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(matches!(try_ext_brace_match("*.min.{js,css}", 0, b"app.min.js", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.min.{js,css}", 0, b"x/app.min.js", 0, CaseMode::Sensitive, false), Some(false)));
assert!(matches!(try_ext_brace_match("*.min.{js,css}", 0, b"x/app.min.js", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.min.{js,css}", 0, b"APP.MIN.CSS", 0, CaseMode::Insensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{,js,}", 0, b"a.js", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{}", 0, b"a.", 0, CaseMode::Sensitive, true), None));
let mut slab: Bytes = Bytes::new();
let mut items: Vec<RawDirItem> = Vec::new();
let names: &[Str] = &[Str::lit("samepfx_09"), Str::lit("samepfx_02"), Str::lit("samepfx_00"), Str::lit("samepfx_"), Str::lit("samepfx_15"), Str::lit("samepfx_03"), Str::lit("samepfx_01"), Str::lit("samepfx_11"), Str::lit("samepfx_04"), Str::lit("samepfx_12"), Str::lit("samepfx_05"), Str::lit("samepfx_06"), Str::lit("samepfx_07"), Str::lit("samepfx_08"), Str::lit("samepfx_10"), Str::lit("samepfx_13"), Str::lit("samepfx_14"), Str::lit("samepfx_16"), Str::lit("samepfx_00"), Str::lit("a"), Str::lit("z")];
for i in 0u64..names.len() as u64 {
let nm = &names[i as usize];
let off: u64 = slab.len() as u64;
rt::push_bytes(&mut slab, nm.as_bytes());
items.push(RawDirItem { off: off as u32, len: nm.len() as u64 as u32, kind: FileKind::File, hidden: false, ino: i, meta: BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
}
sort_raw_items(&slab, &mut items);
let sv = &slab[..];
for i in 1u64..items.len() as u64 {
let a: RawDirItem = items[(i - 1) as usize];
let b: RawDirItem = items[i as usize];
let ord: Ordering = rt::bytes::cmp(&sv[a.off as u64 as usize..(a.off as u64 + a.len as u64) as usize], &sv[b.off as u64 as usize..(b.off as u64 + b.len as u64) as usize]);
assert!(!matches!(ord, Ordering::Greater));
if matches!(ord, Ordering::Equal) {
assert!(a.ino < b.ino);
}
}
// Anchored-brace quick-reject must keep unanchored variants when parent_rel[0] != fb.
let bx: Vec<Glob> = vec![Glob::parse("a{b,c/d}"), Glob::parse("foo{/,bar}")];
let mut bsc: EntryScratch = EntryScratch::new();
assert!(matches!(exclude_verdict_entry(&bx, b"sub", b"ab", EntryKind::File, &mut bsc), Some(true)));
bsc.reset();
assert!(matches!(exclude_verdict_entry(&bx, b"sub", b"foo", EntryKind::Dir, &mut bsc), Some(true)));
bsc.reset();
assert!(matches!(exclude_verdict_entry(&bx, b"sub", b"foobar", EntryKind::File, &mut bsc), Some(true)));
// try_ext_brace_match must enforce MAX_BRACE_VARIANTS (256 allowed, 257 left literal).
let s256: Str = Str::lit("*x{a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a}");
let s257: Str = Str::lit("*x{a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a}");
assert!(matches!(try_ext_brace_match(&s256, 0, b"xa", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match(&s257, 0, b"xa", 0, CaseMode::Sensitive, true), None));
assert!(!Glob::parse(&s257).matches("xa", EntryKind::File));
// 1-segment leading-slash POSIX paths (leaf == 1) must not use leaf[0] as the leading '/' hint.
if matches!(rt::path::host_flavor(), PathFlavor::Posix) {
let mut ig_sl: Ignore = Ignore::empty();
ig_sl.add("", "//*\n");
assert!(matches!(ig_sl.verdict("/x", EntryKind::File), Some(true)));
};
Ok(())
});
}

#[test]
fn perf_w2_skip_class_posix_lut_bytes_eq_ci_find_byte_ci_seg_end_bytes_try_ext_brace_match() {
rt::testing::check(|| {
// skip_class matches match_class_impl when a range endpoint is `[` before `:`
assert_eq!(skip_class(b"[0-[:alpha:]]", 0, 13), 12);
assert_eq!(skip_class(b"[0-[:alpha:]", 0, 12), 12);
assert_eq!(skip_class(b"[0-[:alpha:]/x]", 0, 15), 12);
assert_eq!(skip_class(b"[[:alpha:]-0]", 0, 13), 13);
assert_eq!(skip_class(b"[a-\\[:alpha:]]", 0, 14), 13);
assert_eq!(skip_class(b"[0-]", 0, 4), 4);
// POSIX class bitmask across all 14 classes, unknown names, case fold, and non-ASCII bytes
let cls_names: &[Str] = &[Str::lit("alnum"), Str::lit("alpha"), Str::lit("ascii"), Str::lit("blank"), Str::lit("cntrl"), Str::lit("digit"), Str::lit("graph"), Str::lit("lower"), Str::lit("print"), Str::lit("punct"), Str::lit("space"), Str::lit("upper"), Str::lit("word"), Str::lit("xdigit")];
for i in 0u64..cls_names.len() as u64 {
let nm = cls_names[i as usize].as_bytes();
assert_eq!(posix_class_mask(nm, CaseMode::Sensitive), (1u16 << i as u16));
}
assert_eq!(posix_class_mask(b"", CaseMode::Sensitive), 0);
assert_eq!(posix_class_mask(b"abc", CaseMode::Sensitive), 0);
assert_eq!(posix_class_mask(b"alnumx", CaseMode::Sensitive), 0);
assert_eq!(posix_class_mask(b"toolong", CaseMode::Sensitive), 0);
assert_eq!(posix_class_mask(b"lower", CaseMode::Insensitive), 0x0880);
assert_eq!(posix_class_mask(b"upper", CaseMode::Insensitive), 0x0880);
assert_eq!(posix_class_mask(b"digit", CaseMode::Insensitive), 0x0020);
assert_eq!((POSIX_LUT[0x41] & posix_class_mask(b"lower", CaseMode::Sensitive)), 0);
assert!((POSIX_LUT[0x41] & posix_class_mask(b"lower", CaseMode::Insensitive)) != 0);
assert!((POSIX_LUT[0x5f] & posix_class_mask(b"word", CaseMode::Sensitive)) != 0);
assert!((POSIX_LUT[0x5f] & posix_class_mask(b"punct", CaseMode::Sensitive)) != 0);
assert!((POSIX_LUT[0x09] & posix_class_mask(b"blank", CaseMode::Sensitive)) != 0);
assert!((POSIX_LUT[0x0a] & posix_class_mask(b"space", CaseMode::Sensitive)) != 0);
assert_eq!((POSIX_LUT[0x0a] & posix_class_mask(b"blank", CaseMode::Sensitive)), 0);
assert!((POSIX_LUT[0x7f] & posix_class_mask(b"cntrl", CaseMode::Sensitive)) != 0);
assert!((POSIX_LUT[0x66] & posix_class_mask(b"xdigit", CaseMode::Sensitive)) != 0);
assert_eq!((POSIX_LUT[0x67] & posix_class_mask(b"xdigit", CaseMode::Sensitive)), 0);
assert!(!glob_at_plain(b"[[:ascii:]]", 0, &[0x80], 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain(b"[[:print:]]", 0, &[0xff], 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"[![:ascii:]]", 0, &[0x80], 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"[[:lower:]]", 0, b"A", 0, CaseMode::Insensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"[[:upper:]]", 0, b"z", 0, CaseMode::Insensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"[0-[:alpha:]/x]", 0, b"5/x]", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(!glob_at_plain(b"[0-[:alpha:]/x]", 0, b"5", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_bytes("a{b,[0-[:alpha:]/x]}c", b"abc", CaseMode::Sensitive));
assert!(glob_at_bytes("a{b,[0-[:alpha:]/x]}c", b"a5/x]c", CaseMode::Sensitive));
assert!(glob_at_bytes("a{b,[0-[:alpha:]]}c", b"a5]c", CaseMode::Sensitive));
assert!(glob_at_plain(b"[[:alpha:]-0]", 0, b"Z", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"[[:alpha:]-0]", 0, b"-", 0, CaseMode::Sensitive, GlobstarMode::Double));
assert!(glob_at_plain(b"[[:alpha:]-0]", 0, b"0", 0, CaseMode::Sensitive, GlobstarMode::Double));
// bytes_eq_ci SIMD u8x16 window boundaries (15/16/17/31/32/33), tail mismatch, non-ASCII
let lens: &[u64] = &[0, 1, 15, 16, 17, 31, 32, 33, 48];
for &n in lens.iter() {
let mut a: Bytes = Bytes::with_capacity(n as usize);
let mut b: Bytes = Bytes::with_capacity(n as usize);
for j in 0u64..n {
let ch: u8 = 97 + (j % 26) as u8;
rt::push_byte(&mut a, ch);
rt::push_byte(&mut b, if (j & 1) == 0 {
ch - 32
} else {
ch
});
}
assert!(bytes_eq_ci(&a, 0, &b, 0, n));
if n > 0 {
let mut c: Bytes = rt::clone_vec(&b);
let last: u8 = c[(n - 1) as usize];
c.truncate((n - 1) as usize);
rt::push_byte(&mut c, if last == 97 || last == 65 {
98
} else {
97
});
assert!(!bytes_eq_ci(&a, 0, &c, 0, n));
}
}
assert!(!bytes_eq_ci(b"@@@@@@@@@@@@@@@@", 0, b"````````````````", 0, 16));
assert!(!bytes_eq_ci(&[0xc0; 16], 0, &[0xe0; 16], 0, 16));
// find_byte_ci and seg_end_bytes boundaries (15/16/17/31/32/33)
for &n in [15u64, 16u64, 17u64, 31u64, 32u64, 33u64, 65u64].iter() {
let mut buf: Bytes = Bytes::with_capacity(n as usize);
for _ in 0u64..(n - 1) {
rt::push_byte(&mut buf, 97);
}
rt::push_byte(&mut buf, 90); // 'Z'
assert_eq!(find_byte_ci(&buf, 0, n, 122, true), n - 1);
assert_eq!(find_byte_ci(&buf, 0, n, 122, false), n);
assert_eq!(find_byte_ci(&buf, 0, n, 90, false), n - 1);
assert_eq!(seg_end_bytes(&buf, 0), n);
buf.truncate((n - 1) as usize);
rt::push_byte(&mut buf, 47);
assert_eq!(seg_end_bytes(&buf, 0), n - 1);
}
// try_ext_brace_match: trailing comma, all-empty, UTF-8 >= 0x80, SIMD boundaries, open=250/251
assert!(matches!(try_ext_brace_match("*.{a,,b}", 0, b"foo.a,", 0, CaseMode::Sensitive, true), Some(false)));
assert!(matches!(try_ext_brace_match("*.{,,,}", 0, b"foo,", 0, CaseMode::Sensitive, true), None));
assert!(matches!(try_ext_brace_match("*.{,,,}", 0, b"foo.a", 0, CaseMode::Sensitive, true), None));
assert!(matches!(try_ext_brace_match("*.{caf\u{00e9},rs,go,ts,tsx,js,jsx,blood,md,txt}", 0, "x.caf\u{00e9}".as_bytes(), 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{caf\u{00e9},rs,go,ts,tsx,js,jsx,blood,md,txt}", 0, "x.caf\u{00c9}".as_bytes(), 0, CaseMode::Insensitive, true), Some(false)));
assert!(matches!(try_ext_brace_match("*{x,y}", 0, b"abx", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{a,b}", 0, b"z.a", 0, CaseMode::Sensitive, true), Some(true)));
assert!(matches!(try_ext_brace_match("*.{a,b}", 0, b"za", 0, CaseMode::Sensitive, true), Some(false)));
let mut p250: Str = Str::with_capacity(260);
p250.push_str("*");
for _ in 0u64..249 {
p250.push_str("p");
}
p250.push_str("{ok,no}");
let mut t250: Str = Str::with_capacity(260);
t250.push_str("zz");
for _ in 0u64..249 {
t250.push_str("p");
}
t250.push_str("ok");
assert!(matches!(try_ext_brace_match(&p250, 0, t250.as_bytes(), 0, CaseMode::Sensitive, true), Some(true)));
let p251: Str = rt::str_concat("*p", &p250[1..p250.len()]);
let t251: Str = rt::str_concat("zzp", &t250[2..t250.len()]);
assert!(matches!(try_ext_brace_match(&p251, 0, t251.as_bytes(), 0, CaseMode::Sensitive, true), Some(true)));
Ok(())
});
}

#[test]
fn perf_w2_partitioned_general_simd_buckets_rewind_and_raw_utf_8() {
rt::testing::check(|| {
let mut ig: Ignore = Ignore::empty();
let m0: (u64, u64) = ig.mark();
// Populate > 32 gen_fb and gen_lb rules, > 8 gen_nc and gen_pc rules, plus gen_pf and gen_rest
let mut body: Str = Str::with_capacity(4096);
for i in 0u64..35 {
body.push_str(&rt::text(&[&"p", &i, &"_*\n*_s", &i, &"\n"]));
}
for i in 0u64..10 {
body.push_str(&rt::text(&[&"*_mid", &i, &"_*\n**/dir", &i, &"/**\n"]));
}
body.push_str("build/out/**\ndist/rel/**\n[0-9]rest\n");
ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, body.as_bytes(), Tier::Gitignore);
assert_eq!(ig.gen_fb.idxs.len() as u64, 35);
assert_eq!(ig.gen_lb.idxs.len() as u64, 35);
assert_eq!(ig.gen_nc.idxs.len() as u64, 10);
assert_eq!(ig.gen_pc.idxs.len() as u64, 10);
assert_eq!(ig.gen_pf.idxs.len() as u64, 2);
assert_eq!(ig.gen_rest.len() as u64, 1);
// Hit first, SIMD-boundary (15/16/31/32), and last rule in each bucket (explicit Posix flavor)
let mut sc: EntryScratch = EntryScratch::new();
for &i in [0u64, 15u64, 16u64, 31u64, 32u64, 34u64].iter() {
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"src", rt::text(&[&"p", &i, &"_hit"]).as_bytes(), EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"src", rt::text(&[&"hit_s", &i]).as_bytes(), EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
}
for &i in [0u64, 3u64, 4u64, 7u64, 8u64, 9u64].iter() {
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"src", rt::text(&[&"x_mid", &i, &"_y"]).as_bytes(), EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, rt::text(&[&"a/dir", &i, &"/b"]).as_bytes(), b"f.txt", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
}
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"src", b"7rest", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
// parent_rel == "" with embedded slash hits MK_PATH_PREFIX; MK_PATH_CONTAINS checks parent_rel
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"", b"build/out/a.o", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"", b"x/dir5/a.o", EntryKind::File, false, &mut sc, PathFlavor::Posix), None));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"x/dir5", b"a.o", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
// Case-insensitive partition hit
let mut igi: Ignore = Ignore::empty();
igi.set_fold(CaseMode::Insensitive);
igi.add("", "p16_*\n*_s16\n*_mid4_*\n**/dir4/**\nbuild/out/**\n");
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&igi, b"src", b"P16_X", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&igi, b"src", b"X_S16", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&igi, b"src", b"X_MID4_Y", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&igi, b"A/DIR4", b"f", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&igi, b"BUILD/OUT", b"f", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
// Partial rewind and full rewind truncate all 6 partitioned buckets
let m1: (u64, u64) = ig.mark();
ig.add("sub", "extra_*\n*_end\n*_z_*\n**/q/**\n!p0_hit\n");
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"sub", b"p0_hit", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, false))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&ig, b"sub", b"extra_1", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
ig.rewind(m1);
assert_eq!(ig.gen_fb.idxs.len() as u64, 35);
assert_eq!(ig.gen_lb.idxs.len() as u64, 35);
assert_eq!(ig.gen_nc.idxs.len() as u64, 10);
assert_eq!(ig.gen_pc.idxs.len() as u64, 10);
ig.rewind(m0);
assert_eq!(ig.gen_fb.idxs.len() as u64, 0);
assert_eq!(ig.gen_lb.idxs.len() as u64, 0);
assert_eq!(ig.gen_pf.idxs.len() as u64, 0);
assert_eq!(ig.gen_nc.idxs.len() as u64, 0);
assert_eq!(ig.gen_pc.idxs.len() as u64, 0);
assert_eq!(ig.gen_rest.len() as u64, 0);
assert_eq!(ig.max_tier, 0);
// Mixed valid + invalid UTF-8 with BOM via add_bytes_tiered_raw updates max_tier and rewinds cleanly
let mut raw_ig: Ignore = Ignore::empty();
let mut raw_bytes: Bytes = Bytes::new();
rt::push_bytes(&mut raw_bytes, &[0xef, 0xbb, 0xbf]);
rt::push_bytes(&mut raw_bytes, "ok.tmp\n".as_bytes());
rt::push_bytes(&mut raw_bytes, &[98, 97, 100, 0xff, 10]);
raw_ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &raw_bytes, Tier::FdIgnore);
assert_eq!(raw_ig.max_tier, 5);
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&raw_ig, b"", b"ok.tmp", EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
sc.reset();
assert!(matches!(ignore_verdict_ranked_entry(&raw_ig, b"", &[98, 97, 100, 0xff], EntryKind::File, false, &mut sc, PathFlavor::Posix), Some((_, true))));
raw_ig.rewind((0, 0));
assert_eq!(raw_ig.max_tier, 0);
Ok(())
});
}

#[test]
fn perf_w2_heapsort_fallback_and_digbank_bank_publish_recycling() {
rt::testing::check(|| {
// Direct heapsort fallback (sift_down_keys) preserves lexicographic order and tie stability
let mut slab: Bytes = Bytes::new();
let mut items: Vec<RawDirItem> = Vec::new();
let vals: &[Str] = &[Str::lit("delta"), Str::lit("alpha"), Str::lit("charlie"), Str::lit("alpha"), Str::lit("bravo"), Str::lit("echo"), Str::lit("alpha"), Str::lit("foxtrot")];
let mut kv_vec: Vec<SortKey> = Vec::new();
for i in 0u64..vals.len() as u64 {
let s: Str = vals[i as usize].clone();
let off: u64 = slab.len() as u64;
rt::push_bytes(&mut slab, s.as_bytes());
items.push(RawDirItem { off: off as u32, len: s.len() as u64 as u32, kind: FileKind::File, hidden: false, ino: i, meta: BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
kv_vec.push(SortKey { prefix: prefix_be8(&slab, off, s.len() as u64), idx: i as u32 });
}
let n: u64 = kv_vec.len() as u64;
let kv = &mut kv_vec[..n as usize];
let iv_ro = &items[..];
let mut s: u64 = n >> 1u64;
while s > 0 {
s -= 1;
sift_down_keys(&slab, iv_ro, kv, s, n);
}
let mut e: u64 = n;
while e > 1 {
e -= 1;
swap_key(kv, 0, e);
sift_down_keys(&slab, iv_ro, kv, 0, e);
}
assert!(kv[0].idx == 1 && kv[1].idx == 3 && kv[2].idx == 6);
assert!(kv[3].idx == 4 && kv[4].idx == 2 && kv[5].idx == 0);
assert!(kv[6].idx == 5 && kv[7].idx == 7);
// DigBank bank_publish recycling and init_refs == 0 without hold Vec
let mut bank: DigBank = DigBank::new();
let id1: u64 = bank_publish(&mut bank, DirIgnore::root(true), 1, 0);
assert_eq!(bank.live_slots(), 1);
let id2: u64 = bank_publish(&mut bank, DirIgnore::root(false), 0, id1);
assert!(id2 == 0 && bank.live_slots() == 0);
let id3: u64 = bank_publish(&mut bank, DirIgnore::root(true), 2, 0);
assert_eq!(bank.live_slots(), 1);
let id4: u64 = bank_publish(&mut bank, DirIgnore::root(false), 1, id3);
assert_eq!(bank.live_slots(), 2);
let _ = bank.take(id3);
let _ = bank.take(id4);
assert_eq!(bank.live_slots(), 0);
Ok(())
});
}

pub(crate) fn dig_with_tiered_rule(pat: &str, tier: Tier) -> DirIgnore {
let mut ig: Ignore = Ignore::empty();
ig.add_tiered("", BaseKind::UnderRoot, pat, tier);
DirIgnore { in_repo: true, hide_root_git: false, ig_slot: vec![ig] }
}

pub(crate) fn make_linux_dirent(ino_lo: u8, rl: u16, dtype: u8, tail: &[u8]) -> Bytes {
let mut buf: Bytes = Bytes::with_capacity(19 + tail.len());
rt::push_byte(&mut buf, ino_lo);
rt::push_bytes(&mut buf, &[0u8; 15]);
rt::push_byte(&mut buf, (rl & 0xff) as u8);
rt::push_byte(&mut buf, (rl >> 8u16) as u8);
rt::push_byte(&mut buf, dtype);
rt::push_bytes(&mut buf, tail);
buf
}

pub(crate) fn linux_chunk_rc(dir: &DirFd, cfg: RawListConfig, buf: &Bytes, filled: u64) -> i32 {
let mut st: CStat = rt::sys::zero_stat();
let mut dm: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut names: Bytes = Bytes::new();
let mut items: Vec<RawDirItem> = Vec::new();
match 'try_189: {
match list_dir_linux_chunk(dir, cfg, |_leaf| true, buf, filled, &mut st, &mut dm, &mut names, &mut items) { Ok(v) => v, Err(e) => break 'try_189 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, }
}

pub(crate) fn check_sift_case(vals: &[Str], want: &[u32]) {
let mut slab: Bytes = Bytes::new();
let mut items: Vec<RawDirItem> = Vec::new();
let mut kv_vec: Vec<SortKey> = Vec::new();
for i in 0u64..vals.len() as u64 {
let s: Str = vals[i as usize].clone();
let off: u64 = slab.len() as u64;
rt::push_bytes(&mut slab, s.as_bytes());
items.push(RawDirItem { off: off as u32, len: s.len() as u64 as u32, kind: FileKind::File, hidden: false, ino: i, meta: BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
kv_vec.push(SortKey { prefix: prefix_be8(&slab, off, s.len() as u64), idx: i as u32 });
}
let n: u64 = kv_vec.len() as u64;
let kv = &mut kv_vec[..n as usize];
let iv_ro = &items[..];
if n <= 1 {
sift_down_keys(&slab, iv_ro, kv, 0, n);
}
let mut s: u64 = n >> 1u64;
while s > 0 {
s -= 1;
sift_down_keys(&slab, iv_ro, kv, s, n);
}
let mut e: u64 = n;
while e > 1 {
e -= 1;
swap_key(kv, 0, e);
sift_down_keys(&slab, iv_ro, kv, 0, e);
}
for i in 0u64..n {
assert_eq!(kv[i as usize].idx, want[i as usize]);
}
sort_raw_items(&slab, &mut items);
for i in 0u64..n {
assert_eq!(items[i as usize].ino, want[i as usize] as u64);
}
}

#[test]
fn perf_w2_r2_rootignore_entry_verdict_max_tier_update_sites_and_rewind() {
rt::testing::check(|| {
let mut sc: EntryScratch = EntryScratch::new();
let dig_git: DirIgnore = dig_with_tiered_rule("*.tmp\n", Tier::Gitignore);
let dig_rg: DirIgnore = dig_with_tiered_rule("*.tmp\n", Tier::Rgignore);
let dig_ig_pos: DirIgnore = dig_with_tiered_rule("*.tmp\n", Tier::Ignore);
let dig_ig_neg: DirIgnore = dig_with_tiered_rule("!x.tmp\n", Tier::Ignore);
let dig_other_rg: DirIgnore = dig_with_tiered_rule("*.other\n", Tier::Rgignore);
let dig_empty: DirIgnore = DirIgnore::root(true);
// 1. Update site A: Ignore.push_rule (UTF-8 only, 0 raw_rules).
let mut ig_utf8: Ignore = Ignore::empty();
assert_eq!(ig_utf8.max_tier, 0);
ig_utf8.add_tiered("", BaseKind::UnderRoot, "!x.tmp\n", Tier::Ignore);
assert!(ig_utf8.rules.len() == 1 && ig_utf8.raw_rules.is_empty() && ig_utf8.max_tier == 3);
let mut ri_utf8: RootIgnore = RootIgnore { root: ig_utf8, global: Ignore::empty(), custom: Ignore::empty(), in_repo: true, custom_on: true, custom_fold: false };
// Root tier 3 (.ignore) beats dig tier 2 (.gitignore); stale max_tier would early-exit Some(true).
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_git, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(false)));
// Tie (dv.0 == root.max_tier == 3): dig wins both polarities.
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_ig_pos, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(true)));
let mut ri_tie: RootIgnore = RootIgnore::empty();
ri_tie.in_repo = true;
ri_tie.root.add_tiered("", BaseKind::UnderRoot, "*.tmp\n", Tier::Ignore);
sc.reset();
assert!(matches!(ri_tie.entry_verdict(&dig_ig_neg, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(false)));
// Higher dig tier (dv.0 > root.max_tier): dig tier 4 beats root tier 3.
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(true)));
// Fallthrough: root.max_tier == 5 (unrelated rule) skips early exit, yet dv.0 (4) >= rv.0 (3) keeps dig.
let m_before_fd: (u64, u64) = ri_utf8.root.mark();
ri_utf8.root.add_tiered("", BaseKind::UnderRoot, "unrelated.fd\n", Tier::FdIgnore);
assert_eq!(ri_utf8.root.max_tier, 5);
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(true)));
// Public-API tier-4 vs tier-5 precedence: root tier 5 (FdIgnore) beats dig tier 4 (Rgignore) and tier 2 (Gitignore).
ri_utf8.root.add_tiered("", BaseKind::UnderRoot, "!x.tmp\n", Tier::FdIgnore);
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(false)));
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_git, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(false)));
// Snapshot rewind lowers max_tier from 5 back to 3; dig tier 4 wins again.
ri_utf8.root.rewind(m_before_fd);
assert_eq!(ri_utf8.root.max_tier, 3);
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(true)));
// Unmatched high-tier dig (d_ver is None) must still consult lower-tier root.
sc.reset();
assert!(matches!(ri_utf8.entry_verdict(&dig_other_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc), Some(false)));
// 2. Update site B: Ignore.add_raw_line_range (raw invalid-UTF-8 only, 0 UTF-8 rules).
let raw_rule3: Bytes = raw_byte_name("!x", 0xff, ".tmp\n");
let raw_name3: Bytes = raw_byte_name("x", 0xff, ".tmp");
let mut ig_raw: Ignore = Ignore::empty();
ig_raw.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &raw_rule3, Tier::Ignore);
assert!(ig_raw.rules.is_empty() && ig_raw.raw_rules.len() == 1 && ig_raw.max_tier == 3);
let mut ri_raw: RootIgnore = RootIgnore { root: ig_raw, global: Ignore::empty(), custom: Ignore::empty(), in_repo: true, custom_on: true, custom_fold: false };
sc.reset();
assert!(matches!(ri_raw.entry_verdict(&dig_git, b"sub", &raw_name3, EntryKind::File, &mut sc), Some(false)));
let raw_rule5: Bytes = raw_byte_name("!y", 0xff, ".tmp\n");
let raw_name5: Bytes = raw_byte_name("y", 0xff, ".tmp");
ri_raw.root.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &raw_rule5, Tier::FdIgnore);
assert!(ri_raw.root.rules.is_empty() && ri_raw.root.raw_rules.len() == 2 && ri_raw.root.max_tier == 5);
sc.reset();
assert!(matches!(ri_raw.entry_verdict(&dig_rg, b"sub", &raw_name5, EntryKind::File, &mut sc), Some(false)));
// 3. Rewind with at_base > 0 && at_rule == 0 && i > 64: clears exact/ext/general while keeping base-0 raw rule and max_tier.
let keep_rule: Bytes = raw_byte_name("!keep", 0xff, ".raw\n");
let keep_name: Bytes = raw_byte_name("keep", 0xff, ".raw");
let drop_rule: Bytes = raw_byte_name("drop", 0xff, ".raw\n");
let drop_name: Bytes = raw_byte_name("drop", 0xff, ".raw");
let mut ig_rw: Ignore = Ignore::empty();
ig_rw.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &keep_rule, Tier::Ignore);
let m_raw: (u64, u64) = ig_rw.mark();
assert!(m_raw.0 == 1 && m_raw.1 == 0 && ig_rw.raw_rules.len() == 1 && ig_rw.max_tier == 3);
let mut bulk: Str = Str::with_capacity(2048);
for k in 0u64..30 {
bulk.push_str(&rt::text(&[&"ex", &k, &"\n*.e", &k, &"\n"]));
}
for k in 0u64..10 {
bulk.push_str(&rt::text(&[&"gp", &k, &"_*\n"]));
}
ig_rw.add_tiered("", BaseKind::UnderRoot, &bulk, Tier::FdIgnore);
ig_rw.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &drop_rule, Tier::FdIgnore);
assert!(ig_rw.rules.len() == 70 && ig_rw.raw_rules.len() == 2 && ig_rw.max_tier == 5);
assert!(ig_rw.exact.len() == 30 && ig_rw.ext.len() == 30 && ig_rw.gen_fb.idxs.len() == 10);
ig_rw.rewind(m_raw);
assert!(ig_rw.bases.len() == 1 && ig_rw.rules.is_empty() && ig_rw.raw_rules.len() == 1);
assert_eq!(ig_rw.max_tier, 3);
assert!(ig_rw.exact.len() == 0 && ig_rw.ext.len() == 0 && ig_rw.general.is_empty() && ig_rw.gen_fb.idxs.is_empty());
assert!(ig_rw.exact_files == 0 && ig_rw.ext_files == 0 && ig_rw.general_files == 0);
let dig_raw_git: DirIgnore = dig_with_tiered_rule("*.raw\n", Tier::Gitignore);
let ri_rw: RootIgnore = RootIgnore { root: ig_rw, global: Ignore::empty(), custom: Ignore::empty(), in_repo: true, custom_on: true, custom_fold: false };
sc.reset();
assert!(matches!(ri_rw.entry_verdict(&dig_raw_git, b"sub", &keep_name, EntryKind::File, &mut sc), Some(false)));
sc.reset();
assert!(matches!(ri_rw.entry_verdict(&dig_empty, b"", b"ex0", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(ri_rw.entry_verdict(&dig_empty, b"", b"a.e0", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(ri_rw.entry_verdict(&dig_empty, b"", b"gp0_x", EntryKind::File, &mut sc), None));
sc.reset();
assert!(matches!(ri_rw.entry_verdict(&dig_empty, b"", &drop_name, EntryKind::File, &mut sc), None));
// 4. Synthetic mid-base rewind exercises rebuild_filters for both raw_rules (with i > 64) and UTF-8 meta.
let mut mixed0: Bytes = Bytes::new();
rt::push_bytes(&mut mixed0, "seed.tmp\n".as_bytes());
rt::push_bytes(&mut mixed0, &keep_rule);
let mut ig_rb: Ignore = Ignore::empty();
ig_rb.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &mixed0, Tier::Ignore);
assert!(ig_rb.rules.len() == 1 && ig_rb.raw_rules.len() == 1 && ig_rb.max_tier == 3);
ig_rb.add_tiered("", BaseKind::UnderRoot, &bulk, Tier::FdIgnore);
assert!(ig_rb.rules.len() == 71 && ig_rb.max_tier == 5);
ig_rb.rewind((1, 0));
assert!(ig_rb.rules.is_empty() && ig_rb.raw_rules.len() == 1 && ig_rb.max_tier == 3);
let mut ig_rb_u: Ignore = Ignore::empty();
ig_rb_u.add_tiered("", BaseKind::UnderRoot, "a.tmp\nb.tmp\n", Tier::Gitignore);
ig_rb_u.add_tiered("", BaseKind::UnderRoot, "c.tmp\n", Tier::FdIgnore);
assert_eq!(ig_rb_u.max_tier, 5);
ig_rb_u.rewind((1, 1));
assert!(ig_rb_u.rules.len() == 1 && ig_rb_u.max_tier == 2);
ig_rb_u.rewind((0, 0));
assert_eq!(ig_rb_u.max_tier, 0);
Ok(())
});
}

#[test]
fn perf_w2_r2_sift_down_keys_n_0_3_qsort_depth_0_fallback_and_sort_raw_items() {
rt::testing::check(|| {
check_sift_case(&[], &[]);
check_sift_case(&[Str::lit("only")], &[0]);
check_sift_case(&[Str::lit("a"), Str::lit("b")], &[0, 1]);
check_sift_case(&[Str::lit("b"), Str::lit("a")], &[1, 0]);
check_sift_case(&[Str::lit("eq"), Str::lit("eq")], &[0, 1]);
check_sift_case(&[Str::lit("a"), Str::lit("b"), Str::lit("c")], &[0, 1, 2]);
check_sift_case(&[Str::lit("a"), Str::lit("c"), Str::lit("b")], &[0, 2, 1]);
check_sift_case(&[Str::lit("b"), Str::lit("a"), Str::lit("c")], &[1, 0, 2]);
check_sift_case(&[Str::lit("b"), Str::lit("c"), Str::lit("a")], &[2, 0, 1]);
check_sift_case(&[Str::lit("c"), Str::lit("a"), Str::lit("b")], &[1, 2, 0]);
check_sift_case(&[Str::lit("c"), Str::lit("b"), Str::lit("a")], &[2, 1, 0]);
check_sift_case(&[Str::lit("b"), Str::lit("a"), Str::lit("a")], &[1, 2, 0]);
check_sift_case(&[Str::lit("a"), Str::lit("b"), Str::lit("a")], &[0, 2, 1]);
check_sift_case(&[Str::lit("a"), Str::lit("a"), Str::lit("a")], &[0, 1, 2]);
// qsort_keys returns false at depth == 0 for n > 20; heapsort fallback finishes sorting deterministically.
let mut slab21: Bytes = Bytes::new();
let mut items21: Vec<RawDirItem> = Vec::new();
let mut kv21_vec: Vec<SortKey> = Vec::new();
for i in 0u64..21 {
let ch: u8 = 117 - (i / 3) as u8;
let off: u64 = slab21.len() as u64;
rt::push_bytes(&mut slab21, "samepfx_".as_bytes());
rt::push_byte(&mut slab21, ch);
items21.push(RawDirItem { off: off as u32, len: 9, kind: FileKind::File, hidden: false, ino: i, meta: BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
kv21_vec.push(SortKey { prefix: prefix_be8(&slab21, off, 9), idx: i as u32 });
}
let kv21 = &mut kv21_vec[..21];
let iv21 = &items21[..];
assert!(!qsort_keys(&slab21, iv21, kv21, 0, 21, 0));
let mut s21: u64 = 21u64 >> 1u64;
while s21 > 0 {
s21 -= 1;
sift_down_keys(&slab21, iv21, kv21, s21, 21);
}
let mut e21: u64 = 21;
while e21 > 1 {
e21 -= 1;
swap_key(kv21, 0, e21);
sift_down_keys(&slab21, iv21, kv21, 0, e21);
}
let sv21 = &slab21[..];
for i in 1u64..21 {
assert!(key_lt(sv21, iv21, kv21[(i - 1) as usize], kv21[i as usize]));
}
sort_raw_items(sv21, &mut items21);
for i in 0u64..21 {
assert_eq!(items21[i as usize].ino, kv21[i as usize].idx as u64);
}
Ok(())
});
}

pub(crate) fn check_skip_closed(p: &str, probe: u8, want: u64) {
assert_eq!(skip_class(p.as_bytes(), 0, p.len() as u64), want);
assert!((match match_class_impl(p.as_bytes(), 0, p.len() as u64, probe, CaseMode::Sensitive, false) {
ClassStep::Matched(next) => next == want,
_ => false,
}));
}

#[test]
fn perf_w2_r2_skip_class_parity_on_dash_bracket_and_posix_class_cases() {
rt::testing::check(|| {
// **/a/[0-[:alpha:]/b]: range endpoint `[` closes the class at index 16 (next 17), before `/b]`.
let pat: Str = Str::lit("**/a/[0-[:alpha:]/b]");
assert_eq!(skip_class(pat.as_bytes(), 5, pat.len() as u64), 17);
assert_eq!(pat_seg_end(pat.as_bytes(), 5), 17);
assert_eq!(pat_leaf_start(&pat, 0), 18);
assert!(glob_at_bytes(&pat, b"x/a/5/b]", CaseMode::Sensitive));
assert!(!glob_at_bytes(&pat, b"x/a/5/b", CaseMode::Sensitive));
assert!(!glob_at_bytes(&pat, b"x/a/5", CaseMode::Sensitive));
let g: Glob = Glob::parse(&pat);
assert!(g.matches("x/a/5/b]", EntryKind::File));
assert!(!g.matches("x/a/5/b", EntryKind::File));
assert!(!g.matches("x/a/5", EntryKind::File));
let mut ig: Ignore = Ignore::empty();
ig.add("", "[0-[:alpha:]/b]\n");
assert!(matches!(ig.verdict("5/b]", EntryKind::File), Some(true)));
assert!(matches!(ig.verdict("sub/5/b]", EntryKind::File), None));
assert!(matches!(ig.verdict("5/b", EntryKind::File), None));
// Verify skip_class agrees with match_class_impl across range-ending `[`, escapes, and unclosed forms.
check_skip_closed("[0-[:alpha:]]", 53, 12);
check_skip_closed("[0-[:alpha:]", 53, 12);
check_skip_closed("[0-[:alpha:]/x]", 53, 12);
check_skip_closed("[0-[:alpha:]/b]", 53, 12);
check_skip_closed("[0-[:digit:]/x]", 53, 12);
check_skip_closed("[!0-[:digit:]/x]", 122, 13);
check_skip_closed("[^0-[:alpha:]]", 122, 13);
check_skip_closed("[--[:alpha:]]", 48, 12);
check_skip_closed("[--[:alpha:]/b]", 48, 12);
check_skip_closed("[0-[::]]", 53, 7);
check_skip_closed("[[:alpha:]-z]", 90, 13);
check_skip_closed("[]-a]", 95, 5);
check_skip_closed("[!-a]", 122, 5);
check_skip_closed("[a-b-c]", 99, 7);
// Inverted ranges still close at the same index (match_class_impl returns NoMatch, not Literal).
assert_eq!(skip_class(b"[a-\\]]", 0, 6), 6);
assert!(matches!(match_class_impl(b"[a-\\]]", 0, 6, 97, CaseMode::Sensitive, false), ClassStep::NoMatch));
assert_eq!(skip_class(b"[a-\\\\]", 0, 6), 6);
assert!(matches!(match_class_impl(b"[a-\\\\]", 0, 6, 97, CaseMode::Sensitive, false), ClassStep::NoMatch));
// Unclosed classes return open + 1 and ClassStep.Literal.
let unclosed: &[Str] = &[Str::lit("[a-\\"), Str::lit("[a-"), Str::lit("[0-[")];
for i in 0u64..unclosed.len() as u64 {
let u = &unclosed[i as usize];
assert_eq!(skip_class(u.as_bytes(), 0, u.len() as u64), 1);
assert!(matches!(match_class_impl(u.as_bytes(), 0, u.len() as u64, 97, CaseMode::Sensitive, false), ClassStep::Literal));
}
Ok(())
});
}

#[test]
fn perf_w2_r2_list_dir_linux_chunk_malformed_framing_and_boundary_records() {
rt::testing::check(|| {
let dir: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_203__ = 'defer_203: {
let cfg: RawListConfig = RawListConfig { scan_ignore_dots: true, sort_entries: false, drop_hidden: false, files_and_dirs_only: false, drop_hidden_dirs: false, nul_terminate: false, filter_files: false, follow: false, want_meta: false };
let mut st: CStat = rt::sys::zero_stat();
// Malformed inputs that must fail with EINVAL (d_type != 0 avoids fstatat on dir).
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 21, 8, &[97, 0]), 22), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 20, 8, &[97, 0]), 20), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 19, 8, &[97, 0]), 21), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 20, 8, &[97, 0]), 21), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 24, 8, &[97, 0, 0]), 22), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 21, 8, &[0, 0]), 21), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 21, 4, &[46, 46]), 21), libc::EINVAL);
assert_eq!(linux_chunk_rc(&dir, cfg, &make_linux_dirent(1, 24, 8, &[97, 98, 99, 100, 101]), 24), libc::EINVAL);
// Empty chunk (filled == 0) succeeds.
assert_eq!(linux_chunk_rc(&dir, cfg, &Bytes::new(), 0), 0);
// Valid rl == 21 "." and rl == 22 ".." are skipped; rl == 21 "a" is emitted; ".ignore" records DirMeta.
let mut chunk: Bytes = make_linux_dirent(1, 21, 4, &[46, 0]);
let rec_dotdot: Bytes = make_linux_dirent(2, 22, 4, &[46, 46, 0]);
let rec_a: Bytes = make_linux_dirent(42, 21, 8, &[97, 0]);
let rec_ig: Bytes = make_linux_dirent(7, 27, 8, &[46, 105, 103, 110, 111, 114, 101, 0]);
rt::push_bytes(&mut chunk, &rec_dotdot);
rt::push_bytes(&mut chunk, &rec_a);
rt::push_bytes(&mut chunk, &rec_ig);
let mut dm1: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut names1: Bytes = Bytes::new();
let mut items1: Vec<RawDirItem> = Vec::new();
let cfg_hide: RawListConfig = RawListConfig { scan_ignore_dots: true, sort_entries: false, drop_hidden: true, files_and_dirs_only: false, drop_hidden_dirs: false, nul_terminate: false, filter_files: false, follow: false, want_meta: false };
match list_dir_linux_chunk(&dir, cfg_hide, |_leaf| true, &chunk, chunk.len() as u64, &mut st, &mut dm1, &mut names1, &mut items1) { Ok(v) => v, Err(e) => break 'defer_203 Err(e.into()) };
assert!(dm1.has_ignore);
assert_eq!(items1.len() as u64, 1);
assert_eq!(items1[0].ino, 42);
assert!(matches!(items1[0].kind, FileKind::File));
let s0: u64 = items1[0].off as u64;
let e0: u64 = s0 + items1[0].len as u64;
assert!(&names1[s0 as usize..e0 as usize] == b"a");
Ok(())
};
let _ = rt::DirFd::into_raw(dir);
end_203__
});
}

pub struct IgnoreOpenFaultFs {
suffix: Str,
code: i32,
}
impl IgnoreOpenFaultFs {
pub fn provide(suffix: Str, code: i32) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { suffix, code });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for IgnoreOpenFaultFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
/// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
/// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
/// have grown.
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
/// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
/// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
/// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
/// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
/// mode bits; creating a new file uses mode `0600` masked by `umask`.
///
/// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
/// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
/// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
/// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
/// [[std.os.SyncMode]] control.
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
/// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
/// by name.
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
/// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
/// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
/// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
/// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
/// spells the same guarantee for code where the `lstat` answer is the point.
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
/// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
/// A caller can compare its file_id with the path's without closing the descriptor.
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
/// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
/// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
/// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
/// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
/// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
/// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
/// Resolves `path` against the working directory, expanding symbolic links and folding `.`
/// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
/// path or a missing component before `..` fails `NotFound`, a non-directory parent
/// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
/// or a link in its final component ends in a separator or a `.` component, resolving
/// an existing non-directory fails `NotDir`.
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
/// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
/// entry, or a parent that is no directory, answers `false`; any other failure fails.
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
/// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
/// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
/// symlink and never following it. A `path` that is already gone is done, not a failure.
/// When removing an entry inside a directory fails, `IoError.path` names that entry.
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
if path.ends_with(&*self.suffix) {
return Err(rt::sys::io_of(self.code, path));
}
rt::sys::fs::open(path, how)
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
/// Writes all of `bytes` to `fd`.
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
/// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
/// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
/// request replaces the previous whole-file mode for the same open file description; repeating
/// a held mode does not stack another lock. Conversion between shared and exclusive need not be
/// atomic: on Linux and Windows the previous lock may be released before the new mode is
/// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
/// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
/// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
/// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
/// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
/// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
/// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
/// holds it.
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
/// The size in bytes of the file open as `fd` (`fstat`).
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
/// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
/// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
/// fewer than `len` only at end of file. A failure leaves `into` as it was.
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
/// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
/// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
/// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
/// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
/// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
/// extension reads back as zeros.
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
/// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
/// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
/// deterministic `(0, 0)` on virtual or simulated filesystems.
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
/// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
/// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
/// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
/// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
/// in-memory or simulated layers whose descriptors are not kernel file descriptors.
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
/// Whether the caller may create, write, rename and remove entries directly beneath
/// this directory and its pinned subdirectories using native descriptor-relative calls.
/// A reopened directory must match the still-open `dir` by file identity. Forwarding
/// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
/// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
/// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
/// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
/// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
/// Appends the whole file at lossless `OsPath` `path` to `into`.
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
/// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
/// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
/// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
/// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
/// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
/// Atomically renames lossless `OsPath` `from` over `to`.
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
/// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
/// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
/// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
/// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
/// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
/// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
/// Maps the regular file already open as `fd` read-only over that descriptor, without
/// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
/// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
/// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
/// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
/// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
/// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
/// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
/// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
/// EOF). On [[std.sys.SystemFs]], the single read requests
/// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
/// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
/// stream), reusing existing spare capacity without allocating when it already covers the
/// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
/// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
/// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
/// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
/// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
/// discard unread bytes from a non-seekable stream.
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
/// Atomically exchanges the directory entries at `from` and `to` without following a trailing
/// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
/// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
/// and may differ in kind (for example a regular file and a directory, or a file and a
/// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
/// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
/// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
/// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
/// override this op fail `std.os.ENOTSUP`.
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
/// Sets access and modification timestamps on `path`, following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
/// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
/// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
/// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
/// Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
/// Sets access and modification timestamps on `path` without following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
/// do not override this op.
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
/// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
/// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
/// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
/// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn optional_ignore_files_skip_eperm_silently_in_walk_and_raw_errno_to_read_res() {
rt::testing::check(|| {
assert!(matches!(errno_to_read_res(libc::EPERM, true, false), ReadFileRes::Skip));
assert!(matches!(errno_to_read_res(libc::EPERM, false, false), ReadFileRes::Err));
assert!(matches!(errno_to_read_res(libc::EIO, true, false), ReadFileRes::Err));
{
let _layer_207 = rt::sys::SystemEnv::provide();
let _layer_208 = rt::sys::SystemFs::provide();

let td = rt::TempDir::with_prefix("walk_ignore_eperm")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = rt::TempDir::path(td);
rt::sys::fs::make_dir_all(&rt::path::join(&root, ".git/info"))?;
rt::sys::fs::write(&rt::path::join(&root, ".git/info/exclude"), &bytes("*.tmp\n"))?;
rt::sys::fs::write(&rt::path::join(&root, "keep.txt"), &bytes("ok\n"))?;
let opts_eperm = one_root(&root);
{
let _layer_204 = IgnoreOpenFaultFs::provide(Str::lit("exclude"), libc::EPERM);

let mut w = Walk::new(opts_eperm);
assert!(same(&collect_walk_files(&mut w), &vec![Str::lit("keep.txt")]));
assert!(matches!(w.bad, None));
assert_eq!(w.all_errors().len() as u64, 0);
}
let opts_eio = one_root(&root);
{
let _layer_206 = IgnoreOpenFaultFs::provide(Str::lit("exclude"), libc::EIO);

let mut w = Walk::new(opts_eio);
while matches!(w.next(), Some(_)) {}
assert_eq!(w.all_errors().len() as u64, 1);
Ok(())
}
}
});
}

#[test]
fn walk_skips_unreadable_and_dangling_in_tree_ignore_files_silently() {
rt::testing::check(|| {
assert!(matches!(errno_to_read_res(libc::ELOOP, true, false), ReadFileRes::Skip));
assert!(matches!(errno_to_read_res(libc::ELOOP, false, false), ReadFileRes::Err));
{
let _layer_217 = rt::sys::SystemEnv::provide();
let _layer_218 = rt::sys::SystemFs::provide();

let td = rt::TempDir::with_prefix("walk_intree_ignore_opt")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root = rt::TempDir::path(td);
let repo = rt::path::join(&root, "repo");
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git"))?;
rt::sys::fs::write(&rt::path::join(&repo, "keep.txt"), &bytes("ok\n"))?;
let names = [".gitignore", ".ignore", ".rgignore"];
for &name in names.iter() {
rt::sys::fs::write(&rt::path::join(&repo, name), &bytes("*.tmp\n"))?;
}
let skippable = [libc::EACCES, libc::EPERM, libc::ENOENT, libc::ENOTDIR, libc::ELOOP];
for &name in names.iter() {
for &code in skippable.iter() {
let mut opts = one_root(&repo);
opts.ignore.no_ignore_parent = true;
{
let _layer_212 = IgnoreOpenFaultFs::provide(rt::owned(name), code);

let mut w = Walk::new(opts);
assert!(same(&collect_walk_files(&mut w), &vec![Str::lit("keep.txt")]));
assert!(matches!(w.bad, None));
assert_eq!(w.all_errors().len() as u64, 0);
}
}
let mut opts_eio = one_root(&repo);
opts_eio.ignore.no_ignore_parent = true;
{
let _layer_214 = IgnoreOpenFaultFs::provide(rt::owned(name), libc::EIO);

let mut w = Walk::new(opts_eio);
while matches!(w.next(), Some(_)) {}
assert_eq!(w.all_errors().len() as u64, 1);
}
}
{
let dangling = rt::path::join(&root, "dangling");
rt::sys::fs::make_dir_all(&rt::path::join(&dangling, ".git"))?;
rt::sys::fs::write(&rt::path::join(&dangling, "keep.txt"), &bytes("ok\n"))?;
for &name in names.iter() {
rt::sys::fs::symlink("nonexistent_target", &rt::path::join(&dangling, name))?;
}
let mut opts = one_root(&dangling);
opts.ignore.no_ignore_parent = true;
let mut w = Walk::new(opts);
assert!(same(&collect_walk_files(&mut w), &vec![Str::lit("keep.txt")]));
assert!(matches!(w.bad, None));
assert_eq!(w.all_errors().len() as u64, 0);
let looping = rt::path::join(&root, "looping");
rt::sys::fs::make_dir_all(&rt::path::join(&looping, ".git"))?;
rt::sys::fs::write(&rt::path::join(&looping, "keep.txt"), &bytes("ok\n"))?;
for &name in names.iter() {
rt::sys::fs::symlink(name, &rt::path::join(&looping, name))?;
}
let mut loop_opts = one_root(&looping);
loop_opts.ignore.no_ignore_parent = true;
let mut lw = Walk::new(loop_opts);
assert!(same(&collect_walk_files(&mut lw), &vec![Str::lit("keep.txt")]));
assert!(matches!(lw.bad, None));
assert_eq!(lw.all_errors().len() as u64, 0);
Ok(())
}
}
});
}

#[test]
fn gitconfig_excludesfile_handles_continuations_inline_sections_bare_cr_bom_and_errors() {
rt::testing::check(|| {
let cont = "[core]\n\texcludesFile = ~/dir/\\\ngi\n";
assert!(matches!(parse_gitconfig_excludes(cont.as_bytes(), "/home/user"), ExcludesFile::Set(Some(p1)) if p1 == "/home/user/dir/gi"));
let crlf_cont = "[core]\r\n\texcludesFile = /a/\\\r\nb\r\n";
assert!(matches!(parse_gitconfig_excludes(crlf_cont.as_bytes(), "/home/user"), ExcludesFile::Set(Some(p2)) if p2 == "/a/b"));
let swallowed = "[alias]\n\tx = a\\\n[core]\n\texcludesFile = /wrong\n";
assert!(matches!(parse_gitconfig_excludes(swallowed.as_bytes(), "/home/user"), ExcludesFile::Unset));
let inline_sec = "[user][core] excludesFile = ~/gi\n[core.sub]\n\texcludesFile = /no1\n";
assert!(matches!(parse_gitconfig_excludes(inline_sec.as_bytes(), "/home/user"), ExcludesFile::Set(Some(p3)) if p3 == "/home/user/gi"));
let sub_bracket = "[core \"a]b\"]\n\texcludesFile = /no2\n";
assert!(matches!(parse_gitconfig_excludes(sub_bracket.as_bytes(), "/home/user"), ExcludesFile::Unset));
let bare_cr = "\r[core]\r\n\texcludesFile = \r/abs/gi\r \n";
assert!(matches!(parse_gitconfig_excludes(bare_cr.as_bytes(), "/home/user"), ExcludesFile::Set(Some(p4)) if p4 == "/abs/gi"));
let bad_after = "[core]\n\texcludesFile = /a\n\texcludesFile = a\\q\n\texcludesFile = /b\n";
assert!(matches!(parse_gitconfig_excludes(bad_after.as_bytes(), "/home/user"), ExcludesFile::Set(Some(p5)) if p5 == "/a"));
let bad_first = "[core]\n\texcludesFile = a\\q\n\texcludesFile = /last\n";
assert!(matches!(parse_gitconfig_excludes(bad_first.as_bytes(), "/home/user"), ExcludesFile::Unset));
// Non-UTF-8 excludesFile value is skipped while keeping valid prior/later assignments.
let mut bad_val = "[core]\n\texcludesFile = /ok\n\texcludesFile = /caf".as_bytes().to_vec();
bad_val.push(0xE9);
bad_val.push(b'\n');
assert!(matches!(parse_gitconfig_excludes(&bad_val, "/home/user"), ExcludesFile::Set(Some(p6)) if p6 == "/ok"));
for &b in "\texcludesFile = /next\n".as_bytes().to_vec().iter() {
bad_val.push(b);
}
assert!(matches!(parse_gitconfig_excludes(&bad_val, "/home/user"), ExcludesFile::Set(Some(p7)) if p7 == "/next"));
// Leading BOM is stripped on raw bytes before UTF-8 decode; a later BOM is rejected.
{
let _layer_225 = rt::sys::SystemEnv::provide();
let _layer_226 = rt::sys::SystemFs::provide();

let td = rt::TempDir::with_prefix("walk_gitconfig_bom")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let cfg_path = rt::path::join(&rt::TempDir::path(td), "config");
let mut bom_raw: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
for &b in "[core] # caf".as_bytes().to_vec().iter() {
bom_raw.push(b);
}
bom_raw.push(0xE9);
for &b in "\n\texcludesFile = ~/gi\n".as_bytes().to_vec().iter() {
bom_raw.push(b);
}
rt::sys::fs::write(&cfg_path, &bom_raw)?;
assert!(matches!(read_gitconfig_excludes(&cfg_path, "/home/user"), ExcludesFile::Set(Some(p8)) if p8 == "/home/user/gi"));
let mut late_bom: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
for &b in "# caf".as_bytes().to_vec().iter() {
late_bom.push(b);
}
late_bom.push(0xE9);
late_bom.push(b'\n');
for &b in [0xEFu8, 0xBBu8, 0xBFu8].iter() {
late_bom.push(b);
}
for &b in "[core]\n\texcludesFile = ~/gi\n".as_bytes().to_vec().iter() {
late_bom.push(b);
}
rt::sys::fs::write(&cfg_path, &late_bom)?;
assert!(matches!(read_gitconfig_excludes(&cfg_path, "/home/user"), ExcludesFile::Unset));
Ok(())
}
});
}

#[test]
fn expand_tilde_collapses_repeated_leading_separators_per_path_flavor() {
rt::testing::check(|| {
assert!(expand_tilde("~//gi", "/home/alice", PathFlavor::Posix) == Some(Str::lit("/home/alice/gi")));
assert!(expand_tilde("~//", "/home/alice", PathFlavor::Posix) == Some(Str::lit("/home/alice")));
assert!(expand_tilde("~///", "/home/alice", PathFlavor::Posix) == Some(Str::lit("/home/alice")));
assert!(expand_tilde("~\\\\gi", "C:/Users/Alice", PathFlavor::Windows) == Some(Str::lit("C:/Users/Alice/gi")));
assert!(expand_tilde("~/\\gi", "C:/Users/Alice", PathFlavor::Windows) == Some(Str::lit("C:/Users/Alice/gi")));
assert!(expand_tilde("~\\\\", "C:/Users/Alice", PathFlavor::Windows) == Some(Str::lit("C:/Users/Alice")));
assert!(matches!(expand_tilde("~\\gi", "/home/alice", PathFlavor::Posix), None));
assert!(expand_tilde("~/\\gi", "/home/alice", PathFlavor::Posix) == Some(Str::lit("/home/alice/\\gi")));
assert!(matches!(parse_gitconfig_excludes(b"[core]\n\texcludesFile = ~//gi\n", "/home/alice"), ExcludesFile::Set(Some(p)) if p == "/home/alice/gi"));
Ok(())
});
}

pub struct OneFsStatLayer;
impl OneFsStatLayer {
pub fn provide() -> rt::service::Provided {
rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
}
}
impl rt::sys::Fs for OneFsStatLayer {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
if path == "/r/err" {
return Err(rt::sys::io_of(libc::EIO, path));
}
let mut st: Stat = rt::sys::fs::stat(path)?;
if path == "/r/other" {
st.dev = 2;
} else if path == "/r/zero" {
st.dev = 0;
} else {
st.dev = 1;
}
if path == "/r/swap" && (match 'try_227: {
let _ = match rt::sys::fs::stat("/swapped") { Ok(v) => v, Err(e) => break 'try_227 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, }) {
st.kind = FileKind::Symlink;
}
Ok(st)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn unified_walk_next_handles_non_utf_8_roots_max_depth_zero_fdignore_and_one_file_system() {
rt::testing::check(|| {
// 1. A non-UTF-8 root fails closed even when its U+FFFD lossy spelling exists.
{
let _layer_228 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/tmp")?;
rt::sys::fs::write("/tmp/bad\u{fffd}", &bytes("decoy"))?;
let opts: Options = Options::new(vec![rt::OsPath::from_bytes(b"/tmp/bad\xff")]);
let mut w: Walk = Walk::new(opts);
assert!(matches!(w.next(), None));
let errs = w.all_errors();
assert!(errs.len() == 1 && errs[0] == "/tmp/bad\u{fffd}");
}
// 2. max_depth Some(0) on a directory root yields None.
{
let _layer_229 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/depth0")?;
rt::sys::fs::write("/depth0/a.txt", &bytes("x"))?;
let mut opts: Options = Options::from_strs(&[Str::lit("/depth0")]);
opts.max_depth = Some(0);
let mut w: Walk = Walk::new(opts);
assert!(matches!(w.next(), None));
}
// 3. ToolIgnore.FdIgnore honors .fdignore and ignores .rgignore.
{
let _layer_230 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/fdroot")?;
rt::sys::fs::write("/fdroot/.fdignore", &bytes("*.fd\n"))?;
rt::sys::fs::write("/fdroot/.rgignore", &bytes("*.rg\n"))?;
rt::sys::fs::write("/fdroot/a.fd", &bytes("x"))?;
rt::sys::fs::write("/fdroot/a.rg", &bytes("x"))?;
rt::sys::fs::write("/fdroot/keep.txt", &bytes("x"))?;
let mut opts: Options = Options::from_strs(&[Str::lit("/fdroot")]);
opts.tool = ToolIgnore::FdIgnore;
assert!(same(&files(&opts), &vec![Str::lit("a.rg"), Str::lit("keep.txt")]));
}
// 4. one_file_system fails closed when root Stat.dev is 0, except when max_depth Some(0) skips descent.
{
let _layer_231 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/fsdev")?;
rt::sys::fs::write("/fsdev/keep.txt", &bytes("x"))?;
let mut opts: Options = Options::from_strs(&[Str::lit("/fsdev")]);
opts.one_file_system = true;
let mut w: Walk = Walk::new(opts);
assert!(matches!(w.next(), None));
assert_eq!(w.all_errors().len() as u64, 1);
let mut opts0: Options = Options::from_strs(&[Str::lit("/fsdev")]);
opts0.one_file_system = true;
opts0.max_depth = Some(0);
let mut w0: Walk = Walk::new(opts0);
assert!(matches!(w0.next(), None));
assert_eq!(w0.all_errors().len() as u64, 0);
}
// 5. one_file_system child dirs: same dev descends, other dev skips quietly, dev 0 / stat error /
//    dir-replaced-by-symlink between next() calls record an error and do not descend.
{
let _layer_236 = rt::sys::MemFs::provide();

for &sub in ["same", "other", "zero", "err", "swap"].iter() {
rt::sys::fs::make_dir_all(&rt::path::join("/r", sub))?;
rt::sys::fs::write(&rt::path::join(&rt::path::join("/r", sub), "f.txt"), &bytes("x"))?;
}
{
let _layer_235 = OneFsStatLayer::provide();

let mut opts: Options = Options::from_strs(&[Str::lit("/r")]);
opts.one_file_system = true;
let mut w: Walk = Walk::new(opts);
let mut got: Vec<Str> = Vec::new();
while let Some(e) = w.next() {
if e.rel.eq_bytes(b"swap") && matches!(e.kind, FileKind::Dir) {
rt::sys::fs::write("/swapped", &bytes("1"))?;
}
if matches!(e.kind, FileKind::File) {
got.push(e.rel.to_str_lossy());
}
}
assert!(same(&got, &vec![Str::lit("same/f.txt")]));
let mut errs: Vec<Str> = Vec::new();
for er in w.all_errors().iter() {
errs.push(rt::owned(&er));
}
assert!(same(&errs, &vec![Str::lit("/r/err"), Str::lit("/r/swap"), Str::lit("/r/zero")]));
Ok(())
}
}
});
}

pub(crate) fn bump_probe_count(counts: &std::sync::Arc<rt::sync::Mutex<AncestorMap<Str, u32>>>, path: &str) {
(|m: &mut AncestorMap<Str, u32>| -> ()  {
let prev = m.get_cloned(path).unwrap_or(0);
m.insert(rt::owned(&path), prev + 1);
})(&mut *counts.lock());
}

pub struct AncestorProbeCountFs {
counts: std::sync::Arc<rt::sync::Mutex<AncestorMap<Str, u32>>>,
}
impl AncestorProbeCountFs {
pub fn provide(counts: std::sync::Arc<rt::sync::Mutex<AncestorMap<Str, u32>>>) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { counts });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for AncestorProbeCountFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
if path.ends_with("/.git") {
bump_probe_count(&self.counts, path);
}
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
if path.ends_with("ignore") || path.ends_with("/exclude") || path.ends_with("/commondir") {
bump_probe_count(&self.counts, path);
} else if path.ends_with("/.git") {
bump_probe_count(&self.counts, &rt::text(&[&"open:", &path]));
}
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

pub(crate) fn write_multi_root_leaf(dir: &str, names: &[Str]) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(dir)?;
for name in names.iter() {
rt::sys::fs::write(&rt::path::join(dir, name), &bytes("x"))?;
}
Ok(())
}

pub(crate) fn collect_entry_pairs_fs(w: &mut Walk) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
while let Some(e) = w.next() {
if matches!(e.kind, FileKind::File) {
out.push(rt::text(&[&e.path.to_str_lossy(), &"|", &e.rel.to_str_lossy()]));
}
}
out
}

pub(crate) fn collect_entry_pairs_raw(w: &mut Walk) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
while let Some(e) = w.next_raw() {
if matches!(e.kind, FileKind::File) {
out.push(rt::text(&[&e.path.to_str_lossy(), &"|", &e.rel.to_str_lossy()]));
}
}
out
}

#[test]
fn multi_root_walk_next_probes_and_reads_each_ancestor_ignore_path_once() {
rt::testing::check(|| {
{
let _layer_246 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/repo/.git/info")?;
rt::sys::fs::write("/repo/.git/info/exclude", &bytes("*.excl\n"))?;
rt::sys::fs::write("/repo/.gitignore", &bytes("*.log\n!keep.log\n"))?;
rt::sys::fs::write("/repo/.ignore", &bytes("*.bak\n"))?;
rt::sys::fs::make_dir_all("/repo/a")?;
rt::sys::fs::write("/repo/a/.gitignore", &bytes("*.mid\n"))?;
let mut roots: Vec<Str> = Vec::new();
for i in 0u64..6 {
let grp = if i < 4 {
"b"
} else {
"c"
};
let d = rt::text(&[&"/repo/a/", &grp, &"/leaf_", &i]);
write_multi_root_leaf(&d, &[Str::lit("ok.txt"), Str::lit("drop.log"), Str::lit("drop.excl"), Str::lit("drop.bak"), Str::lit("drop.mid")])?;
roots.push(d);
}
let mut single = Walk::new(one_root("/repo/a/b/leaf_0"));
assert_eq!(collect_entry_pairs_fs(&mut single).len() as u64, 1);
assert_eq!(single.core.anc.git_kinds.len(), 0);
assert_eq!(single.core.anc.files.len(), 0);
let counts = std::sync::Arc::new(rt::sync::Mutex::new(AncestorMap::new()));
let mut counts_scope = Scoped::new(counts, drop);
let counts = &mut *counts_scope;
{
let _layer_241 = AncestorProbeCountFs::provide(counts.clone());

let mut w = Walk::new(Options::from_strs(&roots));
assert_eq!(collect_entry_pairs_fs(&mut w).len() as u64, 6);
assert!(!w.ig.has_any_rules());
}
let snap = (|m: &mut AncestorMap<Str, u32>| m.clone())(&mut *counts.lock());
let once = ["/repo/.git", "/repo/a/.git", "/repo/a/b/.git", "/repo/a/c/.git", "/repo/.gitignore", "/repo/.ignore", "/repo/.rgignore", "/repo/.git/info/exclude", "/repo/a/.gitignore", "/repo/a/b/.gitignore", "/repo/a/c/.gitignore"];
for &p in once.iter() {
assert_eq!(snap.get_cloned(p).unwrap_or(0), 1);
}
// Linked-worktree `gitdir:` + `commondir` pointer resolution is reused across roots.
rt::sys::fs::make_dir_all("/main.git/info")?;
rt::sys::fs::write("/main.git/info/exclude", &bytes("*.wexcl\n"))?;
rt::sys::fs::make_dir_all("/main.git/worktrees/wt")?;
rt::sys::fs::write("/main.git/worktrees/wt/commondir", &bytes("../..\n"))?;
rt::sys::fs::make_dir_all("/wt")?;
rt::sys::fs::write("/wt/.git", &bytes("gitdir: /main.git/worktrees/wt\n"))?;
let wt_roots = ["/wt/a/l0", "/wt/a/l1", "/wt/b/l2"];
for &d in wt_roots.iter() {
write_multi_root_leaf(d, &[Str::lit("ok.txt"), Str::lit("drop.wexcl")])?;
}
let wt_counts = std::sync::Arc::new(rt::sync::Mutex::new(AncestorMap::new()));
let mut wt_counts_scope = Scoped::new(wt_counts, drop);
let wt_counts = &mut *wt_counts_scope;
{
let _layer_244 = AncestorProbeCountFs::provide(wt_counts.clone());

let mut ww = Walk::new(Options::from_strs(&wt_roots.map(Str::from)));
assert_eq!(collect_entry_pairs_fs(&mut ww).len() as u64, 3);
}
let wt_snap = (|m: &mut AncestorMap<Str, u32>| m.clone())(&mut *wt_counts.lock());
let wt_once = ["/wt/.git", "open:/wt/.git", "/main.git/worktrees/wt/commondir", "/main.git/info/exclude"];
for &p in wt_once.iter() {
assert_eq!(wt_snap.get_cloned(p).unwrap_or(0), 1);
}
Ok(())
}
});
}

#[test]
fn multi_root_walk_next_and_walk_next_raw_match_independent_single_root_walks() {
rt::testing::check(|| {
{
let _layer_250 = rt::sys::SystemFs::provide();

let tmp_base = match rt::sys::fs::resolve("/tmp") { Ok(v) => v, Err(IoError { .. }) => Str::lit("/tmp"), };
let td = rt::TempDir::new_in(&tmp_base, "walk-multi-root-anc")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let repo = rt::TempDir::path(td);
rt::sys::fs::make_dir_all(&rt::path::join(&repo, ".git/info"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".git/info/exclude"), &bytes("*.excl\n"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".gitignore"), &bytes("*.log\n!keep.log\n/a/x/only_x.txt\n/a/y/only_y.txt\n/b/only_b.txt\n"))?;
rt::sys::fs::write(&rt::path::join(&repo, ".ignore"), &bytes("*.bak\n!keep.bak\n"))?;
let dir_a = rt::path::join(&repo, "a");
rt::sys::fs::make_dir_all(&dir_a)?;
rt::sys::fs::write(&rt::path::join(&dir_a, ".gitignore"), &bytes("*.mid\n"))?;
let sample = ["ok.txt", "drop.log", "keep.log", "drop.bak", "keep.bak", "drop.excl", "drop.mid", "only_x.txt", "only_y.txt", "local_x.txt"];
let dir_x = rt::path::join(&dir_a, "x");
let dir_y = rt::path::join(&dir_a, "y");
write_multi_root_leaf(&dir_x, &sample.map(Str::from))?;
rt::sys::fs::write(&rt::path::join(&dir_x, ".gitignore"), &bytes("local_x.txt\n"))?;
write_multi_root_leaf(&rt::path::join(&dir_x, "inner"), &[Str::lit("ok.txt"), Str::lit("drop.log"), Str::lit("local_x.txt")])?;
write_multi_root_leaf(&dir_y, &sample.map(Str::from))?;
let nested = rt::path::join(&dir_a, "nested_repo");
rt::sys::fs::make_dir_all(&rt::path::join(&nested, ".git/info"))?;
rt::sys::fs::write(&rt::path::join(&nested, ".git/info/exclude"), &bytes("*.nexcl\n"))?;
write_multi_root_leaf(&nested, &[Str::lit("ok.txt"), Str::lit("drop.log"), Str::lit("drop.bak"), Str::lit("drop.nexcl")])?;
let sub = rt::path::join(&repo, "sub");
rt::sys::fs::make_dir_all(&rt::path::join(&sub, ".git/info"))?;
rt::sys::fs::write(&rt::path::join(&sub, ".git/info/exclude"), &bytes("*.sexcl\n"))?;
let dir_z = rt::path::join(&sub, "z");
write_multi_root_leaf(&dir_z, &[Str::lit("ok.txt"), Str::lit("drop.log"), Str::lit("drop.bak"), Str::lit("drop.sexcl")])?;
let dir_b = rt::path::join(&repo, "b");
write_multi_root_leaf(&dir_b, &[Str::lit("ok.txt"), Str::lit("only_b.txt"), Str::lit("drop.log")])?;
let mut roots: Vec<Str> = vec![dir_x.clone(), dir_y.clone(), rt::path::join(&dir_x, "ok.txt"), nested.clone(), dir_z.clone(), dir_b.clone(), rt::path::join(&dir_x, "inner"), rt::text(&[&dir_x, &"/"]), rt::text(&[&dir_y, &"/../x"])];
{
let link_z = rt::path::join(&dir_a, "link_to_z");
rt::sys::fs::symlink(&dir_z, &link_z)?;
roots.push(link_z);
}
let mut want_fs: Vec<Str> = Vec::new();
let mut want_raw: Vec<Str> = Vec::new();
for r in roots.iter() {
let mut wf = Walk::new(one_root(r));
for item in collect_entry_pairs_fs(&mut wf).iter() {
want_fs.push(rt::owned(&item));
}
let mut wr = Walk::new(one_root(r));
for item in collect_entry_pairs_raw(&mut wr).iter() {
want_raw.push(rt::owned(&item));
}
}
let mut multi_fs = Walk::new(Options::from_strs(&roots));
assert!(same(&collect_entry_pairs_fs(&mut multi_fs), &want_fs));
assert_eq!(multi_fs.all_errors().len() as u64, 0);
assert!(!multi_fs.ig.has_any_rules());
let mut multi_raw = Walk::new(Options::from_strs(&roots));
assert!(same(&collect_entry_pairs_raw(&mut multi_raw), &want_raw));
assert_eq!(multi_raw.all_errors().len() as u64, 0);
assert!(!multi_raw.ig.has_any_rules());
assert!(multi_raw.core.anc.git_kinds.len() > 0);
assert!(multi_raw.core.anc.git_excludes.len() > 0);
assert!(multi_raw.core.anc.files.len() > 0);
Ok(())
}
});
}

#[test]
fn multi_root_walk_replays_cached_ancestor_errors_and_evicts_past_byte_cap() {
rt::testing::check(|| {
{
let _layer_257 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/er/.git")?;
rt::sys::fs::write("/er/.gitignore", &bad_utf8_ignore("*.log", 0xfe))?;
rt::sys::fs::make_dir_all("/er/a")?;
rt::sys::fs::write("/er/a/.gitignore", &bad_utf8_ignore("*.mid", 0xfd))?;
for &sub in ["a/x", "a/y", "b/z"].iter() {
write_multi_root_leaf(&rt::path::join("/er", sub), &[Str::lit("ok.txt"), Str::lit("drop.log"), Str::lit("drop.mid")])?;
}
let roots = ["/er/a/x", "/er/a/y", "/er/b/z"];
{
let _layer_256 = IgnoreOpenFaultFs::provide(Str::lit("/er/.ignore"), libc::EIO);

let mut want_errs: Vec<Str> = Vec::new();
for &r in roots.iter() {
let mut o = one_root(r);
o.ignore = IgnoreOptions { report_non_utf8: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false };
let mut w = Walk::new(o);
let _ = collect_entry_pairs_fs(&mut w);
for er in w.all_errors().iter() {
want_errs.push(rt::owned(&er));
}
}
let eio_counts = std::sync::Arc::new(rt::sync::Mutex::new(AncestorMap::new()));
let mut eio_counts_scope = Scoped::new(eio_counts, drop);
let eio_counts = &mut *eio_counts_scope;
let mut mo = Options::from_strs(&roots.map(Str::from));
mo.ignore = IgnoreOptions { report_non_utf8: true, no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false };
let mut mw = Walk::new(mo);
{
let _layer_254 = AncestorProbeCountFs::provide(eio_counts.clone());

assert_eq!(collect_entry_pairs_fs(&mut mw).len() as u64, 4);
}
let eio_opens = (|m: &mut AncestorMap<Str, u32>| m.get_cloned("/er/.ignore").unwrap_or(0))(&mut *eio_counts.lock());
assert_eq!(eio_opens, 1);
let mut got_errs: Vec<Str> = Vec::new();
for er in mw.all_errors().iter() {
got_errs.push(rt::owned(&er));
}
assert_eq!(want_errs.len() as u64, 8);
assert!(same(&got_errs, &want_errs));
}
}
let mut cache = new_ancestor_cache();
let chunk: Vec<u8> = vec![b'#'; MAX_IGNORE_FILE_BYTES as usize];
let one_charge = cached_entry_charge(15, MAX_IGNORE_FILE_BYTES);
for i in 0u64..3 {
let key = rt::OsPath::from_str(&rt::text(&[&"/c/", &i, &"/.gitignore"]));
let data = raw_bytes_from_slice(&chunk);
insert_cached_ignore_file(&mut cache, &key, &ReadFileRes::Ok(data));
}
assert_eq!(cache.files.len(), 3);
assert_eq!(cache.file_bytes, 3 * one_charge);
// Fourth 4 MiB file crosses 16 MiB once keys and per-entry overhead are charged.
let fourth = rt::OsPath::from_str("/c/3/.gitignore");
let fourth_data = raw_bytes_from_slice(&chunk);
insert_cached_ignore_file(&mut cache, &fourth, &ReadFileRes::Ok(fourth_data));
assert_eq!(cache.files.len(), 1);
assert_eq!(cache.file_bytes, one_charge);
let mut padded = raw_bytes_from_slice_p1(b"*.tmp\n");
bytes_reserve(&mut padded, 4096);
let orig_cap = padded.capacity() as u64;
let extra = rt::OsPath::from_str("/c/4/.gitignore");
insert_cached_ignore_file(&mut cache, &extra, &ReadFileRes::Ok(padded));
assert_eq!(cache.files.len(), 2);
assert_eq!(cache.file_bytes, one_charge + cached_entry_charge(15, 6));
let Some(res) = cache.files.get_view(&rt::OsPath::from_str("/c/4/.gitignore")) else {
assert!(false);
return Ok(());
};
let ReadFileRes::Ok(data) = res else {
assert!(false);
return Ok(());
};
assert!((data.capacity() as u64) < orig_cap);
// Round-tripping through `OsPath` wraps a truncated `Vec` via `Bytes.from_vec`, so
// `Bytes.cap()` equals `len()` while the backing `Vec` still holds spare capacity.
let mut hidden_buf = raw_bytes_from_slice_p1(b"*.tmp\n");
bytes_reserve(&mut hidden_buf, 4096);
let hidden_cap = hidden_buf.capacity() as u64;
let hidden = rt::OsPath::from_owned_bytes(hidden_buf).into_bytes();
// Rust Bytes is the backing Vec itself; check both the visible bytes and retained spare capacity.
assert_eq!(hidden.as_slice(), b"*.tmp\n");
assert_eq!(hidden.capacity() as u64, hidden_cap);
let hidden_key = rt::OsPath::from_str("/c/5/.gitignore");
insert_cached_ignore_file(&mut cache, &hidden_key, &ReadFileRes::Ok(hidden));
let Some(hidden_res) = cache.files.remove(&hidden_key) else {
assert!(false);
return Ok(());
};
let ReadFileRes::Ok(hidden_stored) = hidden_res else {
assert!(false);
return Ok(());
};
assert!((hidden_stored.capacity() as u64) < hidden_cap);
prepare_ancestor_cache(&mut cache, CacheMode::Reuse, ToolIgnore::FdIgnore);
assert_eq!(cache.files.len(), 0);
assert_eq!(cache.file_bytes, 0);
Ok(())
});
}

pub(crate) fn make_sized_os_path(len: u64, tag: u8) -> OsPath {
let mut raw: Vec<u8> = vec![b'a'; len as usize];
if len > 0 {
raw[0] = b'/';
}
if len > 1 {
raw[1] = tag;
}
rt::OsPath::from_bytes(&raw)
}

#[test]
fn ancestor_cache_bounds_keys_metadata_and_non_payload_entries() {
rt::testing::check(|| {
assert!((std::mem::size_of::<OsPath>() as u64 + std::mem::size_of::<ReadFileRes>() as u64) <= CACHED_ENTRY_OVERHEAD);
assert_eq!(cached_entry_charge(u64::MAX, u64::MAX), u64::MAX);
// Zero-payload `.Skip`/`.Err` entries charge key length + overhead and evict past 16 MiB.
let mut cache = new_ancestor_cache();
let key_charge = cached_entry_charge(MAX_IGNORE_FILE_BYTES, 0);
for i in 0u64..3 {
let k = make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'0' + i as u8);
let res: ReadFileRes = if i == 0 {
ReadFileRes::Skip
} else {
ReadFileRes::Err
};
insert_cached_ignore_file(&mut cache, &k, &res);
}
assert_eq!(cache.files.len(), 3);
assert_eq!(cache.file_bytes, 3 * key_charge);
insert_cached_ignore_file(&mut cache, &make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'3'), &ReadFileRes::Err);
assert_eq!(cache.files.len(), 1);
assert_eq!(cache.file_bytes, key_charge);
// Negative `git_kinds` entries share the combined budget and evict metadata before files.
for i in 0u64..2 {
let k = make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'a' + i as u8);
insert_cached_git_kind(&mut cache, &k, None);
}
assert_eq!(cache.git_kinds.len(), 2);
assert_eq!(cache.meta_bytes, 2 * key_charge);
assert!(cache.meta_bytes + cache.file_bytes <= MAX_CACHED_ANCESTOR_BYTES);
insert_cached_git_kind(&mut cache, &make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'c'), None);
assert_eq!(cache.git_kinds.len(), 1);
assert_eq!(cache.files.len(), 1);
assert_eq!(cache.meta_bytes, key_charge);
assert_eq!(cache.file_bytes, key_charge);
// Switching `EISDIR` policy clears only `files` and preserves `meta_bytes`.
prepare_ancestor_cache(&mut cache, CacheMode::Reuse, ToolIgnore::FdIgnore);
assert_eq!(cache.files.len(), 0);
assert_eq!(cache.file_bytes, 0);
assert_eq!(cache.git_kinds.len(), 1);
assert_eq!(cache.meta_bytes, key_charge);
// Cross-bucket eviction: when clearing `files` alone cannot fit a new entry, `meta` clears too.
insert_cached_git_kind(&mut cache, &make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'd'), None);
insert_cached_git_kind(&mut cache, &make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'e'), None);
assert_eq!(cache.git_kinds.len(), 3);
let half_plus = 2 * MAX_IGNORE_FILE_BYTES;
insert_cached_ignore_file(&mut cache, &make_sized_os_path(half_plus, b'f'), &ReadFileRes::Skip);
assert_eq!(cache.git_kinds.len(), 0);
assert_eq!(cache.meta_bytes, 0);
assert_eq!(cache.files.len(), 1);
assert_eq!(cache.file_bytes, cached_entry_charge(half_plus, 0));
// Symmetric cross-bucket eviction from `meta` into `files`, plus `git_excludes` value bounds.
insert_cached_ignore_file(&mut cache, &make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'g'), &ReadFileRes::Skip);
let big_excl = make_sized_os_path(half_plus, b'x');
insert_cached_git_exclude(&mut cache, &rt::OsPath::from_str("/r/big"), &Some(big_excl));
assert_eq!(cache.files.len(), 0);
assert_eq!(cache.file_bytes, 0);
assert_eq!(cache.git_excludes.len(), 1);
assert_eq!(cache.meta_bytes, cached_entry_charge(6, half_plus));
// Multiple ~4 MiB resolved `git_excludes` values evict cleanly; oversized values are skipped.
let val_charge = cached_entry_charge(4, MAX_IGNORE_FILE_BYTES);
clear_cached_meta(&mut cache);
for i in 0u64..4 {
let rk = rt::OsPath::from_str(&rt::text(&[&"/r/", &i]));
let rv = make_sized_os_path(MAX_IGNORE_FILE_BYTES, b'0' + i as u8);
insert_cached_git_exclude(&mut cache, &rk, &Some(rv));
assert!(cache.meta_bytes + cache.file_bytes <= MAX_CACHED_ANCESTOR_BYTES);
}
assert_eq!(cache.git_excludes.len(), 1);
assert_eq!(cache.meta_bytes, val_charge);
let huge_opt: Option<OsPath> = Some(make_sized_os_path(MAX_CACHED_ANCESTOR_BYTES, b'h'));
insert_cached_git_exclude(&mut cache, &rt::OsPath::from_str("/r/huge"), &huge_opt);
assert_eq!(cache.git_excludes.len(), 1);
assert_eq!(cache.meta_bytes, val_charge);
// Replacing an existing key subtracts the prior charge; replacing with oversized removes it.
let r3 = rt::OsPath::from_str("/r/3");
let mut pad_buf = raw_bytes_from_slice_p1(b"/g/info/exclude");
bytes_reserve(&mut pad_buf, 4096);
let pad_cap = pad_buf.capacity() as u64;
let pad_path = rt::OsPath::from_owned_bytes(pad_buf);
insert_cached_git_exclude(&mut cache, &r3, &Some(pad_path));
assert_eq!(cache.git_excludes.len(), 1);
assert_eq!(cache.meta_bytes, cached_entry_charge(4, 15));
let Some(stored_opt) = cache.git_excludes.remove(&r3) else {
assert!(false);
return Ok(());
};
let Some(stored) = stored_opt else {
assert!(false);
return Ok(());
};
assert!((stored.into_bytes().capacity() as u64) < pad_cap);
clear_cached_meta(&mut cache);
insert_cached_git_exclude(&mut cache, &r3, &Some(rt::OsPath::from_str("/g/info/exclude")));
insert_cached_git_exclude(&mut cache, &r3, &huge_opt);
assert_eq!(cache.git_excludes.len(), 0);
assert_eq!(cache.meta_bytes, 0);
let fk = rt::OsPath::from_str("/r/.gitignore");
insert_cached_ignore_file(&mut cache, &fk, &ReadFileRes::Ok(raw_bytes_from_slice(b"*.log\n")));
insert_cached_ignore_file(&mut cache, &fk, &ReadFileRes::Skip);
assert_eq!(cache.files.len(), 1);
assert_eq!(cache.file_bytes, cached_entry_charge(13, 0));
Ok(())
});
}
