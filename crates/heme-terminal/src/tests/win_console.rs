//! `pkg/terminal/win_console_tests.blood`.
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
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;

pub(crate) fn win_test_try_pending_or_queued(st: &mut WinConsoleState, pending_resize: &mut bool, is_report: &mut bool, in_paste: bool, ws: Winsize, dest: &mut [u8]) -> i64 {
*is_report = false;
if *pending_resize && !in_paste && dest.len() as u64 >= HOST_SIZE_REPORT {
*pending_resize = false;
let n = win_format_size_report(ws, dest);
if n > 0 {
*is_report = true;
}
return n;
}
win_drain_rx(st, dest) as i64
}

#[test]
fn winconsolescreenbufferinfo_and_wininputrecord_match_win32_c_abi_layout() {
rt::testing::check(|| {
assert_eq!(std::mem::size_of::<WinConsoleScreenBufferInfo>() as u64, 22);
assert_eq!(std::mem::align_of::<WinConsoleScreenBufferInfo>() as u64, 2);
assert_eq!(std::mem::size_of::<WinInputRecord>() as u64, 20);
assert_eq!(std::mem::align_of::<WinInputRecord>() as u64, 4);
assert_eq!(std::mem::size_of::<WinInputBatch>() as u64, 640);
Ok(())
});
}

#[test]
fn win_viewport_size_computes_srwindow_visible_viewport_and_ignores_scrollback_dwsize() {
rt::testing::check(|| {
// 120x9001 scrollback buffer scrolled down to rows 500..=539 (visible viewport is 120x40).
let info: WinConsoleScreenBufferInfo = WinConsoleScreenBufferInfo { size_x: 120, size_y: 9001, cur_x: 0, cur_y: 512, attrs: 7, win_left: 0, win_top: 500, win_right: 119, win_bottom: 539, max_x: 200, max_y: 80 };
let ws: Winsize = win_viewport_size(info);
assert!(ws.ws_col == 120 && ws.ws_row == 40);
// Offset left/top origin still computes inclusive Right - Left + 1, Bottom - Top + 1.
let shifted: WinConsoleScreenBufferInfo = WinConsoleScreenBufferInfo { size_x: 200, size_y: 3000, cur_x: 10, cur_y: 10, attrs: 7, win_left: 10, win_top: 20, win_right: 89, win_bottom: 43, max_x: 200, max_y: 80 };
let ws2: Winsize = win_viewport_size(shifted);
assert!(ws2.ws_col == 80 && ws2.ws_row == 24);
// Inverted srWindow clamps cleanly to 0x0 without underflow.
let bad: WinConsoleScreenBufferInfo = WinConsoleScreenBufferInfo { size_x: 80, size_y: 25, cur_x: 0, cur_y: 0, attrs: 0, win_left: 50, win_top: 30, win_right: 10, win_bottom: 5, max_x: 80, max_y: 25 };
let ws3: Winsize = win_viewport_size(bad);
assert!(ws3.ws_col == 0 && ws3.ws_row == 0);
Ok(())
});
}

#[test]
fn win_raw_input_mode_clears_quickedit_with_mandatory_enable_extended_flags_and_enables_vt() {
rt::testing::check(|| {
let cooked_in: u32 = rt::sys::WIN_ENABLE_PROCESSED_INPUT | rt::sys::WIN_ENABLE_LINE_INPUT | rt::sys::WIN_ENABLE_ECHO_INPUT | rt::sys::WIN_ENABLE_QUICK_EDIT_MODE | 0x0020;
let raw_in: u32 = win_raw_input_mode(cooked_in);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_PROCESSED_INPUT), 0);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_LINE_INPUT), 0);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_ECHO_INPUT), 0);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_QUICK_EDIT_MODE), 0);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_EXTENDED_FLAGS), rt::sys::WIN_ENABLE_EXTENDED_FLAGS);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_INPUT), rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_INPUT);
assert_eq!((raw_in & rt::sys::WIN_ENABLE_WINDOW_INPUT), rt::sys::WIN_ENABLE_WINDOW_INPUT);
// Unrelated bits preserved.
assert_eq!((raw_in & 0x0020), 0x0020);
let raw_out: u32 = win_raw_output_mode(rt::sys::WIN_ENABLE_PROCESSED_OUTPUT);
assert_eq!((raw_out & rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_PROCESSING), rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_PROCESSING);
assert_eq!((raw_out & rt::sys::WIN_DISABLE_NEWLINE_AUTO_RETURN), rt::sys::WIN_DISABLE_NEWLINE_AUTO_RETURN);
assert_eq!((raw_out & rt::sys::WIN_ENABLE_PROCESSED_OUTPUT), rt::sys::WIN_ENABLE_PROCESSED_OUTPUT);
Ok(())
});
}

#[test]
fn win_wait_timeout_ms_rounds_positive_deadlines_up_and_clamps_below_infinite() {
rt::testing::check(|| {
assert_eq!(win_wait_timeout_ms(1000, 0), 0xFFFF_FFFF);
assert_eq!(win_wait_timeout_ms(1000, 1000), 0);
assert_eq!(win_wait_timeout_ms(2000, 1000), 0);
assert_eq!(win_wait_timeout_ms(1000, 1001), 1);
assert_eq!(win_wait_timeout_ms(1000, 2_001_000), 2);
assert_eq!(win_wait_timeout_ms(0, 0xFFFF_FFFF_FFFF_FFFF), 0x7FFF_FFFF);
Ok(())
});
}

#[test]
fn win_decode_input_records_decodes_vt_keys_utf_16_surrogates_across_reads_and_resize_reports() {
rt::testing::check(|| {
// 1. Key-up, modifier-only (ch == 0), focus, and mouse records are skipped; VT ESC [ A + repeat decode cleanly.
let recs1: [WinInputRecord; 7] = [win_key_record(0, 1, 0x0041), win_key_record(1, 1, 0x0000), WinInputRecord { event_type: rt::sys::WIN_FOCUS_EVENT, pad: 0, d0: 1, d1: 0, d2: 0, d3: 0 }, win_key_record(1, 1, 0x001B), win_key_record(1, 1, 0x005B), win_key_record(1, 1, 0x0041), win_key_record(1, 2, 0x0078)];
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
let resized1: bool = win_decode_input_records(&recs1[..7], 7, &mut hi, &mut out);
assert!(!resized1 && hi == 0 && out.len() == 5);
assert!(out[0] == 27 && out[1] == b'[' && out[2] == b'A' && out[3] == b'x' && out[4] == b'x');
// 2. BMP 2-byte (U+00E9 'é' -> C3 A9), 3-byte (U+20AC '€' -> E2 82 AC), and split UTF-16 surrogate pair
//    (U+1F600 '😀' = 0xD83D + 0xDE00 -> F0 9F 98 80) across two separate reads.
out.clear();
let recs2: [WinInputRecord; 3] = [win_key_record(1, 1, 0x00E9), win_key_record(1, 1, 0x20AC), win_key_record(1, 1, 0xD83D)];
let resized2: bool = win_decode_input_records(&recs2[..3], 3, &mut hi, &mut out);
assert!(!resized2 && hi == 0xD83D && out.len() == 5);
assert!(out[0] == 0xC3 && out[1] == 0xA9);
assert!(out[2] == 0xE2 && out[3] == 0x82 && out[4] == 0xAC);
let recs3: [WinInputRecord; 2] = [win_key_record(1, 1, 0xDE00), win_resize_record(132, 43)];
let resized3: bool = win_decode_input_records(&recs3[..2], 2, &mut hi, &mut out);
assert!(resized3 && hi == 0 && out.len() == 9);
assert!(out[5] == 0xF0 && out[6] == 0x9F && out[7] == 0x98 && out[8] == 0x80);
// 3. Resize report encodes CSI = 48 ; rows ; cols ; 0 ; 0 t.
let mut rep: Vec<u8> = vec![0; 32];
let rep_len: i64 = {
let s = &mut rep[..32];
win_format_size_report(winsize_cells(132, 43), s)
};
assert_eq!(rep_len, 17);
let mut rep_str: Str = Str::new();
for i in 0u64..rep_len as u64 {
let c: u8 = rep[i as usize];
if c < 128 {
rt::text::push_byte(&mut rep_str, c);
} else {
rep_str.push_str(&rt::text::from_scalar(c as u32));
}
}
assert_eq!(&*rep_str, "\u{1b}[=48;43;132;0;0t");
Ok(())
});
}

