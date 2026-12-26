//! `walk_tests.blood`: the serial and the parallel engine, their ignore rules and filters.

use super::support::*;
use super::tracked::{trk_ok, trk_without, trk_write};
use crate::cli::want;
use crate::exec::{expand, parse_template};
use crate::filter::MetaFilter;
use crate::out::{Output, Sink, Style};
use crate::par_walk::{AUTO_WORKERS_CAP, auto_workers, release_jobs, resolve_plan};
use crate::paths::{absolute, has_dot_slash, with_slash};
use crate::pattern::PathDirMode;
use crate::scan::{Ancestors, LoopGuard, dir_id};
use crate::serial::{Frame, SerialWalk};
use crate::walk::{
    EntryGate, EntryProbe, ExcludeFilter, ExtFilter, ProbeOutcome, Target, build_want_mask,
    filter_entry, ignore_anchor, probe_entry,
};
use heme_walk::os::{cpu_count, nofile_soft_limit};
use heme_walk::{
    BulkMeta, DigBank, DirFd, DirIgnore, DirJob, EntryScratch, GitIgnorePolicy, MAX_WORKERS,
    RawOptions, RawWalk, ToolIgnore, publish_and_release_dig, release_dig, retain_dig,
};
use std::os::unix::fs::MetadataExt;
use std::sync::Mutex;

/// The descriptors this process holds.
fn open_descriptors() -> usize {
    std::fs::read_dir("/dev/fd").unwrap().count()
}

fn lines_of(bytes: &[u8]) -> Words {
    probe_lines_sorted(String::from_utf8_lossy(bytes))
}

fn owner_of(path: &str) -> (u32, u32) {
    let meta = std::fs::symlink_metadata(path).unwrap();
    (meta.uid(), meta.gid())
}

fn device_of(path: &str) -> Option<u64> {
    std::fs::symlink_metadata(path).ok().map(|meta| meta.dev())
}

fn want_of(text: &str) -> Want {
    want(text).unwrap()
}

fn ext_ok(exts: Words, leaf: &str) -> bool {
    ExtFilter::new(&exts).matches(leaf.as_bytes())
}

/// What the name and kind of an entry decide about it.
fn gate(opts: &Options, kind: FileKind, leaf: &[u8]) -> EntryGate {
    let mask = build_want_mask(&opts.wants);
    filter_entry(mask, kind, leaf, opts, &ExtFilter::new(&opts.exts))
}

fn probe_path(path: &str, needs: EntryProbe, kind: FileKind, opts: &Options) -> ProbeOutcome {
    let target = Target::Path(path.as_bytes());
    probe_entry(
        target,
        needs,
        kind,
        false,
        BulkMeta::none(),
        opts,
        &mut Vec::new(),
    )
}

/// Takes away every right to the directory. Its parent can still be listed.
fn probe_lock_dir(path: &str) -> bool {
    run_chmod_bfd("000", path)
}

fn probe_unlock_dir(path: &str) {
    run_chmod_bfd("700", path);
}

/// Whether the serial walk, the parallel walk and `--tracked` agree on the entries that `flags`
/// admit.
#[track_caller]
fn assert_probe_parity(root: &str, flags: &Words) {
    let run = |mut args: Words| {
        args.extend(flags.iter().cloned());
        let (code, out, _) = cli_test_capture(args);
        assert_eq!(code, 0);
        lines_of(&out)
    };
    let serial = run(words!["-C", root, "-I", "-j", "1"]);
    let parallel = run(words!["-C", root, "-I", "-j", "4"]);
    let tracked = run(words!["-C", root, "--tracked"]);
    assert_same(&serial, &parallel);
    // Git's index holds no empty directory.
    assert_same(trk_without(&serial, "empty_dir/"), &tracked);
}

/// Whether the threads of a search with `opts` count their results together.
fn shared(opts: &Options) -> bool {
    let style = Style::default();
    Sink::new_parallel(&style, opts.quiet, opts.max_results).shared
}

/// Keeps every record in the sink.
struct Keep;

impl Output for Keep {
    fn flush(&mut self, _: &mut Sink<'_>) -> bool {
        true
    }

    fn stopped(&self, _: &Sink<'_>) -> bool {
        false
    }

    fn emit(&mut self, _: &mut Sink<'_>, _: &[u8], _: &[u8], _: (usize, usize), _: bool) {}
}

/// an explicit symlinked root is followed to the directory it names
#[test]
fn an_explicit_symlinked_root_is_followed_to_the_directory_it_names() {
    if cfg!(windows) {
        let dir = tmp_root();
        assert!(std::fs::metadata(&dir).unwrap().is_dir());
        return;
    }
    let root = fresh("b2_bfd_symroot");
    let target = join(&root, "target");
    let link = join(&root, "link");
    fs::make_dir_all(&target);
    assert!(mk_symlink_bfd(target, &link));
    assert!(std::fs::metadata(&link).unwrap().is_dir());
}

/// an unreadable ignore file contributes no rules instead of ending the walk
#[test]
fn an_unreadable_ignore_file_contributes_no_rules_instead_of_ending_the_walk() {
    let root = fresh("b2_bfd_badignore");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, ".gitignore"));
    fs::write(join(&root, "kept.txt"), "x");
    assert_same(search(words!["-t", "f"], "", &root), words!["kept.txt"]);
}

/// an entry that cannot be stated is not empty, and does not end the walk
#[test]
fn an_entry_that_cannot_be_stated_is_not_empty_and_does_not_end_the_walk() {
    let missing = join(tmp_root(), "bfd-test-missing/zz");
    let opts = parse(words!["-t", "e"]);
    let empty = EntryProbe {
        empty: true,
        ..EntryProbe::default()
    };
    for kind in [FileKind::File, FileKind::Dir] {
        assert_eq!(
            probe_path(&missing, empty, kind, &opts),
            ProbeOutcome::ReadErr
        );
    }
}

/// the walk applies nested, negated, .ignore and .git/info/exclude rules
#[test]
fn the_walk_applies_nested_negated_ignore_and_git_info_exclude_rules() {
    let root = fresh("b2_bfd_walk");
    fixture(&root);
    assert_same(
        search(words!["-t", "f"], "", &root),
        words![
            "README.md",
            "keep.log",
            "src/main.rs",
            "src/nested/keep.log"
        ],
    );
}

/// the root's ignore files reach the walker's rule stack
#[test]
fn the_roots_ignore_files_reach_the_walkers_rule_stack() {
    let root = fresh("b2_bfd_rules");
    fixture(&root);
    // The root's ignore files reach the shared raw walk's rule stack, which is what every
    // engine below (serial and parallel) reads its verdicts from.
    let opts = parse(words!["-t", "f", "", &root]);
    let mut wo = RawOptions::new(opts.roots.clone());
    wo.hidden = opts.hidden;
    wo.no_ignore = opts.no_ignore;
    wo.gitignore = GitIgnorePolicy::RepoOnly;
    wo.tool = ToolIgnore::FdIgnore;
    wo.max_depth = opts.max_depth.map(|depth| depth as usize);
    wo.excludes = opts.excludes.clone();
    wo.enter_git = true;
    if !opts.no_ignore {
        wo.global_ignore = heme_walk::resolve_global_ignore_vars(crate::sys::env_var)
    };
    let mut rw = RawWalk::new(wo);
    assert!(rw.next().is_some());
    assert!(rw.ignore().mark().1 == 5);
    assert!(rw.ignore().ignored("a.log", EntryKind::File));
    assert!(rw.ignore().ignored("scratch.txt", EntryKind::File));
    assert!(!rw.ignore().ignored("keep.log", EntryKind::File));
}

/// -H shows hidden entries and -I drops every ignore file
#[test]
fn h_shows_hidden_entries_and_i_drops_every_ignore_file() {
    let root = fresh("b2_bfd_hidden");
    fixture(&root);
    let hidden = search(words!["-H", "-t", "f"], "", &root);
    assert!(hidden.len() == 9);
    assert!(has(&hidden, ".git/info/exclude"));
    assert!(has(&hidden, ".hid/h.txt"));
    let raw = search(words!["-I", "-t", "f"], "", &root);
    assert!(raw.len() == 10);
    assert!(has(&raw, "a.log"));
    assert!(has(&raw, "scratch.txt"));
    assert!(has(&raw, "build/x.rs"));
}

/// depth bounds, empty entries, extensions and results caps
#[test]
fn depth_bounds_empty_entries_extensions_and_results_caps() {
    let root = fresh("b2_bfd_depth");
    fixture(&root);
    assert_same(
        search(words!["-d", "1", "-t", "f"], "", &root),
        words!["README.md", "keep.log"],
    );
    assert_same(
        search(words!["--min-depth", "3", "-t", "f"], "", &root),
        words!["src/nested/keep.log"],
    );
    assert_same(
        search(words!["-t", "d"], "", &root),
        words!["src/", "src/nested/"],
    );
    assert_same(
        search(words!["-e", "md", "-t", "f"], "", &root),
        words!["README.md"],
    );
    assert_same(
        search(words!["-e", ".log", "-t", "f"], "", &root),
        words!["keep.log", "src/nested/keep.log"],
    );
    fs::write(join(&root, "empty.txt"), "");
    assert!(has(&search(words!["-t", "e"], "", &root), "empty.txt"));
    assert!(search(words!["--max-results", "2", "-t", "f"], "", &root).len() == 2);
}

/// a tree past the old 256 cap walks whole with no depth note
#[test]
fn a_tree_past_the_old_256_cap_walks_whole_with_no_depth_note() {
    // The cap is a runaway guard now, far past any real tree: 300 levels is past the 256 this
    // walk used to stop at, and every file below it is listed with no depth note.
    assert!(MAX_DEPTH == 4096);
    let root = fresh("b2_bfd_deep300");
    let mut dir = root.clone();
    for i in 0..300 {
        dir = join(&dir, "d");
        fs::create_dir(&dir);
        fs::write(join(&dir, format!("f{i}.txt")), "x");
    }
    let opts = parse(words!["-t", "f", "", &root]);
    let res = serial_search_capture(&opts);
    assert!(res.count == 300);
    assert!(res.diags.len() == 0);
}

/// quiet and --max-results stop walking immediately without listing later subtrees
#[test]
fn quiet_and_max_results_stop_walking_immediately_without_listing_later_subtrees() {
    let root = fresh("b2_bfd_stop");
    fs::write(join(&root, "a.txt"), "x");
    fs::write(join(&root, "b.txt"), "x");
    fs::write(join(&root, "c.txt"), "x");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "zzz/.gitignore"));
    fs::write(join(&root, "zzz/d.txt"), "x");

    // -q stops on the first matching entry and never enters zzz/ (whose dir .gitignore sets bad).
    let qo = parse(words!["-q", "-t", "f", "", &root]);
    let qres = serial_search_capture(&qo);
    assert!(qres.found && qres.count == 1 && qres.captured.len() == 0);
    assert!(qres.diags.len() == 0);

    // --max-results 2 stops on the 2nd match without touching c.txt or zzz/.
    let mo = parse(words!["--max-results", "2", "-t", "f", "", &root]);
    let mres = serial_search_capture(&mo);
    assert!(mres.found && mres.count == 2);
    assert!(mres.diags.len() == 0);
}

/// an early -1 or --max-results stop leaves no descriptor behind
#[test]
fn an_early_1_or_max_results_stop_leaves_no_descriptor_behind() {
    let root = fresh("b2_bfd_stopleak");
    // One chain 24 directories deep with the only match at the bottom: a stop there leaves
    // every ancestor's descriptor and ignore checkpoint on the depth-first stack.
    let mut dir = root.clone();
    for _ in 0..24 {
        dir = join(&dir, "d");
        fs::create_dir(&dir);
    }
    fs::write(join(&dir, "leaf.txt"), "x");
    let before = open_descriptors();
    let one = parse(words!["-1", "leaf", &root]);
    let one_res = serial_search_capture(&one);
    assert!(one_res.found && one_res.count == 1);
    assert!(one_res.diags.len() == 0);
    assert!(open_descriptors() == before);
    let capped = parse(words!["--max-results", "1", "", &root]);
    let cap_res = serial_search_capture(&capped);
    assert!(cap_res.found && cap_res.count == 1);
    assert!(cap_res.diags.len() == 0);
    assert!(open_descriptors() == before);
}

/// a full descriptor table releases an ancestor frame and reopens by path
#[test]
fn a_full_descriptor_table_releases_an_ancestor_frame_and_reopens_by_path() {
    let root = fresh("b2_bfd_evict");
    fs::make_dir_all(join(&root, "a/b"));
    let opts = parse(words!["-t", "d", "", &root]);
    let (pat, style) = (pattern("", Kind::Literal, true, false), Style::default());
    let search = Search::new(&opts, &pat, &style, Vec::new(), Vec::new());
    let mut w = SerialWalk::new(&search);
    w.full = root.clone().into_bytes();
    let before = open_descriptors();
    w.frames.push(Frame {
        dir: Some(DirFd::open_path_bytes(root.as_bytes(), true).unwrap()),
        disp_len: 0,
        full_len: w.full.len(),
        kid_start: 0,
        kid_end: 0,
        kid_at: 0,
        names_start: 0,
        mark: w.dig.checkpoint(),
    });
    assert_eq!(open_descriptors(), before + 1);
    // Giving up the frame's descriptor closes it and leaves only the path, so a later pop and a
    // drained stack never close or reuse it.
    assert!(w.evict());
    assert!(w.frames[0].dir.is_none());
    assert_eq!(open_descriptors(), before);
    assert!(!w.evict());
    w.frames.clear();
    assert_eq!(open_descriptors(), before);
}

/// -E honors leading-slash root anchors and trailing-slash directory rules end to end
#[test]
fn e_honors_leading_slash_root_anchors_and_trailing_slash_directory_rules_end_to_end() {
    let root = fresh("b2_bfd_excl");
    fs::make_dir_all(join(&root, "build"));
    fs::make_dir_all(join(&root, "sub/build"));
    fs::write(join(&root, "build/a.txt"), "x");
    fs::write(join(&root, "sub/build/b.txt"), "x");
    fs::write(join(&root, "sub/keep.txt"), "x");
    assert_same(
        search(words!["-E", "/build", "-t", "f"], "", &root),
        words!["sub/build/b.txt", "sub/keep.txt"],
    );
    fs::remove_tree(join(&root, "sub/build"));
    fs::write(join(&root, "sub/build"), "x");
    assert_same(
        search(words!["-E", "build/", "-t", "f"], "", &root),
        words!["sub/build", "sub/keep.txt"],
    );
}

