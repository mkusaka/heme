//! `pkg/tui/style.blood`.
use crate::*;

/// Visual emphasis level for buttons and compact action pills (`Secondary` by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Emphasis {
Secondary,
Primary,
}
rt::shown_piece!(Emphasis);
impl std::fmt::Display for Emphasis {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Emphasis::Secondary => f.write_str("Emphasis.Secondary"),
Emphasis::Primary => f.write_str("Emphasis.Primary"),
}
}
}
impl rt::Hash for Emphasis {
fn hash(&self) -> u64 {
match self {
Emphasis::Secondary => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Emphasis::Primary => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Orientation for 1-cell dividers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
Horizontal,
Vertical,
}
rt::shown_piece!(Axis);
impl std::fmt::Display for Axis {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Axis::Horizontal => f.write_str("Axis.Horizontal"),
Axis::Vertical => f.write_str("Axis.Vertical"),
}
}
}
impl rt::Hash for Axis {
fn hash(&self) -> u64 {
match self {
Axis::Horizontal => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Axis::Vertical => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Border glyph style drawn around or along edges of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Border {
None,
Single,
Rounded,
Double,
Thick,
LeftThick,
LeftThin,
SplitThick,
TopThin,
}
rt::shown_piece!(Border);
impl std::fmt::Display for Border {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Border::None => f.write_str("Border.None"),
Border::Single => f.write_str("Border.Single"),
Border::Rounded => f.write_str("Border.Rounded"),
Border::Double => f.write_str("Border.Double"),
Border::Thick => f.write_str("Border.Thick"),
Border::LeftThick => f.write_str("Border.LeftThick"),
Border::LeftThin => f.write_str("Border.LeftThin"),
Border::SplitThick => f.write_str("Border.SplitThick"),
Border::TopThin => f.write_str("Border.TopThin"),
}
}
}
impl rt::Hash for Border {
fn hash(&self) -> u64 {
match self {
Border::None => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Border::Single => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Border::Rounded => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Border::Double => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Border::Thick => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
Border::LeftThick => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
Border::LeftThin => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
Border::SplitThick => (0xcbf2_9ce4_8422_2325u64 ^ 7).wrapping_mul(0x0000_0100_0000_01b3),
Border::TopThin => (0xcbf2_9ce4_8422_2325u64 ^ 8).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

impl Border {
/// Converts `b` to `terminal.Border` (defaults to `Single` for `Border.None`).
#[inline]
pub fn to_term(self) -> heme_terminal::Border {
match self {
Border::Rounded => heme_terminal::Border::Rounded,
Border::Double => heme_terminal::Border::Double,
Border::Thick | Border::LeftThick | Border::SplitThick => heme_terminal::Border::Thick,
_ => heme_terminal::Border::Single,
}
}
}

impl Border {
/// Whether `b` draws only a subset of sides (`LeftThick`, `LeftThin`, `SplitThick`, `TopThin`).
#[inline]
pub fn is_partial(self) -> bool {
match self {
Border::LeftThick | Border::LeftThin | Border::SplitThick | Border::TopThin => true,
_ => false,
}
}
}

impl Border {
/// Returns the `(top, right, bottom, left)` cell thicknesses occupied by `b`.
#[inline]
pub fn insets(self) -> Insets {
match self {
Border::None => Insets::zero(),
Border::LeftThick | Border::LeftThin => Insets { left: 1, top: 0, right: 0, bottom: 0 },
Border::SplitThick => Insets { right: 1, left: 1, top: 0, bottom: 0 },
Border::TopThin => Insets { top: 1, right: 0, bottom: 0, left: 0 },
_ => Insets::all(1),
}
}
}

/// Cross-axis alignment of children inside a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
Stretch,
Start,
Center,
End,
}
rt::shown_piece!(Align);
impl std::fmt::Display for Align {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Align::Stretch => f.write_str("Align.Stretch"),
Align::Start => f.write_str("Align.Start"),
Align::Center => f.write_str("Align.Center"),
Align::End => f.write_str("Align.End"),
}
}
}
impl rt::Hash for Align {
fn hash(&self) -> u64 {
match self {
Align::Stretch => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Align::Start => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Align::Center => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Align::End => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Main-axis distribution of children when extra room remains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Justify {
Start,
Center,
End,
SpaceBetween,
SpaceAround,
}
rt::shown_piece!(Justify);
impl std::fmt::Display for Justify {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Justify::Start => f.write_str("Justify.Start"),
Justify::Center => f.write_str("Justify.Center"),
Justify::End => f.write_str("Justify.End"),
Justify::SpaceBetween => f.write_str("Justify.SpaceBetween"),
Justify::SpaceAround => f.write_str("Justify.SpaceAround"),
}
}
}
impl rt::Hash for Justify {
fn hash(&self) -> u64 {
match self {
Justify::Start => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Justify::Center => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Justify::End => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Justify::SpaceBetween => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Justify::SpaceAround => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Viewport anchor mode for an `Overlay` container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
Center,
TopCenter,
TopRight,
/// Right-aligned, vertically centered.
Right,
Absolute,
}
rt::shown_piece!(Anchor);
impl std::fmt::Display for Anchor {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Anchor::Center => f.write_str("Anchor.Center"),
Anchor::TopCenter => f.write_str("Anchor.TopCenter"),
Anchor::TopRight => f.write_str("Anchor.TopRight"),
Anchor::Right => f.write_str("Anchor.Right"),
Anchor::Absolute => f.write_str("Anchor.Absolute"),
}
}
}
impl rt::Hash for Anchor {
fn hash(&self) -> u64 {
match self {
Anchor::Center => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Anchor::TopCenter => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Anchor::TopRight => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Anchor::Right => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Anchor::Absolute => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Whole-cell sizing along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sizing {
Hug,
Fixed(u16),
Fill,
FillWeight(u8),
Percent(u8),
}
rt::shown_piece!(Sizing);
impl std::fmt::Display for Sizing {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Sizing::Hug => f.write_str("Sizing.Hug"),
Sizing::Fixed(v0) => write!(f, "Sizing.Fixed {{ cells: {} }}", v0),
Sizing::Fill => f.write_str("Sizing.Fill"),
Sizing::FillWeight(v0) => write!(f, "Sizing.FillWeight {{ weight: {} }}", v0),
Sizing::Percent(v0) => write!(f, "Sizing.Percent {{ percent: {} }}", v0),
}
}
}
impl rt::Hash for Sizing {
fn hash(&self) -> u64 {
match self {
Sizing::Hug => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Sizing::Fixed(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
Sizing::Fill => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Sizing::FillWeight(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
Sizing::Percent(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

impl Sizing {
#[inline]
pub fn hug() -> Sizing {
Sizing::Hug
}
}

impl Sizing {
#[inline]
pub fn fixed(cells: u16) -> Sizing {
Sizing::Fixed(cells)
}
}

impl Sizing {
#[inline]
pub fn fill() -> Sizing {
Sizing::Fill
}
}

impl Sizing {
#[inline]
pub fn fill_weight(weight: u8) -> Sizing {
Sizing::FillWeight(weight)
}
}

impl Sizing {
#[inline]
pub fn percent(percent: u8) -> Sizing {
Sizing::Percent(percent)
}
}

/// Per-side padding or border thickness in whole terminal cells (`size_of == 4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Insets {
pub top: u8,
pub right: u8,
pub bottom: u8,
pub left: u8,
}
rt::shown_piece!(Insets);
impl std::fmt::Display for Insets {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Insets {{ top: {}, right: {}, bottom: {}, left: {} }}", self.top, self.right, self.bottom, self.left)
}
}
impl rt::Hash for Insets {
fn hash(&self) -> u64 {
((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.top)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.right)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.bottom)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.left)).wrapping_mul(0x0000_0100_0000_01b3)
}
}
impl Default for Insets {
fn default() -> Self {
Insets { top: 0, right: 0, bottom: 0, left: 0 }
}
}

impl Insets {
#[inline]
pub fn zero() -> Insets {
Insets { top: 0, right: 0, bottom: 0, left: 0 }
}
}

impl Insets {
#[inline]
pub fn all(cells: u8) -> Insets {
Insets { top: cells, right: cells, bottom: cells, left: cells }
}
}

impl Insets {
#[inline]
pub fn xy(horizontal: u8, vertical: u8) -> Insets {
Insets { top: vertical, right: horizontal, bottom: vertical, left: horizontal }
}
}

impl Insets {
#[inline]
pub fn x(horizontal: u8) -> Insets {
Insets { right: horizontal, left: horizontal, top: 0, bottom: 0 }
}
}

impl Insets {
#[inline]
pub fn y(vertical: u8) -> Insets {
Insets { top: vertical, bottom: vertical, right: 0, left: 0 }
}
}

/// Inline text and ink style passed to `span`, `badge`, and `input_span` (`size_of == 16`, `Copy`).
///
/// The boolean flags (`bold`, `dim`, `italic`, `underline`, `reverse`, `strike`) are OR'd with
/// `attributes` (`ui.tokens.ATTR_*` bits) when emitted; `Eq` and `Hash` compare the resolved mask.
#[derive(Clone, Copy, Debug)]
pub struct Style {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub attributes: u16,
pub bold: bool,
pub dim: bool,
pub italic: bool,
pub underline: bool,
pub reverse: bool,
pub strike: bool,
}
rt::shown_piece!(Style);
impl std::fmt::Display for Style {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Style {{ foreground: {}, background: {}, attributes: {}, bold: {}, dim: {}, italic: {}, underline: {}, reverse: {}, strike: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), self.attributes, self.bold, self.dim, self.italic, self.underline, self.reverse, self.strike)
}
}
impl Default for Style {
fn default() -> Self {
Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }
}
}

impl Style {
#[inline]
pub fn plain() -> Style {
Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }
}
}

impl Style {
#[inline]
pub fn from_pen(pen: InkPen) -> Style {
Style { foreground: pen.foreground, attributes: pen.attributes, background: heme_ui_tokens::PackedColor::default(), bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }
}
}

impl Style {
#[inline]
pub fn resolved_attributes(self) -> u16 {
self.attributes | (if self.bold {
heme_ui_tokens::ATTR_BOLD
} else {
0
}) | (if self.dim {
heme_ui_tokens::ATTR_DIM
} else {
0
}) | (if self.italic {
heme_ui_tokens::ATTR_ITALIC
} else {
0
}) | (if self.underline {
heme_ui_tokens::ATTR_UNDERLINE
} else {
0
}) | (if self.reverse {
heme_ui_tokens::ATTR_REVERSE
} else {
0
}) | (if self.strike {
heme_ui_tokens::ATTR_STRIKE
} else {
0
})
}
}

impl Style {
#[inline]
pub fn to_text(self) -> TextOptions {
TextOptions { foreground: self.foreground, background: self.background, attributes: self.resolved_attributes(), width: Sizing::Hug, height: Sizing::Hug, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }
}
}

impl PartialEq for Style {
#[inline]
fn eq(&self, other: &Self) -> bool {
self.foreground == other.foreground && self.background == other.background && self.resolved_attributes() == other.resolved_attributes()
}
}
impl Eq for Style {}

impl rt::Hash for Style {
#[inline]
fn hash(&self) -> u64 {
let h = (rt::hash::FNV_BASIS ^ self.foreground.raw() as u64).wrapping_mul(rt::hash::FNV_PRIME);
let h = (h ^ self.background.raw() as u64).wrapping_mul(rt::hash::FNV_PRIME);
(h ^ self.resolved_attributes() as u64).wrapping_mul(rt::hash::FNV_PRIME)
}
}

/// Flat layout and surface options for `box`, `row`, `col`, `kit.panel`, and `kit.card`
/// (`size_of <= 40`, `Copy`).
///
/// Defaults to `width: .Hug, height: .Hug, align: .Stretch` so nested stacks hug their contents
/// while children stretch across the cross axis.
/// `hover_background` substitutes for `background` on `Box` containers whose node or descendant is
/// hovered, and is dropped by `to_scroll`/`to_overlay`. Unkeyed containers setting
/// `hover_background` or `focusable: true` receive a per-scope ordinal auto-`Id` (staying
/// transparent to descendant `Id` scopes); use `*_keyed` for conditional or reordered interactive
/// containers so focus and hover do not shift when an earlier sibling toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Box {
pub background: heme_ui_tokens::PackedColor,
pub hover_background: heme_ui_tokens::PackedColor,
pub border_color: heme_ui_tokens::PackedColor,
pub padding: Insets,
pub width: Sizing,
pub height: Sizing,
pub min_width: u16,
pub max_width: u16,
pub min_height: u16,
pub max_height: u16,
pub gap: u8,
pub align: Align,
pub justify: Justify,
pub border: Border,
pub clip: bool,
pub focusable: bool,
pub selected: bool,
}
rt::shown_piece!(Box);
impl std::fmt::Display for Box {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Box {{ background: {}, hover_background: {}, border_color: {}, padding: {}, width: {}, height: {}, min_width: {}, max_width: {}, min_height: {}, max_height: {}, gap: {}, align: {}, justify: {}, border: {}, clip: {}, focusable: {}, selected: {} }}", rt::Shown(&self.background), rt::Shown(&self.hover_background), rt::Shown(&self.border_color), self.padding, self.width, self.height, self.min_width, self.max_width, self.min_height, self.max_height, self.gap, self.align, self.justify, self.border, self.clip, self.focusable, self.selected)
}
}
impl Default for Box {
fn default() -> Self {
Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }
}
}

