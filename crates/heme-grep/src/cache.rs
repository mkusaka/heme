//! `--cache`: remembers which files a query did not match, so a repeated query can skip them.
//!
//! Only files under walked roots take part, and only by their full identity (device, inode, size,
//! modification and change time). A file touched in the current second is never recorded, because
//! a second write could leave its times unchanged. A cache that cannot be read or written is
//! ignored: it can cost time, never results.
use crate::cli::{Mode, Options};
use crate::os;
use crate::search::Env;
use std::collections::HashSet;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use xxhash_rust::xxh3::{Xxh3, xxh3_128};

const MAGIC: &[u8; 16] = b"hgrep-nomatch-1\n";
const SUFFIX: &str = ".nomatch";
/// Queries kept; the least recently written go first.
const MAX_QUERIES: usize = 64;
const MAX_FILES: usize = 1 << 20;

pub struct Inner {
    file: PathBuf,
    /// Second the run started in.
    now: i64,
    known: HashSet<u128>,
    /// Entries used or learned by this run, and whether any was learned.
    live: Mutex<(Vec<u128>, bool)>,
}

pub type Cache = Arc<Inner>;

fn env(name: &str) -> Option<std::ffi::OsString> {
    let own = std::env::var_os(format!("HGREP_{name}"));
    own.or_else(|| std::env::var_os(format!("BGREP_{name}")))
}

fn wanted(o: &Options) -> bool {
    let set = |n| env(n).is_some_and(|v| v == "1");
    match o.cache {
        Some(b) => b,
        None => set("CACHE") && !set("NO_CACHE"),
    }
}

fn dir() -> Option<PathBuf> {
    let abs = |p: PathBuf| p.is_absolute().then_some(p);
    if let Some(d) = env("CACHE_DIR").map(PathBuf::from).and_then(abs) {
        return Some(d);
    }
    if let Some(d) = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .and_then(abs)
    {
        return Some(d.join("hgrep"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).and_then(abs)?;
    Some(home.join(".cache/hgrep"))
}

/// Identifies everything that decides whether a file matches, plus the roots searched.
fn query(o: &Options) -> u128 {
    let mut h = Xxh3::new();
    let mut part = |b: &[u8]| {
        h.update(&(b.len() as u64).to_le_bytes());
        h.update(b);
    };
    part(env!("CARGO_PKG_VERSION").as_bytes());
    let flags = [
        o.fixed,
        o.ignore_case,
        o.word,
        o.line_regexp,
        o.text,
        o.binary,
        o.search_zip,
        o.multiline,
        o.multiline_dotall,
        o.no_unicode,
        o.null_data,
        o.crlf,
    ];
    part(&flags.map(u8::from));
    part(format!("{:?} {:?} {:?}", o.encoding, o.engine, o.mmap).as_bytes());
    part(&(o.patterns.len() as u64).to_le_bytes());
    for p in &o.patterns {
        part(p.as_bytes());
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    part(cwd.as_os_str().as_bytes());
    for r in &o.roots {
        part(r);
    }
    h.digest128()
}

fn identity(m: &std::fs::Metadata) -> u128 {
    let words = [
        m.dev() as i64,
        m.ino() as i64,
        m.size() as i64,
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec(),
    ];
    let mut raw = [0; 56];
    for (d, w) in raw.as_chunks_mut::<8>().0.iter_mut().zip(words) {
        *d = w.to_le_bytes();
    }
    xxh3_128(&raw)
}

fn load(file: &Path) -> Option<HashSet<u128>> {
    let data = std::fs::read(file).ok()?;
    let body = data.strip_prefix(MAGIC)?;
    let (sum, rows) = body.split_first_chunk::<16>()?;
    let (ids, rest) = rows.as_chunks::<16>();
    let valid = rest.is_empty() && u128::from_le_bytes(*sum) == xxh3_128(rows);
    valid.then(|| ids.iter().map(|r| u128::from_le_bytes(*r)).collect())
}

/// The cache for this run, when it was asked for and the output does not need unmatched files.
pub fn open(e: &Env) -> Option<Cache> {
    let o = e.o;
    let counts_all = o.stats || o.json || o.invert || o.passthru || o.include_zero;
    if !wanted(o) || counts_all || matches!(o.mode, Mode::Files | Mode::FilesWithoutMatch) {
        return None;
    }
    let file = dir()?.join(format!("{:032x}{SUFFIX}", query(o)));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(Arc::new(Inner {
        known: load(&file).unwrap_or_default(),
        file,
        now,
        live: Mutex::default(),
    }))
}

pub enum Verdict {
    NoMatch,
    /// Search it; the identity can be recorded when nothing matches.
    Search(Option<u128>),
}

impl Inner {
    pub fn check(&self, path: &[u8]) -> Verdict {
        let Ok(m) = std::fs::metadata(os::path(path)) else {
            return Verdict::Search(None);
        };
        if !m.is_file() || m.mtime() >= self.now || m.ctime() >= self.now {
            return Verdict::Search(None);
        }
        let id = identity(&m);
        if self.known.contains(&id) {
            self.live.lock().unwrap().0.push(id);
            Verdict::NoMatch
        } else {
            Verdict::Search(Some(id))
        }
    }

    pub fn learn(&self, id: u128) {
        let mut live = self.live.lock().unwrap();
        live.0.push(id);
        live.1 = true;
    }

    /// Writes what this run learned, replacing the file atomically.
    pub fn save(&self) {
        let live = self.live.lock().unwrap();
        if live.1 && live.0.len() <= MAX_FILES {
            let _ = self.write(&live.0);
        }
    }

    fn write(&self, ids: &[u128]) -> std::io::Result<()> {
        let dir = self.file.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        let rows: Vec<u8> = ids.iter().flat_map(|i| i.to_le_bytes()).collect();
        let tmp = self
            .file
            .with_extension(format!("{}.tmp", std::process::id()));
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .and_then(|mut f| {
                f.write_all(MAGIC)?;
                f.write_all(&xxh3_128(&rows).to_le_bytes())?;
                f.write_all(&rows)
            })
            .and_then(|()| std::fs::rename(&tmp, &self.file));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        written?;
        prune(dir)
    }
}

fn prune(dir: &Path) -> std::io::Result<()> {
    let mut all = vec![];
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        if e.file_name().as_bytes().ends_with(SUFFIX.as_bytes()) {
            all.push((e.metadata()?.modified()?, e.path()));
        }
    }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, p) in all.iter().skip(MAX_QUERIES) {
        std::fs::remove_file(p)?;
    }
    Ok(())
}
