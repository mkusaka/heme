//! `pkg/fuzzy/fuzzy_tests.blood`.
#[allow(unused_imports)]
use crate::tests_fuzzy_anchor::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_match::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_query::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_rank::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_score::*;
use crate::*;

pub(crate) const MODES: [CaseMode; 3] =
    [CaseMode::Smart, CaseMode::Sensitive, CaseMode::Insensitive];

pub(crate) const FOLDS: [CaseFold; 2] = [CaseFold::Fold, CaseFold::Sensitive];

/// Inclusive bounds for the scalar reference checks.
pub(crate) fn between(value: u64, lo: u64, hi: u64) -> bool {
    !(value < lo || value > hi)
}

pub(crate) fn expected_bonus(prev: u32, cur: u32) -> i64 {
    if prev == b'/' as u32 || prev == b'\\' as u32 {
        return 10;
    }
    if prev == b'_' as u32
        || prev == b'-' as u32
        || prev == b'.' as u32
        || prev == b':' as u32
        || prev == b' ' as u32
        || prev == b'\t' as u32
    {
        return 8;
    }
    if prev > 0x10ffff || cur > 0x10ffff {
        return 0;
    }
    let left = rt::text::Char(prev);
    let right = rt::text::Char(cur);
    let lower = rt::text::upper_char(left) != prev || prev == 0xdf;
    if !lower || rt::text::lower_char(right) == cur {
        0
    } else {
        9
    }
}

#[test]
fn ascii_boundary_bonuses_cover_every_previous_and_current_byte() {
    rt::testing::check(|| {
        for p in 0u64..128 {
            let cls: u8 = if between(p, 97, 122) {
                1
            } else {
                expected_bonus(p as u32, 0) as u8
            };
            assert_eq!(PREV_BON[p as usize], cls);
            for c in 0u64..128 {
                let want = expected_bonus(p as u32, c as u32);
                assert_eq!(boundary_after(p as u8, c as u8), want);
                assert_eq!(boundary_after_u8(p as u8, c as u8), want as u8);
            }
        }
        let mut m = Matcher::new(CaseMode::Smart);
        for &line in ["_a", "-a", ".a", ":a", " a", "\ta"].iter() {
            assert!(matches!(m.score_only(b"a", line.as_bytes()), Some(24)));
        }
        for &line in ["\na", "\ra", "\u{00a0}a"].iter() {
            assert!(matches!(m.score_only(b"a", line.as_bytes()), Some(16)));
        }
        Ok(())
    });
}

#[test]
fn case_resolution_and_skip_ranks_distinguish_letters_from_invalid_scalar_tags() {
    rt::testing::check(|| {
        assert!(matches!(
            fold_of(CaseMode::Sensitive, b"a"),
            CaseFold::Sensitive
        ));
        assert!(matches!(
            fold_of(CaseMode::Insensitive, b"A"),
            CaseFold::Fold
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, "aé".as_bytes()),
            CaseFold::Fold
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, "aÉ".as_bytes()),
            CaseFold::Sensitive
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, b"aB"),
            CaseFold::Sensitive
        ));
        assert_eq!(byte_skip_rank(b'A', CaseFold::Sensitive), 4);
        assert_eq!(byte_skip_rank(b'a', CaseFold::Sensitive), 40);
        assert_eq!(byte_skip_rank(b'A', CaseFold::Fold), 45);
        assert_eq!(byte_skip_rank(b'a', CaseFold::Fold), 45);
        for &fold in FOLDS.iter() {
            assert_eq!(byte_skip_rank(b'0', fold), 36);
            assert_eq!(byte_skip_rank(0xc3, fold), 2);
        }
        assert!(matches!(
            parse_terms("foo", QueryMode::Fuzzy)[0].kind,
            TermKind::Fuzzy
        ));
        assert!(matches!(
            parse_terms("foo", QueryMode::Exact)[0].kind,
            TermKind::Exact
        ));
        let malformed: [[u8; 4]; 4] = [
            [0xe0, 0x80, 0xaf, 0],
            [0xed, 0xa0, 0x80, 0],
            [0xf0, 0x80, 0x80, 0xaf],
            [0xf4, 0x90, 0x80, 0x80],
        ];
        for &bytes in malformed.iter() {
            let end: u64 = if bytes[0] < 0xf0 { 3 } else { 4 };
            let unit = decode_utf8_non_ascii(&bytes[..end as usize], 0, bytes[0]);
            assert_eq!(unit.len, 1);
            assert_eq!(unit.code, (RAW_BYTE_TAG | bytes[0] as u32));
        }
        Ok(())
    });
}

