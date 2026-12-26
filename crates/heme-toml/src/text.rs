//! Positions, line endings and the byte scans every other module uses.
use std::borrow::Cow;

/// The version of the specification to follow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spec {
    V1_0,
    V1_1,
}

/// Where a document stopped being valid.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Error {
    /// From 1.
    pub line: usize,
    /// From 1, in Unicode scalar values.
    pub col: usize,
    /// From 0, in bytes.
    pub offset: usize,
    pub msg: &'static str,
}

/// An error before its line and column are known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fault {
    pub at: usize,
    pub msg: &'static str,
}

pub fn fault<T>(at: usize, msg: &'static str) -> Result<T, Fault> {
    Err(Fault { at, msg })
}

impl Fault {
    pub fn locate(self, s: &[u8]) -> Error {
        let at = self.at.min(s.len());
        let start = memchr::memrchr(b'\n', &s[..at]).map_or(0, |n| n + 1);
        let scalars = s[start..at].iter().filter(|b| **b & 0xc0 != 0x80);
        Error {
            line: 1 + memchr::memchr_iter(b'\n', &s[..at]).count(),
            col: 1 + scalars.count(),
            offset: at,
            msg: self.msg,
        }
    }
}

/// `s` with every CRLF turned into LF. A lone CR stays and is refused later.
pub fn normalize(s: &str) -> Cow<'_, str> {
    match memchr::memmem::find(s.as_bytes(), b"\r\n") {
        Some(_) => Cow::Owned(s.replace("\r\n", "\n")),
        None => Cow::Borrowed(s),
    }
}

/// Maps an offset in the normalized text back to `raw`.
pub fn raw_offset(raw: &[u8], normalized: usize) -> usize {
    let mut at = 0;
    for _ in 0..normalized {
        if at >= raw.len() {
            break;
        }
        at += if raw[at..].starts_with(b"\r\n") { 2 } else { 1 };
    }
    at
}

pub fn is_bare(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// The end of the bare key that starts at `at`.
pub fn bare_end(s: &[u8], mut at: usize) -> usize {
    while at < s.len() && is_bare(s[at]) {
        at += 1;
    }
    at
}

pub fn skip_ws(s: &[u8], mut at: usize) -> usize {
    while at < s.len() && matches!(s[at], b' ' | b'\t') {
        at += 1;
    }
    at
}

/// The first `a`, `b` or control character from `at`, or the length.
pub fn stop(s: &[u8], mut at: usize, a: u8, b: u8) -> usize {
    let hit = |c: u8| c < 0x20 || c == 0x7f || c == a || c == b;
    while let Some(block) = s.get(at..at + 16) {
        // No early exit, so that the block is compared with vector instructions.
        if block.iter().fold(false, |any, c| any | hit(*c)) {
            break;
        }
        at += 16;
    }
    while at < s.len() && !hit(s[at]) {
        at += 1;
    }
    at
}

/// The length of the line ending at `at`, or zero.
pub fn newline(s: &[u8], at: usize) -> usize {
    match s.get(at) {
        Some(b'\n') => 1,
        Some(b'\r') if s.get(at + 1) == Some(&b'\n') => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_scalars_and_map_back_to_crlf() {
        let raw = "é = 1\r\nあい?";
        let text = normalize(raw);
        let at = text.find('?').unwrap();
        let e = Fault { at, msg: "" }.locate(text.as_bytes());
        assert_eq!((e.line, e.col, e.offset), (2, 3, at));
        assert_eq!(raw_offset(raw.as_bytes(), at), at + 1);
        assert_eq!(raw_offset(b"a\r\n", 1), 1);
    }

    #[test]
    fn stop_finds_the_first_special_byte_at_every_distance() {
        for n in 0..70 {
            let mut s = vec![b'x'; n];
            assert_eq!(stop(&s, 0, b'"', b'\\'), n);
            for c in [b'"', b'\\', 0, 0x1f, 0x7f, b'\n'] {
                s.push(c);
                s.push(b'y');
                assert_eq!(stop(&s, 0, b'"', b'\\'), n);
                s.truncate(n);
            }
        }
    }
}
