//! `pkg/ui_tokens/rich_text.blood`.
use crate::*;

/// Style flag bits stored in `TextStyle.flags`.
pub const TEXT_FLAG_NONE: u8 = 0;

pub const TEXT_FLAG_ITALIC: u8 = 1;

pub const TEXT_FLAG_UNDERLINE: u8 = 2;

pub const TEXT_FLAG_STRIKETHROUGH: u8 = 4;

pub const TEXT_FLAG_TABULAR_NUMS: u8 = 8;

/// Canonical ellipsis string measured via `RichMeasurer.measure_text` when truncating (U+2026).
pub const RICH_ELLIPSIS: &str = "…";

/// How a line is truncated when it overflows `max_width` (under `TextWrap.NoWrap`) or when
/// `max_lines > 0` drops subsequent lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextOverflow {
Clip,
EllipsisEnd,
EllipsisStart,
EllipsisMiddle,
/// Clips like `Clip` without appending an ellipsis and sets `RichLine.fade_width` (in raw
/// `Pt64` units, `1/64` pt, clamped to `max_width`) when a line overflows horizontally.
FadeEnd(u32),
}
rt::shown_piece!(TextOverflow);
impl std::fmt::Display for TextOverflow {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TextOverflow::Clip => f.write_str("TextOverflow.Clip"),
TextOverflow::EllipsisEnd => f.write_str("TextOverflow.EllipsisEnd"),
TextOverflow::EllipsisStart => f.write_str("TextOverflow.EllipsisStart"),
TextOverflow::EllipsisMiddle => f.write_str("TextOverflow.EllipsisMiddle"),
TextOverflow::FadeEnd(v0) => write!(f, "TextOverflow.FadeEnd {{ width: {} }}", v0),
}
}
}
impl rt::Hash for TextOverflow {
fn hash(&self) -> u64 {
match self {
TextOverflow::Clip => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
TextOverflow::EllipsisEnd => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
TextOverflow::EllipsisStart => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
TextOverflow::EllipsisMiddle => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
TextOverflow::FadeEnd(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Paragraph base direction for `layout_rich`.
/// `Ltr` (default) skips bidi scanning entirely; `Auto` picks the first strong directional scalar
/// in the document (defaulting to `Ltr`); `Rtl` resolves paragraph level 1 and reorders each line
/// into visual left-to-right order (UAX #9 W7/N1/N2/I2 + L2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextDirection {
Auto,
Ltr,
Rtl,
}
rt::shown_piece!(TextDirection);
impl std::fmt::Display for TextDirection {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TextDirection::Auto => f.write_str("TextDirection.Auto"),
TextDirection::Ltr => f.write_str("TextDirection.Ltr"),
TextDirection::Rtl => f.write_str("TextDirection.Rtl"),
}
}
}
impl rt::Hash for TextDirection {
fn hash(&self) -> u64 {
match self {
TextDirection::Auto => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
TextDirection::Ltr => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
TextDirection::Rtl => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Line-breaking policy for `layout_rich`.
/// Explicit `\n` (and `\r\n`) always forces a break regardless of policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextWrap {
Words,
NoWrap,
Anywhere,
}
rt::shown_piece!(TextWrap);
impl std::fmt::Display for TextWrap {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TextWrap::Words => f.write_str("TextWrap.Words"),
TextWrap::NoWrap => f.write_str("TextWrap.NoWrap"),
TextWrap::Anywhere => f.write_str("TextWrap.Anywhere"),
}
}
}
impl rt::Hash for TextWrap {
fn hash(&self) -> u64 {
match self {
TextWrap::Words => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
TextWrap::NoWrap => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
TextWrap::Anywhere => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Horizontal alignment of each laid-out line within `max_width`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextAlign {
Start,
Center,
End,
}
rt::shown_piece!(TextAlign);
impl std::fmt::Display for TextAlign {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TextAlign::Start => f.write_str("TextAlign.Start"),
TextAlign::Center => f.write_str("TextAlign.Center"),
TextAlign::End => f.write_str("TextAlign.End"),
}
}
}
impl rt::Hash for TextAlign {
fn hash(&self) -> u64 {
match self {
TextAlign::Start => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
TextAlign::Center => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
TextAlign::End => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Vertical alignment of an `InlineAtom` within its line box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AtomAlign {
Baseline,
Center,
Top,
Bottom,
}
rt::shown_piece!(AtomAlign);
impl std::fmt::Display for AtomAlign {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
AtomAlign::Baseline => f.write_str("AtomAlign.Baseline"),
AtomAlign::Center => f.write_str("AtomAlign.Center"),
AtomAlign::Top => f.write_str("AtomAlign.Top"),
AtomAlign::Bottom => f.write_str("AtomAlign.Bottom"),
}
}
}
impl rt::Hash for AtomAlign {
fn hash(&self) -> u64 {
match self {
AtomAlign::Baseline => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
AtomAlign::Center => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
AtomAlign::Top => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
AtomAlign::Bottom => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Style descriptor for a `RichDoc` span or paragraph (`Copy`, 40 B).
///
/// `doc.styles[0]` governs paragraph-level `max_lines`, `overflow`, `wrap`, and `align`;
/// per-span `color`, `font`, `size`, `line_height`, `letter_spacing`, `weight`, and `flags`
/// apply to each individual run. `line_height == 0` uses auto metrics (`ascent + descent + leading`);
/// `max_lines == 0` allows unlimited lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextStyle {
pub size: Pt64,
pub line_height: Pt64,
pub letter_spacing: Pt64,
pub color: TokColor,
pub font: FontSlot,
pub max_lines: u16,
pub weight: u16,
pub overflow: TextOverflow,
pub wrap: TextWrap,
pub align: TextAlign,
pub direction: TextDirection,
pub flags: u8,
}
rt::shown_piece!(TextStyle);
impl std::fmt::Display for TextStyle {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TextStyle {{ size: {}, line_height: {}, letter_spacing: {}, color: {}, font: {}, max_lines: {}, weight: {}, overflow: {}, wrap: {}, align: {}, direction: {}, flags: {} }}", self.size, self.line_height, self.letter_spacing, self.color, self.font, self.max_lines, self.weight, self.overflow, self.wrap, self.align, self.direction, self.flags)
}
}
impl rt::Hash for TextStyle {
fn hash(&self) -> u64 {
((((((((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.size)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.line_height)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.letter_spacing)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.color)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.font)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.max_lines)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.weight)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.overflow)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.wrap)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.align)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.direction)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.flags)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Vertical font metrics in raw `Pt64` units (1/64 logical point; `Copy`, 40 B).
/// Distinct from `ui.FontMetrics` (which stores `f32` points without `x_height`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RichFontMetrics {
pub ascent: i64,
pub descent: i64,
pub leading: i64,
pub cap_height: i64,
pub x_height: i64,
}
rt::shown_piece!(RichFontMetrics);
impl std::fmt::Display for RichFontMetrics {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "RichFontMetrics {{ ascent: {}, descent: {}, leading: {}, cap_height: {}, x_height: {} }}", self.ascent, self.descent, self.leading, self.cap_height, self.x_height)
}
}
impl rt::Hash for RichFontMetrics {
fn hash(&self) -> u64 {
(((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ascent)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.descent)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.leading)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.cap_height)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.x_height)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// UTF-8 byte range into `RichDoc.text` referencing a style slot (`Copy`, 16 B).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextSpan {
pub start: u32,
pub len: u32,
pub tag: u32,
pub style_ix: u16,
}
rt::shown_piece!(TextSpan);
impl std::fmt::Display for TextSpan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TextSpan {{ start: {}, len: {}, tag: {}, style_ix: {} }}", self.start, self.len, self.tag, self.style_ix)
}
}
impl rt::Hash for TextSpan {
fn hash(&self) -> u64 {
((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.start)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.len)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.tag)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.style_ix)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Indivisible inline object (icon, badge, avatar, chip) in raw `Pt64` units (`Copy`, 32 B).
/// `baseline` is the distance from the atom's top edge to its baseline when `align == .Baseline`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InlineAtom {
pub width: i64,
pub height: i64,
pub baseline: i64,
pub id: u32,
pub style_ix: u16,
pub align: AtomAlign,
}
rt::shown_piece!(InlineAtom);
impl std::fmt::Display for InlineAtom {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "InlineAtom {{ width: {}, height: {}, baseline: {}, id: {}, style_ix: {}, align: {} }}", self.width, self.height, self.baseline, self.id, self.style_ix, self.align)
}
}
impl rt::Hash for InlineAtom {
fn hash(&self) -> u64 {
((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.width)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.height)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.baseline)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.id)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.style_ix)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.align)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// One inline element inside a `RichDoc` (`Copy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RichItem {
Text(TextSpan),
Atom(InlineAtom),
}
rt::shown_piece!(RichItem);
impl std::fmt::Display for RichItem {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RichItem::Text(v0) => write!(f, "RichItem.Text {{ span: {} }}", v0),
RichItem::Atom(v0) => write!(f, "RichItem.Atom {{ atom: {} }}", v0),
}
}
}
impl rt::Hash for RichItem {
fn hash(&self) -> u64 {
match self {
RichItem::Text(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
RichItem::Atom(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Errors returned by `RichDoc` builders and `layout_rich` validation (`Copy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RichError {
SpanOutOfBounds { item_ix: u32, start: u32, len: u32 },
SpanNotCharBoundary { item_ix: u32, offset: u32 },
InvalidStyle { item_ix: u32, style_ix: u16 },
TextTooLong,
TooManyStyles,
TooManyItems,
}
rt::shown_piece!(RichError);
impl std::fmt::Display for RichError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RichError::SpanOutOfBounds { item_ix: v0, start: v1, len: v2 } => write!(f, "RichError.SpanOutOfBounds {{ item_ix: {}, start: {}, len: {} }}", v0, v1, v2),
RichError::SpanNotCharBoundary { item_ix: v0, offset: v1 } => write!(f, "RichError.SpanNotCharBoundary {{ item_ix: {}, offset: {} }}", v0, v1),
RichError::InvalidStyle { item_ix: v0, style_ix: v1 } => write!(f, "RichError.InvalidStyle {{ item_ix: {}, style_ix: {} }}", v0, v1),
RichError::TextTooLong => f.write_str("RichError.TextTooLong"),
RichError::TooManyStyles => f.write_str("RichError.TooManyStyles"),
RichError::TooManyItems => f.write_str("RichError.TooManyItems"),
}
}
}
impl rt::Hash for RichError {
fn hash(&self) -> u64 {
match self {
RichError::SpanOutOfBounds { item_ix: v0, start: v1, len: v2 } => ((((0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v2)).wrapping_mul(0x0000_0100_0000_01b3),
RichError::SpanNotCharBoundary { item_ix: v0, offset: v1 } => (((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3),
RichError::InvalidStyle { item_ix: v0, style_ix: v1 } => (((0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3),
RichError::TextTooLong => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
RichError::TooManyStyles => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
RichError::TooManyItems => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Owned rich-text input document: concatenated UTF-8 text backing buffer, style table,
/// and ordered sequence of text spans and inline atoms.
#[derive(Clone, Debug)]
pub struct RichDoc {
pub text: Str,
pub styles: Vec<TextStyle>,
pub items: Vec<RichItem>,
}

/// One positioned output fragment in raw `Pt64` units (`Copy`, 48 B).
/// `y` is the top edge of the run's box (for text runs, `y == line.baseline_y - eff_ascent`;
/// for `AtomAlign.Baseline` atoms, `y == line.baseline_y - clamped_baseline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PositionedRun {
pub x: i64,
pub y: i64,
pub width: i64,
pub line: u32,
pub item_ix: u32,
pub byte_start: u32,
pub byte_len: u32,
pub atom_id: u32,
pub style_ix: u16,
pub is_atom: bool,
pub is_ellipsis: bool,
}
rt::shown_piece!(PositionedRun);
impl std::fmt::Display for PositionedRun {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "PositionedRun {{ x: {}, y: {}, width: {}, line: {}, item_ix: {}, byte_start: {}, byte_len: {}, atom_id: {}, style_ix: {}, is_atom: {}, is_ellipsis: {} }}", self.x, self.y, self.width, self.line, self.item_ix, self.byte_start, self.byte_len, self.atom_id, self.style_ix, self.is_atom, self.is_ellipsis)
}
}
impl rt::Hash for PositionedRun {
fn hash(&self) -> u64 {
(((((((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.x)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.y)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.width)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.line)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.item_ix)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.byte_start)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.byte_len)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.atom_id)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.style_ix)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.is_atom)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.is_ellipsis)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Metrics and run slice for one laid-out line in raw `Pt64` units (`Copy`, 64 B: six `i64`
/// metrics plus `run_start`/`run_len`/`fade_width` `u32` and `truncated`/`rtl` `bool`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RichLine {
pub y: i64,
pub baseline_y: i64,
pub ascent: i64,
pub descent: i64,
pub height: i64,
pub width: i64,
pub run_start: u32,
pub run_len: u32,
pub fade_width: u32,
pub truncated: bool,
pub rtl: bool,
}
rt::shown_piece!(RichLine);
impl std::fmt::Display for RichLine {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "RichLine {{ y: {}, baseline_y: {}, ascent: {}, descent: {}, height: {}, width: {}, run_start: {}, run_len: {}, fade_width: {}, truncated: {}, rtl: {} }}", self.y, self.baseline_y, self.ascent, self.descent, self.height, self.width, self.run_start, self.run_len, self.fade_width, self.truncated, self.rtl)
}
}
impl rt::Hash for RichLine {
fn hash(&self) -> u64 {
(((((((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.y)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.baseline_y)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.ascent)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.descent)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.height)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.width)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.run_start)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.run_len)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.fade_width)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.truncated)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.rtl)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Reusable layout output and internal scratch buffers.
/// Call `clear` between frames (or pass directly to `layout_rich`, which clears it first)
/// to retain heap capacity for zero-allocation warm relayouts.
#[derive(Clone, Debug)]
pub struct RichLayout {
pub lines: Vec<RichLine>,
pub runs: Vec<PositionedRun>,
pub total_width: i64,
pub total_height: i64,
pub truncated: bool,
pub(crate) scratch_ws: Vec<PositionedRun>,
pub(crate) scratch_word: Vec<PositionedRun>,
pub(crate) scratch_trunc: Vec<PositionedRun>,
pub(crate) scratch_bidi: Vec<PositionedRun>,
pub(crate) scratch_levels: Vec<u8>,
pub(crate) scratch_hard_break: Vec<bool>,
}

