//! Where Blood's `std.bytes.to_str` and `std.bytes.validate_utf8` say that text goes wrong. The values were
//! taken from the pinned toolchain. `Utf8Error::valid_up_to` differs: it is the start of the broken sequence.
use heme_regex::{Malformed, to_str, validate_utf8};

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
        assert_eq!(to_str(text), Err(Malformed { at }), "{text:x?}");
        assert_eq!(validate_utf8(text), Err(Malformed { at }), "{text:x?}");
    }
    assert_eq!(to_str("é日".as_bytes()), Ok("é日".to_string()));
    assert_eq!(validate_utf8(b""), Ok(()));
}
