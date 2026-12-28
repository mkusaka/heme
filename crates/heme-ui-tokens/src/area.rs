//! `pkg/ui_tokens/area.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
pub x: u16,
pub y: u16,
pub w: u16,
pub h: u16,
}
rt::shown_piece!(Area);
impl std::fmt::Display for Area {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Area {{ x: {}, y: {}, w: {}, h: {} }}", self.x, self.y, self.w, self.h)
}
}

impl Area {
/// Zero-sized rectangle at the origin.
#[inline]
pub fn zero() -> Area {
Area { x: 0, y: 0, w: 0, h: 0 }
}
}

impl Area {
/// Constructs a rectangle from whole-cell coordinates.
#[inline]
pub fn new(x: u16, y: u16, w: u16, h: u16) -> Area {
Area { x, y, w, h }
}
}

impl Area {
/// Whether the rectangle covers zero cells.
#[inline]
pub fn is_empty(self) -> bool {
self.w == 0 || self.h == 0
}
}

impl Area {
/// Right edge (exclusive), computed in `u64` to avoid `u16` overflow.
#[inline]
pub fn right(self) -> u64 {
self.x as u64 + self.w as u64
}
}

impl Area {
/// Bottom edge (exclusive), computed in `u64` to avoid `u16` overflow.
#[inline]
pub fn bottom(self) -> u64 {
self.y as u64 + self.h as u64
}
}

impl Area {
/// Whether cell `(col, row)` lies inside `a`.
#[inline]
pub fn contains(self, col: u64, row: u64) -> bool {
col >= self.x as u64 && row >= self.y as u64 && col < self.right() && row < self.bottom()
}
}

impl Area {
/// Returns `a` shrunk by `px` horizontally and `py` vertically on each side, clamping to empty.
/// If the shifted origin cannot be represented in `u16`, the corresponding extent is clamped to 0.
pub fn inset(self, px: u16, py: u16) -> Area {
let dx: u64 = px as u64 * 2;
let dy: u64 = py as u64 * 2;
let raw_nx: u64 = self.x as u64 + px as u64;
let raw_ny: u64 = self.y as u64 + py as u64;
let nw: u64 = if raw_nx <= 65535 && self.w as u64 > dx {
self.w as u64 - dx
} else {
0
};
let nh: u64 = if raw_ny <= 65535 && self.h as u64 > dy {
self.h as u64 - dy
} else {
0
};
let nx: u64 = raw_nx.min(65535);
let ny: u64 = raw_ny.min(65535);
Area { x: nx as u16, y: ny as u16, w: nw as u16, h: nh as u16 }
}
}

impl Area {
/// Intersection of two whole-cell rectangles, or `Area.zero()` when disjoint.
pub fn intersect(self, b: Area) -> Area {
let x0: u64 = (self.x as u64).max(b.x as u64);
let y0: u64 = (self.y as u64).max(b.y as u64);
let x1: u64 = self.right().min(b.right());
let y1: u64 = self.bottom().min(b.bottom());
if x1 <= x0 || y1 <= y0 {
Area::zero()
} else {
Area { x: x0 as u16, y: y0 as u16, w: (x1 - x0) as u16, h: (y1 - y0) as u16 }
}
}
}

impl Area {
/// Splits `a` horizontally into a left slice of width at most `left_w` and the remaining right slice
/// after `gap` columns. If the right origin exceeds `u16::MAX`, the right slice is empty so the two
/// slices stay disjoint.
pub fn split_left(self, left_w: u16, gap: u16) -> (Area, Area) {
let aw: u64 = self.w as u64;
let lw: u64 = aw.min(left_w as u64);
let skip: u64 = aw.min(lw + gap as u64);
let raw_rx: u64 = self.x as u64 + skip;
let rx: u64 = raw_rx.min(65535);
let rw: u64 = if raw_rx <= 65535 {
aw - skip
} else {
0
};
(Area { x: self.x, y: self.y, w: lw as u16, h: self.h }, Area { x: rx as u16, y: self.y, w: rw as u16, h: self.h })
}
}

impl Area {
/// Splits `a` vertically into a top slice of height at most `top_h` and the remaining bottom slice
/// after `gap` rows. If the bottom origin exceeds `u16::MAX`, the bottom slice is empty so the two
/// slices stay disjoint.
pub fn split_top(self, top_h: u16, gap: u16) -> (Area, Area) {
let ah: u64 = self.h as u64;
let th: u64 = ah.min(top_h as u64);
let skip: u64 = ah.min(th + gap as u64);
let raw_ry: u64 = self.y as u64 + skip;
let ry: u64 = raw_ry.min(65535);
let rh: u64 = if raw_ry <= 65535 {
ah - skip
} else {
0
};
(Area { x: self.x, y: self.y, w: self.w, h: th as u16 }, Area { x: self.x, y: ry as u16, w: self.w, h: rh as u16 })
}
}
