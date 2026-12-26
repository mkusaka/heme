//! Line starts, and the edges two texts share.
use crate::simd::{V32, common_prefix, differs, load};
use memchr::{memchr, memchr_iter, memrchr};

/// Sizes the index of a large text from its first 16 KiB instead of reading it twice.
fn estimate_lines(d: &[u8]) -> usize {
    if d.len() < 65536 {
        return (d.len() >> 5) + 2;
    }
    match memchr_iter(b'\n', &d[..16384]).count() {
        0 => (d.len() >> 14) + 16,
        n => (d.len() >> 14) * (n + (n >> 3) + 1) + 64,
    }
}

/// The start of each line and the end of the last one.
pub fn split_starts(d: &[u8]) -> Vec<usize> {
    let mut starts = Vec::with_capacity(estimate_lines(d) + 1);
    starts.push(0);
    let mut push = |base: usize, mut mask: u64| {
        while mask != 0 {
            starts.push(base + mask.trailing_zeros() as usize + 1);
            mask &= mask - 1;
        }
    };
    let nl = V32::splat(b'\n');
    let mut base = 0;
    while d.len() - base >= 128 {
        let c = [0, 32, 64, 96].map(|i| load(d, base + i).eq(nl));
        if c[0].or(c[1]).or(c[2].or(c[3])).any() {
            let two = |a: V32, b: V32| u64::from(a.mask()) | u64::from(b.mask()) << 32;
            push(base, two(c[0], c[1]));
            push(base + 64, two(c[2], c[3]));
        }
        base += 128;
    }
    while d.len() - base >= 32 {
        push(base, u64::from(load(d, base).eq(nl).mask()));
        base += 32;
    }
    for (i, b) in d.iter().enumerate().skip(base) {
        if *b == b'\n' {
            starts.push(i + 1);
        }
    }
    if starts[starts.len() - 1] < d.len() {
        starts.push(d.len());
    }
    starts
}

/// The end of the last whole line within the first `p` bytes.
pub fn snap_prefix(a: &[u8], p: usize) -> usize {
    if p == 0 || a[p - 1] == b'\n' {
        p
    } else {
        memrchr(b'\n', &a[..p]).map_or(0, |i| i + 1)
    }
}

/// Newlines among equal bytes, counted in lanes that hold up to 255.
struct Tally {
    lanes: V32,
    blocks: usize,
    lines: usize,
}

impl Tally {
    fn new() -> Tally {
        Tally {
            lanes: V32::splat(0),
            blocks: 0,
            lines: 0,
        }
    }
    /// Compares 128 bytes, and counts them when all are equal.
    #[inline(always)]
    fn block(&mut self, a: &[u8], i: usize, b: &[u8], j: usize) -> bool {
        let nl = V32::splat(b'\n');
        let v = [0, 32, 64, 96].map(|k| load(a, i + k));
        let e = |k: usize| v[k].eq(load(b, j + k * 32));
        if !e(0).and(e(1)).and(e(2).and(e(3))).all() {
            return false;
        }
        for v in v {
            self.lanes = self.lanes.sub(v.eq(nl));
        }
        self.blocks += 1;
        if self.blocks == 63 {
            self.settle();
        }
        true
    }
    fn settle(&mut self) {
        self.lines += self.lanes.sum();
        self.lanes = V32::splat(0);
        self.blocks = 0;
    }
}

/// How many bytes agree at the start, and the newlines among them.
pub fn common_prefix_with_lines(a: &[u8], b: &[u8]) -> (usize, usize) {
    let n = a.len().min(b.len());
    let mut t = Tally::new();
    let mut at = 0;
    while n - at >= 128 && t.block(a, at, b, at) {
        at += 128;
    }
    t.settle();
    let rest = common_prefix(&a[at..n], &b[at..n]);
    let lines = memchr_iter(b'\n', &a[at..at + rest]).count();
    (at + rest, t.lines + lines)
}

/// The bytes of whole lines that agree at the end, after the first `skip` bytes, and the newlines
/// among them.
pub fn common_suffix_lines(a: &[u8], b: &[u8], skip: usize) -> (usize, usize) {
    let limit = a.len().min(b.len()) - skip;
    let (x, y) = (&a[a.len() - limit..], &b[b.len() - limit..]);
    let mut t = Tally::new();
    let mut at = limit;
    while at >= 128 && t.block(x, at - 128, y, at - 128) {
        at -= 128;
    }
    t.settle();
    let counted = at;
    loop {
        if at < 32 {
            while at > 0 && x[at - 1] == y[at - 1] {
                at -= 1;
            }
            break;
        }
        let d = differs(x, at - 32, y, at - 32);
        if d != 0 {
            at -= d.leading_zeros() as usize;
            break;
        }
        at -= 32;
    }
    let lines = t.lines + memchr_iter(b'\n', &x[at..counted]).count();
    let n = limit - at;
    if n == 0 {
        return (0, 0);
    }
    let (sa, sb) = (a.len() - n, b.len() - n);
    let whole = |d: &[u8], at: usize| at == 0 || d[at - 1] == b'\n';
    if whole(a, sa) && whole(b, sb) {
        return (n, lines);
    }
    memchr(b'\n', &a[sa..]).map_or((0, 0), |i| (n - i - 1, lines - 1))
}

/// Up to `lines` lines back from `at`, which is a line start.
pub fn rewind(d: &[u8], mut at: usize, mut lines: usize) -> usize {
    while at > 0 && lines > 0 {
        at = snap_prefix(d, at - 1);
        lines -= 1;
    }
    at
}

/// Up to `lines` lines forward from `at`.
pub fn advance(d: &[u8], mut at: usize, mut lines: usize) -> usize {
    if lines >= 4 {
        let nl = V32::splat(b'\n');
        while d.len() - at >= 32 {
            let mut mask = load(d, at).eq(nl).mask();
            let n = mask.count_ones() as usize;
            if n < lines {
                lines -= n;
                at += 32;
                continue;
            }
            for _ in 1..lines {
                mask &= mask - 1;
            }
            return at + mask.trailing_zeros() as usize + 1;
        }
    }
    while at < d.len() && lines > 0 {
        at = memchr(b'\n', &d[at..]).map_or(d.len(), |i| at + i + 1);
        lines -= 1;
    }
    at
}

pub fn count_newlines(d: &[u8]) -> usize {
    memchr_iter(b'\n', d).count()
}

/// Newlines, and a last line without one.
pub fn line_count(d: &[u8]) -> usize {
    count_newlines(d) + usize::from(d.last().is_some_and(|b| *b != b'\n'))
}

/// The lines around all changes, with some equal ones at both ends.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// The first byte on both sides.
    pub start: usize,
    pub a_end: usize,
    pub b_end: usize,
    /// Lines before `start`.
    pub base: usize,
    /// Equal lines at the start and at the end of the window.
    pub lead: usize,
    pub trail: usize,
}

impl Window {
    pub fn new(a: &[u8], b: &[u8], context: usize) -> Window {
        let (raw, lines) = common_prefix_with_lines(a, b);
        let prefix = snap_prefix(a, raw);
        let (suffix, _) = common_suffix_lines(a, b, prefix);
        let start = rewind(a, prefix, context);
        let a_suffix = a.len() - suffix;
        let a_end = advance(a, a_suffix, context);
        let b_end = advance(b, b.len() - suffix, context);
        let lead = line_count(&a[start..prefix]);
        Window {
            start,
            a_end,
            b_end,
            base: lines - lead,
            lead,
            trail: line_count(&a[a_suffix..a_end]),
        }
    }
}