/// Whether a finished line ended on a soft wrap or an explicit hard break (including end-of-document).
#[derive(Clone, Copy, Debug)]
pub(crate) enum BreakKind {
Soft,
Hard,
}

/// Pure text-measurement interface consumed by `layout_rich`.
/// Implementations return raw `Pt64` (1/64 pt) values; negative widths are clamped to `0`.
pub trait RichMeasurer {
fn measure_text(&self, text: &str, style: TextStyle) -> i64;
fn metrics(&self, style: TextStyle) -> RichFontMetrics;
}

/// Deterministic fixed-width measurer for headless tests (`Copy`, 48 B).
/// Each Unicode scalar advances by `char_width`, with `style.letter_spacing.raw` applied
/// between adjacent scalars (clamped at `0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FixedMeasurer {
pub char_width: i64,
pub font_metrics: RichFontMetrics,
}
rt::shown_piece!(FixedMeasurer);
impl std::fmt::Display for FixedMeasurer {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FixedMeasurer {{ char_width: {}, font_metrics: {} }}", self.char_width, self.font_metrics)
}
}
impl rt::Hash for FixedMeasurer {
fn hash(&self) -> u64 {
((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.char_width)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.font_metrics)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

impl FixedMeasurer {
/// Constructs a `FixedMeasurer` from a per-scalar advance and font metrics in raw `Pt64`.
#[inline]
pub fn new(char_width: i64, font_metrics: RichFontMetrics) -> FixedMeasurer {
FixedMeasurer { char_width, font_metrics }
}
}

impl RichMeasurer for FixedMeasurer {
fn measure_text(&self, text: &str, style: TextStyle) -> i64 {
let count_u64: u64 = rt::text::char_count(text);
if count_u64 == 0 {
return 0;
}
let cw: i64 = clamp_nonneg(self.char_width);
let n: i64 = if count_u64 > i64::MAX as u64 {
i64::MAX
} else {
count_u64 as i64
};
let base: i64 = n.saturating_mul(cw);
let gaps: i64 = n - 1;
let track: i64 = gaps.saturating_mul(style.letter_spacing.raw);
clamp_nonneg(base.saturating_add(track))
}
fn metrics(&self, _style: TextStyle) -> RichFontMetrics {
self.font_metrics
}
}

impl TextStyle {
// --- TextStyle & RichFontMetrics helpers ---
/// Returns the default body `TextStyle` (14 pt `FontSlot.Ui`, auto line height, weight 400,
/// `TextWrap.Words`, `TextOverflow.Clip`, `TextAlign.Start`).
#[inline]
pub fn default() -> TextStyle {
TextStyle { size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE }
}
}

impl TextStyle {
/// Whether all bits of `flag` are set in `s.flags`.
#[inline]
pub fn has_flag(self, flag: u8) -> bool {
(self.flags & flag) == flag
}
}

impl TextStyle {
/// Whether `TEXT_FLAG_ITALIC` is set.
#[inline]
pub fn is_italic(self) -> bool {
(self.flags & TEXT_FLAG_ITALIC) != 0
}
}

impl TextStyle {
/// Whether `TEXT_FLAG_UNDERLINE` is set.
#[inline]
pub fn is_underline(self) -> bool {
(self.flags & TEXT_FLAG_UNDERLINE) != 0
}
}

impl TextStyle {
/// Whether `TEXT_FLAG_STRIKETHROUGH` is set.
#[inline]
pub fn is_strikethrough(self) -> bool {
(self.flags & TEXT_FLAG_STRIKETHROUGH) != 0
}
}

impl TextStyle {
/// Whether `TEXT_FLAG_TABULAR_NUMS` is set.
#[inline]
pub fn is_tabular_nums(self) -> bool {
(self.flags & TEXT_FLAG_TABULAR_NUMS) != 0
}
}

impl TextStyle {
/// Returns `s` with the bits in `flag` enabled.
#[inline]
pub fn with_flag(self, flag: u8) -> TextStyle {
TextStyle { flags: self.flags | flag, ..self }
}
}

impl RichFontMetrics {
/// Natural auto line height (`ascent + descent + leading`, non-negative, saturating).
#[inline]
pub fn line_height(self) -> i64 {
let asc = clamp_nonneg(self.ascent);
let desc = clamp_nonneg(self.descent);
let lead = clamp_nonneg(self.leading);
asc.saturating_add(desc).saturating_add(lead)
}
}

impl RichFontMetrics {
/// Baseline offset from line top (`leading / 2 + ascent`, non-negative, saturating).
#[inline]
pub fn baseline(self) -> i64 {
let asc = clamp_nonneg(self.ascent);
let lead = clamp_nonneg(self.leading);
(lead / 2).saturating_add(asc)
}
}

impl RichDoc {
// --- RichDoc & RichLayout builders ---
/// Creates an empty `RichDoc`.
pub fn new() -> RichDoc {
RichDoc { text: Str::new(), styles: Vec::new(), items: Vec::new() }
}
}

impl RichDoc {
/// Clears text, styles, and items while retaining heap capacity for reuse.
pub fn clear(&mut self) {
self.text.clear();
self.styles.clear();
self.items.clear();
}
}

impl RichDoc {
/// Appends `style` and returns its `u16` slot index, or `RichError.TooManyStyles` when full.
pub fn push_style(&mut self, style: TextStyle) -> Result<u16, RichError> {
let n: u64 = self.styles.len() as u64;
if n > u16::MAX as u64 {
return Err(RichError::TooManyStyles);
}
self.styles.push(style);
Ok(n as u16)
}
}

impl RichDoc {
/// Appends a UTF-8 text span referencing `style_ix` with `tag == 0` and returns its item index.
pub fn push_text(&mut self, text: &str, style_ix: u16) -> Result<u32, RichError> {
self.push_text_tagged(text, style_ix, 0)
}
}

impl RichDoc {
/// Appends a UTF-8 text span referencing `style_ix` and `tag`, returning its item index.
pub fn push_text_tagged(&mut self, text: &str, style_ix: u16, tag: u32) -> Result<u32, RichError> {
let item_n: u64 = self.items.len() as u64;
if item_n > u32::MAX as u64 {
return Err(RichError::TooManyItems);
}
if style_ix as u64 >= self.styles.len() as u64 {
return Err(RichError::InvalidStyle { item_ix: item_n as u32, style_ix });
}
let cur_len: u64 = self.text.len() as u64;
let add_len: u64 = text.len() as u64;
let max_u32: u64 = u32::MAX as u64;
if add_len > max_u32 || cur_len > max_u32 - add_len {
return Err(RichError::TextTooLong);
}
self.text.push_str(text);
self.items.push(RichItem::Text(TextSpan { start: cur_len as u32, len: add_len as u32, tag, style_ix }));
Ok(item_n as u32)
}
}

impl RichDoc {
/// Appends an `InlineAtom` and returns its item index, validating `atom.style_ix`.
pub fn push_atom(&mut self, atom: InlineAtom) -> Result<u32, RichError> {
let item_n: u64 = self.items.len() as u64;
if item_n > u32::MAX as u64 {
return Err(RichError::TooManyItems);
}
if atom.style_ix as u64 >= self.styles.len() as u64 {
return Err(RichError::InvalidStyle { item_ix: item_n as u32, style_ix: atom.style_ix });
}
self.items.push(RichItem::Atom(atom));
Ok(item_n as u32)
}
}

impl RichLayout {
/// Creates an empty `RichLayout`.
pub fn new() -> RichLayout {
RichLayout { lines: Vec::new(), runs: Vec::new(), total_width: 0, total_height: 0, truncated: false, scratch_ws: Vec::new(), scratch_word: Vec::new(), scratch_trunc: Vec::new(), scratch_bidi: Vec::new(), scratch_levels: Vec::new(), scratch_hard_break: Vec::new() }
}
}

impl RichLayout {
/// Clears output lines, runs, totals, and internal scratch while retaining heap capacity.
pub fn clear(&mut self) {
self.lines.clear();
self.runs.clear();
self.total_width = 0;
self.total_height = 0;
self.truncated = false;
self.scratch_ws.clear();
self.scratch_word.clear();
self.scratch_trunc.clear();
self.scratch_bidi.clear();
self.scratch_levels.clear();
self.scratch_hard_break.clear();
}
}

// --- Internal state & helpers ---
#[derive(Clone, Debug)]
pub(crate) struct LayoutState {
pub(crate) limit: i64,
pub(crate) cur_w: i64,
pub(crate) line_y: i64,
pub(crate) line_run_start: u64,
pub(crate) max_lines: u64,
pub(crate) base_style: TextStyle,
pub(crate) empty_style_ix: u16,
pub(crate) line_has_content: bool,
pub(crate) pending_empty_line: bool,
pub(crate) had_more_lines: bool,
}

#[inline]
pub(crate) fn clamp_nonneg(x: i64) -> i64 {
if x < 0 {
0
} else {
x
}
}

#[inline]
pub(crate) fn max_i64(a: i64, b: i64) -> i64 {
if a > b {
a
} else {
b
}
}

#[inline]
pub(crate) fn sat_sub(a: i64, b: i64) -> i64 {
a.saturating_sub(b)
}

/// Effective `(ascent, descent)` of a text run after applying half-leading from either
/// `style.line_height` (when `> 0`) or `m.leading` (when auto).
#[inline]
pub(crate) fn effective_text_metrics(style: TextStyle, m: RichFontMetrics) -> (i64, i64) {
let raw_asc: i64 = clamp_nonneg(m.ascent);
let raw_desc: i64 = clamp_nonneg(m.descent);
let extra: i64 = if style.line_height.raw > 0 {
sat_sub(style.line_height.raw, raw_asc.saturating_add(raw_desc))
} else {
clamp_nonneg(m.leading)
};
let half_top: i64 = extra / 2;
let half_bot: i64 = sat_sub(extra, half_top);
(clamp_nonneg(raw_asc.saturating_add(half_top)), clamp_nonneg(raw_desc.saturating_add(half_bot)))
}

#[inline]
pub(crate) fn measure_slice<M: RichMeasurer>(measurer: &M, text: &str, start: u64, end: u64, style: TextStyle) -> i64 {
if start >= end {
return 0;
}
let s = &text[start as usize..end as usize];
clamp_nonneg(measurer.measure_text(s, style))
}

#[inline]
pub(crate) fn next_scalar_end(text: &str, at: u64, limit: u64) -> u64 {
if at >= limit {
return limit;
}
let d: Decoded = rt::text::decode_char_bounded(text, at, limit);
if d.len == 0 || d.len > limit - at {
limit
} else {
at + d.len
}
}

/// Whether `c` is a breakable whitespace scalar (excludes `\n`, `\r`, and non-breaking spaces).
#[inline]
pub(crate) fn is_break_space(c: u32) -> bool {
if c == 10 || c == 13 || c == 160 || c == 8239 {
return false;
}
rt::text::is_whitespace(rt::text::Char(c))
}

/// Largest UTF-8 scalar boundary `k` in `start..=end` with `measure(text[start..k]) <= budget`.
pub(crate) fn fit_prefix_of_text<M: RichMeasurer>(measurer: &M, text: &str, start: u64, end: u64, style: TextStyle, budget: i64) -> (u64, i64) {
if start >= end {
return (start, 0);
}
let full_w: i64 = measure_slice(measurer, text, start, end, style);
if full_w <= budget {
return (end, full_w);
}
let mut lo: u64 = start;
let mut hi: u64 = end;
let mut best_w: i64 = 0;
while lo < hi {
let mid_raw: u64 = lo + (hi - lo) / 2;
let mut mid: u64 = rt::text::floor_char_boundary(text, mid_raw);
if mid <= lo {
let next: u64 = next_scalar_end(text, lo, hi);
if next >= hi {
break;
}
mid = next;
}
let w: i64 = measure_slice(measurer, text, start, mid, style);
if w <= budget {
lo = mid;
best_w = w;
} else {
hi = mid;
}
}
(lo, best_w)
}

/// Smallest UTF-8 scalar boundary `k` in `start..=end` with `measure(text[k..end]) <= budget`.
pub(crate) fn fit_suffix_of_text<M: RichMeasurer>(measurer: &M, text: &str, start: u64, end: u64, style: TextStyle, budget: i64) -> (u64, i64) {
if start >= end {
return (end, 0);
}
let full_w: i64 = measure_slice(measurer, text, start, end, style);
if full_w <= budget {
return (start, full_w);
}
let mut lo: u64 = start;
let mut hi: u64 = end;
let mut best_w: i64 = 0;
while lo < hi {
let mid_raw: u64 = lo + (hi - lo) / 2;
let mut mid: u64 = rt::text::floor_char_boundary(text, mid_raw);
if mid <= lo {
let next: u64 = next_scalar_end(text, lo, hi);
if next >= hi {
break;
}
mid = next;
}
let w: i64 = measure_slice(measurer, text, mid, end, style);
if w <= budget {
hi = mid;
best_w = w;
} else {
lo = mid;
}
}
(hi, best_w)
}

/// Finds the next hard line break (`\n` or `\r\n`) in `text[from..end]`.
/// Returns `(seg_end, next_pos, found_break)`.
pub(crate) fn next_line_break(text: &str, from: u64, end: u64) -> (u64, u64, bool) {
let mut i: u64 = from;
while i < end {
let b: u8 = text.as_bytes()[i as usize];
if b == b'\n' {
return (i, i + 1, true);
}
if b == b'\r' && i + 1 < end && text.as_bytes()[(i + 1) as usize] == b'\n' {
return (i, i + 2, true);
}
i += 1;
}
(end, end, false)
}

/// Validates every `RichItem` in `doc` before any layout state is produced.
pub(crate) fn validate_doc(doc: &RichDoc) -> Result<(), RichError> {
let text_len: u64 = doc.text.len() as u64;
let style_n: u64 = doc.styles.len() as u64;
let item_n: u64 = doc.items.len() as u64;
for i in 0..item_n {
match doc.items[i as usize] {
RichItem::Text(span) => {
if span.style_ix as u64 >= style_n {
return Err(RichError::InvalidStyle { item_ix: i as u32, style_ix: span.style_ix });
}
let s: u64 = span.start as u64;
let l: u64 = span.len as u64;
let e: u64 = s + l;
if e > text_len {
return Err(RichError::SpanOutOfBounds { item_ix: i as u32, start: span.start, len: span.len });
}
if !rt::text::is_char_boundary(&doc.text, s) {
return Err(RichError::SpanNotCharBoundary { item_ix: i as u32, offset: span.start });
}
if !rt::text::is_char_boundary(&doc.text, e) {
return Err(RichError::SpanNotCharBoundary { item_ix: i as u32, offset: e as u32 });
}
},
RichItem::Atom(atom) => {
if atom.style_ix as u64 >= style_n {
return Err(RichError::InvalidStyle { item_ix: i as u32, style_ix: atom.style_ix });
}
},
}
}
Ok(())
}

/// Appends a text run to the current line, coalescing adjacent runs from the same span/style
/// so kerning and `letter_spacing` across word boundaries are measured cleanly.
pub(crate) fn append_text_run<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, st: &mut LayoutState, item_ix: u32, start: u64, end: u64, style_ix: u16, width: i64) {
if start >= end {
return;
}
let line_ix: u32 = out.lines.len() as u64 as u32;
let run_n: u64 = out.runs.len() as u64;
if run_n > st.line_run_start {
let last: PositionedRun = out.runs[(run_n - 1) as usize];
let last_end: u64 = last.byte_start as u64 + last.byte_len as u64;
if !last.is_atom && !last.is_ellipsis && last.item_ix == item_ix && last.style_ix == style_ix && last_end == start {
let new_len: u64 = end - last.byte_start as u64;
let style: TextStyle = doc.styles[style_ix as u64 as usize];
let new_w: i64 = measure_slice(measurer, &doc.text, last.byte_start as u64, end, style);
st.cur_w = sat_sub(st.cur_w, last.width).saturating_add(new_w);
let updated = PositionedRun { byte_len: new_len as u32, width: new_w, ..last };
out.runs[(run_n - 1) as usize] = updated;
st.line_has_content = true;
st.pending_empty_line = false;
return;
}
}
let w: i64 = clamp_nonneg(width);
out.runs.push(PositionedRun { width: w, line: line_ix, item_ix, byte_start: start as u32, byte_len: (end - start) as u32, style_ix, x: 0, y: 0, atom_id: 0, is_atom: false, is_ellipsis: false });
st.cur_w = st.cur_w.saturating_add(w);
st.line_has_content = true;
st.pending_empty_line = false;
}

/// Appends an atom run to the current line.
pub(crate) fn append_atom_run(out: &mut RichLayout, st: &mut LayoutState, item_ix: u32, atom: InlineAtom) {
let w: i64 = clamp_nonneg(atom.width);
let line_ix: u32 = out.lines.len() as u64 as u32;
out.runs.push(PositionedRun { width: w, line: line_ix, item_ix, atom_id: atom.id, style_ix: atom.style_ix, is_atom: true, x: 0, y: 0, byte_start: 0, byte_len: 0, is_ellipsis: false });
st.cur_w = st.cur_w.saturating_add(w);
st.line_has_content = true;
st.pending_empty_line = false;
}

/// Appends an already-built `PositionedRun` (from scratch) onto the current line.
pub(crate) fn append_scratch_run<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, st: &mut LayoutState, r: PositionedRun) {
if r.is_atom {
let w: i64 = clamp_nonneg(r.width);
let line_ix: u32 = out.lines.len() as u64 as u32;
out.runs.push(PositionedRun { line: line_ix, width: w, ..r });
st.cur_w = st.cur_w.saturating_add(w);
st.line_has_content = true;
st.pending_empty_line = false;
} else {
let s: u64 = r.byte_start as u64;
append_text_run(doc, measurer, out, st, r.item_ix, s, s + r.byte_len as u64, r.style_ix, r.width);
}
}

