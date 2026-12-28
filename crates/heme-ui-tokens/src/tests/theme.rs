//! `pkg/ui_tokens/theme_tests.blood`.
use crate::*;

/// The fifth root by Newton's method from above; exact enough for 8-bit colour.
pub(crate) fn root5(a: f64) -> f64 {
if a <= 0.0 {
0.0
} else {
let mut r = 1.0;
for i in 0u64..60 {
r = r - (r * r * r * r * r - a) / (5.0 * r * r * r * r);
}
r
}
}

/// The sRGB transfer curve, `((x + 0.055) / 1.055) ^ 2.4` written as `y² · (y²)^(1/5)`.
pub(crate) fn linear(x: f64) -> f64 {
if x <= 0.04045 {
x / 12.92
} else {
let y = (x + 0.055) / 1.055;
y * y * root5(y * y)
}
}

pub(crate) fn byte_linear(rgb: u32, shift: u32) -> f64 {
linear(((rgb >> shift) & 255) as f64 / 255.0)
}

/// WCAG relative luminance of a packed `0xRRGGBB`.
pub(crate) fn luminance(rgb: u32) -> f64 {
0.2126 * byte_linear(rgb, 16) + 0.7152 * byte_linear(rgb, 8) + 0.0722 * byte_linear(rgb, 0)
}

pub(crate) fn contrast(a: u32, b: u32) -> f64 {
let la = luminance(a);
let lb = luminance(b);
if la > lb {
(la + 0.05) / (lb + 0.05)
} else {
(lb + 0.05) / (la + 0.05)
}
}

pub(crate) fn cube(i: u32) -> u32 {
if i == 0 {
0
} else {
55 + 40 * i
}
}

/// The xterm palette's colour at a 256-colour index (16 and up).
pub(crate) fn xterm(i: u8) -> u32 {
let n = i as u32;
if n >= 232 {
(8 + 10 * (n - 232)) * 0x010101
} else {
let k = n - 16;
(cube(k / 36) << 16) | (cube(k / 6 % 6) << 8) | cube(k % 6)
}
}

#[derive(Clone, Copy, Debug)]
pub struct Lin {
pub r: f64,
pub g: f64,
pub b: f64,
}

/// OKLCH to linear sRGB (Björn Ottosson's OKLab matrices).
pub(crate) fn oklch_linear(l: f32, c: f32, h: f32) -> Lin {
let rad = h * 0.017453292;
let a = (c * rt::math::single::cos(rad)) as f64;
let bb = (c * rt::math::single::sin(rad)) as f64;
let lf = l as f64;
let l1 = lf + 0.3963377774 * a + 0.2158037573 * bb;
let m1 = lf - 0.1055613458 * a - 0.0638541728 * bb;
let s1 = lf - 0.0894841775 * a - 1.2914855480 * bb;
let l3 = l1 * l1 * l1;
let m3 = m1 * m1 * m1;
let s3 = s1 * s1 * s1;
Lin { r: 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3, g: -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3, b: -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3 }
}

/// Whether `byte` is the nearest sRGB byte to linear value `t` (half-step bounds, clamped at 0 and 255).
pub(crate) fn near_byte(t: f64, rgb: u32, shift: u32) -> bool {
let b = (rgb >> shift) & 255;
let bf = b as f64;
let lo = if b == 0 {
-1.0
} else {
linear((bf - 0.5) / 255.0)
};
let hi = if b == 255 {
2.0
} else {
linear((bf + 0.5) / 255.0)
};
t >= lo && t <= hi
}

pub(crate) fn rounds_to(l: f32, c: f32, h: f32, rgb: u32) -> bool {
let x = oklch_linear(l, c, h);
near_byte(x.r, rgb, 16) && near_byte(x.g, rgb, 8) && near_byte(x.b, rgb, 0)
}

pub(crate) fn theme(i: u64) -> Theme {
if i == 0 {
Theme::Dark
} else {
Theme::Light
}
}

pub const GROUNDS: [Tone; 5] = [Tone::Sunken, Tone::Base, Tone::Raised, Tone::Overlay, Tone::Selected];

pub const INKS: [Ink; 8] = [Ink::Text, Ink::Quiet, Ink::Faint, Ink::Accent, Ink::Link, Ink::Ok, Ink::Warn, Ink::Danger];

