//! `pkg/terminal/palette_tests.blood`.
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

pub(crate) fn tpt_is(out: &Bytes, want: &str) -> bool {
out.len() == want.len() && 'find_1: { for i in 0..want.len() as u64 {
if out[i as usize] != want.as_bytes()[i as usize] {
break 'find_1 false;
}
}
true
 }
}

pub(crate) fn tpt_event(s: &str) -> Event {
{
let input = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
input[i as usize] = s.as_bytes()[i as usize];
}
let mut d: Decoder = decoder();
next_event(input, &mut d, true)
}
}

pub(crate) fn tpt_define(e: &mut Encoder, colors: &Vec<u32>) -> u64 {
let mut b: Vec<u32> = vec![0; colors.len()];
for i in 0..colors.len() as u64 {
b[i as usize] = colors[i as usize];
}
palette_define(e, &b[..b.len()])
}

/// Distinct colours take slots from 16 in order, a repeat takes none, and no more than 240 fit.
#[test]
fn a_palette_takes_slots_16_and_up_for_its_distinct_colours() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(true);
assert_eq!(tpt_define(&mut e, &vec![0x102030, 0xff8000, 0x102030, 0x000000]), 3);
assert!(palette_slot(&e, 0x102030) == 16 && palette_slot(&e, 0xff8000) == 17 && palette_slot(&e, 0) == 18);
assert!(palette_slot(&e, 0x102031) == 0 && palette_slot(&new_encoder(true), 0x102030) == 0);
let mut many: Vec<u32> = Vec::new();
for i in 0..300u32 {
many.push(i * 0x010203);
}
assert_eq!(tpt_define(&mut e, &many), 240);
assert!(palette_slot(&e, 239 * 0x010203) == 255 && palette_slot(&e, 240 * 0x010203) == 0 && palette_slot(&e, 0xff8000) == 0);
Ok(())
});
}

#[test]
fn the_palette_is_set_with_one_osc_4_asked_back_and_reset_slot_by_slot() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(true);
tpt_define(&mut e, &vec![0x0a0b0c, 0xff8000]);
let mut on: Bytes = Bytes::with_capacity(64);
write_palette(&e, &mut on);
assert!(tpt_is(&on, "\u{1b}]4;16;rgb:0a/0b/0c;17;rgb:ff/80/00\u{1b}\\\u{1b}]4;17;?\u{1b}\\"));
let mut off: Bytes = Bytes::with_capacity(64);
write_palette_reset(&mut off, 16, 18);
assert!(tpt_is(&off, "\u{1b}]104;16;17\u{1b}\\"));
let mut none: Bytes = Bytes::with_capacity(8);
write_palette(&new_encoder(true), &mut none);
write_palette_reset(&mut none, 16, 16);
assert_eq!(none.len() as u64, 0);
Ok(())
});
}

/// Terminals answer in one to four hex digits a channel, ending with ST or BEL.
#[test]
fn the_terminal_s_answer_about_a_palette_slot_decodes() {
rt::testing::check(|| {
assert!(tpt_event("\u{1b}]4;17;rgb:ffff/8080/0000\u{1b}\\") == (Event::Palette { slot: 17, rgb: 0xff8000 }));
assert!(tpt_event("\u{1b}]4;255;rgb:0a/0b/0c\u{7}") == (Event::Palette { slot: 255, rgb: 0x0a0b0c }));
assert!(matches!(tpt_event("\u{1b}]4;300;rgb:0a/0b/0c\u{1b}\\"), Event::Unknown(_)));
assert!(matches!(tpt_event("\u{1b}]4;17;?\u{1b}\\"), Event::Unknown(_)));
Ok(())
});
}

#[test]
fn osc_4_10_and_11_color_replies_decode_x11_hex_forms_and_reject_malformed_ones() {
rt::testing::check(|| {
let cases: [(Str, Str, u32, bool); 8] = [(Str::lit("#000"), Str::lit("rgb:0/0/0"), 0x000000, false), (Str::lit("#f0A"), Str::lit("rgb:f/0/A"), 0xff00aa, false), (Str::lit("#FFF"), Str::lit("rgb:F/F/F"), 0xffffff, true), (Str::lit("#1e1e1e"), Str::lit("rgb:1e/1e/1e"), 0x1e1e1e, false), (Str::lit("#FDF6E3"), Str::lit("rgb:FD/F6/E3"), 0xfdf6e3, true), (Str::lit("#808081"), Str::lit("rgb:80/80/81"), 0x808081, true), (Str::lit("#12f80000a"), Str::lit("rgb:12f/800/00a"), 0x138001, false), (Str::lit("#FfFf80000000"), Str::lit("rgb:FfFf/8000/0000"), 0xff8000, true)];
for row in cases.iter() {
let bg: Event = Event::Background { light: row.3, rgb: Some(row.2) };
for &term in ["\u{7}", "\u{1b}\\"].iter() {
assert!(tit_one(&rt::text(&[&"\u{1b}]11;", &row.0, &term]), bg));
assert!(tit_one(&rt::text(&[&"\u{1b}]11;", &row.1, &term]), bg));
assert!(tit_one(&rt::text(&[&"\u{1b}]10;", &row.0, &term]), Event::Foreground(row.2)));
assert!(tit_one(&rt::text(&[&"\u{1b}]4;17;", &row.0, &term]), Event::Palette { slot: 17, rgb: row.2 }));
}
}
assert!(tit_two("\u{1b}]11;#1e1e1e\u{7}q", Event::Background { light: false, rgb: Some(0x1e1e1e) }, tit_k(b'q' as u32, 0)));
let bad = ["", "1e1e1e", "#", "#1", "#12", "#1234", "#12345", "#1234567", "#12345678", "#1234567890", "#1234567890123", "#123456789012345", "#zzzzzz", "#1g2233", "#12g456", "#12345g", "#12/34/", "##12345", "#1234\u{e9}", "#1e1e1e ", "#123456x", "#123   ", "#1e1e1e;0", "#123;ab", " #1e1e1e", "#12\u{1b}"];
for &spec in bad.iter() {
for &prefix in ["\u{1b}]11;", "\u{1b}]10;", "\u{1b}]4;17;"].iter() {
for &term in ["\u{7}", "\u{1b}\\"].iter() {
let raw = rt::text(&[&prefix, &spec, &term]);
assert!(tit_one(&raw, Event::Unknown(tit_span(0, raw.len() as u64))));
}
}
}
Ok(())
});
}

