//! `pkg/ui_tokens/cell_bits.blood`.
use crate::*;

pub const CELL_GLYPH_MASK: u64 = 0xffff_ffff;

pub const CELL_POOLED: u32 = 0x8000_0000;

pub const CELL_ATTR_SHIFT: u64 = 32;

pub const CELL_ATTR_MASK: u64 = 0xffff_0000_0000;

pub const CELL_WIDTH_SHIFT: u64 = 48;

pub const CELL_WIDTH_MASK: u64 = 3;

pub const CELL_FLAGS_SHIFT: u64 = 50;

/// A blank cell in the default style: a space one column wide (`cell_a(32, 0, 1)`).
pub const CELL_BLANK: u64 = 0x0001_0000_0000_0020;

/// Packed color tag bits in the high byte of each 32-bit `fg`/`bg` lane (`0` is terminal default).
pub const COLOR_TAG_DEFAULT: u32 = 0;

pub const COLOR_TAG_ANSI: u32 = 1;

pub const COLOR_TAG_PALETTE: u32 = 2;

pub const COLOR_TAG_RGB: u32 = 3;

/// SGR attribute bitmask inside the 16-bit attribute lane.
pub const ATTR_BOLD: u16 = 1;

pub const ATTR_DIM: u16 = 2;

pub const ATTR_ITALIC: u16 = 4;

pub const ATTR_UNDERLINE: u16 = 8;

pub const ATTR_BLINK: u16 = 16;

pub const ATTR_REVERSE: u16 = 32;

pub const ATTR_HIDDEN: u16 = 64;

pub const ATTR_STRIKE: u16 = 128;

pub const ATTR_UNDERCURL: u16 = 256;

pub const ATTR_OVERLINE: u16 = 512;

/// Packs lane `a` from a scalar (or pooled index), already-shifted `attr_bits`, and `width`,
/// masking each input to its lane (`CELL_GLYPH_MASK`, `CELL_ATTR_MASK`, `CELL_WIDTH_MASK`).
#[inline]
pub fn cell_a(glyph: u64, attr_bits: u64, width: u64) -> u64 {
(glyph & CELL_GLYPH_MASK) | (attr_bits & CELL_ATTR_MASK) | ((width & CELL_WIDTH_MASK) << CELL_WIDTH_SHIFT)
}

/// Terminal color packed into a 32-bit lane (high byte = `COLOR_TAG_*`, low 24 bits = index or
/// RGB). `raw == 0` is the canonical default/inherited color; tag-0 words with a nonzero payload
/// created via `from_raw` are non-canonical.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackedColor {
pub(crate) raw: u32,
}
rt::shown_piece!(PackedColor);
impl std::fmt::Display for PackedColor {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "PackedColor {{ raw: {} }}", self.raw)
}
}
impl rt::Hash for PackedColor {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
}
}
impl Default for PackedColor {
fn default() -> Self {
PackedColor { raw: 0 }
}
}

impl PackedColor {
/// Returns the default (inherited) terminal color (`raw == 0`).
#[inline]
pub fn default() -> PackedColor {
PackedColor { raw: 0 }
}
}

impl PackedColor {
/// Wraps a raw 32-bit packed color word without masking so callers can inspect or reject invalid
/// encodings.
#[inline]
pub fn from_raw(raw: u32) -> PackedColor {
PackedColor { raw }
}
}

impl PackedColor {
/// Returns the underlying 32-bit packed color word.
#[inline]
pub fn raw(self) -> u32 {
self.raw
}
}

impl PackedColor {
/// Returns the high-byte color tag (`c.raw() >> 24`).
#[inline]
pub fn tag(self) -> u32 {
self.raw >> 24u32
}
}

impl PackedColor {
/// Reports whether `c` is the canonical default/inherited color (`raw == 0`).
/// Tag-0 words with a nonzero payload from `from_raw` are non-canonical and return `false`.
#[inline]
pub fn is_default(self) -> bool {
self.raw == 0
}
}

impl PackedColor {
/// Packs a 24-bit sRGB color with `COLOR_TAG_RGB`.
#[inline]
pub fn rgb(r: u8, g: u8, b: u8) -> PackedColor {
PackedColor { raw: (COLOR_TAG_RGB << 24u32) | ((r as u32) << 16u32) | ((g as u32) << 8u32) | b as u32 }
}
}

impl PackedColor {
/// Packs a 24-bit `0xRRGGBB` hex color with `COLOR_TAG_RGB`, masking to the low 24 bits.
#[inline]
pub fn hex(rgb24: u32) -> PackedColor {
PackedColor { raw: (COLOR_TAG_RGB << 24u32) | (rgb24 & 0x00ff_ffff) }
}
}

impl PackedColor {
/// Packs an ANSI 16-color index with `COLOR_TAG_ANSI`, masking `idx` to `0..=15` (`idx & 0x0f`).
#[inline]
pub fn ansi(idx: u8) -> PackedColor {
PackedColor { raw: (COLOR_TAG_ANSI << 24u32) | (idx & 0x0f) as u32 }
}
}

impl PackedColor {
/// Packs an xterm-256 palette index (`0..=255`) with `COLOR_TAG_PALETTE`, keeping `0..=15`
/// distinct from `ansi` (SGR `38;5;n` vs `30+i`/`90+i`).
#[inline]
pub fn palette(idx: u8) -> PackedColor {
PackedColor { raw: (COLOR_TAG_PALETTE << 24u32) | idx as u32 }
}
}

impl PackedColor {
/// Packs a canonical indexed color: `0..=15` uses `COLOR_TAG_ANSI`, `16..=255` uses
/// `COLOR_TAG_PALETTE`.
#[inline]
pub fn indexed(idx: u8) -> PackedColor {
let tag: u32 = if idx < 16 {
COLOR_TAG_ANSI
} else {
COLOR_TAG_PALETTE
};
PackedColor { raw: (tag << 24u32) | idx as u32 }
}
}

impl PackedColor {
/// Linearly blends `overlay` over `base` by `alpha` (`0..=255`) for RGB packed colors.
/// Non-RGB colors snap to `overlay` when `alpha >= 128`, else `base`.
#[inline]
pub fn tint(self, overlay: PackedColor, alpha: u8) -> PackedColor {
if alpha == 0 {
return self;
}
if alpha == 255 {
return overlay;
}
let b0 = self.raw;
let o0 = overlay.raw;
if self.tag() == COLOR_TAG_RGB && overlay.tag() == COLOR_TAG_RGB {
let a = alpha as u32;
let inv = 255 - a;
let r = ((((b0 >> 16u32) & 255) * inv + ((o0 >> 16u32) & 255) * a + 127) / 255) as u8;
let g = ((((b0 >> 8u32) & 255) * inv + ((o0 >> 8u32) & 255) * a + 127) / 255) as u8;
let b = (((b0 & 255) * inv + (o0 & 255) * a + 127) / 255) as u8;
PackedColor::rgb(r, g, b)
} else if alpha >= 128 {
overlay
} else {
self
}
}
}