/// Computes the exact `cur_w` that would result from appending `scratch_ws` (and optionally
/// `scratch_word` and/or a trailing atom of `extra_atom_w`) with coalescing applied.
pub(crate) fn preview_pending_width<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &RichLayout, st: &LayoutState, include_word: bool, extra_atom_w: i64, has_extra_atom: bool) -> i64 {
let mut total: i64 = st.cur_w;
let mut has_last: bool = false;
let mut sim_item: u32 = 0;
let mut sim_style: u16 = 0;
let mut sim_start: u64 = 0;
let mut sim_end: u64 = 0;
let mut sim_w: i64 = 0;
let run_n: u64 = out.runs.len() as u64;
if run_n > st.line_run_start {
let last: PositionedRun = out.runs[(run_n - 1) as usize];
if !last.is_atom && !last.is_ellipsis {
has_last = true;
sim_item = last.item_ix;
sim_style = last.style_ix;
sim_start = last.byte_start as u64;
sim_end = sim_start + last.byte_len as u64;
sim_w = last.width;
}
}
let ws_n: u64 = out.scratch_ws.len() as u64;
for i in 0..ws_n {
let r: PositionedRun = out.scratch_ws[i as usize];
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
if !r.is_atom && has_last && sim_item == r.item_ix && sim_style == r.style_ix && sim_end == rs {
let nw: i64 = measure_slice(measurer, &doc.text, sim_start, re, doc.styles[sim_style as u64 as usize]);
total = sat_sub(total, sim_w).saturating_add(nw);
sim_end = re;
sim_w = nw;
} else {
total = total.saturating_add(clamp_nonneg(r.width));
if !r.is_atom {
has_last = true;
sim_item = r.item_ix;
sim_style = r.style_ix;
sim_start = rs;
sim_end = re;
sim_w = clamp_nonneg(r.width);
} else {
has_last = false;
}
}
}
if include_word {
let wd_n: u64 = out.scratch_word.len() as u64;
for i in 0..wd_n {
let r: PositionedRun = out.scratch_word[i as usize];
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
if !r.is_atom && has_last && sim_item == r.item_ix && sim_style == r.style_ix && sim_end == rs {
let nw: i64 = measure_slice(measurer, &doc.text, sim_start, re, doc.styles[sim_style as u64 as usize]);
total = sat_sub(total, sim_w).saturating_add(nw);
sim_end = re;
sim_w = nw;
} else {
total = total.saturating_add(clamp_nonneg(r.width));
if !r.is_atom {
has_last = true;
sim_item = r.item_ix;
sim_style = r.style_ix;
sim_start = rs;
sim_end = re;
sim_w = clamp_nonneg(r.width);
} else {
has_last = false;
}
}
}
}
if has_extra_atom {
total = total.saturating_add(clamp_nonneg(extra_atom_w));
}
total
}

