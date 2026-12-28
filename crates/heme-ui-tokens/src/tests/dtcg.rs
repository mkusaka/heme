//! `pkg/ui_tokens/dtcg_tests.blood`.
use crate::*;

pub(crate) fn abs_diff_u32(a: u32, b: u32) -> u32 {
if a >= b {
a - b
} else {
b - a
}
}

pub(crate) fn chan_close(got: u32, want: u32, tol: u32) -> bool {
let dr = abs_diff_u32((got >> 24) & 255, (want >> 24) & 255);
let dg = abs_diff_u32((got >> 16) & 255, (want >> 16) & 255);
let db = abs_diff_u32((got >> 8) & 255, (want >> 8) & 255);
let da = abs_diff_u32(got & 255, want & 255);
dr <= tol && dg <= tol && db <= tol && da == 0
}

pub(crate) fn srgb_byte_to_lin(b: u32) -> f64 {
let c: f64 = b as f64 / 255.0;
if c <= 0.04045 {
c / 12.92
} else {
rt::math::pow((c + 0.055) / 1.055, 2.4)
}
}

pub(crate) fn rgba8_to_oklch(rgba: u32) -> (f64, f64, f64) {
let r = srgb_byte_to_lin((rgba >> 24) & 255);
let g = srgb_byte_to_lin((rgba >> 16) & 255);
let b = srgb_byte_to_lin((rgba >> 8) & 255);
let l = rt::math::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
let m = rt::math::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
let s = rt::math::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
let ol = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
let oa = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
let ob = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
let c = rt::math::hypot(oa, ob);
let h = rt::f64_::rem_euclid((rt::math::atan2(ob, oa) * (180.0 / std::f64::consts::PI)), 360.0);
(ol, c, h)
}

pub(crate) fn must_oklch(l: f64, c: f64, h: f64, a: f64) -> u32 {
match oklch_to_srgba8(l, c, h, a) {
Ok(v) => v,
Err(_) => {
assert!(false);
0
},
}
}

pub(crate) fn must_parse(src: &str) -> DtcgDoc {
match parse_dtcg(src) {
Ok(d) => d,
Err(_) => {
assert!(false);
DtcgDoc { tokens: Vec::new() }
},
}
}

pub(crate) fn must_resolve(src: &str) -> Result<ResolvedTokens, DtcgError> {
let doc = match parse_dtcg(src) {
Ok(d) => d,
Err(e) => return Err(e),
};
match resolve_dtcg(&doc) {
Ok(r) => Ok(r),
Err(e) => Err(e),
}
}

pub(crate) fn must_emit(resolved: &ResolvedTokens, ns: &str) -> Str {
match emit_tokens_blood(resolved, ns) {
Ok(code) => code,
Err(_) => {
assert!(false);
Str::new()
},
}
}

#[test]
fn oklch_to_srgba8_converts_reference_black_white_alpha_and_srgb_primaries() {
rt::testing::check(|| {
assert!(oklch_to_srgba8(0.0, 0.0, 0.0, 1.0) == Ok(0x0000_00ff));
assert!(oklch_to_srgba8(1.0, 0.0, 0.0, 1.0) == Ok(0xffff_ffff));
assert!(oklch_to_srgba8(0.0, 0.4, 120.0, 0.5) == Ok(0x0000_0080));
assert!(oklch_to_srgba8(1.0, 0.4, 240.0, 0.5) == Ok(0xffff_ff80));
assert!(oklch_to_srgba8(0.5, 0.0, 0.0, 0.0) == Ok(0x6363_6300));
assert!(oklch_to_srgba8(0.5, 0.0, 0.0, 0.5) == Ok(0x6363_6380));
// sRGB primary and secondary round-trips within +-1/255.
let red = must_oklch(0.6279553606, 0.2576833077, 29.2338851923, 1.0);
let green = must_oklch(0.8664396115, 0.2948272403, 142.4953388878, 1.0);
let blue = must_oklch(0.4520137184, 0.3132143717, 264.0520206381, 1.0);
let cyan = must_oklch(0.9053992301, 0.1545500111, 194.7689479320, 1.0);
let magenta = must_oklch(0.7016738559, 0.3224909648, 328.3634179235, 1.0);
let yellow = must_oklch(0.9679827203, 0.2110059077, 109.7692320765, 1.0);
assert!(chan_close(red, 0xff00_00ff, 1));
assert!(chan_close(green, 0x00ff_00ff, 1));
assert!(chan_close(blue, 0x0000_ffff, 1));
assert!(chan_close(cyan, 0x00ff_ffff, 1));
assert!(chan_close(magenta, 0xff00_ffff, 1));
assert!(chan_close(yellow, 0xffff_00ff, 1));
// Hue wrapping (negative and >360 degrees).
assert_eq!(must_oklch(0.65, 0.15, -30.0, 1.0), must_oklch(0.65, 0.15, 330.0, 1.0));
assert_eq!(must_oklch(0.65, 0.15, 390.0, 1.0), must_oklch(0.65, 0.15, 30.0, 1.0));
Ok(())
});
}

