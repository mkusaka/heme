//! Two files: reading them, the shortcuts for equal and binary ones, and the comparison.
use crate::compare::{Comparison, Stats, context_gap};
use crate::files::{Code, Failure, File, Kind, Pair, Source, warn};
use crate::fold::same_lines;
use crate::lines::{Window, advance, count_newlines, line_count, rewind};
use crate::options::{Options, Style};
use crate::render::{Out, render};
use crate::simd::{V32, load as lanes};
use crate::sys;
use std::borrow::Cow;
use std::os::fd::{AsRawFd, OwnedFd};

/// A NUL byte among this many bytes at the start makes a file binary.
const PROBE: usize = 4096;
/// The size of the blocks two streams are read in.
pub const BATCH: usize = 256 * 1024;
/// Files are scanned in chunks that fit in the second cache.
pub const SCAN_CHUNK: usize = 64 * 1024;
/// What one worker reads before the workers wait for each other.
const STRIPE: usize = 16 * SCAN_CHUNK;
/// Files up to this size are read whole.
const WHOLE_MAX: usize = 128 * 1024;

pub fn is_binary(d: &[u8]) -> bool {
    memchr::memchr(0, &d[..d.len().min(PROBE)]).is_some()
}

fn unfinished(d: &[u8]) -> bool {
    d.last().is_some_and(|b| *b != b'\n')
}

pub fn open(path: &[u8]) -> Result<OwnedFd, i32> {
    if path.is_empty() {
        return Err(libc::ENOENT);
    }
    sys::open(path, libc::O_RDONLY, 0)
}

/// The size of an open regular file, when reading it would give that many bytes. Linux pseudo
/// files report sizes that are wrong, always without allocated blocks.
fn trusted_len(fd: &OwnedFd) -> Option<u64> {
    let st = sys::fstat(fd.as_raw_fd()).ok()?;
    let regular = st.st_mode & libc::S_IFMT == libc::S_IFREG;
    (regular && (!cfg!(target_os = "linux") || st.st_blocks > 0)).then_some(st.st_size as u64)
}

/// Reads an operand of `--apply`, or a side that is not a plain file.
pub fn read_operand(path: &[u8]) -> Result<Vec<u8>, Failure> {
    let shown = |name: &[u8]| {
        let name = if name.is_empty() { b"''" } else { name };
        let name = String::from_utf8_lossy(name).into_owned().into_bytes();
        move |e| Failure::Input(name, e)
    };
    if path == b"-" {
        return sys::read_all(0, 0).map_err(shown(b"<stdin>"));
    }
    let fd = open(path).map_err(shown(path))?;
    let size = trusted_len(&fd).unwrap_or(0);
    sys::read_all(fd.as_raw_fd(), size as usize).map_err(shown(path))
}

/// Opens a side and reports a failure.
fn open_side(f: &File) -> Option<OwnedFd> {
    open(&f.path)
        .map_err(|e| warn(&f.path, &format!(": {}", sys::message(e))))
        .ok()
}

/// Compares two descriptors block by block and stops at the first difference. `None` is an empty
/// input.
fn same_streams(p: &Pair, fds: [Option<i32>; 2]) -> Result<bool, Failure> {
    struct Side {
        buf: Vec<u8>,
        at: usize,
        end: usize,
    }
    let mut sides = [(); 2].map(|()| Side {
        buf: vec![0; BATCH],
        at: 0,
        end: 0,
    });
    loop {
        for ((s, fd), f) in sides.iter_mut().zip(fds).zip([&p.a, &p.b]) {
            if s.at == s.end {
                s.at = 0;
                s.end = match fd {
                    None => 0,
                    Some(fd) => sys::read(fd, &mut s.buf, None)
                        .map_err(|e| Failure::Input(f.path.clone(), e))?,
                };
            }
        }
        let [a, b] = &mut sides;
        let (na, nb) = (a.end - a.at, b.end - b.at);
        let n = na.min(nb);
        if n == 0 {
            return Ok(na == nb);
        }
        if a.buf[a.at..a.at + n] != b.buf[b.at..b.at + n] {
            return Ok(false);
        }
        a.at += n;
        b.at += n;
    }
}

fn plain_columns(o: &Options) -> bool {
    o.style == Style::Columns && !o.suppress_common
}

