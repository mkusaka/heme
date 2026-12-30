//! `pkg/terminal/screen_tests.blood`.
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

pub(crate) fn sc_test_screen(cols: u16, rows: u16) -> Screen {
Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, cols, rows)
}

/// The stamp `Screen.stale` compares, built from public pieces.
pub(crate) fn sc_test_drawn(u: &Screen, rev: u64) -> Drawn {
Drawn { rev, look: look_key(u.look, u.cols as u64, u.rows as u64), hover: u.look.hover, ground: ground_stamp(u.look.ground) }
}

#[test]
fn screen_fit_at_the_same_size_leaves_the_window_alone_a_new_size_asks_for_a_frame() {
rt::testing::check(|| {
let mut u = sc_test_screen(20, 8);
u.dirty = false;
u.drawn = Some(sc_test_drawn(&u, 3));
assert!(!Screen::stale(&u, 3));
Screen::fit(&mut u, 20, 8);
assert!(!u.dirty);
assert!(!Screen::stale(&u, 3));
Screen::fit(&mut u, 30, 12);
assert!(u.dirty);
assert!(Screen::stale(&u, 3));
assert!(u.cols == 30 && u.rows == 12);
Ok(())
});
}

#[test]
fn screen_stale_follows_a_window_that_still_wants_a_frame() {
rt::testing::check(|| {
let mut u = sc_test_screen(10, 4);
u.dirty = false;
u.drawn = Some(sc_test_drawn(&u, 7));
assert!(!Screen::stale(&u, 7));
u.dirty = true;
assert!(Screen::stale(&u, 7));
assert!(Screen::stale(&u, 8));
Ok(())
});
}

#[test]
fn screen_oversized_resize_event_clamps_dimensions_instead_of_attempting_a_multi_gigabyte_reserve() {
rt::testing::check(|| {
let mut u = sc_test_screen(20, 8);
sc_heard(&mut u, Event::Resize { cols: 65535, rows: 65535, width: 0, height: 0, inband: true });
assert_eq!(u.cols, MAX_TERM_COLS as u16);
assert_eq!(u.rows, MAX_TERM_ROWS as u16);
assert_eq!(u.trows, MAX_TERM_ROWS as u16);
Ok(())
});
}

#[test]
fn screen_0x0_and_1x1_creation_and_fit_do_not_trap_and_0x0_resize_event_is_ignored() {
rt::testing::check(|| {
let mut u = sc_test_screen(0, 0);
assert!(u.cols == 0 && u.rows == 0);
Screen::fit(&mut u, 1, 1);
assert!(u.cols == 1 && u.rows == 1);
sc_heard(&mut u, Event::Resize { cols: 0, rows: 0, width: 0, height: 0, inband: true });
assert!(u.cols == 1 && u.rows == 1);
Screen::fit(&mut u, 0, 0);
assert!(u.cols == 0 && u.rows == 0);
Ok(())
});
}

#[test]
fn p0_term_5_screen_present_clears_stale_and_never_livelocks_on_theme_cap_or_same_size_resize() {
rt::testing::check(|| {
let mut u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, ground: Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None }, 24, 6);
u.grid.glyphs = Glyphs::Block;
{ let r = rect(0, 0, 24, 6); let style = style_fg_bg(Color::Default, tone_color(u.look, heme_ui_tokens::Tone::Base)); clear_rect(&mut u.grid, r, style) };
let _ = put_str(&mut u.grid, 0, 0, "hello", default_style());
assert!(u.present(1) > 0);
assert!(!u.stale(1));
assert_eq!(u.present(1), 0);
// Theme / Background flip marks stale even while dirty is false.
sc_heard(&mut u, Event::Background { light: true, rgb: Some(0xfdf6e3) });
assert!(u.stale(1));
{ let r = rect(0, 0, 24, 6); let style = style_fg_bg(Color::Default, tone_color(u.look, heme_ui_tokens::Tone::Base)); clear_rect(&mut u.grid, r, style) };
assert!(u.present(1) > 0);
assert!(!u.stale(1));
assert_eq!(u.present(1), 0);
// Truecolor capability upgrade triggers repaint and clears stale.
sc_heard(&mut u, Event::Truecolor);
assert!(u.look.depth == ColorDepth::Truecolor && u.stale(1));
assert!(u.present(1) > 0);
assert!(!u.stale(1));
// Octant-capable TermVersion updates grid.glyphs + links + rep and clears stale.
sc_heard(&mut u, Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 0 });
assert!(u.grid.glyphs == Glyphs::Octant && u.look.links && u.enc.rep && u.stale(1));
assert!(u.present(1) > 0);
assert!(!u.stale(1));
// Same-size non-inband Resize forces redraw and clears stale (no busy-spin).
sc_heard(&mut u, Event::Resize { cols: 24, rows: 6, width: 0, height: 0, inband: false });
assert!(u.stale(1));
assert!(u.present(1) > 0);
assert!(!u.stale(1));
assert_eq!(u.present(1), 0);
Ok(())
});
}

