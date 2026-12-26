//! Ignore files: `.gitignore`, `.git/info/exclude`, `.ignore`, `.rgignore`, the global gitignore
//! and `--ignore-file`.
//!
//! Each directory that contributes rules adds one [`Node`] to a shared, immutable chain, so queued
//! directories carry only a pointer. Tiers outrank depth: a parent `.ignore` beats a nested
//! `.gitignore`; within one tier the deepest file, then the last line, wins.
use crate::cli::Options;
use crate::glob::{self, dangling_escape};
use crate::os;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_FILE: u64 = 4_194_304;
const MAX_FILE_VARIANTS: usize = 65_536;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tier {
    Exclude,
    Gitignore,
    Ignore,
    Rgignore,
}

impl Tier {
    fn is_git(self) -> bool {
        self <= Tier::Gitignore
    }
}

struct Rule {
    pattern: Vec<u8>,
    anchored: bool,
    dir_only: bool,
    negated: bool,
}

/// Where a rule file sits relative to the walked root.
#[derive(Clone)]
enum Base {
    /// A directory inside the root, relative to it (empty for the root itself).
    Under(Vec<u8>),
    /// The root's path relative to a directory above it.
    Above(Vec<u8>),
}

struct RuleFile {
    base: Base,
    tier: Tier,
    fold: bool,
    rules: Vec<Rule>,
    /// Rules whose last segment is plain text, by that text; and `*.ext` rules by extension.
    exact: HashMap<Vec<u8>, Vec<u32>>,
    ext: HashMap<Vec<u8>, Vec<u32>>,
    general: Vec<u32>,
}

impl RuleFile {
    fn parse(base: Base, tier: Tier, fold: bool, data: &[u8]) -> RuleFile {
        let mut f = RuleFile {
            base,
            tier,
            fold,
            rules: vec![],
            exact: HashMap::new(),
            ext: HashMap::new(),
            general: vec![],
        };
        let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
        let mut budget = (MAX_FILE_VARIANTS, MAX_FILE as usize);
        for line in data.split(|b| *b == b'\n') {
            f.line(line, &mut budget);
        }
        f
    }

    fn line(&mut self, line: &[u8], budget: &mut (usize, usize)) {
        let mut line = line.strip_suffix(b"\r").unwrap_or(line);
        while let Some(rest) = line.strip_suffix(b" ") {
            if dangling_escape(rest) {
                break;
            }
            line = rest;
        }
        if line.is_empty() || line[0] == b'#' {
            return;
        }
        let (negated, body) = match line.strip_prefix(b"!") {
            Some(r) => (true, r),
            None => (false, line),
        };
        // The outer slashes are taken off before braces expand, so `/{a,b}/` anchors both.
        let (dir_only, body) = match body.strip_suffix(b"/") {
            Some(r) => (true, r),
            None => (false, body),
        };
        let (lead, body) = match body.strip_prefix(b"/") {
            Some(r) => (true, r),
            None => (false, body),
        };
        if body.is_empty() || dangling_escape(body) {
            return;
        }
        let utf8 = std::str::from_utf8(body).is_ok();
        if utf8 && body.contains(&b'{') {
            let vs = glob::variants(body);
            let bytes: usize = vs.iter().map(|v| v.pattern.len()).sum();
            if vs.len() <= 1 || (vs.len() <= budget.0 && bytes <= budget.1) {
                if vs.len() > 1 {
                    *budget = (budget.0 - vs.len(), budget.1 - bytes);
                }
                for v in vs {
                    self.push(Rule {
                        pattern: v.pattern,
                        anchored: lead || v.anchored,
                        dir_only: dir_only || v.dir_only,
                        negated,
                    });
                }
                return;
            }
        }
        self.push(Rule {
            pattern: body.to_vec(),
            anchored: lead || body.contains(&b'/'),
            dir_only,
            negated,
        });
    }

    fn push(&mut self, r: Rule) {
        let id = self.rules.len() as u32;
        let plain = |s: &[u8]| !s.iter().any(|b| b"*?[]\\/".contains(b));
        let key = |s: &[u8]| {
            if self.fold {
                s.to_ascii_lowercase()
            } else {
                s.to_vec()
            }
        };
        let leaf = r.pattern.rsplit(|b| *b == b'/').next().unwrap_or(&[]);
        let simple = r.pattern.len() == leaf.len() || !r.pattern.contains(&b'[');
        if simple && plain(leaf) {
            self.exact.entry(key(leaf)).or_default().push(id);
        } else if let (true, Some(ext)) = (simple, leaf.strip_prefix(b"*."))
            && plain(ext)
            && !ext.contains(&b'.')
        {
            self.ext.entry(key(ext)).or_default().push(id);
        } else {
            self.general.push(id);
        }
        self.rules.push(r);
    }

