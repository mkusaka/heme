//! The search engine: one directory scan shared by a serial depth-first walk and a pool of
//! work-sharing threads.
use crate::cli::{Options, Want};
use crate::glob;
use crate::ignore::{self, Dots, Query, RootRules, State};
use crate::out::{FLUSH_AT, Style};
use crate::paths;
use crate::pattern::Pattern;
use crate::sys::{self, Item, Kind, Listing};
use std::ffi::CStr;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

pub const MAX_DEPTH: u64 = 4096;
const MAX_WORKERS: u64 = 32;
/// Past eight workers macOS spends more on contention inside APFS than it gains.
const AUTO_WORKERS: u64 = if cfg!(target_os = "macos") {
    8
} else {
    MAX_WORKERS
};
/// Directories the first thread scans alone before it wakes the others, unless the frontier is
/// already wide. Small trees never pay for a thread.
const SOLO_DIRS: usize = 64;
const SOLO_FRONTIER: usize = 24;

/// A finished walk.
pub struct Outcome {
    pub found: bool,
    /// Standard output was closed by its reader.
    pub closed: bool,
    pub captured: Vec<u8>,
    pub diags: Vec<String>,
}

/// Everything a scan reads but never changes.
pub struct Search<'a> {
    pub opts: &'a Options,
    pub pat: &'a Pattern,
    pub style: &'a Style,
    /// Collects records for `-x` instead of printing them.
    pub capture: bool,
    pub cwd: Vec<u8>,
    pub rules: ignore::Settings,
}

struct Root {
    /// What records are printed behind.
    shown: Vec<u8>,
    /// What `-p` subjects start with.
    subject: Vec<u8>,
    rules: RootRules,
}

/// The directories open above this one, for `-L` loop detection.
struct Above {
    id: (u64, u64),
    up: Option<Arc<Above>>,
}

fn is_above(mut chain: Option<&Arc<Above>>, id: (u64, u64)) -> bool {
    while let Some(a) = chain {
        if a.id == id {
            return true;
        }
        chain = a.up.as_ref();
    }
    false
}

/// An open directory kept so its children can be opened relative to it.
struct Pinned<'a> {
    fd: OwnedFd,
    budget: &'a AtomicI64,
}

impl Drop for Pinned<'_> {
    fn drop(&mut self) {
        self.budget.fetch_add(1, Ordering::Relaxed);
    }
}

struct Job<'a> {
    root: Arc<Root>,
    /// The path as opened, and a trailing NUL.
    path: Box<[u8]>,
    /// Where the part below the root starts.
    rel: usize,
    /// Where the leaf starts.
    leaf: usize,
    depth: u64,
    parent: Option<Arc<Pinned<'a>>>,
    state: State,
    above: Option<Arc<Above>>,
}

impl Job<'_> {
    fn path(&self) -> &[u8] {
        &self.path[..self.path.len() - 1]
    }
    fn rel(&self) -> &[u8] {
        &self.path()[self.rel..]
    }
}

struct Writer {
    captured: Vec<u8>,
    closed: bool,
    error: Option<io::Error>,
}

struct Shared<'a> {
    search: &'a Search<'a>,
    stop: AtomicBool,
    found: AtomicBool,
    /// Results still allowed under `--max-results`.
    tickets: AtomicI64,
    writer: Mutex<Writer>,
    pins: AtomicI64,
}

#[derive(Default)]
struct Worker {
    out: Vec<u8>,
    diags: Vec<String>,
    list: Listing,
    joined: Vec<u8>,
    /// The printed directory, and the absolute directory `-p` matches in.
    shown: Vec<u8>,
    subject: Vec<u8>,
}

pub fn ext_matches(exts: &[Vec<u8>], leaf: &[u8]) -> bool {
    exts.is_empty()
        || leaf != b".."
            && exts.iter().any(|e| {
                leaf.len() > e.len() + 1 && {
                    let (head, tail) = leaf.split_at(leaf.len() - e.len());
                    head.ends_with(b".") && tail.eq_ignore_ascii_case(e)
                }
            })
}

/// The `-t` kinds that `st_mode` alone tells apart.
fn special(mode: u32) -> Option<Want> {
    match (mode & 0o170_000) as libc::mode_t {
        libc::S_IFSOCK => Some(Want::Socket),
        libc::S_IFIFO => Some(Want::Pipe),
        libc::S_IFBLK => Some(Want::Block),
        libc::S_IFCHR => Some(Want::Char),
        _ => None,
    }
}

