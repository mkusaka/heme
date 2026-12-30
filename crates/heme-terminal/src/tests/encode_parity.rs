//! `pkg/terminal/encode_parity_tests.blood`.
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
#[allow(unused_imports)]
use crate::tests_win_console::*;

pub(crate) fn ep_text(b: &Bytes) -> Str {
rt::text::from_utf8_lossy(b)
}

pub(crate) fn ep_has(hay: &str, needle: &str) -> bool {
hay.contains(needle)
}

pub(crate) fn ep_count(hay: &str, needle: &str) -> u64 {
let hb = hay.as_bytes();
let nb = needle.as_bytes();
if nb.is_empty() || hb.len() < nb.len() {
return 0;
}
let mut n: u64 = 0;
let mut at: u64 = 0;
while (at + nb.len() as u64) <= hb.len() as u64 {
let hit = rt::bytes::find(hb, at, hb.len() as u64, nb);
if hit >= hb.len() as u64 {
break;
}
n += 1;
at = hit + 1;
}
n
}

#[test]
fn encode_parity_sgr_blink_hidden_overline_transitions_and_blank_masking() {
rt::testing::check(|| {
let mut e = new_encoder(false);
let mut out = Bytes::with_capacity(128);
let only3 = attr_with(attr_with(ATTR_BLINK, ATTR_HIDDEN), ATTR_OVERLINE);
write_sgr(&mut e, pack_cell_a(b'A' as u32, only3, 1), BLANK_B, &mut out);
assert_eq!(&*ep_text(&out), "\u{1b}[0;5;8;53m");
let mut e2 = new_encoder(false);
let mut out2 = Bytes::with_capacity(256);
let all = Attr { bits: ATTR_BOLD.bits | ATTR_DIM.bits | ATTR_ITALIC.bits | ATTR_UNDERLINE.bits | ATTR_BLINK.bits | ATTR_REVERSE.bits | ATTR_HIDDEN.bits | ATTR_STRIKE.bits | ATTR_UNDERCURL.bits | ATTR_OVERLINE.bits };
write_sgr(&mut e2, pack_cell_a(b'A' as u32, all, 1), BLANK_B, &mut out2);
assert_eq!(&*ep_text(&out2), "\u{1b}[0;1;2;3;4;5;7;8;9;53;4:3m");
out2.clear();
let keep = Attr { bits: ATTR_BOLD.bits | ATTR_DIM.bits | ATTR_ITALIC.bits | ATTR_UNDERLINE.bits | ATTR_REVERSE.bits | ATTR_STRIKE.bits | ATTR_UNDERCURL.bits };
write_sgr(&mut e2, pack_cell_a(b'B' as u32, keep, 1), BLANK_B, &mut out2);
assert_eq!(&*ep_text(&out2), "\u{1b}[25;28;55m");
// Re-enabling blink/hidden/overline after off transition emits 5;8;53 again.
out2.clear();
write_sgr(&mut e2, pack_cell_a(b'C' as u32, all, 1), BLANK_B, &mut out2);
assert_eq!(&*ep_text(&out2), "\u{1b}[5;8;53m");
// Full reset to plain cell emits bare reset.
out2.clear();
write_sgr(&mut e2, pack_cell_a(b'D' as u32, ATTR_NONE, 1), BLANK_B, &mut out2);
assert_eq!(&*ep_text(&out2), "\u{1b}[0m");
// Blank cells preserve overline in diff encoding while blink/hidden qualify as plain blanks for EL.
assert!(!plain_blank(pack_cell_a(b' ' as u32, ATTR_OVERLINE, 1)));
assert!(plain_blank(pack_cell_a(b' ' as u32, attr_with(ATTR_BLINK, ATTR_HIDDEN), 1)));
let mut g_over = new_grid(8, 1);
let mut e_over = new_encoder(false);
let st_over = Style { fg: Color::Default, bg: Color::Default, attr: ATTR_OVERLINE };
put_char(&mut g_over, 0, 0, rt::text::Char(b'A' as u32), default_style());
for c in 1u64..8 {
put_char(&mut g_over, c, 0, rt::text::Char(b' ' as u32), st_over);
}
let mut bout_over = Bytes::with_capacity(64);
let _ = diff(&mut g_over, &mut e_over, &mut bout_over);
let bs_over = ep_text(&bout_over);
assert!(ep_has(&bs_over, "53m") && !ep_has(&bs_over, "\u{1b}[K"));
let mut g_bh = new_grid(8, 1);
let mut e_bh = new_encoder(false);
let st_bh = Style { fg: Color::Default, bg: Color::Default, attr: attr_with(ATTR_BLINK, ATTR_HIDDEN) };
put_char(&mut g_bh, 0, 0, rt::text::Char(b'A' as u32), default_style());
for c in 1u64..8 {
put_char(&mut g_bh, c, 0, rt::text::Char(b' ' as u32), st_bh);
}
let mut bout_bh = Bytes::with_capacity(64);
let _ = diff(&mut g_bh, &mut e_bh, &mut bout_bh);
let bs_bh = ep_text(&bout_bh);
assert!(ep_has(&bs_bh, "\u{1b}[K") && !ep_has(&bs_bh, ";5m") && !ep_has(&bs_bh, ";8m") && !ep_has(&bs_bh, "\u{1b}[5m") && !ep_has(&bs_bh, "\u{1b}[8m"));
Ok(())
});
}

