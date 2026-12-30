//! `pkg/terminal/torture_tests.blood`.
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
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

pub(crate) fn tt_all(input: &[u8], final_: bool) -> u64 {
let mut d: Decoder = decoder();
let mut n: u64 = 0;
loop {
let ev: Event = next_event(input, &mut d, final_);
if matches!(ev, Event::None) {
break n;
} else {
n = n + 1;
}
}
}

pub(crate) fn tt_first(input: &[u8], final_: bool) -> Event {
next_event(input, &mut decoder(), final_)
}

pub(crate) fn tt_grid_stable(g: &Grid) -> bool {
verify_invariants(g)
}

pub(crate) fn tt_seed_raw(g: &mut Grid, col: u64, row: u64, a: u64, b: u64) {
let idx: u64 = row * g.cols + col;
g.next_a[idx as usize] = a;
g.next_b[idx as usize] = b;
mark_row_damaged(g, row);
}

#[test]
fn every_truncation_of_an_escape_is_consumed_or_waits_never_traps() {
rt::testing::check(|| {
let full: Str = Str::lit("\u{1b}[<0;12;5M\u{1b}[?2026;1\u{24}y\u{1b}]11;rgb:1e/1e/1e\u{1b}P>|XTVERSION\u{1b}\\q");
for cut in 0..full.len() as u64 {
let part: Str = Str::from(&full[..cut as usize]);
let waited: u64 = tt_all(part.as_bytes(), false);
let done: u64 = tt_all(part.as_bytes(), true);
assert!(waited <= done + 1);
}
Ok(())
});
}

#[test]
fn absurd_parameters_saturate_huge_csi_numbers_mouse_coordinates_and_key_codes() {
rt::testing::check(|| {
assert!(matches!(tt_first("\u{1b}[99999999999999999999999999;99999999999999999999m".as_bytes(), true), Event::Unknown(_)));
assert!(matches!(tt_first("\u{1b}[<99999999999999999999;99999999999999999999;99999999999999999999M".as_bytes(), true), Event::Mouse { .. }));
assert!(matches!(tt_first("\u{1b}[1114111;1;97u".as_bytes(), true), Event::Key { .. }));
assert!(matches!(tt_first("\u{1b}[0;0;0u".as_bytes(), true), Event::Unknown(_)));
assert!(matches!(tt_first("\u{1b}[200~".as_bytes(), true), Event::Paste(_)));
let mut d: Decoder = decoder();
let ev: Event = next_event("\u{1b}[48;99999999999999999999;99999999999999999999;0;0t".as_bytes(), &mut d, true);
match ev {
Event::Resize { cols, rows, width: _, height: _, inband: _ } => { assert!(cols <= MAX_TERM_COLS && rows <= MAX_TERM_ROWS); },
_ => { assert!(false); },
}
// A size report with pixels larger than the cells it divides: no division by zero, no trap.
let mut f: Decoder = decoder();
let _ = next_event("\u{1b}[48;2;2;1;1t\u{1b}[<0;1;1M".as_bytes(), &mut f, true);
Ok(())
});
}

#[test]
fn invalid_utf_8_nul_and_control_bytes_are_refused_one_at_a_time() {
rt::testing::check(|| {
let bad: Str = Str::lit("\u{80}\u{bf}\u{c0}\u{af}\u{e0}\u{80}\u{ed}\u{a0}\u{80}\u{f4}\u{90}\u{80}\u{80}\u{f5}\u{00}\u{07}");
let n: u64 = tt_all(bad.as_bytes(), true);
// Sixteen refusals and controls, each its own event: what `bad` spells in bytes is not
// what it holds in scalars, and no byte may be skipped or merged.
assert_eq!(n, 16);
// Surrogates and past-U+10FFFF key codes are not scalars and never become a Char.
assert!(matches!(tt_first("\u{1b}[55296u".as_bytes(), true), Event::Unknown(_)));
assert!(matches!(tt_first("\u{1b}[1114112u".as_bytes(), true), Event::Unknown(_)));
Ok(())
});
}

#[test]
fn an_unterminated_reply_expires_and_the_next_byte_is_a_key_on_any_later_buffer_length() {
rt::testing::check(|| {
let mut long: Bytes = Bytes::with_capacity(240);
rt::push_bytes(&mut long, "\u{1b}]11;".as_bytes());
for _i in 0u64..200 {
rt::push_byte(&mut long, 97);
}
let mut s: InputStream = input_stream();
let first: Event = decode(&mut s, &long, 10);
assert!(matches!(first, Event::None));
let due: u64 = s.deadline;
assert!(due > 10);
// A much shorter read at the reply's deadline: the decoder's old offsets must not index it.
// The reply is dropped whole and the decoder is back in key mode.
let ev: Event = decode(&mut s, b"q", due);
assert!(matches!(s.cursor.mode, InputMode::Key));
assert!(!matches!(ev, Event::Paste(_)));
Ok(())
});
}

#[test]
fn an_interrupted_key_prefix_cannot_overrun_the_saved_array() {
rt::testing::check(|| {
let mut long: Bytes = Bytes::with_capacity(400);
rt::push_byte(&mut long, 27);
rt::push_byte(&mut long, 91);
for _i in 0u64..300 {
rt::push_byte(&mut long, 49);
}
// A second escape interrupts the over-long CSI: the prefix is longer than the save array.
let n: u64 = tt_all(&long, false);
assert_eq!(n, 0);
let mut d: Decoder = decoder();
let ev: Event = next_event(&long, &mut d, false);
assert!(matches!(ev, Event::None) && d.saved_len <= TI_CSI_MAX + 1);
Ok(())
});
}

#[test]
fn a_zero_sized_grid_is_a_legal_grid() {
rt::testing::check(|| {
let mut g: Grid = new_grid(0, 0);
assert!(g.cols == 0 && g.rows == 0 && !has_damage(&g) && tt_grid_stable(&g));
clear(&mut g);
invalidate(&mut g);
resize(&mut g, 3, 2);
assert!(tt_grid_stable(&g));
resize(&mut g, 0, 5);
assert!(tt_grid_stable(&g) && g.cols == 0 && g.rows == 5);
resize(&mut g, 7, 0);
assert!(tt_grid_stable(&g) && g.cols == 7 && g.rows == 0);
resize(&mut g, 0, 0);
assert!(tt_grid_stable(&g));
put_char(&mut g, 0, 0, rt::text::Char(120), default_style());
clear(&mut g);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(64);
// Nothing to draw at 0x0; the first frame still parks the hidden cursor.
let _primed: u64 = diff(&mut g, &mut e, &mut out);
assert_eq!(diff(&mut g, &mut e, &mut out), 0);
Ok(())
});
}

#[test]
fn a_single_cell_and_a_one_row_grid_keep_the_wide_glyph_invariant() {
rt::testing::check(|| {
let mut one: Grid = new_grid(1, 1);
put_char(&mut one, 0, 0, rt::text::Char(0x4eac), default_style());
assert!(tt_grid_stable(&one) && unpack_width(one.next_a[0]) == 1);
let mut row: Grid = new_grid(3, 1);
put_char(&mut row, 2, 0, rt::text::Char(0x4eac), default_style());
assert!(tt_grid_stable(&row) && unpack_width(row.next_a[2]) == 1);
put_char(&mut row, 1, 0, rt::text::Char(0x6771), default_style());
assert!(tt_grid_stable(&row));
Ok(())
});
}

#[test]
fn graphemes_and_combining_marks_at_the_last_column_never_split_a_cell() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 2);
for x in 0u64..4 {
put_grapheme(&mut g, x, 0, "e\u{301}", default_style());
put_grapheme(&mut g, x, 1, "👩‍👩‍👧‍👦", default_style());
assert!(tt_grid_stable(&g));
}
let mut g2: Grid = new_grid(2, 1);
put_grapheme(&mut g2, 1, 0, "👩‍👩‍👧‍👦", default_style());
assert!(tt_grid_stable(&g2));
let mut g3: Grid = new_grid(1, 1);
put_grapheme(&mut g3, 0, 0, "👩‍👩‍👧‍👦", default_style());
assert!(tt_grid_stable(&g3));
Ok(())
});
}

