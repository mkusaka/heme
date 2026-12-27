//! `sanitize_tests.blood`.
use crate::sanitize::{is_hazard, visible};

#[test]
fn is_term_hazard_covers_c0_del_c1_separators_and_bidi_controls() {
    let is = |c: u32| is_hazard(char::from_u32(c).unwrap());
    for c in [0, 0x1B, 0x1F, 0x7F, 0x80, 0x9B, 0x9F, 0x61C, 0x200E, 0x200F] {
        assert!(is(c), "{c:x}");
    }
    for c in [0x2028, 0x2029, 0x202A, 0x202E, 0x2066, 0x2069] {
        assert!(is(c), "{c:x}");
    }
    for c in [0x20, 0x7E, 0xA0, 0x202F, 0x2065, 0x41, 0x1F600] {
        assert!(!is(c), "{c:x}");
    }
}

#[test]
fn clean_ascii_and_utf8_take_the_fast_path() {
    let clean = "plain ASCII and caf\u{e9} \u{2500} \u{1f600}";
    assert!(!clean.contains(is_hazard));
    assert_eq!(visible(clean), clean);
    for s in [
        "\x1b[0m", "\u{9b}2J", "\u{202e}", "\x07", "\x7f", "\u{2028}",
    ] {
        assert!(s.contains(is_hazard));
    }
}

#[test]
fn push_visible_escapes_controls_backslash_and_hazards() {
    let input = "a\\b\n\t\r\x1b\x01\x7f\u{9b}\u{202e}";
    let want = "a\\\\b\\n\\t\\r\\e\\x01\\x7f\\u{009b}\\u{202e}";
    assert_eq!(visible(input), want);
    assert_eq!(visible("plain"), "plain");
    assert_eq!(visible("\u{202e}"), "\\u{202e}");
}
