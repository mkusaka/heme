//! Line comparison of two texts: options, common edges, the script and its visible hunks.
use crate::script::{Edit, Lines, Op, diff};
use memchr::{memchr_iter, memrchr};
use std::borrow::Cow;

/// White space that does not matter within a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Space {
    #[default]
    Exact,
    /// At the end of a line.
    Trailing,
    /// At the end, and the length of a run elsewhere.
    Change,
    All,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rules {
    pub space: Space,
    /// ASCII only.
    pub ignore_case: bool,
    pub ignore_blank: bool,
    pub minimal: bool,
}

impl Rules {
    pub fn normalizes(&self) -> bool {
        self.ignore_case || self.space != Space::Exact
    }
}

pub fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | 11 | 12)
}

fn starts(d: &[u8]) -> Vec<usize> {
    let mut s = Vec::with_capacity(d.len() / 32 + 2);
    s.push(0);
    s.extend(memchr_iter(b'\n', d).map(|i| i + 1));
    if s[s.len() - 1] != d.len() {
        s.push(d.len());
    }
    s
}

/// The comparison key of each line, joined. With a white-space rule every line ends in a newline,
/// so a missing one at the end of the file does not count.
fn normalize<'a>(d: &'a [u8], r: &Rules) -> Cow<'a, [u8]> {
    if r.space == Space::Exact {
        return if r.ignore_case {
            d.to_ascii_lowercase().into()
        } else {
            d.into()
        };
    }
    let mut out = Vec::with_capacity(d.len() + 1);
    for line in d.split_inclusive(|b| *b == b'\n') {
        let end = line.iter().rposition(|b| !is_white(*b) && *b != b'\n');
        let line = &line[..end.map_or(0, |e| e + 1)];
        match r.space {
            Space::Change => {
                for (i, b) in line.iter().enumerate() {
                    if !is_white(*b) {
                        out.push(*b);
                    } else if i == 0 || !is_white(line[i - 1]) {
                        out.push(b' ');
                    }
                }
            }
            Space::All => out.extend(line.iter().filter(|b| !is_white(**b))),
            Space::Trailing | Space::Exact => out.extend_from_slice(line),
        }
        out.push(b'\n');
    }
    if r.ignore_case {
        out.make_ascii_lowercase();
    }
    out.into()
}

fn line_count(d: &[u8]) -> usize {
    memchr_iter(b'\n', d).count() + usize::from(d.last().is_some_and(|b| *b != b'\n'))
}

/// The start of the line that holds byte `at - 1`, or `at` at a line start.
fn line_start(d: &[u8], at: usize) -> usize {
    if at == 0 || d[at - 1] == b'\n' {
        at
    } else {
        memrchr(b'\n', &d[..at]).map_or(0, |i| i + 1)
    }
}

fn rewind(d: &[u8], mut at: usize, lines: usize) -> usize {
    for _ in 0..lines {
        if at == 0 {
            break;
        }
        at = line_start(d, at - 1);
    }
    at
}

fn advance(d: &[u8], mut at: usize, lines: usize) -> usize {
    for _ in 0..lines {
        if at == d.len() {
            break;
        }
        at = memchr::memchr(b'\n', &d[at..]).map_or(d.len(), |i| at + i + 1);
    }
    at
}

/// Bytes that agree at the start, in whole lines.
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    const BLOCK: usize = 4096;
    let n = a.len().min(b.len());
    let mut at = 0;
    while at < n {
        let end = (at + BLOCK).min(n);
        if a[at..end] != b[at..end] {
            break;
        }
        at = end;
    }
    let rest = a[at..n].iter().zip(&b[at..n]);
    line_start(a, at + rest.take_while(|(x, y)| x == y).count())
}