#[test]
fn oklch_to_srgba8_gamut_maps_high_chroma_colors_preserving_hue_and_lightness() {
rt::testing::check(|| {
let mapped = must_oklch(0.7, 0.4, 150.0, 1.0);
assert!(chan_close(mapped, 0x00be_58ff, 1));
let (ol, oc, oh) = rgba8_to_oklch(mapped);
assert!((ol - 0.7).abs() < 0.01);
assert!(oc > 0.15 && oc < 0.25);
assert!((oh - 150.0).abs() < 1.0);
// Extreme finite chroma clamps cleanly without overflowing or returning NaN.
let huge = must_oklch(0.7, 1.0e200, 150.0, 1.0);
assert_eq!(huge, mapped);
Ok(())
});
}

#[test]
fn oklch_to_srgba8_rejects_nan_inf_and_out_of_range_inputs() {
rt::testing::check(|| {
let nan_v = f64::NAN;
let inf_v = f64::INFINITY;
let ninf_v = f64::NEG_INFINITY;
assert!(matches!(oklch_to_srgba8(nan_v, 0.0, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, nan_v, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, 0.1, nan_v, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, 0.1, 0.0, nan_v), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(inf_v, 0.0, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, inf_v, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, 0.1, ninf_v, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, 0.1, 0.0, inf_v), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(-0.001, 0.0, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(1.001, 0.0, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, -0.001, 0.0, 1.0), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, 0.0, 0.0, -0.001), Err(DtcgError::InvalidColor(..))));
assert!(matches!(oklch_to_srgba8(0.5, 0.0, 0.0, 1.001), Err(DtcgError::InvalidColor(..))));
Ok(())
});
}

#[test]
fn parse_dtcg_supports_hex_oklch_css_dtcg_color_objects_dimensions_numbers_and_fontfamily() {
rt::testing::check(|| {
let src = r##"{
        "$description": "Root token file",
        "primitive": {
            "color": {
                "$type": "color",
                "$description": "Color ramp",
                "rgb3": { "$value": "#f0a" },
                "rgba4": { "$value": "#f0a8" },
                "rgb6": { "$value": "#112233" },
                "rgba8": { "$value": "#11223344" },
                "ok_deg": { "$value": "oklch(0 0 0)" },
                "ok_pct": { "$value": "OKLCH( 100%  0  180deg / 50% )" },
                "ok_rad": { "$value": "oklch(0.65 0.15 3.141592653589793rad/0.5)" },
                "ok_turn": { "$value": "oklch(0.65 0.15 0.5turn / 50%)" },
                "obj_oklch": {
                    "$value": { "colorSpace": "oklch", "components": [0.7, 0.4, 150], "alpha": 1.0, "hex": "#00be58" }
                },
                "obj_srgb": {
                    "$value": { "colorSpace": "srgb", "components": [1.0, 0.0, 0.5], "alpha": 0.5 }
                }
            },
            "dim": {
                "$type": "dimension",
                "px": { "$value": "12px" },
                "pt": { "$value": "1.5pt" },
                "rem": { "$value": "1.25rem" },
                "dp": { "$value": "-4dp" },
                "override_num": { "$type": "number", "$value": 1.5, "$description": "overrides inherited type" }
            },
            "num": {
                "$type": "number",
                "zero": { "$value": 0 },
                "neg_zero": { "$value": -0.0 },
                "pi": { "$value": 3.25 }
            },
            "font": {
                "$type": "fontFamily",
                "single": { "$value": "Inter" },
                "stack": { "$value": ["JetBrains Mono", "monospace"] }
            }
        }
    }"##;
let r = must_resolve(src)?;
assert!(r.color("primitive.color.rgb3") == Some(0xff00_aaff));
assert!(r.color("primitive.color.rgba4") == Some(0xff00_aa88));
assert!(r.color("primitive.color.rgb6") == Some(0x1122_33ff));
assert!(r.color("primitive.color.rgba8") == Some(0x1122_3344));
assert!(r.color("primitive.color.ok_deg") == Some(0x0000_00ff));
assert!(r.color("primitive.color.ok_pct") == Some(0xffff_ff80));
assert!(r.color("primitive.color.ok_rad") == r.color("primitive.color.ok_turn"));
assert!(r.color("primitive.color.obj_oklch") == Some(must_oklch(0.7, 0.4, 150.0, 1.0)));
assert!(r.color("primitive.color.obj_srgb") == Some(0xff00_8080));
assert!(r.dim("primitive.dim.px") == (Some(Pt64 { raw: 768 })));
assert!(r.dim("primitive.dim.pt") == (Some(Pt64 { raw: 96 })));
assert!(r.dim("primitive.dim.rem") == (Some(Pt64 { raw: 1280 })));
assert!(r.dim("primitive.dim.dp") == (Some(Pt64 { raw: -256 })));
assert!(r.number("primitive.dim.override_num") == Some(1.5));
assert!(r.dim("primitive.dim.override_num").is_none());
assert!(r.number("primitive.num.zero") == Some(0.0));
assert!(r.number("primitive.num.neg_zero") == Some(0.0));
assert!(r.number("primitive.num.pi") == Some(3.25));
assert!(matches!(r.font_family("primitive.font.single"), Some(f1) if f1 == "Inter"));
assert!(matches!(r.font_family("primitive.font.stack"), Some(f2) if f2 == "JetBrains Mono"));
assert!(r.color("primitive.missing").is_none());
Ok(())
});
}

