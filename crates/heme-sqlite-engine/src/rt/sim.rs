//! A disk that knows what a power loss keeps (`std.sim`), for the crash tests.
//!
//! Every file has live bytes, which reads see, and durable bytes, which a
//! crash leaves. Flushing a file lands its bytes; flushing a directory lands
//! its names. A crash draws from its seed which unlanded names and bytes
//! survive, with the same draws as Blood.
//!
//! Left out, and refused loudly: symbolic links, volatile ordered flushes, and
//! a crash after a file moved to another directory. Pending directory renames
//! land together, where Blood lands only the connected ones.

use super::Bytes;
use super::fs::{
    DirEntry, Fd, FileId, FileKind, FlockMode, IoError, IoKind, MAX_FILE_LEN, OpenHow, Stat,
    SyncMode, io_error, io_of,
};
use super::layers::{self, FsLayer, Service};
use super::shm::SharedReadMap;
use super::tape::Tape;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What a disk fails on purpose. Zero turns a fault off.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimFsFaults {
    /// Fail the n-th write, sync or truncate with `EIO`.
    pub eio_at: u64,
    /// Fail with `ENOSPC` what would grow the files past this many bytes.
    pub space: u64,
    pub eintr_mask: u64,
    pub read_eio_at: u64,
    pub meta_eio_at: u64,
    /// The n-th write applies half of its bytes and fails.
    pub short_write_at: u64,
    /// A failed file sync drops the bytes it should have flushed.
    pub drop_dirty_on_sync_eio: bool,
    pub ordered_volatile: bool,
    /// A crash may also tear inside one sector.
    pub subsector_tear: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SimLock {
    Free,
    Shared,
    Exclusive,
}

#[derive(Clone, Copy, Debug)]
struct RangeLock {
    slot: usize,
    id: u64,
    start: u64,
    len: u64,
    exclusive: bool,
}

#[derive(Clone, Debug)]
struct Open {
    path: String,
    id: u64,
    dir: bool,
    pos: u64,
    how: OpenHow,
    lock: SimLock,
}

/// Names in insertion order: the crash draws walk them in that order.
#[derive(Clone, Debug)]
struct Names<V>(Vec<(String, V)>);

impl<V> Default for Names<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V> Names<V> {
    fn get(&self, k: &str) -> Option<&V> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    fn insert(&mut self, k: &str, v: V) {
        match self.0.iter_mut().find(|(n, _)| n == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k.to_string(), v)),
        }
    }
    fn remove(&mut self, k: &str) -> Option<V> {
        let at = self.0.iter().position(|(n, _)| n == k)?;
        Some(self.0.remove(at).1)
    }
}

