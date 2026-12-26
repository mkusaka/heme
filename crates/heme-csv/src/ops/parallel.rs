//! `--jobs`: independent stripes of one file, each proved to start and end at
//! a record boundary. Every failure falls back to the serial reader, which then
//! also reports errors with exact positions.
use super::moments::Moments;
use super::stats::Stats;
use super::stream::{Active, CHUNK, StreamState};
use crate::cli::Opts;
use crate::host::{IndexJob, retry};
use crate::index::{self, ChunkIndexer, MAX_CHECKPOINTS, checkpoints_for, stamp_of};
use heme_csv::{self as csv, NoopSink, Options, StreamReader, StreamStep};
use std::fs::{File, Metadata};
use std::os::unix::fs::FileExt;
use std::path::Path;

/// Smaller stripes do not repay a thread.
const MIN_STRIPE: usize = 1 << 16;
const SAMPLE: usize = MIN_STRIPE / 4;

/// A byte range.
pub type Stripe = (usize, usize);

/// Prefers a line break followed by a complete record of the usual width. Only
/// a guess: the stripe before it still has to end exactly there.
fn likely_cut(data: &[u8], o: &Options, width: usize) -> Option<usize> {
    let strict = Options {
        strict_quotes: true,
        ..*o
    };
    let (mut first, mut at) = (None, 0);
    for _ in 0..16 {
        let Some(p) = memchr::memchr(b'\n', &data[at..]) else {
            break;
        };
        at += p + 1;
        if first.is_none() {
            if memchr::memchr(o.quote, data).is_none() {
                return Some(at);
            }
            first = Some(at);
        }
        let mut reader = StreamReader::with_capacity(strict, 0);
        reader.feed(&data[at..]);
        if let Ok(StreamStep::Row(row)) = reader.scan_row(&mut NoopSink)
            && row.fields == width
        {
            return Some(at);
        }
    }
    first
}

/// Guesses `jobs` stripes of `from..len`.
fn sample_stripes(
    file: &File,
    (from, len): Stripe,
    jobs: usize,
    o: &Options,
    width: usize,
) -> Option<Vec<Stripe>> {
    let (mut stripes, mut start) = (vec![], from);
    let mut data = vec![0; SAMPLE];
    for i in 1..jobs {
        let at = from + i * ((len - from) / jobs);
        let got = retry(|| file.read_at(&mut data, at as u64)).ok()?;
        let end = at + likely_cut(&data[..got], o, width)?;
        stripes.push((start, end));
        start = end;
    }
    stripes.push((start, len));
    Some(stripes)
}

/// Stripes at the checkpoints of a fresh index.
fn indexed_stripes(file: &File, path: &Path, o: &Opts, (from, len): Stripe) -> Option<Vec<Stripe>> {
    let idx = index::load(file, path, o, index::source_stamp(file)?)?;
    let (jobs, n) = (o.jobs, idx.offsets.len());
    if n < jobs || idx.data_start > from {
        return None;
    }
    let (mut stripes, mut start) = (vec![], from);
    for i in 1..jobs {
        let end = idx.offsets[i * n / jobs];
        if end <= start || end >= len {
            return None;
        }
        stripes.push((start, end));
        start = end;
    }
    stripes.push((start, len));
    Some(stripes)
}

/// Runs `work` for every stripe on a thread of its own.
fn each<T: Send>(n: usize, work: impl Fn(usize) -> Option<T> + Sync) -> Option<Vec<T>> {
    std::thread::scope(|s| {
        let work = &work;
        let threads: Vec<_> = (0..n).map(|i| s.spawn(move || work(i))).collect();
        threads.into_iter().map(|t| t.join().ok()?).collect()
    })
}

/// Reads a stripe in chunks. `take` gets the filled part of the buffer, its
/// place in the file and whether it is the last one, and returns how much it
/// used.
fn read_stripe(
    file: &File,
    (mut at, end): Stripe,
    mut take: impl FnMut(&[u8], usize, bool) -> Option<usize>,
) -> Option<()> {
    let mut buf = vec![0; CHUNK];
    let mut len = 0;
    while at < end {
        let n = (end - at).min(CHUNK - len);
        file.read_exact_at(&mut buf[len..len + n], at as u64).ok()?;
        (at, len) = (at + n, len + n);
        let used = take(&buf[..len], at - len, at == end)?;
        buf.copy_within(used..len, 0);
        len -= used;
    }
    Some(())
}

