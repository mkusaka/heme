//! `pkg/ui_tokens/tokens_tests.blood`.
use crate::*;

#[test]
fn area_splits_stay_disjoint_at_u16_limits_and_handle_oversize_gaps_inset_and_intersect() {
rt::testing::check(|| {
let a: Area = Area::new(10, 20, 30, 12);
let (l, r) = a.split_left(8, 4);
assert!(l == Area::new(10, 20, 8, 12));
assert!(r == Area::new(22, 20, 18, 12));
assert!(l.intersect(r).is_empty());
let (l_gap, r_gap) = a.split_left(8, 100);
assert!(l_gap.w == 8 && r_gap.is_empty());
let edge_x: Area = Area::new(65535, 0, 2, 3);
let (ex_l, ex_r) = edge_x.split_left(1, 0);
assert!(ex_l == Area::new(65535, 0, 1, 3));
assert!(ex_r.is_empty());
assert!(ex_l.intersect(ex_r).is_empty());
let edge_y: Area = Area::new(0, 65535, 3, 2);
let (ey_t, ey_b) = edge_y.split_top(1, 0);
assert!(ey_t == Area::new(0, 65535, 3, 1));
assert!(ey_b.is_empty());
assert!(ey_t.intersect(ey_b).is_empty());
assert!(a.inset(2, 3) == Area::new(12, 23, 26, 6));
assert!(a.inset(20, 0).is_empty());
assert!(Area::new(65535, 65535, 10, 10).inset(1, 1).is_empty());
assert!(Area::new(0, 0, 5, 5).intersect(Area::new(5, 0, 5, 5)).is_empty());
assert!(Area::new(0, 0, 5, 5).intersect(Area::new(3, 2, 10, 10)) == Area::new(3, 2, 2, 3));
let (t_gap, b_gap) = a.split_top(4, 100);
assert!(t_gap == Area::new(10, 20, 30, 4) && b_gap.is_empty());
assert!(a.contains(10, 20) && a.contains(39, 31));
assert!(!a.contains(9, 20) && !a.contains(10, 19));
assert!(!a.contains(40, 20) && !a.contains(10, 32));
assert!(!Area::new(5, 5, 0, 4).contains(5, 5));
Ok(())
});
}

#[test]
fn cell_a_masks_glyph_shifted_attribute_bits_and_width_lanes_without_spilling() {
rt::testing::check(|| {
assert_eq!(cell_a(32, 0, 1), CELL_BLANK);
let attrs: u64 = ((ATTR_BOLD | ATTR_ITALIC | ATTR_UNDERCURL) as u64) << CELL_ATTR_SHIFT;
let packed: u64 = cell_a(0x1F600, attrs, 2);
assert_eq!((packed & CELL_GLYPH_MASK), 0x1F600);
assert_eq!(((packed >> CELL_ATTR_SHIFT) & 0xFFFF), (ATTR_BOLD | ATTR_ITALIC | ATTR_UNDERCURL) as u64);
assert_eq!(((packed >> CELL_WIDTH_SHIFT) & CELL_WIDTH_MASK), 2);
assert_eq!((packed >> CELL_FLAGS_SHIFT), 0);
let pooled_id: u64 = (CELL_POOLED | 42) as u64;
let pooled: u64 = cell_a(pooled_id, 0xFFFFu64 << CELL_ATTR_SHIFT, 3);
assert_eq!((pooled & CELL_GLYPH_MASK), pooled_id);
assert_eq!(((pooled & CELL_GLYPH_MASK) as u32 & CELL_POOLED), CELL_POOLED);
assert_eq!(((pooled >> CELL_ATTR_SHIFT) & 0xFFFF), 0xFFFF);
assert_eq!(((pooled >> CELL_WIDTH_SHIFT) & CELL_WIDTH_MASK), 3);
assert_eq!((pooled >> CELL_FLAGS_SHIFT), 0);
// Oversized inputs mask strictly to their own lanes instead of spilling into neighbors or flags.
// Check each lane with zeroed neighbors first, then together with disjoint overflow bits so
// no neighboring lane masks a missing clamp.
assert_eq!(cell_a(0x1_0000_0041, 0, 0), 0x41);
assert_eq!(cell_a(0, (1u64 << 48) | 0xFF | (3u64 << CELL_ATTR_SHIFT), 0), (3u64 << CELL_ATTR_SHIFT));
assert_eq!(cell_a(0, 0, 4 | 1), (1u64 << CELL_WIDTH_SHIFT));
let spill: u64 = cell_a(0x4_0000_0041, (2u64 << 48) | 0xFF | (3u64 << CELL_ATTR_SHIFT), 4 | 1);
assert_eq!((spill & CELL_GLYPH_MASK), 0x41);
assert_eq!(((spill >> CELL_ATTR_SHIFT) & 0xFFFF), 3);
assert_eq!(((spill >> CELL_WIDTH_SHIFT) & CELL_WIDTH_MASK), 1);
assert_eq!((spill >> CELL_FLAGS_SHIFT), 0);
Ok(())
});
}

