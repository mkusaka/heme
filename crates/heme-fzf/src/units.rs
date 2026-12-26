//! Text as units: Unicode scalars, and single bytes where the text is not UTF-8.
use crate::fuzzy::masks::Key;
use crate::tables::{ALNUM, FOLD, LOWERCASE, UPPERCASE};

/// Marks a byte that is not part of valid UTF-8, so that it equals no scalar.
const RAW: u32 = 0x8000_0000;

/// The unit at `at` and its length.
pub fn unit(s: &[u8], at: usize) -> (u32, usize) {
    let first = s[at];
    let len = match first {
        0..0x80 => return (first.into(), 1),
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return (RAW | u32::from(first), 1),
    };
    let decoded = s
        .get(at..at + len)
        .and_then(|b| std::str::from_utf8(b).ok());
    match decoded.and_then(|t| t.chars().next()) {
        Some(c) => (c.into(), len),
        None => (RAW | u32::from(first), 1),
    }
}

/// The start of the unit that ends at `end`, not before `min`.
pub fn unit_before(s: &[u8], min: usize, end: usize) -> usize {
    let lens = (2..=4).rev().filter(|n| end - min >= *n);
    let start = lens.map(|n| end - n).find(|at| at + unit(s, *at).1 == end);
    start.unwrap_or(end - 1)
}

/// Whether `c` is in one of the ranges whose starts and ends alternate in `table`.
pub fn within(table: &[u32], c: u32) -> bool {
    c & RAW == 0 && table.partition_point(|b| *b <= c) % 2 == 1
}

pub fn is_upper(c: u32) -> bool {
    within(UPPERCASE, c)
}

/// Letters and numbers. `_` is neither.
pub fn is_alnum(c: u32) -> bool {
    match u8::try_from(c) {
        Ok(b) if b < 0x80 => b.is_ascii_alphanumeric(),
        _ => within(ALNUM, c),
    }
}

/// Simple case folding: always one unit for one unit.
pub fn fold(c: u32) -> u32 {
    match u8::try_from(c) {
        Ok(b) if b < 0x80 => b.to_ascii_lowercase().into(),
        _ => match FOLD.get(FOLD.partition_point(|r| r.1 < c)) {
            Some((first, _, step, add)) if c >= *first && (c - first).is_multiple_of(*step) => {
                c.wrapping_add_signed(*add)
            }
            _ => c,
        },
    }
}

pub fn has_upper(s: &[u8]) -> bool {
    let mut at = 0;
    while at < s.len() {
        let (c, len) = unit(s, at);
        if is_upper(c) {
            return true;
        }
        at += len;
    }
    false
}

/// What the byte before a match says about its bonus. `CAMEL` depends on the match itself.
const AFTER: [u8; 256] = {
    let mut t = [0; 256];
    let mut b = 0;
    while b < 256 {
        t[b] = match b as u8 {
            b'/' | b'\\' => 10,
            b'_' | b'-' | b'.' | b':' | b' ' | b'\t' => 8,
            b'a'..=b'z' => CAMEL,
            _ => 0,
        };
        b += 1;
    }
    t
};
const CAMEL: u8 = 9;

/// The bonus of `b` after `before`, both ASCII.
#[inline(always)]
pub fn bonus_after(before: u8, b: u8) -> u8 {
    match AFTER[usize::from(before)] {
        CAMEL if !b.is_ascii_uppercase() => 0,
        bonus => bonus,
    }
}

/// What a match at `at` earns for starting a word.
#[inline(always)]
pub fn bonus(s: &[u8], at: usize) -> i64 {
    let Some(before) = at.checked_sub(1) else {
        return 16;
    };
    if (s[before] | s[at]) < 0x80 {
        bonus_after(s[before], s[at]).into()
    } else {
        bonus_wide(s, at)
    }
}

