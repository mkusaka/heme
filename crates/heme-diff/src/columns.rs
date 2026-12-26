//! `-y`: both files side by side.
use crate::compare::Comparison;
use crate::options::Options;
use crate::render::Out;
use crate::rows::{GREEN, PLAIN, RED, colored};
use crate::script::Lines;
use heme_simd::U8x32;
use std::mem::MaybeUninit;
use std::ops::Range;

struct Layout {
    /// Columns for each side.
    width: usize,
    /// Column of the change mark.
    mark: usize,
    /// First column of the right side.
    right: usize,
    expand: bool,
}

impl Layout {
    /// The right side starts at the tab stop nearest to the middle, and both sides get the width
    /// of the smaller one.
    fn new(o: &Options) -> Layout {
        let step = if o.look.expand_tabs { 1 } else { 8 };
        let mut right = (o.width + 3 + step) / (2 * step) * step;
        let width = if right > 3 && right < o.width {
            (right - 3).min(o.width - right)
        } else {
            0
        };
        if width == 0 {
            right = o.width;
        }
        Layout {
            width,
            mark: ((right + width).max(1) - 1) / 2,
            right,
            expand: o.look.expand_tabs,
        }
    }
}

/// Moves from column `from` to column `to`, with tabs if allowed.
pub fn pad(out: &mut Vec<u8>, mut from: usize, to: usize, tabs: bool) {
    if tabs {
        while from / 8 < to / 8 {
            out.extend_from_slice(b"\t");
            from += 8 - from % 8;
        }
    }
    while from < to {
        out.extend_from_slice(b" ");
        from += 1;
    }
}

/// Writes one side, cut to its width, and returns the column reached. The cursor of the text can
/// be past the cut and come back with a carriage return or a backspace.
fn side(out: &mut Vec<u8>, line: &[u8], origin: usize, l: &Layout) -> usize {
    let (mut at, mut drawn) = (0, 0);
    for b in line {
        match b {
            b'\n' => break,
            b'\r' => {
                out.extend_from_slice(b"\r");
                pad(out, 0, origin, !l.expand);
                (at, drawn) = (0, 0);
            }
            8 => {
                if at > 0 {
                    at -= 1;
                    if at < l.width {
                        if drawn > at {
                            out.push(8);
                        } else {
                            pad(out, drawn, at, false);
                        }
                        drawn = at;
                    }
                }
            }
            b'\t' => {
                let next = at + 8 - at % 8;
                if at == drawn {
                    if l.expand {
                        drawn = next.min(l.width);
                        pad(out, at, drawn, false);
                    } else if next < l.width {
                        out.extend_from_slice(b"\t");
                        drawn = next;
                    }
                }
                at = next;
            }
            b' '..=b'~' => {
                if at < l.width {
                    out.push(*b);
                    drawn = at + 1;
                }
                at += 1;
            }
            0 | 11 | 12 => {
                if at < l.width {
                    out.push(*b);
                }
            }
            b => {
                if at <= l.width {
                    out.push(*b);
                    drawn = at;
                }
            }
        }
    }
    drawn
}

/// The mark between two lines; an absent line is empty.
fn mark(a: &[u8], b: &[u8], common: bool) -> u8 {
    let ends = |d: &[u8]| d.ends_with(b"\n");
    match (a.is_empty(), b.is_empty()) {
        (true, _) if common => b')',
        (true, _) => b'>',
        (_, true) if common => b'(',
        (_, true) => b'<',
        _ if common => b' ',
        _ if ends(a) == ends(b) => b'|',
        _ if ends(b) => b'\\',
        _ => b'/',
    }
}

fn row(out: &mut Vec<u8>, a: &[u8], b: &[u8], common: bool, l: &Layout, color: bool) {
    let mark = mark(a, b, common);
    let ink = match mark {
        b'<' => RED,
        b'>' => GREEN,
        _ => PLAIN,
    };
    colored(out, color, ink, |out| {
        let mut at = side(out, a, 0, l);
        if mark != b' ' {
            pad(out, at, l.mark, !l.expand);
            out.push(mark);
            at = l.mark + 1;
        }
        if !b.is_empty() && b[0] != b'\n' {
            pad(out, at, l.right, !l.expand);
            side(out, b, l.right, l);
        }
        if a.ends_with(b"\n") || b.ends_with(b"\n") {
            out.extend_from_slice(b"\n");
        }
    });
}