/// The kind half of `-t`, resolved once.
#[derive(Clone, Copy)]
pub struct Kinds {
    any: bool,
    file: bool,
    dir: bool,
    link: bool,
    special: bool,
    empty: bool,
    exec: bool,
}

impl Kinds {
    /// `-t x` and `-t e` are conditions on the entries the other types admit; alone they admit
    /// files, and files and directories.
    pub fn new(wants: &[Want]) -> Kinds {
        let has = |w: Want| wants.contains(&w);
        let (empty, exec) = (has(Want::Empty), has(Want::Exec));
        let mut k = Kinds {
            any: wants.is_empty(),
            file: has(Want::File) || exec,
            dir: has(Want::Dir),
            link: has(Want::Link),
            special: [Want::Socket, Want::Pipe, Want::Block, Want::Char]
                .into_iter()
                .any(has),
            empty,
            exec,
        };
        if empty && !k.file && !k.dir {
            (k.file, k.dir) = (true, true);
        }
        k
    }

    pub fn admits(self, kind: Kind) -> bool {
        self.any
            || match kind {
                Kind::File => self.file,
                Kind::Dir => self.dir,
                Kind::Link => self.link,
                Kind::Other => self.special,
            }
    }
}

impl Search<'_> {
    /// Whether a filter reads metadata that a bulk listing can answer.
    fn wants_meta(&self) -> bool {
        let (k, m) = (self.opts.kinds, &self.opts.meta);
        k.empty || k.special || !m.sizes.is_empty() || m.timed()
    }

    /// The filters that need more than a name and a kind. `Err` is an entry that could not be
    /// read at all.
    pub fn probe(
        &self,
        at: i32,
        path: &CStr,
        kind: Kind,
        meta: sys::Meta,
        follow: bool,
    ) -> io::Result<bool> {
        let (k, m) = (self.opts.kinds, &self.opts.meta);
        if k.empty {
            let empty = match kind {
                Kind::File if meta.present => meta.size == 0,
                Kind::File => sys::size_of(&sys::stat_at(at, path, follow)?) == 0,
                Kind::Dir => {
                    let mut any = false;
                    let dir = sys::open_dir_at(at, path, follow)?;
                    Listing::default().read(&dir, false, |_, _| {
                        any = true;
                        false
                    })?;
                    !any
                }
                _ => false,
            };
            if !empty {
                return Ok(false);
            }
        }
        if k.exec && !sys::can_execute(at, path) {
            return Ok(false);
        }
        let sized = !m.sizes.is_empty();
        let special_kind = k.special && kind == Kind::Other && !k.any;
        if !(sized || m.timed() || m.owner.is_some() || special_kind) {
            return Ok(true);
        }
        // fd sizes regular files, but asks through a link first and then measures the link.
        let link = sized && kind == Kind::Link && !follow;
        let mode = if meta.present && m.owner.is_none() && !link {
            if sized && !m.size_ok(meta.size) || !m.time_ok(meta.mtime_ns) {
                return Ok(false);
            }
            meta.mode
        } else {
            let Ok(st) = sys::stat_at(at, path, follow) else {
                return Ok(false);
            };
            if !m.stat_ok(&st) {
                return Ok(false);
            }
            if link {
                let target = sys::stat_at(at, path, true);
                if !target.is_ok_and(|t| sys::kind_of(&t) == Kind::File) {
                    return Ok(false);
                }
            }
            sys::mode_of(&st)
        };
        Ok(!special_kind || special(mode).is_some_and(|w| self.opts.wants.contains(&w)))
    }

    /// Whether an entry's kind can be a result at all.
    pub fn kind_ok(&self, kind: Kind, follow: bool) -> bool {
        self.opts.kinds.admits(kind)
            && (self.opts.meta.sizes.is_empty()
                || kind == Kind::File
                || kind == Kind::Link && !follow)
    }

    /// Maps a match in the absolute subject onto the printed record. The two share their tail; a
    /// match that starts before it highlights nothing.
    pub fn map_span(span: (usize, usize), subject: usize, body: &[u8]) -> (usize, usize) {
        let skip = if paths::has_dot_slash(body) { 2 } else { 0 };
        match subject.checked_sub(body.len() - skip) {
            Some(before) if span.0 >= before => (
                span.0 - before + skip,
                (span.1 - before + skip).min(body.len()),
            ),
            _ => (0, 0),
        }
    }

    pub fn contains_marker(&self, at: i32, prefix: &[u8]) -> bool {
        self.opts.ignore_contain.iter().any(|n| {
            !n.is_empty()
                && sys::cstring(&[prefix, n.as_bytes()].concat())
                    .is_ok_and(|p| sys::stat_at(at, &p, false).is_ok())
        })
    }

    pub fn shown_prefix(&self, root: &[u8]) -> Vec<u8> {
        let slashed = paths::with_slash(root);
        if self.opts.absolute {
            return paths::with_slash(&paths::absolute(&self.cwd, &slashed));
        }
        let keep = self.opts.keeps_dot_slash();
        let shown = if keep {
            slashed
        } else {
            paths::strip_dot_slash(&slashed).to_vec()
        };
        let Some(base) = &self.opts.base else {
            return shown;
        };
        match shown.strip_prefix(&paths::with_slash(base)[..]) {
            Some(b"") if keep => b"./".to_vec(),
            Some(rest) => rest.to_vec(),
            None => shown,
        }
    }

    fn anchor(&self, root: &[u8]) -> Vec<u8> {
        let base = self.opts.base.as_deref().unwrap_or(&self.cwd);
        let mut p = root;
        while let Some(rest) = p.strip_prefix(b"./") {
            p = rest;
            while let [b'/', rest @ ..] = p {
                p = rest;
            }
        }
        while p.len() > 1 && p.ends_with(b"/") {
            p = &p[..p.len() - 1];
        }
        let rel = if p.first() == Some(&b'/') {
            paths::relative(base, p)
        } else {
            p.to_vec()
        };
        let outside = matches!(&rel[..], b"." | b"..") || rel.starts_with(b"../");
        if outside { vec![] } else { rel }
    }
}

