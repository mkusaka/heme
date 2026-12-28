//! `pkg/terminal/subcell_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_caps_encoder::*;
#[allow(unused_imports)]
use crate::tests_clip::*;
#[allow(unused_imports)]
use crate::tests_color_caps_parity::*;
#[allow(unused_imports)]
use crate::tests_decode::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_encode_parity::*;
#[allow(unused_imports)]
use crate::tests_encode::*;
#[allow(unused_imports)]
use crate::tests_exit_ir_audit::*;
#[allow(unused_imports)]
use crate::tests_exit_signal_r7::*;
#[allow(unused_imports)]
use crate::tests_grid_draw::*;
#[allow(unused_imports)]
use crate::tests_grid::*;
#[allow(unused_imports)]
use crate::tests_ground::*;
#[allow(unused_imports)]
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
#[allow(unused_imports)]
use crate::tests_input::*;
#[allow(unused_imports)]
use crate::tests_opentui_conformance::*;
#[allow(unused_imports)]
use crate::tests_palette::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_r12::*;
#[allow(unused_imports)]
use crate::tests_r7::*;
#[allow(unused_imports)]
use crate::tests_resize_reuse::*;
#[allow(unused_imports)]
use crate::tests_sanitize::*;
#[allow(unused_imports)]
use crate::tests_screen_r7::*;
#[allow(unused_imports)]
use crate::tests_screen::*;
#[allow(unused_imports)]
use crate::tests_scroll::*;
#[allow(unused_imports)]
use crate::tests_split_scrollback::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

/// Every one of the 256 masks draws as a width-1 scalar, and the scalar reads back as the same
/// mask, so no two masks share a glyph: octants and braille alike.
#[test]
fn every_octant_and_braille_mask_is_one_width_1_scalar_that_round_trips() {
rt::testing::check(|| {
let mut octant_bad: u64 = 0;
let mut braille_bad: u64 = 0;
for m in 0u64..256 {
let mask: u8 = m as u8;
let o: u32 = octant_char(mask);
let o_back = octant_mask(o) == Some(mask);
if rt::text::char_width(rt::text::Char(o)) != 1 || !o_back {
octant_bad = octant_bad + 1;
}
let b: u32 = braille_char(mask);
let b_back = braille_mask(b) == Some(mask);
if rt::text::char_width(rt::text::Char(b)) != 1 || !b_back {
braille_bad = braille_bad + 1;
}
}
assert_eq!(octant_bad, 0);
assert_eq!(braille_bad, 0);
Ok(())
});
}

/// The table's ends and a few landmarks: Unicode's octants for the 230 masks it gave one, older
/// blocks for the rest.
#[test]
fn octants_use_unicode_16_s_block_and_the_older_blocks_for_the_rest() {
rt::testing::check(|| {
assert_eq!(octant_char(0x00), 0x20);
assert_eq!(octant_char(0xff), 0x2588);
assert_eq!(octant_char(0x55), 0x258c);
assert_eq!(octant_char(0x0f), 0x2580);
assert_eq!(octant_char(0x04), 0x1cd00);
assert_eq!(octant_char(0xfe), 0x1cde5);
assert_eq!(octant_char(0x03), 0x1fb82);
assert!(matches!(octant_mask(0x41), None));
assert_eq!(braille_char(0x01), 0x2801);
assert_eq!(braille_char(0x40), 0x2840);
assert_eq!(braille_char(0x02), 0x2808);
assert!(matches!(braille_mask(0x2580), None));
Ok(())
});
}

/// `Block` keeps to Block Elements (U+2580..U+259F) and space; `Ascii` to printable ASCII. Both
/// keep a single dot visible.
#[test]
fn the_fallbacks_draw_only_their_own_characters() {
rt::testing::check(|| {
let mut block_bad: u64 = 0;
let mut ascii_bad: u64 = 0;
for m in 0u64..256 {
let mask: u8 = m as u8;
for k in 0u64..2 {
let braille: bool = k == 1;
let b: u32 = dots_char(Glyphs::Block, mask, braille);
if !(b == 0x20 || (b >= 0x2580 && b <= 0x259f)) || (mask != 0 && b == 0x20) {
block_bad = block_bad + 1;
}
let a: u32 = dots_char(Glyphs::Ascii, mask, braille);
if a < 0x20 || a > 0x7e || (mask != 0 && a == 0x20) {
ascii_bad = ascii_bad + 1;
}
}
}
assert_eq!(block_bad, 0);
assert_eq!(ascii_bad, 0);
assert_eq!(dots_char(Glyphs::Block, 0x01, false), 0x2598);
assert_eq!(dots_char(Glyphs::Block, 0xc0, true), 0x2584);
assert_eq!(dots_char(Glyphs::Ascii, 0x01, false), 0x27);
assert_eq!(dots_char(Glyphs::Ascii, 0x80, true), 0x2e);
Ok(())
});
}

