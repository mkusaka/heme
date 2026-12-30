//! The parallel loop finds what the serial walk finds, through the public interface alone.

use heme_rt::sync::Mutex;
use heme_rt::{DirFd, FileKind, OsPath, Str};
use heme_walk::{
    DigBank, DirIgnore, DirJob, EntryKind, EntryScratch, GitIgnorePolicy, IgnoreOptions, Options,
    RawListConfig, StealShared, StealWorker, ToolIgnore, Walk, build_root_ignore_with_tool_options,
    compute_fd_plan, detach_job_pin, extend_dir_ignore_with_tool_options, hidden_allowed,
    list_dir_raw, open_dir_under_opt, publish_and_release_dig, resolve_dig,
};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const POLICY: GitIgnorePolicy = GitIgnorePolicy::RepoOnly;
const TOOL: ToolIgnore = ToolIgnore::Rgignore;
const LIST: RawListConfig = RawListConfig {
    scan_ignore_dots: true,
    sort_entries: false,
    files_and_dirs_only: false,
    drop_hidden: false,
    drop_hidden_dirs: false,
    nul_terminate: false,
    filter_files: false,
    follow: false,
    want_meta: false,
};

fn parallel(root_path: &str, workers: usize) -> Vec<Vec<u8>> {
    let options = IgnoreOptions::default();
    let root = DirFd::open_dir(root_path).unwrap();
    let (mut dent, mut names, mut items) = (Vec::new(), Vec::new(), Vec::new());
    let again = DirFd::open_dir(root_path).unwrap();
    let dots = list_dir_raw(&again, LIST, |_| true, &mut dent, &mut names, &mut items).unwrap();
    let rules = build_root_ignore_with_tool_options(
        root_path.as_bytes(),
        &root,
        dots,
        POLICY,
        &None::<Str>,
        TOOL,
        options,
        &mut Vec::new(),
    );
    let bank = Mutex::new(DigBank::new());
    let found = std::sync::Mutex::new(Vec::new());
    let mut seeds = vec![DirJob::root(root_path, 0, 0, true)];
    let shared = StealShared::new(&mut seeds, 1, workers as u64, 0);
    let run = || {
        let mut worker = StealWorker::new(compute_fd_plan(workers as u64).pin_budget);
        let (mut current, mut children) = (None, Vec::new());
        let (mut dent, mut names, mut items) = (Vec::new(), Vec::new(), Vec::new());
        let mut scratch = EntryScratch::new();
        while let Some(active) = worker.next_job(&shared, current.take(), || ()) {
            let (mut job, parent) = (active.job, active.parent_dir);
            if let Some(parent) = parent {
                DirFd::close_quiet(parent);
            }
            let dir = open_dir_under_opt(&root, &job.path_cstr, job.rel_off, false).unwrap();
            detach_job_pin(&mut job, &worker.pins);
            names.clear();
            items.clear();
            let dots =
                list_dir_raw(&dir, LIST, |_| true, &mut dent, &mut names, &mut items).unwrap();
            let full = &job.path_cstr[..job.full_len() as usize];
            let rel = full.get(job.rel_off as usize..).unwrap_or_default();
            let mut dig = resolve_dig(&bank, job.pre_own_dsize);
            if job.depth == 0 {
                dig = DirIgnore::root(rules.in_repo);
            } else {
                extend_dir_ignore_with_tool_options(
                    &mut dig,
                    &dir,
                    full,
                    rel,
                    dots,
                    POLICY,
                    TOOL,
                    options,
                    &mut Vec::new(),
                );
            }
            for item in &items {
                let name = &names[item.off as usize..][..item.len as usize];
                scratch.reset();
                let kind = match item.kind {
                    FileKind::Dir => EntryKind::Dir,
                    _ => EntryKind::File,
                };
                let verdict = rules.entry_verdict(&dig, rel, name, kind, &mut scratch);
                let hidden = name[0] == b'.' && !hidden_allowed(false, verdict);
                if hidden || verdict == Some(true) {
                    continue;
                }
                let child = job.child(0, 0, name, 0, 0, false);
                let end = child.full_len() as usize;
                let path = child.path_cstr[child.rel_off as usize..end].to_vec();
                found.lock().unwrap().push(path);
                if matches!(item.kind, FileKind::Dir) {
                    children.push(child);
                }
            }
            let id = publish_and_release_dig(&bank, dig, children.len() as u64, 0);
            for child in &mut children {
                child.pre_own_dsize = id;
            }
            current = worker
                .dispatch_children(&shared, job.depth, dir, &mut children)
                .1;
        }
        assert!(worker.close(current).is_empty());
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            scope.spawn(run);
        }
        run();
    });
    assert!(StealShared::finish(shared).1.is_empty());
    assert_eq!(bank.into_inner().live_slots(), 0);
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
    let root = dir.path().to_str().unwrap();
    let mut walk = Walk::new(Options::new(vec![OsPath::from_bytes(
        dir.path().as_os_str().as_bytes(),
    )]));
    let mut want: Vec<Vec<u8>> = std::iter::from_fn(|| walk.next_raw())
        .map(|e| e.rel.into_bytes())
        .collect();
    want.sort();
    assert!(want.len() > 50);
    for workers in [1, 2, 8] {
        assert_eq!(parallel(root, workers), want, "{workers} workers");
    }
}
