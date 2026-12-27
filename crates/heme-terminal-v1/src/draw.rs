//! Drawing into the next screen. Every write compares first, so that drawing the same content
//! again leaves a row undamaged.
use crate::caps::Glyphs;
use crate::cell::*;
use crate::grid::Grid;
use crate::text::{self, Cut, WidthMethod, plain_ascii, plain_one, scalar_width};

/// Characters that terminals disagree about, which are pooled so that the encoder does not rely
/// on the cursor position after them.
fn is_uncertain(c: char) -> bool {
    const TEXT_EMOJI: [(u32, u32); 48] = [
        (0x2600, 0x2604),
        (0x260E, 0x260E),
        (0x2611, 0x2611),
        (0x2618, 0x2618),
        (0x261D, 0x261D),
        (0x2620, 0x2620),
        (0x2622, 0x2623),
        (0x2626, 0x2626),
        (0x262A, 0x262A),
        (0x262E, 0x262F),
        (0x2638, 0x263A),
        (0x2640, 0x2640),
        (0x2642, 0x2642),
        (0x265F, 0x2660),
        (0x2663, 0x2663),
        (0x2665, 0x2666),
        (0x2668, 0x2668),
        (0x267B, 0x267B),
        (0x267E, 0x267E),
        (0x2692, 0x2692),
        (0x2694, 0x2697),
        (0x2699, 0x2699),
        (0x269B, 0x269C),
        (0x26A0, 0x26A0),
        (0x26A7, 0x26A7),
        (0x26B0, 0x26B1),
        (0x26C8, 0x26C8),
        (0x26CF, 0x26CF),
        (0x26D1, 0x26D1),
        (0x26D3, 0x26D3),
        (0x26E9, 0x26E9),
        (0x26F0, 0x26F1),
        (0x26F4, 0x26F4),
        (0x26F7, 0x26F9),
        (0x2702, 0x2702),
        (0x2708, 0x2709),
        (0x270C, 0x270D),
        (0x270F, 0x270F),
        (0x2712, 0x2712),
        (0x2714, 0x2714),
        (0x2716, 0x2716),
        (0x271D, 0x271D),
        (0x2721, 0x2721),
        (0x2733, 0x2734),
        (0x2744, 0x2744),
        (0x2747, 0x2747),
        (0x2763, 0x2764),
        (0x27A1, 0x27A1),
    ];
    match c as u32 {
        c @ 0x2600..=0x27BF => TEXT_EMOJI.iter().any(|(a, z)| (*a..=*z).contains(&c)),
        0x1F1E6..=0x1F1FF | 0xE000..=0xF8FF | 0xF0000..=0x10FFFD => true,
        _ => false,
    }
}

/// The next part of the cluster `s` that is drawn on its own: its text, its width, and the
/// length it takes with what is skipped around it.
fn piece(s: &str, method: WidthMethod) -> (&str, usize, usize) {
    let mut chars = s.char_indices();
    let single = chars.next().is_none() || chars.next().is_none();
    match method {
        WidthMethod::Wcwidth if !single => {
            let Some((start, first)) = s.char_indices().find(|(_, c)| scalar_width(*c) > 0) else {
                return ("", 0, s.len());
            };
            let after = start + first.len_utf8();
            let end = s[after..]
                .find(|c| c == '\u{200D}' || scalar_width(c) != 0)
                .map_or(s.len(), |n| after + n);
            (&s[start..end], scalar_width(first), end)
        }
        WidthMethod::NoZwj if !single => {
            let start = s.len() - s.trim_start_matches('\u{200D}').len();
            let part = s[start..].split('\u{200D}').next().unwrap_or("");
            let end = start + part.len();
            let next = if end < s.len() { end + 3 } else { end };
            (part, text::cluster_width(part, WidthMethod::Unicode), next)
        }
        _ => (s, text::cluster_width(s, method), s.len()),
    }
}