#[test]
fn p0_term_5_screen_new_and_screen_fit_clamp_oversized_dimensions_cleanly() {
rt::testing::check(|| {
let u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 65535, 65535);
assert!(u.cols == MAX_TERM_COLS as u16 && u.rows == MAX_TERM_ROWS as u16);
assert_eq!(u.trows, MAX_TERM_ROWS as u16);
assert!(u.grid.cols == MAX_TERM_COLS as u64 && u.grid.rows == MAX_TERM_ROWS as u64);
let mut small = sc_test_screen(10, 4);
Screen::fit(&mut small, 65535, 65535);
assert!(small.cols == MAX_TERM_COLS as u16 && small.rows == MAX_TERM_ROWS as u16);
Ok(())
});
}

pub(crate) fn sc_read_str(u: &mut Screen, s: &str, now: u64) -> Event {
{
let rx = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
rx[i as usize] = s.as_bytes()[i as usize];
}
u.keys_from_start();
u.read_event_at(rx, now)
}
}

pub(crate) fn sc_read_report_str(u: &mut Screen, s: &str, now: u64) -> Event {
{
let rx = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
rx[i as usize] = s.as_bytes()[i as usize];
}
u.keys_from_start();
u.fresh_report = true;
u.read_event_at(rx, now)
}
}

#[test]
fn screen_lone_esc_caps_wait_deadline_flushes_at_25_ms_and_clears_esc_due_immediately() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
assert_eq!(u.wait_deadline(0), 0);
assert_eq!(u.wait_deadline(900_000_000), 900_000_000);
assert!(matches!(sc_read_str(&mut u, "\u{1b}", 100), Event::None));
assert_eq!(u.esc_due, 25_000_100);
assert_eq!(u.wait_deadline(0), 25_000_100);
assert_eq!(u.wait_deadline(500_000_000), 25_000_100);
assert_eq!(u.wait_deadline(10_000_100), 10_000_100);
// An intervening empty wake before 25 ms never postpones esc_due.
assert!(matches!(sc_read_str(&mut u, "", 20_000_100), Event::None));
assert_eq!(u.esc_due, 25_000_100);
// At 25 ms, Escape flushes and immediately clears esc_due (no stale past deadline).
let ev = sc_read_str(&mut u, "", 25_000_100);
assert!(ev == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }));
assert!(u.esc_due == 0 && u.wait_deadline(0) == 0);
Ok(())
});
}