#[test]
fn absurd_columns_and_lengths_saturate_instead_of_wrapping() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 2);
let far: u64 = 0xffff_ffff_ffff_ffff;
put_char(&mut g, far, 0, rt::text::Char(120), default_style());
put_char(&mut g, far - 1, 1, rt::text::Char(0x4eac), default_style());
let end: u64 = put_str(&mut g, far - 3, 0, "hello", default_style());
assert!(end >= far - 3);
let clip: u64 = put_str_clipped(&mut g, far - 3, 0, far, "hello", default_style());
assert!(clip >= far - 3);
let signed_end: i64 = put_str_signed(&mut g, -9223372036854775808, -9223372036854775808, "x", default_style());
assert!(signed_end < 0);
assert!(tt_grid_stable(&g));
Ok(())
});
}

#[test]
fn bulk_lanes_with_stale_pool_indexes_odd_widths_and_absurd_counts_stay_in_bounds() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 1);
// A pooled glyph index the pool never held, and a width 3 no cell may carry.
let stale: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 0x7fff_ffff) as u64, 0, 1);
let wide3: u64 = heme_ui_tokens::cell_a(0x4eac, 0, 3);
let a: [u64; 3] = [stale, wide3, stale];
let b: [u64; 3] = [BLANK_B, BLANK_B, BLANK_B];
assert!(tt_grid_stable(&g));
assert_eq!(put_lanes(&mut g, 0, 0, &a, &b), 3);
// (the encoder half is its own test below, so a trap names the side it came from)
let mut narrowed: Grid = new_grid(6, 1);
let na: [u64; 3] = [stale, heme_ui_tokens::cell_a(0x4eac, 0, 1), stale];
assert_eq!(put_lanes(&mut narrowed, 0, 0, &na, &b), 3);
// A span longer than the row, and one starting past it, write only what fits.
let long_a: [u64; 3] = [BLANK_A, BLANK_A, BLANK_A];
assert_eq!(put_lanes(&mut g, 0, 0, &long_a, &b), 3);
assert_eq!(put_lanes(&mut g, 0, 99, &long_a, &b), 0);
assert_eq!(put_lanes(&mut g, 5, 0, &long_a, &b), 0);
assert!(tt_grid_stable(&g));
Ok(())
});
}

#[test]
fn an_out_of_pool_glyph_index_encodes_without_a_trap() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 1);
let stale: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 0x7fff_ffff) as u64, 0, 1);
// Seed directly so diff exercises row_lane_a and write_cell_utf8 on the raw stale word.
tt_seed_raw(&mut g, 0, 0, stale, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&g, 0, 0).a)));
let mut out: Bytes = Bytes::with_capacity(256);
let mut e: Encoder = new_encoder(true);
assert!(diff(&mut g, &mut e, &mut out) > 0 && !out.is_empty() && rt::text::from_utf8_lossy(&out).contains("?"));
Ok(())
});
}

#[test]
fn a_hand_built_width_3_word_encodes_without_a_trap() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 1);
let wide3: u64 = heme_ui_tokens::cell_a(0x4eac, 0, 3);
let b: [u64; 1] = [BLANK_B];
assert_eq!(put_lanes(&mut g, 0, 0, &[wide3], &b), 1);
let mut out: Bytes = Bytes::with_capacity(256);
let mut e: Encoder = new_encoder(true);
assert!(diff(&mut g, &mut e, &mut out) > 0 && !out.is_empty());
assert!(cell_text(&g, 0, 0) == " " && cell_width(&g, 0, 0) == 1 && g.cols == 6);
Ok(())
});
}

#[test]
fn the_encoder_writes_nothing_for_an_unchanged_grid_at_any_size() {
rt::testing::check(|| {
for cols in 0u64..5 {
for rows in 0u64..5 {
let mut g: Grid = new_grid(cols, rows);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(cols, rows) as usize);
// The first frame parks the hidden cursor; after it, nothing changed is nothing written.
let _primed: u64 = diff(&mut g, &mut e, &mut out);
assert_eq!(diff(&mut g, &mut e, &mut out), 0);
invalidate(&mut g);
let _ = diff(&mut g, &mut e, &mut out);
assert_eq!(diff(&mut g, &mut e, &mut out), 0);
}
}
Ok(())
});
}

#[test]
fn frame_capacity_and_a_huge_size_never_wrap() {
rt::testing::check(|| {
assert_eq!(frame_capacity(0, 0), 64);
let huge: u64 = frame_capacity(0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff);
assert_eq!(huge, 0xffff_ffff_ffff_ffff);
let big: u64 = frame_capacity(1024, 512);
assert_eq!(big, 1024 * 512 * 64 + 64);
Ok(())
});
}

#[test]
fn a_paste_never_leaks_payload_as_keys_and_a_missing_terminator_expires() {
rt::testing::check(|| {
let mut p: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut p, "\u{1b}[200~abc".as_bytes());
let mut d: Decoder = decoder();
assert!(matches!(next_event(&p, &mut d, false), Event::None));
assert!(matches!(next_event(&p, &mut d, true), Event::Paste(_)));
let mut big: Bytes = Bytes::with_capacity((PASTE_MAX_BYTES + 16) as usize);
rt::push_bytes(&mut big, "\u{1b}[200~".as_bytes());
big.resize((6 + PASTE_MAX_BYTES + 8) as usize, b'a');
let mut bd: Decoder = decoder();
let ev: Event = next_event(&big, &mut bd, false);
assert!(!matches!(ev, Event::Key { .. }));
assert!(bd.overflow);
Ok(())
});
}

