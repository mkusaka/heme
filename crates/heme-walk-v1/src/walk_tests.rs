//! Blood's `pkg/walk/walk_tests.blood`, test by test. `docs/tools/heme-walk.md` lists the few that
//! have no counterpart here. Blood's `Walk` over a file system layer is `RawWalk` on a real tree.

use crate::darwin_bulk::BulkMeta;
use crate::glob::class::*;
use crate::glob::matching::*;
use crate::glob::*;
use crate::ignore::eval::has_seg_seq;
use crate::ignore::index::classify_rule;
use crate::ignore::parse::MAX_BRACE_FILE_VARIANTS;
use crate::ignore::*;
use crate::os::*;
use crate::par_walk::*;
use crate::raw_walk::*;
use crate::test_util::*;
use crate::walk::paths::*;
use crate::walk::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

fn match_ancestor_anchored(pat: &[u8], prefix: &[u8], rel: &[u8], case_mode: CaseMode) -> bool {
    match_ancestor_anchored_into(pat, prefix, rel, case_mode, &mut Vec::new())
}

fn expand(pat: impl AsRef<[u8]>) -> Vec<Vec<u8>> {
    expand_braces(pat.as_ref())
}

/// Runs `f` and fails if it allocates.
#[track_caller]
fn without_alloc<T>(f: impl FnOnce() -> T) -> T {
    let before = heap_allocs();
    let out = f();
    assert_eq!(heap_allocs(), before, "allocations");
    out
}

fn open_dir(path: impl AsRef<[u8]>) -> DirFd {
    DirFd::open(path.as_ref(), true).unwrap()
}

fn root_job(path: impl AsRef<[u8]>) -> DirJob {
    DirJob::root(path.as_ref(), 1, 0, false)
}

fn steal(workers: usize, deadline: Option<Instant>) -> StealConfig {
    StealConfig { workers, deadline }
}

impl Ignore {
    /// The rules in the general buckets.
    fn general_len(&self) -> usize {
        let hints = [&self.gen_fb, &self.gen_lb, &self.gen_pf];
        let masks = [&self.gen_nc, &self.gen_pc];
        let hinted: usize = hints.iter().map(|bucket| bucket.idxs.len()).sum();
        let masked: usize = masks.iter().map(|bucket| bucket.idxs.len()).sum();
        hinted + masked + self.gen_rest.len()
    }
}

/// A tree with a nested `.gitignore` (`*.rs` with `!main.rs`), a negated log rule, an `.ignore`
/// that adds one, an exclude file, a hidden directory and an ignored `build/`.
fn fixture(root: &[u8]) {
    fs::make_dir_all(join(root, "src/nested"));
    fs::make_dir_all(join(root, "build"));
    fs::make_dir_all(join(root, ".hid"));
    fs::make_dir_all(join(root, ".git/info"));
    fs::write(join(root, ".gitignore"), "*.log\n!keep.log\nbuild/\n");
    fs::write(join(root, ".ignore"), "secret.txt\n");
    fs::write(join(root, ".git/info/exclude"), "scratch.txt\n");
    fs::write(join(root, "src/.gitignore"), "*.rs\n!main.rs\n");
    fs::write(join(root, "keep.log"), "x");
    fs::write(join(root, "a.log"), "x");
    fs::write(join(root, "README.md"), "x");
    fs::write(join(root, "scratch.txt"), "x");
    fs::write(join(root, "secret.txt"), "x");
    fs::write(join(root, "build/x.rs"), "x");
    fs::write(join(root, ".hid/h.txt"), "x");
    fs::write(join(root, "src/main.rs"), "x");
    fs::write(join(root, "src/nested/deep.rs"), "x");
    fs::write(join(root, "src/nested/a.log"), "x");
    fs::write(join(root, "src/nested/keep.log"), "x");
}

/// the glob matcher is linear on many stars and understands ** and ?
#[test]
fn the_glob_matcher_is_linear_on_many_stars_and_understands_and() {
    let stars = "*a*a*a*a*a*a*a*a*a*b";
    let long = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert!(!glob_at(stars, 0, long, 0, CaseMode::Sensitive));
    assert!(glob_at(
        stars,
        0,
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at("*.log", 0, "x.log", 0, CaseMode::Sensitive));
    assert!(!glob_at("*.log", 0, "a/x.log", 0, CaseMode::Sensitive));
    assert!(glob_at("**/x.log", 0, "a/b/x.log", 0, CaseMode::Sensitive));
    assert!(glob_at("a?c", 0, "abc", 0, CaseMode::Sensitive));
    assert!(!glob_at("a?c", 0, "a/c", 0, CaseMode::Sensitive));
    assert!(glob_at("ABC", 0, "abc", 0, CaseMode::Insensitive));
    assert!(!glob_at("ABC", 0, "abc", 0, CaseMode::Sensitive));
}

/// a double star spans zero or many segments at any depth
#[test]
fn a_double_star_spans_zero_or_many_segments_at_any_depth() {
    assert!(glob_at("**/*.log", 0, "x.log", 0, CaseMode::Sensitive));
    assert!(glob_at("**/*.log", 0, "a/x.log", 0, CaseMode::Sensitive));
    assert!(glob_at(
        "**/*.log",
        0,
        "a/b/c/x.log",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at(
        "**/*.log",
        0,
        "a/b/c/x.log.gz",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at("**/x", 0, "x", 0, CaseMode::Sensitive));
    assert!(glob_at("a/**/b", 0, "a/b", 0, CaseMode::Sensitive));
    assert!(glob_at("a/**/b", 0, "a/x/y/b", 0, CaseMode::Sensitive));
    assert!(!glob_at("a/*/b", 0, "a/x/y/b", 0, CaseMode::Sensitive));
    assert!(glob_at("*", 0, "leaf", 0, CaseMode::Sensitive));
    assert!(!glob_at("*", 0, "a/leaf", 0, CaseMode::Sensitive));
}

/// character classes support sets, ranges, negation, leading ], dashes, escapes and unclosed [
#[test]
fn character_classes_support_sets_ranges_negation_leading_dashes_escapes_and_unclosed() {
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
}

/// brace expansion handles extensions, nesting, paths, escapes and enforces the DoS cap
#[test]
fn brace_expansion_handles_extensions_nesting_paths_escapes_and_enforces_the_dos_cap() {
    // Fast extension path (*.{c,h}, *.{ts,tsx}, *.{tar.gz,zip})
    assert!(glob_at("*.{c,h}", 0, "main.c", 0, CaseMode::Sensitive));
    assert!(glob_at("*.{c,h}", 0, "defs.h", 0, CaseMode::Sensitive));
    assert!(!glob_at("*.{c,h}", 0, "main.rs", 0, CaseMode::Sensitive));
    assert!(!glob_at("*.{c,h}", 0, "src/main.c", 0, CaseMode::Sensitive));
    assert!(glob_at("*.{c,h}", 0, "MAIN.C", 0, CaseMode::Insensitive));
    assert!(glob_at("*.{c,h}", 0, ".c", 0, CaseMode::Sensitive));
    assert!(!glob_at("*.{c,h}", 0, "c", 0, CaseMode::Sensitive));
    assert!(glob_at(
        "*.{tar.gz,zip}",
        0,
        "pkg.tar.gz",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at(
        "*.{tar.gz,zip}",
        0,
        "pkg.zip",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at(
        "*.{tar.gz,zip}",
        0,
        "pkg.gz",
        0,
        CaseMode::Sensitive
    ));

    // Glob.parse + allowed/excluded (bgrep -g '*.{ts,tsx}')
    let ts = vec![Glob::parse("*.{ts,tsx}")];
    assert!(allowed(&ts, "src/app.ts", EntryKind::File));
    assert!(allowed(&ts, "src/view.tsx", EntryKind::File));
    assert!(!allowed(&ts, "src/app.js", EntryKind::File));

    // Multi-group with /, nested, single, empty alt, escaped, inside [...]
    let dirs = vec![Glob::parse("{src,inc}/*.{c,h}")];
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
    let bomb = "{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}";
    let expanded = expand(bomb);
    assert!(expanded.len() <= MAX_BRACE_VARIANTS);
    assert!(!glob_at(bomb, 0, "aaaaaaaaaaaa", 0, CaseMode::Sensitive));

    // Deeply nested single-branch braces terminate cleanly under MAX_BRACE_PASSES
    let mut deep = String::from("x");
    for _i in 0..50 {
        deep = format!("{{{}}}", deep)
    }
    let deep_out = expand(deep);
    assert!(deep_out.len() == 1);
}

/// brace expansion stays under MAX_BRACE_BYTES and each ignore file's BraceBudget
#[test]
fn brace_expansion_stays_under_max_brace_bytes_and_each_ignore_files_bracebudget() {
    let mut lit = String::from("x");
    for _i in 0..18 {
        lit = lit.repeat(2)
    }
    let groups = "{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}";
    // A long literal times 256 variants would copy it 256 times: the group stays literal instead.
    let bomb = format!("{groups}{lit}");
    let out = expand(&bomb);
    assert!(out.len() == 1 && out[0] == bomb.as_bytes());
    // A mid-size literal expands only as far as MAX_BRACE_BYTES allows.
    let mid = format!("{groups}{}", &lit[..300]);
    let mut total = 0;
    for v in expand(mid) {
        total += v.len()
    }
    assert!(total <= MAX_BRACE_BYTES);
    assert!(expand("{a,b}{c,d}.x").len() == 4);

    // An ignore line over MAX_BRACE_BYTES becomes one rule on both the flat and nested paths.
    let mut one = Ignore::empty();
    one.add("", format!("{bomb}\n"));
    assert!(one.rules.len() == 1);
    let mut flat = Ignore::empty();
    flat.add("", format!("{{a,b,c}}{lit}\n"));
    assert!(flat.rules.len() == 1);

    // 257 lines of 256 variants pass MAX_BRACE_FILE_VARIANTS: the 257th line and every brace line
    // after it stay one literal rule each (like a group past MAX_BRACE_VARIANTS), while the lines
    // inside the budget keep matching.
    let mut text = String::new();
    for _i in 0..257 {
        text.push_str("{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}x\n")
    }
    text.push_str("{q,r}.log\n");
    let mut ig = Ignore::empty();
    ig.add("", text);
    assert!(ig.rules.len() == MAX_BRACE_FILE_VARIANTS + 2);
    assert!(ig.rules[ig.rules.len() - 1].pattern == b"{q,r}.log");
    assert!(
        ig.ignored("ababababx", EntryKind::File)
            && ig.ignored("bbbbbbbbx", EntryKind::File)
            && !ig.ignored("cbbbbbbbx", EntryKind::File)
    );
    // The budget is per file: the next file expands again.
    ig.add("", "{m,n}.tmp\n");
    assert!(ig.rules.len() == MAX_BRACE_FILE_VARIANTS + 4);
    assert!(ig.ignored("m.tmp", EntryKind::File) && ig.ignored("n.tmp", EntryKind::File));
}

/// backslash escapes, trailing spaces, tabs and CRLF follow gitignore(5)
#[test]
fn backslash_escapes_trailing_spaces_tabs_and_crlf_follow_gitignore_5() {
    let mut ig = Ignore::empty();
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
    let mut ig2 = Ignore::empty();
    ig2.add("", "\\#*\n!\\#keep\n\\!*\n!\\!keep\n");
    assert!(ig2.ignored("#drop", EntryKind::File));
    assert!(!ig2.ignored("#keep", EntryKind::File));
    assert!(ig2.ignored("!drop", EntryKind::File));
    assert!(!ig2.ignored("!keep", EntryKind::File));
}

/// an ignore line that is only a bang or a slash is skipped, not read past its end
#[test]
fn an_ignore_line_that_is_only_a_bang_or_a_slash_is_skipped_not_read_past_its_end() {
    let mut ig = Ignore::empty();
    ig.add("", "!\n/\n!/\n");
    assert!(ig.rules.is_empty());
    ig.add("", "a.tmp\n!b.tmp\n");
    assert!(ig.rules.len() == 2);
    assert!(ig.ignored("a.tmp", EntryKind::File));
    assert!(!ig.ignored("b.tmp", EntryKind::File));
}

/// ignore rules cover basenames, anchors, directories and negation
#[test]
fn ignore_rules_cover_basenames_anchors_directories_and_negation() {
    let mut ig = Ignore::empty();
    ig.add("", "*.tmp\n/root.txt\nsrc/*.x\nbuild/\n!keep.tmp\n");
    assert!(ig.ignored("a/b.tmp", EntryKind::File));
    assert!(!ig.ignored("a/keep.tmp", EntryKind::File));
    assert!(ig.ignored("root.txt", EntryKind::File));
    assert!(!ig.ignored("a/root.txt", EntryKind::File));
    assert!(ig.ignored("src/one.x", EntryKind::File));
    assert!(!ig.ignored("a/src/one.x", EntryKind::File));
    assert!(ig.ignored("build", EntryKind::Dir));
    assert!(!ig.ignored("build", EntryKind::File));
}

/// globs preserve dir_only, leading slash anchors, and last-match-wins negation
#[test]
fn globs_preserve_dir_only_leading_slash_anchors_and_last_match_wins_negation() {
    let dir_only = vec![Glob::parse("build/")];
    assert!(excluded(&dir_only, "build", EntryKind::Dir));
    assert!(excluded(&dir_only, "src/build", EntryKind::Dir));
    assert!(!excluded(&dir_only, "build", EntryKind::File));
    assert!(!excluded(&dir_only, "build.rs", EntryKind::Dir));
    let keep = vec![Glob::parse("build/"), Glob::parse("!build")];
    assert!(!excluded(&keep, "build", EntryKind::Dir));

    let rooted = Glob::parse("/build");
    assert!(rooted.anchored && !rooted.dir_only && rooted.pattern == b"build");
    assert!(rooted.matches("build", EntryKind::Dir));
    assert!(rooted.matches("build", EntryKind::File));
    assert!(!rooted.matches("src/build", EntryKind::Dir));
    let rooted_dir = Glob::parse("/build/");
    assert!(rooted_dir.anchored && rooted_dir.dir_only && rooted_dir.pattern == b"build");
    assert!(rooted_dir.matches("build", EntryKind::Dir));
    assert!(!rooted_dir.matches("build", EntryKind::File));
    assert!(!rooted_dir.matches("src/build", EntryKind::Dir));
    assert!(!Glob::parse("").matches("", EntryKind::File));
    assert!(!Glob::parse("!").matches("", EntryKind::File));
    assert!(!Glob::parse("/").matches("", EntryKind::Dir));
    assert!(!Glob::parse("!/").matches("", EntryKind::Dir));

    let only = vec![Glob::parse("*.txt"), Glob::parse("!no.txt")];
    assert!(allowed(&only, "a.txt", EntryKind::File));
    assert!(!allowed(&only, "a.md", EntryKind::File));
    assert!(!allowed(&only, "no.txt", EntryKind::File));

    // Last match wins: a later positive re-includes what an earlier negation dropped.
    let reopen = vec![Glob::parse("!*.log"), Glob::parse("keep.log")];
    assert!(allowed(&reopen, "keep.log", EntryKind::File));
    assert!(allowed(&reopen, "sub/keep.log", EntryKind::File));
    assert!(!allowed(&reopen, "a.log", EntryKind::File));
    assert!(!allowed(&reopen, "a.txt", EntryKind::File));
    let reclose = vec![Glob::parse("keep.log"), Glob::parse("!*.log")];
    assert!(!allowed(&reclose, "keep.log", EntryKind::File));
    let neg_only = vec![Glob::parse("!*.log")];
    assert!(allowed(&neg_only, "a.txt", EntryKind::File));
    assert!(!allowed(&neg_only, "a.log", EntryKind::File));
}

/// a walk applies nested, negated, .ignore and .git/info/exclude rules
#[test]
fn a_walk_applies_nested_negated_ignore_and_git_info_exclude_rules() {
    let root = fresh("nested");
    fixture(&root);
    assert_same(
        &files(one_root(&root)),
        &[
            "README.md",
            "keep.log",
            "src/main.rs",
            "src/nested/keep.log",
        ],
    );
}

/// walking a subdir inherits parent .git, .gitignore, info/exclude, .ignore and .rgignore
#[test]
fn walking_a_subdir_inherits_parent_git_gitignore_info_exclude_ignore_and_rgignore() {
    let root = fresh("ancestors");
    let repo = join(&root, "repo");
    let sub = join(&repo, "sub");
    let deep = join(&sub, "deep");
    fs::make_dir_all(join(&repo, ".git/info"));
    fs::make_dir_all(&deep);
    // Outer dir above .git: .gitignore must NOT apply, .ignore & .rgignore MUST apply.
    fs::write(join(&root, ".gitignore"), "*.outer_git\n");
    fs::write(join(&root, ".ignore"), "*.outer_ig\n");
    fs::write(join(&root, ".rgignore"), "*.outer_rg\n");
    // Repo root: info/exclude + anchored & unanchored .gitignore + .ignore + .rgignore.
    fs::write(join(&repo, ".git/info/exclude"), "*.excl\n");
    fs::write(
        join(&repo, ".gitignore"),
        "*.[oa]\n/sub/only_sub.txt\n/only_root.txt\nsub/deep/x.txt\n!keep.o\n",
    );
    fs::write(join(&sub, ".gitignore"), "*.sub_drop\n!sub_keep.a\n");

    for f in [
        "a.outer_git",
        "a.outer_ig",
        "a.outer_rg",
        "a.excl",
        "drop.o",
        "keep.o",
        "drop.a",
        "sub_keep.a",
        "only_sub.txt",
        "only_root.txt",
        "drop.sub_drop",
        "ok.txt",
    ] {
        fs::write(join(&sub, f), "x");
    }
    for f in ["only_sub.txt", "x.txt", "ok.txt"] {
        fs::write(join(&deep, f), "x");
    }
    let got = files(one_root(&sub));
    assert_same(
        &got,
        &[
            "a.outer_git",
            "deep/ok.txt",
            "deep/only_sub.txt",
            "keep.o",
            "ok.txt",
            "only_root.txt",
            "sub_keep.a",
        ],
    );
}

/// .rgignore overrides .ignore overrides .gitignore overrides info/exclude across directories
#[test]
fn rgignore_overrides_ignore_overrides_gitignore_overrides_info_exclude_across_directories() {
    let root = fresh("precedence");
    let sub = join(&root, "sub");
    fs::make_dir_all(join(&root, ".git/info"));
    fs::make_dir_all(&sub);
    // Same-dir chain: *.p ignored by .gitignore, kept by .ignore, re-ignored by .rgignore
    fs::write(join(&root, ".git/info/exclude"), "*.c\n!x.d\n");
    fs::write(join(&root, ".gitignore"), "!x.c\n*.d\n*.p\n*.q\n");
    fs::write(join(&root, ".ignore"), "!*.p\n!*.q\n*.a\n");
    fs::write(join(&root, ".rgignore"), "*.p\n*.b\n");
    // Child lower-tier rules cannot override parent higher-tier rules
    fs::write(join(&sub, ".gitignore"), "!x.a\n");
    fs::write(join(&sub, ".ignore"), "!x.b\n");
    for f in ["x.a", "x.b", "x.c", "x.d", "x.p", "x.q"] {
        fs::write(join(&sub, f), "x");
    }
    assert_same(&files(one_root(&root)), &["sub/x.c", "sub/x.q"]);
}

/// .git worktree pointer files (gitdir + commondir) and nested submodules isolate properly
#[test]
fn git_worktree_pointer_files_gitdir_commondir_and_nested_submodules_isolate_properly() {
    let root = fresh("worktree");
    let main_git = join(&root, "main/.git");
    let wt_git = join(&main_git, "worktrees/wt1");
    let wt_dir = join(&root, "wt1");
    let wt_sub = join(&wt_dir, "sub");
    fs::make_dir_all(join(&main_git, "info"));
    fs::make_dir_all(join(&wt_git, "info"));
    fs::make_dir_all(&wt_sub);
    fs::write(join(&main_git, "info/exclude"), "*.commexcl\n");
    fs::write(join(&wt_git, "info/exclude"), "*.wtexcl\n");
    fs::write(join(&wt_git, "commondir"), "../..\n");
    fs::write(
        join(&wt_dir, ".git"),
        format!("gitdir: {}\n", text(&wt_git)),
    );
    for f in ["a.commexcl", "b.wtexcl", "ok.txt"] {
        fs::write(join(&wt_sub, f), "x");
    }
    // Walking worktree root
    let mut w1 = RawWalk::new(one_root(&wt_dir));
    let mut g1 = rels_of_files(&mut w1);
    g1.sort();
    assert_same(&g1, &["sub/b.wtexcl", "sub/ok.txt"]);
    assert!(bad(&w1).is_none());
    // Walking worktree subdir
    assert_same(&files(one_root(&wt_sub)), &["b.wtexcl", "ok.txt"]);

    // Nested submodule using relative gitdir (no commondir): isolates parent .gitignore
    let submod_git = join(&root, "outer/.git/modules/mod1");
    let outer = join(&root, "outer");
    let mod1 = join(&outer, "mod1");
    fs::make_dir_all(join(&submod_git, "info"));
    fs::make_dir_all(&mod1);
    fs::write(join(&outer, ".gitignore"), "*.outer\n");
    fs::write(join(&outer, ".ignore"), "*.outer_ig\n");
    fs::write(join(&mod1, ".git"), "gitdir: ../.git/modules/mod1\n");
    fs::write(join(&submod_git, "info/exclude"), "*.subexcl\n");
    fs::write(join(&mod1, ".gitignore"), "*.subgit\n");
    fs::write(join(&outer, "top.outer"), "x");
    fs::write(join(&outer, "z_after.outer"), "x");
    for f in [
        "in.outer",
        "in.outer_ig",
        "in.subexcl",
        "in.subgit",
        "ok.txt",
    ] {
        fs::write(join(&mod1, f), "x");
    }
    assert_same(&files(one_root(&outer)), &["mod1/in.outer", "mod1/ok.txt"]);
}

/// resolve_global_ignore and global gitignore apply inside repos with gitconfig, XDG and HOME precedence
#[test]
fn resolve_global_ignore_and_global_gitignore_apply_inside_repos_with_gitconfig_xdg_and_home_precedence()
 {
    let cfg = "# top comment\n[user]\n\texcludesFile = /wrong\n[core \"sub\"]\n\texcludesFile = /also_wrong\n[CORE]\n\tEXCLUDESFILE = ~/.first\n\texcludesFile = \"~/my dir/gi;1\" # inline comment\n";
    assert!(
        matches!(parse_gitconfig_excludes(cfg.as_bytes(), b"/home/user"), Some(p) if p == b"/home/user/my dir/gi;1")
    );
    assert!(
        parse_gitconfig_excludes(b"[core]\n\texcludesfile = ~other/gi\n", b"/home/user").is_none()
    );
    assert!(parse_gitconfig_excludes(b"[core]\n\texcludesfile = ~/gi\n", b"").is_none());
    assert!(
        parse_gitconfig_excludes(
            b"[core]\n\texcludesfile = /a\n\texcludesfile = \n",
            b"/home/user"
        )
        .is_none()
    );
    assert!(
        matches!(parse_gitconfig_excludes(b"[core] excludesfile = /abs/ignore ; note\r\n", b"/home/user"), Some(p2) if p2 == b"/abs/ignore")
    );

    let root = fresh("globalig");
    let home = join(&root, "home");
    let xdg = join(&root, "xdg");
    let repo = join(&root, "repo");
    let plain = join(&root, "plain");
    fs::make_dir_all(join(&home, ".config/git"));
    fs::make_dir_all(join(&xdg, "git"));
    fs::make_dir_all(join(&repo, ".git"));
    fs::make_dir_all(&plain);

    // Precedence of resolve_global_ignore: empty -> None, HOME -> ~/.config/git/ignore,
    // XDG -> $XDG_CONFIG_HOME/git/ignore, ~/.gitconfig core.excludesFile -> overrides XDG.
    assert!(resolve_global_ignore("", "").is_none());
    let want_home = join(&home, ".config/git/ignore");
    assert!(matches!(resolve_global_ignore(&home, ""), Some(rh) if rh == want_home));
    let want_xdg = join(&xdg, "git/ignore");
    assert!(matches!(resolve_global_ignore(&home, &xdg), Some(rx) if rx == want_xdg));
    let custom_gi = join(&home, ".my_global_ignore");
    fs::write(
        join(&home, ".gitconfig"),
        "[core]\n\texcludesFile = ~/.my_global_ignore\n",
    );
    assert!(matches!(resolve_global_ignore(&home, &xdg), Some(rc) if rc == custom_gi));

    // Global file with valid rules + an invalid UTF-8 line still applies valid rules.
    let mut gi_bytes = b"*.swp\n".to_vec();
    gi_bytes.push(0xff);
    gi_bytes.push(10);
    gi_bytes.extend_from_slice(b"!keep.swp\n*.bak\n");
    fs::write(&custom_gi, gi_bytes);
    fs::write(join(&repo, ".gitignore"), "!local.swp\n");
    for f in ["drop.swp", "drop.bak", "keep.swp", "local.swp", "ok.txt"] {
        fs::write(join(&repo, f), "x");
        fs::write(join(&plain, f), "x");
    }

    // Default Options.global_ignore is None -> no implicit global gitignore loaded.
    assert_same(
        &files(RawOptions::new([repo.clone()])),
        &["drop.bak", "drop.swp", "keep.swp", "local.swp", "ok.txt"],
    );

    // Wired via resolve_global_ignore(&home, &xdg) -> applies inside repos, overridden by .gitignore.
    let mut in_repo = RawOptions::new([repo.clone()]);
    in_repo.global_ignore = resolve_global_ignore(&home, &xdg);
    assert_same(&files(in_repo), &["keep.swp", "local.swp", "ok.txt"]);

    // Outside a git repo, global gitignore must NOT apply.
    let mut out_repo = RawOptions::new([plain]);
    out_repo.global_ignore = resolve_global_ignore(&home, &xdg);
    assert_same(
        &files(out_repo),
        &["drop.bak", "drop.swp", "keep.swp", "local.swp", "ok.txt"],
    );

    // Missing global gitignore does not set w.bad.
    let mut missing = RawOptions::new([repo]);
    missing.global_ignore = Some(join(&root, "does_not_exist"));
    let mut wm = RawWalk::new(missing);
    loop {
        if wm.next().is_none() {
            break;
        }
    }
    assert!(bad(&wm).is_none());
}

/// hidden entries, .git and ignore files are the caller's choice
#[test]
fn hidden_entries_git_and_ignore_files_are_the_callers_choice() {
    let root = fresh("hidden");
    fixture(&root);
    let mut plain = one_root(&root);
    plain.hidden = true;
    plain.no_ignore = true;
    plain.enter_git = true;
    let all = files(plain);
    assert!(all.len() == 15);
    assert!(has(&all, ".git/info/exclude"));
    assert!(has(&all, ".hid/h.txt"));
    assert!(has(&all, "build/x.rs"));
    assert!(has(&all, "a.log"));
    let mut kept = one_root(&root);
    kept.hidden = true;
    let shown = files(kept);
    assert!(shown.len() == 8);
    assert!(has(&shown, ".gitignore"));
    assert!(!has(&shown, ".git/info/exclude"));
    assert!(has(&shown, ".hid/h.txt"));
    assert!(!has(&shown, "a.log"));
}

/// non-UTF-8 ignore bytes record w.bad when report_non_utf8 is set and a directory named .gitignore is walked quietly
#[test]
fn non_utf_8_ignore_bytes_record_w_bad_when_report_non_utf8_is_set_and_a_directory_named_gitignore_is_walked_quietly()
 {
    // A *directory* wearing the ignore file's name is not a rule source: `ripgrep` walks it
    // without a word, so nothing is recorded and the walk still yields every real file.
    let root = fresh("badignore");
    let gi = join(&root, ".gitignore");
    fs::make_dir_all(&gi);
    fs::write(join(&root, "kept.txt"), "x");
    let mut opts = one_root(&root);
    opts.gitignore = GitIgnorePolicy::ForceRepo;
    let mut w = RawWalk::new(opts);
    let got = rels_of_files(&mut w);
    assert_same(&got, &["kept.txt"]);
    assert!(bad(&w).is_none() && errors(&w).is_empty());

    // Mixed valid & invalid UTF-8 lines: silent by default (report_non_utf8 = false),
    // record w.bad when report_non_utf8 = true, and still honor valid rules in both modes.
    let bad_utf8 = fresh("badutf8");
    let ig = join(&bad_utf8, ".ignore");
    let mut raw = b"*.before\n".to_vec();
    raw.push(0xff);
    raw.push(0xfe);
    raw.push(10);
    raw.extend_from_slice(b"*.after\n");
    fs::write(&ig, raw);
    fs::write(join(&bad_utf8, "x.before"), "x");
    fs::write(join(&bad_utf8, "x.after"), "x");
    fs::write(join(&bad_utf8, "ok.txt"), "x");
    let mut w2_quiet = RawWalk::new(one_root(&bad_utf8));
    let got2_quiet = rels_of_files(&mut w2_quiet);
    assert_same(&got2_quiet, &["ok.txt"]);
    assert!(bad(&w2_quiet).is_none() && errors(&w2_quiet).is_empty());

    let mut opts2 = one_root(&bad_utf8);
    opts2.ignore.report_non_utf8 = true;
    let mut w2 = RawWalk::new(opts2);
    let got2 = rels_of_files(&mut w2);
    assert_same(&got2, &["ok.txt"]);
    assert!(matches!(bad(&w2), Some(p) if p == ig));

    // A repository without .git/info/exclude must not falsely set w.bad.
    let clean = fresh("cleanrepo");
    fs::make_dir_all(join(&clean, ".git"));
    fs::write(join(&clean, "ok.txt"), "x");
    let mut w3 = RawWalk::new(one_root(&clean));
    loop {
        if w3.next().is_none() {
            break;
        }
    }
    assert!(bad(&w3).is_none());
}

/// an explicit file root is one entry at depth zero
#[test]
fn an_explicit_file_root_is_one_entry_at_depth_zero() {
    let root = fresh("fileroot");
    fs::write(join(&root, "one.txt"), "x");
    let mut w = RawWalk::new(one_root(join(&root, "one.txt")));
    let first = w.next();
    assert!(
        matches!(&first, Some(e) if e.depth == 0 && e.name == b"one.txt" && e.kind == FileKind::File)
    );
    assert!(w.next().is_none());
}

/// trees deeper than 64 walk cleanly, and MAX_DEPTH is far past any real tree
#[test]
fn trees_deeper_than_64_walk_cleanly_and_max_depth_is_far_past_any_real_tree() {
    assert_eq!(MAX_DEPTH, 4096);
    let root70 = fresh("deep70");
    let mut d70 = text(&root70);
    for i in 0..70 {
        d70 = format!("{}/d", d70);
        fs::create_dir(&d70);
        fs::write(format!("{}/f{}.txt", d70, i), "x");
    }
    let mut w70 = RawWalk::new(one_root(&root70));
    let count70 = rels_of_files(&mut w70).len();
    assert!(count70 == 70);
    assert!(bad(&w70).is_none());

    // Past the old 256 cap and inside MAX_DEPTH: every level is walked, and nothing is
    // silently dropped (a path string stays far inside the host's PATH_MAX here).
    let root = fresh("deep");
    let mut dir = text(&root);
    for _ in 0..300 {
        dir = format!("{}/d", dir);
        fs::create_dir(&dir);
        fs::write(format!("{}/f", dir), "x");
    }
    let mut wmax = RawWalk::new(one_root(&root));
    let count = rels_of_files(&mut wmax).len();
    assert!(count == 300);
    assert!(bad(&wmax).is_none());

    // An explicit opts.max_depth cap must NOT record w.bad.
    let mut bounded = one_root(&root);
    bounded.max_depth = Some(3);
    let mut wb = RawWalk::new(bounded);
    loop {
        if wb.next().is_none() {
            break;
        }
    }
    assert!(bad(&wb).is_none());
}

/// opts.sorted = false skips per-dir sorting while yielding the exact same files
#[test]
fn opts_sorted_false_skips_per_dir_sorting_while_yielding_the_exact_same_files() {
    let root = fresh("unsorted");
    fixture(&root);
    let mut u = one_root(&root);
    u.sorted = false;
    assert_same(
        &files(u),
        &[
            "README.md",
            "keep.log",
            "src/main.rs",
            "src/nested/keep.log",
        ],
    );
}

/// excludes honor trailing-slash dir_only and leading-slash root anchors
#[test]
fn excludes_honor_trailing_slash_dir_only_and_leading_slash_root_anchors() {
    let root = fresh("exclude");
    fs::make_dir_all(join(&root, "keep"));
    fs::make_dir_all(join(&root, "drop"));
    fs::make_dir_all(join(&root, "nested/drop"));
    fs::write(join(&root, "keep/a.txt"), "x");
    fs::write(join(&root, "keep/drop"), "x");
    fs::write(join(&root, "drop/b.txt"), "x");
    fs::write(join(&root, "nested/drop/c.txt"), "x");
    let mut shut = one_root(&root);
    shut.excludes.push(Glob::parse("drop/"));
    assert_same(&files(shut), &["keep/a.txt", "keep/drop"]);
    let mut anchored = one_root(&root);
    anchored.excludes.push(Glob::parse("/drop"));
    assert_same(
        &files(anchored),
        &["keep/a.txt", "keep/drop", "nested/drop/c.txt"],
    );
    let mut reopened = one_root(&root);
    reopened.excludes.push(Glob::parse("drop/"));
    reopened.excludes.push(Glob::parse("!drop"));
    assert_same(
        &files(reopened),
        &["drop/b.txt", "keep/a.txt", "keep/drop", "nested/drop/c.txt"],
    );
}

/// a repository's .gitignore waits when the caller says it is not one
#[test]
fn a_repositorys_gitignore_waits_when_the_caller_says_it_is_not_one() {
    let root = fresh("repo");
    fs::write(join(&root, ".gitignore"), "*.log\n");
    fs::write(join(&root, "a.log"), "x");
    fs::write(join(&root, "keep.txt"), "x");
    let mut outside = one_root(&root);
    outside.gitignore = GitIgnorePolicy::Never;
    assert_same(&files(outside), &["a.log", "keep.txt"]);
    fs::make_dir_all(join(&root, ".git"));
    let mut inside = one_root(&root);
    inside.gitignore = GitIgnorePolicy::RepoOnly;
    assert_same(&files(inside), &["keep.txt"]);
}

/// yielding a directory defers listing its children until the next pull
#[test]
fn yielding_a_directory_defers_listing_its_children_until_the_next_pull() {
    let root = fresh("lazy");
    // `sub/.ignore` holds a non-UTF-8 byte, so with `report_non_utf8 = true` *reading* it
    // records `w.bad`; merely yielding `sub` must not have read it yet.
    fs::make_dir_all(join(&root, "sub"));
    let mut bad_ig = b"*.skip\n".to_vec();
    bad_ig.push(0xff);
    fs::write(join(&root, "sub/.ignore"), bad_ig);
    fs::write(join(&root, "sub/a.txt"), "x");
    let mut opts = one_root(&root);
    opts.gitignore = GitIgnorePolicy::Always;
    opts.ignore.report_non_utf8 = true;
    let mut w = RawWalk::new(opts);
    let first = w.next();
    assert!(matches!(&first, Some(e) if e.name == b"sub" && e.kind == FileKind::Dir));
    // `sub` has not been listed yet, so its unreadable `.ignore` is untouched.
    assert!(bad(&w).is_none());
    let second = w.next();
    assert!(matches!(&second, Some(e) if e.rel == b"sub/a.txt"));
    assert!(bad(&w).is_some());
}

/// nested .git inside a non-repo root enables .gitignore only for that subtree and handles bad .git files
#[test]
fn nested_git_inside_a_non_repo_root_enables_gitignore_only_for_that_subtree_and_handles_bad_git_files()
 {
    let root = fresh("nested_nonrepo");
    let proj = join(&root, "proj");
    let sib = join(&root, "sib");
    let badg = join(&root, "badg");
    fs::make_dir_all(join(&proj, ".git"));
    fs::make_dir_all(&sib);
    fs::make_dir_all(&badg);
    fs::write(join(&proj, ".gitignore"), "*.tmp\n");
    fs::write(join(&sib, ".gitignore"), "*.tmp\n");
    fs::write(join(&badg, ".git"), "not a gitdir pointer\n");
    fs::write(join(&badg, ".gitignore"), "*.tmp\n");
    for d in [proj, sib, badg] {
        fs::write(join(&d, "drop.tmp"), "x");
        fs::write(join(&d, "keep.txt"), "x");
    }
    let mut w = RawWalk::new(one_root(&root));
    let mut got = rels_of_files(&mut w);
    got.sort();
    assert_same(
        &got,
        &[
            "badg/keep.txt",
            "proj/keep.txt",
            "sib/drop.tmp",
            "sib/keep.txt",
        ],
    );
    assert!(bad(&w).is_none());
}

/// multi-root walk rewinds repo status and ancestor ignore rules between roots
#[test]
fn multi_root_walk_rewinds_repo_status_and_ancestor_ignore_rules_between_roots() {
    let root = fresh("multiroot");
    let repo_sub = join(&root, "repo/sub");
    let plain = join(&root, "plain");
    fs::make_dir_all(join(&root, "repo/.git"));
    fs::make_dir_all(&repo_sub);
    fs::make_dir_all(&plain);
    fs::write(join(&root, "repo/.gitignore"), "*.log\n");
    fs::write(join(&plain, ".gitignore"), "*.log\n");
    fs::write(join(&repo_sub, "a.log"), "x");
    fs::write(join(&repo_sub, "ok.txt"), "x");
    fs::write(join(&plain, "b.log"), "x");
    fs::write(join(&plain, "ok2.txt"), "x");
    assert_same(
        &files(RawOptions::new([repo_sub, plain])),
        &["b.log", "ok.txt", "ok2.txt"],
    );
}

/// Where the path below a rule's base starts. It does not use the code under test.
fn ref_base_sub(base: &[u8], rel: &[u8], fold: bool) -> Option<usize> {
    if base.is_empty() {
        return Some(0);
    }
    if rel.len() <= base.len() || rel[base.len()] != b'/' {
        return None;
    }
    let head = &rel[..base.len()];
    let same = if fold {
        head.eq_ignore_ascii_case(base)
    } else {
        head == base
    };
    same.then_some(base.len() + 1)
}

/// A linear scan over every rule, to check the indexed `Ignore::verdict` against.
fn verdict_linear(ig: &Ignore, rel: &[u8], is_dir: bool) -> Option<bool> {
    let mut best: Option<(u8, bool)> = None;
    for (rule, meta) in ig.rules.iter().zip(&ig.meta) {
        let r = rule.line;
        if best.is_some_and(|(tier, _)| r.tier < tier)
            || (meta.score & SCORE_SEQ_MASK <= ig.git_floor && (r.tier == 1 || r.tier == 2))
            || (r.dir_only && !is_dir)
        {
            continue;
        }
        let base = ig.bases[r.base].as_slice();
        let fold = ig.is_fold();
        let mode = if fold {
            CaseMode::Insensitive
        } else {
            CaseMode::Sensitive
        };
        let hit = if r.is_ancestor {
            if r.anchored {
                match_ancestor_anchored(&rule.pattern, base, rel, mode)
            } else {
                glob_at_plain(&rule.pattern, 0, rel, leaf_start_bytes(rel, 0), mode)
            }
        } else {
            let Some(sub) = ref_base_sub(base, rel, fold) else {
                continue;
            };
            let start = if r.anchored {
                sub
            } else {
                leaf_start_bytes(rel, sub)
            };
            glob_at_plain(&rule.pattern, 0, rel, start, mode)
        };
        if hit {
            best = Some((r.tier, !r.negated));
        }
    }
    best.map(|(_, ignored)| ignored)
}

#[track_caller]
fn check_parity(ig: &Ignore, paths: &[&str]) -> usize {
    for path in paths {
        for (kind, is_dir) in [(EntryKind::File, false), (EntryKind::Dir, true)] {
            let want = verdict_linear(ig, path.as_bytes(), is_dir);
            assert_eq!(ig.verdict(path, kind), want, "{path} {kind:?}");
        }
    }
    paths.len() * 2
}

/// bucketed Ignore.verdict has 100% differential parity with linear scan across 500+ cases and rewinds
#[test]
fn bucketed_ignore_verdict_has_100_differential_parity_with_linear_scan_across_500_cases_and_rewinds()
 {
    let paths: Vec<&str> = vec![
        "",
        "a/",
        "src/",
        "/root_only",
        "main.rs",
        "lib.rs",
        "foo.rs",
        ".rs",
        "rs",
        "foo.",
        "foo..rs",
        "a.o",
        "keep.o",
        "anc_keep.o",
        "excl_keep.o",
        "a.a",
        "a.c",
        "a.h",
        "x.log",
        "keep.log",
        "x.tmp",
        "x.swp",
        "global_keep.swp",
        "x.bak",
        "target",
        "node_modules",
        ".DS_Store",
        "root_only",
        "root_dir",
        "a.top",
        "sub/a.top",
        "sub/root_only",
        "sub/root_dir",
        "sub/target",
        "app.tar.gz",
        "special.tar.gz",
        "plain.gz",
        "keep.d",
        "drop.d",
        "alpha",
        "beta",
        "gamma",
        "mod.pyc",
        "na.pat",
        "n5.pat",
        "#hash",
        "!bang",
        "d*star",
        "sp ",
        "f.tmp",
        "café.txt",
        "deep.hit",
        "x/y/deep.hit",
        "a/b",
        "a/x/y/b",
        "only_sub.txt",
        "anc_root_only",
        "anc_exact",
        "anc_dir",
        "anc_star.log",
        "sub/anc_star.log",
        "ign_exact",
        "x.ign_keep",
        "rg_force.ign_keep",
        "x.rg",
        "x.dup",
        "x.excl",
        "src/main.rs",
        "src/lib.rs",
        "src/other.rs",
        "src/local_only",
        "src/a.loc",
        "src/deep/local_only",
        "src/deep/a.loc",
        "src/sub_target",
        "src/one.x",
        "src/x.log",
        "src/src_ign.rs",
        "src/a.o",
        "src/.rs",
        "src2/main.rs",
        "src/inner/main.rs",
        "src/inner/lib.rs",
        "src/inner/z.inner",
        "src/inner/a.rs",
        "src/submod/a.rs",
        "src/submod/a.o",
        "src/submod/a.swp",
        "src/submod/x.rg",
        "src/submod/drop.submod",
        "src/submod/keep.submod",
        "src/submod/ign_exact",
        "a.d/plain",
        "foo]bar",
        "x.{}",
        "x.{a,b",
    ];

    let mut ig = Ignore::empty();
    let mut total = check_parity(&ig, paths.as_slice());

    // Ancestor + all 5 tiers at root
    ig.add_tiered("sub", BaseKind::Ancestor, "*.o\n!anc_keep.o\nanc_exact\n/anc_root_only\n/*.o\nsub/only_sub.txt\n**/anc_star.log\nanc_dir/\n", Tier::Gitignore);
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "*.swp\n.DS_Store\n*.bak\n!global_keep.swp\n",
        Tier::Global,
    );
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "*.excl\n*.o\n!excl_keep.o\ntarget/\n",
        Tier::Exclude,
    );
    ig.add_tiered("", BaseKind::UnderRoot, "*.rs\n*.o\n*.log\n*.tmp\ntarget/\nnode_modules/\n.DS_Store\n/root_only\n/root_dir/\n/*.top\n!main.rs\n!keep.log\n!keep.o\n*.tar.gz\n*.gz\n!special.tar.gz\n*.{c,h}\n{alpha,beta}\n*.[oa]\n*.py[cod]\n[!0-9].pat\n\\#hash\n\\!bang\nd\\*star\nsp\\ \n*.t\\mp\n**/deep.hit\na/**/b\nsrc/*.x\ncafé.txt\n*.d/\n!keep.d/\n*.dup\n*.dup\n!*.dup\n*.dup\nfoo]bar\nx.{}\nx.{a,b\n", Tier::Gitignore);
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "!*.ign_keep\n*.o\nign_exact\n!target/\n",
        Tier::Ignore,
    );
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "rg_force.ign_keep\n!ign_exact\n*.rg\n",
        Tier::Rgignore,
    );
    total += check_parity(&ig, paths.as_slice());

    // Push subdir `src`
    let m_root = ig.mark();
    ig.add_tiered(
        "src",
        BaseKind::UnderRoot,
        "*.rs\n!lib.rs\nmain.rs\n/local_only\n/*.loc\nsub_target/\n!*.log\n*.o\n",
        Tier::Gitignore,
    );
    ig.add_tiered("src", BaseKind::UnderRoot, "!src_ign.rs\n", Tier::Ignore);
    total += check_parity(&ig, paths.as_slice());

    // Push nested subdir `src/inner`
    let m_src = ig.mark();
    ig.add_tiered(
        "src/inner",
        BaseKind::UnderRoot,
        "*.inner\n!main.rs\n*.rs\nlib.rs\n!*.dup\n",
        Tier::Gitignore,
    );
    total += check_parity(&ig, paths.as_slice());

    // Rewind `src/inner`, push nested repo `src/submod` with git_floor isolation
    ig.rewind(m_src);
    assert!(!ig.ext.contains_key(&b"inner"[..]));
    total += check_parity(&ig, paths.as_slice());
    let prev_floor = ig.enter_repo();
    ig.add_tiered(
        "src/submod",
        BaseKind::UnderRoot,
        "*.submod\n!keep.submod\n",
        Tier::Gitignore,
    );
    total += check_parity(&ig, paths.as_slice());

    // Restore repo & rewind back to root
    ig.rewind(m_src);
    assert!(!ig.ext.contains_key(&b"submod"[..]) && !ig.exact.contains_key(&b"keep.submod"[..]));
    ig.restore_repo(prev_floor);
    ig.rewind(m_root);
    total += check_parity(&ig, paths.as_slice());

    // Re-add conflicting rules on top of root after rewind, then full rewind to (0, 0)
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "!*.rs\n!*.o\nkeep.log\n!target/\n",
        Tier::Rgignore,
    );
    total += check_parity(&ig, paths.as_slice());
    ig.rewind((0, 0));
    assert!(
        ig.rules.is_empty() && ig.exact.is_empty() && ig.ext.is_empty() && ig.general_len() == 0
    );
    total += check_parity(&ig, paths.as_slice());
    assert!(total > 1000);
}