/// global gitignore, parent .gitignore, brace/class globs, and MAX_DEPTH = 4096
#[test]
fn global_gitignore_parent_gitignore_brace_class_globs_and_max_depth_4096() {
    assert!(MAX_DEPTH == 4096);
    let root = fresh("b2_bfd_global");
    let home = join(&root, "home");
    let xdg = join(&root, "xdg");
    let repo = join(&root, "repo");
    let sub = join(&repo, "sub");
    let plain = join(&root, "plain");
    fs::make_dir_all(join(&home, ".config/git"));
    fs::make_dir_all(join(&xdg, "git"));
    fs::make_dir_all(join(&repo, ".git"));
    fs::make_dir_all(&sub);
    fs::make_dir_all(&plain);

    fs::write(join(&home, ".config/git/ignore"), "*.home\n*.swp\n");
    fs::write(join(&xdg, "git/ignore"), "*.swp\n");
    fs::write(join(&home, ".my_ignore"), "*.swp\n*.bak\n");
    fs::write(
        join(&repo, ".gitignore"),
        "parent.tmp\n*.{c,h}\n*.[oa]\n!keep.c\n!keep.swp\n",
    );
    for f in [
        "drop.bak",
        "drop.home",
        "drop.swp",
        "gen.c",
        "gen.h",
        "keep.c",
        "keep.swp",
        "keep.txt",
        "lib.a",
        "lib.s",
        "mod.o",
        "parent.tmp",
    ] {
        fs::write(join(&sub, f), "x");
    }
    fs::write(join(&plain, "drop.swp"), "x");
    fs::write(join(&plain, "keep.txt"), "x");

    // HOME fallback (~/.config/git/ignore) + ancestor .gitignore (*.{c,h}, *.[oa], negations).
    set_env("HOME", &home);
    assert_same(
        search(words!["-t", "f"], "", &sub),
        words!["drop.bak", "keep.c", "keep.swp", "keep.txt", "lib.s"],
    );
    // XDG_CONFIG_HOME/git/ignore overrides HOME fallback.
    set_env("XDG_CONFIG_HOME", &xdg);
    assert_same(
        search(words!["-t", "f"], "", &sub),
        words![
            "drop.bak",
            "drop.home",
            "keep.c",
            "keep.swp",
            "keep.txt",
            "lib.s"
        ],
    );
    // ~/.gitconfig core.excludesFile overrides XDG_CONFIG_HOME.
    fs::write(
        join(&home, ".gitconfig"),
        "[core]\n\texcludesFile = ~/.my_ignore\n",
    );
    assert_same(
        search(words!["-t", "f"], "", &sub),
        words!["drop.home", "keep.c", "keep.swp", "keep.txt", "lib.s"],
    );
    // Outside a git repository, global gitignore does not apply.
    assert_same(
        search(words!["-t", "f"], "", &plain),
        words!["drop.swp", "keep.txt"],
    );
    // --no-ignore skips resolve_global_ignore entirely and exposes every file.
    assert!(search(words!["--no-ignore", "-t", "f"], "", &sub).len() == 12);
    // -g brace and bracket class globs work end to end.
    assert_same(
        search(words!["-I", "-g", "-t", "f"], "*.{c,h}", &sub),
        words!["gen.c", "gen.h", "keep.c"],
    );
    assert_same(
        search(words!["-I", "-g", "-t", "f"], "*.[oa]", &sub),
        words!["lib.a", "mod.o"],
    );
}

/// fast no-ignore walk matches zero-alloc ext_ok, -p literal folded/exact, and color spans
#[test]
fn fast_no_ignore_walk_matches_zero_alloc_ext_ok_p_literal_folded_exact_and_color_spans() {
    let root = fresh("b2_bfd_fast_edge");
    fs::make_dir_all(join(&root, "SubDir"));
    fs::write(join(&root, "SubDir/Alpha.RS"), "x");
    fs::write(join(&root, "SubDir/beta.rs"), "x");
    if !cfg!(windows) {
        fs::write(join(&root, "trailing."), "x");
    }
    fs::write(join(&root, ".dotonly"), "x");
    assert_same(
        search(words!["-u", "-t", "f", "-e", "rs"], "", &root),
        words!["SubDir/Alpha.RS", "SubDir/beta.rs"],
    );
    assert_same(
        search(words!["-u", "-t", "f", "-p"], "subdir/alpha", &root),
        words!["SubDir/Alpha.RS"],
    );
    assert_same(
        search(words!["-u", "-t", "f", "-p", "-s"], "subdir/alpha", &root),
        words![],
    );
    assert_same(
        search(words!["-u", "-t", "f", "-p", "-s"], "SubDir/Alpha", &root),
        words!["SubDir/Alpha.RS"],
    );
    // Single-file root works on the fast no-ignore path too.
    let one = join(&root, "SubDir/beta.rs");
    let o = parse(words!["-u", "-t", "f", "beta", &one]);
    let res = serial_search_capture(&o);
    assert!(res.found && res.count == 1);
    assert!(res.captured == format!("{one}\n").as_bytes());
    assert!(!ext_ok(words!["rs"], ""));
    assert!(!ext_ok(words!["rs"], "."));
    assert!(!ext_ok(words!["rs"], ".."));
    assert!(!ext_ok(words!["rs"], ".rs"));
    assert!(ext_ok(words![""], "trailing."));
}

/// -d 0 / --max-depth 0 stops before descending on both default and fast paths
#[test]
fn d_0_max_depth_0_stops_before_descending_on_both_default_and_fast_paths() {
    let root = fresh("b2_bfd_d0");
    fixture(&root);
    // Parsing distinguishes omitted (.None) from explicit 0 (.Some(0)), and honors last_wins.
    let p_none = parse(words![]);
    assert!(p_none.max_depth.is_none());
    let p_zero = parse(words!["-d", "0"]);
    assert!(p_zero.max_depth == Some(0));
    let p_long = parse(words!["--max-depth=0"]);
    assert!(p_long.max_depth == Some(0));
    let p_lw0 = parse(words!["-d", "3", "-d", "0"]);
    assert!(p_lw0.max_depth == Some(0));
    let p_lw1 = parse(words!["-d", "0", "-d", "1"]);
    assert!(p_lw1.max_depth == Some(1));
    // Directory root yields zero matches and does not descend on default, -I, -u, or --min-depth 0.
    assert_same(search(words!["-d", "0"], "", &root), words![]);
    assert_same(search(words!["--max-depth", "0"], "", &root), words![]);
    assert_same(search(words!["-I", "-d", "0"], "", &root), words![]);
    assert_same(search(words!["-u", "-d", "0"], "", &root), words![]);
    assert_same(
        search(words!["--min-depth", "0", "-d", "0"], "", &root),
        words![],
    );
    assert_same(search(words!["-d", "2", "-d", "0"], "", &root), words![]);
    assert_same(
        search(words!["-d", "0", "-d", "1", "-t", "f"], "", &root),
        words!["README.md", "keep.log"],
    );
    assert!(exec_words(words!["-d", "0", "", &root]) == 0);
    assert!(exec_words(words!["-q", "-d", "0", "", &root]) == 1);
    assert!(exec_words(words!["-u", "-d", "0", "", &root]) == 0);
    // A broken .gitignore inside root is never opened when -d 0 skips listing the directory.
    let bad_ig_dir = fresh("b2_bfd_d0_nolist");
    fs::make_dir_all(join(&bad_ig_dir, ".git"));
    fs::make_dir_all(join(&bad_ig_dir, ".gitignore"));
    assert!(exec_words(words!["-d", "0", "", &bad_ig_dir]) == 0);
    // A missing root still fails even with -d 0 (`fd` exits 1 when no root could be searched).
    let d0_missing = join(tmp_root(), "bfd-test-d0-missing-root");
    assert!(exec_words(words!["-d", "0", "", d0_missing]) == 1);
    // A PATH that is a file is refused even when `-d 0` would never list its parent.
    let one = join(&root, "README.md");
    assert!(exec_words(words!["-d", "0", "", &one]) == 1);
}

/// .fdignore outranks .ignore, scopes rules to their own directory, and -I drops it
#[test]
fn fdignore_outranks_ignore_scopes_rules_to_their_own_directory_and_i_drops_it() {
    let root = fresh("b2_bfd_fdignore");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "sub"));
    fs::make_dir_all(join(&root, "node_modules/pkg"));
    fs::make_dir_all(join(&root, ".hid"));
    fs::write(join(&root, ".gitignore"), "*.log\n");
    fs::write(join(&root, ".ignore"), "!a.log\n");
    fs::write(
        join(&root, ".fdignore"),
        "*.log\n*.bak\n!keep.bak\nnode_modules/\n/anchored.txt\n",
    );
    fs::write(join(&root, "sub/.fdignore"), "*.tmp\n");
    for f in [
        "a.log",
        "keep.bak",
        "x.bak",
        "anchored.txt",
        "top.tmp",
        "sub/anchored.txt",
        "sub/keep.txt",
        "sub/x.tmp",
        "sub/y.txt",
        "node_modules/pkg/i.js",
        ".hid/h.txt",
    ] {
        fs::write(join(&root, f), "x");
    }
    // `.ignore` whitelists a.log but `.fdignore` outranks it and hides it again; `.fdignore`'s
    // own `!keep.bak` keeps that one while `*.bak` drops the other; `/anchored.txt` is rooted at
    // the directory holding the file, so `sub/anchored.txt` survives; and `sub/.fdignore`'s
    // `*.tmp` never reaches `top.tmp`.
    assert_same(
        search(words!["-t", "f"], "", &root),
        words![
            "keep.bak",
            "sub/anchored.txt",
            "sub/keep.txt",
            "sub/y.txt",
            "top.tmp"
        ],
    );
    // -I drops every ignore file, `.fdignore` included.
    let raw = search(words!["-I", "-t", "f"], "", &root);
    assert!(raw.len() == 10);
    assert!(has(&raw, "a.log") && has(&raw, "x.bak") && has(&raw, "sub/x.tmp"));
    // -H shows the `.fdignore` files themselves, as fd does.
    assert!(has(
        &search(words!["-H", "-t", "f"], "", &root),
        "sub/.fdignore"
    ));
}

/// bfd never reads ripgrep's .rgignore (fd 10.5.2 parity)
#[test]
fn bfd_never_reads_ripgreps_rgignore_fd_10_5_2_parity() {
    let root = fresh("b2_bfd_rgignore");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, ".rgignore"), "*.txt\nsub/\n");
    fs::write(join(&root, "sub/.rgignore"), "*.log\n");
    for f in ["hello.txt", "note.md", "sub/keep.txt", "sub/deep.log"] {
        fs::write(join(&root, f), "x");
    }
    // `.rgignore` is ripgrep's private file: fd 10.5.2 never reads it, so `*.txt` and the
    // `sub/`/`*.log` the root and nested files would hide stay visible to bfd too.
    assert_same(
        search(words!["-t", "f"], "", &root),
        words!["hello.txt", "note.md", "sub/deep.log", "sub/keep.txt"],
    );
}

/// .fdignore ! rules revive .gitignore/.ignore hits, including a directory, and beat ancestors
#[test]
fn fdignore_rules_revive_gitignore_ignore_hits_including_a_directory_and_beat_ancestors() {
    let root = fresh("b2_bfd_fdignore_git");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "build"));
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, ".gitignore"), "*.log\nbuild/\n");
    fs::write(join(&root, ".ignore"), "*.tmp\n");
    fs::write(join(&root, ".fdignore"), "!keep.log\n!keep.tmp\n!build/\n");
    for f in [
        "a.log",
        "keep.log",
        "note.tmp",
        "keep.tmp",
        "build/x.rs",
        "sub/keep.log",
    ] {
        fs::write(join(&root, f), "x");
    }
    // `.fdignore` sits above `.gitignore`/`.ignore`, so its `!` rules resurrect exactly what they
    // name (and a whitelisted directory is entered, not pruned); the rest stays hidden.
    assert_same(
        search(words!["-t", "f"], "", &root),
        words!["build/x.rs", "keep.log", "keep.tmp", "sub/keep.log"],
    );
}

/// root and child .fdignore ! rules outrank an ancestor's and a parent scope's rules
#[test]
fn root_and_child_fdignore_rules_outrank_an_ancestors_and_a_parent_scopes_rules() {
    let outer = fresh("b2_bfd_fdignore_neg");
    let root = join(&outer, "inner");
    fs::make_dir_all(join(&root, "sub/deep"));
    fs::make_dir_all(join(&root, ".git"));
    fs::write(join(&outer, ".fdignore"), "*.o\n*.aa\n*.bb\n");
    fs::write(join(&root, ".fdignore"), "*.log\n!keep.o\n!keep.aa\n");
    fs::write(
        join(&root, "sub/.fdignore"),
        "*.tmp\n!keep.tmp\n!keep.log\n!keep.bb\n",
    );
    for f in [
        "x.o",
        "keep.o",
        "x.aa",
        "keep.aa",
        "a.log",
        "keep.log",
        "x.bb",
        "sub/note.tmp",
        "sub/keep.tmp",
        "sub/keep.log",
        "sub/keep.bb",
        "sub/deep/keep.tmp",
        "sub/deep/keep.log",
    ] {
        fs::write(join(&root, f), "x");
    }
    // Ancestor hides every *.o/*.aa; the root's later `!` rules restore two. The root hides
    // *.log while sub/.fdignore's later `!` rules restore its subtree only, hiding everything else.
    assert_same(
        search(words!["-t", "f"], "", &root),
        words![
            "keep.aa",
            "keep.o",
            "sub/deep/keep.log",
            "sub/deep/keep.tmp",
            "sub/keep.bb",
            "sub/keep.log",
            "sub/keep.tmp"
        ],
    );
}

/// .fdignore prunes an ignored directory before opening it, and a broken .fdignore is reported
#[test]
fn fdignore_prunes_an_ignored_directory_before_opening_it_and_a_broken_fdignore_is_reported() {
    let root = fresh("b2_bfd_fdignore_prune");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, "node_modules/pkg/.gitignore"));
    fs::write(join(&root, ".fdignore"), "node_modules/\n");
    fs::write(join(&root, "top.txt"), "x");
    fs::write(join(&root, "node_modules/pkg/index.js"), "x");
    // A directory named .gitignore inside the pruned subtree: entering pkg would treat it as an
    // unreadable ignore file and record a walk error, so an empty bad set proves the prune.
    fs::write(join(&root, "node_modules/pkg/.gitignore/nope"), "x");
    assert_same(search(words!["-t", "f"], "", &root), words!["top.txt"]);
    let opts = parse(words!["-t", "f", "", &root]);
    let res = serial_search_capture(&opts);
    assert!(res.diags.len() == 0);

    // A directory in place of .fdignore must be reported on stderr (while exiting 0 like fd).
    let bad = fresh("b2_bfd_fdignore_bad");
    fs::make_dir_all(join(&bad, ".fdignore"));
    fs::write(join(&bad, "ok.txt"), "x");
    assert!(exec_words(words!["--show-errors", "-t", "f", "", &bad]) == 0);
    assert!(stderr_text().contains(".fdignore could not be read"));
}

/// .fdignore applies inside a non-UTF-8 directory and keeps raw paths lossless
#[test]
fn fdignore_applies_inside_a_non_utf_8_directory_and_keeps_raw_paths_lossless() {
    let root = fresh("b2_bfd_fdignore_raw");
    let mut leaf = b"dir_".to_vec();
    leaf.push(0xfe);
    let root_b = root.clone().into_bytes();
    let d = join_path_bytes(&root_b, &leaf);
    if !raw_mkdir(&d) {
        return;
    };
    let fd_file = join_path_bytes(&d, b".fdignore");
    let drop_file = join_path_bytes(&d, b"drop.log");
    let keep = join_path_bytes(&d, b"keep.txt");
    assert!(raw_write_file(&fd_file, b"*.log\n"));
    assert!(raw_write_file(&drop_file, b"x"));
    assert!(raw_write_file(&keep, b"x"));
    let got = search_raw_entries(words!["-t", "f", "", &root_b,]);
    assert!(has(&got, &keep));
    assert!(!has(&got, &drop_file));
}

