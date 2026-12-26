//! Sorted runs on disk and the k-way merge that `-m` shares with them.
use crate::cli::{Fault, Options, Res, shown};
use crate::compare::{cmp_keys, cmp_records};
use crate::io::{Input, Sink, Temps, is_stdin, reason};
use crate::radix::{Primary, primary, sort};
use crate::{engine, sys};
use std::path::PathBuf;

/// Ceiling for the bytes and index of one in-memory run.
pub const MAX_RUN: usize = 512 << 20;
const READ: usize = 1 << 18;
/// The least room for a read into the window of a merge input, `READ_SPARE` of Blood.
const SPARE: usize = 4_096;

/// The memory budget of one run. `per_line` charges the index; with `-S` it is
/// GNU's larger allowance, which decides when a sort starts to spill.
#[derive(Clone, Copy)]
pub struct Limits {
    pub work: usize,
    pub per_line: usize,
    pub workers: usize,
}

impl Limits {
    pub fn new(o: &Options, workers: usize) -> Limits {
        let (mut work, mut per_line) = (MAX_RUN as u64, 32);
        if o.buffer != 0 {
            let levels = 1 + u64::from(workers.next_power_of_two().trailing_zeros());
            per_line = if workers <= 1 { 48 } else { 32 * levels };
            let bytes = o.buffer.min(MAX_RUN as u64).max(34 * o.batch as u64);
            // GNU rounds up to a line boundary and reserves room to notice EOF.
            let aligned = bytes + 32 - bytes % 32;
            work = if aligned <= per_line + 2 {
                per_line + 1
            } else {
                (aligned - per_line - 2).min(MAX_RUN as u64)
            };
        }
        Limits {
            work: work as usize,
            per_line: per_line as usize,
            // Small runs do not repay waking the pool.
            workers: if work < 8 << 20 { 1 } else { workers },
        }
    }
}

/// Merge inputs in rank order, each with a level: how often it was merged.
struct Runs<'a> {
    o: &'a Options,
    temps: &'a mut Temps,
    files: Vec<(PathBuf, u32)>,
}

/// Sorts any inputs, spilling runs that exceed the budget.
pub fn sort_stream(o: &Options, limits: Limits, sink: &mut Sink) -> Res<()> {
    let mut runs = Runs {
        o,
        temps: &mut Temps::new(o),
        files: vec![],
    };
    let delim = o.delim();
    let stdin = [PathBuf::from("-")];
    let files = if o.files.is_empty() {
        &stdin
    } else {
        &o.files[..]
    };
    let mut buf: Vec<u8> = Vec::new();
    // Records that end in `buf`.
    let mut lines = 0;
    for path in files {
        let mut input = Input::open(path).map_err(|e| cannot_read(path, &e))?;
        loop {
            let from = buf.len();
            if input.read(&mut buf, READ)? == 0 {
                break;
            }
            lines += memchr::memchr_iter(delim, &buf[from..]).count();
            spill(&mut runs, &mut buf, &mut lines, limits)?;
        }
        if buf.last().is_some_and(|b| *b != delim) {
            buf.push(delim);
            lines += 1;
            spill(&mut runs, &mut buf, &mut lines, limits)?;
        }
    }
    sys::check_signals()?;
    if runs.files.is_empty() {
        return write_run(&buf, o, limits, sink);
    }
    if !buf.is_empty() {
        runs.push(&buf, limits)?;
    }
    drop(buf);
    runs.finish(sink)
}

fn cannot_read(path: &std::path::Path, e: &std::io::Error) -> Fault {
    Fault::Io(format!("cannot read: {}: {}", shown(path), reason(e)))
}

/// Writes full runs out of `buf`, leaving what still fits the budget.
fn spill(runs: &mut Runs, buf: &mut Vec<u8>, lines: &mut usize, limits: Limits) -> Res<()> {
    let delim = runs.o.delim();
    while buf.len() + *lines * limits.per_line > limits.work {
        // The excess is at most one read, so look for the cut from the end. A
        // run must accept at least one record, however long.
        let (mut cut, mut cut_lines) = (memchr::memrchr(delim, buf).map_or(0, |p| p + 1), *lines);
        while cut_lines > 1 && cut + cut_lines * limits.per_line > limits.work {
            cut = memchr::memrchr(delim, &buf[..cut - 1]).map_or(0, |p| p + 1);
            cut_lines -= 1;
        }
        // Keep the only complete run, or the only partial record, in memory.
        if cut == 0 || cut == buf.len() {
            break;
        }
        runs.push(&buf[..cut], limits)?;
        buf.drain(..cut);
        *lines -= cut_lines;
    }
    Ok(())
}