/// Two cells in the palette's colours, then one in a colour outside it, and one bold.
pub(crate) fn tpt_frame(g: &mut Grid, e: &mut Encoder, shift: u8) -> Bytes {
put_char(g, 0, 0, rt::text::Char(0x2588), style_fg_bg(hex_color(0x0a0b0c), hex_color(0xff8000)));
put_char(g, 1, 0, rt::text::Char(0x2580), style_fg_bg(hex_color(0xff8000), hex_color(0x0a0b0c)));
put_char(g, 2, 0, rt::text::Char(65 + shift as u32), style_fg_bg(hex_color(0x123456), hex_color(0x0a0b0c)));
put_char(g, 3, 0, rt::text::Char(66 + shift as u32), style_full(hex_color(0xff8000), hex_color(0x0a0b0c), ATTR_BOLD));
let mut out: Bytes = Bytes::with_capacity(256);
diff(g, e, &mut out);
out
}

/// Before the terminal confirms the last slot, colours go out as truecolour; a wrong answer (the
/// slot holds something else, or another slot) changes nothing; after the right one, the palette's
/// colours go out as slots, through both SGR paths, and others stay truecolour.
#[test]
fn the_encoder_writes_palette_slots_only_once_the_terminal_says_it_holds_them() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
tpt_define(&mut e, &vec![0x0a0b0c, 0xff8000]);
let mut g: Grid = new_grid(4, 1);
assert!(tpt_is(&tpt_frame(&mut g, &mut e, 0), "\u{1b}[H\u{1b}[0;38;2;10;11;12;48;2;255;128;0m█\u{1b}[38;2;255;128;0;48;2;10;11;12m▀\u{1b}[38;2;18;52;86mA\u{1b}[1;38;2;255;128;0mB\u{1b}[?25l"));
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0xff8001 });
palette_heard(&mut e, Event::Palette { slot: 16, rgb: 0x0a0b0c });
assert!(!e.pal_on);
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0xff8000 });
assert!(e.pal_on);
redraw(&mut g, &mut e);
assert!(tpt_is(&tpt_frame(&mut g, &mut e, 1), "\u{1b}[H\u{1b}[0;38;5;16;48;5;17m█\u{1b}[38;5;17;48;5;16m▀\u{1b}[38;2;18;52;86mB\u{1b}[1;38;5;17mC\u{1b}[?25l"));
tpt_define(&mut e, &vec![0x0a0b0c]);
assert!(!e.pal_on && !e.pal_sent);
Ok(())
});
}

#[test]
fn p0_term_4_palette_redefinition_invalidates_front_rejects_stale_replies_and_failed_set_palette_does_not_latch() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
tpt_define(&mut e, &vec![0x0a0b0c, 0xff8000]);
let mut g: Grid = new_grid(4, 1);
let _ = tpt_frame(&mut g, &mut e, 0);
// 16-bit shifted reply (0x8000 -> 0x80) confirms palette.
palette_heard(&mut e, tpt_event("\u{1b}]4;17;rgb:ffff/8000/0000\u{1b}\\"));
assert!(e.pal_on);
redraw(&mut g, &mut e);
let _ = tpt_frame(&mut g, &mut e, 0);
// Redefining palette marks pal_dirty so diff repaints unchanged on-screen cells without manual redraw.
tpt_define(&mut e, &vec![0x112233, 0xff8000]);
assert!(e.pal_dirty && !e.pen_known);
let mut out: Bytes = Bytes::with_capacity(256);
let n: u64 = diff(&mut g, &mut e, &mut out);
assert!(n > 0 && !e.pal_dirty);
// Stale in-flight OSC 4 reply from an earlier send must not confirm a newer palette with the same last color.
e.pal_wait.clear();
palette_note_sent(&mut e);
palette_note_sent(&mut e);
e.pal_sent = true;
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0xff8000 });
assert!(!e.pal_on && e.pal_wait.len() == 1);
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0xff8000 });
assert!(e.pal_on && e.pal_wait.is_empty());
// Failed Host.set_palette (no ExitCleanup slot -> EINVAL) must not latch pal_reset_to or pal_sent.
{
let mut e2: Encoder = new_encoder(false);
tpt_define(&mut e2, &vec![0x010203, 0x040506]);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
assert!(!h.set_palette(&mut e2));
assert!(!e2.pal_sent && e2.pal_reset_to == 0 && e2.pal_wait.is_empty());
let _ = Host::close(h);
Ok(())
}
});
}