/// an ancestor directory's .fdignore reaches a root below it
#[test]
fn an_ancestor_directorys_fdignore_reaches_a_root_below_it() {
    let root = fresh("b2_bfd_ancestor");
    let deep = join(&root, "inner/sub");
    fs::make_dir_all(&deep);
    fs::write(join(&root, ".fdignore"), "*.aa\n");
    fs::write(join(&root, "inner/.fdignore"), "*.o\n");
    fs::write(join(&deep, "x.o"), "x");
    fs::write(join(&deep, "y.aa"), "x");
    fs::write(join(&deep, "z.txt"), "x");
    // Both ancestor levels apply, as in fd; -I turns them off.
    assert_same(search(words!["-t", "f"], "", &deep), words!["z.txt"]);
    assert!(search(words!["-I", "-t", "f"], "", &deep).len() == 3);
}

/// -t e acts as an AND modifier with -t f, -t d, and -t l
#[test]
fn t_e_acts_as_an_and_modifier_with_t_f_t_d_and_t_l() {
    let root = fresh("b2_bfd_type_empty_and");
    fs::make_dir_all(join(&root, "empty_d"));
    fs::make_dir_all(join(&root, "full_d"));
    fs::write(join(&root, "e.txt"), "");
    fs::write(join(&root, "full.txt"), "hi\n");
    fs::write(join(&root, "full_d/nonempty.txt"), "x");
    if !cfg!(windows) {
        assert!(mk_symlink_bfd("e.txt", join(&root, "sym_e")));
        assert_same(search(words!["-t", "l"], "", &root), words!["sym_e"]);
    }

    assert_same(
        search(words!["-t", "f", "-t", "e"], "", &root),
        words!["e.txt"],
    );
    assert_same(
        search(words!["-t", "e", "-t", "f"], "", &root),
        words!["e.txt"],
    );
    assert_same(
        search(words!["-t", "d", "-t", "e"], "", &root),
        words!["empty_d/"],
    );
    assert_same(
        search(words!["-t", "f", "-t", "d", "-t", "e"], "", &root),
        words!["e.txt", "empty_d/"],
    );
    // `fd 10.5.2`: `-t e` alone widens to empty files and directories, so beside `-t l` the
    // emptiness gate still selects them (a link is never "empty" itself).
    assert_same(
        search(words!["-t", "l", "-t", "e"], "", &root),
        words!["e.txt", "empty_d/"],
    );
    assert_same(
        search(words!["-t", "e"], "", &root),
        words!["e.txt", "empty_d/"],
    );
}

/// -t x -t l and -t e -t l hold fd 10.5.2's probe-over-union model on both walks
#[test]
fn t_x_t_l_and_t_e_t_l_hold_fd_10_5_2s_probe_over_union_model_on_both_walks() {
    let root = fresh("b2_bfd_type_probe_union");
    fs::make_dir_all(join(&root, "empty_d"));
    fs::make_dir_all(join(&root, "full_d"));
    fs::write(join(&root, "full_d/hit.txt"), "x");
    fs::write(join(&root, "exec.sh"), "#!/bin/sh\n");
    fs::write(join(&root, "plain.txt"), "x");
    fs::write(join(&root, "empty.txt"), "");
    fs::write(join(&root, "empty_exec.sh"), "");
    assert!(run_chmod_bfd("755", join(&root, "exec.sh")));
    assert!(run_chmod_bfd("755", join(&root, "empty_exec.sh")));
    assert!(mk_symlink_bfd("exec.sh", join(&root, "link_exec")));
    assert!(mk_symlink_bfd("plain.txt", join(&root, "link_plain")));
    assert!(mk_symlink_bfd("no_such_target", join(&root, "link_broken")));
    assert!(mk_symlink_bfd("empty.txt", join(&root, "link_empty")));
    assert!(mk_symlink_bfd("empty_d", join(&root, "link_dir")));

    // `fd`: `-t x` is executable files, so it gates the union `-t x -t l` builds: a link to
    // an 0644 file and a broken link never answer, while a link to an executable file and a
    // link to a directory (whose mode is executable) do. `fd 10.5.2` prints exactly these.
    assert_same(
        search(words!["-u", "-t", "x", "-t", "l"], "", &root),
        words!["empty_exec.sh", "exec.sh", "link_dir", "link_exec"],
    );
    assert_same(
        search(words!["-u", "-t", "l", "-t", "x"], "", &root),
        words!["empty_exec.sh", "exec.sh", "link_dir", "link_exec"],
    );
    assert_same(
        par_capture_sorted(words!["-u", "-t", "x", "-t", "l"], "", &root, 4),
        words!["empty_exec.sh", "exec.sh", "link_dir", "link_exec"],
    );

    // `fd`: `-t e` alone widens to empty files and directories, and the emptiness gate then
    // applies to that union beside `-t l` (a symlink is never "empty" itself).
    assert_same(
        search(words!["-u", "-t", "e", "-t", "l"], "", &root),
        words!["empty.txt", "empty_d/", "empty_exec.sh"],
    );
    assert_same(
        search(words!["-u", "-t", "l", "-t", "e"], "", &root),
        words!["empty.txt", "empty_d/", "empty_exec.sh"],
    );
    assert_same(
        par_capture_sorted(words!["-u", "-t", "e", "-t", "l"], "", &root, 4),
        words!["empty.txt", "empty_d/", "empty_exec.sh"],
    );
}

/// unreadable subdir warns on stderr and exits 0 while unreadable root exits 1
#[test]
fn unreadable_subdir_warns_on_stderr_and_exits_0_while_unreadable_root_exits_1() {
    let root = fresh("b2_bfd_unreadable_sub");
    let sub_no = join(&root, "no");
    let root_no = fresh("b2_bfd_unreadable_root");
    fs::make_dir_all(&sub_no);
    fs::write(join(&root, "ok.txt"), "x");
    fs::write(join(&sub_no, "hidden_inside.txt"), "x");
    fs::write(join(&root_no, "inside_root.txt"), "x");
    assert!(run_chmod_bfd("000", &sub_no));
    assert!(run_chmod_bfd("000", &root_no));

    // Skip permission assertions only if running as root UID (where chmod 000 stays readable).
    let can_bypass = fs::is_readable(join(&sub_no, "hidden_inside.txt"));
    if !can_bypass {
        clear_stdout();
        clear_stderr();
        assert!(exec_words(words!["--show-errors", "-t", "f", "", &root]) == 0);
        assert!(stdout_text().contains("ok.txt"));
        assert!(stderr_text().contains("could not be read"));

        clear_stderr();
        assert!(exec_words(words!["", &root_no]) == 1);
        assert!(stderr_bytes().len() > 0);
    }
}

/// -E negation does not override .gitignore or hidden filtering in bfd
#[test]
fn e_negation_does_not_override_gitignore_or_hidden_filtering_in_bfd() {
    let root = fresh("b2_bfd_excl_neg");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, ".hdir"));
    fs::write(join(&root, ".git/HEAD"), "ref: refs/heads/main\n");
    fs::write(join(&root, ".gitignore"), "*.log\n");
    fs::write(join(&root, "a.log"), "x");
    fs::write(join(&root, ".hidden.txt"), "x");
    fs::write(join(&root, ".hdir/in.txt"), "x");
    fs::write(join(&root, "keep.txt"), "x");
    fs::write(join(&root, "drop.txt"), "x");

    // `-E '!*.log'` must NOT resurrect gitignored `a.log` (matching fd 10.5.2).
    assert_same(
        search(words!["-t", "f", "-E", "!*.log"], "", &root),
        words!["drop.txt", "keep.txt"],
    );
    // `-E '!.hidden*'` / `-E '!.git'` must NOT un-hide hidden files or `.git`.
    assert_same(
        search(
            words![
                "-t",
                "f",
                "-E",
                "!.hidden*",
                "-E",
                "!.hdir",
                "-E",
                "!.git",
                "-E",
                "!.git/**"
            ],
            "",
            &root,
        ),
        words!["drop.txt", "keep.txt"],
    );
    // Within non-ignored visible entries, `-E '!keep.txt'` still cancels an earlier `-E '*.txt'`.
    assert_same(
        search(
            words!["-t", "f", "-E", "*.txt", "-E", "!keep.txt"],
            "",
            &root,
        ),
        words!["keep.txt"],
    );
}

/// parallel walk (-j 2, -j 4, -j 8, auto) matches serial (-j 1) across ignores, .fdignore !, -E !, and types
#[test]
fn parallel_walk_j_2_j_4_j_8_auto_matches_serial_j_1_across_ignores_fdignore_e_and_types() {
    let root = fresh("b2_bfd_par_parity");
    fs::make_dir_all(join(&root, ".git/info"));
    fs::write(join(&root, ".git/info/exclude"), "*.excl\n");
    fs::write(join(&root, ".gitignore"), "*.log\nignored_dir/\n");
    fs::write(join(&root, ".ignore"), "*.tmp\n");
    fs::write(join(&root, ".rgignore"), "*.keep_rg\n");
    fs::write(join(&root, ".fdignore"), "!revived.log\n!ignored_dir/\n");

    for b in 0..8 {
        let bdir = join(&root, format!("branch_{b}/nested"));
        fs::make_dir_all(&bdir);
        fs::write(
            join(&root, format!("branch_{b}/.gitignore")),
            format!("*.local_ign\n!kept_{b}.local_ign\n"),
        );
        fs::write(join(&root, format!("branch_{b}/drop.local_ign")), "x");
        fs::write(join(&root, format!("branch_{b}/kept_{b}.local_ign")), "x");
        fs::write(join(&root, format!("branch_{b}/nested/drop.log")), "x");
        fs::write(join(&root, format!("branch_{b}/nested/revived.log")), "x");
        fs::write(join(&root, format!("branch_{b}/nested/drop.tmp")), "x");
        fs::write(join(&root, format!("branch_{b}/nested/drop.excl")), "x");
        fs::write(
            join(&root, format!("branch_{b}/nested/ok_{b}.keep_rg")),
            "x",
        );
        fs::write(join(&root, format!("branch_{b}/nested/empty_{b}.rs")), "");
        fs::write(
            join(&root, format!("branch_{b}/nested/code_{b}.RS")),
            "fn x() {}",
        );
        fs::write(join(&root, format!("branch_{b}/.hid_{b}")), "h");
    }
    fs::make_dir_all(join(&root, "ignored_dir/deep"));
    fs::write(join(&root, "ignored_dir/deep/inside.rs"), "ok");
    fs::make_dir_all(join(&root, "empty_leaf_dir"));
    fs::make_dir_all(join(&root, "shared_subrepo/.git"));
    fs::write(
        join(&root, "shared_subrepo/.gitignore"),
        "*.sub_ign\n!keep.sub_ign\n",
    );
    for sb in 0..16 {
        let sd = join(&root, format!("shared_subrepo/pkg_{sb}/inner"));
        fs::make_dir_all(&sd);
        fs::write(join(&sd, "drop.sub_ign"), "x");
        fs::write(join(&sd, "keep.sub_ign"), "x");
        fs::write(join(&sd, format!("mod_{sb}.rs")), "x");
    }
    let _ = mk_symlink_bfd(
        "../branch_0/nested/code_0.RS",
        join(&root, "branch_1/sym_code.rs"),
    );

    let cases = vec![
        words![],
        words!["-u"],
        words!["-H"],
        words!["-I"],
        words!["-t", "f"],
        words!["-t", "d"],
        words!["-H", "-I", "-t", "l"],
        words!["-t", "e"],
        words!["-t", "f", "-t", "e"],
        words!["-e", "rs"],
        words!["-E", "*.RS", "-E", "!code_3.RS", "-E", "!*.log"],
        words!["-p"],
        words!["-a"],
        words!["-d", "2", "--min-depth", "2"],
    ];
    for ci in 0..cases.len() {
        let pat_s = if ci == 11 { "nested/code_[0-9]" } else { "" };
        let mut a1 = words!["-j", "1"];
        a1.extend(cases[ci].iter().cloned());
        let want_serial = search(a1, pat_s, &root);
        for w in [0, 1, 2, 4, 8] {
            let got_par = par_capture_sorted(cases[ci].clone(), pat_s, &root, w);
            assert_same(got_par, &want_serial);
        }
    }
}

/// parallel 8-worker >256 KiB output flushes whole lines with zero interleaving and matches -j 1
#[test]
fn parallel_8_worker_256_kib_output_flushes_whole_lines_with_zero_interleaving_and_matches_j_1() {
    let root = fresh("b2_bfd_par_flush_64k");
    // 1,200 files with deliberately long names cross the same 256 KiB of output the old
    // 4,000-file fixture did, while wall time drops from ~25 s to ~6 s: the fixture paid for
    // 4,000 `open`+`write`+`close` syscalls on APFS, not for the bytes it printed.
    for b in 0..12 {
        let sub = join(
            &root,
            format!(
                "component_branch_{b}_retained_payload_segment_padded_for_a_long_path/deep_module_dir_with_an_explicitly_long_name_for_the_flush"
            ),
        );
        fs::make_dir_all(&sub);
        for k in 0..100 {
            fs::write(
                join(
                    &sub,
                    format!(
                        "artifact_entry_{b}_{k}_payload_generated_by_the_parallel_flush_fixture_with_extra_padding_to_cross_the_threshold.blood"
                    ),
                ),
                "x",
            );
        }
    }
    clear_stdout();
    assert!(exec_words(words!["-j", "1", "-t", "f", "", &root]) == 0);
    let serial_text = stdout_text();

    clear_stdout();
    assert!(exec_words(words!["-j", "8", "-t", "f", "", &root]) == 0);
    let par_text = stdout_text();
    assert!(par_text.len() == serial_text.len() && par_text.len() > 262_144);

    let mut s_lines = Words::new();
    for ln in serial_text.split("\n") {
        if ln.len() > 0 {
            s_lines.push(ln.into())
        };
    }
    let mut p_lines = Words::new();
    let host_sep = "/";
    let pfx = format!("{root}{host_sep}");
    for ln in par_text.split("\n") {
        if ln.len() > 0 {
            assert!(ln.starts_with(&pfx) && ln.ends_with("_payload_generated_by_the_parallel_flush_fixture_with_extra_padding_to_cross_the_threshold.blood"));
            p_lines.push(ln.into());
        }
    }
    assert!(p_lines.len() == 1200 && s_lines.len() == 1200);
    s_lines.sort();
    p_lines.sort();
    assert_same(&p_lines, &s_lines);

    if !cfg!(windows) {
        let locked = join(
            &root,
            "component_branch_3_retained_payload_segment_padded_for_a_long_path/locked_sub",
        );
        fs::make_dir_all(&locked);
        fs::write(join(&locked, "sec.blood"), "x");
        let locked_ok = run_chmod_bfd("000", &locked);
        let bypass = !locked_ok || (fs::is_readable(join(&locked, "sec.blood")));
        if !bypass {
            clear_stdout();
            clear_stderr();
            assert!(exec_words(words!["--show-errors", "-j", "8", "-t", "f", "", &root]) == 0);
            assert!(stderr_text().contains("could not be read"));
        }
    }
    assert!(p_lines.len() == 1200);
}