#[test]
fn p0_2_a_ready_pipe_survives_a_refused_host_entry_and_an_unwatched_sigwinch() {
rt::testing::check(|| {
let ok: bool = {
let _layer_10 = TermExitBridgeLive::provide();
let _layer_11 = rt::sys::env::Empty::provide();

match 'try_8: {
let mut fds = PipePair { read: -1, write: -1 };
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
let end_9__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_9: {
rt::Flow::Value({
assert_eq!(rt::os::term_wait(fds.read, 0), 0);
let rejected = host_open_fds(fds.read, fds.write, HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
let inactive = !rejected.is_tty();
let status = Host::close(rejected);
assert!(inactive && status == ENOTTY);
assert_eq!(rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, rt::os::SIGWINCH), 0);
assert_eq!(rt::os::term_wait(fds.read, 0), 0);
assert_eq!(match rt::host::os::libc::write(fds.write, b"x") { Ok(v) => v, Err(e) => break 'defer_9 rt::Flow::Fail(e) }, 1);
assert_eq!(rt::os::term_wait(fds.read, 1_000_000_000), 1);
assert!((match tty_expect(fds.read, b"x") { Ok(v) => v, Err(e) => break 'defer_9 rt::Flow::Fail(e) }));
Ok(rt::os::term_wait(fds.read, 0) == 0)
})
};
{
tty_test_close(fds.read);
tty_test_close(fds.write);
}
match end_9__ {
rt::Flow::Value(v) => v,
rt::Flow::Fail(e) => Err(e),
}
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
assert!(ok);
Ok(())
});
}

#[test]
fn regression_truncated_buffer_in_inputmode_string_with_pending_esc_never_underflows_or_reads_oob() {
rt::testing::check(|| {
// 1. OSC 11 ending in ESC, then buffer cleared and replaced by bare "\\": must not underflow 0 - 1.
let mut d1: Decoder = decoder();
assert!(matches!(next_event_at(b"\x1b]11;rgb:11/22/33\x1b", &mut d1, false, 10), Event::None));
assert!(matches!(d1.mode, InputMode::String { .. }) && d1.reply_esc);
assert!(matches!(next_event_at(b"", &mut d1, false, 11), Event::None));
assert!(matches!(next_event_at(b"\\q", &mut d1, false, 12), Event::Unknown(_)));
assert!(matches!(d1.mode, InputMode::Key));
assert!(next_event_at(b"\\q", &mut d1, false, 12) == ti_typed(b'q' as u32, 0));
// 2. DCS XTVERSION truncated and then terminated by ST so body > end: must not loop OOB.
let mut d2: Decoder = decoder();
assert!(matches!(next_event_at(b"\x1bP>|Ghostty", &mut d2, false, 10), Event::None));
assert!(matches!(next_event_at(b"", &mut d2, false, 11), Event::None));
assert!(matches!(next_event_at(b"\x1b\\k", &mut d2, false, 12), Event::Unknown(_)));
assert!(matches!(d2.mode, InputMode::Key));
assert!(next_event_at(b"\x1b\\k", &mut d2, false, 12) == ti_typed(b'k' as u32, 0));
Ok(())
});
}

#[test]
fn regression_malformed_bracketed_paste_csi_params_never_enter_paste_mode() {
rt::testing::check(|| {
let cases: [Str; 6] = [Str::lit("\u{1b}[200:1~a"), Str::lit("\u{1b}[200:0:1~a"), Str::lit("\u{1b}[200;0;1~a"), Str::lit("\u{1b}[200;0;0;1~a"), Str::lit("\u{1b}[200;0;0;0;0;1~a"), Str::lit("\u{1b}[200:0:0:1~a")];
for c in 0u64..6 {
let mut d: Decoder = decoder();
let mut rx: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut rx, cases[c as usize].as_bytes());
{
let v = &rx[..];
let e1: Event = next_event_at(v, &mut d, false, 10);
let e2: Event = next_event_at(v, &mut d, false, 10);
assert!(matches!(e1, Event::Unknown(_)) && e2 == ti_typed(b'a' as u32, 0) && matches!(d.mode, InputMode::Key));
}
}
Ok(())
});
}

#[test]
fn regression_put_u64_and_put_str_signed_saturate_at_u64_and_i64_extremes_without_overflow_or_spin() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 2);
let st: Style = default_style();
let max_u: u64 = 0xffff_ffff_ffff_ffff;
let max_i: i64 = 9223372036854775807;
let min_i: i64 = -9223372036854775808;
// Huge column + huge width saturates at u64::MAX in O(1) without trapping.
assert_eq!(put_u64(&mut g, max_u - 2, 0, 1_000_000_000, 12345, st), max_u);
// Huge width from col 0 fills visible clip with spaces in O(cols), never spinning 1e9 times.
assert_eq!(put_u64(&mut g, 0, 0, 1_000_000_000, 42, st), 1_000_000_000);
assert!(cell_text(&g, 0, 0) == " " && cell_text(&g, 7, 0) == " ");
// Signed extreme positions saturate instead of trapping or wrapping negative.
assert_eq!(put_str_signed(&mut g, max_i - 1, -1, "hello", st), max_i);
assert_eq!(put_str_signed(&mut g, max_i - 1, 0, "hello", st), max_i);
assert_eq!(put_str_signed(&mut g, min_i, 0, "東a", st), min_i + 3);
assert!(verify_invariants(&g));
Ok(())
});
}

#[test]
fn regression_cell_text_and_diff_handle_malformed_or_truncated_pooled_grapheme_bytes_without_trapping() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
// Inject a truncated 3-byte UTF-8 sequence [0xe2, 0x82] and a UTF-16 surrogate [0xed, 0xa0, 0x80].
let off0: u64 = g.pool.bytes.len() as u64;
g.pool.bytes.push(0xe2);
g.pool.bytes.push(0x82);
let gl0: u32 = tg_pool_insert_raw(&mut g.pool, 1, off0, 2);
let off1: u64 = g.pool.bytes.len() as u64;
g.pool.bytes.push(0xed);
g.pool.bytes.push(0xa0);
g.pool.bytes.push(0x80);
let gl1: u32 = tg_pool_insert_raw(&mut g.pool, 2, off1, 3);
let a: [u64; 2] = [heme_ui_tokens::cell_a(gl0 as u64, 0, 1), heme_ui_tokens::cell_a(gl1 as u64, 0, 1)];
let b: [u64; 2] = [BLANK_B, BLANK_B];
assert_eq!(put_lanes(&mut g, 0, 0, &a, &b), 2);
assert!(g.cols == 4 && g.rows == 1);
assert!(cell_text(&g, 0, 0) == "" && cell_text(&g, 1, 0) == "");
let mut out: Bytes = Bytes::with_capacity(64);
let mut e: Encoder = new_encoder(true);
assert!(diff(&mut g, &mut e, &mut out) > 0 && !out.is_empty());
Ok(())
});
}

#[test]
fn regression_screen_0x0_0x5_5x0_1x1_present_and_narrow_resize_with_wide_chars_at_cols_1() {
rt::testing::check(|| {
let mut u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 0, 0);
let _ = u.present(1);
assert!(verify_invariants(&u.grid));
let sizes: [(u16, u16); 6] = [(0, 5), (5, 0), (1, 1), (5, 2), (1, 2), (0, 0)];
for i in 0u64..6 {
let (c, r) = sizes[i as usize];
u.fit(c, r);
let _ = u.present(i + 2);
assert!(u.cols == c && u.rows == r && verify_invariants(&u.grid));
}
// Wide CJK, emoji, and combining marks at cols - 1 across widths 1..=6, plus narrowing resize.
for w in 1u64..7 {
let mut g: Grid = new_grid(w, 2);
let st: Style = style_fg_bg(rgb(200, 180, 120), ansi(ANSI_BLUE));
put_char(&mut g, w - 1, 0, rt::text::Char(0x6771), st);
put_grapheme(&mut g, w - 1, 1, "e\u{0301}\u{0302}", st);
let _ = put_str(&mut g, w - 1, 0, "東\u{0301}👩‍👩‍👧‍👦", st);
assert!(verify_invariants(&g));
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(w, 2) as usize);
let _ = diff(&mut g, &mut e, &mut out);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
if w > 1 {
resize(&mut g, w - 1, 1);
assert!(verify_invariants(&g));
}
resize(&mut g, 0, 0);
assert!(verify_invariants(&g));
}
Ok(())
});
}

pub(crate) fn tt_push_hostile_token(dst: &mut Bytes, rng: &mut Rng) {
let kind: u64 = rng.below(16);
if kind == 0 {
rt::push_bytes(dst, "\u{1b}[99999999999999999999;99999999999999999999u".as_bytes());
} else if kind == 1 {
rt::push_bytes(dst, "\u{1b}[<99999999999999999999;-99999999999999999999;-1M".as_bytes());
} else if kind == 2 {
rt::push_bytes(dst, "\u{1b}[48;99999999999999999999;99999999999999999999;99999999999999999999;99999999999999999999t".as_bytes());
} else if kind == 3 {
rt::push_bytes(dst, "\u{1b}[".as_bytes());
let n: u64 = 260 + rng.below(40);
for _i in 0..n {
rt::push_byte(dst, (48 + rng.below(10)) as u8);
}
rt::push_byte(dst, b'm');
} else if kind == 4 {
rt::push_bytes(dst, "\u{1b}]11;rgb:ffff/8000/".as_bytes());
for _i in 0u64..160 {
rt::push_byte(dst, b'a');
}
} else if kind == 5 {
rt::push_bytes(dst, "\u{1b}P>|".as_bytes());
for _i in 0u64..160 {
rt::push_byte(dst, b'x');
}
rt::push_bytes(dst, "\u{1b}\\".as_bytes());
} else if kind == 6 {
rt::push_bytes(dst, "\u{1b}_Ga=T,q=2;".as_bytes());
for _i in 0u64..150 {
rt::push_byte(dst, b'y');
}
} else if kind == 7 {
rt::push_bytes(dst, "\u{1b}^pm-payload\u{1b}X".as_bytes());
} else if kind == 8 {
rt::push_bytes(dst, "\u{1b}[200~paste\u{1b}[202~".as_bytes());
if (rng.next() & 1) == 0 {
rt::push_bytes(dst, "\u{1b}[201~".as_bytes());
} else {
rt::push_byte(dst, 3);
}
} else if kind == 9 {
rt::push_bytes(dst, "\u{1b}[200:1~a\u{1b}[200;0;1~b".as_bytes());
} else if kind == 10 {
// Malformed UTF-8: lone continuation, overlongs, UTF-16 surrogates, >U+10FFFF, 0xFF.
let bad: [u8; 13] = [0x80, 0xc0, 0xaf, 0xe0, 0x80, 0xaf, 0xed, 0xa0, 0x80, 0xf4, 0x90, 0x80, 0xff];
for i in 0u64..13 {
rt::push_byte(dst, bad[i as usize]);
}
} else if kind == 11 {
rt::push_bytes(dst, "\u{1b}[?1016;1\u{24}y\u{1b}[48;24;80;480;640t\u{1b}[<35;123;456M".as_bytes());
} else if kind == 12 {
rt::push_bytes(dst, "\u{1b}[97;1;55296:65:1114112:66u".as_bytes());
} else if kind == 13 {
rt::push_bytes(dst, "é東🦀\u{1b}🦀e\u{0301}".as_bytes());
} else if kind == 14 {
rt::push_bytes(dst, "\u{1b}[1;5\u{1b}[?cC".as_bytes());
} else {
for _i in 0u64..12 {
rt::push_byte(dst, (rng.next() & 0xff) as u8);
}
}
}