#[test]
fn encode_parity_osc_emitters_sanitization_and_ansi_256_euclidean_quantization() {
rt::testing::check(|| {
// OSC 22 mouse pointer and reset: valid ASCII [a-zA-Z0-9_-] names emit; any disallowed byte
// leaves out (including any existing prefix) untouched instead of rewriting the name.
let mut mp = Bytes::with_capacity(64);
assert!(write_mouse_pointer(&mut mp, "pointer"));
assert!(write_mouse_pointer(&mut mp, "nwse-resize"));
assert!(write_mouse_pointer(&mut mp, "left_ptr"));
write_mouse_pointer_reset(&mut mp);
assert_eq!(&*ep_text(&mp), "\u{1b}]22;pointer\u{1b}\\\u{1b}]22;nwse-resize\u{1b}\\\u{1b}]22;left_ptr\u{1b}\\\u{1b}]22;\u{1b}\\");
mp.clear();
assert!(write_mouse_pointer(&mut mp, ""));
assert_eq!(&*ep_text(&mp), "\u{1b}]22;\u{1b}\\");
mp.clear();
rt::push_bytes(&mut mp, "PRE:".as_bytes());
assert!(!write_mouse_pointer(&mut mp, "hand\u{1b}]52;c;YQ==\u{07}"));
assert!(!write_mouse_pointer(&mut mp, "?pointer;extra\n \u{9c}ok"));
assert!(!write_mouse_pointer(&mut mp, "?"));
assert!(!write_mouse_pointer(&mut mp, "<"));
assert!(!write_mouse_pointer(&mut mp, ">wait"));
assert!(!write_mouse_pointer(&mut mp, "=wait"));
assert!(!write_mouse_pointer(&mut mp, "nwse-resize,left_ptr"));
assert!(!write_mouse_pointer(&mut mp, &rt::text::repeat("p", 65)));
assert_eq!(&*ep_text(&mp), "PRE:");
mp.clear();
let p64 = rt::text::repeat("p", 64);
assert!(write_mouse_pointer(&mut mp, &p64));
assert_eq!(mp.len() as u64, 64 + 7);
// OSC 0 title + control sanitization.
let mut t0 = Bytes::with_capacity(64);
write_title_osc0(&mut t0, "hello");
assert_eq!(&*ep_text(&t0), "\u{1b}]0;hello\u{07}");
t0.clear();
write_title_osc0(&mut t0, "a\u{1b}]0;evil\u{07}\nb");
assert_eq!(&*ep_text(&t0), "\u{1b}]0;a b\u{07}");
// OSC 7501 program status, clear, query, progress clamping, hierarchical ids, and strict pkg/vt limits.
let mut ps = Bytes::with_capacity(256);
rt::push_bytes(&mut ps, "PRE:".as_bytes());
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Blocked, id: Some(Str::lit("root/child-1/sub_2")), kind: Some(BlockedKind::Permission), progress: Some(42), app: Some(Str::lit("app.v1+2")), title: Some(Str::lit("Hello")), message: Some(Str::lit("Done")) }));
assert_eq!(&*ep_text(&ps), "PRE:\u{1b}]7501;state=blocked:id=root/child-1/sub_2:kind=permission:progress=42:app=app.v1+2:title=SGVsbG8=:msg=RG9uZQ==\u{1b}\\");
ps.clear();
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Working, progress: Some(200), id: None, kind: None, app: None, title: None, message: None }));
assert_eq!(&*ep_text(&ps), "\u{1b}]7501;state=working:progress=100\u{1b}\\");
// Remaining state and blocked-kind wire spellings.
ps.clear();
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: None, kind: None, progress: None, app: None, title: None, message: None }));
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Done, id: None, kind: None, progress: None, app: None, title: None, message: None }));
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Error, id: None, kind: None, progress: None, app: None, title: None, message: None }));
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Clear, id: None, kind: None, progress: None, app: None, title: None, message: None }));
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Blocked, kind: Some(BlockedKind::Question), id: None, progress: None, app: None, title: None, message: None }));
assert!(write_program_status(&mut ps, &ProgramStatus { state: State::Blocked, kind: Some(BlockedKind::Auth), id: None, progress: None, app: None, title: None, message: None }));
assert_eq!(&*ep_text(&ps), "\u{1b}]7501;state=idle\u{1b}\\\u{1b}]7501;state=done\u{1b}\\\u{1b}]7501;state=error\u{1b}\\\u{1b}]7501;state=clear\u{1b}\\\u{1b}]7501;state=blocked:kind=question\u{1b}\\\u{1b}]7501;state=blocked:kind=auth\u{1b}\\");
// Out-of-state kind/progress, .Some(""), bad id/app, controls, and text limits return false and leave out untouched.
ps.clear();
rt::push_bytes(&mut ps, "PRE:".as_bytes());
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Done, kind: Some(BlockedKind::Auth), id: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Working, kind: Some(BlockedKind::Question), id: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Done, progress: Some(50), id: None, kind: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, progress: Some(0), id: None, kind: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::new()), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, app: Some(Str::new()), id: None, kind: None, progress: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, title: Some(Str::new()), id: None, kind: None, progress: None, app: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, message: Some(Str::new()), id: None, kind: None, progress: None, app: None, title: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::lit(" job1 ")), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::lit("job:1")), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus {
state: State::Idle,
id: Some(Str::lit("a//b")),
kind: None,
progress: None,
app: None,
title: None,
message: None
}));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::lit("/leading")), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::lit("trailing/")), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::lit("a/b/c/d/e/f/g/h/i")), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, app: Some(Str::lit("my app")), id: None, kind: None, progress: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, app: Some(Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")), id: None, kind: None, progress: None, title: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, title: Some(Str::lit("bad\u{07}title")), id: None, kind: None, progress: None, app: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, message: Some(Str::lit("bad\u{9c}msg")), id: None, kind: None, progress: None, app: None, title: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, title: Some(rt::text::repeat("t", 193)), id: None, kind: None, progress: None, app: None, message: None }));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, message: Some(rt::text::repeat("m", 2049)), id: None, kind: None, progress: None, app: None, title: None }));
// Exact 128-byte id (32 + 1 + 32 + 1 + 32 + 1 + 29) is accepted; exact 129-byte id is rejected.
let seg32 = rt::text::repeat("x", 32);
let tail29 = rt::text::repeat("x", 29);
let tail30 = rt::text::repeat("x", 30);
let id128 = rt::text(&[&seg32, &"/", &seg32, &"/", &seg32, &"/", &tail29]);
let id129 = rt::text(&[&seg32, &"/", &seg32, &"/", &seg32, &"/", &tail30]);
assert_eq!(id128.len() as u64, 128);
assert_eq!(id129.len() as u64, 129);
let mut ps128 = Bytes::with_capacity(200);
assert!(write_program_status(&mut ps128, &ProgramStatus { state: State::Idle, id: Some(id128), kind: None, progress: None, app: None, title: None, message: None }));
assert!(ep_has(&ep_text(&ps128), ":id="));
assert!(!write_program_status(&mut ps, &ProgramStatus { state: State::Idle, id: Some(id129), kind: None, progress: None, app: None, title: None, message: None }));
assert!(!write_program_status_clear(&mut ps, &Some(Str::new())));
assert!(!write_program_status_clear(&mut ps, &Some(Str::lit(" job1 "))));
assert!(!write_program_status_clear(&mut ps, &Some(Str::lit("job:1"))));
assert!(!write_program_status_clear(&mut ps, &Some(Str::lit(":;="))));
assert!(!write_program_status_clear(&mut ps, &Some(Str::lit("\u{e9}"))));
assert_eq!(&*ep_text(&ps), "PRE:");
ps.clear();
rt::push_bytes(&mut ps, "PRE:".as_bytes());
assert!(write_program_status_clear(&mut ps, &Some(Str::lit("p1/child"))));
assert_eq!(&*ep_text(&ps), "PRE:\u{1b}]7501;state=clear:id=p1/child\u{1b}\\");
ps.clear();
assert!(write_program_status_clear(&mut ps, &None));
assert_eq!(&*ep_text(&ps), "\u{1b}]7501;state=clear\u{1b}\\");
ps.clear();
write_program_status_query(&mut ps);
assert_eq!(&*ep_text(&ps), "\u{1b}]7501;?\u{1b}\\");
// OSC 7577 resume + strict non-empty even-length MAC hex validation + prefix preservation.
ps.clear();
rt::push_bytes(&mut ps, "PRE:".as_bytes());
assert!(write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::lit("/tmp"), argv: &[Str::lit("a"), Str::lit("b c")] }, &Some(Str::lit("deadbeef"))));
assert_eq!(&*ep_text(&ps), "PRE:\u{1b}]7577;pid=1234:time=1700000000:argv=YQ==,YiBj:cwd=L3RtcA==:mac=deadbeef\u{1b}\\");
ps.clear();
rt::push_bytes(&mut ps, "PRE:".as_bytes());
assert!(!write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::new(), argv: &[] }, &Some(Str::new())));
assert!(!write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::new(), argv: &[] }, &Some(Str::lit("de:ad\u{1b}]0;x\u{07}"))));
assert!(!write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::new(), argv: &[] }, &Some(Str::lit("zzz:;"))));
assert!(!write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::new(), argv: &[] }, &Some(Str::lit("abc"))));
assert_eq!(&*ep_text(&ps), "PRE:");
ps.clear();
assert!(write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::new(), argv: &[] }, &None));
assert_eq!(&*ep_text(&ps), "\u{1b}]7577;pid=1234:time=1700000000\u{1b}\\");
ps.clear();
assert!(write_program_resume(&mut ps, 1234, 1700000000, &ProgramResume::Clear, &None));
assert_eq!(&*ep_text(&ps), "\u{1b}]7577;pid=1234:time=1700000000:clear=1\u{1b}\\");
let mut rb = Bytes::with_capacity(128);
write_program_resume_body(&mut rb, 1234, 1700000000, &ProgramResume::Resume { cwd: Str::lit("/tmp"), argv: &[Str::lit("a"), Str::lit("b c")] });
assert_eq!(&*ep_text(&rb), "pid=1234:time=1700000000:argv=YQ==,YiBj:cwd=L3RtcA==");
// OSC 8 link open with optional id, sanitized URL, empty/all-control URL id suppression, and close.
let mut lk = Bytes::with_capacity(128);
write_link_open(&mut lk, 0, "https://example.com/x");
write_link_open(&mut lk, 7, "https://example.com/y");
write_link_close(&mut lk);
assert_eq!(&*ep_text(&lk), "\u{1b}]8;;https://example.com/x\u{1b}\\\u{1b}]8;id=7;https://example.com/y\u{1b}\\\u{1b}]8;;\u{1b}\\");
lk.clear();
write_link_open(&mut lk, 7, "");
write_link_open(&mut lk, 7, "\u{1b}\u{07}\u{9c}\r\n");
assert_eq!(&*ep_text(&lk), "\u{1b}]8;;\u{1b}\\\u{1b}]8;;\u{1b}\\");
lk.clear();
write_link_open(&mut lk, 0, "https://x/\u{1b}]52;c;YQ==\u{07}\u{9c}\r\n\u{9b}y");
assert_eq!(&*ep_text(&lk), "\u{1b}]8;;https://x/]52;c;YQ==y\u{1b}\\");
// Notification custom prefix (sanitized) only affects OSC 99 ids; optional titles omit OSC 777 title field.
let mut nf = Bytes::with_capacity(128);
assert!(write_notification_with_prefix(&mut nf, NotifyProto::Osc99, Mux::None, "custom", &Some(Str::lit("T")), "hi", 42));
assert_eq!(&*ep_text(&nf), "\u{1b}]99;i=custom-42:p=title:e=1:d=0;VA==\u{1b}\\\u{1b}]99;i=custom-42:p=body:e=1:d=1;aGk=\u{1b}\\");
nf.clear();
assert!(write_notification_with_prefix(&mut nf, NotifyProto::Osc99, Mux::None, "x:y;z ]/?_+.-\u{07}\u{011b}\u{0107}", &None, "hi", 3));
assert_eq!(&*ep_text(&nf), "\u{1b}]99;i=xyz_+.--3:p=body:e=1:d=1;aGk=\u{1b}\\");
nf.clear();
assert!(write_notification_with_prefix(&mut nf, NotifyProto::Osc99, Mux::None, "", &None, "hi", 3));
assert_eq!(&*ep_text(&nf), "\u{1b}]99;i=3:p=body:e=1:d=1;aGk=\u{1b}\\");
// Oversized OSC 99 prefix is capped to the 99-byte id budget while preserving distinct numeric suffixes.
let mut long_prefix_bytes = Bytes::with_capacity(120);
for _i in 0u64..120 {
rt::push_byte(&mut long_prefix_bytes, b'p');
}
let long_prefix = ep_text(&long_prefix_bytes);
let mut nf_long7 = Bytes::with_capacity(256);
let mut nf_long8 = Bytes::with_capacity(256);
assert!(write_notification_with_prefix(&mut nf_long7, NotifyProto::Osc99, Mux::None, &long_prefix, &None, "hi", 7));
assert!(write_notification_with_prefix(&mut nf_long8, NotifyProto::Osc99, Mux::None, &long_prefix, &None, "hi", 8));
let s_long7 = ep_text(&nf_long7);
let s_long8 = ep_text(&nf_long8);
assert!(s_long7 != s_long8);
assert!(ep_has(&s_long7, "-7:p=body") && ep_has(&s_long8, "-8:p=body"));
let sep7 = rt::bytes::find(&nf_long7, 7, nf_long7.len() as u64, b":p=");
assert_eq!(sep7 - 7, 99);
let mut nf_max_id = Bytes::with_capacity(256);
assert!(write_notification_with_prefix(&mut nf_max_id, NotifyProto::Osc99, Mux::None, &long_prefix, &None, "hi", u64::MAX));
let sep_max = rt::bytes::find(&nf_max_id, 7, nf_max_id.len() as u64, b":p=");
assert!(sep_max - 7 == 99 && ep_has(&ep_text(&nf_max_id), "-18446744073709551615:p=body"));
// Oversized OSC 99 payloads (>2048 raw bytes) chunk on UTF-8 scalar boundaries (pre-encoding)
// with d=0 then d=1, and wrap each chunk independently under Tmux and Screen passthrough.
let mut utf8_body_bytes = Bytes::with_capacity(3073);
rt::push_byte(&mut utf8_body_bytes, b'a');
for _i in 0u64..1024 {
rt::push_bytes(&mut utf8_body_bytes, "\u{6771}".as_bytes());
}
let utf8_body = ep_text(&utf8_body_bytes);
let mut nf_big = Bytes::with_capacity(5000);
assert!(write_notification_with_prefix(&mut nf_big, NotifyProto::Osc99, Mux::None, "app", &None, &utf8_body, 9));
let s_big = ep_text(&nf_big);
assert_eq!(ep_count(&s_big, "\u{1b}]99;i=app-9:p=body:"), 2);
assert!(ep_count(&s_big, ":e=1:d=0;") == 1 && ep_count(&s_big, ":e=1:d=1;") == 1);
// Both base64 chunks decode to valid UTF-8 and concatenate back to the exact original payload.
let big_view = &nf_big[..];
let c1_start = rt::bytes::find(big_view, 0, big_view.len() as u64, b":d=0;") + 5;
let c1_end = rt::bytes::find(big_view, c1_start, big_view.len() as u64, b"\x1b\\");
let c2_start = rt::bytes::find(big_view, c1_end, big_view.len() as u64, b":d=1;") + 5;
let c2_end = rt::bytes::find(big_view, c2_start, big_view.len() as u64, b"\x1b\\");
let dec1: Vec<u8> = match rt::enc::base64_decode_vec(&big_view[c1_start as usize..c1_end as usize], Base64::Standard) { Ok(v) => v, Err(Malformed { .. }) => Vec::new(), };
let dec2: Vec<u8> = match rt::enc::base64_decode_vec(&big_view[c2_start as usize..c2_end as usize], Base64::Standard) { Ok(v) => v, Err(Malformed { .. }) => Vec::new(), };
assert!(rt::bytes::is_valid_utf8(&dec1) && rt::bytes::is_valid_utf8(&dec2));
assert!(dec1.len() == 2047 && dec2.len() == 1026);
let mut rebuilt = Bytes::with_capacity(3073);
rt::push_bytes(&mut rebuilt, &dec1);
rt::push_bytes(&mut rebuilt, &dec2);
assert_eq!(&*ep_text(&rebuilt), &*utf8_body);
// Tmux wraps title and each body chunk independently with doubled ESC.
let mut nf_tmux = Bytes::with_capacity(5000);
assert!(write_notification_with_prefix(&mut nf_tmux, NotifyProto::Osc99, Mux::Tmux, "app", &Some(Str::lit("T")), &utf8_body, 9));
let s_tmux = ep_text(&nf_tmux);
assert_eq!(ep_count(&s_tmux, "\u{1b}Ptmux;"), 3);
assert!(s_tmux.starts_with("\u{1b}Ptmux;\u{1b}\u{1b}]99;i=app-9:p=title:e=1:d=0;VA==\u{1b}\u{1b}\\\u{1b}\\"));
// Screen uses BEL terminator and 252-byte DCS chunks; Zellij writes unwrapped ST.
let mut s200_buf = Bytes::with_capacity(200);
for _i in 0u64..200 {
rt::push_byte(&mut s200_buf, b'z');
}
let mut nf_scr = Bytes::with_capacity(512);
assert!(write_notification_with_prefix(&mut nf_scr, NotifyProto::Osc99, Mux::Screen, "app", &None, &ep_text(&s200_buf), 4));
let s_scr = ep_text(&nf_scr);
assert!(ep_count(&s_scr, "\u{1b}P") == 2 && s_scr.ends_with("\u{07}\u{1b}\\"));
let mut nf_zel = Bytes::with_capacity(128);
assert!(write_notification_with_prefix(&mut nf_zel, NotifyProto::Osc99, Mux::Zellij, "app", &None, "hi", 4));
assert_eq!(&*ep_text(&nf_zel), "\u{1b}]99;i=app-4:p=body:e=1:d=1;aGk=\u{1b}\\");
let mut none_n = Bytes::with_capacity(16);
assert!(!write_notification_with_prefix(&mut none_n, NotifyProto::None, Mux::None, "x", &Some(Str::lit("T")), "hi", 1));
assert_eq!(none_n.len() as u64, 0);
let mut n777_none = Bytes::with_capacity(128);
assert!(write_notification_with_prefix(&mut n777_none, NotifyProto::Osc777, Mux::None, "p", &None, "hi", 1));
assert_eq!(&*ep_text(&n777_none), "\u{1b}]777;notify;hi;\u{1b}\\");
let mut n777_empty = Bytes::with_capacity(128);
assert!(write_notification_with_prefix(&mut n777_empty, NotifyProto::Osc777, Mux::None, "p", &Some(Str::new()), "hi", 1));
assert_eq!(&*ep_text(&n777_empty), "\u{1b}]777;notify;;hi\u{1b}\\");
let mut n9_digit = Bytes::with_capacity(64);
assert!(write_notification_with_prefix(&mut n9_digit, NotifyProto::Osc9, Mux::None, "p", &None, "4;1;50", 1));
assert_eq!(&*ep_text(&n9_digit), "\u{1b}]9; 4;1;50\u{1b}\\");
// write_explicit_width clamps to 7, pads, sanitizes, and caps oversized payloads at 4096 bytes.
let mut o66 = Bytes::with_capacity(64);
write_explicit_width(&mut o66, 9, "Y");
assert_eq!(&*ep_text(&o66), "\u{1b}]66;w=7;Y\u{1b}\\  ");
let mut o66_4096_buf = Bytes::with_capacity(4098);
for _i in 0u64..4096 {
rt::push_byte(&mut o66_4096_buf, b'a');
}
// Removable CR beyond 4096 raw bytes still fits because the cap applies to sanitized bytes.
rt::push_byte(&mut o66_4096_buf, 0x0D);
let mut o66_ok = Bytes::with_capacity(4200);
write_explicit_width(&mut o66_ok, 1, &ep_text(&o66_4096_buf));
assert_eq!(o66_ok.len() as u64, 4096 + 11);
rt::push_byte(&mut o66_4096_buf, b'a');
let mut o66_over = Bytes::with_capacity(64);
write_explicit_width(&mut o66_over, 9, &ep_text(&o66_4096_buf));
assert_eq!(&*ep_text(&o66_over), "\u{1b}]66;w=7;?\u{1b}\\  ");
// Euclidean quantization: exact entries, non-exact nearest match, non-zero tie, and index 255.
assert_eq!(rgb_to_ansi256_euclidean(0, 0, 0), 0);
assert_eq!(rgb_to_ansi256_euclidean(255, 0, 0), 9);
assert_eq!(rgb_to_ansi256_euclidean(0, 128, 0), 2);
assert_eq!(rgb_to_ansi256_euclidean(255, 255, 255), 15);
assert_eq!(rgb_to_ansi256_euclidean(95, 135, 175), 67);
assert_eq!(rgb_to_ansi256_euclidean(100, 140, 180), 67);
assert_eq!(rgb_to_ansi256_euclidean(250, 10, 10), 9);
assert_eq!(rgb_to_ansi256_euclidean(58, 58, 58), 237);
assert_eq!(rgb_to_ansi256_euclidean(48, 48, 48), 236);
assert_eq!(rgb_to_ansi256_euclidean(53, 53, 53), 236);
assert_eq!(rgb_to_ansi256_euclidean(238, 238, 238), 255);
Ok(())
});
}