fn write_run(data: &[u8], o: &Options, limits: Limits, sink: &mut Sink) -> Res<()> {
    // Only a run holding a single huge record can exceed 32-bit offsets.
    if data.len() > MAX_RUN {
        return sink.write(data);
    }
    let sorted = sort(data, o, limits.workers, usize::MAX).expect("no row limit");
    engine::emit(data, &sorted, o, sink)
}

impl Runs<'_> {
    fn push(&mut self, data: &[u8], limits: Limits) -> Res<()> {
        sys::check_signals()?;
        let (path, mut sink) = self.temps.create()?;
        write_run(data, self.o, limits, &mut sink)?;
        sink.finish()?;
        self.files.push((path, 0));
        // Very long streams: carry full groups of equal level, like digits, so
        // that neither the number of files nor the copying grows out of hand.
        let batch = self.o.batch;
        if self.files.len() < 256 {
            return Ok(());
        }
        while self.files.len() >= batch {
            let tail = self.files.len() - batch;
            let level = self.files[tail].1;
            if self.files[tail..].iter().any(|f| f.1 != level) {
                break;
            }
            let merged = self.merge_group(tail, batch)?;
            self.files.push((merged, level + 1));
        }
        Ok(())
    }

    /// Merges and forgets `files[at..at + n]`.
    fn merge_group(&mut self, at: usize, n: usize) -> Res<PathBuf> {
        let (path, mut sink) = self.temps.create()?;
        let group: Vec<PathBuf> = self.files.drain(at..at + n).map(|f| f.0).collect();
        merge(&group, self.o, &mut sink)?;
        sink.finish()?;
        group.iter().for_each(|p| self.temps.remove(p));
        Ok(path)
    }

    /// Reduces the queue to one batch, merging no more than needed, then merges
    /// into `sink`. Groups are contiguous, so equal records keep their order.
    fn finish(mut self, sink: &mut Sink) -> Res<()> {
        let batch = self.o.batch;
        while self.files.len() > batch {
            let mut at = 0;
            while self.files.len() > batch && at + 1 < self.files.len() {
                let excess = self.files.len() - batch;
                let take = (self.files.len() - at).min(batch).min(excess + 1);
                let merged = self.merge_group(at, take)?;
                self.files.insert(at, (merged, 0));
                at += 1;
            }
        }
        let group: Vec<PathBuf> = self.files.drain(..).map(|f| f.0).collect();
        merge(&group, self.o, sink)
    }
}

/// `-m`: merges the inputs without sorting them.
pub fn merge_files(o: &Options, temps: &mut Temps, sink: &mut Sink) -> Res<()> {
    let mut files: Vec<_> = o.files.iter().map(|f| (f.clone(), 0)).collect();
    if files.is_empty() {
        files.push(("-".into(), 0));
    }
    Runs { o, temps, files }.finish(sink)
}

/// One merge input with its own refill window; `lo..hi` is the current record.
#[derive(Default)]
pub struct Reader {
    pub input: Option<Input>,
    pub buf: Vec<u8>,
    pub lo: usize,
    pub hi: usize,
    pub next: usize,
    pub window: usize,
}

impl Reader {
    fn line(&self) -> &[u8] {
        &self.buf[self.lo..self.hi]
    }

    /// Moves to the next record; false at the end of the input.
    #[inline]
    fn advance(&mut self, delim: u8) -> Res<bool> {
        self.lo = self.next;
        self.hi = crate::simd::find(&self.buf, self.lo, self.buf.len(), delim);
        if self.hi < self.buf.len() {
            self.next = self.hi + 1;
            return Ok(true);
        }
        self.refill(delim)
    }

    #[cold]
    fn refill(&mut self, delim: u8) -> Res<bool> {
        // The partial record moves at most once per refill, and only new bytes
        // are searched. A record wider than the window grows the buffer for as long as it
        // is there.
        if self.buf.capacity() > 2 * self.window && self.buf.len() - self.lo < self.window {
            let mut fresh = Vec::with_capacity(self.window);
            fresh.extend_from_slice(&self.buf[self.lo..]);
            self.buf = fresh;
        } else {
            self.buf.drain(..self.lo);
        }
        self.lo = 0;
        while let Some(input) = &mut self.input {
            let from = self.buf.len();
            let room = (self.buf.capacity() - from).max(SPARE);
            if input.read(&mut self.buf, room)? == 0 {
                self.input = None;
            } else if let Some(at) = memchr::memchr(delim, &self.buf[from..]) {
                self.hi = from + at;
                self.next = self.hi + 1;
                return Ok(true);
            }
        }
        self.hi = self.buf.len();
        self.next = self.hi;
        Ok(self.hi > 0)
    }
}

