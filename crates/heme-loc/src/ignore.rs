//! The rules of `.gitignore`, `.ignore`, `.rgignore`, `.git/info/exclude` and the global gitignore.
//!
//! Sources have a precedence tier. The highest tier with a matching rule decides, and within a
//! tier the last matching rule. Each directory adds a [`Level`] on top of its parent's.
use crate::glob::{Rule, parse};
use crate::sys;
use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

const MAX_FILE: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Global,
    Exclude,
    Gitignore,
    Ignore,
    Rgignore,
}

impl Tier {
    fn is_git(self) -> bool {
        matches!(self, Tier::Exclude | Tier::Gitignore)
    }
}

enum Base {
    /// The directory of the rule, relative to the walked root.
    Below(usize),
    /// The path from the directory of the rule, above the walked root, down to the root.
    Above(Vec<u8>),
}

struct Source {
    tier: Tier,
    base: Base,
    rules: Vec<Rule>,
}

/// An entry to decide about.
pub struct Entry<'a> {
    /// Relative to the walked root, with `/` between names.
    pub rel: &'a [u8],
    /// Where the last name starts in `rel`.
    pub name_at: usize,
    pub is_dir: bool,
}

impl Source {
    fn verdict(&self, e: &Entry) -> Option<bool> {
        let name = &e.rel[e.name_at..];
        let hit = |r: &&Rule| {
            r.patterns.iter().any(|p| {
                if p.dir_only && !e.is_dir {
                    return false;
                }
                match &self.base {
                    _ if !p.anchored => p.matches_name(name),
                    Base::Below(len) => p.matches_path(&e.rel[*len..]),
                    Base::Above(prefix) => p.matches_path(&[prefix, &b"/"[..], e.rel].concat()),
                }
            })
        };
        self.rules.iter().rev().find(hit).map(|r| !r.negated)
    }
}

/// The best verdict so far and its tier.
type Best = Option<(Tier, bool)>;

fn improve(best: &mut Best, s: &Source, e: &Entry) {
    if best.is_none_or(|b| s.tier > b.0)
        && let Some(v) = s.verdict(e)
    {
        *best = Some((s.tier, v));
    }
}

/// Directories and files found by name in a listing.
#[derive(Default)]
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

pub struct Level {
    parent: Option<Arc<Level>>,
    /// In load order.
    sources: Vec<Source>,
    /// A repository starts here: git rules from above do not apply.
    repo: bool,
}

pub struct Root {
    sources: Vec<Source>,
    global: Option<Source>,
}

/// Paths of ignore files that could not be used, for the error report.
pub type Failures = Vec<PathBuf>;

fn load(path: &Path, tier: Tier, base: Base, failed: &mut Failures) -> Option<Source> {
    let data = match sys::read_regular(path.as_os_str().as_bytes(), MAX_FILE) {
        Ok(d) => d?,
        Err(libc::ENOENT | libc::ENOTDIR | libc::EACCES | libc::EISDIR) => return None,
        Err(_) => {
            failed.push(path.into());
            return None;
        }
    };
    if std::str::from_utf8(&data).is_err() {
        // The valid lines still count.
        failed.push(path.into());
    }
    Some(source(&data, tier, base))
}

fn source(data: &[u8], tier: Tier, base: Base) -> Source {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let rules = data.split(|b| *b == b'\n').filter_map(|line| {
        let mut l = line.strip_suffix(b"\r").unwrap_or(line);
        while let Some(rest) = l.strip_suffix(b" ") {
            if rest.iter().rev().take_while(|b| **b == b'\\').count() % 2 == 1 {
                break;
            }
            l = rest;
        }
        if l.starts_with(b"#") { None } else { parse(l) }
    });
    Source {
        tier,
        base,
        rules: rules.collect(),
    }
}

/// The exclude file of the repository whose `.git` is in `dir`, through a `gitdir:` pointer file
/// if there is one.
fn exclude_file(dir: &Path) -> Option<PathBuf> {
    let git = dir.join(".git");
    if git.is_dir() {
        return Some(git.join("info/exclude"));
    }
    let first = |text: String| {
        Some(
            text.lines()
                .next()?
                .trim_matches([' ', '\t', '\r'])
                .to_string(),
        )
    };
    let line = first(std::fs::read_to_string(&git).ok()?)?;
    let target = line.strip_prefix("gitdir:")?.trim_matches([' ', '\t']);
    if target.is_empty() {
        return None;
    }
    let gitdir = dir.join(target);
    let common = std::fs::read_to_string(gitdir.join("commondir")).ok();
    let common = common.and_then(first).filter(|c| !c.is_empty());
    let root = common.map_or_else(|| gitdir.clone(), |c| gitdir.join(c));
    Some(normalize(&root).join("info/exclude"))
}