/// Computes `x`, `y`, vertical ascent/descent/height, and `baseline_y` for a line's runs
/// `[run_start..run_end]`. All metric reductions use `max` so the result is invariant to
/// run ordering.
pub(crate) fn position_line<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, line_ix: u32, run_start: u64, run_end: u64, line_y: i64, limit: i64, align: TextAlign, empty_style_ix: u16, truncated: bool, fade_width: u32) -> RichLine {
let mut base_asc: i64 = 0;
let mut base_desc: i64 = 0;
let mut max_box_h: i64 = 0;
let mut line_w: i64 = 0;
if run_start == run_end {
let style: TextStyle = doc.styles[empty_style_ix as u64 as usize];
let (ea, ed) = effective_text_metrics(style, measurer.metrics(style));
base_asc = ea;
base_desc = ed;
} else {
for i in run_start..run_end {
let r: PositionedRun = out.runs[i as usize];
line_w = line_w.saturating_add(clamp_nonneg(r.width));
if r.is_atom {
match doc.items[r.item_ix as u64 as usize] {
RichItem::Atom(atom) => {
let h: i64 = clamp_nonneg(atom.height);
let b_raw: i64 = clamp_nonneg(atom.baseline);
let b: i64 = if b_raw > h {
h
} else {
b_raw
};
match atom.align {
AtomAlign::Baseline => {
base_asc = max_i64(base_asc, b);
base_desc = max_i64(base_desc, sat_sub(h, b));
},
AtomAlign::Center => {
max_box_h = max_i64(max_box_h, h);
},
AtomAlign::Top => {
max_box_h = max_i64(max_box_h, h);
},
AtomAlign::Bottom => {
max_box_h = max_i64(max_box_h, h);
},
}
},
RichItem::Text(..) => {},
}
} else {
let style: TextStyle = doc.styles[r.style_ix as u64 as usize];
let (ea, ed) = effective_text_metrics(style, measurer.metrics(style));
base_asc = max_i64(base_asc, ea);
base_desc = max_i64(base_desc, ed);
}
}
}
let base_h: i64 = base_asc.saturating_add(base_desc);
let surplus: i64 = if max_box_h > base_h {
sat_sub(max_box_h, base_h)
} else {
0
};
let pad_top: i64 = surplus / 2;
let pad_bot: i64 = sat_sub(surplus, pad_top);
let line_asc: i64 = base_asc.saturating_add(pad_top);
let line_desc: i64 = base_desc.saturating_add(pad_bot);
let line_h: i64 = line_asc.saturating_add(line_desc);
let baseline_y: i64 = line_y.saturating_add(line_asc);
let slack: i64 = if limit > line_w {
sat_sub(limit, line_w)
} else {
0
};
let start_x: i64 = match align {
TextAlign::Start => 0,
TextAlign::Center => slack / 2,
TextAlign::End => slack,
};
let mut cx: i64 = start_x;
for i in run_start..run_end {
let r: PositionedRun = out.runs[i as usize];
let ry: i64 = if r.is_atom {
match doc.items[r.item_ix as u64 as usize] {
RichItem::Atom(atom) => {
let h: i64 = clamp_nonneg(atom.height);
let b_raw: i64 = clamp_nonneg(atom.baseline);
let b: i64 = if b_raw > h {
h
} else {
b_raw
};
match atom.align {
AtomAlign::Baseline => sat_sub(baseline_y, b),
AtomAlign::Center => line_y.saturating_add(sat_sub(line_h, h) / 2),
AtomAlign::Top => line_y,
AtomAlign::Bottom => line_y.saturating_add(sat_sub(line_h, h)),
}
},
RichItem::Text(..) => baseline_y,
}
} else {
let style: TextStyle = doc.styles[r.style_ix as u64 as usize];
let (ea, _) = effective_text_metrics(style, measurer.metrics(style));
sat_sub(baseline_y, ea)
};
let updated = PositionedRun { x: cx, y: ry, line: line_ix, ..r };
out.runs[i as usize] = updated;
cx = cx.saturating_add(clamp_nonneg(r.width));
}
RichLine { y: line_y, baseline_y, ascent: line_asc, descent: line_desc, height: line_h, width: line_w, run_start: run_start as u32, run_len: (run_end - run_start) as u32, fade_width, truncated, rtl: false }
}