impl Grid {
    fn set(&mut self, i: usize, a: u64, b: u64) -> bool {
        let changed = (self.next.a[i], self.next.b[i]) != (a, b);
        (self.next.a[i], self.next.b[i]) = (a, b);
        changed
    }

    /// Blanks what stays of the wide glyphs that cells `x` to `end` of a row cut through.
    fn split_wide(&mut self, row: usize, x: usize, end: usize) -> bool {
        let base = row * self.cols;
        let mut dirty = false;
        if x > 0 && width(self.next.a[base + x]) == 0 {
            for i in (base..base + x).rev() {
                let w = width(self.next.a[i]);
                dirty |= self.set(i, BLANK, 0);
                if w != 0 {
                    break;
                }
            }
        }
        for i in base + end..base + self.cols {
            if width(self.next.a[i]) != 0 {
                break;
            }
            dirty |= self.set(i, BLANK, 0);
        }
        dirty
    }

    /// Puts a glyph of `w` columns at a place where it fits.
    fn put_glyph(&mut self, x: usize, row: usize, glyph: u32, w: usize, style: &Style) {
        let i = row * self.cols + x;
        let mut dirty = false;
        if w > 1 || width(self.next.a[i]) != 1 {
            dirty = self.split_wide(row, x, x + w);
        }
        let colors = style.colors();
        dirty |= self.set(i, cell(glyph, style.attr, w), colors);
        for k in 1..w {
            dirty |= self.set(i + k, cell(0, style.attr, 0), colors);
        }
        if dirty {
            self.mark(row);
        }
    }

    fn glyph_of(&mut self, c: char) -> u32 {
        if is_uncertain(c) {
            self.pool.intern(c.encode_utf8(&mut [0; 4]))
        } else {
            c as u32
        }
    }

    /// Whether a glyph of `w` columns fits at `x`. One that does not is drawn as blanks.
    fn fits(&mut self, x: usize, row: usize, w: usize, style: &Style) -> bool {
        if x + w <= self.cols {
            return true;
        }
        for x in x..self.cols {
            self.put_glyph(x, row, b' ' as u32, 1, style);
        }
        false
    }

    pub fn put_char(&mut self, x: usize, row: usize, c: char, style: Style) {
        let w = scalar_width(c);
        if w > 0 && row < self.rows && x < self.cols && self.fits(x, row, w, &style) {
            let glyph = self.glyph_of(c);
            self.put_glyph(x, row, glyph, w, &style);
        }
    }

    /// Draws a horizontal bar cell filled to `n` eighths.
    pub fn put_eighth(&mut self, x: usize, row: usize, n: u32, style: Style) {
        let glyph = match (self.glyphs, n.min(8)) {
            (Glyphs::Ascii, 8) => '=' as u32,
            (Glyphs::Ascii, 4..) => '-' as u32,
            (Glyphs::Ascii, _) | (_, 0) => ' ' as u32,
            (_, 8) => 0x2588,
            (_, n) => 0x2590 - n,
        };
        if row < self.rows && x < self.cols {
            self.put_glyph(x, row, glyph, 1, &style);
        }
    }

    fn put_ascii(&mut self, x: usize, row: usize, s: &[u8], style: &Style) {
        let end = (x + s.len()).min(self.cols);
        if x >= end {
            return;
        }
        let mut dirty = self.split_wide(row, x, end);
        let base = row * self.cols;
        let (empty, colors) = (cell(0, style.attr, 1), style.colors());
        let a = &mut self.next.a[base + x..base + end];
        let b = &mut self.next.b[base + x..base + end];
        let mut diff = 0;
        for ((a, b), c) in a.iter_mut().zip(b).zip(s) {
            let new = *c as u64 | empty;
            diff |= (*a ^ new) | (*b ^ colors);
            (*a, *b) = (new, colors);
        }
        dirty |= diff != 0;
        if dirty {
            self.mark(row);
        }
    }