/// A durable name: the inode it reaches and the bytes that survive.
#[derive(Clone, Debug)]
struct Durable {
    id: u64,
    bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct SimFs {
    files: Names<u64>,
    dirs: Names<u64>,
    disk: Names<Durable>,
    disk_dirs: Names<u64>,
    /// Live bytes of every inode a live name or a descriptor reaches.
    bytes: HashMap<u64, Vec<u8>>,
    synced: HashMap<u64, Vec<u8>>,
    fds: Vec<Option<Open>>,
    free: Vec<usize>,
    ranges: Vec<RangeLock>,
    next_id: u64,
    /// Directories renamed since their names last landed: old name and inode.
    moves: Vec<(String, u64)>,
    unlanded_move: bool,
    pub ops: u64,
    pub read_ops: u64,
    pub meta_ops: u64,
    pub eintr_ops: u64,
    pub write_ops: u64,
    pub faults: SimFsFaults,
    edges: u64,
    cut_at: u64,
    cut_before: bool,
    cut_hit: bool,
}

pub fn sim_fs(faults: SimFsFaults) -> SimFs {
    let mut dirs = Names::default();
    dirs.insert("/", 1);
    dirs.insert(".", 2);
    SimFs {
        files: Names::default(),
        disk_dirs: dirs.clone(),
        dirs,
        disk: Names::default(),
        bytes: HashMap::new(),
        synced: HashMap::new(),
        fds: Vec::new(),
        free: Vec::new(),
        ranges: Vec::new(),
        next_id: 2,
        moves: Vec::new(),
        unlanded_move: false,
        ops: 0,
        read_ops: 0,
        meta_ops: 0,
        eintr_ops: 0,
        write_ops: 0,
        faults,
        edges: 0,
        cut_at: 0,
        cut_before: false,
        cut_hit: false,
    }
}

/// One file call as a disk takes it.
#[derive(Clone, Debug)]
pub enum SimOp {
    List(String),
    Read(String),
    Write {
        path: String,
        bytes: Vec<u8>,
    },
    Stat(String),
    Remove(String),
    Rename {
        from: String,
        to: String,
    },
    Link {
        from: String,
        to: String,
    },
    Exists(String),
    MakeDirAll(String),
    Open {
        path: String,
        how: OpenHow,
    },
    ReadAt {
        fd: i32,
        at: u64,
        len: u64,
    },
    WriteAt {
        fd: i32,
        at: u64,
        bytes: Vec<u8>,
    },
    WriteFd {
        fd: i32,
        bytes: Vec<u8>,
    },
    Sync(i32),
    Lock {
        fd: i32,
        how: FlockMode,
    },
    StatFd(i32),
    Truncate {
        fd: i32,
        len: u64,
    },
    Close(i32),
    /// Start over with an empty disk.
    Reset,
    /// Stop at the `at`-th change, before or after it applies. Zero only
    /// restarts the count.
    Cut {
        at: u64,
        before: bool,
    },
    CutState,
    CutCrash(u64),
}

#[derive(Clone, Debug)]
pub enum SimOut {
    Entries(Vec<DirEntry>),
    Done,
    Bytes(Vec<u8>),
    Meta(Stat),
    Flag(bool),
    Fd(i32),
    Cut { edges: u64, hit: bool },
}

const CUT_ERRNO: i32 = 91;
const CUT_CRASH_SEEDS: u64 = 16;
const SECTOR: usize = 512;
const MIX: u64 = 11_400_714_819_323_198_485;

pub fn mix64(x: u64) -> u64 {
    let a = (x ^ (x >> 33)).wrapping_mul(18_397_679_294_719_823_053);
    let b = (a ^ (a >> 33)).wrapping_mul(14_181_476_777_654_086_739);
    b ^ (b >> 33)
}

fn step(r: u64) -> u64 {
    mix64(r.wrapping_add(MIX))
}

fn invalid(path: &str) -> IoError {
    io_error(IoKind::Invalid, path)
}

fn norm(path: &str) -> String {
    assert!(
        !path.split('/').any(|p| p == ".."),
        "the simulated disk has no ..: {path}"
    );
    let parts: Vec<&str> = path
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    // Blood resolves a relative name against the root.
    if path == "." {
        ".".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

fn parent(p: &str) -> &str {
    match p.rfind('/') {
        Some(0) => "/",
        Some(at) => &p[..at],
        None => ".",
    }
}

fn under(k: &str, dir: &str) -> bool {
    k == dir
        || k.strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn overlap(a: u64, a_len: u64, b: u64, b_len: u64) -> bool {
    a < b + b_len && b < a + a_len
}

fn patch(cur: &mut Vec<u8>, at: u64, chunk: &[u8]) {
    let at = at as usize;
    if cur.len() < at + chunk.len() {
        cur.resize(at.max(cur.len()), 0);
        cur.resize(cur.len().max(at + chunk.len()), 0);
    }
    cur[at..at + chunk.len()].copy_from_slice(chunk);
}

impl SimFs {
    fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn eintr(&mut self, path: &str) -> Result<(), IoError> {
        if self.faults.eintr_mask == 0 {
            return Ok(());
        }
        let bit = self.eintr_ops;
        self.eintr_ops += 1;
        if bit < 64 && self.faults.eintr_mask >> bit & 1 != 0 {
            return Err(io_of(libc::EINTR, path));
        }
        Ok(())
    }

    fn read_fault(&mut self, path: &str) -> Result<(), IoError> {
        self.read_ops += 1;
        if self.read_ops == self.faults.read_eio_at {
            return Err(io_of(libc::EIO, path));
        }
        Ok(())
    }

    fn meta_fault(&mut self, path: &str) -> Result<(), IoError> {
        self.meta_ops += 1;
        if self.meta_ops == self.faults.meta_eio_at {
            return Err(io_of(libc::EIO, path));
        }
        Ok(())
    }

    /// Count a write, sync or truncate. `held` is what the file holds now and
    /// `size` what it would hold, for the space cap.
    fn fault(&mut self, path: &str, held: u64, size: u64) -> Result<(), IoError> {
        self.ops += 1;
        if self.ops == self.faults.eio_at {
            return Err(io_of(libc::EIO, path));
        }
        if self.faults.space > 0 {
            let used: u64 = self.bytes.values().map(|b| b.len() as u64).sum();
            let base = used.saturating_sub(held);
            if size > self.faults.space || base > self.faults.space - size {
                return Err(io_of(libc::ENOSPC, path));
            }
        }
        Ok(())
    }

    fn edge(&mut self) -> Result<(), IoError> {
        if self.cut_hit {
            return Err(io_of(CUT_ERRNO, ""));
        }
        self.edges += 1;
        if self.cut_at != 0 && self.edges == self.cut_at && self.cut_before {
            self.cut_hit = true;
            return Err(io_of(CUT_ERRNO, ""));
        }
        Ok(())
    }

    fn edge_done(&mut self) -> Result<(), IoError> {
        if self.cut_at != 0 && self.edges == self.cut_at && !self.cut_before {
            self.cut_hit = true;
            return Err(io_of(CUT_ERRNO, ""));
        }
        Ok(())
    }

    fn fd(&self, fd: i32) -> Result<&Open, IoError> {
        let slot = usize::try_from(fd - 3).map_err(|_| invalid(""))?;
        self.fds
            .get(slot)
            .and_then(Option::as_ref)
            .ok_or_else(|| invalid(""))
    }

    fn writer(&self, fd: i32) -> Result<Open, IoError> {
        let d = self.fd(fd)?;
        if d.dir {
            return Err(io_error(IoKind::IsDir, &d.path));
        }
        if d.how == OpenHow::Read {
            return Err(invalid(&d.path));
        }
        Ok(d.clone())
    }

    fn len_of(&self, id: u64) -> Result<u64, IoError> {
        self.bytes
            .get(&id)
            .map(|b| b.len() as u64)
            .ok_or_else(|| invalid(""))
    }

    fn name_of(&self, id: u64) -> Option<&str> {
        self.files
            .0
            .iter()
            .find(|(_, v)| *v == id)
            .map(|(n, _)| n.as_str())
    }

    fn stat_at(&self, path: &str) -> Result<Stat, IoError> {
        let p = norm(path);
        if let Some(&id) = self.dirs.get(&p) {
            return Ok(stat_of(FileKind::Dir, 0, id, 1));
        }
        let id = *self
            .files
            .get(&p)
            .ok_or_else(|| io_error(IoKind::NotFound, path))?;
        Ok(stat_of(
            FileKind::File,
            self.len_of(id)?,
            id,
            self.links(id),
        ))
    }

    fn links(&self, id: u64) -> u64 {
        self.files.0.iter().filter(|(_, v)| *v == id).count() as u64
    }

    /// Forget the bytes that no live name and no descriptor reaches.
    fn prune(&mut self) {
        let held: HashSet<u64> = self
            .files
            .0
            .iter()
            .map(|(_, id)| *id)
            .chain(self.fds.iter().flatten().map(|d| d.id))
            .collect();
        self.bytes.retain(|id, _| held.contains(id));
        self.synced.retain(|id, _| held.contains(id));
    }

    /// Land every pending directory rename when `dir` holds or is part of one.
    fn land_moves(&mut self, dir: &str) {
        let now = |id: u64| {
            self.dirs
                .0
                .iter()
                .find(|(_, d)| *d == id)
                .map(|(n, _)| n.clone())
        };
        let touched = self.moves.iter().any(|(from, id)| {
            let at = |p: &str| parent(p) == dir || under(dir, p);
            at(from) || now(*id).is_some_and(|to| at(&to))
        });
        if !touched {
            return;
        }
        let tops: Vec<String> = self.moves.iter().filter_map(|(_, id)| now(*id)).collect();
        for (from, _) in std::mem::take(&mut self.moves) {
            self.disk.0.retain(|(k, _)| !under(k, &from));
            self.disk_dirs.0.retain(|(k, _)| !under(k, &from));
        }
        for to in tops {
            self.disk.0.retain(|(k, _)| !under(k, &to));
            self.disk_dirs.0.retain(|(k, _)| !under(k, &to));
            for (k, id) in self.dirs.0.iter().filter(|(k, _)| under(k, &to)) {
                self.disk_dirs.insert(k, *id);
            }
            for (k, id) in self.files.0.iter().filter(|(k, _)| under(k, &to)) {
                let bytes = self.synced.get(id).cloned().unwrap_or_default();
                self.disk.insert(k, Durable { id: *id, bytes });
            }
        }
    }

    /// Land the names in `dir`.
    fn sync_dir(&mut self, dir: &str) {
        self.land_moves(dir);
        self.disk
            .0
            .retain(|(k, _)| parent(k) != dir || self.files.has(k));
        for (k, id) in &self.files.0 {
            if parent(k) == dir {
                let bytes = self.synced.get(id).cloned().unwrap_or_default();
                self.disk.insert(k, Durable { id: *id, bytes });
            }
        }
        self.disk_dirs
            .0
            .retain(|(k, _)| parent(k) != dir || k == "/" || self.dirs.has(k));
        for (k, id) in &self.dirs.0 {
            if parent(k) == dir {
                self.disk_dirs.insert(k, *id);
            }
        }
    }

    fn make_dirs(&mut self, path: &str) -> Result<(), IoError> {
        let p = norm(path);
        let mut at = 0;
        while at < p.len() {
            let end = p[at + 1..].find('/').map_or(p.len(), |n| at + 1 + n);
            let dir = &p[..end];
            if self.files.has(dir) {
                return Err(io_error(IoKind::NotDir, path));
            }
            if dir != "/" && !self.dirs.has(dir) {
                let id = self.fresh_id();
                self.dirs.insert(dir, id);
                self.disk_dirs.insert(dir, id);
            }
            at = end;
        }
        Ok(())
    }

    fn need_parent(&self, p: &str, path: &str) -> Result<(), IoError> {
        if self.dirs.has(parent(p)) {
            return Ok(());
        }
        let kind = if self.files.has(parent(p)) {
            IoKind::NotDir
        } else {
            IoKind::NotFound
        };
        Err(io_error(kind, path))
    }

    fn open(&mut self, path: &str, how: OpenHow) -> Result<i32, IoError> {
        let p = norm(path);
        let dir = self.dirs.get(&p).copied();
        let file = self.files.get(&p).copied();
        if how == OpenHow::CreateNew && (dir.is_some() || file.is_some()) {
            return Err(io_error(IoKind::Exists, path));
        }
        if dir.is_some() && how != OpenHow::Read {
            return Err(io_error(IoKind::IsDir, path));
        }
        let id = match dir.or(file) {
            Some(id) => id,
            None if matches!(how, OpenHow::Read | OpenHow::ReadWrite) => {
                return Err(io_error(IoKind::NotFound, path));
            }
            None => {
                self.need_parent(&p, path)?;
                let id = self.fresh_id();
                self.files.insert(&p, id);
                self.bytes.insert(id, Vec::new());
                id
            }
        };
        if how == OpenHow::Truncate {
            self.bytes.insert(id, Vec::new());
        }
        let entry = Open {
            path: p,
            id,
            dir: dir.is_some(),
            pos: 0,
            how,
            lock: SimLock::Free,
        };
        while let Some(slot) = self.free.pop() {
            if self.fds.get(slot).is_some_and(Option::is_none) {
                self.fds[slot] = Some(entry);
                return Ok(slot as i32 + 3);
            }
        }
        self.fds.push(Some(entry));
        Ok(self.fds.len() as i32 + 2)
    }

    /// Apply a write or its first half; whether it was cut short, and whether
    /// anything changed.
    fn put(&mut self, id: u64, at: u64, bytes: &[u8]) -> (bool, bool) {
        self.write_ops += 1;
        let short = !bytes.is_empty() && self.write_ops == self.faults.short_write_at;
        let take = if short { bytes.len() / 2 } else { bytes.len() };
        let cur = self.bytes.entry(id).or_default();
        let grew = at > cur.len() as u64;
        patch(cur, at, &bytes[..take]);
        (short, take > 0 || grew)
    }

    fn sync(&mut self, fd: i32, changed: &mut bool) -> Result<(), IoError> {
        assert!(
            !self.faults.ordered_volatile,
            "volatile ordered flushes are not simulated"
        );
        let d = self.fd(fd)?.clone();
        let named = !d.dir && self.name_of(d.id).is_some();
        let held = if named { self.len_of(d.id)? } else { 0 };
        self.eintr(&d.path)?;
        self.edge()?;
        if let Err(e) = self.fault(&d.path, held, 0) {
            if self.faults.drop_dirty_on_sync_eio && !d.dir {
                let kept = self.synced.get(&d.id).cloned().unwrap_or_default();
                let old = self.bytes.insert(d.id, kept);
                if old.as_ref() != self.bytes.get(&d.id) {
                    *changed = true;
                    self.edge_done()?;
                }
            }
            return Err(e);
        }
        if d.dir {
            let now = self
                .dirs
                .0
                .iter()
                .find(|(_, id)| *id == d.id)
                .map(|(n, _)| n.clone());
            self.sync_dir(&now.unwrap_or(d.path));
            self.prune();
        } else {
            let now = self.bytes.get(&d.id).cloned().ok_or_else(|| invalid(""))?;
            for (_, name) in &mut self.disk.0 {
                if name.id == d.id {
                    name.bytes.clone_from(&now);
                }
            }
            self.synced.insert(d.id, now);
        }
        self.edge_done()
    }

    fn lock(&mut self, fd: i32, how: FlockMode) -> Result<(), IoError> {
        let slot = (fd - 3) as usize;
        let d = self.fd(fd)?.clone();
        let (start, len, kind) = match how {
            FlockMode::RangeShared { start, len } => (start, len, 0),
            FlockMode::RangeExclusive { start, len } => (start, len, 1),
            FlockMode::RangeTestExclusive { start, len } => (start, len, 2),
            FlockMode::RangeUnlock { start, len } => (start, len, 3),
            FlockMode::SharedNonBlocking => return self.flock(slot, &d, SimLock::Shared),
            FlockMode::ExclusiveNonBlocking => return self.flock(slot, &d, SimLock::Exclusive),
            FlockMode::Unlock => return self.flock(slot, &d, SimLock::Free),
        };
        if d.dir {
            return Err(io_error(IoKind::IsDir, &d.path));
        }
        if start > MAX_FILE_LEN || len == 0 || len > MAX_FILE_LEN - start {
            return Err(invalid(&d.path));
        }
        let write_only = matches!(d.how, OpenHow::Truncate | OpenHow::CreateNew);
        if kind == 0 && write_only || kind == 1 && d.how == OpenHow::Read {
            return Err(io_of(libc::EBADF, &d.path));
        }
        let clash = self.ranges.iter().any(|r| {
            r.slot != slot
                && r.id == d.id
                && overlap(r.start, r.len, start, len)
                && (r.exclusive || kind != 0)
        });
        if kind != 3 && clash {
            return Err(io_error(IoKind::WouldBlock, &d.path));
        }
        if kind == 2 {
            return Ok(());
        }
        // Carve the range out of what this descriptor holds.
        let end = start + len;
        let mut kept = Vec::new();
        for r in &self.ranges {
            if r.slot != slot || r.id != d.id || !overlap(r.start, r.len, start, len) {
                kept.push(*r);
                continue;
            }
            if r.start < start {
                kept.push(RangeLock {
                    len: start - r.start,
                    ..*r
                });
            }
            if r.start + r.len > end {
                kept.push(RangeLock {
                    start: end,
                    len: r.start + r.len - end,
                    ..*r
                });
            }
        }
        if kind != 3 {
            kept.push(RangeLock {
                slot,
                id: d.id,
                start,
                len,
                exclusive: kind == 1,
            });
        }
        self.ranges = kept;
        Ok(())
    }

    fn flock(&mut self, slot: usize, d: &Open, want: SimLock) -> Result<(), IoError> {
        let clash = self.fds.iter().enumerate().any(|(i, o)| {
            o.as_ref().is_some_and(|o| {
                i != slot
                    && o.id == d.id
                    && (o.lock == SimLock::Exclusive
                        || o.lock == SimLock::Shared && want == SimLock::Exclusive)
            })
        });
        if want != SimLock::Free && clash {
            return Err(io_error(IoKind::WouldBlock, &d.path));
        }
        if let Some(Some(open)) = self.fds.get_mut(slot) {
            open.lock = want;
        }
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), IoError> {
        let (f, t) = (norm(from), norm(to));
        self.eintr(from)?;
        self.edge()?;
        self.meta_fault(from)?;
        if self.dirs.has(&f) {
            if self.dirs.has(&t) || self.files.has(&t) {
                return Err(io_error(IoKind::Exists, to));
            }
            let moved = |k: &mut String| {
                if under(k, &f) {
                    *k = format!("{t}{}", &k[f.len()..]);
                }
            };
            self.files.0.iter_mut().for_each(|(k, _)| moved(k));
            self.dirs.0.iter_mut().for_each(|(k, _)| moved(k));
            let id = self.dirs.get(&t).copied().unwrap_or_default();
            self.moves.push((f, id));
            return self.edge_done();
        }
        let id = *self
            .files
            .get(&f)
            .ok_or_else(|| io_error(IoKind::NotFound, from))?;
        if self.dirs.has(&t) {
            return Err(io_error(IoKind::IsDir, to));
        }
        self.need_parent(&t, to)?;
        if self.files.get(&t) != Some(&id) {
            self.files.remove(&f);
            self.files.insert(&t, id);
            self.unlanded_move |= parent(&f) != parent(&t);
            self.prune();
        }
        self.edge_done()
    }

    fn run(&mut self, op: SimOp, changed: &mut bool) -> Result<SimOut, IoError> {
        match op {
            SimOp::Reset => *self = sim_fs(SimFsFaults::default()),
            SimOp::Cut { at, before } => {
                self.edges = 0;
                self.cut_at = at;
                self.cut_before = before;
                self.cut_hit = false;
            }
            SimOp::CutState => {
                return Ok(SimOut::Cut {
                    edges: self.edges,
                    hit: self.cut_hit,
                });
            }
            SimOp::CutCrash(seed) => {
                sim_fs_crash(self, seed);
                self.cut_at = 0;
                self.cut_hit = false;
                self.edges = 0;
            }
            SimOp::Read(path) => {
                self.eintr(&path)?;
                self.read_fault(&path)?;
                let p = norm(&path);
                if self.dirs.has(&p) {
                    return Err(io_error(IoKind::IsDir, &path));
                }
                let id = self
                    .files
                    .get(&p)
                    .ok_or_else(|| io_error(IoKind::NotFound, &path))?;
                return Ok(SimOut::Bytes(self.bytes[id].clone()));
            }
            SimOp::Write { path, bytes } => {
                let p = norm(&path);
                if self.dirs.has(&p) {
                    return Err(io_error(IoKind::IsDir, &path));
                }
                self.eintr(&path)?;
                self.edge()?;
                let kept = self.files.get(&p).map_or(0, |id| {
                    let open = self.fds.iter().flatten().any(|d| d.id == *id);
                    if open || self.links(*id) > 1 {
                        0
                    } else {
                        self.bytes[id].len() as u64
                    }
                });
                self.fault(&path, kept, bytes.len() as u64)?;
                self.need_parent(&p, &path)?;
                // An atomic replacement: a new inode, durable with its name at once.
                let id = self.fresh_id();
                self.files.insert(&p, id);
                self.synced.insert(id, bytes.clone());
                self.bytes.insert(id, bytes);
                self.sync_dir(parent(&p));
                self.prune();
                self.edge_done()?;
            }
            SimOp::Stat(path) => {
                self.eintr(&path)?;
                self.meta_fault(&path)?;
                return Ok(SimOut::Meta(self.stat_at(&path)?));
            }
            SimOp::Remove(path) => {
                self.eintr(&path)?;
                self.edge()?;
                self.meta_fault(&path)?;
                let p = norm(&path);
                if self.dirs.has(&p) {
                    return Err(io_error(IoKind::IsDir, &path));
                }
                self.files
                    .remove(&p)
                    .ok_or_else(|| io_error(IoKind::NotFound, &path))?;
                self.prune();
                self.edge_done()?;
            }
            SimOp::Rename { from, to } => self.rename(&from, &to)?,
            SimOp::Link { from, to } => {
                let (f, t) = (norm(&from), norm(&to));
                if self.dirs.has(&f) {
                    return Err(io_error(IoKind::Denied, &from));
                }
                let id = *self
                    .files
                    .get(&f)
                    .ok_or_else(|| io_error(IoKind::NotFound, &from))?;
                if self.files.has(&t) || self.dirs.has(&t) {
                    return Err(io_error(IoKind::Exists, &to));
                }
                self.eintr(&from)?;
                self.edge()?;
                self.meta_fault(&from)?;
                self.need_parent(&t, &to)?;
                self.files.insert(&t, id);
                self.edge_done()?;
            }
            SimOp::List(path) => {
                self.eintr(&path)?;
                self.meta_fault(&path)?;
                let dir = norm(&path);
                if !self.dirs.has(&dir) {
                    return Err(io_error(IoKind::NotFound, &path));
                }
                let names = self.files.0.iter().chain(&self.dirs.0).map(|(n, _)| n);
                let mut out: Vec<DirEntry> = names
                    .filter(|n| *n != "/" && *n != "." && parent(n) == dir)
                    .map(|n| DirEntry {
                        name: n[n.rfind('/').map_or(0, |at| at + 1)..].to_string(),
                    })
                    .collect();
                out.sort_by(|a, b| a.name.cmp(&b.name));
                return Ok(SimOut::Entries(out));
            }
            SimOp::Exists(path) => {
                let p = norm(&path);
                return Ok(SimOut::Flag(self.files.has(&p) || self.dirs.has(&p)));
            }
            SimOp::MakeDirAll(path) => {
                self.eintr(&path)?;
                self.edge()?;
                self.meta_fault(&path)?;
                self.make_dirs(&path)?;
                self.edge_done()?;
            }
            SimOp::Open { path, how } => {
                self.eintr(&path)?;
                let mutates = !matches!(how, OpenHow::Read | OpenHow::ReadWrite);
                if mutates {
                    self.edge()?;
                }
                self.meta_fault(&path)?;
                let raw = self.open(&path, how)?;
                if mutates {
                    self.edge_done()?;
                }
                return Ok(SimOut::Fd(raw));
            }
            SimOp::ReadAt { fd, at, len } => {
                let d = self.fd(fd)?.clone();
                if d.dir {
                    return Err(io_error(IoKind::IsDir, &d.path));
                }
                if matches!(d.how, OpenHow::Truncate | OpenHow::CreateNew) || at > MAX_FILE_LEN {
                    return Err(invalid(&d.path));
                }
                self.eintr(&d.path)?;
                self.read_fault(&d.path)?;
                let all = self.bytes.get(&d.id).ok_or_else(|| invalid(""))?;
                let from = at.min(all.len() as u64) as usize;
                let to = from + len.min((all.len() - from) as u64) as usize;
                return Ok(SimOut::Bytes(all[from..to].to_vec()));
            }
            SimOp::WriteAt { fd, at, bytes } => {
                let d = self.fd(fd)?.clone();
                if d.dir {
                    return Err(io_error(IoKind::IsDir, &d.path));
                }
                if d.how == OpenHow::Read {
                    return Err(io_of(libc::EBADF, &d.path));
                }
                self.write_to(&d, at, &bytes, changed)?;
            }
            SimOp::WriteFd { fd, bytes } => {
                let d = self.writer(fd)?;
                let ops = self.write_ops;
                let got = self.write_to(&d, d.pos, &bytes, changed);
                // A write that was attempted moves the position even when cut short.
                if self.write_ops != ops {
                    let short = self.write_ops == self.faults.short_write_at;
                    let n = if short { bytes.len() / 2 } else { bytes.len() } as u64;
                    if let Some(open) = &mut self.fds[(fd - 3) as usize] {
                        open.pos = d.pos + n;
                    }
                }
                got?;
            }
            SimOp::Sync(fd) => self.sync(fd, changed)?,
            SimOp::Lock { fd, how } => self.lock(fd, how)?,
            SimOp::StatFd(fd) => {
                let d = self.fd(fd)?.clone();
                self.eintr(&d.path)?;
                self.meta_fault(&d.path)?;
                let stat = if d.dir {
                    stat_of(FileKind::Dir, 0, d.id, 1)
                } else {
                    stat_of(FileKind::File, self.len_of(d.id)?, d.id, self.links(d.id))
                };
                return Ok(SimOut::Meta(stat));
            }
            SimOp::Truncate { fd, len } => {
                let d = self.writer(fd)?;
                let cur = self.len_of(d.id)?;
                self.eintr(&d.path)?;
                self.edge()?;
                self.fault(&d.path, cur, len)?;
                if len > MAX_FILE_LEN {
                    return Err(invalid(&d.path));
                }
                self.bytes.entry(d.id).or_default().resize(len as usize, 0);
                self.edge_done()?;
            }
            SimOp::Close(fd) => {
                self.fd(fd)?;
                let slot = (fd - 3) as usize;
                self.fds[slot] = None;
                self.ranges.retain(|r| r.slot != slot);
                self.free.push(slot);
                self.prune();
            }
        }
        Ok(SimOut::Done)
    }

    fn write_to(
        &mut self,
        d: &Open,
        at: u64,
        bytes: &[u8],
        changed: &mut bool,
    ) -> Result<(), IoError> {
        let n = bytes.len() as u64;
        if at > MAX_FILE_LEN || n > MAX_FILE_LEN - at {
            return Err(invalid(&d.path));
        }
        let cur = self.len_of(d.id)?;
        self.eintr(&d.path)?;
        self.edge()?;
        let size = if n == 0 { cur } else { cur.max(at + n) };
        self.fault(&d.path, cur, size)?;
        if n > 0 {
            let (short, applied) = self.put(d.id, at, bytes);
            if short {
                *changed |= applied;
                if applied {
                    self.edge_done()?;
                }
                return Err(io_of(libc::EIO, &d.path));
            }
        }
        self.edge_done()
    }
}

fn stat_of(kind: FileKind, len: u64, id: u64, nlink: u64) -> Stat {
    Stat::new(kind, len, nlink, 0o644, Some(FileId { dev: 0, ino: id }))
}

pub fn sim_fs_run(fs: &mut SimFs, op: &SimOp) -> Result<SimOut, IoError> {
    let edges = fs.edges;
    let mut changed = false;
    let got = fs.run(op.clone(), &mut changed);
    // A failed call that changed nothing is no edge.
    if got.is_err() && !fs.cut_hit && !changed {
        fs.edges = edges;
    }
    got
}

/// A power loss drawn from `seed`.
pub fn sim_fs_crash(fs: &mut SimFs, seed: u64) {
    let mut r = seed;
    crash(fs, &mut |n| {
        // `cut` takes the current word for its first draw, then steps.
        match n {
            Draw::Step(n) => {
                r = step(r);
                r % n
            }
            Draw::File(base, cur, tear) => {
                r = step(r);
                let mut st = r;
                let out = cut(base, cur, tear, &mut |n| {
                    let v = st;
                    st = step(st);
                    v % n
                });
                *base = out;
                0
            }
        }
    });
}

/// A power loss drawn from `t`. Choice 0 drops a name and keeps durable bytes.
pub fn sim_fs_crash_from(fs: &mut SimFs, t: &mut Tape) {
    crash(fs, &mut |n| match n {
        Draw::Step(n) => t.pick(n),
        Draw::File(base, cur, tear) => {
            let out = cut(base, cur, tear, &mut |n| t.pick(n));
            *base = out;
            0
        }
    });
}

enum Draw<'a> {
    Step(u64),
    File(&'a mut Vec<u8>, &'a [u8], bool),
}

fn crash(fs: &mut SimFs, draw: &mut dyn FnMut(Draw<'_>) -> u64) {
    assert!(
        !fs.unlanded_move,
        "a crash after this kind of rename is not simulated"
    );
    let dirs: Vec<String> = fs.dirs.0.iter().map(|(d, _)| d.clone()).collect();
    for d in dirs {
        if draw(Draw::Step(2)) == 1 {
            fs.sync_dir(&d);
        }
    }
    let tear = fs.faults.subsector_tear;
    let mut disk = std::mem::take(&mut fs.disk);
    for (k, name) in &mut disk.0 {
        let live = match fs.files.get(k) {
            Some(id) if *id == name.id => Some(name.id),
            _ => fs.name_of(name.id).map(|_| name.id),
        };
        if let Some(cur) = live.and_then(|id| fs.bytes.get(&id))
            && *cur != name.bytes
        {
            draw(Draw::File(&mut name.bytes, cur, tear));
        }
    }
    fs.files.0 = disk.0.iter().map(|(k, d)| (k.clone(), d.id)).collect();
    fs.synced = disk
        .0
        .iter()
        .map(|(_, d)| (d.id, d.bytes.clone()))
        .collect();
    fs.bytes.clone_from(&fs.synced);
    fs.disk = disk;
    fs.dirs = fs.disk_dirs.clone();
    fs.moves.clear();
    fs.fds.clear();
    fs.free.clear();
    fs.ranges.clear();
}

fn at_or_zero(b: &[u8], i: usize) -> u8 {
    b.get(i).copied().unwrap_or(0)
}

fn first_diff(base: &[u8], cur: &[u8], lo: usize, hi: usize) -> usize {
    (lo..hi)
        .find(|&i| at_or_zero(base, i) != at_or_zero(cur, i))
        .unwrap_or(hi)
}

fn append(out: &mut Vec<u8>, src: &[u8], lo: usize, hi: usize) {
    out.extend((lo..hi).map(|i| at_or_zero(src, i)));
}

/// What a crash leaves of a file flushed as `base` and written since as `cur`.
fn cut(base: &[u8], cur: &[u8], tear: bool, pick: &mut dyn FnMut(u64) -> u64) -> Vec<u8> {
    let modes = 4 + u64::from(tear) + u64::from(cur.len() > base.len());
    match pick(modes) {
        0 => base.to_vec(),
        1 => cur.to_vec(),
        2 => {
            // A prefix of the new bytes over the old tail.
            let p = first_diff(base, cur, 0, base.len().min(cur.len()));
            let k = p + pick((cur.len() - p + 1) as u64) as usize;
            let mut out = cur[..k].to_vec();
            out.extend_from_slice(base.get(k..).unwrap_or_default());
            out
        }
        3 => {
            // Any subset of the changed sectors.
            let same = base.len() == cur.len() || base.is_empty();
            let len = if same || pick(2) == 1 {
                cur.len()
            } else {
                base.len()
            };
            let scan = len.min(cur.len());
            let mut out = Vec::new();
            for lo in (0..len).step_by(SECTOR) {
                let hi = (lo + SECTOR).min(len);
                let end = hi.min(scan);
                let take = lo < end && first_diff(base, cur, lo, end) < end && pick(2) == 1;
                if !take {
                    append(&mut out, base, lo, hi);
                } else if cur.len() < hi && cur.len() < base.len() {
                    let mid = cur.len().max(lo);
                    append(&mut out, cur, lo, mid);
                    append(&mut out, base, mid, hi);
                } else {
                    append(&mut out, cur, lo, hi);
                }
            }
            out
        }
        4 if tear => {
            // One changed sector, torn inside.
            let changed: Vec<usize> = (0..cur.len())
                .step_by(SECTOR)
                .filter(|&lo| {
                    let hi = (lo + SECTOR).min(cur.len());
                    first_diff(base, cur, lo, hi) < hi
                })
                .collect();
            if changed.is_empty() {
                return base.to_vec();
            }
            let lo = changed[pick(changed.len() as u64) as usize];
            let hi = (lo + SECTOR).min(cur.len());
            let first = first_diff(base, cur, lo, hi);
            let span = hi - first;
            let at = if span > 1 {
                first + 1 + pick(span as u64 - 1) as usize
            } else {
                hi
            };
            let mut out = Vec::new();
            append(&mut out, base, 0, lo);
            append(&mut out, cur, lo, at);
            append(&mut out, base, at, base.len().max(cur.len()));
            out
        }
        _ => {
            // The new length arrived without the new bytes.
            let mut out = base.to_vec();
            out.resize(cur.len().max(base.len()), 0);
            out
        }
    }
}

pub fn sim_fs_faults_from(t: &mut Tape, max_eio_op: u64, max_space: u64) -> SimFsFaults {
    let eio_at = if max_eio_op == 0 {
        0
    } else {
        t.pick(max_eio_op + 1)
    };
    let space = if max_space == 0 {
        0
    } else {
        t.pick(max_space + 1)
    };
    SimFsFaults {
        eio_at,
        space,
        ..SimFsFaults::default()
    }
}

/// The disk [`SimFsLayer`] writes through (`std.sim.Disk`).
pub trait Disk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError>;
    fn crash(&self, seed: u64);
    fn crash_from(&self, t: &mut Tape);
    fn faults(&self, f: SimFsFaults);
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64);
}

pub static DISK: Service<dyn Disk> = Service::new();
pub static CUT_SWEEP_TARGET: Service<dyn CutSweepTarget> = Service::new();

fn disk() -> layers::Active<dyn Disk> {
    layers::active(&DISK).expect("a simulated disk is provided")
}

fn ask(op: SimOp) -> Result<SimOut, IoError> {
    disk().run(&op)
}

/// A fresh disk. It outlives the file systems provided over it, as a disk
/// outlives a process.
#[derive(Debug)]
pub struct SimDisk(RefCell<SimFs>);

impl SimDisk {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self(RefCell::new(sim_fs(SimFsFaults::default()))))
    }
}

