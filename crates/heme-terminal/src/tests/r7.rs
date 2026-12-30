//! `pkg/terminal/r7_tests.blood`.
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

pub(crate) fn r7_decode(s: &mut InputStream, buf: &Bytes, now: u64) -> Event {
decode(s, buf, now)
}

pub(crate) fn r7_decode_report(s: &mut InputStream, buf: &Bytes, now: u64) -> Event {
decode_host_report(s, buf, now)
}

pub(crate) fn r7_keys_report(u: &mut Screen, h: &mut Host) {
h.last_read_synthetic = true;
u.keys_from_host(h);
h.last_read_synthetic = false;
}

pub(crate) fn r7_reset_host_frame(h: &mut Host) {
h.frame_stream = input_stream();
h.frame_buf.clear();
}

pub(crate) fn r7_set_host_deadline(h: &mut Host, dl: u64) {
h.frame_stream.deadline = dl;
let mut d: Decoder = h.frame_stream.cursor;
if d.key_hold_due != 0 {
d.key_hold_due = dl;
}
d.mode = match d.mode {
InputMode::Key => InputMode::Key,
InputMode::Paste { body, deadline: _, seen } => InputMode::Paste { body, deadline: dl, seen },
InputMode::String { kind, deadline: _ } => InputMode::String { kind, deadline: dl },
InputMode::CsiDrain(_) => InputMode::CsiDrain(dl),
};
h.frame_stream.cursor = d;
}

pub(crate) fn r7_host_is_osc(h: &Host) -> bool {
match h.frame_stream.cursor.mode {
InputMode::String { kind, deadline: _ } => kind == ReplyKind::Foreground || kind == ReplyKind::Background || kind == ReplyKind::Palette || kind == ReplyKind::UnknownOsc,
_ => false,
}
}

pub(crate) fn r7_host_is_st(h: &Host) -> bool {
match h.frame_stream.cursor.mode {
InputMode::String { kind, deadline: _ } => !(kind == ReplyKind::Foreground || kind == ReplyKind::Background || kind == ReplyKind::Palette || kind == ReplyKind::UnknownOsc),
_ => false,
}
}

pub(crate) fn r7_host_is_idle(h: &Host) -> bool {
matches!(h.frame_stream.cursor.mode, InputMode::Key) && h.frame_buf.is_empty() && h.frame_stream.cursor.saved_len == 0
}

pub(crate) fn r7_paste_eq(buf: &Bytes, ev: Event, want: &[u8]) -> bool {
match ev {
Event::Paste(span) => {
let off: u64 = span.off as u64;
let end: u64 = off + span.len as u64;
end <= buf.len() as u64 && &buf[off as usize..end as usize] == want
},
_ => false,
}
}

pub(crate) fn r7_define(e: &mut Encoder, colors: &Vec<u32>) -> u64 {
let mut b: Vec<u32> = vec![0; colors.len()];
for i in 0..colors.len() as u64 {
b[i as usize] = colors[i as usize];
}
palette_define(e, &b[..b.len()])
}

pub(crate) fn r7_bytes_str(b: &Bytes) -> Str {
rt::text::from_utf8_lossy(b)
}

pub(crate) fn r7_count_sub(hay: &str, needle: &str) -> u64 {
let hlen: u64 = hay.len() as u64;
let nlen: u64 = needle.len() as u64;
if nlen == 0 || nlen > hlen {
return 0;
}
let mut hits: u64 = 0;
let mut i: u64 = 0;
while i + nlen <= hlen {
let mut matched: bool = true;
for j in 0u64..nlen {
if hay.as_bytes()[(i + j) as usize] != needle.as_bytes()[j as usize] {
matched = false;
break;
}
}
if matched {
hits = hits + 1;
i = i + nlen;
} else {
i = i + 1;
}
}
hits
}

pub(crate) fn r7_close_fd(fd: i32) {
if fd >= 0 {
let _ = match 'try_4: {
match rt::os::close(rt::os::from_raw(fd)) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
}

pub(crate) fn r7_win_raw_key(vk: u16, rep: u16, ch: u16, ctrl: u32) -> WinInputRecord {
WinInputRecord { event_type: rt::sys::WIN_KEY_EVENT, pad: 0, d0: 1, d1: ((vk as u32) << 16u32) | rep as u32, d2: (ch as u32) << 16u32, d3: ctrl }
}

#[test]
fn r7_key_before_split_paste_string_or_csidrain_updates_inputstream_deadline_without_extending_key_esc_timer() {
rt::testing::check(|| {
// 1. Key before split bracketed paste replaces the 25 ms ESC timer with PASTE_TIMEOUT_NS.
let mut s1: InputStream = input_stream();
let mut b1: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut b1, "a\u{1b}[200~abc".as_bytes());
let e1a: Event = r7_decode(&mut s1, &b1, 100);
let dl1a: u64 = s1.wait_deadline(0);
let e1b: Event = r7_decode(&mut s1, &b1, 100);
let dl1b: u64 = s1.wait_deadline(0);
let e1_esc: Event = r7_decode(&mut s1, &b1, 100 + ESC_TIMEOUT_NS);
let still_paste: bool = matches!(s1.cursor.mode, InputMode::Paste { .. }) && s1.wait_deadline(0) == 100 + PASTE_TIMEOUT_NS;
rt::push_bytes(&mut b1, "def\u{1b}[201~".as_bytes());
let e1_done: Event = r7_decode(&mut s1, &b1, 100 + ESC_TIMEOUT_NS + 5_000_000);
let paste_ok: bool = r7_paste_eq(&b1, e1_done, b"abcdef") && matches!(s1.cursor.mode, InputMode::Key) && s1.deadline == 0;
assert!(e1a == ti_typed(b'a' as u32, 0));
assert_eq!(dl1a, 100 + ESC_TIMEOUT_NS);
assert!(matches!(e1b, Event::None));
assert_eq!(dl1b, 100 + PASTE_TIMEOUT_NS);
assert!(matches!(e1_esc, Event::None));
assert!(still_paste);
assert!(paste_ok);
// 2. Key before split OSC string replaces the 25 ms ESC timer with REPLY_TIMEOUT_NS.
let mut s2: InputStream = input_stream();
let mut b2: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut b2, "a\u{1b}]11;rgb:aa/".as_bytes());
let e2a: Event = r7_decode(&mut s2, &b2, 100);
let e2b: Event = r7_decode(&mut s2, &b2, 100);
let dl2b: u64 = s2.wait_deadline(0);
let e2_esc: Event = r7_decode(&mut s2, &b2, 100 + ESC_TIMEOUT_NS);
let still_str: bool = matches!(s2.cursor.mode, InputMode::String { .. }) && s2.wait_deadline(0) == 100 + REPLY_TIMEOUT_NS;
assert!(e2a == ti_typed(b'a' as u32, 0));
assert!(matches!(e2b, Event::None));
assert_eq!(dl2b, 100 + REPLY_TIMEOUT_NS);
assert!(matches!(e2_esc, Event::None));
assert!(still_str);
// 3. Key before overlong CSI entering CsiDrain replaces the 25 ms ESC timer with REPLY_TIMEOUT_NS.
let mut s3: InputStream = input_stream();
let mut b3: Bytes = Bytes::with_capacity(280);
rt::push_bytes(&mut b3, "a\u{1b}[".as_bytes());
for _i in 0u64..260 {
rt::push_byte(&mut b3, b'9');
}
let e3a: Event = r7_decode(&mut s3, &b3, 100);
let e3b: Event = r7_decode(&mut s3, &b3, 100);
assert!(e3a == ti_typed(b'a' as u32, 0));
assert!(matches!(e3b, Event::None));
assert!(matches!(s3.cursor.mode, InputMode::CsiDrain(_)));
assert_eq!(s3.wait_deadline(0), 100 + REPLY_TIMEOUT_NS);
// 4. Staying in Key mode on a short prefix with unchanged length preserves the ESC timer.
let mut s4: InputStream = input_stream();
let mut b4: Bytes = Bytes::with_capacity(16);
rt::push_bytes(&mut b4, "a\u{1b}[".as_bytes());
let e4a: Event = r7_decode(&mut s4, &b4, 100);
let e4b: Event = r7_decode(&mut s4, &b4, 10_000_100);
assert!(e4a == ti_typed(b'a' as u32, 0));
assert!(matches!(e4b, Event::None));
assert!(matches!(s4.cursor.mode, InputMode::Key));
assert_eq!(s4.wait_deadline(0), 100 + ESC_TIMEOUT_NS);
Ok(())
});
}

#[test]
fn r7_kitty_associated_text_preserves_all_scalars_up_to_ti_csi_max_without_truncating_at_32() {
rt::testing::check(|| {
assert_eq!(TI_TEXT_MAX, TI_CSI_MAX / 2);
assert_eq!(TI_TEXT_MAX, 128);
// 1. Exact reproducer: ESC[0;; + 34 copies of 97 separated by ':' + u (107 bytes < 256).
let mut b1: Bytes = Bytes::with_capacity(128);
rt::push_bytes(&mut b1, "\u{1b}[0;;".as_bytes());
for i in 0u64..34 {
if i > 0 {
rt::push_byte(&mut b1, b':');
}
rt::push_bytes(&mut b1, "97".as_bytes());
}
rt::push_byte(&mut b1, b'u');
assert_eq!(b1.len() as u64, 107);
let mut d1: Decoder = decoder();
let mut count1: u64 = 0;
let mut all_a1: bool = true;
loop {
let ev: Event = next_event_at(&b1, &mut d1, false, 10);
if matches!(ev, Event::None) {
break;
}
if !ev.types(b'a' as u32) {
all_a1 = false;
}
count1 = count1 + 1;
}
assert_eq!(count1, 34);
assert!(all_a1);
// 2. Maximum 2-digit scalar run fitting inside TI_CSI_MAX: 83 copies of 97 (254 bytes <= 256) + 'z'.
let mut b2: Bytes = Bytes::with_capacity(264);
rt::push_bytes(&mut b2, "\u{1b}[0;;".as_bytes());
for i in 0u64..83 {
if i > 0 {
rt::push_byte(&mut b2, b':');
}
rt::push_bytes(&mut b2, "97".as_bytes());
}
rt::push_bytes(&mut b2, "uz".as_bytes());
assert_eq!(b2.len() as u64, 255);
let mut d2: Decoder = decoder();
let mut count2: u64 = 0;
let mut all_a2: bool = true;
let mut saw_z: bool = false;
loop {
let ev: Event = next_event_at(&b2, &mut d2, false, 10);
if matches!(ev, Event::None) {
break;
}
if count2 < 83 {
if !ev.types(b'a' as u32) {
all_a2 = false;
}
} else if count2 == 83 && ev == ti_typed(b'z' as u32, 0) {
saw_z = true;
}
count2 = count2 + 1;
}
assert_eq!(count2, 84);
assert!(all_a2);
assert!(saw_z);
Ok(())
});
}

#[test]
fn r7_invalid_linux_f_key_suffix_leaves_control_esc_and_del_unread() {
rt::testing::check(|| {
// 1. ESC[[ followed by Ctrl-C and 'x'.
let mut d1: Decoder = decoder();
let p1: [u8; 5] = *b"\x1b[[\x03x";
assert!(next_event_at(&p1[..5], &mut d1, false, 1) == Event::Unknown(ti_span(0, 3)));
assert!(next_event_at(&p1[..5], &mut d1, false, 1) == ti_key(b'c' as u32, MOD_CTRL));
assert!(next_event_at(&p1[..5], &mut d1, false, 1) == ti_typed(b'x' as u32, 0));
// 2. ESC[[ followed by ESC[A (Up).
let mut d2: Decoder = decoder();
let p2: [u8; 6] = *b"\x1b[[\x1b[A";
assert!(next_event_at(&p2[..6], &mut d2, false, 1) == Event::Unknown(ti_span(0, 3)));
assert!(next_event_at(&p2[..6], &mut d2, false, 1) == ti_key(KEY_UP, 0));
// 3. ESC[[ followed by DEL (0x7f).
let mut d3: Decoder = decoder();
let p3: [u8; 4] = *b"\x1b[[\x7f";
assert!(next_event_at(&p3[..4], &mut d3, false, 1) == Event::Unknown(ti_span(0, 3)));
assert!(next_event_at(&p3[..4], &mut d3, false, 1) == ti_key(KEY_BACKSPACE, 0));
// 4. Non-control invalid suffix 'F' stays consumed as a 4-byte Unknown so it does not leak.
let mut d4: Decoder = decoder();
let p4: [u8; 5] = *b"\x1b[[Fz";
assert!(next_event_at(&p4[..5], &mut d4, false, 1) == Event::Unknown(ti_span(0, 4)));
assert!(next_event_at(&p4[..5], &mut d4, false, 1) == ti_typed(b'z' as u32, 0));
// 5. Valid Linux F1..F5 still decode intact.
let mut d5: Decoder = decoder();
let p5: [u8; 8] = *b"\x1b[[A\x1b[[E";
assert!(next_event_at(&p5[..8], &mut d5, false, 1) == ti_key(KEY_F1, 0));
assert!(next_event_at(&p5[..8], &mut d5, false, 1) == ti_key(KEY_F1 + 4, 0));
Ok(())
});
}

#[test]
fn r7_malformed_short_utf_8_prefix_rejects_only_lead_byte_without_swallowing_ctrl_c_or_esc() {
rt::testing::check(|| {
// 1. E2 03 at final=false and final=true preserves Ctrl-C.
let p1: [u8; 2] = [0xe2, 0x03];
let mut d1f: Decoder = decoder();
assert!(next_event_at(&p1[..2], &mut d1f, false, 1) == Event::Unknown(ti_span(0, 1)));
assert!(next_event_at(&p1[..2], &mut d1f, false, 1) == ti_key(b'c' as u32, MOD_CTRL));
let mut d1t: Decoder = decoder();
assert!(next_event_at(&p1[..2], &mut d1t, true, 1) == Event::Unknown(ti_span(0, 1)));
assert!(next_event_at(&p1[..2], &mut d1t, true, 1) == ti_key(b'c' as u32, MOD_CTRL));
// 2. E2 1B at final=true preserves ESC.
let p2: [u8; 2] = [0xe2, 0x1b];
let mut d2: Decoder = decoder();
assert!(next_event_at(&p2[..2], &mut d2, true, 1) == Event::Unknown(ti_span(0, 1)));
assert!(next_event_at(&p2[..2], &mut d2, true, 1) == ti_key(KEY_ESCAPE, 0));
// 3. RFC 3629 invalid first-continuation prefixes emit 1-byte Unknown immediately at final=false.
let over3: [u8; 2] = [0xe0, 0x80];
let mut d3: Decoder = decoder();
assert!(next_event_at(&over3[..2], &mut d3, false, 1) == Event::Unknown(ti_span(0, 1)));
let surr: [u8; 2] = [0xed, 0xa0];
let mut d4: Decoder = decoder();
assert!(next_event_at(&surr[..2], &mut d4, false, 1) == Event::Unknown(ti_span(0, 1)));
let over4: [u8; 2] = [0xf0, 0x8f];
let mut d5: Decoder = decoder();
assert!(next_event_at(&over4[..2], &mut d5, false, 1) == Event::Unknown(ti_span(0, 1)));
let hi4: [u8; 2] = [0xf4, 0x90];
let mut d6: Decoder = decoder();
assert!(next_event_at(&hi4[..2], &mut d6, false, 1) == Event::Unknown(ti_span(0, 1)));
// 4. 4-byte lead with valid byte 1 and Ctrl-C at byte 2 yields 1-byte Unknowns then Ctrl-C.
let p7: [u8; 3] = [0xf0, 0x9f, 0x03];
let mut d7: Decoder = decoder();
assert!(next_event_at(&p7[..3], &mut d7, true, 1) == Event::Unknown(ti_span(0, 1)));
assert!(next_event_at(&p7[..3], &mut d7, true, 1) == Event::Unknown(ti_span(1, 2)));
assert!(next_event_at(&p7[..3], &mut d7, true, 1) == ti_key(b'c' as u32, MOD_CTRL));
// 5. Valid truncated 3-byte prefix still waits at final=false and consumes both at final=true.
let ok_cut: [u8; 2] = [0xe6, 0x9d];
let mut d8: Decoder = decoder();
assert!(matches!(next_event_at(&ok_cut[..2], &mut d8, false, 1), Event::None));
assert!(next_event_at(&ok_cut[..2], &mut d8, true, 1) == Event::Unknown(ti_span(0, 2)));
Ok(())
});
}

#[test]
fn r7_host_defers_synthetic_resize_and_resume_during_open_control_strings_and_csidrain_until_close_or_timeout() {
rt::testing::check(|| {
let state_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
// 1. Split OSC reply defers with REPLY_TIMEOUT_NS cap when resize/resume pending, closes on ST/BEL/ETX.
host_note_input_bytes_at(&mut h, b"\x1b]11;rgb:aa/", 100, false);
let osc_open: bool = host_defer_report(&h) && !host_in_paste(&h) && host_effective_deadline(&h, 0) == 0;
h.pending_resize = true;
let osc_cap: u64 = 100 + REPLY_TIMEOUT_NS;
let osc_dl_ok: bool = host_effective_deadline(&h, 0) == osc_cap && host_effective_deadline(&h, 50) == 50;
h.pending_resize = false;
h.pending_resume = true;
let osc_res_dl: bool = host_effective_deadline(&h, 0) == osc_cap;
h.pending_resume = false;
// ESC[200~ inside an OSC string must not enter paste mode.
host_note_input_bytes_at(&mut h, b"\x1b[200~", 105, false);
let no_nested_paste: bool = !host_in_paste(&h) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"bb/cc\x1b\\", 110, false);
let osc_st_closed: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b]0;title", 200, false);
let osc_bel_open: bool = host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x07", 205, false);
let osc_bel_closed: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b]11;rgb:aa/", 300, false);
host_note_input_bytes_at(&mut h, b"\x03", 305, false);
let osc_etx_closed: bool = !host_defer_report(&h);
// 2. Unterminated OSC expires at REPLY_TIMEOUT_NS (not 1 ns before).
host_note_input_bytes_at(&mut h, b"\x1b]11;rgb:aa/", 400, false);
host_expire_framing_at(&mut h, 400 + REPLY_TIMEOUT_NS - 1);
let osc_before_exp: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, 400 + REPLY_TIMEOUT_NS);
let osc_after_exp: bool = !host_defer_report(&h);
// 3. DCS/APC/PM/SOS defer; BEL does not close DCS; ST closes each.
host_note_input_bytes_at(&mut h, b"\x1bP>|foo\x07", 500, false);
let dcs_open: bool = host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b\\", 501, false);
let dcs_closed: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b_Gok", 510, false);
let apc_open: bool = host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b\\", 511, false);
host_note_input_bytes_at(&mut h, b"\x1b^pm", 520, false);
let pm_open: bool = host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b\\", 521, false);
host_note_input_bytes_at(&mut h, b"\x1bXsos", 530, false);
let sos_open: bool = host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b\\", 531, false);
let st_all_closed: bool = !host_defer_report(&h);
// 4. Bare 2-byte ESC] defers briefly (ESC_TIMEOUT_NS); ESC] ESC\ closes; ESC] ESC[200~ opens paste.
host_note_input_bytes_at(&mut h, b"\x1b]", 600, false);
let pend_open: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, 600 + ESC_TIMEOUT_NS);
let pend_exp: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b]\x1b\\", 700, false);
let empty_osc_closed: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b]\x1b[200~", 800, false);
let alt_then_paste: bool = host_in_paste(&h) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b[201~", 801, false);
let paste_closed: bool = !host_in_paste(&h) && !host_defer_report(&h);
// 5. Overlong CSI (> TI_CSI_MAX = 256 bytes) enters CsiDrain, defers, and closes on final byte or expiry.
let mut csi: Bytes = Bytes::with_capacity(260);
rt::push_bytes(&mut csi, "\u{1b}[".as_bytes());
for _i in 0u64..254 {
rt::push_byte(&mut csi, b'9');
}
host_note_input_bytes_at(&mut h, &csi, 900, false);
let csi_256_not_drain: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_frame_deadline(&h) == 900 + REPLY_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"9", 900, false);
let csi_257_drain: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::CsiDrain(_));
host_note_input_bytes_at(&mut h, b"m", 901, false);
let csi_drain_closed: bool = !host_defer_report(&h);
// Interrupted CsiDrain followed by OSC transitions cleanly into OSC deferral.
host_note_input_bytes_at(&mut h, &csi, 1000, false);
host_note_input_bytes_at(&mut h, b"9\x1b]11;rgb:aa/", 1000, false);
let drain_to_osc: bool = host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x07", 1001, false);
let drain_osc_closed: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
osc_open && osc_dl_ok && osc_res_dl && no_nested_paste && osc_st_closed && osc_bel_open && osc_bel_closed && osc_etx_closed && osc_before_exp && osc_after_exp && dcs_open && dcs_closed && apc_open && pm_open && sos_open && st_all_closed && pend_open && pend_exp && empty_osc_closed && alt_then_paste && paste_closed && csi_256_not_drain && csi_257_drain && csi_drain_closed && drain_to_osc && drain_osc_closed
};
assert!(state_ok);
let pipe_ok: bool = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_11: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let res: bool = if !made {
false
} else {
let mut h: Host = host_from_fds(fds.read, -1);
let mut buf: [u8; 64] = [0u8; 64];
let w1: bool = match 'try_12: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b]11;rgb:aa/") { Ok(v) => v, Err(e) => break 'try_12 Err(e) }) == 12)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n1: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
h.pending_resume = true;
let n_def: i64 = { let deadline = h.now() + 2_000_000; h.read(deadline, &mut buf) };
let deferred: bool = w1 && n1 == 12 && n_def == 0 && host_defer_report(&h) && h.pending_resume;
let w2: bool = match 'try_13: {
Ok((match rt::host::os::libc::write(fds.write, b"bb/cc\x1b\\") { Ok(v) => v, Err(e) => break 'try_13 Err(e) }) == 7)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n2: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let tail_ok: bool = w2 && n2 == 7 && !host_defer_report(&h);
let n3: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let resume_ok: bool = n3 >= 6 && &buf[..6] == b"\x1b[=49;" && !h.pending_resume;
// Expired unterminated OSC releases pending resize on the next read.
let w3: bool = match 'try_14: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b]11;rgb:cc/") { Ok(v) => v, Err(e) => break 'try_14 Err(e) }) == 12)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n4: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
h.pending_resize = true;
r7_set_host_deadline(&mut h, 1);
let n5: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let exp_ok: bool = w3 && n4 == 12 && n5 >= 6 && &buf[..6] == b"\x1b[=48;" && !h.pending_resize && !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
deferred && tail_ok && resume_ok && exp_ok
};
r7_close_fd(fds.read);
r7_close_fd(fds.write);
res
}
};
assert!(pipe_ok);
Ok(())
});
}

