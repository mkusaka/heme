//! Ignore rules: parsing, the precedence tiers fd uses, and the files each directory contributes.
//!
//! Rules live in immutable [`RuleSet`]s. A walk shares one [`RootRules`] and chains one [`Level`]
//! per directory that brings its own rules, so queued directories share their ancestors' rules
//! instead of copying them.
use crate::glob;
use crate::sys::{self, Kind};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::sync::Arc;

const MAX_FILE: u64 = 4 * 1024 * 1024;
const MAX_FILE_VARIANTS: usize = 65_536;

/// Precedence: a higher tier wins whatever directory it comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Global,
    Exclude,
    Gitignore,
    Ignore,
    FdIgnore,
}

impl Tier {
    fn is_git(self) -> bool {
        matches!(self, Tier::Exclude | Tier::Gitignore)
    }
}

/// When git's own ignore files apply.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GitPolicy {
    Never,
    InRepository,
    Always,
}

struct Rule {
    pattern: Vec<u8>,
    base: Arc<[u8]>,
    tier: Tier,
    negated: bool,
    dir_only: bool,
    anchored: bool,
    /// The base directory lies above the walked root, so it is joined in front of the path.
    above: bool,
}

/// FxHash: the keys are short names from the rule files themselves.
#[derive(Default)]
pub struct NameHasher(u64);

impl Hasher for NameHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut w = [0; 8];
            w[..c.len()].copy_from_slice(c);
            self.0 =
                (self.0.rotate_left(5) ^ u64::from_le_bytes(w)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
}

type Index = HashMap<Vec<u8>, Vec<u32>, BuildHasherDefault<NameHasher>>;

/// Rules in load order, with the common literal-name and literal-extension shapes indexed.
#[derive(Default)]
pub struct RuleSet {
    rules: Vec<Rule>,
    names: Index,
    exts: Index,
    rest: Vec<u32>,
}

/// The entry a verdict is asked for.
pub struct Query<'a> {
    pub parent: &'a [u8],
    pub name: &'a [u8],
    pub dir: bool,
    /// The joined path, built once and only if an anchored rule needs it.
    pub joined: &'a mut Vec<u8>,
    pub ready: bool,
}

impl<'a> Query<'a> {
    pub fn new(parent: &'a [u8], name: &'a [u8], dir: bool, joined: &'a mut Vec<u8>) -> Self {
        Query {
            parent,
            name,
            dir,
            joined,
            ready: false,
        }
    }

    pub fn path(&mut self) -> &[u8] {
        if self.parent.is_empty() {
            return self.name;
        }
        if !self.ready {
            self.joined.clear();
            self.joined.extend_from_slice(self.parent);
            self.joined.push(b'/');
            self.joined.extend_from_slice(self.name);
            self.ready = true;
        }
        self.joined
    }
}

impl Rule {
    fn matches(&self, q: &mut Query) -> bool {
        if self.dir_only && !q.dir {
            return false;
        }
        if !self.anchored {
            return glob::leaf(&self.pattern, q.name, false);
        }
        let base = &self.base;
        let rel = q.path();
        if self.above {
            return glob::path(&self.pattern, &[base, &b"/"[..], rel].concat(), false);
        }
        let skip = if base.is_empty() { 0 } else { base.len() + 1 };
        rel.get(skip..)
            .is_some_and(|r| glob::path(&self.pattern, r, false))
    }
}

fn is_literal(p: &[u8]) -> bool {
    !p.iter().any(|b| b"*?[\\".contains(b))
}

impl RuleSet {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Parses one ignore file; `false` when it holds bytes that are not UTF-8.
    pub fn add(&mut self, base: &Arc<[u8]>, above: bool, data: &[u8], tier: Tier) -> bool {
        let text = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
        let mut left = (MAX_FILE_VARIANTS, MAX_FILE as usize);
        for line in text.split(|b| *b == b'\n') {
            self.add_line(base, above, line, tier, &mut left);
        }
        std::str::from_utf8(data).is_ok()
    }

