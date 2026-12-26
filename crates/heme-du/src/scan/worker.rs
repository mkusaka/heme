//! One worker of the scan: it takes a directory, reads it, classifies its entries, and queues the
//! directories in it.
use super::farm;
use super::*;
use heme_walk::{
    ActiveDirJob, DirCursor, DirPinPool, EntryKind, StealShared, StealWorker, detach_job_pin,
};
use std::ffi::CStr;
use std::os::fd::RawFd;

/// Size of the buffer for directory entries.
const CHUNK: usize = 32 * 1024;

/// Whether `dir` carries a valid `CACHEDIR.TAG`.
pub fn is_cache_dir(dir: RawFd) -> bool {
    const SIG: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";
    let tag = c"CACHEDIR.TAG";
    // Reading a dataless placeholder would make macOS download it.
    match sys::stat_at(dir, tag, false) {
        Ok(s) if s.kind == Kind::File && s.flags & sys::DATALESS == 0 => {}
        _ => return false,
    }
    let Ok(fd) = sys::open_at(dir, tag, libc::O_RDONLY | libc::O_NOFOLLOW) else {
        return false;
    };
    let mut got = [0u8; SIG.len()];
    std::io::Read::read_exact(&mut std::fs::File::from(fd), &mut got).is_ok() && got == SIG
}

#[cfg(target_os = "linux")]
pub fn is_kernfs(fd: RawFd) -> bool {
    const PROC: i64 = 0x9fa0;
    const SYSFS: i64 = 0x6265_6572;
    // SAFETY: `s` is plain data for which all-zero is valid, and fstatfs only fills it.
    unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        libc::fstatfs(fd, &mut s) == 0 && [PROC, SYSFS].contains(&(s.f_type as i64))
    }
}

#[cfg(not(target_os = "linux"))]
pub fn is_kernfs(_: RawFd) -> bool {
    false
}

fn all_slashes(p: &[u8]) -> bool {
    !p.is_empty() && p.iter().all(|b| *b == b'/')
}

/// An exclude pattern that is a plain name with at most one `*`, at its start or its end.
pub struct FastExclude {
    /// The `*` is at the start.
    suffix: bool,
    prefix: bool,
    dir_only: bool,
    text: Vec<u8>,
}

impl FastExclude {
    /// Compiles all patterns, or none when one of them needs the full matcher.
    pub fn compile(globs: &[Glob]) -> Option<Vec<FastExclude>> {
        globs.iter().map(FastExclude::new).collect()
    }

    fn new(g: &Glob) -> Option<FastExclude> {
        if g.anchored || g.case_insensitive || g.negated {
            return None;
        }
        let rest = g.pattern.strip_prefix(b"*");
        let suffix = rest.is_some();
        let rest = rest.unwrap_or(&g.pattern);
        let cut = rest.strip_suffix(b"*");
        let prefix = cut.is_some();
        let text = cut.unwrap_or(rest);
        let plain = !text.iter().any(|b| b"*?[{}\\/".contains(b));
        (plain && !text.is_empty() && !(suffix && prefix)).then(|| FastExclude {
            suffix,
            prefix,
            dir_only: g.dir_only,
            text: text.to_vec(),
        })
    }

    pub fn matches(rules: &[FastExclude], name: &[u8], is_dir: bool) -> bool {
        rules.iter().any(|r| {
            (is_dir || !r.dir_only)
                && if r.suffix {
                    name.ends_with(&r.text)
                } else if r.prefix {
                    name.starts_with(&r.text)
                } else {
                    name == r.text
                }
        })
    }
}

/// What is known about an entry without another system call.
pub enum Known {
    Nothing,
    /// An exclude pattern matches it.
    Excluded,
    Stat(Result<Stat, i32>),
}

pub struct Found<'a> {
    pub name: &'a CStr,
    /// The type from the listing, if the filesystem gave one.
    pub kind: Option<Kind>,
    pub known: Known,
    /// Listing flags, which can carry the firmlink bit that a stat hides.
    pub flags: u32,
}