#[test]
fn r7_palette_heard_refuses_to_confirm_an_unsent_palette_once_sends_are_tracked() {
rt::testing::check(|| {
// 1. Direct encoder-only callers (no Host.set_palette / palette_note_sent, pal_gen == 0) still confirm.
let mut ed: Encoder = new_encoder(false);
ed.depth = ColorDepth::C256;
let _ = r7_define(&mut ed, &vec![0xff0000]);
assert!(ed.pal_gen == 0 && ed.pal_wait.is_empty() && !ed.pal_sent);
palette_heard(&mut ed, Event::Palette { slot: 16, rgb: 0xff0000 });
assert!(ed.pal_on && ed.pal_pending_to == 0 && td_color_nearest(&mut ed, 0xff0000, false) == 16);
// 2. Send and confirm [red, blue], draining pal_wait; a duplicate reply must not re-dirty or confirm [green, blue].
let mut ec: Encoder = new_encoder(false);
ec.depth = ColorDepth::C256;
let _ = r7_define(&mut ec, &vec![0xff0000, 0x0000ff]);
ec.pal_sent = true;
palette_note_sent(&mut ec);
assert!(ec.pal_gen == 1 && ec.pal_wait.len() == 1 && ec.pal_pending_to == 18);
palette_heard(&mut ec, Event::Palette { slot: 17, rgb: 0x0000ff });
assert!(ec.pal_on && ec.pal_wait.is_empty() && ec.pal_pending_to == 0);
ec.pal_dirty = false;
ec.pen_known = true;
palette_heard(&mut ec, Event::Palette { slot: 17, rgb: 0x0000ff });
assert!(ec.pal_on && !ec.pal_dirty && ec.pen_known);
let _ = r7_define(&mut ec, &vec![0x00ff00, 0x0000ff]);
assert!(ec.pal_wait.is_empty() && !ec.pal_sent && !ec.pal_on && ec.pal_pending_to == 18);
palette_heard(&mut ec, Event::Palette { slot: 17, rgb: 0x0000ff });
assert!(!ec.pal_on && ec.pal_pending_to == 18);
assert_eq!(td_color_nearest(&mut ec, 0x00ff00, false), 46);
// 3. Queueing the replacement send lets the matching reply confirm and sync C256 quantization.
ec.pal_sent = true;
palette_note_sent(&mut ec);
assert_eq!(ec.pal_wait.len() as u64, 1);
palette_heard(&mut ec, Event::Palette { slot: 17, rgb: 0x0000ff });
assert!(ec.pal_on && ec.pal_wait.is_empty() && ec.pal_pending_to == 0);
assert_eq!(td_color_nearest(&mut ec, 0x00ff00, false), 16);
// 4. End-to-end Host.set_palette: duplicate tail reply is rejected after confirm and after retire.
let pipe_ok: bool = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_15: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = made && (match 'try_16: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let mut eh: Encoder = new_encoder(false);
eh.depth = ColorDepth::C256;
let _ = r7_define(&mut eh, &vec![0xff0000, 0x0000ff]);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let s1: bool = h.set_palette(&mut eh);
let _ = ot_read_avail(fds.read);
palette_heard(&mut eh, Event::Palette { slot: 17, rgb: 0x0000ff });
let c1: bool = s1 && eh.pal_on && eh.pal_wait.is_empty() && eh.pal_gen == 1;
let _ = r7_define(&mut eh, &vec![0x00ff00, 0x0000ff]);
palette_heard(&mut eh, Event::Palette { slot: 17, rgb: 0x0000ff });
let rej_dup: bool = !eh.pal_on && eh.pal_pending_to == 18 && td_color_nearest(&mut eh, 0x00ff00, false) == 46;
let empty: Vec<u32> = Vec::new();
let _ = palette_define(&mut eh, &empty[..0]);
let ret: bool = h.set_palette(&mut eh);
let _ = ot_read_avail(fds.read);
let _ = r7_define(&mut eh, &vec![0x0000ff]);
palette_heard(&mut eh, Event::Palette { slot: 16, rgb: 0x0000ff });
let rej_ret: bool = ret && eh.pal_gen == 2 && !eh.pal_on && eh.pal_pending_to == 17;
let s2: bool = h.set_palette(&mut eh);
let _ = ot_read_avail(fds.read);
palette_heard(&mut eh, Event::Palette { slot: 16, rgb: 0x0000ff });
let c2: bool = s2 && eh.pal_on && eh.pal_wait.is_empty() && eh.pal_pending_to == 0 && td_color_nearest(&mut eh, 0x0000ff, false) == 16;
let _ = Host::close(h);
let _ = ot_read_avail(fds.read);
c1 && rej_dup && rej_ret && c2
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
res
}
};
assert!(pipe_ok);
Ok(())
});
}

#[test]
fn r7_inline_area_repaints_unchanged_retained_cells_and_stays_balanced_under_sync() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 2);
let mut e: Encoder = new_encoder(true);
encoder_inline(&mut e);
let _ = put_str(&mut g, 0, 0, "Hello!", default_style());
let _ = put_str(&mut g, 0, 1, "World!", default_style());
let mut out: Bytes = Bytes::with_capacity(256);
let n1: u64 = diff(&mut g, &mut e, &mut out);
assert!(n1 > 0);
// Diff the unchanged grid after inline_area(2): ED must be followed by repainted retained text.
out.clear();
inline_area(&mut e, 2);
let n2: u64 = diff(&mut g, &mut e, &mut out);
let wire: Str = r7_bytes_str(&out);
assert!(n2 > 0);
assert_eq!(e.area, 0);
assert!(wire.contains("\u{1b}[J"));
assert!(wire.contains("\u{1b}7"));
assert!(wire.contains("Hello!"));
assert!(wire.contains("World!"));
assert_eq!(r7_count_sub(&wire, "\u{1b}[?2026h"), 1);
assert_eq!(r7_count_sub(&wire, "\u{1b}[?2026l"), 1);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
// Next unchanged diff without inline_area emits nothing.
out.clear();
assert_eq!(diff(&mut g, &mut e, &mut out), 0);
// Even when hard_scroll is enabled, inline_area skips scroll_if_cheaper and repaints all rows.
let mut g2: Grid = new_grid(4, 4);
let mut e2: Encoder = new_encoder(false);
let _ = put_str(&mut g2, 0, 0, "row0", default_style());
let _ = put_str(&mut g2, 0, 3, "row3", default_style());
out.clear();
let _ = diff(&mut g2, &mut e2, &mut out);
let searches_before: u64 = e2.stats.scroll_searches;
out.clear();
inline_area(&mut e2, 4);
let _ = diff(&mut g2, &mut e2, &mut out);
let wire2: Str = r7_bytes_str(&out);
assert_eq!(e2.stats.scroll_searches, searches_before);
assert!(wire2.contains("row0") && wire2.contains("row3"));
assert_eq!(stats_accounted(e2.stats), e2.stats.bytes);
Ok(())
});
}

#[test]
fn r7_cell_lane_masks_and_sgr_derive_from_ui_tokens_including_blink_hidden_and_overline() {
rt::testing::check(|| {
assert_eq!(GLYPH_POOL_INDEX_MASK, 0x7fff_ffff);
assert_eq!((GLYPH_POOL_INDEX_MASK & GLYPH_POOL_BIT), 0);
assert_eq!(pooled_glyph_index(GLYPH_POOL_BIT | 0x1234_5678), 0x1234_5678);
assert_eq!(ATTR_BLINK.bits, 16);
assert_eq!(ATTR_HIDDEN.bits, 64);
assert_eq!(ATTR_OVERLINE.bits, 512);
let attr_union = (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_DIM | heme_ui_tokens::ATTR_ITALIC | heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_BLINK | heme_ui_tokens::ATTR_REVERSE | heme_ui_tokens::ATTR_HIDDEN | heme_ui_tokens::ATTR_STRIKE | heme_ui_tokens::ATTR_UNDERCURL | heme_ui_tokens::ATTR_OVERLINE) as u64;
assert_eq!(ATTR_SGR, attr_union);
assert_eq!(ATTR_SGR, 0x03ff);
assert!((ATTR_SGR & ATTR_BLINK.bits as u64) != 0);
assert!((ATTR_SGR & ATTR_HIDDEN.bits as u64) != 0);
assert!((ATTR_SGR & ATTR_OVERLINE.bits as u64) != 0);
assert_eq!(BLANK_ATTR_MASK, (heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_REVERSE | heme_ui_tokens::ATTR_STRIKE | heme_ui_tokens::ATTR_UNDERCURL | heme_ui_tokens::ATTR_OVERLINE) as u64);
assert_eq!(BLANK_ATTR_MASK, 0x03a8);
assert_eq!(LINK_MASK, 0x3fff);
assert_eq!(unpack_flags(pack_cell_a_flags(65, ATTR_NONE, 1, 0xffff)), 0x3fff);
// SGR 5/8/53 are emitted for blink, hidden, and overline, and unassigned bits emit nothing.
let mut e = new_encoder(false);
let mut out = Bytes::with_capacity(32);
write_sgr(&mut e, pack_cell_a(b'A' as u32, Attr { bits: ATTR_BLINK.bits | ATTR_HIDDEN.bits | ATTR_OVERLINE.bits }, 1), BLANK_B, &mut out);
assert_eq!(&*r7_bytes_str(&out), "\u{1b}[0;5;8;53m");
out.clear();
write_sgr(&mut e, pack_cell_a(b'A' as u32, ATTR_NONE, 1), BLANK_B, &mut out);
assert_eq!(&*r7_bytes_str(&out), "\u{1b}[0m");
let mut e_unassigned = new_encoder(false);
out.clear();
write_sgr(&mut e_unassigned, pack_cell_a(b'A' as u32, Attr { bits: 0xfc00 }, 1), BLANK_B, &mut out);
assert_eq!(&*r7_bytes_str(&out), "\u{1b}[0m");
Ok(())
});
}

#[test]
fn r7_win32_input_decoding_preserves_repeat_counts_on_high_and_paired_low_utf_16_surrogates() {
rt::testing::check(|| {
// 1. Repeated high surrogate (reps=2) followed by low surrogate -> U+FFFD then U+1F600.
let mut hi1: u16 = 0;
let mut out1: Vec<u8> = Vec::new();
let r1: [WinInputRecord; 2] = [win_key_record(1, 2, 0xD83D), win_key_record(1, 1, 0xDE00)];
assert!(!win_decode_input_records(&r1, r1.len() as u64, &mut hi1, &mut out1));
assert_eq!(hi1, 0);
assert!(&out1 == b"\xef\xbf\xbd\xf0\x9f\x98\x80");
// 2. Pending high surrogate + repeated high surrogate (reps=3) + low surrogate -> 3x U+FFFD then U+1F600.
let mut hi2: u16 = 0;
let mut out2: Vec<u8> = Vec::new();
let r2: [WinInputRecord; 3] = [win_key_record(1, 1, 0xD800), win_key_record(1, 3, 0xD83D), win_key_record(1, 1, 0xDE00)];
assert!(!win_decode_input_records(&r2, r2.len() as u64, &mut hi2, &mut out2));
assert_eq!(hi2, 0);
assert!(&out2 == b"\xef\xbf\xbd\xef\xbf\xbd\xef\xbf\xbd\xf0\x9f\x98\x80");
// 3. Repeat count 0 on high surrogate normalizes to 1 (stores pending, emits nothing).
let mut hi3: u16 = 0;
let mut out3: Vec<u8> = Vec::new();
let r3: [WinInputRecord; 1] = [win_key_record(1, 0, 0xD83D)];
assert!(!win_decode_input_records(&r3, r3.len() as u64, &mut hi3, &mut out3));
assert_eq!(hi3, 0xD83D);
assert_eq!(out3.len() as u64, 0);
// 4. High surrogate + repeated low surrogate (reps=3) -> U+1F600 then 2x U+FFFD.
let mut hi4: u16 = 0;
let mut out4: Vec<u8> = Vec::new();
let r4: [WinInputRecord; 2] = [win_key_record(1, 1, 0xD83D), win_key_record(1, 3, 0xDE00)];
assert!(!win_decode_input_records(&r4, r4.len() as u64, &mut hi4, &mut out4));
assert_eq!(hi4, 0);
assert!(&out4 == b"\xf0\x9f\x98\x80\xef\xbf\xbd\xef\xbf\xbd");
// 5. Alt-modified paired low surrogate with reps=2 applies Alt only to the paired scalar.
let mut hi5: u16 = 0;
let mut out5: Vec<u8> = Vec::new();
let r5: [WinInputRecord; 2] = [r7_win_raw_key(0x41, 1, 0xD83D, WIN_LEFT_ALT_PRESSED), r7_win_raw_key(0x41, 2, 0xDE00, WIN_LEFT_ALT_PRESSED)];
assert!(!win_decode_input_records(&r5, r5.len() as u64, &mut hi5, &mut out5));
assert_eq!(hi5, 0);
assert!(&out5 == b"\x1b\xf0\x9f\x98\x80\xef\xbf\xbd");
Ok(())
});
}

#[test]
fn r7_host_aligns_osc_and_dcs_string_timeout_with_completed_ti_lead_one_prefix() {
rt::testing::check(|| {
assert!((ti_reply_prefix(ReplyKind::Rgb).len() as u64) <= TI_SAVED_CAP);
let osc_split_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
let pend: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_has_committed_frame(&h) && host_frame_deadline(&h) == ESC_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"1;", 15_000_000, false);
let due: u64 = 15_000_000 + REPLY_TIMEOUT_NS;
let entered: bool = host_defer_report(&h) && r7_host_is_osc(&h) && host_frame_deadline(&h) == due;
h.pending_resize = true;
host_expire_framing_at(&mut h, 255_000_000);
let at_255: bool = host_defer_report(&h) && host_effective_deadline(&h, 0) == due;
host_expire_framing_at(&mut h, due - 1);
let before_due: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, due);
let at_due: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
pend && entered && at_255 && before_due && at_due
};
assert!(osc_split_ok);
let mut s: InputStream = input_stream();
let mut sb: Bytes = Bytes::with_capacity(16);
rt::push_bytes(&mut sb, "\u{1b}]1".as_bytes());
assert!(matches!(r7_decode(&mut s, &sb, 0), Event::None));
assert_eq!(s.wait_deadline(0), ESC_TIMEOUT_NS);
rt::push_bytes(&mut sb, "1;".as_bytes());
assert!(matches!(r7_decode(&mut s, &sb, 15_000_000), Event::None));
assert!(matches!(s.cursor.mode, InputMode::String { .. }));
assert_eq!(s.wait_deadline(0), 15_000_000 + REPLY_TIMEOUT_NS);
assert!(matches!(r7_decode(&mut s, &sb, 255_000_000), Event::None));
assert!(matches!(s.cursor.mode, InputMode::String { .. }));
let dcs_split_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, b"\x1bP1+r524", 0, false);
let pend: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_has_committed_frame(&h) && host_frame_deadline(&h) == ESC_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"742", 15_000_000, false);
let due: u64 = 15_000_000 + REPLY_TIMEOUT_NS;
let entered: bool = host_defer_report(&h) && r7_host_is_st(&h) && host_frame_deadline(&h) == due;
host_expire_framing_at(&mut h, 255_000_000);
let at_255: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, due);
let at_due: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
pend && entered && at_255 && at_due
};
assert!(dcs_split_ok);
let osc_edge_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
// Mismatching prefix commits as an unknown OSC string starting at the resolving byte.
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
host_note_input_bytes_at(&mut h, b"x", 15_000_000, false);
let mis_due: u64 = 15_000_000 + REPLY_TIMEOUT_NS;
host_expire_framing_at(&mut h, 255_000_000);
let mis_hold: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, mis_due);
let mis_end: bool = !host_defer_report(&h);
// Abandoned partial OSC prefix promotes once on ESC_TIMEOUT_NS and stays bounded.
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
host_expire_framing_at(&mut h, ESC_TIMEOUT_NS);
let ab_due: u64 = ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let ab_prom: bool = host_defer_report(&h) && r7_host_is_osc(&h) && host_frame_deadline(&h) == ab_due;
host_expire_framing_at(&mut h, 255_000_000);
let ab_hold: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, ab_due);
let ab_end: bool = !host_defer_report(&h);
// Mid-prefix BEL, ETX, and ST close cleanly.
host_note_input_bytes_at(&mut h, b"\x1b]1\x07", 0, false);
let c_bel: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b]1\x03", 0, false);
let c_etx: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1bP1+r\x1b\\", 0, false);
let c_st: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
mis_hold && mis_end && ab_prom && ab_hold && ab_end && c_bel && c_etx && c_st
};
assert!(osc_edge_ok);
Ok(())
});
}

#[test]
fn r7_host_tracks_ss3_csidrain_and_clears_paste_match_on_expired_partial_csi() {
rt::testing::check(|| {
let ss3_colon_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, b"\x1bO", 100, false);
let before: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_frame_deadline(&h) == 100 + ESC_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b":", 100, false);
let draining: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::CsiDrain(_)) && host_frame_deadline(&h) == 100 + REPLY_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"A", 101, false);
let closed: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
before && draining && closed
};
assert!(ss3_colon_ok);
let ss3_len_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, b"\x1bO123456789012345", 200, false);
let d15: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_frame_deadline(&h) == 200 + ESC_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"6", 200, false);
let d16: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::CsiDrain(_)) && host_frame_deadline(&h) == 200 + REPLY_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"\x1b[200~", 201, false);
let to_paste: bool = host_in_paste(&h) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b[201~", 202, false);
let closed: bool = !host_in_paste(&h) && !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1bO1;2", 300, false);
let mod_ok: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_frame_deadline(&h) == 300 + ESC_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"P", 300, false);
let mod_done: bool = !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1bO1;2;", 301, false);
let semi2: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::CsiDrain(_));
host_note_input_bytes_at(&mut h, b"P", 302, false);
host_note_input_bytes_at(&mut h, b"\x1bO123456789012345;", 303, false);
let semi16: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::CsiDrain(_));
host_expire_framing_at(&mut h, 303 + REPLY_TIMEOUT_NS);
let exp_ok: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
d15 && d16 && to_paste && closed && mod_ok && mod_done && semi2 && semi16 && exp_ok
};
assert!(ss3_len_ok);
let paste_exp_ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, b"\x1b[20", 1_000, false);
let partial: bool = h.frame_buf.len() == 4 && !host_in_paste(&h) && host_defer_report(&h);
host_expire_framing_at(&mut h, 1_000 + REPLY_TIMEOUT_NS);
let cleared: bool = h.frame_buf.is_empty() && !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"0~", 1_000 + REPLY_TIMEOUT_NS, false);
let no_paste: bool = !host_in_paste(&h) && !host_defer_report(&h) && host_frame_deadline(&h) == 0;
// Empty timeout tick clears stale partial opener; without a tick, delayed bytes probe first and enter paste (matching decode).
host_note_input_bytes_at(&mut h, b"\x1b[20", 20_000_000, false);
host_note_input_bytes_at(&mut h, b"", 20_000_000 + REPLY_TIMEOUT_NS, false);
let empty_cleared: bool = h.frame_buf.is_empty() && !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"0~", 20_000_000 + REPLY_TIMEOUT_NS, false);
let no_paste_after_empty: bool = !host_in_paste(&h) && host_frame_deadline(&h) == 0;
let t_late: u64 = 50_000_000 + REPLY_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"\x1b[20", 50_000_000, false);
host_note_input_bytes_at(&mut h, b"0~", t_late, false);
let paste_direct: bool = host_in_paste(&h) && host_defer_report(&h) && host_frame_deadline(&h) == t_late + PASTE_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"\x1b[201~", t_late + 1_000_000, false);
host_note_input_bytes_at(&mut h, b"\x1b[20", 100_000_000, false);
host_note_input_bytes_at(&mut h, b"0~", 110_000_000, false);
let in_window: bool = host_in_paste(&h) && host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
partial && cleared && no_paste && empty_cleared && no_paste_after_empty && paste_direct && in_window
};
assert!(paste_exp_ok);
Ok(())
});
}

