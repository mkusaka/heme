use super::*;
use crate::*;

#[test]
fn exact_regex_literals_preserve_scalar_boundaries_and_byte_widths() {
    let mut bytes: Vec<u8> = Vec::new();
    let mut mask: usize = 0;
    let scalars: [usize; 9] = [
        0x7F, 0x80, 0x7FF, 0x800, 0xD7FF, 0xE000, 0xFFFF, 0x10000, 0x10FFFF,
    ];
    for c in &scalars {
        let fs = fixed_scalar(&pat_one(*c));
        let before = bytes.len();
        literal_push(&mut bytes, &mut mask, fs);
        assert_eq!(bytes.len(), before + fs.width);
    }
    assert_eq!(mask, 0);
    assert!(bytes == b"\x7f\xc2\x80\xdf\xbf\xe0\xa0\x80\xed\x9f\xbf\xee\x80\x80\xef\xbf\xbf\xf0\x90\x80\x80\xf4\x8f\xbf\xbf");
}

#[test]
fn surrogates_and_virtual_or_oversized_code_points_never_supply_regex_literal_bytes() {
    let mut bytes: Vec<u8> = vec![65];
    let invalid: [usize; 5] = [0xD800, 0xDFFF, 0x110000, 0xFFFF_FFFF, 0x1_0000_0041];
    for c in &invalid {
        assert_eq!(fixed_scalar(&pat_one(*c)).width, 0);
        literal_push_scalar(*c, &mut bytes);
        assert!(bytes == b"A");
    }
}