/// The two halves of the alphabet encode final and continuing digits respectively.
pub(crate) fn table_number(data: &str, at: &mut u64) -> u64 {
    let digits = "0123456789ABCDEFGHIJKLMNOPQRSTUVabcdefghijklmnopqrstuvwxyzWXYZ+/";
    let mut value: u64 = 0;
    let mut place: u64 = 1;
    loop {
        assert!(*at < data.len() as u64);
        let index = rt::bytes::find_byte(digits.as_bytes(), 0, 64, data.as_bytes()[*at as usize]);
        assert!(index < 64);
        *at += 1;
        value += (index % 32) * place;
        if index < 32 {
            break;
        }
        place *= 32;
    }
    value
}

pub(crate) fn check_table(data: &str, cp: [u32; 16], off: [u16; 16], ranges: u64, count: u64) {
    let mut at: u64 = 0;
    let mut prev: u64 = 0;
    let mut slot: u64 = 0;
    let mut total: u64 = 0;
    let mut probes: Vec<u32> = vec![0, 0xd7ff, 0xe000, 0x10ffff];
    let mut members: Vec<bool> = vec![false; 0x110000];
    for i in 0..ranges {
        if i == slot * ranges / 16 {
            assert_eq!(cp[slot as usize] as u64, prev);
            assert_eq!(off[slot as usize] as u64, at);
            probes.push(cp[slot as usize]);
            slot += 1;
        }
        let lo = prev + table_number(data, &mut at);
        let hi = lo + table_number(data, &mut at);
        if i > 0 {
            assert!(lo > prev);
        }
        assert!(hi < 0x110000);
        assert!((hi < 0xd800 || lo > 0xdfff));
        for j in lo..(hi + 1) {
            members[j as usize] = true;
        }
        if lo > 0 {
            probes.push((lo - 1) as u32);
        }
        probes.push(lo as u32);
        probes.push(hi as u32);
        if hi + 1 < 0x110000 {
            probes.push((hi + 1) as u32);
        }
        total += hi - lo + 1;
        prev = hi + 1;
    }
    assert_eq!(at, data.len() as u64);
    assert_eq!(slot, 16);
    assert_eq!(total, count);
    for i in 0u64..256 {
        probes.push(i as u32);
    }
    let lower = data == FZ_UCD_LOWERCASE;
    let upper = data == FZ_UCD_UPPERCASE;
    for &probe in probes.iter() {
        let expected = members[probe as u64 as usize];
        assert!(fz_ucd_contains(data, cp, off, probe) == expected);
        if lower {
            assert!(is_lower_unit(probe) == expected);
        } else if upper {
            assert!(is_upper_unit(probe) == expected);
        } else {
            assert!(is_alnum_unit(probe) == expected);
        }
    }
}

#[test]
fn unicode_18_tables_preserve_ranges_checkpoints_and_membership_at_both_edges() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::unicode_version(), "18.0.0");
        assert_eq!(FZ_UCD_LOWERCASE.len() as u64, 1460);
        assert_eq!(FZ_UCD_UPPERCASE.len() as u64, 1415);
        assert_eq!(FZ_UCD_ALNUM.len() as u64, 1883);
        assert_eq!(
            rt::hash::fnv1a(FZ_UCD_LOWERCASE.as_bytes()),
            0x407a1527ced825ca
        );
        assert_eq!(
            rt::hash::fnv1a(FZ_UCD_UPPERCASE.as_bytes()),
            0x02c210b3162cad67
        );
        assert_eq!(rt::hash::fnv1a(FZ_UCD_ALNUM.as_bytes()), 0xd897523aeb873629);
        check_table(
            FZ_UCD_LOWERCASE,
            FZ_UCD_LOWER_CHK_CP,
            FZ_UCD_LOWER_CHK_OFF,
            696,
            2740,
        );
        check_table(
            FZ_UCD_UPPERCASE,
            FZ_UCD_UPPER_CHK_CP,
            FZ_UCD_UPPER_CHK_OFF,
            678,
            2026,
        );
        check_table(
            FZ_UCD_ALNUM,
            FZ_UCD_ALNUM_CHK_CP,
            FZ_UCD_ALNUM_CHK_OFF,
            789,
            160419,
        );
        Ok(())
    });
}

pub(crate) fn greek_title(u: u32) -> bool {
    let code = u as u64;
    between(code, 0x1f88, 0x1f8f)
        || between(code, 0x1f98, 0x1f9f)
        || between(code, 0x1fa8, 0x1faf)
        || u == 0x1fbc
        || u == 0x1fcc
        || u == 0x1ffc
}