impl Box {
#[inline]
pub fn fill() -> Box {
Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }
}
}

impl Box {
#[inline]
pub fn hug() -> Box {
Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }
}
}

impl Box {
#[inline]
pub fn fixed(width: u16, height: u16) -> Box {
Box { width: Sizing::fixed(width), height: Sizing::fixed(height), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }
}
}

impl Box {
#[inline]
pub fn row(gap: u8) -> Box {
Box { gap, align: Align::Center, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }
}
}

impl Box {
#[inline]
pub fn to_scroll(self) -> Scroll {
Scroll { background: self.background, border_color: self.border_color, padding: self.padding, width: self.width, height: self.height, min_width: self.min_width, max_width: self.max_width, min_height: self.min_height, max_height: self.max_height, gap: self.gap, align: self.align, justify: self.justify, border: self.border, focusable: self.focusable, selected: self.selected, offset_x: 0, offset_y: 0, scrollbar: true }
}
}

impl Box {
#[inline]
pub fn to_overlay(self) -> Overlay {
Overlay { background: self.background, border_color: self.border_color, padding: self.padding, width: self.width, height: self.height, min_width: self.min_width, max_width: self.max_width, min_height: self.min_height, max_height: self.max_height, gap: self.gap, align: self.align, justify: self.justify, border: self.border, focusable: self.focusable, selected: self.selected, offset_x: 0, offset_y: 0, anchor: Anchor::Center, backdrop_alpha: 0, backdrop: true, trap_focus: true }
}
}

