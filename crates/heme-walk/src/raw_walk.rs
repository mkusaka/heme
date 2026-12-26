//! The walk over directory descriptors, the listing of one directory, and the ignore rules that a
//! parallel walk keeps per root (`RootIgnore`) and per directory (`DirIgnore`).

use crate::darwin_bulk::{
    BulkFirst, BulkMeta, BulkRec, BulkWant, DARWIN_ATTR_CMN_MODTIME, DARWIN_FILE_ATTRS_REQUIRED,
    bulk_decode_rec, bulk_read_dir_chunk, bulk_try_first_chunk, darwin_mode_with_ifmt,
    darwin_objtype_kind,
};
use crate::glob::{EntryScratch, Glob};
use crate::ignore::{BaseKind, Ignore, Tier};
use crate::os::{
    self, DIRENT, DirCursor, DirFd, DirentLayout, Errno, FileKind, RawDirent, Stat, cstr_in,
    dirent_at, load_u64,
};
use crate::walk::paths::{
    collect_ancestors_bytes, join_path_bytes, normalize_raw_path, resolve_path, sort_raw_items,
};
use crate::walk::{
    CaseMode, DirMeta, EntryKind, GitIgnorePolicy, IgnoreOptions, MAX_IGNORE_FILE_BYTES,
    PendingRawDir, RawDirItem, ReadFileRes, RootAction, RootIgnoreJob, SavedRules, ToolIgnore,
    WalkCfg, WalkCore, classify_root_stat, gitfile_dir, gitfile_exclude_path, plan_root_ignores,
};
use std::ffi::CStr;
use std::os::fd::AsRawFd;

pub(crate) const RAW_DIRENT_CHUNK: usize = 131_072;
/// The buffer of one bulk read of macOS.
pub(crate) const RAW_BULK_CHUNK: usize = 32_768;

/// The options of a [`RawWalk`].
#[derive(Clone, Debug)]
pub struct RawOptions {
    pub roots: Vec<Vec<u8>>,
    /// Shows entries whose name starts with a dot.
    pub hidden: bool,
    /// Reads no ignore file at all.
    pub no_ignore: bool,
    pub gitignore: GitIgnorePolicy,
    pub max_depth: Option<usize>,
    pub excludes: Vec<Glob>,
    /// Enters `.git` like any other directory.
    pub enter_git: bool,
    pub sorted: bool,
    pub global_ignore: Option<Vec<u8>>,
    pub tool: ToolIgnore,
    pub ignore: IgnoreOptions,
    /// Does not descend into a directory on another device than its root.
    pub one_file_system: bool,
}

impl RawOptions {
    pub fn new(roots: impl IntoIterator<Item = impl Into<Vec<u8>>>) -> RawOptions {
        RawOptions {
            roots: roots.into_iter().map(Into::into).collect(),
            hidden: false,
            no_ignore: false,
            gitignore: GitIgnorePolicy::RepoOnly,
            max_depth: None,
            excludes: Vec::new(),
            enter_git: false,
            sorted: true,
            global_ignore: None,
            tool: ToolIgnore::Rgignore,
            ignore: IgnoreOptions::default(),
            one_file_system: false,
        }
    }
}

/// One entry of a [`RawWalk`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RawEntry {
    pub path: Vec<u8>,
    /// The path below the root. Empty for a root that is a file.
    pub rel: Vec<u8>,
    pub name: Vec<u8>,
    pub kind: FileKind,
    pub depth: usize,
}

/// A serial depth-first walk. As an iterator it yields a directory before it lists it, so a
/// caller that stops there has not read it.
pub struct RawWalk {
    opts: RawOptions,
    core: WalkCore,
    root_at: usize,
}

/// The device of an open directory.
pub fn dir_dev(dir: &DirFd) -> Option<u64> {
    dir.fstat().ok().map(|st| st.dev())
}

/// `s` with a NUL after it, for the functions that open paths in place.
pub fn new_cstr(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 1);
    out.extend_from_slice(s);
    out.push(0);
    out
}

/// Appends `leaf` to the directory `parent_cstr`, which ends with a NUL. So does the result.
pub fn join_path_cstr(parent_cstr: &[u8], leaf: &[u8]) -> Vec<u8> {
    let parent = parent_cstr.strip_suffix(b"\0").unwrap_or(parent_cstr);
    let mut out = Vec::with_capacity(parent.len() + leaf.len() + 2);
    out.extend_from_slice(parent);
    if !parent.is_empty() && !parent.ends_with(b"/") {
        out.push(b'/');
    }
    out.extend_from_slice(leaf);
    out.push(0);
    out
}

/// Opens the directory `path_cstr`, which ends with a NUL and starts with the path of `root_dir`.
/// From `rel_off` on it is relative to `root_dir`; that part is used unless it is too long.
pub fn open_dir_under_opt(
    root_dir: &DirFd,
    path_cstr: &[u8],
    rel_off: usize,
    follow: bool,
) -> Result<DirFd, Errno> {
    let len = path_cstr.len().saturating_sub(1);
    if rel_off >= len {
        return root_dir.open_dir_at(c".", true);
    }
    if len - rel_off < os::FAST_PATH_LIMIT {
        return root_dir.open_dir_at(cstr_in(path_cstr, rel_off, len - rel_off)?, follow);
    }
    DirFd::open_path_bytes(&path_cstr[..len], follow)
}

