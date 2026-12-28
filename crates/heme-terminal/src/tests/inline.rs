//! `pkg/terminal/inline_tests.blood`.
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
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

pub(crate) fn tit_inline_is(out: &Bytes, want: &str) -> bool {
out.len() == want.len() && 'find_1: { for i in 0..want.len() as u64 {
if out[i as usize] != want.as_bytes()[i as usize] {
break 'find_1 false;
}
}
true
 }
}

pub(crate) fn tit_inline_frame(g: &mut Grid, e: &mut Encoder) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(256);
diff(g, e, &mut out);
out
}

/// No CUP (`H`), and no scroll band (`r`, `S`, `T`), anywhere in `out`.
pub(crate) fn tit_relative(out: &Bytes) -> bool {
{
let (mut i, mut csi): (u64, bool) = (0, false);
loop {
if i >= out.len() as u64 {
break true;
}
let b: u8 = out[i as usize];
if csi && (b == b'H' || b == b'r' || b == b'S' || b == b'T') {
break false;
}
{
(i, csi) = (i + 1, if b == b'[' && i > 0 && out[(i - 1) as usize] == 27 {
true
} else if b >= 0x40 && b <= 0x7e {
false
} else {
csi
});
continue;
};
}
}
}

pub(crate) fn tit_inline_grid() -> Grid {
let mut g: Grid = new_grid(6, 3);
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), style_fg(Color::Default));
put_char(&mut g, 2, 1, rt::text::Char(b'b' as u32), style_fg(Color::Default));
put_char(&mut g, 5, 2, rt::text::Char(b'c' as u32), style_fg(Color::Default));
g
}

/// The first frame starts where the cursor stands (no move), reaches later rows by LF or CUD and
/// columns by CUF or printing through, and parks the hidden cursor back at the top left with CR
/// and CUU. The last column leaves the column in doubt, which CR settles.
#[test]
fn an_inline_frame_moves_only_relatively_and_parks_at_its_top_left() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
encoder_inline(&mut e);
let mut g: Grid = tit_inline_grid();
let out: Bytes = tit_inline_frame(&mut g, &mut e);
assert!(tit_inline_is(&out, "\u{1b}[0ma\n b\n  c\r\u{1b}[2A\u{1b}[?25l"));
assert!(tit_relative(&out));
put_char(&mut g, 0, 2, rt::text::Char(b'd' as u32), style_fg(Color::Default));
assert!(tit_inline_is(&tit_inline_frame(&mut g, &mut e), "\n\nd\u{1b}[2A\u{8}"));
put_char(&mut g, 4, 2, rt::text::Char(b'e' as u32), style_fg(Color::Default));
put_char(&mut g, 5, 2, rt::text::Char(b'f' as u32), style_fg(Color::Default));
{ let ch = rt::text::Char(b'g' as u32); put_char(&mut g, 5, 0, ch, style_fg(Color::Default)) };
let wrap: Bytes = tit_inline_frame(&mut g, &mut e);
assert!(tit_relative(&wrap));
assert!(tit_inline_is(&wrap, "\u{1b}[5Cg\r\n\nd   ef\r\u{1b}[2A"));
Ok(())
});
}

/// A shown cursor stays where the app put it; hiding it again parks it.
#[test]
fn an_inline_frame_leaves_a_shown_cursor_in_place() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
encoder_inline(&mut e);
let mut g: Grid = tit_inline_grid();
tit_inline_frame(&mut g, &mut e);
set_cursor(&mut g, 3, 1, true);
assert!(tit_inline_is(&tit_inline_frame(&mut g, &mut e), "\n  b\u{1b}[?25h"));
hide_cursor(&mut g);
assert!(tit_inline_is(&tit_inline_frame(&mut g, &mut e), "\u{1b}[A\r\u{1b}[?25l"));
Ok(())
});
}

/// After a new size: from the top left (by CR and CUU from the row the cursor is on), reset, erase
/// below, LF down the rows and back up, save the place for the exit, then the whole frame.
#[test]
fn an_inline_frame_after_a_new_size_erases_and_reserves_its_rows_first() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
encoder_inline(&mut e);
let mut g: Grid = tit_inline_grid();
tit_inline_frame(&mut g, &mut e);
set_cursor(&mut g, 3, 1, true);
tit_inline_frame(&mut g, &mut e);
resize(&mut g, 6, 2);
encoder_forget(&mut e);
inline_area(&mut e, 2);
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), style_fg(Color::Default));
let out: Bytes = tit_inline_frame(&mut g, &mut e);
assert!(tit_relative(&out));
let want: Str = Str::lit("\r\u{1b}[A\u{1b}[0m\u{1b}[J\n\u{1b}[A\u{1b}7\u{1b}[0ma");
assert!(out.len() > want.len() && 'find_4: { for i in 0..want.len() as u64 {
if out[i as usize] != want.as_bytes()[i as usize] {
break 'find_4 false;
}
}
true
 });
Ok(())
});
}

pub(crate) fn tit_inline_read(u: &mut Screen, s: &str) {
{
let rx = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
rx[i as usize] = s.as_bytes()[i as usize];
}
u.keys_from_start();
loop {
if matches!(u.read_event(rx), Event::None) {
break;
} else {
continue;
}
}
}
}