#[test]
fn r7_inputstream_delayed_second_decode_enters_paste_without_prematurely_flushing() {
rt::testing::check(|| {
let t2: u64 = 100 + ESC_TIMEOUT_NS;
// 1. Delayed second decode at exactly ESC_TIMEOUT_NS enters Paste and waits for CSI 201 ~.
let mut s1: InputStream = input_stream();
let mut b1: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut b1, "a\u{1b}[200~abc".as_bytes());
assert!(r7_decode(&mut s1, &b1, 100) == ti_typed(b'a' as u32, 0));
assert_eq!(s1.wait_deadline(0), t2);
assert!(matches!(r7_decode(&mut s1, &b1, t2), Event::None));
assert!(matches!(s1.cursor.mode, InputMode::Paste { .. }));
assert_eq!(s1.wait_deadline(0), t2 + PASTE_TIMEOUT_NS);
rt::push_bytes(&mut b1, "def\u{1b}[201~".as_bytes());
let e1_done: Event = r7_decode(&mut s1, &b1, t2 + 5_000_000);
assert!(r7_paste_eq(&b1, e1_done, b"abcdef"));
assert!(matches!(s1.cursor.mode, InputMode::Key));
assert_eq!(s1.deadline, 0);
// 2. Delayed second decode past ESC_TIMEOUT_NS still expires Paste at PASTE_TIMEOUT_NS without leaking.
let t2b: u64 = t2 + 10_000_000;
let mut s2: InputStream = input_stream();
let mut b2: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut b2, "a\u{1b}[200~abc".as_bytes());
assert!(r7_decode(&mut s2, &b2, 100) == ti_typed(b'a' as u32, 0));
assert!(matches!(r7_decode(&mut s2, &b2, t2b), Event::None));
assert!(matches!(s2.cursor.mode, InputMode::Paste { .. }));
assert_eq!(s2.wait_deadline(0), t2b + PASTE_TIMEOUT_NS);
assert!(matches!(r7_decode(&mut s2, &b2, t2b + PASTE_TIMEOUT_NS - 1), Event::None));
assert!(matches!(s2.cursor.mode, InputMode::Paste { .. }));
assert!(matches!(r7_decode(&mut s2, &b2, t2b + PASTE_TIMEOUT_NS), Event::None));
assert!(matches!(s2.cursor.mode, InputMode::Key));
assert_eq!(s2.deadline, 0);
// 3. Bare ESC (after a key or alone) still flushes to Escape at ESC_TIMEOUT_NS.
let mut s3: InputStream = input_stream();
let mut b3: Bytes = Bytes::with_capacity(8);
rt::push_bytes(&mut b3, "a\u{1b}".as_bytes());
assert!(r7_decode(&mut s3, &b3, 100) == ti_typed(b'a' as u32, 0));
assert!(r7_decode(&mut s3, &b3, t2) == ti_key(KEY_ESCAPE, 0));
assert_eq!(s3.deadline, 0);
let mut s4: InputStream = input_stream();
let mut b4: Bytes = Bytes::with_capacity(8);
rt::push_bytes(&mut b4, "\u{1b}".as_bytes());
assert!(matches!(r7_decode(&mut s4, &b4, 100), Event::None));
assert!(r7_decode(&mut s4, &b4, t2) == ti_key(KEY_ESCAPE, 0));
assert_eq!(s4.deadline, 0);
// 4. Delayed second decode before overlong CSI enters CsiDrain instead of flushing early Unknown.
let mut s5: InputStream = input_stream();
let mut b5: Bytes = Bytes::with_capacity(280);
rt::push_bytes(&mut b5, "a\u{1b}[".as_bytes());
for _i in 0u64..260 {
rt::push_byte(&mut b5, b'9');
}
assert!(r7_decode(&mut s5, &b5, 100) == ti_typed(b'a' as u32, 0));
assert!(matches!(r7_decode(&mut s5, &b5, t2), Event::None));
assert!(matches!(s5.cursor.mode, InputMode::CsiDrain(_)));
assert_eq!(s5.wait_deadline(0), t2 + REPLY_TIMEOUT_NS);
Ok(())
});
}

#[test]
fn r7_host_sync_input_deadline_extends_active_defer_deadline_for_delayed_decode() {
rt::testing::check(|| {
let mut sb: Bytes = Bytes::with_capacity(16);
rt::push_bytes(&mut sb, "a\u{1b}]11;".as_bytes());
let mut s: InputStream = input_stream();
assert!(r7_decode(&mut s, &sb, 0) == ti_typed(b'a' as u32, 0));
assert_eq!(s.deadline, ESC_TIMEOUT_NS);
assert!(matches!(r7_decode(&mut s, &sb, 25_000_000), Event::None));
assert!(matches!(s.cursor.mode, InputMode::String { .. }));
assert_eq!(s.deadline, 275_000_000);
{
let mut h: Host = host_from_fds(-1, -1);
// 1. Idle `None` remains untouched; pending `Esc` prefixes defer and extend cleanly.
h.sync_input_deadline(999_000_000);
let none_untouched: bool = !host_defer_report(&h) && host_frame_deadline(&h) == 0 && !host_in_paste(&h);
host_note_input_bytes_at(&mut h, b"\x1b", 0, false);
h.pending_resize = true;
h.sync_input_deadline(0);
let esc_zero_ok: bool = host_frame_deadline(&h) == ESC_TIMEOUT_NS;
h.sync_input_deadline(10_000_000);
let esc_no_shrink: bool = host_frame_deadline(&h) == ESC_TIMEOUT_NS;
h.sync_input_deadline(45_000_000);
let esc_extended: bool = host_defer_report(&h) && host_effective_deadline(&h, 0) == 45_000_000 && host_frame_deadline(&h) == 45_000_000;
host_expire_framing_at(&mut h, ESC_TIMEOUT_NS);
let esc_kept_at_25: bool = matches!(h.frame_stream.cursor.mode, InputMode::Key) && h.frame_buf.len() == 1 && host_defer_report(&h);
host_expire_framing_at(&mut h, 45_000_000);
let esc_exp_at_45: bool = r7_host_is_idle(&h) && host_frame_deadline(&h) == 0;
h.pending_resize = false;
// 2. `a ESC ] 11;` read at t = 0: due == 0 and smaller due keep the 250 ms deadline;
//    syncing to 275 ms keeps a pending resize deferred at 255 ms and injects it at 275 ms.
host_note_input_bytes_at(&mut h, b"a\x1b]11;", 0, false);
let osc_due0: u64 = host_frame_deadline(&h);
h.pending_resize = true;
h.sync_input_deadline(0);
let zero_before_ok: bool = host_defer_report(&h) && host_frame_deadline(&h) == REPLY_TIMEOUT_NS;
h.sync_input_deadline(100_000_000);
let shrink_before_ok: bool = host_frame_deadline(&h) == REPLY_TIMEOUT_NS;
h.sync_input_deadline(275_000_000);
let ext_due: u64 = host_frame_deadline(&h);
let ext_cap: u64 = host_effective_deadline(&h, 0);
h.sync_input_deadline(0);
let zero_after_ok: bool = host_defer_report(&h) && host_frame_deadline(&h) == 275_000_000;
h.sync_input_deadline(260_000_000);
let shrink_after_ok: bool = host_frame_deadline(&h) == 275_000_000;
host_expire_framing_at(&mut h, 255_000_000);
let def_at_255: bool = host_defer_report(&h) && h.pending_resize && host_frame_deadline(&h) == 275_000_000;
host_expire_framing_at(&mut h, 274_999_999);
let def_before_275: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, 275_000_000);
let open_at_275: bool = !host_defer_report(&h) && host_frame_deadline(&h) == 0;
let inj_at_275: bool = {
let mut big: [u8; 64] = [0u8; 64];
let n: i64 = h.read_from(-1, 0, &mut big);
n >= 6 && &big[..6] == b"\x1b[=48;" && !h.pending_resize
};
// 3. Delayed paste and CsiDrain deadlines also extend without shrinking or clearing on 0.
host_note_input_bytes_at(&mut h, b"a\x1b[200~hi", 0, false);
let paste_ext: u64 = 25_000_000 + PASTE_TIMEOUT_NS;
h.sync_input_deadline(0);
let paste_zero_ok: bool = host_in_paste(&h) && host_frame_deadline(&h) == PASTE_TIMEOUT_NS;
h.sync_input_deadline(PASTE_TIMEOUT_NS - 1);
let paste_no_shrink: bool = host_frame_deadline(&h) == PASTE_TIMEOUT_NS;
h.sync_input_deadline(paste_ext);
host_expire_framing_at(&mut h, PASTE_TIMEOUT_NS + 5_000_000);
let paste_def: bool = host_in_paste(&h) && host_defer_report(&h);
host_expire_framing_at(&mut h, paste_ext);
let paste_exp: bool = !host_in_paste(&h) && !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"a\x1bO:", 0, false);
h.sync_input_deadline(275_000_000);
host_expire_framing_at(&mut h, 255_000_000);
let csi_def: bool = matches!(h.frame_stream.cursor.mode, InputMode::CsiDrain(_)) && host_defer_report(&h);
host_expire_framing_at(&mut h, 275_000_000);
let csi_exp: bool = !host_defer_report(&h);
host_disarm(&mut h);
let _ = Host::close(h);
assert!(none_untouched);
assert!(esc_zero_ok);
assert!(esc_no_shrink);
assert!(esc_extended);
assert!(esc_kept_at_25);
assert!(esc_exp_at_45);
assert_eq!(osc_due0, REPLY_TIMEOUT_NS);
assert!(zero_before_ok);
assert!(shrink_before_ok);
assert_eq!(ext_due, 275_000_000);
assert_eq!(ext_cap, 275_000_000);
assert!(zero_after_ok);
assert!(shrink_after_ok);
assert!(def_at_255);
assert!(def_before_275);
assert!(open_at_275);
assert!(inj_at_275);
assert!(paste_zero_ok);
assert!(paste_no_shrink);
assert!(paste_def);
assert!(paste_exp);
assert!(csi_def);
assert!(csi_exp);
// 4. On POSIX, Host.read_from holds back a pending resize while extended and emits once expired.
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_18: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let mut n_def: i64 = -1;
let mut kept: bool = false;
let mut injected: bool = false;
if made {
let mut hp: Host = host_from_fds(fds.read, -1);
let now: u64 = hp.now();
let mut buf: [u8; 64] = [0u8; 64];
host_note_input_bytes_at(&mut hp, b"a\x1b]11;", now, false);
hp.pending_resize = true;
r7_set_host_deadline(&mut hp, 1);
hp.sync_input_deadline(now + 5_000_000_000);
n_def = hp.read_from(fds.read, now + 2_000_000, &mut buf);
kept = hp.pending_resize && host_defer_report(&hp);
r7_set_host_deadline(&mut hp, 1);
let n_inj: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
injected = n_inj >= 6 && &buf[..6] == b"\x1b[=48;" && !hp.pending_resize;
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
assert!(made);
assert_eq!(n_def, 0);
assert!(kept);
assert!(injected);
Ok(())
}
}
});
}

pub(crate) fn r7_screen() -> Screen {
Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 24)
}

