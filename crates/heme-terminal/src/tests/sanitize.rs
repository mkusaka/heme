//! `pkg/terminal/sanitize_tests.blood`.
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

#[test]
fn is_term_hazard_covers_c0_del_c1_separators_and_bidi_controls() {
rt::testing::check(|| {
assert!(is_term_hazard(0x00) && is_term_hazard(0x1B) && is_term_hazard(0x1F));
assert!(!is_term_hazard(0x20) && !is_term_hazard(0x7E));
assert!(is_term_hazard(0x7F));
assert!(is_term_hazard(0x80) && is_term_hazard(0x9B) && is_term_hazard(0x9F));
assert!(!is_term_hazard(0xA0));
assert!(is_term_hazard(0x061C) && is_term_hazard(0x200E) && is_term_hazard(0x200F));
assert!(is_term_hazard(0x2028) && is_term_hazard(0x2029));
assert!(is_term_hazard(0x202A) && is_term_hazard(0x202E) && !is_term_hazard(0x202F));
assert!(is_term_hazard(0x2066) && is_term_hazard(0x2069) && !is_term_hazard(0x2065));
assert!(!is_term_hazard(0x41) && !is_term_hazard(0x1F600));
Ok(())
});
}

#[test]
fn clean_ascii_and_utf_8_take_the_fast_path() {
rt::testing::check(|| {
let clean: Str = Str::lit("plain ASCII and caf\u{e9} \u{2500} \u{1f600}");
assert!(!has_term_hazard(&clean));
assert!(!has_term_hazard(""));
assert_eq!(&*sanitize(&clean), &*clean);
assert_eq!(&*sanitize_visible(&clean), &*clean);
assert!(has_term_hazard("\u{1b}[0m"));
assert!(has_term_hazard("\u{009b}2J"));
assert!(has_term_hazard("\u{202e}"));
assert!(has_term_hazard("\u{0007}"));
assert!(has_term_hazard("\u{007f}"));
assert!(has_term_hazard("\u{2028}"));
Ok(())
});
}

#[test]
fn osc_52_clipboard_payload_is_stripped_for_bel_st_and_c1_introducers() {
rt::testing::check(|| {
let bel: Str = Str::lit("a\u{1b}]52;c;cHduZWQ=\u{07}b");
assert!(has_term_hazard(&bel));
assert_eq!(&*sanitize(&bel), "ab");
let st: Str = Str::lit("a\u{1b}]52;c;cHduZWQ=\u{1b}\\b");
assert_eq!(&*sanitize(&st), "ab");
let c1: Str = Str::lit("a\u{009d}52;c;cHduZWQ=\u{009c}b");
assert_eq!(&*sanitize(&c1), "ab");
Ok(())
});
}

#[test]
fn osc_8_spoofed_hyperlink_text_does_not_leak() {
rt::testing::check(|| {
let s: Str = Str::lit("click \u{1b}]8;;https://evil.example\u{07}here\u{1b}]8;;\u{07} now");
assert_eq!(&*sanitize(&s), "click here now");
Ok(())
});
}

#[test]
fn csi_sgr_and_clear_screen_are_stripped() {
rt::testing::check(|| {
assert_eq!(&*sanitize("\u{1b}[31mhi\u{1b}[0m"), "hi");
assert_eq!(&*sanitize("a\u{1b}[2Jb"), "ab");
assert_eq!(&*sanitize("x\u{1b}[1;2H\u{1b}[?25ly"), "xy");
assert_eq!(&*sanitize("\u{009b}2Jgone"), "gone");
Ok(())
});
}

