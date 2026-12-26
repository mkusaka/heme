//! The edit script between two lists of lines.
//!
//! The choice among equally good scripts is visible in the output, so the search order, the
//! heuristics and their limits follow the pinned Blood version (`pkg/diff`).
pub mod classes;
pub mod search;
pub mod sparse;
mod sync;

/// The multiplier of the line hashes.
const HASH_MIX: u64 = 0xd134_2543_de82_ef95;

use crate::simd::same;
use classes::{DROP, Dictionary, KEEP};
use search::{Search, Work};

/// Lines of a text: `lines.at(i)` includes its newline.
#[derive(Clone, Copy)]
pub struct Lines<'a> {
    pub data: &'a [u8],
    /// The start of each line and the end of the last one.
    pub starts: &'a [usize],
}

impl<'a> Lines<'a> {
    pub fn len(&self) -> usize {
        self.starts.len() - 1
    }
    #[inline(always)]
    pub fn at(&self, i: usize) -> &'a [u8] {
        &self.data[self.starts[i]..self.starts[i + 1]]
    }
    /// The length of line `i`.
    #[inline(always)]
    fn width(&self, i: usize) -> usize {
        self.starts[i + 1] - self.starts[i]
    }
    /// Whether line `i` is line `j` of `other`.
    #[inline(always)]
    fn same(&self, i: usize, other: Lines, j: usize) -> bool {
        same(self.at(i), other.at(j))
    }
    pub fn slice(&self, from: usize, to: usize) -> Lines<'a> {
        Lines {
            data: self.data,
            starts: &self.starts[from..=to],
        }
    }
    /// The bytes of lines `from..to`.
    pub fn bytes(&self, from: usize, to: usize) -> &'a [u8] {
        &self.data[self.starts[from]..self.starts[to]]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Equal,
    Delete,
    Insert,
}

/// `a_len` lines at `a` and `b_len` lines at `b`. A deletion has no `b_len`, an insertion no
/// `a_len`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Edit {
    pub op: Op,
    pub a: usize,
    pub a_len: usize,
    pub b: usize,
    pub b_len: usize,
}

impl Edit {
    pub fn equal(a: usize, b: usize, n: usize) -> Edit {
        Edit {
            op: Op::Equal,
            a,
            a_len: n,
            b,
            b_len: n,
        }
    }
    pub fn delete(a: usize, n: usize, b: usize) -> Edit {
        Edit {
            op: Op::Delete,
            a,
            a_len: n,
            b,
            b_len: 0,
        }
    }
    pub fn insert(a: usize, b: usize, n: usize) -> Edit {
        Edit {
            op: Op::Insert,
            a,
            a_len: 0,
            b,
            b_len: n,
        }
    }
}

/// How hard to look for the smallest script.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Standard,
    /// No heuristics, up to this distance.
    Exact(usize),
}

/// `floor(sqrt(n))` rounded down to a power of two.
fn root_scale(n: usize) -> usize {
    if n < 4 { 1 } else { 1 << (n.ilog2() / 2) }
}

// The marks of `classes`: every value but `KEEP` stands for a changed line.

/// Slides each run of changed lines over identical neighbors, to join it with other runs and to
/// line it up with a change on the other side. The last possible position is the default.
fn slide(t: Lines, changed: &mut [u8], other: &[u8]) {
    let n = changed.len();
    let (mut i, mut j) = (0, 0);
    let skip = |j: &mut usize| {
        while other.get(*j).is_some_and(|m| *m != KEEP) {
            *j += 1;
        }
    };
    while i < n {
        while i < n && changed[i] == KEEP {
            skip(&mut j);
            i += 1;
            j += 1;
        }
        if i == n {
            break;
        }
        let mut start = i;
        while i < n && changed[i] != KEEP {
            i += 1;
        }
        skip(&mut j);
        let mut align;
        loop {
            let size = i - start;
            while start > 0 && t.same(start - 1, t, i - 1) {
                start -= 1;
                i -= 1;
                changed[start] = DROP;
                changed[i] = KEEP;
                while start > 0 && changed[start - 1] != KEEP {
                    start -= 1;
                }
                j -= 1;
                while j > 0 && other[j] != KEEP {
                    j -= 1;
                }
            }
            align = (j > 0 && other[j - 1] != KEEP).then_some(i);
            while i < n && t.same(start, t, i) {
                changed[start] = KEEP;
                changed[i] = DROP;
                start += 1;
                i += 1;
                while i < n && changed[i] != KEEP {
                    i += 1;
                }
                j += 1;
                while other.get(j).is_some_and(|m| *m != KEEP) {
                    align = Some(i);
                    j += 1;
                }
            }
            if i - start == size {
                break;
            }
        }
        if let Some(stop) = align {
            while stop < i {
                start -= 1;
                i -= 1;
                changed[start] = DROP;
                changed[i] = KEEP;
                j -= 1;
                while j > 0 && other[j] != KEEP {
                    j -= 1;
                }
            }
        }
    }
}