/// non-UTF-8 byte in .gitignore/.ignore/.rgignore/gitconfig skips only the bad line
#[test]
fn non_utf_8_byte_in_gitignore_ignore_rgignore_gitconfig_skips_only_the_bad_line() {
    let root = fresh("latin1_ignore");
    let repo = join(&root, "repo");
    let home = join(&root, "home");
    fs::make_dir_all(join(&repo, ".git/info"));
    fs::make_dir_all(&home);

    // Exact `caf\xe9.txt\n*.tmp\n` in .gitignore (no trailing newline on final rule)
    let mut gi = b"caf".to_vec();
    gi.push(0xe9);
    gi.extend_from_slice(b".txt\n*.tmp");
    fs::write(join(&repo, ".gitignore"), gi);

    // CRLF + non-UTF-8 + negation in .ignore
    let mut ig_b = b"*.log\r\nbad".to_vec();
    ig_b.push(0xe9);
    ig_b.extend_from_slice(b"\r\n!keep.log\r\n");
    fs::write(join(&repo, ".ignore"), ig_b);

    // Valid rule followed by non-UTF-8 last line with no trailing newline in .rgignore
    let mut rg_b = b"*.rg\nbad".to_vec();
    rg_b.push(0xe9);
    fs::write(join(&repo, ".rgignore"), rg_b);

    // Non-UTF-8 author line in ~/.gitconfig must not drop [core] excludesFile
    let custom_gi = join(&home, ".gignore");
    fs::write(&custom_gi, "*.glob\n");
    let mut cfg_b = b"[user]\n\tname = Ren".to_vec();
    cfg_b.push(0xe9);
    cfg_b.extend_from_slice(b"\n[core]\n\texcludesFile = ~/.gignore\n");
    fs::write(join(&home, ".gitconfig"), cfg_b);
    assert!(matches!(resolve_global_ignore(&home, ""), Some(gpath) if gpath == custom_gi));

    for f in [
        "drop.tmp",
        "drop.log",
        "keep.log",
        "drop.rg",
        "drop.glob",
        "ok.txt",
    ] {
        fs::write(join(&repo, f), "x");
    }
    let mut opts = one_root(&repo);
    opts.global_ignore = resolve_global_ignore(&home, "");
    opts.ignore.report_non_utf8 = true;
    let mut w = RawWalk::new(opts);
    let mut got = rels_of_files(&mut w);
    got.sort();
    assert_same(&got, &["keep.log", "ok.txt"]);
    // All 3 malformed ignore files are recorded in `errors`, with `bad` matching the first!
    assert!(errors(&w).len() == 3);
    assert!(errors(&w).len() == 3);
    assert!(matches!(bad(&w), Some(first) if first == errors(&w)[0]));
    assert!(errors(&w)[0] == join(&repo, ".gitignore"));
    assert!(errors(&w)[1] == join(&repo, ".ignore"));
    assert!(errors(&w)[2] == join(&repo, ".rgignore"));
}

/// Walk.errors and Walk.all_errors preserve every unreadable path in encounter order while keeping Walk.bad as first
#[test]
fn walk_errors_and_walk_all_errors_preserve_every_unreadable_path_in_encounter_order_while_keeping_walk_bad_as_first()
 {
    let root = fresh("multi_errors");
    let miss1 = join(&root, "missing_one");
    let good = join(&root, "good");
    let miss2 = join(&root, "missing_two");
    let sub_a = join(&good, "a");
    let sub_b = join(&good, "b");
    fs::make_dir_all(sub_a.clone());
    fs::make_dir_all(sub_b.clone());
    // Both ignore files carry a non-UTF-8 byte, so reading each records its path as unreadable.
    let mut bad_gi = b"*.skip\n".to_vec();
    bad_gi.push(0xff);
    let mut bad_ig = b"*.skip\n".to_vec();
    bad_ig.push(0xfe);
    fs::write(join(&sub_a, ".gitignore"), bad_gi);
    fs::write(join(&sub_b, ".ignore"), bad_ig);
    fs::write(join(&sub_a, "ok_a.txt"), "x");
    fs::write(join(&sub_b, "ok_b.txt"), "x");

    let mut opts = RawOptions::new([miss1.clone(), good.clone(), miss2.clone()]);
    opts.gitignore = GitIgnorePolicy::Always;
    opts.ignore.report_non_utf8 = true;
    let mut w = RawWalk::new(opts);
    let mut got = rels_of_files(&mut w);
    got.sort();
    assert_same(&got, &["a/ok_a.txt", "b/ok_b.txt"]);
    assert!(matches!(bad(&w), Some(first) if first == miss1));
    let errs = errors(&w);
    assert!(errs.len() == 4);
    assert!(errs[0] == miss1);
    assert!(errs[1] == join(&sub_a, ".gitignore"));
    assert!(errs[2] == join(&sub_b, ".ignore"));
    assert!(errs[3] == miss2);
    assert!(errors(&w).len() == 4);
}

fn split_parity_ok(ig: &Ignore, rel: &str, is_dir: bool) -> bool {
    let kind = if is_dir {
        EntryKind::Dir
    } else {
        EntryKind::File
    };
    let want = verdict_linear(ig, rel.as_bytes(), is_dir);
    if ig.verdict(rel, kind) != want {
        return false;
    }
    let (parent, name) = rel.rsplit_once('/').unwrap_or(("", rel));
    let mut scratch = EntryScratch::new();
    ig.verdict_entry(parent.as_bytes(), name.as_bytes(), kind, &mut scratch) == want
}

/// fast rule opcodes, Bloom rewinds, flat braces, and verdict_entry match linear scan
#[test]
fn fast_rule_opcodes_bloom_rewinds_flat_braces_and_verdict_entry_match_linear_scan() {
    let cases: Vec<&str> = vec![
        "",
        "x",
        ".log",
        ".min.js",
        "a.min.js",
        "keep.min.js",
        "a.tar.gz",
        "foo.",
        "temp_0",
        "temp_",
        "xtemp_0",
        "ast_gen.blood",
        "mod_001.blood",
        "core.dump",
        "snap_1.txt",
        "snap_.txt",
        "xsnap_1.txt",
        "draft-3.md",
        "final-3.md",
        "store.db-wal",
        "store.db-",
        "store.db",
        "a~",
        "~",
        "generated",
        "a/generated",
        "a/b/generated",
        "cache/x.bin",
        "a/cache/x.bin",
        "a/cache/x.meta",
        "docs/draft-1.md",
        "docs/sec/nested/draft-9.md",
        "docs/sec/final-9.md",
        "src/vendor/legacy",
        "src/vendor/legacy2",
        "x/src/vendor/legacy",
        "vendor",
        "vendor/a",
        "vendor/a/b",
        "vendor2/a",
        "a/b",
        "a/b/c",
        "a//b",
        "pkg/sub_02/x.dat",
        "pkg/sub_03/x.dat",
        "only_sub.txt",
        "deep/a.txt",
        "deep/sub/b.txt",
        "anc_temp_1",
        "anc.db-shm",
        "foo..bar",
        "foo.bar",
        "fooabar",
        "test_4.out",
        "test_a.out",
        "edit.swp",
        "edit.swo",
        "edit.orig",
        "pre_a_suf.rs",
        "pre_b_suf.rs",
        "alpha",
        "beta",
        "x.{}",
        "x.{a,b",
        "foo]bar",
        "f.tmp",
        "d/x.keep",
    ];
    let mut ig = Ignore::empty();
    ig.add_tiered(
        "sub",
        BaseKind::Ancestor,
        "sub/only_sub.txt\nsub/deep/**\n**/anc_leaf\n*.min.js\nanc_temp_*\n*.db-*\n",
        Tier::Gitignore,
    );
    let m1 = ig.mark();
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "**/generated/\n**/**/deep_leaf\n**/*.bin\n!cache/keep.bin\n*.tar.gz\n!keep.min.js\ntemp_*\n*_gen.blood\n*~\ncore.*\n**/snap_*.txt\ndocs/**/draft-*.md\nsrc/vendor/legacy\nvendor/**\na/b/**\na//b\nfoo\\..bar\nfoo[a.]bar\ntest_[0-9].out\n*.{swp,swo,orig}\npre_{a,b}_suf.rs\n{alpha,beta}\nx.{}\nx.{a,b\nfoo]bar\n*.t\\mp\n",
        Tier::Gitignore,
    );
    let m2 = ig.mark();
    ig.add_tiered(
        "pkg",
        BaseKind::UnderRoot,
        "sub_02/*.dat\n!temp_0\n*.keep\n",
        Tier::Gitignore,
    );
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "!docs/draft-1.md\n!a.tar.gz\n",
        Tier::Ignore,
    );
    for path in &cases {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }
    // Synthetic mid-base rewind exercises `rebuild_filters` fallback path.
    let mid_rule = m2.1 + 1;
    ig.rewind((m2.0 + 1, mid_rule));
    for path in &cases {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }
    ig.rewind(m2);
    for path in &cases {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }
    ig.rewind(m1);
    for path in &cases {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }
    ig.rewind((0, 0));
    assert!(ig.rules.is_empty());
    assert!(ig.verdict("a.min.js", EntryKind::File).is_none());

    // Verify `excluded` / `allowed` / `glob_at` fast paths on edge patterns.
    let globs = vec![
        Glob::parse("*.blood"),
        Glob::parse("*.{rs,md,}"),
        Glob::parse("!*_gen.blood"),
        Glob::parse("!**/generated/"),
        Glob::parse("src/**/*.blood"),
        Glob::parse("a{b,c}d"),
        Glob::parse("Makefile"),
    ];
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
    assert!(excluded(
        &[Glob::parse("*.{c,h}"), Glob::parse("!keep.h")],
        "a.c",
        EntryKind::File
    ));
    assert!(!excluded(
        &[Glob::parse("*.{c,h}"), Glob::parse("!keep.h")],
        "keep.h",
        EntryKind::File
    ));
    assert!(!excluded(
        &[Glob::parse("*.{c,h}")],
        "a.rs",
        EntryKind::File
    ));
    assert!(glob_at("a/**/b", 0, "a/b", 0, CaseMode::Sensitive));
    assert!(!glob_at("a/**/b", 0, "a/bc", 0, CaseMode::Sensitive));
    assert!(glob_at(
        "temp_*",
        0,
        "temp_123456789",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at(
        "*_gen.blood",
        0,
        "x_gen.blood",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at(
        "*_gen.blood",
        0,
        "gen.blood",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at("a\\d", 0, "ad", 0, CaseMode::Sensitive));
    assert!(!glob_at("a\\d", 0, "a\\d", 0, CaseMode::Sensitive));
    assert!(glob_at("a[b-d]e", 0, "ace", 0, CaseMode::Sensitive));
    assert!(!glob_at("a[z-a]e", 0, "ace", 0, CaseMode::Sensitive));
}

/// anchored bare globstar (/**, !/**, /**/) matches nested paths and ancestor bases
#[test]
fn anchored_bare_globstar_matches_nested_paths_and_ancestor_bases() {
    let paths: Vec<&str> = vec![
        "top.txt",
        "sub/nested.txt",
        "sub/deep/keep.txt",
        "sub",
        "sub/deep",
        "other/x.rs",
    ];
    // UnderRoot: /** ignores nested paths too; /* and /*** stay single-segment.
    let mut ig = Ignore::empty();
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        "/**\n!sub/\n!sub/deep/\n!keep.txt\n",
        Tier::Gitignore,
    );
    for p in paths {
        assert!(split_parity_ok(&ig, p, false));
        assert!(split_parity_ok(&ig, p, true));
    }
    assert!(ig.verdict("top.txt", EntryKind::File) == Some(true));
    assert!(ig.verdict("sub/nested.txt", EntryKind::File) == Some(true));
    assert!(ig.verdict("sub/deep/keep.txt", EntryKind::File) == Some(false));

    // Negated !/** and directory-only /**/ across UnderRoot and Ancestor bases.
    let mut ig_anc = Ignore::empty();
    ig_anc.add_tiered("parent/sub", BaseKind::Ancestor, "/**\n", Tier::Gitignore);
    assert!(ig_anc.verdict("sub/nested.txt", EntryKind::File) == Some(true));
    assert!(split_parity_ok(&ig_anc, "sub/nested.txt", false));
    ig_anc.add_tiered("parent/sub", BaseKind::Ancestor, "!/**\n", Tier::Ignore);
    assert!(ig_anc.verdict("sub/nested.txt", EntryKind::File) == Some(false));
    assert!(split_parity_ok(&ig_anc, "sub/nested.txt", false));

    let mut ig_dir = Ignore::empty();
    ig_dir.add_tiered("", BaseKind::UnderRoot, "/**/\n", Tier::Gitignore);
    assert!(ig_dir.verdict("sub/nested.txt", EntryKind::File).is_none());
    assert!(ig_dir.verdict("sub/deep", EntryKind::Dir) == Some(true));
    assert!(split_parity_ok(&ig_dir, "sub/nested.txt", false));
    assert!(split_parity_ok(&ig_dir, "sub/deep", true));

    // Single-star /* and triple-star /*** remain single-segment anchored.
    let mut ig_star = Ignore::empty();
    ig_star.add_tiered("", BaseKind::UnderRoot, "/*\n/***\n", Tier::Gitignore);
    assert!(ig_star.verdict("top.txt", EntryKind::File) == Some(true));
    assert!(ig_star.verdict("sub/nested.txt", EntryKind::File).is_none());
    assert!(split_parity_ok(&ig_star, "top.txt", false));
    assert!(split_parity_ok(&ig_star, "sub/nested.txt", false));

    // End-to-end Walk.next with /** allowlist .gitignore.
    let root = fresh("anchored_globstar");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "sub/deep"));
    fs::write(
        join(&root, ".gitignore"),
        "/**\n!sub/\n!sub/deep/\n!keep.txt\n",
    );
    fs::write(join(&root, "drop.txt"), "x");
    fs::write(join(&root, "keep.txt"), "x");
    fs::write(join(&root, "sub/drop2.txt"), "x");
    fs::write(join(&root, "sub/deep/keep.txt"), "x");
    let mut w = RawWalk::new(one_root(&root));
    let mut got = rels_of_files(&mut w);
    got.sort();
    assert_same(&got, &["keep.txt", "sub/deep/keep.txt"]);
}

