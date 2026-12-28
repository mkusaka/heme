//! `pkg/ui_tokens/theme_table_tests.blood`.
use crate::*;

pub(crate) fn must_pack(axes: ThemeAxes) -> ThemeKey {
let Some(k) = ThemeKey::pack(axes) else {
assert!(false);
return ThemeKey::zero();
};
k
}

pub(crate) fn dark_draft(brand: u8) -> ThemeDraft {
let key = must_pack(ThemeAxes { brand, scheme: SCHEME_DARK, contrast: 0, density: 0, motion: 0, platform: 0 });
ThemeDraft::from_spec(key, &ThemeSpec::dark())
}

pub(crate) fn empty_ns() -> [TokNs; 0] {
[]
}

pub(crate) fn empty_checks() -> [ContrastCheck; 0] {
[]
}

#[test]
fn themekey_packs_and_unpacks_all_six_axes_and_fails_closed_on_overflow_or_reserved_bits() {
rt::testing::check(|| {
let axes = ThemeAxes { brand: 0xa5, scheme: 1, contrast: 2, density: 3, motion: 4, platform: 15 };
let key = must_pack(axes);
assert!(!key.has_reserved_bits());
assert_eq!(key.bits, (0xa5 | (1u64 << 8) | (2u64 << 12) | (3u64 << 16) | (4u64 << 20) | (15u64 << 24)));
assert!(key.unpack() == axes);
assert_eq!(key.brand(), 0xa5);
assert_eq!(key.scheme(), 1);
assert_eq!(key.contrast(), 2);
assert_eq!(key.density(), 3);
assert_eq!(key.motion(), 4);
assert_eq!(key.platform(), 15);
assert!(ThemeKey::from_bits(key.bits) == Some(key));
// Each 4-bit axis rejects 16 and 255.
assert!(ThemeKey::pack(ThemeAxes { scheme: 16, brand: 0, contrast: 0, density: 0, motion: 0, platform: 0 }).is_none());
assert!(ThemeKey::pack(ThemeAxes { contrast: 16, brand: 0, scheme: 0, density: 0, motion: 0, platform: 0 }).is_none());
assert!(ThemeKey::pack(ThemeAxes { density: 16, brand: 0, scheme: 0, contrast: 0, motion: 0, platform: 0 }).is_none());
assert!(ThemeKey::pack(ThemeAxes { motion: 16, brand: 0, scheme: 0, contrast: 0, density: 0, platform: 0 }).is_none());
assert!(ThemeKey::pack(ThemeAxes { platform: 16, brand: 0, scheme: 0, contrast: 0, density: 0, motion: 0 }).is_none());
assert!(ThemeKey::pack(ThemeAxes { brand: 255, scheme: 15, contrast: 15, density: 15, motion: 15, platform: 15 }) == (Some(ThemeKey { bits: THEME_KEY_MASK })));
// Reserved bits 28..=63 are rejected by from_bits and cleared by from_bits_masked.
let dirty_bits: u64 = key.bits | (1u64 << 28) | (1u64 << 63);
assert!(ThemeKey::from_bits(dirty_bits).is_none());
let raw_dirty = ThemeKey { bits: dirty_bits };
assert!(raw_dirty.has_reserved_bits());
assert!(raw_dirty.unpack() == axes);
assert!(ThemeKey::from_bits_masked(dirty_bits) == key);
assert_eq!(ThemeKey::from_theme(Theme::Dark).scheme(), SCHEME_DARK);
assert_eq!(ThemeKey::from_theme(Theme::Light).scheme(), SCHEME_LIGHT);
assert_eq!(ThemeKey::from_spec(&ThemeSpec::dark()).scheme(), SCHEME_DARK);
assert_eq!(ThemeKey::from_spec(&ThemeSpec::light()).scheme(), SCHEME_LIGHT);
Ok(())
});
}