/// Turns the marks of both sides into edits, each deletion before its insertion.
fn append(out: &mut Vec<Edit>, left: &[u8], right: &[u8], a0: usize, b0: usize) {
    let (mut i, mut j) = (0, 0);
    while i < left.len() || j < right.len() {
        let (ai, bj) = (i, j);
        while left.get(i).is_some_and(|m| *m != KEEP) {
            i += 1;
        }
        while right.get(j).is_some_and(|m| *m != KEEP) {
            j += 1;
        }
        if i > ai {
            out.push(Edit::delete(a0 + ai, i - ai, b0 + bj));
        }
        if j > bj {
            out.push(Edit::insert(a0 + i, b0 + bj, j - bj));
        }
        let (first, second) = (i, j);
        while left.get(i) == Some(&KEEP) && right.get(j) == Some(&KEEP) {
            i += 1;
            j += 1;
        }
        if i > first {
            out.push(Edit::equal(a0 + first, b0 + second, i - first));
        }
    }
}

/// Buffers and budget shared by every part of one comparison.
pub struct Solver {
    pub mode: Mode,
    pub work: Work,
    pub search: Search,
    pub dictionary: Dictionary,
    pub left: Side,
    pub right: Side,
}

/// The ids of the lines of one side, and which of them changed.
#[derive(Default)]
pub struct Side {
    ids: Vec<u32>,
    marks: Vec<u8>,
}

impl Solver {
    /// Solves lines `a` against `b`, which start at `a0` and `b0` of the whole inputs.
    pub fn solve(&mut self, a: Lines, b: Lines, a0: usize, b0: usize, out: &mut Vec<Edit>) {
        let (n, m) = (a.len(), b.len());
        if n > 0 && m > 0 {
            let (left, right, dictionary) = (&mut self.left, &mut self.right, &mut self.dictionary);
            for (side, n) in [(&mut *left, n), (&mut *right, m)] {
                side.ids.clear();
                side.ids.reserve(n);
            }
            // The smaller side is indexed, so the table stays small.
            let indexed = n <= m;
            let shared = if indexed {
                dictionary.classify(a, b, &mut left.ids, &mut right.ids)
            } else {
                dictionary.classify(b, a, &mut right.ids, &mut left.ids)
            };
            if shared {
                let (items, mode) = (&dictionary.items, self.mode);
                classes::compact(&mut left.ids, items, indexed, mode, &mut left.marks);
                classes::compact(&mut right.ids, items, !indexed, mode, &mut right.marks);
                let (x, y) = (&mut left.ids, &mut right.ids);
                self.search.run(x, y, items, mode, &mut self.work);
                classes::expand(&mut left.marks, &left.ids);
                classes::expand(&mut right.marks, &right.ids);
                slide(a, &mut left.marks, &right.marks);
                slide(b, &mut right.marks, &left.marks);
                append(out, &left.marks, &right.marks, a0, b0);
                return;
            }
        }
        if n > 0 {
            out.push(Edit::delete(a0, n, b0));
        }
        if m > 0 {
            out.push(Edit::insert(a0 + n, b0, m));
        }
    }
}

/// Whether [`merge`] has nothing to do.
fn is_merged(edits: &[Edit]) -> bool {
    (0..edits.len()).all(|i| {
        let next = edits.get(i + 1).map(|e| e.op);
        match edits[i].op {
            Op::Insert => edits[i].b_len > 0 && next.is_none_or(|op| op == Op::Equal),
            op => edits[i].a_len > 0 && next != Some(op),
        }
    })
}