    /// The last rule matching `path` decides: `Some(true)` ignores it, `Some(false)` keeps it.
    fn verdict(&self, path: &[u8], leaf: usize, is_dir: bool) -> Option<bool> {
        let name = &path[leaf..];
        let lowered;
        let key = if self.fold {
            lowered = name.to_ascii_lowercase();
            &lowered[..]
        } else {
            name
        };
        let mut joined: Option<Vec<u8>> = None;
        let mut hit = |id: u32| {
            let r = &self.rules[id as usize];
            if r.dir_only && !is_dir {
                return false;
            }
            if !r.anchored {
                return glob::segment_match(&r.pattern, name, self.fold);
            }
            match &self.base {
                Base::Under(b) if b.is_empty() => glob::path_match(&r.pattern, path, self.fold),
                Base::Under(b) => glob::path_match(&r.pattern, &path[b.len() + 1..], self.fold),
                Base::Above(p) => {
                    let full = joined.get_or_insert_with(|| [p, &b"/"[..], path].concat());
                    glob::path_match(&r.pattern, full, self.fold)
                }
            }
        };
        let mut best: Option<u32> = None;
        let mut try_all = |ids: &[u32]| {
            for &id in ids.iter().rev() {
                if best.is_some_and(|b| b > id) {
                    break;
                }
                if hit(id) {
                    best = Some(id);
                    break;
                }
            }
        };
        if let Some(ids) = self.exact.get(key) {
            try_all(ids);
        }
        if !self.ext.is_empty()
            && let Some(dot) = memchr::memrchr(b'.', key)
            && let Some(ids) = self.ext.get(&key[dot + 1..])
        {
            try_all(ids);
        }
        try_all(&self.general);
        best.map(|id| !self.rules[id as usize].negated)
    }
}

/// The rule files of one directory, linked to those of its parents.
pub struct Node {
    parent: Option<Arc<Node>>,
    files: Vec<RuleFile>,
    /// This directory starts a repository, so git rules above it no longer apply.
    repo_start: bool,
}

/// The ignore state of one directory.
#[derive(Clone)]
pub struct State {
    chain: Option<Arc<Node>>,
    in_repo: bool,
}

/// Rules that do not depend on the directory, shared by a whole walk.
pub struct Root {
    custom: Vec<RuleFile>,
    global: Option<RuleFile>,
}

/// Names of interest seen while listing a directory.
#[derive(Default, Clone, Copy)]
pub struct Dots {
    pub git: bool,
    pub gitignore: bool,
    pub ignore: bool,
    pub rgignore: bool,
}

impl Dots {
    pub fn note(&mut self, name: &[u8]) {
        match name {
            b".git" => self.git = true,
            b".gitignore" => self.gitignore = true,
            b".ignore" => self.ignore = true,
            b".rgignore" => self.rgignore = true,
            _ => {}
        }
    }
}

fn read_file(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    // O_NONBLOCK keeps a FIFO with an ignore file's name from blocking the open.
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    let meta = f.metadata()?;
    if meta.is_dir() {
        return Err(std::io::Error::from_raw_os_error(libc::EISDIR));
    }
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Ok(None);
    }
    let mut data = Vec::with_capacity(meta.len() as usize + 1);
    f.take(MAX_FILE + 1).read_to_end(&mut data)?;
    Ok((data.len() as u64 <= MAX_FILE).then_some(data))
}

/// Loads `--ignore-file` arguments and the global gitignore for a walk rooted at `prefix`, the
/// root's path relative to the working directory.
pub fn load_root(o: &Options, prefix: &[u8]) -> Root {
    let fold = o.ignore_file_case_insensitive;
    let mut custom = vec![];
    if !o.no_ignore_files {
        for f in &o.ignore_files {
            let base = if prefix.is_empty() {
                Base::Under(vec![])
            } else {
                Base::Above(prefix.to_vec())
            };
            match read_file(Path::new(OsStr::from_bytes(f))) {
                Ok(Some(d)) => custom.push(RuleFile::parse(base, Tier::Gitignore, fold, &d)),
                Ok(None) => {}
                Err(e) => o.message(&os::path_error(f, &e)),
            }
        }
    }
    let global = (!o.no_ignore && !o.no_ignore_vcs && !o.no_ignore_global)
        .then(global_path)
        .flatten()
        .and_then(|p| read_file(&p).ok().flatten())
        .map(|d| RuleFile::parse(Base::Under(vec![]), Tier::Gitignore, fold, &d));
    Root { custom, global }
}

impl Root {
    pub fn has_custom(&self) -> bool {
        self.custom.iter().any(|f| !f.rules.is_empty())
    }
}

struct Loader<'a> {
    o: &'a Options,
    files: Vec<RuleFile>,
    failed: bool,
}