#[test]
fn resolve_dtcg_resolves_multi_hop_aliases_flags_primitive_private_and_enforces_tiers() {
rt::testing::check(|| {
let src = r##"{
        "primitive": {
            "gray": { "$type": "color", "900": { "$value": "#111827" } },
            "space": { "$type": "dimension", "md": { "$value": "12px" } }
        },
        "semantic": {
            "surface": { "$type": "color", "base": { "$value": "{primitive.gray.900}" } },
            "gap": { "$value": "{primitive.space.md}" }
        },
        "component": {
            "card": {
                "bg": { "$type": "color", "$value": "{semantic.surface.base}" },
                "pad": { "$value": "{semantic.gap}" },
                "border": { "$type": "dimension", "$value": "1px" }
            }
        }
    }"##;
let r = must_resolve(src)?;
assert_eq!(r.len(), 7);
assert!(r.color("primitive.gray.900") == Some(0x1118_27ff));
assert!(r.color("semantic.surface.base") == Some(0x1118_27ff));
assert!(r.color("component.card.bg") == Some(0x1118_27ff));
assert!(r.dim("semantic.gap") == (Some(Pt64 { raw: 768 })));
assert!(r.dim("component.card.pad") == (Some(Pt64 { raw: 768 })));
assert!(r.dim("component.card.border") == (Some(Pt64 { raw: 64 })));
assert!(matches!(r.get_view("primitive.gray.900"), Some(pt) if pt.is_private && pt.tier == DtcgTier::Primitive));
assert!(matches!(r.get_view("semantic.surface.base"), Some(st) if !st.is_private && st.tier == DtcgTier::Semantic));
assert!(matches!(r.get_view("component.card.bg"), Some(ct) if !ct.is_private && ct.tier == DtcgTier::Component));
Ok(())
});
}