/// Bytes that agree at the end, in whole lines, after `skip` bytes.
fn common_suffix(a: &[u8], b: &[u8], skip: usize) -> usize {
    const BLOCK: usize = 4096;
    let (x, y) = (&a[skip..], &b[skip..]);
    let n = x.len().min(y.len());
    let (x, y) = (&x[x.len() - n..], &y[y.len() - n..]);
    let mut left = n;
    while left > 0 {
        let from = left.saturating_sub(BLOCK);
        if x[from..left] != y[from..left] {
            break;
        }
        left = from;
    }
    let rest = x[..left].iter().rev().zip(y[..left].iter().rev());
    let n = n - left + rest.take_while(|(x, y)| x == y).count();
    if n == 0 {
        return 0;
    }
    let (sa, sb) = (a.len() - n, b.len() - n);
    let whole = |d: &[u8], at: usize| at == 0 || d[at - 1] == b'\n';
    if whole(a, sa) && whole(b, sb) {
        return n;
    }
    memchr::memchr(b'\n', &a[sa..]).map_or(0, |i| n - i - 1)
}

/// A half-open range of edits and the lines it covers, with context at both ends.
#[derive(Clone, Copy, Debug)]
pub struct Hunk {
    pub from: usize,
    pub to: usize,
    pub a0: usize,
    pub a1: usize,
    pub b0: usize,
    pub b1: usize,
}

/// A finished comparison. Line numbers count from the start of `a` and `b`, which are the inputs
/// without the unchanged ends nobody will print.
pub struct Comparison<'a> {
    pub a: &'a [u8],
    pub b: &'a [u8],
    starts_a: Vec<usize>,
    starts_b: Vec<usize>,
    pub edits: Vec<Edit>,
    /// Lines cut off before `a` and `b`.
    pub base: usize,
    /// Lines of the whole first input.
    pub total: usize,
    rules: Rules,
    context: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stats {
    pub added: usize,
    pub deleted: usize,
    pub equal: usize,
}

