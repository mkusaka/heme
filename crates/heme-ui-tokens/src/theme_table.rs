//! `pkg/ui_tokens/theme_table.blood`.
use crate::*;

/// Total color slots per `ThemeTable` (`0..255` kit roles, `256..511` app extensions).
pub const THEME_COLOR_CAP: u64 = 512;

/// First color slot available to app extension namespaces (`TokNs`).
pub const KIT_COLOR_LIMIT: u16 = 256;

/// Total dimension slots per `ThemeTable` (`0..63` kit dims, `64..127` app extensions).
pub const THEME_DIM_CAP: u64 = 128;

/// First dimension slot available to app extension namespaces (`TokNs`).
pub const KIT_DIM_LIMIT: u16 = 64;

/// Total font-face slots per `ThemeTable` (`Ui..=Serif` plus `App(0)..=App(10)`).
pub const THEME_FACE_CAP: u64 = 16;

/// Number of `FontSlot.App` slots (`0..11`, occupying table indices `5..16`).
pub const FONT_APP_SLOTS: u8 = 11;

/// Number of `Surface` variants and `SurfaceRow` entries per `ThemeTable`.
pub const THEME_SURFACE_COUNT: u64 = 9;

/// Default maximum number of installed themes in `ThemeBank.new()`.
pub const DEFAULT_BANK_CAP: u16 = 64;

/// Fixed-point units per logical point for `Pt64` (1/64 pt, matching `ui.engine.Fenwick`).
pub const PT64_SCALE: i64 = 64;

/// Bit mask covering the 28 defined axis bits (`0..=27`) of `ThemeKey`.
pub const THEME_KEY_MASK: u64 = 0x0fff_ffff;

/// Common `scheme` axis values (`ThemeKey` bits `8..=11`).
pub const SCHEME_DARK: u8 = 0;

pub const SCHEME_LIGHT: u8 = 1;

/// Common `contrast` axis values (`ThemeKey` bits `12..=15`).
pub const CONTRAST_STANDARD: u8 = 0;

pub const CONTRAST_HIGH: u8 = 1;

pub const CONTRAST_FORCED: u8 = 2;

/// Common `density` axis values (`ThemeKey` bits `16..=19`).
pub const DENSITY_DEFAULT: u8 = 0;

pub const DENSITY_COMPACT: u8 = 1;

pub const DENSITY_COMFORTABLE: u8 = 2;

/// Common `motion` axis values (`ThemeKey` bits `20..=23`).
pub const MOTION_FULL: u8 = 0;

pub const MOTION_REDUCED: u8 = 1;

pub const MOTION_INSTANT: u8 = 2;

/// Common `platform` axis values (`ThemeKey` bits `24..=27`).
/// `PLATFORM_ANY` acts as a cross-platform fallback in `ThemeBank.resolve_key`.
pub const PLATFORM_ANY: u8 = 0;

pub const PLATFORM_MACOS: u8 = 1;

pub const PLATFORM_WINDOWS: u8 = 2;

pub const PLATFORM_LINUX: u8 = 3;

pub const PLATFORM_IOS: u8 = 4;

pub const PLATFORM_WEB: u8 = 5;

pub const PLATFORM_TERMINAL: u8 = 6;

/// Standard WCAG 2.1 contrast thresholds.
pub const CONTRAST_FLOOR_AAA: f64 = 7.0;

pub const CONTRAST_FLOOR_AA: f64 = 4.5;

pub const CONTRAST_FLOOR_AA_LARGE: f64 = 3.0;

pub(crate) const NIBBLE_MAX: u8 = 15;

pub(crate) const NIBBLE_MASK: u64 = 0x0f;

pub(crate) const BRAND_MASK: u64 = 0xff;

pub(crate) const KIT_FACE_MASK: u16 = 0x001f;

pub(crate) const UI_FACE_BIT: u16 = 0x0001;

pub(crate) const KIT_INK_BASE: u16 = 5;

pub(crate) const KIT_FONT_COUNT: u64 = 5;

pub(crate) const PT64_F64_MIN_BOUND: f64 = -9.223372036854774e18;

pub(crate) const PT64_F64_MAX_BOUND: f64 = 9.223372036854774e18;

pub(crate) const PT64_I64_MIN_SAT: i64 = -9223372036854774784;

pub(crate) const PT64_I64_MAX_SAT: i64 = 9223372036854774784;

pub(crate) const SCORE_SCHEME: u32 = 64;

pub(crate) const SCORE_BRAND: u32 = 32;

pub(crate) const SCORE_CONTRAST: u32 = 16;

pub(crate) const SCORE_PLATFORM_EXACT: u32 = 8;

pub(crate) const SCORE_PLATFORM_ANY: u32 = 4;

pub(crate) const SCORE_MOTION: u32 = 2;

pub(crate) const SCORE_DENSITY: u32 = 1;

/// Dense index of a theme installed in a `ThemeBank`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThemeId {
pub ix: u16,
}
rt::shown_piece!(ThemeId);
impl std::fmt::Display for ThemeId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ThemeId {{ ix: {} }}", self.ix)
}
}
impl rt::Hash for ThemeId {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ix)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Color token index (`0..255` kit roles, `256..511` app extensions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TokColor {
pub ix: u16,
}
rt::shown_piece!(TokColor);
impl std::fmt::Display for TokColor {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TokColor {{ ix: {} }}", self.ix)
}
}
impl rt::Hash for TokColor {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ix)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Dimension token index (`0..63` kit dimensions, `64..127` app extensions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TokDim {
pub ix: u16,
}
rt::shown_piece!(TokDim);
impl std::fmt::Display for TokDim {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TokDim {{ ix: {} }}", self.ix)
}
}
impl rt::Hash for TokDim {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ix)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Signed fixed-point coordinate/dimension in units of 1/64 logical point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pt64 {
pub raw: i64,
}
rt::shown_piece!(Pt64);
impl std::fmt::Display for Pt64 {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Pt64 {{ raw: {} }}", self.raw)
}
}
impl rt::Hash for Pt64 {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Registered font-face identifier stored in `ThemeTable.faces`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaceId {
pub ix: u16,
}
rt::shown_piece!(FaceId);
impl std::fmt::Display for FaceId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FaceId {{ ix: {} }}", self.ix)
}
}
impl rt::Hash for FaceId {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ix)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Canonical kit surface-tone color tokens (aligned with `Tone.slot()`).
pub const TOK_SURFACE_SUNKEN: TokColor = TokColor { ix: 0 };

pub const TOK_SURFACE_BASE: TokColor = TokColor { ix: 1 };

pub const TOK_SURFACE_RAISED: TokColor = TokColor { ix: 2 };

pub const TOK_SURFACE_OVERLAY: TokColor = TokColor { ix: 3 };

pub const TOK_SURFACE_SELECTED: TokColor = TokColor { ix: 4 };

/// Canonical kit ink color tokens (aligned with `5 + Ink.row()`).
pub const TOK_INK_TEXT: TokColor = TokColor { ix: 5 };

pub const TOK_INK_QUIET: TokColor = TokColor { ix: 6 };

pub const TOK_INK_FAINT: TokColor = TokColor { ix: 7 };

pub const TOK_INK_ACCENT: TokColor = TokColor { ix: 8 };

pub const TOK_INK_LINK: TokColor = TokColor { ix: 9 };

pub const TOK_INK_OK: TokColor = TokColor { ix: 10 };

pub const TOK_INK_WARN: TokColor = TokColor { ix: 11 };

pub const TOK_INK_DANGER: TokColor = TokColor { ix: 12 };

/// Canonical kit chrome color tokens.
pub const TOK_BORDER: TokColor = TokColor { ix: 13 };