#[test]
fn deterministic_seeded_hostile_vt_fuzzer_huge_csi_unclosed_strings_paste_mouse_malformed_utf_8() {
rt::testing::check(|| {
let mut rng: Rng = rt::rand::seeded(0x5eed_cafe_beef_1234);
let mut corpus: Bytes = Bytes::with_capacity(2048);
let mut rx: Bytes = Bytes::with_capacity(2048);
for seed_idx in 0u64..32 {
corpus.clear();
for _tok in 0u64..8 {
tt_push_hostile_token(&mut corpus, &mut rng);
}
let mut s: InputStream = input_stream();
rx.clear();
let mut pos: u64 = 0;
let mut now: u64 = 1_000_000 + seed_idx * 100;
while pos < corpus.len() as u64 {
let chunk: u64 = (1 + rng.below(7)).min(corpus.len() as u64 - pos);
for k in 0..chunk {
rt::push_byte(&mut rx, corpus[(pos + k) as usize]);
}
pos = pos + chunk;
now = now + 1_000_000;
{
let mut guard: u64 = 0;
loop {
if guard >= 512 {
assert!(false);
break;
}
let ev: Event = decode(&mut s, &rx, now);
assert!(s.cursor.saved_len <= TI_SAVED_CAP);
match ev {
Event::None => break,
Event::Key { code, .. } => {
if code >= 0x80 {
assert!(ti_is_scalar(code as u64));
}
},
Event::Resize { cols, rows, .. } => {
assert!(cols <= MAX_TERM_COLS && rows <= MAX_TERM_ROWS);
},
_ => {},
}
{
guard = guard + 1;
continue;
};
}
}
compact_input(&mut s, &mut rx);
assert!(rx.len() <= 2048);
// Periodically fire pending deadline to exercise expiry paths.
if (rng.next() & 7) == 0 && s.deadline != 0 {
now = s.deadline;
let _ = decode(&mut s, &rx, now);
compact_input(&mut s, &mut rx);
}
}
// Expire any unclosed string/paste/escape, then verify trailing sentinel 'Z' decodes cleanly.
if s.deadline != 0 {
now = s.deadline;
let _ = decode(&mut s, &rx, now);
compact_input(&mut s, &mut rx);
}
now = now + PASTE_TIMEOUT_NS;
let _ = decode(&mut s, &rx, now);
compact_input(&mut s, &mut rx);
rt::push_byte(&mut rx, b'Z');
let got_z: bool = {
let mut k: u64 = 0;
loop {
if k >= 64 {
break false;
}
let ev: Event = decode(&mut s, &rx, now);
if ev == ti_typed(b'Z' as u32, 0) {
break true;
}
if matches!(ev, Event::None) {
break false;
}
{
k = k + 1;
continue;
};
}
};
assert!(got_z);
}
Ok(())
});
}

pub(crate) fn tt_budget_hostile_decode(s: &mut InputStream, rx: &mut Bytes, payload: &[u8]) -> u64 {
let _budget = AllocBudget::new(0);
let mut events: u64 = 0;
let mut pos: u64 = 0;
let mut now: u64 = 1000;
while pos < payload.len() as u64 {
let step: u64 = (payload.len() as u64 - pos).min(19);
rt::push_bytes(rx, &payload[pos as usize..(pos + step) as usize]);
pos = pos + step;
now = now + 100;
loop {
let ev: Event = decode(s, rx, now);
if matches!(ev, Event::None) {
break;
}
events = events + 1;
}
compact_input(s, rx);
}
if s.deadline != 0 {
now = s.deadline;
loop {
let ev: Event = decode(s, rx, now);
if matches!(ev, Event::None) {
break;
}
events = events + 1;
}
compact_input(s, rx);
}
events
}

#[test]
fn steady_state_hostile_vt_decode_hot_path_makes_zero_heap_allocations() {
rt::testing::check(|| {
let mut payload: Bytes = Bytes::with_capacity(2048);
rt::push_bytes(&mut payload, "\u{1b}[99999999999999999999A".as_bytes());
rt::push_bytes(&mut payload, "\u{1b}[?1016;1\u{24}y\u{1b}[48;24;80;480;640t".as_bytes());
rt::push_bytes(&mut payload, "\u{1b}[<0;-5;12M\u{1b}[<35;120;240M\u{1b}[<0;120;240m".as_bytes());
rt::push_bytes(&mut payload, "\u{1b}[97;1;65:66u".as_bytes());
// Overlong >256B CSI drain.
rt::push_bytes(&mut payload, "\u{1b}[".as_bytes());
for _i in 0u64..320 {
rt::push_byte(&mut payload, b'9');
}
rt::push_byte(&mut payload, b'm');
// Overflowing >128B OSC and APC strings.
rt::push_bytes(&mut payload, "\u{1b}]11;rgb:".as_bytes());
for _i in 0u64..200 {
rt::push_byte(&mut payload, b'a');
}
rt::push_byte(&mut payload, 7);
rt::push_bytes(&mut payload, "\u{1b}_Ga=T;".as_bytes());
for _i in 0u64..200 {
rt::push_byte(&mut payload, b'b');
}
rt::push_bytes(&mut payload, "\u{1b}\\".as_bytes());
// Malformed UTF-8 followed by valid UTF-8 and ASCII.
rt::push_byte(&mut payload, 0xc0);
rt::push_byte(&mut payload, 0xaf);
rt::push_byte(&mut payload, 0xed);
rt::push_byte(&mut payload, 0xa0);
rt::push_byte(&mut payload, 0x80);
rt::push_bytes(&mut payload, "é東q".as_bytes());
let mut s: InputStream = input_stream();
let mut rx: Bytes = Bytes::with_capacity(512);
let n: u64 = tt_budget_hostile_decode(&mut s, &mut rx, &payload);
assert!(n >= 10 && rx.is_empty() && matches!(s.cursor.mode, InputMode::Key));
Ok(())
});
}