#[cold]
fn bonus_wide(s: &[u8], at: usize) -> i64 {
    let before = at - 1;
    if s[before] < 0x80 && !s[before].is_ascii_lowercase() {
        return bonus_after(s[before], s[at]).into();
    }
    let mut start = before;
    while start > 0 && start + 3 > before && s[start] & 0xc0 == 0x80 {
        start -= 1;
    }
    let (previous, len) = unit(s, start);
    let camel = start + len == at && within(LOWERCASE, previous) && is_upper(unit(s, at).0);
    if camel { CAMEL.into() } else { 0 }
}

/// How often a byte is expected in the input. Lower is rarer.
pub fn frequency(k: Key) -> u8 {
    let base = match k.byte {
        0x80.. => 2,
        b'A'..=b'Z' => 4,
        b'q' | b'z' | b'x' | b'j' => 6,
        b'k' | b'v' | b'w' | b'y' => 12,
        b'f' | b'b' | b'g' | b'h' => 18,
        b'm' | b'p' | b'd' | b'u' => 24,
        b'c' | b'l' => 30,
        b'0'..=b'9' => 36,
        b'a'..=b'z' => 40,
        b'/' | b'_' | b'.' | b'-' | b' ' => 60,
        _ => 8,
    };
    if k.alpha { base + 5 } else { base }
}

/// Whether folding changes `c`, or another character to `c`.
pub fn has_other_case(c: u32) -> bool {
    let into = |&(first, last, step, add): &(u32, u32, u32, i32)| {
        let from = c.wrapping_add_signed(-add);
        (first..=last).contains(&from) && (from - first).is_multiple_of(step)
    };
    fold(c) != c || FOLD.iter().any(into)
}

/// Whether neither neighbor of `start..end` is a letter or a number.
pub fn is_word(s: &[u8], start: usize, end: usize) -> bool {
    let before = start > 0 && is_alnum(unit(s, unit_before(s, 0, start)).0);
    let after = end < s.len() && is_alnum(unit(s, end).0);
    !before && !after
}

/// The length of the white space that starts at `at`, or zero.
pub fn space_at(s: &[u8], at: usize) -> usize {
    if at >= s.len() {
        return 0;
    }
    let (c, len) = unit(s, at);
    match char::from_u32(c) {
        Some(c) if c.is_whitespace() => len,
        _ => 0,
    }
}

/// The length of the white space that ends at `end`, or zero.
pub fn space_before(s: &[u8], end: usize) -> usize {
    if end == 0 {
        return 0;
    }
    let mut start = end - 1;
    while start > 0 && start + 4 > end && s[start] & 0xc0 == 0x80 {
        start -= 1;
    }
    match space_at(s, start) {
        len if start + len == end => len,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_follows_the_table() {
        let f = |c: char| char::from_u32(fold(c.into())).unwrap();
        assert_eq!((f('A'), f('É'), f('Σ'), f('ς')), ('a', 'é', 'σ', 'σ'));
        assert_eq!(
            (f('ſ'), f('\u{212a}'), f('ß'), f('ẞ')),
            ('s', 'k', 'ß', 'ß')
        );
        assert_eq!((f('Ā'), f('ā'), f('日'), f('_')), ('ā', 'ā', '日', '_'));
    }

    #[test]
    fn invalid_bytes_are_units_of_their_own() {
        let s = b"\xe3\x81a\xe3\x81\x82";
        assert_eq!(unit(s, 0), (RAW | 0xe3, 1));
        assert_eq!(unit(s, 3), ('あ'.into(), 3));
        assert_eq!(unit_before(s, 0, 6), 3);
        assert_eq!(unit_before(s, 0, 2), 1);
        assert_eq!(unit_before(s, 4, 6), 5);
    }

    #[test]
    fn words_start_after_separators_and_in_camel_case() {
        let b = |s: &str, at| bonus(s.as_bytes(), at);
        assert_eq!((b("a", 0), b("/a", 1), b("_a", 1)), (16, 10, 8));
        assert_eq!(
            (b("aB", 1), b("AB", 1), b("éB", 2), b("aÉ", 1)),
            (9, 0, 9, 9)
        );
        assert_eq!(bonus(b"\x81B", 1), 0);
    }
}
