//! Turns the difference between two screens into few bytes: the cheapest cursor movement, the
//! shorter of a style change and a reset, and erase and repeat commands for runs.
use crate::caps::{Caps, Depth, Palette};
use crate::cell::*;
use crate::grid::{Grid, Hashes};
use crate::scroll::scroll_if_cheaper;

const SYNC: u32 = 2026;

/// The state the terminal is in, as far as the bytes written so far tell.
pub struct Encoder {
    /// Wrap each frame so that the terminal shows it at once (mode 2026).
    pub sync: bool,
    pub rep: bool,
    pub bce: bool,
    pub explicit_pos: bool,
    pub depth: Depth,
    /// The terminal may scroll a band of rows itself.
    pub hard_scroll: bool,
    /// How often a scroll was searched for.
    #[cfg(test)]
    pub searches: usize,
    /// The terminal has more rows than the grid, so its last row is not the grid's.
    pub rows_clamped: bool,
    palette: Palette,
    drew: bool,
    redraw: bool,
    /// Attributes and colours, or `None` when unknown.
    pub(crate) pen: Option<(u16, u64)>,
    /// Column and row, or `None` when unknown.
    pub(crate) position: Option<(usize, usize)>,
    pub(crate) cursor_hidden: bool,
}

/// Appends a decimal number.
pub(crate) fn decimal(out: &mut Vec<u8>, n: usize) {
    if n >= 10 {
        decimal(out, n / 10);
    }
    out.push(b'0' + (n % 10) as u8);
}

/// Appends a control sequence with one parameter, which is left out when it is 1.
pub(crate) fn csi(out: &mut Vec<u8>, n: usize, end: u8) {
    out.extend_from_slice(b"\x1b[");
    if n != 1 {
        decimal(out, n);
    }
    out.push(end);
}

pub(crate) fn digits(n: usize) -> usize {
    n.checked_ilog10().map_or(1, |d| d as usize + 1)
}

/// Length of what `csi` writes.
pub(crate) fn csi_len(n: usize) -> usize {
    if n == 1 { 3 } else { 3 + digits(n) }
}

fn mode(out: &mut Vec<u8>, mode: u32, on: bool) {
    out.extend_from_slice(b"\x1b[?");
    decimal(out, mode as usize);
    out.push(if on { b'h' } else { b'l' });
}

/// Appends one parameter of a style sequence.
fn param(out: &mut Vec<u8>, first: &mut bool, n: usize) {
    if !std::mem::take(first) {
        out.push(b';');
    }
    decimal(out, n);
}

/// How to reach a column.
#[derive(Clone, Copy)]
enum Across {
    Stay,
    Forward,
    /// Write the cells in between, which are already there.
    Through,
    Back,
    Backspace,
    Home,
    HomeForward,
    HomeThrough,
    Column,
}

const INTENSITY: u16 = BOLD | DIM;
const UNDERLINES: u16 = UNDERLINE | UNDERCURL;

/// One row of both screens.
struct Row<'a> {
    row: usize,
    fa: &'a [u64],
    na: &'a [u64],
    fb: &'a [u64],
    nb: &'a [u64],
    /// Start of the blanks in one background colour that end the row.
    tail: usize,
    mono: bool,
}

