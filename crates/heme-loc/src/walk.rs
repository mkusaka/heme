//! The parallel walk: each directory is one task that lists, filters and counts its files.
use crate::glob::Rule;
use crate::ignore::{self, Dots, Entry, Level, Root};
use crate::lang::{LANGS, detect};
use crate::scan::{Counts, count};
use crate::sys;
use rayon::Scope;
use std::cell::RefCell;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Directories below this depth are reported instead of entered.
const MAX_DEPTH: usize = 4096;

pub struct Settings {
    /// Whether each language of [`LANGS`] was asked for.
    pub langs: [bool; LANGS.len()],
    pub hidden: bool,
    pub no_ignore: bool,
    /// Keep one row per file.
    pub files: bool,
    /// File rows are relative to the walked root.
    pub relative: bool,
    pub excludes: Vec<Rule>,
    pub global: Option<PathBuf>,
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

/// The counts of a file; `None` when it is not regular or is binary.
fn count_file(path: &[u8], lang: usize, flags: i32) -> Result<Option<Counts>, i32> {
    thread_local! {
        static BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }
    let fd = sys::open(path, flags)?;
    let st = sys::fstat(fd.as_raw_fd())?;
    match st.st_mode & libc::S_IFMT {
        libc::S_IFREG => {}
        libc::S_IFDIR => return Err(libc::EISDIR),
        _ => return Ok(None),
    }
    BUF.with_borrow_mut(|buf| {
        buf.clear();
        sys::read_to_end(fd.as_raw_fd(), buf, st.st_size as usize)?;
        let counts = count(buf, LANGS[lang].spec);
        // One huge file should not pin its size on every thread.
        if buf.capacity() > 8 << 20 {
            *buf = Vec::new();
        }
        Ok(counts)
    })
}

struct Walk<'a> {
    settings: &'a Settings,
    /// The walked root as it was given.
    root: &'a Path,
    rules: Option<Root>,
    results: Mutex<Results>,
}

struct Dir {
    /// Below the root; empty for the root.
    rel: Vec<u8>,
    depth: usize,
    level: Option<Arc<Level>>,
}

/// Counts a file named on the command line, following symbolic links.
pub fn count_root_file(path: &Path, s: &Settings, out: &mut Results) {
    let raw = path.as_os_str().as_bytes();
    let Some(lang) = pick(s, path.file_name().map_or(raw, OsStrExt::as_bytes)) else {
        return;
    };
    match count_file(raw, lang, 0) {
        Ok(Some(c)) => out.record(lang, c, s.files.then(|| shown(raw))),
        Ok(None) => {}
        Err(e) => out
            .errors
            .push(format!("{}: {}", shown(raw), sys::message(e))),
    }
}

/// Counts a directory tree on the current thread pool. Links are not followed.
pub fn count_tree(root: &Path, s: &Settings, out: &mut Results) {
    let mut w = Walk {
        settings: s,
        root,
        rules: None,
        results: Mutex::new(Results::new()),
    };
    let top = Dir {
        rel: Vec::new(),
        depth: 0,
        level: None,
    };
    // The root's rules are needed by every task, so its listing comes first.
    let mut found = Results::new();
    match list(&w, &top) {
        Err(e) => found
            .errors
            .push(format!("{}: {e}", shown(root.as_os_str().as_bytes()))),
        Ok((entries, dots)) => {
            if !s.no_ignore {
                let mut failed = Vec::new();
                w.rules = Some(Root::new(root, &dots, s.global.as_deref(), &mut failed));
                note(&mut found, failed);
            }
            let w = &w;
            rayon::scope(|scope| process(w, scope, &top, &None, entries, &mut found));
        }
    }
    let rest = w.results.into_inner().unwrap_or_else(|e| e.into_inner());
    out.merge(rest);
    out.merge(found);
}

fn note(out: &mut Results, failed: ignore::Failures) {
    for p in failed {
        out.errors
            .push(format!("{}: could not be read", p.to_string_lossy()));
    }
}

/// `dir/name`, without a second slash.
fn join(dir: &[u8], name: &[u8]) -> Vec<u8> {
    let slash: &[u8] = if dir.is_empty() || dir.ends_with(b"/") {
        b""
    } else {
        b"/"
    };
    [dir, slash, name].concat()
}

impl Walk<'_> {
    fn full(&self, rel: &[u8]) -> Vec<u8> {
        let root = self.root.as_os_str().as_bytes();
        if rel.is_empty() {
            root.to_vec()
        } else {
            join(root, rel)
        }
    }
}