/// Whether both texts are the same once each carriage return before a newline is gone.
pub fn same_without_cr(a: &[u8], b: &[u8]) -> bool {
    // `cr` has a carriage return and a newline where `lf` has a newline only.
    let extra = |cr: &[u8], i: usize, lf: &[u8], j: usize| {
        cr[i..].starts_with(b"\r\n") && lf[j] == b'\n' && (j == 0 || lf[j - 1] != b'\r')
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a.len() - i >= 32 && b.len() - j >= 32 {
            let n = crate::simd::differs(a, i, b, j).trailing_zeros() as usize;
            i += n;
            j += n;
            if n == 32 {
                continue;
            }
        } else if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        if extra(a, i, b, j) {
            i += 2;
            j += 1;
        } else if extra(b, j, a, i) {
            i += 1;
            j += 2;
        } else {
            return false;
        }
    }
    i == a.len() && j == b.len()
}

/// The newlines of `a` when it equals `b`, in one pass over both.
pub fn equal_lines(a: &[u8], b: &[u8]) -> Option<usize> {
    if a.len() != b.len() {
        return None;
    }
    let nl = V32::splat(b'\n');
    let mut total = 0;
    // A lane counts up to 255 newlines.
    for (a, b) in a.chunks(255 * 128).zip(b.chunks(255 * 128)) {
        let mut sums = [V32::splat(0); 4];
        let mut at = 0;
        while a.len() - at >= 128 {
            let v = [0, 32, 64, 96].map(|i| lanes(a, at + i));
            let e = |k: usize| v[k].eq(lanes(b, at + 32 * k));
            if !e(0).and(e(1)).and(e(2).and(e(3))).all() {
                return None;
            }
            for (l, v) in sums.iter_mut().zip(v) {
                *l = l.sub(v.eq(nl));
            }
            at += 128;
        }
        if a[at..] != b[at..] {
            return None;
        }
        total += sums.iter().map(|l| l.sum()).sum::<usize>() + count_newlines(&a[at..]);
    }
    Some(total)
}

/// Removes carriage returns before newlines and ends the last line, as the options ask.
fn prepare(d: &[u8], o: &Options, script: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len() + 1);
    let mut from = 0;
    if o.strip_cr {
        for at in memchr::memchr_iter(b'\r', d) {
            if d.get(at + 1) == Some(&b'\n') {
                out.extend_from_slice(&d[from..at]);
                from = at + 1;
            }
        }
    }
    out.extend_from_slice(&d[from..]);
    if script && unfinished(d) {
        out.push(b'\n');
    }
    out
}

/// Lines left out before and after the texts in hand.
#[derive(Clone, Copy, Default)]
struct Omitted {
    before: usize,
    after: usize,
}

fn stats_line(o: &Options, p: &Pair, s: Stats) -> Code {
    let text = format!(": +{} -{} ({} unchanged)\n", s.added, s.deleted, s.equal);
    p.message(o, ["", " -> ", &text])?;
    Ok(i32::from(s.added + s.deleted > 0))
}

/// The answer for two equal texts.
fn same_result(o: &Options, p: &Pair, binary: bool, lines: usize) -> Code {
    if !o.stat || o.brief {
        return Ok(0);
    }
    if binary {
        return p.identical(o);
    }
    let same = Stats {
        added: 0,
        deleted: 0,
        equal: lines,
    };
    stats_line(o, p, same)
}

/// Compares the lines and prints. `cut` is the window both texts were cut to.
fn report(
    a: &[u8],
    b: &[u8],
    o: &Options,
    p: &Pair,
    omitted: Omitted,
    cut: Option<&Window>,
) -> Code {
    let columns = plain_columns(o) && !o.brief && !o.stat;
    if !columns && !o.stat && o.rules.normalizes() {
        // One pass without copies is enough for equal files and for a yes or no.
        if same_lines(a, b, o.rules) {
            return Ok(0);
        }
        if o.brief && !o.rules.ignore_blank {
            return p.differ(o);
        }
    }
    let c = match cut {
        Some(w) => Comparison::trimmed(a, b, o.rules, w, o.margin()),
        None => Comparison::new(a, b, o.rules, o.margin()),
    };
    if o.stat && !o.brief {
        let mut s = c.stats();
        s.equal += omitted.before + omitted.after;
        return stats_line(o, p, s);
    }
    let changed = c.changed();
    if !changed && !columns {
        return Ok(0);
    }
    if o.brief {
        return p.differ(o);
    }
    let mut out = Out::new();
    p.preamble(&mut out, o);
    render(&mut out, &c, o, omitted.before)?;
    out.flush()?;
    Ok(i32::from(changed))
}