impl<'a> Shared<'a> {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn flush(&self, w: &mut Worker) {
        if w.out.is_empty() {
            return;
        }
        let mut writer = self.writer.lock().unwrap();
        if self.search.capture {
            writer.captured.extend_from_slice(&w.out);
        } else if !writer.closed && writer.error.is_none() {
            match sys::write_stdout(&w.out) {
                Ok(true) => {}
                Ok(false) => writer.closed = true,
                Err(e) => writer.error = Some(e),
            }
            if writer.closed || writer.error.is_some() {
                self.stop.store(true, Ordering::Relaxed);
            }
        }
        w.out.clear();
    }

    /// Prints one result, unless `-q` or the result cap says otherwise.
    fn emit(&self, w: &mut Worker, body: &[u8], prefixed: bool, span: (usize, usize), dir: bool) {
        let opts = self.search.opts;
        if opts.quiet {
            self.found.store(true, Ordering::Relaxed);
            self.stop.store(true, Ordering::Relaxed);
            return;
        }
        if opts.max_results > 0 {
            // Runs below zero once spent, so late workers find no ticket either.
            match self.tickets.fetch_sub(1, Ordering::Relaxed) {
                1 => self.stop.store(true, Ordering::Relaxed),
                n if n < 1 => return,
                _ => {}
            }
        }
        // A bare name starting with a dash keeps `./`, so it never reads as a flag.
        let prefix: &[u8] = match (prefixed, w.shown.is_empty() && body.starts_with(b"-")) {
            (false, _) => b"",
            (true, true) => b"./",
            (true, false) => &w.shown,
        };
        self.search
            .style
            .record(&mut w.out, prefix, body, span, dir);
        if w.out.len() >= FLUSH_AT {
            self.flush(w);
        }
    }

