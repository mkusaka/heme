//! Scanning one large named file on several threads.
//!
//! Workers take fixed-size ranges in turn, each read with `pread` and extended to whole lines, and
//! scan them independently. The main thread prints the results in file order. A NUL byte needs
//! ripgrep's sequential rules, so the first one hands the rest of the file to the serial search,
//! which is why a range only prints once the range after it is known to be clean.
use crate::engine::{LineMatch, NL};
use crate::output::Hit;
use crate::search::{Env, Origin, Search};
use crate::sink::{Fail, Res};
use memchr::memchr;
use std::collections::BTreeMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};

const RANGE: u64 = 1 << 20;
const MIN_SIZE: u64 = 4 << 20;

pub enum Found {
    Count(u64),
    Lines(Vec<LineMatch>),
}

struct Range {
    data: Vec<u8>,
    found: Res<Found>,
    has_nul: bool,
}

pub fn worth_it(env: &Env, origin: Origin, size: u64) -> bool {
    let o = env.o;
    origin == Origin::Explicit
        && size >= MIN_SIZE
        && threads(o.threads) > 1
        && o.limit.is_none()
        && !o.passthru
        && !o.null_data
        && !o.multiline
        && (o.after | o.before) <= 64
        && matches!(
            o.encoding,
            crate::cli::Encoding::Auto | crate::cli::Encoding::None
        )
        && env.file_limit().is_none()
}

pub fn threads(asked: u64) -> usize {
    let n = if asked > 0 {
        asked as usize
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(12))
    };
    n.min(256)
}

/// Reads the lines that start in range `k`: a line belongs to the range holding its first byte.
fn read_range(f: &File, k: u64, size: u64) -> std::io::Result<Vec<u8>> {
    let lo = k * RANGE;
    let from = lo.saturating_sub(1);
    let hi = ((k + 1) * RANGE).min(size);
    let mut buf = vec![0; (hi - from) as usize];
    f.read_exact_at(&mut buf, from)?;
    let start = if lo == 0 {
        0
    } else {
        match memchr(NL, &buf) {
            Some(n) if from + (n as u64) + 1 < hi => n + 1,
            _ => return Ok(vec![]),
        }
    };
    // Finish the last line, which may run into later ranges.
    while (from + buf.len() as u64) < size && buf.last() != Some(&NL) {
        let at = from + buf.len() as u64;
        let n = (size - at).min(RANGE / 16) as usize;
        let old = buf.len();
        buf.resize(old + n, 0);
        f.read_exact_at(&mut buf[old..], at)?;
        if let Some(e) = memchr(NL, &buf[old..]) {
            buf.truncate(old + e + 1);
        }
    }
    buf.drain(..start.min(buf.len()));
    Ok(buf)
}

pub fn run(mut search: Search, f: &File, size: u64) -> Res<Hit> {
    let env = search.env();
    let mut head = [0u8; 4];
    let marked = f.read_exact_at(&mut head, 0).is_ok()
        && (head.starts_with(b"\xEF\xBB\xBF")
            || head.starts_with(b"\xFF\xFE")
            || head.starts_with(b"\xFE\xFF"));
    if marked && env.o.encoding == crate::cli::Encoding::Auto {
        return search.run(&mut { f }, Some((f, size)));
    }
    let count = size.div_ceil(RANGE);
    let workers = threads(env.o.threads).min(count as usize);
    let window = workers as u64 + 2;
    let next = AtomicU64::new(0);
    let stop = AtomicBool::new(false);
    // Finished ranges waiting for their turn, and the first range not yet taken by the printer.
    let state = Mutex::new((BTreeMap::<u64, Range>::new(), 0u64));
    let changed = Condvar::new();
    let fallback = std::thread::scope(|s| -> Res<bool> {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= count {
                        return;
                    }
                    let mut st = state.lock().unwrap();
                    while k >= st.1 + window && !stop.load(Ordering::Relaxed) {
                        st = changed.wait(st).unwrap();
                    }
                    drop(st);
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let r = match read_range(f, k, size) {
                        Err(e) => Range {
                            data: vec![],
                            found: Err(Fail::Read(e)),
                            has_nul: false,
                        },
                        Ok(data) => {
                            let has_nul = !env.o.text && memchr(0, &data).is_some();
                            let found = if has_nul {
                                Ok(Found::Count(0))
                            } else {
                                env.scan_range(&data)
                            };
                            Range {
                                data,
                                found,
                                has_nul,
                            }
                        }
                    };
                    state.lock().unwrap().0.insert(k, r);
                    changed.notify_all();
                }
            });
        }
        let finish = |r: Res<bool>| {
            stop.store(true, Ordering::Relaxed);
            // Take the lock so a worker between its check and its wait cannot miss the wake-up.
            drop(state.lock().unwrap());
            changed.notify_all();
            r
        };
        let mut held: Option<Range> = None;
        for k in 0..count {
            let mut st = state.lock().unwrap();
            let r = loop {
                if let Some(r) = st.0.remove(&k) {
                    break r;
                }
                st = changed.wait(st).unwrap();
            };
            st.1 = k + 1;
            drop(st);
            changed.notify_all();
            if r.has_nul {
                return finish(Ok(true));
            }
            if let Some(h) = held.replace(r) {
                let done = h.found.and_then(|x| search.range(&h.data, x));
                if let Err(e) = done {
                    return finish(Err(e));
                }
            }
        }
        if let Some(h) = held {
            let done = h.found.and_then(|x| search.range(&h.data, x));
            if let Err(e) = done {
                return finish(Err(e));
            }
        }
        finish(Ok(false))
    })?;
    if fallback {
        return search.resume(f, size);
    }
    search.finish_ranges(size)
}