/// Flat layout, surface, and scroll viewport options for `View.scroll` / `View.open_scroll`
/// (`size_of <= 48`, `Copy`). Scroll containers always clip their children.
/// Layout and focus defaults match `Box` (`width: .Hug, height: .Hug, focusable: false`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scroll {
pub background: heme_ui_tokens::PackedColor,
pub border_color: heme_ui_tokens::PackedColor,
pub padding: Insets,
pub offset_x: u32,
pub offset_y: u32,
pub width: Sizing,
pub height: Sizing,
pub min_width: u16,
pub max_width: u16,
pub min_height: u16,
pub max_height: u16,
pub gap: u8,
pub align: Align,
pub justify: Justify,
pub border: Border,
pub focusable: bool,
pub selected: bool,
pub scrollbar: bool,
}
rt::shown_piece!(Scroll);
impl std::fmt::Display for Scroll {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Scroll {{ background: {}, border_color: {}, padding: {}, offset_x: {}, offset_y: {}, width: {}, height: {}, min_width: {}, max_width: {}, min_height: {}, max_height: {}, gap: {}, align: {}, justify: {}, border: {}, focusable: {}, selected: {}, scrollbar: {} }}", rt::Shown(&self.background), rt::Shown(&self.border_color), self.padding, self.offset_x, self.offset_y, self.width, self.height, self.min_width, self.max_width, self.min_height, self.max_height, self.gap, self.align, self.justify, self.border, self.focusable, self.selected, self.scrollbar)
}
}
impl Default for Scroll {
fn default() -> Self {
Scroll { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, scrollbar: true }
}
}

