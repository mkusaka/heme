//! Exercise the public bodyless callbacks and strict decoders independently of
//! the generated modules. These functions are also used as first-class values.
use heme_rt::Str;
use heme_rt::enc::{Malformed, push_percent_decode, push_percent_decode_form};
use heme_rt::text::{ascii_lower, ascii_upper, is_ascii_alpha, is_ascii_digit};

#[test]
fn ascii_callbacks_match_blood_case_for_every_byte() {
    let digit: fn(u8) -> bool = is_ascii_digit;
    let alpha: fn(u8) -> bool = is_ascii_alpha;
    let lower: fn(u8) -> u8 = ascii_lower;
    let upper: fn(u8) -> u8 = ascii_upper;
    for b in u8::MIN..=u8::MAX {
        let is_digit = (48..=57).contains(&b);
        let is_upper = (65..=90).contains(&b);
        let is_lower = (97..=122).contains(&b);
        assert_eq!(digit(b), is_digit);
        assert_eq!(alpha(b), is_lower || is_upper);
        assert_eq!(lower(b), if is_upper { b + 32 } else { b });
        assert_eq!(upper(b), if is_lower { b - 32 } else { b });
    }
}

#[test]
fn decode_at_short_and_spare_capacity_boundaries() {
    for n in [0, 1, 60, 61, 62, 63, 64, 65, 257] {
        let start = "x".repeat(n);
        let mut out = Str::from("prefix:");
        push_percent_decode(&mut out, &format!("{start}%2B")).unwrap();
        assert_eq!(&*out, format!("prefix:{start}+"));
        push_percent_decode_form(&mut out, "a+b%20%c3%A9%F0%9F%98%80%2B").unwrap();
        assert_eq!(&*out, format!("prefix:{start}+a b é😀+"));
    }
}

#[test]
fn error_offsets_are_input_bytes_and_writes_are_transactional() {
    for (suffix, offset) in [
        ("%", 0),
        ("a%2", 1),
        ("%2g", 0),
        ("%G0", 0),
        ("%80", 0),
        ("%C0%AF", 0),
        ("%C1%BF", 0),
        ("%E0%80%AF", 3),
        ("%ED%A0%80", 3),
        ("%F0%80%80%AF", 3),
        ("%F4%90%80%80", 3),
        ("%E2%82", 0),
        ("%E2%82%X", 6),
        ("%F4%80%80x", 9),
        ("東京%20ok%G0", 11),
    ] {
        for prefix in ["", "ok+%2B", &"x".repeat(100)] {
            let mut out = Str::from("keep:");
            let result = push_percent_decode_form(&mut out, &format!("{prefix}{suffix}"));
            assert_eq!(
                result,
                Err(Malformed {
                    at: (prefix.len() + offset) as u64
                }),
                "{suffix}"
            );
            assert_eq!(&*out, "keep:");
        }
    }
}

#[test]
fn incomplete_escape_at_destination_boundary_remains_transactional() {
    for total in [63usize, 64, 65, 66, 100] {
        for tail in ["%F0", "%F0%9F", "%F0%9F%98", "%E2", "%E2%82", "%C3"] {
            let prefix = "x".repeat(total - tail.len());
            let input = format!("{prefix}{tail}");
            let expected = Err(Malformed {
                at: prefix.len() as u64,
            });
            let mut plain = Str::from("keep:");
            assert_eq!(push_percent_decode(&mut plain, &input), expected);
            assert_eq!(&*plain, "keep:");
            let mut form = Str::from("keep:");
            assert_eq!(push_percent_decode_form(&mut form, &input), expected);
            assert_eq!(&*form, "keep:");
        }
    }
}

// Values and byte offsets from Blood's std/enc_tests.blood, including the
// distinction between literal + and an escaped %2B in form-encoded data.
#[test]
fn percent_decoders_match_upstream_text_cases() {
    let mut a = Str::from("");
    push_percent_decode(&mut a, "").unwrap();
    assert_eq!(&*a, "");
    push_percent_decode(&mut a, "a+b%20%c3%A9%F0%9F%98%80").unwrap();
    assert_eq!(&*a, "a+b é😀");
    let mut f = Str::from("k=");
    push_percent_decode_form(&mut f, "hello+world%2b1").unwrap();
    assert_eq!(&*f, "k=hello world+1");
    let bad = [
        "%",
        "a%2",
        "%2g",
        "%G0",
        "%80",
        "%C0%AF",
        "%C1%BF",
        "%E0%80%AF",
        "%ED%A0%80",
        "%F0%80%80%AF",
        "%F4%90%80%80",
        "%E2%82",
    ];
    for (input, at) in bad.into_iter().zip([0, 1, 0, 0, 0, 0, 0, 3, 3, 3, 3, 0]) {
        let mut keep = Str::from("safe:");
        assert_eq!(
            push_percent_decode(&mut keep, input),
            Err(Malformed { at }),
            "{input}"
        );
        assert_eq!(&*keep, "safe:");
    }
}

#[test]
fn downstream_hex_encodes_every_byte_and_both_cases() {
    use heme_rt::enc::{Case, hex_str, hex_str_in};
    let lower: fn(&[u8]) -> Str = hex_str;
    let bytes: Vec<_> = (u8::MIN..=u8::MAX).cycle().take(1024).collect();
    for len in [0, 1, 2, 10, 11, 12, 13, 31, 32, 33, 255, 256, 1024] {
        let input = &bytes[..len];
        let mut expected = String::with_capacity(2 * len);
        for &b in input {
            for nibble in [b >> 4, b & 15] {
                expected.push(b"0123456789abcdef"[nibble as usize] as char);
            }
        }
        assert_eq!(&*lower(input), expected);
        assert_eq!(&*hex_str_in(input, Case::Lower), expected);
        assert_eq!(
            &*hex_str_in(input, Case::Upper),
            expected.to_ascii_uppercase()
        );
    }
}