impl<'a> Comparison<'a> {
    /// Compares for output with `context` lines around each change. `whole` keeps every line;
    /// `stats` counts the lines that were cut off after the last change.
    pub fn new(
        a: &'a [u8],
        b: &'a [u8],
        rules: Rules,
        context: usize,
        whole: bool,
        stats: bool,
    ) -> Comparison<'a> {
        let prefix = common_prefix(a, b);
        let suffix = common_suffix(a, b, prefix);
        // A change may slide over up to `context` equal lines and then needs as many again.
        let keep = if whole {
            usize::MAX
        } else {
            context.saturating_mul(2)
        };
        let start = rewind(a, prefix, keep);
        let end = advance(a, a.len() - suffix, keep);
        let lead = line_count(&a[start..prefix]);
        let trail = line_count(&a[a.len() - suffix..end]);
        let base = memchr_iter(b'\n', &a[..start]).count();
        let after = if stats { line_count(&a[end..]) } else { 0 };
        let b = &b[start..b.len() - (a.len() - end)];
        let a = &a[start..end];
        let (starts_a, starts_b) = (starts(a), starts(b));
        let (mut head, mut tail) = (lead.saturating_sub(context), trail.saturating_sub(context));
        let lines = starts_a.len().min(starts_b.len()) - 1;
        if tail > lines || head > lines - tail {
            (head, tail) = (0, 0);
        }
        let (na, nb) = (normalize(a, &rules), normalize(b, &rules));
        let edits = {
            let (sa, sb);
            let (la, lb) = if rules.space == Space::Exact {
                (&starts_a, &starts_b)
            } else {
                (sa, sb) = (starts(&na), starts(&nb));
                (&sa, &sb)
            };
            let left = Lines {
                data: &na,
                starts: la,
            };
            let right = Lines {
                data: &nb,
                starts: lb,
            };
            diff(left, right, head, tail, rules.minimal)
        };
        Comparison {
            a,
            b,
            total: base + starts_a.len() - 1 + after,
            starts_a,
            starts_b,
            edits,
            base,
            rules,
            context,
        }
    }

    pub fn left(&self) -> Lines<'_> {
        Lines {
            data: self.a,
            starts: &self.starts_a,
        }
    }

    pub fn right(&self) -> Lines<'_> {
        Lines {
            data: self.b,
            starts: &self.starts_b,
        }
    }

    fn hunk(&self, from: usize, to: usize, context: usize) -> Hunk {
        let e = &self.edits;
        let lead = if from > 0 {
            context.min(e[from - 1].a_len)
        } else {
            0
        };
        let trail = e.get(to).map_or(0, |e| context.min(e.a_len));
        let (first, last) = (e[from], e[to - 1]);
        Hunk {
            from,
            to,
            a0: first.a - lead,
            a1: last.a + last.a_len + trail,
            b0: first.b - lead,
            b1: last.b + last.b_len + trail,
        }
    }

    /// The end of the changes from `from` on that are at most `gap` equal lines apart.
    fn group_end(&self, from: usize, gap: usize) -> usize {
        let mut end = from + 1;
        for (j, e) in self.edits.iter().enumerate().skip(from + 1) {
            if e.op != Op::Equal {
                end = j + 1;
            } else if e.a_len > gap {
                break;
            }
        }
        end
    }

    fn only_blank(&self, from: usize, to: usize) -> bool {
        let h = self.hunk(from, to, 0);
        let blank = |t: Lines, lo: usize, hi: usize| {
            t.data[t.starts[lo]..t.starts[hi]]
                .iter()
                .all(|b| *b == b'\n' || self.rules.space != Space::Exact && is_white(*b))
        };
        blank(self.left(), h.a0, h.a1) && blank(self.right(), h.b0, h.b1)
    }

    /// The hunks to print. Changes in blank lines only are left out when the rules say so, unless
    /// they are close to another change.
    pub fn hunks(&self) -> Hunks<'_, 'a> {
        Hunks {
            c: self,
            at: 0,
            context: self.context,
        }
    }

    /// The changes to print, without context.
    fn changes(&self) -> Hunks<'_, 'a> {
        Hunks {
            context: 0,
            ..self.hunks()
        }
    }

    pub fn changed(&self) -> bool {
        self.changes().next().is_some()
    }

    pub fn stats(&self) -> Stats {
        let (mut added, mut deleted) = (0, 0);
        for h in self.changes() {
            added += h.b1 - h.b0;
            deleted += h.a1 - h.a0;
        }
        Stats {
            added,
            deleted,
            equal: self.total - deleted,
        }
    }

    /// The edits of a hunk, its context first and last. Context may be empty.
    pub fn parts(&self, h: &Hunk) -> Vec<Edit> {
        let inner = &self.edits[h.from..h.to];
        let (first, last) = (inner[0], inner[inner.len() - 1]);
        let lead = first.a - h.a0;
        let trail = h.a1 - last.a - last.a_len;
        let equal = |a, b, n| Edit {
            op: Op::Equal,
            a,
            a_len: n,
            b,
            b_len: n,
        };
        let mut out = vec![equal(h.a0, h.b0, lead)];
        out.extend_from_slice(inner);
        out.push(equal(h.a1 - trail, h.b1 - trail, trail));
        out
    }
}

pub struct Hunks<'c, 'a> {
    c: &'c Comparison<'a>,
    at: usize,
    context: usize,
}

impl Iterator for Hunks<'_, '_> {
    type Item = Hunk;

    fn next(&mut self) -> Option<Hunk> {
        let edits = &self.c.edits;
        if edits.get(self.at)?.op == Op::Equal {
            self.at += 1;
        }
        let gap = self.context.saturating_mul(2);
        while self.at < edits.len() {
            let from = self.at;
            if !self.c.rules.ignore_blank {
                self.at = self.c.group_end(from, gap);
                return Some(self.c.hunk(from, self.at, self.context));
            }
            let mut to = self.c.group_end(from, 0);
            let mut visible = !self.c.only_blank(from, to);
            while to + 1 < edits.len() && edits[to].a_len <= gap {
                let end = self.c.group_end(to + 1, 0);
                let blank = self.c.only_blank(to + 1, end);
                if blank && edits[to].a_len >= self.context {
                    break;
                }
                visible |= !blank;
                to = end;
            }
            self.at = to + 1;
            if visible {
                return Some(self.c.hunk(from, to, self.context));
            }
        }
        None
    }
}
