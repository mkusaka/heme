//! In-memory sorting: a 16-byte index entry per record, partitioned by the
//! differing bits of a 64-bit prefix and refined where prefixes tie.
use crate::cli::{Flags, Mode, Options, Res};
use crate::io::Sink;
use crate::key::{Plan, exact, field_word};
use crate::simd;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::mem::MaybeUninit;
use std::sync::Once;

#[derive(Clone, Copy, Debug)]
pub struct Rec {
    key: u64,
    off: u32,
    len: u32,
}

/// `len` of a record that `-u` dropped. No indexed record is this long.
const DROPPED: u32 = u32::MAX;

/// Inputs below this size are sorted on the calling thread.
const PAR_BYTES: usize = 1 << 18;
const PAR_ROWS: usize = 1 << 15;
/// Runs above this size are partitioned instead of sorted by comparison.
const PARTITION: usize = 1 << 11;
/// Refinement levels before falling back to a comparison sort, which bounds the
/// stack on inputs like `a`, `aa`, `aaa`, ...
const MAX_LEVEL: usize = 64;
/// Output gathered per task.
const TILE: usize = 1 << 19;

pub enum Sorted {
    /// The input is already in order.
    Input,
    Rows(Vec<Rec>),
}

/// Whether to use `workers` threads for `bytes` of input. Starts them if so.
pub fn parallel(workers: usize, bytes: usize) -> bool {
    static START: Once = Once::new();
    let par = workers > 1 && bytes >= PAR_BYTES;
    if par {
        START.call_once(|| {
            // The calling thread takes part, so a busy machine that is slow to
            // wake the others does not stall the sort. Starting can only fail
            // when a pool exists already, and then that one serves.
            let pool = rayon::ThreadPoolBuilder::new().num_threads(workers);
            let _ = pool.use_current_thread().build_global();
        });
    }
    par
}

/// Splits `data` into about `parts` pieces that end at record boundaries.
pub fn cuts(data: &[u8], delim: u8, parts: usize) -> Vec<&[u8]> {
    let mut out = Vec::with_capacity(parts);
    let mut lo = 0;
    for i in 1..=parts {
        let want = (data.len() / parts * i).max(lo);
        let hi = if i == parts {
            data.len()
        } else {
            memchr::memchr(delim, &data[want..]).map_or(data.len(), |p| want + p + 1)
        };
        if hi > lo {
            out.push(&data[lo..hi]);
            lo = hi;
        }
    }
    out
}

pub fn count_records(data: &[u8], delim: u8) -> usize {
    let tail = data.last().is_some_and(|b| *b != delim);
    memchr::memchr_iter(delim, data).count() + usize::from(tail)
}

/// Position in the comparison: which key, and how many of its (normalized)
/// bytes are already known to be equal. `key == keys.len()` is the last resort.
#[derive(Clone, Copy)]
struct Stage {
    key: usize,
    depth: usize,
    level: usize,
}

pub struct Sorter<'a> {
    data: &'a [u8],
    plan: &'a Plan,
    unique: bool,
    no_nul: bool,
    par: bool,
}

/// Lets partition workers write disjoint slots of one output slice.
struct Slots(*mut MaybeUninit<Rec>);
// SAFETY: workers only write through indices handed out by `partition`, which
// assigns every slot to exactly one worker.
unsafe impl Sync for Slots {}

/// Sorts `data` unless it holds more than `max_rows` records.
pub fn sort(
    data: &[u8],
    o: &Options,
    plan: &Plan,
    workers: usize,
    max_rows: usize,
) -> Option<Sorted> {
    let delim = o.delim();
    let par = parallel(workers, data.len());
    let pieces = cuts(data, delim, if par { workers * 4 } else { 1 });
    let measure = |p: &&[u8]| {
        let nul = delim != 0 && memchr::memchr(0, p).is_some();
        (count_records(p, delim), nul)
    };
    let counts: Vec<(usize, bool)> = if par {
        pieces.par_iter().map(measure).collect()
    } else {
        pieces.iter().map(measure).collect()
    };
    let total: usize = counts.iter().map(|c| c.0).sum();
    if total > max_rows {
        return None;
    }
    if total < 2 {
        return Some(Sorted::Input);
    }
    let sorter = Sorter {
        data,
        plan,
        unique: o.unique,
        no_nul: !counts.iter().any(|c| c.1),
        par,
    };
    let mut rows = sorter.index(&pieces, &counts, total, delim);
    match sorter.direction(&rows) {
        Some(Ordering::Less) => return Some(Sorted::Input),
        Some(_) => rows.reverse(),
        None => {
            let mut tmp: Vec<MaybeUninit<Rec>> = Vec::new();
            if total > PARTITION {
                tmp.reserve_exact(total);
                // SAFETY: the capacity was just reserved, and `MaybeUninit`
                // elements need no initialization.
                unsafe { tmp.set_len(total) };
            }
            let stage = Stage {
                key: 0,
                depth: 0,
                level: 0,
            };
            sorter.run(&mut rows, &mut tmp, stage);
        }
    }
    Some(Sorted::Rows(rows))
}