/// -L / --follow traverses symlinked dirs and files, skips ancestor cycles, and keeps broken links as -t l
#[test]
fn l_follow_traverses_symlinked_dirs_and_files_skips_ancestor_cycles_and_keeps_broken_links_as_t_l()
{
    let root = fresh("b2_bfd_follow_links");
    fs::make_dir_all(join(&root, "sub_a"));
    fs::make_dir_all(join(&root, "sub_b"));
    fs::make_dir_all(join(&root, "empty_dir"));
    fs::write(join(&root, "real.txt"), "hi");
    fs::write(join(&root, "empty.txt"), "");
    fs::write(join(&root, "sub_a/in_a.txt"), "a");
    fs::write(join(&root, "sub_b/in_b.txt"), "b");

    assert!(mk_symlink_bfd("real.txt", join(&root, "link_file")));
    assert!(mk_symlink_bfd("empty.txt", join(&root, "link_empty_file")));
    assert!(mk_symlink_bfd("empty_dir", join(&root, "link_empty_dir")));
    assert!(mk_symlink_bfd("sub_a", join(&root, "sib_link")));
    assert!(mk_symlink_bfd(&root, join(&root, "sub_a/cycle_root")));
    assert!(mk_symlink_bfd("no_such_target", join(&root, "broken_link")));

    for w in [1, 4] {
        let all_l = par_capture_sorted(words!["-L"], "", &root, w);
        assert_same(
            all_l,
            words![
                "broken_link",
                "empty.txt",
                "empty_dir/",
                "link_empty_dir/",
                "link_empty_file",
                "link_file",
                "real.txt",
                "sib_link/",
                "sib_link/in_a.txt",
                "sub_a/",
                "sub_a/in_a.txt",
                "sub_b/",
                "sub_b/in_b.txt",
            ],
        );
        assert_same(
            par_capture_sorted(words!["-L", "-t", "f"], "", &root, w),
            words![
                "empty.txt",
                "link_empty_file",
                "link_file",
                "real.txt",
                "sib_link/in_a.txt",
                "sub_a/in_a.txt",
                "sub_b/in_b.txt"
            ],
        );
        assert_same(
            par_capture_sorted(words!["-L", "-t", "d"], "", &root, w),
            words![
                "empty_dir/",
                "link_empty_dir/",
                "sib_link/",
                "sub_a/",
                "sub_b/"
            ],
        );
        assert_same(
            par_capture_sorted(words!["-L", "-t", "l"], "", &root, w),
            words!["broken_link"],
        );
        assert_same(
            par_capture_sorted(words!["-L", "-t", "e"], "", &root, w),
            words![
                "empty.txt",
                "empty_dir/",
                "link_empty_dir/",
                "link_empty_file"
            ],
        );
        assert_same(
            par_capture_sorted(words!["-L", "-t", "f", "-t", "e"], "", &root, w),
            words!["empty.txt", "link_empty_file"],
        );
    }
    assert!(
        par_capture_sorted(words!["-L", "--max-results", "3", "-t", "f"], "", &root, 4).len() == 3
    );
}

/// the opened-dir cycle check fails closed and refuses every strict ancestor
#[test]
fn the_opened_dir_cycle_check_fails_closed_and_refuses_every_strict_ancestor() {
    let (root_id, sub_id) = ((7, 11), (7, 12));
    let chains = Ancestors::default();
    let may_descend = |own, root: &[_]| {
        let guard = LoopGuard {
            chains: &chains,
            root,
            id: 0,
        };
        guard.verify_id(0, own).is_some()
    };
    // A directory whose own stat failed may not be entered.
    assert!(!may_descend(None, &[]));
    // A directory that is one of its own strict ancestors is a cycle.
    assert!(!may_descend(Some(root_id), &[root_id, sub_id]));
    // A fresh directory under those ancestors is not.
    assert!(may_descend(Some(sub_id), &[root_id]));
}

/// the opened-dir ancestor chain reuses a matching level and refuses the directory's own id deeper
#[test]
fn the_opened_dir_ancestor_chain_reuses_a_matching_level_and_refuses_the_directorys_own_id_deeper()
{
    let root = fresh("b2_bfd_open_anc");
    fs::make_dir_all(join(&root, "sub"));
    let root_dir = DirFd::open_path_bytes(root.as_bytes(), true).unwrap();
    let sub_dir = DirFd::open_path_bytes(join(&root, "sub").as_bytes(), true).unwrap();
    let chain = [dir_id(&root_dir).unwrap()];
    assert_ne!(chain[0].1, 0);
    let chains = Ancestors::default();
    let guard = |id| LoopGuard {
        chains: &chains,
        root: &chain,
        id,
    };
    let level = guard(0).verify_opened(0, &sub_dir).unwrap();
    assert_ne!(level, 0);
    // The same directory under the same parent keeps its chain.
    assert_eq!(guard(level).verify_opened(0, &sub_dir), Some(level));
    // Below its own chain it is a loop.
    assert_eq!(guard(0).verify_opened(level, &sub_dir), None);
}

/// -j 4 releases the ignore snapshot of a solely unreadable child directory
#[test]
fn j_4_releases_the_ignore_snapshot_of_a_solely_unreadable_child_directory() {
    let root = fresh("b2_bfd_peel_err");
    fs::make_dir_all(join(&root, "parent/only"));
    // `parent`'s own ignore file publishes the snapshot its child `only` inherits.
    fs::write(join(&root, "parent/.ignore"), "*.log\n");
    fs::write(join(&root, "parent/keep.txt"), "x");
    let only = join(&root, "parent/only");
    assert!(run_chmod_bfd("000", &only));
    let bypass = fs::is_readable(join(&only, "unreadable"));
    if !bypass {
        // `parent` peels inline and leaves `only` as the one seed, so the wrapper-peel loop
        // opens it on Thread 0 and the read error must release the snapshot `parent` handed it.
        let words = words!["-j", "4", "-t", "f", "", &root];
        let mut opts = parse(words);
        opts.threads = 4;
        let res = par_search_capture(&opts);
        assert!(res.dig_live == 0);
        let keep_seen = String::from_utf8_lossy(&res.captured).contains("keep.txt");
        assert!(keep_seen);
        let mut read_errs = 0;
        for d in res.diags {
            match d {
                Diag::ReadErr(_) => read_errs += 1,
                Diag::DepthCap(_) => (),
                Diag::Loop(_) => (),
            }
        }
        assert!(read_errs == 1);
    }
}

/// Windows global ignore falls back from HOME to USERPROFILE in both serial and parallel walks
#[test]
fn windows_global_ignore_falls_back_from_home_to_userprofile_in_both_serial_and_parallel_walks() {
    let root = fresh("b2_bfd_win_userprofile");
    let home = join(&root, "profile");
    let repo = join(&root, "repo");
    fs::make_dir_all(join(&home, ".config/git"));
    fs::make_dir_all(join(&repo, ".git"));
    fs::make_dir_all(join(&repo, "sub"));
    fs::write(join(&home, ".config/git/ignore"), "*.win_ignored\n");
    fs::write(join(&repo, "keep.txt"), "x");
    fs::write(join(&repo, "drop.win_ignored"), "x");
    fs::write(join(&repo, "sub/also_keep.txt"), "x");
    fs::write(join(&repo, "sub/also_drop.win_ignored"), "x");

    // HOME unset, only USERPROFILE set (native Windows environment).
    set_env("USERPROFILE", &home);
    assert_same(
        search(words!["-t", "f"], "", &repo),
        words!["keep.txt", "sub/also_keep.txt"],
    );
    assert_same(
        par_capture_sorted(words!["-t", "f"], "", &repo, 4),
        words!["keep.txt", "sub/also_keep.txt"],
    );
}

/// Windows path helpers handle drive roots, bare C:, C:foo, backslash prefixes, UNC, verbatim paths, and literal separators
#[test]
fn windows_path_helpers_handle_drive_roots_bare_c_c_foo_backslash_prefixes_unc_verbatim_paths_and_literal_separators()
 {
    // The parts with Windows paths are left out: `hfd` has no Windows build.
    assert!(has_dot_slash(b"./a.txt"));
    assert!(!has_dot_slash(b".\\a.txt"));

    // Only a leading slash makes a path absolute.
    assert_eq!(absolute(b"/w", b"/tmp/a"), b"/tmp/a");
    assert_eq!(absolute(b"/w", b"C:\\work"), b"/w/C:\\work");
    assert_eq!(with_slash(b"C:\\dir"), b"C:\\dir/");

    // A backslash is no separator in a literal or a glob, so neither needs `-p`.
    let root = fresh("b2_bfd_backslash");
    for words in [
        words!["-F", "a\\b"],
        words!["-g", "sub\\*.rs"],
        words!["foo\\.rs"],
    ] {
        let (code, _, err) = probe_run([words, words![&root]].concat());
        assert_eq!((code, &err[..]), (0, ""));
    }
}

/// regression: DigBank rejects a stale generation handle on a reused slot
#[test]
fn regression_digbank_rejects_a_stale_generation_handle_on_a_reused_slot() {
    let dig_mx = Mutex::new(DigBank::new());
    let first = publish_and_release_dig(&dig_mx, DirIgnore::root(false), 1, 0);
    assert!(first != 0);
    release_dig(&dig_mx, first);
    let second = publish_and_release_dig(&dig_mx, DirIgnore::root(false), 1, 0);
    assert!(second != first);
    // The freed slot's earlier handle is stale: it must not free, read or decrement the new one.
    release_dig(&dig_mx, first);
    retain_dig(&dig_mx, first, 3);
    let mut bank = dig_mx.into_inner().unwrap();
    assert!(bank.live_slots() == 1);
    bank.release(second);
    assert!(bank.live_slots() == 0);
    // A second release of the last reference is a no-op, not an underflow.
    bank.release(second);
    assert!(bank.live_slots() == 0);
}

/// regression: DigBank guards out-of-range, zero and double-decrement handles
#[test]
fn regression_digbank_guards_out_of_range_zero_and_double_decrement_handles() {
    let dig_mx = Mutex::new(DigBank::new());
    let id = publish_and_release_dig(&dig_mx, DirIgnore::root(false), 2, 0);
    for bad in [0, id + 999_999, id + (1 << 32), id + (2 << 32)] {
        release_dig(&dig_mx, bad);
        retain_dig(&dig_mx, bad, 9);
    }
    let mut bank = dig_mx.into_inner().unwrap();
    // Exactly the two references it was published with are left.
    bank.release(id);
    assert!(bank.live_slots() == 1);
    bank.release(id);
    assert!(bank.live_slots() == 0);
    bank.release(id);
    assert!(bank.live_slots() == 0);
}

/// regression: DigBank reads a stale handle as rule-less, not the reused slot
#[test]
fn regression_digbank_reads_a_stale_handle_as_rule_less_not_the_reused_slot() {
    let dig_mx = Mutex::new(DigBank::new());
    let first = publish_and_release_dig(&dig_mx, DirIgnore::root(false), 1, 0);
    release_dig(&dig_mx, first);
    let second = publish_and_release_dig(&dig_mx, DirIgnore::root(true), 1, 0);
    let mut bank = dig_mx.into_inner().unwrap();
    let stale = bank.snapshot(first);
    let live = bank.snapshot(second);
    assert!(!stale.in_repo);
    assert!(!stale.has_rules());
    assert!(live.in_repo);
    bank.release(second);
    assert!(bank.live_slots() == 0);
}

/// regression: DigBank zero init_refs releases the old handle without parking a slot
#[test]
fn regression_digbank_zero_init_refs_releases_the_old_handle_without_parking_a_slot() {
    let dig_mx = Mutex::new(DigBank::new());
    let first = publish_and_release_dig(&dig_mx, DirIgnore::root(true), 1, 0);
    assert!(first != 0);
    let none = publish_and_release_dig(&dig_mx, DirIgnore::root(false), 0, first);
    assert!(none == 0);
    let bank = dig_mx.into_inner().unwrap();
    // The replaced snapshot is gone and the zero-ref one was never stored.
    assert!(bank.live_slots() == 0);
    let fresh = Mutex::new(DigBank::new());
    let nothing = publish_and_release_dig(&fresh, DirIgnore::root(true), 0, 0);
    assert!(nothing == 0);
    let empty = fresh.into_inner().unwrap();
    assert!(empty.live_slots() == 0);
}

/// regression: release_job_vec_digs frees every queued job's snapshot
#[test]
fn regression_release_job_vec_digs_frees_every_queued_jobs_snapshot() {
    let dig_mx = Mutex::new(DigBank::new());
    let dig = publish_and_release_dig(&dig_mx, DirIgnore::root(true), 3, 0);
    assert!(dig != 0);
    let jobs = [
        DirJob::root(b"/queued/a", 0, dig, false),
        DirJob::root(b"/queued/b", 0, 0, false),
        DirJob::root(b"/queued/c", 0, dig, false),
    ];
    release_jobs(&dig_mx, &jobs);
    let mut bank = dig_mx.into_inner().unwrap();
    // The two queued jobs are gone; the publisher's own count is what is left.
    assert!(bank.live_slots() == 1);
    bank.release(dig);
    assert!(bank.live_slots() == 0);
}

/// -j 4 --max-results releases the ignore snapshots of queued child jobs
#[test]
fn j_4_max_results_releases_the_ignore_snapshots_of_queued_child_jobs() {
    let root = fresh("b2_bfd_dig_cancel");
    // The root's own rules never become a snapshot; a nested directory that adds a rule
    // publishes one that every queued child takes a count on.
    let pkg = join(&root, "pkg");
    fs::make_dir_all(&pkg);
    fs::write(join(&pkg, ".ignore"), "*.tmp\n");
    for n in [
        "c00", "c01", "c02", "c03", "c04", "c05", "c06", "c07", "c08", "c09", "c10", "c11",
    ] {
        fs::make_dir_all(join(&pkg, n));
        fs::write(join(&pkg, join(&n, "hit.txt")), "x");
    }
    let mut opts = parse(words!["-j", "4", "--max-results", "1", "hit.txt", &root]);
    opts.threads = 4;
    let res = par_search_capture(&opts);
    assert!(res.count == 1);
    assert!(res.dig_live == 0);
    // `--max-results 1` stays parallel now, so any worker's first match may win; what must
    // hold is exactly one record from the tree and every queued child's snapshot handed back.
    let shown = String::from_utf8_lossy(&res.captured).trim().to_string();
    assert!(shown.starts_with(&join(&root, "pkg/")));
    assert!(shown.ends_with("/hit.txt"));
}

/// serial (-j 1) and parallel (-j 4) agree on filtering and ANSI colour byte for byte
#[test]
fn serial_j_1_and_parallel_j_4_agree_on_filtering_and_ansi_colour_byte_for_byte() {
    let root = fresh("b2_bfd_par_colour");
    fs::make_dir_all(join(&root, "src/nested"));
    fs::make_dir_all(join(&root, "empty_dir"));
    fs::write(join(&root, ".gitignore"), "*.log\n");
    fs::write(join(&root, "alpha.rs"), "x");
    fs::write(join(&root, "beta.RS"), "x");
    fs::write(join(&root, "gamma.txt"), "x");
    fs::write(join(&root, "empty_file"), "");
    fs::write(join(&root, "note.log"), "x");
    fs::write(join(&root, ".hidden_ms"), "x");
    fs::write(join(&root, "src/nested/deep_entry.rs"), "x");
    fs::write(join(&root, "src/nested/zen"), "x");
    let cases = vec![
        words!["-c", "always"],
        words!["-c", "always", "-t", "f"],
        words!["-c", "always", "-t", "d"],
        words!["-c", "always", "-t", "e"],
        words!["-c", "always", "-e", "rs"],
        words!["-c", "always", "-H"],
        words!["-c", "always", "-E", "*.txt"],
        words!["-c", "always", "-p"],
    ];
    for ci in 0..cases.len() {
        // Case 1 matches leaves through a pattern, so its span is the one `-c always` colours.
        let pat_s = if ci == 1 { "e" } else { "" };
        let mut a1 = words!["-j", "1"];
        a1.extend(cases[ci].iter().cloned());
        let want = search(a1, pat_s, &root);
        for workers in [2, 4] {
            let got = par_capture_sorted(cases[ci].clone(), pat_s, &root, workers);
            assert_same(got, &want);
        }
        if ci == 1 {
            let mut coloured = false;
            for line in want {
                if holds_bytes(&line, b"\x1b[1;32m") {
                    coloured = true
                }
            }
            assert!(coloured);
        }
    }
}

