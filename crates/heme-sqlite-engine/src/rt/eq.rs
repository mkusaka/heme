//! Equality of bytes and text (`std.bytes`, `std.text`).
pub use heme_rt::bytes::{eq as bytes_eq, eq_ignore_ascii_case as bytes_eq_ci};

#[inline]
pub fn bytes_start_with(d: &[u8], prefix: &[u8]) -> bool {
    d.get(..prefix.len()).is_some_and(|d| bytes_eq(d, prefix))
}

#[inline]
pub fn text_eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_other_byte_at_any_place_of_any_length_is_noticed() {
        for n in (0..140).chain([255, 256, 257, 300]) {
            let a: Vec<u8> = (0..n).map(|i| b"aZ@[`{m\x00"[i % 8]).collect();
            assert!(bytes_eq(&a, &a.clone()) && bytes_start_with(&a, &a));
            assert!(!bytes_start_with(&a, &[&a[..], b"x"].concat()));
            for at in 0..n {
                for flip in [1, 0x20, 0x80] {
                    let mut b = a.clone();
                    b[at] ^= flip;
                    assert!(!bytes_eq(&a, &b), "{n} {at} {flip}");
                    let (Ok(s), Ok(t)) = (std::str::from_utf8(&a), std::str::from_utf8(&b)) else {
                        continue;
                    };
                    let want = s.eq_ignore_ascii_case(t);
                    assert_eq!(text_eq_ci(s, t), want, "{n} {at} {flip}");
                    let long = [b"..", &a[..], b"."].concat();
                    assert_eq!(
                        bytes_eq_ci(&long, 2, 2 + n as u64, t),
                        want,
                        "{n} {at} {flip}"
                    );
                }
            }
        }
    }

    #[test]
    fn case_is_ignored_for_ascii_letters_only() {
        for n in [1, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 64, 65] {
            for x in 0..128 {
                for y in 0..128 {
                    let (s, t) = (
                        char::from(x).to_string().repeat(n),
                        char::from(y).to_string().repeat(n),
                    );
                    let want = x.eq_ignore_ascii_case(&y);
                    assert_eq!(text_eq_ci(&s, &t), want, "{n} {x} {y}");
                    assert_eq!(
                        bytes_eq_ci(s.as_bytes(), 0, n as u64, &t),
                        want,
                        "{n} {x} {y}"
                    );
                }
            }
        }
    }
}