/// [`open_dir_under_opt`] without following a link at the end.
pub fn open_dir_under(root_dir: &DirFd, path_cstr: &[u8], rel_off: usize) -> Result<DirFd, Errno> {
    open_dir_under_opt(root_dir, path_cstr, rel_off, false)
}

/// The metadata of an explicit root, whose links are followed.
pub fn raw_root_stat(root: &[u8]) -> Result<Stat, Errno> {
    os::stat_path(root, true)
}

/// The kind of an entry. Only a `DT_UNKNOWN` costs an `fstatat`.
#[inline]
pub fn resolve_dirent_kind(dir: &DirFd, dent_buf: &[u8], ent: &RawDirent) -> FileKind {
    FileKind::of_dtype(ent.dtype).unwrap_or_else(|| {
        cstr_in(dent_buf, ent.name_off, ent.name_len)
            .and_then(|name| dir.fstatat(name, false))
            .map_or(FileKind::Other, |st| st.kind())
    })
}

/// What [`list_dir_raw`] keeps and how.
#[derive(Clone, Copy, Debug)]
pub struct RawListConfig {
    /// Records `.git` and the ignore files.
    pub scan_ignore_dots: bool,
    pub sort_entries: bool,
    pub files_and_dirs_only: bool,
    pub drop_hidden: bool,
    pub drop_hidden_dirs: bool,
    /// Puts a NUL after each name.
    pub nul_terminate: bool,
    /// Asks the caller's filter about the name of each file.
    pub filter_files: bool,
    /// Resolves links to the kind of their target.
    pub follow: bool,
    /// Fills `meta` where the system can do that while listing: on macOS, without `follow`, on a
    /// volume that answers `getattrlistbulk`. Otherwise it stays empty.
    pub want_meta: bool,
}

impl Default for RawListConfig {
    fn default() -> Self {
        RawListConfig {
            scan_ignore_dots: true,
            sort_entries: true,
            files_and_dirs_only: false,
            drop_hidden: false,
            drop_hidden_dirs: false,
            nul_terminate: false,
            filter_files: false,
            follow: false,
            want_meta: false,
        }
    }
}

/// One listing in progress.
pub(crate) struct Lister<'l, F> {
    dir: &'l DirFd,
    cfg: RawListConfig,
    keep_file: F,
    names: &'l mut Vec<u8>,
    items: &'l mut Vec<RawDirItem>,
    pub(crate) dots: DirMeta,
}

impl<'l, F: FnMut(&[u8]) -> bool> Lister<'l, F> {
    pub(crate) fn new(
        dir: &'l DirFd,
        cfg: RawListConfig,
        keep_file: F,
        names: &'l mut Vec<u8>,
        items: &'l mut Vec<RawDirItem>,
    ) -> Self {
        Lister {
            dir,
            cfg,
            keep_file,
            names,
            items,
            dots: DirMeta::default(),
        }
    }

    /// The filters, from the cheapest to the caller's.
    #[inline]
    fn keeps(&mut self, leaf: &[u8], kind: FileKind, is_hidden: bool) -> bool {
        let cfg = &self.cfg;
        if cfg.files_and_dirs_only {
            let known = matches!(kind, FileKind::File | FileKind::Dir);
            if !known && !(cfg.follow && kind == FileKind::Symlink) {
                return false;
            }
        }
        if is_hidden && cfg.drop_hidden_dirs && kind == FileKind::Dir {
            return false;
        }
        !(cfg.filter_files && kind == FileKind::File) || (self.keep_file)(leaf)
    }

    #[inline]
    fn push(&mut self, leaf: &[u8], kind: FileKind, ino: u64, meta: BulkMeta) -> Result<(), Errno> {
        let too_big = |_| Errno(libc::ENOMEM);
        let off = u32::try_from(self.names.len()).map_err(too_big)?;
        let len = u32::try_from(leaf.len()).map_err(too_big)?;
        self.names.extend_from_slice(leaf);
        if self.cfg.nul_terminate {
            self.names.push(0);
        }
        self.items.push(RawDirItem {
            off,
            len,
            kind,
            ino,
            meta,
        });
        Ok(())
    }

    /// Lists with the plain directory call, one chunk after another.
    pub(crate) fn by_cursor(&mut self, dent_buf: &mut Vec<u8>) -> Result<(), Errno> {
        let mut cursor = DirCursor::new();
        while cursor.read_chunk(self.dir, dent_buf, RAW_DIRENT_CHUNK)? {
            self.add_chunk(dent_buf, cursor.chunk_bytes(), &DIRENT)?;
        }
        Ok(())
    }