#[test]
fn r7_host_defers_synthetic_reports_across_incomplete_prefixes_and_keeps_decoder_lockstep() {
rt::testing::check(|| {
let t20: u64 = 20_000_000;
let t23: u64 = 23_000_000;
let t25: u64 = ESC_TIMEOUT_NS;
let t30: u64 = 30_000_000;
let t40: u64 = 40_000_000;
let t45: u64 = 45_000_000;
let t50: u64 = 50_000_000;
let t65: u64 = 65_000_000;
let t275: u64 = ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let t280: u64 = 280_000_000;
let rep: &[u8] = b"\x1b[=48;30;100;0;0t";
let rep_res: &[u8] = b"\x1b[=49;30;100;0;0t";
let want_resize: Event = Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false };
let esc_key: Event = ti_key(KEY_ESCAPE, 0);
{
let mut h: Host = host_from_fds(-1, -1);
let mut big: [u8; 64] = [0u8; 64];
// 1. `ESC[20` at 0 ms, pending resize at 20 ms -> deferred to 250 ms; `0~` at 23 ms opens
//    paste on Host, InputStream, and Screen and keeps deferring until `ESC[201~`.
let mut s1: InputStream = input_stream();
let mut b1: Bytes = Bytes::with_capacity(64);
let mut u1: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
rt::push_bytes(&mut b1, b"\x1b[20");
let s1_p: bool = matches!(r7_decode(&mut s1, &b1, 0), Event::None) && s1.wait_deadline(0) == REPLY_TIMEOUT_NS;
u1.keys_from_start();
let u1_p: bool = matches!(u1.read_event_at(b"\x1b[20", 0), Event::None) && u1.wait_deadline(0) == REPLY_TIMEOUT_NS;
h.pending_resize = true;
host_expire_framing_at(&mut h, t20);
let def_at_20: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_frame_deadline(&h) == REPLY_TIMEOUT_NS && host_effective_deadline(&h, 0) == REPLY_TIMEOUT_NS && !host_continue_after_timeout_at(&mut h, t20, true, t20) && h.pending_resize;
host_expire_framing_at(&mut h, t25 - 1);
let def_before_25: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key);
host_note_input_bytes_at(&mut h, b"0~", t23, false);
rt::push_bytes(&mut b1, b"0~");
let s1_in: bool = matches!(r7_decode(&mut s1, &b1, t23), Event::None) && matches!(s1.cursor.mode, InputMode::Paste { .. }) && s1.cursor.saved_len == 0;
u1.keys_from_start();
let u1_in: bool = matches!(u1.read_event_at(b"0~", t23), Event::None) && matches!(u1.keys.mode, InputMode::Paste { .. }) && u1.keys.saved_len == 0;
let h1_in: bool = host_in_paste(&h) && host_defer_report(&h) && h.pending_resize && host_frame_deadline(&h) == t23 + PASTE_TIMEOUT_NS;
host_expire_framing_at(&mut h, t30);
let h1_still_def: bool = host_in_paste(&h) && host_defer_report(&h) && h.pending_resize;
host_note_input_bytes_at(&mut h, b"payload\x1b[201~", t40, false);
rt::push_bytes(&mut b1, b"payload\x1b[201~");
let s1_paste: bool = r7_paste_eq(&b1, r7_decode(&mut s1, &b1, t40), b"payload") && matches!(s1.cursor.mode, InputMode::Key);
u1.keys_from_start();
let u1_paste_ev: Event = u1.read_event_at(b"payload\x1b[201~", t40);
let u1_paste: bool = r7_paste_eq(&u1.rx, u1_paste_ev, b"payload") && matches!(u1.keys.mode, InputMode::Key);
let h1_rel: bool = !host_in_paste(&h) && !host_defer_report(&h) && h.pending_resize;
h.pending_resize = false;
rt::push_bytes(&mut b1, rep);
let s1_res: bool = r7_decode_report(&mut s1, &b1, t40) == want_resize && s1.cursor.saved_len == 0;
r7_keys_report(&mut u1, &mut h);
let u1_res: bool = u1.read_event_at(rep, t40) == want_resize && u1.cols == 100 && u1.rows == 30;
// 2. `ESC[20` at 0 ms, `0~` at 275 ms with NO intervening tick -> all three enter paste;
//    Windows `win_host_read_loop` polls with 0 ms and drains `0~` instead of emitting resize.
let mut s2: InputStream = input_stream();
let mut b2: Bytes = Bytes::with_capacity(64);
let mut u2: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
rt::push_bytes(&mut b2, b"\x1b[20");
let _ = r7_decode(&mut s2, &b2, 0);
u2.keys_from_start();
let _ = u2.read_event_at(b"\x1b[20", 0);
h.pending_resize = true;
let mut st_w: WinConsoleState = win_console_empty();
let mut pr_w: bool = h.pending_resize;
let mut rep_w: bool = false;
let mut w_ms: Vec<u32> = Vec::new();
let rc_w: i64 = win_host_read_loop(&mut st_w, &mut pr_w, &mut rep_w, host_defer_report(&h), t275, host_effective_deadline(&h, 0), host_defer_cap_ns(&h), &mut big, |ms| {
w_ms.push(ms);
(WIN_WAIT_OBJECT_0, t275)
}, || 2, |batch, _want| {
batch.items[0] = win_key_record(1, 1, 48);
batch.items[1] = win_key_record(1, 1, 126);
2
}, || winsize_cells(100, 30));
let win_late_ok: bool = rc_w == 2 && !rep_w && pr_w && w_ms.len() == 1 && w_ms[0] == 0 && &big[..2] == b"0~";
host_note_input_bytes_at(&mut h, b"0~", t275, false);
let h2_in: bool = host_in_paste(&h) && host_defer_report(&h) && h.pending_resize && host_frame_deadline(&h) == t275 + PASTE_TIMEOUT_NS;
rt::push_bytes(&mut b2, b"0~");
let s2_in: bool = matches!(r7_decode(&mut s2, &b2, t275), Event::None) && matches!(s2.cursor.mode, InputMode::Paste { .. }) && s2.wait_deadline(0) == t275 + PASTE_TIMEOUT_NS;
u2.keys_from_start();
let u2_in: bool = matches!(u2.read_event_at(b"0~", t275), Event::None) && matches!(u2.keys.mode, InputMode::Paste { .. }) && u2.wait_deadline(0) == t275 + PASTE_TIMEOUT_NS;
// Committed paste still expires before scanning bytes arriving at/after its deadline (matching decoder_expire).
let t_pexp: u64 = t275 + PASTE_TIMEOUT_NS;
host_note_input_bytes_at(&mut h, b"\x1b]11;rgb:aa/", t_pexp, false);
rt::push_bytes(&mut b2, b"\x1b]11;rgb:aa/");
let _ = r7_decode(&mut s2, &b2, t_pexp);
let h2_comm_exp: bool = !host_in_paste(&h) && r7_host_is_osc(&h) && host_frame_deadline(&h) == t_pexp + REPLY_TIMEOUT_NS && matches!(s2.cursor.mode, InputMode::String { .. });
host_note_input_bytes_at(&mut h, b"\x07", t_pexp + 1, false);
h.pending_resize = false;
// Contrast: when `ESC[20` times out at 250 ms and emits resize at 275 ms, decoder flushes
// Unknown then Resize with `saved_len == 0`, so a later `0~` at 280 ms does not open paste.
let mut s2c: InputStream = input_stream();
let mut b2c: Bytes = Bytes::with_capacity(64);
let mut u2c: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
rt::push_bytes(&mut b2c, b"\x1b[20");
let _ = r7_decode(&mut s2c, &b2c, 0);
u2c.keys_from_start();
let _ = u2c.read_event_at(b"\x1b[20", 0);
h.pending_resize = true;
let h2c_cont: bool = host_continue_after_timeout_at(&mut h, 0, true, t275) && !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
rt::push_bytes(&mut b2c, rep);
let s2c_u: bool = matches!(r7_decode_report(&mut s2c, &b2c, t275), Event::Unknown(_)) && s2c.cursor.saved_len == 0;
let s2c_r: bool = r7_decode_report(&mut s2c, &b2c, t275) == want_resize && s2c.deadline == 0;
r7_keys_report(&mut u2c, &mut h);
let u2c_u: bool = matches!(u2c.read_event_at(rep, t275), Event::Unknown(_)) && u2c.keys.saved_len == 0;
let u2c_r: bool = u2c.read_event_at(b"", t275) == want_resize && u2c.esc_due == 0;
host_note_input_bytes_at(&mut h, b"0~", t280, false);
rt::push_bytes(&mut b2c, b"0~");
let s2c_plain: bool = r7_decode(&mut s2c, &b2c, t280) == ti_typed(b'0' as u32, 0) && r7_decode(&mut s2c, &b2c, t280) == ti_typed(b'~' as u32, 0);
let h2c_plain: bool = !host_in_paste(&h) && !host_defer_report(&h);
// 3. `ESC` at 0 ms, pending resize at 20 ms, `]x\x1b[200~\x07` at 23 ms -> deferred until BEL,
//    no Alt+], no nested paste on Host, InputStream, or Screen.
let mut s3: InputStream = input_stream();
let mut b3: Bytes = Bytes::with_capacity(64);
let mut u3: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b", 0, false);
rt::push_bytes(&mut b3, b"\x1b");
let _ = r7_decode(&mut s3, &b3, 0);
u3.keys_from_start();
let _ = u3.read_event_at(b"\x1b", 0);
h.pending_resize = true;
host_expire_framing_at(&mut h, t20);
let h3_def: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && h.pending_resize;
host_note_input_bytes_at(&mut h, b"]x\x1b[200~", t23, false);
let h3_osc: bool = host_defer_report(&h) && !host_in_paste(&h) && r7_host_is_osc(&h);
host_note_input_bytes_at(&mut h, b"\x07", t23, false);
let h3_done: bool = !host_defer_report(&h) && !host_in_paste(&h) && h.pending_resize;
h.pending_resize = false;
rt::push_bytes(&mut b3, b"]x\x1b[200~\x07");
let s3_ev: Event = r7_decode(&mut s3, &b3, t23);
let s3_ok: bool = matches!(s3_ev, Event::Unknown(_)) && matches!(r7_decode(&mut s3, &b3, t23), Event::None) && matches!(s3.cursor.mode, InputMode::Key) && s3.cursor.saved_len == 0;
u3.keys_from_start();
let u3_ev: Event = u3.read_event_at(b"]x\x1b[200~\x07", t23);
let u3_ok: bool = matches!(u3_ev, Event::Unknown(_)) && matches!(u3.read_event_at(b"", t23), Event::None) && matches!(u3.keys.mode, InputMode::Key) && u3.keys.saved_len == 0;
// 4. Sustained synthetic resizes every 20 ms on lone `ESC` never postpone expiry past 25 ms.
let mut s4: InputStream = input_stream();
let mut b4: Bytes = Bytes::with_capacity(96);
let mut u4: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b", 0, false);
rt::push_bytes(&mut b4, b"\x1b");
let _ = r7_decode(&mut s4, &b4, 0);
u4.keys_from_start();
let _ = u4.read_event_at(b"\x1b", 0);
h.pending_resize = true;
host_note_read_bytes(&mut h, rep, true);
let h4_pinned: bool = matches!(h.frame_stream.cursor.mode, InputMode::Key) && h.frame_buf.len() == 1 && host_frame_deadline(&h) == t25 && host_defer_cap_ns(&h) == t25 && host_effective_deadline(&h, 0) == t25 && host_defer_report(&h);
let h4_no_early: bool = !host_continue_after_timeout_at(&mut h, 0, true, t20) && host_frame_deadline(&h) == t25 && host_effective_deadline(&h, 0) == t25;
let h4_exp_25: bool = host_continue_after_timeout_at(&mut h, 0, true, t25) && r7_host_is_idle(&h) && !host_defer_report(&h);
h.pending_resize = false;
rt::push_bytes(&mut b4, rep);
let s4_esc: bool = r7_decode_report(&mut s4, &b4, t25) == esc_key && s4.cursor.saved_len == 0;
let s4_r1: bool = r7_decode_report(&mut s4, &b4, t25) == want_resize && s4.deadline == 0;
rt::push_bytes(&mut b4, rep);
let s4_r2: bool = r7_decode_report(&mut s4, &b4, t45) == want_resize && s4.deadline == 0;
rt::push_bytes(&mut b4, rep);
let s4_r3: bool = r7_decode_report(&mut s4, &b4, t65) == want_resize && s4.deadline == 0;
r7_keys_report(&mut u4, &mut h);
let u4_esc: bool = u4.read_event_at(rep, t25) == esc_key && u4.keys.saved_len == 0;
let u4_r1: bool = u4.read_event_at(b"", t25) == want_resize && u4.esc_due == 0;
r7_keys_report(&mut u4, &mut h);
let u4_r2: bool = u4.read_event_at(rep, t45) == want_resize && u4.esc_due == 0;
// SS3 and Ss3Semi also defer and cap directly at ESC_TIMEOUT_NS (no slack).
host_note_input_bytes_at(&mut h, b"\x1bO1", 0, false);
h.pending_resize = true;
let ss3_def: bool = host_defer_report(&h) && host_effective_deadline(&h, 0) == t25;
host_note_input_bytes_at(&mut h, b";", 0, false);
let ss3s_def: bool = host_defer_report(&h) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_effective_deadline(&h, 0) == t25;
host_note_input_bytes_at(&mut h, b"P", 0, false);
let ss3_done: bool = !host_defer_report(&h);
h.pending_resize = false;
// 5. `ESC]1` (and `ESC P 1`) at 0 ms with pending resize + `read(0)` promotes at 25 ms,
//    emits at 275 ms, and is decoded as Event.Resize (not swallowed into UnknownOsc/UnknownSt).
let mut s5: InputStream = input_stream();
let mut b5: Bytes = Bytes::with_capacity(64);
let mut u5: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
rt::push_bytes(&mut b5, b"\x1b]1");
let _ = r7_decode(&mut s5, &b5, 0);
u5.keys_from_start();
let _ = u5.read_event_at(b"\x1b]1", 0);
h.pending_resize = true;
let h5_prom: bool = host_continue_after_timeout_at(&mut h, 0, true, t25) && r7_host_is_osc(&h) && host_defer_report(&h) && host_effective_deadline(&h, 0) == t275;
let h5_emit: bool = host_continue_after_timeout_at(&mut h, 0, true, t275) && r7_host_is_idle(&h) && !host_defer_report(&h);
h.pending_resize = false;
rt::push_bytes(&mut b5, rep);
let s5_res: bool = r7_decode_report(&mut s5, &b5, t275) == want_resize && matches!(s5.cursor.mode, InputMode::Key) && s5.deadline == 0;
rt::push_bytes(&mut b5, b"k");
let s5_key: bool = r7_decode(&mut s5, &b5, t275 + 1) == ti_typed(b'k' as u32, 0);
r7_keys_report(&mut u5, &mut h);
let u5_res: bool = u5.read_event_at(rep, t275) == want_resize && matches!(u5.keys.mode, InputMode::Key) && u5.esc_due == 0 && u5.cols == 100 && u5.rows == 30;
u5.keys_from_start();
let u5_key: bool = u5.read_event_at(b"k", t275 + 1) == ti_typed(b'k' as u32, 0);
// DCS `ESC P 1` with resume report (`CSI = 49`) and partially drained `"ab\x1b"` fence across compact_input.
let mut s5d: InputStream = input_stream();
let mut b5d: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b5d, b"\x1bP1");
let _ = r7_decode(&mut s5d, &b5d, 0);
rt::push_bytes(&mut b5d, rep_res);
let s5d_ok: bool = r7_decode_report(&mut s5d, &b5d, t280) == want_resize && s5d.cursor.resumed && matches!(s5d.cursor.mode, InputMode::Key);
let mut s5f: InputStream = input_stream();
let mut b5f: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b5f, b"ab\x1b");
let f_a: bool = r7_decode(&mut s5f, &b5f, 0) == ti_typed(b'a' as u32, 0);
rt::push_bytes(&mut b5f, rep);
let f_b: bool = r7_decode_report(&mut s5f, &b5f, t50) == ti_typed(b'b' as u32, 0);
compact_input(&mut s5f, &mut b5f);
let f_esc: bool = r7_decode_report(&mut s5f, &b5f, t50) == esc_key && s5f.cursor.saved_len == 0;
let f_res: bool = r7_decode_report(&mut s5f, &b5f, t50) == want_resize && s5f.deadline == 0;
// Partially drained `"a\x1b]1"` with only `'a'` consumed still emits resize at 280 ms.
let mut s5p: InputStream = input_stream();
let mut b5p: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b5p, b"a\x1b]1");
let _ = r7_decode(&mut s5p, &b5p, 0);
rt::push_bytes(&mut b5p, rep);
let s5p_ok: bool = r7_decode_report(&mut s5p, &b5p, t280) == want_resize && matches!(s5p.cursor.mode, InputMode::Key);
// 6. POSIX real-pipe end-to-end checks for deferral, late readable `0~` before expiry,
//    lone `ESC` flush, and `ESC]1` `read(0)` decode on both InputStream and Screen.
let mut p_made: bool = true;
let mut p_def: bool = true;
let mut p_late_paste: bool = true;
let mut p_rel: bool = true;
let mut p_esc: bool = true;
let mut p_osc: bool = true;
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
p_made = match 'try_19: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if p_made {
let mut hp: Host = host_from_fds(fds.read, -1);
let w1: bool = match 'try_20: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b[20") { Ok(v) => v, Err(e) => break 'try_20 Err(e) }) == 4)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n1: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut big) };
{ let dl = hp.now() + 5_000_000_000; r7_set_host_deadline(&mut hp, dl) };
hp.pending_resize = true;
let n_def: i64 = { let deadline = hp.now() + 1_000_000; hp.read_from(fds.read, deadline, &mut big) };
p_def = w1 && n1 == 4 && n_def == 0 && matches!(hp.frame_stream.cursor.mode, InputMode::Key) && host_defer_report(&hp) && hp.pending_resize;
// Expired provisional CSI with `0~` already readable in pipe reads `0~` before expiring.
r7_set_host_deadline(&mut hp, 1);
let w2: bool = match 'try_21: {
Ok((match rt::host::os::libc::write(fds.write, b"0~") { Ok(v) => v, Err(e) => break 'try_21 Err(e) }) == 2)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n2: i64 = hp.read_from(fds.read, 0, &mut big);
p_late_paste = w2 && n2 == 2 && &big[..2] == b"0~" && host_in_paste(&hp) && hp.pending_resize;
let w3: bool = match 'try_22: {
Ok((match rt::host::os::libc::write(fds.write, b"hi\x1b[201~") { Ok(v) => v, Err(e) => break 'try_22 Err(e) }) == 8)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n3: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut big) };
let n4: i64 = hp.read_from(fds.read, 0, &mut big);
p_rel = w3 && n3 == 8 && !host_in_paste(&hp) && n4 >= 6 && &big[..6] == b"\x1b[=48;" && !hp.pending_resize;
// Lone ESC + pending resize on `read(0)` yields Escape then Resize with saved_len == 0.
let we: bool = match 'try_23: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b") { Ok(v) => v, Err(e) => break 'try_23 Err(e) }) == 1)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let ne1: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read(deadline, &mut big) };
let te0: u64 = hp.now();
let mut se: InputStream = input_stream();
let mut sbe: Bytes = Bytes::with_capacity(64);
let mut ue: Screen = r7_screen();
rt::push_bytes(&mut sbe, b"\x1b");
let _ = r7_decode(&mut se, &sbe, te0);
ue.keys_from_start();
let _ = ue.read_event_at(b"\x1b", te0);
hp.sync_input_deadline(se.wait_deadline(0));
hp.pending_resize = true;
let ne2: i64 = hp.read(0, &mut big);
let te2: u64 = hp.now();
p_esc = false;
if we && ne1 == 1 && ne2 >= 6 && &big[..6] == b"\x1b[=48;" && !hp.pending_resize && hp.last_read_was_report() {
let got = &big[..ne2 as u64 as usize];
rt::push_bytes(&mut sbe, got);
let se_k: bool = r7_decode_report(&mut se, &sbe, te2) == esc_key && se.cursor.saved_len == 0;
let se_r: bool = matches!(r7_decode_report(&mut se, &sbe, te2), Event::Resize { .. }) && se.deadline == 0;
ue.keys_from_host(&hp);
let ue_k: bool = ue.read_event_at(got, te2) == esc_key && ue.keys.saved_len == 0;
let ue_r: bool = matches!(ue.read_event_at(b"", te2), Event::Resize { .. }) && ue.esc_due == 0;
p_esc = se_k && se_r && ue_k && ue_r;
}
// `ESC]1` + pending resize on `read(0)` emits resize past promotion and decodes cleanly.
let wo: bool = match 'try_24: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b]1") { Ok(v) => v, Err(e) => break 'try_24 Err(e) }) == 3)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let no1: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read(deadline, &mut big) };
let to0: u64 = hp.now();
let mut so: InputStream = input_stream();
let mut sbo: Bytes = Bytes::with_capacity(64);
let mut uo: Screen = r7_screen();
rt::push_bytes(&mut sbo, b"\x1b]1");
let _ = r7_decode(&mut so, &sbo, to0);
uo.keys_from_start();
let _ = uo.read_event_at(b"\x1b]1", to0);
hp.sync_input_deadline(so.wait_deadline(0));
hp.pending_resize = true;
let no2: i64 = hp.read(0, &mut big);
let to2: u64 = hp.now();
p_osc = false;
if wo && no1 == 3 && no2 >= 6 && &big[..6] == b"\x1b[=48;" && !hp.pending_resize && hp.last_read_was_report() {
let got = &big[..no2 as u64 as usize];
rt::push_bytes(&mut sbo, got);
let so_r: bool = matches!(r7_decode_report(&mut so, &sbo, to2), Event::Resize { .. }) && matches!(so.cursor.mode, InputMode::Key) && so.deadline == 0;
rt::push_bytes(&mut sbo, b"k");
let so_k: bool = r7_decode(&mut so, &sbo, to2 + 1) == ti_typed(b'k' as u32, 0);
uo.keys_from_host(&hp);
let uo_r: bool = matches!(uo.read_event_at(got, to2), Event::Resize { .. }) && matches!(uo.keys.mode, InputMode::Key) && uo.esc_due == 0;
uo.keys_from_start();
let uo_k: bool = uo.read_event_at(b"k", to2 + 1) == ti_typed(b'k' as u32, 0);
p_osc = so_r && so_k && uo_r && uo_k;
}
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
}
host_disarm(&mut h);
let _ = Host::close(h);
assert!(s1_p);
assert!(u1_p);
assert!(def_at_20);
assert!(def_before_25);
assert!(s1_in);
assert!(u1_in);
assert!(h1_in);
assert!(h1_still_def);
assert!(s1_paste);
assert!(u1_paste);
assert!(h1_rel);
assert!(s1_res);
assert!(u1_res);
assert!(win_late_ok);
assert!(h2_in);
assert!(s2_in);
assert!(u2_in);
assert!(h2_comm_exp);
assert!(h2c_cont);
assert!(s2c_u);
assert!(s2c_r);
assert!(u2c_u);
assert!(u2c_r);
assert!(s2c_plain);
assert!(h2c_plain);
assert!(h3_def);
assert!(h3_osc);
assert!(h3_done);
assert!(s3_ok);
assert!(u3_ok);
assert!(h4_pinned);
assert!(h4_no_early);
assert!(h4_exp_25);
assert!(s4_esc);
assert!(s4_r1);
assert!(s4_r2);
assert!(s4_r3);
assert!(u4_esc);
assert!(u4_r1);
assert!(u4_r2);
assert!(ss3_def);
assert!(ss3s_def);
assert!(ss3_done);
assert!(h5_prom);
assert!(h5_emit);
assert!(s5_res);
assert!(s5_key);
assert!(u5_res);
assert!(u5_key);
assert!(s5d_ok);
assert!(f_a);
assert!(f_b);
assert!(f_esc);
assert!(f_res);
assert!(s5p_ok);
assert!(p_made);
assert!(p_def);
assert!(p_late_paste);
assert!(p_rel);
assert!(p_esc);
assert!(p_osc);
Ok(())
}
});
}