    /// Filters, matches and prints one entry; whether it was a result.
    fn consider(
        &self,
        w: &mut Worker,
        dir: &OwnedFd,
        it: &Item,
        matched: bool,
    ) -> io::Result<bool> {
        let s = self.search;
        let follow = s.opts.follow;
        // Borrowed from the listing, which printing does not touch.
        let list = std::mem::take(&mut w.list);
        let name = list.name(it);
        let ok = (|| {
            if !matched && (!s.kind_ok(it.kind, follow) || !ext_matches(&s.opts.exts, name)) {
                return Ok(false);
            }
            let is_dir = it.kind == Kind::Dir;
            let mut span = (0, 0);
            let mut whole = None;
            if s.opts.full_path && !s.pat.is_any() {
                let dir_len = w.subject.len();
                w.subject.extend_from_slice(name);
                let hit = if s.style.color {
                    s.pat.find(&w.subject)
                } else {
                    s.pat.is_match(&w.subject).then_some((0, 0))
                };
                let len = w.subject.len();
                w.subject.truncate(dir_len);
                let Some(hit) = hit else {
                    return Ok(false);
                };
                if hit.1 > hit.0 {
                    let dash = w.shown.is_empty() && name.starts_with(b"-");
                    let dot: &[u8] = if dash { b"./" } else { b"" };
                    let body = [dot, &w.shown, name].concat();
                    span = Search::map_span(hit, len, &body);
                    whole = Some(body);
                }
            } else if s.style.color {
                match s.pat.find(name) {
                    Some(hit) => span = hit,
                    None => return Ok(false),
                }
            } else if !matched && !s.pat.is_match(name) {
                return Ok(false);
            }
            if !s.probe(dir.as_raw_fd(), list.cname(it), it.kind, it.meta, follow)? {
                return Ok(false);
            }
            match whole {
                Some(body) => self.emit(w, &body, false, span, is_dir),
                None => self.emit(w, name, true, span, is_dir),
            }
            Ok(true)
        })();
        w.list = list;
        ok
    }

