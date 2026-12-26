//! Character handling for the two supported encodings. In UTF-8 mode an ill-formed byte
//! counts as one character of its own; in single-byte mode every byte does.

/// Chooses UTF-8 or single-byte mode from the locale environment.
pub fn detect_utf8(posix: bool) -> bool {
    let var = |k| crate::sys::var(k).filter(|v| !v.is_empty());
    let Some(v) = var("LC_ALL")
        .or_else(|| var("LC_CTYPE"))
        .or_else(|| var("LANG"))
    else {
        return !posix;
    };
    let v = v.to_string_lossy().to_ascii_lowercase();
    ["utf8", "utf-8", "utf_8"].iter().any(|t| v.contains(t))
}

/// Length of the character starting at `at`, which must be inside `s`.
pub fn step(s: &[u8], at: usize, utf8: bool) -> usize {
    let b = s[at];
    if !utf8 || b < 0xc2 {
        return 1;
    }
    let n = match b {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return 1,
    };
    match s.get(at..at + n).map(std::str::from_utf8) {
        Some(Ok(_)) => n,
        _ => 1,
    }
}

pub fn char_len(s: &[u8], utf8: bool) -> usize {
    if !utf8 || s.is_ascii() {
        return s.len();
    }
    if std::str::from_utf8(s).is_ok() {
        return s.iter().filter(|b| **b & 0xc0 != 0x80).count();
    }
    let (mut at, mut n) = (0, 0);
    while at < s.len() {
        at += step(s, at, true);
        n += 1;
    }
    n
}

/// Byte offset of the `chars`-th character, or the length when there are fewer.
pub fn char_offset(s: &[u8], chars: usize, utf8: bool) -> usize {
    let quick = chars.min(s.len());
    if !utf8 || s[..quick].is_ascii() {
        return quick;
    }
    let mut at = 0;
    for _ in 0..chars {
        if at >= s.len() {
            break;
        }
        at += step(s, at, true);
    }
    at
}

/// `substr`: a start before the string is moved to 1 without shortening the count.
pub fn substr(s: &[u8], start: i64, count: i64, utf8: bool) -> &[u8] {
    if count <= 0 {
        return &[];
    }
    let clamp = |n: i64| usize::try_from(n).unwrap_or(usize::MAX);
    let lo = char_offset(s, clamp(start.saturating_sub(1).max(0)), utf8);
    let s = &s[lo..];
    &s[..char_offset(s, clamp(count), utf8)]
}

/// `index`: 1-based character position of `needle`, or 0. Matches must fall on
/// character boundaries.
pub fn index(hay: &[u8], needle: &[u8], utf8: bool) -> usize {
    if needle.is_empty() {
        return 1;
    }
    if !utf8 || needle.is_ascii() {
        return memchr::memmem::find(hay, needle).map_or(0, |p| char_len(&hay[..p], utf8) + 1);
    }
    let finder = memchr::memmem::Finder::new(needle);
    let (mut at, mut chars, mut from) = (0, 0, 0);
    while let Some(p) = finder.find(&hay[from..]) {
        let hit = from + p;
        while at < hit {
            at += step(hay, at, true);
            chars += 1;
        }
        let mut end = hit;
        if at == hit {
            while end < hit + needle.len() {
                end += step(hay, end, true);
            }
            if end == hit + needle.len() {
                return chars + 1;
            }
        }
        from = hit + 1;
    }
    0
}

fn single(mut it: impl Iterator<Item = char>) -> Option<char> {
    let c = it.next();
    if it.next().is_some() { None } else { c }
}

/// One-to-one case mapping. Characters whose full mapping expands keep their simple one.
fn map_char(c: char, upper: bool) -> char {
    if upper {
        if let Some(u) = single(c.to_uppercase()) {
            return u;
        }
        match c {
            '\u{1f80}'..='\u{1faf}' if c as u32 & 8 == 0 => {
                char::from_u32(c as u32 + 8).unwrap_or(c)
            }
            '\u{1fb3}' => '\u{1fbc}',
            '\u{1fc3}' => '\u{1fcc}',
            '\u{1ff3}' => '\u{1ffc}',
            _ => c,
        }
    } else {
        single(c.to_lowercase()).unwrap_or(if c == '\u{130}' { 'i' } else { c })
    }
}

/// Replaces `out` by the upper or lower case form of `s`.
pub fn map_case(s: &[u8], upper: bool, utf8: bool, out: &mut Vec<u8>) {
    out.clear();
    if !utf8 || s.is_ascii() {
        out.extend_from_slice(s);
        if upper {
            out.make_ascii_uppercase();
        } else {
            out.make_ascii_lowercase();
        }
        return;
    }
    for chunk in s.utf8_chunks() {
        for c in chunk.valid().chars() {
            out.extend_from_slice(map_char(c, upper).encode_utf8(&mut [0; 4]).as_bytes());
        }
        out.extend_from_slice(chunk.invalid());
    }
}

/// Decodes AWK escape sequences. `keep` retains the backslash of unknown escapes.
pub fn unescape(s: &[u8], keep: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    let hex = |i: usize| s.get(i).and_then(|b| (*b as char).to_digit(16));
    while i < s.len() {
        if s[i] != b'\\' || i + 1 == s.len() {
            out.push(s[i]);
            i += 1;
            continue;
        }
        let c = s[i + 1];
        i += 2;
        match c {
            b'a' => out.push(7),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'v' => out.push(11),
            b'\\' | b'"' | b'/' => out.push(c),
            b'0'..=b'7' => {
                let mut v = u32::from(c - b'0');
                for _ in 0..2 {
                    match s.get(i) {
                        Some(d @ b'0'..=b'7') => v = v * 8 + u32::from(d - b'0'),
                        _ => break,
                    }
                    i += 1;
                }
                out.push(v as u8);
            }
            b'x' if hex(i).is_some() => {
                let mut v = 0;
                for _ in 0..2 {
                    let Some(d) = hex(i) else { break };
                    v = v * 16 + d;
                    i += 1;
                }
                out.push(v as u8);
            }
            b'u' if hex(i).is_some() => {
                let mut v = 0u32;
                for _ in 0..8 {
                    let Some(d) = hex(i) else { break };
                    v = v << 4 | d;
                    i += 1;
                }
                if let Some(c) = char::from_u32(v) {
                    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
            }
            _ => {
                if keep && c != b'x' && c != b'u' {
                    out.push(b'\\');
                }
                out.push(c);
            }
        }
    }
    out
}

/// Text for diagnostics: ill-formed bytes appear as `\xHH`.
pub fn display(s: &[u8]) -> String {
    let mut out = String::new();
    for chunk in s.utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_ill_formed_bytes_as_characters() {
        let s = b"\xc3\xa9\xffz\xe2\x82";
        assert_eq!(char_len(s, true), 5);
        assert_eq!(char_len(s, false), 6);
        assert_eq!(substr(s, 2, 2, true), b"\xffz");
        assert_eq!(index(s, b"z", true), 3);
        assert_eq!(index(s, b"\xa9", true), 0);
        assert_eq!(index(s, b"\xa9", false), 2);
        assert_eq!(display(s), "é\\xffz\\xe2\\x82");
    }

    #[test]
    fn decodes_escapes() {
        assert_eq!(
            unescape(br#"a\tb\101\x41\u00e9\q\"\/"#, false),
            "a\tbAAéq\"/".as_bytes()
        );
        assert_eq!(unescape(br"\q\.\", true), br"\q\.\");
        assert_eq!(unescape(br"\xg\ug", true), b"xgug");
    }
}