impl Scroll {
#[inline]
pub fn to_box(self) -> Box {
Box { background: self.background, border_color: self.border_color, padding: self.padding, width: self.width, height: self.height, min_width: self.min_width, max_width: self.max_width, min_height: self.min_height, max_height: self.max_height, gap: self.gap, align: self.align, justify: self.justify, border: self.border, clip: true, focusable: self.focusable, selected: self.selected, hover_background: heme_ui_tokens::PackedColor::default() }
}
}

/// Flat layout, surface, anchoring, backdrop, and focus-trap options for `View.overlay`,
/// `View.open_overlay`, and `kit.modal` (`size_of <= 48`, `Copy`).
/// Overlay containers always clip their children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlay {
pub background: heme_ui_tokens::PackedColor,
pub border_color: heme_ui_tokens::PackedColor,
pub padding: Insets,
pub width: Sizing,
pub height: Sizing,
pub min_width: u16,
pub max_width: u16,
pub min_height: u16,
pub max_height: u16,
pub offset_x: i16,
pub offset_y: i16,
pub gap: u8,
pub align: Align,
pub justify: Justify,
pub border: Border,
pub anchor: Anchor,
pub backdrop_alpha: u8,
pub focusable: bool,
pub selected: bool,
pub backdrop: bool,
pub trap_focus: bool,
}
rt::shown_piece!(Overlay);
impl std::fmt::Display for Overlay {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Overlay {{ background: {}, border_color: {}, padding: {}, width: {}, height: {}, min_width: {}, max_width: {}, min_height: {}, max_height: {}, offset_x: {}, offset_y: {}, gap: {}, align: {}, justify: {}, border: {}, anchor: {}, backdrop_alpha: {}, focusable: {}, selected: {}, backdrop: {}, trap_focus: {} }}", rt::Shown(&self.background), rt::Shown(&self.border_color), self.padding, self.width, self.height, self.min_width, self.max_width, self.min_height, self.max_height, self.offset_x, self.offset_y, self.gap, self.align, self.justify, self.border, self.anchor, self.backdrop_alpha, self.focusable, self.selected, self.backdrop, self.trap_focus)
}
}
impl Default for Overlay {
fn default() -> Self {
Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }
}
}