#[test]
fn win32_replaces_unpaired_halves_and_keeps_the_next_valid_pair_across_reads() {
rt::testing::check(|| {
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
let first: [WinInputRecord; 3] = [win_key_record(1, 2, 0xDFFF), win_key_record(1, 1, 0xD800), win_key_record(1, 1, 0xDBFF)];
assert!(!win_decode_input_records(&first, first.len() as u64, &mut hi, &mut out));
assert_eq!(hi, 0xDBFF);
assert!(&out == "���".as_bytes());
let next: [WinInputRecord; 5] = [win_key_record(1, 1, 0xDFFF), win_key_record(1, 1, 0xD800), win_key_record(1, 1, 0xDC00), win_key_record(1, 1, 0xD800), win_key_record(1, 1, b'A' as u16)];
assert!(!win_decode_input_records(&next, next.len() as u64, &mut hi, &mut out));
assert_eq!(hi, 0);
assert!(&out == "���\u{10FFFF}\u{10000}�A".as_bytes());
Ok(())
});
}

#[test]
fn r3_win_decode_input_records_translates_raw_zero_char_vk_keys_with_repeat_modifiers_and_win_format_size_report_guards_sho() {
rt::testing::check(|| {
// Modifier-only VK_SHIFT -> ignored
// VK_UP repeat 2 -> ESC [ A ESC [ A
// Ctrl+VK_DELETE -> ESC [ 3 ; 5 ~
// VK_F1 -> ESC O P
// Shift+VK_F1 -> ESC [ 1 ; 2 P
let recs: [WinInputRecord; 5] = [WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: (0x10u32 << 16u32) | 1, d2: 0, d3: 0x10 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: (0x26u32 << 16u32) | 2, d2: 0, d3: 0 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: (0x2Eu32 << 16u32) | 1, d2: 0, d3: 0x08 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: (0x70u32 << 16u32) | 1, d2: 0, d3: 0 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: (0x70u32 << 16u32) | 1, d2: 0, d3: 0x10 }];
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..5], 5, &mut hi, &mut out));
let got: Str = rt::text::from_utf8_lossy(&out);
assert_eq!(&*got, "\u{1b}[A\u{1b}[A\u{1b}[3;5~\u{1b}OP\u{1b}[1;2P");
let ws: Winsize = winsize_cells(132, 43);
let mut b0: Vec<u8> = Vec::new();
let r0: i64 = {
let s = &mut b0[..0];
win_format_size_report(ws, s)
};
assert_eq!(r0, HOST_READ_SHORT_BUF);
let mut b4: Vec<u8> = vec![0; 4];
let r4: i64 = {
let s = &mut b4[..4];
win_format_size_report(ws, s)
};
assert_eq!(r4, HOST_READ_SHORT_BUF);
let mut b16: Vec<u8> = vec![0; 16];
let r16: i64 = {
let s = &mut b16[..16];
win_format_size_report(ws, s)
};
assert_eq!(r16, HOST_READ_SHORT_BUF);
let mut b17: Vec<u8> = vec![0; 17];
let r17: i64 = {
let s = &mut b17[..17];
win_format_size_report(ws, s)
};
assert_eq!(r17, 17);
Ok(())
});
}