    fn add_line(
        &mut self,
        base: &Arc<[u8]>,
        above: bool,
        line: &[u8],
        tier: Tier,
        left: &mut (usize, usize),
    ) {
        let mut line = line.strip_suffix(b"\r").unwrap_or(line);
        while let [head @ .., b' '] = line
            && !glob::dangling_escape(head)
        {
            line = head;
        }
        if line.is_empty() || line[0] == b'#' {
            return;
        }
        let negated = line[0] == b'!';
        if negated {
            line = &line[1..];
        }
        let mut dir_only = false;
        if let [head @ .., b'/'] = line {
            (line, dir_only) = (head, true);
        }
        let lead = line.first() == Some(&b'/');
        let body = if lead { &line[1..] } else { line };
        if body.is_empty() || glob::dangling_escape(body) {
            return;
        }
        let mut variants = vec![body.to_vec()];
        if body.contains(&b'{') && std::str::from_utf8(body).is_ok() {
            let more = glob::expand(body);
            let bytes: usize = more.iter().map(Vec::len).sum();
            if more.len() == 1 || more.len() <= left.0 && bytes <= left.1 {
                if more.len() > 1 {
                    *left = (left.0 - more.len(), left.1 - bytes);
                }
                variants = more;
            }
        }
        let braces = body.contains(&b'{');
        for v in variants {
            let parts = if braces {
                glob::normalize(&v, dir_only)
            } else {
                let anchored = v.contains(&b'/');
                Some((v, dir_only, anchored))
            };
            let Some((pattern, dir_only, anchored)) = parts else {
                continue;
            };
            self.push(Rule {
                pattern,
                base: base.clone(),
                tier,
                negated,
                dir_only,
                anchored: anchored || lead,
                above,
            });
        }
    }

    fn push(&mut self, mut rule: Rule) {
        let id = self.rules.len() as u32;
        // `**/name` says the same as `name`.
        while rule.anchored
            && let Some(tail) = rule.pattern.strip_prefix(b"**/")
            && (tail.starts_with(b"**/") || !tail.is_empty() && !tail.contains(&b'/'))
        {
            rule.anchored = tail.contains(&b'/');
            rule.pattern = tail.to_vec();
        }
        let p = &rule.pattern;
        let leaf = &p[memchr::memrchr(b'/', p).map_or(0, |i| i + 1)..];
        if is_literal(p) && !leaf.is_empty() {
            self.names.entry(leaf.to_vec()).or_default().push(id);
        } else if let Some(ext) = p.strip_prefix(b"*.")
            && !rule.anchored
            && is_literal(ext)
            && !ext.is_empty()
            && !ext.contains(&b'.')
        {
            self.exts.entry(ext.to_vec()).or_default().push(id);
        } else {
            self.rest.push(id);
        }
        self.rules.push(rule);
    }

    /// The deciding rule's tier and whether it ignores the entry. Within a tier the last rule
    /// wins. `skip_git` masks the git tiers.
    fn verdict(&self, q: &mut Query, skip_git: bool) -> Option<(Tier, bool)> {
        if self.rules.is_empty() {
            return None;
        }
        let name = q.name;
        let mut best: Option<(Tier, u32)> = None;
        let mut scan = |ids: &[u32]| {
            for &id in ids.iter().rev() {
                let r = &self.rules[id as usize];
                if best.is_some_and(|b| b >= (r.tier, id)) || skip_git && r.tier.is_git() {
                    continue;
                }
                if r.matches(q) {
                    best = Some((r.tier, id));
                }
            }
        };
        if !self.names.is_empty()
            && let Some(ids) = self.names.get(name)
        {
            scan(ids);
        }
        if !self.exts.is_empty()
            && let Some(dot) = memchr::memrchr(b'.', name)
            && let Some(ids) = self.exts.get(&name[dot + 1..])
        {
            scan(ids);
        }
        scan(&self.rest);
        best.map(|(t, id)| (t, !self.rules[id as usize].negated))
    }
}