#[test]
fn r7_host_read_from_continues_waiting_when_oscpend_or_stpend_promotes_on_internal_cap() {
rt::testing::check(|| {
let cap1: u64 = ESC_TIMEOUT_NS;
let str_due: u64 = ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let cap2: u64 = str_due;
{
let mut h: Host = host_from_fds(-1, -1);
// 1. Indefinite wait (`deadline == 0`): `ESC]1` promotes to `Osc` at 25 ms and keeps waiting
//    until 275 ms (never returning 0 or spinning on unchanged `Osc`), then unblocks resize.
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resize = true;
let inf_eff1: u64 = host_effective_deadline(&h, 0);
let inf_cont1: bool = host_continue_after_timeout_at(&mut h, 0, true, cap1);
let inf_prom: bool = r7_host_is_osc(&h) && host_frame_deadline(&h) == str_due && host_defer_report(&h) && h.pending_resize;
let inf_eff2: u64 = host_effective_deadline(&h, 0);
let inf_no_spin: bool = !host_continue_after_timeout_at(&mut h, 0, true, 100_000_000);
let inf_cont2: bool = host_continue_after_timeout_at(&mut h, 0, true, cap2);
let inf_done: bool = r7_host_is_idle(&h) && !host_defer_report(&h) && h.pending_resize;
h.pending_resize = false;
// 2. Indefinite wait where BEL closes `Osc` after promotion leaves resize ready.
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resize = true;
let bel_cont: bool = host_continue_after_timeout_at(&mut h, 0, true, cap1);
host_note_input_bytes_at(&mut h, b"\x07", 100_000_000, false);
let bel_closed: bool = r7_host_is_idle(&h) && !host_defer_report(&h) && h.pending_resize;
h.pending_resize = false;
// 3. Finite deadline between 25 ms and 275 ms continues after promotion and stops at caller deadline.
let dl_mid: u64 = 100_000_000;
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resize = true;
let mid_eff1: u64 = host_effective_deadline(&h, dl_mid);
let mid_cont1: bool = host_continue_after_timeout_at(&mut h, dl_mid, true, cap1);
let mid_eff2: u64 = host_effective_deadline(&h, dl_mid);
let mid_stop: bool = !host_continue_after_timeout_at(&mut h, dl_mid, true, dl_mid);
let mid_still_osc: bool = r7_host_is_osc(&h) && h.pending_resize;
r7_reset_host_frame(&mut h);
h.pending_resize = false;
// 4. Finite deadline past 275 ms continues at 25 ms and clamps the next wait to 275 ms.
let dl_far: u64 = 300_000_000;
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resize = true;
let far_cont1: bool = host_continue_after_timeout_at(&mut h, dl_far, true, cap1);
let far_eff2: u64 = host_effective_deadline(&h, dl_far);
let far_cont2: bool = host_continue_after_timeout_at(&mut h, dl_far, true, cap2);
let far_done: bool = r7_host_is_idle(&h) && !host_defer_report(&h);
h.pending_resize = false;
// 5. Deadlines at/before the 25 ms cap do not continue past caller expiry.
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resize = true;
let eq_stop: bool = !host_continue_after_timeout_at(&mut h, cap1, true, cap1) && r7_host_is_osc(&h);
r7_reset_host_frame(&mut h);
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
let btwn_stop: bool = !host_continue_after_timeout_at(&mut h, 26_000_000, true, 26_000_000) && r7_host_is_osc(&h);
r7_reset_host_frame(&mut h);
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
let early_stop: bool = !host_continue_after_timeout_at(&mut h, 20_000_000, true, 20_000_000) && matches!(h.frame_stream.cursor.mode, InputMode::Key) && host_has_committed_frame(&h);
r7_reset_host_frame(&mut h);
h.pending_resize = false;
// 6. Stall straight past `str_due`, `StPend` (`ESC P 1`) with resume, Windows `has_pending = false`, and bare `ESC]`.
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resize = true;
let stall_ok: bool = host_continue_after_timeout_at(&mut h, 0, true, cap2) && r7_host_is_idle(&h) && !host_defer_report(&h);
h.pending_resize = false;
host_note_input_bytes_at(&mut h, b"\x1bP1", 0, false);
h.pending_resume = true;
let st_cont1: bool = host_continue_after_timeout_at(&mut h, 0, true, cap1);
let st_prom: bool = r7_host_is_st(&h) && host_frame_deadline(&h) == str_due && host_effective_deadline(&h, 0) == cap2;
let st_cont2: bool = host_continue_after_timeout_at(&mut h, 0, true, cap2) && r7_host_is_idle(&h);
h.pending_resume = false;
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
h.pending_resume = true;
let win_prom_cont: bool = host_continue_after_timeout_at(&mut h, 0, false, cap1) && r7_host_is_osc(&h);
let win_exp_stop: bool = !host_continue_after_timeout_at(&mut h, 0, false, cap2) && r7_host_is_idle(&h);
h.pending_resume = false;
host_note_input_bytes_at(&mut h, b"\x1b]", 0, false);
h.pending_resize = true;
let bare_ok: bool = host_continue_after_timeout_at(&mut h, 0, true, cap1) && r7_host_is_idle(&h) && !host_defer_report(&h);
h.pending_resize = false;
// 7. On POSIX, real-pipe Host.read_from waits past the internal promotion cap for both a
//    finite deadline and an indefinite `read(0)` wait.
let mut p_made: bool = true;
let mut p_fin_ok: bool = true;
let mut p_bel_ok: bool = true;
let mut p_inf_ok: bool = true;
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
p_made = match 'try_25: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if p_made {
let mut hp: Host = host_from_fds(fds.read, -1);
let mut buf: [u8; 64] = [0u8; 64];
let t0: u64 = hp.now();
let pend_due0: u64 = t0 + 5_000_000;
host_note_input_bytes_at(&mut hp, b"\x1b]1", t0, false);
r7_set_host_deadline(&mut hp, pend_due0);
hp.pending_resize = true;
let dl_fin: u64 = t0 + 25_000_000;
let rc_fin: i64 = hp.read_from(fds.read, dl_fin, &mut buf);
let after_fin: u64 = hp.now();
p_fin_ok = rc_fin == 0 && after_fin >= dl_fin && r7_host_is_osc(&hp) && hp.pending_resize && host_frame_deadline(&hp) == pend_due0 + REPLY_TIMEOUT_NS;
let wrote_bel: bool = match 'try_26: {
Ok((match rt::host::os::libc::write(fds.write, b"\x07") { Ok(v) => v, Err(e) => break 'try_26 Err(e) }) == 1)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let rc_bel: i64 = hp.read_from(fds.read, 0, &mut buf);
let got_bel: u8 = buf[0];
let rc_emit: i64 = hp.read_from(fds.read, 0, &mut buf);
p_bel_ok = wrote_bel && rc_bel == 1 && got_bel == 7 && rc_emit >= 6 && &buf[..6] == b"\x1b[=48;" && !hp.pending_resize && !host_defer_report(&hp);
let t1: u64 = hp.now();
let pend_due1: u64 = t1 + 5_000_000;
host_note_input_bytes_at(&mut hp, b"\x1b]1", t1, false);
r7_set_host_deadline(&mut hp, pend_due1);
hp.pending_resize = true;
let rc_inf: i64 = hp.read(0, &mut buf);
let after_inf: u64 = hp.now();
p_inf_ok = rc_inf >= 6 && &buf[..6] == b"\x1b[=48;" && !hp.pending_resize && !host_defer_report(&hp) && after_inf >= pend_due1 + REPLY_TIMEOUT_NS;
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
}
host_disarm(&mut h);
let _ = Host::close(h);
assert_eq!(inf_eff1, cap1);
assert!(inf_cont1);
assert!(inf_prom);
assert_eq!(inf_eff2, cap2);
assert!(inf_no_spin);
assert!(inf_cont2);
assert!(inf_done);
assert!(bel_cont);
assert!(bel_closed);
assert_eq!(mid_eff1, cap1);
assert!(mid_cont1);
assert_eq!(mid_eff2, dl_mid);
assert!(mid_stop);
assert!(mid_still_osc);
assert!(far_cont1);
assert_eq!(far_eff2, cap2);
assert!(far_cont2);
assert!(far_done);
assert!(eq_stop);
assert!(btwn_stop);
assert!(early_stop);
assert!(stall_ok);
assert!(st_cont1);
assert!(st_prom);
assert!(st_cont2);
assert!(win_prom_cont);
assert!(win_exp_stop);
assert!(bare_ok);
assert!(p_made);
assert!(p_fin_ok);
assert!(p_bel_ok);
assert!(p_inf_ok);
Ok(())
}
});
}

#[test]
fn r7_promoted_string_aligns_deadline_with_decoder_and_expires_on_host_report_without_tick() {
rt::testing::check(|| {
let t5: u64 = 5_000_000;
let t10: u64 = 10_000_000;
let t25: u64 = ESC_TIMEOUT_NS;
let t30: u64 = 30_000_000;
let t35: u64 = 35_000_000;
let t100: u64 = 100_000_000;
let t200: u64 = 200_000_000;
let t250: u64 = REPLY_TIMEOUT_NS;
let t275: u64 = ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let t280: u64 = 280_000_000;
let t285: u64 = t10 + ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let t300: u64 = 300_000_000;
let t350: u64 = t100 + REPLY_TIMEOUT_NS;
let rep: &[u8] = b"\x1b[=48;30;100;0;0t";
let want_resize: Event = Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false };
let esc_key: Event = ti_key(KEY_ESCAPE, 0);
{
let mut h: Host = host_from_fds(-1, -1);
// 1. Un-ticked decoder: `ESC]1` at 0 ms -> promoted at 30 ms -> `ESC[200~` at 100 ms:
//    Host, InputStream, and Screen all stay in OSC anchored at `25 + 250 = 275 ms` (NOT
//    350 ms). Extra payload at 200 ms does not slide past 275 ms. Resize stays deferred
//    until 275 ms and emits at 275 ms; decoding resize + `'a'` yields both cleanly.
let mut s1: InputStream = input_stream();
let mut b1: Bytes = Bytes::with_capacity(64);
let mut u1: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
rt::push_bytes(&mut b1, b"\x1b]1");
let _ = r7_decode(&mut s1, &b1, 0);
u1.keys_from_start();
let _ = u1.read_event_at(b"\x1b]1", 0);
h.pending_resize = true;
let prom_30: bool = host_continue_after_timeout_at(&mut h, 0, true, t30) && r7_host_is_osc(&h) && host_frame_deadline(&h) == t275 && h.frame_stream.cursor.saved_len == 0;
host_note_input_bytes_at(&mut h, b"\x1b[200~", t100, false);
rt::push_bytes(&mut b1, b"\x1b[200~");
let s1_100: bool = matches!(r7_decode(&mut s1, &b1, t100), Event::None) && matches!(s1.cursor.mode, InputMode::String { .. }) && s1.wait_deadline(0) == t275;
u1.keys_from_start();
let u1_100: bool = matches!(u1.read_event_at(b"\x1b[200~", t100), Event::None) && matches!(u1.keys.mode, InputMode::String { .. }) && u1.wait_deadline(0) == t275;
let h1_100: bool = r7_host_is_osc(&h) && !host_in_paste(&h) && host_frame_deadline(&h) == t275 && host_defer_cap_ns(&h) == t275 && host_effective_deadline(&h, 0) == t275;
host_note_input_bytes_at(&mut h, b"x", t200, false);
rt::push_bytes(&mut b1, b"x");
let _ = r7_decode(&mut s1, &b1, t200);
u1.keys_from_start();
let _ = u1.read_event_at(b"x", t200);
let h1_no_slide: bool = r7_host_is_osc(&h) && host_frame_deadline(&h) == t275 && s1.wait_deadline(0) == t275 && u1.wait_deadline(0) == t275;
let h1_hold_before: bool = !host_continue_after_timeout_at(&mut h, 0, true, t275 - 1) && host_defer_report(&h);
let h1_emit_275: bool = host_continue_after_timeout_at(&mut h, 0, true, t275) && r7_host_is_idle(&h) && !host_defer_report(&h);
h.pending_resize = false;
rt::push_bytes(&mut b1, rep);
let s1_res: bool = r7_decode_report(&mut s1, &b1, t275) == want_resize && matches!(s1.cursor.mode, InputMode::Key) && s1.deadline == 0 && s1.cursor.saved_len == 0;
rt::push_bytes(&mut b1, b"a");
let s1_key: bool = r7_decode(&mut s1, &b1, t275) == ti_typed(b'a' as u32, 0) && s1.deadline == 0;
r7_keys_report(&mut u1, &mut h);
let u1_res: bool = u1.read_event_at(rep, t275) == want_resize && matches!(u1.keys.mode, InputMode::Key) && u1.esc_due == 0 && u1.keys.saved_len == 0 && u1.cols == 100 && u1.rows == 30;
u1.keys_from_start();
let u1_key: bool = u1.read_event_at(b"a", t275) == ti_typed(b'a' as u32, 0) && u1.esc_due == 0;
// Un-ticked Host matches un-ticked decoder at both 100 ms (stays OSC until 275 ms) and
// 300 ms (past 275 ms: expires orphaned `ESC]1` and enters paste on `ESC[200~`).
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
host_note_input_bytes_at(&mut h, b"\x1b[200~", t100, false);
let h_untick_100: bool = r7_host_is_osc(&h) && !host_in_paste(&h) && host_frame_deadline(&h) == t275;
r7_reset_host_frame(&mut h);
let mut s1l: InputStream = input_stream();
let mut b1l: Bytes = Bytes::with_capacity(64);
let mut u1l: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
rt::push_bytes(&mut b1l, b"\x1b]1");
let _ = r7_decode(&mut s1l, &b1l, 0);
u1l.keys_from_start();
let _ = u1l.read_event_at(b"\x1b]1", 0);
host_note_input_bytes_at(&mut h, b"\x1b[200~", t300, false);
rt::push_bytes(&mut b1l, b"\x1b[200~");
let _ = r7_decode(&mut s1l, &b1l, t300);
u1l.keys_from_start();
let _ = u1l.read_event_at(b"\x1b[200~", t300);
let untick_300_paste: bool = host_in_paste(&h) && host_frame_deadline(&h) == t300 + PASTE_TIMEOUT_NS && matches!(s1l.cursor.mode, InputMode::Paste { .. }) && s1l.wait_deadline(0) == t300 + PASTE_TIMEOUT_NS && matches!(u1l.keys.mode, InputMode::Paste { .. }) && u1l.wait_deadline(0) == t300 + PASTE_TIMEOUT_NS;
r7_reset_host_frame(&mut h);
// 2. Same alignment when `ESC P 1` promotes to `St` at exact `ESC_TIMEOUT_NS` (25 ms).
let mut s2: InputStream = input_stream();
let mut b2: Bytes = Bytes::with_capacity(64);
host_note_input_bytes_at(&mut h, b"\x1bP1", 0, false);
rt::push_bytes(&mut b2, b"\x1bP1");
let _ = r7_decode(&mut s2, &b2, 0);
h.pending_resize = true;
let prom_st: bool = host_continue_after_timeout_at(&mut h, 0, true, t25) && r7_host_is_st(&h) && host_frame_deadline(&h) == t275 && h.frame_stream.cursor.saved_len == 0;
host_note_input_bytes_at(&mut h, b"\x1b[200~", t100, false);
rt::push_bytes(&mut b2, b"\x1b[200~");
let s2_100: bool = matches!(r7_decode(&mut s2, &b2, t100), Event::None) && s2.wait_deadline(0) == t275;
let h2_100: bool = r7_host_is_st(&h) && !host_in_paste(&h) && host_frame_deadline(&h) == t275;
let h2_emit_275: bool = host_continue_after_timeout_at(&mut h, 0, true, t275) && !host_defer_report(&h);
h.pending_resize = false;
rt::push_bytes(&mut b2, rep);
let s2_res: bool = r7_decode_report(&mut s2, &b2, t275) == want_resize && matches!(s2.cursor.mode, InputMode::Key);
// 3. Directly committed live `OSC 11` keeps its absolute deadline on `ESC[200~` (no paste,
//    no extension past `REPLY_TIMEOUT_NS`).
let mut s3: InputStream = input_stream();
let mut b3: Bytes = Bytes::with_capacity(64);
host_note_input_bytes_at(&mut h, b"\x1b]11;rgb:aa/", 0, false);
rt::push_bytes(&mut b3, b"\x1b]11;rgb:aa/");
let _ = r7_decode(&mut s3, &b3, 0);
host_note_input_bytes_at(&mut h, b"\x1b[200~", t100, false);
rt::push_bytes(&mut b3, b"\x1b[200~");
let _ = r7_decode(&mut s3, &b3, t100);
let live_osc_ok: bool = r7_host_is_osc(&h) && !host_in_paste(&h) && host_frame_deadline(&h) == t250 && matches!(s3.cursor.mode, InputMode::String { .. }) && s3.wait_deadline(0) == t250;
r7_reset_host_frame(&mut h);
// 4. Multi-byte promoted prefix: `ESC]1` -> promote at 25 ms -> `'0'` at 100 ms on an
//    un-ticked decoder promotes at 25 ms so both Host and decoder stay on 275 ms (NOT 375),
//    and `ESC[200~` at 280 ms enters paste on both.
let mut s4: InputStream = input_stream();
let mut b4: Bytes = Bytes::with_capacity(64);
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
rt::push_bytes(&mut b4, b"\x1b]1");
let _ = r7_decode(&mut s4, &b4, 0);
h.pending_resize = true;
let _ = host_continue_after_timeout_at(&mut h, 0, true, t25);
host_note_input_bytes_at(&mut h, b"0", t100, false);
rt::push_bytes(&mut b4, b"0");
let _ = r7_decode(&mut s4, &b4, t100);
let h4_wait: bool = r7_host_is_osc(&h) && host_frame_deadline(&h) == t275 && matches!(s4.cursor.mode, InputMode::String { .. }) && s4.wait_deadline(0) == t275 && !host_continue_after_timeout_at(&mut h, 0, true, t275 - 1);
let h4_emit: bool = host_continue_after_timeout_at(&mut h, 0, true, t275) && !host_defer_report(&h);
h.pending_resize = false;
host_note_input_bytes_at(&mut h, b"\x1b[200~", t280, false);
rt::push_bytes(&mut b4, b"\x1b[200~");
let _ = r7_decode(&mut s4, &b4, t280);
let s4_paste: bool = host_in_paste(&h) && matches!(s4.cursor.mode, InputMode::Paste { .. });
r7_reset_host_frame(&mut h);
// 5. Expired `InputMode.String` with a saved leading key prefix flushes the saved key
//    before the arriving host report on both InputStream and Screen.
let mut s5: InputStream = input_stream();
let mut b5: Bytes = Bytes::with_capacity(64);
let mut u5: Screen = r7_screen();
rt::push_bytes(&mut b5, b"\x1b\x1b]1");
let _ = r7_decode(&mut s5, &b5, 0);
rt::push_bytes(&mut b5, b"\x1b[200~");
let s5_armed: bool = matches!(r7_decode(&mut s5, &b5, t100), Event::None) && matches!(s5.cursor.mode, InputMode::String { .. }) && s5.cursor.saved_len == 1 && s5.wait_deadline(0) == t275;
rt::push_bytes(&mut b5, rep);
let s5_esc: bool = r7_decode_report(&mut s5, &b5, t275) == esc_key && s5.cursor.saved_len == 0;
let s5_res: bool = r7_decode_report(&mut s5, &b5, t275) == want_resize && s5.deadline == 0;
u5.keys_from_start();
let _ = u5.read_event_at(b"\x1b\x1b]1", 0);
u5.keys_from_start();
let u5_armed: bool = matches!(u5.read_event_at(b"\x1b[200~", t100), Event::None) && matches!(u5.keys.mode, InputMode::String { .. }) && u5.keys.saved_len == 1 && u5.wait_deadline(0) == t275;
r7_keys_report(&mut u5, &mut h);
let u5_esc: bool = u5.read_event_at(rep, t275) == esc_key && u5.keys.saved_len == 0;
let u5_res: bool = u5.read_event_at(b"", t275) == want_resize && u5.esc_due == 0;
// 6. Ticked decoder: `ESC]1` at 0 ms -> tick at 25 ms (due 275 ms) -> byte `'x'` at 100 ms
//    -> `ESC[200~` at 280 ms: BOTH Host and decoder enter paste (neither stuck until 350).
let mut s6: InputStream = input_stream();
let mut b6: Bytes = Bytes::with_capacity(64);
let mut u6: Screen = r7_screen();
host_note_input_bytes_at(&mut h, b"\x1b]1", 0, false);
rt::push_bytes(&mut b6, b"\x1b]1");
let _ = r7_decode(&mut s6, &b6, 0);
u6.keys_from_start();
let _ = u6.read_event_at(b"\x1b]1", 0);
host_expire_framing_at(&mut h, t25);
let _ = r7_decode(&mut s6, &b6, t25);
let _ = u6.read_event_at(b"", t25);
let t6_at_25: bool = r7_host_is_osc(&h) && host_frame_deadline(&h) == t275 && matches!(s6.cursor.mode, InputMode::String { .. }) && s6.wait_deadline(0) == t275 && matches!(u6.keys.mode, InputMode::String { .. }) && u6.wait_deadline(0) == t275;
host_note_input_bytes_at(&mut h, b"x", t100, false);
rt::push_bytes(&mut b6, b"x");
let _ = r7_decode(&mut s6, &b6, t100);
u6.keys_from_start();
let _ = u6.read_event_at(b"x", t100);
let t6_at_100: bool = host_frame_deadline(&h) == t275 && s6.wait_deadline(0) == t275 && u6.wait_deadline(0) == t275;
host_note_input_bytes_at(&mut h, b"\x1b[200~", t280, false);
rt::push_bytes(&mut b6, b"\x1b[200~");
let _ = r7_decode(&mut s6, &b6, t280);
u6.keys_from_start();
let _ = u6.read_event_at(b"\x1b[200~", t280);
let t6_paste: bool = host_in_paste(&h) && matches!(s6.cursor.mode, InputMode::Paste { .. }) && matches!(u6.keys.mode, InputMode::Paste { .. });
r7_reset_host_frame(&mut h);
// 7. Clock skew (10 ms): Host expires `ESC]1` at 275 ms while decoder stamped at 10 ms
//    (due 285 ms), both ticked and un-ticked; coalesced `rep + 'a'` at 275 ms emits
//    `Event.Resize` and `'a'` (not swallowed) on both InputStream and Screen.
let mut s7t: InputStream = input_stream();
let mut b7t: Bytes = Bytes::with_capacity(64);
let mut u7t: Screen = r7_screen();
rt::push_bytes(&mut b7t, b"\x1b]1");
let _ = r7_decode(&mut s7t, &b7t, t10);
let _ = r7_decode(&mut s7t, &b7t, t35);
u7t.keys_from_start();
let _ = u7t.read_event_at(b"\x1b]1", t10);
let _ = u7t.read_event_at(b"", t35);
let s7t_due: bool = s7t.wait_deadline(0) == t285 && u7t.wait_deadline(0) == t285;
let rep_a: &[u8] = b"\x1b[=48;30;100;0;0ta";
rt::push_bytes(&mut b7t, rep_a);
let s7t_ok: bool = r7_decode_report(&mut s7t, &b7t, t275) == want_resize && r7_decode(&mut s7t, &b7t, t275) == ti_typed(b'a' as u32, 0) && matches!(s7t.cursor.mode, InputMode::Key) && s7t.deadline == 0;
r7_keys_report(&mut u7t, &mut h);
let u7t_ok: bool = u7t.read_event_at(rep_a, t275) == want_resize && u7t.read_event_at(b"", t275) == ti_typed(b'a' as u32, 0) && matches!(u7t.keys.mode, InputMode::Key) && u7t.esc_due == 0;
let mut s7u: InputStream = input_stream();
let mut b7u: Bytes = Bytes::with_capacity(64);
let mut u7u: Screen = r7_screen();
rt::push_bytes(&mut b7u, b"\x1b]1");
let _ = r7_decode(&mut s7u, &b7u, t10);
u7u.keys_from_start();
let _ = u7u.read_event_at(b"\x1b]1", t10);
rt::push_bytes(&mut b7u, rep_a);
let s7u_ok: bool = r7_decode_report(&mut s7u, &b7u, t275) == want_resize && r7_decode(&mut s7u, &b7u, t275) == ti_typed(b'a' as u32, 0) && matches!(s7u.cursor.mode, InputMode::Key) && s7u.deadline == 0;
r7_keys_report(&mut u7u, &mut h);
let u7u_ok: bool = u7u.read_event_at(rep_a, t275) == want_resize && u7u.read_event_at(b"", t275) == ti_typed(b'a' as u32, 0) && matches!(u7u.keys.mode, InputMode::Key) && u7u.esc_due == 0;
// Direct OSC 11, saved key prefix, and `ESC[20` under 10 ms skew all flush cleanly;
// split UTF-8 (not deferred by Host) still survives an intervening report before 25 ms;
// non-promotable `ESC` + `]x` at 100 ms stays on 350 ms on both Host and decoder.
let mut s7d: InputStream = input_stream();
let mut b7d: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b7d, b"\x1b]11;rgb:aa/");
let _ = r7_decode(&mut s7d, &b7d, t10);
rt::push_bytes(&mut b7d, rep_a);
let s7d_ok: bool = r7_decode_report(&mut s7d, &b7d, t250) == want_resize && r7_decode(&mut s7d, &b7d, t250) == ti_typed(b'a' as u32, 0);
let mut s7k: InputStream = input_stream();
let mut b7k: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b7k, b"\x1b\x1b]1");
let _ = r7_decode(&mut s7k, &b7k, t10);
let _ = r7_decode(&mut s7k, &b7k, t35);
rt::push_bytes(&mut b7k, rep);
let s7k_ok: bool = r7_decode_report(&mut s7k, &b7k, t275) == esc_key && s7k.cursor.saved_len == 0 && r7_decode_report(&mut s7k, &b7k, t275) == want_resize;
let mut s7p: InputStream = input_stream();
let mut b7p: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b7p, b"\x1b[20");
let _ = r7_decode(&mut s7p, &b7p, t10);
rt::push_bytes(&mut b7p, rep);
let s7p_u: bool = matches!(r7_decode_report(&mut s7p, &b7p, t25), Event::Unknown(_)) && s7p.cursor.saved_len == 0;
let s7p_r: bool = r7_decode_report(&mut s7p, &b7p, t25) == want_resize;
rt::push_bytes(&mut b7p, b"0~");
let s7p_ok: bool = s7p_u && s7p_r && r7_decode(&mut s7p, &b7p, t25) == ti_typed(b'0' as u32, 0) && r7_decode(&mut s7p, &b7p, t25) == ti_typed(b'~' as u32, 0);
let mut s7utf: InputStream = input_stream();
let mut b7utf: Bytes = Bytes::with_capacity(64);
rt::push_byte(&mut b7utf, 0xc3);
let _ = r7_decode(&mut s7utf, &b7utf, 0);
rt::push_bytes(&mut b7utf, rep);
rt::push_byte(&mut b7utf, 0xa9);
let s7utf_ok: bool = r7_decode_report(&mut s7utf, &b7utf, t5) == want_resize && r7_decode(&mut s7utf, &b7utf, t5) == ti_typed(0xe9, 0);
let mut s7esc: InputStream = input_stream();
let mut b7esc: Bytes = Bytes::with_capacity(64);
host_note_input_bytes_at(&mut h, b"\x1b", 0, false);
rt::push_bytes(&mut b7esc, b"\x1b");
let _ = r7_decode(&mut s7esc, &b7esc, 0);
host_note_input_bytes_at(&mut h, b"]x", t100, false);
rt::push_bytes(&mut b7esc, b"]x");
let _ = r7_decode(&mut s7esc, &b7esc, t100);
let non_prom_ok: bool = r7_host_is_osc(&h) && host_frame_deadline(&h) == t350 && matches!(s7esc.cursor.mode, InputMode::String { .. }) && s7esc.wait_deadline(0) == t350;
r7_reset_host_frame(&mut h);
host_disarm(&mut h);
let _ = Host::close(h);
assert!(prom_30);
assert!(s1_100);
assert!(u1_100);
assert!(h1_100);
assert!(h1_no_slide);
assert!(h1_hold_before);
assert!(h1_emit_275);
assert!(s1_res);
assert!(s1_key);
assert!(u1_res);
assert!(u1_key);
assert!(h_untick_100);
assert!(untick_300_paste);
assert!(prom_st);
assert!(s2_100);
assert!(h2_100);
assert!(h2_emit_275);
assert!(s2_res);
assert!(live_osc_ok);
assert!(h4_wait);
assert!(h4_emit);
assert!(s4_paste);
assert!(s5_armed);
assert!(s5_esc);
assert!(s5_res);
assert!(u5_armed);
assert!(u5_esc);
assert!(u5_res);
assert!(t6_at_25);
assert!(t6_at_100);
assert!(t6_paste);
assert!(s7t_due);
assert!(s7t_ok);
assert!(u7t_ok);
assert!(s7u_ok);
assert!(u7u_ok);
assert!(s7d_ok);
assert!(s7k_ok);
assert!(s7p_ok);
assert!(s7utf_ok);
assert!(non_prom_ok);
Ok(())
}
});
}

pub(crate) fn r7_win_wait_at_20(eff: u64, cap: u64, t20: u64, t25: u64) -> bool {
let mut st: WinConsoleState = win_console_empty();
let mut pr: bool = true;
let mut rep_flag: bool = false;
let mut big: [u8; 64] = [0u8; 64];
let mut w_ms: Vec<u32> = Vec::new();
let rc: i64 = win_host_read_loop(&mut st, &mut pr, &mut rep_flag, true, t20, eff, cap, &mut big, |ms| {
w_ms.push(ms);
(WIN_WAIT_TIMEOUT, t25)
}, || 0, |_batch, _want| 0, || winsize_cells(100, 30));
rc == 0 && !rep_flag && pr && w_ms.len() == 1 && w_ms[0] == 5
}