/// The least contrast each ink keeps on every surface: AAA for text, AA for labels, links and
/// statuses (4.3 for statuses, which always carry a glyph or word too), 3.5 for the accent's
/// marks and 3.0 for decoration.
pub const LEAST: [f64; 8] = [7.0, 4.5, 3.0, 3.5, 4.5, 4.3, 4.3, 4.3];

#[test]
fn every_truecolour_column_is_its_oklch_colour_rounded_to_bytes() {
rt::testing::check(|| {
for t in 0u64..2 {
for g in 0u64..5 {
let row = theme(t).tone(GROUNDS[g as usize]);
assert!(rounds_to(row.l, row.c, row.h, row.rgb));
}
for i in 0u64..8 {
let row = theme(t).ink(INKS[i as usize]);
assert!(rounds_to(row.l, row.c, row.h, row.rgb));
}
}
let ok_dark = Theme::Dark.ink(Ink::Ok);
assert_eq!(ok_dark.rgb, 0x7ccd8e);
assert!(!rounds_to(ok_dark.l, ok_dark.c, ok_dark.h, 0x7dce8f));
Ok(())
});
}

#[test]
fn every_ink_reads_on_every_surface_at_truecolour_and_at_256_colours() {
rt::testing::check(|| {
for t in 0u64..2 {
for i in 0u64..8 {
let ink = theme(t).ink(INKS[i as usize]);
for g in 0u64..5 {
let ground = theme(t).tone(GROUNDS[g as usize]);
assert!(contrast(ink.rgb, ground.rgb) >= LEAST[i as usize]);
assert!(contrast(xterm(ink.c256), xterm(ground.c256)) >= LEAST[i as usize]);
}
}
}
Ok(())
});
}

/// Neighbouring panes are told apart by ground alone, so no border is needed, and the step
/// stays small enough to read as one surface family. A selection is one quiet step more: the
/// accent bar carries the focus.
#[test]
fn neighbouring_surfaces_differ_by_a_small_visible_step_at_truecolour_and_at_256_colours() {
rt::testing::check(|| {
for t in 0u64..2 {
for g in 0u64..3 {
let a = theme(t).tone(GROUNDS[g as usize]);
let b = theme(t).tone(GROUNDS[(g + 1) as usize]);
let step = contrast(a.rgb, b.rgb);
let step256 = contrast(xterm(a.c256), xterm(b.c256));
assert!(step >= 1.04 && step <= 1.2);
assert!(step256 >= 1.04 && step256 <= 1.2);
}
let sel = theme(t).tone(Tone::Selected);
for g in 1u64..4 {
let under = theme(t).tone(GROUNDS[g as usize]);
assert!(contrast(sel.rgb, under.rgb) >= 1.1);
assert!(contrast(xterm(sel.c256), xterm(under.c256)) >= 1.1);
}
let over = theme(t).tone(Tone::Overlay);
assert!(contrast(sel.rgb, over.rgb) <= 1.2 && contrast(xterm(sel.c256), xterm(over.c256)) <= 1.2);
}
Ok(())
});
}

#[test]
fn surfaces_keep_their_order_in_every_colour_column() {
rt::testing::check(|| {
let dark = theme(0);
let light = theme(1);
for g in 0u64..4 {
let dark_a = dark.tone(GROUNDS[g as usize]);
let dark_b = dark.tone(GROUNDS[(g + 1) as usize]);
assert!(luminance(dark_a.rgb) < luminance(dark_b.rgb));
assert!(luminance(xterm(dark_a.c256)) < luminance(xterm(dark_b.c256)));
let light_a = light.tone(GROUNDS[g as usize]);
let light_b = light.tone(GROUNDS[(g + 1) as usize]);
assert!(luminance(light_a.rgb) > luminance(light_b.rgb));
assert!(luminance(xterm(light_a.c256)) > luminance(xterm(light_b.c256)));
}
Ok(())
});
}