/// glob_at rejects out-of-bounds pi or ti without trapping
#[test]
fn glob_at_rejects_out_of_bounds_pi_or_ti_without_trapping() {
    assert!(!glob_at("*.{rs,md}", 0, "a", 10, CaseMode::Sensitive));
    assert!(!glob_at("*.{rs,md}", 0, "", 1, CaseMode::Sensitive));
    assert!(!glob_at("*.{rs,md}", 0, "a.rs", 10, CaseMode::Sensitive));
    assert!(!glob_at("a{b,c}", 10, "ab", 0, CaseMode::Sensitive));
    assert!(!glob_at("*.rs", 10, "a.rs", 0, CaseMode::Sensitive));
    assert!(!glob_at("", 1, "", 1, CaseMode::Sensitive));
    assert!(glob_at("a", 1, "b", 1, CaseMode::Sensitive));
    assert!(glob_at("*", 0, "a", 1, CaseMode::Sensitive));
}

/// negated excludes (positive -g) override hidden and ignore rules while honoring rule order
#[test]
fn negated_excludes_positive_g_override_hidden_and_ignore_rules_while_honoring_rule_order() {
    let root = fresh("posglob");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, ".hidden"));
    fs::make_dir_all(join(&root, "sub/ignored_dir"));
    fs::write(
        join(&root, ".gitignore"),
        "skip.log\nignored_dir/\n.foo.txt\n",
    );
    fs::write(join(&root, "a.txt"), "x");
    fs::write(join(&root, ".foo.txt"), "x");
    fs::write(join(&root, ".hidden/h.txt"), "x");
    fs::write(join(&root, "sub/b.txt"), "x");
    fs::write(join(&root, "sub/skip.log"), "x");
    fs::write(join(&root, "sub/ignored_dir/c.txt"), "x");
    fs::write(join(&root, ".git/config"), "x");

    // Positive `-g .gitignore` (flipped to `!.gitignore` in excludes) yields hidden `.gitignore`
    // without opening `.hidden/` or `.git/` or yielding ignored files.
    let mut g_gi = one_root(&root);
    g_gi.excludes.push(Glob::parse("!.gitignore"));
    let got_gi = files(g_gi);
    assert!(has(&got_gi, ".gitignore"));
    assert!(!has(&got_gi, ".hidden/h.txt"));
    assert!(!has(&got_gi, ".git/config"));
    assert!(!has(&got_gi, "sub/skip.log"));

    // Positive `-g *.log` overrides `.gitignore` (`skip.log`).
    let mut g_log = one_root(&root);
    g_log.excludes.push(Glob::parse("!*.log"));
    assert!(has(&files(g_log), "sub/skip.log"));

    // Positive `-g *.txt` overrides both hidden and `.gitignore` (`.foo.txt`).
    let mut g_txt = one_root(&root);
    g_txt.excludes.push(Glob::parse("!*.txt"));
    assert!(has(&files(g_txt), ".foo.txt"));

    // Rule order wins: `-g *.log -g !skip.log` excludes `skip.log`; reversed order includes it.
    let mut drop_last = one_root(&root);
    drop_last.excludes.push(Glob::parse("!*.log"));
    drop_last.excludes.push(Glob::parse("skip.log"));
    assert!(!has(&files(drop_last), "sub/skip.log"));

    let mut keep_last = one_root(&root);
    keep_last.excludes.push(Glob::parse("skip.log"));
    keep_last.excludes.push(Glob::parse("!*.log"));
    assert!(has(&files(keep_last), "sub/skip.log"));

    // Whitelisting an ignored dir enters it; without that, ignored dir stays pruned.
    let mut no_dir = one_root(&root);
    no_dir.excludes.push(Glob::parse("!c.txt"));
    assert!(!has(&files(no_dir), "sub/ignored_dir/c.txt"));

    let mut with_dir = one_root(&root);
    with_dir.excludes.push(Glob::parse("!ignored_dir/"));
    with_dir.excludes.push(Glob::parse("!c.txt"));
    assert!(has(&files(with_dir), "sub/ignored_dir/c.txt"));

    // `enter_git = false` still protects `.git` even under `-g *` (`!*`).
    let mut star = one_root(&root);
    star.excludes.push(Glob::parse("!*"));
    assert!(!has(&files(star.clone()), ".git/config"));
    assert!(has(&files(star), ".hidden/h.txt"));
}

/// opts.sorted = false respects virtual MemFs and never reads host filesystem
#[test]
fn opts_sorted_false_respects_virtual_memfs_and_never_reads_host_filesystem() {
    // There is no virtual file system here, so only the walk itself is checked.
    let vroot = fresh("virtual-unsorted");
    fs::make_dir_all(join(&vroot, "sub"));
    for name in ["z.txt", "a.txt", "sub/m.txt", "drop.txt"] {
        fs::write(join(&vroot, name), "v");
    }
    fs::write(join(&vroot, ".ignore"), "drop.txt\n");
    let mut vu = one_root(&vroot);
    vu.sorted = false;
    assert_same(&files(vu), &["a.txt", "sub/m.txt", "z.txt"]);

    let empty = fresh("virtual-empty");
    let mut hu = one_root(&empty);
    hu.sorted = false;
    assert_eq!(files(hu).len(), 0);
}

/// opts.sorted = true sorts MemFs listings before dot-file scan and yields sorted order
#[test]
fn opts_sorted_true_sorts_memfs_listings_before_dot_file_scan_and_yields_sorted_order() {
    let vroot = fresh("virtual-sorted-dots");
    for dir in ["zzz", "aaa", ".git"] {
        fs::make_dir_all(join(&vroot, dir));
    }
    for name in [
        "z.txt",
        "a.txt",
        "!bang.txt",
        "skip.log",
        "drop.ig",
        "drop.rg",
        "aaa/z.txt",
        "aaa/a.txt",
        "aaa/skip.log",
        "zzz/b.txt",
    ] {
        fs::write(join(&vroot, name), "v");
    }
    fs::write(join(&vroot, ".gitignore"), "*.log\n");
    fs::write(join(&vroot, ".ignore"), "drop.ig\n");
    fs::write(join(&vroot, ".rgignore"), "drop.rg\n");

    let opts = one_root(&vroot);
    assert!(opts.sorted);
    let got: Vec<Vec<u8>> = RawWalk::new(opts).map(|entry| entry.rel).collect();
    assert_same(
        &got,
        &[
            "!bang.txt",
            "a.txt",
            "aaa",
            "aaa/a.txt",
            "aaa/z.txt",
            "z.txt",
            "zzz",
            "zzz/b.txt",
        ],
    );
}

/// Glob derives Eq/Show, clones cleanly, and excluded_bytes runs with zero heap allocations
#[test]
fn glob_derives_eq_show_clones_cleanly_and_excluded_bytes_runs_with_zero_heap_allocations() {
    let g1 = Glob::parse("*.tmp");
    let g2 = g1.clone();
    let g3 = Glob::parse("!keep.tmp");
    let g4 = Glob::parse("cache/build/*.o");
    let g5 = Glob::parse("**/node_modules/");
    assert!(g1 == g2 && g1 != g3);
    let shown = format!("{g1:?}");
    assert!(shown.contains("*.tmp"));

    let globs = vec![g1, g3, g4, g5];
    let mut scratch = Vec::with_capacity(128);

    // Warm check + exact zero-heap-allocation verification across leaf, globstar, negation, and anchored multi-segment rules.
    let before_allocs = heap_allocs();
    assert!(excluded_bytes(
        &globs,
        b"src",
        b"foo.tmp",
        EntryKind::File,
        &mut scratch
    ));
    assert!(!excluded_bytes(
        &globs,
        b"src",
        b"keep.tmp",
        EntryKind::File,
        &mut scratch
    ));
    assert!(excluded_bytes(
        &globs,
        b"cache/build",
        b"unit.o",
        EntryKind::File,
        &mut scratch
    ));
    assert!(!excluded_bytes(
        &globs,
        b"src/build",
        b"unit.o",
        EntryKind::File,
        &mut scratch
    ));
    assert!(excluded_bytes(
        &globs,
        b"packages/ui",
        b"node_modules",
        EntryKind::Dir,
        &mut scratch
    ));
    assert!(!excluded_bytes(
        &globs,
        b"packages/ui",
        b"node_modules",
        EntryKind::File,
        &mut scratch
    ));
    let bad_leaf = [b'x', 0xFF, b'.', b't', b'm', b'p'];
    assert!(excluded_bytes(
        &globs,
        b"src",
        &bad_leaf,
        EntryKind::File,
        &mut scratch
    ));
    let after_allocs = heap_allocs();
    assert!(after_allocs == before_allocs);
}

/// compute_fd_plan_for obeys prlimit --nofile=17 and single-buffer DirJob packs full/rel/leaf views
#[test]
fn compute_fd_plan_for_obeys_prlimit_nofile_17_and_single_buffer_dirjob_packs_full_rel_leaf_views()
{
    let tight = compute_fd_plan_for(0, 16, 17);
    assert!(tight.workers == 6 && tight.pin_budget == 0);
    assert!(3 + tight.workers * 2 <= 17);

    let roomy = compute_fd_plan_for(8, 16, 1024);
    assert!(roomy.workers == 8 && roomy.pin_budget == 5);

    let r = DirJob::root(b"/usr", 42, 4096, false);
    assert!(r.full_len() == 4 && r.leaf_len() == 0 && r.path_cstr[4] == 0);
    let c1 = r.child(1, 0, b"share", 42, 0, true);
    assert!(c1.full_len() == 10 && c1.leaf_off == 5 && c1.rel_off == 5 && c1.leaf_len() == 5);
    assert!(c1.path_cstr[10] == 0);
    let c2 = c1.child(2, 3, b"man", 42, 0, true);
    assert!(c2.full_len() == 14 && c2.leaf_off == 11 && c2.rel_off == 5 && c2.leaf_len() == 3);
    assert!(c2.path_cstr[14] == 0);

    let slash_r = DirJob::root(b"/", 1, 4096, false);
    let sc1 = slash_r.child(1, 0, b"etc", 1, 0, false);
    assert!(sc1.full_len() == 4 && sc1.leaf_off == 1 && sc1.rel_off == 1 && sc1.leaf_len() == 3);
}

/// UTF-8 BOM is stripped only on line 1 across .gitignore, .ignore, .rgignore and raw-byte fallback
#[test]
fn utf_8_bom_is_stripped_only_on_line_1_across_gitignore_ignore_rgignore_and_raw_byte_fallback() {
    // Direct Ignore.add (text path): rule, comment, negation, anchored, BOM-only, and line 2 BOM untouched.
    let mut ig = Ignore::empty();
    ig.add("", "\u{feff}*.log\n\u{feff}*.tmp\n");
    assert!(ig.ignored("a.log", EntryKind::File));
    assert!(!ig.ignored("b.tmp", EntryKind::File));

    let mut ig_comment = Ignore::empty();
    ig_comment.add("", "\u{feff}#comment\n*.tmp\n");
    assert!(!ig_comment.ignored("#comment", EntryKind::File));
    assert!(ig_comment.ignored("x.tmp", EntryKind::File));

    let mut ig_neg = Ignore::empty();
    ig_neg.add("", "*.log\n");
    ig_neg.add("", "\u{feff}!keep.log\n");
    assert!(ig_neg.ignored("drop.log", EntryKind::File));
    assert!(!ig_neg.ignored("keep.log", EntryKind::File));

    let mut ig_anc = Ignore::empty();
    ig_anc.add("", "\u{feff}/top.txt\n");
    assert!(ig_anc.ignored("top.txt", EntryKind::File));
    assert!(!ig_anc.ignored("sub/top.txt", EntryKind::File));

    let mut ig_only = Ignore::empty();
    ig_only.add("", "\u{feff}");
    assert!(ig_only.rules.is_empty());

    // Raw-byte path with BOM on line 1 AND invalid UTF-8 on line 2.
    let mut raw = vec![0xEF, 0xBB, 0xBF];
    raw.extend_from_slice(b"*.log\ncaf");
    raw.push(0xE9);
    raw.extend_from_slice(b".txt\n*.bak\n");
    let mut ig_bytes = Ignore::empty();
    ig_bytes.add_tiered("", BaseKind::UnderRoot, raw.as_slice(), Tier::Gitignore);
    assert!(ig_bytes.ignored("first.log", EntryKind::File));
    assert!(ig_bytes.ignored("third.bak", EntryKind::File));
    assert!(!ig_bytes.ignored("keep.txt", EntryKind::File));

    // Truncated 2-byte pseudo-BOM does not overread.
    let short_bom = vec![0xEF, 0xBB];
    let mut ig_short = Ignore::empty();
    ig_short.add_tiered("", BaseKind::UnderRoot, short_bom, Tier::Gitignore);
    assert!(ig_short.rules.is_empty());

    // End-to-end walk over .gitignore, .ignore, .rgignore with leading UTF-8 BOM.
    let root = fresh("b2_walk_bom");

    fs::make_dir_all(join(&root, ".git"));
    fs::write(
        join(&root, ".gitignore"),
        [0xEF, 0xBB, 0xBF, b'*', b'.', b'l', b'o', b'g', b'\n'],
    );
    fs::write(
        join(&root, ".ignore"),
        [0xEF, 0xBB, 0xBF, b'*', b'.', b'i', b'g', b'n', b'\n'],
    );
    fs::write(
        join(&root, ".rgignore"),
        [0xEF, 0xBB, 0xBF, b'*', b'.', b'r', b'g', b'\n'],
    );
    for f in ["a.log", "b.ign", "c.rg", "keep.txt"] {
        fs::write(join(&root, f), "x");
    }
    assert_same(&files(one_root(&root)), &["keep.txt"]);
}

/// bracket classes containing / never match path separators and match other members per gitignore(5)
#[test]
fn bracket_classes_containing_never_match_path_separators_and_match_other_members_per_gitignore_5()
{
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
    assert!(match_class(b"[/x]", 0, 4, 47, CaseMode::Sensitive, false) == ClassStep::NoMatch);
    assert!(match_class(b"[.-0]", 0, 5, 47, CaseMode::Sensitive, false) == ClassStep::NoMatch);
    assert!(match_class(b"[!x]", 0, 4, 47, CaseMode::Sensitive, false) == ClassStep::NoMatch);

    // Ignore bucketing + split-entry + linear-scan differential parity for '/' inside '[...]'.
    let mut ig = Ignore::empty();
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
    let cands: Vec<&str> = vec![
        "axb",
        "a/b",
        "a[/x]b",
        "a/x]b",
        "sub/axb",
        "sub/ayb",
        "sub/azb",
        "sub/a/b",
        "axb/leaf.txt",
        "a/b/leaf.txt",
        "axb.log",
        "a/b.log",
        "sub/axb.log",
        "x]b",
    ];
    let _ = check_parity(&ig, &cands);
    for path in &cands {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }

    // excluded_bytes parity with Glob.parse("a[/x]b").
    let ex = vec![Glob::parse("a[/x]b")];
    let mut scratch = Vec::with_capacity(32);
    assert!(excluded_bytes(
        &ex,
        b"",
        b"axb",
        EntryKind::File,
        &mut scratch
    ));
    assert!(!excluded_bytes(
        &ex,
        b"a",
        b"b",
        EntryKind::File,
        &mut scratch
    ));
    assert!(!excluded_bytes(
        &ex,
        b"a[",
        b"x]b",
        EntryKind::File,
        &mut scratch
    ));
    assert!(!excluded_bytes(
        &ex,
        b"sub",
        b"axb",
        EntryKind::File,
        &mut scratch
    ));
}

/// trailing unescaped backslash matches nothing and escaped literals work across globs and ignores
#[test]
fn trailing_unescaped_backslash_matches_nothing_and_escaped_literals_work_across_globs_and_ignores()
{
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
    assert!(!glob_at(
        "sub/foo\\",
        0,
        "sub/foo\\",
        0,
        CaseMode::Sensitive
    ));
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
    let mut ig = Ignore::empty();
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
    let cands: Vec<&str> = vec![
        "keep", "keep\\", "\\", "foo\\", "foo\\\\", "d", "d\\", "bar\\", "spc ", "two\\", "two\\ ",
        "three\\ ", "ok\\", "a/b", "ab",
    ];
    let _ = check_parity(&ig, &cands);
    for path in &cands {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }
}

fn walk_ext_brace_zero_alloc(pat: &str, text: &str, fold: bool) -> bool {
    let mode = if fold {
        CaseMode::Insensitive
    } else {
        CaseMode::Sensitive
    };
    without_alloc(|| glob_at(pat, 0, text, 0, mode))
}

/// try_ext_brace_match takes zero-alloc fast path on closed *.{ext} and rejects unclosed *.{ext
#[test]
fn try_ext_brace_match_takes_zero_alloc_fast_path_on_closed_ext_and_rejects_unclosed_ext() {
    // Closed brace lists hit the single-pass fast path with zero heap allocations.
    assert!(
        try_ext_brace_match(b"*.{c,h}", 0, b"foo.c", 0, CaseMode::Sensitive, true) == Some(true)
    );
    assert!(
        try_ext_brace_match(b"*.{c,h}", 0, b"foo.h", 0, CaseMode::Sensitive, true) == Some(true)
    );
    assert!(
        try_ext_brace_match(b"*.{c,h}", 0, b"foo.rs", 0, CaseMode::Sensitive, true) == Some(false)
    );
    assert!(
        try_ext_brace_match(
            b"*.{tar.gz,zip}",
            0,
            b"pkg.tar.gz",
            0,
            CaseMode::Sensitive,
            true
        ) == Some(true)
    );
    assert!(
        try_ext_brace_match(b"*.{c,h}", 0, b"FOO.C", 0, CaseMode::Insensitive, true) == Some(true)
    );
    assert!(
        try_ext_brace_match(b"*.{c,h}", 0, b"dir/foo.c", 0, CaseMode::Sensitive, false)
            == Some(false)
    );
    assert!(walk_ext_brace_zero_alloc("*.{ts,tsx}", "app.tsx", false));
    assert!(!walk_ext_brace_zero_alloc("*.{ts,tsx}", "app.js", false));
    assert!(walk_ext_brace_zero_alloc("*.{ts,tsx}", "APP.TS", true));

    // Unclosed brace lists must return None and match literally, never dropping the trailing byte.
    assert!(try_ext_brace_match(b"*.{c,h", 0, b"foo.c", 0, CaseMode::Sensitive, true).is_none());
    assert!(!glob_at("*.{c,h", 0, "foo.c", 0, CaseMode::Sensitive));
    assert!(!glob_at("*.{c,h", 0, "foo.h", 0, CaseMode::Sensitive));
    assert!(glob_at("*.{c,h", 0, "foo.{c,h", 0, CaseMode::Sensitive));
    assert!(!Glob::parse("*.{c,h").matches("foo.c", EntryKind::File));
    assert!(Glob::parse("*.{c,h").matches("foo.{c,h", EntryKind::File));
}

/// Ignore.verdict_bytes and exclude_verdict_entry handle non-UTF-8 bases, ancestors, and leaves uniformly
#[test]
fn ignore_verdict_and_exclude_verdict_entry_handle_non_utf_8_bases_ancestors_and_leaves_uniformly()
{
    let mut ig = Ignore::empty();
    let mut bad_base = Vec::new();
    bad_base.extend_from_slice(b"dir_");
    bad_base.push(0xff);
    ig.add_tiered(
        bad_base.as_slice(),
        BaseKind::UnderRoot,
        "*.o\nsub/skip.txt\n!keep.o\n",
        Tier::Gitignore,
    );

    let mut anc_pfx = Vec::new();
    anc_pfx.extend_from_slice(b"top_");
    anc_pfx.push(0xfe);
    ig.add_tiered(
        anc_pfx.as_slice(),
        BaseKind::Ancestor,
        "*.anc\n/top_*/sub/anc_hit.txt\n",
        Tier::Gitignore,
    );

    let mut f_ign = bad_base.clone();
    f_ign.extend_from_slice(b"/a.o");
    let mut f_bad_ext = bad_base.clone();
    f_bad_ext.extend_from_slice(b"/bad_");
    f_bad_ext.push(0xfd);
    f_bad_ext.extend_from_slice(b".o");
    let mut f_keep = bad_base.clone();
    f_keep.extend_from_slice(b"/keep.o");
    let mut f_sub = bad_base.clone();
    f_sub.extend_from_slice(b"/sub/skip.txt");
    let mut f_anc_ext = bad_base.clone();
    f_anc_ext.extend_from_slice(b"/x.anc");
    let mut f_anc_path = Vec::new();
    f_anc_path.extend_from_slice(b"sub/anc_hit.txt");
    let mut f_out = Vec::new();
    f_out.extend_from_slice(b"other/a.o");

    assert!(ig.ignored(f_ign.as_slice(), EntryKind::File));
    assert!(ig.ignored(f_bad_ext.as_slice(), EntryKind::File));
    assert!(!ig.ignored(f_keep.as_slice(), EntryKind::File));
    assert!(ig.ignored(f_sub.as_slice(), EntryKind::File));
    assert!(ig.ignored(f_anc_ext.as_slice(), EntryKind::File));
    assert!(ig.ignored(f_anc_path.as_slice(), EntryKind::File));
    assert!(!ig.ignored(f_out.as_slice(), EntryKind::File));

    // Split `(parent_rel, name)` entry evaluation under non-UTF-8 parent_rel matches full verdict_bytes.
    let mut scratch = EntryScratch::new();
    let mut bad_leaf_o = Vec::new();
    bad_leaf_o.extend_from_slice(b"bad_");
    bad_leaf_o.push(0xfd);
    bad_leaf_o.extend_from_slice(b".o");
    assert!(
        ig.verdict_entry(
            bad_base.as_slice(),
            bad_leaf_o.as_slice(),
            EntryKind::File,
            &mut scratch
        ) == Some(true)
    );
    scratch.reset();
    assert!(
        ig.verdict_entry(
            bad_base.as_slice(),
            b"keep.o",
            EntryKind::File,
            &mut scratch
        ) == Some(false)
    );

    // `-E` excludes (including `!G` re-inclusion) apply inside non-UTF-8 subtrees.
    let globs = vec![Glob::parse("*.o"), Glob::parse("!keep.o")];
    scratch.reset();
    assert!(
        exclude_verdict_entry(
            globs.as_slice(),
            bad_base.as_slice(),
            bad_leaf_o.as_slice(),
            EntryKind::File,
            &mut scratch
        ) == Some(true)
    );
    scratch.reset();
    assert!(
        exclude_verdict_entry(
            globs.as_slice(),
            bad_base.as_slice(),
            b"keep.o",
            EntryKind::File,
            &mut scratch
        ) == Some(false)
    );
}