/// Cuts both texts to the lines around the changes, so that no index covers the equal ends.
fn text_window(a: &[u8], b: &[u8], o: &Options, p: &Pair, mut omitted: Omitted) -> Code {
    if plain_columns(o) && !o.stat || a.len() + b.len() < 4096 {
        return report(a, b, o, p, omitted, None);
    }
    let w = Window::new(a, b, context_gap(o.margin()));
    omitted.before += w.base;
    if o.stat {
        omitted.after += line_count(&a[w.a_end..]);
    }
    let cut = (!o.rules.normalizes()).then_some(&w);
    let (a, b) = (&a[w.start..w.a_end], &b[w.start..w.b_end]);
    report(a, b, o, p, omitted, cut)
}

/// Applies the options that change the text before it is compared.
fn stripped(a: &[u8], b: &[u8], o: &Options, p: &Pair, script: bool) -> Code {
    let columns = plain_columns(o) && !o.brief && !o.stat;
    let folds = o.rules.normalizes() || o.rules.ignore_blank;
    if o.strip_cr && !script && !columns && !o.stat && !folds {
        if same_without_cr(a, b) {
            return Ok(0);
        }
        if o.brief {
            return p.differ(o);
        }
    }
    let ready = |d| {
        let change = script && unfinished(d) || o.strip_cr && memchr::memchr(b'\r', d).is_some();
        if change {
            Cow::Owned(prepare(d, o, script))
        } else {
            Cow::Borrowed(d)
        }
    };
    text_window(&ready(a), &ready(b), o, p, Omitted::default())
}

/// Compares two whole inputs.
pub fn loaded(a: &[u8], b: &[u8], o: &Options, p: &Pair) -> Code {
    let binary = !o.text && (is_binary(a) || is_binary(b));
    let script =
        matches!(o.style, Style::Ed | Style::ForwardEd) && (!o.brief || o.ignores()) && !o.stat;
    // A script cannot say that the last line has no newline.
    let warned = script && !binary && (unfinished(a) || unfinished(b));
    if !warned && (binary || o.brief || !plain_columns(o)) && a == b {
        return same_result(o, p, binary, if o.stat { line_count(a) } else { 0 });
    }
    if binary || o.brief && !o.ignores() {
        return p.differ(o);
    }
    if !warned && !o.strip_cr {
        return text_window(a, b, o, p, Omitted::default());
    }
    if warned {
        for (d, name) in [a, b].into_iter().zip(p.shown(o)) {
            if unfinished(d) {
                warn(name, ": No newline at end of file\n");
            }
        }
    }
    let code = stripped(a, b, o, p, script)?;
    Ok(if warned { 2 } else { code })
}

/// How far two files are known to be equal from `start` on, in whole chunks. A failed or short
/// read ends the run like a difference.
fn equal_until(a: i32, b: i32, start: usize, end: usize) -> usize {
    let mut buffers = [(); 2].map(|()| vec![0; SCAN_CHUNK]);
    let mut at = start;
    while at < end {
        let n = SCAN_CHUNK.min(end - at);
        let [x, y] = &mut buffers;
        let full = |fd, buf: &mut [u8]| fill(fd, buf, at).is_ok_and(|whole| whole);
        if !full(a, &mut x[..n]) || !full(b, &mut y[..n]) || x[..n] != y[..n] {
            break;
        }
        at += n;
    }
    at
}