pub const TOK_FOCUS: TokColor = TokColor { ix: 14 };

pub const TOK_HOVER: TokColor = TokColor { ix: 15 };

/// Canonical kit dimension tokens matching `SPACE_*`, `RADIUS_*`, and `BORDER_*` in `spec.blood`.
pub const TOK_DIM_SPACE_XS: TokDim = TokDim { ix: 0 };

pub const TOK_DIM_SPACE_SM: TokDim = TokDim { ix: 1 };

pub const TOK_DIM_SPACE_MD: TokDim = TokDim { ix: 2 };

pub const TOK_DIM_SPACE_LG: TokDim = TokDim { ix: 3 };

pub const TOK_DIM_SPACE_XL: TokDim = TokDim { ix: 4 };

pub const TOK_DIM_SPACE_2XL: TokDim = TokDim { ix: 5 };

pub const TOK_DIM_RADIUS_NONE: TokDim = TokDim { ix: 6 };

pub const TOK_DIM_RADIUS_SM: TokDim = TokDim { ix: 7 };

pub const TOK_DIM_RADIUS_MD: TokDim = TokDim { ix: 8 };

pub const TOK_DIM_RADIUS_LG: TokDim = TokDim { ix: 9 };

pub const TOK_DIM_RADIUS_XL: TokDim = TokDim { ix: 10 };

pub const TOK_DIM_BORDER_HAIRLINE: TokDim = TokDim { ix: 11 };

pub const TOK_DIM_BORDER_FOCUS: TokDim = TokDim { ix: 12 };

/// Logical UI surface layer that may remap the five core role tokens via `SurfaceRow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Surface {
Canvas,
Rail,
Sidebar,
Topbar,
Popover,
Modal,
Menu,
Tooltip,
Toast,
}
rt::shown_piece!(Surface);
impl std::fmt::Display for Surface {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Surface::Canvas => f.write_str("Surface.Canvas"),
Surface::Rail => f.write_str("Surface.Rail"),
Surface::Sidebar => f.write_str("Surface.Sidebar"),
Surface::Topbar => f.write_str("Surface.Topbar"),
Surface::Popover => f.write_str("Surface.Popover"),
Surface::Modal => f.write_str("Surface.Modal"),
Surface::Menu => f.write_str("Surface.Menu"),
Surface::Tooltip => f.write_str("Surface.Tooltip"),
Surface::Toast => f.write_str("Surface.Toast"),
}
}
}
impl rt::Hash for Surface {
fn hash(&self) -> u64 {
match self {
Surface::Canvas => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Rail => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Sidebar => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Topbar => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Popover => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Modal => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Menu => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Tooltip => (0xcbf2_9ce4_8422_2325u64 ^ 7).wrapping_mul(0x0000_0100_0000_01b3),
Surface::Toast => (0xcbf2_9ce4_8422_2325u64 ^ 8).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// All nine `Surface` variants ordered by `Surface.index()`.
pub const ALL_SURFACES: [Surface; 9] = [Surface::Canvas, Surface::Rail, Surface::Sidebar, Surface::Topbar, Surface::Popover, Surface::Modal, Surface::Menu, Surface::Tooltip, Surface::Toast];

/// Semantic font slot resolved through `ThemeTable.faces`.
/// `App(n)` covers indices `5..16` for `n < FONT_APP_SLOTS` (`0..=10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontSlot {
Ui,
Display,
Mono,
Numeric,
Serif,
App(u8),
}
rt::shown_piece!(FontSlot);
impl std::fmt::Display for FontSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FontSlot::Ui => f.write_str("FontSlot.Ui"),
FontSlot::Display => f.write_str("FontSlot.Display"),
FontSlot::Mono => f.write_str("FontSlot.Mono"),
FontSlot::Numeric => f.write_str("FontSlot.Numeric"),
FontSlot::Serif => f.write_str("FontSlot.Serif"),
FontSlot::App(v0) => write!(f, "FontSlot.App {{ 0: {} }}", v0),
}
}
}
impl rt::Hash for FontSlot {
fn hash(&self) -> u64 {
match self {
FontSlot::Ui => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Display => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Mono => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Numeric => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Serif => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::App(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Surface backdrop treatment recorded on each `SurfaceRow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Material {
Opaque,
Frosted(u16),
Translucent(u8),
}
rt::shown_piece!(Material);
impl std::fmt::Display for Material {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Material::Opaque => f.write_str("Material.Opaque"),
Material::Frosted(v0) => write!(f, "Material.Frosted {{ blur_q: {} }}", v0),
Material::Translucent(v0) => write!(f, "Material.Translucent {{ alpha: {} }}", v0),
}
}
}
impl rt::Hash for Material {
fn hash(&self) -> u64 {
match self {
Material::Opaque => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Material::Frosted(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
Material::Translucent(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Unpacked axis fields of a `ThemeKey`.
/// `brand` spans `0..=255`; the remaining five axes are 4-bit fields (`0..=15`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThemeAxes {
pub brand: u8,
pub scheme: u8,
pub contrast: u8,
pub density: u8,
pub motion: u8,
pub platform: u8,
}
rt::shown_piece!(ThemeAxes);
impl std::fmt::Display for ThemeAxes {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ThemeAxes {{ brand: {}, scheme: {}, contrast: {}, density: {}, motion: {}, platform: {} }}", self.brand, self.scheme, self.contrast, self.density, self.motion, self.platform)
}
}
impl rt::Hash for ThemeAxes {
fn hash(&self) -> u64 {
((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.brand)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.scheme)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.contrast)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.density)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.motion)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.platform)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Packed 64-bit theme selection key.
/// Bit layout: `brand` `0..=7`, `scheme` `8..=11`, `contrast` `12..=15`, `density` `16..=19`,
/// `motion` `20..=23`, `platform` `24..=27`; bits `28..=63` are reserved and must be zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThemeKey {
pub bits: u64,
}
rt::shown_piece!(ThemeKey);
impl std::fmt::Display for ThemeKey {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ThemeKey {{ bits: {} }}", self.bits)
}
}
impl rt::Hash for ThemeKey {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.bits)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Per-surface remap for the five surface-scoped role tokens (`TOK_SURFACE_BASE`,
/// `TOK_INK_TEXT`, `TOK_BORDER`, `TOK_HOVER`, `TOK_SURFACE_SELECTED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceRow {
pub fill: TokColor,
pub ink: TokColor,
pub border: TokColor,
pub hover: TokColor,
pub selection: TokColor,
pub material: Material,
}
rt::shown_piece!(SurfaceRow);
impl std::fmt::Display for SurfaceRow {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "SurfaceRow {{ fill: {}, ink: {}, border: {}, hover: {}, selection: {}, material: {} }}", self.fill, self.ink, self.border, self.hover, self.selection, self.material)
}
}
impl rt::Hash for SurfaceRow {
fn hash(&self) -> u64 {
((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.fill)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.ink)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.border)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.hover)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.selection)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.material)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

pub(crate) const IDENTITY_SURFACE: SurfaceRow = SurfaceRow { fill: TOK_SURFACE_BASE, ink: TOK_INK_TEXT, border: TOK_BORDER, hover: TOK_HOVER, selection: TOK_SURFACE_SELECTED, material: Material::Opaque };

/// Claimed contiguous slice of app extension token indices passed to `ThemeBank.install`
/// or `ThemeBank.replace` for disjointness and bounds validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokNs {
pub name: Str,
pub color_base: u16,
pub color_len: u16,
pub dim_base: u16,
pub dim_len: u16,
}
rt::shown_piece!(TokNs);
impl std::fmt::Display for TokNs {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TokNs {{ name: {}, color_base: {}, color_len: {}, dim_base: {}, dim_len: {} }}", self.name, self.color_base, self.color_len, self.dim_base, self.dim_len)
}
}

