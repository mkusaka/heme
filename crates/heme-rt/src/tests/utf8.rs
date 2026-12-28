//! Text that is made without a second check (`raw_str_view_unchecked`, `text_into_str_unchecked`) is UTF-8.
use crate::{
    Str, U8x16, U8x32, ascii_case_str, bytes_into_str, bytes_to_str, fold_case16, fold_case32, text,
};

// `validate_utf8` alone decides what becomes a `&str` (`raw_str_view`, `bytes_to_str`, `bytes_into_str`), and `json_is_valid_utf8` what
// `text_after_ascii` takes. Both have to accept what `std` accepts and nothing else.

#[track_caller]
fn same_as_std(text: &[u8]) {
    let want = std::str::from_utf8(text).is_ok();
    let got = (
        crate::bytes::validate_utf8(text).is_ok(),
        crate::json_is_valid_utf8(text),
    );
    assert!(
        got == (want, want),
        "std: {want}, validate_utf8 and json_is_valid_utf8: {got:?}, {text:x?}"
    );
}

/// The bytes at which a rule of UTF-8 begins or ends.
const EDGES: [u8; 9] = [0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];

/// Where a sequence of up to four bytes crosses the end of a block of 16, 32, or 64 bytes, or touches it.
fn at_ends_of_blocks() -> impl Iterator<Item = usize> {
    [16, 32, 48, 64, 96, 128]
        .into_iter()
        .flat_map(|end| end - 4..=end)
}

/// `len` bytes of valid text: ASCII, or characters of two, three, and four bytes with `.` where none fits.
fn ground(wide: bool, len: usize) -> Vec<u8> {
    fill(if wide { "é日😀" } else { "a" }, len).into_bytes()
}

#[test]
fn validate_utf8_is_std_on_every_sequence_of_up_to_three_bytes() {
    same_as_std(&[]);
    for a in 0..=255 {
        same_as_std(&[a]);
        for b in 0..=255 {
            same_as_std(&[a, b]);
            for c in 0..=255 {
                same_as_std(&[a, b, c]);
            }
        }
    }
}

#[test]
fn validate_utf8_is_std_on_four_bytes_alone_and_across_the_ends_of_blocks() {
    let sequences = || {
        let rest = || {
            EDGES
                .into_iter()
                .flat_map(|b| EDGES.map(|c| (b, c)))
                .flat_map(|(b, c)| EDGES.map(|d| [b, c, d]))
        };
        (0..=255u8).flat_map(move |a| rest().map(move |[b, c, d]| [a, b, c, d]))
    };
    sequences().for_each(|s| same_as_std(&s));
    for wide in [false, true] {
        let clean = ground(wide, 140);
        for at in at_ends_of_blocks() {
            // What stands in front is whole, also where the ground is not ASCII.
            let mut text = ground(wide, at);
            text.extend_from_slice(&[0; 4]);
            text.extend_from_slice(
                &clean[..std::str::from_utf8(&clean)
                    .unwrap()
                    .floor_char_boundary(136 - at.min(100))],
            );
            for s in sequences() {
                text[at..at + 4].copy_from_slice(&s);
                same_as_std(&text);
                // The text ends behind the sequence or within it.
                (1..=4).for_each(|n| same_as_std(&text[..at + n]));
            }
        }
    }
}