/// Whether input `a` comes before input `b`. `None` marks an exhausted input.
#[inline(always)]
pub fn beats(a: usize, b: usize, heads: &[Option<u64>], readers: &[Reader], o: &Options) -> bool {
    let (Some(x), Some(y)) = (heads[a], heads[b]) else {
        return heads[a].is_some() || heads[b].is_none() && a < b;
    };
    let order = (x.cmp(&y)).then_with(|| cmp_records(readers[a].line(), readers[b].line(), o));
    order.then(a.cmp(&b)).is_lt()
}

/// Merges `paths`; ties go to the earlier path.
fn merge(paths: &[PathBuf], o: &Options, sink: &mut Sink) -> Res<()> {
    let delim = o.delim();
    let window = match o.buffer {
        0 => READ,
        size => ((size as usize) / (paths.len() * 2)).clamp(4096, 1 << 16),
    };
    let plan: Primary = primary(o);
    let mut scratch = Vec::new();
    let mut word = |r: &Reader| plan.word(r.line(), &mut scratch);
    let mut readers = Vec::with_capacity(paths.len());
    let mut heads: Vec<Option<u64>> = Vec::with_capacity(paths.len());
    let mut stdin_taken = false;
    for path in paths {
        sys::check_signals()?;
        let repeated = is_stdin(path) && std::mem::replace(&mut stdin_taken, true);
        let mut reader = Reader {
            input: if repeated {
                None
            } else {
                Some(Input::open(path).map_err(|e| cannot_read(path, &e))?)
            },
            buf: Vec::with_capacity(if repeated { 0 } else { window }),
            window,
            ..Reader::default()
        };
        let live = reader.advance(delim)?;
        heads.push(live.then(|| word(&reader)));
        readers.push(reader);
    }
    // Loser tree: `tree[0]` is the winner, inner nodes hold the losers.
    let k = readers.len();
    let mut tree = vec![usize::MAX; k];
    for leaf in 0..k {
        let (mut cur, mut node) = (leaf, (leaf + k) / 2);
        while node > 0 {
            if tree[node] == usize::MAX {
                tree[node] = cur;
                break;
            }
            if beats(tree[node], cur, &heads, &readers, o) {
                std::mem::swap(&mut tree[node], &mut cur);
            }
            node /= 2;
        }
        if node == 0 {
            tree[0] = cur;
        }
    }
    let mut prev: Option<(u64, Vec<u8>)> = None;
    let mut steps = 0u32;
    loop {
        steps = steps.wrapping_add(1);
        if steps.is_multiple_of(1 << 16) {
            sys::check_signals()?;
        }
        let win = tree[0];
        let Some(head) = heads[win] else {
            return Ok(());
        };
        let r = &mut readers[win];
        let repeat = o.unique
            && prev
                .as_ref()
                .is_some_and(|(w, p)| *w == head && cmp_keys(p, r.line(), o, 0).is_eq());
        if !repeat {
            sink.write_line(&r.buf, r.lo, r.hi, delim)?;
            if o.unique {
                let (w, p) = prev.get_or_insert_default();
                *w = head;
                p.clear();
                p.extend_from_slice(r.line());
            }
        }
        let live = r.advance(delim)?;
        heads[win] = live.then(|| word(r));
        let (mut cur, mut node) = (win, (win + k) / 2);
        while node > 0 {
            if beats(tree[node], cur, &heads, &readers, o) {
                std::mem::swap(&mut tree[node], &mut cur);
            }
            node /= 2;
        }
        tree[0] = cur;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A partial record at the end of each window must not double the buffer, and a wide
    /// record only widens it while it is there.
    #[test]
    fn a_merge_input_keeps_the_size_of_its_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("in");
        let short = "seven b\n".repeat(20_000);
        let wide = "w".repeat(1_000_000);
        std::fs::write(&path, format!("{short}{wide}\nx{short}")).unwrap();
        let window = 65_536 + 3;
        let mut r = Reader {
            input: Some(Input::open(&path).unwrap()),
            buf: Vec::with_capacity(window),
            window,
            ..Reader::default()
        };
        for i in 0..40_001 {
            assert!(r.advance(b'\n').unwrap());
            if i == 20_000 {
                assert_eq!(r.line().len(), wide.len());
            } else {
                assert!(matches!(r.line(), b"seven b" | b"xseven b"), "record {i}");
            }
            if i < 20_000 {
                assert_eq!(r.buf.capacity(), window);
            }
        }
        assert_eq!(r.buf.capacity(), window);
        assert!(!r.advance(b'\n').unwrap());
    }
}