pub(crate) fn tt_budget_cell_diff_hot(g: &mut Grid, e_tc: &mut Encoder, e_256: &mut Encoder, e_16: &mut Encoder, lane_a: &[u64], lane_b: &[u64], out: &mut Bytes) -> u64 {
let _budget = AllocBudget::new(0);
let st: Style = style_full(rgb(210, 120, 45), rgb(24, 30, 42), ATTR_BOLD);
let mut total: u64 = 0;
for f in 0u64..6 {
clear(g);
let _ = put_lanes(g, 0, 0, lane_a, lane_b);
put_octant(g, f % 20, 1, (f * 37) as u8, st);
put_braille(g, (f + 1) % 20, 1, (f * 53) as u8, st);
put_eighth_h(g, (f + 2) % 20, 1, ((f % 8) + 1) as u8, st);
put_eighth_v(g, (f + 3) % 20, 1, ((f % 8) + 1) as u8, st);
let _ = put_str_clipped(g, 0, 2, 24, "steady hot ASCII text", st);
let _ = put_str_signed(g, -2, 3, "shifted text", st);
let _ = put_u64(g, 0, 4, 10, 123456 + f, st);
let _ = settle_damage(g);
out.clear();
if f % 3 == 0 {
total = total + diff(g, e_tc, out);
} else if f % 3 == 1 {
invalidate(g);
total = total + diff(g, e_256, out);
} else {
invalidate(g);
total = total + diff(g, e_16, out);
}
}
total
}

#[test]
fn steady_state_cell_draw_subcell_put_lanes_and_multi_depth_diff_allocate_nothing() {
rt::testing::check(|| {
let mut g: Grid = new_grid(40, 8);
let mut e_tc: Encoder = new_encoder(true);
let mut e_256: Encoder = new_encoder(true);
e_256.depth = ColorDepth::C256;
let mut e_16: Encoder = new_encoder(true);
e_16.depth = ColorDepth::C16;
let mut out: Bytes = Bytes::with_capacity(frame_capacity(40, 8) as usize);
let st: Style = style_fg_bg(rgb(180, 90, 220), rgb(16, 20, 28));
let wa: u64 = pack_cell_a(b'#' as u32, st.attr, 1);
let wb: u64 = pack_cell_b(st.fg, st.bg);
let la: [u64; 16] = [wa; 16];
let lb: [u64; 16] = [wb; 16];
let total: u64 = tt_budget_cell_diff_hot(&mut g, &mut e_tc, &mut e_256, &mut e_16, &la, &lb, &mut out);
assert!(total > 0 && verify_invariants(&g));
Ok(())
});
}

#[test]
fn r9_oversized_resize_scales_pixels_clamped_edge_scroll_put_char_fill_rect_uncertain_width_termversion_reset_links_toggle() {
rt::testing::check(|| {
// 1. Oversized resize scales pixel width proportionally so SGR-pixel mouse col stays exact (8px/cell).
let mut d: Decoder = decoder();
let mut s1: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut s1, "\u{1b}[?1016;1\u{24}y\u{1b}[48;24;2048;480;16384t\u{1b}[<0;17;1M".as_bytes());
{
let v = &s1[..];
let _ = next_event_at(v, &mut d, false, 10);
let _ = next_event_at(v, &mut d, false, 10);
let ev: Event = next_event_at(v, &mut d, false, 10);
assert!((match ev {
Event::Mouse { col, row, .. } => col == 2 && row == 0,
_ => false,
}));
}
// 2. Clamped Screen (80x600 -> 80x512) disables bare LF edge scroll.
let mut sc_big: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 600);
assert!(sc_big.enc.rows_clamped);
assert!(!ts_edge_scroll(&sc_big.grid, &sc_big.enc, Band { top: 0, bot: sc_big.grid.rows - 1, n: 1, up: true, gain: 1 }));
// Even after ti_resize clamps a 600-row report to MAX_TERM_ROWS (512), bare LF edge scroll stays off.
sc_heard(&mut sc_big, Event::Resize { cols: 80, rows: MAX_TERM_ROWS, width: 0, height: 0, inband: true });
assert!(!ts_edge_scroll(&sc_big.grid, &sc_big.enc, Band { top: 0, bot: sc_big.grid.rows - 1, n: 1, up: true, gain: 1 }));
// 3. put_char and fill_rect pool width_uncertain scalars (U+2764) just like put_str.
let mut g1: Grid = new_grid(4, 1);
put_char(&mut g1, 0, 0, rt::text::Char(0x2764), default_style());
put_char(&mut g1, 1, 0, rt::text::Char(120), default_style());
let mut g2: Grid = new_grid(4, 1);
put_str(&mut g2, 0, 0, "\u{2764}x", default_style());
assert!((g1.next_a[0] & GLYPH_POOL_BIT as u64) != 0);
assert!((g2.next_a[0] & GLYPH_POOL_BIT as u64) != 0);
let mut g3: Grid = new_grid(3, 1);
fill_rect(&mut g3, heme_ui_tokens::Area::new(0, 0, 2, 1), rt::text::Char(0x2764), default_style());
assert!((g3.next_a[0] & GLYPH_POOL_BIT as u64) != 0);
// 4. Definitive TermVersion(Alacritty / XTerm) clears contradictory Kitty-inferred capabilities.
let mut kc: Caps = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(kc.osc8 && kc.osc52 && kc.rep && kc.glyphs == Glyphs::Octant && matches!(kc.notify, NotifyProto::Osc99));
let _ = kc.apply_event(Event::TermVersion { kind: Kind::Alacritty, major: 0, minor: 13, patch: 0 });
assert!(kc.osc8 && kc.osc52 && kc.explicit_cursor_pos && !kc.rep && kc.glyphs == Glyphs::Block && matches!(kc.notify, NotifyProto::None));
let _ = kc.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 });
assert!(!kc.osc8 && !kc.osc52 && !kc.rep && kc.glyphs == Glyphs::Block && matches!(kc.notify, NotifyProto::None));
// Windows Terminal version reply preserves Osc777 notifications established by WT_SESSION.
let mut wt: Caps = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_wt_session: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(wt.notify, NotifyProto::Osc777));
let _ = wt.apply_event(Event::TermVersion { kind: Kind::WindowsTerminal, major: 1, minor: 22, patch: 0 });
assert!(matches!(wt.notify, NotifyProto::Osc777));
// TERM_PROGRAM="Windows Terminal" without WT_SESSION also resolves Osc777 via term_kind_notify.
let wt_prog: Caps = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("Windows Terminal")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(wt_prog.kind == Kind::WindowsTerminal && matches!(wt_prog.notify, NotifyProto::Osc777));
// 5. encoder_follow toggling look.links marks depth_dirty so linked cells emit/clear OSC 8.
let mut e: Encoder = new_encoder(false);
e.has_frame = true;
assert!(!e.osc8 && !e.depth_dirty);
encoder_follow(&mut e, Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, links: true, undercurl: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } });
assert!(e.osc8 && e.depth_dirty);
// 6. Event.Mode preserves caller's look.depth change (does not revert Mono back to Truecolor).
let mut sm: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 16, 4);
sm.look.depth = ColorDepth::Mono;
sc_heard(&mut sm, Event::Mode { mode: 2027, value: 0 });
assert!(sm.look.depth == ColorDepth::Mono && sm.enc.depth == ColorDepth::Mono);
Ok(())
});
}