#[test]
fn screen_split_csi_ss3_and_alt_within_20_ms_decode_whole_and_trailing_esc_arms_fresh_deadline() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
// Split CSI across 20 ms.
assert!(matches!(sc_read_str(&mut u, "\u{1b}", 100), Event::None));
assert!(sc_read_str(&mut u, "[A", 20_000_100) == (Event::Key { code: KEY_UP, mods: 0, kind: KEY_PRESS, key: KEY_UP, us_key: None }));
assert_eq!(u.esc_due, 0);
// Split SS3 across 20 ms.
assert!(matches!(sc_read_str(&mut u, "\u{1b}", 100), Event::None));
assert!(sc_read_str(&mut u, "OP", 20_000_100) == (Event::Key { code: KEY_F1, mods: 0, kind: KEY_PRESS, key: KEY_F1, us_key: None }));
assert_eq!(u.esc_due, 0);
// Split Alt across 20 ms.
assert!(matches!(sc_read_str(&mut u, "\u{1b}", 100), Event::None));
assert!(sc_read_str(&mut u, "x", 20_000_100) == (Event::Key { code: b'x' as u32, mods: MOD_ALT, kind: KEY_PRESS, key: b'x' as u32, us_key: None }));
assert_eq!(u.esc_due, 0);
// Key + trailing Esc in one read immediately arms esc_due on the first event.
assert!(sc_read_str(&mut u, "a\u{1b}", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
assert_eq!(u.esc_due, 25_000_100);
assert!(sc_read_str(&mut u, "", 25_000_100) == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }));
assert_eq!(u.esc_due, 0);
// Expired incomplete CSI followed by trailing Esc arms a fresh 25 ms window for the trailing Esc.
assert!(matches!(sc_read_str(&mut u, "\u{1b}[\u{1b}", 100), Event::None));
assert_eq!(u.esc_due, 25_000_100);
assert!(matches!(sc_read_str(&mut u, "", 25_000_100), Event::Unknown(_)));
assert_eq!(u.esc_due, 50_000_100);
assert!(matches!(sc_read_str(&mut u, "", 45_000_100), Event::None));
assert!(sc_read_str(&mut u, "", 50_000_100) == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }));
assert_eq!(u.esc_due, 0);
Ok(())
});
}

#[test]
fn screen_runoptions_and_step_clock_wanted_are_pure_without_an_environment() {
rt::testing::check(|| {
assert!(!step_clock_wanted(RunOptions { step_clock: false }));
assert!(!step_clock_wanted(RunOptions { step_clock: false }));
assert!(step_clock_wanted(RunOptions { step_clock: true }));
assert!(step_clock(step_clock_wanted(RunOptions { step_clock: true })).on);
assert!(!step_clock(step_clock_wanted(RunOptions { step_clock: false })).on);
assert!(!run_opts_from_env(&None).step_clock);
assert!(run_opts_from_env(&Some(Str::lit("step"))).step_clock);
assert!(!run_opts_from_env(&Some(Str::lit("real"))).step_clock);
assert!(!run_opts_from_env(&Some(Str::new())).step_clock);
Ok(())
});
}

#[test]
fn r4_screen_fit_updates_trows_so_a_matching_host_resize_report_still_triggers_same_size_redraw() {
rt::testing::check(|| {
let mut u = sc_test_screen(20, 8);
u.fit(30, 12);
assert!(u.cols == 30 && u.rows == 12 && u.trows == 12);
let _ = put_str(&mut u.grid, 0, 0, "hi", default_style());
assert!(u.present(1) > 0);
assert_eq!(u.present(1), 0);
sc_heard(&mut u, Event::Resize { cols: 30, rows: 12, width: 0, height: 0, inband: false });
assert!(u.stale(1));
assert!(u.present(1) > 0);
Ok(())
});
}