#[test]
fn head_end_trimmed_and_trim_front_stop_at_bounded_slice_end_without_pulling_excluded_combining_marks() {
rt::testing::check(|| {
let s: Str = Str::lit("a \u{0301}");
assert_eq!(head_end_trimmed(&s, 0, 2, 2, WidthMethod::Unicode), 1);
assert_eq!(head_end_trimmed(&s, 0, s.len() as u64, 2, WidthMethod::Unicode), s.len() as u64);
let lead: Str = Str::lit(" \u{0301}");
assert_eq!(trim_front(&lead, 0, 1), 1);
assert_eq!(trim_front(&lead, 0, lead.len() as u64), 0);
assert_eq!(trim_front("\u{FE0F}y", 0, 4), 3);
assert_eq!(trim_front("\u{0301}y", 0, 3), 2);
assert_eq!(trim_front("\u{FE0F} y", 0, 5), 4);
assert_eq!(trim_front("\u{094D}\u{0915}y", 0, 7), 6);
assert!(is_standalone_space_end(&s, 1, 2));
assert!(!is_standalone_space_end(&s, 1, 4));
assert!(!is_standalone_space_end("a", 1, 2));
assert!(!is_standalone_space_end("a", u64::MAX, 0));
assert!(!is_standalone_space("a", 1, 5));
assert!(!is_standalone_space("a", 0, 1));
assert!(!is_standalone_space("日", 0, 3));
assert!(is_standalone_space(" ", 0, 1));
assert!(is_standalone_space(" 日", 0, 4));
assert!(!is_standalone_space(" \u{0301}", 0, 3));
assert!(cluster_joins_following_ellipsis("\u{0600}", 0, 2));
assert!(cluster_joins_following_ellipsis("\u{0600}", 0, 99));
assert!(cluster_joins_following_ellipsis("\u{0600}\u{0601}", 0, 4));
assert!(cluster_joins_following_ellipsis("\u{110BD}", 0, 4));
assert!(!cluster_joins_following_ellipsis("\u{0600}", 0, 1));
assert!(!cluster_joins_following_ellipsis("\u{0600}", 1, 2));
assert!(!cluster_joins_following_ellipsis("\u{0600}a", 0, 3));
assert!(!cluster_joins_following_ellipsis("\u{0600}\u{0301}", 0, 4));
assert!(!cluster_joins_following_ellipsis("a", 0, 1));
assert!(!cluster_joins_following_ellipsis("", 0, 0));
assert!(!cluster_joins_following_ellipsis("a", 2, 1));
assert_eq!(head_end_trimmed("\u{0600}x", 0, 2, 1, WidthMethod::Unicode), 0);
assert_eq!(head_end_trimmed("a\u{0600}\u{00AD}x", 0, 6, 2, WidthMethod::Unicode), 1);
Ok(())
});
}