#[test]
fn compaction_and_resize_sanitize_stale_pooled_glyph_indices_so_later_interns_cannot_alias() {
rt::testing::check(|| {
// 1. Non-empty pool: stale idx >= pool_len is replaced with '?' preserving attr/flags/width.
let mut g: Grid = new_grid(4, 1);
let live_gl: u32 = pool_intern(&mut g.pool, "a\u{0301}");
let live_a: u64 = pack_cell_a(live_gl, ATTR_NONE, 1);
let stale_a: u64 = pack_cell_a_flags(GLYPH_POOL_BIT | 2, ATTR_BOLD, 1, 7);
tt_seed_raw(&mut g, 0, 0, live_a, BLANK_B);
tt_seed_raw(&mut g, 1, 0, stale_a, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&g, 1, 0).a)));
commit(&mut g);
assert!(is_pooled_glyph(unpack_glyph(front_cell(&g, 1, 0).a)));
compact_pool(&mut g);
let na1: u64 = cell(&g, 1, 0).a;
let fa1: u64 = front_cell(&g, 1, 0).a;
assert!(!is_pooled_glyph(unpack_glyph(na1)) && unpack_glyph(na1) == 63);
assert!(unpack_attr(na1) == ATTR_BOLD && unpack_flags(na1) == 7 && unpack_width(na1) == 1);
assert!(fa1 == na1 && cell_text(&g, 0, 0) == "a\u{0301}");
assert_eq!(g.front_hashes[0], row_hash(&g, 0));
let _ = pool_intern(&mut g.pool, "b\u{0301}");
let _ = pool_intern(&mut g.pool, "c\u{0301}");
let _ = pool_intern(&mut g.pool, "d\u{0301}");
assert!(cell_text(&g, 1, 0) == "?" && verify_invariants(&g));
// 2. Empty pool: compact_pool sanitizes both next_a and front_a.
let mut ge: Grid = new_grid(2, 1);
let stale0: u64 = pack_cell_a_flags(GLYPH_POOL_BIT | 0, ATTR_ITALIC, 1, 3);
tt_seed_raw(&mut ge, 0, 0, stale0, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&ge, 0, 0).a)));
commit(&mut ge);
assert!(is_pooled_glyph(unpack_glyph(front_cell(&ge, 0, 0).a)));
compact_pool(&mut ge);
let ena: u64 = cell(&ge, 0, 0).a;
assert!(!is_pooled_glyph(unpack_glyph(ena)) && unpack_glyph(ena) == 63);
assert!(unpack_attr(ena) == ATTR_ITALIC && unpack_flags(ena) == 3 && front_cell(&ge, 0, 0).a == ena);
assert_eq!(ge.front_hashes[0], row_hash(&ge, 0));
let _ = pool_intern(&mut ge.pool, "x\u{0301}");
assert!(cell_text(&ge, 0, 0) == "?" && verify_invariants(&ge));
// 3. Empty pool + resize sanitizes stale next_a while keeping INVALID_CELL_A in front_a.
let mut gr: Grid = new_grid(2, 1);
tt_seed_raw(&mut gr, 0, 0, stale0, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&gr, 0, 0).a)));
resize(&mut gr, 4, 1);
assert!(!is_pooled_glyph(unpack_glyph(cell(&gr, 0, 0).a)));
assert!(unpack_glyph(cell(&gr, 0, 0).a) == 63 && front_cell(&gr, 0, 0).a == INVALID_CELL_A);
let _ = pool_intern(&mut gr.pool, "y\u{0301}");
assert!(cell_text(&gr, 0, 0) == "?" && verify_invariants(&gr));
// 4. maybe_compact_pool also triggers when stale cells are present (empty or n == live == 1).
let mut gm: Grid = new_grid(2, 1);
tt_seed_raw(&mut gm, 0, 0, stale0, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&gm, 0, 0).a)));
maybe_compact_pool(&mut gm);
assert!(!is_pooled_glyph(unpack_glyph(cell(&gm, 0, 0).a)));
assert_eq!(unpack_glyph(cell(&gm, 0, 0).a), 63);
let mut gm2: Grid = new_grid(2, 1);
let lg2: u32 = pool_intern(&mut gm2.pool, "z\u{0301}");
tt_seed_raw(&mut gm2, 0, 0, pack_cell_a(lg2, ATTR_NONE, 1), BLANK_B);
tt_seed_raw(&mut gm2, 1, 0, stale_a, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&gm2, 1, 0).a)));
maybe_compact_pool(&mut gm2);
assert_eq!(&*cell_text(&gm2, 0, 0), "z\u{0301}");
assert!(!is_pooled_glyph(unpack_glyph(cell(&gm2, 1, 0).a)));
assert_eq!(unpack_glyph(cell(&gm2, 1, 0).a), 63);
assert!(verify_invariants(&gm2));
Ok(())
});
}

#[test]
fn put_lanes_normalizes_interior_width_3_sentinel_words_and_adjacent_split_continuations() {
rt::testing::check(|| {
let bg: Color = rgb(10, 20, 30);
let b_word: u64 = pack_cell_b(rgb(200, 100, 50), bg);
let b_blank: u64 = pack_cell_b(Color::Default, bg);
let pa: u64 = pack_cell_a(b'a' as u32, ATTR_NONE, 1);
let pb: u64 = pack_cell_a(b'b' as u32, ATTR_NONE, 1);
let w2: u64 = pack_cell_a(0x4eac, ATTR_NONE, 2);
let w0: u64 = pack_cell_a(0, ATTR_NONE, 0);
let w3: u64 = heme_ui_tokens::cell_a(0x4eac, 0, 3);
let mut g1: Grid = new_grid(5, 1);
commit(&mut g1);
assert_eq!(put_lanes(&mut g1, 0, 0, &[pa, w3, pb], &[b_word, b_word, b_word]), 3);
assert!(cell_text(&g1, 0, 0) == "a" && cell_text(&g1, 1, 0) == " " && cell_text(&g1, 2, 0) == "b");
assert!(cell_width(&g1, 1, 0) == 1 && cell(&g1, 1, 0).b == b_blank);
assert!(is_row_damaged(&g1, 0) && verify_invariants(&g1));
let mut g2: Grid = new_grid(6, 1);
let bs5: [u64; 5] = [b_word, b_word, b_word, b_word, b_word];
assert_eq!(put_lanes(&mut g2, 0, 0, &[pa, w3, w0, w0, pb], &bs5), 5);
assert!(cell_text(&g2, 0, 0) == "a" && cell_text(&g2, 4, 0) == "b");
for c in 1u64..4 {
assert!(cell_text(&g2, c, 0) == " " && cell_width(&g2, c, 0) == 1 && cell(&g2, c, 0).b == b_blank);
}
assert!(verify_invariants(&g2));
let mut g3: Grid = new_grid(6, 1);
assert_eq!(put_lanes(&mut g3, 0, 0, &[pa, w2, w3, w0, pb], &bs5), 5);
for c in 1u64..4 {
assert!(cell_text(&g3, c, 0) == " " && cell_width(&g3, c, 0) == 1 && cell(&g3, c, 0).b == b_blank);
}
assert!(cell_text(&g3, 0, 0) == "a" && cell_text(&g3, 4, 0) == "b" && verify_invariants(&g3));
let mut g4: Grid = new_grid(5, 1);
assert_eq!(put_lanes(&mut g4, 0, 0, &[w2, w0, w3, pb], &[b_word, b_word, b_word, b_word]), 4);
assert!(cell_width(&g4, 0, 0) == 2 && cell_width(&g4, 1, 0) == 0);
assert!(cell_text(&g4, 2, 0) == " " && cell(&g4, 2, 0).b == b_blank);
assert!(cell_text(&g4, 3, 0) == "b" && verify_invariants(&g4));
// Length 9 with change at index 0 and width-3 sentinel in both second 4-wide chunk (6) and tail (8).
let mut g5: Grid = new_grid(9, 1);
let a9: [u64; 9] = [pa, pa, pa, pa, pa, pa, w3, pb, w3];
let b9: [u64; 9] = [b_word, b_word, b_word, b_word, b_word, b_word, b_word, b_word, b_word];
assert_eq!(put_lanes(&mut g5, 0, 0, &a9, &b9), 9);
assert!(cell_text(&g5, 6, 0) == " " && cell(&g5, 6, 0).b == b_blank);
assert!(cell_text(&g5, 8, 0) == " " && cell(&g5, 8, 0).b == b_blank);
assert!(cell_text(&g5, 7, 0) == "b" && verify_invariants(&g5));
// Unchanged 9-cell rewrite does not mark the row damaged.
commit(&mut g5);
let clean9: [u64; 9] = [pa, pa, pa, pa, pa, pa, BLANK_A, pb, BLANK_A];
let cleanb9: [u64; 9] = [b_word, b_word, b_word, b_word, b_word, b_word, b_blank, b_word, b_blank];
assert_eq!(put_lanes(&mut g5, 0, 0, &clean9, &cleanb9), 9);
assert!(!is_row_damaged(&g5, 0) && verify_invariants(&g5));
// Replaying the raw sentinel-containing span against the normalized row also stays undamaged.
assert_eq!(put_lanes(&mut g5, 0, 0, &a9, &b9), 9);
assert!(!is_row_damaged(&g5, 0) && verify_invariants(&g5));
Ok(())
});
}

