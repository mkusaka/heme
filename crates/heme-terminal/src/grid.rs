//! The screen as it is and as it should become, with the rows that may differ.
use crate::caps::Glyphs;
use crate::cell::*;
use crate::pool::{FNV_BASIS, FNV_PRIME, Pool};
use crate::scroll::Scratch;
use crate::text::WidthMethod;

/// Glyphs, attributes and widths in one lane and colours in the other.
#[derive(Default)]
pub(crate) struct Lanes {
    pub a: Vec<u64>,
    pub b: Vec<u64>,
}

impl Lanes {
    fn new(len: usize) -> Lanes {
        Lanes {
            a: vec![BLANK; len],
            b: vec![0; len],
        }
    }

    /// Refills the lanes for `len` cells. The memory is kept unless it is much too large.
    fn reuse(&mut self, len: usize, a: u64) {
        for (lane, fill) in [(&mut self.a, a), (&mut self.b, 0)] {
            let cap = lane.capacity();
            if len == 0 || cap > 8192 && len <= (cap - 1) / 4 {
                *lane = vec![fill; len];
            } else {
                lane.clear();
                lane.resize(len, fill);
            }
        }
    }
}

pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    /// What the terminal shows.
    pub(crate) front: Lanes,
    /// What is being drawn.
    pub(crate) next: Lanes,
    /// A bit for each row that may differ between the two.
    pub(crate) damage: Vec<u64>,
    /// Counts calls of `clear`. Rows whose `painted` is older are still blank.
    generation: u64,
    painted: Vec<u64>,
    pub(crate) scratch: Scratch,
    /// Hash of each front row, or zero when unknown.
    pub(crate) hashes: Vec<u64>,
    pub(crate) pool: Pool,
    pub glyphs: Glyphs,
    pub width_method: WidthMethod,
}

impl Grid {
    pub fn new(cols: usize, rows: usize) -> Grid {
        Grid {
            cols,
            rows,
            front: Lanes::new(cols * rows),
            next: Lanes::new(cols * rows),
            damage: vec![0; rows.div_ceil(64)],
            generation: 1,
            painted: vec![0; rows],
            scratch: Scratch::new(rows),
            hashes: vec![blank_hash(cols); rows],
            pool: Pool::new(),
            glyphs: Glyphs::Block,
            width_method: WidthMethod::default(),
        }
    }

