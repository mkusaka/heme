//! `pkg/ui_tokens/spec_tests.blood`.
use crate::*;

pub(crate) const ALL_TONES: [Tone; 6] = [Tone::Inherit, Tone::Sunken, Tone::Base, Tone::Raised, Tone::Overlay, Tone::Selected];

pub(crate) const SURFACE_TONES: [Tone; 5] = [Tone::Sunken, Tone::Base, Tone::Raised, Tone::Overlay, Tone::Selected];

pub(crate) const ALL_TOKS: [Tok; 6] = [Tok::Plain, Tok::Keyword, Tok::Type, Tok::Literal, Tok::Str, Tok::Comment];

pub(crate) const BASE_INKS: [Ink; 8] = [Ink::Text, Ink::Quiet, Ink::Faint, Ink::Accent, Ink::Link, Ink::Ok, Ink::Warn, Ink::Danger];

pub(crate) const AA_INKS: [Ink; 7] = [Ink::Text, Ink::Quiet, Ink::Accent, Ink::Link, Ink::Ok, Ink::Warn, Ink::Danger];

pub(crate) fn near(a: f32, b: f32, eps: f32) -> bool {
(a - b).abs() <= eps
}

pub(crate) fn is_neutral_grey(rgb: u32) -> bool {
let r: u32 = (rgb >> 16u32) & 255;
let g: u32 = (rgb >> 8u32) & 255;
let b: u32 = rgb & 255;
r == g && g == b
}

pub(crate) fn specs_equal(a: &ThemeSpec, b: &ThemeSpec) -> bool {
if a.is_dark != b.is_dark || a.border_rgb != b.border_rgb || a.border_alpha != b.border_alpha || a.focus_rgb != b.focus_rgb {
return false;
}
for i in 0u64..5 {
if a.tones[i as usize] != b.tones[i as usize] {
return false;
}
}
for i in 0u64..8 {
if a.inks[i as usize] != b.inks[i as usize] {
return false;
}
}
true
}

pub(crate) fn assert_matches_theme(spec: &ThemeSpec, theme: Theme, expect_dark: bool) {
assert!(spec.is_dark == expect_dark);
for &t in ALL_TONES.iter() {
assert_eq!(spec.tone_rgb(t), theme.tone(t).rgb);
}
assert_eq!(spec.tone_rgb(Tone::Inherit), spec.tone_rgb(Tone::Base));
for &ink in BASE_INKS.iter() {
assert_eq!(spec.ink_rgb(ink), theme.ink(ink).rgb);
}
assert_eq!(spec.ink_rgb(Ink::Title), theme.ink(Ink::Title).rgb);
assert_eq!(spec.ink_rgb(Ink::Title), spec.ink_rgb(Ink::Text));
for &tok in ALL_TOKS.iter() {
let code_ink: Ink = Ink::Code(tok);
assert_eq!(spec.ink_rgb(code_ink), theme.ink(code_ink).rgb);
assert_eq!(spec.ink_rgb(code_ink), spec.ink_rgb(tok.ink()));
}
assert_eq!(spec.focus_rgb, theme.ink(Ink::Accent).rgb);
assert!(spec.border_alpha > 0.0 && spec.border_alpha <= 1.0);
}

