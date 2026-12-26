//! URL policy and the percent-encoding used by the CommonMark and GFM serializers.
use crate::bytes::not_ascii;
use crate::simd::{ByteSet, find_first};
use heme_simd::{M8x32, U8x32};

/// Whether `u` is relative, a fragment, or an `http`, `https` or `mailto` URL. Leading
/// whitespace and embedded control bytes are skipped, so `java\0script:` is refused too.
pub fn is_safe(u: &[u8]) -> bool {
    match u {
        [] | [b'/' | b'#' | b'?', ..] => return true,
        _ if u.starts_with(b"https://")
            || u.starts_with(b"http://")
            || u.starts_with(b"mailto:") =>
        {
            return true;
        }
        _ => {}
    }
    let lead = u.iter().take_while(|b| **b <= 32 || **b == 127).count();
    let mut scheme = [0u8; 6];
    let mut n = 0;
    for b in &u[lead..] {
        match *b {
            b':' => {
                return n <= 6 && matches!(&scheme[..n], b"http" | b"https" | b"mailto");
            }
            b'/' | b'?' | b'#' => return true,
            0..=31 | 127 => continue,
            b if b.is_ascii_alphabetic()
                || (n > 0 && (b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.'))) =>
            {
                if let Some(slot) = scheme.get_mut(n) {
                    *slot = b.to_ascii_lowercase();
                }
                n += 1;
            }
            _ => return true,
        }
    }
    true
}

/// Printable ASCII that a URL attribute cannot hold as it is.
struct Unsafe;
impl ByteSet for Unsafe {
    const SET: &'static [u8] = b"\"&'<>[\\]^`{|}";
}

#[inline(always)]
pub fn is_verbatim(b: u8) -> bool {
    (33..127).contains(&b) && !Unsafe::LUT[usize::from(b)]
}

/// Lanes holding printable ASCII that needs encoding. Other bytes are not flagged.
#[inline(always)]
pub fn unsafe_lanes(v: U8x32) -> M8x32 {
    Unsafe::test(v)
}

/// First byte of `s[from..]` that `encode_into` replaces, or `s.len()`.
#[inline]
pub fn find_unsafe(s: &[u8], from: usize) -> usize {
    let lanes = |v| not_ascii(v, 33) | Unsafe::test(v);
    find_first(s, from, lanes, |b| !is_verbatim(b))
}

/// Appends an attribute-safe URL. Existing percent escapes are kept.
pub fn encode_into(out: &mut Vec<u8>, s: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut st = 0;
    loop {
        let i = find_unsafe(s, st);
        out.extend_from_slice(&s[st..i]);
        let Some(b) = s.get(i) else { return };
        match b {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'\'' => out.extend_from_slice(b"&#x27;"),
            0 => out.extend_from_slice(b"%EF%BF%BD"),
            _ => out.extend_from_slice(&[b'%', HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]),
        }
        st = i + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_scripting_schemes_in_any_disguise() {
        for u in [
            "javascript:alert(1)",
            "JaVaScRiPt:x",
            " \tjavascript:x",
            "java\nscript:x",
            "java\0script:x",
            "java\x7fscript:x",
            "data:text/html,x",
            "vbscript:x",
            "file:///etc/passwd",
            "ftp://x",
            "https2:x",
            "mailtox:y",
            ":x",
        ] {
            assert!(!is_safe(u.as_bytes()), "{u:?}");
        }
    }

    #[test]
    fn accepts_relative_and_web_urls() {
        for u in [
            "",
            "/a",
            "#a",
            "?a",
            "a/b:c",
            "a b:c",
            "1:2",
            "é:x",
            "HTTPS://x",
            "mailto:a@b",
            "x",
        ] {
            assert!(is_safe(u.as_bytes()), "{u:?}");
        }
    }

    #[test]
    fn verbatim_bytes() {
        for b in 0..=255u8 {
            let want = b.is_ascii_alphanumeric() || b"!#$%()*+,-./:;=?@_~".contains(&b);
            assert_eq!(is_verbatim(b), want, "{b}");
        }
    }

    #[test]
    fn encodes_urls() {
        let mut out = vec![];
        encode_into(&mut out, "a b%20&'\"é\0[".as_bytes());
        assert_eq!(out, b"a%20b%20&amp;&#x27;%22%C3%A9%EF%BF%BD%5B");
    }
}