impl Disk for SimDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        sim_fs_run(&mut self.0.borrow_mut(), op)
    }
    fn crash(&self, seed: u64) {
        sim_fs_crash(&mut self.0.borrow_mut(), seed);
    }
    fn crash_from(&self, t: &mut Tape) {
        sim_fs_crash_from(&mut self.0.borrow_mut(), t);
    }
    fn faults(&self, f: SimFsFaults) {
        let mut m = self.0.borrow_mut();
        if f.eintr_mask != m.faults.eintr_mask {
            m.eintr_ops = 0;
        }
        m.faults = f;
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        self.faults(sim_fs_faults_from(t, max_eio_op, max_space));
    }
}

/// `std.sys.SimFs`: every file call answered by the provided [`Disk`].
#[derive(Debug)]
pub struct SimFsLayer;

impl SimFsLayer {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self)
    }
}

fn bytes_out(out: SimOut) -> Result<Vec<u8>, IoError> {
    if let SimOut::Bytes(bytes) = out {
        Ok(bytes)
    } else {
        Err(invalid(""))
    }
}

fn meta_out(out: SimOut) -> Result<Stat, IoError> {
    if let SimOut::Meta(stat) = out {
        Ok(stat)
    } else {
        Err(invalid(""))
    }
}

fn fd_out(out: SimOut) -> Result<Fd, IoError> {
    if let SimOut::Fd(raw) = out {
        Ok(Fd(raw))
    } else {
        Err(invalid(""))
    }
}

