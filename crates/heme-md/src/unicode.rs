//! Grapheme clusters, terminal widths, label case folding and the character classes that decide
//! emphasis flanking.
use crate::tables::{FOLD, FULL_FOLD, GRAPHEME_DATA, GRAPHEME_INDEX, SYMBOL_RANGES};

#[derive(Clone, Copy)]
pub struct Cluster {
    pub end: usize,
    pub width: usize,
}

/// Scalar at `at` and the offset after it. A malformed byte reads as U+FFFD.
#[inline]
pub fn decode(s: &[u8], at: usize) -> (u32, usize) {
    let low = |b: u8| u32::from(b & 0x3f);
    match s[at..] {
        [a @ 0..=0x7f, ..] => (u32::from(a), at + 1),
        [a @ 0xc2..=0xdf, b @ 0x80..=0xbf, ..] => (u32::from(a & 0x1f) << 6 | low(b), at + 2),
        [a @ 0xe0..=0xef, b @ 0x80..=0xbf, c @ 0x80..=0xbf, ..]
            if (a != 0xe0 || b >= 0xa0) && (a != 0xed || b < 0xa0) =>
        {
            let cp = u32::from(a & 0xf) << 12 | low(b) << 6 | low(c);
            (cp, at + 3)
        }
        [
            a @ 0xf0..=0xf4,
            b @ 0x80..=0xbf,
            c @ 0x80..=0xbf,
            d @ 0x80..=0xbf,
            ..,
        ] if (a != 0xf0 || b >= 0x90) && (a != 0xf4 || b < 0x90) => {
            let cp = u32::from(a & 7) << 18 | low(b) << 12 | low(c) << 6 | low(d);
            (cp, at + 4)
        }
        _ => (0xfffd, at + 1),
    }
}

/// `decode` for text the parser looks at: a malformed sequence is read by its lead byte and up to
/// three continuation bytes, never past the first byte that is not one.
#[inline]
pub fn scalar(s: &[u8], at: usize) -> (u32, usize) {
    let tail = |i: usize| s.get(i).filter(|b| **b & 0xc0 == 0x80);
    if let 0xe0..0xf0 = s[at]
        && let (Some(b), Some(c), None) = (tail(at + 1), tail(at + 2), tail(at + 3))
    {
        let low = |b: u8| u32::from(b & 0x3f);
        return (
            u32::from(s[at] & 0xf) << 12 | low(*b) << 6 | low(*c),
            at + 3,
        );
    }
    let mask = match s[at] {
        ..0xe0 => 0x1f,
        0xe0..0xf0 => 0xf,
        _ => 7,
    };
    let mut cp = u32::from(s[at] & mask);
    let mut i = at + 1;
    while i < s.len() && i - at < 4 && s[i] & 0xc0 == 0x80 {
        cp = cp << 6 | u32::from(s[i] & 0x3f);
        i += 1;
    }
    (cp, i)
}

fn record(c: u32) -> u8 {
    let i = c as usize;
    let i = match i {
        0..0x20000 => i,
        0xe0000..0xe1000 => i - 0xc0000,
        0x20000..0x40000 if i & 0xffff < 0xfffe => return 2,
        _ => return 1,
    };
    GRAPHEME_DATA[GRAPHEME_INDEX[i >> 6] as usize + (i & 63)]
}

// grapheme class: 1 CR, 2 LF, 3 Control, 4..6 Extend, 7 ZWJ, 8 RI, 9 Prepend, 10 SpacingMark,
// 11 L, 12 V, 13 T, 14 LV, 15 LVT, 16 Extended_Pictographic, 17/18 conjunct.
fn joins(a: u8, b: u8, linked: bool, emoji: bool, ri: bool) -> bool {
    if a == 1 && b == 2 {
        return true;
    }
    if (1..=3).contains(&a) || (1..=3).contains(&b) {
        return false;
    }
    (a == 11 && matches!(b, 11 | 12 | 14 | 15))
        || (matches!(a, 12 | 14) && matches!(b, 12 | 13))
        || (matches!(a, 13 | 15) && b == 13)
        || (4..=7).contains(&b)
        || b == 10
        || a == 9
        || (b == 17 && linked)
        || (b == 16 && emoji)
        || (a == 8 && b == 8 && ri)
}