#[test]
fn r3_palette_heard_handles_lost_old_reply_unrelated_slot_identical_tail_generations_queue_cap_and_c256_remapped_slot_16() {
rt::testing::check(|| {
// 1. Lost old reply: A=(16, red) lost, B=(17, blue) arrives -> confirms B.
let mut e: Encoder = new_encoder(false);
tpt_define(&mut e, &vec![0xff0000]);
e.pal_sent = true;
palette_note_sent(&mut e);
tpt_define(&mut e, &vec![0xff0000, 0x0000ff]);
e.pal_sent = true;
palette_note_sent(&mut e);
// Unrelated slot is ignored and keeps queue intact.
palette_heard(&mut e, Event::Palette { slot: 42, rgb: 0x00ff00 });
assert!(!e.pal_on && e.pal_wait.len() == 2);
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0x0000ff });
assert!(e.pal_on && e.pal_wait.is_empty());
// 2. Stale A arrives before B -> drops A, does not confirm until B arrives.
tpt_define(&mut e, &vec![0xaa0000]);
e.pal_sent = true;
palette_note_sent(&mut e);
tpt_define(&mut e, &vec![0xaa0000, 0x00aa00]);
e.pal_sent = true;
palette_note_sent(&mut e);
palette_heard(&mut e, Event::Palette { slot: 16, rgb: 0xaa0000 });
assert!(!e.pal_on && e.pal_wait.len() == 1);
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0x00aa00 });
assert!(e.pal_on && e.pal_wait.is_empty());
// 3. Queue is bounded when many queries are lost, and the latest reply still confirms.
for k in 0u32..40 {
tpt_define(&mut e, &vec![0x010101 + k]);
e.pal_sent = true;
palette_note_sent(&mut e);
}
assert_eq!(e.pal_wait.len() as u64, PAL_WAIT_CAP);
palette_heard(&mut e, Event::Palette { slot: 16, rgb: 0x010101 + 39 });
assert!(e.pal_on && e.pal_wait.is_empty());
// 4. On C256, remapping slot 16 to red invalidates color_cache and avoids mapping RGB black to slot 16.
let mut ec: Encoder = new_encoder(false);
ec.depth = ColorDepth::C256;
assert_eq!(td_color_nearest(&mut ec, 0x000000, false), 16);
tpt_define(&mut ec, &vec![0xff0000]);
palette_heard(&mut ec, Event::Palette { slot: 16, rgb: 0xff0000 });
assert!(ec.pal_on);
let blk: u8 = td_color_nearest(&mut ec, 0x000000, false);
assert!(blk != 16 && blk == 232);
Ok(())
});
}

#[test]
fn r3_grapheme_pool_compacts_amortized_during_diff_on_fixed_1_cell_grid() {
rt::testing::check(|| {
let mut g: Grid = new_grid(1, 1);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(256);
for i in 0u64..1000 {
let mut s: Bytes = Bytes::with_capacity(16);
rt::push_byte(&mut s, (65 + (i % 26)) as u8);
// Append distinct combining mark combinations so every cluster is unique.
rt::bytes::bytes_::push_scalar(&mut s, (0x0300 + (i % 32)) as u32);
rt::bytes::bytes_::push_scalar(&mut s, (0x0320 + ((i / 32) % 32)) as u32);
let cs: Str = rt::text::from_utf8_lossy(&s);
let _ = put_str(&mut g, 0, 0, &cs, default_style());
out.clear();
let _ = diff(&mut g, &mut e, &mut out);
}
assert!(pool_len(&g.pool) <= 257 && g.pool.bytes.len() <= 4096);
Ok(())
});
}

