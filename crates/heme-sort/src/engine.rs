//! Worker threads, output of sorted runs, and the `-c` / `-C` check.
use crate::cli::{Check, Fault, Options, Res, shown};
use crate::compare::cmp_records;
use crate::io::{Input, Sink, is_stdin, reason};
use crate::radix::{
    Rec, Sorted, Stripe, find_parallel, first_bad, plain_disorder, prev_start, split,
};
use crate::{stdio, sys};
use memmap2::Mmap;
use rayon::prelude::*;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Once, OnceLock};

static WORKERS: OnceLock<usize> = OnceLock::new();

/// Sets the number of threads for the first parallel step, which starts them.
pub fn set_workers(o: &Options) -> usize {
    let workers = match o.parallel {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get().min(8)),
        n => n.min(32) as usize,
    };
    WORKERS.get_or_init(|| workers);
    workers
}

/// Runs `f` once for each slot, on all workers when there are several slots.
pub fn for_each_slot<T: Send>(slots: &mut [T], f: impl Fn(usize, &mut T) + Sync) {
    static START: Once = Once::new();
    if let [slot] = slots {
        return f(0, slot);
    }
    START.call_once(|| {
        // The calling thread takes part, so that a busy machine that is slow to
        // wake the others does not stall the sort. This can only fail when a
        // pool exists already, and then that one serves.
        let workers = WORKERS.get().copied().unwrap_or(4);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .start_handler(|_| sys::prefer_fast_cores());
        // Under `cargo test` every test has a thread of its own.
        let pool = if cfg!(test) {
            pool
        } else {
            pool.use_current_thread()
        };
        let _ = pool.build_global();
    });
    let slots = slots.par_iter_mut().enumerate().with_max_len(1);
    slots.for_each(|(i, slot)| f(i, slot));
}

/// Output gathered per task, and by a single thread at a time.
const TILE: usize = 1 << 19;
const SINGLE_TILE: usize = 1 << 18;
/// Room behind a tile for copies of a fixed size.
pub const SLOP: usize = 128;
const PAR_BYTES: usize = 4 << 20;

/// Copies `n` bytes, writing in blocks of 32 where source and target allow it.
#[inline(always)]
fn copy_wide(src: &[u8], out: &mut [u8], n: usize) {
    if n <= 32
        && let (Some(s), Some(d)) = (src.first_chunk::<32>(), out.first_chunk_mut::<32>())
    {
        *d = *s;
    } else if n <= 64
        && let (Some(s), Some(d)) = (src.first_chunk::<64>(), out.first_chunk_mut::<64>())
    {
        *d = *s;
    } else {
        out[..n].copy_from_slice(&src[..n]);
    }
}

/// Copies records with their delimiters until `cap` bytes are full. Returns how
/// many records fitted and how long they are. `out` is `SLOP` longer than `cap`.
pub fn gather(data: &[u8], rows: &[Rec], delim: u8, cap: usize, out: &mut [u8]) -> (usize, usize) {
    assert!(out.len() >= cap + SLOP);
    let near_end = data.len().saturating_sub(64);
    let mut at = 0;
    for (i, r) in rows.iter().enumerate() {
        let (lo, hi) = r.range();
        let n = hi - lo + 1;
        if n > cap - at {
            return (i, at);
        }
        if n <= 64 && lo < near_end {
            // SAFETY: `lo + 64 <= data.len()` and `at + 64 <= cap + SLOP`, which
            // is within `out`. The fewer checks here, the more of the cache
            // misses that dominate this loop overlap.
            unsafe {
                let (from, to) = (data.as_ptr().add(lo), out.as_mut_ptr().add(at));
                to.cast::<[u8; 32]>()
                    .write_unaligned(from.cast::<[u8; 32]>().read_unaligned());
                if n > 32 {
                    let (from, to) = (from.add(n - 32), to.add(n - 32));
                    to.cast::<[u8; 32]>()
                        .write_unaligned(from.cast::<[u8; 32]>().read_unaligned());
                }
            }
        } else if hi < data.len() {
            out[at..at + n].copy_from_slice(&data[lo..=hi]);
        } else {
            out[at..at + n - 1].copy_from_slice(&data[lo..hi]);
            out[at + n - 1] = delim;
        }
        at += n;
    }
    (rows.len(), at)
}

