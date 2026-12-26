use super::*;
use crate::fuzzy::masks::Key;
use crate::tables::{ALNUM, LOWERCASE, UPPERCASE};
use crate::units::{bonus_after, frequency, has_other_case, is_alnum, is_upper, within};

/// The mark of a byte that is no character.
const RAW: u32 = 0x8000_0000;

fn is_lower(c: u32) -> bool {
    within(LOWERCASE, c)
}

#[test]
fn delimiter_bonus_prev_bon_table_casefold_querymode_and_bad_utf_8_decode_match_spec() {
    for before in 0u8..128 {
        for b in 0u8..128 {
            let want = match before {
                b'/' | b'\\' => 10,
                b'_' | b'-' | b'.' | b':' | b' ' | b'\t' => 8,
                b'a'..=b'z' if b.is_ascii_uppercase() => 9,
                _ => 0,
            };
            assert_eq!(bonus_after(before, b), want);
        }
    }
    let mut m = M::new(Case::Sensitive);
    for (line, score) in [
        ("_a", 24),
        ("-a", 24),
        (".a", 24),
        (":a", 24),
        (" a", 24),
        ("\ta", 24),
        ("\na", 16),
        ("\ra", 16),
        ("\u{00A0}a", 16),
    ] {
        assert_eq!(m.score_only("a", line), Some(score), "{line:?}");
    }
    for (mode, needle, want) in [
        (Case::Sensitive, "abc", false),
        (Case::Insensitive, "ABC", true),
        (Case::Smart, "abc", true),
        (Case::Smart, "aBc", false),
    ] {
        assert_eq!(fold_of(mode, needle), want);
    }
    for (byte, folded, want) in [
        (b'A', false, 4),
        (b'a', false, 40),
        (b'a', true, 45),
        (b'A', true, 45),
        (b'0', true, 36),
        (0xC3, true, 2),
    ] {
        assert_eq!(frequency(Key::new(byte, folded)), want);
    }
    for exact in [false, true] {
        let query = Query::parse("foo", exact, Case::Smart);
        let term = &query.groups[0][0];
        assert!(term.kind == if exact { Kind::Exact } else { Kind::Fuzzy });
        assert!(!term.negate && term.needle.text() == b"foo");
    }
    for bytes in [
        &b"\xe0\x80\xaf"[..],
        b"\xed\xa0\x80",
        b"\xf0\x80\x80\xaf",
        b"\xf4\x90\x80\x80",
    ] {
        assert_eq!(unit(bytes, 0), (RAW | u32::from(bytes[0]), 1));
    }
}

#[test]
fn non_ascii_folds_covers_every_scalar_with_a_distinct_simple_fold_partner() {
    let scalars = || ('\0'..=char::MAX).map(u32::from);
    let mut target = vec![false; 0x11_0000];
    for c in scalars().filter(|c| fold(*c) != *c) {
        target[fold(c) as usize] = true;
    }
    let mut checked = 0;
    for c in scalars().filter(|c| *c >= 128) {
        let partner = fold(c) != c || target[c as usize];
        let char = char::from_u32(c).unwrap();
        let cased = !char.to_lowercase().eq([char]) || !char.to_uppercase().eq([char]);
        if partner || cased {
            assert_eq!(has_other_case(c), partner, "{c:x}");
            checked += 1;
        }
    }
    assert!(checked > 0);
    for c in ['\u{130}', '\u{131}', '日'] {
        assert!(!has_other_case(c.into()));
    }
    for c in ['ß', '\u{17f}', '\u{212a}', 'é'] {
        assert!(has_other_case(c.into()));
    }
}

/// The number of ranges and of characters in a table, whose order is checked.
fn sizes(table: &[u32]) -> (usize, u32) {
    assert!(table.is_sorted_by(|a, b| a < b));
    assert!(*table.last().unwrap() <= 0x11_0000);
    let ranges = table.chunks(2);
    assert!(ranges.clone().all(|r| r[1] <= 0xd800 || r[0] >= 0xe000));
    (ranges.len(), ranges.map(|r| r[1] - r[0]).sum())
}

#[test]
fn ucd_18_0_0_lowercase_uppercase_and_alnum_tables_match_checkpoints_hashes_and_std() {
    assert_eq!(sizes(LOWERCASE), (696, 2740));
    assert_eq!(sizes(UPPERCASE), (678, 2026));
    assert_eq!(sizes(ALNUM), (789, 160_419));
    for table in [LOWERCASE, UPPERCASE, ALNUM] {
        for r in table.chunks(2) {
            assert!(within(table, r[0]) && within(table, r[1] - 1));
            assert!(!within(table, r[1]) && (r[0] == 0 || !within(table, r[0] - 1)));
        }
    }
    // Title case has an upper and a lower case, but is neither.
    let title = |c: u32| matches!(c, 0x1f88..=0x1f8f | 0x1f98..=0x1f9f | 0x1fa8..=0x1faf | 0x1fbc | 0x1fcc | 0x1ffc);
    for char in '\0'..=char::MAX {
        let c = char.into();
        let lower = char.to_lowercase().eq([char]);
        let upper = char.to_uppercase().eq([char]);
        assert!(
            upper || !lower || is_lower(c) || !single(char.to_uppercase()),
            "{c:x}"
        );
        assert!(lower || !upper || title(c) || is_upper(c), "{c:x}");
    }
    assert!(!is_lower(0x295) && !is_upper(0x295));
    assert!(is_lower(0x1df1f) && !is_upper(0x1df1f));
    assert!(!is_upper(0x1f88));
    let mut m = M::new(Case::Smart);
    assert!(m.score_only("\u{16ea0}", "\u{16ebb}").is_none());
    assert!(m.score_only("\u{a7ce}", "\u{a7cf}").is_none());
    assert!(m.score_only("\u{1df40}", "\u{1df41}").is_none());
    let mut m = M::new(Case::Sensitive);
    assert_eq!(m.score_only("B", "\u{16ebb}B"), Some(25));
    for c in [
        0x0030, 0x0039, 0x0041, 0x005A, 0x0061, 0x007A, 0x00AA, 0x00B2, 0x00BD, 0x00C9, 0x00E9,
        0x017F, 0x0295, 0x02B0, 0x0661, 0x1F88, 0x212A, 0x2160, 0x4E2D, 0x16EA0, 0x1DF40, 0x3D000,
        0x3FC3F,
    ] {
        assert!(is_alnum(c), "{c:x}");
    }
    for c in [
        0x0020,
        0x0027,
        0x002D,
        0x002F,
        0x005F,
        0x0301,
        0x0345,
        0x0903,
        0x200D,
        0x203F,
        0x20DD,
        0x24B6,
        0x24D0,
        0x1F600,
        0x3FC40,
        RAW | 0x80,
        RAW | 0xC3,
        RAW | 0xFF,
    ] {
        assert!(!is_alnum(c), "{c:x}");
    }
}

/// Whether a case mapping is one character. Rust also has the longer ones.
fn single(mut mapped: impl Iterator<Item = char>) -> bool {
    mapped.next();
    mapped.next().is_none()
}