#[test]
fn compact_pool_downgrades_wide_stale_pooled_cells_refreshes_front_hashes_and_keeps_diff_cursor_exact() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
let stale_w2: u64 = pack_cell_a(GLYPH_POOL_BIT | 0, ATTR_NONE, 2);
let cont: u64 = pack_cell_a(0, ATTR_NONE, 0);
let px: u64 = pack_cell_a(b'X' as u32, ATTR_NONE, 1);
// Seed raw stale wide cell directly to exercise compact_pool (bypassing put_lanes sanitization).
g.next_a[0] = stale_w2;
g.next_a[1] = cont;
g.next_a[2] = px;
mark_row_damaged(&mut g, 0);
commit(&mut g);
compact_pool(&mut g);
assert!(unpack_glyph(cell(&g, 0, 0).a) == 63 && unpack_width(cell(&g, 0, 0).a) == 1);
assert!(cell_text(&g, 1, 0) == " " && unpack_width(cell(&g, 1, 0).a) == 1);
assert_eq!(front_cell(&g, 0, 0).a, cell(&g, 0, 0).a);
assert_eq!(front_cell(&g, 1, 0).a, cell(&g, 1, 0).a);
assert_eq!(g.front_hashes[0], row_hash(&g, 0));
assert!(verify_invariants(&g));
// Diffing after compacting a wide stale cell must advance past '?' + ' ' before 'X' (not emit "?X").
let mut gd: Grid = new_grid(4, 1);
gd.next_a[0] = stale_w2;
gd.next_a[1] = cont;
gd.next_a[2] = px;
mark_row_damaged(&mut gd, 0);
compact_pool(&mut gd);
let mut enc: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(64);
let _ = diff(&mut gd, &mut enc, &mut out);
let s: Str = rt::text::from_utf8_lossy(&out);
assert!(s.contains("? X") && !s.contains("?X"));
// Replaying a stale pooled span via put_lanes after commit does not mark the row damaged.
let mut gp: Grid = new_grid(3, 1);
assert_eq!(put_lanes(&mut gp, 0, 0, &[stale_w2, cont, px], &[BLANK_B, BLANK_B, BLANK_B]), 3);
commit(&mut gp);
assert_eq!(put_lanes(&mut gp, 0, 0, &[stale_w2, cont, px], &[BLANK_B, BLANK_B, BLANK_B]), 3);
assert!(!is_row_damaged(&gp, 0) && verify_invariants(&gp));
// Non-empty pool: compact_pool sanitizes a wide stale cell and refreshes front_hashes.
let mut gn: Grid = new_grid(4, 1);
let live_gl: u32 = pool_intern(&mut gn.pool, "e\u{0301}");
let live_a: u64 = pack_cell_a(live_gl, ATTR_NONE, 1);
let stale_w2_hi: u64 = pack_cell_a(GLYPH_POOL_BIT | 3, ATTR_NONE, 2);
tt_seed_raw(&mut gn, 0, 0, live_a, BLANK_B);
tt_seed_raw(&mut gn, 1, 0, stale_w2_hi, BLANK_B);
tt_seed_raw(&mut gn, 2, 0, cont, BLANK_B);
tt_seed_raw(&mut gn, 3, 0, px, BLANK_B);
commit(&mut gn);
assert!(is_pooled_glyph(unpack_glyph(front_cell(&gn, 1, 0).a)));
let h_before: u64 = gn.front_hashes[0];
compact_pool(&mut gn);
assert_eq!(&*cell_text(&gn, 0, 0), "e\u{0301}");
assert!(unpack_glyph(cell(&gn, 1, 0).a) == 63 && unpack_width(cell(&gn, 1, 0).a) == 1);
assert!(cell(&gn, 2, 0).a == BLANK_A && front_cell(&gn, 2, 0).a == BLANK_A);
assert!(gn.front_hashes[0] != h_before && gn.front_hashes[0] == row_hash(&gn, 0));
assert!(verify_invariants(&gn));
Ok(())
});
}

#[test]
fn stale_pooled_width_0_continuation_and_width_3_sentinel_sanitize_cleanly_with_invariants() {
rt::testing::check(|| {
let fg: Color = rgb(200, 100, 50);
let bg: Color = rgb(10, 20, 30);
let b_word: u64 = pack_cell_b(fg, bg);
let b_blank: u64 = pack_cell_b(Color::Default, bg);
let w2: u64 = pack_cell_a(0x4eac, ATTR_NONE, 2);
let cont: u64 = pack_cell_a(0, ATTR_NONE, 0);
let stale_cont: u64 = pack_cell_a(GLYPH_POOL_BIT | 0, ATTR_NONE, 0);
let stale_w3: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 0) as u64, 0, 3);
let px: u64 = pack_cell_a(b'X' as u32, ATTR_NONE, 1);
// 1. put_lanes on [valid_w2, stale_w0] clears glyph to 0, keeps width 0 and bg.
let mut g1: Grid = new_grid(2, 1);
assert_eq!(put_lanes(&mut g1, 0, 0, &[w2, stale_cont], &[b_word, b_word]), 2);
let c1: Cell = cell(&g1, 1, 0);
assert!(!is_pooled_glyph(unpack_glyph(c1.a)) && unpack_glyph(c1.a) == 0 && unpack_width(c1.a) == 0);
assert!(unpack_bg(c1.b) == bg && verify_invariants(&g1));
commit(&mut g1);
assert_eq!(put_lanes(&mut g1, 0, 0, &[w2, stale_cont], &[b_word, b_word]), 2);
assert!(!is_row_damaged(&g1, 0) && verify_invariants(&g1));
// 2. row_lane_a hashes stale width-0 and width-3 identically to their sanitized words.
let mut gh0: Grid = new_grid(2, 1);
tt_seed_raw(&mut gh0, 0, 0, w2, BLANK_B);
tt_seed_raw(&mut gh0, 1, 0, stale_cont, BLANK_B);
let mut gh0_want: Grid = new_grid(2, 1);
tt_seed_raw(&mut gh0_want, 0, 0, w2, BLANK_B);
tt_seed_raw(&mut gh0_want, 1, 0, cont, BLANK_B);
assert_eq!(row_hash(&gh0, 0), row_hash(&gh0_want, 0));
let mut gh3: Grid = new_grid(2, 1);
tt_seed_raw(&mut gh3, 0, 0, stale_w3, BLANK_B);
tt_seed_raw(&mut gh3, 1, 0, px, BLANK_B);
let mut gh3_want: Grid = new_grid(2, 1);
tt_seed_raw(&mut gh3_want, 0, 0, pack_cell_a(63, ATTR_NONE, 1), BLANK_B);
tt_seed_raw(&mut gh3_want, 1, 0, px, BLANK_B);
assert_eq!(row_hash(&gh3, 0), row_hash(&gh3_want, 0));
// 3. compact_pool (empty pool) downgrades directly-seeded stale width-3 to '?' width 1 and blanks continuations.
let mut g3: Grid = new_grid(5, 1);
tt_seed_raw(&mut g3, 0, 0, stale_w3, b_word);
tt_seed_raw(&mut g3, 1, 0, cont, b_word);
tt_seed_raw(&mut g3, 2, 0, cont, b_word);
tt_seed_raw(&mut g3, 3, 0, px, BLANK_B);
commit(&mut g3);
assert!(is_pooled_glyph(unpack_glyph(front_cell(&g3, 0, 0).a)));
assert_eq!(unpack_width(front_cell(&g3, 0, 0).a), 3);
let h3_before: u64 = g3.front_hashes[0];
compact_pool(&mut g3);
assert!(!is_pooled_glyph(unpack_glyph(cell(&g3, 0, 0).a)));
assert!(unpack_glyph(cell(&g3, 0, 0).a) == 63 && unpack_width(cell(&g3, 0, 0).a) == 1);
assert!(cell(&g3, 1, 0).a == BLANK_A && cell(&g3, 1, 0).b == b_blank);
assert!(cell(&g3, 2, 0).a == BLANK_A && cell(&g3, 2, 0).b == b_blank);
assert_eq!(&*cell_text(&g3, 3, 0), "X");
assert_eq!(front_cell(&g3, 0, 0).a, cell(&g3, 0, 0).a);
assert!(g3.front_hashes[0] != h3_before && g3.front_hashes[0] == row_hash(&g3, 0));
assert!(verify_invariants(&g3));
// 4. Diffing after compacting stale width-3 advances by 1 column ('?'), not 3.
let mut gd: Grid = new_grid(4, 1);
tt_seed_raw(&mut gd, 0, 0, stale_w3, BLANK_B);
tt_seed_raw(&mut gd, 1, 0, cont, BLANK_B);
tt_seed_raw(&mut gd, 2, 0, px, BLANK_B);
compact_pool(&mut gd);
let mut enc: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(64);
let _ = diff(&mut gd, &mut enc, &mut out);
let s: Str = rt::text::from_utf8_lossy(&out);
assert!(s.contains("? X") && !s.contains("?X"));
// 5. compact_pool (non-empty pool) blanks a preceding split width-2 head and trailing continuation.
let mut gn: Grid = new_grid(5, 1);
let live_gl: u32 = pool_intern(&mut gn.pool, "a\u{0301}");
let live_a: u64 = pack_cell_a(live_gl, ATTR_NONE, 1);
let stale_w3_hi: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 2) as u64, 0, 3);
tt_seed_raw(&mut gn, 0, 0, live_a, BLANK_B);
tt_seed_raw(&mut gn, 1, 0, w2, b_word);
tt_seed_raw(&mut gn, 2, 0, stale_w3_hi, b_word);
tt_seed_raw(&mut gn, 3, 0, cont, b_word);
tt_seed_raw(&mut gn, 4, 0, px, BLANK_B);
commit(&mut gn);
assert!(is_pooled_glyph(unpack_glyph(front_cell(&gn, 2, 0).a)));
let hn_before: u64 = gn.front_hashes[0];
compact_pool(&mut gn);
assert_eq!(&*cell_text(&gn, 0, 0), "a\u{0301}");
assert!(cell(&gn, 1, 0).a == BLANK_A && cell(&gn, 1, 0).b == b_blank);
assert!(unpack_glyph(cell(&gn, 2, 0).a) == 63 && unpack_width(cell(&gn, 2, 0).a) == 1);
assert!(cell(&gn, 3, 0).a == BLANK_A && cell(&gn, 3, 0).b == b_blank);
assert_eq!(&*cell_text(&gn, 4, 0), "X");
assert!(gn.front_hashes[0] != hn_before && gn.front_hashes[0] == row_hash(&gn, 0));
assert!(verify_invariants(&gn));
Ok(())
});
}