    /// Scans one open directory, printing its results and appending its subdirectories.
    fn scan(
        &'a self,
        w: &mut Worker,
        mut job: Job<'a>,
        dir: OwnedFd,
        sorted: bool,
        out: &mut Vec<Job<'a>>,
    ) {
        let s = self.search;
        let o = s.opts;
        let depth = job.depth + 1;
        let below = o.max_depth.is_none_or(|m| depth < m);
        let emit = depth >= o.min_depth && o.max_depth.is_none_or(|m| depth <= m);
        let read_error = |w: &mut Worker, path: &[u8]| {
            let path = String::from_utf8_lossy(path);
            w.diags.push(format!("{path} could not be read"));
        };
        if o.follow && job.depth > 0 {
            // Checked on the descriptor actually opened, so a swapped link cannot start a loop.
            match sys::stat_fd(&dir) {
                Ok(st) if !is_above(job.above.as_ref(), sys::dev_ino(&st)) => {
                    job.above = Some(Arc::new(Above {
                        id: sys::dev_ino(&st),
                        up: job.above.take(),
                    }));
                }
                _ => return,
            }
        }
        // Files the name filters reject are never copied out of the kernel's buffer.
        let by_name = !o.full_path && !s.pat.is_any();
        let files = emit && s.kind_ok(Kind::File, o.follow);
        let mut dots = Dots::default();
        let read = w
            .list
            .read(&dir, s.wants_meta() && !o.follow, |name, kind| {
                if name[0] == b'.' && !o.no_ignore {
                    dots.note(name, kind);
                }
                kind != Kind::File
                    || files && ext_matches(&o.exts, name) && (!by_name || s.pat.is_match(name))
            });
        if read.is_err() {
            return read_error(w, job.path());
        }
        if o.follow {
            follow_links(&mut w.list, &dir);
        }
        if sorted {
            w.list.sort();
        }
        if !o.no_ignore && job.depth > 0 {
            let mut bad = vec![];
            let policy = s.rules.policy;
            job.state = ignore::enter(
                &job.state,
                &dir,
                job.path(),
                job.rel(),
                dots,
                policy,
                &mut bad,
            );
            bad.iter().for_each(|p| read_error(w, p.as_bytes()));
        } else if job.depth == 0 {
            // The root is scanned first, so nothing else holds its rules yet.
            let mut bad = vec![];
            let anchor = s.anchor(job.path());
            let root = Arc::get_mut(&mut job.root).expect("the root job is unique");
            let path = &job.path[..job.path.len() - 1];
            root.rules = ignore::load_root(path, &dir, dots, &s.rules, &anchor, &mut bad);
            job.state = root.rules.state();
            bad.iter().for_each(|p| read_error(w, p.as_bytes()));
        }
        let rel = job.rel();
        let slash: &[u8] = if rel.is_empty() { b"" } else { b"/" };
        for (buf, prefix) in [
            (&mut w.shown, &job.root.shown),
            (&mut w.subject, &job.root.subject),
        ] {
            buf.clear();
            for part in [&prefix[..], rel, slash] {
                buf.extend_from_slice(part);
            }
        }
        let any_rules = job.root.rules.any(&job.state);
        let device = |d: &libc::stat| sys::dev_ino(d).0;
        let own_device = o
            .one_file_system
            .then(|| sys::stat_fd(&dir).ok().map(|d| device(&d)))
            .flatten();
        let mut children = vec![];
        let items = std::mem::take(&mut w.list.items);
        for it in &items {
            if self.stopped() {
                break;
            }
            let name = w.list.name(it);
            let is_dir = it.kind == Kind::Dir;
            let hidden = name[0] == b'.' && !o.hidden;
            if hidden && !any_rules {
                continue;
            }
            if is_dir && !o.ignore_contain.is_empty() {
                let inside = [name, b"/"].concat();
                if s.contains_marker(dir.as_raw_fd(), &inside) {
                    continue;
                }
            }
            if any_rules || !o.excludes.is_empty() {
                let mut q = Query::new(rel, name, is_dir, &mut w.joined);
                if !o.excludes.is_empty() && glob::excluded(&o.excludes, q.path(), name, is_dir) {
                    continue;
                }
                if any_rules {
                    let v = job.root.rules.verdict(&job.state, &mut q);
                    // A `!` rule re-includes even a hidden entry.
                    if v == Some(true) || hidden && v != Some(false) {
                        continue;
                    }
                }
            }
            let child_path = || paths::with_slash(job.path());
            if o.follow && is_dir {
                let child_id = sys::stat_at(dir.as_raw_fd(), w.list.cname(it), true)
                    .ok()
                    .map(|d| sys::dev_ino(&d));
                if child_id.is_some_and(|id| is_above(job.above.as_ref(), id)) {
                    let p = [&child_path()[..], name].concat();
                    let p = String::from_utf8_lossy(&p);
                    w.diags
                        .push(format!("File system loop found: {p} points to an ancestor"));
                    continue;
                }
            }
            let mut enter = is_dir && below;
            if enter && depth >= MAX_DEPTH {
                let p = [&child_path()[..], name].concat();
                let p = String::from_utf8_lossy(&p);
                w.diags
                    .push(format!("{p}: maximum search depth ({MAX_DEPTH}) exceeded"));
                enter = false;
            }
            if emit {
                let filtered = it.kind == Kind::File && !o.follow;
                match self.consider(w, &dir, it, filtered && (by_name || s.pat.is_any())) {
                    Ok(hit) => enter &= !(hit && o.prune),
                    Err(_) if !enter => {
                        let p = [&child_path()[..], w.list.name(it)].concat();
                        read_error(w, &p);
                    }
                    Err(_) => {}
                }
            }
            if enter && let Some(own) = own_device {
                let st = sys::stat_at(dir.as_raw_fd(), w.list.cname(it), o.follow);
                enter = !st.is_ok_and(|d| device(&d) != own);
            }
            if enter {
                children.push(*it);
            }
        }
        w.list.items = items;
        if children.is_empty() || self.stopped() {
            return;
        }
        let pinned = (self.pins.fetch_sub(1, Ordering::Relaxed) > 0).then_some(());
        if pinned.is_none() {
            self.pins.fetch_add(1, Ordering::Relaxed);
        }
        let parent = pinned.map(|()| {
            Arc::new(Pinned {
                fd: dir,
                budget: &self.pins,
            })
        });
        let base = paths::with_slash(job.path());
        // A root of `/` keeps its own slash, so what follows it is the relative path either way.
        let rel = if job.depth == 0 { base.len() } else { job.rel };
        out.extend(children.iter().map(|it| {
            let name = w.list.name(it);
            let mut path = Vec::with_capacity(base.len() + name.len() + 1);
            path.extend_from_slice(&base);
            path.extend_from_slice(name);
            path.push(0);
            Job {
                root: job.root.clone(),
                path: path.into_boxed_slice(),
                rel,
                leaf: base.len(),
                depth,
                parent: parent.clone(),
                state: job.state.clone(),
                above: job.above.clone(),
            }
        }));
    }