/// Whether every byte takes exactly one column.
pub fn printable(d: &[u8]) -> bool {
    let n = d.len();
    if n < 32 {
        return d.iter().all(|b| (b' '..=b'~').contains(b));
    }
    let ok = |at| U8x32::load(d, at).in_range(b' ', b'~').all();
    (0..n - 32).step_by(32).all(ok) && ok(n - 32)
}

/// `printable` for the first `n` bytes at `at`, in one step when 32 bytes can be read there.
#[inline(always)]
fn printable_at(data: &[u8], at: usize, n: usize) -> bool {
    match data[at..].first_chunk::<32>() {
        Some(block) if n <= 32 => {
            let other = !U8x32::load(block, 0).in_range(b' ', b'~').bitmask();
            u64::from(other) & ((1 << n) - 1) == 0
        }
        _ => printable(&data[at..at + n]),
    }
}

/// Memory behind the text of a buffer, reserved for a whole block of rows.
struct Spare<'a> {
    out: &'a mut [MaybeUninit<u8>],
    at: usize,
}

/// What fixed-size writes need behind the last byte.
const SLOP: usize = 64;

impl Spare<'_> {
    /// Copies `n` bytes at `from`, up to 64 of them as whole blocks.
    #[inline(always)]
    fn copy(&mut self, data: &[u8], from: usize, n: usize) {
        let to = &mut self.out[self.at..];
        self.at += n;
        if n <= 32
            && let (Some(s), Some(d)) = (data[from..].first_chunk(), to.first_chunk_mut())
        {
            *d = <[u8; 32]>::map(*s, MaybeUninit::new);
        } else if n <= 64
            && let (Some(s), Some(d)) = (data[from..].first_chunk(), to.first_chunk_mut())
        {
            *d = <[u8; 64]>::map(*s, MaybeUninit::new);
        } else {
            for (d, s) in to[..n].iter_mut().zip(&data[from..from + n]) {
                d.write(*s);
            }
        }
    }

    #[inline(always)]
    fn fill(&mut self, b: u8, n: usize) {
        let to = &mut self.out[self.at..];
        self.at += n;
        match to.first_chunk_mut::<16>() {
            Some(d) if n <= 16 => *d = [MaybeUninit::new(b); 16],
            _ => to[..n].fill(MaybeUninit::new(b)),
        }
    }

    #[inline(always)]
    fn push(&mut self, b: u8) {
        self.out[self.at].write(b);
        self.at += 1;
    }

    /// [`pad`] without a loop over the columns.
    #[inline(always)]
    fn pad(&mut self, from: usize, to: usize, tabs: bool) {
        if from >= to {
        } else if tabs && from / 8 < to / 8 {
            self.fill(b'\t', to / 8 - from / 8);
            self.fill(b' ', to % 8);
        } else {
            self.fill(b' ', to - from);
        }
    }
}

/// Rows of both sides still to write, as lines `i..ae` and `j..be`.
#[derive(Clone, Copy)]
struct Block {
    i: usize,
    ae: usize,
    j: usize,
    be: usize,
    common: bool,
}

/// Writes up to `take` rows whose lines end in a newline and take one column for each byte. Stops
/// at the first other row.
fn simple_rows(w: &mut Spare, a: Lines, b: Lines, r: &mut Block, take: usize, l: &Layout) {
    for _ in 0..take {
        let (a0, a1) = (a.starts[r.i], a.starts[r.i + usize::from(r.i < r.ae)]);
        let (b0, b1) = (b.starts[r.j], b.starts[r.j + usize::from(r.j < r.be)]);
        let (x, y) = (&a.data[a0..a1], &b.data[b0..b1]);
        let unfinished = |d: &[u8]| d.last().is_some_and(|c| *c != b'\n');
        if unfinished(x) || unfinished(y) {
            return;
        }
        let (na, nb) = (x.len().saturating_sub(1), y.len().saturating_sub(1));
        if !printable_at(a.data, a0, na) || !printable_at(b.data, b0, nb) {
            return;
        }
        let mark = mark(x, y, r.common);
        let mut at = na.min(l.width);
        w.copy(a.data, a0, at);
        if mark != b' ' {
            w.pad(at, l.mark, !l.expand);
            w.push(mark);
            at = l.mark + 1;
        }
        if nb > 0 {
            w.pad(at, l.right, !l.expand);
            w.copy(b.data, b0, nb.min(l.width));
        }
        w.push(b'\n');
        r.i += usize::from(r.i < r.ae);
        r.j += usize::from(r.j < r.be);
    }
}