/// ancestor anchored matcher reuses its joined buffer across fold, globstar, and first-segment reject
#[test]
fn ancestor_anchored_matcher_reuses_its_joined_buffer_across_fold_globstar_and_first_segment_reject()
 {
    let mut buf = Vec::new();
    // The joined buffer holds exactly `prefix + "/" + rel` bytes.
    assert!(match_ancestor_anchored_into(
        b"repo/sub/x/y.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"repo/sub/x/y.txt");
    // A non-matching first segment rejects without touching the scratch bytes.
    assert!(!match_ancestor_anchored_into(
        b"other/sub/x/y.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"repo/sub/x/y.txt");
    // Matching and non-matching `**` rules reuse the same buffer across calls.
    assert!(match_ancestor_anchored_into(
        b"repo/sub/**/y.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"repo/sub/x/y.txt");
    assert!(!match_ancestor_anchored_into(
        b"repo/sub/**/z.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"repo/sub/x/y.txt");
    // A leading `**` skips the first-segment check and matches the joined path.
    assert!(match_ancestor_anchored_into(
        b"**/x/y.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"repo/sub/x/y.txt");
    assert!(!match_ancestor_anchored_into(
        b"**/x/z.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive,
        &mut buf
    ));
    // Single-segment patterns are not anchored ancestor matches.
    assert!(!match_ancestor_anchored_into(
        b"repo",
        b"repo",
        b"x",
        CaseMode::Sensitive,
        &mut buf
    ));
    // Fold folds literals on both sides while keeping the joined bytes exact.
    assert!(!match_ancestor_anchored_into(
        b"src/a/**/b.txt",
        b"SRC",
        b"a/deep/B.TXT",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"repo/sub/x/y.txt");
    assert!(match_ancestor_anchored_into(
        b"src/a/**/b.txt",
        b"SRC",
        b"a/deep/B.TXT",
        CaseMode::Insensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"SRC/a/deep/B.TXT");
    assert!(!match_ancestor_anchored_into(
        b"src/x",
        b"SRC",
        b"x",
        CaseMode::Sensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"SRC/a/deep/B.TXT");
    assert!(match_ancestor_anchored_into(
        b"src/x",
        b"SRC",
        b"x",
        CaseMode::Insensitive,
        &mut buf
    ));
    assert!(buf.as_slice() == b"SRC/x");
    // The allocating wrapper matches the same paths byte for byte.
    assert!(match_ancestor_anchored(
        b"repo/sub/**/y.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive
    ));
    assert!(!match_ancestor_anchored(
        b"other/**/y.txt",
        b"repo/sub",
        b"x/y.txt",
        CaseMode::Sensitive
    ));
    assert!(match_ancestor_anchored(
        b"src/a/**/b.txt",
        b"SRC",
        b"a/deep/B.TXT",
        CaseMode::Insensitive
    ));
}

/// ancestor anchored ignore entry verdicts reuse scratch across calls with fold and globstar
#[test]
fn ancestor_anchored_ignore_entry_verdicts_reuse_scratch_across_calls_with_fold_and_globstar() {
    let mut ig = Ignore::empty();
    ig.set_fold(CaseMode::Insensitive);
    ig.add_tiered(
        "REPO/Sub",
        BaseKind::Ancestor,
        "REPO/Sub/**/Drop*\n**/Sub/**/Anc*\n[Oo]ther/**/Gone*\n",
        Tier::Gitignore,
    );
    let mut es = EntryScratch::new();
    // Warm both reusable buffers across fold, globstar, zero-segment `**`, and first-segment rejects,
    // using the longest paths measured below so the first call's growth is not counted.
    assert!(ig.verdict_entry(b"deep/nested", b"drop.txt", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(ig.verdict_entry(b"", b"drop.txt", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(ig.verdict_entry(b"x/y/z", b"anc.log", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(
        ig.verdict_entry(b"deep", b"gone.txt", EntryKind::File, &mut es)
            .is_none()
    );
    es.reset();
    assert!(
        ig.verdict_entry(b"deep", b"keep.txt", EntryKind::File, &mut es)
            .is_none()
    );
    es.reset();

    let before_allocs = heap_allocs();
    assert!(ig.verdict_entry(b"deep/nested", b"drop.txt", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(ig.verdict_entry(b"", b"drop.txt", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(ig.verdict_entry(b"x/y/z", b"anc.log", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(
        ig.verdict_entry(b"deep", b"gone.txt", EntryKind::File, &mut es)
            .is_none()
    );
    es.reset();
    assert!(
        ig.verdict_entry(b"deep", b"keep.txt", EntryKind::File, &mut es)
            .is_none()
    );
    let after_allocs = heap_allocs();
    assert!(after_allocs == before_allocs);

    // Without fold the same ancestor patterns only match exact case.
    let mut plain = Ignore::empty();
    plain.add_tiered(
        "repo",
        BaseKind::Ancestor,
        "repo/**/drop*\n",
        Tier::Gitignore,
    );
    es.reset();
    assert!(plain.verdict_entry(b"sub", b"drop.txt", EntryKind::File, &mut es) == Some(true));
    es.reset();
    assert!(
        plain
            .verdict_entry(b"sub", b"DROP.txt", EntryKind::File, &mut es)
            .is_none()
    );
    es.reset();
    assert!(plain.verdict_entry(b"sub", b"drop.txt", EntryKind::Dir, &mut es) == Some(true));
}

/// compiled brace globs match anchored multi-segment paths through full and entry checks
#[test]
fn compiled_brace_globs_match_anchored_multi_segment_paths_through_full_and_entry_checks() {
    let globs = vec![Glob::parse("{src,inc}/**/*.{c,h}")];
    assert!(excluded(&globs, "src/a/x.c", EntryKind::File));
    assert!(excluded(&globs, "inc/b/y.h", EntryKind::File));
    assert!(!excluded(&globs, "lib/a/x.c", EntryKind::File));
    let mut es = EntryScratch::new();
    assert!(
        exclude_verdict_entry(globs.as_slice(), b"src/a", b"x.c", EntryKind::File, &mut es)
            == Some(true)
    );
    es.reset();
    assert!(
        exclude_verdict_entry(globs.as_slice(), b"inc/b", b"y.h", EntryKind::File, &mut es)
            == Some(true)
    );
    es.reset();
    assert!(
        exclude_verdict_entry(globs.as_slice(), b"lib/a", b"x.c", EntryKind::File, &mut es)
            .is_none()
    );
    let folded = vec![Glob::parse_case_insensitive("{SRC,INC}/**/*.{C,H}")];
    assert!(excluded(&folded, "src/a/x.c", EntryKind::File));
    assert!(excluded(&folded, "Inc/B/Y.H", EntryKind::Dir));
    assert!(!excluded(&folded, "lib/a/x.c", EntryKind::File));
    // Field-wise literals (how external packages construct `Glob`) still fall back to expanding.
    let literal = Glob {
        pattern: b"{src,inc}/**/*.{c,h}".to_vec(),
        negated: false,
        dir_only: false,
        anchored: true,
        case_insensitive: false,
        ..Glob::default()
    };
    assert!(literal.matches("src/a/x.c", EntryKind::File));
    assert!(!literal.matches("lib/a/x.c", EntryKind::File));
    assert!(globs[0] == literal);
    // Mutating `pattern` in place invalidates the variant cache instead of serving stale variants.
    let mut mut_g = Glob::parse("{a,b}/x.c");
    mut_g.pattern = b"{c,d}/x.c".to_vec();
    assert!(mut_g.matches("c/x.c", EntryKind::File) && !mut_g.matches("a/x.c", EntryKind::File));
    // Variants are expanded at parse time: repeated full and entry matches allocate nothing.
    es.reset();
    let before_allocs = heap_allocs();
    assert!(excluded(&globs, "src/a/x.c", EntryKind::File));
    assert!(excluded(&globs, "inc/b/y.h", EntryKind::File));
    assert!(!excluded(&globs, "lib/a/x.c", EntryKind::File));
    assert!(
        exclude_verdict_entry(globs.as_slice(), b"src/a", b"x.c", EntryKind::File, &mut es)
            == Some(true)
    );
    es.reset();
    assert!(
        exclude_verdict_entry(globs.as_slice(), b"inc/b", b"y.h", EntryKind::File, &mut es)
            == Some(true)
    );
    es.reset();
    assert!(
        exclude_verdict_entry(globs.as_slice(), b"lib/a", b"x.c", EntryKind::File, &mut es)
            .is_none()
    );
    let after_allocs = heap_allocs();
    assert!(after_allocs == before_allocs);
}

/// rewinding a child keeps a parent's trailing non-UTF-8 raw rule
#[test]
fn rewinding_a_child_keeps_a_parents_trailing_non_utf_8_raw_rule() {
    let mut ig = Ignore::empty();
    let mut rules = Vec::new();
    rules.extend_from_slice(b"*.o\n");
    rules.extend_from_slice(b"caf");
    rules.push(0xe9);
    rules.extend_from_slice(b".txt\n");
    ig.add_tiered("", BaseKind::UnderRoot, rules.as_slice(), Tier::Gitignore);
    let mut cafe = Vec::new();
    cafe.extend_from_slice(b"caf");
    cafe.push(0xe9);
    cafe.extend_from_slice(b".txt");
    assert!(ig.verdict(cafe.as_slice(), EntryKind::File) == Some(true));
    let parent_mark = ig.mark();
    // A child directory's own ignore file appends one UTF-8 rule; when its subtree ends, the
    // rewind must drop only that rule, never the parent's trailing raw rule (which shares the
    // parent's rule index).
    ig.add_tiered("child", BaseKind::UnderRoot, "!keep.txt\n", Tier::Gitignore);
    assert!(ig.verdict(b"child/keep.txt", EntryKind::File) == Some(false));
    ig.rewind(parent_mark);
    assert!(ig.verdict(b"child/keep.txt", EntryKind::File).is_none());
    assert!(ig.verdict(cafe.as_slice(), EntryKind::File) == Some(true));
    assert!(ig.ignored("a.o", EntryKind::File));
}

/// RawWalk path helpers preserve non-UTF-8 bytes through normalization, ancestor discovery, lossy diagnostics, and sorting
#[test]
fn rawwalk_path_helpers_preserve_non_utf_8_bytes_through_normalization_ancestor_discovery_lossy_diagnostics_and_sorting()
 {
    let mut raw = Vec::new();
    raw.extend_from_slice(b"/tmp/repo/a/../dir_");
    raw.push(0xff);
    raw.extend_from_slice(b"/./sub/");
    let norm = normalize_raw_path(&raw);
    let mut want_norm = Vec::new();
    want_norm.extend_from_slice(b"/tmp/repo/dir_");
    want_norm.push(0xff);
    want_norm.extend_from_slice(b"/sub");
    assert!(bytes_eq(norm.as_slice(), want_norm.as_slice()));

    let ancs = collect_ancestors_bytes(&norm);
    assert!(ancs.len() == 3);
    let mut want_a0 = Vec::new();
    want_a0.extend_from_slice(b"/tmp/repo/dir_");
    want_a0.push(0xff);
    assert!(bytes_eq(ancs[0].dir.as_slice(), want_a0.as_slice()));
    assert!(ancs[0].prefix.as_slice() == b"sub");
    assert!(ancs[1].dir.as_slice() == b"/tmp/repo");
    let mut want_p1 = Vec::new();
    want_p1.extend_from_slice(b"dir_");
    want_p1.push(0xff);
    want_p1.extend_from_slice(b"/sub");
    assert!(bytes_eq(ancs[1].prefix.as_slice(), want_p1.as_slice()));
    assert!(ancs[2].dir.as_slice() == b"/tmp");

    assert!(lossy_path_bytes(&want_p1) == "dir_\u{fffd}/sub");
    assert!(bytes_eq(leaf_of_bytes(&want_a0), &want_p1.as_slice()[0..5]));

    // RawOptions defaults use GitIgnorePolicy.RepoOnly and preserve all raw roots.
    let ro = RawOptions::new([want_a0.clone()]);
    assert!(ro.gitignore == GitIgnorePolicy::RepoOnly && ro.sorted && ro.max_depth.is_none());
    assert!(ro.roots.len() == 1 && bytes_eq(ro.roots[0].as_slice(), want_a0.as_slice()));
}

/// hostile symlink loops in tree, .git, and explicit root terminate cleanly without looping
#[test]
fn hostile_symlink_loops_in_tree_git_and_explicit_root_terminate_cleanly_without_looping() {
    let top = fresh("symlink-loops");
    let repo = join(&top, "repo");
    let loop_root = join(&top, "loop_root");
    fs::make_dir_all(join(&repo, "sub"));
    fs::write(join(&repo, "real.txt"), "ok");
    fs::write(join(&repo, "sub/leaf.txt"), "x");
    // A cycle through the parent, one through itself, a mutual one, one at .git and one at a root.
    fs::symlink(&repo, join(&repo, "sub/back"));
    fs::symlink(join(&repo, "self"), join(&repo, "self"));
    fs::symlink(join(&repo, "b"), join(&repo, "a"));
    fs::symlink(join(&repo, "a"), join(&repo, "b"));
    fs::symlink(join(&repo, ".git"), join(&repo, ".git"));
    fs::symlink(&loop_root, &loop_root);

    let mut w = RawWalk::new(RawOptions::new([repo, loop_root.clone()]));
    let entries: Vec<RawEntry> = w.by_ref().take(32).collect();
    assert!(entries.len() < 32);
    let symlinks = entries.iter().filter(|e| e.kind == FileKind::Symlink);
    assert_eq!(symlinks.count(), 4);
    let seen: Vec<Vec<u8>> = entries.into_iter().map(|e| e.rel).collect();
    for rel in [
        "real.txt",
        "sub",
        "sub/leaf.txt",
        "sub/back",
        "self",
        "a",
        "b",
    ] {
        assert!(has(&seen, rel), "{rel}");
    }
    assert_eq!(bad(&w), Some(loop_root));
}

/// hostile NUL roots, malformed gitignore, brace DoS, and directory-as-gitignore
#[test]
fn hostile_nul_roots_malformed_gitignore_brace_dos_and_directory_as_gitignore() {
    // 1. Malformed .gitignore rules: a NUL, a lone ! or slash, an odd number of trailing
    // backslashes, unclosed classes and braces, and brace bombs.
    let mut ig = Ignore::empty();
    let evil_ig = concat!(
        "!\n/\n!/\n///\n   \n# comment\n",
        "bad\\\n",
        "[unclosed\n[^unclosed\n[z-a]\n",
        "{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}\n",
        "{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{{a}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}\n",
        "nul\0line\n",
        "*.tmp\r\n!keep.tmp\n",
    );
    ig.add_tiered("", BaseKind::UnderRoot, evil_ig, Tier::Gitignore);
    assert!(ig.ignored("x.tmp", EntryKind::File));
    assert!(!ig.ignored("keep.tmp", EntryKind::File));
    assert!(!ig.ignored("normal.rs", EntryKind::File));
    assert!(ig.ignored("[unclosed", EntryKind::File));
    assert!(!ig.ignored("m", EntryKind::File)); // inverted [z-a] matches nothing

    // 2. A NUL in a root fails cleanly, and a directory named `.gitignore` is walked quietly.
    let hroot = fresh("hroot");
    fs::make_dir_all(join(&hroot, ".gitignore"));
    fs::write(join(&hroot, "good.txt"), "1");
    let mut opts = RawOptions::new([b"/bad\0root", &hroot[..]]);
    opts.gitignore = GitIgnorePolicy::Always;
    let mut w = RawWalk::new(opts);
    assert_same(&rels_of_files(&mut w), &["good.txt"]);
    assert_eq!(w.all_errors(), ["/bad\0root"]);

    // 3. The same for a root that is the only one, and messages with incomplete UTF-8.
    let mut w_sys = RawWalk::new(one_root("/tmp/walk-bad\0root"));
    assert!(w_sys.next().is_none());
    assert_eq!(bad(&w_sys), Some(b"/tmp/walk-bad\0root".to_vec()));
    assert_eq!(lossy_path_bytes(b"plain/utf8"), "plain/utf8");
    // A truncated three-byte sequence and a stray continuation byte.
    assert_eq!(
        lossy_path_bytes(b"a\xe2\x82\x80b"),
        String::from_utf8_lossy(b"a\xe2\x82\x80b")
    );
}

/// case-insensitive Glob, raw non-UTF-8 ignore lines, RootIgnore.custom, and RawListConfig.follow
#[test]
fn case_insensitive_glob_raw_non_utf_8_ignore_lines_rootignore_custom_and_rawlistconfig_follow() {
    // 1. Glob.parse_case_insensitive matches mixed-case paths and honors negation/dir_only/anchored.
    let g_ext = Glob::parse_case_insensitive("*.TXT");
    assert!(g_ext.case_insensitive);
    assert!(g_ext.matches("README.txt", EntryKind::File));
    assert!(g_ext.matches("sub/NOTES.Txt", EntryKind::File));
    assert!(!g_ext.matches("sub/notes.md", EntryKind::File));

    let g_anch = Glob::parse_case_insensitive("/Src/**/*.Blood");
    assert!(g_anch.matches("src/a/Main.BLOOD", EntryKind::File));
    assert!(!g_anch.matches("other/src/a/Main.blood", EntryKind::File));

    let g_neg = Glob::parse_case_insensitive("!*.TMP");
    assert!(g_neg.negated && g_neg.case_insensitive);
    assert!(g_neg.matches("foo.tmp", EntryKind::File));

    // 2. Byte-tolerant non-UTF-8 / Latin-1 ignore lines match raw filenames without failing UTF-8 rules.
    let mut ig = Ignore::empty();
    let mut latin1_ig = Vec::new();
    latin1_ig.extend_from_slice(b"caf");
    latin1_ig.push(0xe9);
    latin1_ig.extend_from_slice(b".txt\n");
    latin1_ig.extend_from_slice(b"*.skip\n");
    latin1_ig.extend_from_slice(b"!keep");
    latin1_ig.push(0xe9);
    latin1_ig.extend_from_slice(b".skip\n");
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        latin1_ig.as_slice(),
        Tier::Gitignore,
    );
    assert!(ig.has_any_rules());
    assert!(ig.ignored("drop.skip", EntryKind::File));
    let mut cafe_name = Vec::new();
    cafe_name.extend_from_slice(b"caf");
    cafe_name.push(0xe9);
    cafe_name.extend_from_slice(b".txt");
    assert!(ig.verdict(cafe_name.as_slice(), EntryKind::File) == Some(true));
    let mut keep_name = Vec::new();
    keep_name.extend_from_slice(b"keep");
    keep_name.push(0xe9);
    keep_name.extend_from_slice(b".skip");
    assert!(ig.verdict(keep_name.as_slice(), EntryKind::File) == Some(false));
    assert!(ig.verdict(b"normal.txt", EntryKind::File).is_none());

    // 3. RootIgnore.custom applies custom ignore rules even when root/dir ignore are empty.
    let mut rig = RootIgnore::empty();
    rig.add_custom_ignore_bytes(b"", b"*.custom\n!keep.custom\n");
    assert!(rig.custom.has_any_rules());
    let dig = DirIgnore::root(false);
    let mut sc = EntryScratch::new();
    assert!(rig.is_ignored_entry(&dig, b"", b"a.custom", EntryKind::File, &mut sc));
    sc.reset();
    assert!(!rig.is_ignored_entry(&dig, b"", b"keep.custom", EntryKind::File, &mut sc));
    sc.reset();
    assert!(!rig.is_ignored_entry(&dig, b"", b"other.txt", EntryKind::File, &mut sc));

    // 4. Case-insensitive excludes work end-to-end inside Walk.
    let ci = fresh("ci");
    fs::make_dir_all(join(&ci, "sub"));
    fs::write(join(&ci, "TOP.TXT"), [49]);
    fs::write(join(&ci, "sub/mid.txt"), [49]);
    fs::write(join(&ci, "sub/other.dat"), [49]);
    let mut wo = one_root(&ci);
    wo.excludes = vec![Glob::parse_case_insensitive("*.DAT")];
    let found = files(wo);
    assert_same(&found, &["TOP.TXT", "sub/mid.txt"]);
}

/// brace-expanded dir_only and anchored rules resolve trailing and leading slashes per variant
#[test]
fn brace_expanded_dir_only_and_anchored_rules_resolve_trailing_and_leading_slashes_per_variant() {
    // 1. Flat brace `{foo/,bar}` in Ignore: dir `foo` matches at any depth, file `foo` does not, `bar` matches both.
    let mut ig = Ignore::empty();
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
    let flat_cands: Vec<&str> = vec![
        "foo",
        "sub/foo",
        "bar",
        "sub/bar",
        "target",
        "sub/target",
        "dist",
        "sub/dist",
        "other",
    ];
    let _ = check_parity(&ig, &flat_cands);
    for path in &flat_cands {
        assert!(split_parity_ok(&ig, path, false));
        assert!(split_parity_ok(&ig, path, true));
    }

    // 2. Leading slash per variant `{/foo/,bar}` vs outer leading slash `/{foo/,bar}`, negation, nested braces, degenerate `{/,bar}`.
    let mut ig_anc = Ignore::empty();
    ig_anc.add(
        "",
        "{/rootdir/,anyfile}\n/{out_dir/,out_file}\n{a/{b/,c},d/}\n{/,ok}\n{bad\\/,good}\n",
    );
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
    let anc_cands: Vec<&str> = vec![
        "rootdir",
        "sub/rootdir",
        "anyfile",
        "sub/anyfile",
        "out_dir",
        "sub/out_dir",
        "out_file",
        "sub/out_file",
        "a/b",
        "x/a/b",
        "a/c",
        "x/a/c",
        "d",
        "sub/d",
        "ok",
        "good",
        "bad\\",
    ];
    let _ = check_parity(&ig_anc, &anc_cands);
    for path in &anc_cands {
        assert!(split_parity_ok(&ig_anc, path, false));
        assert!(split_parity_ok(&ig_anc, path, true));
    }

    // 3. Negated `!{foo/,bar}` re-includes dir `foo` (not file `foo`) and file `bar`.
    let mut ig_neg = Ignore::empty();
    ig_neg.add("", "*\n!{foo/,bar}\n");
    assert!(!ig_neg.ignored("foo", EntryKind::Dir));
    assert!(ig_neg.ignored("foo", EntryKind::File));
    assert!(!ig_neg.ignored("bar", EntryKind::File));
    assert!(ig_neg.ignored("other", EntryKind::File));

    // 4. Glob.parse / matches / excluded / allowed / exclude_verdict_entry / allowed_entry (`-g` / `--iglob`).
    let g = Glob::parse("{foo/,bar}");
    assert!(g.matches("foo", EntryKind::Dir));
    assert!(g.matches("sub/foo", EntryKind::Dir));
    assert!(!g.matches("foo", EntryKind::File));
    assert!(!g.matches("sub/foo", EntryKind::File));
    assert!(g.matches("bar", EntryKind::File));
    assert!(g.matches("sub/bar", EntryKind::File));
    assert!(g.matches("bar", EntryKind::Dir));

    let g_lead = Glob::parse("{/foo/,bar}");
    assert!(g_lead.matches("foo", EntryKind::Dir));
    assert!(!g_lead.matches("foo", EntryKind::File));
    assert!(!g_lead.matches("sub/foo", EntryKind::Dir));
    assert!(g_lead.matches("sub/bar", EntryKind::File));

    let g_outer = Glob::parse("/{foo/,bar}");
    assert!(g_outer.matches("foo", EntryKind::Dir));
    assert!(!g_outer.matches("foo", EntryKind::File));
    assert!(!g_outer.matches("sub/foo", EntryKind::Dir));
    assert!(g_outer.matches("bar", EntryKind::File));
    assert!(!g_outer.matches("sub/bar", EntryKind::File));

    let g_ci = Glob::parse_case_insensitive("{Foo/,Bar}");
    assert!(g_ci.matches("sub/FOO", EntryKind::Dir));
    assert!(!g_ci.matches("sub/FOO", EntryKind::File));
    assert!(g_ci.matches("sub/BAR", EntryKind::File));

    let g_gs = Glob::parse("**/{foo/,bar}");
    assert!(g_gs.matches("foo", EntryKind::Dir));
    assert!(g_gs.matches("sub/foo", EntryKind::Dir));
    assert!(!g_gs.matches("foo", EntryKind::File));
    assert!(g_gs.matches("sub/bar", EntryKind::File));

    let ex_list = vec![Glob::parse("{foo/,bar}")];
    let mut sc = EntryScratch::new();
    assert!(excluded(&ex_list, "foo", EntryKind::Dir));
    assert!(!excluded(&ex_list, "foo", EntryKind::File));
    assert!(excluded(&ex_list, "sub/foo", EntryKind::Dir));
    assert!(!excluded(&ex_list, "sub/foo", EntryKind::File));
    assert!(excluded(&ex_list, "bar", EntryKind::File));
    assert!(excluded(&ex_list, "sub/bar", EntryKind::File));
    assert!(
        exclude_verdict_entry(ex_list.as_slice(), b"", b"foo", EntryKind::Dir, &mut sc)
            == Some(true)
    );
    sc.reset();
    assert!(
        exclude_verdict_entry(ex_list.as_slice(), b"", b"foo", EntryKind::File, &mut sc).is_none()
    );
    sc.reset();
    assert!(
        exclude_verdict_entry(ex_list.as_slice(), b"sub", b"foo", EntryKind::Dir, &mut sc)
            == Some(true)
    );
    sc.reset();
    assert!(
        exclude_verdict_entry(ex_list.as_slice(), b"sub", b"foo", EntryKind::File, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(
        exclude_verdict_entry(ex_list.as_slice(), b"sub", b"bar", EntryKind::File, &mut sc)
            == Some(true)
    );

    let allow_list = vec![Glob::parse("!{foo/,bar}")];
    assert!(!allowed(&allow_list, "foo", EntryKind::Dir));
    assert!(allowed(&allow_list, "foo", EntryKind::File));
    assert!(!allowed(&allow_list, "bar", EntryKind::File));
    sc.reset();
    assert!(!allowed_entry(
        allow_list.as_slice(),
        b"sub",
        b"foo",
        EntryKind::Dir,
        &mut sc
    ));
    sc.reset();
    assert!(allowed_entry(
        allow_list.as_slice(),
        b"sub",
        b"foo",
        EntryKind::File,
        &mut sc
    ));
    sc.reset();
    assert!(!allowed_entry(
        allow_list.as_slice(),
        b"sub",
        b"bar",
        EntryKind::File,
        &mut sc
    ));

    // 5. End-to-end Walk over `.gitignore`, `.ignore`, and `-g` excludes with `{dir/,file}`.
    let root = fresh("brace_dir_only");

    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "foo"));
    fs::make_dir_all(join(&root, "sub"));
    fs::make_dir_all(join(&root, "target"));
    fs::make_dir_all(join(&root, "skipd"));
    fs::write(join(&root, ".gitignore"), "{foo/,bar}\n");
    fs::write(join(&root, ".ignore"), "{target/,dist/}\n");
    fs::write(join(&root, "foo/inside.txt"), "x");
    fs::write(join(&root, "sub/foo"), "x");
    fs::write(join(&root, "bar"), "x");
    fs::write(join(&root, "sub/bar"), "x");
    fs::write(join(&root, "target/bin.o"), "x");
    fs::write(join(&root, "sub/target"), "x");
    fs::write(join(&root, "skipd/drop.txt"), "x");
    fs::write(join(&root, "sub/skipd"), "x");
    fs::write(join(&root, "skipf"), "x");
    fs::write(join(&root, "keep.txt"), "x");
    let mut wo = one_root(&root);
    wo.excludes = vec![Glob::parse("{skipd/,skipf}")];
    assert_same(
        &files(wo),
        &["keep.txt", "sub/foo", "sub/skipd", "sub/target"],
    );
}

/// expand_tilde expands bare ~ and ~/ to home and rejects empty home or ~user
#[test]
fn expand_tilde_expands_bare_and_to_home_and_rejects_empty_home_or_user() {
    assert!(expand_tilde(b"~", b"/home/alice") == Some(b"/home/alice".to_vec()));
    assert!(expand_tilde(b"~/", b"/home/alice") == Some(b"/home/alice".to_vec()));
    assert!(
        expand_tilde(b"~/.gitignore", b"/home/alice") == Some(b"/home/alice/.gitignore".to_vec())
    );
    assert!(expand_tilde(b"~", b"").is_none());
    assert!(expand_tilde(b"~/", b"").is_none());
    assert!(expand_tilde(b"~/.gitignore", b"").is_none());
    assert!(expand_tilde(b"~bob/.gitignore", b"/home/alice").is_none());
    assert!(expand_tilde(b"/abs/ignore", b"") == Some(b"/abs/ignore".to_vec()));
    assert!(expand_tilde(b"", b"/home/alice").is_none());
    assert!(
        parse_gitconfig_excludes(b"[core]\n\texcludesFile = ~\n", b"/home/alice")
            == Some(b"/home/alice".to_vec())
    );
}

/// ignore negations re-include hidden dot-entries exactly like ripgrep (hidden filter vs whitelist)
#[test]
fn ignore_negations_re_include_hidden_dot_entries_exactly_like_ripgrep_hidden_filter_vs_whitelist()
{
    let root = fresh("hidden_neg");

    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, ".hdir"));
    fs::write(join(&root, "visible.txt"), "x");
    fs::write(join(&root, ".env"), "x");
    fs::write(join(&root, ".env.example"), "x");
    fs::write(join(&root, ".other_hidden"), "x");
    fs::write(join(&root, ".hdir/inside.txt"), "x");

    // `*.env` ignores `.env` while `!.env.example` beats the hidden filter for exactly that
    // name; `.other_hidden` and the un-whitelisted hidden directory stay out.
    fs::write(join(&root, ".gitignore"), "*.env\n!.env.example\n");
    assert_same(&files(one_root(&root)), &[".env.example", "visible.txt"]);

    // A bare `!` rule whitelists `!.gitignore` itself and `!.hdir/` reaches the directory's
    // children; a rule naming a child (`!.hdir/inside.txt`) cannot bypass the hidden parent.
    fs::write(join(&root, ".gitignore"), "!.gitignore\n!.hdir/\n");
    assert_same(
        &files(one_root(&root)),
        &[".gitignore", ".hdir/inside.txt", "visible.txt"],
    );
    fs::write(join(&root, ".gitignore"), "!.hdir/inside.txt\n");
    assert_same(&files(one_root(&root)), &["visible.txt"]);

    // `.git` stays out of the walk unless it is explicitly whitelisted (or `--hidden` is set).
    fs::write(join(&root, ".git/KEYFILE"), "x");
    fs::write(join(&root, ".gitignore"), "# key\n");
    assert_same(&files(one_root(&root)), &["visible.txt"]);
    fs::write(join(&root, ".gitignore"), "!.git/\n");
    assert_same(&files(one_root(&root)), &[".git/KEYFILE", "visible.txt"]);

    // `--no-ignore` removes the whitelist source, so the hidden filter wins again.
    fs::write(join(&root, ".gitignore"), "*.env\n!.env.example\n");
    let mut ni = one_root(&root);
    ni.no_ignore = true;
    assert_same(&files(ni), &["visible.txt"]);

    // `--hidden` shows dotfiles but ignore rules stay in force.
    let mut hid = one_root(&root);
    hid.hidden = true;
    assert_same(
        &files(hid),
        &[
            ".env.example",
            ".gitignore",
            ".hdir/inside.txt",
            ".other_hidden",
            "visible.txt",
        ],
    );

    // `.ignore` and `.rgignore` negations whitelist hidden files outside a repository too.
    let plain = fresh("hidden_neg_ignore");

    fs::write(join(&plain, "visible.txt"), "x");
    fs::write(join(&plain, ".env.example"), "x");
    fs::write(join(&plain, ".ignore"), "!.env.example\n");
    assert_same(&files(one_root(&plain)), &[".env.example", "visible.txt"]);
    fs::write(join(&plain, ".ignore"), "");
    fs::write(join(&plain, ".rgignore"), "!.env.example\n");
    assert_same(&files(one_root(&plain)), &[".env.example", "visible.txt"]);
}

/// A14-P1-4: .git whitelisted by both Options.excludes and .gitignore !.git/ stays monotonically included
#[test]
fn a14_p1_4_git_whitelisted_by_both_options_excludes_and_gitignore_git_stays_monotonically_included()
 {
    let root = fresh("a14_p1_4_git_mono");

    fs::make_dir_all(join(&root, ".git/refs"));
    fs::write(join(&root, ".git/HEAD"), "ref: refs/heads/main\n");
    fs::write(join(&root, ".git/refs/main"), "deadbeef\n");
    fs::write(join(&root, "src.txt"), "ok\n");

    // Baseline (`enter_git == false`): `.gitignore` has `!.git/`, so `.git` is entered.
    fs::write(join(&root, ".gitignore"), "!.git/\n");
    let o1 = one_root(&root);
    assert_same(&files(o1), &[".git/HEAD", ".git/refs/main", "src.txt"]);

    // Adding `Glob.parse("!.git/")` / `Glob.parse("!.git/**")` to `Options.excludes` must be monotonic
    // and never skip `core_entry_verdict` or drop `.git` when `enter_git == false`.
    let mut o2 = one_root(&root);
    o2.excludes = vec![Glob::parse("!.git/"), Glob::parse("!.git/**")];
    assert_same(&files(o2), &[".git/HEAD", ".git/refs/main", "src.txt"]);
}

/// MAX_WORKERS=32 scales FdPlan across 18..32 cores and StealShared tickets
#[test]
fn max_workers_32_scales_fdplan_across_18_32_cores_and_stealshared_tickets() {
    assert_eq!(MAX_WORKERS, 32);
    let plan = |workers, pin_budget| FdPlan {
        workers,
        pin_budget,
    };
    assert_eq!(compute_fd_plan_for(0, 18, 1024), plan(18, 4));
    assert_eq!(compute_fd_plan_for(0, 32, 1024), plan(32, 4));
    assert_eq!(compute_fd_plan_for(64, 64, 4096), plan(MAX_WORKERS, 4));

    let seeds = vec![root_job("/a"), root_job("/b")];
    let sh = StealShared::new(seeds, 2, steal(18, None));
    assert_eq!(sh.alloc_tickets(5), 2);
    assert_eq!(sh.alloc_tickets(3), 7);
    let (ftk, rem) = sh.finish();
    assert!(ftk == 10 && rem.len() == 2);
}

/// Windows backslash separators, drive prefixes, UNC, verbatim paths, POSIX literal safety, and USERPROFILE
#[test]
fn windows_backslash_separators_drive_prefixes_unc_verbatim_paths_posix_literal_safety_and_userprofile()
 {
    // `\` and `C:` are ordinary bytes on POSIX.
    assert_eq!(leaf_of_bytes(b"a\\b"), b"a\\b");
    assert_eq!(leaf_of_bytes(b"/dir/a\\b"), b"a\\b");
    assert_eq!(leaf_of_bytes(b"C:foo"), b"C:foo");
    assert_eq!(normalize_raw_path(b"/tmp/a\\b/./c"), b"/tmp/a\\b/c");
    assert_eq!(join_path_bytes(b"/dir", b"C:foo"), b"/dir/C:foo");
    assert_eq!(expand_tilde(b"~\\.gitignore", b"/home/alice"), None);

    // The home directory falls back from HOME to USERPROFILE, and HOME wins when both are set.
    let vars = |pairs: &'static [(&str, &str)]| {
        resolve_global_ignore_vars(move |name| {
            let pair = pairs.iter().find(|pair| pair.0 == name)?;
            Some(pair.1.as_bytes().to_vec())
        })
    };
    assert_eq!(
        vars(&[("USERPROFILE", "C:/Users/Alice")]).as_deref(),
        Some(&b"C:/Users/Alice/.config/git/ignore"[..])
    );
    assert_eq!(
        vars(&[("HOME", "/home/alice"), ("USERPROFILE", "C:/Users/Alice")]).as_deref(),
        Some(&b"/home/alice/.config/git/ignore"[..])
    );
}

/// DirJob.child_in and excluded_bytes_in handle Windows separators, drive roots, UNC roots, and POSIX literal backslashes
#[test]
fn dirjob_child_in_and_excluded_bytes_in_handle_windows_separators_drive_roots_unc_roots_and_posix_literal_backslashes()
 {
    assert_eq!(
        join_path_cstr(&new_cstr(b"/tmp/dir"), b"sub"),
        b"/tmp/dir/sub\0"
    );
    assert_eq!(
        join_path_cstr(&new_cstr(b"/tmp/dir/"), b"sub"),
        b"/tmp/dir/sub\0"
    );
    let c_posix = root_job(b"/usr").child(1, 0, b"bin", 1, 0, false);
    assert_eq!(c_posix.full_path(), b"/usr/bin");

    // A backslash in the parent stays a literal byte.
    let globs = [
        Glob::parse("sub/nested/*.tmp"),
        Glob::parse("sub/{a,b}/*.log"),
    ];
    let mut scratch = Vec::new();
    let file = EntryKind::File;
    assert!(!excluded_bytes(
        &globs,
        b"sub\\nested",
        b"x.tmp",
        file,
        &mut scratch
    ));
    assert!(excluded_bytes(
        &globs,
        b"sub/nested",
        b"x.tmp",
        file,
        &mut scratch
    ));
}

/// nested .gitignore and MK_PATH_PREFIX rules match backslash parent_rel under Windows while keeping POSIX literal
#[test]
fn nested_gitignore_and_mk_path_prefix_rules_match_backslash_parent_rel_under_windows_while_keeping_posix_literal()
 {
    use crate::ignore::eval::base_sub_parent;
    use CaseMode::{Insensitive, Sensitive};
    assert_eq!(base_sub_parent(b"src", b"src\\nested", Sensitive), None);
    assert_eq!(base_sub_parent(b"src", b"src/nested", Sensitive), Some(4));
    assert_eq!(base_sub_parent(b"Sub", b"sub/nested", Insensitive), Some(4));
    assert_eq!(base_sub_parent(b"Sub", b"sub/nested", Sensitive), None);

    let mut ig = Ignore::empty();
    ig.add("", "build/out/**\n");
    ig.add("src", "*.rs\n!keep.rs\nnested/deep/**\nsub/*.log\n");
    ig.add("src\\mod", "*.tmp\n");
    // A literal backslash in the parent does not separate directories.
    let mut es = EntryScratch::new();
    let mut verdict = |ig: &Ignore, parent: &[u8], name: &[u8]| {
        es.reset();
        ig.verdict_entry(parent, name, EntryKind::File, &mut es)
    };
    assert_eq!(verdict(&ig, b"src\\nested", b"deep.rs"), None);
    assert_eq!(verdict(&ig, b"src\\nested\\deep", b"file.txt"), None);
    assert_eq!(verdict(&ig, b"build\\out", b"a.bin"), None);
    assert_eq!(verdict(&ig, b"src/nested", b"deep.rs"), Some(true));
    assert_eq!(verdict(&ig, b"src/nested/deep", b"file.txt"), Some(true));

    // PathContains (**/seg/**), the degenerate **///**, an ancestor base, and the folded matchers.
    let mut igm = Ignore::empty();
    igm.add(
        "",
        "**/cache/**\n**/a/b/**\n**///**\n!**/cache/keep\n*~\npre*suf\n*q*\n",
    );
    igm.add("sub", "**/deep/**\n");
    assert_eq!(igm.verdict("cache", EntryKind::Dir), None);
    let file = |ig: &Ignore, rel: &str| ig.verdict(rel, EntryKind::File);
    assert_eq!(file(&igm, "cache/f"), Some(true));
    assert_eq!(file(&igm, "p/cache/keep"), Some(false));
    assert_eq!(file(&igm, "p/xcache/f"), None);
    assert_eq!(file(&igm, "a//b"), None);
    assert_eq!(file(&igm, "a///b"), Some(true));
    assert_eq!(file(&igm, "sub/deep/f"), Some(true));
    assert_eq!(file(&igm, "other/deep/f"), None);
    assert_eq!(file(&igm, "foo~"), Some(true));
    assert_eq!(file(&igm, "pre_1_suf"), Some(true));
    assert_eq!(file(&igm, "aqb"), Some(true));
    assert_eq!(verdict(&igm, b"p\\a\\b", b"c"), None);
    let mut ig_anc = Ignore::empty();
    ig_anc.add_tiered(
        "anc/cache",
        BaseKind::Ancestor,
        "**/cache/**\n",
        Tier::Gitignore,
    );
    assert_eq!(file(&ig_anc, "leaf.txt"), Some(true));
    let mut igc = Ignore::empty();
    igc.set_fold(Insensitive);
    igc.add(
        "",
        "Foo*\n*Bar\nPre*Suf\n*Mid*\nBuild/Out/**\n**/Cache/**\nExact/Path.RS\n",
    );
    for rel in [
        "fOo_1",
        "xBAR",
        "PRE_SUF",
        "xMiDy",
        "BUILD/OUT/a",
        "X/CACHE/Y",
        "EXACT/PATH.RS",
    ] {
        assert_eq!(file(&igc, rel), Some(true), "{rel}");
    }
    assert_eq!(file(&igc, "other/file.txt"), None);
}

/// POSIX bracket classes feed globs, ignore rules and folded --iglob alike
#[test]
fn posix_bracket_classes_feed_globs_ignore_rules_and_folded_iglob_alike() {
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
    assert!(!glob_at(
        "[![:upper:]]*",
        0,
        "abc",
        0,
        CaseMode::Insensitive
    ));

    // Negation in both spellings, mixed with plain members and ranges.
    assert!(glob_at("[![:digit:]]*", 0, "abc", 0, CaseMode::Sensitive));
    assert!(!glob_at("[![:digit:]]*", 0, "1bc", 0, CaseMode::Sensitive));
    assert!(glob_at("[^[:space:]]*", 0, "abc", 0, CaseMode::Sensitive));
    assert!(!glob_at("[^[:space:]]*", 0, " abc", 0, CaseMode::Sensitive));
    assert!(glob_at("[a[:digit:]]*", 0, "a9", 0, CaseMode::Sensitive));
    assert!(glob_at("[a[:digit:]]*", 0, "9a", 0, CaseMode::Sensitive));
    assert!(!glob_at("[a[:digit:]]*", 0, "bb", 0, CaseMode::Sensitive));
    assert!(glob_at(
        "[[:alpha:][:digit:]]*",
        0,
        "7z",
        0,
        CaseMode::Sensitive
    ));

    // `[[:alpha:]]` closes at its second `]`, so a following literal still matches; a bare `[`
    // inside a class stays a literal member. A class never takes a path separator.
    assert!(glob_at("[[:alpha:]]x", 0, "ax", 0, CaseMode::Sensitive));
    assert!(!glob_at("[[:alpha:]]x", 0, "a]", 0, CaseMode::Sensitive));
    assert!(glob_at("[x[a]", 0, "[", 0, CaseMode::Sensitive));
    assert!(!glob_at("[[:punct:]]x", 0, "/x", 0, CaseMode::Sensitive));
    assert!(glob_at(
        "src/[[:upper:]]*",
        0,
        "src/Main.blood",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at(
        "src/[[:upper:]]*",
        0,
        "src/main.blood",
        0,
        CaseMode::Sensitive
    ));

    // The same matcher backs `.gitignore` rules and `-g`/`--iglob` globs.
    let mut ig = Ignore::empty();
    ig.add("", "[[:upper:]]*\n!Keep.txt\n");
    assert!(ig.ignored("ABC.txt", EntryKind::File));
    assert!(ig.ignored("B.txt", EntryKind::File));
    assert!(!ig.ignored("abc.txt", EntryKind::File));
    assert!(!ig.ignored("1.txt", EntryKind::File));
    assert!(!ig.ignored("Keep.txt", EntryKind::File));
    let mut ig2 = Ignore::empty();
    ig2.add("", "[![:digit:]]*\n");
    assert!(ig2.ignored("abc.txt", EntryKind::File));
    assert!(!ig2.ignored("1.txt", EntryKind::File));
    let g = vec![Glob::parse("[[:alpha:]]*")];
    assert!(allowed(&g, "abc.txt", EntryKind::File));
    assert!(!allowed(&g, "1.txt", EntryKind::File));
    let g_fold = vec![Glob::parse_case_insensitive("[[:upper:]]*")];
    assert!(allowed(&g_fold, "abc.txt", EntryKind::File));
    assert!(allowed(&g_fold, "ABC.txt", EntryKind::File));
    assert!(!allowed(&g_fold, "1.txt", EntryKind::File));
}

/// a directory named .ignore, .gitignore or .rgignore is walked quietly as plain directories
#[test]
fn a_directory_named_ignore_gitignore_or_rgignore_is_walked_quietly_as_plain_directories() {
    let root = fresh("ignoredirs");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, ".ignore"));
    fs::make_dir_all(join(&root, ".gitignore"));
    fs::make_dir_all(join(&root, ".rgignore"));
    fs::write(join(&root, ".ignore/kept.txt"), "x");
    fs::write(join(&root, "ok.txt"), "x");
    let mut opts = one_root(&root);
    opts.hidden = true;
    let mut w = RawWalk::new(opts);
    let got = rels_of_files(&mut w);
    // The three directories are walked (so their contents appear), never opened as rules.
    assert!(has(&got, ".ignore/kept.txt"));
    assert!(has(&got, "ok.txt"));
    assert!(bad(&w).is_none() && errors(&w).is_empty());
}

/// granular ignore options drop exactly one source each: dot files, global, .git/info/exclude
#[test]
fn granular_ignore_options_drop_exactly_one_source_each_dot_files_global_git_info_exclude() {
    let root = fresh("granular_ignore");

    fs::make_dir_all(join(&root, ".git/info"));
    fs::write(join(&root, ".gitignore"), "git.txt\n");
    fs::write(join(&root, ".git/info/exclude"), "excluded.txt\n");
    fs::write(join(&root, ".ignore"), "dotignore.txt\n");
    fs::write(join(&root, ".rgignore"), "rgignore.txt\n");
    // The global ignore file lives outside the root (as a real global ignore does).
    let global = [&root[..], b"-global"].concat();
    fs::write(&global, "global.txt\n");
    for n in [
        "git.txt",
        "excluded.txt",
        "dotignore.txt",
        "rgignore.txt",
        "global.txt",
        "keep.txt",
    ] {
        fs::write(join(&root, n), "x");
    }

    let mut base = one_root(&root);
    base.global_ignore = Some(global.clone());
    assert_same(&files(base.clone()), &["keep.txt"]);

    let mut no_dot = base.clone();
    no_dot.ignore.no_ignore_dot = true;
    assert_same(
        &files(no_dot.clone()),
        &["dotignore.txt", "keep.txt", "rgignore.txt"],
    );

    let mut no_excl = base.clone();
    no_excl.ignore.no_ignore_exclude = true;
    assert_same(&files(no_excl), &["excluded.txt", "keep.txt"]);

    let mut no_global = base.clone();
    no_global.ignore.no_ignore_global = true;
    assert_same(&files(no_global), &["global.txt", "keep.txt"]);

    // --no-ignore-dot keeps .gitignore in force: git.txt never returns.
    let mut no_dot_all = no_dot.clone();
    no_dot_all.ignore.no_ignore_exclude = true;
    no_dot_all.ignore.no_ignore_global = true;
    assert_same(
        &files(no_dot_all),
        &[
            "dotignore.txt",
            "excluded.txt",
            "global.txt",
            "keep.txt",
            "rgignore.txt",
        ],
    );

    // --require-git restores the default after --no-require-git: `Always` applies a
    // .gitignore outside a repository, and `RepoOnly` (passed again) stops applying it.
    let loose = fresh("granular_require_git");

    fs::write(join(&loose, ".gitignore"), "loose.txt\n");
    fs::write(join(&loose, "loose.txt"), "x");
    fs::write(join(&loose, "keep.txt"), "x");
    let mut no_git = one_root(&loose);
    no_git.gitignore = GitIgnorePolicy::Always;
    assert_same(&files(no_git), &["keep.txt"]);
    let require_git = one_root(&loose);
    assert_same(&files(require_git), &["keep.txt", "loose.txt"]);
}

/// ignore_file_case_insensitive folds every ignore rule while the default stays case-sensitive
#[test]
fn ignore_file_case_insensitive_folds_every_ignore_rule_while_the_default_stays_case_sensitive() {
    let root = fresh("fold_ignore");

    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, ".gitignore"), "*.TXT\nSub/*.LOG\n");
    for n in [
        "lower.txt",
        "upper.TXT",
        "keep.md",
        "sub/a.log",
        "sub/B.LOG",
    ] {
        fs::write(join(&root, n), "x");
    }

    // Case-sensitive: `*.TXT` hides exactly `upper.TXT`; the anchored `Sub/*.LOG` matches no
    // directory named `sub`.
    assert_same(
        &files(one_root(&root)),
        &["keep.md", "lower.txt", "sub/B.LOG", "sub/a.log"],
    );

    let mut folded = one_root(&root);
    folded.ignore.ignore_file_case_insensitive = true;
    assert_same(&files(folded), &["keep.md"]);
}

/// ignore_file_case_insensitive never rewrites entry paths: case survives a folded rule scan
#[test]
fn ignore_file_case_insensitive_never_rewrites_entry_paths_case_survives_a_folded_rule_scan() {
    let root = fresh("fold_rel_case");

    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "Sub"));
    // A multi-segment rule forces the walk to materialize the joined relative path; it does
    // not match, so the emitted path must still be the caller's exact bytes.
    fs::write(join(&root, ".gitignore"), "other/foo.txt\n");
    fs::write(join(&root, "Sub/Keep.MD"), "x");
    fs::write(join(&root, "Sub/other.txt"), "x");

    let mut folded = one_root(&root);
    folded.ignore.ignore_file_case_insensitive = true;
    // `files` records `Entry.rel`, so the exact-case list is the scratch-leak pin: a folded
    // scratch would emit "sub/keep.md" here.
    assert_same(&files(folded), &["Sub/Keep.MD", "Sub/other.txt"]);
}

/// ignore_file_case_insensitive keeps bracket classes intact: [[:upper:]] and [A-_] match either case
#[test]
fn ignore_file_case_insensitive_keeps_bracket_classes_intact_upper_and_a_match_either_case() {
    let mut upper = Ignore::empty();
    upper.set_fold(CaseMode::Insensitive);
    upper.add("", "[[:upper:]]*\n");
    assert!(upper.ignored("ABC.txt", EntryKind::File));
    assert!(upper.ignored("abc.txt", EntryKind::File));
    assert!(!upper.ignored("1.txt", EntryKind::File));

    // A cross-case range written as `A-_` stays a range over A.._ (not the inverted `a-_`),
    // and fold lets it take lowercase letters too, exactly like rg's case-insensitive globset.
    let mut range = Ignore::empty();
    range.set_fold(CaseMode::Insensitive);
    range.add("", "[A-_]*\n");
    assert!(range.ignored("ABC.txt", EntryKind::File));
    assert!(range.ignored("abc.txt", EntryKind::File));
    assert!(range.ignored("_note.md", EntryKind::File));
    assert!(!range.ignored("1.txt", EntryKind::File));

    // Without fold both keep their case-sensitive reading.
    let mut plain = Ignore::empty();
    plain.add("", "[[:upper:]]*\n[A-_]*\n");
    assert!(plain.ignored("ABC.txt", EntryKind::File));
    assert!(!plain.ignored("abc.txt", EntryKind::File));
}

/// ignore_file_case_insensitive: **/ leaf prefixes and folded bases match the linear oracle
#[test]
fn ignore_file_case_insensitive_leaf_prefixes_and_folded_bases_match_the_linear_oracle() {
    // 1. A leaf rule written with a leading `**/` must strip that prefix before the folded
    //    single-segment matcher runs, exactly like `verdict_linear`'s `glob_at_plain`.
    let star_paths: Vec<&str> = vec![
        "foo.txt",
        "FOO.txt",
        "x/y/Foo.md",
        "deep/a/b/FOO",
        "bar.txt",
        "abc",
        "ABC",
        "sub/Abc",
        "1.txt",
        "a.log",
        "A.LOG",
        "d/b/zzLog",
        "a.txt",
        "x.tar.gz",
        "X.TAR.GZ",
        "d/e/y.Tar.Gz",
        "plain.gz",
    ];
    // Each pattern on its own, so a negative control cannot be swallowed by another rule.
    let mut p_foo = Ignore::empty();
    p_foo.set_fold(CaseMode::Insensitive);
    p_foo.add("", "**/FOO*\n");
    assert!(
        p_foo.ignored("foo.txt", EntryKind::File) && p_foo.ignored("x/y/Foo.md", EntryKind::File)
    );
    assert!(p_foo.ignored("deep/a/b/FOO", EntryKind::File));
    assert!(!p_foo.ignored("bar.txt", EntryKind::File));

    let mut p_upper = Ignore::empty();
    p_upper.set_fold(CaseMode::Insensitive);
    p_upper.add("", "**/[[:upper:]]*\n");
    assert!(
        p_upper.ignored("abc.txt", EntryKind::File) && p_upper.ignored("sub/ABC", EntryKind::File)
    );
    assert!(!p_upper.ignored("1.txt", EntryKind::File));

    let mut p_log = Ignore::empty();
    p_log.set_fold(CaseMode::Insensitive);
    p_log.add("", "**/*LOG\n");
    assert!(p_log.ignored("a.log", EntryKind::File) && p_log.ignored("d/b/zzLog", EntryKind::File));
    assert!(!p_log.ignored("a.txt", EntryKind::File));

    let mut p_tar = Ignore::empty();
    p_tar.set_fold(CaseMode::Insensitive);
    p_tar.add("", "**/*.tar.gz\n");
    assert!(
        p_tar.ignored("x.tar.gz", EntryKind::File)
            && p_tar.ignored("d/e/y.Tar.Gz", EntryKind::File)
    );
    assert!(!p_tar.ignored("plain.gz", EntryKind::File));

    // And all four together: differential parity over the combined stack and its buckets.
    let mut star = Ignore::empty();
    star.set_fold(CaseMode::Insensitive);
    star.add("", "**/FOO*\n**/[[:upper:]]*\n**/*LOG\n**/*.tar.gz\n");
    let _ = check_parity(&star, star_paths.as_slice());
    assert!(
        star.ignored("x/y/Foo.md", EntryKind::File)
            && star.ignored("a.log", EntryKind::File)
            && star.ignored("x.tar.gz", EntryKind::File)
    );
    assert!(!star.ignored("1.txt", EntryKind::File));

    // 2. A folded base matches a differently-cased walked directory, both on the full-path
    //    verdict and through the split `(parent_rel, name)` entry scan the walk uses.
    let mut base_ig = Ignore::empty();
    base_ig.set_fold(CaseMode::Insensitive);
    base_ig.add("Sub", "*.txt\n");
    let base_paths: Vec<&str> = vec![
        "sub/a.txt",
        "Sub/A.TXT",
        "sub/deep/b.txt",
        "sub/a.md",
        "other/c.txt",
    ];
    let _ = check_parity(&base_ig, base_paths.as_slice());
    assert!(base_ig.ignored("sub/a.txt", EntryKind::File));
    assert!(base_ig.ignored("Sub/A.TXT", EntryKind::File));
    assert!(!base_ig.ignored("sub/a.md", EntryKind::File));
    assert!(!base_ig.ignored("other/c.txt", EntryKind::File));
    let mut es = EntryScratch::new();
    assert!(base_ig.verdict_entry(b"sub", b"a.txt", EntryKind::File, &mut es) == Some(true));
    assert!(base_ig.verdict_entry(b"sub/deep", b"b.txt", EntryKind::File, &mut es) == Some(true));
    assert!(
        base_ig
            .verdict_entry(b"sub", b"a.md", EntryKind::File, &mut es)
            .is_none()
    );

    // Default stays case-sensitive on both axes.
    let mut plain = Ignore::empty();
    plain.add("Sub", "*.txt\n");
    plain.add("", "**/FOO*\n");
    let plain_paths: Vec<&str> = vec!["sub/a.txt", "Sub/a.txt", "foo.txt", "FOO.txt"];
    let _ = check_parity(&plain, plain_paths.as_slice());
    assert!(!plain.ignored("sub/a.txt", EntryKind::File));
    assert!(plain.ignored("Sub/a.txt", EntryKind::File));
    assert!(!plain.ignored("foo.txt", EntryKind::File));
    assert!(plain.ignored("FOO.txt", EntryKind::File));
}

/// ignore_file_case_insensitive folds .git/info/exclude and the global gitignore through Walk
#[test]
fn ignore_file_case_insensitive_folds_git_info_exclude_and_the_global_gitignore_through_walk() {
    let root = fresh("fold_exclude");

    let global = fresh("fold_global_ignore");

    fs::make_dir_all(join(&root, ".git/info"));
    fs::write(join(&root, ".git/info/exclude"), "BUILD.LOG\n");
    fs::write(join(&global, "ignore"), "GLOBAL.TMP\n");
    fs::write(join(&root, "build.log"), "x");
    fs::write(join(&root, "global.tmp"), "x");
    fs::write(join(&root, "keep.txt"), "x");

    let mut plain = one_root(&root);
    plain.global_ignore = Some(join(&global, "ignore"));
    assert_same(&files(plain), &["build.log", "global.tmp", "keep.txt"]);

    // `Walk`'s root stack and the shared global stack are both folded before any rule lands.
    let mut folded = one_root(&root);
    folded.global_ignore = Some(join(&global, "ignore"));
    folded.ignore.ignore_file_case_insensitive = true;
    assert_same(&files(folded), &["keep.txt"]);
}

/// an explicit non-regular root operand is yielded, matching rg --files /dev/null
#[test]
fn an_explicit_non_regular_root_operand_is_yielded_matching_rg_files_dev_null() {
    // Walk yields the operand once, relative path empty, and never as a directory.
    let mut w = RawWalk::new(one_root("/dev/null"));
    let mut seen = 0;
    for e in w.by_ref() {
        seen += 1;
        assert!(!(e.kind == FileKind::Dir) && e.rel.is_empty() && e.name == b"null");
    }
    assert!(seen == 1);
}

/// Darwin's bulk listing names every entry from the kernel record and keeps S_IFMT whole
#[test]
fn darwins_bulk_listing_names_every_entry_from_the_kernel_record_and_keeps_s_ifmt_whole() {
    let root = fresh("bulk-meta");
    fs::write(join(&root, "a.bin"), "12345");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/inner.txt"), "x");

    let dir = open_dir(&root);
    let cfg = RawListConfig {
        sort_entries: true,
        want_meta: true,
        ..Default::default()
    };
    let (mut dent, mut names, mut items) = (Vec::new(), Vec::new(), Vec::new());
    list_dir_raw(&dir, cfg, |_| true, &mut dent, &mut names, &mut items).unwrap();
    let got: Vec<(&[u8], FileKind)> = items.iter().map(|it| (it.name(&names), it.kind)).collect();
    assert_eq!(
        got,
        [(&b"a.bin"[..], FileKind::File), (b"sub", FileKind::Dir)]
    );
    if cfg!(target_os = "macos") {
        // The record itself holds the size, time and mode.
        let (file, sub) = (items[0].meta, items[1].meta);
        assert!(file.present && file.size == 5 && file.mtime_ns != 0);
        assert_eq!(file.mode & 0xf000, 0x8000);
        assert!(sub.present);
        assert_eq!(sub.mode & 0xf000, 0x4000);
    }
}

/// walk.DigBank reuses a freed slot, and a zero-ref publish parks nothing
#[test]
fn walk_digbank_reuses_a_freed_slot_and_a_zero_ref_publish_parks_nothing() {
    let mut bank = DigBank::new();
    let a = bank.publish(DirIgnore::root(false), 1);
    assert_eq!(bank.live_slots(), 1);
    let got = bank.take(a);
    assert!(bank.live_slots() == 0 && !got.has_rules());
    let b = bank.publish(DirIgnore::root(false), 1);
    // The slot is used again with another generation, so `a` cannot read the rules of `b`.
    assert!(b != a && !bank.snapshot(a).has_rules());
    bank.release(b);
    assert_eq!(bank.live_slots(), 0);
    let shared = bank.publish(DirIgnore::root(true), 2);
    assert!(bank.take(shared).in_repo && bank.live_slots() == 1);
    assert!(bank.take(shared).in_repo && bank.live_slots() == 0);
    assert!(!bank.take(shared).in_repo);

    // Without a holder the rules are dropped, and the id is 0.
    let mx = Mutex::new(DigBank::new());
    assert_eq!(publish_dig(&mx, DirIgnore::root(false), 0), 0);
    assert_eq!(mx.into_inner().unwrap().live_slots(), 0);
}

/// Unicode: lower_ascii_str folds only ASCII and a folded stack indexes UTF-8 rule keys
#[test]
fn unicode_lower_ascii_str_folds_only_ascii_and_a_folded_stack_indexes_utf_8_rule_keys() {
    // `to_ascii_lowercase` stands in for Blood's `lower_ascii_str`.
    let lower = |s: &str| s.to_ascii_lowercase();
    assert_eq!(lower("CAFÉ/Ünïcode/A-Bc.TXT"), "cafÉ/Ünïcode/a-bc.txt");
    assert_eq!(lower("日本語/🔥/café"), "日本語/🔥/café");
    assert_eq!(lower("MiXeD"), "mixed");
    assert_eq!(lower(""), "");

    // A folded stack folds the key of a rule and of a lookup, also around multi-byte characters.
    let mut ig = Ignore::empty();
    ig.set_fold(CaseMode::Insensitive);
    let rules = "日本語/café.TXT\n!keep🔥.TXT\n";
    ig.add_tiered("", BaseKind::UnderRoot, rules, Tier::Gitignore);
    assert!(ig.has_any_rules());
    assert_eq!(ig.verdict("日本語/café.txt", EntryKind::File), Some(true));
    assert_eq!(ig.verdict("keep🔥.txt", EntryKind::File), Some(false));
    assert_eq!(ig.verdict("plain.txt", EntryKind::File), None);
}

/// ignore files skip FIFOs, /dev/zero symlinks, and oversized files without hanging or OOM while still following valid symlinks
#[test]
fn ignore_files_skip_fifos_dev_zero_symlinks_and_oversized_files_without_hanging_or_oom_while_still_following_valid_symlinks()
 {
    let root = fresh("walk-ignore-hostile");
    let walk = |dir: &[u8]| {
        let mut opts = one_root(dir);
        opts.gitignore = GitIgnorePolicy::Always;
        files(opts)
    };

    // 1. A pipe with the name of an ignore file does not make the walk wait.
    let fifo_dir = join(&root, "fifo_case");
    fs::make_dir_all(&fifo_dir);
    fs::write(join(&fifo_dir, "keep.c"), "int a;\n");
    for name in [".gitignore", ".ignore", ".rgignore", ".fdignore"] {
        with_cstr(&join(&fifo_dir, name), |path| {
            // SAFETY: `path` is a C string that outlives the call.
            assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
            Ok(())
        })
        .unwrap();
    }
    assert_same(&walk(&fifo_dir), &["keep.c"]);
    assert_eq!(
        read_ignore_path_bytes(&join(&fifo_dir, ".gitignore")),
        Ok(None)
    );

    // 2. A link to /dev/zero does not use up the memory.
    let zero_dir = join(&root, "zero_case");
    fs::make_dir_all(&zero_dir);
    fs::write(join(&zero_dir, "keep.c"), "int b;\n");
    fs::symlink("/dev/zero", join(&zero_dir, ".gitignore"));
    assert_same(&walk(&zero_dir), &["keep.c"]);
    assert_eq!(
        read_ignore_path_bytes(&join(&zero_dir, ".gitignore")),
        Ok(None)
    );

    // 3. A sparse file over MAX_IGNORE_FILE_BYTES is skipped.
    let big_dir = join(&root, "big_case");
    fs::make_dir_all(&big_dir);
    fs::write(join(&big_dir, "keep.c"), "int c;\n");
    let big_ig = join(&big_dir, ".gitignore");
    std::fs::File::create(to_path(&big_ig))
        .unwrap()
        .set_len(MAX_IGNORE_FILE_BYTES as u64 + 4096)
        .unwrap();
    assert_eq!(read_ignore_path_bytes(&big_ig), Ok(None));
    assert_same(&walk(&big_dir), &["keep.c"]);

    // 4. The rules of a regular file behind a link still apply.
    let sym_dir = join(&root, "sym_case");
    fs::make_dir_all(&sym_dir);
    let shared_ig = join(&root, "shared.gitignore");
    fs::write(&shared_ig, "*.log\n");
    fs::write(join(&sym_dir, "keep.c"), "int d;\n");
    fs::write(join(&sym_dir, "drop.log"), "skip\n");
    fs::symlink(&shared_ig, join(&sym_dir, ".gitignore"));
    assert_same(&walk(&sym_dir), &["keep.c"]);
}

/// later UTF-8 rules outrank earlier raw non-UTF-8 rules in the same tier
#[test]
fn later_utf_8_rules_outrank_earlier_raw_non_utf_8_rules_in_the_same_tier() {
    let mut ig = Ignore::empty();
    let mut rules = Vec::new();
    rules.extend_from_slice(b"a");
    rules.push(0xe9);
    rules.extend_from_slice(b".txt\n");
    rules.extend_from_slice(b"caf");
    rules.push(0xe9);
    rules.extend_from_slice(b".txt\n");
    rules.extend_from_slice(b"!*.txt\n");
    ig.add_tiered("", BaseKind::UnderRoot, rules.as_slice(), Tier::Gitignore);

    let mut cafe = Vec::new();
    cafe.extend_from_slice(b"caf");
    cafe.push(0xe9);
    cafe.extend_from_slice(b".txt");
    assert!(ig.verdict(cafe.as_slice(), EntryKind::File) == Some(false));

    let mut sc = EntryScratch::new();
    assert!(ig.verdict_entry(b"", cafe.as_slice(), EntryKind::File, &mut sc) == Some(false));

    // A later raw rule overrides the UTF-8 negation again, a subsequent child UTF-8 rule overrides
    // that raw rule, and rewind restores the prior verdict and sequence state.
    let mark = ig.mark();
    let mut later_raw = Vec::new();
    later_raw.extend_from_slice(b"caf");
    later_raw.push(0xe9);
    later_raw.extend_from_slice(b".txt\n");
    ig.add_tiered(
        "",
        BaseKind::UnderRoot,
        later_raw.as_slice(),
        Tier::Gitignore,
    );
    assert!(ig.verdict(cafe.as_slice(), EntryKind::File) == Some(true));

    ig.add_tiered("sub", BaseKind::UnderRoot, "!*\n", Tier::Gitignore);
    let mut sub_cafe = Vec::new();
    sub_cafe.extend_from_slice(b"sub/caf");
    sub_cafe.push(0xe9);
    sub_cafe.extend_from_slice(b".txt");
    assert!(ig.verdict(sub_cafe.as_slice(), EntryKind::File) == Some(false));
    sc.reset();
    assert!(ig.verdict_entry(b"sub", cafe.as_slice(), EntryKind::File, &mut sc) == Some(false));

    ig.rewind(mark);
    assert!(ig.verdict(cafe.as_slice(), EntryKind::File) == Some(false));
}

/// WalkCfg defaults tool to Rgignore and RawWalk honors RawOptions.tool without sync_tool
#[test]
fn walkcfg_defaults_tool_to_rgignore_and_rawwalk_honors_rawoptions_tool_without_sync_tool() {
    assert_eq!(ToolIgnore::default(), ToolIgnore::Rgignore);
    let root = fresh("walk-tool-cfg");
    fs::write(join(&root, ".gitignore"), "*.log\n");
    for name in ["a.log", ".hidden.log", "keep.txt"] {
        fs::write(join(&root, name), "x");
    }
    let mut opts = one_root(&root);
    assert_eq!(opts.tool, ToolIgnore::Rgignore);
    opts.gitignore = GitIgnorePolicy::Always;
    opts.excludes = vec![Glob::parse("!*.log")];
    assert_same(&files(opts.clone()), &[".hidden.log", "a.log", "keep.txt"]);
    opts.tool = ToolIgnore::FdIgnore;
    assert_same(&files(opts), &["keep.txt"]);
}

/// core_entry_verdict skips empty global ignore and applies raw non-UTF-8 rules
#[test]
fn core_entry_verdict_skips_empty_global_ignore_and_applies_raw_non_utf_8_rules() {
    let mut local_ig = Ignore::empty();
    let mut global_ig = Ignore::empty();
    let mut cafe = Vec::new();
    cafe.extend_from_slice(b"caf");
    cafe.push(0xe9);
    cafe.extend_from_slice(b".tmp");
    let mut sc = EntryScratch::new();

    assert!(!global_ig.has_any_rules());
    assert!(
        core_entry_verdict(
            &local_ig,
            &global_ig,
            true,
            b"",
            cafe.as_slice(),
            EntryKind::File,
            &mut sc
        )
        .is_none()
    );
    sc.reset();

    let mut raw = Vec::new();
    raw.extend_from_slice(b"caf");
    raw.push(0xe9);
    raw.extend_from_slice(b".tmp\n");
    global_ig.add_tiered(b"", BaseKind::UnderRoot, raw.as_slice(), Tier::Global);
    assert!(global_ig.rules.is_empty() && global_ig.has_any_rules());

    assert!(
        core_entry_verdict(
            &local_ig,
            &global_ig,
            false,
            b"",
            cafe.as_slice(),
            EntryKind::File,
            &mut sc
        )
        .is_none()
    );
    sc.reset();
    assert!(
        core_entry_verdict(
            &local_ig,
            &global_ig,
            true,
            b"",
            cafe.as_slice(),
            EntryKind::File,
            &mut sc
        ) == Some(true)
    );
    sc.reset();
    assert!(
        core_entry_verdict(
            &local_ig,
            &global_ig,
            true,
            b"",
            b"other.tmp",
            EntryKind::File,
            &mut sc
        )
        .is_none()
    );

    local_ig.add_tiered("", BaseKind::UnderRoot, "!*.tmp\n", Tier::Gitignore);
    sc.reset();
    assert!(
        core_entry_verdict(
            &local_ig,
            &global_ig,
            true,
            b"",
            cafe.as_slice(),
            EntryKind::File,
            &mut sc
        ) == Some(false)
    );
}

fn raw_byte_name(prefix: &str, b: u8, suffix: &str) -> Vec<u8> {
    [prefix.as_bytes(), &[b], suffix.as_bytes()].concat()
}

fn dig_with_git_rule(pat: &str) -> DirIgnore {
    dig_with_tiered_rule(pat, Tier::Gitignore)
}

/// enter_repo masks raw-only and trailing non-UTF-8 outer git rules across nested repos and rewind
#[test]
fn enter_repo_masks_raw_only_and_trailing_non_utf_8_outer_git_rules_across_nested_repos_and_rewind()
{
    let mut sc = EntryScratch::new();
    let cafe = raw_byte_name("caf", 0xe9, ".tmp");
    let sub_cafe = raw_byte_name("sub/caf", 0xe9, ".tmp");
    let inner_leaf = raw_byte_name("in", 0xe9, ".tmp");
    let sub_inner = raw_byte_name("sub/in", 0xe9, ".tmp");

    // (a) Raw-only outer .gitignore (0 UTF-8 rules, 1 raw rule).
    let mut ig_only = Ignore::empty();
    let outer_raw_only = raw_byte_name("caf", 0xe9, ".tmp\n");
    ig_only.add_tiered(
        b"",
        BaseKind::UnderRoot,
        outer_raw_only.as_slice(),
        Tier::Gitignore,
    );
    assert!(ig_only.rules.is_empty() && ig_only.raw_rules.len() == 1);
    assert!(ig_only.verdict(cafe.as_slice(), EntryKind::File) == Some(true));
    assert!(ig_only.verdict_entry(b"sub", cafe.as_slice(), EntryKind::File, &mut sc) == Some(true));

    let m_only = ig_only.mark();
    let prev_only = ig_only.enter_repo();
    assert!(prev_only == 0 && ig_only.peek_repo() == 1);
    assert!(
        ig_only
            .verdict(sub_cafe.as_slice(), EntryKind::File)
            .is_none()
    );
    sc.reset();
    assert!(
        ig_only
            .verdict_entry(b"sub", cafe.as_slice(), EntryKind::File, &mut sc)
            .is_none()
    );

    let inner_raw = raw_byte_name("in", 0xe9, ".tmp\n");
    ig_only.add_tiered(
        b"sub",
        BaseKind::UnderRoot,
        inner_raw.as_slice(),
        Tier::Gitignore,
    );
    assert!(ig_only.verdict(sub_inner.as_slice(), EntryKind::File) == Some(true));
    sc.reset();
    assert!(
        ig_only.verdict_entry(b"sub", inner_leaf.as_slice(), EntryKind::File, &mut sc)
            == Some(true)
    );
    assert!(
        ig_only
            .verdict(sub_cafe.as_slice(), EntryKind::File)
            .is_none()
    );

    ig_only.rewind(m_only);
    ig_only.restore_repo(prev_only);
    assert!(ig_only.peek_repo() == 0 && ig_only.raw_rules.len() == 1);
    assert!(ig_only.verdict(cafe.as_slice(), EntryKind::File) == Some(true));
    assert!(
        ig_only
            .verdict(sub_inner.as_slice(), EntryKind::File)
            .is_none()
    );

    // (b) UTF-8 rule + trailing raw rule, nested-inside-nested repos, and non-git tiers.
    let mut ig = Ignore::empty();
    let trail = raw_byte_name("trail", 0xe9, ".tmp");
    let mid_trail = raw_byte_name("mid/trail", 0xe9, ".tmp");
    let mid_leaf = raw_byte_name("mid", 0xe9, ".tmp");
    let mid_path = raw_byte_name("mid/mid", 0xe9, ".tmp");
    let deep_mid_path = raw_byte_name("mid/deep/mid", 0xe9, ".tmp");
    let deep_path = raw_byte_name("mid/deep/deep", 0xe9, ".tmp");
    let excl_leaf = raw_byte_name("excl", 0xe9, ".tmp");
    let glob_leaf = raw_byte_name("glob", 0xe9, ".tmp");
    let dot_leaf = raw_byte_name("dot", 0xe9, ".tmp");
    let rg_leaf = raw_byte_name("rg", 0xe9, ".tmp");
    let fd_leaf = raw_byte_name("fd", 0xe9, ".tmp");

    let mut outer_mix = Vec::new();
    outer_mix.extend_from_slice(b"*.outer\ntrail");
    outer_mix.push(0xe9);
    outer_mix.extend_from_slice(b".tmp\n");
    ig.add_tiered(
        b"",
        BaseKind::UnderRoot,
        outer_mix.as_slice(),
        Tier::Gitignore,
    );
    let excl_raw = raw_byte_name("excl", 0xe9, ".tmp\n");
    let glob_raw = raw_byte_name("glob", 0xe9, ".tmp\n");
    let dot_raw = raw_byte_name("dot", 0xe9, ".tmp\n");
    let rg_raw = raw_byte_name("rg", 0xe9, ".tmp\n");
    let fd_raw = raw_byte_name("fd", 0xe9, ".tmp\n");
    ig.add_tiered(b"", BaseKind::UnderRoot, excl_raw.as_slice(), Tier::Exclude);
    ig.add_tiered(b"", BaseKind::UnderRoot, glob_raw.as_slice(), Tier::Global);
    ig.add_tiered(b"", BaseKind::UnderRoot, dot_raw.as_slice(), Tier::Ignore);
    ig.add_tiered(b"", BaseKind::UnderRoot, rg_raw.as_slice(), Tier::Rgignore);
    ig.add_tiered(b"", BaseKind::UnderRoot, fd_raw.as_slice(), Tier::FdIgnore);

    // skip_git masks Gitignore and Exclude raw rules even at git_floor == 0, keeping non-git tiers.
    sc.reset();
    assert!(
        ig.verdict_ranked_entry(b"", trail.as_slice(), EntryKind::File, true, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(
        ig.verdict_ranked_entry(b"", excl_leaf.as_slice(), EntryKind::File, true, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"", dot_leaf.as_slice(), EntryKind::File, true, &mut sc),
        Some((3, true))
    ));
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"", glob_leaf.as_slice(), EntryKind::File, true, &mut sc),
        Some((0, true))
    ));

    let m_outer = ig.mark();
    let prev_mid = ig.enter_repo();
    assert!(prev_mid == 0 && ig.peek_repo() == 7);
    assert!(ig.verdict(b"mid/a.outer", EntryKind::File).is_none());
    assert!(ig.verdict(mid_trail.as_slice(), EntryKind::File).is_none());
    sc.reset();
    assert!(
        ig.verdict_entry(b"mid", excl_leaf.as_slice(), EntryKind::File, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(ig.verdict_entry(b"mid", glob_leaf.as_slice(), EntryKind::File, &mut sc) == Some(true));
    sc.reset();
    assert!(ig.verdict_entry(b"mid", dot_leaf.as_slice(), EntryKind::File, &mut sc) == Some(true));
    sc.reset();
    assert!(ig.verdict_entry(b"mid", rg_leaf.as_slice(), EntryKind::File, &mut sc) == Some(true));
    sc.reset();
    assert!(ig.verdict_entry(b"mid", fd_leaf.as_slice(), EntryKind::File, &mut sc) == Some(true));

    let mut mid_mix = Vec::new();
    mid_mix.extend_from_slice(b"*.mid\nmid");
    mid_mix.push(0xe9);
    mid_mix.extend_from_slice(b".tmp\n");
    ig.add_tiered(
        b"mid",
        BaseKind::UnderRoot,
        mid_mix.as_slice(),
        Tier::Gitignore,
    );
    assert!(ig.verdict(b"mid/a.mid", EntryKind::File) == Some(true));
    assert!(ig.verdict(mid_path.as_slice(), EntryKind::File) == Some(true));

    let m_mid = ig.mark();
    let prev_deep = ig.enter_repo();
    assert!(prev_deep == 7 && ig.peek_repo() == 9);
    assert!(ig.verdict(b"mid/deep/a.mid", EntryKind::File).is_none());
    assert!(
        ig.verdict(deep_mid_path.as_slice(), EntryKind::File)
            .is_none()
    );
    let deep_raw = raw_byte_name("deep", 0xe9, ".tmp\n");
    ig.add_tiered(
        b"mid/deep",
        BaseKind::UnderRoot,
        deep_raw.as_slice(),
        Tier::Gitignore,
    );
    assert!(ig.verdict(deep_path.as_slice(), EntryKind::File) == Some(true));
    sc.reset();
    assert!(
        ig.verdict_entry(b"mid/deep", mid_leaf.as_slice(), EntryKind::File, &mut sc)
            .is_none()
    );

    // Rewind + restore back to mid: mid rules return, outer git rules remain masked.
    ig.rewind(m_mid);
    ig.restore_repo(prev_deep);
    assert!(ig.peek_repo() == 7);
    assert!(ig.verdict(deep_path.as_slice(), EntryKind::File).is_none());
    assert!(ig.verdict(b"mid/a.mid", EntryKind::File) == Some(true));
    assert!(ig.verdict(mid_path.as_slice(), EntryKind::File) == Some(true));
    assert!(ig.verdict(b"mid/a.outer", EntryKind::File).is_none());
    assert!(ig.verdict(mid_trail.as_slice(), EntryKind::File).is_none());

    // Rewind + restore back to outer: both outer UTF-8 and trailing raw rules apply again.
    ig.rewind(m_outer);
    ig.restore_repo(prev_mid);
    assert!(ig.peek_repo() == 0);
    assert!(ig.verdict(b"a.outer", EntryKind::File) == Some(true));
    assert!(ig.verdict(trail.as_slice(), EntryKind::File) == Some(true));
    sc.reset();
    assert!(ig.verdict_entry(b"", excl_leaf.as_slice(), EntryKind::File, &mut sc) == Some(true));

    // Rewinding past an active floor clamps git_floor to the remaining combined count.
    let _ = ig.enter_repo();
    ig.rewind((0, 0));
    assert!(ig.peek_repo() == 0 && ig.rules.is_empty() && ig.raw_rules.is_empty());
    ig.restore_repo(99);
    assert!(ig.peek_repo() == 0);
}

/// extend_dir_ignore_with_tool_options reports change and isolates raw-only outer git rules across rollback
#[test]
fn extend_dir_ignore_with_tool_options_reports_change_and_isolates_raw_only_outer_git_rules_across_rollback()
 {
    let root = fresh("walk-raw-floor-dig");
    let dir_a = join(&root, "a");
    let dir_sub = join(&dir_a, "sub");
    fs::make_dir_all(join(&dir_sub, ".git"));
    fs::write(join(&dir_a, ".gitignore"), b"caf\xe9.tmp\n");
    let (fd_a, fd_sub) = (open_dir(&dir_a), open_dir(&dir_sub));

    let root_ig = RootIgnore::empty();
    let mut dig = DirIgnore::root(true);
    let mut errs = Vec::new();
    let dots_a = DirMeta {
        has_gitignore: true,
        ..DirMeta::default()
    };
    let mut extend = |dig: &mut DirIgnore, fd: &DirFd, dir: &[u8], rel: &[u8], dots: &DirMeta| {
        extend_dir_ignore_with_tool_options(
            dig,
            fd,
            dir,
            rel,
            dots,
            GitIgnorePolicy::RepoOnly,
            ToolIgnore::Rgignore,
            &IgnoreOptions::default(),
            &mut errs,
        )
    };
    let cafe = raw_byte_name("caf", 0xe9, ".tmp");
    let mut sc = EntryScratch::new();
    let mut verdict = |dig: &DirIgnore, parent: &[u8]| {
        sc.reset();
        root_ig.entry_verdict(dig, parent, &cafe, EntryKind::File, &mut sc)
    };
    assert!(extend(&mut dig, &fd_a, &dir_a, b"a", &dots_a));
    assert_eq!(verdict(&dig, b"a"), Some(true));

    // The nested repository has only `.git`. That is still a change, because the floor moves past
    // the outer rule.
    let cp = dig.checkpoint();
    let dots_sub = DirMeta {
        local_git: Some(FileKind::Dir),
        ..DirMeta::default()
    };
    assert!(extend(&mut dig, &fd_sub, &dir_sub, b"a/sub", &dots_sub));
    assert_eq!(verdict(&dig, b"a/sub"), None);

    dig.rollback(&cp);
    assert_eq!(verdict(&dig, b"a"), Some(true));
}

/// StealWorker handles pin budget, detach on donation, broadcast, and finish_failed_dir
#[test]
fn stealworker_handles_pin_budget_detach_on_donation_broadcast_and_finish_failed_dir() {
    let root = fresh("walk-steal-unit");
    let outstanding = |sh: &StealShared| sh.outstanding.load(Ordering::Acquire);

    // 1. With a budget of 1 the first directory with several children is pinned, and the next one
    // is handed on.
    let sh1 = StealShared::new(vec![root_job(&root)], 10, steal(1, None));
    let mut w1 = StealWorker::new(1);
    let mut waited1 = 0;
    assert!(w1.next_job(&sh1, None, || waited1 += 1).is_some());
    assert_eq!(waited1, 1);
    assert_eq!(sh1.alloc_tickets(3), 10);
    let next_a = w1.dispatch_children(&sh1, 2, open_dir(&root), &mut children(10..13));
    assert!(w1.pins.pinned_count() == 1 && outstanding(&sh1) == 3);
    let mut next_a = next_a.unwrap();
    assert!(next_a.parent_dir.is_none() && next_a.job.parent_pin.is_some());
    detach_job_pin(&mut next_a.job, &mut w1.pins);
    assert!(next_a.job.parent_pin.is_none() && w1.pins.pinned_count() == 1);

    // The budget is used up, so the parent stays with the next job.
    let next_b = w1.dispatch_children(&sh1, 2, open_dir(&root), &mut children(20..22));
    let next_b = next_b.unwrap();
    assert_eq!(w1.pins.pinned_count(), 1);
    assert!(next_b.parent_dir.is_some() && next_b.job.parent_pin.is_none());

    // One child takes the place of its parent.
    let before_one = outstanding(&sh1);
    let next_one = w1.dispatch_children(&sh1, 2, open_dir(&root), &mut children(22..23));
    assert_eq!(outstanding(&sh1), before_one);
    assert!(next_one.unwrap().parent_dir.is_some());

    // Closing the worker returns its jobs without their pins.
    let left1 = w1.close(None);
    assert_eq!(left1.len(), 3);
    assert!(left1.iter().all(|job| job.parent_pin.is_none()));
    let (ftk1, rem1) = sh1.finish();
    assert!(ftk1 == 13 && rem1.is_empty());

    // 2. The children of the root are all shared at once, and a donated job loses its pin.
    let sh2 = StealShared::new(vec![root_job(&root)], 1, steal(4, None));
    let mut w2 = StealWorker::new(1);
    assert!(w2.next_job(&sh2, None, || ()).is_some());
    let next_top = w2.dispatch_children(&sh2, 0, open_dir(&root), &mut children(1..4));
    assert!(next_top.is_some() && sh2.queue_state().0 == 2);
    let next_d = w2.dispatch_children(&sh2, 2, open_dir(&root), &mut children(4..7));
    assert_eq!(w2.pins.pinned_count(), 1);
    sh2.idle.fetch_add(1, Ordering::AcqRel);
    let kept = w2.next_job(&sh2, next_d, || ());
    sh2.idle.fetch_sub(1, Ordering::AcqRel);
    // Of two local jobs one is given away: three are queued, one is local and one active.
    let left2 = w2.close(kept);
    let (_, rem2) = sh2.finish();
    assert!(left2.len() == 2 && rem2.len() == 3);
    assert!(rem2.iter().all(|job| job.parent_pin.is_none()));

    // 3. The queue closes when the last directory is done, not before.
    let seeds = vec![root_job(&root), root_job(&root), root_job(&root)];
    let sh3 = StealShared::new(seeds, 1, steal(2, None));
    let mut w3 = StealWorker::new(0);
    assert!(!sh3.finish_dir());
    assert!(!sh3.queue_state().1 && outstanding(&sh3) == 2);
    let act1 = w3.dispatch_children(&sh3, 1, open_dir(&root), &mut Vec::new());
    assert!(act1.is_none() && !sh3.queue_state().1);
    assert!(sh3.finish_dir());
    assert!(sh3.queue_state().1 && outstanding(&sh3) == 0);
}

/// StealWorker deadline drains active and local pinned jobs and closes shared channel
#[test]
fn stealworker_deadline_drains_active_and_local_pinned_jobs_and_closes_shared_channel() {
    let root = fresh("walk-steal-deadline");
    let outstanding = |sh: &StealShared| sh.outstanding.load(Ordering::Acquire);
    // The deadline has passed, so the next call ends the walk.
    let seeds = vec![root_job(&root), root_job(&root)];
    let sh = StealShared::new(seeds, 1, steal(2, Some(Instant::now())));
    let mut w = StealWorker::new(1);

    // One active and two local children, with two seeds in the queue.
    let active = w.dispatch_children(&sh, 2, open_dir(&root), &mut children(1..4));
    assert!(w.pins.pinned_count() == 1 && outstanding(&sh) == 4);

    let mut waited = 0;
    assert!(w.next_job(&sh, active, || waited += 1).is_none());
    assert_eq!(waited, 0);
    assert_eq!(w.pins.pinned_count(), 0);
    assert!(sh.queue_state().1);
    assert_eq!(outstanding(&sh), 1);

    // What is dispatched after that stays with the worker.
    let active_l = w.dispatch_children(&sh, 0, open_dir(&root), &mut children(4..6));
    assert!(active_l.is_some());

    let leftover = w.close(None);
    let (_, queued) = sh.finish();
    assert!(leftover.len() == 4 && queued.len() == 2);
    assert!(leftover.iter().all(|job| job.parent_pin.is_none()));
}

fn run_steal_test_worker(
    root: &[u8],
    sh: &StealShared,
    mask: &AtomicU64,
    visits: &AtomicU64,
    waits: &AtomicU64,
) -> u64 {
    let mut w = StealWorker::new(2);
    let mut cur = None;
    let mut local_n = 0;
    while let Some(ActiveDirJob { mut job, .. }) = w.next_job(sh, cur.take(), || {
        waits.fetch_add(1, Ordering::AcqRel);
    }) {
        detach_job_pin(&mut job, &mut w.pins);
        mask.fetch_or(1 << job.ticket, Ordering::AcqRel);
        visits.fetch_add(1, Ordering::AcqRel);
        local_n += 1;
        let mut kids = Vec::new();
        if job.ticket == 0 {
            let first = sh.alloc_tickets(6);
            kids.extend((0..6).map(|k| job.child(first + k, k, b"sub", 1, 0, false)));
        }
        cur = w.dispatch_children(sh, job.depth, open_dir(root), &mut kids);
    }
    assert!(w.close(cur).is_empty());
    local_n
}

/// StealWorker concurrent two-worker steal visits every ticket once
#[test]
fn stealworker_concurrent_two_worker_steal_visits_every_ticket_once() {
    let root = fresh("walk-steal-par");
    let sh = StealShared::new(vec![root_job(&root)], 1, steal(2, None));
    let (mask, visits, waits) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let run = || run_steal_test_worker(&root, &sh, &mask, &visits, &waits);
    let counts = std::thread::scope(|scope| {
        let other = scope.spawn(run);
        run() + other.join().unwrap()
    });
    let (ftk, rem) = sh.finish();
    assert_eq!(mask.into_inner(), 0x7f);
    assert!(visits.into_inner() == 7 && counts == 7);
    assert!(waits.into_inner() >= 2 && ftk == 7 && rem.is_empty());
}

/// DigBank enforces stale-handle isolation, malformed handles, ref lifecycle, and concurrency
#[test]
fn digbank_enforces_stale_handle_isolation_malformed_handles_ref_lifecycle_and_concurrency() {
    let root_ig = RootIgnore::empty();
    let ignores = |dig: &DirIgnore, name: &str| {
        let mut sc = EntryScratch::new();
        root_ig.entry_verdict(dig, b"", name.as_bytes(), EntryKind::File, &mut sc) == Some(true)
    };
    let mut bank = DigBank::new();

    // Zero, a slot never used, and one out of range do nothing.
    for id in [0, 1 << 32, (1 << 32) | 99] {
        assert!(!bank.snapshot(id).has_rules());
        bank.release(id);
    }
    assert_eq!(bank.live_slots(), 0);

    // A stale id neither sees nor releases what took its slot.
    let id_a = bank.publish(dig_with_git_rule("*.a\n"), 2);
    assert_eq!(bank.live_slots(), 1);
    assert!(ignores(&bank.take(id_a), "x.a"));
    assert_eq!(bank.live_slots(), 1);
    bank.release(id_a);
    bank.release(id_a); // the second release is ignored
    assert_eq!(bank.live_slots(), 0);

    let id_b = bank.publish(dig_with_git_rule("*.b\n"), 1);
    assert!(id_b != id_a && id_b as u32 == id_a as u32);
    assert!(!bank.snapshot(id_a).has_rules());
    bank.release(id_a);
    assert_eq!(bank.live_slots(), 1);
    let snap_b = bank.snapshot(id_b);
    assert!(ignores(&snap_b, "x.b") && !ignores(&snap_b, "x.a"));
    bank.release(id_b);
    assert_eq!(bank.live_slots(), 0);

    // The functions on a shared bank.
    let mx = Mutex::new(DigBank::new());
    let h1 = publish_dig(&mx, dig_with_git_rule("*.one\n"), 2);
    retain_dig(&mx, h1, 2);
    assert!(resolve_dig(&mx, h1).has_rules());
    release_dig(&mx, h1);
    release_dig(&mx, h1);
    let h2 = publish_and_release_dig(&mx, dig_with_git_rule("*.two\n"), 1, h1);
    assert_ne!(h2, h1);
    retain_dig(&mx, h1, 10); // a stale id is ignored
    let drop = dig_with_git_rule("*.drop\n");
    assert_eq!(publish_and_release_dig(&mx, drop, 0, h2), 0);
    assert!(!resolve_dig(&mx, h2).has_rules());

    // Four threads leave no slot in use.
    let shared_id = publish_dig(&mx, dig_with_git_rule("*.shared\n"), 4);
    let run = || {
        let mut hits = usize::from(ignores(&resolve_dig(&mx, shared_id), "a.shared"));
        for _ in 0..32 {
            let p = publish_dig(&mx, dig_with_git_rule("*.tmp\n"), 1);
            retain_dig(&mx, p, 1);
            let p2 = publish_and_release_dig(&mx, dig_with_git_rule("*.tmp2\n"), 1, p);
            let (d1, d2) = (resolve_dig(&mx, p), resolve_dig(&mx, p2));
            hits += usize::from(ignores(&d1, "z.tmp") && ignores(&d2, "z.tmp2"));
        }
        hits
    };
    std::thread::scope(|scope| {
        for worker in [
            scope.spawn(run),
            scope.spawn(run),
            scope.spawn(run),
            scope.spawn(run),
        ] {
            assert_eq!(worker.join().unwrap(), 33);
        }
    });
    assert_eq!(mx.into_inner().unwrap().live_slots(), 0);
}

fn write_always_anc_fixture(root: &[u8]) {
    let parent = join(root, "parent");
    let sub = join(&parent, "sub");
    fs::make_dir_all(&sub);
    fs::write(join(root, ".gitignore"), "*.outer\n*.log\n");
    fs::write(join(&parent, ".gitignore"), "*.tmp\n!keep.log\n");
    for name in ["x.tmp", "keep.log", "drop.outer", "ok.txt"] {
        fs::write(join(&sub, name), "x");
    }
    let repo_dir = join(root, "repo");
    fs::make_dir_all(join(&repo_dir, ".git"));
    fs::make_dir_all(join(&repo_dir, "sub"));
    fs::write(join(&repo_dir, "top.outer"), "x");
    fs::write(join(&repo_dir, "sub/sub.outer"), "x");
}

fn root_ignore_job_tags(jobs: Vec<RootIgnoreJob>) -> Vec<String> {
    jobs.into_iter()
        .map(|job| match job {
            RootIgnoreJob::File {
                path,
                base,
                tier: Tier::Gitignore,
            } => format!("{}|{}", text(&path), text(&base)),
            RootIgnoreJob::File { .. } => "other-file".to_owned(),
            RootIgnoreJob::GitExclude { .. } => "git-exclude".to_owned(),
        })
        .collect()
}

/// walking a subdir under Always loads ancestor gitignores without a git repo
#[test]
fn walking_a_subdir_under_always_loads_ancestor_gitignores_without_a_git_repo() {
    use GitIgnorePolicy::{Always, RepoOnly};
    // The plan alone, without a file system.
    let plan = |dir: &[u8], local, anc, policy, options: &IgnoreOptions| {
        let ancestors = collect_ancestors_bytes(dir);
        let tool = ToolIgnore::Rgignore;
        let (repo, jobs) = plan_root_ignores(dir, &ancestors, local, anc, policy, tool, options);
        (repo, root_ignore_job_tags(jobs))
    };
    let (root_repo, root_jobs) = plan(b"/", None, None, Always, &IgnoreOptions::default());
    assert!(root_repo && root_jobs.is_empty());

    let git_only = IgnoreOptions {
        no_ignore_dot: true,
        no_ignore_exclude: true,
        ..Default::default()
    };
    let sub: &[u8] = b"/outer/parent/sub";
    assert_eq!(collect_ancestors_bytes(sub).len(), 2);
    let no_dot = IgnoreOptions {
        no_ignore_dot: true,
        ..Default::default()
    };
    let (always_repo, always_jobs) = plan(sub, None, None, Always, &no_dot);
    assert!(always_repo);
    assert_eq!(
        always_jobs,
        [
            "/outer/.gitignore|parent/sub",
            "/outer/parent/.gitignore|sub"
        ]
    );
    let (ro_repo, ro_jobs) = plan(sub, None, None, RepoOnly, &git_only);
    assert!(!ro_repo && ro_jobs.is_empty());
    let no_parent = IgnoreOptions {
        no_ignore_parent: true,
        ..Default::default()
    };
    let (np_repo, np_jobs) = plan(sub, None, None, Always, &no_parent);
    assert!(np_repo && np_jobs.is_empty());
    let git = Some((0, FileKind::Dir));
    let (anc_repo, anc_jobs) = plan(sub, None, git, Always, &git_only);
    assert!(anc_repo);
    assert_eq!(anc_jobs, ["/outer/parent/.gitignore|sub"]);
    let dir = Some(FileKind::Dir);
    let (local_repo, local_jobs) = plan(b"/outer/repo", dir, git, Always, &git_only);
    assert!(local_repo && local_jobs.is_empty());

    let root = fresh("walk-always-anc");
    write_always_anc_fixture(&root);
    let walk = |dir: &str, policy, options: IgnoreOptions| {
        let mut opts = one_root(join(&root, dir));
        opts.gitignore = policy;
        opts.ignore = options;
        rels_of_files(&mut RawWalk::new(opts))
    };
    let default = IgnoreOptions::default();
    let all_files = ["drop.outer", "keep.log", "ok.txt", "x.tmp"];
    // Every .gitignore above applies, the outermost first, so the parent's !keep.log wins.
    assert_same(
        &walk("parent/sub", Always, default),
        &["keep.log", "ok.txt"],
    );
    // Without a repository, RepoOnly reads none of them.
    assert_same(&walk("parent/sub", RepoOnly, default), &all_files);
    assert_same(&walk("parent/sub", Always, no_parent), &all_files);
    // A repository at the root or above it still bounds the search.
    assert_same(
        &walk("repo", Always, default),
        &["sub/sub.outer", "top.outer"],
    );
    assert_same(&walk("repo/sub", Always, default), &["sub.outer"]);
}

fn bad_utf8_ignore(rule: &str, bad_byte: u8) -> Vec<u8> {
    [rule.as_bytes(), b"\n", &[bad_byte], b"\n"].concat()
}

fn write_report_utf8_fixture(root: &[u8], include_fdignore: bool) {
    let parent = join(root, "parent");
    let repo = join(&parent, "repo");
    let nested = join(&repo, "nested");
    let sub = join(&repo, "sub");
    fs::make_dir_all(join(&repo, ".git/info"));
    fs::make_dir_all(join(&nested, ".git/info"));
    fs::make_dir_all(&sub);
    fs::write(join(&parent, ".ignore"), bad_utf8_ignore("*.anc", 0xff));
    fs::write(
        join(&repo, ".git/info/exclude"),
        bad_utf8_ignore("*.excl", 0xfe),
    );
    fs::write(join(&repo, ".gitignore"), bad_utf8_ignore("*.gi", 0xff));
    fs::write(
        join(&nested, ".git/info/exclude"),
        bad_utf8_ignore("*.nexcl", 0xfe),
    );
    fs::write(join(&sub, ".ignore"), bad_utf8_ignore("*.ig", 0xfe));
    fs::write(join(&sub, ".rgignore"), bad_utf8_ignore("*.rg", 0xff));
    if include_fdignore {
        fs::write(join(&sub, ".fdignore"), bad_utf8_ignore("*.fd", 0xff));
        fs::write(join(&sub, "a.fd"), "x");
    }
    for rel in [
        "a.anc",
        "a.excl",
        "a.gi",
        "nested/a.nexcl",
        "sub/a.ig",
        "sub/a.rg",
        "keep.txt",
    ] {
        fs::write(join(&repo, rel), "x");
    }
}

fn want_report_utf8_paths(root: &[u8], tool_file: &str, include_nested: bool) -> Vec<String> {
    let mut rels = vec![".ignore", "repo/.git/info/exclude", "repo/.gitignore"];
    if include_nested {
        rels.push("repo/nested/.git/info/exclude");
    }
    let tool_file = format!("repo/sub/{tool_file}");
    rels.extend(["repo/sub/.ignore", &tool_file]);
    rels.iter()
        .map(|rel| format!("{}/parent/{rel}", text(root)))
        .collect()
}

/// Walk and RawWalk honor IgnoreOptions.report_non_utf8 and ToolIgnore.FdIgnore matching ParWalk
#[test]
fn walk_and_rawwalk_honor_ignoreoptions_report_non_utf8_and_toolignore_fdignore_matching_parwalk() {
    let loud = IgnoreOptions {
        report_non_utf8: true,
        ..Default::default()
    };
    let quiet = IgnoreOptions::default();
    let walk = |root: &[u8], tool, ignore, sorted| {
        let mut opts = one_root(join(root, "parent/repo"));
        opts.tool = tool;
        opts.ignore = ignore;
        opts.sorted = sorted;
        let mut w = RawWalk::new(opts);
        let mut rels = rels_of_files(&mut w);
        rels.sort();
        (rels, w.all_errors().to_vec())
    };
    let (rg, fd) = (ToolIgnore::Rgignore, ToolIgnore::FdIgnore);

    // 1. An unsorted walk over the .ignore above, .git/info/exclude of both repositories,
    // .gitignore, .ignore and .rgignore.
    let plain = fresh("walk-report-utf8-plain");
    write_report_utf8_fixture(&plain, false);
    let (rels, errors) = walk(&plain, rg, quiet, false);
    assert_same(&rels, &["keep.txt"]);
    assert!(errors.is_empty());
    let (rels, mut errors) = walk(&plain, rg, loud, false);
    assert_same(&rels, &["keep.txt"]);
    errors.sort();
    let mut want = want_report_utf8_paths(&plain, ".rgignore", true);
    want.sort();
    assert_eq!(errors, want);

    // 2. A sorted walk, and the rules of a parallel one, over the same tree with a .fdignore.
    let root = fresh("walk-report-utf8");
    write_report_utf8_fixture(&root, true);
    let (rels, errors) = walk(&root, rg, quiet, true);
    assert_same(&rels, &["keep.txt", "sub/a.fd"]);
    assert!(errors.is_empty());
    let (rels, errors) = walk(&root, rg, loud, true);
    assert_same(&rels, &["keep.txt", "sub/a.fd"]);
    assert_eq!(errors, want_report_utf8_paths(&root, ".rgignore", true));
    // fd reports them without being asked.
    let (rels, errors) = walk(&root, fd, quiet, true);
    assert_same(&rels, &["keep.txt", "sub/a.rg"]);
    assert_eq!(errors, want_report_utf8_paths(&root, ".fdignore", true));

    let repo = join(&root, "parent/repo");
    let sub = join(&repo, "sub");
    let (fd_repo, fd_sub) = (open_dir(&repo), open_dir(&sub));
    let dots_repo = DirMeta {
        local_git: Some(FileKind::Dir),
        has_gitignore: true,
        ..DirMeta::default()
    };
    let dots_sub = DirMeta {
        has_ignore: true,
        has_rgignore: true,
        has_fdignore: true,
        ..DirMeta::default()
    };
    let policy = GitIgnorePolicy::RepoOnly;
    let parallel = |tool, options: &IgnoreOptions| {
        let mut errors = Vec::new();
        build_root_ignore_with_tool_options(
            &repo,
            &fd_repo,
            &dots_repo,
            policy,
            None,
            tool,
            options,
            &mut errors,
        );
        let mut dig = DirIgnore::root(true);
        extend_dir_ignore_with_tool_options(
            &mut dig,
            &fd_sub,
            &sub,
            b"sub",
            &dots_sub,
            policy,
            tool,
            options,
            &mut errors,
        );
        errors
    };
    assert!(parallel(rg, &quiet).is_empty());
    assert_eq!(
        parallel(rg, &loud),
        want_report_utf8_paths(&root, ".rgignore", false)
    );
    assert_eq!(
        parallel(fd, &quiet),
        want_report_utf8_paths(&root, ".fdignore", false)
    );
}

fn walk_glob_bytes_with_zero_alloc(pat: &str, text: &[u8], options: GlobOptions) -> bool {
    without_alloc(|| glob_at_bytes_with(pat, text, options))
}

/// glob_at_bytes_with default preserves single-segment contract and matches glob_at_bytes
#[test]
fn glob_at_bytes_with_default_preserves_single_segment_contract_and_matches_glob_at_bytes() {
    let def = GlobOptions::default();
    assert!(def == GlobOptions::default());
    assert!(
        GlobOptions {
            cross_separator: true,
            ..Default::default()
        } != def
    );

    assert!(glob_at_bytes("*.blood", b"a.blood", CaseMode::Sensitive));
    assert!(!glob_at_bytes(
        "*.blood",
        b"dir/a.blood",
        CaseMode::Sensitive
    ));
    assert!(glob_at_bytes_with("*.blood", b"a.blood", def));
    assert!(!glob_at_bytes_with("*.blood", b"dir/a.blood", def));

    assert!(glob_at_bytes_with("a?c", b"abc", def));
    assert!(!glob_at_bytes_with("a?c", b"a/c", def));
    assert!(!glob_at_bytes_with("a[/]c", b"a/c", def));
    assert!(glob_at_bytes(
        "*.min.{js,css}",
        b"app.min.js",
        CaseMode::Sensitive
    ));
    assert!(!glob_at_bytes(
        "*.min.{js,css}",
        b"x/app.min.js",
        CaseMode::Sensitive
    ));
    assert!(glob_at_bytes_with(
        "*.min.{js,css}",
        b"x/app.min.js",
        GlobOptions {
            case_insensitive: false,
            cross_separator: true,
        }
    ));
    assert!(glob_at_bytes(
        "*.min.{js,css}",
        b"APP.MIN.JS",
        CaseMode::Insensitive
    ));
    assert!(glob_at_bytes("*.{,js,}", b"a.js", CaseMode::Sensitive));
    assert!(
        !glob_at_bytes("*.{}", b"a.", CaseMode::Sensitive)
            && glob_at_bytes("*.{}", b"a.{}", CaseMode::Sensitive)
    );
    let ex = vec![
        Glob::parse("**/mid/**"),
        Glob::parse("a/b/**"),
        Glob::parse("*.min.{js,css}"),
        Glob::parse("dir/"),
    ];
    let mut sc = EntryScratch::new();
    assert!(exclude_verdict_entry(&ex, b"x\\mid\\y", b"f.txt", EntryKind::File, &mut sc).is_none());
    sc.reset();
    assert!(exclude_verdict_entry(&ex, b"a/b", b"f.txt", EntryKind::File, &mut sc) == Some(true));
    sc.reset();
    assert!(exclude_verdict_entry(&ex, b"", b"dir", EntryKind::File, &mut sc).is_none());
    sc.reset();
    assert!(exclude_verdict_entry(&ex, b"", b"dir", EntryKind::Dir, &mut sc) == Some(true));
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

    let ci = GlobOptions {
        case_insensitive: true,
        ..Default::default()
    };
    assert!(glob_at_bytes_with("*.BLOOD", b"a.blood", ci));
    assert!(!glob_at_bytes_with("*.BLOOD", b"dir/a.blood", ci));
}

/// glob_at_bytes_with cross_separator matches slashes across wildcards, classes, and braces
#[test]
fn glob_at_bytes_with_cross_separator_matches_slashes_across_wildcards_classes_and_braces() {
    let flat = GlobOptions {
        cross_separator: true,
        ..Default::default()
    };
    let flat_ci = GlobOptions {
        case_insensitive: true,
        cross_separator: true,
    };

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
    assert!(glob_at_bytes_with(
        "{src,pkg}/*.blood",
        b"src/a/b/c.blood",
        flat
    ));
    assert!(glob_at_bytes_with(
        "{src,pkg}/*.blood",
        b"pkg/x.blood",
        flat
    ));
    assert!(!glob_at_bytes_with(
        "{src,pkg}/*.blood",
        b"apps/x.blood",
        flat
    ));
    assert!(glob_at_bytes_with("a{[/x],y}b", b"a/b", flat));
    assert!(glob_at_bytes_with("a{[/x],y}b", b"axb", flat));
    assert!(glob_at_bytes_with("a{[/x],y}b", b"ayb", flat));
    assert!(glob_at_bytes_with("*.{blood,rs", b"dir/x.{blood,rs", flat));
    assert!(!glob_at_bytes_with("*.{blood,rs", b"dir/x.blood", flat));

    // Case folding combined with cross_separator.
    assert!(glob_at_bytes_with(
        "*.BLOOD",
        b"Dir/Sub/Main.blood",
        flat_ci
    ));
    assert!(glob_at_bytes_with("SRC/*.[CH]", b"src/a/b/foo.h", flat_ci));
    assert!(glob_at_bytes_with("A?C", b"a/c", flat_ci));
    assert!(glob_at_bytes_with("A[!x]B", b"a/b", flat_ci));
    assert!(!glob_at_bytes_with("A[!x]B", b"aXb", flat_ci));
    assert!(glob_at_bytes_with("A[/]B", b"a/b", flat_ci));
    assert!(glob_at_bytes_with("*.{BLOOD,RS}", b"Dir/Main.rs", flat_ci));
}

/// glob_at_bytes_with cross_separator handles raw bytes, offsets, zero-alloc, and multi-star
#[test]
fn glob_at_bytes_with_cross_separator_handles_raw_bytes_offsets_zero_alloc_and_multi_star() {
    let flat = GlobOptions {
        cross_separator: true,
        ..Default::default()
    };
    let flat_ci = GlobOptions {
        case_insensitive: true,
        cross_separator: true,
    };

    // Arbitrary non-UTF-8 and NUL bytes.
    let mut raw = Vec::new();
    raw.extend_from_slice(b"dir/");
    raw.push(0xff);
    raw.push(b'/');
    raw.push(0x00);
    raw.extend_from_slice(b".blood");
    let raw_v = raw.as_slice();
    assert!(glob_at_bytes_with("*.blood", raw_v, flat));
    assert!(!glob_at_bytes_with(
        "*.blood",
        raw_v,
        GlobOptions::default()
    ));
    assert!(glob_at_bytes_with("dir/?/*.blood", raw_v, flat));
    assert!(glob_at_bytes_with("DIR/?/*.BLOOD", raw_v, flat_ci));

    // Non-zero sub-slices and direct internal offsets (including out-of-bounds).
    let path = b"pre/src/a/b.blood";
    assert!(glob_at_bytes_with(
        "src/*.blood",
        &path[4..path.len()],
        flat
    ));
    assert!(!glob_at_bytes_with(
        "src/*.blood",
        &path[4..path.len()],
        GlobOptions::default()
    ));
    assert!(glob_at_flat(
        b"xx*.blood",
        2,
        b"yy/a/b.blood",
        2,
        CaseMode::Sensitive
    ));
    assert!(glob_at_flat(
        b"xx*.{blood,rs}",
        2,
        b"yy/a/b.rs",
        2,
        CaseMode::Sensitive
    ));
    assert!(glob_at_flat(b"a", 1, b"b", 1, CaseMode::Sensitive));
    assert!(!glob_at_flat(
        b"*.blood",
        99,
        b"a/b.blood",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at_flat(
        b"*.blood",
        0,
        b"a/b.blood",
        99,
        CaseMode::Sensitive
    ));

    // Zero heap allocations on no-brace patterns and literal extension brace lists.
    assert!(walk_glob_bytes_with_zero_alloc(
        "*.blood",
        b"a/b/c.blood",
        flat
    ));
    assert!(!walk_glob_bytes_with_zero_alloc(
        "*.blood",
        b"a/b/c.blood",
        GlobOptions::default()
    ));
    assert!(walk_glob_bytes_with_zero_alloc("a[!x]c", b"a/c", flat));
    assert!(walk_glob_bytes_with_zero_alloc(
        "*.{blood,rs}",
        b"a/b/c.blood",
        flat
    ));
    assert!(walk_glob_bytes_with_zero_alloc(
        "*.BLOOD",
        b"A/B/C.blood",
        flat_ci
    ));

    // Adversarial multi-star pattern with slashes must finish in polynomial time without alloc.
    let pat = "*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*a/*b";
    let mut hay = Vec::new();
    for _i in 0..200 {
        hay.extend_from_slice(b"a/");
    }
    assert!(!walk_glob_bytes_with_zero_alloc(pat, hay.as_slice(), flat));
    hay.push(b'b');
    assert!(walk_glob_bytes_with_zero_alloc(pat, hay.as_slice(), flat));
}

/// lower_ascii_into SIMD paths and lower_ascii_str SSO across boundaries and reuse
#[test]
fn lower_ascii_into_simd_paths_and_lower_ascii_str_sso_across_boundaries_and_reuse() {
    // The standard library folds here. A byte around `A` and `Z`, or above 127, must not change.
    for n in [1usize, 7, 15, 16, 17, 31, 32, 33, 48, 63, 64, 65, 256] {
        for shift in 0..6 {
            let src: Vec<u8> = (0..n).map(|k| b"@AZ[a\xc3"[(k + shift) % 6]).collect();
            let want: Vec<u8> = (0..n).map(|k| b"@az[a\xc3"[(k + shift) % 6]).collect();
            assert_eq!(src.to_ascii_lowercase(), want);
            assert_eq!(want.to_ascii_lowercase(), want);
        }
    }
    let all: Vec<u8> = (0..=255).collect();
    for (k, got) in all.to_ascii_lowercase().into_iter().enumerate() {
        let k = k as u8;
        assert_eq!(got, if k.is_ascii_uppercase() { k + 32 } else { k });
    }
}

/// pure fast paths: has_seg_seq_in, glob_at_plain, try_ext_brace_match, and sort_raw_items
#[test]
fn pure_fast_paths_has_seg_seq_in_glob_at_plain_try_ext_brace_match_and_sort_raw_items() {
    assert!(!has_seg_seq(
        b"cache",
        0,
        0,
        b"cache",
        b'e',
        CaseMode::Sensitive
    ));
    assert!(has_seg_seq(
        b"p/cache",
        0,
        7,
        b"cache",
        b'e',
        CaseMode::Sensitive
    ));
    assert!(!has_seg_seq(
        b"p/xcache",
        0,
        8,
        b"cache",
        b'e',
        CaseMode::Sensitive
    ));
    assert!(!has_seg_seq(
        b"p/cachex",
        0,
        8,
        b"cache",
        b'e',
        CaseMode::Sensitive
    ));
    assert!(!has_seg_seq(
        b"p\\a\\b",
        0,
        5,
        b"a/b",
        b'b',
        CaseMode::Sensitive
    ));
    assert!(has_seg_seq(
        b"X/CACHE",
        0,
        7,
        b"Cache",
        b'e',
        CaseMode::Insensitive
    ));
    assert!(classify_rule(b"**/cache/**", true).match_kind == MatchKind::PathContains);
    assert!(classify_rule(b"**///**", true).match_kind == MatchKind::Glob);
    assert!(!glob_at_plain(
        b"**///**",
        0,
        b"a//b",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at_plain(
        b"**///**",
        0,
        b"a///b",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at_plain(b"**/a/**", 0, b"a", 0, CaseMode::Sensitive));
    assert!(glob_at_plain(
        b"**/a/**",
        0,
        b"x/a/y",
        0,
        CaseMode::Sensitive
    ));
    assert!(
        try_ext_brace_match(
            b"*.min.{js,css}",
            0,
            b"app.min.js",
            0,
            CaseMode::Sensitive,
            true
        ) == Some(true)
    );
    assert!(
        try_ext_brace_match(
            b"*.min.{js,css}",
            0,
            b"x/app.min.js",
            0,
            CaseMode::Sensitive,
            false
        ) == Some(false)
    );
    assert!(
        try_ext_brace_match(
            b"*.min.{js,css}",
            0,
            b"x/app.min.js",
            0,
            CaseMode::Sensitive,
            true
        ) == Some(true)
    );
    assert!(
        try_ext_brace_match(
            b"*.min.{js,css}",
            0,
            b"APP.MIN.CSS",
            0,
            CaseMode::Insensitive,
            true
        ) == Some(true)
    );
    assert!(
        try_ext_brace_match(b"*.{,js,}", 0, b"a.js", 0, CaseMode::Sensitive, true) == Some(true)
    );
    assert!(try_ext_brace_match(b"*.{}", 0, b"a.", 0, CaseMode::Sensitive, true).is_none());

    let names = [
        "samepfx_09",
        "samepfx_02",
        "samepfx_00",
        "samepfx_",
        "samepfx_15",
        "samepfx_03",
        "samepfx_01",
        "samepfx_11",
        "samepfx_04",
        "samepfx_12",
        "samepfx_05",
        "samepfx_06",
        "samepfx_07",
        "samepfx_08",
        "samepfx_10",
        "samepfx_13",
        "samepfx_14",
        "samepfx_16",
        "samepfx_00",
        "a",
        "z",
    ];
    let (slab, mut items, _) = items_of(&names);
    sort_raw_items(&slab, &mut items);
    for pair in items.windows(2) {
        let (a, b) = (pair[0].name(&slab), pair[1].name(&slab));
        assert!(a < b || (a == b && pair[0].ino < pair[1].ino));
    }
    // Anchored-brace quick-reject must keep unanchored variants when parent_rel[0] != fb.
    let bx = vec![Glob::parse("a{b,c/d}"), Glob::parse("foo{/,bar}")];
    let mut bsc = EntryScratch::new();
    assert!(
        exclude_verdict_entry(bx.as_slice(), b"sub", b"ab", EntryKind::File, &mut bsc)
            == Some(true)
    );
    bsc.reset();
    assert!(
        exclude_verdict_entry(bx.as_slice(), b"sub", b"foo", EntryKind::Dir, &mut bsc)
            == Some(true)
    );
    bsc.reset();
    assert!(
        exclude_verdict_entry(bx.as_slice(), b"sub", b"foobar", EntryKind::File, &mut bsc)
            == Some(true)
    );
    // try_ext_brace_match must enforce MAX_BRACE_VARIANTS (256 allowed, 257 left literal).
    let s256 = "*x{a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a}";
    let s257 = "*x{a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a,a}";
    assert!(
        try_ext_brace_match(s256.as_bytes(), 0, b"xa", 0, CaseMode::Sensitive, true) == Some(true)
    );
    assert!(try_ext_brace_match(s257.as_bytes(), 0, b"xa", 0, CaseMode::Sensitive, true).is_none());
    assert!(!Glob::parse(s257).matches("xa", EntryKind::File));
    // 1-segment leading-slash POSIX paths (leaf == 1) must not use leaf[0] as the leading '/' hint.
    let mut ig_sl = Ignore::empty();
    ig_sl.add("", "//*\n");
    assert!(ig_sl.verdict("/x", EntryKind::File) == Some(true));
}

/// perf_w2: skip_class, posix LUT, bytes_eq_ci, find_byte_ci, seg_end_bytes, try_ext_brace_match
#[test]
fn perf_w2_skip_class_posix_lut_bytes_eq_ci_find_byte_ci_seg_end_bytes_try_ext_brace_match() {
    // skip_class matches match_class_impl when a range endpoint is `[` before `:`
    assert!(skip_class(b"[0-[:alpha:]]", 0, 13) == 12);
    assert!(skip_class(b"[0-[:alpha:]", 0, 12) == 12);
    assert!(skip_class(b"[0-[:alpha:]/x]", 0, 15) == 12);
    assert!(skip_class(b"[[:alpha:]-0]", 0, 13) == 13);
    assert!(skip_class(b"[a-\\[:alpha:]]", 0, 14) == 13);
    assert!(skip_class(b"[0-]", 0, 4) == 4);

    // POSIX class bitmask across all 14 classes, unknown names, case fold, and non-ASCII bytes
    let cls_names: Vec<&str> = vec![
        "alnum", "alpha", "ascii", "blank", "cntrl", "digit", "graph", "lower", "print", "punct",
        "space", "upper", "word", "xdigit",
    ];
    for (i, nm) in cls_names.iter().enumerate() {
        assert!(posix_class_mask(nm.as_bytes(), CaseMode::Sensitive) == (1 << i as u16));
    }
    assert!(posix_class_mask(b"", CaseMode::Sensitive) == 0);
    assert!(posix_class_mask(b"abc", CaseMode::Sensitive) == 0);
    assert!(posix_class_mask(b"alnumx", CaseMode::Sensitive) == 0);
    assert!(posix_class_mask(b"toolong", CaseMode::Sensitive) == 0);
    assert!(posix_class_mask(b"lower", CaseMode::Insensitive) == 0x0880);
    assert!(posix_class_mask(b"upper", CaseMode::Insensitive) == 0x0880);
    assert!(posix_class_mask(b"digit", CaseMode::Insensitive) == 0x0020);
    assert!((POSIX_LUT[0x41] & posix_class_mask(b"lower", CaseMode::Sensitive)) == 0);
    assert!((POSIX_LUT[0x41] & posix_class_mask(b"lower", CaseMode::Insensitive)) != 0);
    assert!((POSIX_LUT[0x5f] & posix_class_mask(b"word", CaseMode::Sensitive)) != 0);
    assert!((POSIX_LUT[0x5f] & posix_class_mask(b"punct", CaseMode::Sensitive)) != 0);
    assert!((POSIX_LUT[0x09] & posix_class_mask(b"blank", CaseMode::Sensitive)) != 0);
    assert!((POSIX_LUT[0x0a] & posix_class_mask(b"space", CaseMode::Sensitive)) != 0);
    assert!((POSIX_LUT[0x0a] & posix_class_mask(b"blank", CaseMode::Sensitive)) == 0);
    assert!((POSIX_LUT[0x7f] & posix_class_mask(b"cntrl", CaseMode::Sensitive)) != 0);
    assert!((POSIX_LUT[0x66] & posix_class_mask(b"xdigit", CaseMode::Sensitive)) != 0);
    assert!((POSIX_LUT[0x67] & posix_class_mask(b"xdigit", CaseMode::Sensitive)) == 0);
    assert!(!glob_at_plain(
        b"[[:ascii:]]",
        0,
        &[0x80],
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at_plain(
        b"[[:print:]]",
        0,
        &[0xff],
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at_plain(
        b"[![:ascii:]]",
        0,
        &[0x80],
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at_plain(
        b"[[:lower:]]",
        0,
        b"A",
        0,
        CaseMode::Insensitive
    ));
    assert!(glob_at_plain(
        b"[[:upper:]]",
        0,
        b"z",
        0,
        CaseMode::Insensitive
    ));
    assert!(glob_at_plain(
        b"[0-[:alpha:]/x]",
        0,
        b"5/x]",
        0,
        CaseMode::Sensitive
    ));
    assert!(!glob_at_plain(
        b"[0-[:alpha:]/x]",
        0,
        b"5",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at_bytes(
        "a{b,[0-[:alpha:]/x]}c",
        b"abc",
        CaseMode::Sensitive
    ));
    assert!(glob_at_bytes(
        "a{b,[0-[:alpha:]/x]}c",
        b"a5/x]c",
        CaseMode::Sensitive
    ));
    assert!(glob_at_bytes(
        "a{b,[0-[:alpha:]]}c",
        b"a5]c",
        CaseMode::Sensitive
    ));
    assert!(glob_at_plain(
        b"[[:alpha:]-0]",
        0,
        b"Z",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at_plain(
        b"[[:alpha:]-0]",
        0,
        b"-",
        0,
        CaseMode::Sensitive
    ));
    assert!(glob_at_plain(
        b"[[:alpha:]-0]",
        0,
        b"0",
        0,
        CaseMode::Sensitive
    ));

    // bytes_eq_ci SIMD u8x16 window boundaries (15/16/17/31/32/33), tail mismatch, non-ASCII
    let lens = vec![0, 1, 15, 16, 17, 31, 32, 33, 48];
    for n in lens {
        let mut a = Vec::with_capacity(n);
        let mut b = Vec::with_capacity(n);
        for j in 0..n {
            let ch: u8 = 97 + (j % 26) as u8;
            a.push(ch);
            b.push(if (j & 1) == 0 { ch - 32 } else { ch });
        }
        assert!(bytes_eq_ci(&a, &b));
        if n > 0 {
            let mut c = b.clone();
            let last: u8 = c[n - 1];
            c.truncate(n - 1);
            c.push(if last == 97 || last == 65 { 98 } else { 97 });
            assert!(!bytes_eq_ci(&a, &c));
        }
    }
    assert!(!bytes_eq_ci(b"@@@@@@@@@@@@@@@@", b"````````````````"));
    assert!(!bytes_eq_ci(&[0xc0; 16], &[0xe0; 16]));

    // find_byte_ci and seg_end_bytes boundaries (15/16/17/31/32/33)
    for n in [15, 16, 17, 31, 32, 33, 65] {
        let mut buf = Vec::with_capacity(n);
        for _ in 0..(n - 1) {
            buf.push(97)
        }
        buf.push(90); // 'Z'
        assert!(find_byte_ci(buf.as_slice(), 0, n, 122, true) == n - 1);
        assert!(find_byte_ci(buf.as_slice(), 0, n, 122, false) == n);
        assert!(find_byte_ci(buf.as_slice(), 0, n, 90, false) == n - 1);
        assert!(seg_end_bytes(buf.as_slice(), 0) == n);
        buf.truncate(n - 1);
        buf.push(47);
        assert!(seg_end_bytes(buf.as_slice(), 0) == n - 1);
    }

    // try_ext_brace_match: trailing comma, all-empty, UTF-8 >= 0x80, SIMD boundaries, open=250/251
    assert!(
        try_ext_brace_match(b"*.{a,,b}", 0, b"foo.a,", 0, CaseMode::Sensitive, true) == Some(false)
    );
    assert!(try_ext_brace_match(b"*.{,,,}", 0, b"foo,", 0, CaseMode::Sensitive, true).is_none());
    assert!(try_ext_brace_match(b"*.{,,,}", 0, b"foo.a", 0, CaseMode::Sensitive, true).is_none());
    assert!(
        try_ext_brace_match(
            "*.{caf\u{00e9},rs,go,ts,tsx,js,jsx,blood,md,txt}".as_bytes(),
            0,
            "x.caf\u{00e9}".as_bytes(),
            0,
            CaseMode::Sensitive,
            true
        ) == Some(true)
    );
    assert!(
        try_ext_brace_match(
            "*.{caf\u{00e9},rs,go,ts,tsx,js,jsx,blood,md,txt}".as_bytes(),
            0,
            "x.caf\u{00c9}".as_bytes(),
            0,
            CaseMode::Insensitive,
            true
        ) == Some(false)
    );
    assert!(try_ext_brace_match(b"*{x,y}", 0, b"abx", 0, CaseMode::Sensitive, true) == Some(true));
    assert!(try_ext_brace_match(b"*.{a,b}", 0, b"z.a", 0, CaseMode::Sensitive, true) == Some(true));
    assert!(try_ext_brace_match(b"*.{a,b}", 0, b"za", 0, CaseMode::Sensitive, true) == Some(false));
    let mut p250 = String::new();
    p250.push('*');
    for _ in 0..249 {
        p250.push('p')
    }
    p250.push_str("{ok,no}");
    let mut t250 = String::new();
    t250.push_str("zz");
    for _ in 0..249 {
        t250.push('p')
    }
    t250.push_str("ok");
    assert!(
        try_ext_brace_match(
            p250.as_bytes(),
            0,
            t250.as_bytes(),
            0,
            CaseMode::Sensitive,
            true
        ) == Some(true)
    );
    let p251 = format!("*p{}", &p250[1..]);
    let t251 = format!("zzp{}", &t250[2..]);
    assert!(
        try_ext_brace_match(
            p251.as_bytes(),
            0,
            t251.as_bytes(),
            0,
            CaseMode::Sensitive,
            true
        ) == Some(true)
    );
}

/// perf_w2: partitioned general SIMD buckets, rewind, and raw UTF-8
#[test]
fn perf_w2_partitioned_general_simd_buckets_rewind_and_raw_utf_8() {
    let mut ig = Ignore::empty();
    let m0 = ig.mark();
    // Populate > 32 gen_fb and gen_lb rules, > 8 gen_nc and gen_pc rules, plus gen_pf and gen_rest
    let mut body = String::new();
    for i in 0..35 {
        body.push_str(&format!("p{}_*\n*_s{}\n", i, i));
    }
    for i in 0..10 {
        body.push_str(&format!("*_mid{}_*\n**/dir{}/**\n", i, i));
    }
    body.push_str("build/out/**\ndist/rel/**\n[0-9]rest\n");
    ig.add_tiered(b"", BaseKind::UnderRoot, body, Tier::Gitignore);
    assert!(ig.gen_fb.idxs.len() == 35);
    assert!(ig.gen_lb.idxs.len() == 35);
    assert!(ig.gen_nc.idxs.len() == 10);
    assert!(ig.gen_pc.idxs.len() == 10);
    assert!(ig.gen_pf.idxs.len() == 2);
    assert!(ig.gen_rest.len() == 1);

    // Hit first, SIMD-boundary (15/16/31/32), and last rule in each bucket (explicit Posix flavor)
    let mut sc = EntryScratch::new();
    for i in [0, 15, 16, 31, 32, 34] {
        sc.reset();
        assert!(matches!(
            ig.verdict_ranked_entry(
                b"src",
                format!("p{}_hit", i).as_bytes(),
                EntryKind::File,
                false,
                &mut sc
            ),
            Some((_, true))
        ));
        sc.reset();
        assert!(matches!(
            ig.verdict_ranked_entry(
                b"src",
                format!("hit_s{}", i).as_bytes(),
                EntryKind::File,
                false,
                &mut sc
            ),
            Some((_, true))
        ));
    }
    for i in [0, 3, 4, 7, 8, 9] {
        sc.reset();
        assert!(matches!(
            ig.verdict_ranked_entry(
                b"src",
                format!("x_mid{}_y", i).as_bytes(),
                EntryKind::File,
                false,
                &mut sc
            ),
            Some((_, true))
        ));
        sc.reset();
        assert!(matches!(
            ig.verdict_ranked_entry(
                format!("a/dir{}/b", i).as_bytes(),
                b"f.txt",
                EntryKind::File,
                false,
                &mut sc
            ),
            Some((_, true))
        ));
    }
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"src", b"7rest", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    // parent_rel == "" with embedded slash hits MK_PATH_PREFIX; MatchKind::PathContains checks parent_rel
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"", b"build/out/a.o", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    sc.reset();
    assert!(
        ig.verdict_ranked_entry(b"", b"x/dir5/a.o", EntryKind::File, false, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"x/dir5", b"a.o", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    // Case-insensitive partition hit
    let mut igi = Ignore::empty();
    igi.set_fold(CaseMode::Insensitive);
    igi.add("", "p16_*\n*_s16\n*_mid4_*\n**/dir4/**\nbuild/out/**\n");
    sc.reset();
    assert!(matches!(
        igi.verdict_ranked_entry(b"src", b"P16_X", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    sc.reset();
    assert!(matches!(
        igi.verdict_ranked_entry(b"src", b"X_S16", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    sc.reset();
    assert!(matches!(
        igi.verdict_ranked_entry(b"src", b"X_MID4_Y", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    sc.reset();
    assert!(matches!(
        igi.verdict_ranked_entry(b"A/DIR4", b"f", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    sc.reset();
    assert!(matches!(
        igi.verdict_ranked_entry(b"BUILD/OUT", b"f", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));

    // Partial rewind and full rewind truncate all 6 partitioned buckets
    let m1 = ig.mark();
    ig.add("sub", "extra_*\n*_end\n*_z_*\n**/q/**\n!p0_hit\n");
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"sub", b"p0_hit", EntryKind::File, false, &mut sc),
        Some((_, false))
    ));
    sc.reset();
    assert!(matches!(
        ig.verdict_ranked_entry(b"sub", b"extra_1", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    ig.rewind(m1);
    assert!(ig.gen_fb.idxs.len() == 35);
    assert!(ig.gen_lb.idxs.len() == 35);
    assert!(ig.gen_nc.idxs.len() == 10);
    assert!(ig.gen_pc.idxs.len() == 10);
    ig.rewind(m0);
    assert!(ig.gen_fb.idxs.is_empty());
    assert!(ig.gen_lb.idxs.is_empty());
    assert!(ig.gen_pf.idxs.is_empty());
    assert!(ig.gen_nc.idxs.is_empty());
    assert!(ig.gen_pc.idxs.is_empty());
    assert!(ig.gen_rest.is_empty());
    assert!(ig.max_tier() == 0);

    // Mixed valid + invalid UTF-8 with BOM via add_bytes_tiered_raw updates max_tier and rewinds cleanly
    let mut raw_ig = Ignore::empty();
    let mut raw_bytes = Vec::new();
    raw_bytes.extend_from_slice(&[0xef, 0xbb, 0xbf]);
    raw_bytes.extend_from_slice(b"ok.tmp\n");
    raw_bytes.extend_from_slice(&[98, 97, 100, 0xff, 10]);
    raw_ig.add_tiered(
        b"",
        BaseKind::UnderRoot,
        raw_bytes.as_slice(),
        Tier::FdIgnore,
    );
    assert!(raw_ig.max_tier() == 5);
    sc.reset();
    assert!(matches!(
        raw_ig.verdict_ranked_entry(b"", b"ok.tmp", EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    sc.reset();
    assert!(matches!(
        raw_ig.verdict_ranked_entry(b"", &[98, 97, 100, 0xff], EntryKind::File, false, &mut sc),
        Some((_, true))
    ));
    raw_ig.rewind((0, 0));
    assert!(raw_ig.max_tier() == 0);
}

/// perf_w2: heapsort fallback and DigBank bank_publish recycling
#[test]
fn perf_w2_heapsort_fallback_and_digbank_bank_publish_recycling() {
    // Heapsort keeps the order of names and, for equal ones, of positions.
    let vals = [
        "delta", "alpha", "charlie", "alpha", "bravo", "echo", "alpha", "foxtrot",
    ];
    check_sift_case(&vals, &[1, 3, 6, 4, 2, 0, 5, 7]);

    // Publishing without a holder stores nothing, and releases the old id.
    let mut bank = DigBank::new();
    let id1 = bank.publish_and_release(DirIgnore::root(true), 1, 0);
    assert_eq!(bank.live_slots(), 1);
    let id2 = bank.publish_and_release(DirIgnore::root(false), 0, id1);
    assert!(id2 == 0 && bank.live_slots() == 0);
    let id3 = bank.publish_and_release(DirIgnore::root(true), 2, 0);
    assert_eq!(bank.live_slots(), 1);
    let id4 = bank.publish_and_release(DirIgnore::root(false), 1, id3);
    assert_eq!(bank.live_slots(), 2);
    bank.take(id3);
    bank.take(id4);
    assert_eq!(bank.live_slots(), 0);
}

fn dig_with_tiered_rule(pat: &str, tier: Tier) -> DirIgnore {
    let mut ig = Ignore::empty();
    ig.add_tiered("", BaseKind::UnderRoot, pat, tier);
    DirIgnore {
        in_repo: true,
        hide_root_git: false,
        ig: Some(Box::new(ig)),
    }
}

fn make_linux_dirent(ino_lo: u8, rl: u16, dtype: u8, tail: &[u8]) -> Vec<u8> {
    let mut buf = vec![0; 16];
    buf[0] = ino_lo;
    buf.extend_from_slice(&rl.to_ne_bytes());
    buf.push(dtype);
    buf.extend_from_slice(tail);
    buf
}

#[track_caller]
fn check_sift_case(vals: &[&str], want: &[u32]) {
    let (slab, mut items, mut keys) = items_of(vals);
    let order = KeyOrder {
        slab: &slab,
        items: &items,
    };
    if keys.len() <= 1 {
        order.sift_down(&mut keys, 0);
    }
    order.heapsort(&mut keys);
    let got: Vec<u32> = keys.iter().map(|key| key.idx).collect();
    assert_eq!(got, want);
    sort_raw_items(&slab, &mut items);
    let got: Vec<u32> = items.iter().map(|item| item.ino as u32).collect();
    assert_eq!(got, want);
}

/// perf_w2_r2: RootIgnore.entry_verdict max_tier, update sites, and rewind
#[test]
fn perf_w2_r2_rootignore_entry_verdict_max_tier_update_sites_and_rewind() {
    let mut sc = EntryScratch::new();
    let dig_git = dig_with_tiered_rule("*.tmp\n", Tier::Gitignore);
    let dig_rg = dig_with_tiered_rule("*.tmp\n", Tier::Rgignore);
    let dig_ig_pos = dig_with_tiered_rule("*.tmp\n", Tier::Ignore);
    let dig_ig_neg = dig_with_tiered_rule("!x.tmp\n", Tier::Ignore);
    let dig_other_rg = dig_with_tiered_rule("*.other\n", Tier::Rgignore);
    let dig_empty = DirIgnore::root(true);

    // 1. Update site A: Ignore.push_rule (UTF-8 only, 0 raw_rules).
    let mut ig_utf8 = Ignore::empty();
    assert!(ig_utf8.max_tier() == 0);
    ig_utf8.add_tiered("", BaseKind::UnderRoot, "!x.tmp\n", Tier::Ignore);
    assert!(ig_utf8.rules.len() == 1 && ig_utf8.raw_rules.is_empty() && ig_utf8.max_tier() == 3);
    let mut ri_utf8 = RootIgnore {
        root: ig_utf8,
        in_repo: true,
        ..RootIgnore::empty()
    };
    // Root tier 3 (.ignore) beats dig tier 2 (.gitignore); stale max_tier would early-exit Some(true).
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_git, b"sub", b"x.tmp", EntryKind::File, &mut sc) == Some(false)
    );
    // Tie (dv.0 == root.max_tier() == 3): dig wins both polarities.
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_ig_pos, b"sub", b"x.tmp", EntryKind::File, &mut sc)
            == Some(true)
    );
    let mut ri_tie = RootIgnore::empty();
    ri_tie.in_repo = true;
    ri_tie
        .root
        .add_tiered("", BaseKind::UnderRoot, "*.tmp\n", Tier::Ignore);
    sc.reset();
    assert!(
        ri_tie.entry_verdict(&dig_ig_neg, b"sub", b"x.tmp", EntryKind::File, &mut sc)
            == Some(false)
    );
    // Higher dig tier (dv.0 > root.max_tier()): dig tier 4 beats root tier 3.
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc) == Some(true)
    );
    // Fallthrough: root.max_tier() == 5 (unrelated rule) skips early exit, yet dv.0 (4) >= rv.0 (3) keeps dig.
    let m_before_fd = ri_utf8.root.mark();
    ri_utf8
        .root
        .add_tiered("", BaseKind::UnderRoot, "unrelated.fd\n", Tier::FdIgnore);
    assert!(ri_utf8.root.max_tier() == 5);
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc) == Some(true)
    );
    // Public-API tier-4 vs tier-5 precedence: root tier 5 (FdIgnore) beats dig tier 4 (Rgignore) and tier 2 (Gitignore).
    ri_utf8
        .root
        .add_tiered("", BaseKind::UnderRoot, "!x.tmp\n", Tier::FdIgnore);
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc) == Some(false)
    );
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_git, b"sub", b"x.tmp", EntryKind::File, &mut sc) == Some(false)
    );
    // Snapshot rewind lowers max_tier from 5 back to 3; dig tier 4 wins again.
    ri_utf8.root.rewind(m_before_fd);
    assert!(ri_utf8.root.max_tier() == 3);
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc) == Some(true)
    );
    // Unmatched high-tier dig (d_ver is None) must still consult lower-tier root.
    sc.reset();
    assert!(
        ri_utf8.entry_verdict(&dig_other_rg, b"sub", b"x.tmp", EntryKind::File, &mut sc)
            == Some(false)
    );

    // 2. Update site B: Ignore.add_raw_line_range (raw invalid-UTF-8 only, 0 UTF-8 rules).
    let raw_rule3 = raw_byte_name("!x", 0xff, ".tmp\n");
    let raw_name3 = raw_byte_name("x", 0xff, ".tmp");
    let mut ig_raw = Ignore::empty();
    ig_raw.add_tiered(b"", BaseKind::UnderRoot, raw_rule3.as_slice(), Tier::Ignore);
    assert!(ig_raw.rules.is_empty() && ig_raw.raw_rules.len() == 1 && ig_raw.max_tier() == 3);
    let mut ri_raw = RootIgnore {
        root: ig_raw,
        in_repo: true,
        ..RootIgnore::empty()
    };
    sc.reset();
    assert!(
        ri_raw.entry_verdict(
            &dig_git,
            b"sub",
            raw_name3.as_slice(),
            EntryKind::File,
            &mut sc
        ) == Some(false)
    );
    let raw_rule5 = raw_byte_name("!y", 0xff, ".tmp\n");
    let raw_name5 = raw_byte_name("y", 0xff, ".tmp");
    ri_raw.root.add_tiered(
        b"",
        BaseKind::UnderRoot,
        raw_rule5.as_slice(),
        Tier::FdIgnore,
    );
    assert!(
        ri_raw.root.rules.is_empty()
            && ri_raw.root.raw_rules.len() == 2
            && ri_raw.root.max_tier() == 5
    );
    sc.reset();
    assert!(
        ri_raw.entry_verdict(
            &dig_rg,
            b"sub",
            raw_name5.as_slice(),
            EntryKind::File,
            &mut sc
        ) == Some(false)
    );

    // 3. Rewind with at_base > 0 && at_rule == 0 && i > 64: clears exact/ext/general while keeping base-0 raw rule and max_tier.
    let keep_rule = raw_byte_name("!keep", 0xff, ".raw\n");
    let keep_name = raw_byte_name("keep", 0xff, ".raw");
    let drop_rule = raw_byte_name("drop", 0xff, ".raw\n");
    let drop_name = raw_byte_name("drop", 0xff, ".raw");
    let mut ig_rw = Ignore::empty();
    ig_rw.add_tiered(b"", BaseKind::UnderRoot, keep_rule.as_slice(), Tier::Ignore);
    let m_raw = ig_rw.mark();
    assert!(m_raw.0 == 1 && m_raw.1 == 0 && ig_rw.raw_rules.len() == 1 && ig_rw.max_tier() == 3);
    let mut bulk = String::new();
    for k in 0..30 {
        bulk.push_str(&format!("ex{}\n*.e{}\n", k, k))
    }
    for k in 0..10 {
        bulk.push_str(&format!("gp{}_*\n", k))
    }
    ig_rw.add_tiered("", BaseKind::UnderRoot, &bulk, Tier::FdIgnore);
    ig_rw.add_tiered(
        b"",
        BaseKind::UnderRoot,
        drop_rule.as_slice(),
        Tier::FdIgnore,
    );
    assert!(ig_rw.rules.len() == 70 && ig_rw.raw_rules.len() == 2 && ig_rw.max_tier() == 5);
    assert!(ig_rw.exact.len() == 30 && ig_rw.ext.len() == 30 && ig_rw.gen_fb.idxs.len() == 10);
    ig_rw.rewind(m_raw);
    assert!(ig_rw.bases.len() == 1 && ig_rw.rules.is_empty() && ig_rw.raw_rules.len() == 1);
    assert!(ig_rw.max_tier() == 3);
    assert!(
        ig_rw.exact.is_empty()
            && ig_rw.ext.is_empty()
            && ig_rw.general_len() == 0
            && ig_rw.gen_fb.idxs.is_empty()
    );
    assert!(ig_rw.exact_files == 0 && ig_rw.ext_files == 0 && ig_rw.general_files == 0);
    let dig_raw_git = dig_with_tiered_rule("*.raw\n", Tier::Gitignore);
    let ri_rw = RootIgnore {
        root: ig_rw,
        in_repo: true,
        ..RootIgnore::empty()
    };
    sc.reset();
    assert!(
        ri_rw.entry_verdict(
            &dig_raw_git,
            b"sub",
            keep_name.as_slice(),
            EntryKind::File,
            &mut sc
        ) == Some(false)
    );
    sc.reset();
    assert!(
        ri_rw
            .entry_verdict(&dig_empty, b"", b"ex0", EntryKind::File, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(
        ri_rw
            .entry_verdict(&dig_empty, b"", b"a.e0", EntryKind::File, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(
        ri_rw
            .entry_verdict(&dig_empty, b"", b"gp0_x", EntryKind::File, &mut sc)
            .is_none()
    );
    sc.reset();
    assert!(
        ri_rw
            .entry_verdict(
                &dig_empty,
                b"",
                drop_name.as_slice(),
                EntryKind::File,
                &mut sc
            )
            .is_none()
    );

    // 4. Synthetic mid-base rewind exercises rebuild_filters for both raw_rules (with i > 64) and UTF-8 meta.
    let mut mixed0 = Vec::new();
    mixed0.extend_from_slice(b"seed.tmp\n");
    mixed0.extend_from_slice(keep_rule.as_slice());
    let mut ig_rb = Ignore::empty();
    ig_rb.add_tiered(b"", BaseKind::UnderRoot, mixed0.as_slice(), Tier::Ignore);
    assert!(ig_rb.rules.len() == 1 && ig_rb.raw_rules.len() == 1 && ig_rb.max_tier() == 3);
    ig_rb.add_tiered("", BaseKind::UnderRoot, bulk, Tier::FdIgnore);
    assert!(ig_rb.rules.len() == 71 && ig_rb.max_tier() == 5);
    ig_rb.rewind((1, 0));
    assert!(ig_rb.rules.is_empty() && ig_rb.raw_rules.len() == 1 && ig_rb.max_tier() == 3);
    let mut ig_rb_u = Ignore::empty();
    ig_rb_u.add_tiered("", BaseKind::UnderRoot, "a.tmp\nb.tmp\n", Tier::Gitignore);
    ig_rb_u.add_tiered("", BaseKind::UnderRoot, "c.tmp\n", Tier::FdIgnore);
    assert!(ig_rb_u.max_tier() == 5);
    ig_rb_u.rewind((1, 1));
    assert!(ig_rb_u.rules.len() == 1 && ig_rb_u.max_tier() == 2);
    ig_rb_u.rewind((0, 0));
    assert!(ig_rb_u.max_tier() == 0);
}

/// perf_w2_r2: sift_down_keys n=0..=3, qsort depth-0 fallback, and sort_raw_items
#[test]
fn perf_w2_r2_sift_down_keys_n_0_3_qsort_depth_0_fallback_and_sort_raw_items() {
    check_sift_case(&[], &[]);
    check_sift_case(&["only"], &[0]);
    check_sift_case(&["a", "b"], &[0, 1]);
    check_sift_case(&["b", "a"], &[1, 0]);
    check_sift_case(&["eq", "eq"], &[0, 1]);
    check_sift_case(&["a", "b", "c"], &[0, 1, 2]);
    check_sift_case(&["a", "c", "b"], &[0, 2, 1]);
    check_sift_case(&["b", "a", "c"], &[1, 0, 2]);
    check_sift_case(&["b", "c", "a"], &[2, 0, 1]);
    check_sift_case(&["c", "a", "b"], &[1, 2, 0]);
    check_sift_case(&["c", "b", "a"], &[2, 1, 0]);
    check_sift_case(&["b", "a", "a"], &[1, 2, 0]);
    check_sift_case(&["a", "b", "a"], &[0, 2, 1]);
    check_sift_case(&["a", "a", "a"], &[0, 1, 2]);

    // Quicksort without any depth left gives up on more than 20 keys, and heapsort finishes.
    let vals: Vec<String> = (0..21u8)
        .map(|i| format!("samepfx_{}", char::from(117 - i / 3)))
        .collect();
    let vals: Vec<&str> = vals.iter().map(String::as_str).collect();
    let (slab, mut items, mut keys) = items_of(&vals);
    let order = KeyOrder {
        slab: &slab,
        items: &items,
    };
    assert!(!order.quicksort(&mut keys, 0));
    order.heapsort(&mut keys);
    assert!(keys.windows(2).all(|pair| order.lt(pair[0], pair[1])));
    sort_raw_items(&slab, &mut items);
    for (item, key) in items.iter().zip(&keys) {
        assert_eq!(item.ino, u64::from(key.idx));
    }
}

#[track_caller]
fn check_skip_closed(p: &str, probe: u8, want: usize) {
    let p = p.as_bytes();
    assert_eq!(skip_class(p, 0, p.len()), want);
    let step = match_class(p, 0, p.len(), probe, CaseMode::Sensitive, false);
    assert!(step == ClassStep::Matched { next: want });
}

/// perf_w2_r2: skip_class parity on dash-bracket and POSIX-class cases
#[test]
fn perf_w2_r2_skip_class_parity_on_dash_bracket_and_posix_class_cases() {
    // **/a/[0-[:alpha:]/b]: range endpoint `[` closes the class at index 16 (next 17), before `/b]`.
    let pat = "**/a/[0-[:alpha:]/b]";
    assert!(skip_class(pat.as_bytes(), 5, pat.len()) == 17);
    assert!(pat_seg_end(pat.as_bytes(), 5) == 17);
    assert!(pat_leaf_start(pat.as_bytes(), 0) == 18);
    assert!(glob_at_bytes(pat, b"x/a/5/b]", CaseMode::Sensitive));
    assert!(!glob_at_bytes(pat, b"x/a/5/b", CaseMode::Sensitive));
    assert!(!glob_at_bytes(pat, b"x/a/5", CaseMode::Sensitive));
    let g = Glob::parse(pat);
    assert!(g.matches("x/a/5/b]", EntryKind::File));
    assert!(!g.matches("x/a/5/b", EntryKind::File));
    assert!(!g.matches("x/a/5", EntryKind::File));
    let mut ig = Ignore::empty();
    ig.add("", "[0-[:alpha:]/b]\n");
    assert!(ig.verdict("5/b]", EntryKind::File) == Some(true));
    assert!(ig.verdict("sub/5/b]", EntryKind::File).is_none());
    assert!(ig.verdict("5/b", EntryKind::File).is_none());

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
    assert!(skip_class(b"[a-\\]]", 0, 6) == 6);
    assert!(match_class(b"[a-\\]]", 0, 6, 97, CaseMode::Sensitive, false) == ClassStep::NoMatch);
    assert!(skip_class(b"[a-\\\\]", 0, 6) == 6);
    assert!(match_class(b"[a-\\\\]", 0, 6, 97, CaseMode::Sensitive, false) == ClassStep::NoMatch);
    // Unclosed classes return open + 1 and ClassStep.Literal.
    let unclosed: Vec<&str> = vec!["[a-\\", "[a-", "[0-["];
    for path in &unclosed {
        let u = path;
        assert!(skip_class(u.as_bytes(), 0, u.len()) == 1);
        assert!(
            match_class(u.as_bytes(), 0, u.len(), 97, CaseMode::Sensitive, false)
                == ClassStep::Literal
        );
    }
}

/// perf_w2_r2: list_dir_linux_chunk malformed framing and boundary records
#[test]
fn perf_w2_r2_list_dir_linux_chunk_malformed_framing_and_boundary_records() {
    let dir = open_dir("/");
    let decode = |cfg, buf: &[u8], filled| {
        let (mut names, mut items) = (Vec::new(), Vec::new());
        let mut lister = Lister::new(&dir, cfg, |_: &[u8]| true, &mut names, &mut items);
        let result = lister.add_chunk(buf, filled, &LINUX_DIRENT);
        let dots = lister.dots;
        result.map(|()| (dots, names, items))
    };
    let cfg = RawListConfig {
        sort_entries: false,
        ..Default::default()
    };
    for (record, filled) in [
        (make_linux_dirent(1, 21, 8, &[97, 0]), 22),
        (make_linux_dirent(1, 20, 8, &[97, 0]), 20),
        (make_linux_dirent(1, 19, 8, &[97, 0]), 21),
        (make_linux_dirent(1, 20, 8, &[97, 0]), 21),
        (make_linux_dirent(1, 24, 8, &[97, 0, 0]), 22),
        (make_linux_dirent(1, 21, 8, &[0, 0]), 21),
        (make_linux_dirent(1, 21, 4, &[46, 46]), 21),
        (make_linux_dirent(1, 24, 8, &[97, 98, 99, 100, 101]), 24),
    ] {
        assert_eq!(
            decode(cfg, &record, filled).err(),
            Some(Errno(libc::EINVAL))
        );
    }
    assert!(decode(cfg, &[], 0).is_ok());

    // The shortest "." and ".." are skipped, "a" is listed, and ".ignore" is recorded.
    let chunk = [
        make_linux_dirent(1, 21, 4, b".\0"),
        make_linux_dirent(2, 22, 4, b"..\0"),
        make_linux_dirent(42, 21, 8, b"a\0"),
        make_linux_dirent(7, 27, 8, b".ignore\0"),
    ]
    .concat();
    let cfg_hide = RawListConfig {
        drop_hidden: true,
        ..cfg
    };
    let (dots, names, items) = decode(cfg_hide, &chunk, chunk.len()).unwrap();
    assert!(dots.has_ignore);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].ino, 42);
    assert_eq!(items[0].kind, FileKind::File);
    assert_eq!(items[0].name(&names), b"a");
}

fn items_of(vals: &[&str]) -> (Vec<u8>, Vec<RawDirItem>, Vec<SortKey>) {
    let mut slab = Vec::new();
    let mut items = Vec::new();
    let mut keys = Vec::new();
    for (i, val) in vals.iter().enumerate() {
        items.push(RawDirItem {
            off: slab.len() as u32,
            len: val.len() as u32,
            kind: FileKind::File,
            ino: i as u64,
            meta: BulkMeta::none(),
        });
        slab.extend_from_slice(val.as_bytes());
        keys.push(SortKey {
            prefix: prefix_be8(val.as_bytes()),
            idx: i as u32,
        });
    }
    (slab, items, keys)
}
fn children(tickets: std::ops::Range<u32>) -> Vec<DirJob> {
    let parent = root_job("/r");
    tickets
        .enumerate()
        .map(|(ord, ticket)| {
            parent.child(
                ticket,
                ord as u32,
                format!("k{ord}").as_bytes(),
                1,
                0,
                false,
            )
        })
        .collect()
}