#[test]
fn pt64_quantizes_1_64_pt_values_cleanly_and_handles_non_finite_and_i32_bounds() {
rt::testing::check(|| {
assert_eq!(Pt64::zero().raw, 0);
assert_eq!(Pt64::from_pt(12).raw, 768);
assert!(Pt64::from_pt(-4).to_f32() == -4.0);
assert_eq!(Pt64::from_f32(1.5).raw, 96);
assert_eq!(Pt64::from_f32(-1.5).raw, -96);
assert_eq!(Pt64::from_f32(1.0 / 64.0).raw, 1);
assert_eq!(Pt64::from_f32(0.5 / 64.0).raw, 1);
assert_eq!(Pt64::from_f32(-0.5 / 64.0).raw, -1);
assert!(Pt64::from_raw(32).to_f64() == 0.5);
let zero: f32 = 0.0;
let nan_v: f32 = zero / zero;
let pos_inf: f32 = 1.0 / zero;
let neg_inf: f32 = -1.0 / zero;
assert_eq!(Pt64::from_f32(nan_v).raw, 0);
assert!(Pt64::from_f32_checked(nan_v).is_none());
assert!(Pt64::from_f32_checked(pos_inf).is_none());
assert!(Pt64::from_f32_checked(neg_inf).is_none());
assert!(Pt64::from_f32(pos_inf).raw > 0);
assert!(Pt64::from_f32(neg_inf).raw < 0);
let big = Pt64::from_raw(i32::MAX as i64 + 1);
let small = Pt64::from_raw(i32::MIN as i64 - 1);
assert!(big.to_i32_checked().is_none());
assert!(small.to_i32_checked().is_none());
assert_eq!(big.to_i32_sat(), i32::MAX);
assert_eq!(small.to_i32_sat(), i32::MIN);
Ok(())
});
}

#[test]
fn pack_linear_premul_converts_srgb_to_linear_premultiplied_rgba8_keeping_alpha_linear() {
rt::testing::check(|| {
assert_eq!(pack_linear_premul(0xffffff, 255), 0xffff_ffff);
assert_eq!(pack_linear_premul(0xffffff, 0), 0x0000_0000);
assert_eq!(pack_linear_premul(0x000000, 255), 0x0000_00ff);
// Upper byte of rgb is masked away.
assert_eq!(pack_linear_premul(0xabff_ffff, 255), 0xffff_ffff);
// sRGB 0x80 linearizes to ~0.21586 -> round(0.21586 * 255) = 55 (0x37).
assert_eq!(pack_linear_premul(0x808080, 255), 0x3737_37ff);
// Linear coverage alpha 128 stays 0x80; white premultiplied is 0x80.
assert_eq!(pack_linear_premul(0xffffff, 128), 0x8080_8080);
// sRGB 0x80 premultiplied by 128/255 -> round(0.21586 * 128) = 28 (0x1c).
assert_eq!(pack_linear_premul_rgba8(0x8080_8080), 0x1c1c_1c80);
Ok(())
});
}

#[test]
fn all_built_in_themespec_presets_pass_kit_and_surface_contrast_floors_on_install() {
rt::testing::check(|| {
let mut bank = ThemeBank::new();
let presets: [ThemeSpec; 4] = [ThemeSpec::dark(), ThemeSpec::light(), ThemeSpec::neutral_dark(), ThemeSpec::high_contrast_dark()];
let kit_checks = kit_contrast_checks();
let surf_checks = surface_ink_checks(CONTRAST_FLOOR_AA);
for i in 0u64..4 {
let scheme = if presets[i as usize].is_dark {
SCHEME_DARK
} else {
SCHEME_LIGHT
};
let key = must_pack(ThemeAxes { brand: i as u8, scheme, contrast: 0, density: 0, motion: 0, platform: 0 });
let draft = ThemeDraft::from_spec(key, &presets[i as usize]);
let tid = bank.install(&draft, &empty_ns(), &kit_checks)?;
let rep = bank.replace(tid, &draft, &empty_ns(), &surf_checks)?;
assert!(rep == (ThemeStamp { epoch: 0, table_rev: 2, theme: tid, surface: Surface::Canvas }));
}
assert_eq!(bank.len(), 4);
// Design scale dims baked from spec.blood constants.
assert!(bank.dim(ThemeId { ix: 0 }, TOK_DIM_SPACE_MD) == Some(Pt64::from_pt(12)));
assert!(bank.dim(ThemeId { ix: 0 }, TOK_DIM_RADIUS_SM) == Some(Pt64::from_pt(4)));
assert!(bank.dim(ThemeId { ix: 0 }, TOK_DIM_BORDER_FOCUS) == Some(Pt64::from_pt(2)));
Ok(())
});
}