fn block(
    out: &mut Out,
    a: Lines,
    b: Lines,
    mut r: Block,
    l: &Layout,
    color: bool,
) -> Result<(), i32> {
    let fast = !color && l.width > 0 && l.width <= 4096 && l.right <= 4096;
    let widest = l.right + l.width + 2;
    while r.i < r.ae || r.j < r.be {
        out.poll()?;
        if fast {
            let fit = Out::FLUSH.saturating_sub(out.buf.len()) / widest;
            if fit < 2 && !out.buf.is_empty() {
                out.flush()?;
                continue;
            }
            let take = fit.min((r.ae - r.i).max(r.be - r.j));
            if take >= 2 {
                out.buf.reserve(take * widest + SLOP);
                let len = out.buf.len();
                let mut w = Spare {
                    out: out.buf.spare_capacity_mut(),
                    at: 0,
                };
                simple_rows(&mut w, a, b, &mut r, take, l);
                let written = w.at;
                // SAFETY: `Spare` only advances `at` over bytes it has written, and its bounds
                // checks keep them within the spare capacity.
                unsafe { out.buf.set_len(len + written) };
                if r.i == r.ae && r.j == r.be {
                    break;
                }
            }
        }
        let line = |t: Lines, k: &mut usize, end: usize| -> Range<usize> {
            let from = *k;
            *k += usize::from(from < end);
            t.starts[from]..t.starts[*k]
        };
        let (x, y) = (line(a, &mut r.i, r.ae), line(b, &mut r.j, r.be));
        row(&mut out.buf, &a.data[x], &b.data[y], r.common, l, color);
    }
    out.poll()
}

pub fn render(out: &mut Out, c: &Comparison, o: &Options) -> Result<(), i32> {
    let l = Layout::new(o);
    let (left, right) = (c.left(), c.right());
    let mut write = |a: (usize, usize), b: (usize, usize), common: bool| {
        if common && o.suppress_common {
            return Ok(());
        }
        let r = Block {
            i: a.0,
            ae: a.1,
            j: b.0,
            be: if common && o.left_column { b.0 } else { b.1 },
            common,
        };
        block(out, left, right, r, &l, o.look.color)
    };
    let (mut ai, mut bi) = (0, 0);
    for h in c.hunks(o.margin()) {
        write((ai, h.a0), (bi, h.b0), true)?;
        write((h.a0, h.a1), (h.b0, h.b1), false)?;
        (ai, bi) = (h.a1, h.b1);
    }
    write((ai, left.len()), (bi, right.len()), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::split_starts;

    /// Lines of every length around the block sizes, with some that are not simple.
    fn text(seed: usize) -> Vec<u8> {
        let mut out = vec![];
        for i in 0..if cfg!(miri) { 40 } else { 700 } {
            let n = i * 7 % 90 + seed;
            out.extend((0..n).map(|k| b' ' + ((i * 31 + k) % 95) as u8));
            if (i + seed).is_multiple_of(13) {
                out.extend(*b"\tx\r\x08\xc3y");
            }
            out.push(b'\n');
        }
        out.extend(b"no newline");
        out
    }

    #[test]
    fn blocks_of_rows_equal_rows_written_one_by_one() {
        let (a, b) = (text(0), text(3));
        let (sa, sb) = (split_starts(&a), split_starts(&b));
        let lines = |data, starts| Lines { data, starts };
        let (left, right) = (lines(&a, &sa), lines(&b, &sb));
        for (width, expand) in [
            (130, false),
            (130, true),
            (20, false),
            (60, true),
            (150, false),
        ] {
            let mut o = Options {
                width,
                ..Options::default()
            };
            o.look.expand_tabs = expand;
            let l = Layout::new(&o);
            for (ae, be) in [(left.len(), right.len()), (left.len(), 0), (9, right.len())] {
                for common in [false, true] {
                    let rows = Block {
                        i: 0,
                        ae,
                        j: 0,
                        be,
                        common,
                    };
                    let mut out = Out::new();
                    block(&mut out, left, right, rows, &l, false).unwrap();
                    let mut want = vec![];
                    for k in 0..ae.max(be) {
                        let line = |t: Lines, end| if k < end { t.at(k).to_vec() } else { vec![] };
                        row(
                            &mut want,
                            &line(left, ae),
                            &line(right, be),
                            common,
                            &l,
                            false,
                        );
                    }
                    assert!(out.buf == want, "{width} {expand} {ae} {be} {common}");
                }
            }
        }
    }
}