#[test]
fn encode_parity_osc_52_targets_query_and_passthrough_sizing() {
rt::testing::check(|| {
// Exact XTerm OSC 52 wire letters: Clipboard ('c'), Primary ('p'), Secondary ('q'), Select ('s').
let mut cb = Bytes::with_capacity(64);
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Clipboard, b"hi", Mux::None));
assert_eq!(&*ep_text(&cb), "\u{1b}]52;c;aGk=\u{07}");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Primary, b"hi", Mux::None));
assert_eq!(&*ep_text(&cb), "\u{1b}]52;p;aGk=\u{07}");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Secondary, b"hi", Mux::None));
assert_eq!(&*ep_text(&cb), "\u{1b}]52;q;aGk=\u{07}");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Select, b"hi", Mux::None));
assert_eq!(&*ep_text(&cb), "\u{1b}]52;s;aGk=\u{07}");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Clipboard, b"hi", Mux::Tmux));
assert_eq!(&*ep_text(&cb), "\u{1b}Ptmux;\u{1b}\u{1b}]52;c;aGk=\u{07}\u{1b}\\");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Clipboard, b"hi", Mux::Screen));
assert_eq!(&*ep_text(&cb), "\u{1b}P\u{1b}]52;c;aGk=\u{07}\u{1b}\\");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Clipboard, b"hi", Mux::Zellij));
assert_eq!(&*ep_text(&cb), "\u{1b}]52;c;aGk=\u{07}");
// Literal "?" payload encodes to "Pw==" (not a query); NUL/control bytes base64-encode safely;
// empty payload clears selection; existing out prefix is preserved.
cb.clear();
rt::push_bytes(&mut cb, "PRE:".as_bytes());
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Clipboard, b"?", Mux::None));
assert_eq!(&*ep_text(&cb), "PRE:\u{1b}]52;c;Pw==\u{07}");
cb.clear();
rt::push_bytes(&mut cb, "PRE:".as_bytes());
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Clipboard, b"\x00\x1b\x07\x9c", Mux::Tmux));
assert_eq!(&*ep_text(&cb), "PRE:\u{1b}Ptmux;\u{1b}\u{1b}]52;c;ABsHnA==\u{07}\u{1b}\\");
cb.clear();
assert!(write_clipboard_target(&mut cb, ClipboardTarget::Secondary, b"", Mux::None));
assert_eq!(&*ep_text(&cb), "\u{1b}]52;q;\u{07}");
assert_eq!(&*clip_seq_for("hi", Mux::None), "\u{1b}]52;c;aGk=\u{07}");
assert_eq!(&*clip_seq_for("hi", Mux::Tmux), "\u{1b}Ptmux;\u{1b}\u{1b}]52;c;aGk=\u{07}\u{1b}\\");
assert_eq!(&*clip_seq_for("hi", Mux::Screen), "\u{1b}P\u{1b}]52;c;aGk=\u{07}\u{1b}\\");
assert_eq!(&*clip_seq_for("hi", Mux::Zellij), "\u{1b}]52;c;aGk=\u{07}");
// Explicit OSC 52 read query emits '?' payload rather than clearing secondary selection.
let mut q = Bytes::with_capacity(64);
write_clipboard_query(&mut q, ClipboardTarget::Clipboard, Mux::None);
assert_eq!(&*ep_text(&q), "\u{1b}]52;c;?\u{07}");
q.clear();
write_clipboard_query(&mut q, ClipboardTarget::Primary, Mux::Zellij);
assert_eq!(&*ep_text(&q), "\u{1b}]52;p;?\u{07}");
q.clear();
write_clipboard_query(&mut q, ClipboardTarget::Secondary, Mux::Tmux);
assert_eq!(&*ep_text(&q), "\u{1b}Ptmux;\u{1b}\u{1b}]52;q;?\u{07}\u{1b}\\");
q.clear();
write_clipboard_query(&mut q, ClipboardTarget::Select, Mux::Screen);
assert_eq!(&*ep_text(&q), "\u{1b}P\u{1b}]52;s;?\u{07}\u{1b}\\");
// Exact clipboard_sequence_size across empty, base64 padding, and Screen 252-byte chunk boundaries.
// 183 raw bytes -> 244 base64 + 8 = 252 bytes (1 Screen chunk); 184 raw bytes -> 248 + 8 = 256 (2 chunks).
let lengths: [u64; 7] = [0, 1, 2, 3, 183, 184, 200];
let muxes: [Mux; 4] = [Mux::None, Mux::Tmux, Mux::Screen, Mux::Zellij];
let targets: [ClipboardTarget; 4] = [ClipboardTarget::Clipboard, ClipboardTarget::Primary, ClipboardTarget::Secondary, ClipboardTarget::Select];
for &plen in lengths.iter() {
let mut payload = Bytes::with_capacity(plen as usize);
for _i in 0..plen {
rt::push_byte(&mut payload, b'a');
}
for &mux in muxes.iter() {
let expected = clipboard_sequence_size(plen, mux);
for &tgt in targets.iter() {
let mut exact = Bytes::with_capacity(512);
assert!(write_clipboard_target(&mut exact, tgt, &payload, mux));
assert!(expected == Some(exact.len() as u64));
}
}
}
let mut p183 = Bytes::with_capacity(183);
for _i in 0u64..183 {
rt::push_byte(&mut p183, b'a');
}
let mut scr_1 = Bytes::with_capacity(512);
assert!(write_clipboard_target(&mut scr_1, ClipboardTarget::Clipboard, &p183, Mux::Screen));
let scr_1_str = ep_text(&scr_1);
assert!(ep_count(&scr_1_str, "\u{1b}P") == 1 && ep_count(&scr_1_str, "\u{1b}\\") == 1);
let mut p184 = Bytes::with_capacity(184);
for _i in 0u64..184 {
rt::push_byte(&mut p184, b'a');
}
let mut scr_2 = Bytes::with_capacity(512);
assert!(write_clipboard_target(&mut scr_2, ClipboardTarget::Clipboard, &p184, Mux::Screen));
let scr_2_str = ep_text(&scr_2);
assert!(ep_count(&scr_2_str, "\u{1b}P") == 2 && ep_count(&scr_2_str, "\u{1b}\\") == 2);
assert!(scr_2_str.starts_with("\u{1b}P\u{1b}]52;c;") && scr_2_str.ends_with("\u{07}\u{1b}\\"));
// Exact u32.MAX boundary succeeds without overflow; u32.MAX + 1 returns None.
assert!(clipboard_sequence_size(u32::MAX as u64, Mux::None) == Some(5726623068));
assert!(clipboard_sequence_size(u32::MAX as u64, Mux::Tmux) == Some(5726623078));
assert!(clipboard_sequence_size(u32::MAX as u64, Mux::Screen) == Some(5817521848));
assert!(clipboard_sequence_size(u32::MAX as u64, Mux::Zellij) == Some(5726623068));
assert!(matches!(clipboard_sequence_size(u32::MAX as u64 + 1, Mux::None), None));
assert!(matches!(clipboard_sequence_size(u32::MAX as u64 + 1, Mux::Screen), None));
Ok(())
});
}

