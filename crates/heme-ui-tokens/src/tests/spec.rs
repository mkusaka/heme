//! `pkg/ui_tokens/spec_tests.blood`.
use crate::*;

pub(crate) const SURFACE_TONES: [Tone; 5] = [Tone::Sunken, Tone::Base, Tone::Raised, Tone::Overlay, Tone::Selected];

pub(crate) const AA_INKS: [Ink; 7] = [Ink::Text, Ink::Quiet, Ink::Accent, Ink::Link, Ink::Ok, Ink::Warn, Ink::Danger];

pub(crate) fn near(a: f32, b: f32, eps: f32) -> bool {
(a - b).abs() <= eps
}

#[test]
fn design_scale_constants_hold_expected_values_and_ascend_strictly() {
rt::testing::check(|| {
assert!(SPACE_XS == 4.0);
assert!(SPACE_SM == 8.0);
assert!(SPACE_MD == 12.0);
assert!(SPACE_LG == 16.0);
assert!(SPACE_XL == 24.0);
assert!(SPACE_2XL == 32.0);
assert!(RADIUS_NONE == 0.0);
assert!(RADIUS_SM == 4.0);
assert!(RADIUS_MD == 6.0);
assert!(RADIUS_LG == 8.0);
assert!(RADIUS_XL == 12.0);
assert!(BORDER_HAIRLINE == 1.0);
assert!(BORDER_FOCUS == 2.0);
assert!(SPACE_XS < SPACE_SM);
assert!(SPACE_SM < SPACE_MD);
assert!(SPACE_MD < SPACE_LG);
assert!(SPACE_LG < SPACE_XL);
assert!(SPACE_XL < SPACE_2XL);
assert!(RADIUS_NONE < RADIUS_SM);
assert!(RADIUS_SM < RADIUS_MD);
assert!(RADIUS_MD < RADIUS_LG);
assert!(RADIUS_LG < RADIUS_XL);
assert!(BORDER_HAIRLINE < BORDER_FOCUS);
Ok(())
});
}

#[test]
fn relative_luminance_and_contrast_ratio_match_wcag_2_1_identities_and_references() {
rt::testing::check(|| {
assert!(relative_luminance(0x000000) == 0.0);
assert!(relative_luminance(0xffffff) == 1.0);
assert!(near(relative_luminance(0xff0000), 0.2126, 1.0e-5));
assert!(near(relative_luminance(0x00ff00), 0.7152, 1.0e-5));
assert!(near(relative_luminance(0x0000ff), 0.0722, 1.0e-5));
// Upper 8 bits above 0xRRGGBB are ignored.
assert!(relative_luminance(0xab12_3456) == relative_luminance(0x123456));
// Linear segment (10/255 <= 0.04045) and gamma segment (11/255 > 0.04045).
assert!(near(relative_luminance(0x0a0a0a), 0.00303527, 1.0e-6));
assert!(near(relative_luminance(0x0b0b0b), 0.00334654, 1.0e-6));
assert!(near(contrast_ratio(0xffffff, 0x000000), 21.0, 1.0e-5));
let samples: [u32; 5] = [0x000000, 0x0f1216, 0x767676, 0xe8605b, 0xffffff];
for &a in samples.iter() {
assert!(contrast_ratio(a, a) == 1.0);
for &b in samples.iter() {
assert!(contrast_ratio(a, b) == contrast_ratio(b, a));
}
}
assert!(near(contrast_ratio(0x767676, 0xffffff), 4.542225, 1.0e-4));
assert!(meets_aa(0x767676, 0xffffff));
assert!(meets_aa_large(0x767676, 0xffffff));
assert!(!meets_aaa(0x767676, 0xffffff));
assert!(near(contrast_ratio(0x777777, 0xffffff), 4.478089, 1.0e-4));
assert!(!meets_aa(0x777777, 0xffffff));
assert!(meets_aa_large(0x777777, 0xffffff));
assert!(near(contrast_ratio(0x595959, 0xffffff), 7.004729, 1.0e-4));
assert!(meets_aaa(0x595959, 0xffffff));
assert!(near(contrast_ratio(0x949494, 0xffffff), 3.033470, 1.0e-4));
assert!(meets_aa_large(0x949494, 0xffffff));
assert!(!meets_aa(0x949494, 0xffffff));
assert!(near(contrast_ratio(0x959595, 0xffffff), 2.995346, 1.0e-4));
assert!(!meets_aa_large(0x959595, 0xffffff));
assert!(near(contrast_ratio(0x808080, 0x000000), 5.317210, 1.0e-4));
Ok(())
});
}

#[test]
fn built_in_dark_and_light_themes_meet_aa_for_primary_inks_and_aa_large_for_faint() {
rt::testing::check(|| {
let themes: [Theme; 2] = [Theme::Dark, Theme::Light];
for &th in themes.iter() {
let base: u32 = th.tone(Tone::Base).rgb;
let raised: u32 = th.tone(Tone::Raised).rgb;
for &ink in AA_INKS.iter() {
let fg: u32 = th.ink(ink).rgb;
assert!(meets_aa(fg, base));
assert!(meets_aa(fg, raised));
}
let faint: u32 = th.ink(Ink::Faint).rgb;
for &t in SURFACE_TONES.iter() {
assert!(meets_aa_large(faint, th.tone(t).rgb));
}
}
let dark_accent_cr: f32 = contrast_ratio(DARK_INKS[3].rgb, DARK_TONES[1].rgb);
assert!(dark_accent_cr > 5.5 && dark_accent_cr < 5.7);
let light_accent_cr: f32 = contrast_ratio(LIGHT_INKS[3].rgb, LIGHT_TONES[1].rgb);
assert!(light_accent_cr > 5.1 && light_accent_cr < 5.3);
Ok(())
});
}

#[test]
fn wcag_predicates_evaluate_in_f64_without_f32_rounding_false_passes() {
rt::testing::check(|| {
// Pairs strictly below 3.0, 4.5, and 7.0 whose f64 ratio rounds up to the threshold in f32.
assert!(!meets_aa_large(0x4f6830, 0x0f1216));
assert!(!meets_aa_large(0x0f1216, 0x4f6830));
assert!(!meets_aa_large(0xc40667, 0x15191e));
assert!(!meets_aa_large(0x15191e, 0xc40667));
assert!(!meets_aa(0x458301, 0x000000));
assert!(!meets_aa(0x000000, 0x458301));
assert!(!meets_aa(0x9a6c5a, 0xffffff));
assert!(!meets_aa(0xffffff, 0x9a6c5a));
assert!(!meets_aaa(0x80ab45, 0x0f1216));
assert!(!meets_aaa(0x0f1216, 0x80ab45));
assert!(!meets_aaa(0x07b19d, 0x111111));
assert!(!meets_aaa(0x111111, 0x07b19d));
Ok(())
});
}
