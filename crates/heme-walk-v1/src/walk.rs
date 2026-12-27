//! What every walk shares: the options, the byte-oriented depth-first step (`walk_step`), the plan
//! of the root's ignore files (`plan_root_ignores`), and the search for the global gitignore.

pub(crate) mod paths;

use crate::darwin_bulk::BulkMeta;
use crate::glob::{EntryScratch, Glob, exclude_verdict_entry};
use crate::ignore::{BaseKind, Ignore, Tier};
use crate::os::{FileKind, Stat};
use crate::raw_walk::{RawEntry, read_ignore_path_bytes};
use paths::{join_path_bytes, leaf_of_bytes, lossy_path_bytes, normalize_raw_path};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

/// The deepest a walk goes. Directories are opened from descriptors, so depth costs no path
/// length; this only stops a runaway. A directory cut off here without a `max_depth` is an error.
pub const MAX_DEPTH: usize = 4096;

/// The largest ignore or git file that is read, so that a link to `/dev/zero` or a huge sparse
/// file cannot use up the memory.
pub(crate) const MAX_IGNORE_FILE_BYTES: usize = 4_194_304;

/// When `.gitignore`, `.git/info/exclude` and the global gitignore apply. The other ignore files
/// do not depend on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GitIgnorePolicy {
    /// Inside a git repository.
    #[default]
    RepoOnly,
    /// Everywhere (`--no-require-git`).
    Always,
    /// As if the root were a repository.
    ForceRepo,
    Never,
}

/// The tool whose private ignore file is read. fd never reads `.rgignore` and ripgrep never reads
/// `.fdignore`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ToolIgnore {
    #[default]
    Rgignore,
    FdIgnore,
}

/// Whether an entry is a directory, which rules with a trailing `/` are about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    File,
    Dir,
}

impl From<FileKind> for EntryKind {
    fn from(kind: FileKind) -> Self {
        if kind == FileKind::Dir {
            EntryKind::Dir
        } else {
            EntryKind::File
        }
    }
}

/// Whether ASCII case counts when globs and ignore rules are matched.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CaseMode {
    #[default]
    Sensitive,
    Insensitive,
}

impl CaseMode {
    #[inline(always)]
    pub(crate) fn is_fold(self) -> bool {
        self == CaseMode::Insensitive
    }

    #[inline(always)]
    pub(crate) fn fold(self, b: u8) -> u8 {
        if self.is_fold() {
            b.to_ascii_lowercase()
        } else {
            b
        }
    }
}

/// The ignore sources of a walk, one field per switch of ripgrep. The default reads all of them.
/// `--require-git` is [`GitIgnorePolicy::RepoOnly`] and `--no-require-git` is
/// [`GitIgnorePolicy::Always`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct IgnoreOptions {
    /// `--no-ignore-dot`: skips `.ignore`, `.rgignore` and `.fdignore`.
    pub no_ignore_dot: bool,
    /// `--no-ignore-global`: skips the global gitignore.
    pub no_ignore_global: bool,
    /// `--no-ignore-exclude`: skips `.git/info/exclude`.
    pub no_ignore_exclude: bool,
    /// `--no-ignore-files`: skips the files of `--ignore-file`.
    pub no_ignore_files: bool,
    /// `--ignore-file-case-insensitive`: folds ASCII case in every rule.
    pub ignore_file_case_insensitive: bool,
    /// `--no-ignore-parent`: skips the rules of the directories above the root. A repository above
    /// it is still found.
    pub no_ignore_parent: bool,
    /// Reports ignore files that are not UTF-8 as errors. fd always does.
    pub report_non_utf8: bool,
}

impl IgnoreOptions {
    pub(crate) fn case_mode(&self) -> CaseMode {
        if self.ignore_file_case_insensitive {
            CaseMode::Insensitive
        } else {
            CaseMode::Sensitive
        }
    }

    pub(crate) fn reports_non_utf8(&self, tool: ToolIgnore) -> bool {
        self.report_non_utf8 || tool == ToolIgnore::FdIgnore
    }
}

/// One entry of a listing. Its name is in the slab of the listing.
#[derive(Clone, Copy, Debug)]
pub struct RawDirItem {
    pub off: u32,
    pub len: u32,
    pub kind: FileKind,
    pub ino: u64,
    /// What a bulk listing of macOS already knows about the entry. Empty everywhere else.
    pub meta: BulkMeta,
}

impl RawDirItem {
    #[inline]
    pub fn name<'s>(&self, slab: &'s [u8]) -> &'s [u8] {
        &slab[self.off as usize..][..self.len as usize]
    }
}

