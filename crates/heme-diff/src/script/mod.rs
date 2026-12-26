//! The edit script between two lists of lines.
//!
//! The choice among equally good scripts is visible in the output, so the search order, the
//! heuristics and their limits follow the pinned Blood version (`pkg/diff`).
mod classes;
mod search;
mod sparse;
mod sync;

use classes::Classes;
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
    #[inline]
    pub fn at(&self, i: usize) -> &'a [u8] {
        &self.data[self.starts[i]..self.starts[i + 1]]
    }
    pub fn slice(&self, from: usize, to: usize) -> Lines<'a> {
        Lines {
            data: self.data,
            starts: &self.starts[from..=to],
        }
    }
    /// The bytes of lines `from..to`.
    fn bytes(&self, from: usize, to: usize) -> &'a [u8] {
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
    fn equal(a: usize, b: usize, n: usize) -> Edit {
        Edit {
            op: Op::Equal,
            a,
            a_len: n,
            b,
            b_len: n,
        }
    }
    fn delete(a: usize, n: usize, b: usize) -> Edit {
        Edit {
            op: Op::Delete,
            a,
            a_len: n,
            b,
            b_len: 0,
        }
    }
    fn insert(a: usize, b: usize, n: usize) -> Edit {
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
enum Mode {
    Standard,
    /// No heuristics, up to this distance.
    Exact(usize),
}

/// `floor(sqrt(n))` rounded down to a power of two.
fn root_scale(n: usize) -> usize {
    if n < 4 { 1 } else { 1 << (n.ilog2() / 2) }
}

/// Slides each run of changed lines over identical neighbors, to join it with other runs and to
/// line it up with a change on the other side. The last possible position is the default.
fn slide(t: Lines, changed: &mut [bool], other: &[bool]) {
    let n = changed.len();
    let (mut i, mut j) = (0, 0);
    let skip = |j: &mut usize| {
        while other.get(*j) == Some(&true) {
            *j += 1;
        }
    };
    while i < n {
        while i < n && !changed[i] {
            skip(&mut j);
            i += 1;
            j += 1;
        }
        if i == n {
            break;
        }
        let mut start = i;
        while i < n && changed[i] {
            i += 1;
        }
        skip(&mut j);
        let mut align;
        loop {
            let size = i - start;
            while start > 0 && t.at(start - 1) == t.at(i - 1) {
                start -= 1;
                i -= 1;
                changed[start] = true;
                changed[i] = false;
                while start > 0 && changed[start - 1] {
                    start -= 1;
                }
                j -= 1;
                while j > 0 && other[j] {
                    j -= 1;
                }
            }
            align = (j > 0 && other[j - 1]).then_some(i);
            while i < n && t.at(start) == t.at(i) {
                changed[start] = false;
                changed[i] = true;
                start += 1;
                i += 1;
                while i < n && changed[i] {
                    i += 1;
                }
                j += 1;
                while other.get(j) == Some(&true) {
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
                changed[start] = true;
                changed[i] = false;
                j -= 1;
                while j > 0 && other[j] {
                    j -= 1;
                }
            }
        }
    }
}

/// Turns the marks of both sides into edits, each deletion before its insertion.
fn append(out: &mut Vec<Edit>, left: &[bool], right: &[bool], a0: usize, b0: usize) {
    let (mut i, mut j) = (0, 0);
    while i < left.len() || j < right.len() {
        let (ai, bj) = (i, j);
        while left.get(i) == Some(&true) {
            i += 1;
        }
        while right.get(j) == Some(&true) {
            j += 1;
        }
        if i > ai {
            out.push(Edit::delete(a0 + ai, i - ai, b0 + bj));
        }
        if j > bj {
            out.push(Edit::insert(a0 + i, b0 + bj, j - bj));
        }
        let (first, second) = (i, j);
        while left.get(i) == Some(&false) && right.get(j) == Some(&false) {
            i += 1;
            j += 1;
        }
        if i > first {
            out.push(Edit::equal(a0 + first, b0 + second, i - first));
        }
    }
}

/// Buffers and budget shared by every part of one comparison.
struct Solver {
    mode: Mode,
    work: Work,
    search: Search,
}

impl Solver {
    /// Solves lines `a` against `b`, which start at `a0` and `b0` of the whole inputs.
    fn solve(&mut self, a: Lines, b: Lines, a0: usize, b0: usize, out: &mut Vec<Edit>) {
        let (n, m) = (a.len(), b.len());
        if n > 0
            && m > 0
            && let Some(mut c) = Classes::new(a, b)
        {
            let mut left = classes::compact(&mut c.a, &c.count_b, self.mode);
            let mut right = classes::compact(&mut c.b, &c.count_a, self.mode);
            self.search.run(&mut c, self.mode, &mut self.work);
            classes::expand(&mut left, &c.a);
            classes::expand(&mut right, &c.b);
            slide(a, &mut left, &right);
            slide(b, &mut right, &left);
            append(out, &left, &right, a0, b0);
            return;
        }
        if n > 0 {
            out.push(Edit::delete(a0, n, b0));
        }
        if m > 0 {
            out.push(Edit::insert(a0 + n, b0, m));
        }
    }
}

/// Joins neighbors: at most one deletion and one insertion between two equal runs.
fn merge(edits: Vec<Edit>) -> Vec<Edit> {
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
    while a0 < ae && b0 < be && a.at(a0) == b.at(b0) {
        a0 += 1;
        b0 += 1;
    }
    while a1 > a0 && b1 > b0 && a.at(a1 - 1) == b.at(b1 - 1) {
        a1 -= 1;
        b1 -= 1;
    }
    let slides = |t: Lines, from: usize, to: usize, end: usize| {
        from > head && t.at(from - 1) == t.at(to - 1) || to < end && t.at(from) == t.at(to)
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