#[test]
fn extended_sgr_attribute_bits_and_default_color_tag_match_lane_layout() {
rt::testing::check(|| {
assert_eq!(COLOR_TAG_DEFAULT, 0);
assert_eq!(ATTR_BLINK, 16);
assert_eq!(ATTR_HIDDEN, 64);
assert_eq!(ATTR_OVERLINE, 512);
let all: u16 = ATTR_BOLD | ATTR_DIM | ATTR_ITALIC | ATTR_UNDERLINE | ATTR_BLINK | ATTR_REVERSE | ATTR_HIDDEN | ATTR_STRIKE | ATTR_UNDERCURL | ATTR_OVERLINE;
assert_eq!(all, 1023);
Ok(())
});
}

#[test]
fn ui_plain_w1_len_exhaustive_invariants_over_u_0080_u_3000_and_truncated_utf_8() {
rt::testing::check(|| {
let methods: [WidthMethod; 4] = [WidthMethod::Wcwidth, WidthMethod::Unicode, WidthMethod::NoZwj, WidthMethod::UnicodeWide];
let mut accepted: u64 = 0;
for cp in 0x0080u32..0x3001 {
let s: Str = rt::text::from_scalar(cp);
let n: u64 = ui_plain_w1_len(&s, 0, s.len() as u64);
if n != 0 {
accepted += 1;
assert!(n == s.len() as u64 && (n == 2 || n == 3));
assert_eq!(ui_plain_w1_len(&s, 0, 99), n);
assert_eq!(rt::text::cluster_bounded(&s, 0, n).end, n);
assert!(!joins_ellipsis(&s, 0, n));
assert!(!cluster_joins_following_ellipsis(&s, 0, n));
let a_s: Str = rt::str_concat("a", &s);
let s_a: Str = rt::str_concat(&s, "a");
let s_s: Str = rt::str_concat(&s, &s);
let a_s_b: Str = rt::str_concat(&a_s, "b");
let sp_s: Str = rt::str_concat(" ", &s);
let s_comb: Str = rt::str_concat(&s, "\u{0301}");
let s_zwj: Str = rt::str_concat(&s, "\u{200d}");
let s_vs16: Str = rt::str_concat(&s, "\u{fe0f}");
assert_eq!(rt::text::cluster_bounded(&a_s, 0, 1 + n).end, 1);
assert_eq!(rt::text::cluster_bounded(&s_a, 0, n + 1).end, n);
assert_eq!(rt::text::cluster_bounded(&s_s, 0, n + n).end, n);
assert_eq!(rt::text::cluster_bounded(&s_comb, 0, n + 2).end, n + 2);
assert_eq!(rt::text::cluster_bounded(&s_zwj, 0, n + 3).end, n + 3);
assert_eq!(rt::text::cluster_bounded(&s_vs16, 0, n + 3).end, n + 3);
assert!(is_standalone_space(&sp_s, 0, 1 + n));
for &m in methods.iter() {
let vs16_w: u64 = if matches!(m, WidthMethod::Wcwidth) {
1
} else {
2
};
assert_eq!(cluster_width_with(&s, 0, n, m), 1);
assert_eq!(str_width_with(&s, m), 1);
assert_eq!(str_width_with(&a_s_b, m), 3);
assert_eq!(str_width_with(&s_a, m), 2);
assert_eq!(str_width_with(&s_s, m), 2);
assert_eq!(str_width_with(&sp_s, m), 2);
assert_eq!(str_width_with(&s_comb, m), cluster_width_with(&s_comb, 0, n + 2, m));
assert_eq!(str_width_with(&s_zwj, m), cluster_width_with(&s_zwj, 0, n + 3, m));
assert_eq!(cluster_width_with(&s_vs16, 0, n + 3, m), vs16_w);
assert_eq!(str_width_with(&s_vs16, m), vs16_w);
}
for cut in 0u64..n {
assert_eq!(ui_plain_w1_len(&s, 0, cut), 0);
}
}
}
assert_eq!(accepted, 1306);
// Explicit exclusions: emoji/ExtPict, controls, combining marks, ASCII, and empty input.
for &excluded in ["", "a", "\u{00A9}", "\u{00AD}", "\u{00AE}", "\u{0300}", "\u{0301}", "\u{0483}", "\u{0600}", "\u{200B}", "\u{200C}", "\u{200D}", "\u{2028}", "\u{202E}", "\u{203C}", "\u{25AA}", "\u{25B6}", "\u{25C0}", "\u{2714}", "\u{2716}", "\u{2764}", "\u{2900}"].iter() {
assert_eq!(ui_plain_w1_len(excluded, 0, excluded.len() as u64), 0);
}
// Embedded mid-string slices cut inside 2-byte and 3-byte plain_w1 scalars.
assert_eq!(ui_plain_w1_len("a·b", 1, 1), 0);
assert_eq!(ui_plain_w1_len("a·b", 1, 2), 0);
assert_eq!(ui_plain_w1_len("a·b", 1, 3), 2);
assert_eq!(ui_plain_w1_len("a─b", 1, 2), 0);
assert_eq!(ui_plain_w1_len("a─b", 1, 3), 0);
assert_eq!(ui_plain_w1_len("a─b", 1, 4), 3);
assert_eq!(ui_plain_w1_len("a─b", 5, 9), 0);
// Direct ui_ascii_run_end checks across raw bytes and SIMD chunk edges.
assert_eq!(ui_ascii_run_end(&[0x41, 0x20, 0x7e], 0, 3), 3);
assert_eq!(ui_ascii_run_end(&[0x41, 0x20, 0x7e], 0, 99), 3);
assert_eq!(ui_ascii_run_end(&[0x41, 0x20, 0x7e], 5, 99), 3);
assert_eq!(ui_ascii_run_end(&[0x41, 0x09, 0x42], 0, 3), 1);
assert_eq!(ui_ascii_run_end(&[0x41, 0x1f, 0x42], 0, 3), 1);
assert_eq!(ui_ascii_run_end(&[0x41, 0x7f, 0x42], 0, 3), 1);
assert_eq!(ui_ascii_run_end(&[0x41, 0x80, 0x42], 0, 3), 1);
let mut buf65: Str = Str::with_capacity(65);
for _i in 0u64..65 {
buf65.push_str("a");
}
let bs65 = buf65.as_bytes();
for &n in [0u64, 1u64, 31u64, 32u64, 33u64, 63u64, 64u64, 65u64].iter() {
assert_eq!(ui_ascii_run_end(bs65, 0, n), n);
}
let mut mix65: Str = Str::with_capacity(66);
for _i in 0u64..32 {
mix65.push_str("a");
}
mix65.push_str("\t");
for _i in 0u64..33 {
mix65.push_str("b");
}
let bmix = mix65.as_bytes();
assert_eq!(ui_ascii_run_end(bmix, 0, 66), 32);
assert_eq!(ui_ascii_run_end(bmix, 33, 66), 66);
assert_eq!(ui_ascii_run_end(bmix, 0, 32), 32);
// Direct head_end_trimmed and tail_start checks with plain_w1, trailing spaces, and clamped `to`.
let u = WidthMethod::Unicode;
assert_eq!(head_end_trimmed("abc", 0, 99, 2, u), 2);
assert_eq!(head_end_trimmed("abc   •", 0, 9, 5, u), 3);
assert_eq!(head_end_trimmed("abc   •", 0, 9, 7, u), 9);
assert_eq!(head_end_trimmed("abc \u{0301}•", 0, 9, 4, u), 6);
assert_eq!(head_end_trimmed("a─\u{0301}b", 0, 7, 2, u), 6);
assert_eq!(head_end_trimmed("a#\u{fe0f}", 0, 5, 2, u), 1);
assert_eq!(head_end_trimmed("a#\u{fe0f}", 0, 5, 2, WidthMethod::Wcwidth), 5);
assert_eq!(tail_start("foo · bar", 0, 99, 9, 3, u), 7);
assert_eq!(tail_start("a─b─c", 0, 9, 5, 2, u), 5);
assert_eq!(tail_start("e\u{0301}─x", 0, 7, 3, 1, u), 6);
Ok(())
});
}