/// Truncates the tail line's runs `out.runs[run_start..]` to fit `limit` under `overflow`.
/// When `force_ellipsis` is true, always inserts an ellipsis (unless `overflow == .Clip` or
/// `el_w > limit`, in which case it leaves the line empty and marks it truncated).
/// Returns `true` when truncation was applied.
pub(crate) fn truncate_tail_runs<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, line_ix: u32, run_start: u64, line_w: i64, limit: i64, base_style: TextStyle, force_ellipsis: bool) -> bool {
if !force_ellipsis && line_w <= limit {
return false;
}
let run_end: u64 = out.runs.len() as u64;
out.scratch_trunc.clear();
let needs_ellipsis: bool = !matches!(base_style.overflow, TextOverflow::Clip | TextOverflow::FadeEnd(..));
let el_w: i64 = if needs_ellipsis {
clamp_nonneg(measurer.measure_text(RICH_ELLIPSIS, base_style))
} else {
0
};
let ellipsis = PositionedRun { width: el_w, line: line_ix, style_ix: 0, is_ellipsis: true, x: 0, y: 0, item_ix: 0, byte_start: 0, byte_len: 0, atom_id: 0, is_atom: false };
match base_style.overflow {
TextOverflow::Clip | TextOverflow::FadeEnd(..) => {
if line_w <= limit {
// Content overflowed vertically on `max_lines`; keep the line runs unchanged.
return true;
}
let mut used: i64 = 0;
for i in run_start..run_end {
let r: PositionedRun = out.runs[i as usize];
let rw: i64 = clamp_nonneg(r.width);
if used.saturating_add(rw) <= limit {
out.scratch_trunc.push(r);
used = used.saturating_add(rw);
} else if !r.is_atom && !r.is_ellipsis {
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
let (ne, nw) = fit_prefix_of_text(measurer, &doc.text, rs, re, doc.styles[r.style_ix as u64 as usize], sat_sub(limit, used));
if ne > rs {
out.scratch_trunc.push(PositionedRun { byte_len: (ne - rs) as u32, width: nw, ..r });
}
break;
} else {
break;
}
}
},
TextOverflow::EllipsisEnd => {
if el_w <= limit {
let avail: i64 = sat_sub(limit, el_w);
let mut used: i64 = 0;
for i in run_start..run_end {
let r: PositionedRun = out.runs[i as usize];
let rw: i64 = clamp_nonneg(r.width);
if used.saturating_add(rw) <= avail {
out.scratch_trunc.push(r);
used = used.saturating_add(rw);
} else if !r.is_atom && !r.is_ellipsis {
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
let (ne, nw) = fit_prefix_of_text(measurer, &doc.text, rs, re, doc.styles[r.style_ix as u64 as usize], sat_sub(avail, used));
if ne > rs {
out.scratch_trunc.push(PositionedRun { byte_len: (ne - rs) as u32, width: nw, ..r });
}
break;
} else {
break;
}
}
out.scratch_trunc.push(ellipsis);
}
},
TextOverflow::EllipsisStart => {
if el_w <= limit {
let avail: i64 = sat_sub(limit, el_w);
let mut used: i64 = 0;
let count: u64 = run_end - run_start;
for step in 0..count {
let i: u64 = run_end - 1 - step;
let r: PositionedRun = out.runs[i as usize];
let rw: i64 = clamp_nonneg(r.width);
if used.saturating_add(rw) <= avail {
out.scratch_trunc.push(r);
used = used.saturating_add(rw);
} else if !r.is_atom && !r.is_ellipsis {
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
let (ns, nw) = fit_suffix_of_text(measurer, &doc.text, rs, re, doc.styles[r.style_ix as u64 as usize], sat_sub(avail, used));
if ns < re {
out.scratch_trunc.push(PositionedRun { byte_start: ns as u32, byte_len: (re - ns) as u32, width: nw, ..r });
}
break;
} else {
break;
}
}
out.scratch_trunc.push(ellipsis);
let tn: u64 = out.scratch_trunc.len() as u64;
reverse_range(&mut out.scratch_trunc, 0, tn);
}
},
TextOverflow::EllipsisMiddle => {
if el_w <= limit {
let avail: i64 = sat_sub(limit, el_w);
if line_w <= avail {
// Vertical max_lines overflow on a line that already fits alongside the ellipsis.
for i in run_start..run_end {
out.scratch_trunc.push(out.runs[i as usize]);
}
out.scratch_trunc.push(ellipsis);
} else {
let tail_budget: i64 = avail / 2;
let mut used_t: i64 = 0;
let mut tail_stop_ix: u64 = run_end;
let mut tail_stop_byte: u64 = 0;
let mut has_tail_byte_limit: bool = false;
let count: u64 = run_end - run_start;
// Collect tail right-to-left so any unused tail slack goes to the head.
for step in 0..count {
let i: u64 = run_end - 1 - step;
let r: PositionedRun = out.runs[i as usize];
let rw: i64 = clamp_nonneg(r.width);
if used_t.saturating_add(rw) <= tail_budget {
out.scratch_trunc.push(r);
used_t = used_t.saturating_add(rw);
tail_stop_ix = i;
has_tail_byte_limit = false;
} else if !r.is_atom && !r.is_ellipsis {
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
let (ns, nw) = fit_suffix_of_text(measurer, &doc.text, rs, re, doc.styles[r.style_ix as u64 as usize], sat_sub(tail_budget, used_t));
tail_stop_ix = i;
tail_stop_byte = ns;
has_tail_byte_limit = true;
if ns < re {
out.scratch_trunc.push(PositionedRun { byte_start: ns as u32, byte_len: (re - ns) as u32, width: nw, ..r });
used_t = used_t.saturating_add(nw);
}
break;
} else {
tail_stop_ix = i + 1;
has_tail_byte_limit = false;
break;
}
}
out.scratch_trunc.push(ellipsis);
let head_start: u64 = out.scratch_trunc.len() as u64;
let head_budget: i64 = sat_sub(avail, used_t);
let mut used_h: i64 = 0;
for i in run_start..run_end {
if i > tail_stop_ix {
break;
}
if i == tail_stop_ix && !has_tail_byte_limit {
break;
}
let r: PositionedRun = out.runs[i as usize];
let rw: i64 = clamp_nonneg(r.width);
if !r.is_atom && !r.is_ellipsis {
let rs: u64 = r.byte_start as u64;
let raw_end: u64 = rs + r.byte_len as u64;
let max_byte: u64 = if i == tail_stop_ix && has_tail_byte_limit && tail_stop_byte < raw_end {
tail_stop_byte
} else {
raw_end
};
if rs >= max_byte {
break;
}
let style: TextStyle = doc.styles[r.style_ix as u64 as usize];
let seg_w: i64 = if max_byte == raw_end {
rw
} else {
measure_slice(measurer, &doc.text, rs, max_byte, style)
};
if used_h.saturating_add(seg_w) <= head_budget {
out.scratch_trunc.push(PositionedRun { byte_len: (max_byte - rs) as u32, width: seg_w, ..r });
used_h = used_h.saturating_add(seg_w);
} else {
let (ne, nw) = fit_prefix_of_text(measurer, &doc.text, rs, max_byte, style, sat_sub(head_budget, used_h));
if ne > rs {
out.scratch_trunc.push(PositionedRun { byte_len: (ne - rs) as u32, width: nw, ..r });
}
break;
}
} else if used_h.saturating_add(rw) <= head_budget {
out.scratch_trunc.push(r);
used_h = used_h.saturating_add(rw);
} else {
break;
}
}
// Scratch currently holds [tail_rev..., ellipsis, head_fwd...].
// Reversing head_fwd then the whole slice yields [head_fwd..., ellipsis, tail_fwd...].
let total_n: u64 = out.scratch_trunc.len() as u64;
reverse_range(&mut out.scratch_trunc, head_start, total_n);
reverse_range(&mut out.scratch_trunc, 0, total_n);
}
}
},
}
out.runs.truncate(run_start as usize);
let keep_n: u64 = out.scratch_trunc.len() as u64;
for i in 0..keep_n {
out.runs.push(out.scratch_trunc[i as usize]);
}
true
}