#[test]
fn surfacerow_remaps_the_five_scoped_roles_and_falls_back_for_all_other_tokens() {
rt::testing::check(|| {
let mut draft = dark_draft(1);
let ext_tok = TokColor { ix: 256 };
let sidebar_bg = TokColor { ix: 257 };
let sidebar_ink = TokColor { ix: 258 };
assert!(draft.set_color_rgb(ext_tok, 0x112233));
assert!(draft.set_color_rgb(sidebar_bg, 0x050505));
assert!(draft.set_color_rgb(sidebar_ink, 0xfafafa));
let row = SurfaceRow { fill: sidebar_bg, ink: sidebar_ink, material: Material::Frosted(640), ..SurfaceRow::identity() };
draft.set_surface(Surface::Sidebar, row);
let ns = [TokNs { name: Str::lit("app"), color_base: 256, color_len: 16, dim_base: 64, dim_len: 4 }];
let table_res = draft.bake(&ns, &surface_ink_checks(CONTRAST_FLOOR_AA));
let Ok(table) = &table_res else {
assert!(false);
return Ok(());
};
// Sidebar remaps fill and ink; Canvas keeps the base palette.
assert!(table.color(TOK_SURFACE_BASE, Surface::Sidebar) == Some(pack_linear_premul(0x050505, 255)));
assert!(table.color(TOK_INK_TEXT, Surface::Sidebar) == Some(pack_linear_premul(0xfafafa, 255)));
assert!(table.color(TOK_SURFACE_BASE, Surface::Canvas) != table.color(TOK_SURFACE_BASE, Surface::Sidebar));
// raw_color bypasses surface remapping.
assert!(table.raw_color(TOK_SURFACE_BASE) == table.color(TOK_SURFACE_BASE, Surface::Canvas));
// Unremapped role and app extension token fall back unchanged.
assert!(table.color(TOK_BORDER, Surface::Sidebar) == table.raw_color(TOK_BORDER));
assert!(table.color(ext_tok, Surface::Sidebar) == Some(pack_linear_premul(0x112233, 255)));
assert!(table.surface(Surface::Sidebar).material == Material::Frosted(640));
// Surface index round-trips across all 9 variants.
for i in 0..THEME_SURFACE_COUNT {
assert_eq!(ALL_SURFACES[i as usize].index(), i);
assert!(Surface::from_index(i as u8) == Some(ALL_SURFACES[i as usize]));
}
assert!(Surface::from_index(9).is_none());
Ok(())
});
}