/// Joins neighbors: at most one deletion and one insertion between two equal runs.
pub fn merge(edits: Vec<Edit>) -> Vec<Edit> {
    if is_merged(&edits) {
        return edits;
    }
    let mut out: Vec<Edit> = Vec::with_capacity(edits.len());
    let mut k = 0;
    while k < edits.len() {
        let e = edits[k];
        if e.op == Op::Equal {
            k += 1;
            match out.last_mut() {
                _ if e.a_len == 0 => {}
                Some(l) if l.op == Op::Equal => {
                    l.a_len += e.a_len;
                    l.b_len += e.b_len;
                }
                _ => out.push(e),
            }
            continue;
        }
        let (mut a_len, mut b_len) = (0, 0);
        while k < edits.len() && (edits[k].op != Op::Equal || edits[k].a_len == 0) {
            a_len += edits[k].a_len;
            b_len += edits[k].b_len;
            k += 1;
        }
        if a_len > 0 {
            out.push(Edit::delete(e.a, a_len, e.b));
        }
        if b_len > 0 {
            out.push(Edit::insert(e.a + a_len, e.b, b_len));
        }
    }
    out
}

/// One inserted run, one deleted run or one replaced line that cannot slide.
fn single_change(a: Lines, b: Lines, head: usize, tail: usize) -> Option<Vec<Edit>> {
    let (ae, be) = (a.len() - tail, b.len() - tail);
    let (mut a0, mut b0, mut a1, mut b1) = (head, head, ae, be);
    while a0 < ae && b0 < be && a.same(a0, b, b0) {
        a0 += 1;
        b0 += 1;
    }
    while a1 > a0 && b1 > b0 && a.same(a1 - 1, b, b1 - 1) {
        a1 -= 1;
        b1 -= 1;
    }
    let slides = |t: Lines, from: usize, to: usize, end: usize| {
        from > head && t.same(from - 1, t, to - 1) || to < end && t.same(from, t, to)
    };
    let fits = match (a1 - a0, b1 - b0) {
        (0, 0) => true,
        (0, _) => !slides(b, b0, b1, be),
        (_, 0) => !slides(a, a0, a1, ae),
        (1, 1) => !slides(a, a0, a1, ae) && !slides(b, b0, b1, be),
        _ => false,
    };
    let edits = [
        Edit::equal(0, 0, a0),
        Edit::delete(a0, a1 - a0, b0),
        Edit::insert(a1, b0, b1 - b0),
        Edit::equal(a1, b1, a.len() - a1),
    ];
    fits.then(|| {
        merge(
            edits
                .into_iter()
                .filter(|e| e.a_len + e.b_len > 0)
                .collect(),
        )
    })
}

/// The script for `a` against `b`. The first `head` and the last `tail` lines are known to be
/// equal and stay fixed.
pub fn diff(a: Lines, b: Lines, head: usize, tail: usize, minimal: bool) -> Vec<Edit> {
    /// Inputs from this many lines on are searched for local edits first.
    const SYNC_MIN: usize = 512;
    let (ae, be) = (a.len() - tail, b.len() - tail);
    let open = (ae - head) + (be - head);
    if !minimal
        && open < SYNC_MIN
        && let Some(e) = single_change(a, b, head, tail)
    {
        return e;
    }
    let mut s = Solver {
        mode: if minimal {
            Mode::Exact(usize::MAX)
        } else {
            Mode::Standard
        },
        work: Work::new(minimal),
        search: Search::default(),
        dictionary: Dictionary::default(),
        left: Side::default(),
        right: Side::default(),
    };
    let mut out = Vec::new();
    if head > 0 {
        out.push(Edit::equal(0, 0, head));
    }
    let (left, right) = (a.slice(head, ae), b.slice(head, be));
    if !minimal && open >= SYNC_MIN {
        sync::run(&mut s, a.slice(0, ae), b.slice(0, be), head, &mut out);
    } else if !minimal || !sparse::append(left, right, head, head, &mut out) {
        s.solve(left, right, head, head, &mut out);
    }
    if tail > 0 {
        out.push(Edit::equal(ae, be, tail));
    }
    merge(out)
}