impl Overlay {
#[inline]
pub fn to_box(self) -> Box {
Box { background: self.background, border_color: self.border_color, padding: self.padding, width: self.width, height: self.height, min_width: self.min_width, max_width: self.max_width, min_height: self.min_height, max_height: self.max_height, gap: self.gap, align: self.align, justify: self.justify, border: self.border, clip: true, focusable: self.focusable, selected: self.selected, hover_background: heme_ui_tokens::PackedColor::default() }
}
}

/// Flat sizing, wrapping, truncation, alignment, and ink options for `View.text`,
/// `View.text_untrusted`, `View.text_with_suffix`, `View.rich`, and `View.open_rich`
/// (`size_of <= 32`, `Copy`).
#[derive(Clone, Copy, Debug)]
pub struct TextOptions {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub width: Sizing,
pub height: Sizing,
pub attributes: u16,
pub cut: heme_ui_tokens::Cut,
pub align: heme_ui_tokens::TextAlign,
pub bold: bool,
pub dim: bool,
pub italic: bool,
pub underline: bool,
pub reverse: bool,
pub strike: bool,
pub wrap: bool,
}
rt::shown_piece!(TextOptions);
impl std::fmt::Display for TextOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TextOptions {{ foreground: {}, background: {}, width: {}, height: {}, attributes: {}, cut: {}, align: {}, bold: {}, dim: {}, italic: {}, underline: {}, reverse: {}, strike: {}, wrap: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), self.width, self.height, self.attributes, rt::Shown(&self.cut), rt::Shown(&self.align), self.bold, self.dim, self.italic, self.underline, self.reverse, self.strike, self.wrap)
}
}
impl Default for TextOptions {
fn default() -> Self {
TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }
}
}