impl Sorter<'_> {
    fn index(
        &self,
        pieces: &[&[u8]],
        counts: &[(usize, bool)],
        total: usize,
        delim: u8,
    ) -> Vec<Rec> {
        assert!(self.data.len() <= u32::MAX as usize);
        let mut rows: Vec<Rec> = Vec::with_capacity(total);
        let mut spare = &mut rows.spare_capacity_mut()[..total];
        let mut jobs = Vec::with_capacity(pieces.len());
        let mut base = 0;
        for (piece, (n, _)) in pieces.iter().zip(counts) {
            let (head, tail) = std::mem::take(&mut spare).split_at_mut(*n);
            spare = tail;
            jobs.push((base, *piece, head));
            base += piece.len();
        }
        let fill = |(base, piece, out): (usize, &[u8], &mut [MaybeUninit<Rec>])| {
            let mut slots = out.iter_mut();
            simd::for_each_record(piece, delim, |lo, hi| {
                let (lo, hi) = (base + lo, base + hi);
                slots.next().expect("counted record").write(Rec {
                    key: self.plan.word(self.data, lo, hi),
                    off: lo as u32,
                    len: (hi - lo) as u32,
                });
            });
            assert!(slots.next().is_none(), "record count changed");
        };
        if self.par {
            jobs.into_par_iter().for_each(fill);
        } else {
            jobs.into_iter().for_each(fill);
        }
        // SAFETY: the jobs cover all `total` slots, and each asserted that it
        // initialized every slot it was given.
        unsafe { rows.set_len(total) };
        rows
    }

    #[inline]
    fn line(&self, r: &Rec) -> &[u8] {
        &self.data[r.off as usize..r.off as usize + r.len as usize]
    }

    /// `Less` when the rows are already in output order, `Greater` when they
    /// are exactly backwards.
    fn direction(&self, rows: &[Rec]) -> Option<Ordering> {
        let cmp = |w: &[Rec]| {
            (w[0].key.cmp(&w[1].key))
                .then_with(|| self.plan.cmp(self.line(&w[0]), self.line(&w[1])))
        };
        let forward = |w: &[Rec]| match cmp(w) {
            Ordering::Less => true,
            Ordering::Equal => !self.unique,
            Ordering::Greater => false,
        };
        // Equal neighbors must keep their order, so only strict descent reverses.
        let backward = |w: &[Rec]| cmp(w).is_gt();
        let all = |f: &(dyn Fn(&[Rec]) -> bool + Sync)| {
            // A short serial probe settles most unsorted inputs.
            let head = rows.len().min(64);
            rows[..head].windows(2).all(f)
                && if self.par {
                    rows.par_windows(2).all(f)
                } else {
                    rows.windows(2).all(f)
                }
        };
        if all(&forward) {
            Some(Ordering::Less)
        } else if all(&backward) {
            Some(Ordering::Greater)
        } else {
            None
        }
    }

    fn flags(&self, stage: Stage) -> Flags {
        match self.plan.keys.get(stage.key) {
            Some(key) => key.flags,
            None => self.plan.last_resort.unwrap_or_default(),
        }
    }

    #[inline(always)]
    fn span(&self, stage: Stage, r: &Rec) -> (usize, usize) {
        let (lo, hi) = (r.off as usize, r.off as usize + r.len as usize);
        if stage.key < self.plan.keys.len() {
            self.plan.field(stage.key, self.data, lo, hi)
        } else {
            (lo, hi)
        }
    }

    fn cmp(&self, stage: Stage, a: &Rec, b: &Rec) -> Ordering {
        self.plan.cmp_from(self.line(a), self.line(b), stage.key)
    }

    fn next(&self, stage: Stage) -> Option<Stage> {
        let last = self.plan.keys.len() - usize::from(self.plan.last_resort.is_none());
        (stage.key < last).then_some(Stage {
            key: stage.key + 1,
            depth: 0,
            level: stage.level + 1,
        })
    }

    /// Sorts rows whose `key` words belong to `stage`.
    fn run(&self, rows: &mut [Rec], tmp: &mut [MaybeUninit<Rec>], stage: Stage) {
        if rows.len() < 2 {
            return;
        }
        let (min, max) = bounds(rows, self.par);
        if min == max {
            return self.ties(rows, tmp, stage);
        }
        if rows.len() > PARTITION {
            return self.partition(rows, tmp, stage, min, max);
        }
        rows.sort_by_key(|r| r.key);
        for group in rows.chunk_by_mut(|a, b| a.key == b.key) {
            if group.len() > 1 {
                self.ties(group, tmp, stage);
            }
        }
    }

    fn partition(
        &self,
        rows: &mut [Rec],
        tmp: &mut [MaybeUninit<Rec>],
        stage: Stage,
        min: u64,
        max: u64,
    ) {
        let par = self.par && rows.len() >= PAR_ROWS;
        let bits = if rows.len() >= PAR_ROWS { 11 } else { 8 };
        let shift = (64 - (max - min).leading_zeros()).saturating_sub(bits);
        let bucket = |r: &Rec| ((r.key - min) >> shift) as usize;
        let tmp = &mut tmp[..rows.len()];
        let chunk = if par {
            rows.len().div_ceil(rayon::current_num_threads() * 2)
        } else {
            rows.len()
        };
        let histogram = |rows: &[Rec]| {
            let mut h = vec![0u32; 1 << bits];
            for r in rows {
                h[bucket(r)] += 1;
            }
            h
        };
        let mut starts: Vec<Vec<u32>> = if par {
            rows.par_chunks(chunk).map(histogram).collect()
        } else {
            rows.chunks(chunk).map(histogram).collect()
        };
        // Bucket order first, then chunk order: that keeps the scatter stable.
        let mut sizes = Vec::with_capacity(1 << bits);
        let mut at = 0;
        for b in 0..1 << bits {
            let first = at;
            for h in &mut starts {
                at += std::mem::replace(&mut h[b], at);
            }
            sizes.push((at - first) as usize);
        }
        assert_eq!(at as usize, rows.len());
        let out = Slots(tmp.as_mut_ptr());
        let scatter = |(rows, next): (&[Rec], &mut Vec<u32>)| {
            let out = &out;
            for r in rows {
                let slot = &mut next[bucket(r)];
                // SAFETY: the prefix sums give each (chunk, bucket) pair its own
                // range of slots, as long as its histogram count, and together
                // they cover `tmp` exactly. `rows` is unchanged since counting.
                unsafe { out.0.add(*slot as usize).write(MaybeUninit::new(*r)) };
                *slot += 1;
            }
        };
        if par {
            rows.par_chunks(chunk)
                .zip(starts.par_iter_mut())
                .for_each(scatter);
        } else {
            rows.chunks(chunk).zip(&mut starts).for_each(scatter);
        }

        // Each bucket is copied back right before it is sorted, while hot.
        let finish = |(rows, tmp): (&mut [Rec], &mut [MaybeUninit<Rec>])| {
            // SAFETY: the scatter initialized every slot of `tmp`, and
            // `MaybeUninit<Rec>` has the layout of `Rec`.
            let sorted = unsafe { &*(std::ptr::from_ref::<[_]>(tmp) as *const [Rec]) };
            rows.copy_from_slice(sorted);
            self.run(rows, tmp, stage);
        };
        let (mut rows, mut tmp) = (rows, tmp);
        let mut parts = Vec::with_capacity(sizes.len());
        for n in sizes.into_iter().filter(|n| *n > 0) {
            let (r, rest) = std::mem::take(&mut rows).split_at_mut(n);
            let (t, tmp_rest) = std::mem::take(&mut tmp).split_at_mut(n);
            (rows, tmp) = (rest, tmp_rest);
            parts.push((r, t));
        }
        if par {
            parts.into_par_iter().for_each(finish);
        } else {
            parts.into_iter().for_each(finish);
        }
    }

    /// Orders rows whose words at `stage` are all equal.
    fn ties(&self, rows: &mut [Rec], tmp: &mut [MaybeUninit<Rec>], stage: Stage) {
        let f = self.flags(stage);
        let next = if exact(rows[0].key, f, self.no_nul) {
            match self.next(stage) {
                Some(next) => next,
                None => {
                    if self.unique {
                        rows[1..].iter_mut().for_each(|r| r.len = DROPPED);
                    }
                    return;
                }
            }
        } else if f.mode == Mode::Byte && (self.no_nul || !ends_in_zero(rows[0].key, f)) {
            Stage {
                depth: stage.depth + 8,
                level: stage.level + 1,
                ..stage
            }
        } else {
            // No finer word exists, or a NUL byte is indistinguishable from padding.
            return self.compare(rows, stage);
        };
        if next.level > MAX_LEVEL {
            return self.compare(rows, next);
        }
        let next = self.rekey(rows, next);
        self.run(rows, tmp, next);
    }

    fn compare(&self, rows: &mut [Rec], stage: Stage) {
        if self.par && rows.len() >= PAR_ROWS {
            rows.par_sort_by(|a, b| self.cmp(stage, a, b));
        } else {
            rows.sort_by(|a, b| self.cmp(stage, a, b));
        }
        self.drop_repeats(rows, stage);
    }

    /// `-u` keeps the first of each run of equal keys.
    fn drop_repeats(&self, rows: &mut [Rec], stage: Stage) {
        if !self.unique {
            return;
        }
        let mut kept = 0;
        for i in 1..rows.len() {
            let (a, b) = (self.line(&rows[kept]), self.line(&rows[i]));
            if self.plan.cmp_keys(a, b, stage.key).is_eq() {
                rows[i].len = DROPPED;
            } else {
                kept = i;
            }
        }
    }

    /// Loads the words for `stage`, first skipping any longer shared prefix.
    fn rekey(&self, rows: &mut [Rec], mut stage: Stage) -> Stage {
        let f = self.flags(stage);
        let here = stage;
        let load = |rows: &mut [Rec], depth: usize| {
            let one = |r: &mut Rec| {
                let (lo, hi) = self.span(here, r);
                r.key = field_word(self.data, lo, hi, f, depth);
            };
            if self.par && rows.len() >= PAR_ROWS {
                rows.par_iter_mut().for_each(one);
            } else {
                rows.iter_mut().for_each(one);
            }
        };
        load(rows, stage.depth);
        if f.mode != Mode::Byte || f.filters() {
            return stage;
        }
        let (min, max) = bounds(rows, self.par);
        if min != max || exact(min, f, self.no_nul) {
            return stage;
        }
        let tail = |r: &Rec| {
            let (lo, hi) = self.span(here, r);
            &self.data[(lo + here.depth).min(hi)..hi]
        };
        let first = tail(&rows[0]);
        let shared = |r: &Rec| shared_prefix(first, tail(r), f.fold);
        let lcp = if self.par && rows.len() >= PAR_ROWS {
            rows.par_iter().map(shared).min()
        } else {
            rows.iter().map(shared).min()
        };
        // Stop short of the end, so that equal fields still get a word that
        // shows where they end.
        let skip = lcp.unwrap_or(0) & !7;
        if skip > 0 {
            stage.depth += skip;
            load(rows, stage.depth);
        }
        stage
    }
}