/// A directory found in the current one.
struct Subdir {
    /// Index into `Out::extras`, for its ticket.
    extra: usize,
    order: u32,
    name: (usize, usize),
    id: (u64, u64),
    disk: u64,
    follow: bool,
}

/// The directory being read.
pub struct Current<'a> {
    pub job: &'a DirJob,
    pub dir: RawFd,
    pub dev: u64,
    order: u32,
    hidden: Hidden,
    bytes: u64,
}

impl<'a> Current<'a> {
    pub fn new(job: &'a DirJob, dir: &DirFd) -> Current<'a> {
        Current {
            job,
            dir: dir.as_raw_fd(),
            dev: job.known_dev,
            order: 0,
            hidden: Hidden::default(),
            bytes: 0,
        }
    }
}

pub struct Worker<'a> {
    pub sh: &'a Shared<'a>,
    index: usize,
    pub out: Out,
    pub buf: Vec<u8>,
    scratch: Vec<u8>,
    names: Vec<u8>,
    subdirs: Vec<Subdir>,
    jobs: Vec<DirJob>,
    /// Targets already visited under `-L`. That walk uses one worker.
    seen: IdSet,
    /// Threads that may stat the entries of one directory.
    stat_threads: usize,
}

impl<'a> Worker<'a> {
    pub fn new(sh: &'a Shared<'a>, index: usize) -> Worker<'a> {
        Worker {
            sh,
            index,
            out: Out::default(),
            buf: vec![],
            scratch: vec![],
            names: vec![],
            subdirs: vec![],
            jobs: vec![],
            seen: IdSet::default(),
            stat_threads: 1,
        }
    }

    fn cancelled(&self) -> bool {
        self.sh.progress.is_some_and(|p| p.cancel.load(Relaxed))
    }

    fn leave(&self) {
        if let Some(p) = self.sh.progress {
            p.leave(self.index);
        }
    }

    /// Reads directories until there are two or more to choose from, and returns those.
    pub fn peel(&mut self, root: DirJob, tickets: &mut u32, threads: usize) -> Vec<DirJob> {
        let mut pins = DirPinPool::new(0);
        self.stat_threads = threads;
        let mut active = ActiveDirJob::from(root);
        while !self.cancelled() {
            let count = |n| std::mem::replace(tickets, *tickets + n);
            let Some(dir) = self.visit(&mut active, &mut pins, count) else {
                break;
            };
            if self.jobs.len() != 1 {
                break;
            }
            let Some(job) = self.jobs.pop() else { break };
            active = ActiveDirJob {
                job,
                parent_dir: Some(dir),
            };
        }
        self.stat_threads = 1;
        self.leave();
        // The queue starts with the last one, so these are visited in the order of the listing.
        // Further down, the last child is visited first.
        let mut seeds = std::mem::take(&mut self.jobs);
        seeds.reverse();
        seeds
    }

    /// Reads directories until none are left.
    pub fn run(mut self, shared: &StealShared, pin_budget: u32) -> Out {
        let mut w = StealWorker::new(pin_budget);
        let mut current = None;
        loop {
            if self.cancelled() {
                shared.close();
                break;
            }
            let Some(mut active) = w.next_job(shared, current.take(), || self.leave()) else {
                break;
            };
            let count = |n| shared.alloc_tickets(n);
            if let Some(dir) = self.visit(&mut active, &mut w.pins, count) {
                let depth = active.job.depth;
                current = w.dispatch_children(shared, depth, dir, &mut self.jobs);
            } else if shared.finish_dir() {
                break;
            }
        }
        self.leave();
        w.close(current);
        self.out
    }

    /// Opens the directory of a job relative to its parent if that is still open.
    fn open(active: &mut ActiveDirJob, pins: &mut DirPinPool) -> Result<DirFd, i32> {
        let job = &mut active.job;
        let parent = active.parent_dir.take();
        let pinned = job.parent_pin.and_then(|p| pins.get(p).ok());
        let near = parent.as_ref().or(pinned).map(|p| {
            let leaf = CStr::from_bytes_with_nul(&job.path_cstr[job.leaf_off as usize..]);
            let leaf = leaf.map_err(|_| libc::ENOENT)?;
            p.open_dir_at(leaf, job.follow_self).map_err(|e| e.0)
        });
        drop(parent);
        detach_job_pin(job, pins);
        match near {
            // Without its parent the directory needs one descriptor less.
            None | Some(Err(libc::EMFILE)) => sys::open_dir(job.full_path(), job.follow_self),
            Some(r) => r,
        }
    }

    /// Reads one directory. Leaves the jobs for its children in `jobs`.
    fn visit(
        &mut self,
        active: &mut ActiveDirJob,
        pins: &mut DirPinPool,
        mut tickets: impl FnMut(u32) -> u32,
    ) -> Option<DirFd> {
        if let Some(p) = self.sh.progress {
            p.enter(self.index, active.job.full_path());
        }
        self.jobs.clear();
        let opened = Worker::open(active, pins);
        let job = &mut active.job;
        let start = self.out.entries.len();
        let mut span = Span {
            ticket: job.ticket,
            errno: 0,
            entries: (start, start),
            hidden: Hidden::default(),
        };
        let dir = match opened {
            Ok(dir) => dir,
            Err(e) => {
                span.errno = e;
                self.out.spans.push(span);
                return None;
            }
        };
        job.push_ancestor(job.known_dev, job.known_ino);
        let opts = self.sh.opts;
        if opts.deref && !opts.count_links && job.ticket == 0 {
            self.seen.insert((job.known_dev, job.known_ino));
        }
        self.names.clear();
        self.subdirs.clear();
        let files = self.out.files;
        let mut at = Current::new(job, &dir);
        if let Err(e) = self.list(&dir, &mut at, &mut span.errno) {
            span.errno = e;
        }
        (span.hidden, span.entries.1) = (at.hidden, self.out.entries.len());
        let bytes = at.bytes;
        if let Some(p) = self.sh.progress {
            // Kept files are counted here, dropped ones already were.
            let kept = &self.out.entries[start..];
            let kept = kept
                .iter()
                .filter(|e| Flags(e.flags).live() && Flags(e.flags).kind() == Kind::File);
            p.files
                .fetch_add(kept.count() as u64 + self.out.files - files, Relaxed);
            p.dirs.fetch_add(1, Relaxed);
            p.bytes.fetch_add(bytes, Relaxed);
        }
        self.out.spans.push(span);
        if !self.subdirs.is_empty() {
            let first = tickets(self.subdirs.len() as u32);
            for (ticket, d) in (first..).zip(&self.subdirs) {
                self.out.extras[d.extra].ticket = ticket;
                let name = &self.names[d.name.0..d.name.1];
                let mut child = job.child(ticket, d.order, name, d.id.0, d.disk, false);
                child.follow_self = d.follow;
                child.known_ino = d.id.1;
                self.jobs.push(child);
            }
        }
        Some(dir)
    }

    fn list(&mut self, dir: &DirFd, at: &mut Current, bad: &mut i32) -> Result<(), i32> {
        // Following links needs a stat for every entry anyway.
        #[cfg(target_os = "macos")]
        if !self.sh.opts.deref && self.list_bulk(dir, at, bad)? {
            return Ok(());
        }
        let _ = bad;
        let threads = if cfg!(target_os = "linux") {
            self.farm_threads()
        } else {
            1
        };
        self.list_records(dir, at, threads)
    }

    /// Lists names first and stats each entry, on several threads when the directory is huge.
    pub fn list_records(
        &mut self,
        dir: &DirFd,
        at: &mut Current,
        threads: usize,
    ) -> Result<(), i32> {
        let mut cursor = DirCursor::new();
        let mut buf = std::mem::take(&mut self.buf);
        let mut cap = if threads > 1 { farm::CHUNK } else { CHUNK };
        let result = loop {
            match cursor.read_chunk(dir, &mut buf, cap) {
                Err(e) => break Err(e.0),
                Ok(false) => break Ok(()),
                Ok(true) => {}
            }
            let filled = cursor.chunk_bytes();
            if let Some(cuts) = farm::slices(&buf[..filled], threads)
                && threads > 1
                && cuts.len() > 2
            {
                break farm::run(self, dir, at, cursor, &mut buf, cuts, threads);
            }
            if let Err(e) = self.chunk(&mut cursor, &buf, at) {
                break Err(e);
            }
            if cfg!(target_os = "linux") && filled + 1024 >= cap && cap < farm::CHUNK {
                cap *= 2;
            }
        };
        self.buf = buf;
        result
    }

    /// How many threads may stat the entries of one huge directory.
    fn farm_threads(&self) -> usize {
        let opts = self.sh.opts;
        let simple = opts.excludes.is_empty() || self.sh.fast.is_some();
        if opts.deref || !simple {
            return 1;
        }
        let cpus = heme_walk::os::cpu_count();
        self.stat_threads.min(farm::MAX_THREADS).min(cpus)
    }

    fn chunk(&mut self, cursor: &mut DirCursor, buf: &[u8], at: &mut Current) -> Result<(), i32> {
        while let Some(e) = cursor.next_in_chunk(buf).map_err(|e| e.0)? {
            let name = &buf[e.name_off..=e.name_off + e.name_len];
            self.entry(
                at,
                Found {
                    name: CStr::from_bytes_with_nul(name).map_err(|_| libc::EINVAL)?,
                    kind: Kind::of_dtype(e.dtype),
                    known: Known::Nothing,
                    flags: 0,
                },
            );
        }
        Ok(())
    }

    /// Lists with getattrlistbulk, which returns names and attributes together and so replaces
    /// one stat per entry. Returns false when the volume cannot do that.
    #[cfg(target_os = "macos")]
    fn list_bulk(&mut self, dir: &DirFd, at: &mut Current, bad: &mut i32) -> Result<bool, i32> {
        use heme_walk::{
            BulkFirst, BulkRec, BulkWant, DARWIN_ATTR_CMN_MODTIME, DARWIN_FILE_ATTRS_REQUIRED,
            bulk_decode_rec, bulk_read_dir_chunk, bulk_try_first_chunk, darwin_objtype_kind,
        };
        let want_mtime = self.sh.opts.lean.is_none();
        let want = if want_mtime {
            BulkWant::Metadata
        } else {
            BulkWant::Identity
        };
        let mut buf = std::mem::take(&mut self.buf);
        let mut read = || -> Result<bool, i32> {
            let first = bulk_try_first_chunk(dir, want, &mut buf, CHUNK).map_err(|e| e.0)?;
            let BulkFirst::Count(mut count) = first else {
                return Ok(false);
            };
            while count > 0 {
                let mut next = 0;
                for _ in 0..count {
                    let e = match bulk_decode_rec(&buf, next, at.dev) {
                        BulkRec::Truncated => return Err(libc::EINVAL),
                        BulkRec::DotSkip { rec_end } => {
                            next = rec_end;
                            continue;
                        }
                        BulkRec::Malformed { rec_end } => {
                            next = rec_end;
                            *bad = libc::EINVAL;
                            continue;
                        }
                        BulkRec::Entry { rec_end, entry } => {
                            next = rec_end;
                            entry
                        }
                    };
                    let kind = e.objtype.filter(|t| *t != 0).map(darwin_objtype_kind);
                    let sized = matches!(kind, Some(Kind::File | Kind::Symlink));
                    let has_size =
                        e.ret_file & DARWIN_FILE_ATTRS_REQUIRED == DARWIN_FILE_ATTRS_REQUIRED;
                    let whole = e.entry_err == 0
                        && (!sized || has_size)
                        && (!want_mtime || e.ret_cmn & DARWIN_ATTR_CMN_MODTIME != 0)
                        // A mount point or firmlink hides another volume's root directory.
                        && (kind != Some(Kind::Dir)
                            || e.mnt_status == 0 && e.st_flags & sys::FIRMLINK == 0);
                    let known = match (kind, e.ino) {
                        (Some(kind), Some(ino)) if whole => Known::Stat(Ok(Stat {
                            kind,
                            dev: e.dev,
                            ino,
                            nlink: e.nlink.max(1),
                            size: e.asize,
                            disk: e.dsize,
                            mtime: e.mtime_sec,
                            flags: e.st_flags,
                        })),
                        _ => Known::Nothing,
                    };
                    let name = &buf[e.noff..=e.noff + e.raw_len];
                    self.entry(
                        at,
                        Found {
                            name: CStr::from_bytes_with_nul(name).map_err(|_| libc::EINVAL)?,
                            kind,
                            known,
                            flags: e.st_flags,
                        },
                    );
                }
                count = bulk_read_dir_chunk(dir, want, &mut buf, CHUNK).map_err(|e| e.0)?;
            }
            Ok(true)
        };
        let result = read();
        self.buf = buf;
        result
    }

    fn excluded(&mut self, job: &DirJob, name: &[u8], is_dir: bool) -> bool {
        let globs = &self.sh.opts.excludes;
        if globs.is_empty() {
            return false;
        }
        if let Some(rules) = &self.sh.fast {
            return FastExclude::matches(rules, name, is_dir);
        }
        let kind = if is_dir {
            EntryKind::Dir
        } else {
            EntryKind::File
        };
        heme_walk::excluded_bytes(globs, job.rel_path(), name, kind, &mut self.scratch)
    }

    /// Classifies one entry and stores it or counts it.
    pub fn entry(&mut self, at: &mut Current, f: Found) {
        let sh = self.sh;
        let opts = sh.opts;
        let job = at.job;
        let order = at.order;
        at.order += 1;
        let name = f.name.to_bytes();
        let listed = f.kind.unwrap_or(Kind::Other);
        let st = match f.known {
            Known::Excluded => {
                return self.keep(name, listed, Excl::Pattern, None, 0);
            }
            Known::Stat(r) if opts.excludes.is_empty() => r,
            _ if f.kind.is_some() && self.excluded(job, name, listed == Kind::Dir) => {
                return self.keep(name, listed, Excl::Pattern, None, 0);
            }
            Known::Stat(r) => r,
            Known::Nothing => sys::stat_at(at.dir, f.name, opts.deref),
        };
        let st = match st {
            Ok(st) => st,
            Err(e) => return self.keep(name, listed, Excl::None, None, e),
        };
        let kind = st.kind;
        let is_dir = kind == Kind::Dir;
        let id = (st.dev, st.ino);
        let child = |check: fn(RawFd) -> bool| {
            sys::open_dir_at(at.dir, f.name, false).is_ok_and(|d| check(d.as_raw_fd()))
        };
        let excl = if f.kind.is_none() && self.excluded(job, name, is_dir) {
            Excl::Pattern
        } else if opts.one_fs && (st.flags | f.flags) & sys::FIRMLINK != 0 {
            Excl::Firmlink
        } else if opts.one_fs && st.dev != sh.root_dev {
            Excl::OtherFs
        } else if opts.kernfs
            && is_dir
            && ((name == b"dev" && all_slashes(job.full_path()))
                || sh.kern_dev == Some(st.dev)
                || (st.dev != at.dev && child(is_kernfs)))
        {
            Excl::KernFs
        } else if opts.caches && is_dir && child(is_cache_dir) {
            Excl::Cache
        } else if is_dir && st.ino != 0 && job.ancestor_has(st.dev, st.ino) {
            Excl::Cycle
        } else if opts.deref && is_dir && !opts.count_links && !self.seen.insert(id) {
            Excl::Pattern
        } else {
            Excl::None
        };
        if excl != Excl::None {
            return self.keep(name, kind, excl, None, 0);
        }
        at.bytes = at.bytes.saturating_add(st.disk);
        if is_dir {
            let from = self.names.len();
            self.names.extend_from_slice(name);
            self.subdirs.push(Subdir {
                extra: self.out.extras.len(),
                order,
                name: (from, self.names.len()),
                id,
                disk: st.disk,
                // A symlink's target must be opened through the link.
                follow: opts.deref && f.kind != Some(Kind::Dir),
            });
            self.keep(name, kind, Excl::None, Some((&st, 0)), 0);
        } else {
            let shared = st.ino != 0 && !opts.count_links && (st.nlink > 1 || opts.deref);
            if shared || !self.hide(name, &st, job.depth as u64 + 1, &mut at.hidden) {
                self.keep(name, kind, Excl::None, Some((&st, 0)), 0);
            }
        }
    }

    /// Counts a file in place when the report cannot show it.
    fn hide(&mut self, name: &[u8], st: &Stat, depth: u64, hidden: &mut Hidden) -> bool {
        let Some(lean) = &self.sh.opts.lean else {
            return false;
        };
        let size = if lean.filter.apparent {
            st.size
        } else {
            st.disk
        };
        let row = lean.filter.accepts(size, depth);
        if row && lean.top > 0 {
            if !lean.by_size {
                return false;
            }
            let full = self.out.best.len() == lean.top;
            let loses = full
                && self
                    .out
                    .best
                    .peek()
                    .is_some_and(|Reverse((s, Reverse(n)))| {
                        size < *s || (size == *s && name > &n[..])
                    });
            if !loses {
                if full {
                    self.out.best.pop();
                }
                self.out.best.push(Reverse((size, Reverse(name.into()))));
                return false;
            }
        }
        let out = &mut self.out;
        out.rows += row as u64;
        out.files += (st.kind == Kind::File) as u64;
        out.symlinks += (st.kind == Kind::Symlink) as u64;
        if lean.by_ext {
            out.exts.add(name, size);
        }
        hidden.items += 1;
        hidden.dsize = hidden.dsize.saturating_add(st.disk);
        hidden.asize = hidden.asize.saturating_add(st.size);
        true
    }

    fn keep(&mut self, name: &[u8], kind: Kind, excl: Excl, st: Option<(&Stat, u32)>, errno: i32) {
        let opts = self.sh.opts;
        let out = &mut self.out;
        if excl != Excl::None && opts.lean.is_some() {
            return;
        }
        let mut flags = Flags::new(kind, excl, 0).0;
        let mut e = Entry {
            dsize: 0,
            asize: 0,
            name_off: out.names.len() as u32,
            name_len: name.len() as u16,
            flags,
            aux: 0,
            extra: false,
        };
        let mut x = Extra {
            id: (0, 0),
            mtime: 0,
            nlink: 1,
            ticket: u32::MAX,
            errno,
        };
        if let Some((s, ticket)) = st {
            flags |= darwin_flags(s.flags);
            e.dsize = s.disk;
            e.asize = if kind == Kind::Dir { 0 } else { s.size };
            e.aux = clamp_mtime(s.mtime);
            x = Extra {
                id: (s.dev, s.ino),
                mtime: s.mtime,
                nlink: s.nlink,
                ticket,
                errno: 0,
            };
            let linked = !opts.count_links && (s.nlink > 1 || opts.deref);
            e.extra = kind == Kind::Dir || (s.ino != 0 && (linked || opts.track));
        } else {
            e.extra = kind == Kind::Dir || errno != 0;
        }
        if errno != 0 {
            flags |= READ_ERR | STAT_ERR;
        }
        e.flags = flags;
        if e.extra {
            e.aux = out.extras.len() as u32;
            out.extras.push(x);
        }
        out.names.extend_from_slice(name);
        out.entries.push(e);
    }
}