#[test]
fn resolve_dtcg_rejects_semantic_literals_missing_aliases_type_mismatches_cycles_and_unknown_tiers() {
rt::testing::check(|| {
let sem_lit = must_parse(r##"{
        "semantic": { "bg": { "$type": "color", "$value": "#ffffff" } }
    }"##);
assert!(matches!(resolve_dtcg(&sem_lit), Err(e1) if e1 == DtcgError::SemanticLiteral(Str::lit("semantic.bg"))));
let sem_dim_lit = must_parse(r#"{
        "semantic": { "pad": { "$type": "dimension", "$value": "8px" } }
    }"#);
assert!(matches!(resolve_dtcg(&sem_dim_lit), Err(e2) if e2 == DtcgError::SemanticLiteral(Str::lit("semantic.pad"))));
let missing = must_parse(r#"{
        "semantic": { "bg": { "$type": "color", "$value": "{primitive.nope}" } }
    }"#);
assert!(matches!(resolve_dtcg(&missing), Err(e3) if e3 == (DtcgError::MissingAlias { from: Str::lit("semantic.bg"), target: Str::lit("primitive.nope") })));
let mismatch = must_parse(r#"{
        "primitive": { "sp": { "$type": "dimension", "$value": "8px" } },
        "semantic": { "bg": { "$type": "color", "$value": "{primitive.sp}" } }
    }"#);
assert!(matches!(resolve_dtcg(&mismatch), Err(e4) if e4 == (DtcgError::AliasTypeMismatch { from: Str::lit("semantic.bg"), target: Str::lit("primitive.sp") })));
let cycle = must_parse(r#"{
        "semantic": {
            "a": { "$value": "{semantic.b}" },
            "b": { "$value": "{semantic.a}" }
        }
    }"#);
assert!(matches!(resolve_dtcg(&cycle), Err(DtcgError::AliasCycle(..))));
let self_cycle = must_parse(r#"{
        "semantic": { "a": { "$value": "{semantic.a}" } }
    }"#);
assert!(matches!(resolve_dtcg(&self_cycle), Err(e5) if e5 == DtcgError::AliasCycle(Str::lit("semantic.a"))));
let unknown_tier = must_parse(r#"{
        "custom": { "x": { "$type": "number", "$value": 7 } }
    }"#);
assert!(matches!(resolve_dtcg(&unknown_tier), Err(e6) if e6 == DtcgError::UnknownTier(Str::lit("custom.x"))));
assert!(matches!(resolve_dtcg_with(&unknown_tier, TierPolicy::AllowOther), Ok(custom_r) if custom_r.number("custom.x") == Some(7.0)));
Ok(())
});
}