/// The extended grapheme cluster (UAX #29) starting at `at` and its terminal width.
pub fn cluster_at(s: &[u8], at: usize) -> Cluster {
    let b0 = s[at];
    if b0 < 128 {
        if b0 == b'\r' {
            let end = at + 1 + usize::from(s.get(at + 1) == Some(&b'\n'));
            return Cluster { end, width: 0 };
        }
        if !(32..127).contains(&b0) {
            return Cluster {
                end: at + 1,
                width: 0,
            };
        }
        if s.get(at + 1).is_none_or(|b| *b < 128) {
            return Cluster {
                end: at + 1,
                width: 1,
            };
        }
    }
    let (c0, mut i) = decode(s, at);
    let r = record(c0);
    let (mut cls, mut width) = (r >> 2, (r & 3) as usize);
    let mut linked = matches!(cls, 6 | 18);
    let (mut pict, mut emoji, mut ri) = (cls == 16, false, cls == 8);
    while i < s.len() {
        let (c, next) = decode(s, i);
        let r = record(c);
        let b = r >> 2;
        if !joins(cls, b, linked, emoji, ri) {
            break;
        }
        if width == 1
            && (c == 0xfe0f
                || (b == 16 && emoji)
                || (pict && (0x1f3fb..=0x1f3ff).contains(&c))
                || (cls == 9 && r & 3 == 2))
        {
            width = 2;
        }
        linked = matches!(b, 6 | 18) || (linked && matches!(b, 5 | 7));
        emoji = pict && b == 7;
        pict = b == 16 || (pict && (4..=6).contains(&b));
        ri = b == 8 && !ri;
        cls = b;
        i = next;
    }
    Cluster { end: i, width }
}

/// Full case folding for reference labels.
pub fn push_fold(out: &mut Vec<u8>, cp: u32) {
    if let Ok(k) = FULL_FOLD.binary_search_by_key(&cp, |e| e.0) {
        out.extend_from_slice(FULL_FOLD[k].1.as_bytes());
        return;
    }
    let cp = FOLD
        .binary_search_by_key(&cp, |e| e.0)
        .map_or(cp, |k| FOLD[k].1);
    let c = char::from_u32(cp).unwrap_or('\u{fffd}');
    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
}

/// Class of a delimiter run's neighbour, reduced to one representative byte (space, symbol or
/// letter) when it is not ASCII. `at` may be any byte of the neighbouring scalar.
#[inline(always)]
pub fn flank_byte(s: &[u8], at: usize) -> u8 {
    if s[at] < 128 {
        s[at]
    } else {
        flank_scalar(s, at)
    }
}

fn flank_scalar(s: &[u8], at: usize) -> u8 {
    let mut i = at;
    while i > 0 && s[i] & 0xc0 == 0x80 {
        i -= 1;
    }
    let (cp, _) = scalar(s, i);
    // The common letters first.
    if matches!(
        cp,
        0x4e00..=0xa48f
            | 0xc0..=0xd6
            | 0xd8..=0xf6
            | 0xf8..=0x2c1
            | 0x3040..=0x309a
            | 0x30a1..=0x30fa
            | 0x388..=0x3f5
            | 0x3f7..=0x481
            | 0x483..=0x559
            | 0xabec..=0xfb28
    ) {
        return b'a';
    }
    if matches!(
        cp,
        0xa0 | 0x1680 | 0x2000..=0x200a | 0x202f | 0x205f | 0x3000
    ) {
        return b' ';
    }
    if matches!(cp, 0xab | 0xbb | 0x2010..=0x2027 | 0x3001..=0x3004 | 0x3008..=0x3020) {
        return b'!';
    }
    let k = SYMBOL_RANGES.partition_point(|r| r.1 < cp);
    if SYMBOL_RANGES.get(k).is_some_and(|r| r.0 <= cp) {
        b'!'
    } else {
        b'a'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(s: &str) -> Vec<(usize, usize)> {
        let (mut at, mut v) = (0, vec![]);
        while at < s.len() {
            let c = cluster_at(s.as_bytes(), at);
            v.push((c.end - at, c.width));
            at = c.end;
        }
        v
    }

    #[test]
    fn clusters_and_widths() {
        assert_eq!(width("aあ"), [(1, 1), (3, 2)]);
        assert_eq!(width("e\u{301}"), [(3, 1)]);
        assert_eq!(width("👩‍👩‍👧"), [(18, 2)]);
        assert_eq!(width("🇯🇵🇺🇸"), [(8, 2), (8, 2)]);
        assert_eq!(width("❤\u{fe0f}"), [(6, 2)]);
    }

    #[test]
    fn decoding_agrees_with_std() {
        for c in (0..=0x10ffff).filter_map(char::from_u32) {
            let mut buf = [0; 4];
            let s = c.encode_utf8(&mut buf).as_bytes();
            assert_eq!(decode(s, 0), (c as u32, s.len()));
        }
        for s in [
            &b"\xc3"[..],
            b"\xe0\x9f\xbf",
            b"\xed\xa0\x80",
            b"\xf4\x90\x80\x80",
            b"\x80",
        ] {
            assert_eq!(decode(s, 0), (0xfffd, 1));
        }
    }

    #[test]
    fn folds() {
        let f = |c: char| {
            let mut v = vec![];
            push_fold(&mut v, c as u32);
            String::from_utf8(v).unwrap()
        };
        assert_eq!(
            (f('ẞ'), f('Σ'), f('ς'), f('é')),
            ("ss".into(), "σ".into(), "σ".into(), "é".into())
        );
    }
}