/// The git and ignore files seen while a directory was listed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct DirMeta {
    pub local_git: Option<FileKind>,
    pub has_gitignore: bool,
    pub has_ignore: bool,
    pub has_rgignore: bool,
    pub has_fdignore: bool,
}

impl DirMeta {
    /// Records an entry that starts with a dot. `kind` is only asked for a `.git`, and one that
    /// cannot be told is left out.
    #[inline]
    pub fn record(&mut self, leaf: &[u8], kind: impl FnOnce() -> FileKind) {
        match leaf {
            b".git" => {
                let kind = kind();
                if kind != FileKind::Other {
                    self.local_git = Some(kind);
                }
            }
            b".gitignore" => self.has_gitignore = true,
            b".ignore" => self.has_ignore = true,
            b".rgignore" => self.has_rgignore = true,
            b".fdignore" => self.has_fdignore = true,
            _ => {}
        }
    }
}

pub(crate) struct PendingRawDir {
    pub(crate) dir: Vec<u8>,
    pub(crate) rel: Vec<u8>,
    pub(crate) depth: usize,
}

pub(crate) struct RawAncestor {
    pub(crate) dir: Vec<u8>,
    pub(crate) prefix: Vec<u8>,
}

struct RawFrame {
    dir_sep: Vec<u8>,
    rel_sep: Vec<u8>,
    rel_len: usize,
    slab: Vec<u8>,
    entries: Vec<RawDirItem>,
    at: usize,
    saved: SavedRules,
    depth: usize,
}

/// The ignore state before a directory added to it.
#[derive(Clone, Copy)]
pub(crate) struct SavedRules {
    pub(crate) mark: (usize, usize),
    pub(crate) repo: bool,
    pub(crate) git_floor: u64,
}

/// The state of a serial walk besides its options.
#[derive(Default)]
pub(crate) struct WalkCore {
    pub(crate) ig: Ignore,
    pub(crate) repo: bool,
    pub(crate) errors: Vec<String>,
    pub(crate) global_ig: Ignore,
    pub(crate) global_loaded: bool,
    /// The device of the current root, for `one_file_system`. `None` when it is unknown.
    pub(crate) root_dev: Option<u64>,
    stack: Vec<RawFrame>,
    /// The directory yielded last. Its listing waits until the caller asks for another entry.
    pub(crate) pending: Option<PendingRawDir>,
    scratch: EntryScratch,
    pub(crate) dent_buf: Vec<u8>,
    free_slabs: Vec<Vec<u8>>,
    free_entries: Vec<Vec<RawDirItem>>,
}

impl WalkCore {
    pub(crate) fn note_error(&mut self, path: &[u8]) {
        self.errors.push(lossy_path_bytes(path));
    }

    /// Buffers for the listing of one directory, used again when it is done.
    pub(crate) fn take_frame_bufs(&mut self) -> (Vec<u8>, Vec<RawDirItem>) {
        (
            self.free_slabs.pop().unwrap_or_default(),
            self.free_entries.pop().unwrap_or_default(),
        )
    }

    fn give_frame_bufs(&mut self, mut slab: Vec<u8>, mut entries: Vec<RawDirItem>) {
        slab.clear();
        entries.clear();
        if self.free_slabs.len() < 16 && slab.capacity() <= 65_536 {
            self.free_slabs.push(slab);
        }
        if self.free_entries.len() < 16 && entries.capacity() <= 1024 {
            self.free_entries.push(entries);
        }
    }

    pub(crate) fn push_frame(
        &mut self,
        dir: PendingRawDir,
        slab: Vec<u8>,
        entries: Vec<RawDirItem>,
        saved: SavedRules,
    ) {
        let PendingRawDir {
            dir: mut dir_sep,
            rel: mut rel_sep,
            depth,
        } = dir;
        if !dir_sep.is_empty() && !dir_sep.ends_with(b"/") {
            dir_sep.push(b'/');
        }
        let rel_len = rel_sep.len();
        if rel_len > 0 && !rel_sep.ends_with(b"/") {
            rel_sep.push(b'/');
        }
        self.stack.push(RawFrame {
            dir_sep,
            rel_sep,
            rel_len,
            slab,
            entries,
            at: 0,
            saved,
            depth,
        });
    }
}

pub(crate) struct WalkCfg<'a> {
    pub(crate) hidden: bool,
    pub(crate) no_ignore: bool,
    pub(crate) max_depth: Option<usize>,
    pub(crate) enter_git: bool,
    pub(crate) tool: ToolIgnore,
    pub(crate) excludes: &'a [Glob],
}