#[test]
fn r5_win_shift_tab_emits_csi_z_for_unicodechar_9_and_0_and_pending_resize_respects_short_buf_rx_and_is_report() {
rt::testing::check(|| {
// Shift+Tab UnicodeChar=9
// Shift+Tab UnicodeChar=0
// Shift+Tab repeat 2
// Ctrl+Shift+Tab
// Plain Tab UnicodeChar=9
// Plain Tab UnicodeChar=0
let recs: [WinInputRecord; 6] = [WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: 0x00090001, d2: 0x00090000, d3: 0x10 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: 0x00090001, d2: 0x00000000, d3: 0x10 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: 0x00090002, d2: 0x00090000, d3: 0x10 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: 0x00090001, d2: 0x00090000, d3: 0x18 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: 0x00090001, d2: 0x00090000, d3: 0x00 }, WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: 0x00090001, d2: 0x00000000, d3: 0x00 }];
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..6], 6, &mut hi, &mut out));
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[Z\u{1b}[Z\u{1b}[Z\u{1b}[Z\u{1b}[1;6Z\t\t");
let mut st: WinConsoleState = win_console_empty();
st.rx.push(b'a');
st.rx.push(b'b');
st.rx.push(b'c');
let mut pr: bool = true;
let mut is_rep: bool = false;
let mut small: [u8; 16] = [0u8; 16];
let n1: i64 = win_test_try_pending_or_queued(&mut st, &mut pr, &mut is_rep, false, winsize_cells(80, 24), &mut small);
assert!(n1 == 3 && !is_rep && pr && &small[..3] == b"abc");
let mut big: [u8; 64] = [0u8; 64];
let n2: i64 = win_test_try_pending_or_queued(&mut st, &mut pr, &mut is_rep, false, winsize_cells(80, 24), &mut big);
assert!(n2 > 0 && is_rep && !pr && &big[..n2 as u64 as usize] == b"\x1b[=48;24;80;0;0t");
let paste_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
host_note_read_bytes(&mut h, b"\x1b[2", false);
host_note_read_bytes(&mut h, &big[..n2 as u64 as usize], is_rep);
host_note_read_bytes(&mut h, b"00~", false);
let in_p: bool = host_in_paste(&h);
host_disarm(&mut h);
let _ = Host::close(h);
in_p
};
assert!(paste_ok);
Ok(())
});
}

#[test]
fn r5_win_host_read_loop_clamps_wait_deadline_when_resize_arrives_during_unclosed_paste() {
rt::testing::check(|| {
let max_u64: u64 = 0xFFFF_FFFF_FFFF_FFFF;
assert_eq!(host_clamp_deadline(0, 0), 0);
assert_eq!(host_clamp_deadline(500, 0), 500);
assert_eq!(host_clamp_deadline(0, 500), 500);
assert_eq!(host_clamp_deadline(0, max_u64), max_u64);
assert_eq!(host_clamp_deadline(1000, 500), 500);
assert_eq!(host_clamp_deadline(max_u64, 500), 500);
assert_eq!(host_clamp_deadline(300, 500), 300);
assert_eq!(host_clamp_deadline(500, 500), 500);
let helpers_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
let c0: bool = host_paste_cap_ns(&h) == 0 && host_effective_deadline(&h, 0) == 0;
let mut d0: Decoder = h.frame_stream.cursor;
d0.mode = InputMode::Paste { body: 0, deadline: 0, seen: 0 };
h.frame_stream.cursor = d0;
h.frame_stream.deadline = 0;
let c1: bool = host_paste_cap_ns(&h) == 0 && host_effective_deadline(&h, 0) == 0;
let mut d1: Decoder = h.frame_stream.cursor;
d1.mode = InputMode::Paste { body: 0, deadline: 100, seen: 0 };
h.frame_stream.cursor = d1;
h.frame_stream.deadline = 100;
let cap: u64 = 100 + HOST_PASTE_CAP_SLACK_NS;
let c2: bool = host_paste_cap_ns(&h) == cap && host_effective_deadline(&h, 0) == 0;
h.pending_resize = true;
let c3: bool = host_effective_deadline(&h, 0) == cap && host_effective_deadline(&h, 50) == 50 && host_effective_deadline(&h, cap + 99) == cap;
h.pending_resize = false;
h.pending_resume = true;
let c4: bool = host_effective_deadline(&h, 0) == cap;
let mut d2: Decoder = h.frame_stream.cursor;
d2.mode = InputMode::Paste { body: 0, deadline: max_u64 - 1, seen: 0 };
h.frame_stream.cursor = d2;
h.frame_stream.deadline = max_u64 - 1;
let c5: bool = host_paste_cap_ns(&h) == max_u64 && host_effective_deadline(&h, 0) == max_u64;
host_disarm(&mut h);
let _ = Host::close(h);
c0 && c1 && c2 && c3 && c4 && c5
};
assert!(helpers_ok);
let focus_rec: WinInputRecord = WinInputRecord { event_type: rt::sys::WIN_FOCUS_EVENT, pad: 0, d0: 1, d1: 0, d2: 0, d3: 0 };
let mut big: [u8; 64] = [0u8; 64];
// 1. Infinite wait: focus keeps INFINITE; resize clamps to paste_cap; early wake rounds up to 1 ms (no 0 ms spin).
let mut st1: WinConsoleState = win_console_empty();
let mut pr1: bool = false;
let mut rep1: bool = false;
let mut r1_step: u32 = 0;
let mut w1_ms: Vec<u32> = Vec::new();
let rc1: i64 = win_host_read_loop(&mut st1, &mut pr1, &mut rep1, true, 2_000_000, 0, 12_000_000, &mut big, |ms| {
w1_ms.push(ms);
if w1_ms.len() <= 2 {
(WIN_WAIT_OBJECT_0, 2_000_000)
} else if w1_ms.len() == 3 {
(WIN_WAIT_TIMEOUT, 11_999_500)
} else {
(WIN_WAIT_TIMEOUT, 12_000_000)
}
}, || 1, |batch, _want| {
r1_step = r1_step + 1;
batch.items[0] = if r1_step == 1 {
focus_rec
} else {
win_resize_record(100, 40)
};
1
}, || winsize_cells(100, 40));
assert!(rc1 == 0 && pr1 && !rep1 && w1_ms.len() == 4);
assert!(w1_ms[0] == WIN_INFINITE_WAIT && w1_ms[1] == WIN_INFINITE_WAIT && w1_ms[2] == 10 && w1_ms[3] == 1);
// Once paste expires, the deferred resize emits immediately without waiting.
let mut w1_after: u32 = 0;
let rc1_emit: i64 = win_host_read_loop(&mut st1, &mut pr1, &mut rep1, false, 12_000_000, 0, 0, &mut big, |_ms| {
w1_after += 1;
(WIN_WAIT_TIMEOUT, 12_000_000)
}, || 0, |_batch, _want| 0, || winsize_cells(100, 40));
assert!(rc1_emit > 0 && rep1 && !pr1 && w1_after == 0);
assert!(&big[..rc1_emit as u64 as usize] == b"\x1b[=48;40;100;0;0t");
// 2. Resize arriving after paste_cap already elapsed returns 0 immediately without re-polling.
let mut st2: WinConsoleState = win_console_empty();
let mut pr2: bool = false;
let mut rep2: bool = false;
let mut w2_calls: u32 = 0;
let rc2: i64 = win_host_read_loop(&mut st2, &mut pr2, &mut rep2, true, 6_000_000, 0, 5_000_000, &mut big, |_ms| {
w2_calls += 1;
(WIN_WAIT_OBJECT_0, 6_000_000)
}, || 1, |batch, _want| {
batch.items[0] = win_resize_record(90, 30);
1
}, || winsize_cells(90, 30));
assert!(rc2 == 0 && pr2 && !rep2 && w2_calls == 1);
// 3. Finite deadline shorter than paste_cap is never extended; longer deadline clamps down.
let mut st3: WinConsoleState = win_console_empty();
let mut pr3: bool = false;
let mut rep3: bool = false;
let mut w3_ms: Vec<u32> = Vec::new();
let rc3: i64 = win_host_read_loop(&mut st3, &mut pr3, &mut rep3, true, 1_000_000, 4_000_000, 12_000_000, &mut big, |ms| {
w3_ms.push(ms);
if w3_ms.len() == 1 {
(WIN_WAIT_OBJECT_0, 1_000_000)
} else {
(WIN_WAIT_TIMEOUT, 4_000_000)
}
}, || 1, |batch, _want| {
batch.items[0] = win_resize_record(80, 24);
1
}, || winsize_cells(80, 24));
assert!(rc3 == 0 && pr3 && !rep3 && w3_ms.len() == 2 && w3_ms[0] == 3 && w3_ms[1] == 3);
let mut st4: WinConsoleState = win_console_empty();
let mut pr4: bool = false;
let mut rep4: bool = false;
let mut w4_ms: Vec<u32> = Vec::new();
let rc4: i64 = win_host_read_loop(&mut st4, &mut pr4, &mut rep4, true, 1_000_000, 100_000_000, 12_000_000, &mut big, |ms| {
w4_ms.push(ms);
if w4_ms.len() == 1 {
(WIN_WAIT_OBJECT_0, 1_000_000)
} else {
(WIN_WAIT_TIMEOUT, 12_000_000)
}
}, || 1, |batch, _want| {
batch.items[0] = win_resize_record(80, 24);
1
}, || winsize_cells(80, 24));
assert!(rc4 == 0 && pr4 && !rep4 && w4_ms.len() == 2 && w4_ms[0] == 99 && w4_ms[1] == 11);
// 4. Resize alongside a key returns the key first, and re-entry with pending_resize starts clamped.
let mut st5: WinConsoleState = win_console_empty();
let mut pr5: bool = false;
let mut rep5: bool = false;
let rc5a: i64 = win_host_read_loop(&mut st5, &mut pr5, &mut rep5, true, 1_000_000, 0, 8_000_000, &mut big, |_ms| (WIN_WAIT_OBJECT_0, 1_000_000), || 2, |batch, _want| {
batch.items[0] = win_resize_record(80, 24);
batch.items[1] = win_key_record(1, 1, b'x' as u16);
2
}, || winsize_cells(80, 24));
assert!(rc5a == 1 && pr5 && !rep5 && big[0] == b'x');
let mut w5_ms: u32 = 0;
let rc5b: i64 = win_host_read_loop(&mut st5, &mut pr5, &mut rep5, true, 1_000_000, 0, 8_000_000, &mut big, |ms| {
w5_ms = ms;
(WIN_WAIT_TIMEOUT, 8_000_000)
}, || 0, |_batch, _want| 0, || winsize_cells(80, 24));
assert!(rc5b == 0 && pr5 && !rep5 && w5_ms == 7);
// 5. Short buffer during paste waits until paste_cap instead of returning HOST_READ_SHORT_BUF,
//    and paste_cap == 0 preserves infinite wait while propagating wait failure (-1).
let mut st6: WinConsoleState = win_console_empty();
let mut pr6: bool = false;
let mut rep6: bool = false;
let mut small: [u8; 16] = [0u8; 16];
let mut w6_ms: Vec<u32> = Vec::new();
let rc6: i64 = win_host_read_loop(&mut st6, &mut pr6, &mut rep6, true, 1_000_000, 0, 6_000_000, &mut small, |ms| {
w6_ms.push(ms);
if w6_ms.len() == 1 {
(WIN_WAIT_OBJECT_0, 1_000_000)
} else {
(WIN_WAIT_TIMEOUT, 6_000_000)
}
}, || 1, |batch, _want| {
batch.items[0] = win_resize_record(80, 24);
1
}, || winsize_cells(80, 24));
assert!(rc6 == 0 && pr6 && !rep6 && w6_ms.len() == 2 && w6_ms[0] == WIN_INFINITE_WAIT && w6_ms[1] == 5);
let mut st7: WinConsoleState = win_console_empty();
let mut pr7: bool = false;
let mut rep7: bool = false;
let mut w7_ms: Vec<u32> = Vec::new();
let rc7: i64 = win_host_read_loop(&mut st7, &mut pr7, &mut rep7, true, 1_000_000, 0, 0, &mut big, |ms| {
w7_ms.push(ms);
if w7_ms.len() == 1 {
(WIN_WAIT_OBJECT_0, 1_000_000)
} else {
(0xFFFF_FFFF, 1_000_000)
}
}, || 1, |batch, _want| {
batch.items[0] = win_resize_record(80, 24);
1
}, || winsize_cells(80, 24));
assert!(rc7 == -1 && pr7 && !rep7 && w7_ms.len() == 2 && w7_ms[0] == WIN_INFINITE_WAIT && w7_ms[1] == WIN_INFINITE_WAIT);
// 6. Outside paste, an arriving resize emits immediately and keeps paired input queued in st.rx.
let mut st8: WinConsoleState = win_console_empty();
let mut pr8: bool = false;
let mut rep8: bool = false;
let rc8a: i64 = win_host_read_loop(&mut st8, &mut pr8, &mut rep8, false, 1_000_000, 0, 5_000_000, &mut big, |_ms| (WIN_WAIT_OBJECT_0, 1_000_000), || 2, |batch, _want| {
batch.items[0] = win_key_record(1, 1, b'z' as u16);
batch.items[1] = win_resize_record(110, 35);
2
}, || winsize_cells(110, 35));
assert!(rc8a > 0 && rep8 && !pr8 && &big[..rc8a as u64 as usize] == b"\x1b[=48;35;110;0;0t");
let rc8b: i64 = win_host_read_loop(&mut st8, &mut pr8, &mut rep8, false, 1_000_000, 0, 0, &mut big, |_ms| (WIN_WAIT_TIMEOUT, 1_000_000), || 0, |_batch, _want| 0, || winsize_cells(110, 35));
assert!(rc8b == 1 && !rep8 && !pr8 && big[0] == b'z');
Ok(())
});
}

