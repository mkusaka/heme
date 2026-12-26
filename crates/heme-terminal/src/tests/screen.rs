//! Blood's names for drawing and encoding, and a small terminal that replays what an encoder
//! wrote, so that a test can compare the screen it ends up with.
use super::support::no_allocs;
pub use crate::cell::*;
pub use crate::encode::Encoder;
pub use crate::grid::Grid;
use crate::grid::Hashes;
use crate::text;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

pub fn rect(x: usize, y: usize, w: usize, h: usize) -> Rect {
    Rect { x, y, w, h }
}

/// The character with number `c`.
pub fn ch<T>(c: T) -> char
where
    u32: TryFrom<T>,
{
    let c = u32::try_from(c).ok().unwrap();
    char::from_u32(c).unwrap()
}

pub fn rgb<T>(r: T, g: T, b: T) -> Color
where
    u32: TryFrom<T>,
{
    let part = |v: T| u32::try_from(v).ok().unwrap() & 255;
    Some(part(r) << 16 | part(g) << 8 | part(b))
}

pub fn default_style() -> Style {
    Style::default()
}

pub fn style_fg(fg: Color) -> Style {
    style_full(fg, None, 0)
}

pub fn style_fg_bg(fg: Color, bg: Color) -> Style {
    style_full(fg, bg, 0)
}

pub fn style_full(fg: Color, bg: Color, attr: u16) -> Style {
    Style { fg, bg, attr }
}

/// Packed colours of a cell.
pub fn colors(fg: Color, bg: Color) -> u64 {
    style_fg_bg(fg, bg).colors()
}

pub fn put_str(g: &mut Grid, x: usize, y: usize, s: &str, style: Style) -> usize {
    g.put_str(x, y, usize::MAX, s, style)
}

pub fn put_char(g: &mut Grid, x: usize, y: usize, c: char, style: Style) {
    g.put_char(x, y, c, style);
}

pub fn fill_rect(g: &mut Grid, r: Rect, c: char, style: Style) {
    g.fill_with(r.x, r.y, r.w, r.h, c, style);
}

pub fn draw_box(g: &mut Grid, r: Rect, style: Style) {
    g.frame(r.x, r.y, r.w, r.h, style);
}

pub fn cell_text(g: &Grid, x: usize, y: usize) -> String {
    g.text_at(x, y)
}

pub fn cell_at(g: &Grid, x: usize, y: usize) -> (u64, u64) {
    let i = y * g.cols + x;
    (g.next.a[i], g.next.b[i])
}

pub fn front_cell(g: &Grid, x: usize, y: usize) -> (u64, u64) {
    let i = y * g.cols + x;
    (g.front.a[i], g.front.b[i])
}

pub fn cell_width(g: &Grid, x: usize, y: usize) -> usize {
    width(cell_at(g, x, y).0)
}

pub fn commit(g: &mut Grid) {
    g.commit(Hashes::Missing);
}

/// Shows one row and leaves the damage of the others.
pub fn commit_row(g: &mut Grid, row: usize) {
    let damage = g.damage.clone();
    g.damage.fill(0);
    g.damage[row >> 6] |= 1 << (row & 63);
    commit(g);
    g.damage = damage;
    g.damage[row >> 6] &= !(1 << (row & 63));
}

pub fn has_damage(g: &Grid) -> bool {
    g.next_damaged(0).is_some()
}

pub fn damaged_row_count(g: &Grid) -> usize {
    (0..g.rows).filter(|r| g.is_damaged(*r)).count()
}

/// Every row that differs is marked, and nothing past the last row is.
pub fn verify_damage(g: &Grid) -> bool {
    let words = g.damage.len() == g.rows.div_ceil(64);
    let past = (g.rows..g.damage.len() * 64).all(|r| !g.is_damaged(r));
    words && past && (0..g.rows).all(|r| g.is_damaged(r) || !g.row_differs(r))
}

/// `verify_damage`, the sizes of the buffers, and that each wide glyph has its other columns.
pub fn verify_invariants(g: &Grid) -> bool {
    let total = g.cols * g.rows;
    let sizes = [&g.front.a, &g.front.b, &g.next.a, &g.next.b]
        .iter()
        .all(|l| l.len() == total);
    let pairs = |row: usize| {
        // How many further columns may (or, right after the glyph, must) follow.
        let (mut must, mut may) = (false, false);
        for a in &g.next.a[row * g.cols..(row + 1) * g.cols] {
            match width(*a) {
                0 if glyph(*a) == 0 && (must || may) => (must, may) = (false, true),
                1 if !must => may = false,
                2 if !must => (must, may) = (true, false),
                _ => return false,
            }
        }
        !must
    };
    sizes && verify_damage(g) && (0..g.rows).all(pairs)
}