pub(crate) enum ReadFileRes {
    Ok(Vec<u8>),
    Skip,
    Err,
}

pub(crate) enum RootAction {
    PushDir(Vec<u8>),
    Yield(RawEntry),
    Skip,
}

pub(crate) enum RootIgnoreJob {
    GitExclude {
        dir: Vec<u8>,
        base: Vec<u8>,
        base_kind: BaseKind,
        kind: FileKind,
    },
    File {
        path: Vec<u8>,
        base: Vec<u8>,
        tier: Tier,
    },
}

/// The first line of `text` without surrounding blanks.
fn first_line(text: &[u8]) -> &[u8] {
    trim_ws(text.split(|&b| b == b'\n').next().unwrap_or_default())
}

/// `s` without blanks around it and carriage returns after it.
fn trim_ws(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' ' | b'\t' | b'\r'] = s {
        s = rest;
    }
    s
}

/// The git directory that the pointer file `.git` of `repo_dir` names, or `None` when `text` is
/// not a pointer.
pub(crate) fn gitfile_dir(repo_dir: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    let target = trim_ws(first_line(text).strip_prefix(b"gitdir:")?);
    if target.is_empty() {
        return None;
    }
    Some(normalize_raw_path(&join_path_bytes(repo_dir, target)))
}

/// The exclude file of `gitdir`, or that of the repository its `commondir` file names.
pub(crate) fn gitfile_exclude_path(gitdir: &[u8], commondir: Option<&[u8]>) -> Vec<u8> {
    match commondir.map(first_line).filter(|dir| !dir.is_empty()) {
        Some(dir) => {
            let root = normalize_raw_path(&join_path_bytes(gitdir, dir));
            join_path_bytes(&root, b"info/exclude")
        }
        None => join_path_bytes(gitdir, b"info/exclude"),
    }
}

/// Decides whether the root is in a repository, and which files above it hold rules for it, in
/// order from the outermost directory. The root's own `.git/info/exclude` comes last.
pub(crate) fn plan_root_ignores(
    dir: &[u8],
    ancestors: &[RawAncestor],
    local_git: Option<FileKind>,
    anc_git: Option<(usize, FileKind)>,
    policy: GitIgnorePolicy,
    tool: ToolIgnore,
    options: &IgnoreOptions,
) -> (bool, Vec<RootIgnoreJob>) {
    let anc_git = if local_git.is_some() { None } else { anc_git };
    let repo = match policy {
        GitIgnorePolicy::Never => false,
        GitIgnorePolicy::ForceRepo | GitIgnorePolicy::Always => true,
        GitIgnorePolicy::RepoOnly => local_git.is_some() || anc_git.is_some(),
    };
    let git_root = if policy == GitIgnorePolicy::Never {
        None
    } else {
        anc_git
    };
    // Without a repository, `--no-require-git` applies every `.gitignore` above the root.
    let every_gitignore =
        policy == GitIgnorePolicy::Always && local_git.is_none() && anc_git.is_none();
    let mut jobs = Vec::new();
    let file = |ancestor: &RawAncestor, name: &[u8], tier| RootIgnoreJob::File {
        path: join_path_bytes(&ancestor.dir, name),
        base: ancestor.prefix.clone(),
        tier,
    };
    for (k, ancestor) in ancestors.iter().enumerate().rev() {
        if options.no_ignore_parent {
            break;
        }
        let want_gitignore = match git_root {
            Some((at, kind)) => {
                if k == at && !options.no_ignore_exclude {
                    jobs.push(RootIgnoreJob::GitExclude {
                        dir: ancestor.dir.clone(),
                        base: ancestor.prefix.clone(),
                        base_kind: BaseKind::Ancestor,
                        kind,
                    });
                }
                k <= at
            }
            None => every_gitignore,
        };
        if want_gitignore {
            jobs.push(file(ancestor, b".gitignore", Tier::Gitignore));
        }
        if !options.no_ignore_dot {
            jobs.push(file(ancestor, b".ignore", Tier::Ignore));
            jobs.push(match tool {
                ToolIgnore::Rgignore => file(ancestor, b".rgignore", Tier::Rgignore),
                ToolIgnore::FdIgnore => file(ancestor, b".fdignore", Tier::FdIgnore),
            });
        }
    }
    if let Some(kind) = local_git
        && repo
        && !options.no_ignore_exclude
    {
        jobs.push(RootIgnoreJob::GitExclude {
            dir: dir.to_vec(),
            base: Vec::new(),
            base_kind: BaseKind::UnderRoot,
            kind,
        });
    }
    (repo, jobs)
}