impl Row<'_> {
    /// Colours as the terminal will show them.
    fn colors(&self, i: usize) -> u64 {
        if self.mono { 0 } else { self.nb[i] }
    }

    fn differs(&self, i: usize) -> bool {
        self.fa[i] != self.na[i] || self.fb[i] != self.nb[i]
    }

    fn next_change(&self, from: usize) -> usize {
        (from..self.na.len())
            .find(|i| self.differs(*i))
            .unwrap_or(self.na.len())
    }

    /// Length of the run of cells that look like cell `d`, up to the last one that changed.
    fn run(&self, d: usize) -> usize {
        let (a, b) = (self.na[d], self.colors(d));
        let blank = is_blank(a);
        let mut n = 1;
        for i in d + 1..self.na.len() {
            let alike = if blank {
                is_blank(self.na[i]) && bg(self.colors(i)) == bg(b)
            } else {
                self.na[i] == a && self.colors(i) == b
            };
            if !alike {
                break;
            }
            if self.differs(i) {
                n = i + 1 - d;
            }
        }
        n
    }

    /// Cost of going from column `at` to the first change after column `from`.
    fn hop(&self, at: usize, from: usize) -> usize {
        let next = self.next_change(from);
        if next >= self.na.len() || next == at {
            0
        } else {
            (next - at).min(csi_len(next - at))
        }
    }

    /// Whether cell `i` is a space better written as part of a run of blanks.
    fn is_run_space(&self, i: usize) -> bool {
        glyph(self.na[i]) == b' ' as u32
            && (i >= self.tail || i + 1 < self.na.len() && glyph(self.na[i + 1]) == b' ' as u32)
    }

    fn repeats(&self, i: usize) -> bool {
        i + 1 < self.na.len()
            && self.na[i + 1] == self.na[i]
            && self.colors(i + 1) == self.colors(i)
    }
}

impl Encoder {
    pub fn new(sync: bool) -> Encoder {
        Encoder {
            sync,
            rep: false,
            bce: true,
            explicit_pos: false,
            depth: Depth::True,
            hard_scroll: true,
            #[cfg(test)]
            searches: 0,
            rows_clamped: false,
            palette: Palette::new(),
            drew: false,
            redraw: false,
            pen: None,
            position: None,
            cursor_hidden: false,
        }
    }

    /// Adapts to what the terminal turned out to be able to do.
    pub fn follow(&mut self, caps: &Caps) {
        if self.depth != caps.depth {
            self.pen = None;
            self.redraw |= self.drew;
        }
        self.depth = caps.depth;
        self.rep = caps.rep;
        self.bce = caps.bce;
        self.explicit_pos = caps.explicit_pos;
    }

    /// Assumes nothing about the state of the terminal any more.
    pub fn forget(&mut self) {
        self.pen = None;
        self.position = None;
        self.cursor_hidden = false;
    }

    /// Makes the next frame write every cell.
    pub fn redraw(&mut self, g: &mut Grid) {
        g.invalidate();
        self.forget();
    }

    /// Colours as the terminal will show them.
    fn wire(&self, b: u64) -> u64 {
        if self.depth == Depth::Mono { 0 } else { b }
    }

    fn color(&mut self, out: &mut Vec<u8>, first: &mut bool, raw: u32, background: bool) {
        let base = if background { 40 } else { 30 };
        if raw == 0 || self.depth == Depth::Mono {
            return param(out, first, base + 9);
        }
        match self.depth {
            Depth::True => {
                for n in [base + 8, 2] {
                    param(out, first, n);
                }
                for shift in [16, 8, 0] {
                    param(out, first, (raw >> shift & 255) as usize);
                }
            }
            Depth::C16 => {
                let i = self.palette.nearest(raw, true) as usize;
                param(out, first, base + i + if i < 8 { 0 } else { 52 });
            }
            _ => {
                let i = self.palette.nearest(raw, false) as usize;
                for n in [base + 8, 5, i] {
                    param(out, first, n);
                }
            }
        }
    }

    fn attrs(out: &mut Vec<u8>, first: &mut bool, bits: u16) {
        for (bit, code) in [
            (BOLD, 1),
            (DIM, 2),
            (ITALIC, 3),
            (UNDERLINE, 4),
            (REVERSE, 7),
            (STRIKE, 9),
        ] {
            if bits & bit != 0 {
                param(out, first, code);
            }
        }
        if bits & UNDERCURL != 0 {
            param(out, first, 4);
            out.extend_from_slice(b":3");
        }
    }

