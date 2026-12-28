//! `pkg/ui_tokens/spec.blood`.
use crate::*;

pub(crate) const RGB_MASK: u32 = 0x00ff_ffff;

/// Runtime theme palette using packed `0xRRGGBB` sRGB entries.
/// Non-`Copy` at 68 bytes (above the 64-byte `large_copy_struct` limit, matching `ui.Box`); parameters borrow by default.
/// - `tones`: indexed by `Tone.slot()` (`0=Sunken, 1=Base, 2=Raised, 3=Overlay, 4=Selected`).
/// - `inks`: indexed by `Ink.row()` (`0=Text, 1=Quiet, 2=Faint, 3=Accent, 4=Link, 5=Ok, 6=Warn, 7=Danger`).
/// - `border_alpha`: border opacity in `0.0..=1.0`.
#[derive(Clone, Debug)]
pub struct ThemeSpec {
pub tones: [u32; 5],
pub inks: [u32; 8],
pub is_dark: bool,
pub border_rgb: u32,
pub border_alpha: f32,
pub focus_rgb: u32,
}

/// Spacing scale in logical points (or host-defined layout units).
pub const SPACE_XS: f32 = 4.0;

pub const SPACE_SM: f32 = 8.0;

pub const SPACE_MD: f32 = 12.0;

pub const SPACE_LG: f32 = 16.0;

pub const SPACE_XL: f32 = 24.0;

pub const SPACE_2XL: f32 = 32.0;

/// Corner-radius scale in logical points.
pub const RADIUS_NONE: f32 = 0.0;

pub const RADIUS_SM: f32 = 4.0;

pub const RADIUS_MD: f32 = 6.0;

pub const RADIUS_LG: f32 = 8.0;

pub const RADIUS_XL: f32 = 12.0;

/// Stroke-width scale for hairlines and keyboard focus rings, in logical points.
pub const BORDER_HAIRLINE: f32 = 1.0;

pub const BORDER_FOCUS: f32 = 2.0;

pub(crate) fn theme_spec_from_rows(tone_rows: [ToneRow; 5], ink_rows: [InkRow; 8], is_dark: bool, border_rgb: u32, border_alpha: f32) -> ThemeSpec {
ThemeSpec { tones: [tone_rows[0].rgb, tone_rows[1].rgb, tone_rows[2].rgb, tone_rows[3].rgb, tone_rows[4].rgb], inks: [ink_rows[0].rgb, ink_rows[1].rgb, ink_rows[2].rgb, ink_rows[3].rgb, ink_rows[4].rgb, ink_rows[5].rgb, ink_rows[6].rgb, ink_rows[7].rgb], is_dark, border_rgb, border_alpha, focus_rgb: ink_rows[3].rgb }
}

impl ThemeSpec {
/// The default dark theme, reading every RGB directly from `DARK_TONES` and `DARK_INKS`.
pub fn dark() -> ThemeSpec {
theme_spec_from_rows(DARK_TONES, DARK_INKS, true, 0xffffff, 0.12)
}
}

impl ThemeSpec {
/// The default light theme, reading every RGB directly from `LIGHT_TONES` and `LIGHT_INKS`.
pub fn light() -> ThemeSpec {
theme_spec_from_rows(LIGHT_TONES, LIGHT_INKS, false, 0x000000, 0.12)
}
}

impl ThemeSpec {
/// Pure zero-chroma neutral charcoal ramp (`R == G == B` for all five surfaces and grey inks).
/// Every non-`Faint` ink meets WCAG AA (`>= 4.5:1`) on `Base` and `Raised`; `Faint` meets AA
/// large/UI (`>= 3.0:1`) on every surface.
pub fn neutral_dark() -> ThemeSpec {
ThemeSpec { tones: [0x0c0c0c, 0x111111, 0x161616, 0x1d1d1d, 0x262626], inks: [0xe7e7e7, 0xa0a0a0, 0x767676, 0xd46a64, 0x9cb8d4, 0x8fbe94, 0xd4b27a, 0xe0918b], is_dark: true, border_rgb: 0xffffff, border_alpha: 0.12, focus_rgb: 0xd46a64 }
}
}

impl ThemeSpec {
/// High-contrast dark theme over deep black surfaces with stronger border opacity and inks
/// that meet WCAG AAA (`>= 7.0:1`) on `Base` and `Raised`.
pub fn high_contrast_dark() -> ThemeSpec {
ThemeSpec { tones: [0x000000, 0x0a0a0a, 0x141414, 0x1f1f1f, 0x2b2b2b], inks: [0xffffff, 0xd4d4d4, 0xa6a6a6, 0xff7b72, 0x79c0ff, 0x56d364, 0xe3b341, 0xffa198], is_dark: true, border_rgb: 0xffffff, border_alpha: 0.50, focus_rgb: 0xff7b72 }
}
}

impl ThemeSpec {
/// Returns the built-in `ThemeSpec` matching `t`.
pub fn from_theme(t: Theme) -> ThemeSpec {
match t {
Theme::Dark => ThemeSpec::dark(),
Theme::Light => ThemeSpec::light(),
}
}
}

impl Theme {
/// Returns the built-in `ThemeSpec` for `t`.
pub fn spec(self) -> ThemeSpec {
ThemeSpec::from_theme(self)
}
}

impl ThemeSpec {
/// Packed `0xRRGGBB` surface colour for `tone`. `Tone.Inherit` resolves to `Tone.Base`.
pub fn tone_rgb(&self, tone: Tone) -> u32 {
self.tones[tone.slot() as usize]
}
}

