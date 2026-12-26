//! Stats the entries of one huge directory on several threads.
//!
//! Before the walk forks, one worker would stat a flat directory of a million files alone. So the
//! directory's records are cut into segments that helper threads stat, and the results are used in
//! the order of the listing.
use super::worker::{Current, FastExclude, Found, Known, Worker};
use super::*;
use heme_walk::DirCursor;
use std::ffi::CStr;
use std::os::fd::RawFd;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const CHUNK: usize = 256 * 1024;
pub const MAX_THREADS: usize = 8;
const MIN_SLICE: usize = 32 * 1024;

/// Cuts a chunk of records into at most `want` slices. Returns where they start, and the end, or
/// `None` when a record is malformed.
pub fn slices(records: &[u8], want: usize) -> Option<Vec<usize>> {
    let filled = records.len();
    let mut cuts = vec![0];
    if want > 1 {
        let slice = (filled / want).max(MIN_SLICE);
        let mut target = slice;
        let mut at = 0;
        while at < filled {
            // Both systems keep the length of a record after its first 16 bytes.
            let len = records.get(at + 16..at + 18)?;
            let len = u16::from_ne_bytes([len[0], len[1]]) as usize;
            if len < 19 || len > filled - at {
                return None;
            }
            at += len;
            if at >= target && at < filled && cuts.len() < want {
                cuts.push(at);
                target += slice;
            }
        }
    }
    if cuts.last() != Some(&filled) {
        cuts.push(filled);
    }
    Some(cuts)
}

/// The directory as the threads take segments from it.
struct Source {
    cursor: DirCursor,
    buf: Vec<u8>,
    cuts: Vec<usize>,
    next: usize,
    issued: usize,
    done: bool,
    error: i32,
}

/// A segment and its place in the listing.
struct Segment {
    order: usize,
    records: Vec<u8>,
}

struct Scanned {
    segment: Segment,
    /// Where each name is, its type, and what is known about it.
    entries: Vec<(usize, usize, Option<Kind>, Known)>,
    error: i32,
}

impl Source {
    fn take(&mut self, dir: &DirFd, threads: usize) -> Option<Segment> {
        while !self.done && self.next + 1 >= self.cuts.len() {
            match self.cursor.read_chunk(dir, &mut self.buf, CHUNK) {
                Ok(false) => self.done = true,
                Err(e) => (self.done, self.error) = (true, e.0),
                Ok(true) => match slices(&self.buf[..self.cursor.chunk_bytes()], threads) {
                    Some(cuts) => (self.cuts, self.next) = (cuts, 0),
                    None => (self.done, self.error) = (true, libc::EINVAL),
                },
            }
        }
        let (from, to) = (*self.cuts.get(self.next)?, *self.cuts.get(self.next + 1)?);
        self.next += 1;
        self.issued += 1;
        Some(Segment {
            order: self.issued - 1,
            records: self.buf[from..to].to_vec(),
        })
    }
}

/// How many more segments may be in flight.
struct Permits {
    free: Mutex<Option<usize>>,
    ready: Condvar,
}