/// Encodes a frame and returns how many bytes it took.
pub fn diff(g: &mut Grid, e: &mut Encoder, out: &mut Vec<u8>) -> usize {
    let before = out.len();
    e.diff(g, out);
    out.len() - before
}

/// `diff`, which must not allocate while `out` has room.
pub fn budget_diff(g: &mut Grid, e: &mut Encoder, out: &mut Vec<u8>) -> usize {
    out.reserve(frame_capacity(g.cols, g.rows));
    no_allocs(|| diff(g, e, out))
}

/// Room for any frame.
pub fn frame_capacity(cols: usize, rows: usize) -> usize {
    cols * rows * 48 + 4096
}

pub fn count(out: &[u8], want: &str) -> usize {
    out.windows(want.len())
        .filter(|w| *w == want.as_bytes())
        .count()
}

/// What a frame wrote, by mechanism. Blood's encoder counts this while it writes; here the
/// terminal below counts it while it reads.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Stats {
    pub bytes: usize,
    pub move_bytes: usize,
    pub move_cup: usize,
    pub move_cr: usize,
    pub move_lf: usize,
    pub move_bs: usize,
    pub move_cuf: usize,
    pub sgr: usize,
    pub sgr_bytes: usize,
    pub sync_bytes: usize,
    /// Glyphs written where the screen showed something else.
    pub cells: usize,
    pub erase_el: usize,
    pub erase_ech: usize,
    pub erase_cells: usize,
    pub erase_bytes: usize,
    pub rep: usize,
    pub rep_cells: usize,
    pub rep_bytes: usize,
    pub scrolls: usize,
    pub scroll_lines: usize,
    pub scroll_bytes: usize,
}

/// The screen of a terminal. It refuses what it does not know, and a relative move while a wrap
/// is pending, because terminals disagree about where that lands.
pub struct Vt {
    pub cols: usize,
    pub rows: usize,
    pub a: Vec<u64>,
    pub b: Vec<u64>,
    pub col: usize,
    pub row: usize,
    wrap: bool,
    attr: u16,
    pen: (Color, Color),
    pub shown: bool,
    top: usize,
    bottom: usize,
    last: (u32, usize),
    pub stats: Stats,
}

impl Vt {
    pub fn new(cols: usize, rows: usize) -> Vt {
        Vt {
            cols,
            rows,
            a: vec![BLANK; cols * rows],
            b: vec![0; cols * rows],
            col: 0,
            row: 0,
            wrap: false,
            attr: 0,
            pen: (None, None),
            shown: true,
            top: 0,
            bottom: rows - 1,
            last: (32, 1),
            stats: Stats::default(),
        }
    }

    fn glyph(&mut self, gl: u32, w: usize) {
        if std::mem::take(&mut self.wrap) {
            (self.col, self.row) = (0, self.row + 1);
        }
        if self.row >= self.rows || self.col >= self.cols || w == 0 {
            return;
        }
        let i = self.row * self.cols + self.col;
        let pen = colors(self.pen.0, self.pen.1);
        let new = (cell(gl, self.attr, w), pen);
        self.stats.cells += ((self.a[i], self.b[i]) != new) as usize;
        (self.a[i], self.b[i]) = new;
        if w == 2 && self.col + 1 < self.cols {
            (self.a[i + 1], self.b[i + 1]) = (cell(0, self.attr, 0), pen);
        }
        self.wrap = self.col + w >= self.cols;
        self.col = (self.col + w).min(self.cols - 1);
        self.last = (gl, w);
    }