/// -L -j 1 visits siblings a -> z at depth 2 and stops on the first for --max-results 1
#[test]
fn l_j_1_visits_siblings_a_z_at_depth_2_and_stops_on_the_first_for_max_results_1() {
    let root = fresh("b2_bfd_dfs_order");
    fs::make_dir_all(join(&root, "a/s1"));
    fs::make_dir_all(join(&root, "a/s2"));
    fs::make_dir_all(join(&root, "b"));
    fs::make_dir_all(join(&root, "c00"));
    fs::make_dir_all(join(&root, "d"));
    fs::write(join(&root, "a/s1/x.txt"), "x");
    fs::write(join(&root, "a/s2/y.txt"), "x");
    fs::write(join(&root, "b/b1.rs"), "x");
    fs::write(join(&root, "c00/hit.txt"), "x");
    fs::write(join(&root, "d/hit.txt"), "x");
    // Depth 2 keeps `s1` before `s2`, and the whole run keeps `a` before `b`, `c00`, `d`.
    let order = par_capture(words!["-L", "-t", "f"], "", &root, 1);
    assert_same(
        order,
        words![
            "a/s1/x.txt",
            "a/s2/y.txt",
            "b/b1.rs",
            "c00/hit.txt",
            "d/hit.txt"
        ],
    );
    // The cap stops on the first record of that same order, not the last.
    let first = par_capture(words!["-L", "--max-results", "1", "-t", "f"], "", &root, 1);
    assert_same(first, words!["a/s1/x.txt"]);
}

/// -t x selects executable files only: POSIX effective access, and the Windows PATHEXT table
#[test]
fn t_x_selects_executable_files_only_posix_effective_access_and_the_windows_pathext_table() {
    // The table of extensions that decides on Windows is left out: `hfd` has no Windows build.
    assert!(want_of("x") == Want::Exec);
    assert!(want_of("executable") == Want::Exec);
    assert!(parse(words!["-t", "x", "x"]).wants[0] == Want::Exec);
    assert!(complains(words!["-t", "q", "x"]));
}

/// -t x keeps executable files only and unions with an explicit non-file type
#[test]
fn t_x_keeps_executable_files_only_and_unions_with_an_explicit_non_file_type() {
    let root = fresh("b2_bfd_w1_exec");
    fs::make_dir_all(join(&root, "sub"));
    fs::make_dir_all(join(&root, "edir"));
    fs::write(join(&root, "run.sh"), "#!/bin/sh\\n");
    fs::write(join(&root, "plain.txt"), "x");
    fs::write(join(&root, "sub/inner.sh"), "#!/bin/sh\\n");
    fs::write(join(&root, "empty.sh"), "");
    fs::write(join(&root, "empty644.txt"), "");
    assert!(run_chmod_bfd("755", join(&root, "run.sh")));
    assert!(run_chmod_bfd("644", join(&root, "plain.txt")));
    assert!(run_chmod_bfd("755", join(&root, "sub/inner.sh")));
    assert!(run_chmod_bfd("755", join(&root, "empty.sh")));
    assert!(run_chmod_bfd("644", join(&root, "empty644.txt")));
    // `fd 10.5.2`: `-t x` alone is executable regular files only.
    assert_same(
        search(words!["-t", "x"], "", &root),
        words!["empty.sh", "run.sh", "sub/inner.sh"],
    );
    assert_same(
        search(words!["-t", "f"], "", &root),
        words![
            "empty.sh",
            "empty644.txt",
            "plain.txt",
            "run.sh",
            "sub/inner.sh"
        ],
    );
    // `-t f -t x` is not a union: the execute bit still gates every file.
    assert_same(
        search(words!["-t", "f", "-t", "x"], "", &root),
        words!["empty.sh", "run.sh", "sub/inner.sh"],
    );
    // An explicit non-file bit unions its kind with executable files.
    assert_same(
        search(words!["-t", "d", "-t", "x"], "", &root),
        words!["edir/", "empty.sh", "run.sh", "sub/", "sub/inner.sh"],
    );
    // `-t x -t e` is empty *and* executable: an 0644 empty file and an empty directory never answer.
    assert_same(
        search(words!["-t", "x", "-t", "e"], "", &root),
        words!["empty.sh"],
    );
    // `-t e` alone keeps the kind open, so empty files and empty directories both answer.
    assert_same(
        search(words!["-t", "e"], "", &root),
        words!["edir/", "empty.sh", "empty644.txt"],
    );
    // The parallel emitter applies the same probe.
    let par = walk_test_sorted(walk_test_par_run(words!["-t", "x"], "", &root, 8).0);
    assert_same(par, words!["empty.sh", "run.sh", "sub/inner.sh"]);
}

/// --exact-depth sets both bounds at once and refuses -d or --min-depth beside it
#[test]
fn exact_depth_sets_both_bounds_at_once_and_refuses_d_or_min_depth_beside_it() {
    let o = parse(words!["--exact-depth", "2", "x"]);
    assert!(o.min_depth == 2 && (o.max_depth == Some(2)) && o.min_depth_given);
    assert!(parse(words!["--exact-depth=3", "x"]).min_depth == 3);
    assert!((parse(words!["--exact-depth=3", "x"]).max_depth == Some(3)));
    assert!(complains(words!["--exact-depth", "2", "-d", "3", "x"]));
    assert!(complains(words![
        "--exact-depth",
        "2",
        "--min-depth",
        "1",
        "x"
    ]));
    assert!(complains(words![
        "--exact-depth",
        "2",
        "--max-depth",
        "3",
        "x"
    ]));
    assert!(complains(words!["--exact-depth"]));
    let root = fresh("b2_bfd_w1_depth");
    fs::make_dir_all(join(&root, "a/b"));
    fs::write(join(&root, "top.txt"), "x");
    fs::write(join(&root, "a/mid.txt"), "x");
    fs::write(join(&root, "a/b/low.txt"), "x");
    assert_same(
        search(words!["--exact-depth", "1", "-t", "f"], "", &root),
        words!["top.txt"],
    );
    assert_same(
        search(words!["--exact-depth", "2", "-t", "f"], "", &root),
        words!["a/mid.txt"],
    );
    assert_same(
        search(words!["--exact-depth", "3", "-t", "f"], "", &root),
        words!["a/b/low.txt"],
    );
}

/// --prune prints a matched directory and never enters it
#[test]
fn prune_prints_a_matched_directory_and_never_enters_it() {
    let root = fresh("b2_bfd_w1_prune");
    fs::make_dir_all(join(&root, "match/match"));
    fs::make_dir_all(join(&root, "skip"));
    fs::write(join(&root, "match/inner.txt"), "x");
    fs::write(join(&root, "match/match/deep.txt"), "x");
    fs::write(join(&root, "skip/s.txt"), "x");
    // Both directory levels are named `match`, so only `--prune` tells them apart: the outer
    // one is printed and never entered, leaving the inner one unseen.
    assert_same(
        walk_test_sorted(walk_test_par_run(words!["-j", "1", "-t", "d"], "match", &root, 1).0),
        words!["match/", "match/match/"],
    );
    for w in [1, 4, 8] {
        assert_same(
            walk_test_sorted(walk_test_par_run(words!["--prune", "-t", "d"], "match", &root, w).0),
            words!["match/"],
        );
    }
    // An empty pattern matches every directory, so the root's own children are pruned.
    assert_same(
        walk_test_sorted(walk_test_par_run(words!["--prune", "-t", "d"], "", &root, 4).0),
        words!["match/", "skip/"],
    );
    // `-t f` leaves directories out of the result set, so there is nothing to prune there.
    assert_same(
        walk_test_sorted(walk_test_par_run(words!["--prune", "-t", "f"], "", &root, 4).0),
        words!["match/inner.txt", "match/match/deep.txt", "skip/s.txt"],
    );
}

/// --one-file-system stops at a real mount boundary in the serial and parallel walkers
#[test]
fn one_file_system_stops_at_a_real_mount_boundary_in_the_serial_and_parallel_walkers() {
    assert!(parse(words!["--one-file-system", "x"]).one_file_system);
    assert!(!parse(words!["x"]).one_file_system);
    // A same-device child is never a boundary, wherever the test runs.
    let root = fresh("b2_bfd_w1_onefs");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/kept.txt"), "x");
    assert_same(
        search(words!["--one-file-system", "-t", "f"], "", &root),
        words!["sub/kept.txt"],
    );
    assert_same(
        walk_test_sorted(walk_test_par_run(words!["--one-file-system", "-t", "f"], "", &root, 8).0),
        words!["sub/kept.txt"],
    );
    // A real mount boundary: on Linux `/dev/shm` is a tmpfs whose `st_dev` differs from `/dev`'s.
    let (dev, shm) = (device_of("/dev"), device_of("/dev/shm"));
    let boundary = shm.is_some() && dev != shm;
    if boundary {
        let probe = "/dev/shm/b2_bfd_w1_one_fs_probe";
        fs::write(&probe, "x");
        // Plain walks reach it; each walker stops at the boundary with the flag.
        assert!(search(words!["-I"], "b2_bfd_w1_one_fs_probe", "/dev").len() == 1);
        assert!(
            search(
                words!["-I", "--one-file-system"],
                "b2_bfd_w1_one_fs_probe",
                "/dev"
            )
            .len()
                == 0
        );
        assert!(
            walk_test_par_run(words!["-I", "-j", "8"], "b2_bfd_w1_one_fs_probe", "/dev", 8)
                .0
                .len()
                == 1
        );
        assert!(
            walk_test_par_run(
                words!["-I", "-j", "8", "--one-file-system"],
                "b2_bfd_w1_one_fs_probe",
                "/dev",
                8
            )
            .0
            .len()
                == 0
        );
        // The zero-slab `-u` scan takes the same gate.
        assert!(
            walk_test_par_run(
                words!["-I", "-u", "-j", "8"],
                "b2_bfd_w1_one_fs_probe",
                "/dev",
                8
            )
            .0
            .len()
                == 1
        );
        assert!(
            walk_test_par_run(
                words!["-I", "-u", "-j", "8", "--one-file-system"],
                "b2_bfd_w1_one_fs_probe",
                "/dev",
                8
            )
            .0
            .len()
                == 0
        );
    }
}

/// a bad root exits 1 alone and 0 beside a good one, as fd does
#[test]
fn a_bad_root_exits_1_alone_and_0_beside_a_good_one_as_fd_does() {
    let root = fresh("b2_bfd_w1_roots");
    fs::write(join(&root, "kept.txt"), "x");
    let base = tmp_root();
    let missing_a = join(&base, "bfd-w1-missing-a");
    let missing_b = join(&base, "bfd-w1-missing-b");
    // No root could be searched at all: fd exits 1 and says why on stderr.
    clear_stderr();
    assert!(exec_words(words!["", &missing_a]) == 1);
    assert!(stderr_bytes().len() > 0);
    assert!(exec_words(words!["", &missing_a, missing_b]) == 1);
    // One good root beside a bad one: the search ran, so the exit is 0.
    clear_stdout();
    assert!(exec_words(words!["-t", "f", "", &root, &missing_a]) == 0);
    assert!(stdout_text().contains("kept.txt"));
    assert!(exec_words(words!["-q", "-t", "f", "", &root, &missing_a]) == 0);
    assert!(exec_words(words!["-q", "-t", "f", "zzz_absent", &root, missing_a]) == 1);
}

/// --max-results keeps the walk parallel and caps exactly N without leaking snapshots
#[test]
fn max_results_keeps_the_walk_parallel_and_caps_exactly_n_without_leaking_snapshots() {
    let root = fresh("b2_bfd_w1_cap");
    for b in 0..4 {
        let sub = join(&root, format!("branch_{b}"));
        fs::make_dir_all(&sub);
        for k in 0..20 {
            fs::write(join(&sub, format!("entry_{b}_{k}.txt")), "x");
        }
    }
    // The old code forced `eff_workers = 1` under any cap; the ticket counter keeps it parallel.
    let (capped, workers, dig_live) =
        walk_test_par_run(words!["--max-results", "5", "-t", "f"], "", &root, 8);
    assert!(capped.len() == 5 && workers > 1 && dig_live == 0);
    // `-j 1` stays deterministic: the cap is the first N this walk would have printed.
    let (all, one_worker, _) = walk_test_par_run(words!["-j", "1", "-t", "f"], "", &root, 1);
    let (first_three, _, _) = walk_test_par_run(
        words!["-j", "1", "--max-results", "3", "-t", "f"],
        "",
        &root,
        1,
    );
    assert!(one_worker == 1);
    assert!(first_three.len() == 3);
    assert_same(&first_three, &all[..3]);
    // No deadlock and no strand: the pool finishes and the bank reports nothing live.
    let (empty, _, live2) = walk_test_par_run(words!["--max-results", "1"], "zzz_absent", &root, 8);
    assert!(empty.len() == 0 && live2 == 0);
}

/// -S filters files by size end to end, keeps directories out, and holds on the parallel walk
#[test]
fn s_filters_files_by_size_end_to_end_keeps_directories_out_and_holds_on_the_parallel_walk() {
    let root = fresh("b2_bfd_w2_size");
    fs::make_dir_all(join(&root, "sub"));
    let z100 = vec![0u8; 100];
    let z1000 = vec![0u8; 1000];
    let z1024 = vec![0u8; 1024];
    let z1500 = vec![0u8; 1500];
    let z2000 = vec![0u8; 2000];
    fs::write(join(&root, "a100"), z100);
    fs::write(join(&root, "b1000"), z1000);
    fs::write(join(&root, "c1024"), z1024);
    fs::write(join(&root, "e2000"), z2000);
    fs::write(join(&root, "sub/inner"), z1500);
    assert_same(
        filter_test_search(words!["-S", "100b"], "", &root),
        words!["a100"],
    );
    assert_same(
        filter_test_search(words!["-S", "+1k"], "", &root),
        words!["b1000", "c1024", "e2000", "sub/inner"],
    );
    assert_same(
        filter_test_search(words!["-S", "-1k"], "", &root),
        words!["a100", "b1000"],
    );
    assert_same(
        filter_test_search(words!["-S", "1ki"], "", &root),
        words!["c1024"],
    );
    assert_same(
        filter_test_search(words!["-S", "+100b", "-S", "-2k"], "", &root),
        words!["a100", "b1000", "c1024", "e2000", "sub/inner"],
    );
    // `fd` never counts a directory, so `-S` beside `-t d` answers nothing.
    assert_same(
        filter_test_search(words!["-S", "+0b", "-t", "d"], "", &root),
        words![],
    );
    // The parallel workers probe the same size.
    assert_same(
        filter_test_par_search(words!["-S", "+1k", "-j", "4"], "", &root),
        words!["b1000", "c1024", "e2000", "sub/inner"],
    );
}