/// `gather` for records that are complete in their words.
pub fn gather_words(
    rows: &[Rec],
    delim: u8,
    rev: u64,
    cap: usize,
    out: &mut [u8],
) -> (usize, usize) {
    let mut at = 0;
    for (i, r) in rows.iter().enumerate() {
        let n = r.len as usize + 1;
        if n > cap - at {
            return (i, at);
        }
        let room = out[at..].first_chunk_mut::<9>().expect("slop");
        room[..8].copy_from_slice(&(r.key ^ rev).to_be_bytes());
        room[n - 1] = delim;
        at += n;
    }
    (rows.len(), at)
}

/// One worker's share of a wave of output.
#[derive(Default)]
struct Tile {
    buf: Vec<u8>,
    lo: usize,
    hi: usize,
    written: usize,
}

impl Tile {
    fn space(&mut self, cap: usize) -> &mut [u8] {
        self.buf.resize(cap + SLOP, 0);
        &mut self.buf
    }
}

/// Lets all tiles be filled in parallel and writes them in order. `next` claims
/// the following range, or nothing when a record does not fit a tile.
fn write_waves(
    tiles: &mut [Tile],
    sink: &mut Sink,
    mut next: impl FnMut() -> Option<(usize, usize)>,
    fill: impl Fn(&mut Tile) + Sync,
) -> Res<bool> {
    let mut used = 0;
    while used < tiles.len()
        && let Some((lo, hi)) = next()
    {
        (tiles[used].lo, tiles[used].hi) = (lo, hi);
        used += 1;
    }
    for_each_slot(&mut tiles[..used], |_, tile| fill(tile));
    for tile in &tiles[..used] {
        sink.write_direct(&tile.buf[..tile.written])?;
    }
    Ok(used > 0)
}

fn new_tiles(n: usize) -> Vec<Tile> {
    (0..n).map(|_| Tile::default()).collect()
}

fn write_record(data: &[u8], r: Rec, delim: u8, sink: &mut Sink) -> Res<()> {
    let (lo, hi) = r.range();
    sink.write_line(data, lo, hi, delim)
}

/// How far `rows[start..]` fit `cap` bytes with their delimiters.
pub fn tile_end(rows: &[Rec], start: usize, cap: usize) -> usize {
    let mut bytes = 0;
    let fits = rows[start..].iter().take_while(|r| {
        bytes += r.len as usize + 1;
        bytes <= cap
    });
    start + fits.count()
}

fn emit_stripe(
    data: &[u8],
    stripe: &Stripe,
    o: &Options,
    cap: usize,
    tiles: &mut [Tile],
    sink: &mut Sink,
) -> Res<()> {
    let delim = o.delim();
    let mut rows = &stripe.rows[..];
    if tiles.is_empty() || rows.len() < 256 {
        return rows
            .iter()
            .try_for_each(|r| write_record(data, *r, delim, sink));
    }
    if tiles.len() == 1 || rows.len() < 4_096 || stripe.all_le8 {
        let rev = if o.global.reverse { u64::MAX } else { 0 };
        while let Some(first) = rows.first() {
            let out = tiles[0].space(cap);
            let (n, len) = if stripe.all_le8 {
                gather_words(rows, delim, rev, cap, out)
            } else {
                gather(data, rows, delim, cap, out)
            };
            if n == 0 {
                write_record(data, *first, delim, sink)?;
            } else {
                sink.write_direct(&out[..len])?;
            }
            rows = &rows[n.max(1)..];
        }
        return Ok(());
    }
    let mut at = 0;
    while at < rows.len() {
        let next = || {
            let lo = at;
            at = tile_end(rows, lo, cap);
            (lo < at).then_some((lo, at))
        };
        let fill = |tile: &mut Tile| {
            let (lo, hi) = (tile.lo, tile.hi);
            tile.written = gather(data, &rows[lo..hi], delim, cap, tile.space(cap)).1;
        };
        if !write_waves(tiles, sink, next, fill)? {
            write_record(data, rows[at], delim, sink)?;
            at += 1;
        }
    }
    Ok(())
}

/// Copies the records of `data[lo..hi]` backwards.
pub fn gather_reversed(data: &[u8], lo: usize, hi: usize, delim: u8, out: &mut [u8]) -> usize {
    let mut end = hi - usize::from(data[hi - 1] == delim);
    let mut at = 0;
    let mut copy = |start: usize, end: usize| {
        let n = end - start + 1;
        if end < data.len() {
            copy_wide(&data[start..], &mut out[at..], n);
        } else {
            out[at..at + n - 1].copy_from_slice(&data[start..end]);
            out[at + n - 1] = delim;
        }
        at += n;
    };
    for p in memchr::memrchr_iter(delim, &data[lo..end]) {
        copy(lo + p + 1, end);
        end = lo + p;
    }
    copy(lo, end);
    at
}