pub(crate) fn wt_raw_key(vk: u16, rep: u16, ch: u16, ctrl: u32) -> WinInputRecord {
WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: ((vk as u32) << 16u32) | rep as u32, d2: (ch as u32) << 16u32, d3: ctrl }
}

pub(crate) fn wt_decode_all_keys(bytes: &[u8]) -> Vec<Event> {
let mut d: Decoder = decoder();
let mut evs: Vec<Event> = Vec::new();
loop {
let ev: Event = next_event(bytes, &mut d, false);
if matches!(ev, Event::None) {
break;
}
evs.push(ev);
}
evs
}

#[test]
fn r6_win_decode_input_records_preserves_raw_alt_ctrl_tab_modifiers_while_keeping_vt_text_and_altgr() {
rt::testing::check(|| {
// 0. Left Alt+A with translated ASCII 'a' (d1=0x00410001, d2=0x00610000, d3=0x02).
// 1. Ctrl+Tab with UnicodeChar=9 (d1=0x00090001, d2=0x00090000, d3=0x08).
// 2. Ctrl+Tab with UnicodeChar=0 (d1=0x00090001, d2=0, d3=0x08).
// 3. Alt+Tab with UnicodeChar=9.
// 4. Right Alt+A with UnicodeChar=0.
// 5. Left Alt+Shift+A preserves both Alt and Shift.
// 6. Left Alt+'[' uses modifyOtherKeys so a following key cannot merge into a CSI.
// 7. AltGr (RIGHT_ALT | LEFT_CTRL = 0x09) printable '@' stays unmodified text.
// 8. AltGr printable '€' stays unmodified UTF-8 text.
// 9. LeftCtrl+RightAlt+A with UnicodeChar=0 (no composed char) stays Ctrl+Alt+a.
// 10. LeftCtrl+RightAlt+Tab (control char, not printable) stays Ctrl+Alt+Tab.
// 11. LeftCtrl+LeftAlt+A (0x0A) is not AltGr and stays Ctrl+Alt+a.
let recs: [WinInputRecord; 12] = [wt_raw_key(0x41, 1, 0x0061, 0x02), wt_raw_key(0x09, 1, 0x0009, 0x08), wt_raw_key(0x09, 1, 0x0000, 0x08), wt_raw_key(0x09, 1, 0x0009, 0x02), wt_raw_key(0x41, 1, 0x0000, 0x01), wt_raw_key(0x41, 1, 0x0041, 0x12), wt_raw_key(0xDB, 1, 0x005B, 0x02), wt_raw_key(0x51, 1, 0x0040, 0x09), wt_raw_key(0x45, 1, 0x20AC, 0x09), wt_raw_key(0x41, 1, 0x0000, 0x09), wt_raw_key(0x09, 1, 0x0009, 0x09), wt_raw_key(0x41, 1, 0x0061, 0x0A)];
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..12], 12, &mut hi, &mut out));
assert_eq!(hi, 0);
let evs: Vec<Event> = wt_decode_all_keys(&out);
assert_eq!(evs.len() as u64, 12);
assert!(evs[0] == ti_key(97, MOD_ALT));
assert!(evs[1] == ti_key(KEY_TAB, MOD_CTRL));
assert!(evs[2] == ti_key(KEY_TAB, MOD_CTRL));
assert!(evs[3] == ti_key(KEY_TAB, MOD_ALT));
assert!(evs[4] == ti_key(97, MOD_ALT));
assert!(evs[5] == (Event::Key { code: 65, mods: MOD_SHIFT | MOD_ALT, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(evs[6] == ti_key(91, MOD_ALT));
assert!(evs[7] == ti_key(64, 0));
assert!(evs[8] == ti_key(0x20AC, 0));
assert!(evs[9] == ti_key(97, MOD_CTRL | MOD_ALT));
assert!(evs[10] == ti_key(KEY_TAB, MOD_CTRL | MOD_ALT));
assert!(evs[11] == ti_key(97, MOD_CTRL | MOD_ALT));
// Already-translated VT bytes (vk == 0) and VK_PACKET (0xE7) are never double-prefixed,
// even when stale modifier bits are present; raw Ctrl+C stays 0x03; repeat prefixes each press.
let vt_recs: [WinInputRecord; 5] = [wt_raw_key(0, 1, 0x001B, 0x02), wt_raw_key(0, 1, 0x0061, 0x02), wt_raw_key(0x00E7, 1, 0x0062, 0x02), wt_raw_key(0x43, 1, 0x0003, 0x08), wt_raw_key(0x41, 2, 0x0061, 0x02)];
let mut vt_out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&vt_recs[..5], 5, &mut hi, &mut vt_out));
assert_eq!(&*rt::text::from_utf8_lossy(&vt_out), "\u{1b}ab\u{3}\u{1b}a\u{1b}a");
Ok(())
});
}