#[test]
fn extended_kitty_key_codes_and_modifier_bits_are_distinct_and_cover_all_8_bits() {
rt::testing::check(|| {
assert_eq!(KEY_MENU, 57363);
assert_eq!(KEY_KP_BEGIN, 57427);
assert_eq!(MOD_HYPER, 16);
assert_eq!(MOD_META, 32);
assert_eq!(MOD_CAPS_LOCK, 64);
assert_eq!(MOD_NUM_LOCK, 128);
let all_mods: u8 = MOD_SHIFT | MOD_ALT | MOD_CTRL | MOD_SUPER | MOD_HYPER | MOD_META | MOD_CAPS_LOCK | MOD_NUM_LOCK;
assert_eq!(all_mods, 255);
Ok(())
});
}

#[test]
fn kitty_diacritic_table_count_ordering_spot_checks_and_full_roundtrip() {
rt::testing::check(|| {
assert_eq!(KITTY_PLACEHOLDER, 0x10EEEE);
assert_eq!(KITTY_DIACRITIC_COUNT, 297);
// Spot checks matching libghostty-vt terminal/kitty/graphics_unicode.zig.
assert_eq!(KITTY_DIACRITICS[0], 0x0305);
assert_eq!(KITTY_DIACRITICS[1], 0x030D);
assert_eq!(KITTY_DIACRITICS[2], 0x030E);
assert_eq!(KITTY_DIACRITICS[30], 0x0483);
assert_eq!(KITTY_DIACRITICS[148], 0x1A7B);
assert_eq!(KITTY_DIACRITICS[255], 0xA8E5);
assert_eq!(KITTY_DIACRITICS[256], 0xA8E6);
assert_eq!(KITTY_DIACRITICS[294], 0x1D242);
assert_eq!(KITTY_DIACRITICS[296], 0x1D244);
// Full roundtrip and strict monotonicity across all 297 entries.
let mut prev: u32 = 0;
for i in 0..KITTY_DIACRITIC_COUNT {
let cp = KITTY_DIACRITICS[i as usize];
assert!(cp > prev);
assert!(kitty_diacritic_index(cp) == Some(i as u16));
prev = cp;
}
// Non-diacritics and boundary neighbors return None.
for &cp in [0u32, 0x41, 0x0300, 0x0304, 0x0306, 0x0482, 0x2E00, 0x10A0E, 0x1D245, 0x10EEEE, 0x110000].iter() {
assert!(matches!(kitty_diacritic_index(cp), None));
}
Ok(())
});
}