    /// The text of a cell of the next screen, empty for the columns after the first of a wide
    /// glyph.
    pub fn text_at(&self, x: usize, y: usize) -> String {
        let mut out = vec![];
        self.write_glyph(self.next.a[y * self.cols + x], &mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    pub fn style_at(&self, x: usize, y: usize) -> Style {
        let i = y * self.cols + x;
        let color = |c: u32| (c != 0).then_some(c & 0xFF_FFFF);
        Style {
            fg: color(fg(self.next.b[i])),
            bg: color(bg(self.next.b[i])),
            attr: attr(self.next.a[i]),
        }
    }

    /// A row of the next screen as text.
    pub fn row_text(&self, y: usize) -> String {
        (0..self.cols).map(|x| self.text_at(x, y)).collect()
    }

    pub(crate) fn is_damaged(&self, row: usize) -> bool {
        self.damage[row >> 6] >> (row & 63) & 1 != 0
    }

    pub(crate) fn mark(&mut self, row: usize) {
        self.painted[row] = self.generation;
        self.damage[row >> 6] |= 1 << (row & 63);
    }

    /// Forgets what the terminal shows, so that every row is redrawn.
    pub(crate) fn invalidate(&mut self) {
        self.front.a.fill(INVALID);
        self.hashes.fill(0);
        (0..self.rows).for_each(|r| self.mark(r));
    }

    /// Blanks the next screen. Only rows drawn since the last call are touched.
    pub fn clear(&mut self) {
        for row in 0..self.rows {
            if self.painted[row] != self.generation {
                continue;
            }
            let at = row * self.cols..(row + 1) * self.cols;
            let mut diff = 0;
            for (a, b) in self.next.a[at.clone()].iter_mut().zip(&mut self.next.b[at]) {
                diff |= (*a ^ BLANK) | *b;
                (*a, *b) = (BLANK, 0);
            }
            if diff != 0 {
                self.mark(row);
            }
        }
        self.generation += 1;
    }

    /// Changes the size. What was drawn stays, and everything is redrawn.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        // The front is about to be invalid, so its memory becomes the new next screen.
        let mut next = std::mem::take(&mut self.front);
        next.reuse(cols * rows, BLANK);
        let keep = self.cols.min(cols);
        for row in 0..self.rows.min(rows) {
            let (from, to) = (row * self.cols, row * cols);
            next.a[to..to + keep].copy_from_slice(&self.next.a[from..from + keep]);
            next.b[to..to + keep].copy_from_slice(&self.next.b[from..from + keep]);
            let cut = cols < self.cols && cols > 0 && width(self.next.a[from + cols]) == 0;
            if cut || cols > 0 && width(next.a[to + cols - 1]) == 2 {
                // A wide glyph lost its right part.
                for i in (to..to + cols).rev() {
                    let w = width(next.a[i]);
                    (next.a[i], next.b[i]) = (BLANK, 0);
                    if w != 0 {
                        break;
                    }
                }
            }
        }
        self.front = std::mem::replace(&mut self.next, next);
        self.front.reuse(cols * rows, INVALID);
        (self.cols, self.rows) = (cols, rows);
        self.painted = vec![self.generation; rows];
        self.scratch = Scratch::new(rows);
        self.hashes = vec![0; rows];
        self.damage = vec![0; rows.div_ceil(64)];
        (0..rows).for_each(|r| self.mark(r));
        self.compact();
    }

    pub(crate) fn row_differs(&self, row: usize) -> bool {
        let at = row * self.cols..(row + 1) * self.cols;
        let differ = |x: &Vec<u64>, y: &Vec<u64>| x[at.clone()] != y[at.clone()];
        differ(&self.front.a, &self.next.a) || differ(&self.front.b, &self.next.b)
    }

    /// The damaged rows in order.
    pub(crate) fn damaged_rows(&self) -> impl Iterator<Item = usize> + use<> {
        let words = self.damage.clone();
        words.into_iter().enumerate().flat_map(|(i, w)| {
            let mut rest = w;
            std::iter::from_fn(move || {
                let bit = (rest != 0).then(|| rest.trailing_zeros() as usize)?;
                rest &= rest - 1;
                Some(i * 64 + bit)
            })
        })
    }

    /// Clears the damage of rows that ended up unchanged and returns how many changed.
    pub(crate) fn settle(&mut self) -> usize {
        let mut changed = 0;
        for row in self.damaged_rows() {
            if self.row_differs(row) {
                changed += 1;
            } else {
                self.damage[row >> 6] &= !(1 << (row & 63));
            }
        }
        changed
    }

    /// Records that the terminal now shows the next screen. `hashed` means that the scratch
    /// space holds the hashes of the damaged rows.
    pub(crate) fn commit(&mut self, hashed: bool) {
        for row in self.damaged_rows() {
            self.hashes[row] = if hashed {
                self.scratch.hashes[row]
            } else {
                self.row_hash(row)
            };
            let at = row * self.cols..(row + 1) * self.cols;
            self.front.a[at.clone()].copy_from_slice(&self.next.a[at.clone()]);
            self.front.b[at.clone()].copy_from_slice(&self.next.b[at]);
        }
        self.damage.fill(0);
    }

    /// Hash of a row of the next screen in four interleaved lanes, equal for equal content.
    pub(crate) fn row_hash(&self, row: usize) -> u64 {
        let at = row * self.cols..(row + 1) * self.cols;
        let (a, b) = (&self.next.a[at.clone()], &self.next.b[at]);
        let word = |a: u64, b: u64| {
            let g = glyph(a);
            let a = if is_pooled(g) {
                // Pool indexes change when the pool is compacted, but hashes do not.
                a & !GLYPH ^ mix(FNV_BASIS, self.pool.hashes[(g & !POOLED) as usize])
            } else {
                a
            };
            a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        };
        let mut h = [FNV_BASIS; 4];
        let (a4, a_rest) = a.as_chunks::<4>();
        let (b4, b_rest) = b.as_chunks::<4>();
        for (a, b) in a4.iter().zip(b4) {
            for i in 0..4 {
                h[i] = mix(h[i], word(a[i], b[i]));
            }
        }
        for (h, (a, b)) in h.iter_mut().zip(a_rest.iter().zip(b_rest)) {
            *h = mix(*h, word(*a, *b));
        }
        h.into_iter().fold(FNV_BASIS, mix)
    }

    /// Writes the glyph of a cell.
    pub(crate) fn write_glyph(&self, a: u64, out: &mut Vec<u8>) {
        let g = glyph(a);
        if width(a) == 0 {
        } else if is_pooled(g) {
            out.extend_from_slice(self.pool.text(g));
        } else {
            let c = char::from_u32(g).unwrap_or('\u{FFFD}');
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }

    /// Drops the clusters that no cell uses.
    fn compact(&mut self) {
        if self.pool.len() == 0 {
            return;
        }
        let mut fresh = Pool::new();
        let mut map = vec![u32::MAX; self.pool.len()];
        for lane in [&mut self.next.a, &mut self.front.a] {
            for a in lane.iter_mut().filter(|a| **a != INVALID) {
                let g = glyph(*a);
                if is_pooled(g) {
                    let to = &mut map[(g & !POOLED) as usize];
                    if *to == u32::MAX {
                        *to = fresh.adopt(&self.pool, (g & !POOLED) as usize);
                    }
                    *a = *a & !GLYPH | *to as u64;
                }
            }
        }
        self.pool = fresh;
    }

    /// Compacts the pool once it has grown and at least half of it is unused.
    pub(crate) fn maybe_compact(&mut self) {
        let before = (self.pool.len(), self.pool.bytes.len());
        if before.0 <= self.pool.next_look.0 && before.1 <= self.pool.next_look.1 {
            return;
        }
        let mut used = vec![false; self.pool.len()];
        for a in self.next.a.iter().chain(&self.front.a) {
            let g = glyph(*a);
            if *a != INVALID && is_pooled(g) {
                used[(g & !POOLED) as usize] = true;
            }
        }
        let live = used.iter().filter(|u| **u).count();
        let bytes: usize = (0..used.len())
            .filter(|i| used[*i])
            .map(|i| self.pool.size_of(i))
            .sum();
        if before.0 > live * 2 || before.0 > live && before.1 > bytes * 2 {
            self.compact();
        }
        let after = (self.pool.len(), self.pool.bytes.len());
        self.pool.next_look = (
            (after.0.min(before.0) * 2).max(256),
            (after.1.min(before.1) * 2).max(4096),
        );
    }
}

fn mix(h: u64, word: u64) -> u64 {
    (h ^ word).wrapping_mul(FNV_PRIME)
}

fn blank_hash(cols: usize) -> u64 {
    let lane = |i: usize| (0..(cols + 3 - i) / 4).fold(FNV_BASIS, |h, _| mix(h, BLANK));
    (0..4).map(lane).fold(FNV_BASIS, mix)
}