#[test]
fn out_of_range_tokens_dims_font_slots_and_theme_ids_fail_closed() {
rt::testing::check(|| {
let mut draft = dark_draft(0);
assert!(!draft.set_color_rgb(TokColor { ix: 512 }, 0xffffff));
assert!(!draft.set_color_rgba(TokColor { ix: 65535 }, 0xffff_ffff));
assert!(!draft.set_color_rgb_alpha(TokColor { ix: 512 }, 0xffffff, 128));
assert!(!draft.set_dim(TokDim { ix: 128 }, Pt64::from_pt(4)));
assert!(!draft.set_dim(TokDim { ix: 0 }, Pt64::from_raw(i32::MAX as i64 + 1)));
let zero_f: f32 = 0.0;
assert!(!draft.set_dim_pt(TokDim { ix: 0 }, zero_f / zero_f));
assert!(!draft.set_dim_pt(TokDim { ix: 0 }, 1.0 / zero_f));
assert!(!draft.set_dim_pt(TokDim { ix: 0 }, 40_000_000.0));
assert!(draft.set_dim_pt(TokDim { ix: 64 }, -2.25));
assert!(!draft.set_face(FontSlot::App(11), FaceId { ix: 9 }));
assert!(draft.set_face(FontSlot::App(10), FaceId { ix: 77 }));
let mut bank = ThemeBank::new();
let Ok(id) = bank.install(&draft, &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.color(id, TokColor { ix: 512 }, Surface::Canvas).is_none());
assert!(bank.dim(id, TokDim { ix: 64 }) == Some(Pt64::from_raw(-144)));
assert!(bank.dim(id, TokDim { ix: 128 }).is_none());
assert!(bank.face(id, FontSlot::App(10)) == (Some(FaceId { ix: 77 })));
assert!(bank.face(id, FontSlot::App(0)).is_none());
assert!(bank.face(id, FontSlot::App(11)).is_none());
let missing = ThemeId { ix: 1 };
assert!(bank.table(missing).is_none());
assert!(bank.color(missing, TOK_SURFACE_BASE, Surface::Canvas).is_none());
assert!(bank.dim(missing, TOK_DIM_SPACE_XS).is_none());
assert!(bank.face(missing, FontSlot::Ui).is_none());
assert!(bank.stamp_for(missing, Surface::Canvas).is_none());
assert!(matches!(bank.select(missing), Err(ThemeError::MissingTheme)));
assert!(matches!(bank.replace(missing, &draft, &empty_ns(), &empty_checks()), Err(ThemeError::MissingTheme)));
assert!(TokColor::from_tone(Tone::Inherit) == TOK_SURFACE_BASE);
assert!(TokColor::from_ink(Ink::Title) == TOK_INK_TEXT);
assert!(TokColor::from_ink(Ink::Code(Tok::Keyword)) == TOK_INK_LINK);
assert!(TOK_SURFACE_BASE.is_kit() && !TOK_SURFACE_BASE.is_app());
assert!((TokColor { ix: 256 }).is_app() && !(TokColor { ix: 256 }).is_kit());
assert!(!(TokColor { ix: 512 }).is_valid());
assert!((TokDim { ix: 63 }).is_kit() && (TokDim { ix: 64 }).is_app());
assert!(!(TokDim { ix: 128 }).is_valid());
Ok(())
});
}