#[test]
fn dark_and_light_themespec_match_existing_dark_and_light_tables_for_every_tone_and_ink() {
rt::testing::check(|| {
let dark: ThemeSpec = ThemeSpec::dark();
let light: ThemeSpec = ThemeSpec::light();
assert_matches_theme(&dark, Theme::Dark, true);
assert_matches_theme(&light, Theme::Light, false);
for i in 0u64..5 {
assert_eq!(dark.tones[i as usize], DARK_TONES[i as usize].rgb);
assert_eq!(light.tones[i as usize], LIGHT_TONES[i as usize].rgb);
}
for i in 0u64..8 {
assert_eq!(dark.inks[i as usize], DARK_INKS[i as usize].rgb);
assert_eq!(light.inks[i as usize], LIGHT_INKS[i as usize].rgb);
}
assert!(specs_equal(&dark, &ThemeSpec::from_theme(Theme::Dark)));
assert!(specs_equal(&light, &ThemeSpec::from_theme(Theme::Light)));
assert!(specs_equal(&dark, &Theme::Dark.spec()));
assert!(specs_equal(&light, &Theme::Light.spec()));
Ok(())
});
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
fn every_built_in_preset_meets_aa_for_primary_inks_and_aa_large_for_faint() {
rt::testing::check(|| {
let presets: [ThemeSpec; 4] = [ThemeSpec::dark(), ThemeSpec::light(), ThemeSpec::neutral_dark(), ThemeSpec::high_contrast_dark()];
for p in presets.iter() {
let base: u32 = p.tone_rgb(Tone::Base);
let raised: u32 = p.tone_rgb(Tone::Raised);
for &ink in AA_INKS.iter() {
let fg: u32 = p.ink_rgb(ink);
assert!(meets_aa(fg, base));
assert!(meets_aa(fg, raised));
}
let faint: u32 = p.ink_rgb(Ink::Faint);
for &t in SURFACE_TONES.iter() {
assert!(meets_aa_large(faint, p.tone_rgb(t)));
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
fn neutral_dark_is_zero_chroma_and_strictly_ascending_across_all_five_surfaces() {
rt::testing::check(|| {
let n: ThemeSpec = ThemeSpec::neutral_dark();
assert!(n.is_dark);
for i in 0u64..5 {
assert!(is_neutral_grey(n.tones[i as usize]));
}
for i in 0u64..3 {
assert!(is_neutral_grey(n.inks[i as usize]));
}
for i in 0u64..4 {
assert!(relative_luminance(n.tones[i as usize]) < relative_luminance(n.tones[(i + 1) as usize]));
}
assert_eq!(n.focus_rgb, n.ink_rgb(Ink::Accent));
assert_eq!(n.tones[0], 0x0c0c0c);
assert_eq!(n.tones[1], 0x111111);
assert_eq!(n.tones[2], 0x161616);
assert_eq!(n.tones[3], 0x1d1d1d);
assert_eq!(n.tones[4], 0x262626);
Ok(())
});
}

#[test]
fn high_contrast_dark_starts_at_true_black_and_meets_aaa_on_base_and_raised() {
rt::testing::check(|| {
let hc: ThemeSpec = ThemeSpec::high_contrast_dark();
assert!(hc.is_dark);
assert_eq!(hc.tones[0], 0x000000);
assert_eq!(hc.tones[1], 0x0a0a0a);
assert_eq!(hc.tones[2], 0x141414);
assert_eq!(hc.tones[3], 0x1f1f1f);
assert_eq!(hc.tones[4], 0x2b2b2b);
assert_eq!(hc.ink_rgb(Ink::Text), 0xffffff);
assert_eq!(hc.ink_rgb(Ink::Quiet), 0xd4d4d4);
assert_eq!(hc.ink_rgb(Ink::Faint), 0xa6a6a6);
for i in 0u64..4 {
assert!(relative_luminance(hc.tones[i as usize]) < relative_luminance(hc.tones[(i + 1) as usize]));
}
let base: u32 = hc.tone_rgb(Tone::Base);
let raised: u32 = hc.tone_rgb(Tone::Raised);
assert!(meets_aaa(hc.ink_rgb(Ink::Text), base));
assert!(meets_aaa(hc.ink_rgb(Ink::Quiet), base));
for &ink in BASE_INKS.iter() {
let fg: u32 = hc.ink_rgb(ink);
assert!(meets_aaa(fg, base));
assert!(meets_aaa(fg, raised));
for &t in SURFACE_TONES.iter() {
assert!(meets_aa(fg, hc.tone_rgb(t)));
}
}
assert!(hc.border_alpha >= 0.4 && hc.border_alpha <= 1.0);
assert_eq!(hc.focus_rgb, hc.ink_rgb(Ink::Accent));
Ok(())
});
}

pub(crate) fn run_zero_alloc_builders() -> (ThemeSpec, ThemeSpec, f32) {
let _budget = AllocBudget::new(0);
let orig: ThemeSpec = ThemeSpec::dark();
let updated: ThemeSpec = orig.with_accent(0x3366ff).with_tone(Tone::Raised, 0x222222).with_ink(Ink::Ok, 0x00cc66).with_focus(0xffaa00).with_border(0x888888, 0.25);
let cr: f32 = contrast_ratio(updated.ink_rgb(Ink::Ok), updated.tone_rgb(Tone::Raised));
(orig, updated, cr)
}

#[test]
fn builders_are_pure_value_updates_and_allocate_zero_heap_memory() {
rt::testing::check(|| {
let (orig, updated, cr) = run_zero_alloc_builders();
assert!(specs_equal(&orig, &ThemeSpec::dark()));
assert_eq!(updated.ink_rgb(Ink::Accent), 0x3366ff);
assert_eq!(updated.tone_rgb(Tone::Raised), 0x222222);
assert_eq!(updated.ink_rgb(Ink::Ok), 0x00cc66);
assert_eq!(updated.focus_rgb, 0xffaa00);
assert_eq!(updated.border_rgb, 0x888888);
assert!(updated.border_alpha == 0.25);
assert!(updated.is_dark == orig.is_dark);
assert_eq!(updated.tone_rgb(Tone::Base), orig.tone_rgb(Tone::Base));
assert_eq!(updated.ink_rgb(Ink::Text), orig.ink_rgb(Ink::Text));
assert!(cr > 4.5);
// with_accent updates both Accent and focus_rgb; with_ink leaves focus_rgb intact.
let acc: ThemeSpec = orig.with_accent(0x11aaee);
assert_eq!(acc.ink_rgb(Ink::Accent), 0x11aaee);
assert_eq!(acc.focus_rgb, 0x11aaee);
let ink_only: ThemeSpec = orig.with_ink(Ink::Accent, 0xee11aa);
assert_eq!(ink_only.ink_rgb(Ink::Accent), 0xee11aa);
assert_eq!(ink_only.focus_rgb, orig.focus_rgb);
let focus_only: ThemeSpec = orig.with_focus(0x123456);
assert_eq!(focus_only.focus_rgb, 0x123456);
assert_eq!(focus_only.ink_rgb(Ink::Accent), orig.ink_rgb(Ink::Accent));
// Inherit resolves to Base; Title resolves to Text; Code resolves via Tok.ink.
let inh: ThemeSpec = orig.with_tone(Tone::Inherit, 0x101010);
assert_eq!(inh.tone_rgb(Tone::Base), 0x101010);
assert_eq!(inh.tone_rgb(Tone::Inherit), 0x101010);
let titled: ThemeSpec = orig.with_ink(Ink::Title, 0xfefefe);
assert_eq!(titled.ink_rgb(Ink::Text), 0xfefefe);
assert_eq!(titled.ink_rgb(Ink::Title), 0xfefefe);
let coded: ThemeSpec = orig.with_ink(Ink::Code(Tok::Keyword), 0x44aaff);
assert_eq!(coded.ink_rgb(Ink::Link), 0x44aaff);
assert_eq!(coded.ink_rgb(Ink::Code(Tok::Type)), 0x44aaff);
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

#[test]
fn themespec_builders_mask_upper_rgb_byte_and_clamp_border_alpha_nan_safely() {
rt::testing::check(|| {
let base: ThemeSpec = ThemeSpec::dark();
assert_eq!(base.with_tone(Tone::Base, 0x0311_2233).tone_rgb(Tone::Base), 0x112233);
assert_eq!(base.with_ink(Ink::Text, 0xff44_5566).ink_rgb(Ink::Text), 0x445566);
let acc: ThemeSpec = base.with_accent(0xab77_8899);
assert!(acc.ink_rgb(Ink::Accent) == 0x778899 && acc.focus_rgb == 0x778899);
assert_eq!(base.with_focus(0xcd12_3456).focus_rgb, 0x123456);
let b0: ThemeSpec = base.with_border(0xefaa_bbcc, 0.0);
assert!(b0.border_rgb == 0xaabbcc && b0.border_alpha == 0.0);
assert!(base.with_border(0xffffff, 1.0).border_alpha == 1.0);
assert!(base.with_border(0xffffff, -0.5).border_alpha == 0.0);
assert!(base.with_border(0xffffff, 1.5).border_alpha == 1.0);
let zero: f32 = 0.0;
let nan_v: f32 = zero / zero;
let pos_inf: f32 = 1.0 / zero;
let neg_inf: f32 = -1.0 / zero;
assert!(base.with_border(0xffffff, nan_v).border_alpha == 0.0);
assert!(base.with_border(0xffffff, pos_inf).border_alpha == 1.0);
assert!(base.with_border(0xffffff, neg_inf).border_alpha == 0.0);
Ok(())
});
}
