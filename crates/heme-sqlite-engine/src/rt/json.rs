//! JSON strings (`std.json`).
pub use heme_rt::json::{bytes_encoded_len, push_str_bytes};

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule of RFC 8259 and Blood, byte by byte.
    fn slow(b: &[u8]) -> Vec<u8> {
        let mut out = vec![b'"'];
        for &c in b {
            match c {
                b'"' | b'\\' => out.extend([b'\\', c]),
                8 => out.extend(b"\\b"),
                9 => out.extend(b"\\t"),
                10 => out.extend(b"\\n"),
                12 => out.extend(b"\\f"),
                13 => out.extend(b"\\r"),
                0..32 => out.extend(format!("\\u{c:04x}").bytes()),
                _ => out.push(c),
            }
        }
        out.push(b'"');
        out
    }

    fn same(b: &[u8]) {
        let want = slow(b);
        for before in [&b""[..], b"x"] {
            let mut out = before.to_vec();
            push_str_bytes(&mut out, b);
            assert_eq!(&out[before.len()..], want, "{b:?}");
        }
        assert_eq!(bytes_encoded_len(b), want.len() as u64, "{b:?}");
    }

    #[test]
    fn every_byte_is_written_as_the_rule_says_at_every_place() {
        for c in 0..=255 {
            for n in [1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 65] {
                for at in 0..n {
                    let mut b = vec![b'a'; n];
                    b[at] = c;
                    same(&b);
                }
            }
        }
    }

    #[test]
    fn two_escapes_at_any_distance_are_both_found() {
        for n in (0..70).chain([127, 128, 129, 159, 160, 161, 255, 256, 257, 300]) {
            let plain: Vec<u8> = "\u{434}\u{7f}z\u{6771} ".bytes().cycle().take(n).collect();
            same(&plain);
            for i in 0..n {
                for j in [i, i + 1, i + 2, i + 7, i + 16, i + 31, i + 33, n - 1] {
                    let mut b = plain.clone();
                    b[i] = b'\n';
                    if j < n {
                        b[j] = 0x1f;
                    }
                    same(&b);
                }
            }
        }
    }
}