/// What to do with an explicit root.
pub(crate) fn classify_root_stat(root: Vec<u8>, st: &Stat, max_depth: Option<usize>) -> RootAction {
    if st.kind() == FileKind::Dir {
        return if max_depth == Some(0) {
            RootAction::Skip
        } else {
            RootAction::PushDir(root)
        };
    }
    // The caller named this file, so it is an entry whatever its kind: `rg --files /dev/null`
    // prints it.
    RootAction::Yield(RawEntry {
        name: leaf_of_bytes(&root).to_vec(),
        rel: Vec::new(),
        path: root,
        kind: st.kind(),
        depth: 0,
    })
}

/// Whether an entry that is hidden is shown anyway: a glob of the caller includes it, or a `!`
/// rule of an ignore file does.
#[inline]
pub fn hidden_allowed(whitelisted: bool, verdict: Option<bool>) -> bool {
    whitelisted || verdict == Some(false)
}

/// The verdict of the walk's rules, then of the global gitignore inside a repository.
#[inline]
pub(crate) fn core_entry_verdict(
    ig: &Ignore,
    global_ig: &Ignore,
    repo: bool,
    parent_rel: &[u8],
    name: &[u8],
    kind: EntryKind,
    scratch: &mut EntryScratch,
) -> Option<bool> {
    ig.verdict_entry(parent_rel, name, kind, scratch)
        .or_else(|| {
            repo.then(|| global_ig.verdict_entry(parent_rel, name, kind, scratch))
                .flatten()
        })
}

impl WalkCore {
    /// The next entry of the current root, or `None` when it is done.
    pub(crate) fn walk_step(&mut self, cfg: &WalkCfg<'_>) -> Option<RawEntry> {
        loop {
            let has_ig = !cfg.no_ignore
                && (self.ig.has_any_rules() || (self.repo && self.global_ig.has_any_rules()));
            let WalkCore {
                stack,
                scratch,
                ig,
                global_ig,
                repo,
                ..
            } = self;
            let top = stack.last_mut()?;
            let Some(&item) = top.entries.get(top.at) else {
                let done = self.stack.pop()?;
                self.repo = done.saved.repo;
                self.ig.rewind(done.saved.mark);
                self.ig.restore_repo(done.saved.git_floor);
                self.give_frame_bufs(done.slab, done.entries);
                continue;
            };
            top.at += 1;
            let name = item.name(&top.slab);
            let is_hidden = name.first() == Some(&b'.');
            let has_excludes = !cfg.excludes.is_empty();
            if is_hidden && !cfg.hidden && !has_excludes && !has_ig {
                continue;
            }
            let is_git = name == b".git";
            let rel = &top.rel_sep[..top.rel_len];
            let is_dir = item.kind == FileKind::Dir;
            let kind = EntryKind::from(item.kind);
            scratch.reset();
            let mut whitelisted = false;
            if has_excludes {
                match exclude_verdict_entry(cfg.excludes, rel, name, kind, scratch) {
                    Some(true) => continue,
                    // fd has no whitelist: its `-E '!x'` only undoes an earlier exclude.
                    Some(false) => whitelisted = cfg.tool == ToolIgnore::Rgignore,
                    None => {}
                }
            }
            let mut verdict = None;
            if has_ig && (!whitelisted || (is_git && !cfg.enter_git)) {
                verdict = core_entry_verdict(ig, global_ig, *repo, rel, name, kind, scratch);
            }
            if (is_git && !cfg.enter_git && verdict != Some(false))
                || (is_hidden && !cfg.hidden && !hidden_allowed(whitelisted, verdict))
                || (!whitelisted && verdict == Some(true))
            {
                continue;
            }
            let depth = top.depth + 1;
            let child = if scratch.ready {
                scratch.buf.clone()
            } else {
                [&top.rel_sep, name].concat()
            };
            let entry = RawEntry {
                path: [&top.dir_sep, name].concat(),
                rel: child,
                name: name.to_vec(),
                kind: item.kind,
                depth,
            };
            if is_dir && cfg.max_depth.is_none_or(|max| depth < max) {
                if depth < MAX_DEPTH {
                    self.pending = Some(PendingRawDir {
                        dir: with_room_for_slash(&entry.path),
                        rel: with_room_for_slash(&entry.rel),
                        depth,
                    });
                } else {
                    self.note_error(&entry.path);
                }
            }
            return Some(entry);
        }
    }
}

fn with_room_for_slash(path: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(path.len() + 1);
    out.extend_from_slice(path);
    out
}