pub(crate) fn wt_stream_all_keys(bytes: &[u8], deadline: &mut u64) -> Vec<Event> {
let mut s: InputStream = input_stream();
let mut evs: Vec<Event> = Vec::new();
loop {
let ev: Event = decode(&mut s, bytes, 100);
if matches!(ev, Event::None) {
break;
}
evs.push(ev);
}
*deadline = s.deadline;
evs
}

#[test]
fn r6_win_raw_vk_escape_emits_csi_27_m_27_without_merging_and_keeps_vt_esc_verbatim() {
rt::testing::check(|| {
// Single raw VK_ESCAPE (UnicodeChar=0 and 27) emits CSI 27;1;27~ and flushes immediately.
let mut hi: u16 = 0;
let esc0_rec: [WinInputRecord; 1] = [wt_raw_key(0x1B, 1, 0, 0)];
let mut esc0_out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&esc0_rec[..1], 1, &mut hi, &mut esc0_out));
assert_eq!(&*rt::text::from_utf8_lossy(&esc0_out), "\u{1b}[27;1;27~");
let mut esc0_dl: u64 = 1;
let esc0_evs: Vec<Event> = wt_stream_all_keys(&esc0_out, &mut esc0_dl);
assert!(esc0_dl == 0 && esc0_evs.len() == 1);
assert!(esc0_evs[0] == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }));
let esc27_rec: [WinInputRecord; 1] = [wt_raw_key(0x1B, 1, 27, 0)];
let mut esc27_out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&esc27_rec[..1], 1, &mut hi, &mut esc27_out));
assert_eq!(&*rt::text::from_utf8_lossy(&esc27_out), "\u{1b}[27;1;27~");
let mut esc27_dl: u64 = 1;
let esc27_evs: Vec<Event> = wt_stream_all_keys(&esc27_out, &mut esc27_dl);
assert!(esc27_dl == 0 && esc27_evs.len() == 1);
assert!(esc27_evs[0] == ti_key(KEY_ESCAPE, 0));
// Repeated Escapes never fold into Alt+Escape; Escape + 'a' never folds into Alt+a; modifiers stay intact.
// 0..2: two separate Escape (ch=0)
// 2..4: repeated Escape (ch=0, rep=2)
// 4..6: repeated Escape (ch=27, rep=2)
// 6..8: Escape (ch=0) followed by 'a'
// 8..10: Escape (ch=27) followed by 'a'
// 10..12: Shift+Escape (ch=0, ch=27)
// 12..14: Alt+Escape (ch=0, ch=27)
// 14..16: Ctrl+Escape (ch=0, ch=27)
// 16: Shift+Alt+Escape (ch=27)
// 17: LeftCtrl+RightAlt+Escape (ch=27; control char is never AltGr text)
// 18: Shift+Ctrl+Alt+Escape (ch=0)
let recs: [WinInputRecord; 17] = [wt_raw_key(0x1B, 1, 0, 0), wt_raw_key(0x1B, 1, 0, 0), wt_raw_key(0x1B, 2, 0, 0), wt_raw_key(0x1B, 2, 27, 0), wt_raw_key(0x1B, 1, 0, 0), wt_raw_key(0x41, 1, 0x0061, 0), wt_raw_key(0x1B, 1, 27, 0), wt_raw_key(0x41, 1, 0x0061, 0), wt_raw_key(0x1B, 1, 0, 0x10), wt_raw_key(0x1B, 1, 27, 0x10), wt_raw_key(0x1B, 1, 0, 0x02), wt_raw_key(0x1B, 1, 27, 0x02), wt_raw_key(0x1B, 1, 0, 0x08), wt_raw_key(0x1B, 1, 27, 0x08), wt_raw_key(0x1B, 1, 27, 0x12), wt_raw_key(0x1B, 1, 27, 0x09), wt_raw_key(0x1B, 1, 0, 0x1A)];
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..17], 17, &mut hi, &mut out));
assert_eq!(hi, 0);
let mut dl: u64 = 1;
let evs: Vec<Event> = wt_stream_all_keys(&out, &mut dl);
assert!(dl == 0 && evs.len() == 19);
assert!(evs[0] == ti_key(KEY_ESCAPE, 0));
assert!(evs[1] == ti_key(KEY_ESCAPE, 0));
assert!(evs[2] == ti_key(KEY_ESCAPE, 0));
assert!(evs[3] == ti_key(KEY_ESCAPE, 0));
assert!(evs[4] == ti_key(KEY_ESCAPE, 0));
assert!(evs[5] == ti_key(KEY_ESCAPE, 0));
assert!(evs[6] == ti_key(KEY_ESCAPE, 0));
assert!(evs[7] == ti_key(97, 0));
assert!(evs[8] == ti_key(KEY_ESCAPE, 0));
assert!(evs[9] == ti_key(97, 0));
assert!(evs[10] == ti_key(KEY_ESCAPE, MOD_SHIFT));
assert!(evs[11] == ti_key(KEY_ESCAPE, MOD_SHIFT));
assert!(evs[12] == ti_key(KEY_ESCAPE, MOD_ALT));
assert!(evs[13] == ti_key(KEY_ESCAPE, MOD_ALT));
assert!(evs[14] == ti_key(KEY_ESCAPE, MOD_CTRL));
assert!(evs[15] == ti_key(KEY_ESCAPE, MOD_CTRL));
assert!(evs[16] == ti_key(KEY_ESCAPE, MOD_SHIFT | MOD_ALT));
assert!(evs[17] == ti_key(KEY_ESCAPE, MOD_CTRL | MOD_ALT));
assert!(evs[18] == ti_key(KEY_ESCAPE, MOD_SHIFT | MOD_CTRL | MOD_ALT));
// VT-injected (vk == 0) and VK_PACKET (0xE7) ESC bytes remain verbatim.
let vt_recs: [WinInputRecord; 4] = [wt_raw_key(0, 1, 0x001B, 0), wt_raw_key(0, 1, 0x005B, 0), wt_raw_key(0, 1, 0x0041, 0), wt_raw_key(0x00E7, 1, 0x001B, 0)];
let mut vt_out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&vt_recs[..4], 4, &mut hi, &mut vt_out));
assert_eq!(&*rt::text::from_utf8_lossy(&vt_out), "\u{1b}[A\u{1b}");
Ok(())
});
}