#[test]
fn install_rejects_low_contrast_f32_rounding_boundary_translucent_backdrop_and_invalid_floors() {
rt::testing::check(|| {
let mut bank = ThemeBank::new();
// Unreadable low-contrast pair on Canvas.
let mut low = dark_draft(0);
assert!(low.set_color_rgb(TOK_INK_TEXT, 0x15181c));
assert!(matches!(bank.install(&low, &empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Err(ThemeError::ContrastBelowFloor)));
// Strict f64 boundary (0x458301 on 0x000000 rounds up to 4.5 in f32, strictly below in f64).
let mut edge = dark_draft(0);
assert!(edge.set_color_rgb(TOK_SURFACE_BASE, 0x000000));
assert!(edge.set_color_rgb(TOK_INK_TEXT, 0x458301));
assert!(matches!(bank.install(&edge, &empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Err(ThemeError::ContrastBelowFloor)));
// SurfaceRow remap introducing low contrast only on Popover is caught.
let mut bad_pop = dark_draft(0);
bad_pop.set_surface(Surface::Popover, SurfaceRow { fill: TOK_SURFACE_BASE, ink: TOK_SURFACE_RAISED, ..SurfaceRow::identity() });
assert!(matches!(bank.install(&bad_pop, &empty_ns(), &surface_ink_checks(CONTRAST_FLOOR_AA)), Err(ThemeError::ContrastBelowFloor)));
// Mid-grey foreground (L~0.216) sits inside 50%-black glass's backdrop span [0.0, ~0.498],
// so some opaque backdrop matches it exactly (worst-case contrast 1.0:1).
let mut glass = dark_draft(0);
assert!(glass.set_color_rgb_alpha(TOK_SURFACE_BASE, 0x000000, 128));
assert!(glass.set_color_rgb_alpha(TOK_INK_TEXT, 0x808080, 255));
assert!(matches!(bank.install(&glass, &empty_ns(), &[ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 1.01 }]), Err(ThemeError::ContrastBelowFloor)));
// Translucent white over opaque black is composited in linear luminance:
// alpha 32 -> L~0.1255, contrast ~3.51:1 (fails AA); alpha 64 -> L~0.251, contrast ~6.02:1 (passes AA).
let mut faint_alpha = dark_draft(0);
assert!(faint_alpha.set_color_rgb(TOK_SURFACE_BASE, 0x000000));
assert!(faint_alpha.set_color_rgb_alpha(TOK_INK_TEXT, 0xffffff, 32));
assert!(matches!(bank.install(&faint_alpha, &empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Err(ThemeError::ContrastBelowFloor)));
assert!(faint_alpha.set_color_rgb_alpha(TOK_INK_TEXT, 0xffffff, 64));
assert!(matches!(faint_alpha.bake(&empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Ok(_)));
// Opaque white over 50%-black glass over white backdrop has bg1=0.5, contrast=1.05/0.55<2 -> fails AA.
let mut glass_half = dark_draft(0);
assert!(glass_half.set_color_rgb_alpha(TOK_SURFACE_BASE, 0x000000, 128));
assert!(glass_half.set_color_rgb_alpha(TOK_INK_TEXT, 0xffffff, 255));
assert!(matches!(bank.install(&glass_half, &empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Err(ThemeError::ContrastBelowFloor)));
// Opaque white over 90%-black glass has worst-case bg1~0.10, contrast~1.05/0.15=7.0 -> passes AA.
let mut glass_dark = dark_draft(0);
assert!(glass_dark.set_color_rgb_alpha(TOK_SURFACE_BASE, 0x000000, 230));
assert!(glass_dark.set_color_rgb_alpha(TOK_INK_TEXT, 0xffffff, 255));
assert!(matches!(glass_dark.bake(&empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Ok(_)));
// Invalid contrast floors fail closed.
let good = dark_draft(0);
let zero: f64 = 0.0;
assert!(matches!(bank.install(&good, &empty_ns(), &[ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 0.9 }]), Err(ThemeError::InvalidContrastFloor)));
assert!(matches!(bank.install(&good, &empty_ns(), &[ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: 22.0 }]), Err(ThemeError::InvalidContrastFloor)));
assert!(matches!(bank.install(&good, &empty_ns(), &[ContrastCheck { fg: TOK_INK_TEXT, bg: TOK_SURFACE_BASE, surface: Surface::Canvas, min_ratio: zero / zero }]), Err(ThemeError::InvalidContrastFloor)));
// Failed installs leave the bank untouched.
assert!(bank.is_empty());
assert_eq!(bank.epoch(), 0);
Ok(())
});
}

#[test]
fn install_validates_key_namespaces_surface_row_bounds_required_ui_face_and_bank_capacity() {
rt::testing::check(|| {
let mut bank = ThemeBank::with_capacity(1);
assert_eq!(bank.capacity(), 1);
// Reserved bits on key.
let mut bad_key = dark_draft(0);
bad_key.set_key(ThemeKey { bits: 1u64 << 30 });
assert!(matches!(bank.install(&bad_key, &empty_ns(), &empty_checks()), Err(ThemeError::InvalidKey)));
// Missing FontSlot.Ui on a blank draft.
let no_face = ThemeDraft::new(ThemeKey::zero());
assert!(matches!(bank.install(&no_face, &empty_ns(), &empty_checks()), Err(ThemeError::FaceMissing)));
// Namespace errors: empty name, kit overlap, past-end range, duplicate name, pairwise overlap.
let good = dark_draft(0);
assert!(matches!(bank.install(&good, &[TokNs { name: Str::new(), color_base: 256, color_len: 4, dim_base: 64, dim_len: 0 }], &empty_checks()), Err(ThemeError::InvalidNamespace)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("bad"), color_base: 255, color_len: 1, dim_base: 64, dim_len: 0 }], &empty_checks()), Err(ThemeError::TokCollision)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("bad"), color_base: 256, color_len: 0, dim_base: 63, dim_len: 1 }], &empty_checks()), Err(ThemeError::TokCollision)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("big"), color_base: 500, color_len: 13, dim_base: 64, dim_len: 0 }], &empty_checks()), Err(ThemeError::RampRange)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("bigd"), color_base: 256, color_len: 0, dim_base: 120, dim_len: 9 }], &empty_checks()), Err(ThemeError::RampRange)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("dup"), color_base: 256, color_len: 4, dim_base: 64, dim_len: 0 }, TokNs { name: Str::lit("dup"), color_base: 260, color_len: 4, dim_base: 64, dim_len: 0 }], &empty_checks()), Err(ThemeError::TokCollision)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("a"), color_base: 256, color_len: 8, dim_base: 64, dim_len: 0 }, TokNs { name: Str::lit("b"), color_base: 263, color_len: 4, dim_base: 64, dim_len: 0 }], &empty_checks()), Err(ThemeError::TokCollision)));
// TokNs offset helper bounds.
let slack = TokNs { name: Str::lit("slack"), color_base: 256, color_len: 32, dim_base: 96, dim_len: 8 };
assert!(slack.color(0) == (Some(TokColor { ix: 256 })));
assert!(slack.color(31) == (Some(TokColor { ix: 287 })));
assert!(slack.color(32).is_none());
assert!(slack.dim(7) == (Some(TokDim { ix: 103 })));
assert!(slack.dim(8).is_none());
// Out-of-range SurfaceRow target fails closed with RampRange.
let mut bad_row = dark_draft(0);
bad_row.set_surface(Surface::Menu, SurfaceRow { hover: TokColor { ix: 512 }, ..SurfaceRow::identity() });
assert!(matches!(bank.install(&bad_row, &empty_ns(), &empty_checks()), Err(ThemeError::RampRange)));
// u16 base + len overflow fails closed with RampRange instead of wrapping.
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("wrap"), color_base: 65530, color_len: 10, dim_base: 64, dim_len: 0 }], &empty_checks()), Err(ThemeError::RampRange)));
assert!(matches!(bank.install(&good, &[TokNs { name: Str::lit("da"), color_base: 256, color_len: 0, dim_base: 64, dim_len: 8 }, TokNs { name: Str::lit("db"), color_base: 256, color_len: 0, dim_base: 71, dim_len: 4 }], &empty_checks()), Err(ThemeError::TokCollision)));
// Out-of-range ContrastCheck token fails closed with RampRange.
assert!(matches!(bank.install(&good, &empty_ns(), &[ContrastCheck::aa(TokColor { ix: 512 }, TOK_SURFACE_BASE, Surface::Canvas)]), Err(ThemeError::RampRange)));
// BankFull on exceeding capacity (including zero-capacity bank).
let mut zero_bank = ThemeBank::with_capacity(0);
assert!(matches!(zero_bank.install(&good, &empty_ns(), &empty_checks()), Err(ThemeError::BankFull)));
let slack_ns = [slack];
assert!(matches!(bank.install(&good, &slack_ns, &empty_checks()), Ok(_)));
assert!(matches!(bank.install(&good, &slack_ns, &empty_checks()), Err(ThemeError::BankFull)));
assert_eq!(bank.len(), 1);
Ok(())
});
}