#[test]
fn encode_parity_encoder_explicit_width_and_link_id_emission() {
rt::testing::check(|| {
let mut g = new_grid(8, 1);
let mut e = new_encoder(false);
e.explicit_width = true;
let _ = put_str(&mut g, 0, 0, "A\u{6771}B", default_style());
let mut out = Bytes::with_capacity(256);
let _ = diff(&mut g, &mut e, &mut out);
let s = ep_text(&out);
assert!(ep_has(&s, "\u{1b}]66;w=2;\u{6771}\u{1b}\\"));
assert!(ep_has(&s, "A") && ep_has(&s, "B"));
assert!(!ep_has(&s, "]66;w=1;A"));
// Width-1 non-ASCII takes OSC 66, but inline and pooled Kitty placeholders bypass it.
let mut g2 = new_grid(6, 1);
let mut e2 = new_encoder(false);
e2.explicit_width = true;
e2.explicit_cursor_pos = true;
put_char(&mut g2, 0, 0, rt::text::Char(0xe9), default_style());
put_char(&mut g2, 1, 0, rt::text::Char(0x10EEEE), default_style());
put_char(&mut g2, 2, 0, rt::text::Char(b'X' as u32), default_style());
// Pooled Kitty placeholder with official diacritics up through U+1D244 (col index 296) and
// 3rd MSB diacritic at index 255 (U+A8E5) bypasses OSC 66.
let _ = put_str(&mut g2, 3, 0, "\u{10EEEE}\u{0305}\u{1D244}\u{A8E5}Y", default_style());
let mut out2 = Bytes::with_capacity(256);
let _ = diff(&mut g2, &mut e2, &mut out2);
let s2 = ep_text(&out2);
assert!(ep_has(&s2, "\u{1b}]66;w=1;\u{e9}\u{1b}\\"));
assert!(ep_has(&s2, "\u{10EEEE}") && !ep_has(&s2, "]66;w=1;\u{10EEEE}"));
assert!(ep_has(&s2, "\u{10EEEE}\u{0305}\u{1D244}\u{A8E5}"));
// explicit_cursor_pos stays a hard guard after both wrapped non-ASCII (e9) and bypassed Kitty placeholders.
assert!(ep_has(&s2, "\u{1b}[1;2H\u{10EEEE}"));
assert!(ep_has(&s2, "\u{1b}[1;3HX") && ep_has(&s2, "\u{1b}[1;5HY"));
// Both explicit_width and explicit_cursor_pos on a wide non-placeholder glyph emit OSC 66 AND explicit CUP.
let mut g_both = new_grid(6, 1);
let mut e_both = new_encoder(false);
e_both.explicit_width = true;
e_both.explicit_cursor_pos = true;
let _ = put_str(&mut g_both, 0, 0, "\u{6771}W", default_style());
let mut out_both = Bytes::with_capacity(128);
let _ = diff(&mut g_both, &mut e_both, &mut out_both);
let s_both = ep_text(&out_both);
assert!(ep_has(&s_both, "\u{1b}]66;w=2;\u{6771}\u{1b}\\") && ep_has(&s_both, "\u{1b}[1;3HW"));
// Pooled combining cluster takes OSC 66 without losing its width, and hazard scalars paint spaces
// so the cursor stays aligned for following cells instead of emitting empty OSC 66 or shifting left.
let mut g_pool = new_grid(6, 1);
let mut e_pool = new_encoder(false);
e_pool.explicit_width = true;
let _ = put_str(&mut g_pool, 0, 0, "e\u{0301}Z", default_style());
let mut out_pool = Bytes::with_capacity(128);
let _ = diff(&mut g_pool, &mut e_pool, &mut out_pool);
let s_pool = ep_text(&out_pool);
assert!(ep_has(&s_pool, "\u{1b}]66;w=1;e\u{0301}\u{1b}\\Z"));
let mut g_haz = new_grid(6, 1);
let mut e_haz = new_encoder(false);
e_haz.explicit_width = true;
g_haz.next_a[0] = pack_cell_a(0x85, ATTR_NONE, 1);
g_haz.next_a[1] = pack_cell_a(0x1b, ATTR_NONE, 1);
g_haz.next_a[2] = pack_cell_a(0x07, ATTR_NONE, 1);
g_haz.next_a[3] = pack_cell_a(0x7f, ATTR_NONE, 1);
put_char(&mut g_haz, 4, 0, rt::text::Char(b'Q' as u32), default_style());
let mut out_haz = Bytes::with_capacity(128);
let _ = diff(&mut g_haz, &mut e_haz, &mut out_haz);
let s_haz = ep_text(&out_haz);
assert!(ep_has(&s_haz, "    Q") && !ep_has(&s_haz, "]66;w=1;\u{1b}\\"));
assert!(!ep_has(&s_haz, "\u{85}") && !ep_has(&s_haz, "\u{07}") && !ep_has(&s_haz, "\u{7f}"));
// Pooled clusters starting with U+10EEEE that carry tabs, printable text, or embedded controls
// do not bypass OSC 66 width enforcement, so they cannot overwrite adjacent cells.
let mut g_kp = new_grid(7, 1);
let mut e_kp = new_encoder(false);
e_kp.explicit_width = true;
let kp_tab = pool_intern(&mut g_kp.pool, "\u{10EEEE}\t");
let kp_txt = pool_intern(&mut g_kp.pool, "\u{10EEEE}A");
let kp_esc = pool_intern(&mut g_kp.pool, "\u{10EEEE}\u{0305}\u{1b}]52;c;YQ==\u{07}");
let kp_zwj = pool_intern(&mut g_kp.pool, "\u{10EEEE}\u{200D}");
let kp_non_kitty = pool_intern(&mut g_kp.pool, "\u{10EEEE}\u{0308}");
let kp_msb_over = pool_intern(&mut g_kp.pool, "\u{10EEEE}\u{0305}\u{0305}\u{A8E6}");
g_kp.next_a[0] = pack_cell_a(kp_tab, ATTR_NONE, 1);
g_kp.next_a[1] = pack_cell_a(kp_txt, ATTR_NONE, 1);
g_kp.next_a[2] = pack_cell_a(kp_esc, ATTR_NONE, 1);
g_kp.next_a[3] = pack_cell_a(kp_zwj, ATTR_NONE, 1);
g_kp.next_a[4] = pack_cell_a(kp_non_kitty, ATTR_NONE, 1);
g_kp.next_a[5] = pack_cell_a(kp_msb_over, ATTR_NONE, 1);
put_char(&mut g_kp, 6, 0, rt::text::Char(b'K' as u32), default_style());
let mut out_kp = Bytes::with_capacity(256);
let _ = diff(&mut g_kp, &mut e_kp, &mut out_kp);
let s_kp = ep_text(&out_kp);
assert!(ep_has(&s_kp, "\u{1b}]66;w=1;\u{10EEEE} \u{1b}\\"));
assert!(ep_has(&s_kp, "\u{1b}]66;w=1;\u{10EEEE}A\u{1b}\\"));
assert!(ep_has(&s_kp, "\u{1b}]66;w=1;\u{10EEEE}\u{0305}\u{1b}\\"));
assert!(ep_has(&s_kp, "\u{1b}]66;w=1;\u{10EEEE}\u{200D}\u{1b}\\"));
assert!(ep_has(&s_kp, "\u{1b}]66;w=1;\u{10EEEE}\u{0308}\u{1b}\\"));
assert!(ep_has(&s_kp, "\u{1b}]66;w=1;\u{10EEEE}\u{0305}\u{0305}\u{A8E6}\u{1b}\\K"));
assert!(!ep_has(&s_kp, "]52;c;"));
// Placeholder prefix with >3 combining marks cannot bypass OSC 66's 4096-byte cap.
let mut kp_over_buf = Bytes::with_capacity(4210);
rt::push_bytes(&mut kp_over_buf, "\u{10EEEE}".as_bytes());
for _i in 0u64..2100 {
rt::push_byte(&mut kp_over_buf, 0xCC);
rt::push_byte(&mut kp_over_buf, 0x81);
}
let mut g_kpo = new_grid(4, 1);
let mut e_kpo = new_encoder(false);
e_kpo.explicit_width = true;
let kpo_id = pool_intern(&mut g_kpo.pool, &ep_text(&kp_over_buf));
g_kpo.next_a[0] = pack_cell_a(kpo_id, ATTR_NONE, 1);
put_char(&mut g_kpo, 1, 0, rt::text::Char(b'P' as u32), default_style());
let mut out_kpo = Bytes::with_capacity(128);
let _ = diff(&mut g_kpo, &mut e_kpo, &mut out_kpo);
assert!(ep_has(&ep_text(&out_kpo), "\u{1b}]66;w=1;?\u{1b}\\P") && out_kpo.len() < 64);
// Pooled cluster exceeding OSC 66's 4096-byte text cap falls back to width-preserving replacement.
let mut huge_buf = Bytes::with_capacity(4200);
rt::push_byte(&mut huge_buf, b'e');
for _i in 0u64..2100 {
rt::push_byte(&mut huge_buf, 0xCC);
rt::push_byte(&mut huge_buf, 0x81);
}
let mut g_huge = new_grid(4, 1);
let mut e_huge = new_encoder(false);
e_huge.explicit_width = true;
let huge_id = pool_intern(&mut g_huge.pool, &ep_text(&huge_buf));
g_huge.next_a[0] = pack_cell_a(huge_id, ATTR_NONE, 1);
put_char(&mut g_huge, 1, 0, rt::text::Char(b'M' as u32), default_style());
let mut out_huge = Bytes::with_capacity(128);
let _ = diff(&mut g_huge, &mut e_huge, &mut out_huge);
let s_huge = ep_text(&out_huge);
assert!(ep_has(&s_huge, "\u{1b}]66;w=1;?\u{1b}\\M") && out_huge.len() < 64);
// Oversized pooled cluster containing only removable controls sanitizes to empty and paints spaces.
let mut ctrl_buf = Bytes::with_capacity(4200);
for _i in 0u64..4200 {
rt::push_byte(&mut ctrl_buf, 0x0D);
}
let mut g_ctrl = new_grid(4, 1);
let mut e_ctrl = new_encoder(false);
e_ctrl.explicit_width = true;
let ctrl_id = pool_intern(&mut g_ctrl.pool, &ep_text(&ctrl_buf));
g_ctrl.next_a[0] = pack_cell_a(ctrl_id, ATTR_NONE, 1);
put_char(&mut g_ctrl, 1, 0, rt::text::Char(b'N' as u32), default_style());
let mut out_ctrl = Bytes::with_capacity(128);
let _ = diff(&mut g_ctrl, &mut e_ctrl, &mut out_ctrl);
assert!(ep_has(&ep_text(&out_ctrl), " N") && !ep_has(&ep_text(&out_ctrl), "]66;w=1;"));
// REP never fires after OSC 66 wrapped non-ASCII runs even when both rep and explicit_width are enabled.
let mut g_rep = new_grid(8, 1);
let mut e_rep = new_encoder(false);
e_rep.rep = true;
e_rep.explicit_width = true;
for col in 0u64..8 {
put_char(&mut g_rep, col, 0, rt::text::Char(0x2500), default_style());
}
let mut out_rep = Bytes::with_capacity(256);
let _ = diff(&mut g_rep, &mut e_rep, &mut out_rep);
let s_rep = ep_text(&out_rep);
assert!(ep_has(&s_rep, "\u{1b}]66;w=1;\u{2500}\u{1b}\\") && !ep_has(&s_rep, "b"));
// Print-through skips non-ASCII cells under explicit_width instead of under-pricing OSC 66.
let mut g_pt = new_grid(8, 1);
let mut e_pt = new_encoder(false);
e_pt.explicit_width = true;
let _ = put_str(&mut g_pt, 0, 0, "a\u{e9}b", default_style());
let mut pt_out = Bytes::with_capacity(128);
let _ = diff(&mut g_pt, &mut e_pt, &mut pt_out);
pt_out.clear();
put_char(&mut g_pt, 0, 0, rt::text::Char(b'x' as u32), default_style());
put_char(&mut g_pt, 2, 0, rt::text::Char(b'z' as u32), default_style());
let _ = diff(&mut g_pt, &mut e_pt, &mut pt_out);
let pt_s = ep_text(&pt_out);
assert!(!ep_has(&pt_s, "\u{e9}") && ep_has(&pt_s, "x") && ep_has(&pt_s, "z"));
// emit_link_ids adds id=<slot> only when enabled.
let mut g3 = new_grid(4, 1);
let mut e3 = new_encoder(false);
e3.osc8 = true;
e3.emit_link_ids = true;
put_char(&mut g3, 0, 0, rt::text::Char(b'a' as u32), default_style());
put_char(&mut g3, 1, 0, rt::text::Char(b'b' as u32), default_style());
let slot = link_slot(&mut g3, "https://example.com/id");
g3.next_a[0] = g3.next_a[0] | (slot << FLAGS_SHIFT);
let mut out3 = Bytes::with_capacity(256);
let _ = diff(&mut g3, &mut e3, &mut out3);
let s3 = ep_text(&out3);
assert!(ep_has(&s3, "\u{1b}]8;id=1;https://example.com/id\u{1b}\\"));
assert!(ep_has(&s3, "\u{1b}]8;;\u{1b}\\"));
assert_eq!(stats_accounted(e3.stats), e3.stats.bytes);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
let mut g4 = new_grid(2, 1);
let mut e4 = new_encoder(false);
e4.osc8 = true;
put_char(&mut g4, 0, 0, rt::text::Char(b'a' as u32), default_style());
let slot4 = link_slot(&mut g4, "https://example.com/plain");
g4.next_a[0] = g4.next_a[0] | (slot4 << FLAGS_SHIFT);
let mut out4 = Bytes::with_capacity(128);
let _ = diff(&mut g4, &mut e4, &mut out4);
let s4 = ep_text(&out4);
assert!(ep_has(&s4, "\u{1b}]8;;https://example.com/plain\u{1b}\\") && !ep_has(&s4, "id="));
Ok(())
});
}

