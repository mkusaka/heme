//! Packed cells: one word for the glyph, attributes and width, and one for the two colours.

/// 24-bit colour, or `None` for the terminal's own.
pub type Color = Option<u32>;

pub const BOLD: u16 = 1;
pub const DIM: u16 = 2;
pub const ITALIC: u16 = 4;
pub const UNDERLINE: u16 = 8;
pub const REVERSE: u16 = 32;
pub const STRIKE: u16 = 128;
pub const UNDERCURL: u16 = 256;

/// Attributes that show on a blank cell.
const ON_BLANK: u64 = (UNDERLINE | REVERSE | STRIKE | UNDERCURL) as u64;

pub(crate) const GLYPH: u64 = 0xFFFF_FFFF;
/// Set on a glyph that is an index into the grapheme pool instead of a character.
pub(crate) const POOLED: u32 = 0x8000_0000;
pub(crate) const ATTR_SHIFT: u32 = 32;
pub(crate) const WIDTH_SHIFT: u32 = 48;

/// A space in the terminal's own colours.
pub(crate) const BLANK: u64 = cell(b' ' as u32, 0, 1);
/// Differs from every cell, so it is always redrawn.
pub(crate) const INVALID: u64 = u64::MAX;
/// The bits that tell whether a cell is a blank whose foreground does not show.
pub(crate) const BLANK_MASK: u64 = GLYPH | 3 << WIDTH_SHIFT | ON_BLANK << ATTR_SHIFT;

/// Marks a packed colour as 24-bit. Zero is the terminal's own colour.
pub(crate) const RGB_TAG: u32 = 3 << 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub attr: u16,
}

impl Style {
    pub(crate) fn colors(&self) -> u64 {
        let pack = |c: Color| c.map_or(0, |c| (RGB_TAG | c & 0xFF_FFFF) as u64);
        pack(self.fg) | pack(self.bg) << 32
    }
}

/// A cell of a glyph that takes `width` columns. The width field holds at most 2; further columns
/// follow as cells of width zero.
pub(crate) const fn cell(glyph: u32, attr: u16, width: usize) -> u64 {
    let width = if width > 2 { 2 } else { width as u64 };
    glyph as u64 | (attr as u64) << ATTR_SHIFT | width << WIDTH_SHIFT
}

pub(crate) fn glyph(a: u64) -> u32 {
    a as u32
}

/// Columns the cell takes, or 0 for the columns after the first of a wide glyph.
pub(crate) fn width(a: u64) -> usize {
    (a >> WIDTH_SHIFT) as usize & 3
}

pub(crate) fn attr(a: u64) -> u16 {
    (a >> ATTR_SHIFT) as u16
}

pub(crate) fn fg(b: u64) -> u32 {
    b as u32
}

pub(crate) fn bg(b: u64) -> u32 {
    (b >> 32) as u32
}

pub(crate) fn is_pooled(glyph: u32) -> bool {
    glyph & POOLED != 0
}

pub(crate) fn is_blank(a: u64) -> bool {
    a & BLANK_MASK == BLANK
}