/// One WCAG 2.1 contrast-floor assertion evaluated at install time after applying `surface`'s
/// `SurfaceRow` remap. `min_ratio` must be finite and within `1.0..=21.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContrastCheck {
pub fg: TokColor,
pub bg: TokColor,
pub surface: Surface,
pub min_ratio: f64,
}
rt::shown_piece!(ContrastCheck);
impl std::fmt::Display for ContrastCheck {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ContrastCheck {{ fg: {}, bg: {}, surface: {}, min_ratio: {} }}", self.fg, self.bg, self.surface, rt::Shown(&self.min_ratio))
}
}

/// Monotonic memo-invalidation stamp identifying the active bank epoch, effective `ThemeId`,
/// per-table revision (bumped by `replace`), and `Surface` (so reparenting invalidates even
/// when the theme is unchanged).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThemeStamp {
pub epoch: u64,
pub table_rev: u32,
pub theme: ThemeId,
pub surface: Surface,
}
rt::shown_piece!(ThemeStamp);
impl std::fmt::Display for ThemeStamp {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ThemeStamp {{ epoch: {}, table_rev: {}, theme: {}, surface: {} }}", self.epoch, self.table_rev, self.theme, self.surface)
}
}
impl rt::Hash for ThemeStamp {
fn hash(&self) -> u64 {
((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.epoch)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.table_rev)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.theme)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.surface)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Closed failure set for `ThemeDraft.bake`, `ThemeBank.install`, `replace`, and `select`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeError {
TokCollision,
RampRange,
FaceMissing,
ContrastBelowFloor,
BankFull,
InvalidKey,
InvalidNamespace,
InvalidContrastFloor,
MissingTheme,
RevisionOverflow,
}
rt::shown_piece!(ThemeError);
impl std::fmt::Display for ThemeError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ThemeError::TokCollision => f.write_str("ThemeError.TokCollision"),
ThemeError::RampRange => f.write_str("ThemeError.RampRange"),
ThemeError::FaceMissing => f.write_str("ThemeError.FaceMissing"),
ThemeError::ContrastBelowFloor => f.write_str("ThemeError.ContrastBelowFloor"),
ThemeError::BankFull => f.write_str("ThemeError.BankFull"),
ThemeError::InvalidKey => f.write_str("ThemeError.InvalidKey"),
ThemeError::InvalidNamespace => f.write_str("ThemeError.InvalidNamespace"),
ThemeError::InvalidContrastFloor => f.write_str("ThemeError.InvalidContrastFloor"),
ThemeError::MissingTheme => f.write_str("ThemeError.MissingTheme"),
ThemeError::RevisionOverflow => f.write_str("ThemeError.RevisionOverflow"),
}
}
}

/// Mutable unbaked theme definition holding straight sRGB `0xRRGGBBAA` colors before
/// install-time validation and baking into an immutable `ThemeTable`.
/// Non-`Copy` (~2.7 KB); borrow or `move` rather than copying by value.
#[derive(Clone, Debug)]
pub struct ThemeDraft {
pub(crate) key: ThemeKey,
pub(crate) face_mask: u16,
pub(crate) srgb_colors: [u32; 512],
pub(crate) dims: [i32; 128],
pub(crate) faces: [FaceId; 16],
pub(crate) surfaces: [SurfaceRow; 9],
}

/// Immutable baked SoA runtime theme table (~2.7 KB, non-`Copy`).
/// `colors` stores linear premultiplied RGBA8 (`0xRRGGBBAA`), baked at install time.
/// Every lookup is bounded, O(1), and performs zero heap allocations.
#[derive(Clone, Debug)]
pub struct ThemeTable {
pub(crate) key: ThemeKey,
pub(crate) rev: u32,
pub(crate) face_mask: u16,
pub(crate) colors: [u32; 512],
pub(crate) dims: [i32; 128],
pub(crate) faces: [FaceId; 16],
pub(crate) surfaces: [SurfaceRow; 9],
}

/// Registry of validated, immutable `ThemeTable`s with a separate dense `keys` column so
/// `resolve_key` scans only 8 bytes per installed theme without touching table payloads.
#[derive(Clone, Debug)]
pub struct ThemeBank {
pub(crate) max_themes: u16,
pub(crate) epoch: u64,
pub(crate) active: Option<ThemeId>,
pub(crate) keys: Vec<ThemeKey>,
pub(crate) tables: Vec<ThemeTable>,
}

impl TokColor {
// --- TokColor / TokDim / Pt64 helpers ---
/// Whether `t` lies in the reserved kit role range (`0..256`).
#[inline]
pub fn is_kit(self) -> bool {
self.ix < KIT_COLOR_LIMIT
}
}

impl TokColor {
/// Whether `t` lies in the app extension range (`256..512`).
#[inline]
pub fn is_app(self) -> bool {
self.ix >= KIT_COLOR_LIMIT && (self.ix as u64) < THEME_COLOR_CAP
}
}

impl TokColor {
/// Whether `t` addresses a valid slot in `ThemeTable.colors` (`0..512`).
#[inline]
pub fn is_valid(self) -> bool {
(self.ix as u64) < THEME_COLOR_CAP
}
}

impl TokColor {
/// Maps a legacy `Tone` to its canonical kit `TokColor` (`Tone.Inherit` -> `TOK_SURFACE_BASE`).
#[inline]
pub fn from_tone(tone: Tone) -> TokColor {
TokColor { ix: tone.slot() as u16 }
}
}

impl TokColor {
/// Maps a legacy `Ink` to its canonical kit `TokColor` (`Ink.Title` -> `TOK_INK_TEXT`).
#[inline]
pub fn from_ink(ink: Ink) -> TokColor {
TokColor { ix: KIT_INK_BASE + ink.row() as u16 }
}
}

impl TokDim {
/// Whether `d` lies in the reserved kit dimension range (`0..64`).
#[inline]
pub fn is_kit(self) -> bool {
self.ix < KIT_DIM_LIMIT
}
}

impl TokDim {
/// Whether `d` lies in the app extension dimension range (`64..128`).
#[inline]
pub fn is_app(self) -> bool {
self.ix >= KIT_DIM_LIMIT && (self.ix as u64) < THEME_DIM_CAP
}
}

impl TokDim {
/// Whether `d` addresses a valid slot in `ThemeTable.dims` (`0..128`).
#[inline]
pub fn is_valid(self) -> bool {
(self.ix as u64) < THEME_DIM_CAP
}
}

impl Pt64 {
/// Zero points (`0` raw units).
#[inline]
pub fn zero() -> Pt64 {
Pt64 { raw: 0 }
}
}

impl Pt64 {
/// Wraps a raw signed 1/64 pt count.
#[inline]
pub fn from_raw(raw: i64) -> Pt64 {
Pt64 { raw }
}
}

impl Pt64 {
/// Converts a whole number of logical points to exact 1/64 pt units.
#[inline]
pub fn from_pt(pt: i32) -> Pt64 {
Pt64 { raw: pt as i64 * PT64_SCALE }
}
}

impl Pt64 {
/// Quantizes `pt` to the nearest 1/64 pt unit (half away from zero).
/// `NaN` maps to `0`; non-finite or oversized values saturate to the exact `i64` representable
/// bounds matching `ui.engine.units`.
pub fn from_f32(pt: f32) -> Pt64 {
if !(pt == pt) {
return Pt64 { raw: 0 };
}
let scaled: f64 = pt as f64 * 64.0;
let rounded: f64 = if scaled < 0.0 {
scaled - 0.5
} else {
scaled + 0.5
};
if rounded <= PT64_F64_MIN_BOUND {
Pt64 { raw: PT64_I64_MIN_SAT }
} else if rounded >= PT64_F64_MAX_BOUND {
Pt64 { raw: PT64_I64_MAX_SAT }
} else {
Pt64 { raw: rounded as i64 }
}
}
}