    /// Adds the entries of the records in `dent_buf[..filled]`.
    pub(crate) fn add_chunk(
        &mut self,
        dent_buf: &[u8],
        filled: usize,
        layout: &DirentLayout,
    ) -> Result<(), Errno> {
        let cfg = self.cfg;
        let chunk = dent_buf.get(..filled).ok_or(Errno(libc::EINVAL))?;
        let mut at = 0;
        while at < filled {
            let (record, name_len) = dirent_at(chunk, at, layout)?;
            let leaf = &record[layout.name_at..][..name_len];
            let ent = RawDirent {
                name_off: at + layout.name_at,
                name_len,
                dtype: record[layout.type_at],
                ino: load_u64(record, 0),
            };
            at += record.len();
            let is_hidden = leaf[0] == b'.';
            if is_hidden && matches!(leaf, b"." | b"..") {
                continue;
            }
            if is_hidden && cfg.scan_ignore_dots {
                let dir = self.dir;
                self.dots
                    .record(leaf, || resolve_dirent_kind(dir, dent_buf, &ent));
            }
            // With `follow` the caller must hear of a hidden link that leads nowhere, so a hidden
            // entry is only dropped once it is resolved.
            if is_hidden && cfg.drop_hidden && !cfg.follow {
                continue;
            }
            let mut kind = resolve_dirent_kind(self.dir, dent_buf, &ent);
            if cfg.follow
                && kind == FileKind::Symlink
                && let Ok(name) = cstr_in(dent_buf, ent.name_off, ent.name_len)
                && let Ok(st) = self.dir.fstatat(name, true)
            {
                kind = st.kind();
            }
            if self.keeps(leaf, kind, is_hidden) {
                self.push(leaf, kind, ent.ino, BulkMeta::none())?;
            }
        }
        Ok(())
    }

    /// Lists with the bulk call of macOS. The caller has read the first `count` records.
    pub(crate) fn by_bulk(
        &mut self,
        mut count: usize,
        dent_buf: &mut Vec<u8>,
    ) -> Result<(), Errno> {
        while count > 0 {
            let mut at = 0;
            for _ in 0..count {
                let (rec_end, entry) = match bulk_decode_rec(dent_buf, at, 0) {
                    BulkRec::Truncated => return Err(Errno(libc::EINVAL)),
                    // A record without a usable name costs its own entry and not the chunk.
                    BulkRec::DotSkip { rec_end } | BulkRec::Malformed { rec_end } => {
                        at = rec_end;
                        continue;
                    }
                    BulkRec::Entry { rec_end, entry } => (rec_end, entry),
                };
                at = rec_end;
                let leaf = &dent_buf[entry.noff..entry.noff + entry.raw_len];
                // `VNON` (0) is not a kind.
                let objtype = entry.objtype.filter(|&objtype| objtype != 0);
                let mut kind = match (objtype, entry.mode) {
                    (Some(objtype), _) => darwin_objtype_kind(objtype),
                    (None, Some(mode)) => FileKind::of_mode(u32::from(mode)),
                    (None, None) => FileKind::Other,
                };
                let file_attrs = !matches!(kind, FileKind::File | FileKind::Symlink)
                    || entry.ret_file & DARWIN_FILE_ATTRS_REQUIRED == DARWIN_FILE_ATTRS_REQUIRED;
                let mut meta = BulkMeta::none();
                if let (Some(objtype), Some(mode)) = (objtype, entry.mode)
                    && entry.entry_err == 0
                    && entry.ret_cmn & DARWIN_ATTR_CMN_MODTIME != 0
                    && file_attrs
                {
                    meta = BulkMeta {
                        present: true,
                        size: entry.asize,
                        disk: entry.dsize,
                        mtime_ns: entry.mtime_ns,
                        mode: darwin_mode_with_ifmt(mode, objtype),
                    };
                } else if let Ok(name) = cstr_in(dent_buf, entry.noff, entry.raw_len)
                    && let Ok(st) = self.dir.fstatat(name, false)
                {
                    // The volume left something out, so the entry costs one call of its own.
                    kind = st.kind();
                    meta = BulkMeta {
                        present: true,
                        size: if kind == FileKind::Dir { 0 } else { st.len() },
                        disk: st.disk(),
                        mtime_ns: st.mtime_ns(),
                        mode: st.mode() as u16,
                    };
                }
                let is_hidden = leaf[0] == b'.';
                if is_hidden && self.cfg.scan_ignore_dots {
                    self.dots.record(leaf, || kind);
                }
                if is_hidden && self.cfg.drop_hidden {
                    continue;
                }
                if self.keeps(leaf, kind, is_hidden) {
                    self.push(leaf, kind, entry.ino.unwrap_or(0), meta)?;
                }
            }
            count = bulk_read_dir_chunk(self.dir, BulkWant::Metadata, dent_buf, RAW_BULK_CHUNK)?;
        }
        Ok(())
    }
}

/// Lists `dir` into `items`, whose names go to `names`, and records the ignore files it holds.
/// `dent_buf` is scratch space.
pub fn list_dir_raw(
    dir: &DirFd,
    cfg: RawListConfig,
    keep_file: impl FnMut(&[u8]) -> bool,
    dent_buf: &mut Vec<u8>,
    names: &mut Vec<u8>,
    items: &mut Vec<RawDirItem>,
) -> Result<DirMeta, Errno> {
    names.clear();
    items.clear();
    let mut lister = Lister::new(dir, cfg, keep_file, names, items);
    let first = if cfg.want_meta && !cfg.follow && cfg!(target_os = "macos") {
        bulk_try_first_chunk(dir, BulkWant::Metadata, dent_buf, RAW_BULK_CHUNK)?
    } else {
        BulkFirst::Unsupported
    };
    match first {
        BulkFirst::Count(count) => lister.by_bulk(count, dent_buf)?,
        BulkFirst::Unsupported => lister.by_cursor(dent_buf)?,
    }
    let dots = lister.dots;
    if cfg.sort_entries {
        sort_raw_items(names, items);
    }
    Ok(dots)
}