impl FsLayer for SimFsLayer {
    fn native(&self) -> bool {
        false
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        fd_out(ask(SimOp::Open {
            path: path.to_string(),
            how,
        })?)
    }
    fn open_mode_os(&self, path: &str, how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        self.open(path, how)
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        ask(SimOp::Close(fd.0)).map(drop)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        meta_out(ask(SimOp::Stat(path.to_string()))?)
    }
    fn stat_follow_os(&self, path: &str) -> Result<Stat, IoError> {
        self.stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        meta_out(ask(SimOp::StatFd(fd.0))?)
    }
    fn read_at(&self, fd: Fd, at: u64, n: u64, dst: &mut Bytes) -> Result<u64, IoError> {
        let bytes = bytes_out(ask(SimOp::ReadAt {
            fd: fd.0,
            at,
            len: n,
        })?)?;
        dst.extend_from_slice(&bytes);
        Ok(bytes.len() as u64)
    }
    fn write_at(&self, fd: Fd, at: u64, src: &[u8]) -> Result<u64, IoError> {
        ask(SimOp::WriteAt {
            fd: fd.0,
            at,
            bytes: src.to_vec(),
        })?;
        Ok(src.len() as u64)
    }
    fn write_all(&self, fd: Fd, src: &[u8]) -> Result<(), IoError> {
        ask(SimOp::WriteFd {
            fd: fd.0,
            bytes: src.to_vec(),
        })
        .map(drop)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        ask(SimOp::Truncate { fd: fd.0, len }).map(drop)
    }
    fn sync(&self, fd: Fd, _how: SyncMode) -> Result<(), IoError> {
        ask(SimOp::Sync(fd.0)).map(drop)
    }
    fn sync_dir_os(&self, dir: &str) -> Result<(), IoError> {
        let dir = if dir.is_empty() { "." } else { dir };
        if self.stat(dir)?.kind != FileKind::Dir {
            return Err(io_error(IoKind::NotDir, dir));
        }
        let fd = self.open(dir, OpenHow::Read)?;
        let got = self.sync(fd, SyncMode::Stable);
        let _ = self.close(fd);
        got
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        ask(SimOp::Lock { fd: fd.0, how }).map(drop)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        ask(SimOp::Remove(path.to_string())).map(drop)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        ask(SimOp::Rename {
            from: from.to_string(),
            to: to.to_string(),
        })
        .map(drop)
    }
    fn link_os(&self, from: &str, to: &str) -> Result<(), IoError> {
        ask(SimOp::Link {
            from: from.to_string(),
            to: to.to_string(),
        })
        .map(drop)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        match ask(SimOp::Exists(path.to_string()))? {
            SimOut::Flag(yes) => Ok(yes),
            _ => Err(invalid("")),
        }
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        bytes_out(ask(SimOp::Read(path.to_string()))?)
    }
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        ask(SimOp::Write {
            path: path.to_string(),
            bytes: bytes.to_vec(),
        })
        .map(drop)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        ask(SimOp::MakeDirAll(path.to_string())).map(drop)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        match ask(SimOp::List(dir.to_string()))? {
            SimOut::Entries(entries) => Ok(entries),
            _ => Err(invalid("")),
        }
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (0, 0)
    }
    /// Blood answers a private copy here, which its engine refuses as not live.
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(io_of(libc::ENOSYS, ""))
    }
}

