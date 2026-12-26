//! CommonMark character references: exact `;`-terminated WHATWG names (pkg/html/entity) and
//! numeric references (pkg/md/entity.blood).
use crate::tables::{ENTITY_BYTES, ENTITY_HASH, ENTITY_OFFSETS};

const MAX_NAME: usize = 31;

/// Text of a reference: 1 to 6 bytes of UTF-8.
pub struct Decoded {
    bytes: [u8; 6],
    len: u8,
}

impl Decoded {
    fn new(s: &[u8]) -> Decoded {
        let mut bytes = [0; 6];
        bytes[..s.len()].copy_from_slice(s);
        Decoded {
            bytes,
            len: s.len() as u8,
        }
    }

    fn ascii(b: u8) -> Decoded {
        Decoded {
            bytes: [b, 0, 0, 0, 0, 0],
            len: 1,
        }
    }

    #[inline]
    pub fn push_to(&self, out: &mut Vec<u8>) {
        if self.len == 1 {
            out.push(self.bytes[0]);
        } else {
            out.extend_from_slice(&self.bytes[..usize::from(self.len)]);
        }
    }
}

fn piece(i: usize) -> &'static [u8] {
    &ENTITY_BYTES[usize::from(ENTITY_OFFSETS[i])..usize::from(ENTITY_OFFSETS[i + 1])]
}

fn named(name: &[u8]) -> Option<Decoded> {
    let mut h = 2_166_136_261u32;
    for b in name {
        h = (h ^ u32::from(*b)).wrapping_mul(16_777_619);
    }
    let mut slot = (h ^ (h >> 12)) as usize & 4095;
    loop {
        let entry = usize::from(ENTITY_HASH[slot]);
        if entry == 0 {
            return None;
        }
        if piece(2 * (entry - 1)) == name {
            return Some(Decoded::new(piece(2 * (entry - 1) + 1)));
        }
        slot = (slot + 1) & 4095;
    }
}

fn numeric(rest: &[u8]) -> Option<(usize, Decoded)> {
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
    let text = Decoded::new(c.encode_utf8(&mut [0; 4]).as_bytes());
    Some((st + n + 1, text))
}

/// Reads the reference whose `&` is `s[amp]`; returns the offset after its `;` and its text.
pub fn lookup(s: &[u8], amp: usize) -> Option<(usize, Decoded)> {
    let rest = &s[amp + 1..];
    if rest.first() == Some(&b'#') {
        return numeric(rest).map(|(n, text)| (amp + 1 + n, text));
    }
    let mut n = 0;
    while n < rest.len() && n < MAX_NAME && rest[n].is_ascii_alphanumeric() {
        n += 1;
    }
    if n == 0 || rest.get(n) != Some(&b';') {
        return None;
    }
    let text = match &rest[..n] {
        b"amp" => Decoded::ascii(b'&'),
        b"lt" => Decoded::ascii(b'<'),
        b"gt" => Decoded::ascii(b'>'),
        b"quot" => Decoded::ascii(b'"'),
        b"apos" => Decoded::ascii(b'\''),
        b"nbsp" => Decoded::new("\u{a0}".as_bytes()),
        name => named(name)?,
    };
    Some((amp + 1 + n + 1, text))
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// Blood's `named_entity_into`: writes the text of `name` and returns its length, or 0
    /// without touching `out` if the name is unknown or `out` is too short.
    pub fn named_entity_into(name: &[u8], out: &mut [u8]) -> usize {
        let Some(found) = named(name) else { return 0 };
        let n = usize::from(found.len);
        match out.get_mut(..n) {
            Some(out) => out.copy_from_slice(&found.bytes[..n]),
            None => return 0,
        }
        n
    }

    /// Every name with its text.
    pub fn entries() -> impl Iterator<Item = (&'static str, &'static str)> {
        let text = |i| std::str::from_utf8(piece(i)).unwrap();
        (0..ENTITY_OFFSETS.len() / 2).map(move |i| (text(2 * i), text(2 * i + 1)))
    }
}