#[test]
fn r6_win_vk_space_preserves_shift_and_modifiers_for_unicodechar_0_and_32_while_keeping_altgr() {
rt::testing::check(|| {
let mut hi: u16 = 0;
let ss_recs: [WinInputRecord; 2] = [wt_raw_key(0x20, 1, 0, 0x10), wt_raw_key(0x20, 1, 32, 0x10)];
let mut ss_out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&ss_recs[..2], 2, &mut hi, &mut ss_out));
assert_eq!(&*rt::text::from_utf8_lossy(&ss_out), "\u{1b}[27;2;32~\u{1b}[27;2;32~");
let mut ss_dl: u64 = 1;
let ss_evs: Vec<Event> = wt_stream_all_keys(&ss_out, &mut ss_dl);
assert!(ss_dl == 0 && ss_evs.len() == 2);
assert!(ss_evs[0] == (Event::Key { code: 32, mods: MOD_SHIFT, kind: KEY_PRESS, key: 32, us_key: None }));
assert!(ss_evs[1] == (Event::Key { code: 32, mods: MOD_SHIFT, kind: KEY_PRESS, key: 32, us_key: None }));
// 0..2: unmodified
// 2..4: Shift
// 4..6: Ctrl
// 6..8: Alt
// 8..10: Shift+Ctrl
// 10..12: Shift+Alt
// 12..14: LeftCtrl+LeftAlt (not AltGr)
// 14..16: Shift+LeftCtrl+LeftAlt
// 16..18: AltGr printable Space and NBSP stay unmodified text
// 18: LeftCtrl+RightAlt+Space with ch=0 (no composed char) stays Ctrl+Alt+Space
// 19: Shift+Space with layout-shifted NBSP stays unmodified NBSP
// 20..22: VT (vk=0) and VK_PACKET (0xE7) space with stale Shift remain plain space
let recs: [WinInputRecord; 22] = [wt_raw_key(0x20, 1, 0, 0x00), wt_raw_key(0x20, 1, 32, 0x00), wt_raw_key(0x20, 1, 0, 0x10), wt_raw_key(0x20, 1, 32, 0x10), wt_raw_key(0x20, 1, 0, 0x08), wt_raw_key(0x20, 1, 32, 0x08), wt_raw_key(0x20, 1, 0, 0x02), wt_raw_key(0x20, 1, 32, 0x02), wt_raw_key(0x20, 1, 0, 0x18), wt_raw_key(0x20, 1, 32, 0x18), wt_raw_key(0x20, 1, 0, 0x12), wt_raw_key(0x20, 1, 32, 0x12), wt_raw_key(0x20, 1, 0, 0x0A), wt_raw_key(0x20, 1, 32, 0x0A), wt_raw_key(0x20, 1, 0, 0x1A), wt_raw_key(0x20, 1, 32, 0x1A), wt_raw_key(0x20, 1, 32, 0x09), wt_raw_key(0x20, 1, 0x00A0, 0x09), wt_raw_key(0x20, 1, 0, 0x09), wt_raw_key(0x20, 1, 0x00A0, 0x10), wt_raw_key(0, 1, 32, 0x10), wt_raw_key(0x00E7, 1, 32, 0x10)];
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..22], 22, &mut hi, &mut out));
assert_eq!(hi, 0);
let mut dl: u64 = 1;
let evs: Vec<Event> = wt_stream_all_keys(&out, &mut dl);
assert!(dl == 0 && evs.len() == 22);
assert!(evs[0] == ti_key(32, 0));
assert!(evs[1] == ti_key(32, 0));
assert!(evs[2] == ti_key(32, MOD_SHIFT));
assert!(evs[3] == ti_key(32, MOD_SHIFT));
assert!(evs[4] == ti_key(32, MOD_CTRL));
assert!(evs[5] == ti_key(32, MOD_CTRL));
assert!(evs[6] == ti_key(32, MOD_ALT));
assert!(evs[7] == ti_key(32, MOD_ALT));
assert!(evs[8] == ti_key(32, MOD_SHIFT | MOD_CTRL));
assert!(evs[9] == ti_key(32, MOD_SHIFT | MOD_CTRL));
assert!(evs[10] == ti_key(32, MOD_SHIFT | MOD_ALT));
assert!(evs[11] == ti_key(32, MOD_SHIFT | MOD_ALT));
assert!(evs[12] == ti_key(32, MOD_CTRL | MOD_ALT));
assert!(evs[13] == ti_key(32, MOD_CTRL | MOD_ALT));
assert!(evs[14] == ti_key(32, MOD_SHIFT | MOD_CTRL | MOD_ALT));
assert!(evs[15] == ti_key(32, MOD_SHIFT | MOD_CTRL | MOD_ALT));
assert!(evs[16] == ti_key(32, 0));
assert!(evs[17] == ti_key(0x00A0, 0));
assert!(evs[18] == ti_key(32, MOD_CTRL | MOD_ALT));
assert!(evs[19] == ti_key(0x00A0, 0));
assert!(evs[20] == ti_key(32, 0));
assert!(evs[21] == ti_key(32, 0));
Ok(())
});
}