#[test]
fn r7_windows_expired_drain_keeps_reading_past_32_non_text_records_and_host_caps_read_0_at_25_ms() {
rt::testing::check(|| {
assert!(win_should_continue_zero_byte_batch(34, 32, 0));
assert!(win_should_continue_zero_byte_batch(32, 32, 0));
assert!(win_should_continue_zero_byte_batch(10, 4, 0));
assert!(!win_should_continue_zero_byte_batch(1, 1, 0));
assert!(!win_should_continue_zero_byte_batch(34, 0, 0));
assert!(!win_should_continue_zero_byte_batch(34, 32, WIN_EXPIRED_DRAIN_CAP));
let t20: u64 = 20_000_000;
let t25: u64 = ESC_TIMEOUT_NS;
let t_exp: u64 = REPLY_TIMEOUT_NS + 21_000_000;
let focus_rec: WinInputRecord = WinInputRecord { event_type: rt::sys::WIN_FOCUS_EVENT, pad: 0, d0: 1, d1: 0, d2: 0, d3: 0 };
let mut big: [u8; 64] = [0u8; 64];
{
let mut h: Host = host_from_fds(-1, -1);
// 1. At 271 ms, 32 non-text records followed by `0~` (34 queued) past an expired 250 ms CSI
//    deadline drains both batches with 0 ms waits and enters paste without emitting resize.
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
h.pending_resize = true;
let mut st1: WinConsoleState = win_console_empty();
let mut pr1: bool = h.pending_resize;
let mut rep1: bool = false;
let mut w1_ms: Vec<u32> = Vec::new();
let mut p1_step: u32 = 0;
let mut r1_step: u32 = 0;
let rc1: i64 = win_host_read_loop(&mut st1, &mut pr1, &mut rep1, host_defer_report(&h), t_exp, host_effective_deadline(&h, 0), host_defer_cap_ns(&h), &mut big, |ms| {
w1_ms.push(ms);
(WIN_WAIT_OBJECT_0, t_exp)
}, || {
p1_step = p1_step + 1;
if p1_step == 1 {
34
} else {
2
}
}, |batch, _want| {
r1_step = r1_step + 1;
if r1_step == 1 {
for i in 0u64..32 {
batch.items[i as usize] = focus_rec;
}
32
} else {
batch.items[0] = win_key_record(1, 1, 48);
batch.items[1] = win_key_record(1, 1, 126);
2
}
}, || winsize_cells(100, 30));
let drained_ok: bool = rc1 == 2 && !rep1 && pr1 && &big[..2] == b"0~" && w1_ms.len() == 2 && w1_ms[0] == 0 && w1_ms[1] == 0 && p1_step == 2 && r1_step == 2;
host_note_input_bytes_at(&mut h, b"0~", t_exp, false);
let entered_paste: bool = host_in_paste(&h) && host_defer_report(&h) && h.pending_resize;
r7_reset_host_frame(&mut h);
// 2. Exactly 32 non-text records with nothing queued after probes once more at 0 ms and
//    returns 0 cleanly once the console reports timeout.
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
let mut st2: WinConsoleState = win_console_empty();
let mut pr2: bool = true;
let mut rep2: bool = false;
let mut w2_ms: Vec<u32> = Vec::new();
let rc2: i64 = win_host_read_loop(&mut st2, &mut pr2, &mut rep2, host_defer_report(&h), t_exp, host_effective_deadline(&h, 0), host_defer_cap_ns(&h), &mut big, |ms| {
w2_ms.push(ms);
let rc = if w2_ms.len() == 1 {
WIN_WAIT_OBJECT_0
} else {
WIN_WAIT_TIMEOUT
};
(rc, t_exp)
}, || 32, |batch, _want| {
for i in 0u64..32 {
batch.items[i as usize] = focus_rec;
}
32
}, || winsize_cells(100, 30));
let empty_tail_ok: bool = rc2 == 0 && !rep2 && pr2 && w2_ms.len() == 2 && w2_ms[0] == 0 && w2_ms[1] == 0;
r7_reset_host_frame(&mut h);
h.pending_resize = false;
// 3. `ESC` and SS3 (`ESC O 1`) at 0 ms with pending resizes at 20 ms pass 5 ms remaining
//    (exact `ESC_TIMEOUT_NS` = 25 ms, NOT 10 ms / 30 ms) to both `host_wait_timeout_ns`
//    and `win_wait_timeout_ms` / `win_host_read_loop` and unblock at 25 ms; `ESC[20` holds
//    directly to `REPLY_TIMEOUT_NS` (250 ms; 230 ms left at 20 ms, 5 ms left at 245 ms).
assert_eq!(host_wait_timeout_ns(t20, 0), -1);
assert_eq!(host_wait_timeout_ns(t25, t25), 0);
host_note_input_bytes_at(&mut h, b"\x1b", 0, false);
host_expire_framing_at(&mut h, t20);
h.pending_resize = true;
let esc_cap: u64 = host_defer_cap_ns(&h);
let esc_eff: u64 = host_effective_deadline(&h, 0);
let esc_wait_ok: bool = esc_cap == t25 && esc_eff == t25 && host_effective_deadline(&h, t20) == t20 && host_wait_timeout_ns(t20, esc_eff) == 5_000_000 && host_wait_timeout_ns(t20, host_effective_deadline(&h, t20)) == 0 && win_wait_timeout_ms(t20, esc_eff) == 5 && r7_win_wait_at_20(esc_eff, esc_cap, t20, t25) && host_continue_after_timeout_at(&mut h, 0, true, t25) && !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
host_expire_framing_at(&mut h, t20);
h.pending_resize = true;
let csi_cap: u64 = host_defer_cap_ns(&h);
let csi_eff: u64 = host_effective_deadline(&h, 0);
let t245: u64 = REPLY_TIMEOUT_NS - 5_000_000;
let csi_wait_ok: bool = csi_cap == REPLY_TIMEOUT_NS && csi_eff == REPLY_TIMEOUT_NS && host_wait_timeout_ns(t20, csi_eff) == 230_000_000 && win_wait_timeout_ms(t20, csi_eff) == 230 && r7_win_wait_at_20(csi_eff, csi_cap, t245, REPLY_TIMEOUT_NS) && !host_continue_after_timeout_at(&mut h, 0, true, t25) && host_defer_report(&h) && host_continue_after_timeout_at(&mut h, 0, true, REPLY_TIMEOUT_NS) && !host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1bO1", 0, false);
host_expire_framing_at(&mut h, t20);
h.pending_resize = true;
let ss3_cap: u64 = host_defer_cap_ns(&h);
let ss3_eff: u64 = host_effective_deadline(&h, 0);
let ss3_wait_ok: bool = ss3_cap == t25 && ss3_eff == t25 && host_wait_timeout_ns(t20, ss3_eff) == 5_000_000 && win_wait_timeout_ms(t20, ss3_eff) == 5 && r7_win_wait_at_20(ss3_eff, ss3_cap, t20, t25) && host_continue_after_timeout_at(&mut h, 0, true, t25) && !host_defer_report(&h);
h.pending_resize = false;
// Mid-wait Windows resize arriving at 20 ms while `ESC` is open clamps the remaining wait
// to exact 5 ms (NOT 10 ms).
let mut st_mid: WinConsoleState = win_console_empty();
let mut pr_mid: bool = false;
let mut rep_mid: bool = false;
let mut w_mid: Vec<u32> = Vec::new();
let rc_mid: i64 = win_host_read_loop(&mut st_mid, &mut pr_mid, &mut rep_mid, true, 0, 0, t25, &mut big, |ms| {
w_mid.push(ms);
if w_mid.len() == 1 {
(WIN_WAIT_OBJECT_0, t20)
} else {
(WIN_WAIT_TIMEOUT, t25)
}
}, || 1, |batch, _want| {
batch.items[0] = win_resize_record(100, 30);
1
}, || winsize_cells(100, 30));
let win_mid_ok: bool = rc_mid == 0 && pr_mid && !rep_mid && w_mid.len() == 2 && w_mid[0] == WIN_INFINITE_WAIT && w_mid[1] == 5;
// 4. On POSIX, real-pipe `Host.read_from(fd, 0)` with lone `ESC` and pending resize
//    emits the synthetic resize report once `ESC_TIMEOUT_NS` elapses (both when called
//    20 ms into the window with 5 ms remaining and immediately after reading `ESC`).
let mut p_made: bool = true;
let mut p_20ms_ok: bool = true;
let mut p_full_ok: bool = true;
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
p_made = match 'try_29: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if p_made {
let mut hp: Host = host_from_fds(fds.read, -1);
let now0: u64 = hp.now();
let base0: u64 = if now0 > t20 {
now0 - t20
} else {
0
};
host_note_input_bytes_at(&mut hp, b"\x1b", base0, false);
let due0: u64 = host_frame_deadline(&hp);
hp.pending_resize = true;
let rc_p0: i64 = hp.read_from(fds.read, 0, &mut big);
let after0: u64 = hp.now();
p_20ms_ok = due0 == base0 + t25 && rc_p0 >= 6 && &big[..6] == b"\x1b[=48;" && !hp.pending_resize && !host_defer_report(&hp) && after0 >= due0;
let t_start: u64 = hp.now();
let w_esc: bool = match 'try_30: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b") { Ok(v) => v, Err(e) => break 'try_30 Err(e) }) == 1)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n_esc: i64 = hp.read_from(fds.read, t_start + 1_000_000_000, &mut big);
let due1: u64 = host_frame_deadline(&hp);
hp.pending_resize = true;
let rc_p1: i64 = hp.read_from(fds.read, 0, &mut big);
let after1: u64 = hp.now();
p_full_ok = w_esc && n_esc == 1 && due1 >= t_start + t25 && rc_p1 >= 6 && &big[..6] == b"\x1b[=48;" && !hp.pending_resize && !host_defer_report(&hp) && after1 >= due1;
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
}
host_disarm(&mut h);
let _ = Host::close(h);
assert!(drained_ok);
assert!(entered_paste);
assert!(empty_tail_ok);
assert!(esc_wait_ok);
assert!(csi_wait_ok);
assert!(ss3_wait_ok);
assert!(win_mid_ok);
assert!(p_made);
assert!(p_20ms_ok);
assert!(p_full_ok);
Ok(())
}
});
}