/// Reads an open ignore or git file. `None` for anything but a regular file and for one over
/// `MAX_IGNORE_FILE_BYTES`; `EISDIR` for a directory.
fn read_fd_bounded_ignore(fd: &impl AsRawFd) -> Result<Option<Vec<u8>>, Errno> {
    let st = os::stat_fd(fd)?;
    match st.kind() {
        FileKind::Dir => return Err(Errno(libc::EISDIR)),
        FileKind::File if st.len() <= MAX_IGNORE_FILE_BYTES as u64 => {}
        _ => return Ok(None),
    }
    // The system may say 0 for a file that has contents. One byte more finds the end at once.
    let mut data = Vec::with_capacity(match st.len() as usize {
        0 => 1024,
        len => len + 1,
    });
    loop {
        // One byte more than is left tells a file that has grown past the limit.
        let max = (MAX_IGNORE_FILE_BYTES - data.len() + 1).min(65_536);
        let room = data.capacity() - data.len();
        let max = if room > 0 { max.min(room) } else { max };
        if os::read_some(fd, &mut data, max)? == 0 {
            return Ok(Some(data));
        }
        if data.len() > MAX_IGNORE_FILE_BYTES {
            return Ok(None);
        }
    }
}

/// `EISDIR` means that a directory has the name of an ignore file. ripgrep walks it without a word
/// (`quiet_dir`) and fd reports it.
fn errno_to_read_res(errno: Errno, quiet_dir: bool) -> ReadFileRes {
    match errno.0 {
        libc::EISDIR if quiet_dir => ReadFileRes::Skip,
        libc::ENOENT | libc::ENOTDIR | libc::EACCES => ReadFileRes::Skip,
        _ => ReadFileRes::Err,
    }
}

fn to_read_res(read: Result<Option<Vec<u8>>, Errno>, quiet_dir: bool) -> ReadFileRes {
    match read {
        Ok(Some(data)) => ReadFileRes::Ok(data),
        Ok(None) => ReadFileRes::Skip,
        Err(errno) => errno_to_read_res(errno, quiet_dir),
    }
}

/// Without `O_NONBLOCK`, opening a pipe that is named like an ignore file would wait for a writer.
fn read_at_res(dir: &DirFd, name: &CStr, quiet_dir: bool) -> ReadFileRes {
    let read = dir
        .open_at(name, libc::O_NONBLOCK)
        .and_then(|fd| read_fd_bounded_ignore(&fd));
    to_read_res(read, quiet_dir)
}

/// Reads the ignore file `path`. `None` when it is not a regular file or too large, and `EISDIR`
/// for a directory.
pub fn read_ignore_path_bytes(path: &[u8]) -> Result<Option<Vec<u8>>, Errno> {
    if path.is_empty() {
        return Err(Errno(libc::ENOENT));
    }
    read_fd_bounded_ignore(&os::open_path(path, libc::O_NONBLOCK)?)
}

/// The text of a git file, or `None` when it cannot be read or is not UTF-8.
fn read_text_quiet(path: &[u8]) -> Option<Vec<u8>> {
    read_ignore_path_bytes(path)
        .ok()
        .flatten()
        .filter(|data| std::str::from_utf8(data).is_ok())
}

/// The exclude file that the git pointer file with `text` leads to.
fn gitdir_text_exclude(repo_dir: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    let gitdir = gitfile_dir(repo_dir, text)?;
    let commondir = read_text_quiet(&join_path_bytes(&gitdir, b"commondir"));
    Some(gitfile_exclude_path(&gitdir, commondir.as_deref()))
}

/// The exclude file of the repository `dir` whose `.git` is of `kind`: `.git/info/exclude`, or the
/// one a linked worktree or submodule points to.
pub fn git_exclude_path(dir: &[u8], kind: FileKind) -> Option<Vec<u8>> {
    let git_path = join_path_bytes(dir, b".git");
    let kind = if kind == FileKind::Symlink {
        os::stat_path(&git_path, true).ok()?.kind()
    } else {
        kind
    };
    match kind {
        FileKind::Dir => Some(join_path_bytes(&git_path, b"info/exclude")),
        FileKind::File => gitdir_text_exclude(dir, &read_text_quiet(&git_path)?),
        FileKind::Symlink | FileKind::Other => None,
    }
}

/// `dir` as an absolute path without links, or its best approximation when it does not resolve.
/// Like Blood, it resolves the path only up to the first name that is not UTF-8.
fn resolve_raw_dir(dir: &[u8]) -> Vec<u8> {
    let mut resolvable = 0;
    let mut at = 0;
    for name in dir.split(|&b| b == b'/') {
        if std::str::from_utf8(name).is_err() {
            break;
        }
        at += name.len();
        if !name.is_empty() {
            resolvable = at;
        }
        at += 1;
    }
    if resolvable > 0
        && let Ok(resolved) = resolve_path(&dir[..resolvable])
    {
        // What follows starts with a separator, or is nothing.
        return normalize_raw_path(&[&resolved, &dir[resolvable..]].concat());
    }
    if dir.starts_with(b"/") {
        return normalize_raw_path(dir);
    }
    match resolve_path(b".") {
        Ok(cwd) => normalize_raw_path(&join_path_bytes(&cwd, dir)),
        Err(_) => normalize_raw_path(dir),
    }
}