    /// Reads the parameters of a style sequence. `4:3` counts as one.
    fn style(&mut self, params: &str) -> Option<()> {
        let mut rest = params.split(';');
        while let Some(p) = rest.next() {
            let mut color = || match (rest.next()?, rest.next()?) {
                ("5", i) => i.parse().ok().map(|i: u32| Some(1 << 30 | i)),
                ("2", r) => {
                    let part = |v: &str| v.parse::<u32>().ok();
                    let (r, g, b) = (part(r)?, part(rest.next()?)?, part(rest.next()?)?);
                    Some(rgb(r, g, b))
                }
                _ => None,
            };
            match p {
                "" | "0" => (self.attr, self.pen) = (0, (None, None)),
                "1" => self.attr |= BOLD,
                "2" => self.attr |= DIM,
                "3" => self.attr |= ITALIC,
                "4" => self.attr |= UNDERLINE,
                "4:3" => self.attr |= UNDERCURL,
                "7" => self.attr |= REVERSE,
                "9" => self.attr |= STRIKE,
                "22" => self.attr &= !(BOLD | DIM),
                "23" => self.attr &= !ITALIC,
                "24" => self.attr &= !(UNDERLINE | UNDERCURL),
                "27" => self.attr &= !REVERSE,
                "29" => self.attr &= !STRIKE,
                "38" => self.pen.0 = color()?,
                "48" => self.pen.1 = color()?,
                "39" => self.pen.0 = None,
                "49" => self.pen.1 = None,
                _ => return None,
            }
        }
        Some(())
    }

    /// Blanks columns `from..to` in the background of the pen.
    fn blank(&mut self, row: usize, from: usize, to: usize) {
        let at = row * self.cols;
        let to = to.min(self.cols);
        self.a[at + from..at + to].fill(BLANK);
        self.b[at + from..at + to].fill(colors(None, self.pen.1));
    }

    /// Moves the rows between the margins up or down by one.
    fn scroll(&mut self, up: bool) {
        let (from, to) = (self.top * self.cols, (self.bottom + 1) * self.cols);
        for lane in [&mut self.a, &mut self.b] {
            if up {
                lane.copy_within(from + self.cols..to, from);
            } else {
                lane.copy_within(from..to - self.cols, from + self.cols);
            }
        }
        self.blank(if up { self.bottom } else { self.top }, 0, self.cols);
    }

    fn is_whole(&self) -> bool {
        self.top == 0 && self.bottom + 1 == self.rows
    }

    /// Replays the escape sequence that starts `s` and returns its length.
    fn escape(&mut self, s: &str) -> Option<usize> {
        if s.starts_with("\x1bM") {
            if self.wrap || self.row == 0 && !self.is_whole() {
                return None;
            }
            if self.row > 0 {
                self.row -= 1;
                self.stats.move_bytes += 2;
            } else {
                self.scroll(false);
                self.stats.scrolls += 1;
                self.stats.scroll_lines += 1;
                self.stats.scroll_bytes += 2;
            }
            return Some(2);
        }
        let body = s.strip_prefix("\x1b[")?;
        let end = body.find(|c: char| ('@'..='~').contains(&c))?;
        let (params, last) = (&body[..end], body.as_bytes()[end]);
        let len = 2 + end + 1;
        if let Some(p) = params.strip_prefix('?') {
            match (p, last) {
                ("25", b'h' | b'l') => self.shown = last == b'h',
                ("2026", b'h' | b'l') => self.stats.sync_bytes += len,
                _ => return None,
            }
            return Some(len);
        }
        if last == b'm' {
            self.stats.sgr += 1;
            self.stats.sgr_bytes += len;
            self.style(params)?;
            return Some(len);
        }
        let mut numbers = params.split(';').map(|p| p.parse::<usize>().unwrap_or(0));
        let (raw, second) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
        let n = raw.max(1);
        let relative = matches!(last, b'A' | b'B' | b'D');
        if relative && self.wrap {
            return None;
        }
        match last {
            b'H' | b'G' | b'd' | b'C' | b'A' | b'B' | b'D' => {
                self.stats.move_bytes += len;
                self.wrap = false;
            }
            b'K' | b'X' => self.stats.erase_bytes += len,
            b'r' | b'S' | b'T' => self.stats.scroll_bytes += len,
            _ => {}
        }
        match last {
            b'H' => {
                (self.row, self.col) = (n - 1, second.max(1) - 1);
                self.stats.move_cup += 1;
            }
            b'G' => self.col = n - 1,
            b'd' => self.row = n - 1,
            b'C' => {
                self.col = (self.col + n).min(self.cols - 1);
                self.stats.move_cuf += 1;
            }
            b'A' => self.row = self.row.saturating_sub(n),
            b'B' => self.row = (self.row + n).min(self.rows - 1),
            b'D' => self.col = self.col.saturating_sub(n),
            b'K' if raw == 0 => {
                self.blank(self.row, self.col, self.cols);
                self.stats.erase_el += 1;
                self.stats.erase_cells += self.cols - self.col;
            }
            b'X' => {
                self.blank(self.row, self.col, self.col + n);
                self.stats.erase_ech += 1;
                self.stats.erase_cells += n;
            }
            b'b' => {
                let cells = self.stats.cells;
                for _ in 0..n {
                    self.glyph(self.last.0, self.last.1);
                }
                self.stats.cells = cells;
                self.stats.rep += 1;
                self.stats.rep_cells += n;
                self.stats.rep_bytes += len;
            }
            b'r' => {
                self.top = n - 1;
                self.bottom = if second > 0 { second } else { self.rows } - 1;
                (self.row, self.col, self.wrap) = (0, 0, false);
            }
            b'S' | b'T' => {
                for _ in 0..n {
                    self.scroll(last == b'S');
                }
                self.stats.scrolls += 1;
                self.stats.scroll_lines += n;
            }
            _ => return None,
        }
        Some(len)
    }