    /// The change from pen `old` to the new style.
    fn style_delta(&mut self, out: &mut Vec<u8>, old: (u16, u64), attr: u16, b: u64) {
        let mut first = true;
        let removed = old.0 & !attr;
        let mut added = attr & !old.0;
        // One code turns off both of a pair, so the one that stays is set again.
        for (bits, code) in [
            (INTENSITY, 22),
            (ITALIC, 23),
            (UNDERLINES, 24),
            (REVERSE, 27),
            (STRIKE, 29),
        ] {
            if removed & bits != 0 {
                param(out, &mut first, code);
                added |= attr & bits;
            }
        }
        Encoder::attrs(out, &mut first, added);
        if fg(b) != fg(old.1) {
            self.color(out, &mut first, fg(b), false);
        }
        if bg(b) != bg(old.1) {
            self.color(out, &mut first, bg(b), true);
        }
    }

    fn style_reset(&mut self, out: &mut Vec<u8>, attr: u16, b: u64) {
        let mut first = true;
        param(out, &mut first, 0);
        Encoder::attrs(out, &mut first, attr);
        if fg(b) != 0 {
            self.color(out, &mut first, fg(b), false);
        }
        if bg(b) != 0 {
            self.color(out, &mut first, bg(b), true);
        }
    }

    pub(crate) fn style(&mut self, a: u64, b: u64, out: &mut Vec<u8>) {
        let (attr, b) = (attr(a), self.wire(b));
        let old = self.pen.map(|p| (p.0, self.wire(p.1)));
        if old == Some((attr, b)) {
            return;
        }
        out.extend_from_slice(b"\x1b[");
        let start = out.len();
        if let Some(old) = old {
            self.style_delta(out, old, attr, b);
            // A reset can only be shorter when something is turned off.
            let off =
                old.0 & !attr != 0 || fg(b) == 0 && fg(old.1) != 0 || bg(b) == 0 && bg(old.1) != 0;
            if off {
                let delta = out.len() - start;
                self.style_reset(out, attr, b);
                if out.len() - start < 2 * delta {
                    out.drain(start..start + delta);
                } else {
                    out.truncate(start + delta);
                }
            }
        } else {
            self.style_reset(out, attr, b);
        }
        out.push(b'm');
        self.pen = Some((attr, b));
    }

    /// Whether a blank on background `b` looks the same when written with the current pen.
    fn pen_draws_blank(&self, b: u64) -> bool {
        self.pen.is_some_and(|(attr, pen)| {
            attr & (UNDERLINES | REVERSE | STRIKE) == 0 && bg(self.wire(pen)) == bg(self.wire(b))
        })
    }

    fn pen_draws(&self, a: u64, b: u64) -> bool {
        if is_blank(a) {
            self.pen_draws_blank(b)
        } else {
            self.pen.map(|p| (p.0, self.wire(p.1))) == Some((attr(a), self.wire(b)))
        }
    }

    /// Bytes to write the cells `from..to` again, if that takes at most `room`.
    fn through(&self, g: &Grid, row: usize, from: usize, to: usize, room: usize) -> Option<usize> {
        if self.pen.is_none() || to - from > room {
            return None;
        }
        let base = row * g.cols;
        let (mut i, mut cost) = (from, 0);
        while i < to {
            let a = g.next.a[base + i];
            let c = glyph(a);
            cost += char::from_u32(c).map_or(4, char::len_utf8);
            let unsafe_glyph = width(a) == 0 || is_pooled(c) || self.explicit_pos && c >= 0x80;
            if unsafe_glyph || cost > room || !self.pen_draws(a, g.next.b[base + i]) {
                return None;
            }
            i += width(a);
        }
        (i == to).then_some(cost)
    }