/// What the readers of ignore files need besides the stack they fill.
#[derive(Clone, Copy)]
struct LoadCfg<'a> {
    policy: GitIgnorePolicy,
    tool: ToolIgnore,
    options: &'a IgnoreOptions,
}

impl LoadCfg<'_> {
    fn quiet_dir(&self) -> bool {
        self.tool == ToolIgnore::Rgignore
    }

    /// Adds the rules that were read, and reports what went wrong.
    #[expect(clippy::too_many_arguments)]
    fn apply(
        &self,
        ig: &mut Ignore,
        base: &[u8],
        base_kind: BaseKind,
        tier: Tier,
        read: ReadFileRes,
        path: impl FnOnce() -> Vec<u8>,
        errors: &mut Vec<String>,
    ) {
        let mut report = |path: &[u8]| errors.push(String::from_utf8_lossy(path).into_owned());
        match read {
            ReadFileRes::Ok(data) => {
                if self.options.reports_non_utf8(self.tool) && std::str::from_utf8(&data).is_err() {
                    report(&path());
                }
                ig.add_tiered(base, base_kind, &data, tier);
            }
            ReadFileRes::Skip => {}
            ReadFileRes::Err => report(&path()),
        }
    }

    fn load_path(
        &self,
        ig: &mut Ignore,
        base: &[u8],
        base_kind: BaseKind,
        tier: Tier,
        path: Vec<u8>,
        errors: &mut Vec<String>,
    ) {
        let read = to_read_res(read_ignore_path_bytes(&path), self.quiet_dir());
        self.apply(ig, base, base_kind, tier, read, || path, errors);
    }

    /// Loads what applies to the root `dir` from above it, and its own `.git/info/exclude`.
    /// Returns whether it is in a repository. `eager_global` reads the global gitignore even
    /// outside one, because a nested repository may need it.
    fn load_root(
        &self,
        ig: &mut Ignore,
        global: &mut GlobalIgnore<'_>,
        dir: &[u8],
        local_git: Option<FileKind>,
        eager_global: bool,
        errors: &mut Vec<String>,
    ) -> bool {
        ig.set_fold(self.options.case_mode());
        let ancestors = collect_ancestors_bytes(&resolve_raw_dir(dir));
        let never = self.policy == GitIgnorePolicy::Never;
        let anc_git = if local_git.is_none() && !never {
            ancestors.iter().enumerate().find_map(|(i, ancestor)| {
                let git = os::stat_path(&join_path_bytes(&ancestor.dir, b".git"), false);
                git.ok().map(|st| (i, st.kind()))
            })
        } else {
            None
        };
        let (repo, jobs) = plan_root_ignores(
            dir,
            &ancestors,
            local_git,
            anc_git,
            self.policy,
            self.tool,
            self.options,
        );
        if repo || (eager_global && !never) {
            global.ensure(self.options);
        }
        for job in jobs {
            match job {
                RootIgnoreJob::GitExclude {
                    dir,
                    base,
                    base_kind,
                    kind,
                } => {
                    if let Some(path) = git_exclude_path(&dir, kind) {
                        self.load_path(ig, &base, base_kind, Tier::Exclude, path, errors);
                    }
                }
                RootIgnoreJob::File { path, base, tier } => {
                    self.load_path(ig, &base, BaseKind::Ancestor, tier, path, errors);
                }
            }
        }
        repo
    }

    /// Loads the ignore files of the open directory `dir`: `.git/info/exclude` when `nested_git`
    /// is set, `.gitignore`, `.ignore`, and the tool's own. One that cannot be read is skipped.
    #[expect(clippy::too_many_arguments)]
    fn load_open_dir(
        &self,
        ig: &mut Ignore,
        dir: &DirFd,
        display_dir: &[u8],
        dir_rel: &[u8],
        dots: &DirMeta,
        in_repo: bool,
        nested_git: bool,
        errors: &mut Vec<String>,
    ) {
        ig.set_fold(self.options.case_mode());
        let quiet_dir = self.quiet_dir();
        let load_at = |ig: &mut Ignore, name: &CStr, tier, errors: &mut Vec<String>| {
            let read = read_at_res(dir, name, quiet_dir);
            let path = || join_path_bytes(display_dir, name.to_bytes());
            self.apply(ig, dir_rel, BaseKind::UnderRoot, tier, read, path, errors);
        };
        let never = self.policy == GitIgnorePolicy::Never;
        if nested_git && !self.options.no_ignore_exclude && !never {
            let path = match dots.local_git {
                Some(FileKind::Dir) => {
                    load_at(ig, c".git/info/exclude", Tier::Exclude, errors);
                    None
                }
                Some(FileKind::File) => match read_at_res(dir, c".git", false) {
                    ReadFileRes::Ok(text) if std::str::from_utf8(&text).is_ok() => {
                        gitdir_text_exclude(display_dir, &text)
                    }
                    _ => None,
                },
                Some(FileKind::Symlink) => git_exclude_path(display_dir, FileKind::Symlink),
                Some(FileKind::Other) | None => None,
            };
            if let Some(path) = path {
                self.load_path(
                    ig,
                    dir_rel,
                    BaseKind::UnderRoot,
                    Tier::Exclude,
                    path,
                    errors,
                );
            }
        }
        if dots.has_gitignore && !never && (in_repo || self.policy == GitIgnorePolicy::Always) {
            load_at(ig, c".gitignore", Tier::Gitignore, errors);
        }
        if self.options.no_ignore_dot {
            return;
        }
        if dots.has_ignore {
            load_at(ig, c".ignore", Tier::Ignore, errors);
        }
        match self.tool {
            ToolIgnore::Rgignore if dots.has_rgignore => {
                load_at(ig, c".rgignore", Tier::Rgignore, errors);
            }
            ToolIgnore::FdIgnore if dots.has_fdignore => {
                load_at(ig, c".fdignore", Tier::FdIgnore, errors);
            }
            _ => {}
        }
    }
}