#[test]
fn r6_win_vk_return_vk_tab_and_vk_back_preserve_shift_ctrl_and_alt_for_zero_and_control_chars() {
rt::testing::check(|| {
// 0..8: VK_RETURN (0x0D)
// 8..16: VK_TAB (0x09)
// 16..24: VK_BACK (0x08)
let recs: [WinInputRecord; 24] = [wt_raw_key(0x0D, 1, 0, 0x10), wt_raw_key(0x0D, 1, 0x000D, 0x10), wt_raw_key(0x0D, 1, 0, 0x08), wt_raw_key(0x0D, 1, 0x000D, 0x08), wt_raw_key(0x0D, 1, 0x000A, 0x08), wt_raw_key(0x0D, 1, 0, 0x02), wt_raw_key(0x0D, 1, 0x000D, 0x02), wt_raw_key(0x0D, 1, 0x000A, 0x1A), wt_raw_key(0x09, 1, 0, 0x10), wt_raw_key(0x09, 1, 0x0009, 0x10), wt_raw_key(0x09, 1, 0, 0x08), wt_raw_key(0x09, 1, 0x0009, 0x08), wt_raw_key(0x09, 1, 0, 0x02), wt_raw_key(0x09, 1, 0x0009, 0x02), wt_raw_key(0x09, 1, 0x0009, 0x12), wt_raw_key(0x09, 1, 0, 0x1A), wt_raw_key(0x08, 1, 0, 0x10), wt_raw_key(0x08, 1, 0x0008, 0x10), wt_raw_key(0x08, 1, 0, 0x08), wt_raw_key(0x08, 1, 0x0008, 0x08), wt_raw_key(0x08, 1, 0x007F, 0x08), wt_raw_key(0x08, 1, 0, 0x02), wt_raw_key(0x08, 1, 0x0008, 0x02), wt_raw_key(0x08, 1, 0x007F, 0x1A)];
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..24], 24, &mut hi, &mut out));
assert_eq!(hi, 0);
let mut dl: u64 = 1;
let evs: Vec<Event> = wt_stream_all_keys(&out, &mut dl);
assert!(dl == 0 && evs.len() == 24);
assert!(evs[0] == ti_key(KEY_ENTER, MOD_SHIFT));
assert!(evs[1] == ti_key(KEY_ENTER, MOD_SHIFT));
assert!(evs[2] == ti_key(KEY_ENTER, MOD_CTRL));
assert!(evs[3] == ti_key(KEY_ENTER, MOD_CTRL));
assert!(evs[4] == ti_key(KEY_ENTER, MOD_CTRL));
assert!(evs[5] == ti_key(KEY_ENTER, MOD_ALT));
assert!(evs[6] == ti_key(KEY_ENTER, MOD_ALT));
assert!(evs[7] == ti_key(KEY_ENTER, MOD_SHIFT | MOD_CTRL | MOD_ALT));
assert!(evs[8] == ti_key(KEY_TAB, MOD_SHIFT));
assert!(evs[9] == ti_key(KEY_TAB, MOD_SHIFT));
assert!(evs[10] == ti_key(KEY_TAB, MOD_CTRL));
assert!(evs[11] == ti_key(KEY_TAB, MOD_CTRL));
assert!(evs[12] == ti_key(KEY_TAB, MOD_ALT));
assert!(evs[13] == ti_key(KEY_TAB, MOD_ALT));
assert!(evs[14] == ti_key(KEY_TAB, MOD_SHIFT | MOD_ALT));
assert!(evs[15] == ti_key(KEY_TAB, MOD_SHIFT | MOD_CTRL | MOD_ALT));
assert!(evs[16] == ti_key(KEY_BACKSPACE, MOD_SHIFT));
assert!(evs[17] == ti_key(KEY_BACKSPACE, MOD_SHIFT));
assert!(evs[18] == ti_key(KEY_BACKSPACE, MOD_CTRL));
assert!(evs[19] == ti_key(KEY_BACKSPACE, MOD_CTRL));
assert!(evs[20] == ti_key(KEY_BACKSPACE, MOD_CTRL));
assert!(evs[21] == ti_key(KEY_BACKSPACE, MOD_ALT));
assert!(evs[22] == ti_key(KEY_BACKSPACE, MOD_ALT));
assert!(evs[23] == ti_key(KEY_BACKSPACE, MOD_SHIFT | MOD_CTRL | MOD_ALT));
Ok(())
});
}

#[test]
fn r6_win_raw_ctrl_vk_oem_4_with_unicodechar_27_does_not_emit_bare_esc_or_merge_with_following_key() {
rt::testing::check(|| {
let recs: [WinInputRecord; 2] = [wt_raw_key(0xDB, 1, 27, 0x08), wt_raw_key(0x41, 1, 97, 0)];
let mut hi: u16 = 0;
let mut out: Vec<u8> = Vec::new();
assert!(!win_decode_input_records(&recs[..2], 2, &mut hi, &mut out));
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[27;5;27~a");
let mut dl: u64 = 1;
let evs: Vec<Event> = wt_stream_all_keys(&out, &mut dl);
assert!(dl == 0 && evs.len() == 2);
assert!(evs[0] == ti_key(KEY_ESCAPE, MOD_CTRL));
assert!(evs[1] == ti_key(97, 0));
Ok(())
});
}

#[test]
fn r9_win_raw_output_mode_includes_enable_processed_output_even_from_0() {
rt::testing::check(|| {
let m: u32 = win_raw_output_mode(0);
assert_eq!((m & rt::sys::WIN_ENABLE_PROCESSED_OUTPUT), rt::sys::WIN_ENABLE_PROCESSED_OUTPUT);
assert_eq!((m & rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_PROCESSING), rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_PROCESSING);
assert_eq!((m & rt::sys::WIN_DISABLE_NEWLINE_AUTO_RETURN), rt::sys::WIN_DISABLE_NEWLINE_AUTO_RETURN);
Ok(())
});
}

pub(crate) fn wt_lock_name_eq(n: WinLockName, want: &str) -> bool {
if want.len() >= 40 {
return false;
}
let match_bytes: bool = 'find_4: { for i in 0u64..want.len() as u64 {
if n.bytes[i as usize] != want.as_bytes()[i as usize] {
break 'find_4 false;
}
}
true
 };
match_bytes && n.bytes[want.len()] == 0
}

