//! Line comparison of two texts: options, the folded texts, the script and its visible hunks.
use crate::fold::{find_upper, folded, is_white, lower_copy};
use crate::lines::{
    Window, advance, common_prefix_with_lines, common_suffix_lines, line_count, rewind,
    snap_prefix, split_starts,
};
use crate::script::{Edit, Lines, Op, diff, merge};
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

/// Equal edges from this many bytes on are left out of folding and indexing.
const TRIM_MIN: usize = 4096;

/// How far apart two changes can be and still share a hunk.
pub fn context_gap(context: usize) -> usize {
    context.saturating_mul(2)
}

/// The immovable lines at both ends, when both sides have that many.
fn clamp_edges(la: usize, lb: usize, head: usize, tail: usize) -> (usize, usize) {
    let lines = la.min(lb) - 1;
    if tail > lines || head > lines - tail {
        (0, 0)
    } else {
        (head, tail)
    }
}

/// The text in lower case, or itself when it has no capital.
pub fn lowered(d: &[u8]) -> Cow<'_, [u8]> {
    match find_upper(d) {
        n if n == d.len() => d.into(),
        n => lower_copy(d, n).into(),
    }
}

/// The script under the rules. The first `head` and the last `tail` lines are equal and stay.
fn script(a: Lines, b: Lines, rules: Rules, head: usize, tail: usize) -> Vec<Edit> {
    let run = |da: &[u8], sa: &[usize], db: &[u8], sb: &[usize], head, tail| {
        let a = Lines {
            data: da,
            starts: sa,
        };
        let b = Lines {
            data: db,
            starts: sb,
        };
        diff(a, b, head, tail, rules.minimal)
    };
    if !rules.normalizes() {
        return run(a.data, a.starts, b.data, b.starts, head, tail);
    }
    let (ea, eb) = (a.len() - tail, b.len() - tail);
    let edges = a.starts[head] + a.data.len() - a.starts[ea];
    if (head > 0 || tail > 0) && edges >= TRIM_MIN {
        // Only the middle is folded.
        let (from_a, from_b) = (a.starts[head], b.starts[head]);
        let mid_a = &a.data[from_a..a.starts[ea]];
        let mid_b = &b.data[from_b..b.starts[eb]];
        let mid = if rules.space == Space::Exact {
            let (na, nb) = (lowered(mid_a), lowered(mid_b));
            if matches!((&na, &nb), (Cow::Borrowed(_), Cow::Borrowed(_))) {
                return run(a.data, a.starts, b.data, b.starts, head, tail);
            }
            let sa: Vec<usize> = a.starts[head..=ea].iter().map(|s| s - from_a).collect();
            let sb: Vec<usize> = b.starts[head..=eb].iter().map(|s| s - from_b).collect();
            run(&na, &sa, &nb, &sb, 0, 0)
        } else {
            let (na, sa) = folded(mid_a, rules, ea - head + 1);
            let (nb, sb) = folded(mid_b, rules, eb - head + 1);
            run(&na, &sa, &nb, &sb, 0, 0)
        };
        let mut out = Vec::with_capacity(mid.len() + 2);
        out.push(Edit::equal(0, 0, head));
        out.extend(mid.into_iter().map(|e| Edit {
            a: e.a + head,
            b: e.b + head,
            ..e
        }));
        out.push(Edit::equal(ea, eb, tail));
        return merge(out);
    }
    if rules.space == Space::Exact {
        // Case never moves the start of a line.
        let (na, nb) = (lowered(a.data), lowered(b.data));
        return run(&na, a.starts, &nb, b.starts, head, tail);
    }
    let (na, sa) = folded(a.data, rules, a.starts.len());
    let (nb, sb) = folded(b.data, rules, b.starts.len());
    let (head, tail) = clamp_edges(sa.len(), sb.len(), head, tail);
    run(&na, &sa, &nb, &sb, head, tail)
}