    /// Replays `out`. False when there is something in it that it does not know.
    pub fn apply(&mut self, g: &Grid, out: &[u8]) -> bool {
        let Ok(mut s) = std::str::from_utf8(out) else {
            return false;
        };
        let mut pool = g.pool.clone();
        self.stats.bytes += out.len();
        let mut fed = false;
        while !s.is_empty() {
            let first = s.as_bytes()[0];
            let mut feeds = false;
            let n = match first {
                0x1B => match self.escape(s) {
                    Some(n) => n,
                    None => return false,
                },
                b'\r' => {
                    (self.col, self.wrap) = (0, false);
                    self.stats.move_cr += 1;
                    self.stats.move_bytes += 1;
                    1
                }
                b'\n' => {
                    let at_end = self.row + 1 >= self.rows;
                    if self.wrap || at_end && !self.is_whole() {
                        return false;
                    }
                    if at_end {
                        self.scroll(true);
                        self.stats.scrolls += !fed as usize;
                        self.stats.scroll_lines += 1;
                        self.stats.scroll_bytes += 1;
                        feeds = true;
                    } else {
                        self.row += 1;
                        self.stats.move_lf += 1;
                        self.stats.move_bytes += 1;
                    }
                    1
                }
                8 => {
                    if self.wrap || self.col == 0 {
                        return false;
                    }
                    self.col -= 1;
                    self.stats.move_bs += 1;
                    self.stats.move_bytes += 1;
                    1
                }
                _ => {
                    let (n, w) = text::cluster(s);
                    let mut chars = s[..n].chars();
                    let gl = match (chars.next(), chars.next()) {
                        (Some(c), None) => c as u32,
                        _ => pool.intern(&s[..n]),
                    };
                    self.glyph(gl, w);
                    n
                }
            };
            fed = feeds;
            s = &s[n..];
        }
        true
    }

    /// Whether the screen looks like what the grid believes that it shows.
    pub fn matches(&self, g: &Grid) -> bool {
        let same = |i: usize| {
            let (ga, gb, a, b) = (g.front.a[i], g.front.b[i], self.a[i], self.b[i]);
            if is_blank(ga) {
                is_blank(a) && bg(gb) == bg(b)
            } else {
                ga == a && gb == b
            }
        };
        !self.shown && (0..g.cols * g.rows).all(same)
    }

    /// Encodes a frame and replays it. True when the screens agree and the hash of every row is
    /// its hash, or unknown for an encoder that never scrolls.
    pub fn frame(&mut self, g: &mut Grid, e: &mut Encoder, out: &mut Vec<u8>) -> bool {
        let from = out.len();
        budget_diff(g, e, out);
        let hashes = (0..g.rows).all(|r| {
            let h = g.hashes[r];
            h == g.row_hash(r) || h == 0 && !e.hard_scroll
        });
        self.apply(g, &out[from..]) && hashes && self.matches(g) && !has_damage(g)
    }

    /// What was counted since the last call.
    pub fn take_stats(&mut self) -> Stats {
        std::mem::take(&mut self.stats)
    }
}

/// The 24-bit value of a palette entry. Blood's cells can also hold the entry itself, which
/// neither tool uses, so the tests that are here draw with its value.
pub fn palette(i: u32) -> Color {
    Some(crate::caps::palette_rgb(i))
}

/// Compacts the pool when at least half of it is unused, whatever its size.
pub fn maybe_compact_pool(g: &mut Grid) {
    if g.should_compact(false) {
        g.compact();
    }
}