    fn move_known(&self, g: &Grid, old: (usize, usize), new: (usize, usize), out: &mut Vec<u8>) {
        let ((from, old_row), (col, row)) = (old, new);
        let dy = row.abs_diff(old_row);
        let feeds = row > old_row && dy < csi_len(dy);
        let relative = match dy {
            0 => 0,
            _ if feeds => dy,
            _ => csi_len(dy),
        };
        let absolute = dy > 0 && csi_len(row + 1) < relative;
        let vertical = if absolute { csi_len(row + 1) } else { relative };
        let cup = cup_len(col, row);
        let mut best = None;
        if let Some(mut limit) = cup.checked_sub(vertical) {
            // Later choices win ties.
            let mut offer = |limit: &mut usize, cost: usize, how: Across| {
                if cost <= *limit {
                    *limit = cost;
                    best = Some(how);
                }
            };
            if col == 0 {
                offer(&mut limit, 1, Across::Home);
            } else if limit >= 2 {
                offer(&mut limit, 1 + csi_len(col), Across::HomeForward);
                if let Some(n) = self.through(g, row, 0, col, limit - 1) {
                    offer(&mut limit, 1 + n, Across::HomeThrough);
                }
            }
            offer(&mut limit, csi_len(col + 1), Across::Column);
            if from > col {
                let n = from - col;
                if n < csi_len(n) && n <= limit {
                    offer(&mut limit, n, Across::Backspace);
                } else {
                    offer(&mut limit, csi_len(n), Across::Back);
                }
            } else if from < col {
                offer(&mut limit, csi_len(col - from), Across::Forward);
                if let Some(n) = self.through(g, row, from, col, limit) {
                    offer(&mut limit, n, Across::Through);
                }
            } else {
                best = Some(Across::Stay);
            }
        }
        let Some(across) = best else {
            return cursor_to(out, col, row);
        };
        if absolute {
            csi(out, row + 1, b'd');
        } else if feeds {
            out.resize(out.len() + dy, b'\n');
        } else if dy > 0 {
            csi(out, dy, if row < old_row { b'A' } else { b'B' });
        }
        if let Across::Home | Across::HomeForward | Across::HomeThrough = across {
            out.push(b'\r');
        }
        let cells = match across {
            Across::Through => from..col,
            Across::HomeThrough => 0..col,
            _ => 0..0,
        };
        for a in &g.next.a[row * g.cols..][cells] {
            g.write_glyph(*a, out);
        }
        match across {
            Across::Forward => csi(out, col - from, b'C'),
            Across::HomeForward => csi(out, col, b'C'),
            Across::Back => csi(out, from - col, b'D'),
            Across::Backspace => out.resize(out.len() + from - col, 8),
            Across::Column => csi(out, col + 1, b'G'),
            _ => {}
        }
    }

    pub(crate) fn move_to(&mut self, g: &Grid, col: usize, row: usize, out: &mut Vec<u8>) {
        match self.position {
            None => cursor_to(out, col, row),
            Some(old) if old == (col, row) => {}
            Some(old) => self.move_known(g, old, (col, row), out),
        }
        self.position = Some((col, row));
    }

    /// Writes the cell at column `d`, or the run that starts there. Returns the column after it.
    fn cell(&mut self, g: &Grid, r: &Row, d: usize, out: &mut Vec<u8>) -> usize {
        let cols = r.na.len();
        let (a, b) = (r.na[d], r.colors(d));
        self.move_to(g, d, r.row, out);
        let blank = is_blank(a);
        if !(blank && self.pen_draws_blank(b)) {
            self.style(a, b, out);
        }
        let erasable = blank && (self.bce || bg(b) == 0);
        if erasable && d >= r.tail && cols - d > 3 {
            out.extend_from_slice(b"\x1b[K");
            return cols;
        }
        let c = glyph(a);
        let runs = (erasable || self.rep) && width(a) == 1 && (0x20..0x7F).contains(&c);
        let n = if runs { r.run(d) } else { 1 };
        if n >= 4 {
            let after = r.hop(d + n, d + n);
            let print = n + after;
            let erase = if erasable {
                csi_len(n) + r.hop(d, d + n)
            } else {
                print
            };
            let repeat = if self.rep {
                1 + csi_len(n - 1) + after
            } else {
                print
            };
            if erase < print && erase <= repeat {
                csi(out, n, b'X');
                return d + n;
            }
            if repeat < print {
                out.push(c as u8);
                csi(out, n - 1, b'b');
                self.position = (d + n < cols).then_some((d + n, r.row));
                return d + n;
            }
        }
        g.write_glyph(a, out);
        let end = d + width(a);
        let lost = end >= cols || is_pooled(c) || self.explicit_pos && c >= 0x80;
        self.position = (!lost).then_some((end, r.row));
        end
    }