/// The rules one directory adds for its own subtree.
pub struct Level {
    own: RuleSet,
    /// The directory is a nested repository, which hides the git rules of everything above it.
    repo_root: bool,
    up: Option<Arc<Level>>,
}

/// The ignore state a directory hands to its children.
#[derive(Clone, Default)]
pub struct State {
    in_repo: bool,
    hide_root_git: bool,
    top: Option<Arc<Level>>,
}

/// The rules every directory below one root shares.
#[derive(Default)]
pub struct RootRules {
    root: RuleSet,
    custom: RuleSet,
    global: RuleSet,
    pub in_repo: bool,
}

impl RootRules {
    pub fn state(&self) -> State {
        State {
            in_repo: self.in_repo,
            ..State::default()
        }
    }

    pub fn any(&self, st: &State) -> bool {
        st.top.is_some()
            || !(self.root.is_empty() && self.custom.is_empty() && self.global.is_empty())
    }

    /// `Some(true)` ignores the entry, `Some(false)` re-includes it, `None` says nothing.
    pub fn verdict(&self, st: &State, q: &mut Query) -> Option<bool> {
        let mut best: Option<(Tier, bool)> = None;
        let mut hide_git = false;
        let mut level = st.top.as_deref();
        while let Some(l) = level {
            if let Some(v) = l.own.verdict(q, hide_git)
                && best.is_none_or(|b| v.0 > b.0)
            {
                best = Some(v);
            }
            hide_git |= l.repo_root;
            level = l.up.as_deref();
        }
        if let Some(v) = self.root.verdict(q, st.hide_root_git || !st.in_repo)
            && best.is_none_or(|b| v.0 > b.0)
        {
            best = Some(v);
        }
        best.or_else(|| self.custom.verdict(q, false))
            .or_else(|| {
                if st.in_repo {
                    self.global.verdict(q, false)
                } else {
                    None
                }
            })
            .map(|v| v.1)
    }
}

/// The ignore files a listing saw in its directory.
#[derive(Clone, Copy, Default)]
pub struct Dots {
    git: Option<Kind>,
    gitignore: bool,
    ignore: bool,
    fdignore: bool,
}

impl Dots {
    pub fn note(&mut self, name: &[u8], kind: Kind) {
        match name {
            b".git" if kind != Kind::Other => self.git = Some(kind),
            b".gitignore" => self.gitignore = true,
            b".ignore" => self.ignore = true,
            b".fdignore" => self.fdignore = true,
            _ => {}
        }
    }

    fn any(self) -> bool {
        self.git.is_some() || self.gitignore || self.ignore || self.fdignore
    }
}

/// What reading an optional ignore file gave: absent, unusable and special files are skipped.
enum Loaded {
    Data(Vec<u8>),
    Skip,
    Failed,
}

fn read_fd(fd: OwnedFd) -> io::Result<Option<Vec<u8>>> {
    let st = sys::stat_fd(&fd)?;
    match sys::kind_of(&st) {
        Kind::Dir => return Err(io::Error::from_raw_os_error(libc::EISDIR)),
        Kind::File if sys::size_of(&st) <= MAX_FILE => {}
        _ => return Ok(None),
    }
    let mut data = Vec::with_capacity(sys::size_of(&st) as usize + 1);
    io::Read::read_to_end(
        &mut io::Read::take(std::fs::File::from(fd), MAX_FILE + 1),
        &mut data,
    )?;
    Ok((data.len() as u64 <= MAX_FILE).then_some(data))
}

/// Reads a rule file without blocking on a FIFO or an endless device; `None` for those.
pub fn read_file(at: RawFd, path: &[u8]) -> io::Result<Option<Vec<u8>>> {
    if path.is_empty() {
        return Err(io::Error::from_raw_os_error(libc::ENOENT));
    }
    read_fd(sys::open_at(
        at,
        &sys::cstring(path)?,
        libc::O_RDONLY | libc::O_NONBLOCK,
    )?)
}

