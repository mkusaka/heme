//! `-c` / `-C`: one pass over adjacent records.
use crate::cli::{Check, Fault, Options, Res, shown};
use crate::io::{Input, is_stdin, reason};
use crate::key::Plan;
use crate::{simd, sort};
use memmap2::Mmap;
use rayon::prelude::*;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Files at least this large are mapped and checked in parallel.
const MAP_MIN: u64 = 1 << 16;
const PAR_MIN: usize = 1 << 19;
const READ: usize = 1 << 20;

struct Checker<'a> {
    o: &'a Options,
    plan: &'a Plan,
}

impl Checker<'_> {
    fn bad(&self, prev: &[u8], line: &[u8]) -> bool {
        let order = self.plan.cmp(prev, line);
        order.is_gt() || self.o.unique && order.is_eq()
    }

    /// The first record of `data` out of order: its number and byte range.
    fn first_bad(&self, data: &[u8], stop: impl Fn() -> bool) -> Option<(usize, usize, usize)> {
        let delim = self.o.delim();
        let mut prev: Option<(usize, usize)> = None;
        let (mut lo, mut n) = (0, 0);
        while lo < data.len() && !(n % 1024 == 0 && stop()) {
            let hi = simd::find(data, lo, data.len(), delim);
            n += 1;
            if prev.is_some_and(|(a, b)| self.bad(&data[a..b], &data[lo..hi])) {
                return Some((n, lo, hi));
            }
            prev = Some((lo, hi));
            lo = hi + 1;
        }
        None
    }

    fn mapped(&self, data: &[u8], label: &str, workers: usize) -> bool {
        let delim = self.o.delim();
        let parts = if data.len() >= PAR_MIN && sort::parallel(workers, data.len()) {
            workers * 4
        } else {
            1
        };
        let pieces = sort::cuts(data, delim, parts);
        let starts: Vec<usize> = pieces
            .iter()
            .map(|p| p.as_ptr() as usize - data.as_ptr() as usize)
            .collect();
        let worst = AtomicUsize::new(usize::MAX);
        let check = |i: usize| {
            // The first pair of a piece spans the previous piece's last record.
            let from = match i {
                0 => 0,
                _ => {
                    let body = &data[..starts[i] - 1];
                    memchr::memrchr(delim, body).map_or(0, |p| p + 1)
                }
            };
            let end = starts[i] + pieces[i].len();
            let hit = self.first_bad(&data[from..end], || worst.load(Ordering::Relaxed) < i);
            if hit.is_some() {
                worst.fetch_min(i, Ordering::Relaxed);
            }
            hit.map(|(_, lo, hi)| (from + lo, from + hi))
        };
        let hit = if parts > 1 {
            (0..pieces.len()).into_par_iter().find_map_first(check)
        } else {
            (0..pieces.len()).find_map(check)
        };
        if let Some((lo, hi)) = hit {
            let line = sort::count_records(&data[..lo], delim) + 1;
            self.report(label, line, &data[lo..hi]);
        }
        hit.is_none()
    }

    fn stream(&self, input: &mut Input, label: &str) -> Res<bool> {
        let delim = self.o.delim();
        let mut buf = Vec::new();
        // `buf` starts with the previous record, when there is one.
        let (mut prev, mut start, mut scan, mut n) = (None::<usize>, 0, 0, 0);
        loop {
            let eof = input.read(&mut buf, READ)? == 0;
            let mut base = 0;
            while start < buf.len() {
                let hi = memchr::memchr(delim, &buf[scan..]).map_or(buf.len(), |p| scan + p);
                if hi == buf.len() && !eof {
                    break;
                }
                n += 1;
                if prev.is_some_and(|end| self.bad(&buf[base..end], &buf[start..hi])) {
                    self.report(label, n, &buf[start..hi]);
                    return Ok(false);
                }
                (prev, base) = (Some(hi), start);
                start = hi + 1;
                scan = start;
            }
            if eof {
                return Ok(true);
            }
            buf.drain(..base);
            prev = prev.map(|end| end - base);
            start -= base;
            scan = buf.len();
        }
    }

    fn report(&self, label: &str, n: usize, line: &[u8]) {
        if self.o.check == Check::Diagnose {
            let mut msg = format!("hsort: {label}:{n}: disorder: ").into_bytes();
            msg.extend_from_slice(line);
            msg.push(self.o.delim());
            // Nothing useful can be done when stderr itself fails.
            let _ = std::io::stderr().write_all(&msg);
        }
    }
}

/// Whether the input is in order.
pub fn run(o: &Options, plan: &Plan, workers: usize) -> Res<bool> {
    let checker = Checker { o, plan };
    let path = o.files.first().map_or(Path::new("-"), |p| p);
    let label = shown(path);
    let failed = |e| Fault::Io(format!("open failed: {label}: {}", reason(&e)));
    let mut input = Input::open(path).map_err(failed)?;
    if let Input::File(f) = &input
        && !is_stdin(path)
        && f.metadata()
            .is_ok_and(|m| m.is_file() && m.len() >= MAP_MIN)
    {
        // SAFETY: the mapping is private and read-only. Truncating the file
        // while it is being checked is outside this tool's contract, as upstream.
        if let Ok(map) = unsafe { Mmap::map(f) } {
            return Ok(checker.mapped(&map, &label, workers));
        }
    }
    checker.stream(&mut input, &label)
}