#[test]
fn r10_win_host_enter_with_rejects_overlapping_entry_with_ebusy_and_releases_on_leave_or_error() {
rt::testing::check(|| {
assert!(wt_lock_name_eq(win_host_lock_name(0), "Local\\blood_term_host_0"));
assert!(wt_lock_name_eq(win_host_lock_name(12345), "Local\\blood_term_host_12345"));
assert!(wt_lock_name_eq(win_host_lock_name(4294967295), "Local\\blood_term_host_4294967295"));
let held = rt::Atomic::<bool>::new(false);
let owner_h = rt::Atomic::<u64>::new(0);
let next_h = rt::Atomic::<u64>::new(10);
let closes = rt::Atomic::<u64>::new(0);
let mut a: WinConsoleState = win_console_empty();
let mut b: WinConsoleState = win_console_empty();
let mut c: WinConsoleState = win_console_empty();
let mut d: WinConsoleState = win_console_empty();
// 1. Open A succeeds and claims the lock.
let rc_a: i32 = win_host_enter_with(&mut a, || {
let h: u64 = next_h.fetch_add(1, rt::sync::Ordering::SeqCst);
let (_, won): (bool, bool) = held.compare_exchange(false, true, rt::sync::Ordering::SeqCst, rt::sync::Ordering::SeqCst);
if won {
owner_h.store(h, rt::sync::Ordering::SeqCst);
(h, 0)
} else {
(h, WIN_ERROR_ALREADY_EXISTS)
}
}, |h| {
let _ = closes.fetch_add(1, rt::sync::Ordering::SeqCst);
if owner_h.load(rt::sync::Ordering::SeqCst) == h {
owner_h.store(0, rt::sync::Ordering::SeqCst);
held.store(false, rt::sync::Ordering::SeqCst);
}
1
}, |_s| 0);
assert!(rc_a == 0 && a.owner_lock == 10 && held.load(rt::sync::Ordering::SeqCst));
// 2. Overlapping open B returns -EBUSY, closes duplicate handle 11, and keeps A's lock live.
let rc_b: i32 = win_host_enter_with(&mut b, || {
let h: u64 = next_h.fetch_add(1, rt::sync::Ordering::SeqCst);
let (_, won): (bool, bool) = held.compare_exchange(false, true, rt::sync::Ordering::SeqCst, rt::sync::Ordering::SeqCst);
if won {
owner_h.store(h, rt::sync::Ordering::SeqCst);
(h, 0)
} else {
(h, WIN_ERROR_ALREADY_EXISTS)
}
}, |h| {
let _ = closes.fetch_add(1, rt::sync::Ordering::SeqCst);
if owner_h.load(rt::sync::Ordering::SeqCst) == h {
owner_h.store(0, rt::sync::Ordering::SeqCst);
held.store(false, rt::sync::Ordering::SeqCst);
}
1
}, |_s| 0);
assert!(rc_b == -libc::EBUSY && b.owner_lock == 0 && closes.load(rt::sync::Ordering::SeqCst) == 1 && held.load(rt::sync::Ordering::SeqCst));
// 3. Releasing A clears owner_lock; open C with failing body returns error and releases lock.
let a_h: u64 = a.owner_lock;
a.owner_lock = 0;
owner_h.store(0, rt::sync::Ordering::SeqCst);
held.store(false, rt::sync::Ordering::SeqCst);
assert_eq!(a_h, 10);
let rc_c: i32 = win_host_enter_with(&mut c, || {
let h: u64 = next_h.fetch_add(1, rt::sync::Ordering::SeqCst);
let (_, won): (bool, bool) = held.compare_exchange(false, true, rt::sync::Ordering::SeqCst, rt::sync::Ordering::SeqCst);
if won {
owner_h.store(h, rt::sync::Ordering::SeqCst);
(h, 0)
} else {
(h, WIN_ERROR_ALREADY_EXISTS)
}
}, |h| {
let _ = closes.fetch_add(1, rt::sync::Ordering::SeqCst);
if owner_h.load(rt::sync::Ordering::SeqCst) == h {
owner_h.store(0, rt::sync::Ordering::SeqCst);
held.store(false, rt::sync::Ordering::SeqCst);
}
1
}, |_s| -ENOTTY);
assert!(rc_c == -ENOTTY && c.owner_lock == 0 && !held.load(rt::sync::Ordering::SeqCst) && closes.load(rt::sync::Ordering::SeqCst) == 2);
// 4. Body that already called win_host_leave (clearing owner_lock) must not double-close.
let rc_c2: i32 = win_host_enter_with(&mut c, || {
let h: u64 = next_h.fetch_add(1, rt::sync::Ordering::SeqCst);
let (_, won): (bool, bool) = held.compare_exchange(false, true, rt::sync::Ordering::SeqCst, rt::sync::Ordering::SeqCst);
if won {
owner_h.store(h, rt::sync::Ordering::SeqCst);
(h, 0)
} else {
(h, WIN_ERROR_ALREADY_EXISTS)
}
}, |_h| {
let _ = closes.fetch_add(1, rt::sync::Ordering::SeqCst);
1
}, |s| {
s.owner_lock = 0;
owner_h.store(0, rt::sync::Ordering::SeqCst);
held.store(false, rt::sync::Ordering::SeqCst);
-libc::EIO
});
assert!(rc_c2 == -libc::EIO && c.owner_lock == 0 && closes.load(rt::sync::Ordering::SeqCst) == 2);
// 5. Open D succeeds once lock is free.
let rc_d: i32 = win_host_enter_with(&mut d, || {
let h: u64 = next_h.fetch_add(1, rt::sync::Ordering::SeqCst);
let (_, won): (bool, bool) = held.compare_exchange(false, true, rt::sync::Ordering::SeqCst, rt::sync::Ordering::SeqCst);
if won {
owner_h.store(h, rt::sync::Ordering::SeqCst);
(h, 0)
} else {
(h, WIN_ERROR_ALREADY_EXISTS)
}
}, |_h| 1, |_s| 0);
assert!(rc_d == 0 && d.owner_lock == 14);
Ok(())
});
}

#[test]
fn r11_r2_win_host_set_prop_with_delegates_first_set_to_step_guards_updates_and_compensates_on_preemption() {
rt::testing::check(|| {
let mut st: WinConsoleState = win_console_empty();
st.armed = true;
let steps = rt::Atomic::<u64>::new(0);
let begins = rt::Atomic::<u64>::new(0);
let writes = rt::Atomic::<u64>::new(0);
let ends = rt::Atomic::<u64>::new(0);
let comps = rt::Atomic::<u64>::new(0);
// 1. First property set (record_off=true, has_off=true) goes through step_fn once (no begin/end duplication).
let ok1: bool = win_host_set_prop_with(&mut st, true, true, |_s| {
let _ = steps.fetch_add(1, rt::sync::Ordering::SeqCst);
true
}, || {
let _ = begins.fetch_add(1, rt::sync::Ordering::SeqCst);
0
}, |_s| {
let _ = writes.fetch_add(1, rt::sync::Ordering::SeqCst);
true
}, || {
let _ = ends.fetch_add(1, rt::sync::Ordering::SeqCst);
0
}, |_s| {
let _ = comps.fetch_add(1, rt::sync::Ordering::SeqCst);
});
assert!(ok1 && steps.load(rt::sync::Ordering::SeqCst) == 1 && begins.load(rt::sync::Ordering::SeqCst) == 0);
// 2. Subsequent update (record_off=false) does NOT call step_fn, brackets write with begin/end.
let ok2: bool = win_host_set_prop_with(&mut st, false, true, |_s| {
let _ = steps.fetch_add(1, rt::sync::Ordering::SeqCst);
true
}, || {
let _ = begins.fetch_add(1, rt::sync::Ordering::SeqCst);
0
}, |_s| {
let _ = writes.fetch_add(1, rt::sync::Ordering::SeqCst);
true
}, || {
let _ = ends.fetch_add(1, rt::sync::Ordering::SeqCst);
0
}, |_s| {
let _ = comps.fetch_add(1, rt::sync::Ordering::SeqCst);
});
assert!(ok2 && steps.load(rt::sync::Ordering::SeqCst) == 1 && begins.load(rt::sync::Ordering::SeqCst) == 1 && writes.load(rt::sync::Ordering::SeqCst) == 1 && ends.load(rt::sync::Ordering::SeqCst) == 1 && comps.load(rt::sync::Ordering::SeqCst) == 0);
// 3. Preempted update (end_op != 0) runs compensating off and returns false.
let ok3: bool = win_host_set_prop_with(&mut st, false, true, |_s| true, || {
let _ = begins.fetch_add(1, rt::sync::Ordering::SeqCst);
0
}, |_s| {
let _ = writes.fetch_add(1, rt::sync::Ordering::SeqCst);
true
}, || {
let _ = ends.fetch_add(1, rt::sync::Ordering::SeqCst);
3
}, |_s| {
let _ = comps.fetch_add(1, rt::sync::Ordering::SeqCst);
});
assert!(!ok3 && writes.load(rt::sync::Ordering::SeqCst) == 2 && comps.load(rt::sync::Ordering::SeqCst) == 1);
// 4. begin_op failure skips write and compensating off.
let ok4: bool = win_host_set_prop_with(&mut st, false, true, |_s| true, || 3, |_s| {
let _ = writes.fetch_add(1, rt::sync::Ordering::SeqCst);
true
}, || {
let _ = ends.fetch_add(1, rt::sync::Ordering::SeqCst);
0
}, |_s| {
let _ = comps.fetch_add(1, rt::sync::Ordering::SeqCst);
});
assert!(!ok4 && writes.load(rt::sync::Ordering::SeqCst) == 2 && comps.load(rt::sync::Ordering::SeqCst) == 1);
Ok(())
});
}