fn load(at: RawFd, path: &[u8]) -> Loaded {
    match read_file(at, path) {
        Ok(Some(d)) => Loaded::Data(d),
        Ok(None) => Loaded::Skip,
        Err(e) => match e.raw_os_error() {
            Some(libc::ENOENT | libc::ENOTDIR | libc::EACCES) => Loaded::Skip,
            _ => Loaded::Failed,
        },
    }
}

fn load_text(path: &[u8]) -> Option<String> {
    match load(libc::AT_FDCWD, path) {
        Loaded::Data(d) => String::from_utf8(d).ok(),
        _ => None,
    }
}

pub fn join(dir: &[u8], name: &[u8]) -> Vec<u8> {
    if name.first() == Some(&b'/') || dir.is_empty() {
        return name.to_vec();
    }
    let sep: &[u8] = if dir.ends_with(b"/") { b"" } else { b"/" };
    [dir, sep, name].concat()
}

/// Folds `.`, `..` and repeated separators without touching the filesystem.
pub fn normalize_path(p: &[u8]) -> Vec<u8> {
    let abs = p.first() == Some(&b'/');
    let mut segs: Vec<&[u8]> = vec![];
    for s in p.split(|b| *b == b'/') {
        match s {
            b"" | b"." => {}
            b".." if segs.last().is_some_and(|l| *l != b"..") => {
                segs.pop();
            }
            b".." if abs => {}
            _ => segs.push(s),
        }
    }
    let body = segs.join(&b'/');
    match (abs, body.is_empty()) {
        (true, _) => [b"/", &body[..]].concat(),
        (false, true) => b".".to_vec(),
        _ => body,
    }
}

/// Where a `.git` pointer file's repository keeps its `info/exclude`.
fn exclude_of_pointer(repo: &[u8], pointer: &str) -> Option<Vec<u8>> {
    let first = |t: &str| {
        let line = t.split('\n').next().unwrap_or("");
        line.trim_matches([' ', '\t', '\r']).to_string()
    };
    let target = first(pointer);
    let target = target.strip_prefix("gitdir:")?.trim_matches([' ', '\t']);
    if target.is_empty() {
        return None;
    }
    let gitdir = normalize_path(&join(repo, target.as_bytes()));
    let common = load_text(&join(&gitdir, b"commondir")).map(|t| first(&t));
    let base = match common {
        Some(c) if !c.is_empty() => normalize_path(&join(&gitdir, c.as_bytes())),
        _ => gitdir,
    };
    Some(join(&base, b"info/exclude"))
}

fn exclude_path(dir: &[u8], kind: Kind) -> Option<Vec<u8>> {
    let git = join(dir, b".git");
    let kind = match kind {
        Kind::Link => sys::kind_of(&sys::stat_path(&git, true).ok()?),
        k => k,
    };
    match kind {
        Kind::Dir => Some(join(&git, b"info/exclude")),
        Kind::File => exclude_of_pointer(dir, &load_text(&git)?),
        _ => None,
    }
}

/// What the ignore loader needs to know from the command line.
pub struct Settings {
    pub no_ignore: bool,
    pub policy: GitPolicy,
    pub parents: bool,
    /// `--ignore-file` contents, in command-line order.
    pub custom: Vec<Vec<u8>>,
    pub global: Option<Vec<u8>>,
}

struct Loader<'a> {
    set: RuleSet,
    errors: &'a mut Vec<String>,
}

impl Loader<'_> {
    fn file(
        &mut self,
        at: RawFd,
        open: &[u8],
        shown: &[u8],
        base: &Arc<[u8]>,
        above: bool,
        tier: Tier,
    ) {
        let ok = match load(at, open) {
            Loaded::Skip => true,
            Loaded::Failed => false,
            Loaded::Data(d) => self.set.add(base, above, &d, tier),
        };
        if !ok {
            self.errors
                .push(String::from_utf8_lossy(shown).into_owned());
        }
    }

    /// The directory's own `.gitignore`, `.ignore` and `.fdignore`.
    fn own(&mut self, dir: &OwnedFd, shown: &[u8], base: &Arc<[u8]>, dots: Dots, git: bool) {
        for (on, name, tier) in [
            (dots.gitignore && git, &b".gitignore"[..], Tier::Gitignore),
            (dots.ignore, b".ignore", Tier::Ignore),
            (dots.fdignore, b".fdignore", Tier::FdIgnore),
        ] {
            if on {
                let at = dir.as_raw_fd();
                self.file(at, name, &join(shown, name), base, false, tier);
            }
        }
    }
}