/// What one cut sweep drives.
pub trait CutSweepTarget {
    fn setup(&self) -> Result<(), IoError>;
    fn run(&self) -> Result<(), IoError>;
    fn verify(&self) -> Result<bool, IoError>;
}

#[derive(Clone, Copy, Debug)]
pub struct CutSweep {
    pub edges: u64,
    pub checks: u64,
    pub passed: bool,
    pub baseline_ok: bool,
    pub first_bad_at: u64,
    pub first_bad_before: bool,
}

impl CutSweep {
    pub fn passed(self) -> bool {
        self.passed
    }
    pub fn edges(self) -> u64 {
        self.edges
    }
    pub fn checks(self) -> u64 {
        self.checks
    }
    pub fn baseline(self) -> bool {
        self.baseline_ok
    }
    /// The first change whose recovery failed, and whether the cut came
    /// before it. `(0, true)` is a crash after the whole run.
    pub fn first_bad(self) -> (u64, bool) {
        (self.first_bad_at, self.first_bad_before)
    }
}

/// Cut `run` before and after every change it makes to the disk, crash with
/// every seed, and check the recovery.
pub fn sim_fs_cut_sweep() -> Result<CutSweep, IoError> {
    let target = || layers::active(&CUT_SWEEP_TARGET).expect("a cut sweep target is provided");
    let start = |at, before| -> Result<(), IoError> {
        ask(SimOp::Reset)?;
        target().setup()?;
        ask(SimOp::Cut { at, before }).map(drop)
    };
    let state = || match ask(SimOp::CutState)? {
        SimOut::Cut { edges, hit } => Ok((edges, hit)),
        _ => Err(invalid("")),
    };
    let recovers = |seed| -> Result<bool, IoError> {
        ask(SimOp::CutCrash(seed))?;
        Ok(target().verify().unwrap_or(false))
    };
    let mut s = CutSweep {
        edges: 0,
        checks: 0,
        passed: false,
        baseline_ok: false,
        first_bad_at: 0,
        first_bad_before: false,
    };
    start(0, false)?;
    if target().run().is_err() {
        return Ok(s);
    }
    s.baseline_ok = true;
    s.edges = state()?.0;
    let mut bad = None;
    for seed in 0..CUT_CRASH_SEEDS {
        s.checks += 1;
        start(0, false)?;
        if target().run().is_err() || !recovers(seed)? {
            bad.get_or_insert((0, true));
        }
    }
    for k in 1..=s.edges {
        for before in [true, false] {
            for seed in 0..CUT_CRASH_SEEDS {
                s.checks += 1;
                start(k, before)?;
                let _ = target().run();
                if !state()?.1 || !recovers(seed)? {
                    bad.get_or_insert((k, before));
                }
            }
        }
    }
    s.passed = bad.is_none();
    (s.first_bad_at, s.first_bad_before) = bad.unwrap_or((0, false));
    Ok(s)
}