/// Resolves `.` and `..` by text.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match (c, out.components().next_back()) {
            (Component::CurDir, _) => {}
            (Component::ParentDir, Some(Component::Normal(_))) => {
                out.pop();
            }
            (Component::ParentDir, Some(Component::RootDir)) => {}
            (c, _) => out.push(c),
        }
    }
    out
}

/// The ignore files of one directory. `below` is the length of its path below the root with the
/// slash after it.
fn local(
    dir: &Path,
    dots: &Dots,
    below: usize,
    exclude: bool,
    failed: &mut Failures,
) -> Vec<Source> {
    let mut out = Vec::new();
    if exclude && let Some(p) = exclude_file(dir) {
        out.extend(load(&p, Tier::Exclude, Base::Below(below), failed));
    }
    for (on, name, tier) in [
        (dots.gitignore, ".gitignore", Tier::Gitignore),
        (dots.ignore, ".ignore", Tier::Ignore),
        (dots.rgignore, ".rgignore", Tier::Rgignore),
    ] {
        if on {
            out.extend(load(&dir.join(name), tier, Base::Below(below), failed));
        }
    }
    out
}

impl Root {
    /// The rules that hold for the walked root: from the directories above it, up to the root of
    /// its repository for git's own files, then its own.
    pub fn new(root: &Path, dots: &Dots, global: Option<&Path>, failed: &mut Failures) -> Root {
        let abs = std::fs::canonicalize(root).unwrap_or_else(|_| normalize(root));
        // `/` itself is never looked at.
        let above: Vec<&Path> = abs
            .ancestors()
            .skip(1)
            .take_while(|p| p.parent().is_some())
            .collect();
        let repo = if dots.git {
            None
        } else {
            above
                .iter()
                .position(|p| p.join(".git").symlink_metadata().is_ok())
        };
        let mut sources = Vec::new();
        for (k, dir) in above.iter().enumerate().rev() {
            let prefix = || {
                let p = abs.strip_prefix(dir).unwrap_or(Path::new(""));
                Base::Above(p.as_os_str().as_bytes().to_vec())
            };
            if repo == Some(k)
                && let Some(p) = exclude_file(dir)
            {
                sources.extend(load(&p, Tier::Exclude, prefix(), failed));
            }
            if !dots.git && repo.is_none_or(|r| k <= r) {
                let p = dir.join(".gitignore");
                sources.extend(load(&p, Tier::Gitignore, prefix(), failed));
            }
            for (name, tier) in [(".ignore", Tier::Ignore), (".rgignore", Tier::Rgignore)] {
                sources.extend(load(&dir.join(name), tier, prefix(), failed));
            }
        }
        sources.extend(local(root, dots, 0, dots.git, failed));
        let global = global.and_then(|p| {
            let data = sys::read_regular(p.as_os_str().as_bytes(), MAX_FILE).ok()??;
            Some(source(&data, Tier::Global, Base::Below(0)))
        });
        Root { sources, global }
    }
}

/// Adds the rules of `dir`, whose path below the root is `rel`.
pub fn descend(
    parent: &Option<Arc<Level>>,
    dir: &Path,
    rel: &[u8],
    dots: &Dots,
    failed: &mut Failures,
) -> Option<Arc<Level>> {
    let sources = local(dir, dots, rel.len() + 1, dots.git, failed);
    if sources.is_empty() && !dots.git {
        return parent.clone();
    }
    Some(Arc::new(Level {
        parent: parent.clone(),
        sources,
        repo: dots.git,
    }))
}

/// `Some(true)` to ignore `e`, `Some(false)` when a `!` rule asks to keep it.
pub fn verdict(root: &Root, level: &Option<Arc<Level>>, e: &Entry) -> Option<bool> {
    let mut best = None;
    let mut git = true;
    let mut at = level.as_ref();
    while let Some(l) = at {
        for s in l.sources.iter().rev().filter(|s| git || !s.tier.is_git()) {
            improve(&mut best, s, e);
        }
        git &= !l.repo;
        at = l.parent.as_ref();
    }
    for s in root
        .sources
        .iter()
        .rev()
        .filter(|s| git || !s.tier.is_git())
    {
        improve(&mut best, s, e);
    }
    if best.is_none()
        && let Some(g) = &root.global
    {
        improve(&mut best, g, e);
    }
    best.map(|b| b.1)
}

