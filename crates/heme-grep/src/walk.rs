//! Directory traversal and the parallel search of the files it finds.
//!
//! Unsorted searches share one queue of directories; each worker lists a directory, queues its
//! children and searches its files. Sorted searches walk on one thread in order, search on all
//! threads, and print in walk order.
use crate::cache::{Cache, Verdict};
use crate::cli::{Mode, SortKey};
use crate::ignore::{self, Dots, State};
use crate::os;
use crate::output::{Hit, Printer, Totals};
use crate::search::{self, Carry, Env, Origin, Shape};
use crate::sink::{Fail, Flush, Res, Sink};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// A directory's identity and those above it, for `-L` loop detection.
struct Chain {
    id: (u64, u64),
    parent: Option<Arc<Chain>>,
}

impl Chain {
    fn contains(&self, id: (u64, u64)) -> bool {
        let mut c = Some(self);
        while let Some(x) = c {
            if x.id == id {
                return true;
            }
            c = x.parent.as_deref();
        }
        false
    }
}

struct Root {
    /// The root as given, for opening.
    path: Vec<u8>,
    /// What printed paths start with.
    shown: Vec<u8>,
    /// The root relative to the working directory, which `-g` patterns see.
    prefix: Vec<u8>,
    rules: ignore::Root,
}

struct Dir {
    root: Arc<Root>,
    /// Path below the root, without a trailing slash.
    rel: Vec<u8>,
    state: State,
    depth: u64,
    chain: Option<Arc<Chain>>,
}

/// A file ready to be searched: its displayed path, which also opens it.
pub struct Found {
    pub path: Vec<u8>,
    pub origin: Origin,
}

enum Item {
    Dir(Dir),
    File(Vec<u8>),
}

fn join(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(a.len() + b.len() + 1);
    v.extend_from_slice(a);
    if !a.is_empty() && !b.is_empty() && a.last() != Some(&b'/') {
        v.push(b'/');
    }
    v.extend_from_slice(b);
    v
}

/// The root's path relative to the working directory: empty for `.` or the directory itself.
fn relative_prefix(root: &[u8]) -> Vec<u8> {
    let trim = |mut p: &[u8]| {
        while p.len() > 1 && p.ends_with(b"/") {
            p = &p[..p.len() - 1];
        }
        p.to_vec()
    };
    if root.starts_with(b"/") {
        let r = trim(root);
        let cwd = std::env::current_dir().map_or(vec![], |c| c.into_os_string().into_vec());
        let cwd = trim(&cwd);
        if r == cwd {
            return vec![];
        }
        let base = if cwd == b"/" { &[][..] } else { &cwd[..] };
        return match r.strip_prefix(base) {
            Some(rest) if !cwd.is_empty() && rest.starts_with(b"/") => {
                let n = rest.iter().take_while(|b| **b == b'/').count();
                rest[n..].to_vec()
            }
            _ => r,
        };
    }
    let mut p = root;
    while let Some(r) = p.strip_prefix(b"./") {
        p = &r[r.iter().take_while(|b| **b == b'/').count()..];
    }
    while let Some(r) = p.strip_suffix(b"/") {
        p = r;
    }
    if p == b"." { vec![] } else { p.to_vec() }
}

struct Entry {
    name: Vec<u8>,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Dir,
    File,
    Broken,
    Other,
}

pub struct Walker<'a> {
    env: Env<'a>,
    failed: AtomicBool,
    sorted: bool,
    has_include: bool,
}

