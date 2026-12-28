//! `pkg/tui/engine/packed.blood`.
use crate::*;

/// Border glyph discriminant bytes stored in `TuiStyle.border`.
pub const BORDER_NONE: u8 = 0;

pub const BORDER_SINGLE: u8 = 1;

pub const BORDER_ROUNDED: u8 = 2;

pub const BORDER_DOUBLE: u8 = 3;

pub const BORDER_THICK: u8 = 4;

pub const BORDER_LEFT_THICK: u8 = 5;

pub const BORDER_LEFT_THIN: u8 = 6;

pub const BORDER_SPLIT_THICK: u8 = 7;

pub const BORDER_TOP_THIN: u8 = 8;

/// Overlay anchor discriminant bytes stored in `OverlaySlot.anchor`.
pub const OVERLAY_CENTER: u8 = 0;

pub const OVERLAY_TOP_CENTER: u8 = 1;

pub const OVERLAY_TOP_RIGHT: u8 = 2;

pub const OVERLAY_RIGHT: u8 = 3;

pub const OVERLAY_ABS: u8 = 4;

/// Full non-lock Kitty modifier mask (ignores CapsLock 64 / NumLock 128).
pub const KEY_MOD_MASK: u8 = 0x3f;

pub const KEY_EXTRA_MODS: u8 = KEY_MOD_MASK & !(heme_terminal::MOD_SHIFT | heme_terminal::MOD_CTRL);

/// Cross-axis alignment packed into the low nibble (`0..3`) of `TuiStyle.align`.
pub const ALIGN_STRETCH: u8 = 0;

pub const ALIGN_START: u8 = 1;

pub const ALIGN_CENTER: u8 = 2;

pub const ALIGN_END: u8 = 3;

/// Main-axis justification packed into the high nibble (`0..4 << 4`) of `TuiStyle.align`.
pub const JUSTIFY_START: u8 = 0;

pub const JUSTIFY_CENTER: u8 = 16;

pub const JUSTIFY_END: u8 = 32;

pub const JUSTIFY_BETWEEN: u8 = 48;

pub const JUSTIFY_AROUND: u8 = 64;

/// Style behavior flags stored in `TuiStyle.flags`.
pub const SFLAG_WRAP: u8 = 1;

pub const SFLAG_CLIP: u8 = 2;

pub const SFLAG_OVERLAY: u8 = 4;

pub const SFLAG_BACKDROP: u8 = 8;

pub const SFLAG_CUT_LEFT: u8 = 16;

pub const SFLAG_CUT_MIDDLE: u8 = 32;

pub const SFLAG_TEXT_CENTER: u8 = 64;

pub const SFLAG_TEXT_RIGHT: u8 = 128;

/// Packed 16-byte style attached to every `Decl` node (`size_of == 16`, `align_of == 4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TuiStyle {
pub fg: u32,
pub bg: u32,
pub attr: u16,
pub border: u8,
pub gap: u8,
pub align: u8,
pub flags: u8,
}
rt::shown_piece!(TuiStyle);
impl std::fmt::Display for TuiStyle {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TuiStyle {{ fg: {}, bg: {}, attr: {}, border: {}, gap: {}, align: {}, flags: {} }}", self.fg, self.bg, self.attr, self.border, self.gap, self.align, self.flags)
}
}

#[inline]
pub fn pack_border(b: Border) -> u8 {
match b {
Border::None => BORDER_NONE,
Border::Single => BORDER_SINGLE,
Border::Rounded => BORDER_ROUNDED,
Border::Double => BORDER_DOUBLE,
Border::Thick => BORDER_THICK,
Border::LeftThick => BORDER_LEFT_THICK,
Border::LeftThin => BORDER_LEFT_THIN,
Border::SplitThick => BORDER_SPLIT_THICK,
Border::TopThin => BORDER_TOP_THIN,
}
}

#[inline]
pub fn unpack_border(code: u8) -> Border {
match code {
1 => Border::Single,
2 => Border::Rounded,
3 => Border::Double,
4 => Border::Thick,
5 => Border::LeftThick,
6 => Border::LeftThin,
7 => Border::SplitThick,
8 => Border::TopThin,
_ => Border::None,
}
}

#[inline]
pub fn pack_align_enum(cross: Align, justify: Justify) -> u8 {
let c = match cross {
Align::Stretch => ALIGN_STRETCH,
Align::Start => ALIGN_START,
Align::Center => ALIGN_CENTER,
Align::End => ALIGN_END,
};
let j = match justify {
Justify::Start => JUSTIFY_START,
Justify::Center => JUSTIFY_CENTER,
Justify::End => JUSTIFY_END,
Justify::SpaceBetween => JUSTIFY_BETWEEN,
Justify::SpaceAround => JUSTIFY_AROUND,
};
c | j
}

#[inline]
pub fn pack_anchor(a: Anchor) -> u8 {
match a {
Anchor::Center => 0,
Anchor::TopCenter => 1,
Anchor::TopRight => 2,
Anchor::Right => 3,
Anchor::Absolute => 4,
}
}

/// Packs `(top, right, bottom, left)` cell insets directly into one `u32` (full `0..=255` range).
#[inline]
pub fn pack_insets(ins: Insets) -> u32 {
((ins.top as u32) << 24u32) | ((ins.right as u32) << 16u32) | ((ins.bottom as u32) << 8u32) | ins.left as u32
}

impl TuiStyle {
#[inline]
pub fn cross_align(self) -> u8 {
self.align & 0x0f
}
}

impl TuiStyle {
#[inline]
pub fn justify(self) -> u8 {
self.align & 0xf0
}
}

impl TuiStyle {
#[inline]
pub fn cut(self) -> heme_ui_tokens::Cut {
if (self.flags & SFLAG_CUT_LEFT) != 0 {
heme_ui_tokens::Cut::Left
} else if (self.flags & SFLAG_CUT_MIDDLE) != 0 {
heme_ui_tokens::Cut::Middle
} else {
heme_ui_tokens::Cut::Right
}
}
}

#[inline]
pub fn border_kind(code: u8) -> heme_terminal::Border {
unpack_border(code).to_term()
}

#[inline]
pub fn border_is_partial(code: u8) -> bool {
unpack_border(code).is_partial()
}

#[inline]
pub fn border_insets(code: u8) -> (u8, u8, u8, u8) {
let ins = unpack_border(code).insets();
(ins.top, ins.right, ins.bottom, ins.left)
}

#[inline]
pub fn raw_to_term_style(fg: u32, bg: u32, attr: u16) -> heme_terminal::Style {
heme_terminal::Style { fg: heme_terminal::unpack_color(fg), bg: heme_terminal::unpack_color(bg), attr: heme_terminal::Attr { bits: attr } }
}

/// SplitMix64 avalanche mixer shared by `tui.Id.child`, `tui.Id.index`, and `tui`'s scoped auto-`Id`s.
#[inline]
pub fn id_mix(tag: u64, h: u64) -> u64 {
let z0 = (h ^ tag.wrapping_mul(11400714819323198485)).wrapping_add(11400714819323198485);
let z1 = (z0 ^ (z0 >> 30u64)).wrapping_mul(13787848793156543929);
let z2 = (z1 ^ (z1 >> 27u64)).wrapping_mul(10723151780598845931);
z2 ^ (z2 >> 31u64)
}

/// Derives a non-zero child identity hash from `parent_bits` and `local`.
#[inline]
pub fn id_step(parent_bits: u64, local: u64) -> u64 {
let bits = id_mix(parent_bits, local);
if bits == 0 {
1
} else {
bits
}
}