impl Pt64 {
/// Quantizes a finite `pt` to the nearest 1/64 pt unit, returning `.None` for `NaN`, `±Inf`,
/// or values outside the exact `i64` saturation range.
pub fn from_f32_checked(pt: f32) -> Option<Pt64> {
if !pt.is_finite() {
return None;
}
let scaled: f64 = pt as f64 * 64.0;
let rounded: f64 = if scaled < 0.0 {
scaled - 0.5
} else {
scaled + 0.5
};
if rounded <= PT64_F64_MIN_BOUND || rounded >= PT64_F64_MAX_BOUND {
return None;
}
Some(Pt64 { raw: rounded as i64 })
}
}

impl Pt64 {
/// Converts back to `f32` logical points.
#[inline]
pub fn to_f32(self) -> f32 {
self.raw as f32 / 64.0
}
}

impl Pt64 {
/// Converts back to `f64` logical points.
#[inline]
pub fn to_f64(self) -> f64 {
self.raw as f64 / 64.0
}
}

impl Pt64 {
/// Narrows `p.raw` to `i32` for `ThemeTable.dims` storage, failing closed on overflow.
#[inline]
pub fn to_i32_checked(self) -> Option<i32> {
if self.raw < i32::MIN as i64 || self.raw > i32::MAX as i64 {
return None;
}
Some(self.raw as i32)
}
}

impl Pt64 {
/// Narrows `p.raw` to `i32`, saturating at `std.i32.MIN` / `std.i32.MAX`.
#[inline]
pub fn to_i32_sat(self) -> i32 {
if self.raw < i32::MIN as i64 {
i32::MIN
} else if self.raw > i32::MAX as i64 {
i32::MAX
} else {
self.raw as i32
}
}
}

impl Surface {
// --- Surface & FontSlot ---
/// Dense table row index (`0..=8`) for `s`.
#[inline]
pub fn index(self) -> u64 {
match self {
Surface::Canvas => 0,
Surface::Rail => 1,
Surface::Sidebar => 2,
Surface::Topbar => 3,
Surface::Popover => 4,
Surface::Modal => 5,
Surface::Menu => 6,
Surface::Tooltip => 7,
Surface::Toast => 8,
}
}
}

impl Surface {
/// Converts a raw byte index (`0..=8`) back to its `Surface`, or `.None` if out of range.
pub fn from_index(ix: u8) -> Option<Surface> {
if ix as u64 >= THEME_SURFACE_COUNT {
return None;
}
Some(ALL_SURFACES[ix as u64 as usize])
}
}

impl FontSlot {
/// Dense slot index (`0..16`) for `slot`, or `.None` for `App(n)` with `n >= FONT_APP_SLOTS`.
#[inline]
pub fn index(self) -> Option<u64> {
match self {
FontSlot::Ui => Some(0),
FontSlot::Display => Some(1),
FontSlot::Mono => Some(2),
FontSlot::Numeric => Some(3),
FontSlot::Serif => Some(4),
FontSlot::App(n) => {
if n >= FONT_APP_SLOTS {
None
} else {
Some(KIT_FONT_COUNT + n as u64)
}
},
}
}
}

impl ThemeKey {
// --- ThemeKey ---
/// Packs `axes` into a `ThemeKey`, failing closed (`.None`) if any 4-bit axis exceeds `15`.
pub fn pack(axes: ThemeAxes) -> Option<ThemeKey> {
if axes.scheme > NIBBLE_MAX || axes.contrast > NIBBLE_MAX || axes.density > NIBBLE_MAX || axes.motion > NIBBLE_MAX || axes.platform > NIBBLE_MAX {
return None;
}
let bits: u64 = axes.brand as u64 | ((axes.scheme as u64) << 8) | ((axes.contrast as u64) << 12) | ((axes.density as u64) << 16) | ((axes.motion as u64) << 20) | ((axes.platform as u64) << 24);
Some(ThemeKey { bits })
}
}

impl ThemeKey {
/// Wraps raw `bits` into a `ThemeKey`, failing closed if any reserved bit (`28..=63`) is set.
#[inline]
pub fn from_bits(bits: u64) -> Option<ThemeKey> {
if (bits & THEME_KEY_MASK) != bits {
return None;
}
Some(ThemeKey { bits })
}
}

impl ThemeKey {
/// Wraps raw `bits` into a `ThemeKey`, clearing reserved bits `28..=63`.
#[inline]
pub fn from_bits_masked(bits: u64) -> ThemeKey {
ThemeKey { bits: bits & THEME_KEY_MASK }
}
}

impl ThemeKey {
/// Default all-zero key (`brand: 0, scheme: Dark, contrast: Standard, density: Default,
/// motion: Full, platform: Any`).
#[inline]
pub fn zero() -> ThemeKey {
ThemeKey { bits: 0 }
}
}

impl ThemeKey {
/// Key carrying only the dark/light `scheme` axis of `theme`.
#[inline]
pub fn from_theme(theme: Theme) -> ThemeKey {
let scheme: u64 = match theme {
Theme::Dark => SCHEME_DARK as u64,
Theme::Light => SCHEME_LIGHT as u64,
};
ThemeKey { bits: scheme << 8 }
}
}

impl ThemeKey {
/// Key carrying only the dark/light `scheme` axis of `spec`.
#[inline]
pub fn from_spec(spec: &ThemeSpec) -> ThemeKey {
let scheme: u64 = if spec.is_dark {
SCHEME_DARK as u64
} else {
SCHEME_LIGHT as u64
};
ThemeKey { bits: scheme << 8 }
}
}

impl ThemeKey {
/// Whether any reserved bit (`28..=63`) of `k` is non-zero.
#[inline]
pub fn has_reserved_bits(self) -> bool {
(self.bits & THEME_KEY_MASK) != self.bits
}
}

impl ThemeKey {
#[inline]
pub fn brand(self) -> u8 {
(self.bits & BRAND_MASK) as u8
}
}

impl ThemeKey {
#[inline]
pub fn scheme(self) -> u8 {
((self.bits >> 8) & NIBBLE_MASK) as u8
}
}

impl ThemeKey {
#[inline]
pub fn contrast(self) -> u8 {
((self.bits >> 12) & NIBBLE_MASK) as u8
}
}

impl ThemeKey {
#[inline]
pub fn density(self) -> u8 {
((self.bits >> 16) & NIBBLE_MASK) as u8
}
}

impl ThemeKey {
#[inline]
pub fn motion(self) -> u8 {
((self.bits >> 20) & NIBBLE_MASK) as u8
}
}

impl ThemeKey {
#[inline]
pub fn platform(self) -> u8 {
((self.bits >> 24) & NIBBLE_MASK) as u8
}
}

impl ThemeKey {
/// Unpacks all six axes of `k`, masking each field to its defined width.
pub fn unpack(self) -> ThemeAxes {
ThemeAxes { brand: self.brand(), scheme: self.scheme(), contrast: self.contrast(), density: self.density(), motion: self.motion(), platform: self.platform() }
}
}