pub(crate) fn tit_inline_read_report(u: &mut Screen, s: &str) {
{
let rx = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
rx[i as usize] = s.as_bytes()[i as usize];
}
u.keys_from_start();
u.fresh_report = true;
loop {
if matches!(u.read_event(rx), Event::None) {
break;
} else {
continue;
}
}
}
}

/// Inline, the screen keeps its rows when the terminal is taller and takes the terminal's when it
/// is shorter, and every new size repaints through `inline_area`; the host's report of the size
/// the terminal already gave changes nothing.
#[test]
fn an_inline_screen_keeps_its_rows_across_a_new_size() {
rt::testing::check(|| {
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 4);
u.inline = 4;
u.trows = 24;
encoder_inline(&mut u.enc);
tit_inline_read_report(&mut u, "\u{1b}[=48;30;60;0;0t");
assert!(u.cols == 60 && u.rows == 4 && u.enc.area == 4);
u.enc.area = 0;
tit_inline_read(&mut u, "\u{1b}[48;3;60;0;0t");
assert!(u.rows == 3 && u.enc.area == 3);
u.enc.area = 0;
tit_inline_read_report(&mut u, "\u{1b}[=48;3;60;0;0t");
assert_eq!(u.enc.area, 0);
Ok(())
});
}

/// Without the mouse, the pixel mouse is never asked for.
#[test]
fn a_screen_without_the_mouse_never_asks_for_pixels() {
rt::testing::check(|| {
let mut m: Modes = Modes { kitty: 7, mouse: false, want: 0, on: 0, preexisting: 0, tried: 0, pixels_ok: false };
m.hear(Event::Mode { mode: 1016, value: 2 }, InputForm { w: 8, h: 16, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(m.want, 0);
m.hear(Event::KittyFlags(7), InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(m.want, MODE_KITTY);
Ok(())
});
}

#[test]
fn r4_direct_screen_fit_preserves_inline_height_updates_trows_and_reserves_inline_area() {
rt::testing::check(|| {
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 4);
u.inline = 4;
u.trows = 24;
encoder_inline(&mut u.enc);
u.fit(80, 30);
assert!(u.cols == 80 && u.rows == 4 && u.grid.rows == 4 && u.trows == 30 && u.enc.area == 4);
u.enc.area = 0;
u.fit(80, 2);
assert!(u.cols == 80 && u.rows == 2 && u.grid.rows == 2 && u.trows == 2 && u.enc.area == 2);
u.enc.area = 0;
u.fit(80, 2);
assert_eq!(u.enc.area, 0);
Ok(())
});
}

#[test]
fn r10_inline_sigcont_resume_with_visible_cursor_resets_row_so_td_area_omits_cuu() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
encoder_inline(&mut e);
let mut g: Grid = new_grid(6, 3);
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), default_style());
set_cursor(&mut g, 2, 2, true);
let mut out: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g, &mut e, &mut out);
assert_eq!(e.row, 2);
encoder_forget(&mut e);
assert_eq!(e.row, 2);
e.note_resume();
assert!(!e.pen_known && !e.pos_known && !e.cursor_known && e.row == 0 && e.col == 0);
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 6, 3);
u.inline = 3;
u.trows = 24;
encoder_inline(&mut u.enc);
put_char(&mut u.grid, 0, 0, rt::text::Char(b'x' as u32), default_style());
set_cursor(&mut u.grid, 1, 2, true);
assert!(u.present(1) > 0 && u.enc.row == 2);
// Ordinary non-resume resize still moves back up 2 rows with CUU before clearing.
sc_resized(&mut u, 6, 24, false, false);
assert!(u.present(2) > 0);
assert!(ot_bytes_str(&u.out).starts_with("\r\u{1b}[2A\u{1b}[0m\u{1b}[J"));
assert_eq!(u.enc.row, 2);
// Same-size resume starts at row 0 (no CUU before ED).
sc_resized(&mut u, 6, 24, false, true);
assert!(u.enc.row == 0 && u.enc.area == 3);
set_cursor(&mut u.grid, 1, 2, true);
assert!(u.present(3) > 0);
assert!(ot_bytes_str(&u.out).starts_with("\r\u{1b}[0m\u{1b}[J"));
assert_eq!(u.enc.row, 2);
// Resize-while-suspended resume also starts at row 0 (no CUU before ED).
sc_resized(&mut u, 8, 24, false, true);
assert!(u.enc.row == 0 && u.enc.area == 3);
set_cursor(&mut u.grid, 1, 2, true);
assert!(u.present(4) > 0);
assert!(ot_bytes_str(&u.out).starts_with("\r\u{1b}[0m\u{1b}[J"));
assert_eq!(u.enc.row, 2);
// Zero-sized resume also resets row to 0.
sc_resized(&mut u, 0, 0, false, true);
assert!(u.enc.row == 0 && u.enc.area == 3);
assert!(u.present(5) > 0);
assert!(ot_bytes_str(&u.out).starts_with("\r\u{1b}[0m\u{1b}[J"));
Ok(())
});
}
