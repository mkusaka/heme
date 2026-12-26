//! CommonMark character references: exact `;`-terminated WHATWG names and numeric references.
use crate::tables::ENTITIES;

const MAX_NAME: usize = 31;

pub enum Decoded {
    Named(&'static str),
    Scalar(char),
}

impl Decoded {
    pub fn push_to(&self, out: &mut Vec<u8>) {
        match self {
            Decoded::Named(s) => out.extend_from_slice(s.as_bytes()),
            Decoded::Scalar(c) => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
}

/// Reads the reference whose `&` is `s[amp]`; returns the offset after its `;` and its text.
pub fn lookup(s: &[u8], amp: usize) -> Option<(usize, Decoded)> {
    let rest = &s[amp + 1..];
    if rest.first() == Some(&b'#') {
        let hex = matches!(rest.get(1), Some(b'x' | b'X'));
        let st = if hex { 2 } else { 1 };
        let (radix, max) = if hex { (16, 6) } else { (10, 7) };
        let mut v = 0;
        let mut n = 0;
        while n < max
            && let Some(d) = rest.get(st + n).and_then(|b| (*b as char).to_digit(radix))
        {
            v = v * radix + d;
            n += 1;
        }
        if n == 0 || rest.get(st + n) != Some(&b';') {
            return None;
        }
        let c = char::from_u32(v)
            .filter(|c| *c != '\0')
            .unwrap_or('\u{fffd}');
        return Some((amp + 1 + st + n + 1, Decoded::Scalar(c)));
    }
    let n = rest
        .iter()
        .take(MAX_NAME + 1)
        .take_while(|b| b.is_ascii_alphanumeric())
        .count();
    if n == 0 || n > MAX_NAME || rest.get(n) != Some(&b';') {
        return None;
    }
    let text = match &rest[..n] {
        b"amp" => "&",
        b"lt" => "<",
        b"gt" => ">",
        b"quot" => "\"",
        b"nbsp" => "\u{a0}",
        name => {
            let k = ENTITIES
                .binary_search_by(|e| e.0.as_bytes().cmp(name))
                .ok()?;
            ENTITIES[k].1
        }
    };
    Some((amp + 1 + n + 1, Decoded::Named(text)))
}