impl<'a> Walker<'a> {
    pub fn new(env: Env<'a>, sorted: bool) -> Walker<'a> {
        Walker {
            env,
            failed: AtomicBool::new(false),
            sorted,
            has_include: env.o.globs.iter().any(|g| !g.negated),
        }
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    fn fail(&self, text: &str) {
        self.failed.store(true, Ordering::Relaxed);
        self.env.o.message(text);
    }

    fn list(&self, dir: &Path) -> io::Result<(Vec<Entry>, Dots)> {
        let follow = self.env.o.follow;
        let mut out = vec![];
        let mut dots = Dots::default();
        for e in std::fs::read_dir(dir)? {
            let e = e?;
            let t = e.file_type()?;
            let name = e.file_name().into_vec();
            if name[0] == b'.' {
                dots.note(&name);
            }
            let kind = if t.is_dir() {
                Kind::Dir
            } else if t.is_file() {
                Kind::File
            } else if t.is_symlink() && follow {
                match std::fs::metadata(e.path()) {
                    Ok(m) if m.is_dir() => Kind::Dir,
                    Ok(m) if m.is_file() => Kind::File,
                    Ok(_) => Kind::Other,
                    Err(_) => Kind::Broken,
                }
            } else {
                Kind::Other
            };
            if kind != Kind::Other {
                out.push(Entry { name, kind });
            }
        }
        if self.sorted {
            out.sort_unstable_by(|a, b| a.name.cmp(&b.name));
            if self.env.o.sort_reverse {
                out.reverse();
            }
        }
        Ok((out, dots))
    }

    /// Prepares the walk of one root directory.
    fn root(&self, path: &[u8]) -> Dir {
        let o = self.env.o;
        let strip = o.implicit_root && path == b".";
        let prefix = relative_prefix(path);
        let mut shown = if strip { vec![] } else { path.to_vec() };
        if !shown.is_empty() && !shown.ends_with(b"/") {
            shown.push(b'/');
        }
        let chain = o.follow.then(|| ancestors(os::path(path))).flatten();
        Dir {
            root: Arc::new(Root {
                path: path.to_vec(),
                shown,
                rules: ignore::load_root(o, &prefix),
                prefix,
            }),
            rel: vec![],
            state: State::empty(),
            depth: 0,
            chain,
        }
    }

    /// Whether filters keep an entry.
    fn keep(&self, d: &Dir, state: &State, globs_at: &[u8], e: &Entry) -> bool {
        let o = self.env.o;
        let is_dir = e.kind == Kind::Dir;
        let typed = !is_dir && !self.has_include && o.types.is_active();
        if typed && !o.types.allows(&e.name) {
            return false;
        }
        let hidden = e.name[0] == b'.' && !o.hidden;
        let mut whitelisted = false;
        if !o.globs.is_empty() {
            let path = join(globs_at, &e.name);
            let leaf = path.len() - e.name.len();
            // The last matching glob decides. Directories only fall to exclusions, because files
            // below them may still be included.
            let hit = o
                .globs
                .iter()
                .rev()
                .find(|g| g.matches(&path, leaf, is_dir));
            match hit {
                Some(g) if g.negated => return false,
                Some(_) => whitelisted = true,
                None if !is_dir && self.has_include => return false,
                None => {}
            }
        }
        let rules = !o.no_ignore || d.root.rules.has_custom();
        let mut verdict = None;
        if !whitelisted && rules && state.has_rules(&d.root.rules) {
            let path = join(&d.rel, &e.name);
            let leaf = path.len() - e.name.len();
            verdict = state.verdict(&d.root.rules, &path, leaf, is_dir);
        }
        if hidden && !whitelisted && verdict != Some(false) && !(typed && o.types.has_include) {
            return false;
        }
        verdict != Some(true)
    }

    /// Lists `d` and calls `f` for everything the filters keep, in listing order.
    fn visit(&self, d: &Dir, f: &mut dyn FnMut(Item) -> Res<bool>) -> Res<bool> {
        let o = self.env.o;
        let open = join(&d.root.path, &d.rel);
        let dir = os::path(&open);
        let (entries, dots) = match self.list(dir) {
            Ok(r) => r,
            Err(e) => {
                self.fail(&os::path_error(&open, &e));
                return Ok(true);
            }
        };
        let (state, bad) = if d.depth == 0 {
            State::root(o, dir, dots)
        } else {
            d.state.enter(o, dir, &d.rel, dots)
        };
        if bad {
            self.failed.store(true, Ordering::Relaxed);
        }
        let globs_at = if o.globs.is_empty() {
            vec![]
        } else {
            join(&d.root.prefix, &d.rel)
        };
        let mut shown = d.root.shown.clone();
        if !d.rel.is_empty() {
            shown.extend_from_slice(&d.rel);
            shown.push(b'/');
        }
        let dev = o
            .one_file_system
            .then(|| std::fs::metadata(dir).ok().map(|m| m.dev()))
            .flatten();
        for e in entries {
            if !self.keep(d, &state, &globs_at, &e) {
                continue;
            }
            let stat = || {
                let p = dir.join(OsStr::from_bytes(&e.name));
                if o.follow {
                    std::fs::metadata(p)
                } else {
                    std::fs::symlink_metadata(p)
                }
            };
            let path = [&shown[..], &e.name].concat();
            let go = match e.kind {
                Kind::Other => true,
                Kind::Broken => {
                    let err = stat().err().unwrap_or(io::ErrorKind::NotFound.into());
                    self.fail(&os::path_error(&path, &err));
                    true
                }
                Kind::File => {
                    let too_big = o
                        .max_filesize
                        .is_some_and(|n| stat().is_ok_and(|m| m.len() > n));
                    too_big || f(Item::File(path))?
                }
                Kind::Dir => {
                    if o.max_depth.is_some_and(|n| d.depth + 1 >= n)
                        || (dev.is_some() && stat().is_ok_and(|m| Some(m.dev()) != dev))
                    {
                        continue;
                    }
                    let rel = join(&d.rel, &e.name);
                    let mut chain = None;
                    if let Some(parent) = &d.chain
                        && let Ok(m) = stat()
                    {
                        let id = (m.dev(), m.ino());
                        if parent.contains(id) {
                            let p = join(&d.root.path, &rel);
                            self.fail(&format!(
                                "File system loop found: {} points to an ancestor",
                                String::from_utf8_lossy(&p)
                            ));
                            continue;
                        }
                        chain = Some(Arc::new(Chain {
                            id,
                            parent: Some(parent.clone()),
                        }));
                    }
                    f(Item::Dir(Dir {
                        root: d.root.clone(),
                        rel,
                        state: state.clone(),
                        depth: d.depth + 1,
                        chain,
                    }))?
                }
            };
            if !go {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Walks depth first on this thread, handing over files in listing order.
    fn serial(&self, root: Dir, f: &mut dyn FnMut(Vec<u8>) -> Res<bool>) -> Res<bool> {
        // An explicit stack of pending listings, so a deep tree cannot overflow the call stack.
        let mut stack: Vec<std::vec::IntoIter<Item>> = vec![vec![Item::Dir(root)].into_iter()];
        while let Some(top) = stack.last_mut() {
            match top.next() {
                None => {
                    stack.pop();
                }
                Some(Item::File(p)) => {
                    if !f(p)? {
                        return Ok(false);
                    }
                }
                Some(Item::Dir(d)) => {
                    let mut items = vec![];
                    self.visit(&d, &mut |i| {
                        items.push(i);
                        Ok(true)
                    })?;
                    stack.push(items.into_iter());
                }
            }
        }
        Ok(true)
    }

    fn descends(&self) -> bool {
        self.env.o.max_depth != Some(0)
    }

    /// Collects the files under `root` for a time sort.
    pub fn collect(&self, root: &[u8]) -> Vec<Vec<u8>> {
        let mut out = vec![];
        if self.descends() {
            let _ = self.serial(self.root(root), &mut |p| {
                out.push(p);
                Ok(true)
            });
        }
        out
    }
}

/// The identities of `dir` and every directory above it.
fn ancestors(dir: &Path) -> Option<Arc<Chain>> {
    let canon = std::fs::canonicalize(dir).ok()?;
    let mut all: Vec<_> = canon.ancestors().collect();
    all.reverse();
    let mut chain = None;
    for a in all {
        if let Ok(m) = std::fs::metadata(a) {
            chain = Some(Arc::new(Chain {
                id: (m.dev(), m.ino()),
                parent: chain,
            }));
        }
    }
    chain
}

/// Results shared by everything one run searches.
pub struct Run<'a> {
    pub env: Env<'a>,
    pub sink: Sink,
    pub carry: Carry,
    pub totals: Totals,
    pub matched: bool,
    pub failed: bool,
    pub workers: usize,
    pub cache: Option<Cache>,
    /// Error messages kept back so that a sorted search reports them in order.
    pub held: Option<Vec<String>>,
}

fn failure(path: &[u8], f: &Fail) -> String {
    let shown = String::from_utf8_lossy(path);
    match f {
        Fail::Read(e) | Fail::Write(e) => os::path_error(path, e),
        Fail::Limit => format!("{shown}: PCRE2: error matching: match limit exceeded"),
        Fail::Zip(why) => format!("{shown}: {why}"),
    }
}

impl<'a> Run<'a> {
    pub fn done(&self) -> bool {
        self.matched && self.env.o.stop_on_match()
    }

    fn admit(&mut self, path: &[u8], r: Res<Hit>) -> Res<()> {
        match r {
            Ok(h) => {
                self.totals.add(&h);
                self.matched |= h.matched;
            }
            // Only a failed standard output ends the run.
            Err(f @ Fail::Write(_)) => return Err(f),
            Err(f) => {
                self.failed = true;
                let text = failure(path, &f);
                match &mut self.held {
                    Some(v) => v.push(text),
                    None => self.env.o.message(&text),
                }
            }
        }
        self.sink.tick()
    }

    pub fn stdin(&mut self) -> Res<()> {
        let r = search::stdin(self.env, &mut self.carry, &mut self.sink);
        self.admit(b"<stdin>", r)
    }

    /// Searches or lists one file.
    pub fn file(&mut self, path: &[u8], origin: Origin) -> Res<()> {
        if self.env.o.mode == Mode::Files {
            self.matched = true;
            if !self.env.o.quiet {
                Printer::new(path, self.env.o, self.env.e, self.env.color)
                    .path_line(&mut self.sink.buf);
            }
            return self.sink.tick();
        }
        let r = search::file(self.env, path, origin, &mut self.carry, &mut self.sink);
        self.admit(path, r)
    }

    /// Searches everything below `roots`, which are directories.
    pub fn dirs(&mut self, roots: &[Vec<u8>]) -> Res<()> {
        let o = self.env.o;
        let sorted = o.sort == SortKey::Path && !o.stop_on_match();
        let w = Walker::new(self.env, sorted);
        if w.descends() {
            if self.workers <= 1 {
                for r in roots {
                    let run = &mut *self;
                    let go = w.serial(w.root(r), &mut |p| {
                        run.walked(&p)?;
                        Ok(!run.done())
                    })?;
                    if !go {
                        break;
                    }
                }
            } else if sorted {
                self.ordered(|push| {
                    for r in roots {
                        let r = w.serial(w.root(r), &mut |path| {
                            Ok(push(Found {
                                path,
                                origin: Origin::Walked,
                            }))
                        });
                        if !matches!(r, Ok(true)) {
                            break;
                        }
                    }
                })?;
            } else {
                self.unordered(&w, roots)?;
            }
        }
        self.failed |= w.failed();
        Ok(())
    }

    fn walked(&mut self, path: &[u8]) -> Res<()> {
        let Some(c) = self.cache.clone() else {
            return self.file(path, Origin::Walked);
        };
        match c.check(path) {
            Verdict::NoMatch => {
                self.totals.add(&Hit::default());
                Ok(())
            }
            Verdict::Search(id) => {
                let before = self.totals.sum.matched;
                let failed = std::mem::replace(&mut self.failed, false);
                self.totals.sum.matched = false;
                self.file(path, Origin::Walked)?;
                if let Some(id) = id
                    && !self.failed
                    && !self.totals.sum.matched
                {
                    c.learn(id);
                }
                self.failed |= failed;
                self.totals.sum.matched |= before;
                Ok(())
            }
        }
    }

    /// The bytes that separate this file's output from an earlier file's.
    fn separator(&self) -> Vec<u8> {
        let o = self.env.o;
        let mut out = vec![];
        let p = Printer::new(b"", o, self.env.e, self.env.color);
        if o.use_heading() {
            out.push(p.term());
        } else if self.env.shape() == Shape::Context && !o.json {
            p.group_sep(&mut out);
        }
        out
    }

    fn unit(&self) -> Self {
        Run {
            env: self.env,
            sink: Sink::new(Flush::Never),
            carry: Carry::default(),
            totals: Totals::default(),
            matched: false,
            failed: false,
            workers: 1,
            cache: self.cache.clone(),
            held: None,
        }
    }

    /// Adds the output of one independently rendered file.
    fn append(&mut self, sep: &[u8], buf: &[u8], printed: bool) {
        if printed && std::mem::replace(&mut self.carry.printed_any, printed) {
            self.sink.buf.extend_from_slice(sep);
            if self.env.tracks() {
                self.totals.sum.printed += sep.len() as u64;
            }
        }
        self.sink.buf.extend_from_slice(buf);
    }

    /// Searches files on all threads and prints them in the order `feed` pushes them. Files travel in
    /// batches, which keeps the threads off each other's lock when files are small.
    pub fn ordered(&mut self, feed: impl FnOnce(&mut dyn FnMut(Found) -> bool) + Send) -> Res<()> {
        struct Finished {
            buf: Vec<u8>,
            printed: bool,
            totals: Totals,
            matched: bool,
            failed: bool,
            errors: Vec<String>,
            result: Res<()>,
        }
        struct Shared {
            queue: std::collections::VecDeque<(usize, Vec<Found>)>,
            /// Finished batches waiting for their turn.
            ready: BTreeMap<usize, Finished>,
            next: usize,
            pushed: usize,
            fed: bool,
            stop: bool,
        }
        const AHEAD: usize = 32;
        const BATCH: usize = 16;
        let sep = self.separator();
        let workers = self.workers;
        let state = Mutex::new(Shared {
            queue: Default::default(),
            ready: BTreeMap::new(),
            next: 0,
            pushed: 0,
            fed: false,
            stop: false,
        });
        let changed = Condvar::new();
        let unit = self.unit();
        let (state, changed, unit) = (&state, &changed, &unit);
        std::thread::scope(|s| {
            s.spawn(move || {
                let push = |batch| {
                    let mut st = state.lock().unwrap();
                    while st.pushed > st.next + AHEAD && !st.stop {
                        st = changed.wait(st).unwrap();
                    }
                    let k = st.pushed;
                    st.pushed += 1;
                    st.queue.push_back((k, batch));
                    changed.notify_all();
                    !st.stop
                };
                let mut batch = vec![];
                feed(&mut |f| {
                    batch.push(f);
                    batch.len() < BATCH || push(std::mem::take(&mut batch))
                });
                push(batch);
                state.lock().unwrap().fed = true;
                changed.notify_all();
            });
            for _ in 0..workers {
                s.spawn(move || {
                    let mut w = unit.unit();
                    w.held = Some(vec![]);
                    loop {
                        let mut st = state.lock().unwrap();
                        let (k, batch) = loop {
                            if st.stop {
                                return;
                            }
                            if let Some(x) = st.queue.pop_front() {
                                break x;
                            }
                            if st.fed {
                                return;
                            }
                            st = changed.wait(st).unwrap();
                        };
                        drop(st);
                        w.carry.printed_any = false;
                        w.totals = Totals::default();
                        (w.matched, w.failed) = (false, false);
                        let result = batch.iter().try_for_each(|f| match f.origin {
                            Origin::Walked => w.walked(&f.path),
                            Origin::Explicit => w.file(&f.path, f.origin),
                        });
                        let out = Finished {
                            buf: std::mem::take(&mut w.sink.buf),
                            printed: w.carry.printed_any,
                            totals: w.totals,
                            matched: w.matched,
                            failed: w.failed,
                            errors: w.held.replace(vec![]).unwrap_or_default(),
                            result,
                        };
                        state.lock().unwrap().ready.insert(k, out);
                        changed.notify_all();
                    }
                });
            }
            let mut result = Ok(());
            loop {
                let mut st = state.lock().unwrap();
                let next = st.next;
                let r = loop {
                    if let Some(r) = st.ready.remove(&next) {
                        st.next += 1;
                        break Some(r);
                    }
                    if st.fed && next == st.pushed {
                        break None;
                    }
                    st = changed.wait(st).unwrap();
                };
                drop(st);
                changed.notify_all();
                let Some(r) = r else {
                    break;
                };
                for e in &r.errors {
                    self.env.o.message(e);
                }
                self.append(&sep, &r.buf, r.printed);
                self.totals.merge(&r.totals);
                self.matched |= r.matched;
                self.failed |= r.failed;
                result = r.result.and_then(|()| self.sink.tick());
                if result.is_err() || self.done() {
                    break;
                }
            }
            state.lock().unwrap().stop = true;
            changed.notify_all();
            result
        })
    }

    fn unordered(&mut self, w: &Walker, roots: &[Vec<u8>]) -> Res<()> {
        const BATCH: usize = 32;
        enum Job {
            Dir(Dir),
            Files(Vec<Vec<u8>>),
        }
        let sep = self.separator();
        let jobs: Mutex<Vec<Job>> =
            Mutex::new(roots.iter().rev().map(|r| Job::Dir(w.root(r))).collect());
        // Jobs queued or running; the walk ends when it reaches zero.
        let pending = AtomicUsize::new(roots.len());
        let stop = AtomicBool::new(false);
        let wake = Condvar::new();
        let workers = self.workers;
        let unit = self.unit();
        let flush = self.sink.flush;
        let out = Mutex::new((self, Ok(())));
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    let mut u = unit.unit();
                    let eager = flush == Flush::Eager;
                    // Hands this worker's output over, one whole file at a time.
                    let deliver = |u: &mut Run, force: bool| {
                        let mut guard = out.lock().unwrap();
                        let (main, result) = &mut *guard;
                        let buf = std::mem::take(&mut u.sink.buf);
                        main.append(&sep, &buf, u.carry.printed_any);
                        u.carry.printed_any = false;
                        if (force || eager)
                            && result.is_ok()
                            && flush != Flush::Never
                            && let Err(e) = main.sink.flush()
                        {
                            *result = Err(e);
                            stop.store(true, Ordering::Relaxed);
                            wake.notify_all();
                        }
                        u.sink.buf = buf;
                        u.sink.buf.clear();
                    };
                    let one = |u: &mut Run, path: &[u8]| {
                        let r = u.walked(path);
                        if let Err(e) = r {
                            out.lock().unwrap().1 = Err(e);
                            stop.store(true, Ordering::Relaxed);
                        } else if u.done() {
                            stop.store(true, Ordering::Relaxed);
                        }
                        // Separators sit between files, so those formats go over file by file.
                        let separate = !sep.is_empty() && u.carry.printed_any;
                        if separate || (eager && !u.sink.buf.is_empty()) {
                            deliver(u, false);
                        } else if u.sink.buf.len() >= 1 << 15 {
                            deliver(u, true);
                        }
                    };
                    let push = |j: Job| {
                        pending.fetch_add(1, Ordering::Relaxed);
                        jobs.lock().unwrap().push(j);
                        wake.notify_one();
                    };
                    loop {
                        let mut q = jobs.lock().unwrap();
                        let job = loop {
                            if stop.load(Ordering::Relaxed) || pending.load(Ordering::Acquire) == 0
                            {
                                break None;
                            }
                            if let Some(j) = q.pop() {
                                break Some(j);
                            }
                            q = wake.wait(q).unwrap();
                        };
                        drop(q);
                        let Some(job) = job else {
                            break;
                        };
                        match job {
                            Job::Files(files) => {
                                for f in files {
                                    if stop.load(Ordering::Relaxed) {
                                        break;
                                    }
                                    one(&mut u, &f);
                                }
                            }
                            Job::Dir(d) => {
                                let mut files = vec![];
                                let _ = w.visit(&d, &mut |i| {
                                    match i {
                                        Item::Dir(d) => push(Job::Dir(d)),
                                        Item::File(p) => files.push(p),
                                    }
                                    if files.len() == BATCH * 2 {
                                        push(Job::Files(files.split_off(BATCH)));
                                    }
                                    Ok(!stop.load(Ordering::Relaxed))
                                });
                                for f in files {
                                    if stop.load(Ordering::Relaxed) {
                                        break;
                                    }
                                    one(&mut u, &f);
                                }
                            }
                        }
                        if pending.fetch_sub(1, Ordering::AcqRel) == 1 {
                            // Hold the lock so a worker about to wait cannot miss this.
                            drop(jobs.lock().unwrap());
                            wake.notify_all();
                        }
                    }
                    if stop.load(Ordering::Relaxed) {
                        drop(jobs.lock().unwrap());
                        wake.notify_all();
                    }
                    deliver(&mut u, true);
                    let main = &mut out.lock().unwrap().0;
                    main.totals.merge(&u.totals);
                    main.matched |= u.matched;
                    main.failed |= u.failed;
                });
            }
        });
        out.into_inner().unwrap().1
    }
}