impl Loader<'_> {
    fn load(&mut self, path: &Path, base: Base, tier: Tier) {
        match read_file(path) {
            Ok(Some(d)) => {
                let f = RuleFile::parse(base, tier, self.o.ignore_file_case_insensitive, &d);
                if !f.rules.is_empty() {
                    self.files.push(f);
                }
            }
            Ok(None) => {}
            Err(e) => match e.raw_os_error() {
                Some(libc::ENOENT | libc::ENOTDIR | libc::EACCES | libc::EISDIR) => {}
                _ => {
                    self.failed = true;
                    self.o
                        .message(&os::path_error(path.as_os_str().as_bytes(), &e));
                }
            },
        }
    }

    fn exclude(&mut self, dir: &Path, base: Base) {
        if self.o.no_ignore_exclude {
            return;
        }
        let git = dir.join(".git");
        let Ok(meta) = std::fs::metadata(&git) else {
            return;
        };
        let root = if meta.is_dir() {
            git
        } else {
            match git_pointer(dir, &git) {
                Some(p) => p,
                None => return,
            }
        };
        self.load(&root.join("info/exclude"), base, Tier::Exclude);
    }

    fn dots(&mut self, dir: &Path, base: &Base) {
        if !self.o.no_ignore_dot {
            self.load(&dir.join(".ignore"), base.clone(), Tier::Ignore);
            self.load(&dir.join(".rgignore"), base.clone(), Tier::Rgignore);
        }
    }
}

/// Follows a worktree or submodule `.git` file to the directory holding `info/exclude`.
fn git_pointer(dir: &Path, file: &Path) -> Option<PathBuf> {
    let first = |p: &Path| {
        let text = String::from_utf8(read_file(p).ok()??).ok()?;
        Some(
            text.lines()
                .next()
                .unwrap_or("")
                .trim_matches([' ', '\t', '\r'])
                .to_string(),
        )
    };
    let line = first(file)?;
    let target = line.strip_prefix("gitdir:")?.trim_matches([' ', '\t']);
    if target.is_empty() {
        return None;
    }
    let gitdir = dir.join(target);
    Some(match first(&gitdir.join("commondir")) {
        Some(c) if !c.is_empty() => gitdir.join(c),
        _ => gitdir,
    })
}

impl State {
    pub fn empty() -> State {
        State {
            chain: None,
            in_repo: false,
        }
    }

    /// The state of the walked root: rules from the directories above it, then its own.
    /// The flag reports an unreadable ignore file.
    pub fn root(o: &Options, dir: &Path, dots: Dots) -> (State, bool) {
        if o.no_ignore {
            return (State::empty(), false);
        }
        let mut l = Loader {
            o,
            files: vec![],
            failed: false,
        };
        let vcs = !o.no_ignore_vcs;
        // Directories above the root, nearest first, with the root's path relative to each.
        let mut above: Vec<(PathBuf, Vec<u8>)> = vec![];
        if let Ok(canon) = std::fs::canonicalize(dir) {
            for a in canon.ancestors().skip(1) {
                let rel = canon.strip_prefix(a).unwrap_or(Path::new(""));
                if a.parent().is_none() {
                    // The file system root itself is never consulted.
                    break;
                }
                above.push((a.to_path_buf(), rel.as_os_str().as_bytes().to_vec()));
            }
        }
        let repo_above = (vcs && !dots.git)
            .then(|| {
                above
                    .iter()
                    .position(|(d, _)| std::fs::symlink_metadata(d.join(".git")).is_ok())
            })
            .flatten();
        let in_repo = vcs && (dots.git || repo_above.is_some() || o.no_require_git);
        if !o.no_ignore_parent {
            for (k, (d, rel)) in above.iter().enumerate().rev() {
                let base = Base::Above(rel.clone());
                let git = match repo_above {
                    Some(r) => {
                        if k == r {
                            l.exclude(d, base.clone());
                        }
                        k <= r
                    }
                    None => vcs && o.no_require_git && !dots.git,
                };
                if git {
                    l.load(&d.join(".gitignore"), base.clone(), Tier::Gitignore);
                }
                l.dots(d, &base);
            }
        }
        let here = Base::Under(vec![]);
        if in_repo && dots.git {
            l.exclude(dir, here.clone());
        }
        if in_repo && dots.gitignore {
            l.load(&dir.join(".gitignore"), here.clone(), Tier::Gitignore);
        }
        if dots.ignore || dots.rgignore {
            l.dots(dir, &here);
        }
        let failed = l.failed;
        let chain = (!l.files.is_empty()).then(|| {
            Arc::new(Node {
                parent: None,
                files: l.files,
                repo_start: false,
            })
        });
        (State { chain, in_repo }, failed)
    }