/// Finalizes the current line onto `out.lines` and resets the per-line cursor in `st`.
pub(crate) fn finish_line<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, st: &mut LayoutState, clip_overflow: bool, brk: BreakKind) {
let line_ix: u32 = out.lines.len() as u64 as u32;
let trunc: bool = if clip_overflow {
truncate_tail_runs(doc, measurer, out, line_ix, st.line_run_start, st.cur_w, st.limit, st.base_style, false)
} else {
false
};
let fade_w: u32 = resolve_fade_width(st.base_style.overflow, trunc && st.cur_w > st.limit, st.limit);
let run_end: u64 = out.runs.len() as u64;
let line: RichLine = position_line(doc, measurer, out, line_ix, st.line_run_start, run_end, st.line_y, st.limit, st.base_style.align, st.empty_style_ix, trunc, fade_w);
out.lines.push(line);
out.scratch_hard_break.push(matches!(brk, BreakKind::Hard));
if trunc {
out.truncated = true;
}
out.total_width = max_i64(out.total_width, line.width);
out.total_height = out.total_height.saturating_add(line.height);
st.line_y = st.line_y.saturating_add(line.height);
st.line_run_start = run_end;
st.cur_w = 0;
st.line_has_content = false;
st.pending_empty_line = false;
}

/// Returns `true` and marks `st.had_more_lines` if starting another line would exceed `max_lines`.
#[inline]
pub(crate) fn reached_line_cap(out: &RichLayout, st: &mut LayoutState) -> bool {
if st.max_lines > 0 && out.lines.len() as u64 >= st.max_lines {
st.had_more_lines = true;
return true;
}
false
}

/// Places a newline-free UTF-8 slice `text[from..end]` breaking on UTF-8 scalar boundaries.
/// Always advances at least one scalar when the line is empty so it never loops infinitely.
pub(crate) fn place_text_anywhere<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, st: &mut LayoutState, item_ix: u32, from: u64, end: u64, style_ix: u16) {
let style: TextStyle = doc.styles[style_ix as u64 as usize];
let mut pos: u64 = from;
while pos < end {
if st.had_more_lines {
return;
}
if !st.line_has_content && reached_line_cap(out, st) {
return;
}
let rem: i64 = sat_sub(st.limit, st.cur_w);
// Account for coalescing with an immediately preceding run from the same span.
let run_n: u64 = out.runs.len() as u64;
let (fit_end, fit_w): (u64, i64) = if run_n > st.line_run_start {
let last: PositionedRun = out.runs[(run_n - 1) as usize];
let last_end: u64 = last.byte_start as u64 + last.byte_len as u64;
if !last.is_atom && !last.is_ellipsis && last.item_ix == item_ix && last.style_ix == style_ix && last_end == pos {
let ls: u64 = last.byte_start as u64;
let join_budget: i64 = last.width.saturating_add(rem);
let (je, jw) = fit_prefix_of_text(measurer, &doc.text, ls, end, style, join_budget);
if je > pos {
(je, sat_sub(jw, last.width))
} else {
(pos, 0)
}
} else {
fit_prefix_of_text(measurer, &doc.text, pos, end, style, rem)
}
} else {
fit_prefix_of_text(measurer, &doc.text, pos, end, style, rem)
};
if fit_end > pos {
append_text_run(doc, measurer, out, st, item_ix, pos, fit_end, style_ix, fit_w);
pos = fit_end;
if pos < end {
finish_line(doc, measurer, out, st, false, BreakKind::Soft);
}
} else if st.line_has_content {
finish_line(doc, measurer, out, st, false, BreakKind::Soft);
} else {
let one_end: u64 = next_scalar_end(&doc.text, pos, end);
let one_w: i64 = measure_slice(measurer, &doc.text, pos, one_end, style);
append_text_run(doc, measurer, out, st, item_ix, pos, one_end, style_ix, one_w);
pos = one_end;
if pos < end {
finish_line(doc, measurer, out, st, false, BreakKind::Soft);
}
}
}
}

/// Flushes `out.scratch_ws` onto the current line and clears it.
pub(crate) fn emit_pending_ws<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, st: &mut LayoutState) {
let n: u64 = out.scratch_ws.len() as u64;
for i in 0..n {
let r: PositionedRun = out.scratch_ws[i as usize];
append_scratch_run(doc, measurer, out, st, r);
}
out.scratch_ws.clear();
}