/// The global gitignore, read when the first repository is entered.
struct GlobalIgnore<'a> {
    ig: &'a mut Ignore,
    loaded: &'a mut bool,
    path: Option<&'a [u8]>,
}

impl GlobalIgnore<'_> {
    fn ensure(&mut self, options: &IgnoreOptions) {
        if options.no_ignore_global || std::mem::replace(self.loaded, true) {
            return;
        }
        self.ig.set_fold(options.case_mode());
        if let Some(path) = self.path
            && let Ok(Some(data)) = read_ignore_path_bytes(path)
        {
            self.ig
                .add_tiered(b"", BaseKind::UnderRoot, &data, Tier::Global);
        }
    }
}

impl RawWalk {
    pub fn new(opts: RawOptions) -> RawWalk {
        RawWalk {
            opts,
            core: WalkCore::default(),
            root_at: 0,
        }
    }

    /// Every path that could not be read, or was too deep, in the order they were met.
    pub fn all_errors(&self) -> &[String] {
        &self.core.errors
    }

    /// The rules in force where the walk is now.
    pub fn ignore(&self) -> &Ignore {
        &self.core.ig
    }

    /// Whether the walk is inside a repository now.
    pub fn in_repo(&self) -> bool {
        self.core.repo
    }

    /// Lists `pending` and puts it on the stack.
    fn push(&mut self, pending: PendingRawDir) {
        let RawWalk { opts, core, .. } = self;
        let Ok(fd) = DirFd::open_path_bytes(&pending.dir, pending.depth == 0) else {
            core.note_error(&pending.dir);
            return;
        };
        if pending.depth > 0
            && opts.one_file_system
            && dir_dev(&fd).is_some_and(|dev| Some(dev) != core.root_dev)
        {
            return;
        }
        let scan_ig = !opts.no_ignore;
        let list_cfg = RawListConfig {
            scan_ignore_dots: scan_ig,
            sort_entries: opts.sorted,
            drop_hidden: !opts.hidden && !scan_ig && opts.excludes.is_empty(),
            ..RawListConfig::default()
        };
        let (mut slab, mut entries) = core.take_frame_bufs();
        let listed = list_dir_raw(
            &fd,
            list_cfg,
            |_| true,
            &mut core.dent_buf,
            &mut slab,
            &mut entries,
        );
        let Ok(dots) = listed else {
            core.note_error(&pending.dir);
            return;
        };
        let saved = SavedRules {
            mark: core.ig.mark(),
            repo: core.repo,
            git_floor: core.ig.peek_repo(),
        };
        if scan_ig {
            let load = LoadCfg {
                policy: opts.gitignore,
                tool: opts.tool,
                options: &opts.ignore,
            };
            let mut global = GlobalIgnore {
                ig: &mut core.global_ig,
                loaded: &mut core.global_loaded,
                path: opts.global_ignore.as_deref(),
            };
            let is_root = pending.rel.is_empty();
            let mut nested_git = false;
            if is_root {
                core.repo = load.load_root(
                    &mut core.ig,
                    &mut global,
                    &pending.dir,
                    dots.local_git,
                    false,
                    &mut core.errors,
                );
            } else if dots.local_git.is_some() && opts.gitignore != GitIgnorePolicy::Never {
                core.repo = true;
                core.ig.enter_repo();
                global.ensure(&opts.ignore);
                nested_git = true;
            }
            if is_root || dots != DirMeta::default() {
                load.load_open_dir(
                    &mut core.ig,
                    &fd,
                    &pending.dir,
                    &pending.rel,
                    &dots,
                    core.repo,
                    nested_git,
                    &mut core.errors,
                );
            }
        }
        core.push_frame(pending, slab, entries, saved);
    }
}

impl Iterator for RawWalk {
    type Item = RawEntry;