    /// The state inside the subdirectory `rel` of the walk.
    pub fn enter(&self, o: &Options, dir: &Path, rel: &[u8], dots: Dots) -> (State, bool) {
        let mut s = self.clone();
        let starts_repo = dots.git && !o.no_ignore_vcs;
        if o.no_ignore
            || !(starts_repo
                || dots.gitignore
                || (!o.no_ignore_dot && (dots.ignore || dots.rgignore)))
        {
            return (s, false);
        }
        s.in_repo |= starts_repo;
        let mut l = Loader {
            o,
            files: vec![],
            failed: false,
        };
        let base = Base::Under(rel.to_vec());
        if starts_repo {
            l.exclude(dir, base.clone());
        }
        if dots.gitignore && !o.no_ignore_vcs && s.in_repo {
            l.load(&dir.join(".gitignore"), base.clone(), Tier::Gitignore);
        }
        if dots.ignore || dots.rgignore {
            l.dots(dir, &base);
        }
        let failed = l.failed;
        if starts_repo || !l.files.is_empty() {
            s.chain = Some(Arc::new(Node {
                parent: s.chain.take(),
                files: l.files,
                repo_start: starts_repo,
            }));
        }
        (s, failed)
    }

    /// Whether `path` (relative to the walked root) is ignored, kept by a `!` rule, or unmatched.
    pub fn verdict(&self, root: &Root, path: &[u8], leaf: usize, is_dir: bool) -> Option<bool> {
        let mut best: Option<(Tier, bool)> = None;
        let mut git = true;
        let mut node = self.chain.as_deref();
        while let Some(n) = node {
            for f in n.files.iter().rev() {
                if (f.tier.is_git() && !git) || best.is_some_and(|(t, _)| t >= f.tier) {
                    continue;
                }
                if let Some(v) = f.verdict(path, leaf, is_dir) {
                    best = Some((f.tier, v));
                }
            }
            git &= !n.repo_start;
            node = n.parent.as_deref();
        }
        if let Some((_, v)) = best {
            return Some(v);
        }
        for f in root.custom.iter().rev() {
            if let Some(v) = f.verdict(path, leaf, is_dir) {
                return Some(v);
            }
        }
        if self.in_repo {
            return root.global.as_ref()?.verdict(path, leaf, is_dir);
        }
        None
    }

    pub fn has_rules(&self, root: &Root) -> bool {
        self.chain.is_some() || !root.custom.is_empty() || (self.in_repo && root.global.is_some())
    }
}

/// `core.excludesFile` from `~/.gitconfig`, else git's default locations.
fn global_path() -> Option<PathBuf> {
    let var = |n| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let home = var("HOME");
    if let Some(h) = &home
        && let Ok(cfg) = std::fs::read(h.join(".gitconfig"))
        && let Some(p) = excludes_file(&String::from_utf8_lossy(&cfg), h)
    {
        return Some(p);
    }
    if let Some(x) = var("XDG_CONFIG_HOME") {
        return Some(x.join("git/ignore"));
    }
    home.map(|h| h.join(".config/git/ignore"))
}

fn excludes_file(cfg: &str, home: &Path) -> Option<PathBuf> {
    let ws = [' ', '\t', '\r'];
    let (mut core, mut found) = (false, None);
    for line in cfg.lines() {
        let mut line = line.trim_matches(ws);
        if line.starts_with(['#', ';']) {
            continue;
        }
        if let Some(r) = line.strip_prefix('[') {
            let Some((name, rest)) = r.split_once(']') else {
                continue;
            };
            core = name.trim_matches(ws).eq_ignore_ascii_case("core");
            line = rest.trim_matches(ws);
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if core && key.trim_matches(ws).eq_ignore_ascii_case("excludesfile") {
            let v = config_value(value);
            found = match v.strip_prefix('~') {
                _ if v.is_empty() => None,
                None => Some(PathBuf::from(&v)),
                Some("" | "/") => Some(home.to_path_buf()),
                Some(r) => r.strip_prefix('/').map(|r| home.join(r)),
            };
        }
    }
    found
}

fn config_value(raw: &str) -> String {
    let mut out = String::new();
    let (mut quoted, mut keep) = (false, 0);
    let mut it = raw.trim_start_matches([' ', '\t']).chars();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                quoted = !quoted;
                keep = keep.max(out.len());
                continue;
            }
            '#' | ';' | '\r' if !quoted => break,
            '\\' => {
                let Some(n) = it.next() else { break };
                out.push(match n {
                    't' if quoted => '\t',
                    'n' if quoted => '\n',
                    n => n,
                });
            }
            c => {
                out.push(c);
                if !quoted && matches!(c, ' ' | '\t') {
                    continue;
                }
            }
        }
        keep = out.len();
    }
    out.truncate(keep);
    out
}
