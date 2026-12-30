//! `pkg/git/config/lex_tests.blood`.
use super::*;

pub(crate) fn item_error_at(data: &[u8], start: u64) -> Option<u64> {
    let mut at = start;
    match 'try_1: {
        let _ = match next_item(data, &mut at) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at: pos }) => Some(pos),
    }
}

pub(crate) fn value_error_at(data: &[u8]) -> Option<u64> {
    let mut at: u64 = 0;
    let mut out: Vec<u8> = Vec::new();
    match 'try_2: {
        match scan_value_into(data, &mut at, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at: pos }) => Some(pos),
    }
}

pub(crate) fn skip_error_at(data: &[u8]) -> Option<u64> {
    let mut at: u64 = 0;
    match 'try_3: {
        match skip_value(data, &mut at) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at: pos }) => Some(pos),
    }
}

pub(crate) fn skip_no_alloc(data: &[u8], at: &mut u64) -> Result<(), Malformed> {
    let _budget = AllocBudget::new(0);
    skip_value(data, at)
}

pub(crate) fn with_nul(text: &str) -> Vec<u8> {
    let mut raw = text.as_bytes().to_vec();
    for i in 0..raw.len() as u64 {
        if raw[i as usize] == b'@' {
            raw[i as usize] = 0;
        }
    }
    raw
}

#[test]
fn next_item_strips_a_utf_8_bom_only_at_offset_zero() {
    rt::testing::check(|| {
        let bom_only: &[u8] = &[0xEF, 0xBB, 0xBF];
        let mut at: u64 = 0;
        assert!(matches!(next_item(bom_only, &mut at)?, None));
        assert_eq!(at, 3);
        let data: &[u8] = &[0xEF, 0xBB, 0xBF, b'[', b'a', b']'];
        at = 0;
        assert!(
            next_item(data, &mut at)?
                == (Some(Item::Section(Section {
                    from: 4,
                    to: 5,
                    has_subsection: false
                })))
        );
        assert_eq!(at, 6);
        let double_bom: &[u8] = &[0xEF, 0xBB, 0xBF, 0xEF, 0xBB, 0xBF, b'[', b'a', b']'];
        assert!(item_error_at(double_bom, 0) == Some(3));
        let after_nl: &[u8] = &[b'\n', 0xEF, 0xBB, 0xBF, b'[', b'a', b']'];
        assert!(item_error_at(after_nl, 0) == Some(1));
        assert!(item_error_at(after_nl, 1) == Some(1));
        Ok(())
    });
}

#[test]
fn next_item_lexes_sections_subsections_inline_items_comments_and_bare_keys() {
    rt::testing::check(|| {
        let data = " \r\t# c1\n; c2\r\n[a][core] k-1 = v\n[core.sub]\n"
            .as_bytes()
            .to_vec();
        let mut at: u64 = 0;
        assert!(
            next_item(&data, &mut at)?
                == (Some(Item::Section(Section {
                    from: 15,
                    to: 16,
                    has_subsection: false
                })))
        );
        assert!(
            next_item(&data, &mut at)?
                == (Some(Item::Section(Section {
                    from: 18,
                    to: 22,
                    has_subsection: false
                })))
        );
        assert!(next_item(&data, &mut at)? == (Some(Item::Key { from: 24, to: 27 })));
        assert_eq!(data[(at - 1) as usize], b'=');
        skip_no_alloc(&data, &mut at)?;
        assert!(
            next_item(&data, &mut at)?
                == (Some(Item::Section(Section {
                    from: 33,
                    to: 37,
                    has_subsection: true
                })))
        );
        assert!(matches!(next_item(&data, &mut at)?, None));
        let quoted = "[rem\r\"a\\\"b\\\\c\\x]d\"]\n[.sub]\nb1 \t\nb2\r\nb3"
            .as_bytes()
            .to_vec();
        at = 0;
        assert!(
            next_item(&quoted, &mut at)?
                == (Some(Item::Section(Section {
                    from: 1,
                    to: 4,
                    has_subsection: true
                })))
        );
        assert!(
            next_item(&quoted, &mut at)?
                == (Some(Item::Section(Section {
                    from: 21,
                    to: 21,
                    has_subsection: true
                })))
        );
        assert!(next_item(&quoted, &mut at)? == (Some(Item::BareKey { from: 27, to: 29 })));
        assert!(next_item(&quoted, &mut at)? == (Some(Item::BareKey { from: 32, to: 34 })));
        assert!(next_item(&quoted, &mut at)? == (Some(Item::BareKey { from: 36, to: 38 })));
        assert!(matches!(next_item(&quoted, &mut at)?, None));
        assert!(matches!(next_item(&quoted, &mut at)?, None));
        Ok(())
    });
}