impl TextOptions {
#[inline]
pub fn resolved_attributes(self) -> u16 {
(Style { attributes: self.attributes, bold: self.bold, dim: self.dim, italic: self.italic, underline: self.underline, reverse: self.reverse, strike: self.strike, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default() }).resolved_attributes()
}
}

impl TextOptions {
#[inline]
pub fn to_style(self) -> Style {
Style { foreground: self.foreground, background: self.background, attributes: self.resolved_attributes(), bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }
}
}

impl PartialEq for TextOptions {
#[inline]
fn eq(&self, other: &Self) -> bool {
self.foreground == other.foreground && self.background == other.background && self.width == other.width && self.height == other.height && self.resolved_attributes() == other.resolved_attributes() && self.cut == other.cut && self.align == other.align && self.wrap == other.wrap
}
}
impl Eq for TextOptions {}

/// Flat options for `View.divider` (`size_of <= 16`, `Copy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DividerOptions {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub attributes: u16,
pub border: Border,
pub axis: Axis,
}
rt::shown_piece!(DividerOptions);
impl std::fmt::Display for DividerOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DividerOptions {{ foreground: {}, background: {}, attributes: {}, border: {}, axis: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), self.attributes, self.border, self.axis)
}
}
impl Default for DividerOptions {
fn default() -> Self {
DividerOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single, axis: Axis::Horizontal }
}
}

/// Flat options for `View.button` (`size_of <= 36`, `Copy`).
#[derive(Clone, Copy, Debug)]
pub struct ButtonOptions {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub border_color: heme_ui_tokens::PackedColor,
pub padding: Insets,
pub width: Sizing,
pub attributes: u16,
pub border: Border,
pub bold: bool,
pub dim: bool,
pub italic: bool,
pub underline: bool,
pub reverse: bool,
pub strike: bool,
pub emphasis: Emphasis,
pub disabled: bool,
}
rt::shown_piece!(ButtonOptions);
impl std::fmt::Display for ButtonOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ButtonOptions {{ foreground: {}, background: {}, border_color: {}, padding: {}, width: {}, attributes: {}, border: {}, bold: {}, dim: {}, italic: {}, underline: {}, reverse: {}, strike: {}, emphasis: {}, disabled: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), rt::Shown(&self.border_color), self.padding, self.width, self.attributes, self.border, self.bold, self.dim, self.italic, self.underline, self.reverse, self.strike, self.emphasis, self.disabled)
}
}
impl Default for ButtonOptions {
fn default() -> Self {
ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }
}
}

impl ButtonOptions {
#[inline]
pub fn resolved_attributes(self) -> u16 {
(Style { attributes: self.attributes, bold: self.bold, dim: self.dim, italic: self.italic, underline: self.underline, reverse: self.reverse, strike: self.strike, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default() }).resolved_attributes()
}
}

impl PartialEq for ButtonOptions {
#[inline]
fn eq(&self, other: &Self) -> bool {
self.foreground == other.foreground && self.background == other.background && self.border_color == other.border_color && self.padding == other.padding && self.width == other.width && self.resolved_attributes() == other.resolved_attributes() && self.border == other.border && self.emphasis == other.emphasis && self.disabled == other.disabled
}
}
impl Eq for ButtonOptions {}