    /// Whether cell `i` can be written as is right after the cell before it.
    fn is_text(&self, r: &Row, i: usize, pen: (u16, u64)) -> bool {
        let a = r.na[i];
        (0x20..0x7F).contains(&glyph(a))
            && !r.is_run_space(i)
            && (attr(a), r.colors(i)) == pen
            && width(a) == 1
            && !(self.rep && r.repeats(i))
    }

    fn row(&mut self, g: &Grid, row: usize, out: &mut Vec<u8>) {
        let at = row * g.cols..(row + 1) * g.cols;
        let mut r = Row {
            row,
            fa: &g.front.a[at.clone()],
            na: &g.next.a[at.clone()],
            fb: &g.front.b[at.clone()],
            nb: &g.next.b[at],
            tail: 0,
            mono: self.depth == Depth::Mono,
        };
        let Some(last) = g.cols.checked_sub(1).map(|i| bg(r.colors(i))) else {
            return;
        };
        r.tail = (0..g.cols)
            .rev()
            .find(|i| !is_blank(r.na[*i]) || bg(r.colors(*i)) != last)
            .map_or(0, |i| i + 1);
        let mut c = 0;
        loop {
            let d = r.next_change(c);
            if d >= g.cols {
                return;
            }
            let pen = self.pen.map(|p| (p.0, self.wire(p.1)));
            let here = self.position == Some((d, row));
            if let Some(pen) = pen.filter(|p| here && self.is_text(&r, d, *p)) {
                // A run of text in the current style needs no other sequence.
                let end = (d + 1..g.cols)
                    .find(|i| !r.differs(*i) || !self.is_text(&r, *i, pen))
                    .unwrap_or(g.cols);
                out.extend(r.na[d..end].iter().map(|a| *a as u8));
                self.position = (end < g.cols).then_some((end, row));
                c = end;
            } else if width(r.na[d]) == 0 {
                c = d + 1;
            } else {
                c = self.cell(g, &r, d, out);
            }
        }
    }

    /// Appends the bytes that bring the terminal from the last frame to `g`.
    pub fn diff(&mut self, g: &mut Grid, out: &mut Vec<u8>) {
        let start = out.len();
        if std::mem::take(&mut self.redraw) {
            g.invalidate();
            self.pen = None;
        }
        let changed = g.settle();
        if self.sync && changed > 0 {
            mode(out, SYNC, true);
        }
        let body = out.len();
        let (hashed, scrolled) = scroll_if_cheaper(g, self, out, changed);
        let mut next = g.next_damaged(0);
        while let Some(row) = next {
            next = g.next_damaged(row + 1);
            if !scrolled || g.row_differs(row) {
                self.row(g, row, out);
            }
        }
        let drew = out.len() != body;
        if !drew {
            out.truncate(start);
        }
        if !self.cursor_hidden {
            mode(out, 25, false);
            self.cursor_hidden = true;
        }
        if drew && self.sync {
            mode(out, SYNC, false);
        }
        g.commit(match hashed {
            true => Hashes::Ready,
            false if self.hard_scroll => Hashes::Missing,
            false => Hashes::Unused,
        });
        g.maybe_compact();
        self.drew = true;
    }
}

/// Length of what `cursor_to` writes.
pub(crate) fn cup_len(col: usize, row: usize) -> usize {
    match (col, row) {
        (0, 0) => 3,
        (0, _) => 3 + digits(row + 1),
        _ => 4 + digits(row + 1) + digits(col + 1),
    }
}

fn cursor_to(out: &mut Vec<u8>, col: usize, row: usize) {
    out.extend_from_slice(b"\x1b[");
    if (col, row) != (0, 0) {
        decimal(out, row + 1);
        if col != 0 {
            out.push(b';');
            decimal(out, col + 1);
        }
    }
    out.push(b'H');
}
