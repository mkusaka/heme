//! Blood's tests of escaping and of number formats, one for one.
use super::*;

#[test]
fn visible_text_escapes_controls_escape_sequences_c1_and_bidi_overrides() {
    assert_eq!(visible("plain name"), "plain name");
    assert_eq!(visible("a\x1b]0;pwn\x07b"), "a\\e]0;pwn\\x07b");
    assert_eq!(visible("x\ny\tz\r"), "x\\ny\\tz\\r");
    assert_eq!(visible("back\\slash"), "back\\\\slash");
    assert_eq!(visible("c1:\u{9b}31m"), "c1:\\u{009b}31m");
    assert_eq!(visible("rtl\u{202e}gpj.exe"), "rtl\\u{202e}gpj.exe");
    assert_eq!(visible("del\u{7f}"), "del\\x7f");
    assert_eq!(visible("héllo ✓"), "héllo ✓");
}

#[test]
fn no_escaped_name_holds_a_byte_a_terminal_acts_on() {
    let v = visible("\x1b[2J\x1b]52;c;aGk=\x07\u{9b}6n\u{2028}\0");
    assert!(v.bytes().all(|b| b >= 0x20 && b != 0x7F));
    assert!(!v.contains('\u{9b}'));
}

#[test]
fn numbers_print_the_way_the_columns_expect() {
    assert_eq!(tenths(998), "99.8");
    assert_eq!(tenths(5), "0.5");
    assert_eq!(bytes(512), "512B");
    assert_eq!(bytes(6_815_744), "6.5M");
    assert_eq!(bytes(622_854_144), "594M");
    assert_eq!(bytes((2 << 30) + (210 << 20)), "2.2G");
    assert_eq!(elapsed(59), "00:59");
    assert_eq!(elapsed(3_723), "01:02:03");
    assert_eq!(elapsed(90_061), "1-01:01:01");
}

#[test]
fn user_names_and_ages_fit_their_columns() {
    assert_eq!(fit("systemd-resolve", 10), "systemd-r…");
    assert_eq!(fit("alice", 10), "alice");
    assert_eq!(age(45), "45s");
    assert_eq!(age(635), "10m35s");
    assert_eq!(age(41_940), "11h39m");
    assert_eq!(age(1_645_200), "19d01h");
    assert_eq!(age(200 * 86400), "200d");
}

#[test]
fn json_strings_decode_valid_utf8_and_fail_closed_on_invalid_byte_sequences() {
    let mut s = String::new();
    json_string(&mut s, "a\"b\\c\n\t\r\0\x1b\u{7f}\u{9b}\u{202e}é✓🚀");
    let want = "\"a\\\"b\\\\c\\n\\t\\r\\u0000\\u001b\\u007f\\u009b\\u202eé✓🚀\"";
    assert_eq!(s, want);

    let json = |b: &[u8]| {
        let mut s = String::new();
        json_bytes(&mut s, b);
        s
    };
    // A lone continuation, cut sequences, overlong ones, a surrogate, one out of range, 0xFF.
    assert_eq!(json(&[0x80]), r#""\ufffd""#);
    assert_eq!(json(&[0xC3]), r#""\ufffd""#);
    assert_eq!(json(&[0xE2, 0x82]), r#""\ufffd\ufffd""#);
    assert_eq!(json(&[0xC0, 0xAF]), r#""\ufffd\ufffd""#);
    assert_eq!(json(&[0xE0, 0x80, 0xAF]), r#""\ufffd\ufffd\ufffd""#);
    assert_eq!(json(&[0xED, 0xA0, 0x80]), r#""\ufffd\ufffd\ufffd""#);
    assert_eq!(
        json(&[0xF4, 0x90, 0x80, 0x80]),
        r#""\ufffd\ufffd\ufffd\ufffd""#
    );
    assert_eq!(json(&[0xFF]), r#""\ufffd""#);
    // A cut sequence must not swallow the quote after it.
    let trailing = json(&[0xC3, 0x22]);
    assert_eq!(trailing, r#""\ufffd\"""#);
    let parsed: String = serde_json::from_str(&trailing).unwrap();
    assert_eq!(parsed, "\u{fffd}\"");
}