#[test]
fn scan_value_into_replaces_out_and_matches_skip_value_across_escapes_and_continuations() {
    rt::testing::check(|| {
        let mut out = "stale".as_bytes().to_vec();
        let mut at: u64 = 0;
        scan_value_into(b"   # empty\n", &mut at, &mut out)?;
        assert!(out.is_empty());
        assert_eq!(at, 11);
        let cases: [(Str, Vec<u8>); 9] = [
            (
                Str::lit("  \"a\\\\b\\\"c\\nd\\te\\bf\"  ; note\n"),
                vec![
                    b'a', b'\\', b'b', b'"', b'c', b'\n', b'd', b'\t', b'e', 0x08, b'f',
                ],
            ),
            (Str::lit(" sha\\\n256 \n"), "sha256".as_bytes().to_vec()),
            (Str::lit(" sha\\\r\n256\r\n"), "sha256".as_bytes().to_vec()),
            (
                Str::lit(" \rhi\rthere\r \n"),
                "hi\rthere".as_bytes().to_vec(),
            ),
            (
                Str::lit(" \"\rhi\r\" # keep\n"),
                "\rhi\r".as_bytes().to_vec(),
            ),
            (Str::lit(" \"a#b;c\" ; cmt"), "a#b;c".as_bytes().to_vec()),
            (Str::lit(" \"\"  x\n"), "x".as_bytes().to_vec()),
            (Str::lit(" \" \" \"\"\n"), "  ".as_bytes().to_vec()),
            (Str::lit(" x \\"), "x ".as_bytes().to_vec()),
        ];
        for (raw, want) in cases.iter() {
            let mut scan_at: u64 = 0;
            let mut skip_at: u64 = 0;
            out = "old".as_bytes().to_vec();
            scan_value_into(raw.as_bytes(), &mut scan_at, &mut out)?;
            skip_no_alloc(raw.as_bytes(), &mut skip_at)?;
            assert!(out == *want);
            assert_eq!(scan_at, raw.len() as u64);
            assert_eq!(skip_at, scan_at);
        }
        let raw_bytes: &[u8] = &[b' ', 0xE9, b' ', b'\n', b'k'];
        at = 0;
        scan_value_into(raw_bytes, &mut at, &mut out)?;
        assert!(out == vec![0xE9]);
        assert_eq!(at, 4);
        Ok(())
    });
}

#[test]
fn next_item_and_value_scanners_report_exact_malformed_offsets() {
    rt::testing::check(|| {
        let bad_items: [(Str, u64); 13] = [
            (Str::lit("[]\n"), 1),
            (Str::lit("[ \"x\"]\n"), 1),
            (Str::lit("[core"), 5),
            (Str::lit("[core\n"), 5),
            (Str::lit("[core\"a\"]\n"), 5),
            (Str::lit("[core \"a\" ]\n"), 9),
            (Str::lit("[core \"a\nb\"]\n"), 8),
            (Str::lit("[core \"a\\\nb\"]\n"), 9),
            (Str::lit("[core \"a"), 8),
            (Str::lit("[core\r]\n"), 6),
            (Str::lit("1a = b\n"), 0),
            (Str::lit("k # cmt\n"), 2),
            (Str::lit("k\r= 1\n"), 1),
        ];
        for (raw, want_at) in bad_items.iter() {
            assert!(item_error_at(raw.as_bytes(), 0) == Some(*want_at));
        }
        let nul_items: [(Str, u64); 5] = [
            (Str::lit("@"), 0),
            (Str::lit("# a@b\n"), 3),
            (Str::lit("[a@]\n"), 2),
            (Str::lit("[a \"b@c\"]\n"), 5),
            (Str::lit("[a \"b\\@c\"]\n"), 6),
        ];
        for (raw, want_at) in nul_items.iter() {
            assert!(item_error_at(&with_nul(raw), 0) == Some(*want_at));
        }
        let bad_vals: [(Str, u64); 7] = [
            (Str::lit("\"abc\n"), 4),
            (Str::lit("\"abc\r\n"), 4),
            (Str::lit("\"abc"), 4),
            (Str::lit("\"abc\\"), 5),
            (Str::lit("a\\q\n"), 2),
            (Str::lit("a\\ \n"), 2),
            (Str::lit("a\\\r x\n"), 2),
        ];
        for (raw, want_at) in bad_vals.iter() {
            assert!(value_error_at(raw.as_bytes()) == Some(*want_at));
            assert!(skip_error_at(raw.as_bytes()) == Some(*want_at));
        }
        for (raw, want_at) in [
            (Str::lit("x@\n"), 1u64),
            (Str::lit("x # @\n"), 4u64),
            (Str::lit("x\\@\n"), 2u64),
        ]
        .iter()
        {
            let buf = with_nul(raw);
            assert!(value_error_at(&buf) == Some(*want_at));
            assert!(skip_error_at(&buf) == Some(*want_at));
        }
        Ok(())
    });
}