#[test]
fn packedcolor_tags_masking_non_canonical_default_and_tint() {
rt::testing::check(|| {
let d = PackedColor::default();
assert!(d.raw() == 0 && d.tag() == COLOR_TAG_DEFAULT && d.is_default());
let noncanon = PackedColor::from_raw(1);
assert!(noncanon.raw() == 1 && noncanon.tag() == COLOR_TAG_DEFAULT && !noncanon.is_default());
assert_eq!(PackedColor::from_raw(0xff00_0001).tag(), 0xff);
// ansi masks to 0..=15; palette keeps 0..=15 distinct from ansi; indexed splits at 16.
assert!(PackedColor::ansi(0x15) == PackedColor::ansi(5));
assert_eq!(PackedColor::ansi(5).tag(), COLOR_TAG_ANSI);
assert_eq!(PackedColor::palette(5).tag(), COLOR_TAG_PALETTE);
assert!(PackedColor::palette(5) != PackedColor::ansi(5));
assert!(PackedColor::indexed(15) == PackedColor::ansi(15));
assert!(PackedColor::indexed(16) == PackedColor::palette(16));
let c = PackedColor::hex(0xff12_3456);
assert!(c == PackedColor::rgb(0x12, 0x34, 0x56) && c.tag() == COLOR_TAG_RGB);
assert!(PackedColor::rgb(0, 0, 0).tint(PackedColor::rgb(255, 0, 0), 255) == PackedColor::rgb(255, 0, 0));
assert!(PackedColor::ansi(1).tint(PackedColor::ansi(2), 127) == PackedColor::ansi(1));
assert!(PackedColor::ansi(1).tint(PackedColor::ansi(2), 128) == PackedColor::ansi(2));
Ok(())
});
}