#[test]
fn r5_screen_bce_switch_invalidates_front_grid_and_look_key_with_fixed_width_cursor_pos_and_depth() {
rt::testing::check(|| {
let mut u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, explicit_cursor_pos: true, width_method: heme_ui_tokens::WidthMethod::Wcwidth, bce: true, undercurl: false, links: false, glyphs: Glyphs::Octant, glyph_override: false, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 8, 2);
let k_before: u64 = look_key(u.look, 8, 2);
clear_rect(&mut u.grid, rect(0, 0, 8, 2), style_fg_bg(Color::Default, palette(21)));
let n1: u64 = u.present(1);
assert!(n1 > 0 && ot_bytes_str(&u.out).contains("\u{1b}[K"));
assert!(!u.stale(1) && u.present(1) == 0);
sc_heard(&mut u, Event::TermVersion { kind: Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(!u.caps.bce && !u.look.bce && !u.enc.bce);
assert!(look_key(u.look, 8, 2) != k_before);
assert!(u.stale(1));
let n2: u64 = u.present(1);
assert!(n2 > 0 && ot_bytes_str(&u.out).contains("        ") && !ot_bytes_str(&u.out).contains("\u{1b}[K"));
assert!(!u.stale(1) && u.present(1) == 0);
Ok(())
});
}

#[test]
fn r5_same_size_resume_report_forces_full_redraw_after_in_band_resize() {
rt::testing::check(|| {
let mut u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 24);
let _ = put_str(&mut u.grid, 0, 0, "hello", default_style());
assert!(u.present(1) > 0 && u.present(1) == 0);
let e_in: Event = sc_read_str(&mut u, "\u{1b}[48;24;80;0;0t", 10);
assert!(matches!(e_in, Event::Resize { inband, .. } if inband));
assert!(u.inband && !u.stale(1) && u.present(1) == 0);
let e_dup: Event = sc_read_report_str(&mut u, "\u{1b}[=48;24;80;0;0t", 20);
assert!(matches!(e_dup, Event::Resize { inband, .. } if !inband));
assert!(!u.stale(1) && u.present(1) == 0);
let e_res: Event = sc_read_report_str(&mut u, "\u{1b}[=49;24;80;0;0t", 30);
assert!(matches!(e_res, Event::Resize { inband, .. } if !inband));
assert!(!u.keys.resumed && !u.enc.pos_known && !u.enc.cursor_known && !u.enc.pen_known && u.stale(1));
assert!(u.present(1) > 0 && ot_bytes_str(&u.out).contains("hello"));
assert!(!u.stale(1) && u.present(1) == 0);
// A duplicate non-resume host report afterwards remains suppressed.
let e_dup2: Event = sc_read_report_str(&mut u, "\u{1b}[=48;24;80;0;0t", 40);
assert!(matches!(e_dup2, Event::Resize { inband, .. } if !inband));
assert_eq!(u.present(1), 0);
{
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_3: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = made && (match 'try_4: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: fds.read, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut buf: [u8; 64] = [0u8; 64];
let n: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let got_49: bool = rep_rc == 0 && n > 0 && &buf[..6] == b"\x1b[=49;";
if got_49 {
u.keys_from_host(&h);
}
let n_idle: i64 = { let deadline = h.now() + 1_000_000; h.read(deadline, &mut buf) };
let _ = Host::close(h);
if got_49 {
let ev: Event = u.read_event_at(&buf[..n as u64 as usize], 50);
matches!(ev, Event::Resize { .. }) && u.stale(1) && u.present(1) > 0 && n_idle == 0
} else {
false
}
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r6_host_show_returns_false_on_inactive_host_without_applying_modes_or_invalidating_screen() {
rt::testing::check(|| {
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 8, 2);
let _ = put_str(&mut u.grid, 0, 0, "hi", default_style());
let n: u64 = u.present(1);
u.modes.want = MODE_THEME;
let _ = tpt_define(&mut u.enc, &vec![0xff0000]);
let direct_ok: bool = {
let mut h: Host = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: false, status: ENOTTY, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let r0: bool = h.show(&mut u, 0);
let r1: bool = h.show(&mut u, n);
let rc: i32 = Host::close(h);
!r0 && !r1 && rc == ENOTTY
};
assert!(direct_ok && n > 0 && u.modes.want == MODE_THEME && !u.enc.pal_sent && u.enc.pal_set_to == 0 && u.enc.pal_reset_to == 0 && u.grid.front_a[0] != INVALID_CELL_A && matches!(u.drawn, Some(_)) && u.out_snap.valid);
let pipe_ok = {
{
let _layer_6 = rt::sys::env::Empty::provide();

let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_5: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let res: bool = if !made {
false
} else {
let mut h: Host = host_open_fds(fds.read, fds.write, HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
let r0: bool = h.show(&mut u, 0);
let rc: i32 = Host::close(h);
let written: Str = ot_read_avail(fds.read);
!r0 && rc == ENOTTY && written == ""
};
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
}
};
assert!(pipe_ok && u.modes.want == MODE_THEME && !u.enc.pal_sent && u.grid.front_a[0] != INVALID_CELL_A && matches!(u.drawn, Some(_)));
Ok(())
});
}

#[test]
fn restores_presentsnap_tracking_while_preserving_palette_and_depth_state() {
rt::testing::check(|| {
// 1. Invalid snapshot forgets pen/cursor tracking without touching palette/depth fields.
let mut e_inv: Encoder = new_encoder(false);
e_inv.pen_known = true;
e_inv.pos_known = true;
e_inv.cursor_known = true;
e_inv.pal_pending_to = 24;
e_inv.pal_gen = 7;
e_inv.pal_on = true;
e_inv.depth = ColorDepth::C256;
restore_encoder_from_snap(&mut e_inv, PresentSnap { col: 0, row: 0, pen_link: 0, area: 0, pal_pending_to: 0, pal_gen: 0, valid: false, inline: false, pos_known: false, cursor_known: false, cursor_shown: false, pal_on: false, depth: ColorDepth::Truecolor });
assert!(!e_inv.pen_known && !e_inv.pos_known && !e_inv.cursor_known && e_inv.pal_pending_to == 24 && e_inv.pal_gen == 7 && e_inv.pal_on && e_inv.depth == ColorDepth::C256);
// 2. Valid snapshot restores tracking fields and keeps newer palette/depth provenance.
let mut e: Encoder = new_encoder(false);
e.col = 5;
e.row = 2;
e.pen_link = 9;
e.area = 4;
e.inline = true;
e.pos_known = true;
e.cursor_known = true;
e.cursor_shown = true;
e.pal_pending_to = 20;
e.pal_gen = 3;
e.pal_on = true;
e.depth = ColorDepth::C256;
let snap: PresentSnap = snap_from_encoder(&e);
assert!(snap.valid && snap.col == 5 && snap.row == 2 && snap.pen_link == 9 && snap.area == 4 && snap.inline && snap.pos_known && snap.cursor_known && snap.cursor_shown && snap.pal_pending_to == 20 && snap.pal_gen == 3 && snap.pal_on && snap.depth == ColorDepth::C256);
e.pen_known = true;
e.col = 12;
e.row = 6;
e.pen_link = 0;
e.area = 0;
e.pos_known = false;
e.cursor_known = true;
e.cursor_shown = false;
e.pal_pending_to = 32;
e.pal_gen = 4;
e.pal_on = false;
e.depth = ColorDepth::Truecolor;
restore_encoder_from_snap(&mut e, snap);
assert!(!e.pen_known && e.col == 5 && e.row == 2 && e.pen_link == 9 && e.area == 4 && e.inline && e.pos_known && e.cursor_known && e.cursor_shown && e.pal_pending_to == 32 && e.pal_gen == 4 && !e.pal_on && e.depth == ColorDepth::Truecolor);
// 3. Later encoder_forget (cursor_known == false) and nonzero area are preserved.
e.cursor_known = false;
e.area = 6;
e.col = 1;
e.row = 1;
e.cursor_shown = false;
e.pal_pending_to = 0;
e.pal_gen = 5;
e.pal_on = true;
e.depth = ColorDepth::C16;
restore_encoder_from_snap(&mut e, snap);
assert!(!e.pos_known && !e.cursor_known && e.area == 6 && e.col == 5 && e.row == 2 && e.cursor_shown && e.pal_pending_to == 0 && e.pal_gen == 5 && e.pal_on && e.depth == ColorDepth::C16);
// 4. Inline mode switch (inline -> alt screen) drops pos_known and leaves inline/palette intact.
e.inline = false;
e.pos_known = true;
e.cursor_known = true;
e.col = 10;
e.row = 3;
restore_encoder_from_snap(&mut e, snap);
assert!(!e.inline && !e.pos_known && e.cursor_known && e.col == 10 && e.row == 3 && e.pal_pending_to == 0 && e.pal_gen == 5 && e.pal_on && e.depth == ColorDepth::C16);
// 5. Alt-screen -> inline mode switch leaves inline cursor state and palette/depth intact.
let mut e_alt: Encoder = new_encoder(false);
e_alt.inline = false;
e_alt.col = 7;
e_alt.row = 4;
e_alt.pos_known = false;
let alt_snap: PresentSnap = snap_from_encoder(&e_alt);
encoder_inline(&mut e_alt);
e_alt.cursor_known = true;
e_alt.pal_pending_to = 18;
e_alt.pal_gen = 9;
e_alt.pal_on = true;
e_alt.depth = ColorDepth::C256;
restore_encoder_from_snap(&mut e_alt, alt_snap);
assert!(e_alt.inline && e_alt.pos_known && e_alt.col == 0 && e_alt.row == 0 && e_alt.pal_pending_to == 18 && e_alt.pal_gen == 9 && e_alt.pal_on && e_alt.depth == ColorDepth::C256);
Ok(())
});
}