#[test]
fn resolve_key_selects_best_lexicographic_match_with_platform_any_fallback_and_deterministic_ties() {
rt::testing::check(|| {
let mut bank = ThemeBank::new();
let q_mac_dark = must_pack(ThemeAxes { brand: 2, scheme: SCHEME_DARK, contrast: CONTRAST_HIGH, density: DENSITY_COMPACT, motion: MOTION_REDUCED, platform: PLATFORM_MACOS });
assert!(bank.resolve_key(q_mac_dark).is_none());
assert!(bank.resolve_exact(q_mac_dark).is_none());
let k_light_same_brand = must_pack(ThemeAxes { brand: 2, scheme: SCHEME_LIGHT, contrast: CONTRAST_HIGH, density: DENSITY_COMPACT, motion: MOTION_REDUCED, platform: PLATFORM_MACOS });
let k_dark_other_brand = must_pack(ThemeAxes { brand: 9, scheme: SCHEME_DARK, contrast: 0, density: 0, motion: 0, platform: 0 });
let k_dark_brand_win = must_pack(ThemeAxes { brand: 2, scheme: SCHEME_DARK, contrast: CONTRAST_HIGH, platform: PLATFORM_WINDOWS, density: 0, motion: 0 });
let k_dark_brand_any = must_pack(ThemeAxes { brand: 2, scheme: SCHEME_DARK, contrast: CONTRAST_HIGH, platform: PLATFORM_ANY, density: 0, motion: 0 });
let k_dark_brand_any_dup = k_dark_brand_any;
let k_exact = q_mac_dark;
let Ok(id_light) = bank.install(&ThemeDraft::from_spec(k_light_same_brand, &ThemeSpec::light()), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.resolve_key(q_mac_dark) == Some(id_light));
// Scheme beats brand + contrast + platform + motion + density.
let Ok(id_dark_other) = bank.install(&ThemeDraft::from_spec(k_dark_other_brand, &ThemeSpec::dark()), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.resolve_key(q_mac_dark) == Some(id_dark_other));
// Matching brand + contrast wins even on Windows.
let Ok(id_win) = bank.install(&ThemeDraft::from_spec(k_dark_brand_win, &ThemeSpec::dark()), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.resolve_key(q_mac_dark) == Some(id_win));
// PLATFORM_ANY beats mismatched PLATFORM_WINDOWS.
let Ok(id_any) = bank.install(&ThemeDraft::from_spec(k_dark_brand_any, &ThemeSpec::dark()), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.resolve_key(q_mac_dark) == Some(id_any));
// Tie breaks toward the earlier ThemeId.
let _ = bank.install(&ThemeDraft::from_spec(k_dark_brand_any_dup, &ThemeSpec::dark()), &empty_ns(), &empty_checks())?;
assert!(bank.resolve_key(q_mac_dark) == Some(id_any));
// Exact match beats all fallbacks.
assert!(bank.resolve_exact(q_mac_dark).is_none());
let Ok(id_exact) = bank.install(&ThemeDraft::from_spec(k_exact, &ThemeSpec::dark()), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.resolve_key(q_mac_dark) == Some(id_exact));
assert!(bank.resolve_exact(q_mac_dark) == Some(id_exact));
// Malformed query with reserved bits returns .None.
let dirty_q = ThemeKey { bits: q_mac_dark.bits | (1u64 << 40) };
assert!(bank.resolve_key(dirty_q).is_none());
assert!(bank.resolve_exact(dirty_q).is_none());
Ok(())
});
}