#[test]
fn validate_utf8_is_std_at_every_place_of_every_length() {
    let sequences: [&[u8]; 40] = [
        b"\x80",
        b"\xbf",
        b"\xc0\x80",
        b"\xc1\xbf",
        b"\xc2",
        b"\xc2\x80",
        b"\xc2\x7f",
        b"\xc2\xc0",
        b"\xdf\xbf",
        b"\xdf\xff",
        b"\xe0\x80\x80",
        b"\xe0\x9f\xbf",
        b"\xe0\xa0\x80",
        b"\xe0\xa0",
        b"\xe1\x80\x80",
        b"\xe1\x80\x7f",
        b"\xec\xbf\xbf",
        b"\xed\x80\x80",
        b"\xed\x9f\xbf",
        b"\xed\xa0\x80",
        b"\xed\xbf\xbf",
        b"\xee\x80\x80",
        b"\xef\xbf\xbf",
        b"\xef\xbf",
        b"\xf0\x80\x80\x80",
        b"\xf0\x8f\xbf\xbf",
        b"\xf0\x90\x80\x80",
        b"\xf0\x90\x80",
        b"\xf0\x9f\x98\x80\x80",
        b"\xf1\x80\x80\x80",
        b"\xf3\xbf\xbf\xbf",
        b"\xf3\xbf\xbf\x7f",
        b"\xf4\x80\x80\x80",
        b"\xf4\x8f\xbf\xbf",
        b"\xf4\x90\x80\x80",
        b"\xf5\x80\x80\x80",
        b"\xf7\xbf\xbf\xbf",
        b"\xf8\x88\x80\x80\x80",
        b"\xfe",
        b"\xff",
    ];
    for wide in [false, true] {
        for len in 0..=130 {
            let clean = ground(wide, len);
            same_as_std(&clean);
            for at in 0..len {
                for s in sequences {
                    // A sequence that is too long for the end is cut off there. In the wide ground it may also cut a character.
                    let mut text = clean.clone();
                    let n = s.len().min(len - at);
                    text[at..at + n].copy_from_slice(&s[..n]);
                    same_as_std(&text);
                }
            }
        }
    }
}

/// 16 million sequences at 30 places: for a release build.
#[test]
#[ignore = "takes minutes in a debug build; CI runs it in release"]
fn validate_utf8_is_std_on_every_sequence_of_three_bytes_across_the_ends_of_blocks() {
    for at in at_ends_of_blocks() {
        let mut text = ground(false, 140);
        for n in 0..1u32 << 24 {
            text[at..at + 3].copy_from_slice(&n.to_be_bytes()[1..]);
            same_as_std(&text);
        }
    }
}

#[test]
fn a_text_that_is_cut_anywhere_is_accepted_only_between_characters() {
    let text = "aé日😀 plain text that is longer than one block of the check 日本語 é😀".repeat(4);
    for end in 0..=text.len() {
        let bytes = &text.as_bytes()[..end];
        assert_eq!(
            bytes_to_str(bytes).is_ok(),
            text.is_char_boundary(end),
            "{end}"
        );
        assert_eq!(
            bytes_into_str(bytes.to_vec()).is_ok(),
            text.is_char_boundary(end),
            "{end}"
        );
    }
}

/// The `unsafe` in `ascii_case_str` needs this: every value of a byte in every lane.
#[test]
fn fold_case_changes_the_letters_of_ascii_and_no_other_byte() {
    for first in 0..=255u8 {
        let bytes: [u8; 32] = std::array::from_fn(|i| first.wrapping_add(i as u8));
        for upper in [true, false] {
            let want = bytes.map(|b| {
                if upper {
                    b.to_ascii_uppercase()
                } else {
                    b.to_ascii_lowercase()
                }
            });
            let mut got = [0; 32];
            fold_case32(U8x32::load(&bytes, 0), upper).store(&mut got, 0);
            assert_eq!(got, want, "32 lanes from {first}, upper: {upper}");
            let mut got = [0; 16];
            fold_case16(U8x16::load(&bytes, 0), upper).store(&mut got, 0);
            assert_eq!(got, want[..16], "16 lanes from {first}, upper: {upper}");
        }
    }
}

/// `len` bytes of text: `pattern` again and again, and `.` where the next character is too long.
fn fill(pattern: &str, len: usize) -> String {
    let mut text = String::new();
    for c in pattern.chars().cycle() {
        if text.len() == len {
            break;
        }
        text.push(if c.len_utf8() <= len - text.len() {
            c
        } else {
            '.'
        });
    }
    text
}

/// The `unsafe` in `ascii_case_str` needs this: every byte of the result is written, wherever the first letter is.
#[test]
fn ascii_case_str_writes_every_byte_at_every_length() {
    for len in 0..=130 {
        for first in 0..=len {
            for (letters, upper) in [("aé日zZ😀m[`{@", true), ("AÉ日Zz😀M[`{@", false)] {
                let text = fill("日1é[😀`", first) + &fill(letters, len - first);
                let want: Vec<u8> = text
                    .bytes()
                    .map(|b| match (upper, b) {
                        (true, b'a'..=b'z') => b - 32,
                        (false, b'A'..=b'Z') => b + 32,
                        _ => b,
                    })
                    .collect();
                let got = ascii_case_str(&text, upper);
                assert_eq!(
                    got.as_bytes(),
                    want,
                    "{len} bytes, letters from {first}, upper: {upper}"
                );
                assert!(std::str::from_utf8(got.as_bytes()).is_ok());
            }
        }
    }
}

