//! Checks of UTF-8 (`std.bytes`).
use super::Malformed;
pub use heme_rt::bytes::is_valid_utf8;

#[inline(always)]
pub fn validate_utf8(bytes: &[u8]) -> Result<(), Malformed> {
    heme_rt::bytes::validate_utf8(bytes).map_err(|_| Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(b: &[u8]) {
        assert_eq!(is_valid_utf8(b), std::str::from_utf8(b).is_ok(), "{b:x?}");
    }

    #[test]
    fn every_two_bytes_and_the_edges_of_longer_forms_agree_with_rust() {
        for a in 0..=255 {
            for b in 0..=255 {
                same(&[a, b]);
                let mut long = vec![b'x'; 100];
                for at in [0, 15, 31, 62, 63, 64, 95, 98] {
                    long[at] = a;
                    long[at + 1] = b;
                    same(&long);
                    long[at] = b'x';
                    long[at + 1] = b'x';
                }
            }
        }
        let edges = [0, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];
        for a in 0xe0..=0xff {
            for b in edges {
                for c in edges {
                    for d in edges {
                        same(&[a, b, c]);
                        same(&[a, b, c, d]);
                        for at in [0, 29, 30, 31, 61, 70] {
                            let mut long = vec![b'x'; 75];
                            long[at..at + 4].copy_from_slice(&[a, b, c, d]);
                            same(&long);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn text_cut_or_damaged_at_any_place_agrees_with_rust() {
        let text = "\u{434}\u{6771}a\u{1f600}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff} ".repeat(8);
        for from in 0..30 {
            for to in from..text.len() {
                same(&text.as_bytes()[from..to]);
            }
        }
        for at in 0..text.len() {
            for c in [0, 0x80, 0xbf, 0xc3, 0xe0, 0xed, 0xf4, 0xff] {
                let mut b = text.clone().into_bytes();
                b[at] = c;
                same(&b);
            }
        }
    }
}