fn emit_reversed(data: &[u8], delim: u8, workers: usize, sink: &mut Sink) -> Res<()> {
    let par = workers > 1 && data.len() >= PAR_BYTES;
    let cap = if par {
        TILE
    } else {
        SINGLE_TILE.min(data.len() + 1)
    };
    let mut tiles = new_tiles(if par {
        workers.min(data.len() / TILE)
    } else {
        1
    });
    let mut at = data.len();
    while at > 0 {
        let next = || {
            let hi = at;
            let lo = match hi.checked_sub(cap - 1) {
                None | Some(0) => 0,
                Some(from) => memchr::memchr(delim, &data[from..hi]).map_or(hi, |p| from + p + 1),
            };
            at = lo;
            (lo < hi).then_some((lo, hi))
        };
        let fill = |tile: &mut Tile| {
            let (lo, hi) = (tile.lo, tile.hi);
            tile.written = gather_reversed(data, lo, hi, delim, tile.space(cap));
        };
        if !write_waves(&mut tiles, sink, next, fill)? {
            let end = at - usize::from(data[at - 1] == delim);
            let start = prev_start(data, 0, end, delim);
            sink.write_line(data, start, end, delim)?;
            at = start;
        }
    }
    Ok(())
}

/// Writes a sorted run.
pub fn emit(data: &[u8], sorted: &Sorted, o: &Options, sink: &mut Sink) -> Res<()> {
    let delim = o.delim();
    let stripes = match sorted {
        Sorted::Input => {
            sink.write(data)?;
            if data.last().is_some_and(|b| *b != delim) {
                sink.write(&[delim])?;
            }
            return Ok(());
        }
        Sorted::Reversed { workers } => return emit_reversed(data, delim, *workers, sink),
        Sorted::Indexed(stripes) => stripes,
    };
    let par = stripes.len() > 1 && data.len() >= PAR_BYTES;
    let cap = if par {
        TILE
    } else {
        SINGLE_TILE.min(data.len() + 1)
    };
    let mut tiles = new_tiles(if par {
        stripes.len().min(data.len() / TILE)
    } else {
        1
    });
    stripes
        .iter()
        .try_for_each(|s| emit_stripe(data, s, o, cap, &mut tiles, sink))
}

/// Files at least this large are mapped by the check.
const CHECK_MAP_MIN: u64 = 1 << 16;
const CHECK_PAR_MIN: usize = 1 << 19;
const CHECK_READ: usize = 1 << 20;

/// Whether `b` may not follow `a`, given their first words.
fn disorder<'a>(o: &'a Options) -> impl Fn(&[u8], &[u8], u64, u64) -> bool + 'a {
    let (plain, reverse) = (o.is_plain(), o.global.reverse);
    move |a, b, x, y| {
        if !plain {
            let order = cmp_records(a, b, o);
            order.is_gt() || o.unique && order.is_eq()
        } else if x != y && a.len() >= 8 && b.len() >= 8 {
            if reverse { x < y } else { x > y }
        } else {
            plain_disorder(a, b, reverse, o.unique)
        }
    }
}

fn report(o: &Options, label: &str, line_no: usize, line: &[u8]) {
    if o.check == Check::Diagnose {
        let mut msg = format!("hsort: {label}:{line_no}: disorder: ").into_bytes();
        msg.extend_from_slice(line);
        msg.push(o.delim());
        stdio::complain(&msg);
    }
}