    fn next(&mut self) -> Option<RawEntry> {
        if let Some(pending) = self.core.pending.take() {
            self.push(pending);
        }
        loop {
            let cfg = WalkCfg {
                hidden: self.opts.hidden,
                no_ignore: self.opts.no_ignore,
                max_depth: self.opts.max_depth,
                enter_git: self.opts.enter_git,
                tool: self.opts.tool,
                excludes: &self.opts.excludes,
            };
            if let Some(entry) = self.core.walk_step(&cfg) {
                return Some(entry);
            }
            let root = self.opts.roots.get(self.root_at)?.clone();
            self.root_at += 1;
            let st = match raw_root_stat(&root) {
                Ok(st) => st,
                Err(_) => {
                    self.core.note_error(&root);
                    continue;
                }
            };
            self.core.root_dev = Some(st.dev());
            match classify_root_stat(root, &st, self.opts.max_depth) {
                RootAction::PushDir(dir) => self.push(PendingRawDir {
                    dir,
                    rel: Vec::new(),
                    depth: 0,
                }),
                RootAction::Yield(entry) => return Some(entry),
                RootAction::Skip => {}
            }
        }
    }
}

/// The rules of one root, built once and shared by every worker.
pub struct RootIgnore {
    pub root: Ignore,
    pub global: Ignore,
    /// The rules of `--ignore-file`, which come after those of the tree.
    pub custom: Ignore,
    pub in_repo: bool,
    /// Off with `--no-ignore-files`, even for a file named after it.
    pub custom_on: bool,
    pub custom_fold: bool,
}

impl RootIgnore {
    pub fn empty() -> RootIgnore {
        RootIgnore {
            root: Ignore::empty(),
            global: Ignore::empty(),
            custom: Ignore::empty(),
            in_repo: false,
            custom_on: true,
            custom_fold: false,
        }
    }

    /// Adds the contents of an `--ignore-file`. `base` is the root relative to the current
    /// directory, empty for that directory itself, because a leading `/` is anchored there.
    pub fn add_custom_ignore_bytes(&mut self, base: &[u8], data: &[u8]) {
        if !self.custom_on {
            return;
        }
        if self.custom_fold {
            self.custom.set_fold(CaseMode::Insensitive);
        }
        let kind = if base.is_empty() {
            BaseKind::UnderRoot
        } else {
            BaseKind::Ancestor
        };
        self.custom.add_tiered(base, kind, data, Tier::Gitignore);
    }

    #[inline]
    pub fn has_any_rules(&self) -> bool {
        self.root.has_any_rules() || self.custom.has_any_rules() || self.global.has_any_rules()
    }

    /// Whether the entry `name` of the directory `parent_rel` is ignored.
    #[inline]
    pub fn is_ignored_entry(
        &self,
        dig: &DirIgnore,
        parent_rel: &[u8],
        name: &[u8],
        kind: EntryKind,
        scratch: &mut EntryScratch,
    ) -> bool {
        self.entry_verdict(dig, parent_rel, name, kind, scratch) == Some(true)
    }

    /// What the rules of this root and of `dig` say about the entry `name` of `parent_rel`:
    /// `Some(true)` ignores it, `Some(false)` includes it again and shows it even when it is
    /// hidden, and `None` is no match.
    pub fn entry_verdict(
        &self,
        dig: &DirIgnore,
        parent_rel: &[u8],
        name: &[u8],
        kind: EntryKind,
        scratch: &mut EntryScratch,
    ) -> Option<bool> {
        let below = dig
            .ig
            .as_ref()
            .and_then(|ig| ig.verdict_ranked_entry(parent_rel, name, kind, false, scratch));
        // The directory's own rule wins over the root's of the same or a lower tier.
        if let Some((tier, ignored)) = below
            && tier >= self.root.max_tier()
        {
            return Some(ignored);
        }
        let skip_git = dig.hide_root_git || !dig.in_repo;
        let above = self
            .root
            .verdict_ranked_entry(parent_rel, name, kind, skip_git, scratch);
        match (below, above) {
            (Some(below), Some(above)) => {
                return Some(if below.0 >= above.0 { below.1 } else { above.1 });
            }
            (Some((_, ignored)), None) | (None, Some((_, ignored))) => return Some(ignored),
            (None, None) => {}
        }
        if let Some(ignored) = self.custom.verdict_entry(parent_rel, name, kind, scratch) {
            return Some(ignored);
        }
        if !dig.in_repo {
            return None;
        }
        self.global.verdict_entry(parent_rel, name, kind, scratch)
    }
}

/// The rules that directories below the root add. Without any, it holds no memory.
#[derive(Default)]
pub struct DirIgnore {
    pub in_repo: bool,
    /// A nested repository hides the git rules of the root.
    pub hide_root_git: bool,
    pub(crate) ig: Option<Box<Ignore>>,
}

/// Where [`DirIgnore::rollback`] cuts back to.
#[derive(Clone, Copy, Debug)]
pub struct DirIgnoreMark {
    /// The size and repository floor of the rules, if there were any.
    ig: Option<((usize, usize), u64)>,
    in_repo: bool,
    hide_root_git: bool,
}

impl DirIgnore {
    pub fn root(in_repo: bool) -> DirIgnore {
        DirIgnore {
            in_repo,
            ..DirIgnore::default()
        }
    }

    pub fn has_rules(&self) -> bool {
        self.ig.is_some()
    }