#[test]
fn r3_host_set_palette_stores_replaceable_replay_buffer_in_term_exit_and_keeps_cumulative_teardown() {
rt::testing::check(|| {
let ok = if target_os() == Os::Windows {
true
} else {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_13: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !pipe_ok {
false
} else {
let reg_ok: bool = match 'try_14: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !reg_ok {
let _ = match 'try_15: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let _ = match 'try_16: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let mut e: Encoder = new_encoder(false);
let mut all_ok: bool = true;
for i in 0u32..40 {
let _ = tpt_define(&mut e, &vec![0x010000 + i, 0x020000 + i]);
if !h.set_palette(&mut e) {
all_ok = false;
break;
}
let _ = ot_read_avail(fds.read);
}
let _ = tpt_define(&mut e, &vec![0x112233, 0x445566, 0x778899]);
if !h.set_palette(&mut e) {
all_ok = false;
}
let _ = ot_read_avail(fds.read);
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let replayed: Str = ot_read_avail(fds.read);
let _ = Host::close(h);
let teardown: Str = ot_read_avail(fds.read);
let _ = match 'try_18: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let _ = match 'try_19: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
all_ok && rep_rc == 0 && replayed == "\u{1b}]4;16;rgb:11/22/33;17;rgb:44/55/66;18;rgb:77/88/99\u{1b}\\\u{1b}]4;18;?\u{1b}\\" && teardown.contains("104;18") && teardown.contains("104;16;17")
}
}
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r4_c256_defers_quantizer_update_until_osc_4_confirmation_and_resets_retired_slots_on_shrink_replay() {
rt::testing::check(|| {
let ok = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_20: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !pipe_ok {
false
} else {
let reg_ok: bool = match 'try_21: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let res: bool = if !reg_ok {
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
// 1. Unconfirmed set_palette([red]) avoids undecided slot 16 (red -> 196, black -> 232).
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::C256;
let _ = tpt_define(&mut e, &vec![0xff0000]);
let sent1: bool = h.set_palette(&mut e);
let _ = ot_read_avail(fds.read);
let mut sgr_out: Bytes = Bytes::with_capacity(64);
write_sgr(&mut e, pack_cell_a(b'a' as u32, ATTR_NONE, 1), pack_cell_b(hex_color(0xff0000), Color::Default), &mut sgr_out);
let sgr_str: Str = ot_bytes_str(&sgr_out);
let pre_ok: bool = sent1 && !e.pal_on && td_color_nearest(&mut e, 0xff0000, false) == 196 && td_color_nearest(&mut e, 0x000000, false) == 232 && sgr_str.contains("38;5;196") && !sgr_str.contains("38;5;16");
e.pal_dirty = false;
e.pen_known = true;
palette_heard(&mut e, Event::Palette { slot: 16, rgb: 0xff0000 });
let post1_ok: bool = e.pal_on && e.pal_dirty && !e.pen_known && td_color_nearest(&mut e, 0x000000, false) == 232;
// 2. Grow to [red, green] and confirm, then shrink to [red]: slot 17 resets on wire/replay and green -> 46.
let _ = tpt_define(&mut e, &vec![0xff0000, 0x00ff00]);
let sent2: bool = h.set_palette(&mut e);
let _ = ot_read_avail(fds.read);
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0x00ff00 });
let two_ok: bool = sent2 && e.pal_on && td_color_nearest(&mut e, 0x00ff00, false) == 17;
let _ = tpt_define(&mut e, &vec![0xff0000]);
let sent3: bool = h.set_palette(&mut e);
let wire3: Str = ot_read_avail(fds.read);
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let replayed: Str = ot_read_avail(fds.read);
let want_shrink: Str = Str::lit("\u{1b}]4;16;rgb:ff/00/00\u{1b}\\\u{1b}]104;17\u{1b}\\\u{1b}]4;16;?\u{1b}\\");
palette_heard(&mut e, Event::Palette { slot: 16, rgb: 0xff0000 });
let shrink_ok: bool = sent3 && wire3 == want_shrink && rep_rc == 0 && replayed == want_shrink && e.pal_on && td_color_nearest(&mut e, 0x00ff00, false) == b'.';
let _ = Host::close(h);
let teardown: Str = ot_read_avail(fds.read);
pre_ok && post1_ok && two_ok && shrink_ok && teardown.contains("104;16") && teardown.contains("104;17")
};
let _ = match 'try_22: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let _ = match 'try_23: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
res
}
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r5_c256_avoids_undecided_osc_4_palette_slots_including_pre_encoded_host_show_frames() {
rt::testing::check(|| {
let mut ef: Encoder = new_encoder(false);
ef.depth = ColorDepth::C256;
assert_eq!(td_color_nearest(&mut ef, 0x000000, false), 16);
let _ = tpt_define(&mut ef, &vec![0xff0000]);
assert_eq!(ef.pal_pending_to, 17);
assert_eq!(td_color_nearest(&mut ef, 0x000000, false), 232);
assert_eq!(td_color_nearest(&mut ef, 0xff0000, false), 196);
let mut full: Vec<u32> = Vec::new();
for i in 0u32..240 {
full.push(0x010101 + i);
}
assert_eq!(tpt_define(&mut ef, &full), 240);
assert_eq!(ef.pal_pending_to, 256);
assert!(td_color_nearest(&mut ef, 0x000000, false) < 16);
assert!(td_color_nearest(&mut ef, 0xff0000, false) < 16);
{
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_25: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = pipe_ok && (match 'try_26: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
// Case A: define -> present -> show with no OSC 4 reply.
let mut u1 = Screen::new(look, 4, 1);
let _ = tpt_define(&mut u1.enc, &vec![0xff0000]);
put_char(&mut u1.grid, 0, 0, rt::text::Char(b'A' as u32), style_fg(rgb(0, 0, 0)));
let n1: u64 = u1.present(1);
// Case B: present (encodes 38;5;16) -> define -> show must re-encode without 38;5;16.
let mut u2 = Screen::new(look, 4, 1);
put_char(&mut u2.grid, 0, 0, rt::text::Char(b'B' as u32), style_fg(rgb(0, 0, 0)));
let n2: u64 = u2.present(1);
let pre2_had_16: bool = ot_bytes_str(&u2.out).contains("38;5;16");
let _ = tpt_define(&mut u2.enc, &vec![0xff0000]);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let s1: bool = h.show(&mut u1, n1);
let w1: Str = ot_read_avail(fds.read);
let s2: bool = h.show(&mut u2, n2);
let w2: Str = ot_read_avail(fds.read);
let _ = Host::close(h);
let a_ok: bool = n1 > 0 && s1 && w1.contains("\u{1b}]4;16;rgb:ff/00/00") && w1.contains("38;5;232") && !w1.contains("38;5;16");
let b_ok: bool = n2 > 0 && pre2_had_16 && s2 && w2.contains("\u{1b}]4;16;rgb:ff/00/00") && w2.contains("38;5;232") && !w2.contains("38;5;16");
// Confirming OSC 4 clears pal_pending_to and unlocks slot 16 for red.
palette_heard(&mut u1.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let c_ok: bool = u1.enc.pal_on && u1.enc.pal_pending_to == 0 && td_color_nearest(&mut u1.enc, 0xff0000, false) == 16 && td_color_nearest(&mut u1.enc, 0x000000, false) == 232;
a_ok && b_ok && c_ok
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.write);
ht_close_fd(fds.read);
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn preserves_cursor_and_inline_state_across_c256_palette_host_show() {
rt::testing::check(|| {
let ok = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_27: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_27 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = pipe_ok && (match 'try_28: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
// 1. define -> present -> show skips redundant re-diff and sends the frame verbatim.
let mut u1 = Screen::new(look, 8, 2);
let _ = tpt_define(&mut u1.enc, &vec![0xff0000]);
put_char(&mut u1.grid, 0, 0, rt::text::Char(b'A' as u32), style_fg(rgb(0, 0, 0)));
set_cursor(&mut u1.grid, 2, 1, true);
let n1: u64 = u1.present(1);
let pre1: Str = ot_bytes_str(&u1.out);
// 2. present -> define -> show restores alt-screen CUP and cursor-hide toggle.
let mut u2 = Screen::new(look, 8, 1);
put_char(&mut u2.grid, 0, 0, rt::text::Char(b'B' as u32), style_fg(rgb(0, 0, 0)));
let n2: u64 = u2.present(1);
let _ = tpt_define(&mut u2.enc, &vec![0xff0000]);
// 3. Inline present -> define -> show keeps pre-present row and cursor-show toggle.
let mut u3 = Screen::new(look, 6, 3);
u3.inline = 3;
encoder_inline(&mut u3.enc);
put_char(&mut u3.grid, 0, 0, rt::text::Char(b'C' as u32), style_fg(rgb(0, 0, 0)));
set_cursor(&mut u3.grid, 2, 2, true);
let n3: u64 = u3.present(1);
let _ = tpt_define(&mut u3.enc, &vec![0xff0000]);
// 4. Inline present with pending inline_area -> define -> show replays erase/reserve/DECSC.
let mut u4 = Screen::new(look, 6, 3);
u4.inline = 3;
u4.trows = 10;
encoder_inline(&mut u4.enc);
set_cursor(&mut u4.grid, 3, 1, true);
let n4a: u64 = u4.present(1);
let mut h0 = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: false, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let s4a: bool = h0.show(&mut u4, n4a);
let _ = Host::close(h0);
let drain4a: Str = ot_read_avail(fds.read);
u4.fit(6, 12);
hide_cursor(&mut u4.grid);
put_char(&mut u4.grid, 0, 0, rt::text::Char(b'D' as u32), style_fg(rgb(0, 0, 0)));
let n4b: u64 = u4.present(2);
let _ = tpt_define(&mut u4.enc, &vec![0xff0000]);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let s1: bool = h.show(&mut u1, n1);
let w1: Str = ot_read_avail(fds.read);
let s2: bool = h.show(&mut u2, n2);
let w2: Str = ot_read_avail(fds.read);
let s3: bool = h.show(&mut u3, n3);
let w3: Str = ot_read_avail(fds.read);
let s4b: bool = h.show(&mut u4, n4b);
let w4b: Str = ot_read_avail(fds.read);
let _ = Host::close(h);
let c1_ok: bool = n1 > 0 && s1 && u1.enc.stats.frames == 1 && u1.enc.pal_dirty && pre1.starts_with("\u{1b}[H") && pre1.ends_with("\u{1b}[?25h") && pre1.contains("38;5;232") && !pre1.contains("38;5;16") && w1.contains("\u{1b}]4;16;rgb:ff/00/00") && w1.ends_with(&*pre1);
let f2: Str = ot_bytes_str(&u2.out);
let c2_ok: bool = n2 > 0 && s2 && u2.enc.stats.frames == 2 && f2.starts_with("\u{1b}[H") && f2.ends_with("\u{1b}[?25l") && f2.contains("38;5;232") && !f2.contains("38;5;16") && w2.ends_with(&*f2);
let f3: Str = ot_bytes_str(&u3.out);
let c3_ok: bool = n3 > 0 && s3 && u3.enc.stats.frames == 2 && f3.starts_with("\u{1b}[0;38;5;232mC") && !f3.contains("\u{1b}[2A") && !f3.contains("\u{1b}[A") && !f3.contains("\u{1b}[H") && f3.ends_with("\u{1b}[?25h") && !f3.contains("38;5;16") && w3.ends_with(&*f3);
let f4: Str = ot_bytes_str(&u4.out);
let c4_ok: bool = n4a > 0 && s4a && !drain4a.is_empty() && n4b > 0 && s4b && u4.enc.stats.frames == 3 && f4.starts_with("\r\u{1b}[A\u{1b}[0m\u{1b}[J\n\n\u{1b}[2A\u{1b}7") && f4.ends_with("\u{1b}[?25l") && f4.contains("38;5;232") && !f4.contains("38;5;16") && w4b.ends_with(&*f4);
c1_ok && c2_ok && c3_ok && c4_ok
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.write);
ht_close_fd(fds.read);
res
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r5_c256_includes_ansi_16_once_pending_osc_4_slots_exhaust_cube_contrast_including_239_colors() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::C256;
let mut pal: Vec<u32> = Vec::new();
for i in 0u32..215 {
pal.push(0x010101 + i);
}
// 215 pending slots still leave slot 231 (white) and the full 24-step grayscale ramp intact.
assert_eq!(tpt_define(&mut e, &pal), 215);
assert_eq!(e.pal_pending_to, 231);
assert_eq!(td_color_nearest(&mut e, 0x000000, false), 232);
assert_eq!(td_color_nearest(&mut e, 0xffffff, false), 231);
// 216 pending slots exhaust the 6x6x6 cube: ANSI-16 joins, while exact ties keep fixed xterm gray.
pal.push(0x010101 + 215);
assert_eq!(tpt_define(&mut e, &pal), 216);
assert_eq!(e.pal_pending_to, 232);
assert_eq!(td_color_nearest(&mut e, 0x000000, false), 0);
assert_eq!(td_color_nearest(&mut e, 0xff0000, false), 9);
assert_eq!(td_color_nearest(&mut e, 0x808080, false), 244);
// 238 pending slots leave only two nearly identical light grays (254, 255): keep contrast.
for i in 216u32..238 {
pal.push(0x010101 + i);
}
assert_eq!(tpt_define(&mut e, &pal), 238);
assert_eq!(e.pal_pending_to, 254);
let blk238: u8 = td_color_nearest(&mut e, 0x000000, false);
let wht238: u8 = td_color_nearest(&mut e, 0xffffff, false);
assert!(blk238 < 16 && wht238 < 16 && blk238 != wht238);
// 239 pending slots leave only slot 255 (0xeeeeee): must not collapse all RGB onto 255.
pal.push(0x010101 + 238);
assert_eq!(tpt_define(&mut e, &pal), 239);
assert_eq!(e.pal_pending_to, 255);
let blk: u8 = td_color_nearest(&mut e, 0x000000, false);
let wht: u8 = td_color_nearest(&mut e, 0xffffff, false);
let red: u8 = td_color_nearest(&mut e, 0xff0000, false);
let grn: u8 = td_color_nearest(&mut e, 0x00ff00, false);
let blu: u8 = td_color_nearest(&mut e, 0x0000ff, false);
assert!(blk == 0 && wht == 15 && red == 9 && grn == 10 && blu == 12);
assert!(blk != wht && blk != red && wht != red);
assert_eq!(td_color_nearest(&mut e, 0xeeeeee, false), 255);
// No sampled color may land in the undecided [16, 255) range while unconfirmed.
for s in 0u32..64 {
let r: u32 = ((s & 3) * 85) << 16;
let g: u32 = (((s >> 2) & 3) * 85) << 8;
let b: u32 = ((s >> 4) & 3) * 85;
let idx: u8 = td_color_nearest(&mut e, r | g | b, false);
assert!((idx < 16 || idx == 255));
}
// Wire SGR for white-on-black stays distinct and avoids index 255 and pending slots.
let mut sgr: Bytes = Bytes::with_capacity(64);
write_sgr(&mut e, pack_cell_a(b'A' as u32, ATTR_NONE, 1), pack_cell_b(hex_color(0xffffff), hex_color(0x000000)), &mut sgr);
let wire: Str = ot_bytes_str(&sgr);
assert!(wire.contains("38;5;15") && wire.contains("48;5;0") && !wire.contains("38;5;255") && !wire.contains("48;5;255"));
// Confirming OSC 4 clears pal_pending_to and cache, returning to confirmed [16, 256) slots.
palette_heard(&mut e, Event::Palette { slot: 254, rgb: 0x010101 + 238 });
assert!(e.pal_on && e.pal_pending_to == 0);
assert_eq!(td_color_nearest(&mut e, 0x000000, false), 16);
Ok(())
});
}

pub(crate) fn tpt_clear(e: &mut Encoder) -> u64 {
let b: Vec<u32> = Vec::new();
palette_define(e, &b[..0])
}

#[test]
fn r6_empty_palette_define_retires_live_slots_replaces_replay_clears_pending_state_and_updates_host_show() {
rt::testing::check(|| {
// Clearing an unsent C256 palette resets pal_pending_to, cache, and marks pal_dirty.
let mut eu: Encoder = new_encoder(false);
eu.depth = ColorDepth::C256;
assert_eq!(tpt_define(&mut eu, &vec![0xff0000]), 1);
assert!(eu.pal_pending_to == 17 && td_color_nearest(&mut eu, 0x000000, false) == 232);
eu.pal_dirty = false;
assert!(tpt_clear(&mut eu) == 0 && eu.pal_pending_to == 0 && eu.pal_dirty);
assert_eq!(td_color_nearest(&mut eu, 0x000000, false), 16);
let posix_ok = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_32: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = pipe_ok && (match 'try_33: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
// Build and pre-present section 3 screens before creating linear `h`: `std.text.Char`
// is a refined type whose `Term.Unreachable` rejection branch ends liveness for `h`.
let look: Look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let mut u: Screen = Screen::new(look, 4, 1);
let _ = tpt_define(&mut u.enc, &vec![0xff0000]);
put_char(&mut u.grid, 0, 0, rt::text::Char(b'A' as u32), style_fg(rgb(255, 0, 0)));
put_char(&mut u.grid, 1, 0, rt::text::Char(b'B' as u32), style_fg(rgb(0, 0, 0)));
let nu1: u64 = u.present(1);
let mut u_pre: Screen = Screen::new(look, 4, 1);
let _ = tpt_define(&mut u_pre.enc, &vec![0xff0000]);
put_char(&mut u_pre.grid, 0, 0, rt::text::Char(b'A' as u32), style_fg(rgb(255, 0, 0)));
put_char(&mut u_pre.grid, 1, 0, rt::text::Char(b'B' as u32), style_fg(rgb(0, 0, 0)));
let np1: u64 = u_pre.present(1);
let mut u0: Screen = Screen::new(look, 2, 1);
let _ = tpt_define(&mut u0.enc, &vec![0xff0000]);
let nu0: u64 = u0.present(1);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
// 1. Confirmed [red] -> [] retires slot 16, resets quantizer/cache, replaces replay, and keeps teardown.
let mut e1: Encoder = new_encoder(false);
e1.depth = ColorDepth::C256;
let _ = tpt_define(&mut e1, &vec![0xff0000]);
let s1: bool = h.set_palette(&mut e1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut e1, Event::Palette { slot: 16, rgb: 0xff0000 });
let blk_before: u8 = td_color_nearest(&mut e1, 0x000000, false);
let _ = tpt_clear(&mut e1);
let pre_retire_ok: bool = s1 && blk_before == 232 && !e1.pal_on && !e1.pal_sent && e1.pal_dirty && e1.pal_set_to == 17 && e1.pal_pending_to == 17 && palette_needs_sync(&e1);
// Failed retire (inactive host or no cleanup slot) must return false and preserve pending/set tracking.
let mut h_dead = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: false, status: ENOTTY, owns_cleanup: false, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let dead_ok: bool = !h_dead.set_palette(&mut e1) && e1.pal_set_to == 17 && e1.pal_pending_to == 17;
let _ = Host::close(h_dead);
let mut h_bad = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, owns_cleanup: false, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let bad_ok: bool = !h_bad.set_palette(&mut e1) && e1.pal_set_to == 17 && e1.pal_pending_to == 17;
let _ = Host::close(h_bad);
let r1: bool = h.set_palette(&mut e1);
let wire1: Str = ot_read_avail(fds.read);
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let replayed1: Str = ot_read_avail(fds.read);
let retire1_ok: bool = r1 && wire1 == "\u{1b}]104;16\u{1b}\\" && rep_rc == 0 && replayed1 == "\u{1b}]104;16\u{1b}\\" && !replayed1.contains("]4;") && e1.pal_set_to == 0 && e1.pal_reset_to == 17 && e1.pal_pending_to == 0 && !e1.pal_on && !e1.pal_sent && e1.pal_dirty && !e1.pen_known && !palette_needs_sync(&e1) && td_color_nearest(&mut e1, 0x000000, false) == 16 && td_color_nearest(&mut e1, 0xff0000, false) == 196;
// Repeated empty define/set after retirement is a clean no-op.
e1.pal_dirty = false;
let _ = tpt_clear(&mut e1);
let r1_again: bool = h.set_palette(&mut e1);
let noop_ok: bool = r1_again && !e1.pal_dirty && ot_read_avail(fds.read) == "";
// 2. Full unconfirmed 240-slot palette -> [] clears pal_pending_to from 256 back to 0.
let mut full: Vec<u32> = Vec::new();
for i in 0u32..240 {
full.push(0x010101 + i);
}
let mut e2: Encoder = new_encoder(false);
e2.depth = ColorDepth::C256;
let _ = tpt_define(&mut e2, &full);
let s2: bool = h.set_palette(&mut e2);
let _ = ot_read_avail(fds.read);
let restricted_ok: bool = s2 && e2.pal_pending_to == 256 && td_color_nearest(&mut e2, 0xff0000, false) < 16;
let _ = tpt_clear(&mut e2);
let r2: bool = h.set_palette(&mut e2);
let wire2: Str = ot_read_avail(fds.read);
let full_ok: bool = restricted_ok && r2 && wire2.starts_with("\u{1b}]104;16;") && wire2.ends_with(";255\u{1b}\\") && e2.pal_set_to == 0 && e2.pal_reset_to == 256 && e2.pal_pending_to == 0 && td_color_nearest(&mut e2, 0xff0000, false) == 196 && td_color_nearest(&mut e2, 0x000000, false) == 16;
// Defining and clearing an unsent palette after retirement (even with stale pal_wait) clears pending.
let _ = tpt_define(&mut e2, &vec![0x0000ff]);
let pend_small: bool = e2.pal_pending_to == 17;
let _ = tpt_clear(&mut e2);
let unsent_after_ok: bool = pend_small && e2.pal_pending_to == 0 && e2.pal_set_to == 0;
// 3. Host.show retires empty palette and re-encodes C256 frames (both clear->present->show and bytes==0).
let _ = h.show(&mut u, nu1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut u.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let nu2: u64 = u.present(2);
let _ = h.show(&mut u, nu2);
let _ = ot_read_avail(fds.read);
let _ = tpt_clear(&mut u.enc);
let nu3: u64 = u.present(3);
let su3: bool = h.show(&mut u, nu3);
let wu3: Str = ot_read_avail(fds.read);
let _ = h.show(&mut u_pre, np1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut u_pre.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let np2: u64 = u_pre.present(2);
let _ = tpt_clear(&mut u_pre.enc);
let sp2: bool = h.show(&mut u_pre, np2);
let wp2: Str = ot_read_avail(fds.read);
let _ = h.show(&mut u0, nu0);
let _ = ot_read_avail(fds.read);
palette_heard(&mut u0.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let _ = tpt_clear(&mut u0.enc);
let su0: bool = h.show(&mut u0, 0);
let wu0: Str = ot_read_avail(fds.read);
let _ = Host::close(h);
let show_ok: bool = nu3 > 0 && su3 && wu3.contains("\u{1b}]104;16\u{1b}\\") && wu3.contains("38;5;196") && wu3.contains("38;5;16") && !wu3.contains("38;5;232") && u.enc.pal_set_to == 0 && u.enc.pal_pending_to == 0;
let show_pre_ok: bool = np2 > 0 && sp2 && wp2.contains("\u{1b}]104;16\u{1b}\\") && wp2.contains("38;5;196") && wp2.contains("38;5;16") && !wp2.contains("38;5;232") && u_pre.enc.pal_set_to == 0 && u_pre.enc.pal_pending_to == 0;
let show0_ok: bool = su0 && wu0 == "\u{1b}]104;16\u{1b}\\" && u0.grid.front_a[0] == INVALID_CELL_A && matches!(u0.drawn, None) && u0.enc.pal_set_to == 0 && u0.enc.pal_pending_to == 0;
let teardown: Str = ot_read_avail(fds.read);
pre_retire_ok && dead_ok && bad_ok && retire1_ok && noop_ok && full_ok && unsent_after_ok && show_ok && show_pre_ok && show0_ok && teardown.contains("104;16")
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.write);
ht_close_fd(fds.read);
res
}
};
assert!(posix_ok);
Ok(())
});
}

#[test]
fn r6_host_show_re_encodes_truecolor_snapshot_when_clearing_or_redefining_a_confirmed_palette() {
rt::testing::check(|| {
let posix_ok = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_35: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_35 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = pipe_ok && (match 'try_36: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let look: Look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let mut uc: Screen = Screen::new(look, 2, 1);
let _ = tpt_define(&mut uc.enc, &vec![0xff0000]);
put_char(&mut uc.grid, 0, 0, rt::text::Char(b'R' as u32), style_fg(rgb(255, 0, 0)));
let nc1: u64 = uc.present(1);
let mut ur: Screen = Screen::new(look, 2, 1);
let _ = tpt_define(&mut ur.enc, &vec![0xff0000]);
put_char(&mut ur.grid, 0, 0, rt::text::Char(b'R' as u32), style_fg(rgb(255, 0, 0)));
let nr1: u64 = ur.present(1);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
// 1. Confirm red at slot 16, present a red cell (uses 38;5;16), clear palette, then show.
let _ = h.show(&mut uc, nc1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut uc.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let nc2: u64 = uc.present(2);
let had_slot_c: bool = rt::text::from_utf8_lossy(&uc.out).contains("38;5;16");
let _ = tpt_clear(&mut uc.enc);
let sc2: bool = h.show(&mut uc, nc2);
let wc2: Str = ot_read_avail(fds.read);
let clear_ok: bool = nc2 > 0 && had_slot_c && sc2 && wc2.contains("\u{1b}]104;16\u{1b}\\") && wc2.contains("38;2;255;0;0") && !wc2.contains("38;5;16");
// 2. Confirm red at slot 16, present a red cell, redefine slot 16 to green, then show.
let _ = h.show(&mut ur, nr1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut ur.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let nr2: u64 = ur.present(2);
let had_slot_r: bool = rt::text::from_utf8_lossy(&ur.out).contains("38;5;16");
let _ = tpt_define(&mut ur.enc, &vec![0x00ff00]);
let sr2: bool = h.show(&mut ur, nr2);
let wr2: Str = ot_read_avail(fds.read);
let redef_ok: bool = nr2 > 0 && had_slot_r && sr2 && wr2.contains("rgb:00/ff/00") && wr2.contains("38;2;255;0;0") && !wr2.contains("38;5;16");
let _ = Host::close(h);
let _ = ot_read_avail(fds.read);
clear_ok && redef_ok
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.write);
ht_close_fd(fds.read);
res
}
};
assert!(posix_ok);
Ok(())
});
}

#[test]
fn r6_host_show_handles_explicit_set_palette_before_show_and_restores_snapshot_on_show_zero() {
rt::testing::check(|| {
let posix_ok = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let pipe_ok: bool = match 'try_37: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_37 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = pipe_ok && (match 'try_38: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let look: Look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let mut ue: Screen = Screen::new(look, 2, 1);
let _ = tpt_define(&mut ue.enc, &vec![0xff0000]);
put_char(&mut ue.grid, 0, 0, rt::text::Char(b'R' as u32), style_fg(rgb(255, 0, 0)));
let ne1: u64 = ue.present(1);
let mut uz: Screen = Screen::new(look, 4, 1);
let _ = tpt_define(&mut uz.enc, &vec![0xff0000]);
put_char(&mut uz.grid, 0, 0, rt::text::Char(b'R' as u32), style_fg(rgb(255, 0, 0)));
uz.grid.cursor_col = 0;
uz.grid.cursor_row = 0;
let nz1: u64 = uz.present(1);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
// 1. Explicit Host.set_palette between present and show on Truecolor (clear after confirm).
let _ = h.show(&mut ue, ne1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut ue.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let ne2: u64 = ue.present(2);
let had_slot: bool = rt::text::from_utf8_lossy(&ue.out).contains("38;5;16");
let _ = tpt_clear(&mut ue.enc);
let _ = h.set_palette(&mut ue.enc);
let _ = ot_read_avail(fds.read);
let se2: bool = h.show(&mut ue, ne2);
let we2: Str = ot_read_avail(fds.read);
let explicit_ok: bool = ne2 > 0 && had_slot && se2 && we2.contains("38;2;255;0;0") && !we2.contains("38;5;16");
// 2. show(0) discarding a mismatched unsent frame restores cursor/encoder snapshot.
let _ = h.show(&mut uz, nz1);
let _ = ot_read_avail(fds.read);
palette_heard(&mut uz.enc, Event::Palette { slot: 16, rgb: 0xff0000 });
let col_before: u64 = uz.enc.col;
let shown_before: bool = uz.enc.cursor_shown;
uz.grid.cursor_col = 3;
uz.grid.cursor_visible = !shown_before;
let nz2: u64 = uz.present(2);
let _ = tpt_clear(&mut uz.enc);
let sz0: bool = h.show(&mut uz, 0);
let wz0: Str = ot_read_avail(fds.read);
let restored_ok: bool = nz2 > 0 && sz0 && wz0 == "\u{1b}]104;16\u{1b}\\" && uz.out.is_empty() && uz.enc.col == col_before && uz.enc.cursor_shown == shown_before;
let _ = Host::close(h);
let _ = ot_read_avail(fds.read);
explicit_ok && restored_ok
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.write);
ht_close_fd(fds.read);
res
}
};
assert!(posix_ok);
Ok(())
});
}

#[test]
fn palette_note_sent_sets_pal_sent_directly_so_replies_confirm_across_generations() {
rt::testing::check(|| {
let mut empty: Encoder = new_encoder(false);
palette_note_sent(&mut empty);
assert!(!empty.pal_sent && empty.pal_gen == 0 && empty.pal_wait.is_empty());
let mut e: Encoder = new_encoder(false);
let _ = tpt_define(&mut e, &vec![0x112233, 0x445566]);
assert!(!e.pal_sent && e.pal_gen == 0);
palette_note_sent(&mut e);
assert!(e.pal_sent && e.pal_gen == 1 && e.pal_wait.len() == 1);
palette_heard(&mut e, Event::Palette { slot: 17, rgb: 0x445566 });
assert!(e.pal_on && e.pal_wait.is_empty());
let _ = tpt_define(&mut e, &vec![0x778899]);
assert!(!e.pal_sent && !e.pal_on && e.pal_gen == 1);
palette_note_sent(&mut e);
assert!(e.pal_sent && e.pal_wait.len() == 1);
palette_heard(&mut e, Event::Palette { slot: 16, rgb: 0x778899 });
assert!(e.pal_on && e.pal_wait.is_empty());
Ok(())
});
}