impl ThemeKey {
/// Strict lexicographic similarity score for `ThemeBank.resolve_key`:
/// `scheme (64) > brand (32) > contrast (16) > platform (exact 8, PLATFORM_ANY 4) > motion (2) > density (1)`.
/// Maximum score is `123` on an exact match.
pub fn match_score(self, query: ThemeKey) -> u32 {
let mut score: u32 = 0;
if self.scheme() == query.scheme() {
score += SCORE_SCHEME;
}
if self.brand() == query.brand() {
score += SCORE_BRAND;
}
if self.contrast() == query.contrast() {
score += SCORE_CONTRAST;
}
let inst_plat = self.platform();
if inst_plat == query.platform() {
score += SCORE_PLATFORM_EXACT;
} else if inst_plat == PLATFORM_ANY {
score += SCORE_PLATFORM_ANY;
}
if self.motion() == query.motion() {
score += SCORE_MOTION;
}
if self.density() == query.density() {
score += SCORE_DENSITY;
}
score
}
}

impl SurfaceRow {
// --- SurfaceRow & TokNs & ContrastCheck & ThemeStamp ---
/// Identity remap mapping each of the five surface-scoped roles to itself on `Material.Opaque`.
#[inline]
pub fn identity() -> SurfaceRow {
IDENTITY_SURFACE
}
}

impl SurfaceRow {
/// Remaps the five surface-scoped role tokens through `row`; all other tokens (including app
/// extensions) pass through unchanged.
#[inline]
pub fn remap(self, tok: TokColor) -> TokColor {
if tok.ix == TOK_SURFACE_BASE.ix {
self.fill
} else if tok.ix == TOK_INK_TEXT.ix {
self.ink
} else if tok.ix == TOK_BORDER.ix {
self.border
} else if tok.ix == TOK_HOVER.ix {
self.hover
} else if tok.ix == TOK_SURFACE_SELECTED.ix {
self.selection
} else {
tok
}
}
}

impl TokNs {
/// Resolves an offset within `ns`'s color claim, returning `.None` if out of range.
pub fn color(&self, offset: u16) -> Option<TokColor> {
if offset >= self.color_len {
return None;
}
let ix: u64 = self.color_base as u64 + offset as u64;
if ix >= THEME_COLOR_CAP {
return None;
}
Some(TokColor { ix: ix as u16 })
}
}

impl TokNs {
/// Resolves an offset within `ns`'s dimension claim, returning `.None` if out of range.
pub fn dim(&self, offset: u16) -> Option<TokDim> {
if offset >= self.dim_len {
return None;
}
let ix: u64 = self.dim_base as u64 + offset as u64;
if ix >= THEME_DIM_CAP {
return None;
}
Some(TokDim { ix: ix as u16 })
}
}

impl ContrastCheck {
/// Builds a `ContrastCheck` requiring WCAG 2.1 AA normal-text contrast (`>= 4.5:1`).
#[inline]
pub fn aa(fg: TokColor, bg: TokColor, surface: Surface) -> ContrastCheck {
ContrastCheck { fg, bg, surface, min_ratio: CONTRAST_FLOOR_AA }
}
}

impl ContrastCheck {
/// Builds a `ContrastCheck` requiring WCAG 2.1 AA large-text/UI contrast (`>= 3.0:1`).
#[inline]
pub fn aa_large(fg: TokColor, bg: TokColor, surface: Surface) -> ContrastCheck {
ContrastCheck { fg, bg, surface, min_ratio: CONTRAST_FLOOR_AA_LARGE }
}
}

impl ContrastCheck {
/// Builds a `ContrastCheck` requiring WCAG 2.1 AAA normal-text contrast (`>= 7.0:1`).
#[inline]
pub fn aaa(fg: TokColor, bg: TokColor, surface: Surface) -> ContrastCheck {
ContrastCheck { fg, bg, surface, min_ratio: CONTRAST_FLOOR_AAA }
}
}

/// Standard eight-ink contrast checks on `Surface.Canvas`, matching `theme_tests.LEAST`
/// (`Text 7.0`, `Quiet/Link 4.5`, `Ok/Warn/Danger 4.3`, `Accent 3.5`, `Faint 3.0`).
pub fn kit_contrast_checks() -> [ContrastCheck; 8] {
[ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 7.0 }, ContrastCheck { fg: TOK_INK_QUIET, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 4.5 }, ContrastCheck { fg: TOK_INK_FAINT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 3.0 }, ContrastCheck { fg: TOK_INK_ACCENT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 3.5 }, ContrastCheck { fg: TOK_INK_LINK, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 4.5 }, ContrastCheck { fg: TOK_INK_OK, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 4.3 }, ContrastCheck { fg: TOK_INK_WARN, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 4.3 }, ContrastCheck { fg: TOK_INK_DANGER, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 4.3 }]
}

/// Returns a `(TOK_INK_TEXT, TOK_SURFACE_BASE)` contrast check for every `Surface` so any
/// per-surface `SurfaceRow` remap that drops below `min_ratio` is rejected at install time.
pub fn surface_ink_checks(min_ratio: f64) -> [ContrastCheck; 9] {
[ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Rail, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Sidebar, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Topbar, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Popover, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Modal, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Menu, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Tooltip, min_ratio }, ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Toast, min_ratio }]
}

impl ThemeStamp {
/// Returns `s` with its `surface` updated for a nested scope without querying `ThemeBank`.
#[inline]
pub fn with_surface(self, surface: Surface) -> ThemeStamp {
ThemeStamp { surface, ..self }
}
}

// --- Color baking & WCAG contrast helpers ---
pub(crate) fn unit_f64_to_u8(x: f64) -> u32 {
if !(x > 0.0) {
0
} else if x >= 1.0 {
255
} else {
(x * 255.0 + 0.5) as u32
}
}

pub(crate) fn pack_srgb_rgba(rgb: u32, alpha: u8) -> u32 {
((rgb & RGB_MASK) << 8) | alpha as u32
}

/// Converts a packed `0xRRGGBB` sRGB color and linear coverage `alpha` (`0..=255`) into
/// packed linear premultiplied RGBA8 (`0xRRGGBBAA`). RGB channels are linearized before
/// multiplying by `alpha / 255.0`; `alpha` itself stays linear coverage (not gamma-decoded).
/// Bits above bit 23 of `rgb` are ignored.
pub fn pack_linear_premul(rgb: u32, alpha: u8) -> u32 {
let a: u32 = alpha as u32;
if a == 0 {
return 0;
}
let af: f64 = a as f64 / 255.0;
let r: u32 = unit_f64_to_u8(linearize_srgb_channel(rgb, 16) * af);
let g: u32 = unit_f64_to_u8(linearize_srgb_channel(rgb, 8) * af);
let b: u32 = unit_f64_to_u8(linearize_srgb_channel(rgb, 0) * af);
(r << 24) | (g << 16) | (b << 8) | a
}

/// Converts a packed straight sRGB `0xRRGGBBAA` word into linear premultiplied `0xRRGGBBAA`.
#[inline]
pub fn pack_linear_premul_rgba8(srgb_rgba: u32) -> u32 {
pack_linear_premul(srgb_rgba >> 8, (srgb_rgba & 255) as u8)
}

pub(crate) fn luminance_contrast(la: f64, lb: f64) -> f64 {
if la >= lb {
(la + 0.05) / (lb + 0.05)
} else {
(lb + 0.05) / (la + 0.05)
}
}