/// `core.excludesFile` of `~/.gitconfig`, else the default place of the global gitignore.
pub fn global_file() -> Option<PathBuf> {
    let var = |n: &str| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let home = var("HOME").or_else(|| var("USERPROFILE"));
    if let Some(h) = &home
        && let Ok(cfg) = std::fs::read(h.join(".gitconfig"))
        && let Some(p) = excludes_file(&cfg, h)
    {
        return Some(p);
    }
    var("XDG_CONFIG_HOME")
        .map(|x| x.join("git/ignore"))
        .or_else(|| home.map(|h| h.join(".config/git/ignore")))
}

fn trim(b: &[u8]) -> &[u8] {
    let ws = |b: &u8| matches!(b, b' ' | b'\t' | b'\r');
    let from = b.iter().position(|b| !ws(b)).unwrap_or(b.len());
    let to = b.iter().rposition(|b| !ws(b)).map_or(from, |i| i + 1);
    &b[from..to]
}

fn excludes_file(cfg: &[u8], home: &Path) -> Option<PathBuf> {
    let (mut core, mut found) = (false, None);
    for line in cfg.split(|b| *b == b'\n') {
        let mut line = trim(line);
        if line.starts_with(b"[") {
            let Some(end) = memchr::memchr(b']', line) else {
                continue;
            };
            core = trim(&line[1..end]).eq_ignore_ascii_case(b"core");
            line = trim(&line[end + 1..]);
        }
        if !core || matches!(line.first(), None | Some(b'#' | b';')) {
            continue;
        }
        let Some(eq) = memchr::memchr(b'=', line) else {
            continue;
        };
        if trim(&line[..eq]).eq_ignore_ascii_case(b"excludesfile") {
            found = expand_home(&config_value(&line[eq + 1..]), home);
        }
    }
    found
}

/// A git config value: quotes and escapes removed, up to a comment.
fn config_value(raw: &[u8]) -> Vec<u8> {
    let (mut out, mut quoted, mut keep) = (Vec::new(), false, 0);
    let mut it = trim(raw).iter().copied().peekable();
    while let Some(b) = it.next() {
        match b {
            b'"' => {
                quoted = !quoted;
                if !quoted {
                    keep = out.len();
                }
                continue;
            }
            b'\\' if it.peek().is_some() => {
                let c = it.next().unwrap_or(b'\\');
                out.push(match c {
                    b't' if quoted => b'\t',
                    b'n' if quoted => b'\n',
                    c => c,
                });
            }
            b'#' | b';' | b'\r' if !quoted => break,
            b' ' | b'\t' if !quoted => {
                out.push(b);
                continue;
            }
            b => out.push(b),
        }
        keep = out.len();
    }
    out.truncate(keep);
    out
}

fn expand_home(v: &[u8], home: &Path) -> Option<PathBuf> {
    match v {
        [] => None,
        [b'~'] => Some(home.into()),
        [b'~', b'/', rest @ ..] => Some(home.join(OsStr::from_bytes(rest))),
        [b'~', ..] => None,
        v => Some(std::ffi::OsString::from_vec(v.to_vec()).into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_by_text() {
        for (p, want) in [
            ("./../gd", "../gd"),
            ("a/../../b/.", "../b"),
            ("/../a//b", "/a/b"),
        ] {
            assert_eq!(normalize(Path::new(p)), Path::new(want));
        }
    }

    #[test]
    fn reads_excludes_file_from_gitconfig() {
        let h = Path::new("/h");
        let get = |s: &str| excludes_file(s.as_bytes(), h);
        assert_eq!(
            get("[core]\n\texcludesFile = ~/x y # c\n"),
            Some("/h/x y".into())
        );
        assert_eq!(
            get("[Core] EXCLUDESFILE = \"/a\\\"b\"  \r\n"),
            Some("/a\"b".into())
        );
        assert_eq!(get("[user]\nexcludesfile = /a\n"), None);
        assert_eq!(get("[core]\nexcludesfile = /a\nexcludesfile =\n"), None);
    }
}