/// The line starts of `b`, which has the first `prefix` bytes of `a` (`before` lines) and its last
/// `suffix` bytes (`after` lines). Only the middle is searched for newlines.
fn split_shared(
    left: &[usize],
    b: &[u8],
    (prefix, before): (usize, usize),
    (suffix, after): (usize, usize),
) -> Vec<usize> {
    let mid = split_starts(&b[prefix..b.len() - suffix]);
    let mut right = Vec::with_capacity(before + mid.len() + after + 1);
    right.extend_from_slice(&left[..=before]);
    right.extend(mid[1..].iter().map(|s| prefix + s));
    if suffix > 0 {
        let a_len = left[left.len() - 1];
        let last = &left[left.len() - after..];
        right.extend(last.iter().map(|s| b.len() - (a_len - s)));
    }
    right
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

/// A finished comparison: the line starts of both texts, and the script. Folded text does not
/// survive the search.
pub struct Comparison<'a> {
    pub a: &'a [u8],
    pub b: &'a [u8],
    left: Vec<usize>,
    right: Vec<usize>,
    pub edits: Vec<Edit>,
    rules: Rules,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stats {
    pub added: usize,
    pub deleted: usize,
    pub equal: usize,
}

impl<'a> Comparison<'a> {
    /// Compares for output with `context` lines around each change.
    pub fn new(a: &'a [u8], b: &'a [u8], rules: Rules, context: usize) -> Comparison<'a> {
        let (raw, before) = common_prefix_with_lines(a, b);
        if raw == a.len() && raw == b.len() {
            let left = split_starts(a);
            let n = left.len() - 1;
            return Comparison {
                a,
                b,
                right: left.clone(),
                left,
                edits: if n > 0 {
                    vec![Edit::equal(0, 0, n)]
                } else {
                    Vec::new()
                },
                rules,
            };
        }
        let prefix = snap_prefix(a, raw);
        let (suffix, newlines) = common_suffix_lines(a, b, prefix);
        let after = newlines + usize::from(suffix > 0 && a[a.len() - 1] != b'\n');
        let start = rewind(a, prefix, context);
        let a_suffix = a.len() - suffix;
        let a_end = advance(a, a_suffix, context);
        let head = before - line_count(&a[start..prefix]);
        let tail = after - line_count(&a[a_suffix..a_end]);
        let left = split_starts(a);
        let whole = suffix == 0 || b.len() == suffix || b[b.len() - suffix - 1] == b'\n';
        let right = if prefix + suffix >= TRIM_MIN
            && whole
            && left.get(before) == Some(&prefix)
            && after < left.len()
            && left[left.len() - 1 - after] == a_suffix
        {
            split_shared(&left, b, (prefix, before), (suffix, after))
        } else {
            split_starts(b)
        };
        Comparison::indexed(a, left, b, right, rules, head, tail)
    }

    /// Compares slices that were cut to `w`. The edges of the whole texts stay the limits for
    /// moving a change.
    pub fn trimmed(
        a: &'a [u8],
        b: &'a [u8],
        rules: Rules,
        w: &Window,
        context: usize,
    ) -> Comparison<'a> {
        let head = w.lead.saturating_sub(context);
        let tail = w.trail.saturating_sub(context);
        Comparison::indexed(a, split_starts(a), b, split_starts(b), rules, head, tail)
    }

    fn indexed(
        a: &'a [u8],
        left: Vec<usize>,
        b: &'a [u8],
        right: Vec<usize>,
        rules: Rules,
        head: usize,
        tail: usize,
    ) -> Comparison<'a> {
        let (head, tail) = clamp_edges(left.len(), right.len(), head, tail);
        let lines = |data, starts| Lines { data, starts };
        let edits = script(lines(a, &left), lines(b, &right), rules, head, tail);
        Comparison {
            a,
            b,
            left,
            right,
            edits,
            rules,
        }
    }

    pub fn left(&self) -> Lines<'_> {
        Lines {
            data: self.a,
            starts: &self.left,
        }
    }

    pub fn right(&self) -> Lines<'_> {
        Lines {
            data: self.b,
            starts: &self.right,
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
    pub fn hunks(&self, context: usize) -> Hunks<'_, 'a> {
        Hunks {
            c: self,
            at: 0,
            context,
        }
    }

    pub fn changed(&self) -> bool {
        self.hunks(0).next().is_some()
    }

    pub fn stats(&self) -> Stats {
        let (mut added, mut deleted) = (0, 0);
        for h in self.hunks(0) {
            added += h.b1 - h.b0;
            deleted += h.a1 - h.a0;
        }
        Stats {
            added,
            deleted,
            equal: self.left.len() - 1 - deleted,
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
        let gap = context_gap(self.context);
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