    /// Opens a queued directory and scans it.
    fn visit(&'a self, w: &mut Worker, mut job: Job<'a>, sorted: bool, out: &mut Vec<Job<'a>>) {
        let follow = self.search.opts.follow;
        let opened = match job.parent.take() {
            Some(p) => CStr::from_bytes_with_nul(&job.path[job.leaf..])
                .map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))
                .and_then(|leaf| sys::open_dir_at(p.fd.as_raw_fd(), leaf, follow)),
            None => sys::open_dir_path(job.path(), follow),
        };
        match opened {
            Ok(dir) => self.scan(w, job, dir, sorted, out),
            Err(_) => {
                let path = String::from_utf8_lossy(job.path());
                w.diags.push(format!("{path} could not be read"));
            }
        }
    }

    fn root_job(&self, path: &[u8], serial: bool) -> Job<'a> {
        let s = self.search;
        let shown = s.shown_prefix(path);
        // The serial engine resolves `-p` subjects from the printed prefix, as Blood's does.
        let from = if serial { &shown[..] } else { path };
        let subject = if s.opts.full_path {
            paths::with_slash(&paths::absolute(&s.cwd, from))
        } else {
            vec![]
        };
        let mut raw = path.to_vec();
        raw.push(0);
        Job {
            root: Arc::new(Root {
                shown,
                subject,
                rules: RootRules::default(),
            }),
            rel: path.len(),
            leaf: 0,
            path: raw.into_boxed_slice(),
            depth: 0,
            parent: None,
            state: State::default(),
            above: None,
        }
    }

    /// Opens and scans a search root.
    fn start(
        &'a self,
        w: &mut Worker,
        path: &[u8],
        serial: bool,
        sorted: bool,
        out: &mut Vec<Job<'a>>,
    ) {
        let s = self.search;
        if s.opts.max_depth == Some(0) {
            return;
        }
        let mut job = self.root_job(path, serial);
        let dir = match sys::open_root(path) {
            Ok(d) => d,
            Err(_) => {
                let path = String::from_utf8_lossy(path);
                w.diags.push(format!("{path} could not be read"));
                return;
            }
        };
        if s.contains_marker(dir.as_raw_fd(), b"") {
            return;
        }
        if s.opts.follow {
            job.above = sys::stat_fd(&dir).ok().map(|st| {
                Arc::new(Above {
                    id: sys::dev_ino(&st),
                    up: None,
                })
            });
        }
        self.scan(w, job, dir, sorted, out);
    }

    fn depth_first(&'a self, w: &mut Worker, mut stack: Vec<Job<'a>>, sorted: bool) {
        stack.reverse();
        let mut children = vec![];
        while let Some(job) = stack.pop()
            && !self.stopped()
        {
            self.visit(w, job, sorted, &mut children);
            stack.extend(children.drain(..).rev());
        }
    }

    /// Breadth-first on this thread while the tree looks small; what is left goes to the pool.
    fn solo(&'a self, w: &mut Worker, seeds: Vec<Job<'a>>) -> Vec<Job<'a>> {
        let (mut front, mut back, mut children) = (seeds, vec![], vec![]);
        let mut scanned = 0;
        while !self.stopped() {
            let left = front.len() + back.len();
            if left == 0 || left > 1 && (scanned >= SOLO_DIRS || left >= SOLO_FRONTIER) {
                break;
            }
            if front.is_empty() {
                std::mem::swap(&mut front, &mut back);
            }
            let Some(job) = front.pop() else { break };
            self.visit(w, job, false, &mut children);
            back.extend(children.drain(..).rev());
            scanned += usize::from(left > 1);
        }
        back.extend(front);
        back
    }
}

/// Replaces symlinks by what they point at; a broken one stays a link.
fn follow_links(list: &mut Listing, dir: &OwnedFd) {
    let mut items = std::mem::take(&mut list.items);
    for it in items.iter_mut().filter(|i| i.kind == Kind::Link) {
        if let Ok(st) = sys::stat_at(dir.as_raw_fd(), list.cname(it), true) {
            it.kind = sys::kind_of(&st);
        }
    }
    list.items = items;
}

/// The queue idle workers draw from. Busy workers keep their own stack and share half of it only
/// when someone is waiting.
struct Pool<'a> {
    queue: Mutex<Vec<Job<'a>>>,
    ready: Condvar,
    idle: AtomicUsize,
    /// Jobs queued or being scanned.
    pending: AtomicUsize,
}