#[test]
fn put_lanes_clips_stale_wide_heads_before_sanitizing_and_avoids_false_damage_on_repeated_clips() {
rt::testing::check(|| {
let fg: Color = rgb(200, 100, 50);
let bg: Color = rgb(10, 20, 30);
let b_word: u64 = pack_cell_b(fg, bg);
let b_blank: u64 = pack_cell_b(Color::Default, bg);
let b_fg_only: u64 = pack_cell_b(fg, Color::Default);
let stale_w2: u64 = pack_cell_a(GLYPH_POOL_BIT | 0, ATTR_BOLD, 2);
let valid_w2: u64 = pack_cell_a(0x4eac, ATTR_NONE, 2);
let cont: u64 = pack_cell_a(0, ATTR_NONE, 0);
// 1. Stale wide head at the last column becomes a bg-preserving blank, not '?'.
let mut g1: Grid = new_grid(3, 1);
assert_eq!(put_lanes(&mut g1, 0, 2, &[stale_w2, cont], &[b_word, b_word]), 1);
assert!(cell(&g1, 2, 0).a == BLANK_A && cell(&g1, 2, 0).b == b_blank);
assert!(verify_invariants(&g1));
// 2. Stale wide head clipped at a scissor right edge also becomes a bg-preserving blank.
let mut g2: Grid = new_grid(4, 1);
push_clip(&mut g2, rect(0, 0, 2, 1));
assert_eq!(put_lanes(&mut g2, 0, 1, &[stale_w2, cont], &[b_word, b_word]), 1);
pop_clip(&mut g2);
assert!(cell(&g2, 1, 0).a == BLANK_A && cell(&g2, 1, 0).b == b_blank);
assert!(verify_invariants(&g2));
// 3. Repeated clipped valid wide head with BLANK_B on a committed blank 1-col grid stays undamaged.
let mut g3: Grid = new_grid(1, 1);
commit(&mut g3);
assert_eq!(put_lanes(&mut g3, 0, 0, &[valid_w2, cont], &[BLANK_B, BLANK_B]), 1);
assert!(!is_row_damaged(&g3, 0) && cell(&g3, 0, 0).a == BLANK_A && verify_invariants(&g3));
assert_eq!(put_lanes(&mut g3, 0, 0, &[valid_w2, cont], &[b_fg_only, b_fg_only]), 1);
assert!(!is_row_damaged(&g3, 0) && cell(&g3, 0, 0).b == BLANK_B && verify_invariants(&g3));
// 4. Changing bg marks damaged once; replaying the same clipped span stays undamaged.
assert_eq!(put_lanes(&mut g3, 0, 0, &[valid_w2, cont], &[b_word, b_word]), 1);
assert!(is_row_damaged(&g3, 0) && cell(&g3, 0, 0).a == BLANK_A && cell(&g3, 0, 0).b == b_blank);
commit(&mut g3);
assert_eq!(put_lanes(&mut g3, 0, 0, &[valid_w2, cont], &[b_word, b_word]), 1);
assert!(!is_row_damaged(&g3, 0) && verify_invariants(&g3));
// 5. Clipped leading continuation onto a committed blank grid with BLANK_B also stays undamaged.
let mut g4: Grid = new_grid(2, 1);
commit(&mut g4);
push_clip(&mut g4, rect(1, 0, 1, 1));
assert_eq!(put_lanes(&mut g4, 0, 0, &[valid_w2, cont], &[BLANK_B, BLANK_B]), 1);
pop_clip(&mut g4);
assert!(!is_row_damaged(&g4, 0) && cell(&g4, 1, 0).a == BLANK_A && verify_invariants(&g4));
Ok(())
});
}

#[test]
fn tg_plain_w1_bytes_rejects_invalid_utf_8_continuation_bytes_across_all_lead_ranges() {
rt::testing::check(|| {
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xa0], 0), 2);
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xa9], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xad], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xae], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xbf], 0), 2);
assert_eq!(tg_plain_w1_bytes(&[0xc3, 0x80], 0), 2);
assert_eq!(tg_plain_w1_bytes(&[0xcb, 0xbf], 0), 2);
assert_eq!(tg_plain_w1_bytes(&[0xcc, 0x80], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xce, 0x80], 0), 2);
assert_eq!(tg_plain_w1_bytes(&[0xd1, 0xbf], 0), 2);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x94, 0x80], 0), 3);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x95, 0xbf], 0), 3);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x96, 0x80], 0), 3);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x96, 0x9f], 0), 3);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x96, 0xa0], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xc0], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc2, 0xff], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc3, 0x41], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc3, 0x7f], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc3, 0xc0], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc3, 0xff], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xce, 0x00], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xd1, 0xfe], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x94, 0x41], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x94, 0x7f], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x94, 0xc0], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x95, 0x00], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x95, 0xff], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x96, 0x00], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x96, 0x7f], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x96, 0xc0], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc2], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc3], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xe2, 0x94], 0), 0);
assert_eq!(tg_plain_w1_bytes(&[0xc3, 0x80], 2), 0);
Ok(())
});
}