/// Flat options for `View.progress` (`permille` in `0..=1000` for integer smoothness;
/// `size_of <= 24`, `Copy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressOptions {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub track_color: heme_ui_tokens::PackedColor,
pub width: Sizing,
pub attributes: u16,
pub permille: u16,
}
rt::shown_piece!(ProgressOptions);
impl std::fmt::Display for ProgressOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ProgressOptions {{ foreground: {}, background: {}, track_color: {}, width: {}, attributes: {}, permille: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), rt::Shown(&self.track_color), self.width, self.attributes, self.permille)
}
}
impl Default for ProgressOptions {
fn default() -> Self {
ProgressOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), track_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, attributes: 0, permille: 0 }
}
}

/// Flat options for `View.canvas` (caller draws directly into `terminal.Grid` after layout;
/// `size_of <= 24`, `Copy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanvasOptions {
pub background: heme_ui_tokens::PackedColor,
pub tag: u32,
pub width: Sizing,
pub height: Sizing,
pub focusable: bool,
}
rt::shown_piece!(CanvasOptions);
impl std::fmt::Display for CanvasOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CanvasOptions {{ background: {}, tag: {}, width: {}, height: {}, focusable: {} }}", rt::Shown(&self.background), self.tag, self.width, self.height, self.focusable)
}
}
impl Default for CanvasOptions {
fn default() -> Self {
CanvasOptions { background: heme_ui_tokens::PackedColor::default(), tag: 0, width: Sizing::Fill, height: Sizing::Fill, focusable: false }
}
}

/// Flat options for `View.input_box` (rendered text box with optional hardware cursor position;
/// `size_of <= 64`, `Copy`).
#[derive(Clone, Copy, Debug)]
pub struct InputOptions {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub border_color: heme_ui_tokens::PackedColor,
pub placeholder_color: heme_ui_tokens::PackedColor,
pub padding: Insets,
pub cursor_col: u32,
pub cursor_row: u32,
pub scroll_x: u32,
pub scroll_y: u32,
pub width: Sizing,
pub height: Sizing,
pub attributes: u16,
pub border: Border,
pub bold: bool,
pub dim: bool,
pub italic: bool,
pub underline: bool,
pub reverse: bool,
pub strike: bool,
pub multiline: bool,
pub is_placeholder: bool,
pub disabled: bool,
}
rt::shown_piece!(InputOptions);
impl std::fmt::Display for InputOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "InputOptions {{ foreground: {}, background: {}, border_color: {}, placeholder_color: {}, padding: {}, cursor_col: {}, cursor_row: {}, scroll_x: {}, scroll_y: {}, width: {}, height: {}, attributes: {}, border: {}, bold: {}, dim: {}, italic: {}, underline: {}, reverse: {}, strike: {}, multiline: {}, is_placeholder: {}, disabled: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), rt::Shown(&self.border_color), rt::Shown(&self.placeholder_color), self.padding, self.cursor_col, self.cursor_row, self.scroll_x, self.scroll_y, self.width, self.height, self.attributes, self.border, self.bold, self.dim, self.italic, self.underline, self.reverse, self.strike, self.multiline, self.is_placeholder, self.disabled)
}
}
impl Default for InputOptions {
fn default() -> Self {
InputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }
}
}

impl InputOptions {
#[inline]
pub fn resolved_attributes(self) -> u16 {
(Style { attributes: self.attributes, bold: self.bold, dim: self.dim, italic: self.italic, underline: self.underline, reverse: self.reverse, strike: self.strike, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default() }).resolved_attributes()
}
}

impl PartialEq for InputOptions {
#[inline]
fn eq(&self, other: &Self) -> bool {
self.foreground == other.foreground && self.background == other.background && self.border_color == other.border_color && self.placeholder_color == other.placeholder_color && self.padding == other.padding && self.cursor_col == other.cursor_col && self.cursor_row == other.cursor_row && self.scroll_x == other.scroll_x && self.scroll_y == other.scroll_y && self.width == other.width && self.height == other.height && self.resolved_attributes() == other.resolved_attributes() && self.border == other.border && self.multiline == other.multiline && self.is_placeholder == other.is_placeholder && self.disabled == other.disabled
}
}
impl Eq for InputOptions {}
