//! Large inputs with local edits: walk over equal lines, and after each change look nearby for the
//! place where both sides agree again. Without one, the whole range goes to the full search.
use super::{Edit, Lines, Op, Solver, sparse};

/// Largest change looked for in every shape.
const WINDOW: usize = 24;

/// Whether both sides agree from `i` and `j` on for eight lines, for four lines of at least 128
/// bytes, or up to the end of both.
fn agrees(a: Lines, b: Lines, i: usize, j: usize) -> bool {
    let (rem_a, rem_b) = (a.len() - i, b.len() - j);
    let rem = rem_a.min(rem_b);
    if rem == 0 {
        return rem_a == 0 && rem_b == 0;
    }
    if a.at(i) != b.at(j) {
        return false;
    }
    let want = rem.min(8);
    if a.bytes(i, i + want) == b.bytes(j, j + want) {
        return want == 8 || rem_a == rem_b;
    }
    rem >= 4 && {
        let four = a.bytes(i, i + 4);
        four.len() >= 128 && four == b.bytes(j, j + 4)
    }
}

/// The smallest `(lines of a, lines of b)` to skip so that both sides agree again.
fn resync(a: Lines, b: Lines, i: usize, j: usize, wide: bool) -> Option<(usize, usize)> {
    let (rem_a, rem_b) = (a.len() - i, b.len() - j);
    let (max_a, max_b) = (rem_a.min(WINDOW), rem_b.min(WINDOW));
    for d in 1..=WINDOW.min(max_a + max_b) {
        for di in d.saturating_sub(max_b)..=d.min(max_a) {
            if agrees(a, b, i + di, j + d - di) {
                return Some((di, d - di));
            }
        }
    }
    if wide {
        // Longer replacements of about the same size on both sides.
        for s in WINDOW / 2 + 1..=48.min(rem_a.min(rem_b)) {
            if agrees(a, b, i + s, j + s) {
                return Some((s, s));
            }
            for off in 1..4 {
                if agrees(a, b, i + s - off, j + s) {
                    return Some((s - off, s));
                }
                if agrees(a, b, i + s, j + s - off) {
                    return Some((s, s - off));
                }
            }
        }
    }
    // One long inserted or deleted block, confirmed by more lines.
    const CONFIRM: usize = 32;
    for d in WINDOW + 1..=1024.min(rem_a.max(rem_b)) {
        if d + CONFIRM <= rem_a
            && CONFIRM <= rem_b
            && a.at(i + d) == b.at(j)
            && a.bytes(i + d, i + d + CONFIRM) == b.bytes(j, j + CONFIRM)
        {
            return Some((d, 0));
        }
        if d + CONFIRM <= rem_b
            && CONFIRM <= rem_a
            && a.at(i) == b.at(j + d)
            && a.bytes(i, i + CONFIRM) == b.bytes(j + d, j + d + CONFIRM)
        {
            return Some((0, d));
        }
    }
    None
}

pub(super) fn run(s: &mut Solver, a: Lines, b: Lines, head: usize, out: &mut Vec<Edit>) {
    let (ae, be) = (a.len(), b.len());
    let checkpoint = out.len();
    let short = ae.min(be) - head;
    // Local choices are given up when they drop too much of the shorter side.
    let (wide_limit, total_limit) = (short / 64, short / 8);
    let (mut wide_lost, mut total_lost) = (0, 0);
    let mut probed = false;
    let (mut i, mut j) = (head, head);
    while i < ae && j < be {
        let from = i;
        while i < ae && j < be && a.at(i) == b.at(j) {
            i += 1;
            j += 1;
        }
        if i > from {
            out.push(Edit::equal(from, j - (i - from), i - from));
            if i == ae || j == be {
                break;
            }
        }
        let seen = i - head;
        let found = resync(a, b, i, j, seen >= 64 && total_lost * 8 <= seen);
        let mut try_sparse = |out: &mut Vec<Edit>| {
            !std::mem::replace(&mut probed, true)
                && sparse::append(a.slice(i, ae), b.slice(j, be), i, j, out)
        };
        let Some((di, dj)) = found else {
            if try_sparse(out) {
                return;
            }
            break;
        };
        // A larger local change can hide a better alignment.
        if di + dj > 2 && di + dj <= WINDOW && try_sparse(out) {
            return;
        }
        let skewed = di.abs_diff(dj) > 4;
        let (lost, wide) = match (di, dj) {
            (0, _) => {
                out.push(Edit::insert(i, j, dj));
                (dj, skewed)
            }
            (_, 0) => {
                out.push(Edit::delete(i, di, j));
                (di, skewed)
            }
            (1, 1) => {
                out.push(Edit::delete(i, 1, j));
                out.push(Edit::insert(i + 1, j, 1));
                (1, false)
            }
            _ => {
                let before = out.len();
                s.solve(a.slice(i, i + di), b.slice(j, j + dj), i, j, out);
                let part = out[before..].iter().filter(|e| e.op != Op::Equal);
                let (del, ins) = part.fold((0, 0), |t, e| (t.0 + e.a_len, t.1 + e.b_len));
                let lost = del.max(ins);
                (lost, skewed || lost * 3 > di.min(dj) * 2)
            }
        };
        total_lost += lost;
        if wide {
            wide_lost += lost;
        }
        i += di;
        j += dj;
        let seen = i - head;
        if wide_lost > wide_limit
            || total_lost > total_limit
            || seen >= 128 && total_lost * 8 > seen
        {
            break;
        }
        if di > 0 && dj > 0 {
            slide_last(a, b, &mut i, &mut j, checkpoint, out);
        }
    }
    if i < ae && j < be {
        out.truncate(checkpoint);
        s.solve(a.slice(head, ae), b.slice(head, be), head, head, out);
        return;
    }
    if i < ae {
        out.push(Edit::delete(i, ae - i, j));
    }
    if j < be {
        out.push(Edit::insert(i, j, be - j));
    }
}

/// Moves a lone change at the end of a solved part over identical lines after it, as sliding over
/// the whole input would.
fn slide_last(
    a: Lines,
    b: Lines,
    i: &mut usize,
    j: &mut usize,
    checkpoint: usize,
    out: &mut Vec<Edit>,
) {
    let Some(last) = out.len().checked_sub(1).filter(|l| *l >= checkpoint) else {
        return;
    };
    let e = out[last];
    let paired = last > checkpoint && out[last - 1].op == Op::Delete;
    let same = |i: usize, j: usize, shift: usize| match e.op {
        Op::Delete => a.at(e.a + shift) == a.at(i),
        Op::Insert if !paired => b.at(e.b + shift) == b.at(j),
        _ => false,
    };
    let mut shift = 0;
    while *i < a.len() && *j < b.len() && a.at(*i) == b.at(*j) && same(*i, *j, shift) {
        *i += 1;
        *j += 1;
        shift += 1;
    }
    if shift > 0 {
        out[last] = Edit::equal(e.a, e.b, shift);
        out.push(Edit {
            a: e.a + shift,
            b: e.b + shift,
            ..e
        });
    }
}
