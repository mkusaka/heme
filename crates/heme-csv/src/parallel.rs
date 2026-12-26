//! `--jobs`: independent parts of one file, each proved to start and end at a
//! record boundary. Every failure falls back to the serial reader, which then
//! also reports errors with exact positions.
use crate::cli::Options;
use crate::number::Moments;
use crate::parse::{Dialect, Step, step};
use crate::sidecar::Sidecar;
use crate::sinks::{Count, Offsets, Sink, Stats};
use crate::stream::{Pieces, Source, Stream};
use std::fs::File;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;

/// Smaller parts do not repay a thread.
const MIN_PART: u64 = 1 << 16;
const SAMPLE: usize = MIN_PART as usize / 4;

type Part = (u64, u64);

/// Prefers a line break followed by a complete record of the usual width. Only
/// a guess: the part before it still has to end exactly there.
fn likely_cut(data: &[u8], d: &Dialect, width: usize) -> Option<usize> {
    let strict = Dialect { strict: true, ..*d };
    let (mut first, mut at, mut spans) = (None, 0, vec![]);
    for _ in 0..16 {
        let Some(p) = memchr::memchr(b'\n', &data[at..]) else {
            break;
        };
        at += p + 1;
        if first.is_none() {
            if memchr::memchr(d.quote, data).is_none() {
                return Some(at);
            }
            first = Some(at);
        }
        if let Ok(Step::Record { .. }) = step(data, at, &strict, 1, false, &mut spans)
            && spans.len() == width
        {
            return Some(at);
        }
    }
    first
}

fn sample(file: &File, from: u64, len: u64, width: usize, o: &Options) -> Option<Vec<Part>> {
    let jobs = o.jobs as u64;
    if len < from || len - from < jobs * MIN_PART {
        return None;
    }
    let (mut parts, mut start) = (vec![], from);
    let mut data = vec![0; SAMPLE];
    for i in 1..jobs {
        let at = from + i * ((len - from) / jobs);
        file.read_exact_at(&mut data, at).ok()?;
        let end = at + likely_cut(&data, &o.dialect, width)? as u64;
        parts.push((start, end));
        start = end;
    }
    parts.push((start, len));
    Some(parts)
}

/// Parts at checkpoints of a fresh sidecar.
fn indexed(file: &File, path: &Path, from: u64, len: u64, o: &Options) -> Option<Vec<Part>> {
    let offsets = Sidecar::load(file, path, o)?.offsets;
    let (jobs, n) = (o.jobs, offsets.len());
    if n < jobs || offsets[0] > from {
        return None;
    }
    let (mut parts, mut start) = (vec![], from);
    for i in 1..jobs {
        let end = offsets[i * n / jobs];
        if end <= start || end >= len {
            return None;
        }
        parts.push((start, end));
        start = end;
    }
    parts.push((start, len));
    Some(parts)
}

/// Runs one sink per part; `None` if any part is not a whole number of records.
fn run<S: Sink + Send>(
    file: &File,
    len: u64,
    parts: &[Part],
    o: &Options,
    make: impl Fn(usize) -> S + Sync,
) -> Option<Vec<S>> {
    let work = |i: usize| {
        let (at, end) = parts[i];
        let mut pieces = Pieces::new(Source::Range {
            file: file.try_clone().ok()?,
            at,
            end,
        });
        let mut sink = make(i);
        let mut stream = Stream::at(o.dialect, None, at, 1);
        while !pieces.eof {
            stream
                .feed(pieces.next(false).ok()?, false, &mut sink)
                .ok()?;
        }
        if !stream.idle() {
            if end != len {
                return None;
            }
            stream.feed(&[], true, &mut sink).ok()?;
        }
        (stream.offset == end).then_some(sink)
    };
    std::thread::scope(|s| {
        let work = &work;
        let threads: Vec<_> = (0..parts.len()).map(|i| s.spawn(move || work(i))).collect();
        threads.into_iter().map(|t| t.join().ok()?).collect()
    })
}

/// Whether `file` still looks the way it did.
fn stamp(file: &File) -> Option<(u64, i64, i64, i64, i64)> {
    let m = file.metadata().ok()?;
    Some((
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec(),
    ))
}

/// Where the serial reader stopped, and what it knows about the file.
pub struct Rest<'a> {
    pub file: &'a File,
    pub path: &'a Path,
    pub from: u64,
    pub width: usize,
}

impl Rest<'_> {
    fn parts<S: Sink + Send>(
        &self,
        o: &Options,
        make: impl Fn(usize) -> S + Sync,
    ) -> Option<Vec<S>> {
        let meta = self
            .file
            .metadata()
            .ok()
            .filter(std::fs::Metadata::is_file)?;
        let len = meta.len();
        if len <= self.from || len - self.from < o.jobs as u64 * MIN_PART {
            return None;
        }
        let before = stamp(self.file)?;
        let parts = indexed(self.file, self.path, self.from, len, o)
            .or_else(|| sample(self.file, self.from, len, self.width, o))?;
        let done = run(self.file, len, &parts, o, make)?;
        (stamp(self.file)? == before).then_some(done)
    }

    pub fn count(&self, o: &Options) -> Option<u64> {
        let done = self.parts(o, |_| Count(0))?;
        Some(done.iter().map(|c| c.0).sum())
    }

    /// Merges in file order, which the last bits of the result depend on.
    pub fn stats(&self, o: &Options, column: usize, values: &mut Moments) -> bool {
        let make = |_| Stats::new(column, o.dialect.quote, Moments::default());
        let Some(done) = self.parts(o, make) else {
            return false;
        };
        done.iter().for_each(|s| values.merge(&s.values));
        true
    }
}

/// Checkpoint offsets of all records from `from` on. Two passes: the first
/// finds each part's record number.
pub fn offsets(
    file: &File,
    len: u64,
    from: u64,
    width: usize,
    stride: u64,
    max: u64,
    o: &Options,
) -> Option<Offsets> {
    let parts = sample(file, from, len, width, o)?;
    let counts = run(file, len, &parts, o, |_| Count(0))?;
    let mut total = 0;
    let bases: Vec<u64> = counts
        .iter()
        .map(|c| {
            total += c.0;
            total - c.0
        })
        .collect();
    let mut offsets = vec![];
    // An oversized index is refused by the caller; do not build it.
    if total.div_ceil(stride) <= max {
        let done = run(file, len, &parts, o, |i| Offsets {
            stride,
            rows: bases[i],
            offsets: vec![],
        })?;
        offsets = done.into_iter().flat_map(|s| s.offsets).collect();
    }
    Some(Offsets {
        stride,
        rows: total,
        offsets,
    })
}
