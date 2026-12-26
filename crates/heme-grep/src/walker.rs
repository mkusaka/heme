//! `heme-walk` under the names and integer types that bgrep's source uses for `pkg/walk`.
use crate::os::{DirFd, Errno};
use crate::sync::Mutex;
#[cfg(test)]
use crate::sys::FileKind;

pub use heme_walk::{
    BulkMeta, DirIgnore, DirMeta, EntryKind, EntryScratch, GitIgnorePolicy, Glob, Ignore,
    IgnoreOptions, RawDirItem, RawListConfig, RootIgnore, allowed_entry, compute_fd_plan,
    exclude_verdict_entry, git_exclude_path, has_positive_glob, hidden_allowed, join_path_bytes,
    join_path_cstr,
};
#[cfg(test)]
pub use heme_walk::{CaseMode, RawOptions, RawWalk, allowed, glob_at, new_cstr};

type Res<T> = Result<T, Errno>;

/// The ignore rules that queued directories inherit, by number. Zero stands for no rules.
#[derive(Default)]
pub struct DigBank(heme_walk::DigBank);

impl DigBank {
    pub fn new() -> DigBank {
        DigBank::default()
    }
    #[cfg(test)]
    pub fn live_slots(&self) -> usize {
        self.0.live_slots()
    }
    pub fn take(&mut self, dig_id: usize) -> DirIgnore {
        self.0.take(dig_id as u64)
    }
    pub fn release(&mut self, dig_id: usize) {
        self.0.release(dig_id as u64);
    }
    pub fn publish(&mut self, dig: DirIgnore, init_refs: usize) -> usize {
        self.0.publish(dig, init_refs as u64) as usize
    }
}

pub fn publish_dig(bank: &Mutex<DigBank>, dig: DirIgnore, init_refs: usize) -> usize {
    if init_refs == 0 {
        return 0;
    }
    bank.with(|b| b.publish(dig, init_refs))
}
pub fn release_dig(bank: &Mutex<DigBank>, dig_id: usize) {
    if dig_id != 0 {
        bank.with(|b| b.release(dig_id));
    }
}
pub fn retain_dig(bank: &Mutex<DigBank>, dig_id: usize, extra_refs: usize) {
    if dig_id != 0 && extra_refs != 0 {
        bank.with(|b| b.0.retain(dig_id as u64, extra_refs as u64));
    }
}
/// The rules of `dig_id`, taking one reference away.
pub fn resolve_dig(bank: &Mutex<DigBank>, dig_id: usize) -> DirIgnore {
    if dig_id == 0 {
        return DirIgnore::root(false);
    }
    bank.with(|b| b.0.take(dig_id as u64))
}

pub fn build_root_ignore_options(
    root_path: &[u8],
    root_dir: &DirFd,
    dots: DirMeta,
    policy: GitIgnorePolicy,
    global_ignore: Option<&Vec<u8>>,
    options: IgnoreOptions,
    errors: &mut Vec<String>,
) -> RootIgnore {
    heme_walk::build_root_ignore_options(
        root_path,
        root_dir,
        &dots,
        policy,
        global_ignore.map(|g| &g[..]),
        &options,
        errors,
    )
}
pub fn list_dir_raw(
    dir: &DirFd,
    cfg: RawListConfig,
    keep_file: impl FnMut(&[u8]) -> bool,
    dent_buf: &mut Vec<u8>,
    names: &mut Vec<u8>,
    items: &mut Vec<RawDirItem>,
) -> Res<DirMeta> {
    let r = heme_walk::list_dir_raw(dir, cfg, keep_file, dent_buf, names, items);
    Ok(r?)
}
pub fn open_dir_under_opt(root: &DirFd, path_cstr: &[u8], off: u32, follow: bool) -> Res<DirFd> {
    let r = heme_walk::open_dir_under_opt(root, path_cstr, off as usize, follow);
    Ok(r?)
}
pub fn read_ignore_path_bytes(path: &[u8]) -> Res<Option<Vec<u8>>> {
    Ok(heme_walk::read_ignore_path_bytes(path)?)
}
pub fn resolve_global_ignore_env() -> Option<Vec<u8>> {
    heme_walk::resolve_global_ignore_vars(|name| {
        use std::os::unix::ffi::OsStringExt;
        #[cfg(test)]
        if let Some(found) = crate::sys::test_env_var(name) {
            return found.map(String::into_bytes);
        }
        std::env::var_os(name).map(OsStringExt::into_vec)
    })
}

/// What a walk of `roots` shows.
#[derive(Clone, Debug)]
pub struct Options {
    pub roots: Vec<String>,
    pub hidden: bool,
    pub no_ignore: bool,
    pub gitignore: GitIgnorePolicy,
    /// Zero is no limit.
    pub max_depth: usize,
    pub excludes: Vec<Glob>,
    pub enter_git: bool,
    pub sorted: bool,
    pub global_ignore: Option<Vec<u8>>,
    pub ignore: IgnoreOptions,
}
impl Options {
    pub fn new(roots: &[String]) -> Options {
        Options {
            roots: roots.to_vec(),
            hidden: false,
            no_ignore: false,
            gitignore: GitIgnorePolicy::RepoOnly,
            max_depth: 0,
            excludes: vec![],
            enter_git: false,
            sorted: true,
            global_ignore: None,
            ignore: IgnoreOptions::default(),
        }
    }
}

/// One entry of a [`Walk`], with its paths as text.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub rel: String,
    pub kind: FileKind,
    pub depth: usize,
}
/// The serial walk that the tests compare the parallel ones with.
#[cfg(test)]
pub struct Walk {
    walk: RawWalk,
    pub bad: Option<String>,
}
#[cfg(test)]
impl Walk {
    pub fn new(o: &Options) -> Walk {
        let mut raw = RawOptions::new(o.roots.iter().map(String::as_str));
        raw.hidden = o.hidden;
        raw.no_ignore = o.no_ignore;
        raw.gitignore = o.gitignore;
        raw.max_depth = Some(o.max_depth).filter(|d| *d > 0);
        raw.excludes = o.excludes.clone();
        raw.enter_git = o.enter_git;
        // Blood's walk over `std.sys.Fs` always gets sorted listings.
        raw.sorted = true;
        raw.global_ignore = o.global_ignore.clone();
        raw.ignore = o.ignore;
        Walk {
            walk: RawWalk::new(raw),
            bad: None,
        }
    }
    pub fn next(&mut self) -> Option<Entry> {
        let known = self.walk.all_errors().len();
        let e = self.walk.next();
        if let Some(e) = self.walk.all_errors()[known..].last() {
            self.bad = Some(e.clone());
        }
        let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
        e.map(|e| Entry {
            path: text(e.path),
            rel: text(e.rel),
            kind: e.kind,
            depth: e.depth,
        })
    }
}
#[cfg(test)]
pub fn root_stat(root: &str) -> Result<crate::sys::Stat, crate::sys::IoError> {
    crate::sys::Fs::stat(root)
}
/// The options of a raw walk of `roots`.
#[cfg(test)]
pub fn raw_options(roots: &[String]) -> RawOptions {
    RawOptions::new(roots.iter().map(String::as_str))
}