    pub fn clone_state(&self) -> DirIgnore {
        DirIgnore {
            in_repo: self.in_repo,
            hide_root_git: self.hide_root_git,
            ig: self.ig.clone(),
        }
    }

    /// Records the state before a directory extends it, so that a serial walk can use one stack
    /// instead of a copy for each directory.
    pub fn checkpoint(&self) -> DirIgnoreMark {
        DirIgnoreMark {
            ig: self.ig.as_ref().map(|ig| (ig.mark(), ig.peek_repo())),
            in_repo: self.in_repo,
            hide_root_git: self.hide_root_git,
        }
    }

    /// Restores the state of `mark` when the directory is done.
    pub fn rollback(&mut self, mark: &DirIgnoreMark) {
        match (mark.ig, &mut self.ig) {
            (Some((at, git_floor)), Some(ig)) => {
                ig.rewind(at);
                ig.restore_repo(git_floor);
            }
            _ => self.ig = None,
        }
        self.in_repo = mark.in_repo;
        self.hide_root_git = mark.hide_root_git;
    }

    /// [`extend_dir_ignore_with_tool_options`](crate::extend_dir_ignore_with_tool_options) for
    /// ripgrep's `.rgignore`.
    #[expect(clippy::too_many_arguments)]
    pub fn extend_in_dir_options(
        &mut self,
        dir: &DirFd,
        display_dir: &[u8],
        dir_rel: &[u8],
        dots: &DirMeta,
        policy: GitIgnorePolicy,
        options: &IgnoreOptions,
        errors: &mut Vec<String>,
    ) -> bool {
        let tool = ToolIgnore::Rgignore;
        self.extend(
            dir,
            display_dir,
            dir_rel,
            dots,
            policy,
            tool,
            options,
            errors,
        )
    }

    /// Adds the rules of the open directory `dir`, and returns whether anything changed.
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn extend(
        &mut self,
        dir: &DirFd,
        display_dir: &[u8],
        dir_rel: &[u8],
        dots: &DirMeta,
        policy: GitIgnorePolicy,
        tool: ToolIgnore,
        options: &IgnoreOptions,
        errors: &mut Vec<String>,
    ) -> bool {
        let has_tool = match tool {
            ToolIgnore::Rgignore => dots.has_rgignore,
            ToolIgnore::FdIgnore => dots.has_fdignore,
        };
        let has_dot = !options.no_ignore_dot && (dots.has_ignore || has_tool);
        let never = policy == GitIgnorePolicy::Never;
        let enter_git = dots.local_git.is_some() && !never;
        let prev = (self.in_repo, self.hide_root_git);
        if enter_git {
            self.in_repo = true;
            self.hide_root_git = true;
        }
        let want_gitignore =
            dots.has_gitignore && !never && (self.in_repo || policy == GitIgnorePolicy::Always);
        if !enter_git && !want_gitignore && !has_dot {
            return false;
        }
        let load = LoadCfg {
            policy,
            tool,
            options,
        };
        let had_rules = self.ig.is_some();
        let mut ig = self.ig.take().unwrap_or_default();
        let before = ig.state();
        if enter_git {
            ig.enter_repo();
        }
        load.load_open_dir(
            &mut ig,
            dir,
            display_dir,
            dir_rel,
            dots,
            self.in_repo,
            enter_git,
            errors,
        );
        let changed = ig.state() != before;
        if had_rules || ig.has_any_rules() {
            self.ig = Some(ig);
        }
        changed || prev != (self.in_repo, self.hide_root_git)
    }
}

/// Builds the rules of the root `root_path`, which is open as `root_dir`, for ripgrep.
pub fn build_root_ignore_options(
    root_path: &[u8],
    root_dir: &DirFd,
    dots: &DirMeta,
    policy: GitIgnorePolicy,
    global_ignore: Option<&[u8]>,
    options: &IgnoreOptions,
    errors: &mut Vec<String>,
) -> RootIgnore {
    let tool = ToolIgnore::Rgignore;
    build_root_ignore(
        root_path,
        root_dir,
        dots,
        policy,
        global_ignore,
        tool,
        options,
        errors,
    )
}

#[expect(clippy::too_many_arguments)]
pub(crate) fn build_root_ignore(
    root_path: &[u8],
    root_dir: &DirFd,
    dots: &DirMeta,
    policy: GitIgnorePolicy,
    global_ignore: Option<&[u8]>,
    tool: ToolIgnore,
    options: &IgnoreOptions,
    errors: &mut Vec<String>,
) -> RootIgnore {
    let mut out = RootIgnore {
        custom_on: !options.no_ignore_files,
        custom_fold: options.ignore_file_case_insensitive,
        ..RootIgnore::empty()
    };
    let load = LoadCfg {
        policy,
        tool,
        options,
    };
    let mut global = GlobalIgnore {
        ig: &mut out.global,
        loaded: &mut false,
        path: global_ignore,
    };
    out.in_repo = load.load_root(
        &mut out.root,
        &mut global,
        root_path,
        dots.local_git,
        true,
        errors,
    );
    let in_repo = out.in_repo;
    load.load_open_dir(
        &mut out.root,
        root_dir,
        root_path,
        b"",
        dots,
        in_repo,
        false,
        errors,
    );
    out
}