/// Flushes `out.scratch_word` (and preceding `out.scratch_ws`) for `TextWrap.Words`.
pub(crate) fn flush_word<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, st: &mut LayoutState) {
if out.scratch_word.is_empty() {
return;
}
if st.had_more_lines {
out.scratch_ws.clear();
out.scratch_word.clear();
return;
}
let fitted: i64 = preview_pending_width(doc, measurer, out, st, true, 0, false);
if (st.line_has_content || !out.scratch_ws.is_empty()) && fitted <= st.limit {
if !st.line_has_content && reached_line_cap(out, st) {
out.scratch_ws.clear();
out.scratch_word.clear();
return;
}
emit_pending_ws(doc, measurer, out, st);
let wn: u64 = out.scratch_word.len() as u64;
for i in 0..wn {
let r: PositionedRun = out.scratch_word[i as usize];
append_scratch_run(doc, measurer, out, st, r);
}
out.scratch_word.clear();
return;
}
if st.line_has_content {
out.scratch_ws.clear();
finish_line(doc, measurer, out, st, false, BreakKind::Soft);
} else {
out.scratch_ws.clear();
}
if reached_line_cap(out, st) {
out.scratch_word.clear();
return;
}
let wn: u64 = out.scratch_word.len() as u64;
for i in 0..wn {
if st.had_more_lines {
break;
}
let r: PositionedRun = out.scratch_word[i as usize];
let rs: u64 = r.byte_start as u64;
place_text_anywhere(doc, measurer, out, st, r.item_ix, rs, rs + r.byte_len as u64, r.style_ix);
}
out.scratch_word.clear();
}

/// Applies vertical `max_lines` overflow truncation to the final kept line and refreshes totals.
pub(crate) fn apply_final_line_overflow<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, limit: i64, base_style: TextStyle) {
let ln: u64 = out.lines.len() as u64;
if ln == 0 {
out.truncated = true;
return;
}
let last_ix: u64 = ln - 1;
let last: RichLine = out.lines[last_ix as usize];
if last.truncated {
out.truncated = true;
return;
}
let rs: u64 = last.run_start as u64;
let fade_w: u32 = resolve_fade_width(base_style.overflow, last.width > limit, limit);
let _ = truncate_tail_runs(doc, measurer, out, last_ix as u32, rs, last.width, limit, base_style, true);
let updated: RichLine = { let line_ix = last_ix as u32; let run_end = out.runs.len() as u64; position_line(doc, measurer, out, line_ix, rs, run_end, last.y, limit, base_style.align, 0, true, fade_w) };
out.lines[last_ix as usize] = updated;
out.truncated = true;
let mut tw: i64 = 0;
let mut th: i64 = 0;
for i in 0..ln {
let l: RichLine = out.lines[i as usize];
tw = max_i64(tw, l.width);
th = th.saturating_add(l.height);
}
out.total_width = tw;
out.total_height = th;
}

#[inline]
pub(crate) fn resolve_fade_width(overflow: TextOverflow, clipped_horiz: bool, limit: i64) -> u32 {
if !clipped_horiz || limit <= 0 {
return 0;
}
match overflow {
TextOverflow::FadeEnd(width) => {
if width as i64 > limit {
limit as u32
} else {
width
}
},
_ => 0,
}
}

/// Resolves the paragraph base direction (UAX #9 P2/P3) with an ASCII-only fast path.
pub(crate) fn doc_is_rtl(doc: &RichDoc, dir: TextDirection) -> bool {
match dir {
TextDirection::Ltr => false,
TextDirection::Rtl => true,
TextDirection::Auto => {
let bytes = doc.text.as_bytes();
for &item in doc.items.iter() {
let RichItem::Text(span) = item else {
continue;
};
let mut pos: u64 = span.start as u64;
let end: u64 = pos + span.len as u64;
while pos < end {
let ch: u8 = bytes[pos as usize];
if ch < 0x80 {
if (ch >= b'A' && ch <= b'Z') || (ch >= b'a' && ch <= b'z') {
return false;
}
pos += 1;
} else {
let d: Decoded = rt::text::decode_char_bounded(&doc.text, pos, end);
if d.len == 0 {
break;
}
let bc: u8 = bidi_class(d.c);
if bc == BIDI_R || bc == BIDI_AL {
return true;
}
if bc == BIDI_L {
return false;
}
pos += d.len;
}
}
}
false
},
}
}

/// Decodes the scalars of grapheme cluster `text[from..to]` into a packed UAX #9 class via `BidiCluster`.
pub(crate) fn cluster_packed_bidi(text: &str, from: u64, to: u64) -> u8 {
let bytes = text.as_bytes();
let mut cl: BidiCluster = BidiCluster::new();
let mut pos: u64 = from;
while pos < to {
if bytes[pos as usize] < 0x80 {
cl.push(bytes[pos as usize] as u32);
pos += 1;
} else {
let d: Decoded = rt::text::decode_char_bounded(text, pos, to);
cl.push(d.c);
pos += if d.len == 0 || d.len > to - pos {
1
} else {
d.len
};
}
}
cl.finish()
}

/// Splits each laid-out RTL line at directional class boundaries and reorders its runs into
/// visual left-to-right order via the shared `bidi.blood` UAX #9 resolver (`W1`–`W7`, `N1`–`N2`,
/// `I2`, `L1`, `L2`) under paragraph level 1, mirroring `TextAlign.Start`/`End`. Segments each
/// run into grapheme clusters via `std.text.cluster_bounded` so combining marks, variation
/// selectors, and `ZWJ` clusters stay intact and are measured whole. Carries the previous strong
/// class (`L`/`R`/`AL`) across soft wraps and resets to `R` on explicit line breaks. Writes into
/// `out.scratch_bidi` and swaps with `out.runs` so warm relayouts perform zero heap allocations.
pub(crate) fn reorder_all_lines_rtl<M: RichMeasurer>(doc: &RichDoc, measurer: &M, out: &mut RichLayout, limit: i64, align: TextAlign) {
let bytes = doc.text.as_bytes();
let line_n: u64 = out.lines.len() as u64;
out.scratch_bidi.clear();
let mut total_w: i64 = 0;
let mut prev_strong: u8 = BIDI_R;
for li in 0..line_n {
let line: RichLine = out.lines[li as usize];
let old_start: u64 = line.run_start as u64;
let old_end: u64 = old_start + line.run_len as u64;
// Carry strong direction across soft wraps; reset on explicit hard breaks.
if li > 0 && out.scratch_hard_break[(li - 1) as usize] {
prev_strong = BIDI_R;
}
let new_start: u64 = out.scratch_bidi.len() as u64;
out.scratch_levels.clear();
for ri in old_start..old_end {
let r: PositionedRun = out.runs[ri as usize];
if r.is_atom || r.is_ellipsis || r.byte_len == 0 {
out.scratch_bidi.push(r);
out.scratch_levels.push(BIDI_ON);
continue;
}
let rs: u64 = r.byte_start as u64;
let re: u64 = rs + r.byte_len as u64;
let style: TextStyle = doc.styles[r.style_ix as u64 as usize];
let mut seg_start: u64 = rs;
let mut seg_packed: u8 = BIDI_NONE;
let mut pos: u64 = rs;
while pos < re {
let ch: u8 = bytes[pos as usize];
let cl_end_raw: u64 = rt::text::cluster_bounded(&doc.text, pos, re).end;
let cl_end: u64 = if cl_end_raw > pos {
cl_end_raw
} else {
pos + 1
};
let packed: u8 = if cl_end == pos + 1 && ch < 0x80 {
bidi_pack_class(bidi_class(ch as u32), false)
} else {
cluster_packed_bidi(&doc.text, pos, cl_end)
};
// Keep each bare ES/CS separator as its own segment so W4 only binds one between two digits;
// ES/CS/WS with a trailing non-BN scalar are demoted to BIDI_ON by BidiCluster.
// Comparing full packed bytes also keeps isolate formatters (ON | L1) separate from plain ON.
let raw_cls: u8 = packed & BIDI_CLASS_MASK;
let is_sep: bool = raw_cls == BIDI_ES || raw_cls == BIDI_CS;
if seg_packed != BIDI_NONE && (packed != seg_packed || is_sep) {
let sw: i64 = measure_slice(measurer, &doc.text, seg_start, pos, style);
out.scratch_bidi.push(PositionedRun { byte_start: seg_start as u32, byte_len: (pos - seg_start) as u32, width: sw, ..r });
out.scratch_levels.push(seg_packed);
seg_start = pos;
}
seg_packed = packed;
pos = cl_end;
}
if seg_start < re {
let sw: i64 = if seg_start == rs {
r.width
} else {
measure_slice(measurer, &doc.text, seg_start, re, style)
};
out.scratch_bidi.push(PositionedRun { byte_start: seg_start as u32, byte_len: (re - seg_start) as u32, width: sw, ..r });
out.scratch_levels.push(seg_packed);
}
}
let new_end: u64 = out.scratch_bidi.len() as u64;
let len: u64 = new_end - new_start;
prev_strong = bidi_resolve_implicit_from(&mut out.scratch_levels, true, prev_strong);
bidi_reorder_by_levels(&mut out.scratch_bidi, new_start, &mut out.scratch_levels);
let mut line_w: i64 = 0;
for ri in new_start..new_end {
line_w = line_w.saturating_add(clamp_nonneg(out.scratch_bidi[ri as usize].width));
}
let slack: i64 = if limit > line_w {
sat_sub(limit, line_w)
} else {
0
};
let mut cx: i64 = match align {
TextAlign::Start => slack,
TextAlign::Center => slack / 2,
TextAlign::End => 0,
};
for ri in new_start..new_end {
let rr: PositionedRun = out.scratch_bidi[ri as usize];
out.scratch_bidi[ri as usize] = PositionedRun { x: cx, ..rr };
cx = cx.saturating_add(clamp_nonneg(rr.width));
}
out.lines[li as usize] = RichLine { width: line_w, run_start: new_start as u32, run_len: len as u32, rtl: true, ..line };
total_w = max_i64(total_w, line_w);
}
let tmp = std::mem::replace(&mut out.scratch_bidi, Vec::new());
out.scratch_bidi = std::mem::replace(&mut out.runs, tmp);
out.total_width = total_w;
}

