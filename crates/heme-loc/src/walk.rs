//! The parallel walk: each directory is one job that lists, filters and counts its files.
use crate::lang::{LANGS, detect};
use crate::scan::{Buffer, Counts, count_fd};
use crate::sys;
use heme_walk::{
    DigBank, DirFd, DirIgnore, DirMeta, EntryKind, EntryScratch, Errno, FileKind, GitIgnorePolicy,
    Glob, IgnoreOptions, MAX_DEPTH, RawDirItem, RawListConfig, RootIgnore, ToolIgnore,
    build_root_ignore_with_tool_options, exclude_verdict_entry,
    extend_dir_ignore_with_tool_options, hidden_allowed, join_path_cstr, list_dir_raw, new_cstr,
    open_dir_under, publish_and_release_dig, release_dig, retain_dig,
};
use std::collections::VecDeque;
use std::ffi::CStr;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

const OPTIONS: IgnoreOptions = IgnoreOptions {
    no_ignore_dot: false,
    no_ignore_global: false,
    no_ignore_exclude: false,
    no_ignore_files: false,
    ignore_file_case_insensitive: false,
    no_ignore_parent: false,
    report_non_utf8: true,
};

pub struct Settings {
    /// Whether each language of [`LANGS`] was asked for.
    pub langs: [bool; LANGS.len()],
    pub hidden: bool,
    pub no_ignore: bool,
    /// Keep one row per file.
    pub files: bool,
    /// File rows are relative to the walked root.
    pub relative: bool,
    pub excludes: Vec<Glob>,
    /// The global gitignore.
    pub global: Option<Vec<u8>>,
}

pub struct FileRow {
    pub path: String,
    pub lang: usize,
    pub counts: Counts,
}

pub struct Results {
    pub totals: [Counts; LANGS.len()],
    pub rows: Vec<FileRow>,
    pub errors: Vec<String>,
}

impl Results {
    pub fn new() -> Results {
        Results {
            totals: [Counts::default(); LANGS.len()],
            rows: Vec::new(),
            errors: Vec::new(),
        }
    }
    fn record(&mut self, lang: usize, counts: Counts, label: Option<String>) {
        self.totals[lang].add(&counts);
        if let Some(path) = label {
            self.rows.push(FileRow { path, lang, counts });
        }
    }
    fn fail(&mut self, path: &[u8], errno: i32) {
        self.errors
            .push(format!("{}: {}", shown(path), sys::message(errno)));
    }
    fn unread(&mut self, path: &str) {
        self.errors.push(format!("{path}: could not be read"));
    }
    fn merge(&mut self, o: Results) {
        for (t, x) in self.totals.iter_mut().zip(&o.totals) {
            t.add(x);
        }
        self.rows.extend(o.rows);
        self.errors.extend(o.errors);
    }
}