/// The global gitignore for these values of `HOME` and `XDG_CONFIG_HOME`: `core.excludesFile` of
/// `~/.gitconfig`, else `$XDG_CONFIG_HOME/git/ignore`, else `~/.config/git/ignore`. An empty value
/// counts as unset. The file need not exist.
pub fn resolve_global_ignore(
    home: impl AsRef<[u8]>,
    xdg_config_home: impl AsRef<[u8]>,
) -> Option<Vec<u8>> {
    let (home, xdg_config_home) = (home.as_ref(), xdg_config_home.as_ref());
    if !home.is_empty()
        && let Ok(Some(config)) = read_ignore_path_bytes(&join_path_bytes(home, b".gitconfig"))
        && let Some(path) = parse_gitconfig_excludes(&config, home)
    {
        return Some(path);
    }
    if !xdg_config_home.is_empty() {
        return Some(join_path_bytes(xdg_config_home, b"git/ignore"));
    }
    if !home.is_empty() {
        return Some(join_path_bytes(home, b".config/git/ignore"));
    }
    None
}

/// [`resolve_global_ignore`] for the environment of the process. `USERPROFILE` stands in for an
/// unset `HOME`.
pub fn resolve_global_ignore_env() -> Option<Vec<u8>> {
    resolve_global_ignore_vars(|name| std::env::var_os(name).map(OsString::into_vec))
}

/// [`resolve_global_ignore_env`] with the environment that `var` reads.
pub fn resolve_global_ignore_vars(var: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let home = var("HOME")
        .filter(|home| !home.is_empty())
        .or_else(|| var("USERPROFILE"))
        .unwrap_or_default();
    resolve_global_ignore(&home, var("XDG_CONFIG_HOME").unwrap_or_default())
}

pub(crate) fn parse_gitconfig_excludes(text: &[u8], home: &[u8]) -> Option<Vec<u8>> {
    let mut in_core = false;
    let mut found = None;
    let blank_or_comment = |line: &[u8]| matches!(line.first(), None | Some(b'#' | b';'));
    for raw in text.split(|&b| b == b'\n') {
        // Git reads a configuration as bytes, but Blood drops a line that is not UTF-8.
        if std::str::from_utf8(raw).is_err() {
            continue;
        }
        let mut line = trim_ws(raw);
        if blank_or_comment(line) {
            continue;
        }
        if line[0] == b'[' {
            let Some(end) = memchr::memchr(b']', line) else {
                continue;
            };
            in_core = trim_ws(&line[1..end]).eq_ignore_ascii_case(b"core");
            line = trim_ws(&line[end + 1..]);
            if blank_or_comment(line) {
                continue;
            }
        }
        if !in_core {
            continue;
        }
        if let Some(eq) = memchr::memchr(b'=', line)
            && trim_ws(&line[..eq]).eq_ignore_ascii_case(b"excludesfile")
        {
            found = expand_tilde(&parse_gitconfig_value(&line[eq + 1..]), home);
        }
    }
    found
}

/// A value of a git configuration, with quotes and escapes resolved and a comment removed.
fn parse_gitconfig_value(raw: &[u8]) -> Vec<u8> {
    let blanks = raw.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
    let raw = &raw[blanks..];
    let mut out = Vec::with_capacity(raw.len());
    let mut in_quote = false;
    // Unquoted blanks at the end do not count.
    let mut keep = 0;
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        match b {
            b'"' => {
                keep = if in_quote { out.len() } else { keep };
                in_quote = !in_quote;
            }
            b'\\' if i + 1 < raw.len() => {
                i += 1;
                out.push(match raw[i] {
                    b't' if in_quote => b'\t',
                    b'n' if in_quote => b'\n',
                    other => other,
                });
                keep = out.len();
            }
            b'#' | b';' | b'\r' if !in_quote => break,
            _ => {
                out.push(b);
                if in_quote || !matches!(b, b' ' | b'\t') {
                    keep = out.len();
                }
            }
        }
        i += 1;
    }
    out.truncate(keep);
    out
}

/// `path` with a leading `~` or `~/` replaced by `home`. `None` for an empty path, for `~user`,
/// and without a home.
pub(crate) fn expand_tilde(path: &[u8], home: &[u8]) -> Option<Vec<u8>> {
    match path {
        [] => None,
        [b'~', ..] if home.is_empty() => None,
        [b'~'] | [b'~', b'/'] => Some(home.to_vec()),
        [b'~', b'/', rest @ ..] => Some(join_path_bytes(home, rest)),
        [b'~', ..] => None,
        _ => Some(path.to_vec()),
    }
}