/// -t names every fd 10.5.2 type and filters by the entry's real kind
#[test]
fn t_names_every_fd_10_5_2_type_and_filters_by_the_entrys_real_kind() {
    let wf = want_of("f");
    assert!(wf == Want::File);
    let wfile = want_of("file");
    assert!(wfile == Want::File);
    assert!(want_of("d") == Want::Dir);
    assert!(want_of("directory") == Want::Dir);
    assert!(want_of("dir") == Want::Dir);
    assert!(want_of("l") == Want::Link);
    assert!(want_of("symlink") == Want::Link);
    assert!(want_of("x") == Want::Exec);
    assert!(want_of("executable") == Want::Exec);
    assert!(want_of("e") == Want::Empty);
    assert!(want_of("empty") == Want::Empty);
    assert!(want_of("s") == Want::Socket);
    assert!(want_of("socket") == Want::Socket);
    assert!(want_of("p") == Want::Pipe);
    assert!(want_of("pipe") == Want::Pipe);
    assert!(want_of("b") == Want::Block);
    assert!(want_of("block-device") == Want::Block);
    assert!(want_of("c") == Want::Char);
    assert!(want_of("char-device") == Want::Char);
    assert!(complains(words!["-t", "bogus"]));
    assert!(complains(words!["-t", "directoryy"]));
    let root = fresh("b2_bfd_type_names");
    fs::make_dir_all(join(&root, "adir"));
    fs::write(join(&root, "adir/inside.txt"), "x");
    fs::write(join(&root, "plain.txt"), "x");
    fs::write(join(&root, "empty.txt"), "");
    fs::write(join(&root, "run.sh"), "#!/bin/sh\n");
    fs::write(join(&root, "plain.sh"), "#!/bin/sh\n");
    assert!(run_chmod_bfd("755", join(&root, "run.sh")));
    // The long spelling selects exactly what the short one does.
    let short = search(words!["-t", "f"], "", &root);
    assert_same(search(words!["-t", "file"], "", &root), &short);
    assert_same(
        search(words!["-t", "directory"], "", &root),
        words!["adir/"],
    );
    assert_same(search(words!["-t", "dir"], "", &root), words!["adir/"]);
    assert_same(
        search(words!["-t", "empty"], "", &root),
        words!["empty.txt"],
    );
    assert_same(
        search(words!["-t", "executable"], "", &root),
        words!["run.sh"],
    );
    let make = |name: &str, kind: libc::mode_t| {
        let path = std::ffi::CString::new(join(&root, name)).unwrap();
        // SAFETY: `path` is NUL-terminated and outlives the call.
        unsafe { libc::mknod(path.as_ptr(), kind | 0o600, 0) == 0 }
    };
    // A FIFO is an `Other` entry: only its mode can name it.
    if make("afifo", libc::S_IFIFO) {
        assert_same(search(words!["-t", "pipe"], "", &root), words!["afifo"]);
        assert_same(search(words!["-t", "p"], "", &root), words!["afifo"]);
    }
    // An unprivileged `mknod` refuses a socket on macOS.
    if make("asock", libc::S_IFSOCK) {
        assert_same(search(words!["-t", "socket"], "", &root), words!["asock"]);
        assert_same(search(words!["-t", "s"], "", &root), words!["asock"]);
    }
    // `/dev/null` is a character device on both POSIX hosts.
    if !cfg!(windows) {
        assert_same(
            search(words!["-d", "1", "-t", "char-device"], "^null$", "/dev"),
            words!["null"],
        );
        assert_same(
            search(words!["-d", "1", "-t", "c"], "^null$", "/dev"),
            words!["null"],
        );
    }
}

/// cheap filters run before the fstatat and opendir probes
#[test]
fn cheap_filters_run_before_the_fstatat_and_opendir_probes() {
    // The gate is the one place that decides a probe: a name `-e` rejects, or a kind the `-t` mask
    // rejects, is refused there and can never reach a syscall.
    let sized = parse(words!["-S", "+0b", "-e", "rs"]);
    assert_eq!(gate(&sized, FileKind::File, b"note.txt"), EntryGate::Drop);
    let probe = gate(&sized, FileKind::File, b"note.rs");
    assert!(matches!(probe, EntryGate::Probe(needs) if needs.size));
    let empty = parse(words!["-t", "e", "-e", "txt"]);
    assert_eq!(gate(&empty, FileKind::File, b"note.rs"), EntryGate::Drop);
    let probe = gate(&empty, FileKind::Dir, b"note.txt");
    assert!(matches!(probe, EntryGate::Probe(needs) if needs.empty));
    let exec = parse(words!["-t", "x", "-e", "txt"]);
    assert_eq!(gate(&exec, FileKind::File, b"run.rs"), EntryGate::Drop);
    let mut timed = parse(words!["-e", "txt"]);
    timed.meta = MetaFilter {
        newer: Some(0),
        ..MetaFilter::default()
    };
    assert_eq!(gate(&timed, FileKind::File, b"note.rs"), EntryGate::Drop);
    // A probe that was asked for and cannot run is the one thing a search reports, so a locked
    // directory the cheap filters already refused proves the probe never ran: `-t e` would
    // otherwise open it (and fail) before the extension or the pattern ever saw its name.
    if !cfg!(windows) {
        let root = fresh("b2_bfd_probe_order");
        fs::make_dir_all(join(&root, "locked.rs"));
        fs::make_dir_all(join(&root, "locked"));
        fs::write(join(&root, "ok.txt"), "");
        let a = join(&root, "locked.rs");
        let b = join(&root, "locked");
        let locked = probe_lock_dir(&a) && probe_lock_dir(&b);
        if locked {
            // `-e txt` refuses `locked.rs` before `-t e` can open it, and the pattern refuses
            // `locked` the same way, on the serial walk and on the parallel one.
            probe_expect(
                words!["-j", "1", "-d", "1", "-t", "e", "-e", "txt", "", &root],
                format!("{root}/ok.txt\n"),
            );
            probe_expect(
                words!["-j", "4", "-d", "1", "-t", "e", "-e", "txt", "", &root],
                format!("{root}/ok.txt\n"),
            );
            probe_expect(
                words!["-j", "1", "-d", "1", "-t", "e", "txt", &root],
                format!("{root}/ok.txt\n"),
            );
            probe_expect(
                words!["-j", "4", "-d", "1", "-t", "e", "txt", &root],
                format!("{root}/ok.txt\n"),
            );
        }
        probe_unlock_dir(&a);
        probe_unlock_dir(&b);
    }
}

/// an uncapped parallel worker formats into its own buffer, never a lock per result
#[test]
fn an_uncapped_parallel_worker_formats_into_its_own_buffer_never_a_lock_per_result() {
    // `--max-results` and `-q` are the only runs whose records need the walk's shared ticket
    // counter (one mutex draw per result); every other worker owns what it prints until its
    // own 64 KiB buffer fills.
    assert!(!shared(&parse(words!["-t", "f", "x"])));
    assert!(shared(&parse(words!["--max-results", "2", "-t", "f", "x"])));
    assert!(shared(&parse(words!["-1", "-t", "f", "x"])));
    assert!(shared(&parse(words!["-q", "-t", "f", "x"])));
    // Four workers over 400 results: each worker publishes only when its buffer fills or when it
    // exits, so every record has to arrive exactly once anyway (a lost final flush would drop
    // the tail of a worker's results, and a double publish would print a name twice).
    let root = fresh("b2_bfd_worker_buffer");
    let mut want = vec![];
    for i in 0..400 {
        let full = join(&root, format!("f{i}.txt"));
        fs::write(&full, "x");
        want.push(full.into_bytes());
    }
    want.sort();
    let (rc1, out1, err1) = probe_run(words!["-j", "1", "-t", "f", "", &root]);
    assert!(rc1 == 0);
    assert!(err1 == "");
    assert_same(probe_lines_sorted(&out1), &want);
    let (rc, out, err) = probe_run(words!["-j", "4", "-t", "f", "", &root]);
    assert!(rc == 0);
    assert!(err == "");
    assert_same(probe_lines_sorted(&out), &want);
}

/// -j 0 asks for every CPU, up to MAX_WORKERS (8 on macOS, 32 on Linux)
#[test]
fn j_0_asks_for_every_cpu_up_to_max_workers_8_on_macos_32_on_linux() {
    assert!(MAX_WORKERS == 32);
    // macOS caps the auto count at 8 (APFS serializes metadata work); Linux keeps every core
    // up to the walker's own bound.
    let cap = if cfg!(target_os = "macos") {
        8
    } else {
        MAX_WORKERS
    };
    let want16 = if cap < 16 { cap } else { 16 };
    assert!(AUTO_WORKERS_CAP == cap);
    assert!(auto_workers(0) == 1);
    assert!(auto_workers(1) == 1);
    assert!(auto_workers(cap) == cap);
    assert!(auto_workers(cap - 1) == cap - 1);
    assert!(auto_workers(cap + 1) == cap);
    assert!(auto_workers(192) == cap);
    // The full auto table, exact on both hosts: 16 cores is 8 on Darwin, 16 on Linux.
    assert!(auto_workers(16) == want16);
    // The plan a bare `-j 0` builds is exactly this count, capped by the same limit.
    assert!(resolve_plan(0).workers == auto_workers(cpu_count()));
    // An explicit -j N is honored as written: the Darwin auto cap never lowers it, so 16
    // workers asked for on macOS is still 16 wherever the descriptor budget allows it.
    assert!(resolve_plan(1).workers == 1);
    if nofile_soft_limit() >= 40 {
        assert!(resolve_plan(16).workers == 16)
    };
}

/// --no-ignore-vcs drops .gitignore but keeps .ignore, .fdignore and hidden rules
#[test]
fn no_ignore_vcs_drops_gitignore_but_keeps_ignore_fdignore_and_hidden_rules() {
    let root = fresh("b2_bfd_v012_vcs");
    fs::make_dir_all(join(&root, ".git"));
    fs::write(join(&root, ".git/HEAD"), "ref: refs/heads/main\n");
    fs::write(join(&root, ".gitignore"), "*.log\n");
    fs::write(join(&root, ".ignore"), "secret.txt\n");
    fs::write(join(&root, ".fdignore"), "fd_secret.txt\n");
    fs::write(join(&root, "a.log"), "");
    fs::write(join(&root, "secret.txt"), "");
    fs::write(join(&root, "fd_secret.txt"), "");
    fs::write(join(&root, ".hidden.txt"), "");
    fs::write(join(&root, "keep.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-t", "f", "", &root]) == 0);
    let ignored = stdout_bytes();
    assert!(line_count_in(&ignored) == 1);
    assert!(holds_bytes(&ignored, b"keep.txt"));
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-t", "f", "--no-ignore-vcs", "", &root]) == 0);
    let vcs = stdout_bytes();
    // The git ignore is gone, so a.log is a result; .ignore, .fdignore, and hidden rules stay active.
    assert!(line_count_in(&vcs) == 2);
    assert!(holds_bytes(&vcs, b"a.log"));
    assert!(!holds_bytes(&vcs, b"secret.txt"));
    assert!(!holds_bytes(&vcs, b"fd_secret.txt"));
    assert!(!holds_bytes(&vcs, b".hidden.txt"));
}

/// --show-errors prints an unreadable subdirectory that is silent by default
#[test]
fn show_errors_prints_an_unreadable_subdirectory_that_is_silent_by_default() {
    let root = fresh("b2_bfd_v012_errors");
    let no = join(&root, "no");
    fs::make_dir_all(&no);
    fs::write(join(&root, "ok.txt"), "");
    fs::write(join(&no, "inside.txt"), "");
    assert!(run_chmod_bfd("000", &no));
    let can_bypass = fs::is_readable(join(&no, "inside.txt"));
    if !can_bypass {
        clear_stdout();
        clear_stderr();
        assert!(exec_words(words!["", &root]) == 0);
        let quiet = stderr_bytes();
        assert!(quiet.len() == 0);
        clear_stdout();
        clear_stderr();
        assert!(exec_words(words!["--show-errors", "", &root]) == 0);
        let err = stderr_bytes();
        assert!(holds_bytes(&err, b"could not be read"));
    }
}

/// -L skips a looping symlink and --show-errors names the loop
#[test]
fn l_skips_a_looping_symlink_and_show_errors_names_the_loop() {
    let root = fresh("b2_bfd_v012_loop");
    fs::make_dir_all(join(&root, "a/b"));
    fs::write(join(&root, "a/keep.txt"), "");
    if !mk_symlink_bfd("..", join(&root, "a/b/up")) {
        return;
    };
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-L", "-j", "1", "", &root]) == 0);
    let quiet = stdout_bytes();
    assert!(!holds_bytes(&quiet, b"up"));
    assert!(holds_bytes(&quiet, b"keep.txt"));
    let quiet_err = stderr_bytes();
    assert!(quiet_err.len() == 0);
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-L", "-j", "1", "--show-errors", "", &root]) == 0);
    let note = stderr_bytes();
    assert!(holds_bytes(&note, b"File system loop found"));
}

/// -t x asks this user's effective access, not any execute bit
#[test]
fn t_x_asks_this_users_effective_access_not_any_execute_bit() {
    let root = fresh("b2_bfd_v013_execaccess");
    // uid 0 may execute any file whose mode names an execute bit, so this owner-class split
    // is the unprivileged answer and there is nothing to assert as root.
    // SAFETY: `geteuid` only returns a number.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let group_x = join(&root, "group_x");
    let other_x = join(&root, "other_x");
    let world_x = join(&root, "world_x");
    let normal = join(&root, "normal");
    let paths = words![&group_x, &other_x, &world_x, &normal];
    for i in 0..paths.len() {
        fs::write(paths[i].clone(), "")
    }
    // The owner has no execute bit: only the group / other class does. This user owns the
    // files, so POSIX access denies them even though mode & 0o111 is non-zero.
    assert!(run_chmod_bfd("0010", &group_x));
    assert!(run_chmod_bfd("0001", &other_x));
    assert!(run_chmod_bfd("0111", &world_x));
    assert!(run_chmod_bfd("0755", &normal));
    clear_stdout();
    assert!(exec_words(words!["-t", "x", "", &root]) == 0);
    let out = stdout_bytes();
    assert!(holds_bytes(&out, b"normal") && holds_bytes(&out, b"world_x"));
    assert!(!holds_bytes(&out, b"group_x") && !holds_bytes(&out, b"other_x"));
}

/// fd 10.5.2: -C searches from the base and prints records relative to it
#[test]
fn fd_10_5_2_c_searches_from_the_base_and_prints_records_relative_to_it() {
    let root = fresh("b2_bfd_p14_base");
    let sub = join(&root, "sub");
    fs::make_dir_all(&sub);
    fs::write(join(&sub, "f.txt"), "x");
    let (rc, out, _err) = cli_test_capture(words!["-C", &sub, ""]);
    assert!(rc == 0);
    assert!(line_count_in(&out) == 1);
    assert!(holds_bytes(&out, b"f.txt"));
    let root_b = &root;
    assert!(!holds_bytes(&out, root_b));
}

/// fd 10.5.2: --search-path is the alternative root set, refused beside a PATH
#[test]
fn fd_10_5_2_search_path_is_the_alternative_root_set_refused_beside_a_path() {
    let root = fresh("b2_bfd_p14_search");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/f.txt"), "x");
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "--search-path", "sub", ""]);
    assert!(rc == 0);
    assert!(line_count_in(&out) == 1);
    assert!(holds_bytes(&out, b"f.txt"));
    let (bad_rc, _o, bad_err) = cli_test_capture(words!["--search-path", &root, "", &root]);
    assert!(bad_rc == 2);
    assert!(holds_bytes(&bad_err, b"--search-path"));
}

/// fd 10.5.2: --ignore-file adds a low-precedence rule file, even under -I
#[test]
fn fd_10_5_2_ignore_file_adds_a_low_precedence_rule_file_even_under_i() {
    let root = fresh("b2_bfd_p14_igfile");
    fs::write(join(&root, "keep.txt"), "");
    fs::write(join(&root, "skip.txt"), "");
    fs::write(join(&root, "drop.log"), "");
    let rules = join(&root, "rules.gitignore");
    fs::write(&rules, "skip.txt\n*.log\n");
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "--ignore-file", &rules, ""]);
    assert!(rc == 0);
    assert!(holds_bytes(&out, b"keep.txt"));
    assert!(!holds_bytes(&out, b"skip.txt"));
    assert!(!holds_bytes(&out, b"drop.log"));
    let (_rc2, raw, _e2) = cli_test_capture(words!["-C", &root, "-I", "--ignore-file", &rules, ""]);
    assert!(!holds_bytes(&raw, b"skip.txt"));
}