/// Exact worst-case WCAG 2.1 contrast ratio in `f64` for straight sRGB `0xRRGGBBAA` `fg` over
/// `bg`. When both are opaque, delegates directly to `contrast_ratio_f64`. When `fg` is
/// translucent over opaque `bg`, composites `fg` over `bg` in linear luminance. When `bg` is
/// translucent, returns the exact minimum contrast across all opaque backdrops in `[0.0, 1.0]`.
pub(crate) fn contrast_ratio_rgba_f64(fg_rgba: u32, bg_rgba: u32) -> f64 {
let fg_rgb: u32 = fg_rgba >> 8;
let bg_rgb: u32 = bg_rgba >> 8;
let fg_a: u32 = fg_rgba & 255;
let bg_a: u32 = bg_rgba & 255;
if fg_a == 255 && bg_a == 255 {
return contrast_ratio_f64(fg_rgb, bg_rgb);
}
let l_fg: f64 = relative_luminance_f64(fg_rgb);
let l_bg: f64 = relative_luminance_f64(bg_rgb);
let af: f64 = fg_a as f64 / 255.0;
if bg_a == 255 {
let comp_fg: f64 = af * l_fg + (1.0 - af) * l_bg;
return luminance_contrast(comp_fg, l_bg);
}
let ab: f64 = bg_a as f64 / 255.0;
let bg0: f64 = ab * l_bg;
let bg1: f64 = bg0 + (1.0 - ab);
if l_fg >= bg0 && l_fg <= bg1 {
return 1.0;
}
let fg0: f64 = af * l_fg + (1.0 - af) * bg0;
let fg1: f64 = af * l_fg + (1.0 - af) * bg1;
let c0: f64 = luminance_contrast(fg0, bg0);
let c1: f64 = luminance_contrast(fg1, bg1);
if c0 < c1 {
c0
} else {
c1
}
}

impl ThemeDraft {
// --- ThemeDraft ---
/// Creates a blank `ThemeDraft` with all colors/dims zeroed, identity `SurfaceRow`s, and no
/// font slots populated (call `set_face(FontSlot.Ui, ...)` before `install` or `bake`).
pub fn new(key: ThemeKey) -> ThemeDraft {
ThemeDraft { key, face_mask: 0, srgb_colors: [0u32; 512], dims: [0i32; 128], faces: [FaceId { ix: 0 }; 16], surfaces: [IDENTITY_SURFACE; 9] }
}
}

impl ThemeDraft {
/// Seeds a `ThemeDraft` from an existing `ThemeSpec` and the design scale constants in
/// `spec.blood`. Populates the five kit font slots (`Ui..=Serif`) with `FaceId { ix: 0 }`.
pub fn from_spec(key: ThemeKey, spec: &ThemeSpec) -> ThemeDraft {
let mut colors: [u32; 512] = [0u32; 512];
for i in 0u64..5 {
colors[i as usize] = pack_srgb_rgba(spec.tones[i as usize], 255);
}
for i in 0u64..8 {
colors[(KIT_INK_BASE as u64 + i) as usize] = pack_srgb_rgba(spec.inks[i as usize], 255);
}
colors[TOK_BORDER.ix as u64 as usize] = pack_srgb_rgba(spec.border_rgb, unit_f64_to_u8(spec.border_alpha as f64) as u8);
colors[TOK_FOCUS.ix as u64 as usize] = pack_srgb_rgba(spec.focus_rgb, 255);
colors[TOK_HOVER.ix as u64 as usize] = pack_srgb_rgba(spec.tones[2], 255);
let mut dims: [i32; 128] = [0i32; 128];
dims[TOK_DIM_SPACE_XS.ix as u64 as usize] = Pt64::from_f32(SPACE_XS).to_i32_sat();
dims[TOK_DIM_SPACE_SM.ix as u64 as usize] = Pt64::from_f32(SPACE_SM).to_i32_sat();
dims[TOK_DIM_SPACE_MD.ix as u64 as usize] = Pt64::from_f32(SPACE_MD).to_i32_sat();
dims[TOK_DIM_SPACE_LG.ix as u64 as usize] = Pt64::from_f32(SPACE_LG).to_i32_sat();
dims[TOK_DIM_SPACE_XL.ix as u64 as usize] = Pt64::from_f32(SPACE_XL).to_i32_sat();
dims[TOK_DIM_SPACE_2XL.ix as u64 as usize] = Pt64::from_f32(SPACE_2XL).to_i32_sat();
dims[TOK_DIM_RADIUS_NONE.ix as u64 as usize] = Pt64::from_f32(RADIUS_NONE).to_i32_sat();
dims[TOK_DIM_RADIUS_SM.ix as u64 as usize] = Pt64::from_f32(RADIUS_SM).to_i32_sat();
dims[TOK_DIM_RADIUS_MD.ix as u64 as usize] = Pt64::from_f32(RADIUS_MD).to_i32_sat();
dims[TOK_DIM_RADIUS_LG.ix as u64 as usize] = Pt64::from_f32(RADIUS_LG).to_i32_sat();
dims[TOK_DIM_RADIUS_XL.ix as u64 as usize] = Pt64::from_f32(RADIUS_XL).to_i32_sat();
dims[TOK_DIM_BORDER_HAIRLINE.ix as u64 as usize] = Pt64::from_f32(BORDER_HAIRLINE).to_i32_sat();
dims[TOK_DIM_BORDER_FOCUS.ix as u64 as usize] = Pt64::from_f32(BORDER_FOCUS).to_i32_sat();
ThemeDraft { key, face_mask: KIT_FACE_MASK, srgb_colors: colors, dims, faces: [FaceId { ix: 0 }; 16], surfaces: [IDENTITY_SURFACE; 9] }
}
}

impl ThemeDraft {
/// Replaces the `ThemeKey` on `d`.
pub fn set_key(&mut self, key: ThemeKey) {
self.key = key;
}
}

impl ThemeDraft {
/// Writes a straight sRGB `0xRRGGBBAA` color. Returns `false` if `tok` is out of range.
pub fn set_color_rgba(&mut self, tok: TokColor, srgb_rgba: u32) -> bool {
if !tok.is_valid() {
return false;
}
self.srgb_colors[tok.ix as u64 as usize] = srgb_rgba;
true
}
}

impl ThemeDraft {
/// Writes an opaque `0xRRGGBB` sRGB color (bits above bit 23 ignored). Returns `false` if
/// `tok` is out of range.
pub fn set_color_rgb(&mut self, tok: TokColor, rgb: u32) -> bool {
if !tok.is_valid() {
return false;
}
self.srgb_colors[tok.ix as u64 as usize] = pack_srgb_rgba(rgb, 255);
true
}
}

impl ThemeDraft {
/// Writes a `0xRRGGBB` sRGB color with linear coverage `alpha` (`0..=255`). Returns `false`
/// if `tok` is out of range.
pub fn set_color_rgb_alpha(&mut self, tok: TokColor, rgb: u32, alpha: u8) -> bool {
if !tok.is_valid() {
return false;
}
self.srgb_colors[tok.ix as u64 as usize] = pack_srgb_rgba(rgb, alpha);
true
}
}

impl ThemeDraft {
/// Writes a `Pt64` dimension. Returns `false` if `tok` is out of range or `q` overflows `i32`.
pub fn set_dim(&mut self, tok: TokDim, q: Pt64) -> bool {
if !tok.is_valid() {
return false;
}
let Some(narrow) = q.to_i32_checked() else {
return false;
};
self.dims[tok.ix as u64 as usize] = narrow;
true
}
}

impl ThemeDraft {
/// Quantizes and writes a finite logical-point dimension. Returns `false` if `tok` is out of
/// range, `pt` is non-finite, or the 1/64 pt value overflows `i32`.
pub fn set_dim_pt(&mut self, tok: TokDim, pt: f32) -> bool {
let Some(q) = Pt64::from_f32_checked(pt) else {
return false;
};
self.set_dim(tok, q)
}
}

impl ThemeDraft {
/// Assigns `face` to `slot`. Returns `false` if `slot` is `App(n)` with `n >= FONT_APP_SLOTS`.
pub fn set_face(&mut self, slot: FontSlot, face: FaceId) -> bool {
let Some(ix) = slot.index() else {
return false;
};
self.faces[ix as usize] = face;
self.face_mask = self.face_mask | (1u16 << ix as u16);
true
}
}