/// The files to consider and the subdirectories, and which ignore files exist.
struct Listed {
    name: Vec<u8>,
    /// The language of a file; `None` for a directory.
    lang: Option<usize>,
}

fn list(w: &Walk, d: &Dir) -> Result<(Vec<Listed>, Dots), String> {
    let path = w.full(&d.rel);
    let text = |e: std::io::Error| match e.raw_os_error() {
        Some(n) => sys::message(n),
        None => e.to_string(),
    };
    let mut dots = Dots::default();
    let mut out = Vec::new();
    for e in std::fs::read_dir(std::ffi::OsStr::from_bytes(&path)).map_err(text)? {
        let e = e.map_err(text)?;
        let name = e.file_name();
        let name = name.as_bytes();
        if name.starts_with(b".") {
            dots.note(name);
        }
        let Ok(kind) = e.file_type() else {
            continue;
        };
        let lang = if kind.is_dir() {
            None
        } else if kind.is_file()
            && let Some(l) = pick(w.settings, name)
        {
            Some(l)
        } else {
            continue;
        };
        out.push(Listed {
            name: name.to_vec(),
            lang,
        });
    }
    Ok((out, dots))
}

fn visit<'s>(w: &'s Walk<'s>, scope: &Scope<'s>, d: &Dir) {
    let mut out = Results::new();
    match list(w, d) {
        Err(e) => out.errors.push(format!("{}: {e}", shown(&w.full(&d.rel)))),
        Ok((entries, dots)) => {
            let mut failed = Vec::new();
            let level = if w.rules.is_some() {
                let full = w.full(&d.rel);
                let full = Path::new(std::ffi::OsStr::from_bytes(&full));
                ignore::descend(&d.level, full, &d.rel, &dots, &mut failed)
            } else {
                None
            };
            note(&mut out, failed);
            process(w, scope, d, &level, entries, &mut out);
        }
    }
    let mut all = w.results.lock().unwrap_or_else(|e| e.into_inner());
    all.merge(out);
}

/// Starts a task per kept subdirectory, then counts the kept files.
fn process<'s>(
    w: &'s Walk<'s>,
    scope: &Scope<'s>,
    d: &Dir,
    level: &Option<Arc<Level>>,
    entries: Vec<Listed>,
    out: &mut Results,
) {
    let mut files = Vec::new();
    for e in entries {
        let rel = join(&d.rel, &e.name);
        let entry = Entry {
            rel: &rel,
            name_at: rel.len() - e.name.len(),
            is_dir: e.lang.is_none(),
        };
        if !keep(w, level, &entry) {
            continue;
        }
        if let Some(lang) = e.lang {
            files.push((rel, lang));
        } else if d.depth + 1 < MAX_DEPTH {
            let sub = Dir {
                rel,
                depth: d.depth + 1,
                level: level.clone(),
            };
            scope.spawn(move |s| visit(w, s, &sub));
        } else {
            let full = shown(&w.full(&rel));
            out.errors.push(format!("{full}: could not be read"));
        }
    }
    let s = w.settings;
    for (rel, lang) in files {
        let full = w.full(&rel);
        match count_file(&full, lang, libc::O_NOFOLLOW) {
            Ok(Some(c)) => {
                let label = s
                    .files
                    .then(|| shown(if s.relative { &rel } else { &full }));
                out.record(lang, c, label);
            }
            Ok(None) => {}
            Err(e) => out
                .errors
                .push(format!("{}: {}", shown(&full), sys::message(e))),
        }
    }
}

/// `--exclude` decides first, then the ignore files, then the rule that hidden entries and `.git`
/// are skipped unless one of them asks for the entry.
fn keep(w: &Walk, level: &Option<Arc<Level>>, e: &Entry) -> bool {
    let name = &e.rel[e.name_at..];
    let is_git = name == b".git";
    let excluded = w.settings.excludes.iter().rev().find(|r| {
        r.patterns.iter().any(|p| {
            (e.is_dir || !p.dir_only)
                && if p.anchored {
                    p.matches_path(e.rel)
                } else {
                    p.matches_name(name)
                }
        })
    });
    let wanted = match excluded {
        Some(r) if !r.negated => return false,
        r => r.is_some(),
    };
    let ignored = match &w.rules {
        Some(rules) if !wanted || is_git => ignore::verdict(rules, level, e),
        _ => None,
    };
    let asked = wanted || ignored == Some(false);
    if is_git && ignored != Some(false) {
        return false;
    }
    if name.starts_with(b".") && !w.settings.hidden && !asked {
        return false;
    }
    wanted || ignored != Some(true)
}