/// Lays out `doc` into `out` within `max_width` raw `Pt64` units (negative values clamp to `0`)
/// using `measurer`.
///
/// Always clears `out` first (retaining heap capacity). Validates every span's style index,
/// bounds, and UTF-8 scalar boundaries before laying out. `doc.styles[0]` governs paragraph-level
/// `wrap`, `overflow`, `align`, and `max_lines`.
pub fn layout_rich<M: RichMeasurer>(doc: &RichDoc, max_width: i64, measurer: &M, out: &mut RichLayout) -> Result<(), RichError> {
out.clear();
match validate_doc(doc) {
Err(e) => return Err(e),
Ok(_) => {},
}
let item_n: u64 = doc.items.len() as u64;
if item_n == 0 {
return Ok(());
}
let base_style: TextStyle = doc.styles[0];
let mut st = LayoutState { limit: clamp_nonneg(max_width), cur_w: 0, line_y: 0, line_run_start: 0, max_lines: base_style.max_lines as u64, base_style, empty_style_ix: 0, line_has_content: false, pending_empty_line: false, had_more_lines: false };
match base_style.wrap {
TextWrap::NoWrap => {
for i in 0..item_n {
if st.had_more_lines {
break;
}
match doc.items[i as usize] {
RichItem::Atom(atom) => {
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
append_atom_run(out, &mut st, i as u32, atom);
},
RichItem::Text(span) => {
let style: TextStyle = doc.styles[span.style_ix as u64 as usize];
let mut pos: u64 = span.start as u64;
let end: u64 = pos + span.len as u64;
while pos < end {
let (seg_end, next_pos, found) = next_line_break(&doc.text, pos, end);
if seg_end > pos {
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
let w: i64 = measure_slice(measurer, &doc.text, pos, seg_end, style);
append_text_run(doc, measurer, out, &mut st, i as u32, pos, seg_end, span.style_ix, w);
}
if found {
st.empty_style_ix = span.style_ix;
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
finish_line(doc, measurer, out, &mut st, true, BreakKind::Hard);
st.pending_empty_line = true;
st.empty_style_ix = span.style_ix;
if reached_line_cap(out, &mut st) {
break;
}
}
pos = next_pos;
}
},
}
}
if !st.had_more_lines && (st.line_has_content || st.pending_empty_line) {
finish_line(doc, measurer, out, &mut st, true, BreakKind::Hard);
}
},
TextWrap::Anywhere => {
for i in 0..item_n {
if st.had_more_lines {
break;
}
match doc.items[i as usize] {
RichItem::Atom(atom) => {
let w: i64 = clamp_nonneg(atom.width);
if st.line_has_content && st.cur_w.saturating_add(w) > st.limit {
finish_line(doc, measurer, out, &mut st, false, BreakKind::Soft);
}
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
append_atom_run(out, &mut st, i as u32, atom);
},
RichItem::Text(span) => {
let mut pos: u64 = span.start as u64;
let end: u64 = pos + span.len as u64;
while pos < end {
let (seg_end, next_pos, found) = next_line_break(&doc.text, pos, end);
if seg_end > pos {
place_text_anywhere(doc, measurer, out, &mut st, i as u32, pos, seg_end, span.style_ix);
if st.had_more_lines {
break;
}
}
if found {
st.empty_style_ix = span.style_ix;
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
finish_line(doc, measurer, out, &mut st, false, BreakKind::Hard);
st.pending_empty_line = true;
st.empty_style_ix = span.style_ix;
if reached_line_cap(out, &mut st) {
break;
}
}
pos = next_pos;
}
},
}
}
if !st.had_more_lines && (st.line_has_content || st.pending_empty_line) {
finish_line(doc, measurer, out, &mut st, false, BreakKind::Hard);
}
},
TextWrap::Words => {
for i in 0..item_n {
if st.had_more_lines {
break;
}
match doc.items[i as usize] {
RichItem::Atom(atom) => {
flush_word(doc, measurer, out, &mut st);
if st.had_more_lines {
break;
}
let w: i64 = clamp_nonneg(atom.width);
let fitted: i64 = preview_pending_width(doc, measurer, out, &st, false, w, true);
if (!st.line_has_content && out.scratch_ws.is_empty()) || fitted <= st.limit {
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
emit_pending_ws(doc, measurer, out, &mut st);
append_atom_run(out, &mut st, i as u32, atom);
} else {
out.scratch_ws.clear();
if st.line_has_content {
finish_line(doc, measurer, out, &mut st, false, BreakKind::Soft);
}
if reached_line_cap(out, &mut st) {
break;
}
append_atom_run(out, &mut st, i as u32, atom);
}
},
RichItem::Text(span) => {
let style: TextStyle = doc.styles[span.style_ix as u64 as usize];
let mut pos: u64 = span.start as u64;
let end: u64 = pos + span.len as u64;
while pos < end {
let (seg_end, next_pos, found) = next_line_break(&doc.text, pos, end);
let mut cur: u64 = pos;
while cur < seg_end && !st.had_more_lines {
let d0: Decoded = rt::text::decode_char_bounded(&doc.text, cur, seg_end);
if d0.len == 0 {
break;
}
let want_ws: bool = is_break_space(d0.c);
let mut tok_end: u64 = cur + d0.len;
while tok_end < seg_end {
let dn: Decoded = rt::text::decode_char_bounded(&doc.text, tok_end, seg_end);
if dn.len == 0 || is_break_space(dn.c) != want_ws {
break;
}
tok_end += dn.len;
}
let tw: i64 = measure_slice(measurer, &doc.text, cur, tok_end, style);
let piece = PositionedRun { width: tw, item_ix: i as u32, byte_start: cur as u32, byte_len: (tok_end - cur) as u32, style_ix: span.style_ix, x: 0, y: 0, line: 0, atom_id: 0, is_atom: false, is_ellipsis: false };
if want_ws {
flush_word(doc, measurer, out, &mut st);
if st.had_more_lines {
break;
}
out.scratch_ws.push(piece);
} else {
out.scratch_word.push(piece);
}
cur = tok_end;
}
if st.had_more_lines {
break;
}
if found {
flush_word(doc, measurer, out, &mut st);
if st.had_more_lines {
break;
}
if !out.scratch_ws.is_empty() {
let w_ws: i64 = preview_pending_width(doc, measurer, out, &st, false, 0, false);
if w_ws <= st.limit {
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
emit_pending_ws(doc, measurer, out, &mut st);
} else {
out.scratch_ws.clear();
}
}
st.empty_style_ix = span.style_ix;
if !st.line_has_content && reached_line_cap(out, &mut st) {
break;
}
finish_line(doc, measurer, out, &mut st, false, BreakKind::Hard);
st.pending_empty_line = true;
st.empty_style_ix = span.style_ix;
if reached_line_cap(out, &mut st) {
break;
}
}
pos = next_pos;
}
},
}
}
if !st.had_more_lines {
flush_word(doc, measurer, out, &mut st);
}
if !st.had_more_lines && !out.scratch_ws.is_empty() {
let w_ws: i64 = preview_pending_width(doc, measurer, out, &st, false, 0, false);
if w_ws <= st.limit {
if !st.line_has_content && reached_line_cap(out, &mut st) {
out.scratch_ws.clear();
} else {
emit_pending_ws(doc, measurer, out, &mut st);
}
} else {
out.scratch_ws.clear();
}
}
if !st.had_more_lines && (st.line_has_content || st.pending_empty_line) {
finish_line(doc, measurer, out, &mut st, false, BreakKind::Hard);
}
},
}
if st.had_more_lines {
apply_final_line_overflow(doc, measurer, out, st.limit, base_style);
}
if doc_is_rtl(doc, base_style.direction) {
reorder_all_lines_rtl(doc, measurer, out, st.limit, base_style.align);
}
Ok(())
}