impl ThemeDraft {
/// Sets the `SurfaceRow` for `surface`. Row token indices are validated on `bake`/`install`.
pub fn set_surface(&mut self, surface: Surface, row: SurfaceRow) {
self.surfaces[surface.index() as usize] = row;
}
}

impl ThemeDraft {
/// Validates and bakes `d` into an immutable `ThemeTable` with `rev == 1`.
pub fn bake(&self, ns: &[TokNs], checks: &[ContrastCheck]) -> Result<ThemeTable, ThemeError> {
validate_and_bake(self, 1, ns, checks)
}
}

// --- Validation & baking ---
pub(crate) fn ranges_overlap(a_base: u16, a_len: u16, b_base: u16, b_len: u16) -> bool {
if a_len == 0 || b_len == 0 {
return false;
}
let a0: u64 = a_base as u64;
let a1: u64 = a0 + a_len as u64;
let b0: u64 = b_base as u64;
let b1: u64 = b0 + b_len as u64;
a0 < b1 && b0 < a1
}

pub(crate) fn validate_namespaces(ns: &[TokNs]) -> Result<(), ThemeError> {
let n = ns.len() as u64;
for i in 0..n {
if ns[i as usize].name.is_empty() {
return Err(ThemeError::InvalidNamespace);
}
if ns[i as usize].color_len > 0 {
if ns[i as usize].color_base < KIT_COLOR_LIMIT {
return Err(ThemeError::TokCollision);
}
if ns[i as usize].color_base as u64 + ns[i as usize].color_len as u64 > THEME_COLOR_CAP {
return Err(ThemeError::RampRange);
}
}
if ns[i as usize].dim_len > 0 {
if ns[i as usize].dim_base < KIT_DIM_LIMIT {
return Err(ThemeError::TokCollision);
}
if ns[i as usize].dim_base as u64 + ns[i as usize].dim_len as u64 > THEME_DIM_CAP {
return Err(ThemeError::RampRange);
}
}
for j in (i + 1)..n {
if ns[i as usize].name == ns[j as usize].name {
return Err(ThemeError::TokCollision);
}
if ranges_overlap(ns[i as usize].color_base, ns[i as usize].color_len, ns[j as usize].color_base, ns[j as usize].color_len) {
return Err(ThemeError::TokCollision);
}
if ranges_overlap(ns[i as usize].dim_base, ns[i as usize].dim_len, ns[j as usize].dim_base, ns[j as usize].dim_len) {
return Err(ThemeError::TokCollision);
}
}
}
Ok(())
}

pub(crate) fn validate_surfaces(surfaces: [SurfaceRow; 9]) -> Result<(), ThemeError> {
for i in 0..THEME_SURFACE_COUNT {
let row = surfaces[i as usize];
if !row.fill.is_valid() || !row.ink.is_valid() || !row.border.is_valid() || !row.hover.is_valid() || !row.selection.is_valid() {
return Err(ThemeError::RampRange);
}
}
Ok(())
}

pub(crate) fn validate_contrast(d: &ThemeDraft, checks: &[ContrastCheck]) -> Result<(), ThemeError> {
for &c in checks.iter() {
if !c.min_ratio.is_finite() || c.min_ratio < 1.0 || c.min_ratio > 21.0 {
return Err(ThemeError::InvalidContrastFloor);
}
if !c.fg.is_valid() || !c.bg.is_valid() {
return Err(ThemeError::RampRange);
}
let row = d.surfaces[c.surface.index() as usize];
let fg_tok = row.remap(c.fg);
let bg_tok = row.remap(c.bg);
if !fg_tok.is_valid() || !bg_tok.is_valid() {
return Err(ThemeError::RampRange);
}
let ratio = contrast_ratio_rgba_f64(d.srgb_colors[fg_tok.ix as u64 as usize], d.srgb_colors[bg_tok.ix as u64 as usize]);
if ratio < c.min_ratio {
return Err(ThemeError::ContrastBelowFloor);
}
}
Ok(())
}

pub(crate) fn validate_and_bake(d: &ThemeDraft, rev: u32, ns: &[TokNs], checks: &[ContrastCheck]) -> Result<ThemeTable, ThemeError> {
if d.key.has_reserved_bits() {
return Err(ThemeError::InvalidKey);
}
validate_namespaces(ns)?;
validate_surfaces(d.surfaces)?;
if (d.face_mask & UI_FACE_BIT) == 0 {
return Err(ThemeError::FaceMissing);
}
validate_contrast(d, checks)?;
let mut baked: [u32; 512] = [0u32; 512];
for i in 0..THEME_COLOR_CAP {
baked[i as usize] = pack_linear_premul_rgba8(d.srgb_colors[i as usize]);
}
Ok(ThemeTable { key: d.key, rev, face_mask: d.face_mask, colors: baked, dims: d.dims, faces: d.faces, surfaces: d.surfaces })
}

impl ThemeTable {
// --- ThemeTable read-only lookups (O(1), bounded, zero heap allocs) ---
/// Returns the `ThemeKey` identifying this table's axes.
#[inline]
pub fn key(&self) -> ThemeKey {
self.key
}
}

impl ThemeTable {
/// Returns this table's monotonic revision (`1` on first install, incremented on `replace`).
#[inline]
pub fn rev(&self) -> u32 {
self.rev
}
}

impl ThemeTable {
/// Returns the `SurfaceRow` for `surface`.
#[inline]
pub fn surface(&self, surface: Surface) -> SurfaceRow {
self.surfaces[surface.index() as usize]
}
}

impl ThemeTable {
/// Resolves `tok` on `surface` (applying `SurfaceRow.remap`), returning the baked linear
/// premultiplied RGBA8 `0xRRGGBBAA` word, or `.None` if out of range.
#[inline]
pub fn color(&self, tok: TokColor, surface: Surface) -> Option<u32> {
let mapped = self.surfaces[surface.index() as usize].remap(tok);
let ix = mapped.ix as u64;
if ix >= THEME_COLOR_CAP {
return None;
}
Some(self.colors[ix as usize])
}
}

impl ThemeTable {
/// Reads `tok` directly without surface remapping, returning linear premultiplied RGBA8
/// `0xRRGGBBAA`, or `.None` if out of range.
#[inline]
pub fn raw_color(&self, tok: TokColor) -> Option<u32> {
let ix = tok.ix as u64;
if ix >= THEME_COLOR_CAP {
return None;
}
Some(self.colors[ix as usize])
}
}

impl ThemeTable {
/// Reads `tok` as a `Pt64` (1/64 pt), or `.None` if out of range.
#[inline]
pub fn dim(&self, tok: TokDim) -> Option<Pt64> {
let ix = tok.ix as u64;
if ix >= THEME_DIM_CAP {
return None;
}
Some(Pt64 { raw: self.dims[ix as usize] as i64 })
}
}

impl ThemeTable {
/// Resolves `slot` to its registered `FaceId`, or `.None` if `slot` is out of range or unset.
#[inline]
pub fn face(&self, slot: FontSlot) -> Option<FaceId> {
let Some(ix) = slot.index() else {
return None;
};
if (self.face_mask & (1u16 << ix as u16)) == 0 {
return None;
}
Some(self.faces[ix as usize])
}
}

impl ThemeBank {
// --- ThemeBank ---
/// Creates an empty `ThemeBank` with capacity `DEFAULT_BANK_CAP` (`64`). Allocates nothing
/// until the first theme is installed.
pub fn new() -> ThemeBank {
ThemeBank::with_capacity(DEFAULT_BANK_CAP)
}
}

impl ThemeBank {
/// Creates an empty `ThemeBank` accepting at most `max_themes` installed tables.
pub fn with_capacity(max_themes: u16) -> ThemeBank {
ThemeBank { max_themes, epoch: 0, active: None, keys: Vec::new(), tables: Vec::new() }
}
}

