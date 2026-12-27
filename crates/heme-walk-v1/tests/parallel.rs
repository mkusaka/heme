//! The parallel loop of `docs/tools/heme-walk.md` finds what the serial walk finds, through the
//! public interface alone.

use heme_walk::{
    DigBank, DirFd, DirIgnore, DirJob, EntryKind, EntryScratch, FileKind, GitIgnorePolicy,
    IgnoreOptions, RawListConfig, RawOptions, RawWalk, RootIgnore, StealConfig, StealShared,
    StealWorker, ToolIgnore, build_root_ignore_with_tool_options, compute_fd_plan, detach_job_pin,
    extend_dir_ignore_with_tool_options, hidden_allowed, list_dir_raw, publish_and_release_dig,
    resolve_dig,
};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::Mutex;

const POLICY: GitIgnorePolicy = GitIgnorePolicy::RepoOnly;
const TOOL: ToolIgnore = ToolIgnore::Rgignore;

fn parallel(root_path: &[u8], workers: usize) -> Vec<Vec<u8>> {
    let options = IgnoreOptions::default();
    let root = DirFd::open(root_path, true).unwrap();
    let cfg = RawListConfig::default();
    let (mut dent, mut names, mut items) = (Vec::new(), Vec::new(), Vec::new());
    let again = DirFd::open(root_path, true).unwrap();
    let dots = list_dir_raw(&again, cfg, |_| true, &mut dent, &mut names, &mut items).unwrap();
    let rules: RootIgnore = build_root_ignore_with_tool_options(
        root_path,
        &root,
        &dots,
        POLICY,
        None,
        TOOL,
        &options,
        &mut Vec::new(),
    );
    let bank = Mutex::new(DigBank::new());
    let found = Mutex::new(Vec::new());
    let config = StealConfig {
        workers,
        deadline: None,
    };
    let shared = StealShared::new(vec![DirJob::root(root_path, 0, 0, true)], 1, config);
    let run = || {
        let mut worker = StealWorker::new(compute_fd_plan(workers).pin_budget);
        let (mut current, mut children) = (None, Vec::new());
        let (mut dent, mut names, mut items) = (Vec::new(), Vec::new(), Vec::new());
        let mut scratch = EntryScratch::new();
        while let Some(mut active) = worker.next_job(&shared, current.take(), || ()) {
            let job = &active.job;
            let parent = active.parent_dir.as_ref();
            let dir = job.open(&root, parent, &worker.pins, false).unwrap();
            detach_job_pin(&mut active.job, &mut worker.pins);
            let job = &active.job;
            let dots =
                list_dir_raw(&dir, cfg, |_| true, &mut dent, &mut names, &mut items).unwrap();
            let rel = job.rel_path();
            let mut dig = resolve_dig(&bank, job.pre_own_dsize);
            if job.depth == 0 {
                dig = DirIgnore::root(rules.in_repo);
            } else {
                extend_dir_ignore_with_tool_options(
                    &mut dig,
                    &dir,
                    job.full_path(),
                    rel,
                    &dots,
                    POLICY,
                    TOOL,
                    &options,
                    &mut Vec::new(),
                );
            }
            for item in &items {
                let name = item.name(&names);
                scratch.reset();
                let kind = EntryKind::from(item.kind);
                let verdict = rules.entry_verdict(&dig, rel, name, kind, &mut scratch);
                let hidden = name[0] == b'.' && !hidden_allowed(false, verdict);
                if hidden || verdict == Some(true) {
                    continue;
                }
                let child = job.child(0, 0, name, 0, 0, false);
                found.lock().unwrap().push(child.rel_path().to_vec());
                if item.kind == FileKind::Dir {
                    children.push(child);
                }
            }
            let id = publish_and_release_dig(&bank, dig, children.len() as u64, 0);
            for child in &mut children {
                child.pre_own_dsize = id;
            }
            current = worker.dispatch_children(&shared, job.depth, dir, &mut children);
        }
        assert!(worker.close(current).is_empty());
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            scope.spawn(run);
        }
        run();
    });
    assert!(shared.finish().1.is_empty());
    assert_eq!(bank.into_inner().unwrap().live_slots(), 0);
    let mut found = found.into_inner().unwrap();
    found.sort();
    found
}

/// A tree with nested repositories, ignore files and hidden entries at several depths.
fn build(dir: &Path, depth: u32) {
    for name in ["a.rs", "b.log", ".hidden", "keep.log", "c.txt"] {
        std::fs::write(dir.join(name), "x").unwrap();
    }
    if depth.is_multiple_of(2) {
        std::fs::write(dir.join(".gitignore"), "*.log\n!keep.log\nskip/\n").unwrap();
    }
    if depth == 2 {
        std::fs::create_dir(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".ignore"), "!.hidden\nc.txt\n").unwrap();
    }
    if depth < 4 {
        for name in ["one", "two", "skip", ".dot"] {
            let sub = dir.join(name);
            std::fs::create_dir(&sub).unwrap();
            build(&sub, depth + 1);
        }
    }
}

#[test]
fn the_parallel_loop_finds_what_the_serial_walk_finds() {
    let dir = tempfile::tempdir().unwrap();
    build(dir.path(), 0);
    let root = dir.path().as_os_str().as_bytes();
    let mut want: Vec<Vec<u8>> = RawWalk::new(RawOptions::new([root]))
        .map(|entry| entry.rel)
        .collect();
    want.sort();
    assert!(want.len() > 50);
    for workers in [1, 2, 8] {
        assert_eq!(parallel(root, workers), want, "{workers} workers");
    }
}