#[test]
fn r7_raw_csi_48_payload_stays_untrusted_while_host_synthetic_reports_flush_across_skew() {
rt::testing::check(|| {
let t5: u64 = 5_000_000;
let t6: u64 = 6_000_000;
let t10: u64 = 10_000_000;
let t35: u64 = 35_000_000;
let t275: u64 = ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let t285: u64 = t10 + ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let osc: &[u8] = b"\x1b]0;title";
let rep: &[u8] = b"\x1b[=48;30;100;0;0t";
let rep_res: &[u8] = b"\x1b[=49;30;100;0;0t";
let paste: &[u8] = b"\x1b[200~";
let joined: &[u8] = b"\x1b]0;title\x1b[=48;30;100;0;0t\x1b[200~";
let mut one_ok: bool = false;
let mut raw_ok: bool = false;
let mut raw_res_ok: bool = false;
let mut pre_drain_ok: bool = false;
let mut inactive_reset_ok: bool = false;
let mut pipe_made: bool = true;
let mut pipe_raw_flag_ok: bool = true;
let mut pipe_raw_ok: bool = true;
let mut pipe_synth_flag_ok: bool = true;
let mut pipe_synth_unticked_ok: bool = true;
let mut pipe_synth_ticked_ok: bool = true;
let mut pipe_synth_stream_ok: bool = true;
let mut pipe_no_leak_ok: bool = true;
let mut pipe_timeout_reset_ok: bool = true;
let mut pipe_short_reset_ok: bool = true;
{
// 1. Single-chunk baseline: OSC containing raw `CSI =48;...t` and `ESC[200~` stays in OSC.
let mut h_one: Host = host_from_fds(-1, -1);
let mut s_one: InputStream = input_stream();
let mut b_one: Bytes = Bytes::with_capacity(64);
let mut u_one: Screen = r7_screen();
host_note_input_bytes_at(&mut h_one, joined, 0, false);
rt::push_bytes(&mut b_one, joined);
let so_ev: bool = matches!(r7_decode(&mut s_one, &b_one, 0), Event::None);
u_one.keys_from_start();
let uo_ev: bool = matches!(u_one.read_event_at(joined, 0), Event::None);
one_ok = so_ev && uo_ev && !host_in_paste(&h_one) && r7_host_is_osc(&h_one) && matches!(s_one.cursor.mode, InputMode::String { .. }) && matches!(u_one.keys.mode, InputMode::String { .. }) && !matches!(u_one.keys.mode, InputMode::Paste { .. });
host_disarm(&mut h_one);
let _ = Host::close(h_one);
// 2. Split raw chunks at 0 ms / 5 ms / 6 ms stay in OSC identically to single-chunk input.
let mut h_raw: Host = host_from_fds(-1, -1);
let mut s_raw: InputStream = input_stream();
let mut b_raw: Bytes = Bytes::with_capacity(64);
let mut u_raw: Screen = r7_screen();
host_note_input_bytes_at(&mut h_raw, osc, 0, false);
rt::push_bytes(&mut b_raw, osc);
let sr1: bool = matches!(r7_decode(&mut s_raw, &b_raw, 0), Event::None);
u_raw.keys_from_start();
let ur1: bool = matches!(u_raw.read_event_at(osc, 0), Event::None);
host_note_input_bytes_at(&mut h_raw, rep, t5, false);
rt::push_bytes(&mut b_raw, rep);
let sr2: bool = matches!(r7_decode(&mut s_raw, &b_raw, t5), Event::None);
u_raw.keys_from_start();
let ur2: bool = matches!(u_raw.read_event_at(rep, t5), Event::None);
host_note_input_bytes_at(&mut h_raw, paste, t6, false);
rt::push_bytes(&mut b_raw, paste);
let sr3: bool = matches!(r7_decode(&mut s_raw, &b_raw, t6), Event::None);
u_raw.keys_from_start();
let ur3: bool = matches!(u_raw.read_event_at(paste, t6), Event::None);
raw_ok = sr1 && sr2 && sr3 && ur1 && ur2 && ur3 && !host_in_paste(&h_raw) && r7_host_is_osc(&h_raw) && matches!(s_raw.cursor.mode, InputMode::String { .. }) && matches!(u_raw.keys.mode, InputMode::String { .. }) && !matches!(u_raw.keys.mode, InputMode::Paste { .. }) && !u_raw.pending_report;
// Raw `CSI =49;...t` inside OSC also remains untrusted.
let mut s_res: InputStream = input_stream();
let mut b_res: Bytes = Bytes::with_capacity(64);
let mut u_res: Screen = r7_screen();
rt::push_bytes(&mut b_res, osc);
let rr1: bool = matches!(r7_decode(&mut s_res, &b_res, 0), Event::None);
u_res.keys_from_start();
let urr1: bool = matches!(u_res.read_event_at(osc, 0), Event::None);
rt::push_bytes(&mut b_res, rep_res);
let rr2: bool = matches!(r7_decode(&mut s_res, &b_res, t5), Event::None);
u_res.keys_from_start();
let urr2: bool = matches!(u_res.read_event_at(rep_res, t5), Event::None);
rt::push_bytes(&mut b_res, paste);
let rr3: bool = matches!(r7_decode(&mut s_res, &b_res, t6), Event::None);
u_res.keys_from_start();
let urr3: bool = matches!(u_res.read_event_at(paste, t6), Event::None);
raw_res_ok = rr1 && rr2 && rr3 && urr1 && urr2 && urr3 && matches!(s_res.cursor.mode, InputMode::String { .. }) && !s_res.cursor.resumed && matches!(u_res.keys.mode, InputMode::String { .. }) && !u_res.keys.resumed;
// 3. `Screen.pending_report` stays active across a buffered pre-report prefix drain until
//    the synthetic report itself is decoded (or the buffer finishes / returns None).
let mut u_pre: Screen = r7_screen();
u_pre.keys_from_start();
let up1: bool = u_pre.read_event_at(b"ab\x1b", 0) == ti_typed(b'a' as u32, 0);
r7_keys_report(&mut u_pre, &mut h_raw);
let up2: bool = u_pre.read_event_at(rep, t35) == ti_typed(b'b' as u32, 0) && u_pre.pending_report;
let up3: bool = u_pre.read_event_at(b"", t35) == ti_key(KEY_ESCAPE, 0) && u_pre.pending_report;
let up4: bool = matches!(u_pre.read_event_at(b"", t35), Event::Resize { .. }) && !u_pre.pending_report;
u_pre.keys_from_start();
let up5: bool = matches!(u_pre.read_event_at(b"\x1b]0;x", t35 + 1), Event::None);
u_pre.keys_from_start();
let up6: bool = matches!(u_pre.read_event_at(rep, t35 + 2), Event::None) && matches!(u_pre.keys.mode, InputMode::String { .. }) && !u_pre.pending_report;
r7_keys_report(&mut u_pre, &mut h_raw);
let up7: bool = matches!(u_pre.read_event_at(b"", t35 + 3), Event::None) && !u_pre.pending_report;
pre_drain_ok = up1 && up2 && up3 && up4 && up5 && up6 && up7;
// Inactive `Host.read_from` clears `last_read_was_report`.
let mut buf_in: [u8; 64] = [0u8; 64];
h_raw.active = false;
h_raw.last_read_synthetic = true;
let n_in: i64 = h_raw.read_from(-1, 0, &mut buf_in);
inactive_reset_ok = n_in == -1 && !h_raw.last_read_was_report();
host_disarm(&mut h_raw);
let _ = Host::close(h_raw);
// 4. POSIX real-pipe checks: raw `CSI =48;...t` via `keys_from_host`, genuine synthetic
//    report flushing `ESC]1` under 10 ms skew, and timeout/short-buf resetting the flag.
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
pipe_made = match 'try_31: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
pipe_raw_flag_ok = false;
pipe_raw_ok = false;
pipe_synth_flag_ok = false;
pipe_synth_unticked_ok = false;
pipe_synth_ticked_ok = false;
pipe_synth_stream_ok = false;
pipe_no_leak_ok = false;
pipe_timeout_reset_ok = false;
pipe_short_reset_ok = false;
if pipe_made {
let mut hp: Host = host_from_fds(fds.read, -1);
let mut buf: [u8; 64] = [0u8; 64];
let mut up: Screen = r7_screen();
let w1: bool = match 'try_32: {
Ok((match rt::host::os::libc::write(fds.write, osc) { Ok(v) => v, Err(e) => break 'try_32 Err(e) }) == osc.len() as u64 as i64)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n1: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let f1: bool = !hp.last_read_was_report();
let e1_ok: bool = if w1 && n1 == osc.len() as u64 as i64 {
up.keys_from_host(&hp);
matches!(up.read_event_at(&buf[..n1 as u64 as usize], 0), Event::None)
} else {
false
};
let w2: bool = match 'try_33: {
Ok((match rt::host::os::libc::write(fds.write, rep) { Ok(v) => v, Err(e) => break 'try_33 Err(e) }) == rep.len() as u64 as i64)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n2: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let f2: bool = !hp.last_read_was_report();
let e2_ok: bool = if w2 && n2 == rep.len() as u64 as i64 {
up.keys_from_host(&hp);
matches!(up.read_event_at(&buf[..n2 as u64 as usize], t5), Event::None)
} else {
false
};
let w3: bool = match 'try_34: {
Ok((match rt::host::os::libc::write(fds.write, paste) { Ok(v) => v, Err(e) => break 'try_34 Err(e) }) == paste.len() as u64 as i64)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n3: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let f3: bool = !hp.last_read_was_report();
let e3_ok: bool = if w3 && n3 == paste.len() as u64 as i64 {
up.keys_from_host(&hp);
matches!(up.read_event_at(&buf[..n3 as u64 as usize], t6), Event::None)
} else {
false
};
pipe_raw_flag_ok = f1 && f2 && f3;
pipe_raw_ok = e1_ok && e2_ok && e3_ok && !host_in_paste(&hp) && r7_host_is_osc(&hp) && matches!(up.keys.mode, InputMode::String { .. }) && !matches!(up.keys.mode, InputMode::Paste { .. }) && !up.pending_report;
r7_reset_host_frame(&mut hp);
// `ESC]1` promotes and expires with pending resize -> synthetic report sets flag.
let wo: bool = match 'try_35: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b]1") { Ok(v) => v, Err(e) => break 'try_35 Err(e) }) == 3)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let no: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let no_raw: bool = !hp.last_read_was_report();
let prom_due: u64 = host_frame_deadline(&hp);
host_expire_framing_at(&mut hp, prom_due);
let promoted: bool = r7_host_is_osc(&hp);
r7_set_host_deadline(&mut hp, 1);
hp.pending_resize = true;
let n_rep: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
pipe_synth_flag_ok = wo && no == 3 && no_raw && promoted && n_rep >= 6 && &buf[..6] == b"\x1b[=48;" && !hp.pending_resize && hp.last_read_was_report();
if n_rep >= 6 {
let got = &buf[..n_rep as u64 as usize];
let mut uu: Screen = r7_screen();
uu.keys_from_start();
let _ = uu.read_event_at(b"\x1b]1", t10);
uu.keys_from_host(&hp);
pipe_synth_unticked_ok = matches!(uu.read_event_at(got, t275), Event::Resize { .. }) && matches!(uu.keys.mode, InputMode::Key) && uu.esc_due == 0 && !uu.pending_report;
let mut ut: Screen = r7_screen();
ut.keys_from_start();
let _ = ut.read_event_at(b"\x1b]1", t10);
let _ = ut.read_event_at(b"", t35);
let ut_due: bool = ut.wait_deadline(0) == t285;
ut.keys_from_host(&hp);
pipe_synth_ticked_ok = ut_due && matches!(ut.read_event_at(got, t275), Event::Resize { .. }) && matches!(ut.keys.mode, InputMode::Key) && ut.esc_due == 0 && !ut.pending_report;
let mut st: InputStream = input_stream();
let mut bt: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut bt, b"\x1b]1");
let _ = r7_decode(&mut st, &bt, t10);
let _ = r7_decode(&mut st, &bt, t35);
rt::push_bytes(&mut bt, got);
pipe_synth_stream_ok = st.wait_deadline(0) == t285 && matches!(r7_decode_report(&mut st, &bt, t275), Event::Resize { .. }) && matches!(st.cursor.mode, InputMode::Key) && st.deadline == 0;
uu.keys_from_start();
let nl1: bool = matches!(uu.read_event_at(b"\x1b]0;x", t275 + 1), Event::None);
uu.keys_from_start();
let nl2: bool = matches!(uu.read_event_at(rep, t275 + 2), Event::None) && matches!(uu.keys.mode, InputMode::String { .. }) && !uu.pending_report;
ut.keys_from_start();
let nl3: bool = matches!(ut.read_event_at(b"\x1b]0;x", t275 + 1), Event::None);
ut.keys_from_start();
let nl4: bool = matches!(ut.read_event_at(rep, t275 + 2), Event::None) && matches!(ut.keys.mode, InputMode::String { .. }) && !ut.pending_report;
pipe_no_leak_ok = nl1 && nl2 && nl3 && nl4;
}
// Timeout (`0`) resets `last_read_was_report` to `false`.
let was_rep: bool = hp.last_read_was_report();
let n_to: i64 = { let deadline = hp.now() + 1_000_000; hp.read_from(fds.read, deadline, &mut buf) };
pipe_timeout_reset_ok = was_rep && n_to == 0 && !hp.last_read_was_report();
// Short buffer (`HOST_READ_SHORT_BUF`) resets `last_read_was_report` to `false`.
hp.pending_resize = true;
let n_rep2: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let was_rep2: bool = n_rep2 >= 6 && hp.last_read_was_report();
hp.pending_resize = true;
let mut tiny: [u8; 4] = [0u8; 4];
let n_short: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut tiny) };
pipe_short_reset_ok = was_rep2 && n_short == HOST_READ_SHORT_BUF && !hp.last_read_was_report();
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
}
}
assert!(one_ok);
assert!(raw_ok);
assert!(raw_res_ok);
assert!(pre_drain_ok);
assert!(inactive_reset_ok);
assert!(pipe_made);
assert!(pipe_raw_flag_ok);
assert!(pipe_raw_ok);
assert!(pipe_synth_flag_ok);
assert!(pipe_synth_unticked_ok);
assert!(pipe_synth_ticked_ok);
assert!(pipe_synth_stream_ok);
assert!(pipe_no_leak_ok);
assert!(pipe_timeout_reset_ok);
assert!(pipe_short_reset_ok);
Ok(())
});
}

#[test]
fn r7_queued_kitty_text_scalar_preserves_observed_boundary_and_pending_report_across_skew() {
rt::testing::check(|| {
let t10: u64 = 10_000_000;
let t250: u64 = REPLY_TIMEOUT_NS;
let payload: &[u8] = b"\x1b[101;3:2;101:769u\x1b]0;title";
let rep: &[u8] = b"\x1b[=48;30;100;0;0t";
let k1: Event = Event::Key { code: 101, mods: MOD_ALT, kind: KEY_REPEAT, key: 101, us_key: None };
let k2: Event = Event::Key { code: 769, mods: MOD_ALT, kind: KEY_REPEAT, key: 0, us_key: None };
let mut screen_ok: bool = false;
let mut stream_ok: bool = false;
let mut pre_kitty_ok: bool = false;
let mut pipe_made: bool = true;
let mut pipe_ok: bool = true;
{
// 1. Screen: consume only the first Kitty key, expire Host OSC, inject report with 10 ms skew.
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, payload, 0, false);
let host_osc: bool = r7_host_is_osc(&h);
let mut u: Screen = r7_screen();
u.keys_from_start();
let u1: bool = u.read_event_at(payload, t10) == k1 && u.keys.text_i < u.keys.text_n;
let osc_due: u64 = host_frame_deadline(&h);
host_expire_framing_at(&mut h, osc_due);
let host_done: bool = r7_host_is_idle(&h);
r7_keys_report(&mut u, &mut h);
let u2: bool = u.read_event_at(rep, t250) == k2 && u.pending_report && u.rx_observed < u.rx.len() as u64;
let u3: bool = matches!(u.read_event_at(b"", t250), Event::Resize { .. }) && matches!(u.keys.mode, InputMode::Key) && u.esc_due == 0 && !u.pending_report;
u.keys_from_start();
let u4: bool = matches!(u.read_event_at(b"\x1b]0;x", t250 + 1), Event::None) && matches!(u.keys.mode, InputMode::String { .. });
u.keys_from_start();
let u5: bool = matches!(u.read_event_at(rep, t250 + 2), Event::None) && matches!(u.keys.mode, InputMode::String { .. }) && !u.pending_report;
screen_ok = host_osc && host_done && u1 && u2 && u3 && u4 && u5;
// 2. InputStream: same repro via decode_host_report keeps observed intact while draining k2.
let mut s: InputStream = input_stream();
let mut b: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut b, payload);
let s1: bool = r7_decode(&mut s, &b, t10) == k1 && s.cursor.text_i < s.cursor.text_n;
let obs0: u64 = s.observed;
rt::push_bytes(&mut b, rep);
let s2: bool = r7_decode_report(&mut s, &b, t250) == k2 && s.observed == obs0;
let s3: bool = matches!(r7_decode_report(&mut s, &b, t250), Event::Resize { .. }) && matches!(s.cursor.mode, InputMode::Key) && s.deadline == 0 && s.observed == b.len() as u64;
compact_input(&mut s, &mut b);
rt::push_bytes(&mut b, b"\x1b]0;x");
let s4: bool = matches!(r7_decode(&mut s, &b, t250 + 1), Event::None) && matches!(s.cursor.mode, InputMode::String { .. });
rt::push_bytes(&mut b, rep);
let s5: bool = matches!(r7_decode(&mut s, &b, t250 + 2), Event::None) && matches!(s.cursor.mode, InputMode::String { .. });
stream_ok = s1 && s2 && s3 && s4 && s5;
// 3. ev_pre decoding a multi-scalar Kitty key ending at observed keeps pending_report until
//    the queued scalar drains.
let mut up: Screen = r7_screen();
up.keys_from_start();
let p1: bool = up.read_event_at(b"a\x1b[101;3:2;101:769u", t10) == ti_typed(b'a' as u32, 0);
r7_keys_report(&mut up, &mut h);
let p2: bool = up.read_event_at(rep, t250) == k1 && up.keys.text_i < up.keys.text_n && up.pending_report && up.rx_observed < up.rx.len() as u64;
let p3: bool = up.read_event_at(b"", t250) == k2 && up.pending_report && up.rx_observed < up.rx.len() as u64;
let p4: bool = matches!(up.read_event_at(b"", t250), Event::Resize { .. }) && matches!(up.keys.mode, InputMode::Key) && !up.pending_report;
pre_kitty_ok = p1 && p2 && p3 && p4;
host_disarm(&mut h);
let _ = Host::close(h);
// 4. POSIX real-pipe Host: read payload, expire OSC, emit synthetic resize via keys_from_host.
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
pipe_made = match 'try_36: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
pipe_ok = false;
if pipe_made {
let mut hp: Host = host_from_fds(fds.read, -1);
let mut buf: [u8; 64] = [0u8; 64];
let wp: bool = match 'try_37: {
Ok((match rt::host::os::libc::write(fds.write, payload) { Ok(v) => v, Err(e) => break 'try_37 Err(e) }) == payload.len() as u64 as i64)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let np: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let raw_ok: bool = wp && np == payload.len() as u64 as i64 && !hp.last_read_was_report() && r7_host_is_osc(&hp);
let mut uh: Screen = r7_screen();
let mut sh: InputStream = input_stream();
let mut bh: Bytes = Bytes::with_capacity(64);
let first_ok: bool = if raw_ok {
let chunk = &buf[..np as u64 as usize];
uh.keys_from_host(&hp);
rt::push_bytes(&mut bh, chunk);
uh.read_event_at(chunk, t10) == k1 && r7_decode(&mut sh, &bh, t10) == k1
} else {
false
};
r7_set_host_deadline(&mut hp, 1);
hp.pending_resize = true;
let nr: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let synth_ok: bool = nr >= 6 && hp.last_read_was_report() && &buf[..6] == b"\x1b[=48;";
if first_ok && synth_ok {
let got = &buf[..nr as u64 as usize];
uh.keys_from_host(&hp);
let hu2: bool = uh.read_event_at(got, t250) == k2 && uh.pending_report;
let hu3: bool = matches!(uh.read_event_at(b"", t250), Event::Resize { .. }) && matches!(uh.keys.mode, InputMode::Key) && !uh.pending_report;
uh.keys_from_start();
let hu4: bool = matches!(uh.read_event_at(b"\x1b]0;x", t250 + 1), Event::None) && matches!(uh.keys.mode, InputMode::String { .. });
uh.keys_from_start();
let hu5: bool = matches!(uh.read_event_at(got, t250 + 2), Event::None) && matches!(uh.keys.mode, InputMode::String { .. });
let obs_h: u64 = sh.observed;
rt::push_bytes(&mut bh, got);
let hs2: bool = r7_decode_report(&mut sh, &bh, t250) == k2 && sh.observed == obs_h;
let hs3: bool = matches!(r7_decode_report(&mut sh, &bh, t250), Event::Resize { .. }) && matches!(sh.cursor.mode, InputMode::Key);
pipe_ok = hu2 && hu3 && hu4 && hu5 && hs2 && hs3;
}
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
}
}
assert!(screen_ok);
assert!(stream_ok);
assert!(pre_kitty_ok);
assert!(pipe_made);
assert!(pipe_ok);
Ok(())
});
}

#[test]
fn r7_host_tracks_interrupted_paste_opener_esc_20_esc_1u_0_abc_via_inputstream() {
rt::testing::check(|| {
let t5: u64 = 5_000_000;
let t10: u64 = 10_000_000;
let t15: u64 = 15_000_000;
let t25: u64 = ESC_TIMEOUT_NS;
let t30: u64 = 30_000_000;
let t45: u64 = 45_000_000;
let kitty_ev: Event = Event::KittyFlags(1);
let rep: &[u8] = b"\x1b[=48;30;100;0;0t";
let want_resize: Event = Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false };
let mut single_ok: bool = false;
let mut etx_ok: bool = false;
let mut split_ok: bool = false;
let mut alone_ok: bool = false;
let mut bounded_ok: bool = false;
let mut pipe_made: bool = true;
let mut pipe_ok: bool = true;
{
let mut h: Host = host_from_fds(-1, -1);
// 1. Single read: ESC[20 ESC[?1u 0~abc opens Paste on both Host and InputStream, defers
//    pending resize past ESC_TIMEOUT_NS, and preserves the full paste payload on ESC[201~.
let mut s1: InputStream = input_stream();
let mut b1: Bytes = Bytes::with_capacity(64);
let open_chunk: &[u8] = b"\x1b[20\x1b[?1u0~abc";
host_note_input_bytes_at(&mut h, open_chunk, 0, false);
rt::push_bytes(&mut b1, open_chunk);
let s1_k: bool = r7_decode(&mut s1, &b1, 0) == kitty_ev;
let s1_p: bool = matches!(r7_decode(&mut s1, &b1, 0), Event::None) && matches!(s1.cursor.mode, InputMode::Paste { .. }) && s1.cursor.saved_len == 0 && s1.wait_deadline(0) == PASTE_TIMEOUT_NS;
let h1_p: bool = host_in_paste(&h) && host_defer_report(&h) && h.frame_stream.cursor.saved_len == 0 && h.frame_buf.is_empty() && host_frame_deadline(&h) == PASTE_TIMEOUT_NS;
h.pending_resize = true;
let h1_def: bool = !host_continue_after_timeout_at(&mut h, 0, true, t25) && host_in_paste(&h) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"def\x1b[201~", t30, false);
rt::push_bytes(&mut b1, b"def\x1b[201~");
let s1_done: bool = r7_paste_eq(&b1, r7_decode(&mut s1, &b1, t30), b"abcdef") && matches!(r7_decode(&mut s1, &b1, t30), Event::None) && matches!(s1.cursor.mode, InputMode::Key);
let h1_rel: bool = !host_in_paste(&h) && !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
rt::push_bytes(&mut b1, rep);
let s1_res: bool = r7_decode_report(&mut s1, &b1, t30) == want_resize;
single_ok = s1_k && s1_p && h1_p && h1_def && s1_done && h1_rel && s1_res;
// 2. ETX inside an interrupted paste keeps both Host and InputStream draining in Paste,
//    and the closing ESC[201~ exits cleanly without a Paste event or leaked keys.
let mut s2: InputStream = input_stream();
let mut b2: Bytes = Bytes::with_capacity(64);
host_note_input_bytes_at(&mut h, open_chunk, 0, false);
rt::push_bytes(&mut b2, open_chunk);
let _ = r7_decode(&mut s2, &b2, 0);
let _ = r7_decode(&mut s2, &b2, 0);
h.pending_resize = true;
let h2_open: bool = host_in_paste(&h) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x03", t30, false);
rt::push_bytes(&mut b2, b"\x03");
let h2_stay: bool = host_in_paste(&h) && host_defer_report(&h);
let s2_stay: bool = matches!(r7_decode(&mut s2, &b2, t30), Event::None) && matches!(s2.cursor.mode, InputMode::Paste { .. }) && s2.cursor.overflow;
host_note_input_bytes_at(&mut h, b"rm\x1b[201~", t30, false);
rt::push_bytes(&mut b2, b"rm\x1b[201~");
let h2_closed: bool = !host_in_paste(&h) && !host_defer_report(&h) && r7_host_is_idle(&h);
let s2_closed: bool = matches!(r7_decode(&mut s2, &b2, t30), Event::Unknown(_)) && matches!(r7_decode(&mut s2, &b2, t30), Event::None) && matches!(s2.cursor.mode, InputMode::Key) && !s2.cursor.overflow;
h.pending_resize = false;
etx_ok = h2_open && h2_stay && s2_stay && h2_closed && s2_closed;
// 3. Three split reads (ESC[20, ESC[?1u, 0~abc) with pending resize deferred throughout.
let mut s3: InputStream = input_stream();
let mut b3: Bytes = Bytes::with_capacity(64);
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
rt::push_bytes(&mut b3, b"\x1b[20");
let _ = r7_decode(&mut s3, &b3, 0);
let sp1: bool = host_defer_report(&h) && !host_in_paste(&h);
host_note_input_bytes_at(&mut h, b"\x1b[?1u", t5, false);
rt::push_bytes(&mut b3, b"\x1b[?1u");
let s3_k: bool = r7_decode(&mut s3, &b3, t5) == kitty_ev;
let s3_saved: bool = matches!(r7_decode(&mut s3, &b3, t5), Event::None) && s3.cursor.saved_len == 4 && s3.wait_deadline(0) == REPLY_TIMEOUT_NS;
let sp2: bool = host_defer_report(&h) && !host_in_paste(&h) && h.frame_stream.cursor.saved_len == 4 && h.frame_buf.is_empty() && host_frame_deadline(&h) == REPLY_TIMEOUT_NS;
h.pending_resize = true;
let sp_def_mid: bool = !host_continue_after_timeout_at(&mut h, t10, true, t10) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"0~abc", t15, false);
rt::push_bytes(&mut b3, b"0~abc");
let s3_p: bool = matches!(r7_decode(&mut s3, &b3, t15), Event::None) && matches!(s3.cursor.mode, InputMode::Paste { .. }) && s3.cursor.saved_len == 0 && s3.wait_deadline(0) == t15 + PASTE_TIMEOUT_NS;
let sp3: bool = host_in_paste(&h) && host_defer_report(&h) && h.frame_stream.cursor.saved_len == 0 && host_frame_deadline(&h) == t15 + PASTE_TIMEOUT_NS;
let sp_def_paste: bool = !host_continue_after_timeout_at(&mut h, 0, true, t15 + t25) && host_in_paste(&h) && host_defer_report(&h);
host_note_input_bytes_at(&mut h, b"\x1b[201~", t45, false);
rt::push_bytes(&mut b3, b"\x1b[201~");
let s3_done: bool = r7_paste_eq(&b3, r7_decode(&mut s3, &b3, t45), b"abc") && matches!(r7_decode(&mut s3, &b3, t45), Event::None) && matches!(s3.cursor.mode, InputMode::Key);
let sp_rel: bool = !host_in_paste(&h) && !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
rt::push_bytes(&mut b3, rep);
let s3_res: bool = r7_decode_report(&mut s3, &b3, t45) == want_resize;
split_ok = sp1 && s3_k && s3_saved && sp2 && sp_def_mid && s3_p && sp3 && sp_def_paste && s3_done && sp_rel && s3_res;
// 4. ESC[20 ESC[?1u alone keeps host_defer_report true until exact 250 ms expiry.
host_note_input_bytes_at(&mut h, b"\x1b[20\x1b[?1u", 0, false);
let al_open: bool = host_defer_report(&h) && !host_in_paste(&h) && h.frame_stream.cursor.saved_len == 4 && h.frame_buf.is_empty() && host_frame_deadline(&h) == REPLY_TIMEOUT_NS;
host_expire_framing_at(&mut h, REPLY_TIMEOUT_NS - 1);
let al_before: bool = host_defer_report(&h) && h.frame_stream.cursor.saved_len == 4;
host_expire_framing_at(&mut h, REPLY_TIMEOUT_NS);
let al_after: bool = !host_defer_report(&h) && r7_host_is_idle(&h) && host_frame_deadline(&h) == 0;
host_note_input_bytes_at(&mut h, b"0~", REPLY_TIMEOUT_NS, false);
let al_no_paste: bool = !host_in_paste(&h) && !host_defer_report(&h);
alone_ok = al_open && al_before && al_after && al_no_paste;
// 5. Large paste keeps Host.frame_buf bounded (0 bytes without tail prefix, <= 5 with split close).
let mut big_paste: Bytes = Bytes::with_capacity(2060);
rt::push_bytes(&mut big_paste, b"\x1b[200~");
for _i in 0u64..2048 {
rt::push_byte(&mut big_paste, b'a');
}
host_note_input_bytes_at(&mut h, &big_paste, 0, false);
let bp_mid: bool = host_in_paste(&h) && h.frame_buf.is_empty();
host_note_input_bytes_at(&mut h, b"xyz\x1b[20", t5, false);
let bp_tail: bool = host_in_paste(&h) && h.frame_buf.len() == 4;
host_note_input_bytes_at(&mut h, b"1~", t10, false);
let bp_done: bool = !host_in_paste(&h) && r7_host_is_idle(&h);
bounded_ok = bp_mid && bp_tail && bp_done;
host_disarm(&mut h);
let _ = Host::close(h);
// 6. POSIX real-pipe check: pending resize is deferred after reading ESC[20 ESC[?1u 0~abc.
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
pipe_made = match 'try_39: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_39 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
pipe_ok = false;
if pipe_made {
let mut hp: Host = host_from_fds(fds.read, -1);
let mut buf: [u8; 64] = [0u8; 64];
let w1: bool = match 'try_40: {
Ok((match rt::host::os::libc::write(fds.write, open_chunk) { Ok(v) => v, Err(e) => break 'try_40 Err(e) }) == 14)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n1: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
hp.pending_resize = true;
let n_def: i64 = { let deadline = hp.now() + 2_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let w2: bool = match 'try_41: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b[201~") { Ok(v) => v, Err(e) => break 'try_41 Err(e) }) == 6)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let n2: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
let n3: i64 = { let deadline = hp.now() + 1_000_000_000; hp.read_from(fds.read, deadline, &mut buf) };
pipe_ok = w1 && n1 == 14 && n_def == 0 && w2 && n2 == 6 && n3 >= 6 && hp.last_read_was_report() && &buf[..6] == b"\x1b[=48;" && !host_in_paste(&hp) && !hp.pending_resize;
host_disarm(&mut hp);
let _ = Host::close(hp);
}
r7_close_fd(fds.read);
r7_close_fd(fds.write);
}
}
assert!(single_ok);
assert!(etx_ok);
assert!(split_ok);
assert!(alone_ok);
assert!(bounded_ok);
assert!(pipe_made);
assert!(pipe_ok);
Ok(())
});
}

#[test]
fn r7_host_defers_partial_alt_utf_8_linux_f1_x10_mouse_and_utf_8_until_complete_or_timeout() {
rt::testing::check(|| {
let t10: u64 = 10_000_000;
let t20: u64 = 20_000_000;
let t25: u64 = ESC_TIMEOUT_NS;
let t250: u64 = REPLY_TIMEOUT_NS;
let alt_utf_head: [u8; 2] = [0x1b, 0xc3];
let utf_head: [u8; 1] = [0xc3];
let utf_tail: [u8; 1] = [0xa9];
let mix_utf: [u8; 2] = [0x61, 0xc3];
let mut ascii_ok: bool = false;
let mut alt_utf_ok: bool = false;
let mut linux_f1_ok: bool = false;
let mut x10_ok: bool = false;
let mut utf8_ok: bool = false;
{
let mut h: Host = host_from_fds(-1, -1);
// Plain ASCII stays on the zero-allocation fast path (never grows or fills frame_buf).
let cap0: u64 = h.frame_buf.capacity() as u64;
host_note_input_bytes_at(&mut h, b"hello world", 0, false);
ascii_ok = !host_defer_report(&h) && r7_host_is_idle(&h) && cap0 == HOST_FRAME_CAP && h.frame_buf.capacity() as u64 == cap0 && h.frame_buf.is_empty();
// 1. Partial Alt+UTF-8 (ESC C3).
let mut sa: InputStream = input_stream();
let mut ba: Bytes = Bytes::with_capacity(16);
host_note_input_bytes_at(&mut h, &alt_utf_head[..2], 0, false);
rt::push_bytes(&mut ba, &alt_utf_head[..2]);
h.pending_resize = true;
let a_open: bool = host_defer_report(&h) && host_frame_deadline(&h) == t250 && host_effective_deadline(&h, 0) == t250 && matches!(r7_decode(&mut sa, &ba, 0), Event::None) && !host_continue_after_timeout_at(&mut h, 0, true, t20);
host_note_input_bytes_at(&mut h, &utf_tail[..1], t20, false);
rt::push_bytes(&mut ba, &utf_tail[..1]);
let a_done: bool = !host_defer_report(&h) && r7_host_is_idle(&h) && host_frame_deadline(&h) == 0 && r7_decode(&mut sa, &ba, t20) == ti_typed(0xe9, MOD_ALT);
host_note_input_bytes_at(&mut h, &alt_utf_head[..2], 0, false);
host_expire_framing_at(&mut h, t250 - 1);
let a_hold: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, t250);
let a_exp: bool = !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
alt_utf_ok = a_open && a_done && a_hold && a_exp;
// 2. Partial Linux console F1 (ESC [ [).
let mut sf: InputStream = input_stream();
let mut bf: Bytes = Bytes::with_capacity(16);
host_note_input_bytes_at(&mut h, b"\x1b[[", 0, false);
rt::push_bytes(&mut bf, b"\x1b[[");
h.pending_resize = true;
let f_open: bool = host_defer_report(&h) && host_frame_deadline(&h) == t25 && host_effective_deadline(&h, 0) == t25 && matches!(r7_decode(&mut sf, &bf, 0), Event::None) && !host_continue_after_timeout_at(&mut h, 0, true, t20);
host_note_input_bytes_at(&mut h, b"A", t20, false);
rt::push_bytes(&mut bf, b"A");
let f_done: bool = !host_defer_report(&h) && r7_host_is_idle(&h) && host_frame_deadline(&h) == 0 && r7_decode(&mut sf, &bf, t20) == ti_key(KEY_F1, 0);
host_note_input_bytes_at(&mut h, b"\x1b[[", 0, false);
host_expire_framing_at(&mut h, t25 - 1);
let f_hold: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, t25);
let f_exp: bool = !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
linux_f1_ok = f_open && f_done && f_hold && f_exp;
// 3. Partial X10 mouse (ESC [ M and ESC [ M SP !).
let mut sx: InputStream = input_stream();
let mut bx: Bytes = Bytes::with_capacity(16);
host_note_input_bytes_at(&mut h, b"\x1b[M", 0, false);
rt::push_bytes(&mut bx, b"\x1b[M");
h.pending_resize = true;
let x_open: bool = host_defer_report(&h) && host_frame_deadline(&h) == t25 && matches!(r7_decode(&mut sx, &bx, 0), Event::None) && !host_continue_after_timeout_at(&mut h, 0, true, t10);
host_note_input_bytes_at(&mut h, b" !", t10, false);
rt::push_bytes(&mut bx, b" !");
let x_mid: bool = host_defer_report(&h) && host_frame_deadline(&h) == t10 + t25 && matches!(r7_decode(&mut sx, &bx, t10), Event::None);
host_note_input_bytes_at(&mut h, b"!", t20, false);
rt::push_bytes(&mut bx, b"!");
let x_done: bool = !host_defer_report(&h) && r7_host_is_idle(&h) && matches!(r7_decode(&mut sx, &bx, t20), Event::Mouse { .. });
host_note_input_bytes_at(&mut h, b"\x1b[M", 0, false);
host_expire_framing_at(&mut h, t25 - 1);
let x_hold1: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, t25);
let x_exp1: bool = !host_defer_report(&h) && r7_host_is_idle(&h);
host_note_input_bytes_at(&mut h, b"\x1b[M !", 0, false);
let x_open2: bool = host_defer_report(&h) && host_frame_deadline(&h) == t25;
host_expire_framing_at(&mut h, t25);
let x_exp2: bool = !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
x10_ok = x_open && x_mid && x_done && x_hold1 && x_exp1 && x_open2 && x_exp2;
// 4. Standalone partial UTF-8 (C3) and ASCII + trailing UTF-8 lead (a C3).
let mut su: InputStream = input_stream();
let mut bu: Bytes = Bytes::with_capacity(16);
host_note_input_bytes_at(&mut h, &utf_head[..1], 0, false);
rt::push_bytes(&mut bu, &utf_head[..1]);
h.pending_resize = true;
let u_open: bool = host_defer_report(&h) && host_frame_deadline(&h) == t250 && host_effective_deadline(&h, 0) == t250 && matches!(r7_decode(&mut su, &bu, 0), Event::None) && !host_continue_after_timeout_at(&mut h, 0, true, t20);
host_note_input_bytes_at(&mut h, &utf_tail[..1], t20, false);
rt::push_bytes(&mut bu, &utf_tail[..1]);
let u_done: bool = !host_defer_report(&h) && r7_host_is_idle(&h) && host_frame_deadline(&h) == 0 && r7_decode(&mut su, &bu, t20) == ti_typed(0xe9, 0);
host_note_input_bytes_at(&mut h, &mix_utf[..2], 0, false);
let u_mix: bool = host_defer_report(&h) && h.frame_buf.len() == 1 && host_frame_deadline(&h) == t250;
host_expire_framing_at(&mut h, t250 - 1);
let u_hold: bool = host_defer_report(&h);
host_expire_framing_at(&mut h, t250);
let u_exp: bool = !host_defer_report(&h) && r7_host_is_idle(&h);
h.pending_resize = false;
host_note_input_bytes_at(&mut h, b"\xe2", 0, false);
h.pending_resume = true;
h.sync_input_deadline(t250 + t10);
host_note_input_bytes_at(&mut h, b"\x9c", t20, false);
let u_sync: bool = host_effective_deadline(&h, 0) == t250 + t10 && host_continue_after_timeout_at(&mut h, 0, true, t250 + t10) && r7_host_is_idle(&h);
h.pending_resume = false;
utf8_ok = u_open && u_done && u_mix && u_hold && u_exp && u_sync;
host_disarm(&mut h);
let _ = Host::close(h);
}
assert!(ascii_ok);
assert!(alt_utf_ok);
assert!(linux_f1_ok);
assert!(x10_ok);
assert!(utf8_ok);
Ok(())
});
}