fn check_mapped(data: &[u8], label: &str, o: &Options, workers: usize) -> bool {
    let (delim, n) = (o.delim(), data.len());
    let bad = disorder(o);
    let w = if n >= CHECK_PAR_MIN {
        workers.min(n / (CHECK_PAR_MIN / 2))
    } else {
        1
    };
    let first = if w > 1 {
        find_parallel(data, delim, w)
    } else {
        0
    };
    if w > 1 && first + 1 >= n {
        return true;
    }
    // A few leading pairs often settle it without waking anyone.
    let head = if w > 1 {
        let pairs = memchr::memchr_iter(delim, &data[first + 1..]).nth(3);
        pairs.map_or(n, |p| first + 1 + p + 1)
    } else {
        n
    };
    let found = |hit: (usize, usize, usize)| {
        report(o, label, hit.0, &data[hit.1..hit.2]);
        false
    };
    match first_bad(data, (0, head), delim, &bad, || false) {
        Some(Err(hit)) => return found(hit),
        _ if w == 1 => return true,
        _ => {}
    }
    let cuts = split(data, delim, w, first);
    let stop = AtomicUsize::new(usize::MAX);
    let mut results = vec![None; w];
    for_each_slot(&mut results, |i, result| {
        let stopped = || stop.load(Ordering::Relaxed) < i;
        *result = first_bad(data, (cuts[i], cuts[i + 1]), delim, &bad, stopped);
        if matches!(result, Some(Err(_))) {
            stop.fetch_min(i, Ordering::Relaxed);
        }
    });
    let word = |s: &[u8]| s.first_chunk().map_or(0, |w| u64::from_be_bytes(*w));
    let (mut total, mut prev): (usize, Option<&[u8]>) = (0, None);
    for (c, result) in cuts.windows(2).zip(results) {
        let (lo, hi) = (c[0], c[1]);
        if lo >= hi {
            continue;
        }
        let end = lo + memchr::memchr(delim, &data[lo..hi]).unwrap_or(hi - lo);
        let line = &data[lo..end];
        if prev.is_some_and(|p| bad(p, line, word(p), word(line))) {
            return found((total + 1, lo, end));
        }
        match result {
            Some(Ok(lines)) => total += lines,
            Some(Err((n, a, b))) => return found((total + n, a, b)),
            // Stopped early: an earlier range has reported by now.
            None => return false,
        }
        let end = hi - usize::from(data[hi - 1] == delim);
        prev = Some(&data[prev_start(data, lo, end, delim)..end]);
    }
    true
}

/// Compares records inside one window, which keeps the previous record and an
/// unfinished one across reads.
fn check_stream(input: &mut Input, label: &str, o: &Options) -> Res<bool> {
    let (delim, bad) = (o.delim(), disorder(o));
    let word = |s: &[u8]| s.first_chunk().map_or(0, |w| u64::from_be_bytes(*w));
    let mut buf = Vec::new();
    let (mut prev, mut start, mut scan, mut n) = (None::<(usize, usize)>, 0, 0, 0);
    loop {
        let eof = input.read(&mut buf, CHECK_READ)? == 0;
        while start < buf.len() {
            let hi = memchr::memchr(delim, &buf[scan..]).map_or(buf.len(), |p| scan + p);
            if hi == buf.len() && !eof {
                break;
            }
            n += 1;
            let line = &buf[start..hi];
            if prev.is_some_and(|(a, b)| bad(&buf[a..b], line, word(&buf[a..b]), word(line))) {
                report(o, label, n, line);
                return Ok(false);
            }
            prev = Some((start, hi));
            start = hi + 1;
            scan = start;
        }
        if eof {
            return Ok(true);
        }
        let done = prev.map_or(0, |p| p.0);
        buf.drain(..done);
        prev = prev.map(|(a, b)| (a - done, b - done));
        start -= done;
        scan = buf.len();
    }
}

/// Whether the input is in order.
pub fn check(o: &Options, workers: usize) -> Res<bool> {
    let path = o.files.first().map_or(Path::new("-"), |p| p);
    let label = shown(path);
    let failed = |e| Fault::Io(format!("open failed: {label}: {}", reason(&e)));
    let mut input = Input::open(path).map_err(failed)?;
    if let Input::File(f) = &input
        && !is_stdin(path)
        && f.metadata()
            .is_ok_and(|m| m.is_file() && m.len() >= CHECK_MAP_MIN)
    {
        // SAFETY: the mapping is private and read-only. Truncating the file
        // while it is being checked is outside this tool's contract, as upstream.
        if let Ok(map) = unsafe { Mmap::map(f) } {
            return Ok(check_mapped(&map, &label, o, workers));
        }
    }
    check_stream(&mut input, &label, o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathering_terminates_only_the_unterminated_record() {
        let data = b"a long enough first record for a wide copy\nxy\nz";
        let rec = |off: u32, len: u32| Rec { key: 0, off, len };
        let mut out = vec![0; 100 + SLOP];
        let rows = [rec(46, 1), rec(43, 2), rec(0, 42)];
        let want = b"z\nxy\na long enough first record for a wide copy\n";
        assert_eq!(gather(data, &rows, b'\n', 100, &mut out), (3, want.len()));
        assert_eq!(out[..want.len()], want[..]);
        assert_eq!(gather(data, &rows, b'\n', 6, &mut out), (2, 5));
    }

    #[test]
    fn reversed_output_keeps_blank_and_unterminated_records() {
        let data = b"\na\n\nlong record, longer than one block of 32 bytes\nz";
        let mut out = vec![0; 100 + SLOP];
        let n = gather_reversed(data, 0, data.len(), b'\n', &mut out);
        let want = b"z\nlong record, longer than one block of 32 bytes\n\na\n\n";
        assert_eq!(&out[..n], want);
    }
}