impl ThemeBank {
/// Number of installed themes.
#[inline]
pub fn len(&self) -> u64 {
self.tables.len() as u64
}
}

impl ThemeBank {
/// Whether no themes are installed.
#[inline]
pub fn is_empty(&self) -> bool {
self.tables.is_empty()
}
}

impl ThemeBank {
/// Maximum number of themes this bank will hold.
#[inline]
pub fn capacity(&self) -> u16 {
self.max_themes
}
}

impl ThemeBank {
/// Monotonic active-theme epoch, starting at `0` and incremented on every active swap or
/// in-place replacement of the active theme.
#[inline]
pub fn epoch(&self) -> u64 {
self.epoch
}
}

impl ThemeBank {
/// Currently selected `ThemeId`, if any.
#[inline]
pub fn active(&self) -> Option<ThemeId> {
self.active
}
}

impl ThemeBank {
/// Validates and bakes `draft`, appending it to `b` and returning its `ThemeId`.
/// Cold path (may allocate). Leaves `b` unchanged on any failure; does not alter `active` or
/// `epoch`.
pub fn install(&mut self, draft: &ThemeDraft, ns: &[TokNs], checks: &[ContrastCheck]) -> Result<ThemeId, ThemeError> {
let count = self.tables.len() as u64;
if count >= self.max_themes as u64 {
return Err(ThemeError::BankFull);
}
let table = validate_and_bake(draft, 1, ns, checks)?;
let key = table.key;
self.keys.push(key);
self.tables.push(table);
Ok(ThemeId { ix: count as u16 })
}
}

impl ThemeBank {
/// Validates and bakes `draft` in place of the existing theme at `id`, incrementing that
/// table's `rev`. Also bumps `b.epoch` when `id` is currently active. Returns the updated
/// `ThemeStamp` for `Surface.Canvas`. Leaves `b` unchanged on failure.
pub fn replace(&mut self, id: ThemeId, draft: &ThemeDraft, ns: &[TokNs], checks: &[ContrastCheck]) -> Result<ThemeStamp, ThemeError> {
let idx = id.ix as u64;
if idx >= self.tables.len() as u64 {
return Err(ThemeError::MissingTheme);
}
let old_rev = self.tables[idx as usize].rev;
if old_rev == u32::MAX {
return Err(ThemeError::RevisionOverflow);
}
let is_active = if let Some(cur) = self.active {
cur.ix == id.ix
} else {
false
};
if is_active && self.epoch == u64::MAX {
return Err(ThemeError::RevisionOverflow);
}
let next_rev = old_rev + 1;
let table = validate_and_bake(draft, next_rev, ns, checks)?;
self.keys[idx as usize] = table.key;
self.tables[idx as usize] = table;
if is_active {
self.epoch += 1;
}
Ok(ThemeStamp { epoch: self.epoch, table_rev: next_rev, theme: id, surface: Surface::Canvas })
}
}

impl ThemeBank {
/// Selects `id` as the active theme and returns its `ThemeStamp` on `Surface.Canvas`.
/// Selecting the already-active theme is a no-op and preserves `epoch`.
pub fn select(&mut self, id: ThemeId) -> Result<ThemeStamp, ThemeError> {
let idx = id.ix as u64;
if idx >= self.tables.len() as u64 {
return Err(ThemeError::MissingTheme);
}
let rev = self.tables[idx as usize].rev;
let already = if let Some(cur) = self.active {
cur.ix == id.ix
} else {
false
};
if !already {
if self.epoch == u64::MAX {
return Err(ThemeError::RevisionOverflow);
}
self.active = Some(id);
self.epoch += 1;
}
Ok(ThemeStamp { epoch: self.epoch, table_rev: rev, theme: id, surface: Surface::Canvas })
}
}

impl ThemeBank {
/// Returns the `ThemeStamp` for a specific installed theme and `surface`, or `.None` if `id`
/// is out of range.
#[inline]
pub fn stamp_for(&self, id: ThemeId, surface: Surface) -> Option<ThemeStamp> {
let idx = id.ix as u64;
if idx >= self.tables.len() as u64 {
return None;
}
Some(ThemeStamp { epoch: self.epoch, table_rev: self.tables[idx as usize].rev, theme: id, surface })
}
}

impl ThemeBank {
/// Returns the `ThemeStamp` for the active theme on `surface`, or `.None` if none is selected.
#[inline]
pub fn active_stamp(&self, surface: Surface) -> Option<ThemeStamp> {
let Some(id) = self.active else {
return None;
};
self.stamp_for(id, surface)
}
}

impl ThemeBank {
/// Borrows the immutable `ThemeTable` at `id`, or `.None` if out of range.
#[inline]
pub fn table(&self, id: ThemeId) -> Option<&ThemeTable> {
self.tables.get(id.ix as u64 as usize)
}
}

impl ThemeBank {
/// Borrows the currently active `ThemeTable`, or `.None` if none is selected.
#[inline]
pub fn active_table(&self) -> Option<&ThemeTable> {
let Some(id) = self.active else {
return None;
};
self.tables.get(id.ix as u64 as usize)
}
}

impl ThemeBank {
/// Finds the first installed theme whose `ThemeKey` equals `query` exactly.
/// Returns `.None` if `query` has reserved bits set or no theme matches.
pub fn resolve_exact(&self, query: ThemeKey) -> Option<ThemeId> {
if query.has_reserved_bits() {
return None;
}
let n = self.keys.len() as u64;
for i in 0..n {
if self.keys[i as usize].bits == query.bits {
return Some(ThemeId { ix: i as u16 });
}
}
None
}
}

impl ThemeBank {
/// Finds the best-matching installed theme for `query` using `ThemeKey.match_score`, breaking
/// ties by lowest `ThemeId.ix`. Scans only the packed 8-byte `keys` column with zero heap
/// allocations. Returns `.None` if the bank is empty or `query` has reserved bits set.
pub fn resolve_key(&self, query: ThemeKey) -> Option<ThemeId> {
let n = self.keys.len() as u64;
if n == 0 || query.has_reserved_bits() {
return None;
}
let mut best_ix: u64 = 0;
let mut best_score: u32 = ThemeKey::match_score(self.keys[0], query);
for i in 1..n {
let s = ThemeKey::match_score(self.keys[i as usize], query);
if s > best_score {
best_score = s;
best_ix = i;
}
}
Some(ThemeId { ix: best_ix as u16 })
}
}

impl ThemeBank {
/// Direct O(1) color lookup on `id` and `surface`, returning `.None` if either `id` or the
/// remapped token is out of range.
#[inline]
pub fn color(&self, id: ThemeId, tok: TokColor, surface: Surface) -> Option<u32> {
let idx = id.ix as u64;
if idx >= self.tables.len() as u64 {
return None;
}
self.tables[idx as usize].color(tok, surface)
}
}

impl ThemeBank {
/// Direct O(1) dimension lookup on `id`, returning `.None` if `id` or `tok` is out of range.
#[inline]
pub fn dim(&self, id: ThemeId, tok: TokDim) -> Option<Pt64> {
let idx = id.ix as u64;
if idx >= self.tables.len() as u64 {
return None;
}
self.tables[idx as usize].dim(tok)
}
}

impl ThemeBank {
/// Direct O(1) font-face lookup on `id`, returning `.None` if `id` or `slot` is out of range
/// or unset.
#[inline]
pub fn face(&self, id: ThemeId, slot: FontSlot) -> Option<FaceId> {
let idx = id.ix as u64;
if idx >= self.tables.len() as u64 {
return None;
}
self.tables[idx as usize].face(slot)
}
}