/// A path for people: backslashes doubled, bytes that are not UTF-8 as `\xHH`.
pub fn shown(path: &[u8]) -> String {
    if memchr::memchr(b'\\', path).is_none()
        && let Ok(s) = std::str::from_utf8(path)
    {
        return s.into();
    }
    let mut out = String::with_capacity(path.len());
    for chunk in path.utf8_chunks() {
        out.push_str(&chunk.valid().replace('\\', "\\\\"));
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

fn pick(s: &Settings, name: &[u8]) -> Option<usize> {
    detect(name).filter(|l| s.langs[*l])
}

/// The counts of an open file; `None` when it is not regular or is binary. On the file system
/// `local` a read that gives less than it could means the end of the file.
fn count_file(
    fd: &OwnedFd,
    lang: usize,
    local: Option<u64>,
    buf: &mut Buffer,
) -> Result<Option<Counts>, i32> {
    let st = sys::fstat(fd.as_raw_fd())?;
    match st.st_mode & libc::S_IFMT {
        libc::S_IFREG => {}
        libc::S_IFDIR => return Err(libc::EISDIR),
        _ => return Ok(None),
    }
    let sure = local == Some(st.st_dev as u64) && st.st_size > 0;
    let size = sure.then_some(st.st_size as usize);
    count_fd(fd.as_raw_fd(), LANGS[lang].spec, buf, size)
}

/// The device of `dir`, if its file system is a local one of Linux.
#[cfg(target_os = "linux")]
fn local_device(dir: &DirFd) -> Option<u64> {
    // ext4, XFS, Btrfs, tmpfs and ZFS.
    const LOCAL: [u64; 5] = [0xEF53, 0x5846_5342, 0x9123_683E, 0x0102_1994, 0x2FC1_2FC1];
    let magic = sys::file_system(dir.as_raw_fd()).ok()?;
    let st = sys::fstat(dir.as_raw_fd()).ok()?;
    LOCAL.contains(&magic).then_some(st.st_dev as u64)
}

#[cfg(not(target_os = "linux"))]
fn local_device(_: &DirFd) -> Option<u64> {
    None
}

/// Counts a file named on the command line, following symbolic links.
pub fn count_root_file(path: &Path, s: &Settings, out: &mut Results) {
    let raw = path.as_os_str().as_bytes();
    let Some(lang) = pick(s, path.file_name().map_or(raw, OsStrExt::as_bytes)) else {
        return;
    };
    let counts =
        sys::open(raw, 0).and_then(|fd| count_file(&fd, lang, None, &mut Buffer::default()));
    match counts {
        Ok(Some(c)) => out.record(lang, c, s.files.then(|| shown(raw))),
        Ok(None) => {}
        Err(e) => out.fail(raw, e),
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A directory to visit. The path ends with a NUL.
pub struct Job {
    pub path: Vec<u8>,
    pub depth: usize,
    /// The rules of the directories above, in the bank. 0 for those of the root alone.
    pub rules: u64,
}

/// The jobs that wait. It is empty for good when no job is waiting or running.
pub struct Pool {
    pub jobs: Mutex<VecDeque<Job>>,
    ready: Condvar,
    pub live: AtomicUsize,
    pub bank: Mutex<DigBank>,
}

impl Pool {
    pub fn new() -> Pool {
        Pool {
            jobs: Mutex::default(),
            ready: Condvar::new(),
            live: AtomicUsize::new(0),
            bank: Mutex::new(DigBank::new()),
        }
    }

    fn send(&self, subs: &mut Vec<Vec<u8>>, depth: usize, rules: u64) {
        if subs.is_empty() {
            return;
        }
        self.live.fetch_add(subs.len(), Ordering::AcqRel);
        let count = subs.len();
        let jobs = subs.drain(..).rev();
        lock(&self.jobs).extend(jobs.map(|path| Job { path, depth, rules }));
        if count == 1 {
            self.ready.notify_one();
        } else {
            self.ready.notify_all();
        }
    }

    fn next(&self) -> Option<Job> {
        let mut jobs = lock(&self.jobs);
        loop {
            if let Some(job) = jobs.pop_front() {
                return Some(job);
            }
            if self.live.load(Ordering::Acquire) == 0 {
                return None;
            }
            let woken = self.ready.wait(jobs);
            jobs = woken.unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn finish(&self) {
        if self.live.fetch_sub(1, Ordering::AcqRel) == 1 {
            // Under the lock, so that nobody starts to wait in between.
            let _jobs = lock(&self.jobs);
            self.ready.notify_all();
        }
    }
}

/// What stays the same during the walk of one root.
pub struct Walk<'a> {
    pub s: &'a Settings,
    pub list: RawListConfig,
    pub root: DirFd,
    pub rules: RootIgnore,
    /// Where the part of a path below the root starts.
    pub rel: usize,
    /// See [`count_file`].
    pub local: Option<u64>,
}

/// Buffers of one worker.
#[derive(Default)]
pub struct Worker {
    dents: Vec<u8>,
    pub names: Vec<u8>,
    items: Vec<RawDirItem>,
    file: Buffer,
    scratch: EntryScratch,
    /// The kept subdirectories and files of the directory in hand.
    subs: Vec<Vec<u8>>,
    pub kept: Vec<(RawDirItem, usize)>,
}

fn without_nul(path: &[u8]) -> &[u8] {
    path.strip_suffix(b"\0").unwrap_or(path)
}

impl Worker {
    fn list(&mut self, dir: &DirFd, cfg: RawListConfig, s: &Settings) -> Result<DirMeta, Errno> {
        let keep = |name: &[u8]| pick(s, name).is_some();
        let (dents, names) = (&mut self.dents, &mut self.names);
        list_dir_raw(dir, cfg, keep, dents, names, &mut self.items)
    }

    /// Sorts what was listed into files to count and directories to visit. `--exclude` decides
    /// first, then the ignore files, then the rule that hidden entries and `.git` are skipped
    /// unless one of them asks for the entry.
    fn filter(
        &mut self,
        w: &Walk,
        path: &[u8],
        depth: usize,
        rules: &DirIgnore,
        out: &mut Results,
    ) {
        let s = w.s;
        let rel = without_nul(path).get(w.rel..).unwrap_or_default();
        self.subs.clear();
        self.kept.clear();
        for item in &self.items {
            let name = item.name(&self.names);
            let dir = item.kind == FileKind::Dir;
            let lang = if dir { None } else { pick(s, name) };
            if !dir && lang.is_none() {
                continue;
            }
            let kind = if dir { EntryKind::Dir } else { EntryKind::File };
            let git = name == b".git";
            let mut wanted = false;
            if !s.excludes.is_empty() {
                self.scratch.reset();
                match exclude_verdict_entry(&s.excludes, rel, name, kind, &mut self.scratch) {
                    Some(true) => continue,
                    verdict => wanted = verdict.is_some(),
                }
            }
            let mut verdict = None;
            if !s.no_ignore && (!wanted || git) {
                self.scratch.reset();
                verdict = w
                    .rules
                    .entry_verdict(rules, rel, name, kind, &mut self.scratch);
            }
            let hidden = name.starts_with(b".") && !s.hidden && !hidden_allowed(wanted, verdict);
            if git && verdict != Some(false) || hidden || !wanted && verdict == Some(true) {
                continue;
            }
            match lang {
                Some(lang) => self.kept.push((*item, lang)),
                None if depth + 1 < MAX_DEPTH => self.subs.push(join_path_cstr(path, name)),
                None => out.unread(&shown(without_nul(&join_path_cstr(path, name)))),
            }
        }
    }

    pub fn count(&mut self, w: &Walk, dir: &DirFd, path: &[u8], out: &mut Results) {
        // The labels of all files start the same.
        let from = if w.s.relative { w.rel } else { 0 };
        let mut label = without_nul(path).get(from..).unwrap_or_default().to_vec();
        if !label.is_empty() && !label.ends_with(b"/") {
            label.push(b'/');
        }
        let prefix = label.len();
        for (item, lang) in &self.kept {
            let (from, len) = (item.off as usize, item.len as usize);
            // The list was made with a NUL after each name.
            let name = CStr::from_bytes_with_nul(&self.names[from..=from + len]);
            let counts = name.map_err(|_| Errno(libc::EINVAL)).and_then(|name| {
                let fd = dir.open_at(name, libc::O_NONBLOCK | libc::O_NOFOLLOW)?;
                count_file(&fd, *lang, w.local, &mut self.file).map_err(Errno)
            });
            match counts {
                Ok(Some(c)) => {
                    let label = w.s.files.then(|| {
                        label.truncate(prefix);
                        label.extend_from_slice(item.name(&self.names));
                        shown(&label)
                    });
                    out.record(*lang, c, label);
                }
                Ok(None) => {}
                Err(e) => {
                    let full = join_path_cstr(path, item.name(&self.names));
                    out.fail(without_nul(&full), e.0);
                }
            }
        }
    }

    /// Opens and lists the directory `path`.
    pub fn open(&mut self, w: &Walk, path: &[u8]) -> Result<(DirFd, DirMeta), Errno> {
        let dir = open_dir_under(&w.root, path, w.rel)?;
        let dots = self.list(&dir, w.list, w.s)?;
        Ok((dir, dots))
    }

    fn visit(&mut self, w: &Walk, pool: &Pool, job: &Job, out: &mut Results) {
        let (dir, dots) = match self.open(w, &job.path) {
            Ok(d) => d,
            Err(e) => {
                release_dig(&pool.bank, job.rules);
                return out.fail(without_nul(&job.path), e.0);
            }
        };
        let mut rules = match job.rules {
            0 => DirIgnore::root(w.rules.in_repo),
            id => lock(&pool.bank).snapshot(id),
        };
        let mut changed = false;
        if !w.s.no_ignore {
            let path = without_nul(&job.path);
            let rel = path.get(w.rel..).unwrap_or_default();
            let mut failed = Vec::new();
            changed = extend_dir_ignore_with_tool_options(
                &mut rules,
                &dir,
                path,
                rel,
                &dots,
                GitIgnorePolicy::Always,
                ToolIgnore::Rgignore,
                &OPTIONS,
                &mut failed,
            );
            failed.iter().for_each(|p| out.unread(p));
        }
        self.filter(w, &job.path, job.depth, &rules, out);
        // The children share one copy of the rules. The last one to need it frees it.
        let count = self.subs.len() as u64;
        let differs = rules.has_rules() || rules.in_repo != w.rules.in_repo || rules.hide_root_git;
        let shared = if !changed {
            match count {
                0 => release_dig(&pool.bank, job.rules),
                n => retain_dig(&pool.bank, job.rules, n - 1),
            }
            job.rules
        } else if count > 0 && differs {
            publish_and_release_dig(&pool.bank, rules, count, job.rules)
        } else {
            release_dig(&pool.bank, job.rules);
            0
        };
        pool.send(&mut self.subs, job.depth + 1, shared);
        self.count(w, &dir, &job.path, out);
    }

    pub fn run(&mut self, w: &Walk, pool: &Pool, out: &mut Results) {
        while let Some(job) = pool.next() {
            self.visit(w, pool, &job, out);
            pool.finish();
        }
    }
}

/// Counts a directory tree with this many threads. Links below the root are not followed. The root
/// is `depth` directories deep.
pub fn count_tree(root: &Path, depth: usize, s: &Settings, workers: usize, out: &mut Results) {
    let raw = root.as_os_str().as_bytes();
    if let Err(e) = walk(raw, depth, s, workers, out) {
        out.fail(raw, e.0);
    }
}

fn walk(
    raw: &[u8],
    depth: usize,
    s: &Settings,
    workers: usize,
    out: &mut Results,
) -> Result<(), Errno> {
    let path = new_cstr(raw);
    let root = DirFd::open_path_bytes(raw, true)?;
    let list = RawListConfig {
        scan_ignore_dots: !s.no_ignore,
        sort_entries: false,
        files_and_dirs_only: true,
        drop_hidden: !s.hidden && s.no_ignore && s.excludes.is_empty(),
        drop_hidden_dirs: false,
        nul_terminate: true,
        filter_files: true,
        follow: false,
        want_meta: false,
    };
    let mut first = Worker::default();
    let dots = first.list(&root, list, s)?;
    let rules = if s.no_ignore {
        RootIgnore::empty()
    } else {
        let mut failed = Vec::new();
        let rules = build_root_ignore_with_tool_options(
            raw,
            &root,
            &dots,
            GitIgnorePolicy::Always,
            s.global.as_deref(),
            ToolIgnore::Rgignore,
            &OPTIONS,
            &mut failed,
        );
        failed.iter().for_each(|p| out.unread(p));
        rules
    };
    let w = Walk {
        s,
        list,
        local: local_device(&root),
        root,
        rel: join_path_cstr(&path, b"x").len() - 2,
        rules,
    };
    first.filter(&w, &path, depth, &DirIgnore::root(w.rules.in_repo), out);
    let pool = Pool::new();
    let deeper = !first.subs.is_empty();
    pool.send(&mut first.subs, depth + 1, 0);
    std::thread::scope(|scope| {
        let others = if deeper { workers.max(1) - 1 } else { 0 };
        let start = |_| {
            let work = || {
                let mut out = Results::new();
                Worker::default().run(&w, &pool, &mut out);
                out
            };
            // This thread does everything if there cannot be another one.
            std::thread::Builder::new().spawn_scoped(scope, work).ok()
        };
        let others: Vec<_> = (0..others).filter_map(start).collect();
        first.count(&w, &w.root, &path, out);
        first.run(&w, &pool, out);
        for t in others {
            out.merge(t.join().expect("no panics"));
        }
    });
    Ok(())
}