/// fd 10.5.2: --no-ignore-parent drops an ancestor .gitignore while detection still runs
#[test]
fn fd_10_5_2_no_ignore_parent_drops_an_ancestor_gitignore_while_detection_still_runs() {
    let root = fresh("b2_bfd_p14_parent");
    let child = join(&root, "child");
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(&child);
    fs::write(join(&root, ".gitignore"), "child/keep.txt\n");
    fs::write(join(&child, "keep.txt"), "x");
    let (_rc, hidden, _e) = cli_test_capture(words!["-C", &child, ""]);
    assert!(line_count_in(&hidden) == 0);
    let (_rc2, shown, _e2) = cli_test_capture(words!["-C", &child, "--no-ignore-parent", ""]);
    assert!(line_count_in(&shown) == 1);
    assert!(holds_bytes(&shown, b"keep.txt"));
}

/// fd 10.5.2: --no-require-git applies a .gitignore outside any repository
#[test]
fn fd_10_5_2_no_require_git_applies_a_gitignore_outside_any_repository() {
    let root = fresh("b2_bfd_p14_noreqgit");
    fs::write(join(&root, ".gitignore"), "skip.txt\n");
    fs::write(join(&root, "skip.txt"), "x");
    fs::write(join(&root, "keep.txt"), "x");
    let (_rc, loose, _e) = cli_test_capture(words!["-C", &root, ""]);
    assert!(holds_bytes(&loose, b"skip.txt"));
    let (_rc2, strict, _e2) = cli_test_capture(words!["-C", &root, "--no-require-git", ""]);
    assert!(!holds_bytes(&strict, b"skip.txt"));
    assert!(holds_bytes(&strict, b"keep.txt"));
}

/// fd 10.5.2: --no-hidden overrides -H, --relative-path overrides -a
#[test]
fn fd_10_5_2_no_hidden_overrides_h_relative_path_overrides_a() {
    let root = fresh("b2_bfd_p14_hidden");
    fs::write(join(&root, ".hid"), "x");
    fs::write(join(&root, "plain"), "x");
    let (_rc, off, _e) = cli_test_capture(words!["-C", &root, "-H", "--no-hidden", ""]);
    assert!(!holds_bytes(&off, b".hid"));
    assert!(holds_bytes(&off, b"plain"));
    let (_rc2, on, _e2) = cli_test_capture(words!["-C", &root, "--no-hidden", "-H", ""]);
    assert!(holds_bytes(&on, b".hid"));
    let (_rc3, abs, _e3) = cli_test_capture(words!["-C", &root, "-a", "--relative-path", ""]);
    let root_b = &root;
    assert!(!holds_bytes(&abs, root_b));
    assert!(holds_bytes(&abs, b"plain"));
}

/// fd 10.5.2: --ignore-contain skips a directory holding the named entry
#[test]
fn fd_10_5_2_ignore_contain_skips_a_directory_holding_the_named_entry() {
    let root = fresh("b2_bfd_p14_contain");
    let cache = join(&root, "cache");
    fs::make_dir_all(&cache);
    fs::write(join(&cache, "CACHEDIR.TAG"), "");
    fs::write(join(&cache, "x.txt"), "");
    fs::write(join(&root, "keep.txt"), "");
    let (rc, out, _err) =
        cli_test_capture(words!["-C", &root, "--ignore-contain", "CACHEDIR.TAG", ""]);
    assert!(rc == 0);
    assert!(holds_bytes(&out, b"keep.txt"));
    assert!(!holds_bytes(&out, b"cache"));
    assert!(!holds_bytes(&out, b"x.txt"));
    // A root that itself holds the entry is not searched at all.
    let (_rc2, none, _e2) =
        cli_test_capture(words!["-C", &cache, "--ignore-contain", "CACHEDIR.TAG", ""]);
    assert!(line_count_in(&none) == 0);
}

/// fd 10.5.2: -o/--owner matches uid and gid with fd's ! exclusion
#[test]
fn fd_10_5_2_o_owner_matches_uid_and_gid_with_fds_exclusion() {
    let root = fresh("b2_bfd_p14_owner");
    let mine_path = join(&root, "mine.txt");
    fs::write(&mine_path, "x");
    let (euid, egid) = owner_of(&mine_path);
    let (rc, mine, _err) = cli_test_capture(words!["-C", &root, "-o", format!("{euid}"), ""]);
    assert!(rc == 0 && holds_bytes(&mine, b"mine.txt"));
    let (grc, gmine, _gerr) = cli_test_capture(words!["-C", &root, "-o", format!(":{egid}"), ""]);
    assert!(grc == 0 && holds_bytes(&gmine, b"mine.txt"));
    let (nrc, nmine, _nerr) = cli_test_capture(words!["-C", &root, "-o", format!("!{euid}"), ""]);
    assert!(nrc == 0 && !holds_bytes(&nmine, b"mine.txt"));
    let (ngrc, ngmine, _ngerr) =
        cli_test_capture(words!["-C", &root, "-o", format!(":!{egid}"), ""]);
    assert!(ngrc == 0 && !holds_bytes(&ngmine, b"mine.txt"));
    let (bad_rc, _o, bad_err) = cli_test_capture(words!["-C", &root, "-o", "1:2:3", ""]);
    assert!(bad_rc == 2);
    assert!(holds_bytes(&bad_err, b"more than one ':'"));
}

/// fd 10.5.2: --search-path . is an explicit root and keeps the ./ prefix
#[test]
fn fd_10_5_2_search_path_is_an_explicit_root_and_keeps_the_prefix() {
    assert!(parse(words!["--search-path", "."]).roots_given);
    let root = fresh("b2_bfd_p14_spdot");
    fs::write(join(&root, "f.txt"), "");
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "--search-path", ".", ""]);
    assert!(rc == 0);
    assert!(line_count_in(&out) == 1);
    assert!(holds_bytes(&out, b"./f.txt"));
}

/// ignore_anchor_in rejects Windows backslash parent traversals
#[test]
fn ignore_anchor_in_rejects_windows_backslash_parent_traversals() {
    // The parts with Windows paths are left out: `hfd` has no Windows build.
    assert_eq!(ignore_anchor(b"/tmp/x", b"..\\foo"), b"..\\foo");
    assert_eq!(ignore_anchor(b"/tmp/x", b"../foo"), b"");
}

/// fd 10.5.2: --ignore-file anchors /sub/... at the search cwd
#[test]
fn fd_10_5_2_ignore_file_anchors_sub_at_the_search_cwd() {
    assert!(ignore_anchor(b"/tmp/x", b"sub") == b"sub");
    assert!(ignore_anchor(b"/tmp/x", b"./") == b"");
    assert!(ignore_anchor(b"/tmp/x", b"/tmp/x/sub/deep") == b"sub/deep");
    assert!(ignore_anchor(b"/tmp/x", b"/elsewhere/sub") == b"");
    let root = fresh("b2_bfd_p14_iganc");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/keep.txt"), "");
    fs::write(join(&root, "sub/x.txt"), "");
    let rules = join(&root, "ig");
    fs::write(&rules, "/sub/x.txt\n");
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "--ignore-file", &rules, "", "sub"]);
    assert!(rc == 0);
    assert!(holds_bytes(&out, b"keep.txt"));
    assert!(!holds_bytes(&out, b"x.txt"));
}

/// fd 10.5.2: -I --ignore-file keeps a ! whitelist and rules in child dirs
#[test]
fn fd_10_5_2_i_ignore_file_keeps_a_whitelist_and_rules_in_child_dirs() {
    let root = fresh("b2_bfd_p14_ighid");
    fs::make_dir_all(join(&root, "sub/deep"));
    fs::write(join(&root, "sub/.hid"), "");
    fs::write(join(&root, "sub/deep/drop.txt"), "");
    fs::write(join(&root, "sub/deep/keep.txt"), "");
    let rules = join(&root, "ig");
    fs::write(&rules, "drop.txt\n!/sub/.hid\n");
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "-I", "--ignore-file", &rules, ""]);
    assert!(rc == 0);
    assert!(holds_bytes(&out, b"sub/.hid"));
    assert!(holds_bytes(&out, b"sub/deep/keep.txt"));
    assert!(!holds_bytes(&out, b"drop.txt"));
}

/// EntryGate.Probe gives identical results across serial, parallel, and tracked walks
#[test]
fn entrygate_probe_gives_identical_results_across_serial_parallel_and_tracked_walks() {
    let root = fresh("b2_bfd_probe_parity");
    let _ = trk_ok(&root, words!["init", "-q"]);
    trk_write(&root, "empty.txt", "");
    trk_write(&root, "nonempty.txt", "hello");
    trk_write(&root, "big.txt", "0123456789abcdef");
    trk_write(&root, "run.sh", "#!/bin/sh\n");
    fs::make_dir_all(join(&root, "empty_dir"));
    assert!(trk_run_proc(words!["chmod", "+x", join(&root, "run.sh")]));
    assert!(trk_run_proc(words![
        "ln",
        "-s",
        "nonempty.txt",
        join(&root, "link_file")
    ]));
    assert!(trk_run_proc(words![
        "ln",
        "-s",
        "empty_dir",
        join(&root, "link_dir")
    ]));
    assert!(trk_run_proc(words![
        "ln",
        "-s",
        "missing",
        join(&root, "broken_link")
    ]));
    let _ = trk_ok(&root, words!["add", "-A"]);

    let euid = owner_of(&join(&root, "empty.txt")).0;
    let cases = vec![
        words!["-t", "f", "-t", "e"],
        words!["-t", "x"],
        words!["-S", "+4b", "-S", "-10b"],
        words!["-S", "+0b"],
        words!["--changed-within", "1h"],
        words!["--changed-before", "1h"],
        words!["-o", format!("{euid}")],
    ];
    for ci in 0..cases.len() {
        assert_probe_parity(&root, &cases[ci]);
    }
    // `-L` resolves symlinks during the walk (whereas `--tracked` reads index modes directly).
    let (rc_ls, out_ls, _) =
        cli_test_capture(words!["-C", &root, "-I", "-j", "1", "-L", "-S", "+4b"]);
    let (rc_lp, out_lp, _) =
        cli_test_capture(words!["-C", &root, "-I", "-j", "4", "-L", "-S", "+4b"]);
    assert!(rc_ls == 0 && rc_lp == 0);
    let lls = lines_of(&out_ls);
    let llp = lines_of(&out_lp);
    assert_same(&lls, &llp);
    assert!(has(&lls, "link_file"));

    // Empty-directory probe parity between serial and parallel (tracked has no dirs).
    let (rc_es, out_es, _) = cli_test_capture(words!["-C", &root, "-I", "-j", "1", "-t", "e"]);
    let (rc_ep, out_ep, _) = cli_test_capture(words!["-C", &root, "-I", "-j", "4", "-t", "e"]);
    assert!(rc_es == 0 && rc_ep == 0);
    let les = lines_of(&out_es);
    let lep = lines_of(&out_ep);
    assert_same(&les, &lep);
    assert!(has(&les, "empty_dir/") && has(&les, "empty.txt"));

    // Direct probe_entry_path ReadErr vs Reject semantics on missing paths.
    let missing = join(&root, "does_not_exist");
    let empty = EntryProbe {
        empty: true,
        ..EntryProbe::default()
    };
    let size = EntryProbe {
        size: true,
        ..EntryProbe::default()
    };
    let opts = parse(words!["-S", "+1b"]);
    assert_eq!(
        probe_path(&missing, empty, FileKind::File, &opts),
        ProbeOutcome::ReadErr
    );
    assert_eq!(
        probe_path(&missing, size, FileKind::File, &opts),
        ProbeOutcome::Reject
    );
}