/// Loads everything that applies from `root` down: its own files and those of its ancestors.
/// `anchor` is the root's path below the directory `--ignore-file` rules are anchored at.
pub fn load_root(
    root: &[u8],
    dir: &OwnedFd,
    dots: Dots,
    set: &Settings,
    anchor: &[u8],
    errors: &mut Vec<String>,
) -> RootRules {
    let mut out = RootRules::default();
    if !set.no_ignore {
        load_defaults(root, dir, dots, set, &mut out, errors);
    }
    let above = !anchor.is_empty();
    for data in &set.custom {
        out.custom
            .add(&Arc::from(anchor), above, data, Tier::Gitignore);
    }
    out
}

fn load_defaults(
    root: &[u8],
    dir: &OwnedFd,
    dots: Dots,
    set: &Settings,
    out: &mut RootRules,
    errors: &mut Vec<String>,
) {
    let canon = crate::paths::resolve(root).unwrap_or_else(|_| normalize_path(root));
    // Every directory above the root, nearest first, with the path from it down to the root.
    let mut ancestors: Vec<(&[u8], &[u8])> = vec![];
    let mut end = canon.len();
    while let Some(slash) = memchr::memrchr(b'/', &canon[..end])
        && slash > 0
    {
        ancestors.push((&canon[..slash], &canon[slash + 1..]));
        end = slash;
    }
    let use_git = set.policy != GitPolicy::Never;
    let mut found = None;
    if dots.git.is_none() && use_git {
        found = ancestors.iter().enumerate().find_map(|(i, (d, _))| {
            let st = sys::stat_path(&join(d, b".git"), false).ok()?;
            Some((i, sys::kind_of(&st)))
        });
    }
    out.in_repo =
        set.policy == GitPolicy::Always || use_git && (dots.git.or(found.map(|f| f.1))).is_some();
    let all_git = set.policy == GitPolicy::Always && dots.git.is_none() && found.is_none();
    if use_git
        && let Some(path) = &set.global
        && let Ok(Some(data)) = read_file(libc::AT_FDCWD, path)
    {
        let base = Arc::from(&b""[..]);
        out.global.add(&base, false, &data, Tier::Global);
    }
    let mut l = Loader {
        set: RuleSet::default(),
        errors,
    };
    let cwd = libc::AT_FDCWD;
    if set.parents {
        for (i, (d, prefix)) in ancestors.iter().enumerate().rev() {
            let base: Arc<[u8]> = Arc::from(*prefix);
            if let Some((at, kind)) = found
                && at == i
                && let Some(p) = exclude_path(d, kind)
            {
                l.file(cwd, &p, &p, &base, true, Tier::Exclude);
            }
            if all_git || found.is_some_and(|f| i <= f.0) {
                let p = join(d, b".gitignore");
                l.file(cwd, &p, &p, &base, true, Tier::Gitignore);
            }
            for (name, tier) in [
                (&b".ignore"[..], Tier::Ignore),
                (b".fdignore", Tier::FdIgnore),
            ] {
                let p = join(d, name);
                l.file(cwd, &p, &p, &base, true, tier);
            }
        }
    }
    let base: Arc<[u8]> = Arc::from(&b""[..]);
    if use_git
        && let Some(kind) = dots.git
        && let Some(p) = exclude_path(root, kind)
    {
        l.file(cwd, &p, &p, &base, false, Tier::Exclude);
    }
    l.own(dir, root, &base, dots, out.in_repo && use_git);
    out.root = l.set;
}