fn ends_in_zero(word: u64, f: Flags) -> bool {
    (if f.reverse { !word } else { word }) & 0xFF == 0
}

fn shared_prefix(a: &[u8], b: &[u8], fold: bool) -> usize {
    let (wa, _) = a.as_chunks::<8>();
    let (wb, _) = b.as_chunks::<8>();
    let same = |x: &[u8; 8], y: &[u8; 8]| x == y || fold && x.eq_ignore_ascii_case(y);
    let words = wa.iter().zip(wb).take_while(|(x, y)| same(x, y)).count();
    words * 8
}

fn bounds(rows: &[Rec], par: bool) -> (u64, u64) {
    let scan = |rows: &[Rec]| {
        rows.iter()
            .fold((u64::MAX, 0), |(lo, hi), r| (lo.min(r.key), hi.max(r.key)))
    };
    if par && rows.len() >= PAR_ROWS {
        rows.par_chunks(PAR_ROWS / 2)
            .map(scan)
            .reduce(|| (u64::MAX, 0), |a, b| (a.0.min(b.0), a.1.max(b.1)))
    } else {
        scan(rows)
    }
}

/// Whether this tile is one record that is better written in place than copied.
fn is_huge(tile: &[Rec]) -> bool {
    matches!(tile, [r] if r.len != DROPPED && r.len as usize >= TILE)
}