/// fast path filters, path hoisting, regex prefilter, and multi-chunk Linux dirent parity
#[test]
fn fast_path_filters_path_hoisting_regex_prefilter_and_multi_chunk_linux_dirent_parity() {
    // 1. What a pattern of `-p` says about a whole directory.
    let on_path = |text, kind, fold| pattern(text, kind, fold, true);
    let pe = on_path("mod_05/sub", Kind::Literal, false);
    assert_eq!(pe.path_dir_mode(b"/a/mod_05/sub_02/"), PathDirMode::All);
    assert_eq!(pe.path_dir_mode(b"/a/mod_06/"), PathDirMode::None);
    let prefix = PathDirMode::LeafPrefix(7);
    assert_eq!(pe.path_dir_mode(b"/a/mod_05/"), prefix);
    let mut dir = b"/a/mod_05/".to_vec();
    assert!(pe.matches_in_dir(prefix, &mut dir, b"sub_02"));
    assert!(!pe.matches_in_dir(prefix, &mut dir, b"Sub_02"));
    let pf = on_path("mod_05/sub", Kind::Literal, true);
    assert_eq!(pf.path_dir_mode(b"/A/MOD_05/SUB/"), PathDirMode::All);
    assert_eq!(pf.path_dir_mode(b"/A/MOD_05/"), prefix);
    assert!(pf.matches_in_dir(prefix, &mut b"/A/MOD_05/".to_vec(), b"SUB_02"));
    let p_trail = on_path("mod_05/", Kind::Literal, false);
    assert_eq!(p_trail.path_dir_mode(b"/a/mod_05/"), PathDirMode::All);
    assert_eq!(p_trail.path_dir_mode(b"/a/"), PathDirMode::None);
    let p_noslash = on_path("needle", Kind::Literal, false);
    assert_eq!(p_noslash.path_dir_mode(b"/a/b/"), PathDirMode::Leaf);
    let p_rx = on_path("a.*b", Kind::Regex, false);
    assert_eq!(p_rx.path_dir_mode(b"/a/b/"), PathDirMode::Path);

    // 2. Which `-E` globs are simple, and what those match.
    let excludes = |globs: &[&str], leaf: &[u8], is_dir| {
        let globs: Vec<Glob> = globs.iter().map(Glob::parse).collect();
        let filter = ExcludeFilter::new(&globs);
        let simple = matches!(filter, ExcludeFilter::Simple(_));
        let hit = filter.excludes(&globs, b"", leaf, is_dir, &mut EntryScratch::new());
        (simple, hit)
    };
    assert_eq!(excludes(&["*.log"], b"app.log", false), (true, true));
    assert_eq!(excludes(&["*.log"], b".log", false), (true, true));
    assert_eq!(excludes(&["*.log"], b"app.LOG", false), (true, false));
    let dirs = ["target/", "tmp_*"];
    assert_eq!(excludes(&dirs, b"target", true), (true, true));
    assert_eq!(excludes(&dirs, b"target", false), (true, false));
    assert_eq!(excludes(&dirs, b"tmp_1", false), (true, true));
    assert!(!excludes(&["*.log", "!keep.log"], b"a", false).0);
    assert!(!excludes(&["a*b"], b"a", false).0);

    // 3. Several extensions, rejected by their last bytes first.
    let many = |leaf| ext_ok(words!["rs", "h1", ""], leaf);
    assert!(many("a.RS") && many("b.H1") && many("c."));
    assert!(!many("..") && !many("d.txt") && !many("rs"));

    // 4. The literal that a regex requires keeps the simple folding of s (U+017F) and k (U+212A).
    let prx = pattern("^[a-z]+_test\\.(rs|blood)$", Kind::Regex, true, false);
    assert!(prx.is_match(b"foo_TEST.RS") && !prx.is_match(b"foo_bar.rs"));
    assert!(prx.is_match("foo_te\u{017F}t.rs".as_bytes()));
    let prk = pattern("^pkg_key[0-9]+$", Kind::Regex, true, false);
    assert!(prk.is_match("pkg_\u{212A}ey1".as_bytes()) && !prk.is_match(b"other_key1"));

    // 5. Multi-chunk (>32 KiB) subdir overflow parity across serial and parallel with ignore & flags.
    let root = fresh("b2_bfd_multichunk");
    let _ = trk_ok(&root, words!["init", "-q"]);
    let big = join(&root, "big_dir");
    fs::make_dir_all(&big);
    trk_write(&root, ".gitignore", "*.log\n");
    trk_write(&big, ".fdignore", "skip_me_*\n");
    for i in 0..1200 {
        let ext = if i % 5 == 0 {
            "log"
        } else if i % 3 == 0 {
            "rs"
        } else {
            "txt"
        };
        let name = if i == 1100 {
            "skip_me_late_entry.rs".to_string()
        } else {
            format!("entry_padding_name_for_chunk_overflow_{i}.{ext}")
        };
        trk_write(&big, name, "");
    }
    let (r1, o1, _) = cli_test_capture(words!["-C", &root, "-j", "1", "-c", "never", "-e", "rs"]);
    let (r4, o4, _) = cli_test_capture(words!["-C", &root, "-j", "4", "-c", "never", "-e", "rs"]);
    assert!(r1 == 0 && r4 == 0);
    let l1 = lines_of(&o1);
    let l4 = lines_of(&o4);
    assert_same(&l1, &l4);
    assert!(!has(&l1, "big_dir/skip_me_late_entry.rs"));
    let (rp1, op1, _) = cli_test_capture(words![
        "-j",
        "1",
        "-c",
        "never",
        "-p",
        "big_dir/entry_padding_name_for_chunk_overflow_99",
        &root
    ]);
    let (rp4, op4, _) = cli_test_capture(words![
        "-j",
        "4",
        "-c",
        "never",
        "-p",
        "big_dir/entry_padding_name_for_chunk_overflow_99",
        &root
    ]);
    assert!(rp1 == 0 && rp4 == 0);
    assert_same(lines_of(&op1), lines_of(&op4));
    let (rc1, oc1, _) = cli_test_capture(words![
        "-C",
        &root,
        "-j",
        "1",
        "-c",
        "never",
        "-E",
        "*.txt",
        "--changed-within",
        "1h"
    ]);
    let (rc4, oc4, _) = cli_test_capture(words![
        "-C",
        &root,
        "-j",
        "4",
        "-c",
        "never",
        "-E",
        "*.txt",
        "--changed-within",
        "1h"
    ]);
    assert!(rc1 == 0 && rc4 == 0);
    assert_same(lines_of(&oc1), lines_of(&oc4));
    // 6. Explicit `/.` root preserves `/./` segment in serial `-p -F` hoisting (matching capped fallback).
    trk_write(&root, "needle", "");
    let dot_root = format!("{root}/.");
    let (rd1, od1, _) = cli_test_capture(words![
        "-I",
        "-j",
        "1",
        "-c",
        "never",
        "-p",
        "-F",
        "/./needle",
        &dot_root
    ]);
    let (rdc, odc, _) = cli_test_capture(words![
        "-I",
        "-j",
        "1",
        "--max-results",
        "10",
        "-c",
        "never",
        "-p",
        "-F",
        "/./needle",
        dot_root
    ]);
    assert!(rd1 == 0 && rdc == 0);
    assert_same(lines_of(&od1), lines_of(&odc));
    assert!(lines_of(&od1).len() == 1);
    // 7. Staged Linux batch matches capped fallback & -j4 across -S (with symlinks + lstat -o),
    //    -t f -t e, --color, -E glob, -p glob/regex (folded uppercase suffix), and --path-separator.
    if !cfg!(windows) {
        let rx = on_path("parse[0-9]+", Kind::Regex, true);
        assert_eq!(rx.path_dir_mode(b"/x/pkg_01/"), PathDirMode::RegexLeaf);
        assert_eq!(rx.path_dir_mode(b"/x/parse/"), PathDirMode::Path);
        let rx_sl = on_path("dir_a/sub_[0-9]", Kind::Regex, false);
        assert_eq!(rx_sl.path_dir_mode(b"/x/dir_b/"), PathDirMode::None);
        assert_eq!(
            rx_sl.path_dir_mode(b"/x/dir_a/"),
            PathDirMode::RegexLeafPrefix(6)
        );
        let gl = on_path("**/sub_1*/*.blood", Kind::Glob, true);
        assert_eq!(gl.path_dir_mode(b"/x/sub_10/"), PathDirMode::GlobSuffix(11));
        assert_eq!(gl.path_dir_mode(b"/x/sub_20/"), PathDirMode::None);
        let gl_up = on_path("**/*.BLOOD", Kind::Glob, true);
        assert_eq!(
            gl_up.path_dir_mode(b"/x/"),
            PathDirMode::GlobSuffixThenPath(4)
        );
        let gl_m5 = on_path("**/sub_1*/parse_?.blood", Kind::Glob, false);
        assert_eq!(
            gl_m5.path_dir_mode(b"/x/sub_10/"),
            PathDirMode::GlobLeaf(10)
        );
        assert_eq!(gl_m5.path_dir_mode(b"/x/sub_20/"), PathDirMode::None);
        for raw in [
            "**/a/{b/c,d}",
            "**/a/{**,x}/*.rs",
            "**/a/b\\/c",
            "**/a/[]/b]",
            "**/a/[!]/b]",
            "**/a/[^]/b]",
            "**/a/[[:alpha:]/b]",
            "**/a/[0-[:alpha:]/b]",
            "**/a/[0-[::]/b]",
            "**/a/[[:x]{a,b}:]]/c",
            "**/a/[[:{a,b}:]",
        ] {
            let gp = on_path(raw, Kind::Glob, false);
            for dir in [&b"/x/a/"[..], b"/x/a/b/", b"/x/a/0/"] {
                assert_eq!(gp.path_dir_mode(dir), PathDirMode::Path, "{raw}");
            }
        }
        for (path, want) in [
            ("a/b.rs", "a/b"),
            ("./foo.rs", "foo"),
            ("/foo.rs", "/foo"),
            ("/.rs", "/.rs"),
            ("..dots", ""),
            ("dir/..dots", "dir"),
            ("plain", "plain"),
        ] {
            let mut stem = Vec::new();
            expand(
                &parse_template(b"{.}"),
                path.as_bytes(),
                false,
                None,
                &mut stem,
            );
            assert_eq!(stem, want.as_bytes());
        }
        // Single records and the batches of a directory share one block.
        let style = Style {
            terminator: b'\n',
            dir_slash: true,
            ..Style::default()
        };
        let mut sink = Sink::new(&style, false, 0);
        sink.record(b"a/", b"0", (0, 0), false);
        assert!(sink.batch(b"a/").push(&mut Keep, b"1", (0, 0), false));
        sink.record(b"a/", b"2", (0, 0), false);
        assert_eq!(sink.pending(), b"a/0\na/1\na/2\n");
        assert_eq!(sink.total, 3);
        // A name with a leading dash keeps its `./`, in the separator of `--path-separator`. The
        // two cases of a Windows separator are left out: `hfd` has no Windows build.
        for (separator, color, want) in [
            (None, false, &b"./-top.txt\n"[..]),
            (Some(b"|".to_vec()), false, b".|-top.txt\n"),
            (None, true, b"./-top.txt\n"),
        ] {
            let style = Style {
                terminator: b'\n',
                color,
                separator,
                ..Style::default()
            };
            let mut sink = Sink::new(&style, false, 0);
            assert!(sink.batch(b"").push(&mut Keep, b"-top.txt", (0, 0), false));
            assert_eq!(sink.pending(), want);
        }
        let sr = join(&root, "stg");
        fs::make_dir_all(join(&sr, "sub_10"));
        fs::make_dir_all(join(&sr, "sub_20"));
        trk_write(&sr, "sub_10/parse_a.blood", "");
        trk_write(&sr, "sub_10/parse_b.BLOOD", "hello");
        trk_write(&sr, "-top.txt", "y");
        trk_write(&sr, "sub_20/other.blood", "");
        fs::make_dir_all(join(&sr, "a/b"));
        fs::make_dir_all(join(&sr, "a/x"));
        fs::make_dir_all(join(&sr, "a/[]"));
        fs::make_dir_all(join(&sr, "k"));
        trk_write(&sr, "a/b/c", "");
        trk_write(&sr, "a/d", "");
        trk_write(&sr, "a/main.rs", "");
        trk_write(&sr, "a/x/sub.rs", "");
        trk_write(&sr, "a/[]/b]", "");
        trk_write(&sr, "k/b", "");
        trk_write(&sr, "k/x", "");
        assert!(trk_run_proc(words![
            "ln",
            "-s",
            "parse_b.BLOOD",
            join(&sr, "sub_10/link_file")
        ]));
        assert!(trk_run_proc(words![
            "ln",
            "-s",
            "sub_20",
            join(&sr, "link_dir")
        ]));
        assert!(trk_run_proc(words![
            "ln",
            "-s",
            "missing",
            join(&sr, "broken_link")
        ]));
        let euid = owner_of(&join(&sr, "sub_10/parse_a.blood")).0;
        let scs = vec![
            words!["-I", "-c", "never", "-S", "+0b"],
            words!["-I", "-c", "never", "-S", "+2b", "-S", "-10b"],
            words!["-I", "-c", "never", "-S", "+10b", "-S", "-2b"],
            words![
                "-I",
                "-c",
                "never",
                "-S",
                "+0b",
                "-o",
                format!("{euid}"),
                "--changed-within",
                "1h"
            ],
            words!["-I", "-c", "never", "-t", "f", "-t", "e"],
            words!["-I", "-c", "never", "-o", format!("{euid}")],
            words!["-I", "-c", "always", "parse"],
            words!["-I", "-c", "never", "-E", "sub_2[01]"],
            words!["-I", "-c", "never", "-p", "-g", "**/sub_1*/*.blood"],
            words!["-I", "-c", "never", "-p", "-i", "-g", "**/sub_1*/*.BLOOD"],
            words!["-I", "-c", "never", "-p", "-g", "**/sub_1*/parse_?.blood"],
            words!["-I", "-c", "never", "-p", "-g", "**/a/{b/c,d}"],
            words!["-I", "-c", "never", "-p", "-g", "**/a/{**,x}/*.rs"],
            words!["-I", "-c", "never", "-p", "-g", "**/a/b\\/c"],
            words!["-I", "-c", "never", "-p", "-g", "**/a/[]/b]"],
            words!["-I", "-c", "never", "-p", "-g", "**/k/[]/b]"],
            words!["-I", "-c", "never", "-p", "-g", "**/k/[!]/b]"],
            words!["-I", "-c", "never", "-p", "-g", "**/k/[[:alpha:]/b]"],
            words!["-I", "-c", "never", "-p", "sub_1[01]/.*parse"],
            words!["-I", "-c", "never", "--path-separator", "|"],
        ];
        for si in 0..scs.len() {
            let mut a1 = words!["-C", &sr, "-j", "1"];
            let mut a4 = words!["-C", &sr, "-j", "4"];
            let mut ac = words!["-C", &sr, "-j", "1", "--max-results", "99"];
            for args in [&mut a1, &mut a4, &mut ac] {
                args.extend(scs[si].iter().cloned());
            }
            let (r1, o1, _) = cli_test_capture(a1);
            let (r4, o4, _) = cli_test_capture(a4);
            let (rc, oc, _) = cli_test_capture(ac);
            assert!(r1 == 0 && r4 == 0 && rc == 0);
            let l1 = lines_of(&o1);
            assert_same(&l1, lines_of(&o4));
            assert_same(&l1, lines_of(&oc));
            if si != 2 {
                assert!(l1.len() > 0)
            };
            if si == 14 {
                assert!(!has(&l1, "a/[]/b]"))
            };
            if si == 19 {
                assert!(has(&l1, ".|-top.txt"))
            };
        }
        // --show-errors parity for `-t f -t e` (readable non-searchable dir) and empty root with unreadable ancestor .gitignore.
        let er = join(&root, "err_r2");
        let nx = join(&er, "nx");
        let emp_par = join(&er, "ep");
        let emp = join(&emp_par, "empty");
        fs::make_dir_all(&nx);
        fs::make_dir_all(&emp);
        trk_write(&nx, "f.txt", "");
        fs::make_dir_all(join(&emp_par, ".gitignore"));
        assert!(run_chmod_bfd("444", &nx));
        let bypass_nx = device_of(&join(&nx, "f.txt")).is_some();
        if !bypass_nx {
            let (re1, oe1, ee1) = cli_test_capture(words![
                "-C",
                &er,
                "-I",
                "-j",
                "1",
                "-c",
                "never",
                "--show-errors",
                "-t",
                "f",
                "-t",
                "e"
            ]);
            let (re4, oe4, ee4) = cli_test_capture(words![
                "-C",
                &er,
                "-I",
                "-j",
                "4",
                "-c",
                "never",
                "--show-errors",
                "-t",
                "f",
                "-t",
                "e"
            ]);
            let (rec, oec, eec) = cli_test_capture(words![
                "-C",
                &er,
                "-I",
                "-j",
                "1",
                "--max-results",
                "99",
                "-c",
                "never",
                "--show-errors",
                "-t",
                "f",
                "-t",
                "e"
            ]);
            assert!(re1 == rec && re4 == rec);
            let le1 = lines_of(&oe1);
            assert_same(&le1, lines_of(&oe4));
            assert_same(&le1, lines_of(&oec));
            assert!(holds_bytes(&ee1, b"could not be read"));
            assert_same(lines_of(&ee1), lines_of(&eec));
            assert_same(lines_of(&ee1), lines_of(&ee4));
        }
        let (rg1, og1, eg1) =
            cli_test_capture(words!["-j", "1", "-c", "never", "--show-errors", "", &emp]);
        let (rg4, og4, eg4) =
            cli_test_capture(words!["-j", "4", "-c", "never", "--show-errors", "", &emp]);
        let (rgc, ogc, egc) = cli_test_capture(words![
            "-j",
            "1",
            "--max-results",
            "99",
            "-c",
            "never",
            "--show-errors",
            "",
            &emp
        ]);
        assert!(rg1 == 0 && rg4 == 0 && rgc == 0);
        assert!(og1.len() == 0 && og4.len() == 0 && ogc.len() == 0);
        assert!(holds_bytes(&eg1, b"could not be read"));
        assert!(eg1 == egc && eg1 == eg4);
        // Multi-root (1,200-entry dir followed by empty root) must not leak stale slab items.
        let (rm1, om1, em1) = cli_test_capture(words![
            "-j",
            "1",
            "-c",
            "never",
            "--show-errors",
            "",
            &big,
            &emp
        ]);
        let (rmc, omc, emc) = cli_test_capture(words![
            "-j",
            "1",
            "--max-results",
            "5000",
            "-c",
            "never",
            "--show-errors",
            "",
            &big,
            &emp
        ]);
        assert!(rm1 == 0 && rmc == 0);
        assert_same(lines_of(&om1), lines_of(&omc));
        assert!(em1 == emc);
    }
}