impl<'a> Pool<'a> {
    fn next(&self, shared: &Shared) -> Option<Job<'a>> {
        let mut queue = self.queue.lock().unwrap();
        self.idle.fetch_add(1, Ordering::Relaxed);
        let job = loop {
            if shared.stopped() || self.pending.load(Ordering::Acquire) == 0 {
                break None;
            }
            if let Some(job) = queue.pop() {
                break Some(job);
            }
            queue = self.ready.wait(queue).unwrap();
        };
        self.idle.fetch_sub(1, Ordering::Relaxed);
        job
    }

    fn wake_all(&self) {
        // Taking the lock orders this wake after any waiter's last check.
        drop(self.queue.lock().unwrap());
        self.ready.notify_all();
    }

    fn work(&self, shared: &'a Shared<'a>, w: &mut Worker) {
        let mut local: Vec<Job<'a>> = vec![];
        let mut children = vec![];
        while let Some(job) = local.pop().or_else(|| self.next(shared)) {
            if shared.stopped() {
                break;
            }
            shared.visit(w, job, false, &mut children);
            self.pending.fetch_add(children.len(), Ordering::Relaxed);
            local.append(&mut children);
            if self.pending.fetch_sub(1, Ordering::AcqRel) == 1 {
                self.wake_all();
            }
            if local.len() > 1 && self.idle.load(Ordering::Relaxed) > 0 {
                // The oldest jobs sit nearest the root and tend to hold the most work.
                let give = local.len() / 2;
                self.queue.lock().unwrap().extend(local.drain(..give));
                self.ready.notify_all();
            }
        }
        if shared.stopped() {
            self.wake_all();
        }
        shared.flush(w);
    }
}

/// How many workers `-j` allows, and how many directories may stay open for their children.
fn plan(requested: u64) -> (u64, i64) {
    let limit = sys::nofile_limit();
    let avail = if limit > 4 { limit - 4 } else { 2 };
    let cpus = || std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let workers = match requested {
        1 => 1,
        0 => cpus().min(AUTO_WORKERS),
        n => n,
    };
    let workers = workers.min(MAX_WORKERS).min((avail / 2).max(1));
    let spare = avail.saturating_sub(workers * 2 + 2).min(1024);
    (workers, spare as i64)
}

/// Runs the search over `roots`.
pub fn run(search: &Search, roots: &[Vec<u8>], threads: u64) -> io::Result<Outcome> {
    let (workers, pins) = plan(threads);
    let shared = Shared {
        search,
        stop: AtomicBool::new(false),
        found: AtomicBool::new(false),
        tickets: AtomicI64::new(i64::try_from(search.opts.max_results).unwrap_or(i64::MAX)),
        writer: Mutex::new(Writer {
            captured: vec![],
            closed: false,
            error: None,
        }),
        pins: AtomicI64::new(pins),
    };
    let follow = search.opts.follow;
    let mut w = Worker::default();
    let mut diags = vec![];
    if workers == 1 && !follow {
        for root in roots {
            if shared.stopped() {
                break;
            }
            let mut seeds = vec![];
            shared.start(&mut w, root, true, false, &mut seeds);
            shared.depth_first(&mut w, seeds, false);
        }
    } else {
        let sorted = workers == 1;
        let mut seeds = vec![];
        for root in roots {
            if !shared.stopped() {
                shared.start(&mut w, root, false, sorted, &mut seeds);
            }
        }
        if sorted {
            shared.depth_first(&mut w, seeds, true);
        } else {
            if !follow && seeds.len() < SOLO_FRONTIER {
                seeds = shared.solo(&mut w, seeds);
            }
            if !seeds.is_empty() && !shared.stopped() {
                diags.append(&mut w.diags);
                let pool = Pool {
                    pending: AtomicUsize::new(seeds.len()),
                    queue: Mutex::new(seeds),
                    ready: Condvar::new(),
                    idle: AtomicUsize::new(0),
                };
                std::thread::scope(|s| {
                    let helpers: Vec<_> = (1..workers)
                        .map(|_| {
                            s.spawn(|| {
                                let mut w = Worker::default();
                                pool.work(&shared, &mut w);
                                w.diags
                            })
                        })
                        .collect();
                    pool.work(&shared, &mut w);
                    diags.append(&mut w.diags);
                    for h in helpers {
                        diags.append(&mut h.join().expect("a worker panicked"));
                    }
                });
            }
        }
    }
    shared.flush(&mut w);
    diags.append(&mut w.diags);
    let found = shared.found.load(Ordering::Relaxed);
    let writer = shared.writer.into_inner().unwrap();
    match writer.error {
        Some(e) => Err(e),
        None => Ok(Outcome {
            found,
            closed: writer.closed,
            captured: writer.captured,
            diags,
        }),
    }
}