impl Permits {
    fn take(&self) -> bool {
        let mut free = lock(&self.free);
        loop {
            match &mut *free {
                None => return false,
                Some(0) => {}
                Some(n) => {
                    *n -= 1;
                    return true;
                }
            }
            free = self
                .ready
                .wait(free)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn try_take(&self) -> bool {
        match &mut *lock(&self.free) {
            None | Some(0) => false,
            Some(n) => {
                *n -= 1;
                true
            }
        }
    }

    fn give(&self, count: usize) {
        if let Some(n) = &mut *lock(&self.free) {
            *n += count;
        }
        self.ready.notify_all();
    }

    fn close(&self) {
        *lock(&self.free) = None;
        self.ready.notify_all();
    }
}

fn stat_all(dir: RawFd, rules: &[FastExclude], segment: Segment) -> Scanned {
    let records = &segment.records;
    let mut cursor = DirCursor::over(records.len(), 0);
    let mut entries = Vec::with_capacity(records.len() / 28 + 8);
    let error = loop {
        let e = match cursor.next_in_chunk(records) {
            Ok(Some(e)) => e,
            Ok(None) => break 0,
            Err(e) => break e.0,
        };
        let (from, to) = (e.name_off, e.name_off + e.name_len);
        let kind = Kind::of_dtype(e.dtype);
        let is_excluded = |k| FastExclude::matches(rules, &records[from..to], k == Kind::Dir);
        let known = if kind.is_some_and(is_excluded) {
            Known::Excluded
        } else {
            let name = CStr::from_bytes_with_nul(&records[from..=to]);
            Known::Stat(name.map_or(Err(libc::EINVAL), |n| sys::stat_at(dir, n, false)))
        };
        entries.push((from, to, kind, known));
    };
    Scanned {
        segment,
        entries,
        error,
    }
}

/// Reads the rest of a directory whose first chunk is in `buf`, cut at `cuts`.
pub fn run(
    worker: &mut Worker,
    dir: &DirFd,
    at: &mut Current,
    cursor: DirCursor,
    buf: &mut Vec<u8>,
    cuts: Vec<usize>,
    threads: usize,
) -> Result<(), i32> {
    let source = Mutex::new(Source {
        cursor,
        buf: std::mem::take(buf),
        cuts,
        next: 0,
        issued: 0,
        done: false,
        error: 0,
    });
    let permits = Permits {
        free: Mutex::new(Some(threads * 2)),
        ready: Condvar::new(),
    };
    let rules = worker.sh.fast.as_deref().unwrap_or(&[]);
    let (results, inbox) = channel();
    let error = std::thread::scope(|s| {
        for _ in 1..threads {
            let results = results.clone();
            s.spawn(|| help(dir, rules, &source, &permits, threads, results));
        }
        drop(results);
        let error = drain(worker, dir, at, rules, &source, &permits, threads, inbox);
        permits.close();
        error
    });
    let source = source.into_inner().unwrap_or_else(PoisonError::into_inner);
    *buf = source.buf;
    match if source.error != 0 {
        source.error
    } else {
        error
    } {
        0 => Ok(()),
        e => Err(e),
    }
}

fn help(
    dir: &DirFd,
    rules: &[FastExclude],
    source: &Mutex<Source>,
    permits: &Permits,
    threads: usize,
    results: Sender<Scanned>,
) {
    while permits.take() {
        let Some(segment) = lock(source).take(dir, threads) else {
            permits.close();
            return;
        };
        if results
            .send(stat_all(dir.as_raw_fd(), rules, segment))
            .is_err()
        {
            return;
        }
    }
}

/// Uses the results in order, and stats segments itself while none is ready.
#[expect(clippy::too_many_arguments)]
fn drain(
    worker: &mut Worker,
    dir: &DirFd,
    at: &mut Current,
    rules: &[FastExclude],
    source: &Mutex<Source>,
    permits: &Permits,
    threads: usize,
    inbox: Receiver<Scanned>,
) -> i32 {
    let mut waiting: Vec<Scanned> = vec![];
    let mut next = 0;
    let mut error = 0;
    loop {
        waiting.extend(inbox.try_iter());
        while let Some(i) = waiting.iter().position(|s| s.segment.order == next) {
            let s = waiting.swap_remove(i);
            for (from, to, kind, known) in s.entries {
                let name = CStr::from_bytes_with_nul(&s.segment.records[from..=to]);
                let found = Found {
                    name: name.unwrap_or_default(),
                    kind,
                    known,
                    flags: 0,
                };
                worker.entry(at, found);
            }
            if s.error != 0 {
                error = s.error;
            }
            next += 1;
            permits.give(1);
        }
        if permits.try_take() {
            match lock(source).take(dir, threads) {
                Some(segment) => {
                    waiting.push(stat_all(dir.as_raw_fd(), rules, segment));
                    continue;
                }
                None => permits.close(),
            }
        }
        let total = {
            let s = lock(source);
            s.done.then_some(s.issued)
        };
        if total == Some(next) {
            return error;
        }
        match inbox.recv() {
            Ok(s) => waiting.push(s),
            Err(_) if total.is_some() && waiting.is_empty() => return libc::EINTR,
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record with nothing but its length and a name.
    fn record(len: usize) -> Vec<u8> {
        let mut r = vec![b'x'; len];
        r[16..18].copy_from_slice(&(len as u16).to_ne_bytes());
        r
    }

    #[test]
    fn slices_start_at_records_and_cover_the_chunk() {
        let chunk: Vec<u8> = (0..6000).flat_map(|i| record(24 + i % 5 * 8)).collect();
        let starts: Vec<usize> = (0..6000)
            .scan(0, |at, i| Some(std::mem::replace(at, *at + 24 + i % 5 * 8)))
            .collect();
        for want in [1, 2, 4, 8] {
            let cuts = slices(&chunk, want).unwrap();
            assert_eq!((cuts[0], *cuts.last().unwrap()), (0, chunk.len()));
            assert!(cuts.len() <= want + 1 && cuts.is_sorted());
            let inner = &cuts[..cuts.len() - 1];
            assert!(inner.iter().all(|c| starts.binary_search(c).is_ok()));
        }
        // Too little for more than one thread.
        assert_eq!(slices(&chunk[..24], 8), Some(vec![0, 24]));
        let mut bad = chunk;
        bad[16..18].fill(0);
        assert_eq!(slices(&bad, 4), None);
    }

    #[test]
    fn threads_give_the_same_entries_in_the_same_order() {
        let t = tempfile::tempdir().unwrap();
        for i in 0..6000 {
            let name = t.path().join(format!("a-rather-long-name-{i:05}.txt"));
            std::fs::write(name, vec![b'x'; i % 97]).unwrap();
        }
        std::fs::create_dir(t.path().join("sub")).unwrap();
        let root = std::os::unix::ffi::OsStrExt::as_bytes(t.path().as_os_str());
        let opts = Opts {
            excludes: vec![Glob::parse("*7.txt")],
            ..Opts::default()
        };
        let list = |threads| {
            let sh = Shared {
                opts: &opts,
                progress: None,
                root_dev: 0,
                kern_dev: None,
                fast: FastExclude::compile(&opts.excludes),
            };
            let mut worker = Worker::new(&sh, 0);
            let dir = sys::open_dir(root, false).unwrap();
            let job = DirJob::root(root, 0, 0, false);
            let mut at = Current::new(&job, &dir);
            worker.list_records(&dir, &mut at, threads).unwrap();
            let entry = |e: &Entry| (e.name_off, e.flags, e.asize, e.dsize);
            let entries: Vec<_> = worker.out.entries.iter().map(entry).collect();
            (worker.out.names, entries)
        };
        let one = list(1);
        assert_eq!(one.1.len(), 6001);
        assert_eq!(
            one.1
                .iter()
                .filter(|e| Flags(e.1).excl() == Excl::Pattern)
                .count(),
            600
        );
        for threads in [2, 5, 8] {
            assert!(list(threads) == one, "{threads} threads");
        }
    }
}