#[test]
fn tsan_push_sanitized_bounded_rejects_invalid_utf_8_inside_stripped_control_strings_under_abort() {
rt::testing::check(|| {
let mut out = Bytes::new();
rt::push_bytes(&mut out, "keep:".as_bytes());
assert!(tsan_push_sanitized_bounded(&mut out, b"a\x1b]0;\xff\x07b", false, 64, TsanInvalid::Abort) == TsanResult::InvalidUtf8);
assert_eq!(&*ep_text(&out), "keep:");
assert!(tsan_push_sanitized_bounded(&mut out, b"a\x1bP\xc3\x1b\\b", false, 64, TsanInvalid::Abort) == TsanResult::InvalidUtf8);
assert_eq!(&*ep_text(&out), "keep:");
assert!(tsan_push_sanitized_bounded(&mut out, b"a\x1b]0;\xc3\xa9\x07b", false, 64, TsanInvalid::Abort) == TsanResult::Clean);
assert_eq!(&*ep_text(&out), "keep:ab");
let mut rep = Bytes::new();
assert!(tsan_push_sanitized_bounded(&mut rep, b"a\x1b]0;\xff\x07b", false, 64, TsanInvalid::ReplaceChar) == TsanResult::Clean);
assert_eq!(&*ep_text(&rep), "ab");
Ok(())
});
}