#[test]
fn simple_mappings_agree_with_case_properties_and_inverse_fold_membership() {
    rt::testing::check(|| {
        // Mark both endpoints of each non-identity fold, including inverse-only targets.
        let mut targets: Vec<bool> = vec![false; 0x110000];
        for i in 0u64..0x110000 {
            if between(i, 0xd800, 0xdfff) {
                continue;
            }
            let fc = rt::text::fold_char(rt::text::Char(i as u32)) as u64;
            if fc != i {
                targets[fc as usize] = true;
                targets[i as usize] = true;
            }
        }
        assert!(targets[0xdf]);
        let mut bytes: Vec<u8> = Vec::with_capacity(4);
        let mut scanned: u64 = 0;
        for i in 0u64..0x110000 {
            if between(i, 0xd800, 0xdfff) {
                continue;
            }
            let u = i as u32;
            let c = rt::text::Char(u);
            let lower = rt::text::lower_char(c);
            let upper = rt::text::upper_char(c);
            if lower != u || upper != u {
                assert!(is_lower_unit(u) == (lower == u));
                let capital = !(upper != u || greek_title(u));
                assert!(is_upper_unit(u) == capital);
            }
            if i < 128 {
                continue;
            }
            scanned += 1;
            if targets[i as usize] || lower != u || upper != u || fz_is_inverse_only_fold_target(u)
            {
                bytes.clear();
                rt::vec_::push_scalar(&mut bytes, u);
                let got = non_ascii_folds(&bytes, 0);
                if got != targets[i as usize] {
                    assert!(got == targets[i as usize]);
                }
            }
        }
        assert_eq!(scanned, 0x110000 - 0x800 - 128);
        Ok(())
    });
}

#[test]
fn fold_probes_distinguish_inverse_targets_unmapped_letters_and_bad_offsets() {
    rt::testing::check(|| {
        for &s in ["", "S", "İ", "ı", "日", "🦀"].iter() {
            assert!(!non_ascii_folds(s.as_bytes(), 0));
        }
        for &s in ["ß", "ſ", "\u{212a}", "é", "ΐ", "ΰ", "ﬆ"].iter() {
            assert!(non_ascii_folds(s.as_bytes(), 0));
            assert!(non_ascii_folds(rt::text(&[&"x", &s]).as_bytes(), 1));
            assert!(!non_ascii_folds(s.as_bytes(), 1));
            assert!(!non_ascii_folds(s.as_bytes(), 99));
        }
        assert!(!non_ascii_folds(b"abc", 3));
        assert!(!non_ascii_folds(&[0xc3], 0));
        Ok(())
    });
}

#[test]
fn alphanumeric_boundaries_include_uncased_letters_and_numbers_but_exclude_raw_bytes() {
    rt::testing::check(|| {
        let letters: [u32; 25] = [
            48, 65, 122, 0xaa, 0xb2, 0xba, 0xdf, 0xe9, 0x295, 0x3b1, 0x416, 0x660, 0x915, 0x1f88,
            0x2165, 0x3042, 0x65e5, 0x10400, 0x16ebb, 0x1df1f, 0x1d7ce, 0x20000, 0x1df40, 0x3d000,
            0x3fc3f,
        ];
        let others: [u32; 22] = [
            0,
            9,
            32,
            45,
            47,
            58,
            95,
            0xa0,
            0xd7,
            0x301,
            0x200d,
            0x2019,
            0x3001,
            0x345,
            0x24b6,
            0x24d0,
            0x3fc40,
            0xfe0f,
            0x1f980,
            0x10ffff,
            RAW_BYTE_TAG | 65,
            RAW_BYTE_TAG | 255,
        ];
        for &c in letters.iter() {
            assert!(is_alnum_unit(c));
        }
        for &c in others.iter() {
            assert!(!is_alnum_unit(c));
        }
        assert!(!is_lower_unit(0x295));
        assert!(is_lower_unit(0x1df1f));
        assert!(!is_upper_unit(0x295));
        assert!(!is_upper_unit(0x1df1f));
        assert!(!is_upper_unit(0x1f88));
        Ok(())
    });
}

#[test]
fn newer_uppercase_needles_stay_sensitive_while_lowercase_prefixes_earn_camel_bonus() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let pairs: [[u32; 2]; 3] = [[0x16ea0, 0x16ebb], [0xa7ce, 0xa7cf], [0x1df40, 0x1df41]];
        for &pair in pairs.iter() {
            let needle = rt::text::from_scalar(pair[0]);
            let line = rt::text::from_scalar(pair[1]);
            assert!(matches!(
                m.score_only(needle.as_bytes(), line.as_bytes()),
                None
            ));
        }
        let mut sensitive = Matcher::new(CaseMode::Sensitive);
        let prefix = rt::text::from_scalar(0x16ebb);
        assert!(matches!(
            sensitive.score_only(b"B", rt::text(&[&prefix, &"B"]).as_bytes()),
            Some(25)
        ));
        Ok(())
    });
}