#[test]
fn themestamp_bumps_monotonically_on_active_swaps_and_active_replacements() {
rt::testing::check(|| {
let mut bank = ThemeBank::new();
assert!(bank.active().is_none());
assert!(bank.active_table().is_none());
assert!(bank.active_stamp(Surface::Canvas).is_none());
let Ok(a) = bank.install(&dark_draft(0), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert_eq!(bank.epoch(), 0);
let Ok(s1) = bank.select(a) else {
assert!(false);
return Ok(());
};
assert!(s1.epoch == 1 && s1.theme == a && s1.table_rev == 1 && s1.surface == Surface::Canvas);
assert!(bank.active() == Some(a));
assert!(bank.active_stamp(Surface::Canvas) == Some(s1));
// No-op re-select does not bump epoch.
let Ok(s1_again) = bank.select(a) else {
assert!(false);
return Ok(());
};
assert!(s1_again == s1);
// Installing an inactive theme does not disturb the active stamp; stamps differ by ThemeId.
let Ok(b) = bank.install(&dark_draft(1), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(bank.active_stamp(Surface::Canvas) == Some(s1));
assert!(bank.stamp_for(b, Surface::Canvas) != Some(s1));
// Swapping A -> B -> A yields strictly increasing epochs and distinct stamps.
let Ok(s2) = bank.select(b) else {
assert!(false);
return Ok(());
};
assert!(s2.epoch == 2 && s2.theme == b && s2 != s1);
let Ok(s3) = bank.select(a) else {
assert!(false);
return Ok(());
};
assert!(s3.epoch == 3 && s3.theme == a && s3 != s1 && s3 != s2);
// Replacing inactive B bumps B's table_rev without bumping active A's epoch.
let Ok(sb_rep) = bank.replace(b, &dark_draft(1), &empty_ns(), &empty_checks()) else {
assert!(false);
return Ok(());
};
assert!(sb_rep.table_rev == 2 && sb_rep.epoch == 3);
assert!(bank.active_stamp(Surface::Canvas) == Some(s3));
// Failed replace leaves A's rev, key, and bank epoch untouched.
let mut bad_a = dark_draft(99);
assert!(bad_a.set_color_rgb(TOK_INK_TEXT, 0x0f1216));
assert!(matches!(bank.replace(a, &bad_a, &empty_ns(), &[ContrastCheck::aa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)]), Err(ThemeError::ContrastBelowFloor)));
assert!(bank.active_stamp(Surface::Canvas) == Some(s3));
if let Some(atbl) = bank.active_table() {
assert!(atbl.key().brand() == 0 && atbl.rev() == 1);
} else {
assert!(false);
}
// Replacing active A bumps both table_rev and epoch.
let sa_rep = bank.replace(a, &dark_draft(0), &empty_ns(), &empty_checks())?;
assert!(sa_rep.table_rev == 2 && sa_rep.epoch == 4 && sa_rep != s3);
// Surface reparenting produces a distinct stamp without mutating the bank.
let s_side = sa_rep.with_surface(Surface::Sidebar);
assert!(s_side != sa_rep && s_side.surface == Surface::Sidebar);
Ok(())
});
}

pub(crate) fn za_lookup_round(bank: &ThemeBank, id: ThemeId, query: ThemeKey) -> u32 {
let _budget = AllocBudget::new(0);
let found = bank.resolve_key(query);
let exact = bank.resolve_exact(query);
let c = bank.color(id, TOK_SURFACE_BASE, Surface::Sidebar);
let d = bank.dim(id, TOK_DIM_SPACE_LG);
let f = bank.face(id, FontSlot::Mono);
let st = bank.active_stamp(Surface::Canvas);
let _ = bank.stamp_for(id, Surface::Modal);
let raw = if let Some(tbl) = bank.table(id) {
let _ = tbl.key();
let _ = tbl.rev();
let _ = tbl.surface(Surface::Canvas);
let _ = tbl.color(TOK_SURFACE_BASE, Surface::Sidebar);
let _ = tbl.dim(TOK_DIM_SPACE_LG);
let _ = tbl.face(FontSlot::Mono);
tbl.raw_color(TOK_INK_TEXT).unwrap_or(0)
} else {
0
};
let _ = if let Some(atbl) = bank.active_table() {
atbl.rev()
} else {
0
};
let mut acc: u32 = raw;
if let Some(fid) = found {
acc ^= fid.ix as u32;
}
if let Some(eid) = exact {
acc ^= ((eid.ix as u32) << 1);
}
if let Some(cv) = c {
acc ^= cv;
}
if let Some(dv) = d {
acc ^= dv.to_i32_sat() as u32;
}
if let Some(fv) = f {
acc ^= fv.ix as u32;
}
if let Some(sv) = st {
acc ^= sv.table_rev;
}
acc
}

#[test]
fn all_themebank_and_themetable_lookups_execute_with_zero_heap_allocations() {
rt::testing::check(|| {
let mut bank = ThemeBank::new();
let query = must_pack(ThemeAxes { brand: 3, scheme: SCHEME_DARK, contrast: 0, density: 0, motion: 0, platform: 0 });
let mut draft = ThemeDraft::from_spec(query, &ThemeSpec::dark());
assert!(draft.set_face(FontSlot::Mono, FaceId { ix: 2 }));
let id = bank.install(&draft, &empty_ns(), &kit_contrast_checks())?;
let _ = bank.select(id)?;
let r1 = za_lookup_round(&bank, id, query);
let r2 = za_lookup_round(&bank, id, query);
assert_eq!(r1, r2);
let st = za_select(&mut bank, id)?;
assert!(st.theme == id);
Ok(())
});
}

pub(crate) fn za_select(bank: &mut ThemeBank, id: ThemeId) -> Result<ThemeStamp, ThemeError> {
let _budget = AllocBudget::new(0);
bank.select(id)
}