#[test]
fn integers_are_written_as_by_std() {
    let mut n: i64 = 1;
    let mut all = vec![0, i64::MIN, i64::MAX];
    while let Some(next) = n.checked_mul(10) {
        all.extend([n - 1, n, n + 1, 1 - n, -n, -n - 1]);
        n = next;
    }
    for x in all {
        let mut out = Str::new();
        text::push_i64(&mut out, x);
        assert_eq!(&*out, x.to_string());
    }
}

/// JSON strings of up to four pieces in every order, with the text that each piece stands for.
#[test]
fn strings_with_escapes_have_the_text_that_was_written() {
    let long = "a text of more than 23 bytes ";
    let pieces: [(&[u8], &str); 14] = [
        (b"a", "a"),
        ("é".as_bytes(), "é"),
        ("日本語😀日本語😀".as_bytes(), "日本語😀日本語😀"),
        (long.as_bytes(), long),
        (br"\n", "\n"),
        (br#"\""#, "\""),
        (br"\u00e9", "é"),
        (br"\u0000", "\0"),
        (br"\ud83d\ude00", "😀"),
        (br"\ud83dx", "\u{fffd}x"),
        (br"\ude00.", "\u{fffd}."),
        (br"\uffff", "\u{ffff}"),
        (b"\xff", ""),
        (b"\xe6\x97", ""),
    ];
    let n = pieces.len();
    for code in 0..n * n * n * n {
        let picked =
            [code % n, code / n % n, code / n / n % n, code / n / n / n].map(|i| pieces[i]);
        let mut json = b"\"".to_vec();
        let mut want = String::new();
        for (raw, text) in picked {
            json.extend_from_slice(raw);
            want.push_str(text);
        }
        json.push(b'"');
        let bad = picked.iter().any(|(_, text)| text.is_empty());
        let (mut at, stop) = (0, crate::json::stop_at(&json, 1));
        let got = crate::get_str_from(&json, &mut at, 0, stop);
        match got {
            Ok(got) => {
                assert!(!bad, "{json:x?}");
                assert_eq!((&*got, at), (&*want, json.len() as u64));
            }
            Err(_) => assert!(bad, "{json:x?}"),
        }
    }
}

/// `ascii_text` looks at a short text with two loads that overlap: a byte that is not ASCII is seen in every place.
#[test]
fn a_byte_that_is_not_ascii_is_seen_at_every_place_of_a_short_text() {
    for len in 0..40 {
        let clean = vec![b'7'; len];
        assert_eq!(crate::ascii_text(&clean).len(), len);
        for at in 0..len {
            let mut text = clean.clone();
            text[at] = 0x80;
            assert!(
                std::panic::catch_unwind(|| crate::ascii_text(&text).len()).is_err(),
                "{at} of {len}"
            );
        }
    }
}

/// Where Blood's `std.bytes.to_str` and `std.bytes.validate_utf8` say that text goes wrong. The values are those of the pinned Blood.
/// `Utf8Error::valid_up_to` differs: it is the start of the broken sequence.
#[test]
fn broken_utf8_names_the_byte_that_does_not_fit() {
    for (text, at) in [
        (&b"\xff"[..], 0),
        (b"ab\xff", 2),
        (b"\xe3\x81", 2),
        (b"ab\xe3\x81", 4),
        (b"\xe3\x28\xa1", 1),
        (b"\xc0\x80", 0),
        (b"abc\xed\xa0\x80", 4),
        (b"\xf4\x90\x80\x80", 1),
        (b"\xf0\x9f\x98", 3),
        (b"0123456789012345678901234567890123456789\xf0\x9f\x98", 43),
    ] {
        let one = bytes_to_str(text).map(|_| ()).map_err(|e| e.at);
        let other = crate::bytes::validate_utf8(text).map_err(|e| e.at);
        assert_eq!((one, other), (Err(at), Err(at)), "{text:x?}");
    }
    assert_eq!(&*bytes_to_str("é日".as_bytes()).unwrap(), "é日");
    assert!(crate::bytes::validate_utf8(b"").is_ok());
}