/// Writes a gathered tile, or its huge record straight from the input.
fn put(data: &[u8], delim: u8, tile: &[Rec], gathered: &[u8], sink: &mut Sink) -> Res<()> {
    if !is_huge(tile) {
        return sink.write(gathered);
    }
    let (lo, end) = (
        tile[0].off as usize,
        tile[0].off as usize + tile[0].len as usize,
    );
    sink.write(&data[lo..data.len().min(end + 1)])?;
    if end == data.len() {
        sink.write(&[delim])?;
    }
    Ok(())
}

/// Appends the records of `rows`, each with its delimiter.
fn gather(data: &[u8], rows: &[Rec], delim: u8, out: &mut Vec<u8>) {
    out.clear();
    if is_huge(rows) {
        return;
    }
    for r in rows {
        if r.len == DROPPED {
            continue;
        }
        let (lo, len) = (r.off as usize, r.len as usize);
        // A fixed-size copy is much cheaper than a variable one for short records.
        if len < 32
            && let Some(wide) = data[lo..].first_chunk::<32>()
        {
            out.extend_from_slice(wide);
            out.truncate(out.len() - 31 + len);
        } else {
            out.extend_from_slice(&data[lo..data.len().min(lo + len + 1)]);
        }
        if lo + len == data.len() {
            out.push(delim);
        }
    }
}