#[test]
fn eighths_fill_from_the_bottom_and_from_the_left() {
rt::testing::check(|| {
assert_eq!(eighth_v_char(Glyphs::Octant, 0), 0x20);
assert_eq!(eighth_v_char(Glyphs::Octant, 1), 0x2581);
assert_eq!(eighth_v_char(Glyphs::Block, 7), 0x2587);
assert_eq!(eighth_v_char(Glyphs::Octant, 9), 0x2588);
assert_eq!(eighth_h_char(Glyphs::Octant, 1), 0x258f);
assert_eq!(eighth_h_char(Glyphs::Block, 4), 0x258c);
assert_eq!(eighth_h_char(Glyphs::Octant, 7), 0x2589);
assert_eq!(eighth_h_char(Glyphs::Octant, 8), 0x2588);
assert_eq!(eighth_v_char(Glyphs::Ascii, 1), 0x5f);
assert_eq!(eighth_v_char(Glyphs::Ascii, 8), 0x23);
assert_eq!(eighth_h_char(Glyphs::Ascii, 3), 0x20);
assert_eq!(eighth_h_char(Glyphs::Ascii, 8), 0x3d);
Ok(())
});
}

#[test]
fn blood_term_glyphs_wins_then_term_program_picks_octants_for_terminals_that_draw_them() {
rt::testing::check(|| {
let none: Option<Str> = None;
assert!(glyphs_for(&none, &Some(Str::lit("ghostty"))) == Glyphs::Octant);
assert!(glyphs_for(&none, &Some(Str::lit("libghostty"))) == Glyphs::Octant);
assert!(glyphs_for(&none, &Some(Str::lit("LibGhostty"))) == Glyphs::Octant);
assert!(glyphs_for(&none, &Some(Str::lit("WezTerm"))) == Glyphs::Octant);
assert!(glyphs_for(&none, &Some(Str::lit("kitty"))) == Glyphs::Octant);
assert!(glyphs_for(&none, &Some(Str::lit("Apple_Terminal"))) == Glyphs::Block);
assert!(glyphs_for(&none, &none) == Glyphs::Block);
assert!(glyphs_for(&Some(Str::lit("ascii")), &Some(Str::lit("ghostty"))) == Glyphs::Ascii);
assert!(glyphs_for(&Some(Str::lit("BLOCK")), &Some(Str::lit("ghostty"))) == Glyphs::Block);
assert!(glyphs_for(&Some(Str::lit("octant")), &none) == Glyphs::Octant);
assert!(glyphs_for(&Some(Str::lit("sixel")), &Some(Str::lit("ghostty"))) == Glyphs::Octant);
Ok(())
});
}

/// The grid's `glyphs` decides what lands; the clip still holds.
#[test]
fn put_octant_and_its_kin_draw_in_the_grid_s_glyphs_and_respect_the_clip() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 2);
let st: Style = style_fg(rgb(200, 200, 200));
put_octant(&mut g, 0, 0, 0x04, st);
put_braille(&mut g, 1, 0, 0x01, st);
put_eighth_v(&mut g, 2, 0, 3, st);
put_eighth_h(&mut g, 3, 0, 5, st);
assert_eq!(&*cell_text(&g, 0, 0), &*rt::text::from_scalar(0x1cd00));
assert_eq!(&*cell_text(&g, 1, 0), "⠁");
assert_eq!(&*cell_text(&g, 2, 0), "▃");
assert_eq!(&*cell_text(&g, 3, 0), "▋");
assert_eq!(cell_width(&g, 0, 0), 1);
g.glyphs = Glyphs::Block;
put_octant(&mut g, 0, 1, 0x04, st);
g.glyphs = Glyphs::Ascii;
put_braille(&mut g, 1, 1, 0xff, st);
assert_eq!(&*cell_text(&g, 0, 1), "▘");
assert_eq!(&*cell_text(&g, 1, 1), "#");
push_clip(&mut g, rect(0, 0, 4, 2));
put_octant(&mut g, 5, 0, 0xff, st);
pop_clip(&mut g);
assert_eq!(&*cell_text(&g, 5, 0), " ");
Ok(())
});
}
