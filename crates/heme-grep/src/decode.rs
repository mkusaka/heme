//! Byte-order marks and `-E` decoding to UTF-8, resumable across read boundaries.
use crate::cli::Encoding;

/// The bytes ripgrep reads first to look for a byte-order mark.
pub const BOM_PEEK: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Pass,
    Utf8,
    Utf16 { be: bool },
    Windows1252,
}

pub struct Decoder {
    kind: Kind,
    /// Raw bytes of a character split across reads.
    pending: Vec<u8>,
    high: Option<u16>,
}

const C1: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

impl Decoder {
    /// Picks the decoder for a file starting with `head`, and how many mark bytes to skip.
    pub fn sniff(enc: Encoding, head: &[u8]) -> (Decoder, usize) {
        let new = |kind| Decoder {
            kind,
            pending: vec![],
            high: None,
        };
        if enc == Encoding::None {
            return (new(Kind::Pass), 0);
        }
        if head.starts_with(b"\xFF\xFE") {
            return (new(Kind::Utf16 { be: false }), 2);
        }
        if head.starts_with(b"\xFE\xFF") {
            return (new(Kind::Utf16 { be: true }), 2);
        }
        let utf8 = if head.starts_with(b"\xEF\xBB\xBF") {
            3
        } else {
            0
        };
        match enc {
            Encoding::Auto | Encoding::None => (new(Kind::Pass), utf8),
            Encoding::Utf8 => (new(Kind::Utf8), utf8),
            Encoding::Latin1 => (new(Kind::Windows1252), utf8),
            Encoding::Utf16Le => (new(Kind::Utf16 { be: false }), 0),
            Encoding::Utf16Be => (new(Kind::Utf16 { be: true }), 0),
        }
    }

    pub fn is_pass(&self) -> bool {
        self.kind == Kind::Pass
    }

    pub fn decode(&mut self, src: &[u8], eof: bool, out: &mut Vec<u8>) {
        match self.kind {
            Kind::Pass => out.extend_from_slice(src),
            Kind::Windows1252 => {
                for &b in src {
                    let c = match b {
                        0x80..0xA0 => C1[usize::from(b - 0x80)],
                        b => u16::from(b),
                    };
                    push(out, char::from_u32(u32::from(c)));
                }
            }
            Kind::Utf8 => self.utf8(src, eof, out),
            Kind::Utf16 { be } => self.utf16(src, be, eof, out),
        }
    }

    fn utf8(&mut self, src: &[u8], eof: bool, out: &mut Vec<u8>) {
        let mut joined = std::mem::take(&mut self.pending);
        joined.extend_from_slice(src);
        let mut rest = &joined[..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(_) => {
                    out.extend_from_slice(rest);
                    return;
                }
                Err(e) => {
                    let (ok, bad) = rest.split_at(e.valid_up_to());
                    out.extend_from_slice(ok);
                    match e.error_len() {
                        Some(n) => {
                            push(out, None);
                            rest = &bad[n..];
                        }
                        None if eof => {
                            push(out, None);
                            return;
                        }
                        None => {
                            self.pending = bad.to_vec();
                            return;
                        }
                    }
                }
            }
        }
    }

    fn utf16(&mut self, src: &[u8], be: bool, eof: bool, out: &mut Vec<u8>) {
        let mut joined = std::mem::take(&mut self.pending);
        joined.extend_from_slice(src);
        let (pairs, odd) = joined.as_chunks::<2>();
        for p in pairs {
            let u = if be {
                u16::from_be_bytes(*p)
            } else {
                u16::from_le_bytes(*p)
            };
            if let Some(hi) = self.high.take() {
                if (0xDC00..0xE000).contains(&u) {
                    let c = 0x1_0000 + (u32::from(hi - 0xD800) << 10) + u32::from(u - 0xDC00);
                    push(out, char::from_u32(c));
                    continue;
                }
                push(out, None);
            }
            if (0xD800..0xDC00).contains(&u) {
                self.high = Some(u);
            } else {
                push(out, char::from_u32(u32::from(u)));
            }
        }
        self.pending = odd.to_vec();
        if eof {
            if self.high.take().is_some() {
                push(out, None);
            }
            if !std::mem::take(&mut self.pending).is_empty() {
                push(out, None);
            }
        }
    }
}

fn push(out: &mut Vec<u8>, c: Option<char>) {
    let c = c.unwrap_or('\u{FFFD}');
    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
}
