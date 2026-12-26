//! Grapheme clusters, terminal widths, label case folding and the character classes that decide
//! emphasis flanking.
use crate::tables::{FOLD, FULL_FOLD, GRAPHEME_DATA, GRAPHEME_INDEX, SYMBOL_RANGES};

#[derive(Clone, Copy)]
pub struct Cluster {
    pub end: usize,
    pub width: usize,
}

/// Scalar at `at` and the offset after it. A malformed byte reads as U+FFFD.
pub fn decode(s: &[u8], at: usize) -> (u32, usize) {
    let b0 = s[at];
    let len = match b0 {
        0..=0x7f => return (b0 as u32, at + 1),
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return (0xfffd, at + 1),
    };
    match s.get(at..at + len).map(std::str::from_utf8) {
        Some(Ok(t)) => (t.chars().next().map_or(0xfffd, |c| c as u32), at + len),
        _ => (0xfffd, at + 1),
    }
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
pub fn flank_byte(s: &[u8], at: usize) -> u8 {
    if s[at] < 128 {
        return s[at];
    }
    let mut i = at;
    while i > 0 && s[i] & 0xc0 == 0x80 {
        i -= 1;
    }
    let (cp, _) = decode(s, i);
    if matches!(
        cp,
        0xa0 | 0x1680 | 0x2000..=0x200a | 0x202f | 0x205f | 0x3000
    ) {
        return b' ';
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