#[test]
fn the_16_colour_column_never_reverses_three_ink_levels_dim_greys_and_bold_statuses() {
rt::testing::check(|| {
for t in 0u64..2 {
assert!(matches!(theme(t).ink(Ink::Text).c16, Pen16::Default));
assert!(matches!(theme(t).ink(Ink::Quiet).c16, Pen16::Dim) && matches!(theme(t).ink(Ink::Faint).c16, Pen16::Dim));
assert!(matches!(theme(t).ink(Ink::Accent).c16, Pen16::Ansi { n, bold } if n == 1 && !bold));
assert!(matches!(theme(t).ink(Ink::Link).c16, Pen16::Ansi { n, bold } if n == 4 && !bold));
assert!(matches!(theme(t).ink(Ink::Ok).c16, Pen16::Ansi { n, bold } if n == 2 && bold));
assert!(matches!(theme(t).ink(Ink::Warn).c16, Pen16::Ansi { n, bold } if n == 3 && bold));
assert!(matches!(theme(t).ink(Ink::Danger).c16, Pen16::Ansi { n, bold } if n == 1 && bold));
for i in 0u64..8 {
if let Pen16::Ansi { n, .. } = theme(t).ink(INKS[i as usize]).c16 {
// Exclude standard and Solarized palette-grey slots (including brights 8/10/11/12/14).
assert!(n < 16 && n != 0 && n != 7 && n != 8 && n != 10 && n != 11 && n != 12 && n != 14 && n != 15);
}
}
}
assert!(matches!(Theme::Dark.ink(Ink::Code(Tok::Keyword)).c16, Pen16::Ansi { n, bold } if n == 4 && !bold));
assert!(matches!(Theme::Dark.ink(Ink::Code(Tok::Type)).c16, Pen16::Ansi { n, bold } if n == 4 && !bold));
Ok(())
});
}

#[test]
fn statuses_share_one_lightness_and_every_grey_shares_one_hue() {
rt::testing::check(|| {
for t in 0u64..2 {
let ok = theme(t).ink(Ink::Ok);
assert!(ok.l == theme(t).ink(Ink::Warn).l && ok.l == theme(t).ink(Ink::Danger).l);
for g in 0u64..5 {
assert!(theme(t).tone(GROUNDS[g as usize]).h == 255.0 && theme(t).tone(GROUNDS[g as usize]).c <= 0.03);
}
for i in 0u64..3 {
assert!(theme(t).ink(INKS[i as usize]).h == 255.0 && theme(t).ink(INKS[i as usize]).c <= 0.03);
}
}
Ok(())
});
}

#[test]
fn titles_and_code_tokens_are_treatments_of_the_existing_inks_never_new_colours() {
rt::testing::check(|| {
for t in 0u64..2 {
let th = theme(t);
let title = th.ink(Ink::Title);
assert!(title.rgb == th.ink(Ink::Text).rgb && title.bold && !title.italic && !th.ink(Ink::Text).bold);
let kw = th.ink(Ink::Code(Tok::Keyword));
assert!(kw.rgb == th.ink(Ink::Link).rgb && kw.bold && !kw.italic);
let ty = th.ink(Ink::Code(Tok::Type));
assert!(ty.rgb == th.ink(Ink::Link).rgb && !ty.bold && !ty.italic);
let note = th.ink(Ink::Code(Tok::Comment));
assert!(note.rgb == th.ink(Ink::Quiet).rgb && note.italic);
assert_eq!(th.ink(Ink::Code(Tok::Literal)).rgb, th.ink(Ink::Warn).rgb);
assert_eq!(th.ink(Ink::Code(Tok::Str)).rgb, th.ink(Ink::Ok).rgb);
assert_eq!(th.ink(Ink::Code(Tok::Plain)).rgb, th.ink(Ink::Text).rgb);
assert_eq!(th.tone(Tone::Inherit).rgb, th.tone(Tone::Base).rgb);
}
Ok(())
});
}

#[test]
fn the_tone_slots_and_the_tone_numbering_are_one_order_and_title_and_code_tokens_read_their_ink_s_row() {
rt::testing::check(|| {
for i in 0u64..5 {
assert_eq!(TONE_SLOTS[i as usize].slot(), i);
}
let inherit = Tone::Inherit;
let base = Tone::Base;
assert_eq!(inherit.slot(), base.slot());
let title = Ink::Title;
let text = Ink::Text;
let kw = Ink::Code(Tok::Keyword);
let link = Ink::Link;
let plain = Ink::Code(Tok::Plain);
assert!(title.row() == text.row() && kw.row() == link.row() && plain.row() == 0);
Ok(())
});
}