impl ThemeSpec {
/// Packed `0xRRGGBB` ink colour for `ink`. `Ink.Title` resolves to `Ink.Text`, and
/// `Ink.Code { tok }` resolves to the ink returned by `Tok.ink`.
pub fn ink_rgb(&self, ink: Ink) -> u32 {
self.inks[ink.row() as usize]
}
}

pub(crate) fn theme_spec_copy(s: &ThemeSpec) -> ThemeSpec {
ThemeSpec { tones: s.tones, inks: s.inks, is_dark: s.is_dark, border_rgb: s.border_rgb, border_alpha: s.border_alpha, focus_rgb: s.focus_rgb }
}

impl ThemeSpec {
/// Returns a copy of `s` with `tone`'s slot set to `rgb` (`Tone.Inherit` updates `Tone.Base`;
/// bits above bit 23 are ignored).
pub fn with_tone(&self, tone: Tone, rgb: u32) -> ThemeSpec {
let mut tones: [u32; 5] = self.tones;
tones[tone.slot() as usize] = rgb & RGB_MASK;
ThemeSpec { tones, ..theme_spec_copy(self) }
}
}

impl ThemeSpec {
/// Returns a copy of `s` with `ink`'s slot set to `rgb` (`Ink.Title` updates `Ink.Text`;
/// `Ink.Code { tok }` updates `Tok.ink`; bits above bit 23 are ignored). Does not modify `focus_rgb`.
pub fn with_ink(&self, ink: Ink, rgb: u32) -> ThemeSpec {
let mut inks: [u32; 8] = self.inks;
inks[ink.row() as usize] = rgb & RGB_MASK;
ThemeSpec { inks, ..theme_spec_copy(self) }
}
}

impl ThemeSpec {
/// Returns a copy of `s` with both `Ink.Accent` and `focus_rgb` set to `rgb`
/// (bits above bit 23 are ignored).
pub fn with_accent(&self, rgb: u32) -> ThemeSpec {
let masked: u32 = rgb & RGB_MASK;
let next: ThemeSpec = ThemeSpec::with_ink(self, Ink::Accent, masked);
ThemeSpec { focus_rgb: masked, ..next }
}
}

impl ThemeSpec {
/// Returns a copy of `s` with `focus_rgb` set to `rgb` (bits above bit 23 are ignored).
pub fn with_focus(&self, rgb: u32) -> ThemeSpec {
ThemeSpec { focus_rgb: rgb & RGB_MASK, ..theme_spec_copy(self) }
}
}

impl ThemeSpec {
/// Returns a copy of `s` with `border_rgb` (bits above bit 23 ignored) and `border_alpha` updated
/// (`alpha` is clamped NaN-safely to `0.0..=1.0`, mapping non-positive values and `NaN` to `0.0`).
pub fn with_border(&self, rgb: u32, alpha: f32) -> ThemeSpec {
let clamped: f32 = if !(alpha > 0.0) {
0.0
} else if alpha >= 1.0 {
1.0
} else {
alpha
};
ThemeSpec { border_rgb: rgb & RGB_MASK, border_alpha: clamped, ..theme_spec_copy(self) }
}
}

pub(crate) fn linearize_srgb_channel(rgb: u32, shift: u32) -> f64 {
let c: f64 = ((rgb >> shift) & 255) as f64 / 255.0;
if c <= 0.04045 {
c / 12.92
} else {
rt::math::pow((c + 0.055) / 1.055, 2.4)
}
}

pub(crate) fn relative_luminance_f64(rgb: u32) -> f64 {
0.2126 * linearize_srgb_channel(rgb, 16) + 0.7152 * linearize_srgb_channel(rgb, 8) + 0.0722 * linearize_srgb_channel(rgb, 0)
}

pub(crate) fn contrast_ratio_f64(a: u32, b: u32) -> f64 {
let la: f64 = relative_luminance_f64(a);
let lb: f64 = relative_luminance_f64(b);
if la >= lb {
(la + 0.05) / (lb + 0.05)
} else {
(lb + 0.05) / (la + 0.05)
}
}

/// WCAG 2.1 relative luminance of a packed `0xRRGGBB` sRGB colour in `0.0..=1.0`
/// (bits above bit 23 are ignored).
pub fn relative_luminance(rgb: u32) -> f32 {
relative_luminance_f64(rgb) as f32
}

/// WCAG 2.1 contrast ratio `(hi + 0.05) / (lo + 0.05)` between two packed `0xRRGGBB` colours,
/// returning a value in `1.0..=21.0`. Symmetric in `a` and `b`.
pub fn contrast_ratio(a: u32, b: u32) -> f32 {
contrast_ratio_f64(a, b) as f32
}

/// Whether `fg` and `bg` meet WCAG 2.1 AA normal-text contrast (`>= 4.5:1`, evaluated in `f64`).
pub fn meets_aa(fg: u32, bg: u32) -> bool {
contrast_ratio_f64(fg, bg) >= 4.5
}

/// Whether `fg` and `bg` meet WCAG 2.1 AA large-text / UI-component contrast (`>= 3.0:1`, evaluated in `f64`).
pub fn meets_aa_large(fg: u32, bg: u32) -> bool {
contrast_ratio_f64(fg, bg) >= 3.0
}

/// Whether `fg` and `bg` meet WCAG 2.1 AAA normal-text contrast (`>= 7.0:1`, evaluated in `f64`).
pub fn meets_aaa(fg: u32, bg: u32) -> bool {
contrast_ratio_f64(fg, bg) >= 7.0
}