pub(crate) fn decode_no_alloc(s: &mut InputStream, bytes: &[u8], now: u64) -> Event {
let _budget = AllocBudget::new(0);
decode(s, bytes, now)
}

#[test]
fn split_utf_8_holds_to_an_anchored_reply_timeout_and_rejects_invalid_bytes_immediately() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let hold: u64 = REPLY_TIMEOUT_NS;
let cases: [([u8; 5], u64, u32, u8); 7] = [([0xc3, 0xa9, 0, 0, 0], 2, 0xe9, 0), ([0xe2, 0x9c, 0x93, 0, 0], 3, 0x2713, 0), ([0xe6, 0x9d, 0xb1, 0, 0], 3, 0x6771, 0), ([0xf0, 0x9f, 0x91, 0x8d, 0], 4, 0x1f44d, 0), ([0x1b, 0xc3, 0xa9, 0, 0], 3, 0xe9, MOD_ALT), ([0x1b, 0xe2, 0x9c, 0x93, 0], 4, 0x2713, MOD_ALT), ([0x1b, 0xf0, 0x9f, 0x91, 0x8d], 5, 0x1f44d, MOD_ALT)];
let bad: [([u8; 3], u64); 12] = [([0x80, 0, 0], 1), ([0xc0, 0, 0], 1), ([0xc1, 0, 0], 1), ([0xf5, 0, 0], 1), ([0xff, 0, 0], 1), ([0xe0, 0x80, 0], 2), ([0xed, 0xa0, 0], 2), ([0xf0, 0x80, 0], 2), ([0xf4, 0x90, 0], 2), ([0xf0, 0x9f, b'a'], 3), ([0xe1, b'a', 0], 2), ([0x1b, 0xe0, 0x80], 3)];
for &ebm in [false, true].iter() {
let opts = Options { eight_bit_meta: ebm, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
for &(raw, n, cp, mods) in cases.iter() {
let start: u64 = if mods == MOD_ALT {
2
} else {
1
};
let want = ti_typed(cp, mods);
for &gap in [0u64, 30 * ms, 200 * ms].iter() {
for cut in start..n {
let mut s = InputStream::with_options(opts);
assert!(matches!(decode_no_alloc(&mut s, &raw[..cut as usize], 100), Event::None));
assert_eq!(s.deadline, 100 + hold);
assert!(decode_no_alloc(&mut s, &raw[..n as usize], 100 + gap) == want);
assert_eq!(s.deadline, 0);
}
}
let mut sb = InputStream::with_options(opts);
for k in start..n {
let t = 100 + (k - start) * 30 * ms;
assert!(matches!(decode_no_alloc(&mut sb, &raw[..k as usize], t), Event::None));
assert_eq!(sb.deadline, 100 + hold);
}
assert!(decode_no_alloc(&mut sb, &raw[..n as usize], 100 + (n - start) * 30 * ms) == want);
assert_eq!(sb.deadline, 0);
}
let mut st = InputStream::with_options(opts);
assert!(matches!(decode_no_alloc(&mut st, b"\xe1", 10), Event::None));
assert!(matches!(decode_no_alloc(&mut st, b"\xe1", 10 + hold - 1), Event::None));
let exp = decode_no_alloc(&mut st, b"\xe1", 10 + hold);
let unk = Event::Unknown(ti_span(0, 1));
assert!(exp == (if ebm {
ti_typed(b'a' as u32, MOD_ALT)
} else {
unk
}));
assert_eq!(st.deadline, 0);
for &(raw, n) in bad.iter() {
let mut si = InputStream::with_options(opts);
let last = {
let mut prev: Event = Event::None;
loop {
let ev = decode_no_alloc(&mut si, &raw[..n as usize], 0);
if matches!(ev, Event::None) {
break prev;
} else {
{
prev = ev;
continue;
};
}
}
};
assert_eq!(si.cursor.at, n);
assert_eq!(si.deadline, 0);
if raw[(n - 1) as usize] == b'a' {
assert!(last == ti_typed(b'a' as u32, 0));
}
}
}
// Continuation bytes never slide the anchor; a still-incomplete prefix flushes once overdue.
let mut s_slow = input_stream();
assert!(matches!(decode_no_alloc(&mut s_slow, b"\xf0", 100), Event::None));
assert!(matches!(decode_no_alloc(&mut s_slow, b"\xf0\x9f", 100 + 200 * ms), Event::None));
assert_eq!(s_slow.deadline, 100 + hold);
let slow_ev = decode_no_alloc(&mut s_slow, b"\xf0\x9f\x91", 100 + 400 * ms);
assert!(slow_ev == Event::Unknown(ti_span(0, 3)));
assert_eq!(s_slow.deadline, 0);
// esc_timeout_ns floors at REPLY_TIMEOUT_NS and honors larger caller values.
let mut s0 = InputStream::with_options(Options { esc_timeout_ns: 0, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(decode_no_alloc(&mut s0, b"\xc3", 10), Event::None));
assert_eq!(s0.deadline, 10 + hold);
let mut s_hi = InputStream::with_options(Options { esc_timeout_ns: 400 * ms, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(decode_no_alloc(&mut s_hi, b"\xc3", 10), Event::None));
assert_eq!(s_hi.deadline, 10 + 400 * ms);
assert!(matches!(decode_no_alloc(&mut s_hi, b"\xc3", 10 + hold), Event::None));
assert!(decode_no_alloc(&mut s_hi, b"\xc3", 10 + 400 * ms) == Event::Unknown(ti_span(0, 1)));
// Completion, reset, u64::MAX saturation, backwards clock, and single next_event rebase.
let mut sc = input_stream();
assert!(matches!(decode_no_alloc(&mut sc, b"\xc3", 0), Event::None));
assert!(decode_no_alloc(&mut sc, b"\xc3\xa9\x1b", 30 * ms) == ti_typed(0xe9, 0));
assert_eq!(sc.deadline, 30 * ms + ESC_TIMEOUT_NS);
let mut sr = input_stream();
assert!(matches!(decode_no_alloc(&mut sr, b"\xc3", 0), Event::None));
sr.reset(ResetMode::ClearAll);
assert_eq!(sr.deadline, 0);
assert!(matches!(decode_no_alloc(&mut sr, b"\x1b", 50 * ms), Event::None));
assert_eq!(sr.deadline, 50 * ms + ESC_TIMEOUT_NS);
let mut sm = input_stream();
assert!(matches!(decode_no_alloc(&mut sm, b"\xc3", u64::MAX - 5), Event::None));
assert_eq!(sm.deadline, u64::MAX);
assert!(matches!(decode_no_alloc(&mut sm, b"\xc3", u64::MAX), Event::Unknown(_)));
assert_eq!(sm.deadline, 0);
let mut sw = input_stream();
assert!(matches!(decode_no_alloc(&mut sw, b"\xc3", 100 * ms), Event::None));
assert!(matches!(decode_no_alloc(&mut sw, b"\xc3", 500), Event::None));
assert_eq!(sw.deadline, 100 * ms + hold);
assert!(decode_no_alloc(&mut sw, b"\xc3\xa9", 600) == ti_typed(0xe9, 0));
assert_eq!(sw.deadline, 0);
let mut dn = decoder();
let t0 = now_ns();
assert!(matches!(next_event(b"\xe2", &mut dn, false), Event::None));
let dl1 = decoder_deadline(dn, 1, false, 0);
assert!(dl1 >= ti_deadline_add(t0, hold));
assert!(matches!(next_event(b"\xe2\x9c", &mut dn, false), Event::None));
assert_eq!(decoder_deadline(dn, 2, false, 0), dl1);
Ok(())
});
}

#[test]
fn split_utf_8_completes_on_late_continuations_and_keeps_reply_framing_and_anchor() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let t25: u64 = ESC_TIMEOUT_NS;
let hold: u64 = REPLY_TIMEOUT_NS;
let bg = Event::Background { light: false, rgb: Some(0) };
// Late continuation bytes with no intervening timeout decode still complete the scalar.
let mut s_late = input_stream();
assert!(matches!(decode_no_alloc(&mut s_late, b"\xc3", 0), Event::None));
assert!(decode_no_alloc(&mut s_late, b"\xc3\xa9", 300 * ms) == ti_typed(0xe9, 0));
assert_eq!(s_late.deadline, 0);
let mut s_one = input_stream();
let one: &[u8] = b"\xc3\x1b[?1u\xa9";
assert!(decode_no_alloc(&mut s_one, one, 0) == Event::KittyFlags(1));
assert!(decode_no_alloc(&mut s_one, one, 300 * ms) == ti_typed(0xe9, 0));
assert_eq!(s_one.deadline, 0);
// Reply-split Alt+UTF-8 and 3-byte UTF-8 flush as one Unknown (no spurious KEY_ESCAPE).
let split_seqs: [[u8; 7]; 2] = [[0x1b, 0x1b, b'[', b'?', b'1', b'u', 0xc3], [0xe2, 0x1b, b'[', b'?', b'1', b'u', 0x9c]];
for &seq in split_seqs.iter() {
let mut s = input_stream();
assert!(decode_no_alloc(&mut s, &seq, 0) == Event::KittyFlags(1));
assert!(matches!(decode_no_alloc(&mut s, &seq, 0), Event::None));
assert_eq!(s.deadline, hold);
assert!(decode_no_alloc(&mut s, &seq, hold) == Event::Unknown(ti_span(6, 7)));
assert_eq!(s.cursor.saved_len, 0);
assert_eq!(s.deadline, 0);
}
let mut s_hr = input_stream();
assert!(decode_no_alloc(&mut s_hr, b"\x1b\x1b[?1u\xc3", 0) == Event::KittyFlags(1));
assert!(matches!(decode_no_alloc(&mut s_hr, b"\x1b\x1b[?1u\xc3", 0), Event::None));
let hr_buf: &[u8] = b"\x1b\x1b[?1u\xc3\x1b[=48;30;100;0;0t";
assert!(decode_host_report(&mut s_hr, hr_buf, hold) == Event::Unknown(ti_span(6, 7)));
let want_rz = Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false };
assert!(decode_host_report(&mut s_hr, hr_buf, hold) == want_rz);
// Isolate hold_expired in decode_host_report: no open string, no ESC prefix, and
// s.deadline > hold (because trailing 0x9c leaves key_deferred false after the reply).
let mut s_hr_utf = input_stream();
assert!(matches!(decode_no_alloc(&mut s_hr_utf, b"\xe2", 0), Event::None));
assert!(decode_no_alloc(&mut s_hr_utf, b"\xe2\x1b[?1u\x9c", hold - 10 * ms) == Event::KittyFlags(1));
assert!(matches!(s_hr_utf.cursor.mode, InputMode::Key));
assert!(s_hr_utf.cursor.saved_len == 1 && s_hr_utf.cursor.saved[0] == 0xe2);
assert!(s_hr_utf.cursor.key_hold_due == hold && s_hr_utf.deadline > hold);
let hr_utf: &[u8] = b"\xe2\x1b[?1u\x9c\x1b[=48;30;100;0;0t";
assert!(decode_host_report(&mut s_hr_utf, hr_utf, hold) == Event::Unknown(ti_span(6, 7)));
assert!(decode_host_report(&mut s_hr_utf, hr_utf, hold) == want_rz);
// Trailing ESC wakeups stay unclamped at now + esc_timeout_ns; delayed a + UTF-8 stays held.
let mut s_osc11 = input_stream();
let osc11: &[u8] = b"\xc3\x1b]11;rgb:0000/0000/0000\x07";
assert!(matches!(decode_no_alloc(&mut s_osc11, b"\xc3", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s_osc11, b"\xc3\x1b]1", 249 * ms), Event::None));
assert_eq!(s_osc11.deadline, 249 * ms + t25);
assert!(matches!(decode_no_alloc(&mut s_osc11, b"\xc3\x1b]1", hold), Event::None));
assert!(decode_no_alloc(&mut s_osc11, osc11, 251 * ms) == bg);
let tail_span = ti_span(osc11.len() as u64, osc11.len() as u64);
assert!(decode_no_alloc(&mut s_osc11, osc11, 251 * ms) == Event::Unknown(tail_span));
assert_eq!(s_osc11.deadline, 0);
// Under eight_bit_meta, ESC ] 1 at 249 ms promotes at 274 ms and expires before 'x' at 600 ms.
let mut s_ebm = InputStream::with_options(Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(decode_no_alloc(&mut s_ebm, b"\xe2\x9c", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s_ebm, b"\xe2\x9c\x1b]1", 249 * ms), Event::None));
assert_eq!(s_ebm.deadline, 249 * ms + t25);
assert!(decode_no_alloc(&mut s_ebm, b"\xe2\x9c\x1b]1x", 600 * ms) == ti_typed(b'b' as u32, MOD_ALT));
assert!(decode_no_alloc(&mut s_ebm, b"\xe2\x9c\x1b]1x", 600 * ms) == ti_alt_ascii(0x9c, 0));
assert!(decode_no_alloc(&mut s_ebm, b"\xe2\x9c\x1b]1x", 600 * ms) == ti_typed(b'x' as u32, 0));
assert_eq!(s_ebm.deadline, 0);
let mut sa = input_stream();
assert!(decode_no_alloc(&mut sa, b"a\xc3", 0) == ti_typed(b'a' as u32, 0));
assert!(matches!(decode_no_alloc(&mut sa, b"a\xc3", t25), Event::None));
assert_eq!(sa.deadline, t25 + hold);
let mut sae = input_stream();
assert!(decode_no_alloc(&mut sae, b"a\xc3\x1b", 0) == ti_typed(b'a' as u32, 0));
assert!(decode_no_alloc(&mut sae, b"a\xc3\x1b", t25) == Event::Unknown(ti_span(1, 2)));
assert_eq!(sae.deadline, 2 * t25);
// Interrupting OSC 0 and unterminated OSC 11 never slide key_hold_due or stall Host.
let mut s_osc = input_stream();
assert!(matches!(decode_no_alloc(&mut s_osc, b"\xc3", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s_osc, b"\xc3\x1b]0;x\x07", 200 * ms), Event::Unknown(_)));
assert!(matches!(decode_no_alloc(&mut s_osc, b"\xc3\x1b]0;x\x07", 200 * ms), Event::None));
assert_eq!(s_osc.deadline, hold);
assert!(decode_no_alloc(&mut s_osc, b"\xc3\x1b]0;x\x07", hold) == Event::Unknown(ti_span(7, 7)));
assert_eq!(s_osc.deadline, 0);
let mut s_open = input_stream();
assert!(matches!(decode_no_alloc(&mut s_open, b"\xc3", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s_open, b"\xc3\x1b]11;", 200 * ms), Event::None));
assert_eq!(s_open.deadline, 200 * ms + hold);
let open_ev = decode_no_alloc(&mut s_open, b"\xc3\x1b]11;", 200 * ms + hold);
assert!(open_ev == Event::Unknown(ti_span(6, 6)));
assert_eq!(s_open.deadline, 0);
let mut h_rep_dl: u64 = 0;
let mut h_rep_cont = false;
let mut h_rep_idle = false;
let mut h_open_cont = false;
let mut h_open_idle = false;
{
let mut h = host_from_fds(-1, -1);
h.pending_resize = true;
host_note_input_bytes_at(&mut h, b"\xc3", 0, false);
host_note_input_bytes_at(&mut h, b"\x1b]0;x\x07", 200 * ms, false);
h_rep_dl = host_effective_deadline(&h, 0);
h_rep_cont = host_continue_after_timeout_at(&mut h, 0, true, hold);
h_rep_idle = r7_host_is_idle(&h);
host_note_input_bytes_at(&mut h, b"\xc3", 0, false);
host_note_input_bytes_at(&mut h, b"\x1b]11;", 200 * ms, false);
h_open_cont = host_continue_after_timeout_at(&mut h, 0, true, 200 * ms + hold);
h_open_idle = r7_host_is_idle(&h);
host_disarm(&mut h);
let _ = Host::close(h);
}
assert_eq!(h_rep_dl, hold);
assert!(h_rep_cont);
assert!(h_rep_idle);
assert!(h_open_cont);
assert!(h_open_idle);
Ok(())
});
}

#[test]
fn r7_host_continue_after_timeout_at_keeps_waiting_when_esc_esc_rearms_trailing_esc() {
rt::testing::check(|| {
let t25: u64 = ESC_TIMEOUT_NS;
let mut ok: bool = false;
{
let mut h: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut h, b"\x1b]\x1b", 0, false);
h.pending_resize = true;
let open_ok: bool = host_defer_report(&h) && host_frame_deadline(&h) == t25;
// At 25 ms, ESC ] flushes and trailing ESC rearms for 50 ms; must continue while deadline is open.
let cont1: bool = host_continue_after_timeout_at(&mut h, 0, true, t25);
let rearm_ok: bool = host_defer_report(&h) && host_frame_deadline(&h) == t25 + t25;
// Caller deadline already elapsed -> must stop instead of continuing.
let stop_early: bool = !host_continue_after_timeout_at(&mut h, t25 + t25, true, t25 + 1);
// At 50 ms, trailing ESC expires and pending resize is unblocked.
let cont2: bool = host_continue_after_timeout_at(&mut h, 0, true, t25 + t25);
let done_ok: bool = !host_defer_report(&h) && host_frame_deadline(&h) == 0;
host_disarm(&mut h);
let _ = Host::close(h);
ok = open_ok && cont1 && rearm_ok && stop_early && cont2 && done_ok;
}
assert!(ok);
Ok(())
});
}