/// Counts the records of a stripe, or adds up a column. `None` unless it holds
/// complete records only. The file ends at `len`.
pub fn reduce_stripe(
    file: &File,
    stripe: Stripe,
    len: usize,
    o: &Options,
    target: Option<usize>,
) -> Option<(usize, Moments)> {
    let mut reader = StreamReader::with_capacity(*o, 0);
    let mut stats = Stats::new(target.unwrap_or(0), o.quote);
    let mut rows = 0;
    read_stripe(file, stripe, |data, _, last| {
        let end = if last {
            data.len()
        } else {
            csv::chunk_cut(data)
        };
        if target.is_none() {
            rows += reader.feed_count(&data[..end]).ok()?;
        } else {
            reader.feed_projected(&data[..end], &mut stats).ok()?;
        }
        Some(end)
    })?;
    if reader.buffered_bytes() != 0 {
        // Only the end of the file may complete a record.
        if stripe.1 != len {
            return None;
        }
        if target.is_none() {
            rows += reader.finish_count().ok()?;
        } else {
            reader.finish_sink(&mut stats).ok()?;
        }
    }
    Some((rows, stats.values))
}

/// Finishes `count` or `stats` from where the serial reader stands. Changes
/// `st` only if every stripe was read and the file stayed the same.
pub fn reduce_file(file: &File, path: &Path, st: &mut StreamState) -> bool {
    let Some(meta) = file.metadata().ok().filter(Metadata::is_file) else {
        return false;
    };
    let (jobs, len) = (st.o.jobs, meta.len() as usize);
    let from = st.reader.consumed_bytes() + st.fast_bytes + st.bom_skipped;
    if len <= from || len - from < jobs * MIN_STRIPE {
        return false;
    }
    let (width, target) = match &st.sink {
        Active::Count { cols, .. } => (*cols, None),
        Active::Stats { stats, cols } => (*cols, Some(stats.target)),
        _ => return false,
    };
    let opts = st.o.dialect;
    let done = indexed_stripes(file, path, &st.o, (from, len))
        .or_else(|| sample_stripes(file, (from, len), jobs, &opts, width))
        .and_then(|stripes| {
            each(jobs, |i| {
                reduce_stripe(file, stripes[i], len, &opts, target)
            })
        });
    let same = file
        .metadata()
        .is_ok_and(|after| stamp_of(&after) == stamp_of(&meta));
    let Some(parts) = done.filter(|_| same) else {
        return false;
    };
    match &mut st.sink {
        Active::Count { rows, .. } => *rows += parts.iter().map(|p| p.0).sum::<usize>(),
        // The last bits of the result depend on the order.
        Active::Stats { stats, .. } => parts.iter().for_each(|p| stats.values.merge(&p.1)),
        _ => {}
    }
    true
}

/// What the parallel builder of an index found.
pub enum FoundRows {
    /// Nothing: read serially.
    Fallback,
    TooLarge,
    Done {
        rows: usize,
        offsets: Vec<usize>,
    },
}

/// Finds the checkpoints of an index in two passes. The first one tells the
/// number of the first record in each stripe.
pub fn index_rows(job: &IndexJob) -> FoundRows {
    try_index_rows(job).unwrap_or(FoundRows::Fallback)
}

fn try_index_rows(job: &IndexJob) -> Option<FoundRows> {
    let (file, opts, jobs) = (job.file, job.opts, job.jobs);
    let meta = file.metadata().ok().filter(Metadata::is_file)?;
    let len = meta.len() as usize;
    if len <= job.from || len - job.from < jobs * MIN_STRIPE {
        return None;
    }
    let stripes = sample_stripes(file, (job.from, len), jobs, opts, job.width)?;
    let counts = each(jobs, |i| reduce_stripe(file, stripes[i], len, opts, None))?;
    let mut rows = 0;
    let bases: Vec<usize> = counts
        .iter()
        .map(|c| {
            rows += c.0;
            rows - c.0
        })
        .collect();
    let same = || {
        let after = file.metadata().ok()?;
        (stamp_of(&after) == stamp_of(&meta)).then_some(())
    };
    if checkpoints_for(rows, job.stride) > MAX_CHECKPOINTS {
        same()?;
        return Some(FoundRows::TooLarge);
    }
    let parts = each(jobs, |i| {
        let mut indexer = ChunkIndexer::new(*opts, job.stride, bases[i], 1);
        let whole = stripes[i].1 == len;
        read_stripe(file, stripes[i], |data, at, last| {
            indexer.chunk(data, at, last, last && whole).ok()?;
            Some(data.len())
        })?;
        if whole {
            indexer.finish().ok()?;
        }
        indexer.is_done().then_some(indexer.offsets)
    })?;
    same()?;
    Some(FoundRows::Done {
        rows,
        offsets: parts.concat(),
    })
}