#[test]
fn parse_dtcg_rejects_nesting_depth_past_max_dtcg_depth_and_malformed_values() {
rt::testing::check(|| {
// Build depth 32 (allowed) and depth 33 (rejected).
let mut d32_open: Str = Str::new();
let mut d32_close: Str = Str::new();
for _ in 0u64..31 {
d32_open.push_str("{\"g\":");
d32_close.push_str("}");
}
let ok_src: Str = rt::text(&[&d32_open, &"{\"leaf\":{\"\x24type\":\"color\",\"\x24value\":{\"colorSpace\":\"oklch\",\"components\":[0.5,0.1,120]}}}", &d32_close]);
let ok_doc = must_parse(&ok_src);
assert_eq!(ok_doc.len(), 1);
let bad_src: Str = rt::text(&[&"{\"g\":", &ok_src, &"}"]);
assert!(matches!(parse_dtcg(&bad_src), Err(DtcgError::DepthExceeded { .. })));
// Malformed / non-finite / overflow cases.
assert!(parse_dtcg("[]") == Err(DtcgError::RootNotObject));
assert!(matches!(parse_dtcg("{bad"), Err(DtcgError::InvalidJson { .. })));
assert!(matches!(parse_dtcg(r##"{"primitive":{"a":{"$type":"color","$value":"#12"}}}"##), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"color","$value":"oklch(NaN 0 0)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"color","$value":"oklch(0.5 inf 0)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"color","$value":"oklch(0.5 0 0 / )"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"dimension","$value":"1e30px"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"dimension","$value":"NaNpx"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"dimension","$value":"12"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"dimension","$value":"12 px"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"number","$value":1e400}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"color","$value":"{}"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"color","$value":"{a..b}"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r##"{"primitive":{"a":{"$value":"#fff"}}}"##), Err(DtcgError::MissingType(..))));
assert!(matches!(parse_dtcg(r#"{"primitive":{"a":{"$type":"bogus","$value":"x"}}}"#), Err(DtcgError::UnknownType { .. })));
assert!(matches!(parse_dtcg(r##"{"primitive":{"a":{"$type":"color","$value":"#fff","child":{"$value":"#000"}}}}"##), Err(DtcgError::MixedGroupAndToken(..))));
assert!(matches!(parse_dtcg(r##"{"primitive":{"a":{"$type":"color","$value":"#fff","$bogus":1}}}"##), Err(DtcgError::InvalidKey { .. })));
assert!(matches!(parse_dtcg(r##"{"primitive":{"a.b":{"$type":"color","$value":"#fff"}}}"##), Err(DtcgError::InvalidKey { .. })));
Ok(())
});
}

#[test]
fn emit_tokens_blood_is_deterministic_across_shuffled_key_order_separates_priv_pub_and_rejects_collisions() {
rt::testing::check(|| {
let src_a = r##"{
        "primitive": {
            "gray-900": { "$type": "color", "$value": "#111827" },
            "space-md": { "$type": "dimension", "$value": "12px" },
            "ratio": { "$type": "number", "$value": 1.5 },
            "font-ui": { "$type": "fontFamily", "$value": "Inter \"Pro\" $v" }
        },
        "semantic": {
            "bg": { "$type": "color", "$value": "{primitive.gray-900}" }
        },
        "component": {
            "btn-pad": { "$type": "dimension", "$value": "{primitive.space-md}" }
        }
    }"##;
let src_b = r##"{
        "component": {
            "btn-pad": { "$value": "{primitive.space-md}", "$type": "dimension" }
        },
        "semantic": {
            "bg": { "$value": "{primitive.gray-900}", "$type": "color" }
        },
        "primitive": {
            "font-ui": { "$value": "Inter \"Pro\" $v", "$type": "fontFamily" },
            "ratio": { "$value": 1.5, "$type": "number" },
            "space-md": { "$value": "12px", "$type": "dimension" },
            "gray-900": { "$value": "#111827", "$type": "color" }
        }
    }"##;
let ra = must_resolve(src_a)?;
let rb = must_resolve(src_b)?;
let out_a = must_emit(&ra, "app.tokens");
let out_b = must_emit(&rb, "app.tokens");
assert_eq!(&*out_a, &*out_b);
assert!(out_a.starts_with("/// Generated by ui_tokens.dtcg — do not edit by hand.\nnamespace app.tokens\n\n"));
assert!(out_a.contains("priv const PRIMITIVE_GRAY_900: u32 = 0x111827ffu32\n"));
assert!(out_a.contains("priv const PRIMITIVE_SPACE_MD: ui.tokens.Pt64 = ui.tokens.Pt64 { raw: 768i64 }\n"));
assert!(out_a.contains("priv const PRIMITIVE_RATIO: f64 = 1.5\n"));
assert!(out_a.contains(r#"priv const PRIMITIVE_FONT_UI: str = "Inter \"Pro\" $$v""#));
assert!(out_a.contains("pub const SEMANTIC_BG: u32 = 0x111827ffu32\n"));
assert!(out_a.contains("pub const COMPONENT_BTN_PAD: ui.tokens.Pt64 = ui.tokens.Pt64 { raw: 768i64 }\n"));
// Identifier collision: `primitive.a.b` vs `primitive.a-b` both sanitize to `PRIMITIVE_A_B`.
let collide = must_resolve(r##"{
        "primitive": {
            "a": { "b": { "$type": "color", "$value": "#000" } },
            "a-b": { "$type": "color", "$value": "#fff" }
        }
    }"##)?;
assert!(emit_tokens_blood(&collide, "app.tokens") == (Err(DtcgError::IdentCollision { ident: Str::lit("PRIMITIVE_A_B"), first: Str::lit("primitive.a-b"), second: Str::lit("primitive.a.b") })));
// Invalid namespace strings are rejected.
assert!(matches!(emit_tokens_blood(&ra, ""), Err(DtcgError::InvalidNamespace { .. })));
assert!(matches!(emit_tokens_blood(&ra, "a..b"), Err(DtcgError::InvalidNamespace { .. })));
assert!(matches!(emit_tokens_blood(&ra, "1bad"), Err(DtcgError::InvalidNamespace { .. })));
assert!(matches!(emit_tokens_blood(&ra, "a; evil"), Err(DtcgError::InvalidNamespace { .. })));
Ok(())
});
}

#[test]
fn apply_to_draft_populates_themedraft_atomically_and_bakes_into_themetable() {
rt::testing::check(|| {
let r = must_resolve(r##"{
        "primitive": {
            "bg": { "$type": "color", "$value": "#101418" },
            "fg": { "$type": "color", "$value": "#f4f6f8" },
            "pad": { "$type": "dimension", "$value": "1rem" }
        },
        "semantic": {
            "bg": { "$type": "color", "$value": "{primitive.bg}" },
            "fg": { "$type": "color", "$value": "{primitive.fg}" },
            "pad": { "$type": "dimension", "$value": "{primitive.pad}" }
        }
    }"##)?;
let mut draft = ThemeDraft::new(ThemeKey::zero());
assert!(draft.set_face(FontSlot::Ui, FaceId { ix: 0 }));
let colors: [DtcgColorBinding; 2] = [DtcgColorBinding { path: Str::lit("semantic.bg"), tok: TOK_SURFACE_BASE }, DtcgColorBinding { path: Str::lit("semantic.fg"), tok: TOK_INK_TEXT }];
let dims: [DtcgDimBinding; 1] = [DtcgDimBinding { path: Str::lit("semantic.pad"), tok: TOK_DIM_SPACE_LG }];
assert!(r.apply_to_draft(&mut draft, &colors, &dims).is_ok());
// Failed apply leaves draft untouched.
let bad_colors: [DtcgColorBinding; 1] = [DtcgColorBinding { path: Str::lit("semantic.missing"), tok: TOK_INK_ACCENT }];
assert!(matches!(r.apply_to_draft(&mut draft, &bad_colors, &[]), Err(DtcgError::MissingToken(..))));
let ns: [TokNs; 0] = [];
let checks: [ContrastCheck; 1] = [ContrastCheck::aaa(TOK_INK_TEXT, TOK_SURFACE_BASE, Surface::Canvas)];
let tbl = draft.bake(&ns, &checks)?;
assert!(tbl.dim(TOK_DIM_SPACE_LG) == (Some(Pt64 { raw: 1024 })));
assert!(tbl.color(TOK_INK_TEXT, Surface::Canvas) == Some(pack_linear_premul_rgba8(0xf4f6_f8ff)));
Ok(())
});
}

#[test]
fn oklch_to_srgba8_matches_built_in_dark_tones_and_dark_inks_tables_within_1_255() {
rt::testing::check(|| {
for i in 0u64..5 {
let row = DARK_TONES[i as usize];
let got = must_oklch(row.l as f64, row.c as f64, row.h as f64, 1.0);
assert!(chan_close(got, (row.rgb << 8) | 0xff, 1));
}
for i in 0u64..8 {
let row = DARK_INKS[i as usize];
let got = must_oklch(row.l as f64, row.c as f64, row.h as f64, 1.0);
assert!(chan_close(got, (row.rgb << 8) | 0xff, 1));
}
Ok(())
});
}

#[test]
fn parse_dtcg_validates_duplicate_keys_root_token_extreme_depth_color_objects_and_fontfamily() {
rt::testing::check(|| {
// Root object cannot itself be a token.
assert!(matches!(parse_dtcg(r##"{"$type":"color","$value":"#fff"}"##), Err(DtcgError::InvalidKey { .. })));
// Duplicate token key and duplicate metadata key.
assert!(matches!(parse_dtcg(r##"{"primitive":{"a":{"$type":"color","$value":"#fff"},"a":{"$type":"color","$value":"#000"}}}"##), Err(DtcgError::DuplicateToken(..))));
assert!(matches!(parse_dtcg(r##"{"primitive":{"a":{"$type":"color","$type":"color","$value":"#fff"}}}"##), Err(DtcgError::InvalidKey { .. })));
// Duplicate key past the 16-entry linear scan threshold.
let mut wide: Str = Str::lit("{\"primitive\":{\"$type\":\"number\"");
for i in 0u64..20 {
wide.push_str(",\"k");
rt::text::push_u64(&mut wide, i);
wide.push_str("\":{\"");
wide.push_str(r"$value");
wide.push_str("\":");
rt::text::push_u64(&mut wide, i);
wide.push_str("}");
}
let wide_ok = rt::text(&[&wide, &"}}"]);
assert_eq!(must_parse(&wide_ok).len(), 20);
let wide_dup: Str = rt::text(&[&wide, &",\"k5\":{\"$value\":99}}}"]);
assert!(matches!(parse_dtcg(&wide_dup), Err(DtcgError::DuplicateToken(..))));
// Extreme JSON nesting (past JSON decode slack) reports DepthExceeded.
let mut deep_open: Str = Str::new();
let mut deep_close: Str = Str::new();
for _ in 0u64..80 {
deep_open.push_str("{\"a\":");
deep_close.push_str("}");
}
assert!(matches!(parse_dtcg(&rt::text(&[&deep_open, &"{}", &deep_close])), Err(DtcgError::DepthExceeded { .. })));
// DTCG color object validation and default alpha.
let def_alpha = must_resolve(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"srgb","components":[0.0,1.0,0.0]}}}}"#)?;
assert!(def_alpha.color("primitive.c") == Some(0x00ff_00ff));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"components":[0,0,0]}}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"srgb"}}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"display-p3","components":[0,0,0]}}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"srgb","components":[1.5,0,0]}}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"srgb","components":[0,0]}}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"srgb","components":[0,0,0],"alpha":1.5}}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":{"colorSpace":"srgb","components":[0,0,0],"extra":1}}}}"#), Err(DtcgError::InvalidValue { .. })));
// oklch() syntax and bounds edge cases.
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":"oklch(0.5, 0.1, 120)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":"oklch(0.5 0.1 120grad)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":"oklch(0.5 0.1 120 / 0.5 / 0.5)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":"oklch(0.5 0.1 120 / 101%)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":"oklch(0.5 0.1 1e308rad)"}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"c":{"$type":"color","$value":"oklch(50% -0.1 120)"}}}"#), Err(DtcgError::InvalidValue { .. })));
// fontFamily validation.
assert!(matches!(parse_dtcg(r#"{"primitive":{"f":{"$type":"fontFamily","$value":""}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"f":{"$type":"fontFamily","$value":[]}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"f":{"$type":"fontFamily","$value":["Inter",123]}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"f":{"$type":"fontFamily","$value":["Inter",""]}}}"#), Err(DtcgError::InvalidValue { .. })));
assert!(matches!(parse_dtcg(r#"{"primitive":{"f":{"$type":"fontFamily","$value":42}}}"#), Err(DtcgError::InvalidValue { .. })));
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ChainOrder {
Forward,
Reverse,
}

pub(crate) fn alias_chain_doc(hops: u64, order: ChainOrder) -> DtcgDoc {
let mut tokens: Vec<DtcgToken> = Vec::new();
for k in 0..=hops {
let i: u64 = match order {
ChainOrder::Forward => k,
ChainOrder::Reverse => hops - k,
};
let path: Str = if i == 0 {
Str::lit("primitive.base")
} else {
let mut s: Str = Str::lit("semantic.n");
rt::text::push_u64(&mut s, i);
s
};
let val: DtcgValue = if i == 0 {
DtcgValue::Number(42.0)
} else {
let tgt: Str = if i == 1 {
Str::lit("primitive.base")
} else {
let mut s: Str = Str::lit("semantic.n");
rt::text::push_u64(&mut s, i - 1);
s
};
DtcgValue::Alias(tgt)
};
tokens.push(DtcgToken { path, declared_type: None, value: val });
}
DtcgDoc { tokens }
}

#[test]
fn resolve_dtcg_enforces_order_independent_max_alias_hops_transitive_type_check_and_non_finite_numbers() {
rt::testing::check(|| {
assert!(matches!(resolve_dtcg(&alias_chain_doc(MAX_ALIAS_HOPS, ChainOrder::Forward)), Ok(r_fwd) if r_fwd.number("semantic.n128") == Some(42.0)));
assert!(matches!(resolve_dtcg(&alias_chain_doc(MAX_ALIAS_HOPS, ChainOrder::Reverse)), Ok(r_rev) if r_rev.number("semantic.n128") == Some(42.0)));
assert!(matches!(resolve_dtcg(&alias_chain_doc(MAX_ALIAS_HOPS + 1, ChainOrder::Forward)), Err(DtcgError::AliasCycle(..))));
assert!(matches!(resolve_dtcg(&alias_chain_doc(MAX_ALIAS_HOPS + 1, ChainOrder::Reverse)), Err(DtcgError::AliasCycle(..))));
// Transitive alias type mismatch via an untyped intermediate token.
let trans = must_parse(r##"{
        "primitive": { "c": { "$type": "color", "$value": "#ff0000" } },
        "semantic": {
            "mid": { "$value": "{primitive.c}" },
            "bad": { "$type": "dimension", "$value": "{semantic.mid}" }
        }
    }"##);
assert!(matches!(resolve_dtcg(&trans), Err(te) if te == (DtcgError::AliasTypeMismatch { from: Str::lit("semantic.bad"), target: Str::lit("semantic.mid") })));
// Manually constructed non-finite Number is rejected.
let bad_nan = DtcgDoc { tokens: vec![DtcgToken { path: Str::lit("primitive.x"), declared_type: Some(DtcgType::Number), value: DtcgValue::Number(f64::NAN) }] };
assert!(matches!(resolve_dtcg(&bad_nan), Err(DtcgError::InvalidValue { .. })));
Ok(())
});
}

#[test]
fn emit_tokens_blood_escapes_strings_preserves_utf_8_handles_leading_digits_and_catches_case_collisions() {
rt::testing::check(|| {
let r = must_resolve(r#"{
        "primitive": {
            "esc": { "$type": "fontFamily", "$value": "A\\B\nC\tD\rE\u0000F\u0001 日本語" }
        }
    }"#)?;
let code = must_emit(&r, "ui_tokens");
assert!(code.contains(r#"priv const PRIMITIVE_ESC: str = "A\\B\nC\tD\rE\0F\x01 日本語""#));
let empty = must_resolve("{}")?;
assert_eq!(&*must_emit(&empty, "my.tokens"), "/// Generated by ui_tokens.dtcg — do not edit by hand.\nnamespace my.tokens\n");
let custom_doc = must_parse(r#"{"2xl":{"$type":"number","$value":2}}"#);
assert!(matches!(resolve_dtcg_with(&custom_doc, TierPolicy::AllowOther), Ok(cr) if must_emit(&cr, "my.tokens").contains("pub const _2XL: f64 = 2.0\n")));
let case_col = must_resolve(r#"{
        "primitive": {
            "foo": { "$type": "number", "$value": 1 },
            "FOO": { "$type": "number", "$value": 2 }
        }
    }"#)?;
assert!(matches!(emit_tokens_blood(&case_col, "my.tokens"), Err(DtcgError::IdentCollision { .. })));
Ok(())
});
}

#[test]
fn apply_to_draft_rejects_wrong_type_out_of_range_slot_and_i32_overflow_without_mutating_draft() {
rt::testing::check(|| {
let r = must_resolve(r##"{
        "primitive": {
            "bg": { "$type": "color", "$value": "#112233" },
            "pad": { "$type": "dimension", "$value": "8px" },
            "huge": { "$type": "dimension", "$value": "50000000px" }
        },
        "semantic": {
            "bg": { "$type": "color", "$value": "{primitive.bg}" },
            "pad": { "$type": "dimension", "$value": "{primitive.pad}" },
            "huge": { "$type": "dimension", "$value": "{primitive.huge}" }
        }
    }"##)?;
let mut draft = ThemeDraft::new(ThemeKey::zero());
assert!(draft.set_face(FontSlot::Ui, FaceId { ix: 0 }));
assert!(draft.set_color_rgba(TOK_SURFACE_BASE, 0x0000_00ff));
// First binding is valid, second is wrong type -> draft must remain untouched.
let mixed_colors: [DtcgColorBinding; 2] = [DtcgColorBinding { path: Str::lit("semantic.bg"), tok: TOK_SURFACE_BASE }, DtcgColorBinding { path: Str::lit("semantic.pad"), tok: TOK_INK_TEXT }];
assert!(matches!(r.apply_to_draft(&mut draft, &mixed_colors, &[]), Err(DtcgError::InvalidValue { .. })));
let oob_color: [DtcgColorBinding; 1] = [DtcgColorBinding { path: Str::lit("semantic.bg"), tok: TokColor { ix: 512 } }];
assert!(matches!(r.apply_to_draft(&mut draft, &oob_color, &[]), Err(DtcgError::InvalidValue { .. })));
let oob_dim: [DtcgDimBinding; 1] = [DtcgDimBinding { path: Str::lit("semantic.pad"), tok: TokDim { ix: 128 } }];
assert!(matches!(r.apply_to_draft(&mut draft, &[], &oob_dim), Err(DtcgError::InvalidValue { .. })));
let huge_dim: [DtcgDimBinding; 1] = [DtcgDimBinding { path: Str::lit("semantic.huge"), tok: TOK_DIM_SPACE_SM }];
assert!(matches!(r.apply_to_draft(&mut draft, &[], &huge_dim), Err(DtcgError::InvalidValue { .. })));
// Verify original color stayed 0x0000_00ff (was not mutated by failed mixed_colors).
let tbl = draft.bake(&[], &[])?;
assert!(tbl.raw_color(TOK_SURFACE_BASE) == Some(0x0000_00ff));
Ok(())
});
}
