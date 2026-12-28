//! `pkg/tui/color.blood`.
use crate::*;

/// Packed 32-bit terminal color (`size_of == 4`, `align_of == 4`).
/// `raw == 0` represents `terminal.Color.Default` (transparent / inherited).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Color {
pub raw: u32,
}
rt::shown_piece!(Color);
impl std::fmt::Display for Color {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Color {{ raw: {} }}", self.raw)
}
}
impl rt::Hash for Color {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
}
}
impl Default for Color {
fn default() -> Self {
Color { raw: 0 }
}
}

/// Sentinel default / inherited terminal color (`Color { raw: 0 }`).
pub const COLOR_DEFAULT: Color = Color { raw: 0 };

impl Color {
/// Returns the default / inherited terminal color.
#[inline]
pub fn default() -> Color {
COLOR_DEFAULT
}
}

impl Color {
/// Wraps a raw `term`-packed 32-bit color lane.
#[inline]
pub fn from_raw(raw: u32) -> Color {
Color { raw }
}
}

impl Color {
/// Returns the underlying `term`-packed 32-bit color lane.
#[inline]
pub fn raw(self) -> u32 {
self.raw
}
}

impl Color {
/// Whether `c` is the default / inherited terminal color (`raw == 0`).
#[inline]
pub fn is_default(self) -> bool {
self.raw == 0
}
}

impl Color {
/// Packs an sRGB color into the `term` 32-bit wire lane.
#[inline]
pub fn rgb(r: u8, g: u8, b: u8) -> Color {
Color { raw: (heme_ui_tokens::COLOR_TAG_RGB << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32 }
}
}

impl Color {
/// Packs a 24-bit `0xRRGGBB` hex color into the `term` 32-bit wire lane.
#[inline]
pub fn hex(hex: u32) -> Color {
Color { raw: (heme_ui_tokens::COLOR_TAG_RGB << 24) | (hex & 0x00ff_ffff) }
}
}

impl Color {
/// Packs an xterm-256 palette index (`0..=255`).
#[inline]
pub fn palette(idx: u8) -> Color {
Color { raw: (heme_ui_tokens::COLOR_TAG_PALETTE << 24) | idx as u32 }
}
}

impl Color {
/// Packs an ANSI 0..=15 index.
#[inline]
pub fn ansi(idx: u8) -> Color {
Color { raw: (heme_ui_tokens::COLOR_TAG_ANSI << 24) | idx as u32 }
}
}

impl Color {
/// Linearly blends `overlay` over `base` by `alpha` (`0..=255`) for RGB packed colors.
/// Non-RGB colors snap to `overlay` when `alpha >= 128`, else `base`.
#[inline]
pub fn tint(self, overlay: Color, alpha: u8) -> Color {
if alpha == 0 {
return self;
}
if alpha == 255 {
return overlay;
}
let b0 = self.raw;
let o0 = overlay.raw;
if (b0 >> 24) == heme_ui_tokens::COLOR_TAG_RGB && (o0 >> 24) == heme_ui_tokens::COLOR_TAG_RGB {
let a = alpha as u32;
let inv = 255 - a;
let r = ((((b0 >> 16) & 255) * inv + ((o0 >> 16) & 255) * a + 127) / 255) as u8;
let g = ((((b0 >> 8) & 255) * inv + ((o0 >> 8) & 255) * a + 127) / 255) as u8;
let b = (((b0 & 255) * inv + (o0 & 255) * a + 127) / 255) as u8;
Color::rgb(r, g, b)
} else if alpha >= 128 {
overlay
} else {
self
}
}
}

impl Color {
/// Unpacks `c` into a `terminal.Color` via `terminal.unpack_color`.
#[inline]
pub fn to_term(self) -> heme_terminal::Color {
heme_terminal::unpack_color(self.raw)
}
}

/// Converts `(foreground, background, attributes)` into a `terminal.Style`
/// (`attributes` holds `ui.tokens.ATTR_*` bits).
#[inline]
pub fn to_term_style(foreground: Color, background: Color, attributes: u16) -> heme_terminal::Style {
heme_terminal::Style { fg: heme_terminal::unpack_color(foreground.raw), bg: heme_terminal::unpack_color(background.raw), attr: heme_terminal::Attr { bits: attributes } }
}