/// Checks `start..end` with `width` workers. Equal ranges after the first difference do not count.
fn prefix_wave(a: i32, b: i32, start: usize, end: usize, width: usize) -> usize {
    if width == 1 {
        return equal_until(a, b, start, end);
    }
    let mut cuts = vec![start; width + 1];
    cuts[width] = end;
    for k in (1..width).rev() {
        let chunks = (cuts[k + 1] - start).div_ceil(SCAN_CHUNK);
        cuts[k] = start + chunks * k / (k + 1) * SCAN_CHUNK;
    }
    let stops: Vec<usize> = std::thread::scope(|s| {
        let work = |k: usize| {
            let (from, to) = (cuts[k], cuts[k + 1]);
            move || equal_until(a, b, from, to)
        };
        let others: Vec<_> = (1..width)
            .map(|k| std::thread::Builder::new().spawn_scoped(s, work(k)))
            .collect();
        let first = work(0)();
        // A range without a worker counts as not checked.
        let rest = (1..width)
            .zip(others)
            .map(|(k, t)| t.ok().and_then(|t| t.join().ok()).unwrap_or(cuts[k]));
        std::iter::once(first).chain(rest).collect()
    });
    let short = (0..width - 1).find(|k| stops[*k] < cuts[k + 1]);
    stops[short.unwrap_or(width - 1)]
}

/// Checks `start..end` in waves, so that a difference near the start stops the reading soon.
pub fn parallel_prefix(a: i32, b: i32, start: usize, end: usize, width: usize) -> usize {
    let mut at = start;
    while at < end {
        let stop = end.min(at + width * STRIPE);
        at = prefix_wave(a, b, at, stop, width.min((stop - at).div_ceil(SCAN_CHUNK)));
        if at < stop {
            break;
        }
    }
    at
}

/// Fills `buf` from the file position `at`. False when the file ends before.
fn fill(fd: i32, buf: &mut [u8], at: usize) -> Result<bool, i32> {
    let mut n = 0;
    while n < buf.len() {
        match sys::read(fd, &mut buf[n..], Some((at + n) as u64))? {
            0 => return Ok(false),
            got => n += got,
        }
    }
    Ok(true)
}

/// Two open files of known size, with a buffer for a range of each.
struct Scan<'a> {
    o: &'a Options,
    p: &'a Pair,
    fds: [i32; 2],
    len: [usize; 2],
    buf: [Vec<u8>; 2],
    /// Bytes known to be equal at both ends, in whole chunks.
    prefix: usize,
    suffix: usize,
    /// Lines in `prefix` (when `counted`) and in `suffix` (for statistics).
    lines: Omitted,
    counted: bool,
}