#[test]
fn dcs_sos_pm_and_apc_strings_are_stripped() {
rt::testing::check(|| {
assert_eq!(&*sanitize("x\u{1b}P1;2qpayload\u{1b}\\y"), "xy");
assert_eq!(&*sanitize("x\u{1b}Xsos\u{1b}\\y"), "xy");
assert_eq!(&*sanitize("x\u{1b}^pm\u{1b}\\y"), "xy");
assert_eq!(&*sanitize("x\u{1b}_apc\u{1b}\\y"), "xy");
assert_eq!(&*sanitize("x\u{0090}dcs\u{009c}y"), "xy");
assert_eq!(&*sanitize("x\u{0098}sos\u{009c}y"), "xy");
assert_eq!(&*sanitize("x\u{009e}pm\u{009c}y"), "xy");
assert_eq!(&*sanitize("x\u{009f}apc\u{009c}y"), "xy");
Ok(())
});
}

#[test]
fn bidi_overrides_isolates_and_line_separators_are_dropped() {
rt::testing::check(|| {
assert_eq!(&*sanitize("abc\u{202e}def"), "abcdef");
assert_eq!(&*sanitize("\u{2066}a\u{2069}"), "a");
assert_eq!(&*sanitize("a\u{200f}b\u{200e}c\u{061c}d"), "abcd");
assert_eq!(&*sanitize("a\u{2028}b\u{2029}c"), "abc");
assert_eq!(&*sanitize("a\u{0}b\u{01}c\u{7f}d"), "abcd");
Ok(())
});
}

#[test]
fn allow_newlines_true_vs_false_handles_cr_lf_and_tab() {
rt::testing::check(|| {
let s: Str = Str::lit("one\r\ntwo\tthree\n");
let mut out: Bytes = Bytes::with_capacity(32);
push_sanitized(&mut out, &s, false);
let flat: Str = rt::text::from_utf8_lossy(&out);
assert_eq!(&*flat, "one two three ");
assert_eq!(&*sanitize(&s), "one\ntwo three\n");
assert_eq!(&*sanitize("a\rb"), "ab");
assert_eq!(&*sanitize("a\tb"), "a b");
assert_eq!(&*sanitize("a\nb"), "a\nb");
let mut kept: Bytes = Bytes::with_capacity(32);
push_sanitized(&mut kept, &s, true);
assert_eq!(&*rt::text::from_utf8_lossy(&kept), "one\ntwo three\n");
Ok(())
});
}

#[test]
fn push_visible_escapes_controls_backslash_and_hazards() {
rt::testing::check(|| {
let input: Str = Str::lit("a\\b\n\t\r\u{1b}\u{01}\u{7f}\u{009b}\u{202e}");
let mut out: Bytes = Bytes::with_capacity(64);
push_visible(&mut out, &input);
let got: Str = rt::text::from_utf8_lossy(&out);
assert_eq!(&*got, "a\\\\b\\n\\t\\r\\e\\x01\\x7f\\u{009b}\\u{202e}");
assert_eq!(&*sanitize_visible(&input), &*got);
assert_eq!(&*sanitize_visible("plain"), "plain");
assert_eq!(&*sanitize_visible("\u{202e}"), "\\u{202e}");
Ok(())
});
}

#[test]
fn two_byte_esc_sequences_are_stripped() {
rt::testing::check(|| {
assert_eq!(&*sanitize("a\u{1b}7b"), "ab");
assert_eq!(&*sanitize("a\u{1b}(Bb"), "ab");
assert_eq!(&*sanitize("a\u{1b} =b"), "ab");
Ok(())
});
}

#[test]
fn unterminated_esc_csi_osc_and_strings_end_cleanly() {
rt::testing::check(|| {
assert_eq!(&*sanitize("abc\u{1b}"), "abc");
assert_eq!(&*sanitize("abc\u{1b}[31"), "abc");
assert_eq!(&*sanitize("abc\u{1b}]52;c;abc"), "abc");
assert_eq!(&*sanitize("abc\u{1b}Ppayload"), "abc");
assert_eq!(&*sanitize("abc\u{009b}31"), "abc");
assert_eq!(&*sanitize("\u{1b}"), "");
assert_eq!(&*sanitize("\u{1b}["), "");
assert_eq!(&*sanitize("\u{1b}]"), "");
Ok(())
});
}