/// Writes a sorted run.
pub fn emit(sorted: &Sorted, data: &[u8], delim: u8, workers: usize, sink: &mut Sink) -> Res<()> {
    let rows = match sorted {
        Sorted::Rows(rows) => rows,
        Sorted::Input => {
            sink.write(data)?;
            if data.last().is_some_and(|b| *b != delim) {
                sink.write(&[delim])?;
            }
            return Ok(());
        }
    };
    let mut rest = &rows[..];
    let mut tile = || {
        let mut bytes = 0;
        let fits = |r: &&Rec| {
            bytes += if r.len == DROPPED {
                0
            } else {
                r.len as usize + 1
            };
            bytes <= TILE
        };
        let n = rest.iter().take_while(fits).count().max(1).min(rest.len());
        let (head, tail) = rest.split_at(n);
        rest = tail;
        head
    };
    let lanes = if parallel(workers, data.len()) {
        workers
    } else {
        1
    };
    let mut ready: Vec<Vec<u8>> = vec![Vec::new(); lanes];
    let mut filling = ready.clone();
    let mut waiting: Vec<&[Rec]> = vec![&[]; lanes];
    loop {
        let tiles: Vec<&[Rec]> = (0..lanes).map(|_| tile()).collect();
        let done = tiles[0].is_empty();
        if lanes == 1 {
            gather(data, tiles[0], delim, &mut filling[0]);
            put(data, delim, tiles[0], &filling[0], sink)?;
        } else {
            // Write one wave while the next is being gathered.
            let (written, ()) = rayon::join(
                || {
                    let mut pairs = waiting.iter().zip(&ready);
                    pairs.try_for_each(|(t, b)| put(data, delim, t, b, sink))
                },
                || {
                    filling
                        .par_iter_mut()
                        .zip(&tiles)
                        .for_each(|(out, rows)| gather(data, rows, delim, out));
                },
            );
            written?;
            waiting = tiles;
            std::mem::swap(&mut ready, &mut filling);
        }
        if done {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_cover_the_input_at_record_boundaries() {
        let data = b"a\nbb\n\ncccccccccc\nd";
        for parts in 1..12 {
            let pieces = cuts(data, b'\n', parts);
            assert_eq!(pieces.concat(), data);
            assert!(pieces.iter().rev().skip(1).all(|p| p.ends_with(b"\n")));
        }
    }

    #[test]
    fn gathering_terminates_only_the_unterminated_record() {
        let data = b"a long enough first record for a wide copy\nxy\nz";
        let rec = |off: u32, len: u32| Rec { key: 0, off, len };
        let mut out = vec![1, 2, 3];
        gather(
            data,
            &[rec(46, 1), rec(43, 2), rec(0, DROPPED), rec(0, 42)],
            b'\n',
            &mut out,
        );
        assert_eq!(out, b"z\nxy\na long enough first record for a wide copy\n");
    }

    #[test]
    fn partitioned_runs_are_fully_sorted() {
        use crate::cli::{Action, parse};
        let Ok(Action::Run(o)) = parse(&[], 256, || 0) else {
            panic!("no options is a plain sort");
        };
        let mut lines: Vec<String> = (0..PARTITION as u64 + 500)
            .map(|i| format!("shared {}", i.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 50))
            .collect();
        let data = lines.join("\n") + "\n";
        let Some(Sorted::Rows(rows)) = sort(data.as_bytes(), &o, &Plan::new(&o), 1, usize::MAX)
        else {
            panic!("the input is not in order");
        };
        let mut out = vec![];
        gather(data.as_bytes(), &rows, b'\n', &mut out);
        lines.sort();
        assert!(out == (lines.join("\n") + "\n").as_bytes());
    }
}