    /// Draws `s` in at most `max` columns and returns the column after it.
    pub fn put_str(&mut self, x: usize, row: usize, max: usize, s: &str, style: Style) -> usize {
        let limit = x.saturating_add(max);
        let visible = row < self.rows;
        let (mut at, mut rest) = (x, s);
        while !rest.is_empty() && at < limit {
            let run = plain_ascii(rest).min(limit - at);
            if run > 0 {
                if visible {
                    self.put_ascii(at, row, &rest.as_bytes()[..run], &style);
                }
                at += run;
                rest = &rest[run..];
                continue;
            }
            let one = plain_one(rest.as_bytes());
            let after = &rest.as_bytes()[one..];
            if one > 0 && (after.first().is_none_or(u8::is_ascii) || plain_one(after) > 0) {
                if visible && at < self.cols {
                    let c = rest.chars().next().unwrap_or(' ');
                    self.put_glyph(at, row, c as u32, 1, &style);
                }
                at += 1;
                rest = &rest[one..];
                continue;
            }
            let (len, _) = text::cluster(rest);
            let mut parts = &rest[..len];
            while !parts.is_empty() {
                let (part, w, next) = piece(parts, self.width_method);
                if w > limit - at.min(limit) {
                    return at;
                }
                if w > 0 {
                    if visible && at < self.cols && self.fits(at, row, w, &style) {
                        let mut chars = part.chars();
                        let glyph = match (chars.next(), chars.next()) {
                            (Some(c), None) if w <= 2 => self.glyph_of(c),
                            _ => self.pool.intern(part),
                        };
                        self.put_glyph(at, row, glyph, w, &style);
                    }
                    at += w;
                }
                parts = &parts[next..];
            }
            rest = &rest[len..];
        }
        at
    }

    /// Draws `s` in at most `max` columns, with an ellipsis when it is cut.
    pub fn put_fit(&mut self, x: usize, row: usize, max: usize, s: &str, style: Style) -> usize {
        let cut = text::fit_with(s, max, Cut::Right, self.width_method);
        self.put_str(x, row, max, &cut, style)
    }

    /// Fills a rectangle with blanks.
    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, style: Style) {
        self.fill_with(x, y, w, h, ' ', style);
    }

    pub(crate) fn fill_with(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        c: char,
        style: Style,
    ) {
        let (x1, y1) = ((x + w).min(self.cols), (y + h).min(self.rows));
        let (new, colors) = (cell(c as u32, style.attr, 1), style.colors());
        if x >= x1 {
            return;
        }
        for row in y..y1 {
            let mut dirty = self.split_wide(row, x, x1);
            let base = row * self.cols;
            let a = &mut self.next.a[base + x..base + x1];
            let mut diff = 0;
            for (a, b) in a.iter_mut().zip(&mut self.next.b[base + x..base + x1]) {
                diff |= (*a ^ new) | (*b ^ colors);
                (*a, *b) = (new, colors);
            }
            dirty |= diff != 0;
            if dirty {
                self.mark(row);
            }
        }
    }

    /// Draws a border with rounded corners.
    pub fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, style: Style) {
        if w == 0 || h == 0 {
        } else if h == 1 {
            self.fill_with(x, y, w, 1, '─', style);
        } else if w == 1 {
            self.fill_with(x, y, 1, h, '│', style);
        } else {
            let (x1, y1) = (x + w - 1, y + h - 1);
            for (x, y, c) in [(x, y, '╭'), (x1, y, '╮'), (x, y1, '╰'), (x1, y1, '╯')] {
                self.put_char(x, y, c, style);
            }
            for y in [y, y1] {
                self.fill_with(x + 1, y, w - 2, 1, '─', style);
            }
            for x in [x, x1] {
                self.fill_with(x, y + 1, 1, h - 2, '│', style);
            }
        }
    }
}