impl Scan<'_> {
    /// Reads a range of both files, each given by its start and end.
    fn read(&mut self, ranges: [(usize, usize); 2]) -> Result<bool, Failure> {
        for (k, (from, to)) in ranges.into_iter().enumerate() {
            let buf = &mut self.buf[k];
            buf.resize(to - from, 0);
            let path = if k == 0 {
                &self.p.a.path
            } else {
                &self.p.b.path
            };
            if !fill(self.fds[k], buf, from).map_err(|e| Failure::Input(path.clone(), e))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Compares the files from both ends and then the changed middle. `None` when a file got
    /// shorter or cannot be mapped; the caller then reads both as streams.
    fn run(mut self) -> Result<Option<i32>, Failure> {
        let (o, p, [na, nb]) = (self.o, self.p, self.len);
        let quick = o.brief && !o.ignores();
        if quick && na != nb {
            return p.differ(o).map(Some);
        }
        if na.max(nb) <= WHOLE_MAX && (!o.brief || na.max(nb) <= 2 * PROBE) {
            if !self.read([(0, na), (0, nb)])? {
                return Ok(None);
            }
            return loaded(&self.buf[0], &self.buf[1], o, p).map(Some);
        }
        let shorter = na.min(nb);
        let mut binary = false;
        let mut last = b'\n';
        // Equal files of the same size need no line numbers, unless for statistics.
        let count = o.stat || na != nb;
        let fork_at = STRIPE + if o.brief { PROBE } else { 0 };
        loop {
            let at = self.prefix;
            let step = if at == 0 && o.brief {
                PROBE
            } else {
                SCAN_CHUNK
            };
            if !self.read([(at, na.min(at + step)), (at, nb.min(at + step))])? {
                return Ok(None);
            }
            let [a, b] = &self.buf;
            if at == 0 {
                binary = !o.text && (is_binary(a) || is_binary(b));
                self.counted = count && (o.stat || !o.brief && !binary);
            }
            if self.counted {
                let Some(n) = equal_lines(a, b) else { break };
                self.lines.before += n;
                last = a.last().copied().unwrap_or(last);
            } else if a != b {
                break;
            }
            self.prefix += a.len();
            if self.prefix == shorter {
                break;
            }
            // Workers pay only for a long file that is probably equal: its start and its end are.
            if !count && na >= 128 * STRIPE && self.prefix == fork_at {
                let [a, b] = self.fds;
                if equal_until(a, b, na - SCAN_CHUNK, na) != na {
                    continue;
                }
                let width = std::thread::available_parallelism().map_or(1, usize::from);
                self.prefix = parallel_prefix(a, b, self.prefix, na, width.min(4));
                if self.prefix == na {
                    break;
                }
            }
        }
        // These need the equal lines too.
        let all_lines =
            !o.stat && (plain_columns(o) || matches!(o.style, Style::Ed | Style::ForwardEd));
        if na == nb && self.prefix == na && (!all_lines || binary || quick) {
            let lines = self.lines.before + usize::from(last != b'\n');
            return same_result(o, p, binary, lines).map(Some);
        }
        if binary || quick {
            return p.differ(o).map(Some);
        }
        let whole = o.strip_cr || all_lines;
        if !whole {
            if !self.find_suffix()? {
                return Ok(None);
            }
            match self.middle()? {
                Middle::Done(code) => return Ok(Some(code)),
                Middle::Short => return Ok(None),
                Middle::Map => {}
            }
        }
        let map = |fd: i32| {
            // SAFETY: the map is read only. Like any mapping it faults if another process
            // truncates the file, which the pinned version accepts too.
            unsafe { memmap2::Mmap::map(fd) }.ok()
        };
        let (Some(a), Some(b)) = (map(self.fds[0]), map(self.fds[1])) else {
            return Ok(None);
        };
        if a.len() < na || b.len() < nb {
            return Ok(None);
        }
        let (a, b) = (&a[..na], &b[..nb]);
        if whole {
            return loaded(a, b, o, p).map(Some);
        }
        let edges = (self.prefix, self.suffix);
        mapped(a, b, edges, self.lines, self.counted, o, p).map(Some)
    }

    /// Finds the equal chunks at the end. False when a file got shorter.
    fn find_suffix(&mut self) -> Result<bool, Failure> {
        let [na, nb] = self.len;
        let limit = na.min(nb) - self.prefix;
        while self.suffix < limit {
            let n = SCAN_CHUNK.min(limit - self.suffix);
            let (ea, eb) = (na - self.suffix, nb - self.suffix);
            if !self.read([(ea - n, ea), (eb - n, eb)])? {
                return Ok(false);
            }
            let [a, b] = &self.buf;
            if self.o.stat {
                let Some(n) = equal_lines(a, b) else { break };
                self.lines.after += n + usize::from(self.suffix == 0 && unfinished(a));
            } else if a != b {
                break;
            }
            self.suffix += n;
        }
        Ok(true)
    }

    /// Reads a small changed middle with some equal text around it instead of mapping the files.
    fn middle(&mut self) -> Result<Middle, Failure> {
        let (o, [na, nb]) = (self.o, self.len);
        let (prefix, suffix) = (self.prefix, self.suffix);
        let small = |n: usize| n - prefix - suffix <= WHOLE_MAX;
        let known = self.counted || prefix == 0;
        if !known || prefix + suffix == 0 || o.margin() > 64 || !small(na) || !small(nb) {
            return Ok(Middle::Map);
        }
        let from = prefix.saturating_sub(PROBE);
        let to_a = na.min(na - suffix + PROBE);
        let to_b = nb - (na - to_a);
        if !self.read([(from, to_a), (from, to_b)])? {
            return Ok(Middle::Short);
        }
        let [a, b] = &self.buf;
        let edges = (prefix - from, to_a - (na - suffix));
        let margin = context_gap(o.margin()) + 1;
        let enough = (from == 0 || count_newlines(&a[..edges.0]) > margin)
            && (to_a == na || count_newlines(&a[a.len() - edges.1..]) >= margin);
        if !enough {
            return Ok(Middle::Map);
        }
        mapped(a, b, edges, self.lines, true, o, self.p).map(Middle::Done)
    }
}

enum Middle {
    Done(i32),
    /// A file got shorter.
    Short,
    /// The files have to be mapped.
    Map,
}

/// Compares the middle of two texts with equal ends of the sizes `edges`. Those ends can cut a
/// line, so some lines around the middle are kept. `lines` counts the lines of both ends, the
/// first one only if `counted`.
fn mapped(
    a: &[u8],
    b: &[u8],
    edges: (usize, usize),
    mut lines: Omitted,
    counted: bool,
    o: &Options,
    p: &Pair,
) -> Code {
    let (prefix, suffix) = edges;
    if edges == (0, 0) {
        return text_window(a, b, o, p, Omitted::default());
    }
    let margin = context_gap(o.margin()).min(a.len()) + 1;
    let start = rewind(a, prefix, margin);
    let end = advance(a, a.len() - suffix, margin);
    if counted {
        lines.before -= count_newlines(&a[start..prefix]);
    } else {
        lines.before = count_newlines(&a[..start]);
    }
    if o.stat {
        lines.after -= line_count(&a[a.len() - suffix..end]);
    }
    let b = &b[start..b.len() - (a.len() - end)];
    text_window(&a[start..end], b, o, p, lines)
}

fn contents(o: &Options, p: &Pair) -> Code {
    let (a, b) = (&p.a, &p.b);
    let quick = o.brief && !o.ignores();
    let may_skip = !o.stat && o.style != Style::Columns;
    if a.source == Source::Stdin && b.source == Source::Stdin {
        if may_skip {
            return Ok(0);
        }
        let d = read_operand(b"-")?;
        return loaded(&d, &d, o, p);
    }
    if a.source == Source::Disk && b.source == Source::Disk {
        if may_skip && a.id == b.id {
            return Ok(0);
        }
        let plain = |f: &File| f.allocated && f.kind == Kind::File;
        if quick && a.len != b.len && plain(a) && plain(b) {
            // The sizes say enough, even when a file cannot be opened.
            return p.differ(o);
        }
        // Both are opened first, so that both failures are reported.
        let (Some(fa), Some(fb)) = (open_side(a), open_side(b)) else {
            return Ok(2);
        };
        let fds = [fa.as_raw_fd(), fb.as_raw_fd()];
        let (na, nb) = (trusted_len(&fa), trusted_len(&fb));
        if let (Some(na), Some(nb)) = (na, nb) {
            let scan = Scan {
                o,
                p,
                fds,
                len: [na as usize, nb as usize],
                buf: Default::default(),
                prefix: 0,
                suffix: 0,
                lines: Omitted::default(),
                counted: false,
            };
            if let Some(code) = scan.run()? {
                return Ok(code);
            }
        }
        if quick {
            return if same_streams(p, fds.map(Some))? {
                Ok(0)
            } else {
                p.differ(o)
            };
        }
        let get = |fd, n: Option<u64>, f: &File| {
            sys::read_all(fd, n.unwrap_or(0) as usize)
                .map_err(|e| Failure::Input(f.path.clone(), e))
        };
        let (da, db) = (get(fds[0], na, a)?, get(fds[1], nb, b)?);
        return loaded(&da, &db, o, p);
    }
    // At least one side is standard input or missing.
    if quick {
        let mut held = None;
        let mut fd = |f: &File| match f.source {
            Source::Stdin => Ok(Some(0)),
            Source::Disk => {
                let fd = open(&f.path).map_err(|e| Failure::Input(f.path.clone(), e))?;
                Ok::<_, Failure>(Some(held.insert(fd).as_raw_fd()))
            }
            _ => Ok(None),
        };
        let fds = [fd(a)?, fd(b)?];
        return if same_streams(p, fds)? {
            Ok(0)
        } else {
            p.differ(o)
        };
    }
    let get = |f: &File| match f.source {
        Source::Missing => Ok(Vec::new()),
        _ => read_operand(&f.path),
    };
    loaded(&get(a)?, &get(b)?, o, p)
}

/// Compares two files, and reports identical ones when asked.
pub fn compare(o: &Options, p: &Pair) -> Code {
    let code = contents(o, p)?;
    if code == 0 && (!o.stat || o.brief) {
        return p.identical(o);
    }
    Ok(code)
}