pub(crate) fn write_explicit_width_no_alloc(out: &mut Bytes, width: u32, text: &str) {
let _budget = AllocBudget::new(0);
write_explicit_width(out, width, text);
}

#[test]
fn write_explicit_width_skips_zero_width_and_paints_spaces_for_empty_sanitized_payloads() {
rt::testing::check(|| {
// LF maps to a single space in sanitize.blood, leaving a non-empty payload.
let cases: [(u32, Str, Str); 14] = [(0, Str::new(), Str::new()), (0, Str::lit("漢"), Str::new()), (0, Str::lit("\u{1b}[31m"), Str::new()), (1, Str::new(), Str::lit(" ")), (2, Str::new(), Str::lit("  ")), (7, Str::new(), Str::lit("       ")), (9, Str::new(), Str::lit("         ")), (2, Str::lit("\u{1b}"), Str::lit("  ")), (2, Str::lit("\u{1b}[31m\r\u{07}\u{7f}\u{9c}\u{202e}"), Str::lit("  ")), (3, Str::lit("\u{1b}]52;c;YQ==\u{07}"), Str::lit("   ")), (9, Str::lit("\u{1b}[31m\r"), Str::lit("         ")), (2, Str::lit("\u{1b}[31m\n"), Str::lit("\u{1b}]66;w=2; \u{1b}\\")), (2, Str::lit("漢"), Str::lit("\u{1b}]66;w=2;漢\u{1b}\\")), (9, Str::lit("漢"), Str::lit("\u{1b}]66;w=7;漢\u{1b}\\  "))];
let mut out = Bytes::with_capacity(64);
for (width, text, want) in cases.iter() {
out.clear();
rt::push_bytes(&mut out, "p:".as_bytes());
write_explicit_width_no_alloc(&mut out, *width, text);
assert_eq!(&*ep_text(&out), &*rt::text(&[&"p:", &want]));
}
// Zero width returns before touching out, even with zero capacity and oversized text.
let mut over = Bytes::with_capacity(4097);
over.resize(4097, b'a');
let over_text = ep_text(&over);
let mut empty_buf = Bytes::new();
write_explicit_width_no_alloc(&mut empty_buf, 0, &over_text);
assert!(empty_buf.is_empty());
Ok(())
});
}