/// The state for the children of `dir`, whose path below the root is `rel`.
pub fn enter(
    st: &State,
    dir: &OwnedFd,
    shown: &[u8],
    rel: &[u8],
    dots: Dots,
    policy: GitPolicy,
    errors: &mut Vec<String>,
) -> State {
    if !dots.any() {
        return st.clone();
    }
    let mut next = st.clone();
    let nested = dots.git.is_some() && policy != GitPolicy::Never;
    if nested {
        next.in_repo = true;
        next.hide_root_git = true;
    }
    let base: Arc<[u8]> = Arc::from(rel);
    let mut l = Loader {
        set: RuleSet::default(),
        errors,
    };
    if nested
        && let Some(kind) = dots.git
        && let Some(p) = exclude_path(shown, kind)
    {
        // Reached through the open directory when possible, so depth never costs path length.
        if kind == Kind::Dir {
            let name = b".git/info/exclude";
            let at = dir.as_raw_fd();
            l.file(at, name, &join(shown, name), &base, false, Tier::Exclude);
        } else {
            l.file(libc::AT_FDCWD, &p, &p, &base, false, Tier::Exclude);
        }
    }
    let git = match policy {
        GitPolicy::Never => false,
        GitPolicy::Always => true,
        GitPolicy::InRepository => next.in_repo,
    };
    l.own(dir, shown, &base, dots, git);
    if !l.set.is_empty() || nested && st.top.is_some() {
        next.top = Some(Arc::new(Level {
            own: l.set,
            repo_root: nested,
            up: st.top.clone(),
        }));
    }
    next
}

/// The global gitignore: `core.excludesFile` from `~/.gitconfig`, else the XDG default.
pub fn global_path() -> Option<Vec<u8>> {
    let var = |k: &str| {
        std::env::var(k)
            .ok()
            .filter(|v| !v.is_empty())
            .map(String::into_bytes)
    };
    let home = var("HOME").or_else(|| var("USERPROFILE"));
    if let Some(home) = &home
        && let Ok(Some(cfg)) = read_file(libc::AT_FDCWD, &join(home, b".gitconfig"))
        && let Some(p) = config_excludes(&cfg, home)
    {
        return Some(p);
    }
    if let Some(xdg) = var("XDG_CONFIG_HOME") {
        return Some(join(&xdg, b"git/ignore"));
    }
    home.map(|h| join(&h, b".config/git/ignore"))
}

fn trim(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' ' | b'\t' | b'\r'] = s {
        s = rest;
    }
    s
}

fn config_excludes(cfg: &[u8], home: &[u8]) -> Option<Vec<u8>> {
    let mut core = false;
    let mut found = None;
    for raw in cfg.split(|b| *b == b'\n') {
        if std::str::from_utf8(raw).is_err() {
            continue;
        }
        let mut line = trim(raw);
        if let Some(b'[') = line.first() {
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

fn config_value(raw: &[u8]) -> Vec<u8> {
    let raw = &raw[raw.len() - trim_start(raw).len()..];
    let (mut out, mut keep, mut quoted, mut i) = (vec![], 0, false, 0);
    while i < raw.len() {
        let b = raw[i];
        i += 1;
        match b {
            b'"' => {
                quoted = !quoted;
                if !quoted {
                    keep = out.len();
                }
            }
            b'\\' if i < raw.len() => {
                out.push(match raw[i] {
                    b't' if quoted => b'\t',
                    b'n' if quoted => b'\n',
                    c => c,
                });
                keep = out.len();
                i += 1;
            }
            b'#' | b';' | b'\r' if !quoted => break,
            _ => {
                out.push(b);
                if quoted || !matches!(b, b' ' | b'\t') {
                    keep = out.len();
                }
            }
        }
    }
    out.truncate(keep);
    out
}

fn trim_start(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = s {
        s = rest;
    }
    s
}

fn expand_home(p: &[u8], home: &[u8]) -> Option<Vec<u8>> {
    match p {
        [] => None,
        b"~" | b"~/" => Some(home.to_vec()),
        [b'~', b'/', rest @ ..] => Some(join(home, rest)),
        [b'~', ..] => None,
        _ => Some(p.to_vec()),
    }
}
