//! `apps/bwc/bwc_tests.blood`.
use crate::*;

pub(crate) fn raw_words(words: &Vec<Str>) -> Vec<Bytes> {
    let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        let mut b: Bytes = Bytes::with_capacity(w.len());
        rt::push_bytes(&mut b, w.as_bytes());
        raw.push(b);
    }
    raw
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Options, Fault> {
    parse_raw_words(&raw_words(words))
}

pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
    exec_raw_words(&raw_words(words))
}

pub fn all_wants() -> Wants {
    Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: true,
        max_line: true,
    }
}

pub fn bytes_only() -> Wants {
    Wants {
        lines: false,
        words: false,
        bytes: true,
        chars: false,
        max_line: false,
    }
}

pub fn counts_of(text: &str, w: Wants, enc: Encoding) -> Counts {
    let mut c: Counts = Counts::new(enc);
    let d: Vec<u8> = text.as_bytes().to_vec();
    scan(&mut c, &d, w);
    finish(&mut c, w)
}

/// The counts of `text` fed in `size`-byte pieces, the way `count_source` feeds a file.
pub fn chunked(text: &str, size: u64, w: Wants, enc: Encoding) -> Counts {
    let mut c: Counts = Counts::new(enc);
    let owned: Vec<u8> = text.as_bytes().to_vec();
    let d = &owned[..];
    let mut at: u64 = 0;
    loop {
        if at == d.len() as u64 {
            break;
        }
        let end: u64 = if d.len() as u64 - at < size {
            d.len() as u64
        } else {
            at + size
        };
        scan(&mut c, &d[at as usize..end as usize], w);
        at = end;
    }
    finish(&mut c, w)
}

#[test]
fn empty_input_counts_nothing() {
    rt::testing::check(|| {
        let c: Counts = counts_of("", all_wants(), Encoding::Utf8);
        assert!(c.lines == 0 && c.words == 0 && c.bytes == 0 && c.chars == 0 && c.max_line == 0);
        Ok(())
    });
}

#[test]
fn a_line_without_its_newline_still_counts_its_word_bytes_and_width() {
    rt::testing::check(|| {
        let c: Counts = counts_of("abc", all_wants(), Encoding::Utf8);
        assert_eq!(c.lines, 0);
        assert_eq!(c.words, 1);
        assert_eq!(c.bytes, 3);
        assert_eq!(c.chars, 3);
        assert_eq!(c.max_line, 3);
        Ok(())
    });
}

#[test]
fn crlf_ends_a_line_and_adds_no_width() {
    rt::testing::check(|| {
        let c: Counts = counts_of("a\r\nb\r\n", all_wants(), Encoding::Utf8);
        assert_eq!(c.lines, 2);
        assert_eq!(c.words, 2);
        assert_eq!(c.bytes, 6);
        assert_eq!(c.chars, 6);
        assert_eq!(c.max_line, 1);
        Ok(())
    });
}

#[test]
fn tabs_advance_to_the_next_eight_vertical_tab_and_form_feed_add_no_width() {
    rt::testing::check(|| {
        let tab: Counts = counts_of("a\tb\n", all_wants(), Encoding::Utf8);
        assert_eq!(tab.max_line, 9);
        let mut vt: Str = Str::lit("a");
        rt::text::push_byte(&mut vt, 11);
        vt.push_str("b");
        rt::text::push_byte(&mut vt, 12);
        vt.push_str("c\n");
        let broke: Counts = counts_of(&vt, all_wants(), Encoding::Utf8);
        assert_eq!(broke.words, 3);
        assert_eq!(broke.max_line, 2);
        Ok(())
    });
}

#[test]
fn utf_8_counts_scalars_not_bytes_and_measures_their_display_width() {
    rt::testing::check(|| {
        let accent: Counts = counts_of("é\n", all_wants(), Encoding::Utf8);
        assert_eq!(accent.bytes, 3);
        assert_eq!(accent.chars, 2);
        assert_eq!(accent.max_line, 1);
        let cjk: Counts = counts_of("日本語\n", all_wants(), Encoding::Utf8);
        assert_eq!(cjk.bytes, 10);
        assert_eq!(cjk.chars, 4);
        assert_eq!(cjk.max_line, 6);
        Ok(())
    });
}

#[test]
fn every_count_survives_a_chunk_boundary() {
    rt::testing::check(|| {
        let text: Str = Str::lit("ab é\nworld\n");
        let one: Counts = counts_of(&text, all_wants(), Encoding::Utf8);
        for &size in [1u64, 2, 3, 4, 5, 7, 64].iter() {
            let got: Counts = chunked(&text, size, all_wants(), Encoding::Utf8);
            assert_eq!(got.lines, one.lines);
            assert_eq!(got.words, one.words);
            assert_eq!(got.bytes, one.bytes);
            assert_eq!(got.chars, one.chars);
            assert_eq!(got.max_line, one.max_line);
        }
        Ok(())
    });
}

#[test]
fn a_word_split_across_chunks_is_still_one_word() {
    rt::testing::check(|| {
        let got: Counts = chunked("hello world", 3, all_wants(), Encoding::Utf8);
        assert_eq!(got.words, 2);
        Ok(())
    });
}

#[test]
fn the_vectorized_line_only_path_agrees_with_the_full_walk() {
    rt::testing::check(|| {
        let text: Str = Str::lit("one\ntwo\nthree\n");
        let fast: Counts = counts_of(
            &text,
            Wants {
                lines: true,
                words: false,
                bytes: true,
                chars: false,
                max_line: false,
            },
            Encoding::Utf8,
        );
        let full: Counts = counts_of(&text, all_wants(), Encoding::Utf8);
        assert_eq!(fast.lines, full.lines);
        assert_eq!(fast.bytes, full.bytes);
        Ok(())
    });
}

#[test]
fn a_multi_file_total_sums_counts_and_keeps_the_longest_line() {
    rt::testing::check(|| {
        let mut total: Counts = Counts::new(Encoding::Utf8);
        add(&mut total, counts_of("a b\n", all_wants(), Encoding::Utf8));
        add(&mut total, counts_of("cccc\n", all_wants(), Encoding::Utf8));
        assert_eq!(total.lines, 2);
        assert_eq!(total.words, 3);
        assert_eq!(total.bytes, 9);
        assert_eq!(total.chars, 9);
        assert_eq!(total.max_line, 4);
        Ok(())
    });
}

/// The counts of raw bytes, for input that is not UTF-8 and cannot be a `str`.
pub fn counts_bytes(d: &[u8], w: Wants, enc: Encoding) -> Counts {
    let mut c: Counts = Counts::new(enc);
    scan(&mut c, d, w);
    finish(&mut c, w)
}

/// The counts of raw bytes fed in `size`-byte pieces.
pub fn chunked_bytes(whole: &[u8], size: u64, w: Wants, enc: Encoding) -> Counts {
    let mut c: Counts = Counts::new(enc);
    let mut at: u64 = 0;
    loop {
        if at == whole.len() as u64 {
            break;
        }
        let end: u64 = if whole.len() as u64 - at < size {
            whole.len() as u64
        } else {
            at + size
        };
        scan(&mut c, &whole[at as usize..end as usize], w);
        at = end;
    }
    finish(&mut c, w)
}

#[test]
fn u_2010_u_2027_punctuation_is_one_column_wide_not_zero() {
    rt::testing::check(|| {
        let dash: Counts = counts_of(
            "\u{2014}\n\u{2013}\n\u{2019}\n",
            all_wants(),
            Encoding::Utf8,
        );
        assert_eq!(dash.max_line, 1);
        assert_eq!(dash.chars, 6);
        assert_eq!(dash.lines, 3);
        let invisible: Counts = counts_of("a\u{200b}b\u{feff}c\n", all_wants(), Encoding::Utf8);
        assert_eq!(invisible.max_line, 3);
        assert_eq!(invisible.chars, 6);
        Ok(())
    });
}

#[test]
fn a_truncated_scalar_never_leaks_into_the_next_line() {
    rt::testing::check(|| {
        let crlf_bytes: Vec<u8> = vec![0xc3, 10, 9, 10];
        let crlf: Counts = counts_bytes(&crlf_bytes, all_wants(), Encoding::Utf8);
        assert_eq!(crlf.max_line, 8);
        assert_eq!(crlf.chars, 3);
        let punct_bytes: Vec<u8> = vec![0xc3, 10, 0xe2, 0x80, 0x94, 10];
        let punct: Counts = counts_bytes(&punct_bytes, all_wants(), Encoding::Utf8);
        assert_eq!(punct.max_line, 1);
        assert_eq!(punct.chars, 3);
        assert_eq!(punct.lines, 2);
        Ok(())
    });
}

#[test]
fn invalid_utf_8_counts_the_way_wc_m_under_lc_all_c_utf_8_does() {
    rt::testing::check(|| {
        let lone_lead_bytes: Vec<u8> = vec![0xc3];
        assert_eq!(
            counts_bytes(&lone_lead_bytes, all_wants(), Encoding::Utf8).chars,
            0
        );
        let lead_ascii_bytes: Vec<u8> = vec![0xc3, 0x61];
        assert_eq!(
            counts_bytes(&lead_ascii_bytes, all_wants(), Encoding::Utf8).chars,
            1
        );
        let lead_ff_bytes: Vec<u8> = vec![0xc3, 0xff];
        assert_eq!(
            counts_bytes(&lead_ff_bytes, all_wants(), Encoding::Utf8).chars,
            0
        );
        let bad_middle_bytes: Vec<u8> = vec![0xe2, 0x28, 0xa1];
        assert_eq!(
            counts_bytes(&bad_middle_bytes, all_wants(), Encoding::Utf8).chars,
            1
        );
        let overlong_bytes: Vec<u8> = vec![0xc0, 0xaf];
        assert_eq!(
            counts_bytes(&overlong_bytes, all_wants(), Encoding::Utf8).chars,
            0
        );
        let stray_bytes: Vec<u8> = vec![0x80, 0x80];
        assert_eq!(
            counts_bytes(&stray_bytes, all_wants(), Encoding::Utf8).chars,
            0
        );
        let surrogate_bytes: Vec<u8> = vec![0xed, 0xa0, 0x80];
        assert_eq!(
            counts_bytes(&surrogate_bytes, all_wants(), Encoding::Utf8).chars,
            0
        );
        let emoji_bytes: Vec<u8> = vec![0xf0, 0x9f, 0x98, 0x80];
        let emoji: Counts = counts_bytes(&emoji_bytes, all_wants(), Encoding::Utf8);
        assert_eq!(emoji.chars, 1);
        assert_eq!(emoji.max_line, 2);
        let short_bytes: Vec<u8> = vec![0xf0, 0x9f, 0x98];
        assert_eq!(
            counts_bytes(&short_bytes, all_wants(), Encoding::Utf8).chars,
            0
        );
        let mixed_bytes: Vec<u8> = vec![0x61, 0xff, 0x62, 10];
        assert_eq!(
            counts_bytes(&mixed_bytes, all_wants(), Encoding::Utf8).chars,
            3
        );
        Ok(())
    });
}

#[test]
fn invalid_utf_8_counts_the_same_across_every_chunk_boundary() {
    rt::testing::check(|| {
        let whole: Vec<u8> = vec![0xc3, 10, 0xe2, 0x28, 0xa1, 10, 0xf0, 0x9f, 0x98, 0x80];
        let one: Counts = counts_bytes(&whole, all_wants(), Encoding::Utf8);
        for &size in [1u64, 2, 3, 5, 64].iter() {
            let got: Counts = chunked_bytes(&whole, size, all_wants(), Encoding::Utf8);
            assert_eq!(got.lines, one.lines);
            assert_eq!(got.chars, one.chars);
            assert_eq!(got.bytes, one.bytes);
            assert_eq!(got.max_line, one.max_line);
            assert_eq!(got.words, one.words);
        }
        Ok(())
    });
}

#[test]
fn words_split_on_unicode_spaces_and_invalid_bytes_word_as_gnu_wc_9_12_counts_them() {
    rt::testing::check(|| {
        let nbsp: Counts = counts_of("a\u{a0}b\n", all_wants(), Encoding::Utf8);
        assert_eq!(nbsp.words, 2);
        let ideographic: Counts = counts_of("a\u{3000}b\n", all_wants(), Encoding::Utf8);
        assert_eq!(ideographic.words, 2);
        let em: Counts = counts_of("a\u{2003}b\n", all_wants(), Encoding::Utf8);
        assert_eq!(em.words, 2);
        let joined_bytes: Vec<u8> = vec![0x61, 0xff, 0x62];
        assert_eq!(
            counts_bytes(&joined_bytes, all_wants(), Encoding::Utf8).words,
            1
        );
        // An invalid byte alone is an encoding error: no character, but still a word.
        let lone_bytes: Vec<u8> = vec![0xff];
        assert_eq!(
            counts_bytes(&lone_bytes, all_wants(), Encoding::Utf8).words,
            1
        );
        let split_bytes: Vec<u8> = vec![0x61, 0xc3, 0x62];
        assert_eq!(
            counts_bytes(&split_bytes, all_wants(), Encoding::Utf8).words,
            1
        );
        let control_bytes: Vec<u8> = vec![0x00];
        assert_eq!(
            counts_bytes(&control_bytes, all_wants(), Encoding::Utf8).words,
            1
        );
        let buried: Vec<u8> = vec![0x61, 0x01, 0x62, 0x7f];
        assert_eq!(counts_bytes(&buried, all_wants(), Encoding::Utf8).words, 1);
        let spaced: Str = Str::lit("a\u{3000}b\n");
        let whole: Counts = counts_of(&spaced, all_wants(), Encoding::Utf8);
        for &size in [1u64, 2, 3].iter() {
            assert_eq!(
                chunked(&spaced, size, all_wants(), Encoding::Utf8).words,
                whole.words
            );
        }
        Ok(())
    });
}

#[test]
fn arabic_presentation_forms_are_width_1_and_kana_cjk_combining_marks_are_width_0() {
    rt::testing::check(|| {
        for cp in 0xfec0u32..0xfefd {
            assert_eq!(char_width(cp, Encoding::Utf8), 1);
        }
        for cp in 0xfdf0u32..0xfe00 {
            assert_eq!(char_width(cp, Encoding::Utf8), 1);
        }
        assert_eq!(char_width(0x3099, Encoding::Utf8), 0);
        assert_eq!(char_width(0x309a, Encoding::Utf8), 0);
        for cp in 0x302au32..0x302e {
            assert_eq!(char_width(cp, Encoding::Utf8), 0);
        }
        assert_eq!(char_width(0xfeff, Encoding::Utf8), 0);
        // Actual wide forms remain width 2, halfwidth stays width 1.
        for cp in 0xfe10u32..0xfe1a {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
        }
        assert_eq!(char_width(0xfe30, Encoding::Utf8), 2);
        assert_eq!(char_width(0xfe6b, Encoding::Utf8), 2);
        assert_eq!(char_width(0xff01, Encoding::Utf8), 2);
        assert_eq!(char_width(0xff60, Encoding::Utf8), 2);
        assert_eq!(char_width(0xff61, Encoding::Utf8), 1);
        let arabic: Counts = counts_of("\u{fec0}\u{fefc}\u{fdf2}\n", all_wants(), Encoding::Utf8);
        assert_eq!(arabic.max_line, 3);
        // Hiragana KA (width 2) + combining voiced mark U+3099 (width 0) = width 2.
        let kana: Counts = counts_of("\u{304b}\u{3099}\n", all_wants(), Encoding::Utf8);
        assert_eq!(kana.chars, 3);
        assert_eq!(kana.max_line, 2);
        Ok(())
    });
}

#[test]
fn combining_marks_and_unicode_12_15_emoji_measure_the_width_a_terminal_gives_them() {
    rt::testing::check(|| {
        // Devanagari KA + vowel sign U, Hebrew ALEF + sheva, Arabic BEH + fathatan, all width 0
        // combining marks over a width-1 base, and three emoji that are two columns wide.
        for &cp in [0x0941u32, 0x05b0u32, 0x064bu32].iter() {
            assert_eq!(char_width(cp, Encoding::Utf8), 0);
        }
        for &cp in [0x2728u32, 0x26a1u32, 0x1fa84u32].iter() {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
        }
        let deva: Counts = counts_of("\u{0915}\u{0941}\n", all_wants(), Encoding::Utf8);
        assert!(deva.chars == 3 && deva.max_line == 1);
        let hebrew: Counts = counts_of("\u{05d0}\u{05b0}\n", all_wants(), Encoding::Utf8);
        assert!(hebrew.chars == 3 && hebrew.max_line == 1);
        let arabic: Counts = counts_of("\u{0628}\u{064b}\n", all_wants(), Encoding::Utf8);
        assert!(arabic.chars == 3 && arabic.max_line == 1);
        let sparkles: Counts =
            counts_of("\u{2728}\u{26a1}\u{1fa84}\n", all_wants(), Encoding::Utf8);
        assert!(sparkles.chars == 4 && sparkles.max_line == 6);
        // The same bytes in the single-byte locale are no characters and no columns.
        let raw: Vec<u8> = "\u{2728}\n".as_bytes().to_vec();
        let c: Counts = counts_bytes(&raw, all_wants(), Encoding::Single);
        assert!(c.chars == 4 && c.max_line == 0);
        Ok(())
    });
}

#[test]
fn the_width_of_every_scalar_matches_glibc_wcwidth_s_own_table() {
    rt::testing::check(|| {
        // The scalars where the Unicode 18 emoji data and glibc's wcwidth disagree, and the single
        // East Asian wide range and zero-wide medial that go the other way.
        for &cp in [
            0x2630u32, 0x2637u32, 0x268au32, 0x268fu32, 0x1d300u32, 0x1d356u32, 0x1d360u32,
            0x1d376u32, 0x1f1e6u32, 0x1f1ffu32,
        ]
        .iter()
        {
            assert_eq!(char_width(cp, Encoding::Utf8), 1);
        }
        for cp in 0x3248u32..0x3250 {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
        }
        assert_eq!(char_width(0x1171e, Encoding::Utf8), 0);
        // A flag is a pair of one-column regional indicators, so it is two columns wide.
        let flag: Counts = counts_of(
            "🇺🇸
",
            all_wants(),
            Encoding::Utf8,
        );
        assert_eq!(flag.max_line, 2);
        assert_eq!(flag.chars, 3);
        Ok(())
    });
}

#[test]
fn u_2060_word_joiner_separates_words_as_gnu_wc_9_12_counts_it() {
    rt::testing::check(|| {
        let joiner: Counts = counts_of("a\u{2060}b\n", all_wants(), Encoding::Utf8);
        assert_eq!(joiner.words, 2);
        assert_eq!(joiner.chars, 4);
        assert_eq!(joiner.max_line, 2);
        // The other non-breaking separators GNU treats as spaces stay separators.
        for &cp in [0x00a0u32, 0x2007u32, 0x202fu32].iter() {
            assert!(is_word_space(cp));
        }
        // Zero-width space is printable neither as a space nor as a word.
        assert!(!is_word_space(0x200b));
        Ok(())
    });
}

#[test]
fn the_single_byte_locale_counts_bytes_splits_on_c_spaces_and_gives_high_bytes_no_width() {
    rt::testing::check(|| {
        let chars: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let text: Str = Str::lit("café\n");
        let bytes: Vec<u8> = text.as_bytes().to_vec();
        let utf: Counts = counts_bytes(&bytes, all_wants(), Encoding::Utf8);
        let raw: Counts = counts_bytes(&bytes, all_wants(), Encoding::Single);
        assert!(utf.chars == 5 && utf.max_line == 4);
        // Six bytes are six characters; the two UTF-8 bytes of é have no width.
        assert!(raw.chars == 6 && raw.bytes == 6);
        assert_eq!(raw.max_line, 3);
        assert_eq!(raw.words, 1);
        assert_eq!(counts_bytes(&bytes, chars, Encoding::Single).chars, 6);
        // ASCII space, tab, CR, LF, VT and FF split words; every other byte joins or is ignored.
        for &b in [9u8, 10u8, 11u8, 12u8, 13u8, 32u8].iter() {
            let pair: Vec<u8> = vec![0x61, b, 0x62];
            let words: u64 = if b >= b'\t' && b <= b'\r' || b == b' ' {
                2
            } else {
                1
            };
            assert_eq!(
                counts_bytes(
                    &pair,
                    Wants {
                        lines: false,
                        words: true,
                        bytes: false,
                        chars: false,
                        max_line: false
                    },
                    Encoding::Single
                )
                .words,
                words
            );
        }
        // A control byte is neither a word character nor a separate word.
        let buried: Vec<u8> = vec![0x61, 0x01, 0x62, 0x7f];
        assert_eq!(
            counts_bytes(&buried, all_wants(), Encoding::Single).words,
            1
        );
        // A tab still advances to the next eight-column stop.
        let tabbed: Vec<u8> = vec![0x61, 9, 0x62, 10];
        assert_eq!(
            counts_bytes(&tabbed, all_wants(), Encoding::Single).max_line,
            9
        );
        Ok(())
    });
}

#[test]
fn the_single_byte_locale_words_every_byte_but_white_space_as_gnu_wc_9_12_under_lc_all_c() {
    rt::testing::check(|| {
        let words: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        // A byte is a word unless it is ASCII white space or the non-breaking U+00A0 byte: a high
        // byte, a C0 control, NUL and DEL all open or join a word.
        assert_eq!(
            counts_bytes(b"\xc3\xa9\n", words, Encoding::Single).words,
            1
        );
        assert_eq!(counts_bytes(b"\xff", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"\xff \xff", words, Encoding::Single).words, 2);
        assert_eq!(counts_bytes(b"a\xffb", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"\x80", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"\xc2\x85", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"a\x01b", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"\x01", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"\x00", words, Encoding::Single).words, 1);
        assert_eq!(counts_bytes(b"\x7f ", words, Encoding::Single).words, 1);
        // VT splits like the other ASCII spaces.
        assert_eq!(counts_bytes(b"a\x0bb", words, Encoding::Single).words, 2);
        // U+00A0's byte is white space even though its UTF-8 encoding spans two bytes.
        assert_eq!(counts_bytes(b"\xa0", words, Encoding::Single).words, 0);
        assert_eq!(counts_bytes(b"a\xa0b", words, Encoding::Single).words, 2);
        // Printable ASCII words, and the bytes of a CJK scalar are one word a space splits.
        assert_eq!(counts_bytes(b"one two\n", words, Encoding::Single).words, 2);
        assert_eq!(
            counts_bytes(b"\xe8\xa1\x80 \xe6\xb6\xb2\n", words, Encoding::Single).words,
            2
        );
        Ok(())
    });
}

#[test]
fn single_byte_words_across_a_64_byte_block_word_every_high_byte_run() {
    rt::testing::check(|| {
        // One full vector block, so both SIMD word paths take it: twenty high bytes, a space, twenty
        // more, a space, then `x` and a high-byte tail. Each high-byte run is a word of its own, and
        // only `x` has width.
        let mut block: Vec<u8> = Vec::with_capacity(64);
        for _i in 0..20u64 {
            block.push(0xff);
        }
        block.push(32);
        for _i in 0..20u64 {
            block.push(0xff);
        }
        block.push(32);
        block.push(120);
        for _i in 0..21u64 {
            block.push(0xff);
        }
        assert_eq!(block.len() as u64, 64);
        let words: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        assert_eq!(counts_bytes(&block, words, Encoding::Single).words, 3);
        // `-wL` takes the other vector path and must agree on the three words and the one-column `x`.
        let wl: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let c: Counts = counts_bytes(&block, wl, Encoding::Single);
        assert!(c.words == 3 && c.max_line == 3);
        Ok(())
    });
}

#[test]
fn locale_names_default_to_posix_c_single_byte_unless_an_explicit_utf_8_codeset_is_named() {
    rt::testing::check(|| {
        assert!(matches!(locale_encoding("C"), Encoding::Single));
        assert!(matches!(locale_encoding("POSIX"), Encoding::Single));
        assert!(matches!(locale_encoding("C.UTF-8"), Encoding::Utf8));
        assert!(matches!(locale_encoding("C.utf8"), Encoding::Utf8));
        assert!(matches!(locale_encoding("en_US.UTF-8"), Encoding::Utf8));
        assert!(matches!(
            locale_encoding("en_US.utf-8@euro"),
            Encoding::Utf8
        ));
        assert!(matches!(
            locale_encoding("en_US.ISO-8859-1"),
            Encoding::Single
        ));
        assert!(matches!(locale_encoding("en_US"), Encoding::Single));
        assert!(matches!(locale_encoding("de_DE"), Encoding::Single));
        assert!(matches!(
            locale_encoding("not_a_real_locale"),
            Encoding::Single
        ));
        assert!(matches!(locale_encoding("UTF-8"), Encoding::Single));
        assert!(matches!(locale_encoding(""), Encoding::Single));
        assert!("utf-8".eq_ignore_ascii_case("UTF-8") && !"UTF-8".eq_ignore_ascii_case("UTF-16"));
        Ok(())
    });
}

#[test]
fn a_byte_only_count_is_stat_sized_only_when_no_walk_is_needed() {
    rt::testing::check(|| {
        let chars: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let both: Wants = Wants {
            lines: false,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        };
        let lines: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false,
        };
        assert!(
            stat_sized(bytes_only(), Encoding::Utf8) && stat_sized(bytes_only(), Encoding::Single)
        );
        assert!(stat_sized(chars, Encoding::Single) && !stat_sized(chars, Encoding::Utf8));
        assert!(stat_sized(both, Encoding::Single) && !stat_sized(both, Encoding::Utf8));
        assert!(!stat_sized(lines, Encoding::Single));
        assert!(!stat_sized(all_wants(), Encoding::Utf8));
        Ok(())
    });
}

#[test]
fn a_byte_only_stdin_count_trusts_a_stat_only_when_the_descriptor_seeks_to_its_end() {
    rt::testing::check(|| {
        let chars: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let sized: Sized = Sized {
            statted: true,
            regular: true,
            len: 67108864,
            rest: 12345,
        };
        {
            let _layer_20 = rt::sys::SystemFs::provide();
            let _layer_21 = rt::sys::stdio::Null::provide();

            // The stat alone does not answer: fd 0 here is no seekable full-size regular file, so the
            // bytes are read (std.sys.Stdio.Null answers end of file, so nothing counts).
            assert_eq!(
                count_source(&Source::Stdin, bytes_only(), Encoding::Utf8, sized)?.bytes,
                0
            );
            assert_eq!(
                count_source(&Source::Stdin, chars, Encoding::Single, sized)?.chars,
                0
            );
            // -m under UTF-8 must read too.
            assert_eq!(
                count_source(&Source::Stdin, chars, Encoding::Utf8, sized)?.chars,
                0
            );
            // A pipe is not sized, so the count reads instead of trusting a size.
            assert_eq!(
                count_source(
                    &Source::Stdin,
                    bytes_only(),
                    Encoding::Utf8,
                    Sized::missing()
                )?
                .bytes,
                0
            );
            // An empty regular file has no rest to answer from, so it reads (and stays zero).
            let empty: Sized = Sized {
                statted: true,
                regular: true,
                len: 0,
                rest: 0,
            };
            assert_eq!(
                count_source(&Source::Stdin, bytes_only(), Encoding::Utf8, empty)?.bytes,
                0
            );
            Ok(())
        }
    });
}

/// The `O(1)` stdin count: the size comes from seeking to the end, and the seek leaves the
/// descriptor there, so `(bwc -c; cat) < file` hands `cat` nothing.
#[test]
fn seeking_a_regular_file_to_its_end_answers_its_remaining_bytes_and_consumes_them() {
    rt::testing::check(|| {
        {
            let _layer_22 = rt::sys::SystemFs::provide();
            let _layer_23 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-seek")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let p: Str = rt::text(&[&dir, &"/ten"]);
            rt::sys::fs::write(&p.clone(), &"0123456789".as_bytes().to_vec())?;
            let opened = rt::sys::fs::open(&p, OpenHow::Read)?;
            let raw: i32 = rt::os::into_raw(opened);
            let fd: Fd = rt::os::from_raw(raw);
            let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
            assert!(matches!(raw_size_holds(raw), Some(10)));
            assert!(matches!(rest_to_end(raw), Some(10)));
            // The same descriptor is at end of file now: a second operand answers zero, not ten.
            assert!(matches!(rest_to_end(raw), Some(0)));
            let mut buf: Bytes = Bytes::with_capacity(64);
            assert_eq!(rt::sys::fs::read_some(fd, &mut buf)?, 0);
            Ok(())
        }
    });
}

/// A Linux kernfs attribute reports `st_size` 4096 with no block behind it while reading two
/// bytes: the byte-only shortcut must not take it at its word.
#[test]
fn a_size_with_no_block_behind_it_is_read_not_trusted() {
    rt::testing::check(|| {
        {
            let _layer_24 = rt::sys::SystemFs::provide();
            let _layer_25 = rt::sys::stdio::Null::provide();

            if !cfg!(target_os = "linux") {
                return Ok(());
            }
            let p: Str = Str::lit("/sys/kernel/fscaps");
            let known: Sized = probe_path(p.clone().as_bytes());
            if !known.statted || !known.regular || known.len == 0 {
                return Ok(());
            }
            // Reading is the ground truth: this call is given no stat, so it must read.
            let read_bytes: u64 = count_source(
                &Source::File(rt::OsPath::from_str(&p)),
                bytes_only(),
                Encoding::Utf8,
                Sized::missing(),
            )?
            .bytes;
            assert!(known.len != read_bytes);
            assert!(known.len == 4096 && known.rest > 0 && read_bytes > 0);
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&p)),
                    bytes_only(),
                    Encoding::Utf8,
                    known
                )?
                .bytes,
                read_bytes
            );
            Ok(())
        }
    });
}

#[test]
fn gnu_s_print_width_comes_from_the_inputs_sizes_before_reading_any_of_them() {
    rt::testing::check(|| {
        let none: Vec<Sized> = Vec::new();
        assert_eq!(number_width(&none), 1);
        let one: Vec<Sized> = vec![Sized {
            statted: true,
            regular: true,
            len: 12,
            rest: 12,
        }];
        assert_eq!(number_width(&one), 2);
        let two: Vec<Sized> = vec![
            Sized {
                statted: true,
                regular: true,
                len: 4,
                rest: 4,
            },
            Sized {
                statted: true,
                regular: true,
                len: 12582912,
                rest: 12582912,
            },
        ];
        assert_eq!(number_width(&two), 8);
        let piped: Vec<Sized> = vec![Sized {
            statted: true,
            regular: false,
            len: 0,
            rest: 0,
        }];
        assert_eq!(number_width(&piped), 7);
        // A pipe beside a small file still asks for seven columns.
        let mixed: Vec<Sized> = vec![
            Sized {
                statted: true,
                regular: true,
                len: 4,
                rest: 4,
            },
            Sized {
                statted: true,
                regular: false,
                len: 0,
                rest: 0,
            },
        ];
        assert_eq!(number_width(&mixed), 7);
        // An input that could not be statted adds nothing, first or later.
        let missing_first: Vec<Sized> = vec![
            Sized::missing(),
            Sized {
                statted: true,
                regular: true,
                len: 12582912,
                rest: 12582912,
            },
        ];
        assert_eq!(number_width(&missing_first), 8);
        let missing_later: Vec<Sized> = vec![
            Sized {
                statted: true,
                regular: true,
                len: 4,
                rest: 4,
            },
            Sized::missing(),
        ];
        assert_eq!(number_width(&missing_later), 1);
        let all_missing: Vec<Sized> = vec![Sized::missing()];
        assert_eq!(number_width(&all_missing), 1);
        assert_eq!(column_count(Wants::standard()), 3);
        assert_eq!(column_count(bytes_only()), 1);
        Ok(())
    });
}

#[test]
fn single_column_and_lone_input_widths_print_unpadded_like_gnu() {
    rt::testing::check(|| {
        let c: Counts = counts_of("hi\n", Wants::standard(), Encoding::Utf8);
        assert_eq!(&*render(Wants::standard(), c, 1, ""), "1 1 3\n");
        assert_eq!(
            &*render(Wants::standard(), c, 7, ""),
            "      1       1       3\n"
        );
        let mut wide: Counts = c;
        wide.bytes = 12345678;
        assert_eq!(
            &*render(Wants::standard(), wide, 8, "f"),
            "       1        1 12345678 f\n"
        );
        assert_eq!(&*render(bytes_only(), c, 1, "-"), "3 -\n");
        Ok(())
    });
}

#[test]
fn render_quotes_filenames_containing_newlines_on_a_single_row_like_gnu_wc() {
    rt::testing::check(|| {
        let c: Counts = counts_of("x", bytes_only(), Encoding::Utf8);
        assert_eq!(&*render(bytes_only(), c, 1, "\n"), "1 ''$'\\n'\n");
        assert_eq!(&*render(bytes_only(), c, 1, "a\nb"), "1 'a'$'\\n''b'\n");
        assert_eq!(
            &*render(bytes_only(), c, 1, "a'\nb"),
            "1 'a'\\'''$'\\n''b'\n"
        );
        assert_eq!(&*render(bytes_only(), c, 1, "'\n"), "1 ''\\'''$'\\n'\n");
        assert_eq!(&*render(bytes_only(), c, 1, "\n'"), "1 ''$'\\n'\\'''\n");
        assert_eq!(&*render(bytes_only(), c, 1, "\n\n"), "1 ''$'\\n\\n'\n");
        assert_eq!(&*render(bytes_only(), c, 1, "a'b"), "1 a'b\n");
        assert_eq!(
            &*render(bytes_only(), c, 1, "a\nb'c"),
            "1 'a'$'\\n''b'\\''c'\n"
        );
        assert_eq!(&*render(bytes_only(), c, 1, "a\tb"), "1 a\tb\n");
        assert_eq!(&*render(bytes_only(), c, 1, " "), "1  \n");
        assert_eq!(&*render(bytes_only(), c, 1, "a b"), "1 a b\n");
        assert_eq!(&*render(bytes_only(), c, 1, "'"), "1 '\n");
        assert_eq!(
            &*render(bytes_only(), c, 1, "a\n\nb"),
            "1 'a'$'\\n\\n''b'\n"
        );
        assert_eq!(&*render(bytes_only(), c, 1, "a\n"), "1 'a'$'\\n'\n");
        assert_eq!(&*render(bytes_only(), c, 1, "\na"), "1 ''$'\\n''a'\n");
        assert_eq!(&*render(bytes_only(), c, 1, "'a\n"), "1 ''\\''a'$'\\n'\n");
        assert_eq!(
            &*render(bytes_only(), c, 1, "''\n"),
            "1 ''\\'''\\'''$'\\n'\n"
        );
        assert_eq!(
            &*render(bytes_only(), c, 1, "'\n'"),
            "1 ''\\'''$'\\n'\\'''\n"
        );
        assert_eq!(
            &*render(bytes_only(), c, 1, "\n''"),
            "1 ''$'\\n'\\'''\\'''\n"
        );
        assert_eq!(
            &*render(bytes_only(), c, 1, "a''\nb"),
            "1 'a'\\'''\\'''$'\\n''b'\n"
        );
        assert_eq!(&*render(bytes_only(), c, 1, "a\n'b"), "1 'a'$'\\n'\\''b'\n");
        assert_eq!(
            &*render(bytes_only(), c, 1, "a'\n'b"),
            "1 'a'\\'''$'\\n'\\''b'\n"
        );
        assert_eq!(
            &*render(bytes_only(), c, 1, "a\nb'"),
            "1 'a'$'\\n''b'\\'''\n"
        );
        assert_eq!(
            &*render(bytes_only(), c, 1, "'a\nb'"),
            "1 ''\\''a'$'\\n''b'\\'''\n"
        );
        Ok(())
    });
}

pub fn parse_fault(words: &Vec<Str>) -> Option<Fault> {
    match 'try_26: {
        let _ = match parse_words(words) {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(f) => Some(f),
    }
}

#[test]
fn parse_words_accepts_long_and_clustered_short_flags_and_rejects_unknown_names() {
    rt::testing::check(|| {
        let o: Options = parse_words(&vec![
            Str::lit("--lines"),
            Str::lit("--words"),
            Str::lit("--bytes"),
            Str::lit("--chars"),
            Str::lit("--max-line-length"),
        ])?;
        assert!(o.want.lines && o.want.words && o.want.bytes && o.want.chars && o.want.max_line);
        let s: Options = parse_words(&vec![Str::lit("-lwc"), Str::lit("--"), Str::lit("-file")])?;
        assert!(
            s.want.lines
                && s.want.words
                && s.want.bytes
                && !s.want.chars
                && s.inputs.len() == 1
                && s.inputs[0].path.eq_bytes(b"-file")
        );
        assert!(!s.inputs[0].stdin);
        let d: Options = parse_words(&Vec::new())?;
        assert!(d.want.lines && d.want.words && d.want.bytes && !d.want.chars && !d.want.max_line);
        assert!(matches!(
            parse_fault(&vec![Str::lit("-h")]),
            Some(Fault::Help)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--version")]),
            Some(Fault::Version)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--bogus")]),
            Some(Fault::Usage)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--lines=true")]),
            Some(Fault::Usage)
        ));
        Ok(())
    });
}

#[test]
fn parse_words_supports_v_and_distinguishes_stdin_from_literal_file() {
    rt::testing::check(|| {
        assert!(matches!(
            parse_fault(&vec![Str::lit("-V")]),
            Some(Fault::Version)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--help")]),
            Some(Fault::Help)
        ));
        let mixed: Options = parse_words(&vec![
            Str::lit("-l"),
            Str::lit("-"),
            Str::lit("a.txt"),
            Str::lit("--"),
            Str::lit("-"),
            Str::lit("-b"),
        ])?;
        assert_eq!(mixed.inputs.len() as u64, 4);
        assert!(mixed.inputs[0].path.eq_bytes(b"-") && mixed.inputs[0].stdin);
        assert!(mixed.inputs[1].path.eq_bytes(b"a.txt") && !mixed.inputs[1].stdin);
        assert!(mixed.inputs[2].path.eq_bytes(b"-") && !mixed.inputs[2].stdin);
        assert!(mixed.inputs[3].path.eq_bytes(b"-b") && !mixed.inputs[3].stdin);
        Ok(())
    });
}

#[test]
fn parse_raw_words_and_exec_raw_words_emit_shell_completions_and_reject_bad_shells() {
    rt::testing::check(|| {
        let spec: heme_cli::Spec = bwc_spec();
        for pair in [
            (Str::lit("bash"), heme_cli::Shell::Bash),
            (Str::lit("zsh"), heme_cli::Shell::Zsh),
            (Str::lit("fish"), heme_cli::Shell::Fish),
        ]
        .iter()
        {
            let name: Str = pair.0.clone();
            let shell: heme_cli::Shell = pair.1;
            assert!(
                matches!(parse_fault(&vec![Str::lit("--completions"), name.clone()]), Some(Fault::Completion(got)) if got == shell)
            );
            assert!(
                matches!(parse_fault(&vec![rt::text(&[&"--completions=", &name])]), Some(Fault::Completion(got)) if got == shell)
            );
            assert!(
                matches!(parse_fault(&vec![Str::lit("-l"), Str::lit("--completions"), name.clone()]), Some(Fault::Completion(got)) if got == shell)
            );
            let want: Str = heme_cli::complete(&spec, shell);
            assert!(!want.is_empty() && want != HELP);
            {
                let _layer_28 = rt::sys::SystemFs::provide();
                let _layer_29 = rt::sys::SystemEnv::provide();
                let _layer_30 = rt::sys::stdio::Capture::provide();

                assert_eq!(
                    exec_words(&vec![Str::lit("--completions"), name.clone()]),
                    0
                );
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want);
                rt::sys::stdio::Capture::clear_stdout();
                assert_eq!(exec_words(&vec![rt::text(&[&"--completions=", &name])]), 0);
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want);
            }
        }
        assert!(matches!(
            parse_fault(&vec![Str::lit("--completions")]),
            Some(Fault::Usage)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--completions"), Str::lit("bogus")]),
            Some(Fault::Usage)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--completions=bogus")]),
            Some(Fault::Usage)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--completions"), Str::lit("-")]),
            Some(Fault::Usage)
        ));
        assert!(matches!(
            parse_fault(&vec![Str::lit("--completions"), Str::lit("--")]),
            Some(Fault::Usage)
        ));
        let mut bad_shell: Bytes = Bytes::new();
        rt::push_byte(&mut bad_shell, 0xFF);
        let mut comp_flag: Bytes = Bytes::new();
        rt::push_bytes(&mut comp_flag, "--completions".as_bytes());
        let bad_shell_fault: Option<Fault> = match 'try_31: {
            let _ = match parse_raw_words(&vec![comp_flag, bad_shell]) {
                Ok(v) => v,
                Err(e) => break 'try_31 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(f) => Some(f),
        };
        assert!(matches!(bad_shell_fault, Some(Fault::Usage)));
        let mut bad_eq: Bytes = Bytes::new();
        rt::push_bytes(&mut bad_eq, "--completions=".as_bytes());
        rt::push_byte(&mut bad_eq, 0xFF);
        let bad_eq_fault: Option<Fault> = match 'try_32: {
            let _ = match parse_raw_words(&vec![bad_eq]) {
                Ok(v) => v,
                Err(e) => break 'try_32 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(f) => Some(f),
        };
        assert!(matches!(bad_eq_fault, Some(Fault::Usage)));
        let lit: Options = parse_words(&vec![
            Str::lit("--"),
            Str::lit("--completions"),
            Str::lit("bash"),
        ])?;
        assert_eq!(lit.inputs.len() as u64, 2);
        assert!(lit.inputs[0].path.eq_bytes(b"--completions") && !lit.inputs[0].stdin);
        assert!(lit.inputs[1].path.eq_bytes(b"bash") && !lit.inputs[1].stdin);
        Ok(())
    });
}

#[test]
fn scan_ascii_matches_step_byte_for_byte_across_all_128_ascii_values() {
    rt::testing::check(|| {
        let mut sample: Vec<u8> = Vec::new();
        for b in 0u64..128 {
            sample.push(b as u8);
        }
        // Repeat with reverse order and word/line separators mixed in.
        for b in 0u64..128 {
            sample.push((127 - b) as u8);
        }
        sample.push(9);
        sample.push(65);
        sample.push(11);
        sample.push(66);
        sample.push(12);
        sample.push(67);
        sample.push(13);
        sample.push(10);
        let d = &sample[..];
        let combos: Vec<Wants> = vec![
            all_wants(),
            Wants::standard(),
            Wants {
                lines: false,
                words: true,
                bytes: false,
                chars: false,
                max_line: false,
            },
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: true,
                max_line: false,
            },
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: false,
                max_line: true,
            },
            Wants {
                lines: true,
                words: false,
                bytes: true,
                chars: true,
                max_line: true,
            },
        ];
        for &enc in [Encoding::Utf8, Encoding::Single].iter() {
            for &w in combos.iter() {
                let fast: Counts = counts_bytes(d, w, enc);
                let ref_c: Counts = ref_counts(d, w, enc);
                assert_eq!(fast.lines, ref_c.lines);
                assert_eq!(fast.words, ref_c.words);
                assert_eq!(fast.bytes, ref_c.bytes);
                assert_eq!(fast.chars, ref_c.chars);
                assert_eq!(fast.max_line, ref_c.max_line);
            }
        }
        Ok(())
    });
}

#[test]
fn exec_words_covers_h_v_c_stat_fd_fast_path_exit_1_epipe_0_and_enospc_1() {
    rt::testing::check(|| {
        {
            let _layer_39 = rt::sys::SystemFs::provide();
            let _layer_40 = rt::sys::SystemEnv::provide();
            let _layer_41 = rt::sys::stdio::Null::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-exec")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let p: Str = rt::text(&[&root, &"/sample.bin"]);
            let raw: Vec<u8> = vec![0x61, 0x00, 0xff, 0x62, 0x20, 0x63];
            rt::sys::fs::write(&p, &raw)?;
            let empty: Str = rt::text(&[&root, &"/empty"]);
            rt::sys::fs::write(&empty, &Vec::new())?;
            let sub: Str = rt::text(&[&root, &"/sub"]);
            rt::sys::fs::make_dir_all(&sub)?;
            // A directory opens and fails at its first read, so GNU prints a row of zeros and exits 1.
            assert_eq!(exec_words(&vec![sub.clone()]), 1);
            assert!(probe_path(sub.as_bytes()).statted && !probe_path(sub.as_bytes()).regular);
            let c_only: Wants = bytes_only();
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&p)),
                    c_only,
                    Encoding::Utf8,
                    probe_path(p.as_bytes())
                )?
                .bytes,
                6
            );
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&empty)),
                    c_only,
                    Encoding::Utf8,
                    probe_path(empty.as_bytes())
                )?
                .bytes,
                0
            );
            assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
            assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
            assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
            assert_eq!(exec_words(&vec![Str::lit("--nope")]), 1);
            let missing: Str = rt::path::join(&root, "definitely-missing");
            assert_eq!(exec_words(&vec![missing.clone()]), 1);
            assert_eq!(exec_words(&vec![p.clone(), missing]), 1);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("-l"),
                    Str::lit("-w"),
                    Str::lit("-c"),
                    Str::lit("-m"),
                    Str::lit("-L"),
                    p.clone()
                ]),
                0
            );
            assert_eq!(exec_words(&vec![Str::lit("-")]), 0);
            {
                let _layer_37 = rt::sys::stdio::BrokenPipe::provide();

                assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
                assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
                assert_eq!(exec_words(&vec![p.clone()]), 0);
                assert_eq!(exec_words(&vec![p.clone(), empty.clone()]), 0);
            }
            {
                let _layer_38 = rt::sys::stdio::Full::provide();

                assert_eq!(exec_words(&vec![Str::lit("-h")]), 1);
                assert_eq!(exec_words(&vec![Str::lit("-V")]), 1);
                assert_eq!(exec_words(&vec![p.clone()]), 1);
                Ok(())
            }
        }
    });
}

/// The counts of raw bytes with one byte at a time, so a fast path is proven against the walk
/// `wc` itself describes.
pub fn ref_counts(d: &[u8], w: Wants, enc: Encoding) -> Counts {
    let mut slow: Counts = Counts::new(enc);
    slow.bytes = d.len() as u64;
    for i in 0..d.len() as u64 {
        if w.lines && d[i as usize] == 10 {
            slow.lines = slow.lines + 1;
        }
        step(&mut slow, d[i as usize], w);
    }
    finish(&mut slow, w)
}

#[test]
fn t_64_byte_simd_utf_8_and_ascii_paths_match_scalar_step_across_all_boundary_alignments() {
    rt::testing::check(|| {
        let base: Str = Str::lit(
            "café naïve 日本語 αβγ — ’ 😀🚀 a\u{85}b\u{a0}c\u{1680}d\u{2000}e\u{200a}f\u{2028}g\u{2029}h\u{202f}i\u{205f}j\u{3000}k\n",
        );
        let base_bytes: Vec<u8> = base.as_bytes().to_vec();
        // Valid + invalid restricted UTF-8 leads, surrogates, overlongs, C0/C1/DEL controls.
        let tricky: Vec<u8> = vec![
            0xe0, 0xa0, 0x80, 0x20, 0xed, 0x9f, 0xbf, 0x20, 0xf0, 0x90, 0x80, 0x80, 0x20, 0xf4,
            0x8f, 0xbf, 0xbf, 0x20, 0xc2, 0x80, 0x61, 0xc2, 0x9f, 0x20, 0xe0, 0x80, 0x80, 0x20,
            0xed, 0xa0, 0x80, 0x20, 0xf0, 0x80, 0x80, 0x80, 0x20, 0xf4, 0x90, 0x80, 0x80, 0x20,
            0xc0, 0xaf, 0xc1, 0x80, 0xf5, 0x80, 0x00, 0x7f, 0x0a,
        ];
        let combos: Vec<Wants> = vec![
            Wants {
                lines: false,
                words: true,
                bytes: false,
                chars: false,
                max_line: false,
            },
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: true,
                max_line: false,
            },
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: false,
                max_line: true,
            },
            Wants::standard(),
            Wants {
                lines: true,
                words: true,
                bytes: true,
                chars: true,
                max_line: false,
            },
            all_wants(),
        ];
        for pad in 0..8u64 {
            let mut mixed: Vec<u8> = Vec::new();
            for _p in 0..pad {
                mixed.push(0x78);
            }
            for _r in 0..3u64 {
                for &b in base_bytes.iter() {
                    mixed.push(b);
                }
            }
            let valid_view = &mixed[..];
            for &w in combos.iter() {
                let got: Counts = counts_bytes(valid_view, w, Encoding::Utf8);
                let want: Counts = ref_counts(valid_view, w, Encoding::Utf8);
                assert!(got.lines == want.lines && got.words == want.words);
                assert!(
                    got.bytes == want.bytes
                        && got.chars == want.chars
                        && got.max_line == want.max_line
                );
            }
            for &b in tricky.iter() {
                mixed.push(b);
            }
            for &b in base_bytes.iter() {
                mixed.push(b);
            }
            let dirty_view = &mixed[..];
            for &w in combos.iter() {
                let got: Counts = counts_bytes(dirty_view, w, Encoding::Utf8);
                let want: Counts = ref_counts(dirty_view, w, Encoding::Utf8);
                assert!(got.lines == want.lines && got.words == want.words);
                assert!(
                    got.bytes == want.bytes
                        && got.chars == want.chars
                        && got.max_line == want.max_line
                );
            }
            for &sz in [61u64, 62u64, 63u64, 64u64, 65u64].iter() {
                let w: Wants = Wants {
                    lines: true,
                    words: true,
                    bytes: true,
                    chars: true,
                    max_line: false,
                };
                let got: Counts = chunked_bytes(dirty_view, sz, w, Encoding::Utf8);
                let want: Counts = ref_counts(dirty_view, w, Encoding::Utf8);
                assert!(
                    got.lines == want.lines && got.words == want.words && got.chars == want.chars
                );
            }
        }
        // Pure ASCII > 192 bytes for 64-byte -L line-length path (with and without trailing newline).
        let mut ascii: Vec<u8> = Vec::new();
        for i in 0..210u64 {
            if i == 17 || i == 63 || i == 64 || i == 128 || i == 190 {
                ascii.push(10);
            } else {
                ascii.push(97);
            }
        }
        let wl: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        assert_eq!(
            counts_bytes(&ascii, wl, Encoding::Utf8).max_line,
            ref_counts(&ascii, wl, Encoding::Utf8).max_line
        );
        Ok(())
    });
}

#[test]
fn l_never_carries_a_truncated_scalar_across_an_ascii_simd_block() {
    rt::testing::check(|| {
        // A 3-byte lead ends the first 64-byte block, 64 all-ASCII bytes follow, then the two bytes
        // that would complete it: the lead is invalid, so all three count nothing and the line is the
        // 127 'a's. Carrying a pending lead into the ASCII block fuses them into a phantom U+2000.
        let mut d: Vec<u8> = Vec::new();
        for _i in 0..63u64 {
            d.push(97);
        }
        d.push(0xe2);
        for _i in 0..64u64 {
            d.push(97);
        }
        d.push(0x80);
        d.push(0x80);
        d.push(10);
        let w: Wants = Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: true,
            max_line: true,
        };
        let want: Counts = ref_counts(&d, w, Encoding::Utf8);
        let got: Counts = counts_bytes(&d, w, Encoding::Utf8);
        assert!(
            got.chars == want.chars && got.max_line == want.max_line && got.words == want.words
        );
        assert!(got.chars == 128 && got.max_line == 127 && got.words == 1);
        for &size in [1u64, 63, 64, 65, 128, 131].iter() {
            let piece: Counts = chunked_bytes(&d, size, w, Encoding::Utf8);
            assert!(
                piece.chars == want.chars
                    && piece.max_line == want.max_line
                    && piece.words == want.words
            );
        }
        Ok(())
    });
}

#[test]
fn tab_indented_l_advances_by_tab_and_newline_not_by_byte() {
    rt::testing::check(|| {
        let wl: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let wlw: Wants = Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: false,
            max_line: true,
        };
        // Tabs at every column, one per line, then a long block of tab-indented lines.
        let mut text: Vec<u8> = Vec::new();
        for pad in 0..17u64 {
            for _p in 0..pad {
                text.push(120);
            }
            text.push(9);
            text.push(121);
            text.push(10);
        }
        for i in 0..600u64 {
            text.push(97);
            text.push(98);
            text.push(9);
            text.push(99);
            text.push(9);
            text.push(100);
            if i % 7 == 0 {
                text.push(10);
            } else {
                text.push(101);
            }
        }
        text.push(10);
        for &w in [wl, wlw].iter() {
            for &enc in [Encoding::Utf8, Encoding::Single].iter() {
                let want: Counts = ref_counts(&text, w, enc);
                let fast: Counts = counts_bytes(&text, w, enc);
                assert_eq!(fast.max_line, want.max_line);
                assert_eq!(fast.words, want.words);
                assert_eq!(fast.lines, want.lines);
                // Every chunk size keeps the tab column and every count.
                for &size in [1u64, 2, 3, 5, 61, 64, 65, 128, 131].iter() {
                    let piece: Counts = chunked_bytes(&text, size, w, enc);
                    assert_eq!(piece.max_line, want.max_line);
                    assert_eq!(piece.words, want.words);
                    assert_eq!(piece.lines, want.lines);
                }
            }
        }
        Ok(())
    });
}

#[test]
fn huge_counts_saturate_at_u64_max_without_trapping_or_wrapping() {
    rt::testing::check(|| {
        let near: u64 = u64::MAX - 2;
        let mut a: Counts = Counts::new(Encoding::Utf8);
        a.lines = near;
        a.words = near;
        a.bytes = near;
        a.chars = near;
        a.max_line = 5;
        let mut b: Counts = Counts::new(Encoding::Utf8);
        b.lines = 10;
        b.words = 10;
        b.bytes = 10;
        b.chars = 10;
        b.max_line = 9;
        add(&mut a, b);
        assert!(a.lines == u64::MAX && a.words == u64::MAX);
        assert!(a.bytes == u64::MAX && a.chars == u64::MAX && a.max_line == 9);
        // Fast paths (-lwc, -m, -L, -wL) saturate across > 64-byte chunks too.
        let mut chunk: Vec<u8> = Vec::new();
        for _i in 0..80u64 {
            chunk.push(97);
            chunk.push(32);
        }
        chunk.push(10);
        let mut s1: Counts = Counts::new(Encoding::Utf8);
        s1.lines = u64::MAX;
        s1.words = near;
        s1.bytes = near;
        s1.chars = near;
        scan(
            &mut s1,
            &chunk,
            Wants {
                lines: true,
                words: true,
                bytes: true,
                chars: true,
                max_line: false,
            },
        );
        assert!(
            s1.lines == u64::MAX
                && s1.words == u64::MAX
                && s1.bytes == u64::MAX
                && s1.chars == u64::MAX
        );
        let mut s2: Counts = Counts::new(Encoding::Utf8);
        s2.chars = near;
        s2.bytes = near;
        scan(
            &mut s2,
            &chunk,
            Wants {
                lines: false,
                words: false,
                bytes: true,
                chars: true,
                max_line: false,
            },
        );
        assert!(s2.chars == u64::MAX && s2.bytes == u64::MAX);
        let mut s3: Counts = Counts::new(Encoding::Utf8);
        s3.linepos = near;
        scan(
            &mut s3,
            b"\tabc\n",
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: false,
                max_line: true,
            },
        );
        assert!(s3.max_line == u64::MAX && s3.linepos == 0);
        Ok(())
    });
}

#[test]
fn u_0085_words_while_u_2028_and_u_2029_separate_words_as_gnu_wc_9_12() {
    rt::testing::check(|| {
        // glibc's iswspace rejects U+0085, so it joins a word, and accepts the two line separators.
        let nel: Counts = counts_of("a\u{85}b\n", all_wants(), Encoding::Utf8);
        assert!(nel.words == 1 && nel.max_line == 2 && nel.chars == 4);
        for &s in ["a\u{2028}b\n", "a\u{2029}b\n"].iter() {
            let got: Counts = counts_of(s, all_wants(), Encoding::Utf8);
            assert!(got.words == 2 && got.max_line == 2 && got.chars == 4);
        }
        assert_eq!(counts_of("\u{85}\n", all_wants(), Encoding::Utf8).words, 1);
        for &s in ["\u{2028}\n", "\u{2029}\n"].iter() {
            assert_eq!(counts_of(s, all_wants(), Encoding::Utf8).words, 0);
        }
        Ok(())
    });
}

pub(crate) fn make_symlink(target: &str, link_path: &str) -> bool {
    let mut cmd: Command = rt::sys::command("/bin/ln");
    rt::sys::arg(&mut cmd, "-s");
    rt::sys::arg(&mut cmd, target);
    rt::sys::arg(&mut cmd, link_path);
    match 'try_65: {
        let out: Output = match rt::sys::process::run_status(&cmd) {
            Ok(v) => v,
            Err(e) => break 'try_65 Err(e),
        };
        Ok(matches!(out.status, Exit::Code(0)))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

/// Whether `path` (following symlinks) is a directory, which GNU `wc` opens and fails to read.
pub(crate) fn is_dir(path: &[u8]) -> bool {
    match stat_follow(path) {
        Some(value) => matches!(value.kind, FileKind::Dir),
        None => false,
    }
}

#[test]
fn probe_path_and_is_dir_follow_symlinks_and_all_hole_sparse_files_take_the_o_1_size_path() {
    rt::testing::check(|| {
        {
            let _layer_67 = rt::sys::SystemFs::provide();
            let _layer_68 = rt::sys::SystemEnv::provide();
            let _layer_69 = rt::sys::SystemProcess::provide();
            let _layer_70 = rt::sys::stdio::Null::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-sym")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let target: Str = rt::text(&[&dir, &"/small"]);
            rt::sys::fs::write(&target.clone(), &"hi there\n".as_bytes().to_vec())?;
            let sub: Str = rt::text(&[&dir, &"/sub"]);
            rt::sys::fs::make_dir_all(&sub.clone())?;
            {
                let sym_file: Str = rt::text(&[&dir, &"/sym_small"]);
                assert!(make_symlink(&target.clone(), &sym_file.clone()));
                let sym_dir: Str = rt::text(&[&dir, &"/sym_dir"]);
                assert!(make_symlink(&sub.clone(), &sym_dir.clone()));
                let sym_broken: Str = rt::text(&[&dir, &"/sym_broken"]);
                assert!(make_symlink(
                    &rt::text(&[&dir, &"/missing"]),
                    &sym_broken.clone()
                ));
                let sf: Sized = probe_path(sym_file.clone().as_bytes());
                assert!(sf.statted && sf.regular && sf.len == 9 && sf.rest == 9);
                assert_eq!(number_width(&vec![sf]), 1);
                assert!(!is_dir(sym_file.clone().as_bytes()));
                let sd: Sized = probe_path(sym_dir.clone().as_bytes());
                assert!(sd.statted && !sd.regular);
                assert_eq!(number_width(&vec![sd]), 7);
                assert!(is_dir(sym_dir.clone().as_bytes()));
                assert_eq!(exec_words(&vec![sym_dir.clone()]), 1);
                let sb: Sized = probe_path(sym_broken.clone().as_bytes());
                assert!(!sb.statted && !is_dir(sym_broken.clone().as_bytes()));
                assert_eq!(exec_words(&vec![sym_broken.clone()]), 1);
            }
            // True all-hole 1 GiB sparse regular file (st_blocks == 0 on POSIX): raw_size_holds is true on non-kernfs.
            let sparse: Str = rt::text(&[&dir, &"/sparse"]);
            {
                let wf: Fd = rt::sys::fs::open(&sparse.clone(), OpenHow::ReadWriteCreate)?;
                let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                rt::sys::fs::truncate(wf, 1073741824)?;
            }
            {
                let rf: Fd = rt::sys::fs::open(&sparse.clone(), OpenHow::Read)?;
                let rraw: i32 = rt::os::into_raw(rf);
                let rfd: Fd = rt::os::from_raw(rraw);
                let end_66__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_66: {
                    rt::Flow::Value({
                        let rst: CStat = match rfd.fstat() {
                            Ok(v) => v,
                            Err(e) => break 'defer_66 rt::Flow::Return(Err(e.into())),
                        };
                        assert_eq!(rt::sys::stat_blocks(rst), 0);
                        assert!(matches!(raw_size_holds(rraw), Some(1073741824)));
                        assert!(matches!(rest_to_end(rraw), Some(1073741824)));
                    })
                };
                rt::sys::close_quiet(rfd);
                match end_66__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            let sp: Sized = probe_path(sparse.clone().as_bytes());
            assert!(sp.statted && sp.regular && sp.len == 1073741824);
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&sparse)),
                    bytes_only(),
                    Encoding::Single,
                    sp
                )?
                .bytes,
                1073741824
            );
            Ok(())
        }
    });
}

#[test]
fn count_source_uses_fstat_size_on_open_fd_rather_than_stale_pre_open_stat() {
    rt::testing::check(|| {
        {
            let _layer_71 = rt::sys::SystemFs::provide();
            let _layer_72 = rt::sys::SystemEnv::provide();
            let _layer_73 = rt::sys::stdio::Null::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-toctou")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let p: Str = rt::text(&[&dir, &"/data"]);
            rt::sys::fs::write(&p.clone(), &"0123456789".as_bytes().to_vec())?;
            let stale: Sized = probe_path(p.clone().as_bytes());
            assert!(stale.statted && stale.regular && stale.rest == 10);
            // Grow after pre-open stat: must return the open fd's 25 bytes, not stale 10.
            rt::sys::fs::write(&p.clone(), &"0123456789abcdefghijklmno".as_bytes().to_vec())?;
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&p)),
                    bytes_only(),
                    Encoding::Utf8,
                    stale
                )?
                .bytes,
                25
            );
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&p)),
                    Wants {
                        lines: false,
                        words: false,
                        chars: true,
                        bytes: false,
                        max_line: false
                    },
                    Encoding::Single,
                    stale
                )?
                .chars,
                25
            );
            // Shrink after pre-open stat: must return 3 bytes, not stale 10.
            rt::sys::fs::write(&p.clone(), &"xyz".as_bytes().to_vec())?;
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&p)),
                    bytes_only(),
                    Encoding::Utf8,
                    stale
                )?
                .bytes,
                3
            );
            // Truncate to empty after pre-open stat: must return 0 bytes, not stale 10.
            rt::sys::fs::write(&p.clone(), &"".as_bytes().to_vec())?;
            assert_eq!(
                count_source(
                    &Source::File(rt::OsPath::from_str(&p)),
                    bytes_only(),
                    Encoding::Utf8,
                    stale
                )?
                .bytes,
                0
            );
            Ok(())
        }
    });
}

pub struct FailStdinStdio;
impl FailStdinStdio {
    pub fn provide() -> rt::service::Provided {
        rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
    }
}
impl rt::sys::Stdio for FailStdinStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io_of(21, ""))
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out(bytes)
    }
    fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
}

#[test]
fn simd_fast_path_utf_8_lead_ranges_and_kana_shortcut_match_char_width_and_is_word_space() {
    rt::testing::check(|| {
        // W1_WORD lead bytes: 0xC3..=0xCB, 0xCE..=0xD1, 0xD3..=0xD5
        for lead in 0xC3u32..0xCC {
            let base: u32 = (lead & 31) << 6;
            for off in 0u32..64 {
                let cp: u32 = base + off;
                assert_eq!(char_width(cp, Encoding::Utf8), 1);
                assert!(!is_word_space(cp));
            }
        }
        for lead in 0xCEu32..0xD2 {
            let base: u32 = (lead & 31) << 6;
            for off in 0u32..64 {
                let cp: u32 = base + off;
                assert_eq!(char_width(cp, Encoding::Utf8), 1);
                assert!(!is_word_space(cp));
            }
        }
        for lead in 0xD3u32..0xD6 {
            let base: u32 = (lead & 31) << 6;
            for off in 0u32..64 {
                let cp: u32 = base + off;
                assert_eq!(char_width(cp, Encoding::Utf8), 1);
                assert!(!is_word_space(cp));
            }
        }
        // W2_WORD lead bytes: 0xE4..=0xE9 (U+4000..=U+9FFF) and 0xEB..=0xEC (U+B000..=U+CFFF)
        for cp in 0x4000u32..0xA000 {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
            assert!(!is_word_space(cp));
        }
        for cp in 0xB000u32..0xD000 {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
            assert!(!is_word_space(cp));
        }
        // Inline Hiragana/Katakana width-2 shortcut inside try_utf8_max_line64
        for cp in 0x3041u32..0x3097 {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
            assert!(!is_word_space(cp));
        }
        for cp in 0x309Bu32..0x3100 {
            assert_eq!(char_width(cp, Encoding::Utf8), 2);
            assert!(!is_word_space(cp));
        }
        Ok(())
    });
}

#[test]
fn single_byte_and_utf_8_l_simd_paths_match_scalar_step() {
    rt::testing::check(|| {
        let mut bin: Vec<u8> = Vec::new();
        for rep in 0..3u64 {
            let _ = rep;
            for b in 0..256u64 {
                bin.push(b as u8);
            }
        }
        bin.push(0);
        bin.push(97);
        bin.push(0);
        bin.push(98);
        bin.push(32);
        bin.push(255);
        bin.push(99);
        let mixed_s: Str = Str::lit(
            "café Ω Я\u{0483}日本語あアか\u{3099}한글🚀🇺🇸\ta\u{00a0}b\u{3000}c\u{200b}d\u{2060}e\n",
        );
        let mut mixed: Vec<u8> = Vec::new();
        for _r in 0..6u64 {
            let piece: Vec<u8> = mixed_s.as_bytes().to_vec();
            for i in 0..piece.len() as u64 {
                mixed.push(piece[i as usize]);
            }
        }
        // Inject C1 control, U+2028, and invalid bytes across 64-byte boundaries.
        mixed.push(0xC2);
        mixed.push(0x85);
        mixed.push(0xE2);
        mixed.push(0x80);
        mixed.push(0xA8);
        mixed.push(0xFF);
        mixed.push(0x61);
        mixed.push(0x00);
        mixed.push(0x62);
        mixed.push(10);
        let combos: Vec<Wants> = vec![
            all_wants(),
            Wants::standard(),
            Wants {
                lines: false,
                words: true,
                bytes: false,
                chars: false,
                max_line: false,
            },
            Wants {
                lines: true,
                words: false,
                bytes: false,
                chars: true,
                max_line: false,
            },
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: false,
                max_line: true,
            },
            Wants {
                lines: true,
                words: true,
                bytes: false,
                chars: false,
                max_line: true,
            },
            Wants {
                lines: false,
                words: false,
                bytes: false,
                chars: true,
                max_line: true,
            },
        ];
        for &enc in [Encoding::Single, Encoding::Utf8].iter() {
            for &w in combos.iter() {
                let gb: Counts = counts_bytes(&bin, w, enc);
                let rb: Counts = ref_counts(&bin, w, enc);
                assert!(
                    gb.lines == rb.lines
                        && gb.words == rb.words
                        && gb.chars == rb.chars
                        && gb.max_line == rb.max_line
                );
                let gm: Counts = counts_bytes(&mixed, w, enc);
                let rm: Counts = ref_counts(&mixed, w, enc);
                assert!(
                    gm.lines == rm.lines
                        && gm.words == rm.words
                        && gm.chars == rm.chars
                        && gm.max_line == rm.max_line
                );
                let cm: Counts = chunked_bytes(&mixed, 63, w, enc);
                assert!(
                    cm.lines == rm.lines
                        && cm.words == rm.words
                        && cm.chars == rm.chars
                        && cm.max_line == rm.max_line
                );
            }
        }
        Ok(())
    });
}

#[test]
fn stdin_read_error_prints_zero_count_row_and_exits_1() {
    rt::testing::check(|| {
        let _layer_91 = rt::sys::SystemFs::provide();
        let _layer_92 = rt::sys::SystemEnv::provide();
        let _layer_93 = rt::sys::stdio::Capture::provide();

        {
            let _layer_90 = FailStdinStdio::provide();

            assert_eq!(exec_words(&vec![Str::lit("-c")]), 1);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "0\n");
            rt::sys::stdio::Capture::clear_stdout();
            assert_eq!(exec_words(&vec![Str::lit("-c"), Str::lit("-")]), 1);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "0 -\n");
            Ok(())
        }
    });
}

#[test]
fn raw_non_utf_8_file_path_counts_and_renders_exact_bytes_and_streaming_epipe_halts_early() {
    rt::testing::check(|| {
        {
            let _layer_98 = rt::sys::SystemFs::provide();
            let _layer_99 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-rawpath")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            if cfg!(target_os = "linux") {
                let dir: DirFd = rt::DirFd::open_dir(&root)?;
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                let mut leaf: Bytes = Bytes::new();
                rt::push_bytes(&mut leaf, "bad_".as_bytes());
                rt::push_byte(&mut leaf, 0xFF);
                rt::push_bytes(&mut leaf, ".txt".as_bytes());
                {
                    let f: Fd = dir.open_at_bytes(
                        &leaf,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    )?;
                    let _f_guard = Scoped::new(f, rt::os::close_quiet);
                    rt::os::write_all(f, b"hello world\n")?;
                }
                let mut full: Bytes = Bytes::new();
                rt::push_bytes(&mut full, root.as_bytes());
                rt::push_byte(&mut full, b'/');
                rt::push_bytes(&mut full, &leaf);
                let mut args: Vec<Bytes> = Vec::new();
                args.push(rt::clone_vec(&full));
                let got: Vec<u8> = {
                    let _layer_94 = rt::sys::stdio::Capture::provide();

                    assert_eq!(exec_raw_words(&args), 0);
                    rt::sys::stdio::Capture::stdout_bytes()
                };
                let mut want: Bytes = Bytes::new();
                rt::push_bytes(&mut want, " 1  2 12 ".as_bytes());
                rt::push_bytes(&mut want, &full);
                rt::push_byte(&mut want, b'\n');
                assert!(&got == &want);
                let _ = dir.unlink_at_bytes(&leaf, 0);
                // Now `full` is missing: stderr must preserve the raw 0xFF byte instead of U+FFFD.
                let mut margs: Vec<Bytes> = Vec::new();
                margs.push(rt::clone_vec(&full));
                let err_bytes: Vec<u8> = {
                    let _layer_95 = rt::sys::stdio::Capture::provide();

                    assert_eq!(exec_raw_words(&margs), 1);
                    assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
                    rt::sys::stdio::Capture::stderr_bytes()
                };
                let mut want_err: Bytes = Bytes::new();
                rt::push_bytes(&mut want_err, "hwc: ".as_bytes());
                rt::push_bytes(&mut want_err, &full);
                rt::push_bytes(
                    &mut want_err,
                    rt::text(&[&": ", &IoKind::NotFound, &"\n"]).as_bytes(),
                );
                assert!(&err_bytes == &want_err);
            }
            // Invalid non-UTF-8 flag is rejected cleanly with exit 1.
            let mut bad_flag: Bytes = Bytes::new();
            rt::push_byte(&mut bad_flag, b'-');
            rt::push_byte(&mut bad_flag, 0xFF);
            let mut fargs: Vec<Bytes> = Vec::new();
            fargs.push(bad_flag);
            {
                let _layer_96 = rt::sys::stdio::Null::provide();

                assert_eq!(exec_raw_words(&fargs), 1);
            }
            // Streaming EPIPE exits 0 after failing to write the first row, before reading operand 2.
            let good: Str = rt::text(&[&root, &"/ok.txt"]);
            rt::sys::write_text(&good, "hi\n")?;
            {
                let _layer_97 = rt::sys::stdio::BrokenPipe::provide();

                assert_eq!(
                    exec_words(&vec![good, rt::text(&[&root, &"/does-not-exist"])]),
                    0
                );
                Ok(())
            }
        }
    });
}

#[test]
fn chars_only_counts_the_same_at_every_chunk_split_including_inside_a_scalar() {
    rt::testing::check(|| {
        // Valid scalars of every length, then an invalid run (overlong, surrogate, stray, lone 0xFF)
        // that straddles the boundary, then more valid scalars: a chunk that opens inside a sequence
        // must hand the already counted lead to the next chunk, and a chunk that opens on a fresh
        // scalar must count it once.
        let base: Str = Str::lit("caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f680} a\u{85}b\u{a0}x\n");
        let base_bytes: Vec<u8> = base.as_bytes().to_vec();
        let mut d: Vec<u8> = Vec::new();
        for _r in 0..4u64 {
            for &b in base_bytes.iter() {
                d.push(b);
            }
        }
        let poison: Vec<u8> = vec![
            0xe0, 0x80, 0x80, 0x20, 0xed, 0xa0, 0x80, 0x20, 0x80, 0x20, 0xff, 0x20, 0xc0, 0xaf,
            0x20, 0xf0, 0x9f, 0x92, 0x20, 0xf0, 0x80, 0x80, 0x80, 0x20,
        ];
        for &b in poison.iter() {
            d.push(b);
        }
        for &b in base_bytes.iter() {
            d.push(b);
        }
        let view = &d[..];
        let w: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let want: Counts = ref_counts(view, w, Encoding::Utf8);
        // Every split from one byte to past two full 64-byte blocks, so the scalar tail either side
        // of the vector pass and the chunk head are all exercised.
        for size in 1u64..200 {
            let got: Counts = chunked_bytes(view, size, w, Encoding::Utf8);
            assert_eq!(got.chars, want.chars);
        }
        // The same stream cut back by up to three bytes, so the last scalar is unfinished and counts
        // nothing, at sizes that leave it in the vector tail.
        let sizes: Vec<u64> = vec![1, 2, 65, 66, 67, 68, 69, 128];
        for cut in 0..4u64 {
            let end: u64 = d.len() as u64 - cut;
            let piece = &view[..end as usize];
            let ref_c: Counts = ref_counts(piece, w, Encoding::Utf8);
            for i in 0..sizes.len() as u64 {
                let got: Counts = chunked_bytes(piece, sizes[i as usize], w, Encoding::Utf8);
                assert_eq!(got.chars, ref_c.chars);
            }
        }
        Ok(())
    });
}

#[test]
fn m_streams_a_regular_file_across_read_boundaries() {
    rt::testing::check(|| {
        {
            let _layer_110 = rt::sys::SystemFs::provide();
            let _layer_111 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-stream")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            // "a" + U+00E9 is three bytes and two characters, repeated across several reads.
            let reps: u64 = (4 * READ_CHUNK) / 3 + 1;
            let chars: u64 = reps * 2;
            let mut good: Vec<u8> = Vec::with_capacity((reps * 3) as usize);
            for _r in 0..reps {
                good.push(0x61);
                good.push(0xc3);
                good.push(0xa9);
            }
            assert!(good.len() as u64 > 4 * READ_CHUNK);
            let p: Str = rt::text(&[&root, &"/good.txt"]);
            rt::sys::fs::write(&p, &good)?;
            let bad: Str = rt::text(&[&root, &"/bad.txt"]);
            let mut broken: Vec<u8> = Vec::with_capacity((reps * 3 + 3) as usize);
            for _r in 0..reps {
                broken.push(0x61);
                broken.push(0xc3);
                broken.push(0xa9);
            }
            // A lone 0xFF counts nothing, and an unfinished lead at the very end counts nothing too.
            broken.push(0xff);
            broken.push(0xe5);
            broken.push(0xbf);
            rt::sys::fs::write(&bad, &broken)?;
            {
                let _layer_109 = rt::sys::stdio::Capture::provide();

                assert_eq!(exec_words(&vec![Str::lit("-m"), p.clone()]), 0);
                assert_eq!(
                    &*rt::sys::stdio::Capture::stdout_text()?,
                    &*rt::text(&[&chars, &" ", &p, &"\n"])
                );
                rt::sys::stdio::Capture::clear_stdout();
                assert_eq!(exec_words(&vec![Str::lit("-m"), bad.clone()]), 0);
                assert_eq!(
                    &*rt::sys::stdio::Capture::stdout_text()?,
                    &*rt::text(&[&chars, &" ", &bad, &"\n"])
                );
                Ok(())
            }
        }
    });
}

#[test]
fn m_rejects_overlong_truncated_and_surrogate_head_bytes_at_offsets_0_2_and_stays_invariant_across_chunk_splits()
 {
    rt::testing::check(|| {
        let cm: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let lcm: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        };
        // Repro 1: overlong 4-byte sequence \xf0\x80\x80\x80 + 96 'a' -> 96 chars.
        let mut r1: Vec<u8> = vec![0xf0, 0x80, 0x80, 0x80];
        for _i in 0..96u64 {
            r1.push(b'a');
        }
        assert_eq!(counts_bytes(&r1, cm, Encoding::Utf8).chars, 96);
        // Repro 2: truncated 2-byte lead \xc2 followed by "AA" + 97 'a' -> 99 chars.
        let mut r2: Vec<u8> = vec![0xc2, b'A', b'A'];
        for _i in 0..97u64 {
            r2.push(b'a');
        }
        assert_eq!(counts_bytes(&r2, cm, Encoding::Utf8).chars, 99);
        // Repro 3: UTF-16 surrogate \xed\xa0\x80 + 97 'a' -> 97 chars.
        let mut r3: Vec<u8> = vec![0xed, 0xa0, 0x80];
        for _i in 0..97u64 {
            r3.push(b'a');
        }
        assert_eq!(counts_bytes(&r3, cm, Encoding::Utf8).chars, 97);
        // Truncated lead overhanging lane 63 into scalar tail: 63 'a' + \xc2 + "aaa" -> 66 chars.
        let mut r_tail: Vec<u8> = Vec::new();
        for _i in 0..63u64 {
            r_tail.push(b'a');
        }
        r_tail.push(0xc2);
        r_tail.push(b'a');
        r_tail.push(b'a');
        r_tail.push(b'a');
        assert_eq!(counts_bytes(&r_tail, cm, Encoding::Utf8).chars, 66);
        // All three repros at head/block offsets 0, 1, 2, 62, 63, 64 and across every chunk split 1..105.
        let seeds: Vec<Vec<u8>> = vec![r1, r2, r3, r_tail];
        for s_idx in 0..seeds.len() as u64 {
            let base_case = &seeds[s_idx as usize];
            for &lead_pad in [0u64, 1, 2, 62, 63, 64].iter() {
                let mut buf: Vec<u8> = Vec::new();
                for _p in 0..lead_pad {
                    buf.push(b'a');
                }
                for bi in 0..base_case.len() as u64 {
                    buf.push(base_case[bi as usize]);
                }
                buf.push(b'\n');
                let whole = &buf[..];
                let want: Counts = ref_counts(whole, lcm, Encoding::Utf8);
                assert_eq!(counts_bytes(whole, cm, Encoding::Utf8).chars, want.chars);
                assert_eq!(counts_bytes(whole, lcm, Encoding::Utf8).chars, want.chars);
                for split in 1u64..105 {
                    assert_eq!(
                        chunked_bytes(whole, split, cm, Encoding::Utf8).chars,
                        want.chars
                    );
                }
            }
        }
        Ok(())
    });
}

#[test]
fn single_byte_lc_all_c_w_words_high_bytes_as_gnu_wc_9_12_does() {
    rt::testing::check(|| {
        let w_only: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        // é is two high bytes here: both are word bytes, one word, and neither has width.
        let e_acc: Vec<u8> = vec![0xc3, 0xa9, b'\n'];
        let c1: Counts = counts_bytes(&e_acc, all_wants(), Encoding::Single);
        assert!(
            c1.words == 1 && c1.lines == 1 && c1.chars == 3 && c1.bytes == 3 && c1.max_line == 0
        );
        // Two CJK scalars around a space are two words; the space is the widest column.
        let cjk_two: Vec<u8> = vec![0xe8, 0xa1, 0x80, b' ', 0xe6, 0xb6, 0xb2, b'\n'];
        assert_eq!(counts_bytes(&cjk_two, w_only, Encoding::Single).words, 2);
        let mut dense: Vec<u8> = Vec::new();
        for _i in 0..40u64 {
            dense.push(0xc3);
            dense.push(0xa9);
            dense.push(b' ');
            dense.push(0xe8);
            dense.push(0xa1);
            dense.push(0x80);
            dense.push(b'\n');
        }
        // Forty lines of `é <CJK>`, 280 bytes: two words a line and one space of width a line.
        let want: Counts = ref_counts(&dense, all_wants(), Encoding::Single);
        assert_eq!(want.words, 80);
        let got: Counts = counts_bytes(&dense, all_wants(), Encoding::Single);
        assert!(
            got.words == want.words
                && got.max_line == want.max_line
                && got.max_line == 1
                && got.lines == 40
        );
        for &sz in [1u64, 2, 3, 63, 64, 65].iter() {
            assert_eq!(
                chunked_bytes(&dense, sz, w_only, Encoding::Single).words,
                80
            );
            assert_eq!(
                chunked_bytes(&dense, sz, all_wants(), Encoding::Single).words,
                80
            );
        }
        Ok(())
    });
}

#[test]
fn the_utf_8_locale_words_every_scalar_but_white_space_as_gnu_wc_9_12_does() {
    rt::testing::check(|| {
        let w_only: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        // An invalid byte is one encoding error: no character, but not white space, so it words.
        assert_eq!(counts_bytes(b"\xff", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"a\xffb", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"\x80", w_only, Encoding::Utf8).words, 1);
        // A scalar the input ends inside is an encoding error too.
        assert_eq!(counts_bytes(b"\xe2\x80", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"a\xe2", w_only, Encoding::Utf8).words, 1);
        // C0 controls and DEL word; U+0085 is not white space to glibc.
        assert_eq!(counts_bytes(b"\x01", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"\x7f", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"a\x01b", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"\xc2\x85", w_only, Encoding::Utf8).words, 1);
        assert_eq!(counts_bytes(b"a\xc2\x85b", w_only, Encoding::Utf8).words, 1);
        // Every non-breaking space separates words.
        for &s in [
            "a\u{a0}b",
            "a\u{1680}b",
            "a\u{2000}b",
            "a\u{2007}b",
            "a\u{200a}b",
            "a\u{202f}b",
            "a\u{205f}b",
            "a\u{2060}b",
            "a\u{3000}b",
        ]
        .iter()
        {
            let d: Vec<u8> = s.as_bytes().to_vec();
            assert_eq!(counts_bytes(&d, w_only, Encoding::Utf8).words, 2);
        }
        // The zero-width space is printable neither as a space nor as a break.
        let zw: Vec<u8> = "a\u{200b}b\n".as_bytes().to_vec();
        assert_eq!(counts_bytes(&zw, w_only, Encoding::Utf8).words, 1);
        Ok(())
    });
}

/// Every chunk size from one byte to `d.len` agrees with the whole-buffer `-w` count, and the
/// `-L` path counts the same words: the one proof the scalar state, the SIMD walk and the `-wL`
/// block path all read invalid bytes, separators and truncated scalars alike.
pub(crate) fn word_edges_agree(d: &[u8]) -> bool {
    let w_only: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    let wl: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let want: u64 = counts_bytes(d, w_only, Encoding::Utf8).words;
    if counts_bytes(d, wl, Encoding::Utf8).words != want {
        return false;
    }
    for size in 1u64..d.len() as u64 + 1 {
        if chunked_bytes(d, size, w_only, Encoding::Utf8).words != want {
            return false;
        }
        if chunked_bytes(d, size, wl, Encoding::Utf8).words != want {
            return false;
        }
    }
    true
}

#[test]
fn utf_8_invalid_bytes_separators_and_truncated_scalars_word_the_same_in_every_chunk() {
    rt::testing::check(|| {
        assert!(word_edges_agree(b"\xff"));
        assert!(word_edges_agree(b"a\xffb"));
        assert!(word_edges_agree(b"\x80"));
        assert!(word_edges_agree(b"\xe2\x80"));
        assert!(word_edges_agree(b"a\xe2"));
        assert!(word_edges_agree(b"\x01"));
        assert!(word_edges_agree(b"a\x01b"));
        assert!(word_edges_agree(b"a\xc2\x85b"));
        assert!(word_edges_agree(b"a\xe2\x80\xa8b\n"));
        assert!(word_edges_agree(b"a\xe2\x80\xa8b\xc2\x85c\n"));
        assert!(word_edges_agree(b"a\xc2\xa0b"));
        assert!(word_edges_agree(b"\xe2\x80\xa8\xc2\x85"));
        Ok(())
    });
}

#[test]
fn character_stripes_own_split_leads_not_following_bytes_or_newlines() {
    rt::testing::check(|| {
        let _layer_126 = rt::sys::SystemFs::provide();
        let _layer_127 = rt::sys::SystemEnv::provide();

        let td = rt::TempDir::with_prefix("bwc-stripe")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let root = rt::TempDir::path(td);
        let file = rt::text(&[&root, &"/bytes"]);
        let bytes: Vec<u8> = vec![
            b'a', b'b', b'c', 0xf0, 0x9f, 0x98, 0x80, 0xe2, 0x82, b'\n', 0xe2, 0x82, 0xac, 0x80,
            b'Z', 0xc2,
        ];
        rt::sys::fs::write(&file, &bytes)?;
        let fd = open_read_path(file.as_bytes())?;
        let end_125__ = {
            let w = Wants {
                words: false,
                chars: true,
                lines: true,
                bytes: true,
                max_line: false,
            };
            let result = count_stripes(fd.raw, 16, w, Encoding::Utf8, 4, 16);
            assert!(matches!(result, Some(c) if c.chars == 7 && c.lines == 1 && c.bytes == 16));
            Ok(())
        };
        rt::sys::close_quiet(fd);
        end_125__
    });
}

#[test]
fn gnu_wc_on_glibc_counts_minimally_encoded_extended_characters_but_not_overlongs() {
    rt::testing::check(|| {
        let bytes: Vec<u8> = vec![
            0xf4, 0x90, 0x80, 0x80, 0xf5, 0x80, 0x80, 0x80, 0xf8, 0x88, 0x80, 0x80, 0x80, 0xfc,
            0x84, 0x80, 0x80, 0x80, 0x80, 0xf8, 0x87, 0x80, 0x80, 0x80, 0xfc, 0x83, 0x80, 0x80,
            0x80, 0x80,
        ];
        let got = counts_bytes(&bytes, all_wants(), Encoding::Utf8);
        assert_eq!(got.chars, (if cfg!(target_os = "linux") { 4 } else { 0 }));
        assert_eq!(got.max_line, 0);
        // Extended >= U+110000 sequences contribute 0 display columns under -L, matching GNU wc 9.4.
        let line_bytes: Vec<u8> = vec![
            b'a', b'b', b'c', 0xf4, 0x90, 0x80, 0x80, b'd', b'e', b'f', b'\n',
        ];
        assert_eq!(
            counts_bytes(&line_bytes, all_wants(), Encoding::Utf8).max_line,
            6
        );
        Ok(())
    });
}

#[test]
fn encoding_for_os_defaults_to_utf_8_on_windows_when_locale_env_is_unset_and_still_honors_explicit_c()
 {
    rt::testing::check(|| {
        assert!(matches!(encoding_for_os(2, ""), Encoding::Utf8));
        assert!(matches!(encoding_for_os(2, "C"), Encoding::Single));
        assert!(matches!(encoding_for_os(2, "POSIX"), Encoding::Single));
        assert!(matches!(encoding_for_os(2, "en_US.UTF-8"), Encoding::Utf8));
        assert!(matches!(encoding_for_os(0, ""), Encoding::Single));
        assert!(matches!(encoding_for_os(1, ""), Encoding::Single));
        assert!(matches!(encoding_for_os(0, "en_US.UTF-8"), Encoding::Utf8));
        Ok(())
    });
}

#[test]
fn lines_only_matches_only_l_and_lc_and_stripes_accurately() {
    rt::testing::check(|| {
        assert!(lines_only(Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: false,
            max_line: false
        }));
        assert!(lines_only(Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false
        }));
        assert!(!lines_only(Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: false,
            max_line: false
        }));
        assert!(!lines_only(Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: true,
            max_line: false
        }));
        assert!(!lines_only(Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: false,
            max_line: true
        }));
        assert!(!lines_only(bytes_only()));
        {
            let _layer_129 = rt::sys::SystemFs::provide();
            let _layer_130 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-lines-stripe")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let file: Str = rt::text(&[&root, &"/lines"]);
            rt::sys::write_text(&file, "a\nb\nc\nd\ne")?;
            let fd: Fd = open_read_path(file.as_bytes())?;
            let end_128__ = {
                let lc: Wants = Wants {
                    lines: true,
                    words: false,
                    bytes: true,
                    chars: false,
                    max_line: false,
                };
                let single = count_stripes(fd.raw, 9, lc, Encoding::Single, 4, 9);
                let utf8 = count_stripes(fd.raw, 9, lc, Encoding::Utf8, 4, 9);
                assert!(
                    matches!(single, Some(cs) if cs.lines == 4 && cs.bytes == 9 && cs.need == 0)
                );
                assert!(matches!(utf8, Some(cu) if cu.lines == 4 && cu.bytes == 9 && cu.need == 0));
                Ok(())
            };
            rt::sys::close_quiet(fd);
            end_128__
        }
    });
}

#[test]
fn buffered_multi_file_output_preserves_rows_widths_and_totals() {
    rt::testing::check(|| {
        let _layer_131 = rt::sys::SystemFs::provide();
        let _layer_132 = rt::sys::SystemEnv::provide();
        let _layer_133 = rt::sys::stdio::Capture::provide();

        let td: TempDir = rt::TempDir::with_prefix("bwc-buf")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let root: Str = rt::TempDir::path(td);
        let a: Str = rt::text(&[&root, &"/a"]);
        let b: Str = rt::text(&[&root, &"/b"]);
        let c: Str = rt::text(&[&root, &"/c"]);
        rt::sys::write_text(&a, "hi\n")?;
        rt::sys::write_text(&b, "one two\nthree\n")?;
        rt::sys::write_text(&c, "")?;
        assert_eq!(exec_words(&vec![a.clone(), b.clone(), c.clone()]), 0);
        assert_eq!(
            &*rt::sys::stdio::Capture::stdout_text()?,
            &*rt::text(&[
                &" 1  1  3 ",
                &a,
                &"\n 2  3 14 ",
                &b,
                &"\n 0  0  0 ",
                &c,
                &"\n 3  4 17 total\n"
            ])
        );
        rt::sys::stdio::Capture::clear_stdout();
        assert_eq!(
            exec_words(&vec![Str::lit("-l"), a.clone(), b.clone(), c.clone()]),
            0
        );
        assert_eq!(
            &*rt::sys::stdio::Capture::stdout_text()?,
            &*rt::text(&[&" 1 ", &a, &"\n 2 ", &b, &"\n 0 ", &c, &"\n 3 total\n"])
        );
        Ok(())
    });
}

#[test]
fn inline_width_shortcuts_match_char_width_and_is_word_space() {
    rt::testing::check(|| {
        for cp in 0xAC00u32..0xD7A4 {
            assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
        }
        for cp in 0xFF01u32..0xFF61 {
            assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
        }
        for cp in 0x1F600u32..0x1F650 {
            assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
        }
        for cp in 0x1F680u32..0x1F6C6 {
            assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
        }
        for cp in 0x0620u32..0x064B {
            assert!(char_width(cp, Encoding::Utf8) == 1 && !is_word_space(cp));
        }
        for cp in 0x0904u32..0x093A {
            assert!(char_width(cp, Encoding::Utf8) == 1 && !is_word_space(cp));
        }
        for cp in 0x2010u32..0x2028 {
            assert!(char_width(cp, Encoding::Utf8) == 1 && !is_word_space(cp));
        }
        Ok(())
    });
}

#[test]
fn chars_only_simd_validator_matches_scalar_step_across_4_kib_span_ascii_skip_and_invalid_prefix_edges()
 {
    rt::testing::check(|| {
        let cm: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let lwc: Wants = Wants::standard();
        let all: Wants = all_wants();
        // Invalid lead at offset 0 followed by ASCII then stray continuation (must not leak via p2/p3).
        let prefixes: Vec<Vec<u8>> = vec![
            vec![0xf0, 0x20, 0x20, 0x80],
            vec![0xe0, 0x20, 0x80, 0x20],
            vec![0xc2, 0x80, 0x80],
            vec![0xf5, 0x20, 0x80],
        ];
        for prefix in prefixes.iter() {
            let mut d: Vec<u8> = Vec::new();
            for &b in prefix.iter() {
                d.push(b);
            }
            for _i in 0..128u64 {
                d.push(b'a');
            }
            let v = &d[..];
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
            assert_eq!(counts_bytes(v, all, Encoding::Utf8).chars, want.chars);
        }
        // Truncated lead right before a 4096-byte boundary followed by pure ASCII (must not skip via ASCII fast path).
        for &lead_len in [1u64, 2u64, 3u64].iter() {
            let mut d: Vec<u8> = Vec::new();
            // First 3 bytes are stepped; place 'é' inside the next 64 bytes so scan_chars_only's
            // ASCII skip enters the 4096-byte span instead of jumping straight to the truncated lead.
            d.push(0xc3);
            d.push(0xa9);
            d.push(b'x');
            d.push(0xc3);
            d.push(0xa9);
            while (d.len() as u64) < 4099 - lead_len {
                d.push(b'a');
            }
            if lead_len == 1 {
                d.push(0xe0);
            } else if lead_len == 2 {
                d.push(0xe0);
                d.push(0xa0);
            } else {
                d.push(0xf0);
                d.push(0x9f);
                d.push(0x98);
            }
            for _i in 0..256u64 {
                d.push(b'z');
            }
            let v = &d[..];
            let want: Counts = ref_counts(v, cm, Encoding::Utf8);
            assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
        }
        // Restricted second-byte pairs, overlongs, surrogates, and Linux extended sequences across 4 KiB span boundary.
        let probes: Vec<Vec<u8>> = vec![
            vec![0xc0, 0x80],
            vec![0xc1, 0xbf],
            vec![0xe0, 0x9f, 0xbf],
            vec![0xe0, 0xa0, 0x80],
            vec![0xed, 0x9f, 0xbf],
            vec![0xed, 0xa0, 0x80],
            vec![0xf0, 0x8f, 0xbf, 0xbf],
            vec![0xf0, 0x90, 0x80, 0x80],
            vec![0xf4, 0x8f, 0xbf, 0xbf],
            vec![0xf4, 0x90, 0x80, 0x80],
            vec![0xf8, 0x88, 0x80, 0x80, 0x80],
            vec![0xfc, 0x84, 0x80, 0x80, 0x80, 0x80],
            vec![0xff],
        ];
        for pi in 0..probes.len() as u64 {
            let p = &probes[pi as usize];
            for &off in [
                0u64, 1, 2, 31, 32, 33, 62, 63, 64, 4096, 4097, 4098, 4099, 4100,
            ]
            .iter()
            {
                let mut d: Vec<u8> = Vec::new();
                // Include a 2-byte UTF-8 char at the end so std.bytes.is_ascii returns false, and
                // inside the first 64 bytes after the 3-byte prologue so the 4 KiB span is entered.
                for _i in 0..off {
                    d.push(b'a');
                }
                if off >= 5 {
                    d[3] = 0xc3;
                    d[4] = 0xa9;
                }
                for bi in 0..p.len() as u64 {
                    d.push(p[bi as usize]);
                }
                for _i in 0..80u64 {
                    d.push(b'b');
                }
                d.push(0xc3);
                d.push(0xa9);
                let v = &d[..];
                let want: Counts = ref_counts(v, all, Encoding::Utf8);
                assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
                assert_eq!(counts_bytes(v, lwc, Encoding::Utf8).words, want.words);
                let ga: Counts = counts_bytes(v, all, Encoding::Utf8);
                assert!(
                    ga.chars == want.chars
                        && ga.words == want.words
                        && ga.max_line == want.max_line
                );
            }
        }
        // Scattered invalid bytes inside a 9 KiB valid UTF-8 stream (exercises 4 KiB recovery + resume).
        let mut big: Vec<u8> = Vec::new();
        let pat: Vec<u8> = "café日本語नमस्ते🚀".as_bytes().to_vec();
        while big.len() < 9216 {
            for &b in pat.iter() {
                big.push(b);
            }
            if (big.len() as u64 & 1023) < 32 {
                big.push(0xff);
                big.push(0x80);
            }
        }
        let bv = &big[..];
        let bwant: Counts = ref_counts(bv, all, Encoding::Utf8);
        assert_eq!(counts_bytes(bv, cm, Encoding::Utf8).chars, bwant.chars);
        let blwc: Counts = counts_bytes(bv, lwc, Encoding::Utf8);
        assert!(blwc.words == bwant.words && blwc.lines == bwant.lines);
        let ball: Counts = counts_bytes(bv, all, Encoding::Utf8);
        assert!(
            ball.chars == bwant.chars
                && ball.words == bwant.words
                && ball.max_line == bwant.max_line
        );
        Ok(())
    });
}

#[test]
fn branchless_wide_space_bytes_matches_scalar_step_on_unicode_spaces_and_near_misses() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let sample: Str = Str::lit(
            "a\u{00a0}b\u{0085}c\u{00a1}d\u{1680}e\u{1681}f\u{2000}g\u{2007}h\u{200a}i\u{200b}j\u{2028}k\u{2029}l\u{202f}m\u{205f}n\u{2060}o\u{3000}p\u{3001}q\u{3002}r\u{3042}s\u{30a2}t\n",
        );
        let raw: Vec<u8> = sample.as_bytes().to_vec();
        for pad in 0..64u64 {
            let mut d: Vec<u8> = Vec::new();
            for _i in 0..pad {
                d.push(b'x');
            }
            for &b in raw.iter() {
                d.push(b);
            }
            for _i in 0..64u64 {
                d.push(b'y');
            }
            let v = &d[..];
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            let got: Counts = counts_bytes(v, all, Encoding::Utf8);
            let gw: Counts = counts_bytes(v, Wants::standard(), Encoding::Utf8);
            assert!(gw.words == want.words && gw.lines == want.lines);
            assert!(
                got.words == want.words && got.chars == want.chars && got.max_line == want.max_line
            );
        }
        Ok(())
    });
}

#[test]
fn batched_newline_counter_matches_exact_counts_across_128_byte_and_255_group_boundaries() {
    rt::testing::check(|| {
        let lw: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false,
        };
        let lo: Wants = Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: false,
            max_line: false,
        };
        // All-newline buffers test the worst case where every u8 lane hits 255 before widening.
        let batch: u64 = 255 * 128;
        let sizes: [u64; 9] = [0, 1, 15, 16, 127, 128, 129, batch, batch + 1];
        for &sz in sizes.iter() {
            let all_nl: Vec<u8> = vec![10; sz as usize];
            let got: Counts = counts_bytes(&all_nl, lw, Encoding::Utf8);
            assert!(got.lines == sz && got.bytes == sz);
            assert_eq!(counts_bytes(&all_nl, lo, Encoding::Utf8).lines, sz);
            let no_nl: Vec<u8> = vec![b'a'; sz as usize];
            let z: Counts = counts_bytes(&no_nl, lw, Encoding::Single);
            assert!(z.lines == 0 && z.bytes == sz);
        }
        let multi_len: u64 = 2 * batch + 193;
        let multi: Vec<u8> = vec![10; multi_len as usize];
        assert_eq!(counts_bytes(&multi, lw, Encoding::Utf8).lines, multi_len);
        // Exercise every lane offset across both 64-byte accumulators and the tail.
        let mut probe: Vec<u8> = vec![b'x'; 256];
        for pos in 0u64..128 {
            probe[pos as usize] = 10;
            assert_eq!(counts_bytes(&probe, lw, Encoding::Utf8).lines, 1);
            probe[pos as usize] = b'x';
        }
        let mut edge: Vec<u8> = vec![b'x'; (batch + 128) as usize];
        let marks: [u64; 6] = [0, 127, 128, batch - 1, batch, batch + 127];
        for &m in marks.iter() {
            edge[m as usize] = 10;
        }
        assert_eq!(counts_bytes(&edge, lw, Encoding::Utf8).lines, 6);
        Ok(())
    });
}

pub(crate) fn truncate_file_to(path: &str, len: u64) -> Result<(), IoError> {
    let tf: Fd = rt::sys::fs::open(path, OpenHow::ReadWrite)?;
    let _tf_guard = Scoped::new(tf, rt::sys::close_quiet);
    rt::sys::fs::truncate(tf, len)
}

#[test]
fn streaming_stripe_path_dispatches_at_stripe_min_and_returns_none_on_truncation_or_bad_fd() {
    rt::testing::check(|| {
        let lw: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false,
        };
        let cw: Wants = Wants {
            lines: false,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        };
        let block_len: u64 = 65_536;
        let blocks: u64 = STRIPE_MIN / block_len;
        let tail_len: u64 = 193;
        let file_len: u64 = STRIPE_MIN + tail_len;
        // 3 newlines per 64 KiB block + 2 in the tail.
        let mut block: Vec<u8> = vec![b'a'; block_len as usize];
        block[0] = 10;
        block[32_767] = 10;
        block[(block_len - 1) as usize] = 10;
        let mut tail: Vec<u8> = vec![b'b'; tail_len as usize];
        tail[0] = 10;
        tail[128] = 10;
        let want_lines: u64 = blocks * 3 + 2;
        {
            let _layer_171 = rt::sys::SystemFs::provide();
            let _layer_172 = rt::sys::SystemEnv::provide();
            let _layer_173 = rt::sys::stdio::Null::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-stream-dispatch")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let file: Str = rt::text(&[&root, &"/big.txt"]);
            {
                let wf: Fd = rt::sys::fs::open(&file.clone(), OpenHow::ReadWriteCreate)?;
                let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                for _i in 0u64..blocks {
                    rt::os::write_all(wf, &block)?;
                }
                rt::os::write_all(wf, &tail)?;
            }
            // Single-threaded production dispatch (`Tasks.Deterministic.width() == 1`) streams via `count_stripes`.
            {
                let _layer_162 = rt::tasks::deterministic();

                let det_c: Counts = count_source(
                    &Source::File(rt::OsPath::from_str(&file.clone())),
                    lw,
                    Encoding::Utf8,
                    Sized::missing(),
                )?;
                assert!(det_c.lines == want_lines && det_c.bytes == file_len);
            }
            // Multi-stripe production dispatch (`PoolTasks`).
            {
                let pool_c: Counts = count_source(
                    &Source::File(rt::OsPath::from_str(&file.clone())),
                    lw,
                    Encoding::Utf8,
                    Sized::missing(),
                )?;
                assert!(pool_c.lines == want_lines && pool_c.bytes == file_len);
            }
            // Direct `count_stripes` assertions verifying `.Some` results for 1 and 4 stripes, plus
            // `.None` on simulated concurrent truncation (claimed length exceeds file) and invalid fd.
            {
                let fd: Fd = open_read_path(file.clone().as_bytes())?;
                {
                    let raw: i32 = fd.raw;
                    {
                        let _layer_164 = rt::tasks::deterministic();

                        let s1 = count_stripes(raw, file_len, lw, Encoding::Utf8, 1, file_len);
                        assert!(
                            matches!(s1, Some(c1) if c1.lines == want_lines && c1.bytes == file_len)
                        );
                        assert!(matches!(
                            count_stripes(
                                raw,
                                file_len + 4096,
                                lw,
                                Encoding::Utf8,
                                1,
                                file_len + 4096
                            ),
                            None
                        ));
                        assert!(matches!(
                            count_stripes(-1, 4096, lw, Encoding::Utf8, 1, 4096),
                            None
                        ));
                    }
                    {
                        let s4: Option<Counts> =
                            count_stripes(raw, file_len, lw, Encoding::Utf8, 4, file_len);
                        assert!(
                            matches!(s4, Some(c4) if c4.lines == want_lines && c4.bytes == file_len)
                        );
                        assert!(matches!(
                            count_stripes(
                                raw,
                                file_len + 4096,
                                lw,
                                Encoding::Utf8,
                                4,
                                file_len + 4096
                            ),
                            None
                        ));
                    }
                }
                rt::sys::close_quiet(fd);
            }
            // Dispatch and direct `count_stripes` checks at exact `STRIPE_MIN - 1`, `STRIPE_MIN`, and
            // `STRIPE_MIN + 1` boundaries (shrinking `file` in descending order).
            // `block` ends with `'\n'` at `STRIPE_MIN - 1` and `tail[0]` is `'\n'` at `STRIPE_MIN`.
            let file_src: Source = Source::File(rt::OsPath::from_str(&file));
            let b_lens: [u64; 3] = [STRIPE_MIN + 1, STRIPE_MIN, STRIPE_MIN - 1];
            let b_lines: [u64; 3] = [blocks * 3 + 1, blocks * 3, blocks * 3 - 1];
            let f_dupfd_cloexec: i32 = if cfg!(target_os = "linux") { 1030 } else { 67 };
            for bi in 0u64..3 {
                let sz: u64 = b_lens[bi as usize];
                let exp_lines: u64 = b_lines[bi as usize];
                let expect_striped: bool = sz >= STRIPE_MIN;
                truncate_file_to(&file, sz)?;
                let bfd: Fd = open_read_path(file.as_bytes())?;
                let end_166__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_166: {
                    rt::Flow::Value({
                        let braw: i32 = bfd.raw;
                        let probed: Sized = probe_path(file.as_bytes());
                        assert!(probed.statted && probed.regular && probed.len == sz);
                        {
                            let _layer_167 = rt::tasks::deterministic();

                            let s1 = count_stripes(braw, sz, lw, Encoding::Utf8, 1, sz);
                            assert!(
                                matches!(s1, Some(c1) if c1.lines == exp_lines && c1.bytes == sz)
                            );
                            let sc: Counts =
                                match count_source(&file_src, lw, Encoding::Utf8, Sized::missing())
                                {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                            assert!(sc.lines == exp_lines && sc.bytes == sz);
                            {
                                let _ = match bfd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                let dup_raw: i32 =
                                    match rt::host::os::libc::fcntl(braw, f_dupfd_cloexec, 3) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                    };
                                let mut rbuf: Bytes = Bytes::new();
                                let dup_fd: Fd = rt::os::from_raw(dup_raw);
                                let dc: Counts = match count_opened_fd(
                                    dup_fd,
                                    lw,
                                    Encoding::Utf8,
                                    Sized::missing(),
                                    false,
                                    false,
                                    &mut rbuf,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(dc.lines == exp_lines && dc.bytes == sz);
                                let off: u64 = match bfd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(off, (if expect_striped { 0 } else { sz }));
                                let _ = match bfd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                let dup_raw2: i32 =
                                    match rt::host::os::libc::fcntl(braw, f_dupfd_cloexec, 3) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                    };
                                let mut rbuf2: Bytes = Bytes::new();
                                let dup_fd2: Fd = rt::os::from_raw(dup_raw2);
                                let dc2: Counts = match count_opened_fd(
                                    dup_fd2,
                                    lw,
                                    Encoding::Utf8,
                                    probed,
                                    false,
                                    true,
                                    &mut rbuf2,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(dc2.lines == exp_lines && dc2.bytes == sz);
                                let off2: u64 = match bfd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(off2, (if expect_striped { 0 } else { sz }));
                            }
                        }
                        {
                            let s4 = count_stripes(braw, sz, lw, Encoding::Utf8, 4, sz);
                            assert!(
                                matches!(s4, Some(c4) if c4.lines == exp_lines && c4.bytes == sz)
                            );
                            let sc: Counts =
                                match count_source(&file_src, lw, Encoding::Utf8, Sized::missing())
                                {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                            assert!(sc.lines == exp_lines && sc.bytes == sz);
                            {
                                let _ = match bfd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                let dup_raw: i32 =
                                    match rt::host::os::libc::fcntl(braw, f_dupfd_cloexec, 3) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                    };
                                let mut rbuf: Bytes = Bytes::new();
                                let dup_fd: Fd = rt::os::from_raw(dup_raw);
                                let dc: Counts = match count_opened_fd(
                                    dup_fd,
                                    lw,
                                    Encoding::Utf8,
                                    Sized::missing(),
                                    false,
                                    false,
                                    &mut rbuf,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(dc.lines == exp_lines && dc.bytes == sz);
                                let off: u64 = match bfd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(off, (if expect_striped { 0 } else { sz }));
                                let _ = match bfd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                let dup_raw2: i32 =
                                    match rt::host::os::libc::fcntl(braw, f_dupfd_cloexec, 3) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                    };
                                let mut rbuf2: Bytes = Bytes::new();
                                let dup_fd2: Fd = rt::os::from_raw(dup_raw2);
                                let dc2: Counts = match count_opened_fd(
                                    dup_fd2,
                                    lw,
                                    Encoding::Utf8,
                                    probed,
                                    false,
                                    true,
                                    &mut rbuf2,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(dc2.lines == exp_lines && dc2.bytes == sz);
                                let off2: u64 = match bfd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_166 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(off2, (if expect_striped { 0 } else { sz }));
                            }
                        }
                    })
                };
                rt::sys::close_quiet(bfd);
                match end_166__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            // Truncation during UTF-8 continuation lookahead returns `.None` so `count_opened_fd` falls back.
            let lead_file: Str = rt::text(&[&root, &"/lead.txt"]);
            let mut lead_bytes: Vec<u8> = vec![b'z'; 16];
            lead_bytes[15] = 0xe2;
            rt::sys::fs::write(&lead_file, &lead_bytes)?;
            let lfd: Fd = open_read_path(lead_file.as_bytes())?;
            let end_168__ = 'defer_168: {
                assert!(matches!(
                    count_stripe(lfd.raw, 0, 16, 32, cw, Encoding::Utf8),
                    None
                ));
                // Truncating an already-open regular file in place with a checked stale pre-truncation size
                // falls back directly from `count_opened_fd` to sequential reading with exact counts.
                match truncate_file_to(&file, STRIPE_MIN + 1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_168 Err(e.into()),
                };
                let tfd: Fd = match open_read_path(file.as_bytes()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_168 Err(e.into()),
                };
                let end_169__ = 'defer_169: {
                    let stale: Sized = probe_path(file.as_bytes());
                    assert!(stale.statted && stale.regular && stale.len == STRIPE_MIN + 1);
                    {
                        let wf: Fd = match rt::sys::fs::open(&file, OpenHow::Truncate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_169 Err(e.into()),
                        };
                        let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                        match rt::os::write_all(wf, b"one\ntwo\n") {
                            Ok(v) => v,
                            Err(e) => break 'defer_169 Err(e.into()),
                        };
                    }
                    assert_eq!(
                        (match rt::sys::fs::stat_fd(tfd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_169 Err(e.into()),
                        })
                        .len,
                        8
                    );
                    {
                        let traw: i32 = tfd.raw;
                        {
                            let _layer_170 = rt::tasks::deterministic();

                            let _ = match tfd.lseek(0, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_169 Err(e.into()),
                            };
                            let dup_raw: i32 =
                                match rt::host::os::libc::fcntl(traw, f_dupfd_cloexec, 3) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_169 Err(e.into()),
                                };
                            let mut rbuf: Bytes = Bytes::new();
                            let dup_fd: Fd = rt::os::from_raw(dup_raw);
                            let trunc_c: Counts = match count_opened_fd(
                                dup_fd,
                                lw,
                                Encoding::Utf8,
                                stale,
                                false,
                                true,
                                &mut rbuf,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_169 Err(e.into()),
                            };
                            assert!(trunc_c.lines == 2 && trunc_c.bytes == 8);
                            assert_eq!(
                                match tfd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_169 Err(e.into()),
                                },
                                8
                            );
                        }
                        {
                            let _ = match tfd.lseek(0, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_169 Err(e.into()),
                            };
                            let dup_raw: i32 =
                                match rt::host::os::libc::fcntl(traw, f_dupfd_cloexec, 3) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_169 Err(e.into()),
                                };
                            let mut rbuf: Bytes = Bytes::new();
                            let dup_fd: Fd = rt::os::from_raw(dup_raw);
                            let trunc_c: Counts = match count_opened_fd(
                                dup_fd,
                                lw,
                                Encoding::Utf8,
                                stale,
                                false,
                                true,
                                &mut rbuf,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_169 Err(e.into()),
                            };
                            assert!(trunc_c.lines == 2 && trunc_c.bytes == 8);
                            assert_eq!(
                                match tfd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_169 Err(e.into()),
                                },
                                8
                            );
                            Ok(())
                        }
                    }
                };
                rt::sys::close_quiet(tfd);
                end_169__
            };
            rt::sys::close_quiet(lfd);
            end_168__
        }
    });
}

#[test]
fn fast_utf8_width_matches_char_width_across_all_fast_pathed_unicode_blocks() {
    rt::testing::check(|| {
        for cp in 0u32..0x3100 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0x4000u32..0xa000 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0xac00u32..0xd7a4 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0xfe00u32..0xfe10 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0xff01u32..0xff61 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0x1f300u32..0x1fb00 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        assert_eq!(fast_utf8_width(0x110000), 0);
        assert_eq!(fast_utf8_width(0x7fffffff), 0);
        Ok(())
    });
}

#[test]
fn unvalidated_utf_8_word_fast_path_never_treats_e2_80_80_or_e2_81_80_as_space() {
    rt::testing::check(|| {
        let lwc: Wants = Wants::standard();
        let w_only: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        let all: Wants = all_wants();
        // Build a buffer spanning multiple 64-byte blocks with E2 80 b and E2 81 b for every b in 0..256 at lane offsets 30, 61, 62, 63.
        for &pad in [0u64, 1, 30, 31, 61, 62, 63].iter() {
            let mut d: Vec<u8> = Vec::new();
            for _i in 0..pad {
                d.push(b'a');
            }
            for b in 0u32..256 {
                d.push(b'x');
                d.push(0xe2);
                d.push(0x80);
                d.push(b as u8);
                d.push(b'y');
                d.push(b' ');
                d.push(b'x');
                d.push(0xe2);
                d.push(0x81);
                d.push(b as u8);
                d.push(b'y');
                d.push(b' ');
            }
            for _i in 0..80u64 {
                d.push(b'z');
            }
            let v = &d[..];
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            let glwc: Counts = counts_bytes(v, lwc, Encoding::Utf8);
            let gw: Counts = counts_bytes(v, w_only, Encoding::Utf8);
            let gall: Counts = counts_bytes(v, all, Encoding::Utf8);
            assert!(glwc.words == want.words && glwc.lines == want.lines);
            assert_eq!(gw.words, want.words);
            assert!(
                gall.words == want.words
                    && gall.chars == want.chars
                    && gall.max_line == want.max_line
            );
        }
        Ok(())
    });
}

#[test]
fn unicode_whitespace_invalid_utf_8_and_wide_chars_across_lane_31_32_63_64_and_chunk_boundaries() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let lwc: Wants = Wants::standard();
        let cm: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let ml: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let seqs: Vec<Vec<u8>> = vec![
            vec![0xc2, 0xa0],
            vec![0xc2, 0x20],
            vec![0xe1, 0x9a, 0x80],
            vec![0xe1, 0x9a, 0x00],
            vec![0xe2, 0x80, 0x80],
            vec![0xe2, 0x80, 0x8a],
            vec![0xe2, 0x80, 0x00],
            vec![0xe2, 0x80, 0x0a],
            vec![0xe2, 0x80, 0xa8],
            vec![0xe2, 0x80, 0xaf],
            vec![0xe2, 0x81, 0x9f],
            vec![0xe2, 0x81, 0xa0],
            vec![0xe3, 0x80, 0x80],
            vec![0xe3, 0x80, 0x00],
            vec![0xe3, 0x81, 0x82],
            vec![0xe3, 0x82, 0x99],
            vec![0xe0, 0xa4, 0x95],
            vec![0xe0, 0xa4, 0xbc],
            vec![0xe0, 0xa5, 0x8d],
            vec![0xf0, 0x9f, 0x9a, 0x80],
            vec![0xe2, 0x98, 0x95],
            vec![0xef, 0xb8, 0x8f],
            vec![0xcc, 0x81],
            vec![0xc0, 0x80],
            vec![0xed, 0xa0, 0x80],
            vec![0xf4, 0x90, 0x80, 0x80],
            vec![0xfc, 0x84, 0x80, 0x80, 0x80, 0x80],
            vec![0xff],
        ];
        for si in 0..seqs.len() as u64 {
            let sq = &seqs[si as usize];
            for &off in [29u64, 30, 31, 32, 33, 60, 61, 62, 63, 64, 65, 66].iter() {
                let mut d: Vec<u8> = Vec::new();
                for _i in 0..off {
                    d.push(b'a');
                }
                for bi in 0..sq.len() as u64 {
                    d.push(sq[bi as usize]);
                }
                for _i in 0..70u64 {
                    d.push(b'b');
                }
                let v = &d[..];
                let want: Counts = ref_counts(v, all, Encoding::Utf8);
                assert_eq!(counts_bytes(v, lwc, Encoding::Utf8).words, want.words);
                assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
                assert_eq!(counts_bytes(v, ml, Encoding::Utf8).max_line, want.max_line);
                let ga: Counts = counts_bytes(v, all, Encoding::Utf8);
                assert!(
                    ga.lines == want.lines
                        && ga.words == want.words
                        && ga.chars == want.chars
                        && ga.max_line == want.max_line
                );
                // Split right inside the sequence as two streaming chunks.
                for cut in off..off + sq.len() as u64 + 1 {
                    if cut > v.len() as u64 {
                        break;
                    }
                    let mut c_lwc: Counts = Counts::new(Encoding::Utf8);
                    scan(&mut c_lwc, &v[..cut as usize], lwc);
                    scan(&mut c_lwc, &v[cut as usize..v.len()], lwc);
                    let f_lwc: Counts = finish(&mut c_lwc, lwc);
                    assert!(f_lwc.words == want.words && f_lwc.lines == want.lines);
                    let mut c_cm: Counts = Counts::new(Encoding::Utf8);
                    scan(&mut c_cm, &v[..cut as usize], cm);
                    scan(&mut c_cm, &v[cut as usize..v.len()], cm);
                    assert_eq!(finish(&mut c_cm, cm).chars, want.chars);
                    let mut c_ml: Counts = Counts::new(Encoding::Utf8);
                    scan(&mut c_ml, &v[..cut as usize], ml);
                    scan(&mut c_ml, &v[cut as usize..v.len()], ml);
                    assert_eq!(finish(&mut c_ml, ml).max_line, want.max_line);
                    let mut c_all: Counts = Counts::new(Encoding::Utf8);
                    scan(&mut c_all, &v[..cut as usize], all);
                    scan(&mut c_all, &v[cut as usize..v.len()], all);
                    let f_all: Counts = finish(&mut c_all, all);
                    assert!(
                        f_all.lines == want.lines
                            && f_all.words == want.words
                            && f_all.chars == want.chars
                            && f_all.max_line == want.max_line
                    );
                }
            }
        }
        // Single-byte locale: 0..200 plus 0xA0 and 0x0A swept across lane 31/32 and 63/64.
        let mut sb: Vec<u8> = Vec::new();
        for i in 0u64..200 {
            sb.push((i & 255) as u8);
        }
        let sv = &sb[..];
        let sw: Counts = ref_counts(sv, all, Encoding::Single);
        let sg: Counts = counts_bytes(sv, lwc, Encoding::Single);
        let sga: Counts = counts_bytes(sv, all, Encoding::Single);
        assert!(sg.words == sw.words && sg.lines == sw.lines);
        assert!(
            sga.words == sw.words
                && sga.lines == sw.lines
                && sga.chars == sw.chars
                && sga.max_line == sw.max_line
        );
        for &tok in [0xa0u8, 0x0au8].iter() {
            for &off in [29u64, 30, 31, 32, 33, 60, 61, 62, 63, 64, 65, 66].iter() {
                let mut sd: Vec<u8> = Vec::new();
                for _i in 0..off {
                    sd.push(b'a');
                }
                sd.push(tok);
                for _i in 0..70u64 {
                    sd.push(b'b');
                }
                let sp = &sd[..];
                let spw: Counts = ref_counts(sp, all, Encoding::Single);
                let spl: Counts = counts_bytes(sp, lwc, Encoding::Single);
                let spm: Counts = counts_bytes(sp, ml, Encoding::Single);
                let spa: Counts = counts_bytes(sp, all, Encoding::Single);
                assert!(spl.words == spw.words && spl.lines == spw.lines);
                assert_eq!(spm.max_line, spw.max_line);
                assert!(
                    spa.words == spw.words
                        && spa.lines == spw.lines
                        && spa.chars == spw.chars
                        && spa.max_line == spw.max_line
                );
            }
        }
        Ok(())
    });
}

#[test]
fn scan_chars_only_matches_ref_counts_across_utf8_span_max_8160_boundary() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let cm: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        // Saturate u8 lane counters (255 scalar starts per lane over 8160 B) without tripping the 64 B ASCII fast path.
        let mut raw: Vec<u8> = Vec::new();
        for _blk in 0u64..520 {
            for _i in 0u64..30 {
                raw.push(b'a');
            }
            raw.push(0xc3);
            raw.push(0xa9);
        }
        let full = &raw[..];
        for &ln in [
            8158u64, 8159, 8160, 8161, 8162, 8163, 8164, 8165, 8192, 16320, 16323, 16326,
        ]
        .iter()
        {
            let v = &full[..ln as usize];
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
        }
        // 3-byte UTF-8 pattern spanning 8160 B and invalid byte right at 8160..=8165.
        let mut u3: Vec<u8> = Vec::new();
        for _i in 0u64..2740 {
            u3.push(0xe3);
            u3.push(0x81);
            u3.push(0x82);
        }
        let u3v = &u3[..];
        for &ln in [8159u64, 8160, 8161, 8162, 8163, 8164, 8165, 8166].iter() {
            let v = &u3v[..ln as usize];
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
        }
        for &bad in [8159u64, 8160, 8161, 8162, 8163, 8164, 8165].iter() {
            let mut d: Vec<u8> = Vec::new();
            for i in 0u64..8200 {
                d.push(if i == bad { 0xff } else { full[i as usize] });
            }
            let v = &d[..];
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            assert_eq!(counts_bytes(v, cm, Encoding::Utf8).chars, want.chars);
        }
        Ok(())
    });
}

#[test]
fn restricted_utf_8_leads_aborted_by_ascii_never_leave_stale_continuation_bounds_across_chunks() {
    rt::testing::check(|| {
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let lm: Wants = Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let cm: Wants = Wants {
            lines: false,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        };
        let lcm: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        };
        let all: Wants = all_wants();
        // Minimal 2-chunk repros entering scan_chars_only's tail step() directly.
        let ed_a: Vec<u8> = vec![0x61, 0x61, 0x61, 0xed, 0x0a];
        let ed_b: Vec<u8> = vec![0xc3, 0xa9];
        let mut c_ed: Counts = Counts::new(Encoding::Utf8);
        scan(&mut c_ed, &ed_a, m_only);
        assert!(c_ed.need == 0 && c_ed.lo == 128 && c_ed.hi == 191);
        scan(&mut c_ed, &ed_b, m_only);
        assert_eq!(finish(&mut c_ed, m_only).chars, 5);
        let e0_a: Vec<u8> = vec![0x61, 0x61, 0x61, 0xe0, 0x0a];
        let e0_b: Vec<u8> = vec![0xc3, 0x80];
        let mut c_e0: Counts = Counts::new(Encoding::Utf8);
        scan(&mut c_e0, &e0_a, m_only);
        assert!(c_e0.need == 0 && c_e0.lo == 128 && c_e0.hi == 191);
        scan(&mut c_e0, &e0_b, m_only);
        assert_eq!(finish(&mut c_e0, m_only).chars, 5);
        let leads: Vec<u8> = vec![0xe0, 0xed, 0xf0, 0xf4, 0xf8, 0xfc];
        let aborts: Vec<u8> = vec![0x09, 0x0a, 0x0c, 0x0d, 0x20, 0x61];
        let nexts: Vec<Vec<u8>> = vec![vec![0xc3, 0xa9], vec![0xc3, 0x80], vec![0xe3, 0x81, 0x82]];
        let wants_list: Vec<Wants> = vec![m_only, lm, cm, lcm];
        let mut mid_ascii: Vec<u8> = Vec::new();
        for _i in 0u64..99 {
            mid_ascii.push(b'a');
        }
        let mid_v = &mid_ascii[..];
        for li in 0..leads.len() as u64 {
            let lead: u8 = leads[li as usize];
            for ai in 0..aborts.len() as u64 {
                let ab: u8 = aborts[ai as usize];
                for ni in 0..nexts.len() as u64 {
                    let nxt = &nexts[ni as usize];
                    for &prefix_len in [3u64, 35u64].iter() {
                        for &trail_len in [0u64, 10u64].iter() {
                            let mut c1: Vec<u8> = Vec::new();
                            for _i in 0u64..prefix_len {
                                c1.push(b'a');
                            }
                            c1.push(lead);
                            c1.push(ab);
                            for _i in 0u64..trail_len {
                                c1.push(b'a');
                            }
                            let c1v = &c1[..];
                            let mut whole2: Vec<u8> = Vec::new();
                            for i in 0u64..c1v.len() as u64 {
                                whole2.push(c1v[i as usize]);
                            }
                            for i in 0u64..nxt.len() as u64 {
                                whole2.push(nxt[i as usize]);
                            }
                            let want2: Counts = ref_counts(&whole2, all, Encoding::Utf8);
                            let mut whole3: Vec<u8> = Vec::new();
                            for i in 0u64..c1v.len() as u64 {
                                whole3.push(c1v[i as usize]);
                            }
                            for i in 0u64..mid_v.len() as u64 {
                                whole3.push(mid_v[i as usize]);
                            }
                            for i in 0u64..nxt.len() as u64 {
                                whole3.push(nxt[i as usize]);
                            }
                            let want3: Counts = ref_counts(&whole3, all, Encoding::Utf8);
                            for wi in 0..wants_list.len() as u64 {
                                let w: Wants = wants_list[wi as usize];
                                let mut s2: Counts = Counts::new(Encoding::Utf8);
                                scan(&mut s2, c1v, w);
                                assert!(s2.need == 0 && s2.lo == 128 && s2.hi == 191);
                                scan(&mut s2, nxt, w);
                                let f2: Counts = finish(&mut s2, w);
                                assert_eq!(f2.chars, want2.chars);
                                if w.lines {
                                    assert_eq!(f2.lines, want2.lines);
                                }
                                if w.bytes {
                                    assert_eq!(f2.bytes, want2.bytes);
                                }
                                let mut s3: Counts = Counts::new(Encoding::Utf8);
                                scan(&mut s3, c1v, w);
                                scan(&mut s3, mid_v, w);
                                assert!(s3.need == 0 && s3.lo == 128 && s3.hi == 191);
                                scan(&mut s3, nxt, w);
                                let f3: Counts = finish(&mut s3, w);
                                assert_eq!(f3.chars, want3.chars);
                                if w.lines {
                                    assert_eq!(f3.lines, want3.lines);
                                }
                                if w.bytes {
                                    assert_eq!(f3.bytes, want3.bytes);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    });
}

#[test]
fn fast_utf8_width_matches_char_width_across_all_unicode_scalar_values() {
    rt::testing::check(|| {
        for cp in 0u32..0xd800 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0xd800u32..0xe000 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for cp in 0xe000u32..0x110000 {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        for &cp in [
            0x110000u32,
            0x1fffffu32,
            0x3ffffffu32,
            0x7fffffffu32,
            0xffffffffu32,
        ]
        .iter()
        {
            assert_eq!(fast_utf8_width(cp), char_width(cp, Encoding::Utf8));
        }
        Ok(())
    });
}

#[test]
fn scan_chars_only_matches_ref_counts_across_utf8_span_max_16320_boundary() {
    rt::testing::check(|| {
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let lcm: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        };
        // Build lane-saturating 30-ASCII + 2-byte UTF-8 (32 B) blocks past 2 * UTF8_SPAN_MAX (32640).
        let mut base: Vec<u8> = Vec::new();
        for _i in 0u64..1030 {
            for _j in 0u64..30 {
                base.push(b'a');
            }
            base.push(0xc3);
            base.push(0xa9);
        }
        let bv = &base[..];
        for &sz in [
            16318u64, 16319, 16320, 16321, 16323, 16324, 16326, 32639, 32640, 32641, 32643,
        ]
        .iter()
        {
            let sub = &bv[..sz as usize];
            let want: Counts = ref_counts(sub, lcm, Encoding::Utf8);
            let got_m: Counts = counts_bytes(sub, m_only, Encoding::Utf8);
            assert_eq!(got_m.chars, want.chars);
            let got_lcm: Counts = counts_bytes(sub, lcm, Encoding::Utf8);
            assert!(
                got_lcm.chars == want.chars
                    && got_lcm.lines == want.lines
                    && got_lcm.bytes == want.bytes
            );
        }
        // Inject invalid byte 0xFF at offsets straddling 16320..=16326.
        for &pos in [16319u64, 16320, 16321, 16322, 16323, 16324, 16325, 16326].iter() {
            let mut mut_buf: Vec<u8> = Vec::new();
            for i in 0u64..16500 {
                mut_buf.push(if i == pos { 0xff } else { bv[i as usize] });
            }
            let mv = &mut_buf[..];
            let want: Counts = ref_counts(mv, m_only, Encoding::Utf8);
            let got: Counts = counts_bytes(mv, m_only, Encoding::Utf8);
            assert_eq!(got.chars, want.chars);
        }
        Ok(())
    });
}

#[test]
fn count_utf8_chars_simd_guards_degenerate_bounds_and_matches_step_on_1_6_byte_sequences() {
    rt::testing::check(|| {
        let empty: Vec<u8> = Vec::new();
        assert!(count_utf8_chars_simd(&empty, 0, 0) == (0, 0));
        assert!(count_utf8_chars_simd(&empty, 10, 20) == (10, 0));
        let mut short71: Vec<u8> = Vec::new();
        for _i in 0u64..71 {
            short71.push(b'a');
        }
        assert!(count_utf8_chars_simd(&short71, 0, 71) == (0, 0));
        let mut ok128: Vec<u8> = Vec::new();
        for _i in 0u64..128 {
            ok128.push(b'a');
        }
        assert!(count_utf8_chars_simd(&ok128, 128, 200) == (128, 0));
        assert!(count_utf8_chars_simd(&ok128, 50, 50) == (50, 0));
        assert!(count_utf8_chars_simd(&ok128, 50, 100) == (50, 0));
        // Sweep 2..6-byte valid, overlong, surrogate, and truncated sequences across offsets 58..=68.
        let seqs: Vec<Vec<u8>> = vec![
            vec![0xc1, 0xbf],
            vec![0xc2, 0x80],
            vec![0xc3, 0xa9],
            vec![0xe0, 0x9f, 0x80],
            vec![0xe0, 0xa0, 0x80],
            vec![0xed, 0x9f, 0xbf],
            vec![0xed, 0xa0, 0x80],
            vec![0xf0, 0x8f, 0x80, 0x80],
            vec![0xf0, 0x90, 0x80, 0x80],
            vec![0xf4, 0x8f, 0xbf, 0xbf],
            vec![0xf4, 0x90, 0x80, 0x80],
            vec![0xf7, 0xbf, 0xbf, 0xbf],
            vec![0xf8, 0x87, 0xbf, 0xbf, 0xbf],
            vec![0xf8, 0x88, 0x80, 0x80, 0x80],
            vec![0xfb, 0xbf, 0xbf, 0xbf, 0xbf],
            vec![0xfc, 0x83, 0xbf, 0xbf, 0xbf, 0xbf],
            vec![0xfc, 0x84, 0x80, 0x80, 0x80, 0x80],
            vec![0xfd, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf],
            vec![0xfe, 0x80, 0x80, 0x80, 0x80, 0x80],
            vec![0xff],
            vec![0x80, 0x80, 0x80, 0x80, 0x80, 0x80],
            vec![0xf0, 0x9f, 0x98, 0x41],
            vec![0xf8, 0x88, 0x80, 0x41],
        ];
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        for si in 0u64..seqs.len() as u64 {
            let sq = &seqs[si as usize];
            for off in 58u64..69 {
                let mut buf: Vec<u8> = Vec::new();
                for _i in 0u64..260 {
                    buf.push(b'x');
                }
                buf[0] = 0xff;
                buf[10] = 0xff;
                for k in 0u64..sq.len() as u64 {
                    buf[(off + k) as usize] = sq[k as usize];
                }
                let bv = &buf[..];
                let want: Counts = ref_counts(bv, m_only, Encoding::Utf8);
                let got: Counts = counts_bytes(bv, m_only, Encoding::Utf8);
                assert!(got.chars == want.chars && got.need == 0 && got.lo == 128 && got.hi == 191);
                // Also verify direct chunk-split right inside the sequence.
                for &cut in [off, off + 1, off + 2].iter() {
                    let mut c: Counts = Counts::new(Encoding::Utf8);
                    scan(&mut c, &bv[..cut as usize], m_only);
                    scan(&mut c, &bv[cut as usize..bv.len()], m_only);
                    let fin: Counts = finish(&mut c, m_only);
                    assert!(
                        fin.chars == want.chars && fin.need == 0 && fin.lo == 128 && fin.hi == 191
                    );
                }
            }
        }
        Ok(())
    });
}

#[test]
fn scan_max_line_utf8_only_and_invalid_simd_path_match_ref_counts_across_all_new_simd_ranges() {
    rt::testing::check(|| {
        let l_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let all: Wants = all_wants();
        // Degenerate guards for scan_max_line_utf8_invalid and resolve_hard_max_line64.
        let empty: Vec<u8> = Vec::new();
        let mut lp0: u64 = 3;
        let mut ml0: u64 = 5;
        assert_eq!(
            scan_max_line_utf8_invalid(&empty, 0, 0, &mut lp0, &mut ml0),
            0
        );
        assert!(lp0 == 3 && ml0 == 5);
        let mut w1z: u64 = 0;
        let mut w2z: u64 = 0;
        resolve_hard_max_line64(&empty, 0, 1, &mut w1z, &mut w2z);
        assert!(w1z == 0 && w2z == 0);
        // Sample every new SIMD width-classification range and boundary + invalid bytes.
        let samples: Vec<Vec<u8>> = vec![
            vec![0xc2, 0x80],
            vec![0xc2, 0x9f],
            vec![0xc2, 0xa0],
            vec![0xc2, 0xa1],
            vec![0xc2, 0xbf],
            vec![0xcd, 0x80],
            vec![0xcd, 0xaf],
            vec![0xcd, 0xb0],
            vec![0xd7, 0x90],
            vec![0xd7, 0xaa],
            vec![0xd7, 0xab],
            vec![0xd8, 0x9f],
            vec![0xd8, 0xa0],
            vec![0xd8, 0xbf],
            vec![0xd9, 0x80],
            vec![0xd9, 0x8a],
            vec![0xd9, 0x8b],
            vec![0xe2, 0x80, 0x80],
            vec![0xe2, 0x80, 0x8a],
            vec![0xe2, 0x80, 0x8b],
            vec![0xe2, 0x80, 0x8f],
            vec![0xe2, 0x80, 0x90],
            vec![0xe2, 0x80, 0xa7],
            vec![0xe2, 0x80, 0xa8],
            vec![0xe2, 0x80, 0xae],
            vec![0xe2, 0x80, 0xaf],
            vec![0xe2, 0x80, 0xbf],
            vec![0xe2, 0x82, 0xac],
            vec![0xe2, 0x84, 0xa2],
            vec![0xe2, 0x8b, 0xbf],
            vec![0xe2, 0x94, 0x80],
            vec![0xe2, 0x96, 0xbf],
            vec![0xe3, 0x80, 0x80],
            vec![0xe3, 0x80, 0x81],
            vec![0xe3, 0x80, 0xa9],
            vec![0xe3, 0x80, 0xaa],
            vec![0xe3, 0x80, 0xae],
            vec![0xe3, 0x80, 0xbe],
            vec![0xe3, 0x80, 0xbf],
            vec![0xef, 0xb8, 0x80],
            vec![0xef, 0xb8, 0x8f],
            vec![0xef, 0xb8, 0x90],
            vec![0xef, 0xbc, 0x81],
            vec![0xef, 0xbc, 0xbf],
            vec![0xef, 0xbd, 0x80],
            vec![0xef, 0xbd, 0xa0],
            vec![0xef, 0xbd, 0xa1],
            vec![0xf0, 0x9f, 0x98, 0x80],
            vec![0xf0, 0x9f, 0x99, 0x8f],
            vec![0xf0, 0x9f, 0x99, 0x90],
            vec![0xf0, 0x9f, 0xa6, 0x80],
            vec![0xf0, 0x9f, 0xa7, 0xbf],
        ];
        for si in 0u64..samples.len() as u64 {
            let sq = &samples[si as usize];
            for &off in [60u64, 61, 62, 63, 64].iter() {
                // Pure valid buffer
                let mut vbuf: Vec<u8> = Vec::new();
                for _i in 0u64..140 {
                    vbuf.push(b'a');
                }
                for k in 0u64..sq.len() as u64 {
                    vbuf[(off + k) as usize] = sq[k as usize];
                }
                vbuf[100] = b'\n';
                let vv = &vbuf[..];
                let want_v: Counts = ref_counts(vv, all, Encoding::Utf8);
                assert_eq!(
                    counts_bytes(vv, l_only, Encoding::Utf8).max_line,
                    want_v.max_line
                );
                let got_va: Counts = counts_bytes(vv, all, Encoding::Utf8);
                assert!(
                    got_va.max_line == want_v.max_line
                        && got_va.words == want_v.words
                        && got_va.chars == want_v.chars
                        && got_va.lines == want_v.lines
                );
                // Invalid-prefixed buffer triggering scan_max_line_utf8_invalid (including tab/CR/FF + 5-byte seq)
                let mut ibuf: Vec<u8> = Vec::new();
                for _i in 0u64..200 {
                    ibuf.push(b'b');
                }
                ibuf[2] = 0xff;
                ibuf[5] = b'\t';
                ibuf[20] = 0xf8;
                ibuf[21] = 0x88;
                ibuf[22] = 0x80;
                ibuf[23] = 0x80;
                ibuf[24] = 0x80;
                ibuf[30] = 12;
                for k in 0u64..sq.len() as u64 {
                    ibuf[(off + k) as usize] = sq[k as usize];
                }
                ibuf[90] = b'\r';
                let iv = &ibuf[..];
                let want_i: Counts = ref_counts(iv, all, Encoding::Utf8);
                assert_eq!(
                    counts_bytes(iv, l_only, Encoding::Utf8).max_line,
                    want_i.max_line
                );
                let got_ia: Counts = counts_bytes(iv, all, Encoding::Utf8);
                assert!(
                    got_ia.max_line == want_i.max_line
                        && got_ia.words == want_i.words
                        && got_ia.chars == want_i.chars
                );
            }
        }
        Ok(())
    });
}

pub(crate) fn ref_word_starts(wm: u64, len: u64, prev_word: u64) -> (u64, u64) {
    let mut prev: u64 = prev_word & 1;
    let mut starts: u64 = 0;
    let mut i: u64 = 0;
    while i < len {
        let cur: u64 = (wm >> i) & 1;
        if cur == 1 && prev == 0 {
            starts += 1;
        }
        prev = cur;
        i += 1;
    }
    (starts, prev)
}

#[test]
fn shared_count_word_starts_handles_empty_partial_full_and_split_spans() {
    rt::testing::check(|| {
        let masks: [u64; 8] = [
            0,
            u64::MAX,
            0x5555_5555_5555_5555,
            0xaaaa_aaaa_aaaa_aaaa,
            0x8000_0000_0000_0001,
            0x0000_0001_8000_0000,
            0xc003_00f0_0f00_300c,
            0x1234_5678_9abc_def0,
        ];
        for mi in 0..8u64 {
            let wm: u64 = masks[mi as usize];
            for prev in 0..2u64 {
                let (e_s, e_p): (u64, u64) = count_word_starts(wm, 0, prev);
                assert!(e_s == 0 && e_p == prev);
                for len in 0..65u64 {
                    let (gs, gp): (u64, u64) = count_word_starts(wm, len, prev);
                    let (rs, rp): (u64, u64) = ref_word_starts(wm, len, prev);
                    assert!(gs == rs && gp == rp);
                    let (rs2, rp2): (u64, u64) = count_word_starts(shr(wm, len), 64 - len, gp);
                    let (fs, fp): (u64, u64) = count_word_starts(wm, 64, prev);
                    assert!(gs + rs2 == fs && rp2 == fp);
                }
            }
        }
        // High bits in `prev_word` overlapping set lanes of `wm` (including `len == 0`) are masked to bit 0.
        let dirty_prevs: [u64; 6] = [2, 3, 4, 5, 0xffff_ffff_ffff_fffe, u64::MAX];
        let overlap_masks: [u64; 6] = [0x00, 0x02, 0x05, 0x07, 0x15, 0x5555_5555_5555_5555];
        let overlap_lens: [u64; 5] = [0, 1, 3, 5, 64];
        for pi in 0..6u64 {
            let dirty: u64 = dirty_prevs[pi as usize];
            let bit0: u64 = dirty & 1;
            for mi in 0..6u64 {
                let wm: u64 = overlap_masks[mi as usize];
                let (zs, zp): (u64, u64) = count_word_starts(wm, 0, dirty);
                assert!(zs == 0 && zp == bit0);
                for li in 0..5u64 {
                    let len: u64 = overlap_lens[li as usize];
                    let (gs, gp): (u64, u64) = count_word_starts(wm, len, dirty);
                    let (rs, rp): (u64, u64) = ref_word_starts(wm, len, dirty);
                    assert!(gs == rs && gp == rp);
                }
            }
        }
        // Empty intermediate chunks preserve `in_word` across all word scanners (including max-line).
        let sample: &[u8] = b"alpha beta\tgamma\ndelta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega\n\xc2\xa0tail\xe3\x80\x80end";
        let wants_list: [Wants; 6] = [
            Wants {
                lines: false,
                words: true,
                bytes: false,
                chars: false,
                max_line: false,
            },
            Wants {
                lines: true,
                words: true,
                bytes: false,
                chars: false,
                max_line: false,
            },
            Wants {
                lines: false,
                words: true,
                bytes: false,
                chars: true,
                max_line: false,
            },
            Wants {
                lines: true,
                words: true,
                bytes: false,
                chars: true,
                max_line: false,
            },
            Wants {
                lines: false,
                words: true,
                bytes: false,
                chars: false,
                max_line: true,
            },
            all_wants(),
        ];
        let sizes: [u64; 8] = [1, 2, 7, 31, 32, 63, 64, 65];
        for wi in 0..6u64 {
            let w: Wants = wants_list[wi as usize];
            let ref_u: Counts = ref_counts(sample, w, Encoding::Utf8);
            let ref_s: Counts = ref_counts(sample, w, Encoding::Single);
            for si in 0..8u64 {
                let sz: u64 = sizes[si as usize];
                let mut cu: Counts = Counts::new(Encoding::Utf8);
                let mut cs: Counts = Counts::new(Encoding::Single);
                let mut at: u64 = 0;
                while at < sample.len() as u64 {
                    let end: u64 = if sample.len() as u64 - at < sz {
                        sample.len() as u64
                    } else {
                        at + sz
                    };
                    scan(&mut cu, b"", w);
                    scan(&mut cu, &sample[at as usize..end as usize], w);
                    scan(&mut cs, b"", w);
                    scan(&mut cs, &sample[at as usize..end as usize], w);
                    at = end;
                }
                let fu: Counts = finish(&mut cu, w);
                let fs: Counts = finish(&mut cs, w);
                assert!(
                    fu.words == ref_u.words
                        && fu.lines == ref_u.lines
                        && fu.chars == ref_u.chars
                        && fu.max_line == ref_u.max_line
                );
                assert!(
                    fs.words == ref_s.words
                        && fs.lines == ref_s.lines
                        && fs.chars == ref_s.chars
                        && fs.max_line == ref_s.max_line
                );
            }
        }
        Ok(())
    });
}

#[test]
fn all_three_ascii_line_width_scanners_agree_with_step_on_bytes_0x00_0x7f() {
    rt::testing::check(|| {
        let l_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let lwl: Wants = Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let all: Wants = all_wants();
        // Exercise every byte 0x00..=0x7f at every tab-stop column offset 0..=7 inside 128-byte blocks
        // (two full 64-byte SIMD iterations across scan_max_line_single x2, utf8_only, utf8_all).
        for col in 0..8u64 {
            let mut buf: Vec<u8> = Vec::new();
            for b in 0..128u64 {
                buf.push(b'\n');
                for _p in 0..col {
                    buf.push(b'a');
                }
                buf.push(b as u8);
                buf.push(b'z');
                if (b & 7) == 0 {
                    buf.push(b'\t');
                }
                buf.push(b'!');
            }
            // Pad to ensure both 64-byte SIMD blocks and tail run.
            for _k in 0..17u64 {
                buf.push(b'x');
            }
            let v = &buf[..];
            let rs_l: Counts = ref_counts(v, l_only, Encoding::Single);
            let rs_all: Counts = ref_counts(v, lwl, Encoding::Single);
            let ru_l: Counts = ref_counts(v, l_only, Encoding::Utf8);
            let ru_all: Counts = ref_counts(v, all, Encoding::Utf8);
            assert_eq!(
                counts_bytes(v, l_only, Encoding::Single).max_line,
                rs_l.max_line
            );
            let gs: Counts = counts_bytes(v, lwl, Encoding::Single);
            assert!(
                gs.max_line == rs_all.max_line
                    && gs.lines == rs_all.lines
                    && gs.words == rs_all.words
            );
            assert_eq!(
                counts_bytes(v, l_only, Encoding::Utf8).max_line,
                ru_l.max_line
            );
            let gu: Counts = counts_bytes(v, all, Encoding::Utf8);
            assert!(
                gu.max_line == ru_all.max_line
                    && gu.lines == ru_all.lines
                    && gu.words == ru_all.words
                    && gu.chars == ru_all.chars
            );
            assert_eq!(rs_l.max_line, ru_l.max_line);
        }
        // Check explicit control and boundary bytes (\t, \n, \x0b, \x0c, \r, 0x00, 0x1f, 0x20, 0x7e, 0x7f)
        // across exact 64-byte single-byte blocks with chunk splits and empty chunks.
        let mut edge: Vec<u8> = Vec::new();
        let specials: [u8; 10] = [
            0x00, b'\t', b'\n', 0x0b, 0x0c, b'\r', 0x1f, 0x20, 0x7e, 0x7f,
        ];
        for _rep in 0..12u64 {
            for si in 0..10u64 {
                edge.push(b'a');
                edge.push(specials[si as usize]);
                edge.push(b'b');
            }
        }
        let ev = &edge[..];
        let er_s: Counts = ref_counts(ev, lwl, Encoding::Single);
        let er_u: Counts = ref_counts(ev, all, Encoding::Utf8);
        let splits: [u64; 9] = [1, 7, 8, 9, 31, 32, 63, 64, 65];
        for pi in 0..9u64 {
            let sz: u64 = splits[pi as usize];
            assert_eq!(
                chunked_bytes(ev, sz, l_only, Encoding::Single).max_line,
                er_s.max_line
            );
            let gs: Counts = chunked_bytes(ev, sz, lwl, Encoding::Single);
            assert!(
                gs.max_line == er_s.max_line && gs.lines == er_s.lines && gs.words == er_s.words
            );
            assert_eq!(
                chunked_bytes(ev, sz, l_only, Encoding::Utf8).max_line,
                er_u.max_line
            );
            let gu: Counts = chunked_bytes(ev, sz, all, Encoding::Utf8);
            assert!(
                gu.max_line == er_u.max_line
                    && gu.lines == er_u.lines
                    && gu.words == er_u.words
                    && gu.chars == er_u.chars
            );
        }
        // Isolated per-byte 64-byte check so no byte's width can be masked by a longer sibling line.
        for col in 0..8u64 {
            for b in 0..128u64 {
                let mut one: [u8; 64] = [0u8; 64];
                for p in 0..col {
                    one[p as usize] = b'a';
                }
                one[col as usize] = b as u8;
                one[(col + 1) as usize] = b'z';
                let want_l: u64 = ref_counts(&one[..64], l_only, Encoding::Single).max_line;
                assert_eq!(
                    counts_bytes(&one[..64], l_only, Encoding::Single).max_line,
                    want_l
                );
                assert_eq!(
                    counts_bytes(&one[..64], lwl, Encoding::Single).max_line,
                    want_l
                );
                assert_eq!(
                    counts_bytes(&one[..64], l_only, Encoding::Utf8).max_line,
                    want_l
                );
                assert_eq!(
                    counts_bytes(&one[..64], all, Encoding::Utf8).max_line,
                    want_l
                );
            }
        }
        // Pure printable + line-end 64-byte blocks hit the `(width | ends) == u64.MAX` fast path.
        let fast_ends: [u8; 5] = [b'\n', 0x0c, b'\r', b' ', b'~'];
        for fi in 0..5u64 {
            for pos in 0..64u64 {
                let mut blk: [u8; 64] = [b'a'; 64];
                blk[pos as usize] = fast_ends[fi as usize];
                let want_l: u64 = ref_counts(&blk[..64], l_only, Encoding::Single).max_line;
                assert_eq!(
                    counts_bytes(&blk[..64], l_only, Encoding::Single).max_line,
                    want_l
                );
                assert_eq!(
                    counts_bytes(&blk[..64], lwl, Encoding::Single).max_line,
                    want_l
                );
                assert_eq!(
                    counts_bytes(&blk[..64], l_only, Encoding::Utf8).max_line,
                    want_l
                );
                assert_eq!(
                    counts_bytes(&blk[..64], all, Encoding::Utf8).max_line,
                    want_l
                );
            }
        }
        // Single-byte locale treats high bytes 0x80..=0xff as width 0 without ending a line.
        // Check each high byte in isolation across tab-stop columns 0..=7 with leading `'a'`s and
        // trailing `"zz"` inside a 64-byte block so a spurious `linepos` reset (e.g. on
        // 0x85/0x8a/0x8c/0x8d) cannot hide behind trailing bytes; also exercise the `tab != 0` path.
        for col in 0..8u64 {
            for b in 128..256u64 {
                let mut one: [u8; 64] = [0u8; 64];
                for p in 0..col {
                    one[p as usize] = b'a';
                }
                one[col as usize] = b as u8;
                one[(col + 1) as usize] = b'z';
                one[(col + 2) as usize] = b'z';
                let want_s: Counts = ref_counts(&one[..64], lwl, Encoding::Single);
                assert_eq!(
                    counts_bytes(&one[..64], l_only, Encoding::Single).max_line,
                    want_s.max_line
                );
                let gs: Counts = counts_bytes(&one[..64], lwl, Encoding::Single);
                assert!(
                    gs.max_line == want_s.max_line
                        && gs.lines == want_s.lines
                        && gs.words == want_s.words
                );
                one[(col + 1) as usize] = b'\t';
                let want_t: Counts = ref_counts(&one[..64], lwl, Encoding::Single);
                assert_eq!(
                    counts_bytes(&one[..64], l_only, Encoding::Single).max_line,
                    want_t.max_line
                );
                let gt: Counts = counts_bytes(&one[..64], lwl, Encoding::Single);
                assert!(
                    gt.max_line == want_t.max_line
                        && gt.lines == want_t.lines
                        && gt.words == want_t.words
                );
            }
        }
        // Combined high-byte buffer with leading and trailing `'a'`s (two 64-byte blocks + tail),
        // plus a `< 64` tail-only input with line-end lookalikes, 0xa0 (NBSP), and a tab.
        let mut hi: Vec<u8> = Vec::new();
        for _k in 0..10u64 {
            hi.push(b'a');
        }
        for b in 128..256u64 {
            hi.push(b as u8);
        }
        for _k in 0..10u64 {
            hi.push(b'a');
        }
        let hv = &hi[..];
        let hi_ref: Counts = ref_counts(hv, lwl, Encoding::Single);
        assert_eq!(
            counts_bytes(hv, l_only, Encoding::Single).max_line,
            hi_ref.max_line
        );
        let hi_lwl: Counts = counts_bytes(hv, lwl, Encoding::Single);
        assert!(
            hi_lwl.max_line == hi_ref.max_line
                && hi_lwl.lines == hi_ref.lines
                && hi_lwl.words == hi_ref.words
        );
        let hi_tail: &[u8] = b"aaa\x80\x85\x8a\x8c\x8d\xa0\t\xfe\xffzz";
        let tail_ref: Counts = ref_counts(hi_tail, lwl, Encoding::Single);
        assert_eq!(
            counts_bytes(hi_tail, l_only, Encoding::Single).max_line,
            tail_ref.max_line
        );
        let tail_lwl: Counts = counts_bytes(hi_tail, lwl, Encoding::Single);
        assert!(
            tail_lwl.max_line == tail_ref.max_line
                && tail_lwl.lines == tail_ref.lines
                && tail_lwl.words == tail_ref.words
        );
        Ok(())
    });
}

pub(crate) fn check_mask64(mask: u64, base: u32, target: u64) {
    for i in 0..64u64 {
        let bit: bool = ((mask >> i) & 1) != 0;
        let want: bool = char_width(base + i as u32, Encoding::Utf8) == target;
        assert!(bit == want);
    }
}

#[test]
fn generated_width_bitmasks_match_char_width_for_every_covered_scalar() {
    rt::testing::check(|| {
        check_mask64(DEV_W0_0, 0x0900, 0);
        check_mask64(DEV_W0_1, 0x0940, 0);
        for cp in 0x0900u32..0x0980 {
            assert!(char_width(cp, Encoding::Utf8) <= 1);
        }
        for i in 0..30u64 {
            let base: u32 = 0x0080 + ((i as u32) << 6u32);
            check_mask64(LAT_W0[i as usize], base, 0);
        }
        for cp in 0x0080u32..0x0800 {
            assert!(char_width(cp, Encoding::Utf8) <= 1);
        }
        for i in 0..4u64 {
            let base: u32 = 0x3000 + ((i as u32) << 6u32);
            check_mask64(KANA_W2[i as usize], base, 2);
            check_mask64(KANA_W0[i as usize], base, 0);
            assert_eq!((KANA_W2[i as usize] & KANA_W0[i as usize]), 0);
        }
        for i in 0..32u64 {
            let base: u32 = 0x1f300 + ((i as u32) << 6u32);
            check_mask64(EMO_W2[i as usize], base, 2);
        }
        for cp in 0x1f300u32..0x1fb00 {
            let w: u64 = char_width(cp, Encoding::Utf8);
            assert!((w == 1 || w == 2));
        }
        for i in 0..7u64 {
            let base: u32 = 0x2600 + ((i as u32) << 6u32);
            check_mask64(SYM_W2[i as usize], base, 2);
        }
        for cp in 0x2600u32..0x27c0 {
            let w: u64 = char_width(cp, Encoding::Utf8);
            assert!((w == 1 || w == 2));
        }
        Ok(())
    });
}

#[test]
fn width_data_and_lookup_helpers_match_char_width_exhaustively() {
    rt::testing::check(|| {
        assert_eq!(encode_width_bits(0), 0);
        assert_eq!(encode_width_bits(1), 1);
        assert_eq!(encode_width_bits(2), 3);
        assert_eq!(encode_width_bits(3), 0);
        assert_eq!(encode_width_bits(u64::MAX), 0);
        assert_eq!(WIDTH_DATA.len() as u64, 20544);
        for cp in 0x0080u32..0x0800 {
            let b0: u32 = 0xc0 | (cp >> 6u32);
            let b1: u32 = 0x80 | (cp & 0x3f);
            let w: u32 = b0 | (b1 << 8u32) | (0xbfu32 << 16u32);
            let enc: u64 = lookup_width_bmp_enc(w);
            assert_eq!(((enc & 1) + (enc >> 1u64)), char_width(cp, Encoding::Utf8));
        }
        for cp in 0x0800u32..0x10000 {
            if cp >= 0xd800 && cp <= 0xdfff {
                continue;
            }
            let b0: u32 = 0xe0 | (cp >> 12u32);
            let b1: u32 = 0x80 | ((cp >> 6u32) & 0x3f);
            let b2: u32 = 0x80 | (cp & 0x3f);
            let w: u32 = b0 | (b1 << 8u32) | (b2 << 16u32);
            let enc: u64 = lookup_width_bmp_enc(w);
            assert_eq!(((enc & 1) + (enc >> 1u64)), char_width(cp, Encoding::Utf8));
        }
        for cp in 0x1f000u32..0x20000 {
            let b2: u64 = ((cp >> 6u32) & 0x3f) as u64;
            let b3: u64 = (cp & 0x3f) as u64;
            let slot: u64 = WIDTH_DATA[(WIDTH_F09F_OFF + b2) as usize] as u64;
            let enc: u64 = WIDTH_DATA[((slot << 6u64) | b3) as usize] as u64;
            assert_eq!(((enc & 1) + (enc >> 1u64)), char_width(cp, Encoding::Utf8));
        }
        let nonbmp: [u32; 6] = [0x10000, 0x20000, 0x30000, 0xe0001, 0xe0100, 0x10ffff];
        for i in 0u64..nonbmp.len() as u64 {
            let cp: u32 = nonbmp[i as usize];
            let b0: u32 = 0xf0 | (cp >> 18u32);
            let b1: u32 = 0x80 | ((cp >> 12u32) & 0x3f);
            let b2: u32 = 0x80 | ((cp >> 6u32) & 0x3f);
            let b3: u32 = 0x80 | (cp & 0x3f);
            let enc: u64 =
                lookup_width_nonbmp_cold(b0 | (b1 << 8u32) | (b2 << 16u32) | (b3 << 24u32));
            assert_eq!(((enc & 1) + (enc >> 1u64)), char_width(cp, Encoding::Utf8));
        }
        // Out-of-range codepoints (`>= U+110000`) and raw surrogate/all-ones bit patterns decode to 0.
        assert_eq!(lookup_width_nonbmp_cold(0x808090f4), 0);
        assert_eq!(lookup_width_nonbmp_cold(0xffffffff), 0);
        // `resolve_hard_max_line64` clears stale `w2` bits inside `hard`.
        let mut stale: Vec<u8> = vec![b'a'; 67];
        stale[0] = 0xc3;
        stale[1] = 0xa9;
        let mut sw1: u64 = 0;
        let mut sw2: u64 = 1;
        resolve_hard_max_line64(&stale, 0, 1, &mut sw1, &mut sw2);
        assert!(sw1 == 1 && sw2 == 0);
        Ok(())
    });
}

#[test]
fn wide_space_nibble32_and_pack_wide_space_64_match_all_19_sequences_and_carry_edges() {
    rt::testing::check(|| {
        let v_0f: U8x32 = U8x32::splat(0x0f);
        let (znb, ztr): (u32, u32) = wide_space_nibble32(
            U8x32::splat(b'a'),
            U8x32::splat(b'a' & 0x0f),
            U8x32::splat(b'b'),
            U8x32::splat(b'c'),
        );
        assert!(znb == 0 && ztr == 0);
        let (nb_hit, nb_tr): (u32, u32) = wide_space_nibble32(
            U8x32::splat(0xc2),
            U8x32::splat(0xc2) & v_0f,
            U8x32::splat(0xa0),
            U8x32::splat(0x00),
        );
        assert!(nb_hit == 0xffffffff && nb_tr == 0);
        let (nb_miss, _): (u32, u32) = wide_space_nibble32(
            U8x32::splat(0xc2),
            U8x32::splat(0xc2) & v_0f,
            U8x32::splat(0xa1),
            U8x32::splat(0x80),
        );
        assert_eq!(nb_miss, 0);
        for b2 in 0u32..256 {
            let bv: u8 = b2 as u8;
            let (_, t80): (u32, u32) = wide_space_nibble32(
                U8x32::splat(0xe2),
                U8x32::splat(0x02),
                U8x32::splat(0x80),
                U8x32::splat(bv),
            );
            let want80: bool = (bv >= 0x80 && bv <= 0x8a) || bv == 0xa8 || bv == 0xa9 || bv == 0xaf;
            assert_eq!(t80, (if want80 { 0xffffffff } else { 0 }));
            let (_, t81): (u32, u32) = wide_space_nibble32(
                U8x32::splat(0xe2),
                U8x32::splat(0x02),
                U8x32::splat(0x81),
                U8x32::splat(bv),
            );
            let want81: bool = bv == 0x9f || bv == 0xa0;
            assert_eq!(t81, (if want81 { 0xffffffff } else { 0 }));
        }
        let (_, te1): (u32, u32) = wide_space_nibble32(
            U8x32::splat(0xe1),
            U8x32::splat(0x01),
            U8x32::splat(0x9a),
            U8x32::splat(0x80),
        );
        let (_, te3): (u32, u32) = wide_space_nibble32(
            U8x32::splat(0xe3),
            U8x32::splat(0x03),
            U8x32::splat(0x80),
            U8x32::splat(0x80),
        );
        assert!(te1 == 0xffffffff && te3 == 0xffffffff);
        let (w0, c0): (u64, u64) = pack_wide_space_64(0, 0, 0, 0);
        assert!(w0 == 0 && c0 == 0);
        let (w1, c1): (u64, u64) = pack_wide_space_64(1, 0, 0x80000000, 0);
        assert!(w1 == (3 | (1u64 << 63u64)) && c1 == 1);
        let (w2, c2): (u64, u64) = pack_wide_space_64(0, 0, 0, 0x40000000);
        assert!(w2 == (3u64 << 62u64) && c2 == 1);
        let (w3, c3): (u64, u64) = pack_wide_space_64(0, 0, 0, 0x80000000);
        assert!(w3 == (1u64 << 63u64) && c3 == 3);
        Ok(())
    });
}

#[test]
fn new_utf_8_scan_helpers_handle_degenerate_bounds_and_chunk_split_6_byte_sequences() {
    rt::testing::check(|| {
        let empty: &[u8] = b"";
        let short: &[u8] = b"ab";
        let mut w: u64 = 7;
        let mut l: u64 = 3;
        let mut pw: u64 = 5;
        assert_eq!(
            scan_words_utf8_wide(empty, 0, 0, true, &mut w, &mut l, &mut pw),
            0
        );
        assert_eq!(
            scan_words_utf8_wide(short, 0, 2, false, &mut w, &mut l, &mut pw),
            0
        );
        assert_eq!(
            scan_words_utf8_wide_cold(b"1234567890", 5, 4, true, &mut w, &mut l, &mut pw),
            5
        );
        let buf70: Vec<u8> = vec![b'a'; 70];
        assert_eq!(
            scan_words_utf8_wide(&buf70, 0, 69, false, &mut w, &mut l, &mut pw),
            0
        );
        assert_eq!(
            scan_words_utf8_wide(&buf70, 5, 68, false, &mut w, &mut l, &mut pw),
            5
        );
        assert_eq!(
            scan_words_utf8_wide(&buf70, 100, 100, false, &mut w, &mut l, &mut pw),
            100
        );
        assert!(w == 7 && l == 3 && pw == 5);
        let mut lp: u64 = 2;
        let mut ml: u64 = 9;
        assert_eq!(
            scan_max_line_utf8_valid_span(empty, 0, 0, &mut lp, &mut ml),
            0
        );
        assert_eq!(
            scan_max_line_utf8_valid_span(&buf70, 10, 5, &mut lp, &mut ml),
            10
        );
        assert_eq!(
            scan_max_line_utf8_valid_span(&buf70, 4, 70, &mut lp, &mut ml),
            4
        );
        assert_eq!(
            scan_max_line_utf8_valid_span(&buf70, 0, 1000, &mut lp, &mut ml),
            0
        );
        assert_eq!(
            scan_max_line_utf8_valid_span(&buf70, u64::MAX, u64::MAX, &mut lp, &mut ml),
            u64::MAX
        );
        let mut c_na: Counts = Counts::new(Encoding::Utf8);
        let mut cap: u64 = 0;
        let mut bad: u64 = u64::MAX;
        assert_eq!(
            scan_max_line_utf8_nonascii(empty, 0, &mut c_na, &mut lp, &mut ml, &mut cap, &mut bad),
            0
        );
        assert_eq!(
            scan_max_line_utf8_nonascii_cold(
                &buf70, 0, &mut c_na, &mut lp, &mut ml, &mut cap, &mut bad
            ),
            0
        );
        assert!(lp == 2 && ml == 9);
        let mut rw1: u64 = 0x55;
        let mut rw2: u64 = 0xaa;
        resolve_hard_max_line64(empty, 0, 1, &mut rw1, &mut rw2);
        resolve_hard_max_line64(&buf70, 0, 0, &mut rw1, &mut rw2);
        resolve_hard_max_line64(&buf70, 4, 1, &mut rw1, &mut rw2);
        resolve_hard_max_line64(&buf70, 100, 1, &mut rw1, &mut rw2);
        assert!(rw1 == 0x55 && rw2 == 0xaa);
        let mut c_empty: Counts = Counts::new(Encoding::Utf8);
        scan_words_chars_utf8(&mut c_empty, empty, true);
        assert!(c_empty.words == 0 && c_empty.chars == 0 && c_empty.lines == 0);
        let mut c_asc: Counts = Counts::new(Encoding::Utf8);
        scan_max_line_utf8_all(&mut c_asc, b"hello world\n", all_wants());
        let _ = finish(&mut c_asc, all_wants());
        assert!(c_asc.lines == 1 && c_asc.words == 2 && c_asc.chars == 12 && c_asc.max_line == 11);
        // 6-byte Linux sequence placed at offset 63..69 of a 69-byte first chunk (`n - 6 == 63`),
        // plus a mid-sequence split at offset 66 below.
        let mut split: Vec<u8> = vec![b'a'; 63];
        split.push(0xfc);
        split.push(0x84);
        split.push(0x80);
        split.push(0x80);
        split.push(0x80);
        split.push(0x80);
        split.push(b' ');
        split.push(b'b');
        split.push(10);
        let sv = &split[..];
        let wm: Wants = Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let want: Counts = ref_counts(sv, all_wants(), Encoding::Utf8);
        let mut c_wm: Counts = Counts::new(Encoding::Utf8);
        scan_words_chars_utf8(&mut c_wm, &sv[..69], true);
        scan_words_chars_utf8(&mut c_wm, &sv[69..sv.len()], true);
        let _ = finish(&mut c_wm, wm);
        assert!(c_wm.lines == want.lines && c_wm.words == want.words && c_wm.chars == want.chars);
        let mut c_all: Counts = Counts::new(Encoding::Utf8);
        scan_max_line_utf8_all(&mut c_all, &sv[..69], all_wants());
        scan_max_line_utf8_all(&mut c_all, &sv[69..sv.len()], all_wants());
        let _ = finish(&mut c_all, all_wants());
        assert!(
            c_all.lines == want.lines
                && c_all.words == want.words
                && c_all.chars == want.chars
                && c_all.max_line == want.max_line
        );
        let mut c_mid: Counts = Counts::new(Encoding::Utf8);
        scan_max_line_utf8_all(&mut c_mid, &sv[..66], all_wants());
        scan_max_line_utf8_all(&mut c_mid, &sv[66..sv.len()], all_wants());
        let _ = finish(&mut c_mid, all_wants());
        assert!(
            c_mid.lines == want.lines
                && c_mid.words == want.words
                && c_mid.chars == want.chars
                && c_mid.max_line == want.max_line
        );
        Ok(())
    });
}

#[test]
fn count_stripes_nl_and_helpers_guard_degenerate_bounds_missing_delimiters_and_match_ref_counts() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        {
            let _layer_291 = rt::sys::SystemFs::provide();
            let _layer_292 = rt::sys::SystemEnv::provide();
            let _layer_293 = rt::sys::stdio::Null::provide();

            assert!(matches!(find_newline_cut(-1, 0, 100), None));
            assert!(matches!(
                count_stripe_nl(-1, 0, 10, 10, all, Encoding::Utf8),
                None
            ));
            {
                let _layer_280 = rt::tasks::deterministic();

                assert!(matches!(
                    count_stripes_nl(-1, 100, all, Encoding::Utf8, 2),
                    None
                ));
            }
            {
                let td: TempDir = rt::TempDir::with_prefix("bwc-nl-stripe")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let root: Str = rt::TempDir::path(td);
                let path: Str = rt::text(&[&root, &"/mixed.bin"]);
                let mut sample: Vec<u8> = Vec::new();
                let line: &[u8] = b"hello \xc3\xa9 \xe4\xb8\x96\xe7\x95\x8c \xf0\x9f\x9a\x80 \xe3\x80\x80\xff\xfe\tcol\n";
                for _i in 0u64..600 {
                    for j in 0u64..line.len() as u64 {
                        sample.push(line[j as usize]);
                    }
                }
                sample.push(b'e');
                sample.push(b'n');
                sample.push(b'd');
                let sv = &sample[..];
                let flen: u64 = sv.len() as u64;
                {
                    let wf: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
                    let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                    rt::os::write_all(wf, sv)?;
                }
                let path_b: Vec<u8> = path.as_bytes().to_vec();
                let fd: Fd = open_read_path(&path_b)?;
                let end_283__ = 'defer_283: {
                    let raw: i32 = fd.raw;
                    assert!(matches!(find_newline_cut(raw, flen, flen), None));
                    assert!(matches!(find_newline_cut(raw, u64::MAX, u64::MAX), None));
                    assert!(matches!(
                        find_newline_cut(raw, 0x8000_0000_0000_0000, u64::MAX),
                        None
                    ));
                    assert!(matches!(find_newline_cut(raw, 5, 3), None));
                    assert!(matches!(
                        count_stripe_nl(raw, 10, 5, flen, all, Encoding::Utf8),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_nl(raw, 0, flen + 1, flen, all, Encoding::Utf8),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_nl(raw, 0, flen + 1, flen + 1, all, Encoding::Utf8),
                        None
                    ));
                    // Non-final stripe ending on non-newline byte (`'h'` at index 0) must return `.None`.
                    assert!(matches!(
                        count_stripe_nl(raw, 0, 1, flen, all, Encoding::Utf8),
                        None
                    ));
                    // Empty stripe `lo == hi` succeeds with zeros.
                    let emp_s = count_stripe_nl(raw, 5, 5, flen, all, Encoding::Utf8);
                    assert!(matches!(emp_s, Some(ec) if ec.lines == 0 && ec.bytes == 0));
                    let want_u: Counts = ref_counts(sv, all, Encoding::Utf8);
                    let want_c: Counts = ref_counts(sv, all, Encoding::Single);
                    {
                        let _layer_285 = rt::tasks::deterministic();

                        assert!(matches!(
                            count_stripes_nl(raw, flen, all, Encoding::Utf8, 0),
                            None
                        ));
                        assert!(matches!(
                            count_stripes_nl(raw, flen, all, Encoding::Utf8, 1),
                            None
                        ));
                        assert!(matches!(
                            count_stripes_nl(raw, flen, all, Encoding::Utf8, MAX_STRIPES + 1),
                            None
                        ));
                        assert!(matches!(
                            count_stripes_nl(raw, flen, all, Encoding::Utf8, u64::MAX),
                            None
                        ));
                        assert!(matches!(
                            count_stripes_nl(raw, 2, all, Encoding::Utf8, 3),
                            None
                        ));
                        for w_n in 2u64..=MAX_STRIPES {
                            let ru = count_stripes_nl(raw, flen, all, Encoding::Utf8, w_n);
                            assert!(
                                matches!(ru, Some(gu) if gu.lines == want_u.lines && gu.words == want_u.words && gu.bytes == want_u.bytes && gu.chars == want_u.chars && gu.max_line == want_u.max_line)
                            );
                            let rc = count_stripes_nl(raw, flen, all, Encoding::Single, w_n);
                            assert!(
                                matches!(rc, Some(gc) if gc.lines == want_c.lines && gc.words == want_c.words && gc.bytes == want_c.bytes && gc.max_line == want_c.max_line)
                            );
                        }
                    }
                    {
                        let ru = count_stripes_nl(raw, flen, all, Encoding::Utf8, MAX_STRIPES);
                        assert!(
                            matches!(ru, Some(gu) if gu.lines == want_u.lines && gu.words == want_u.words && gu.bytes == want_u.bytes && gu.chars == want_u.chars && gu.max_line == want_u.max_line)
                        );
                    }
                    // No newline within 262 KiB search window must return `.None`.
                    let nonl_path: Str = rt::text(&[&root, &"/nonl.txt"]);
                    let chunk: Vec<u8> = vec![b'x'; 65_536];
                    {
                        let wf: Fd = match rt::sys::fs::open(&nonl_path, OpenHow::ReadWriteCreate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_283 Err(e.into()),
                        };
                        let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                        for _i in 0u64..5 {
                            match rt::os::write_all(wf, &chunk) {
                                Ok(v) => v,
                                Err(e) => break 'defer_283 Err(e.into()),
                            };
                        }
                    }
                    let nonl_b: Vec<u8> = nonl_path.as_bytes().to_vec();
                    let nfd: Fd = match open_read_path(&nonl_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_283 Err(e.into()),
                    };
                    let end_287__ = 'defer_287: {
                        let nraw: i32 = nfd.raw;
                        assert!(matches!(find_newline_cut(nraw, 0, 327_680), None));
                        {
                            let _layer_288 = rt::tasks::deterministic();

                            assert!(matches!(
                                count_stripes_nl(nraw, 327_680, all, Encoding::Utf8, 2),
                                None
                            ));
                        }
                        // Single trailing newline: `cuts[1] == end` produces a safe empty second stripe.
                        let tail_nl_path: Str = rt::text(&[&root, &"/tail_nl.txt"]);
                        let mut tbuf: Vec<u8> = vec![b'z'; 127];
                        tbuf.push(10);
                        {
                            let wf: Fd =
                                match rt::sys::fs::open(&tail_nl_path, OpenHow::ReadWriteCreate) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_287 Err(e.into()),
                                };
                            let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                            match rt::os::write_all(wf, &tbuf) {
                                Ok(v) => v,
                                Err(e) => break 'defer_287 Err(e.into()),
                            };
                        }
                        let tnl_b: Vec<u8> = tail_nl_path.as_bytes().to_vec();
                        let tfd: Fd = match open_read_path(&tnl_b) {
                            Ok(v) => v,
                            Err(e) => break 'defer_287 Err(e.into()),
                        };
                        let end_289__ = {
                            let traw: i32 = tfd.raw;
                            let want_tnl: Counts = ref_counts(&tbuf, all, Encoding::Utf8);
                            {
                                let _layer_290 = rt::tasks::deterministic();

                                let rt = count_stripes_nl(traw, 128, all, Encoding::Utf8, 2);
                                assert!(
                                    matches!(rt, Some(gt) if gt.lines == want_tnl.lines && gt.words == want_tnl.words && gt.bytes == want_tnl.bytes && gt.chars == want_tnl.chars && gt.max_line == want_tnl.max_line)
                                );
                                Ok(())
                            }
                        };
                        rt::sys::close_quiet(tfd);
                        end_289__
                    };
                    rt::sys::close_quiet(nfd);
                    end_287__
                };
                rt::sys::close_quiet(fd);
                end_283__
            }
        }
    });
}

#[test]
fn scan_max_line_utf8_nonascii_masks_unaligned_span_cap_and_handles_backoff() {
    rt::testing::check(|| {
        let w: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        // 200 bytes of 'A' with U+00E9 (C3 A9) at 3..5 and invalid lead 0xF0 at 130.
        // Expected display width: 3 + 1 + 125 + 0 + 69 = 198.
        let mut buf: Vec<u8> = vec![b'A'; 200];
        buf[3] = 0xc3;
        buf[4] = 0xa9;
        buf[130] = 0xf0;
        let sv = &buf[..];
        let want: Counts = ref_counts(sv, w, Encoding::Utf8);
        assert_eq!(want.max_line, 198);
        let caps: [u64; 3] = [131, 159, 160];
        for ci in 0u64..caps.len() as u64 {
            let mut c1: Counts = Counts::new(Encoding::Utf8);
            let mut lp1: u64 = 3;
            let mut ml1: u64 = 0;
            let mut cap1: u64 = caps[ci as usize];
            let mut bad1: u64 = 0;
            let at1: u64 = scan_max_line_utf8_nonascii(
                sv, 3, &mut c1, &mut lp1, &mut ml1, &mut cap1, &mut bad1,
            );
            assert_eq!((cap1 & 31), 0);
            c1.linepos = lp1;
            c1.max_line = ml1;
            for i in at1..sv.len() as u64 {
                step(&mut c1, sv[i as usize], w);
            }
            assert!(c1.linepos == 198 && finish(&mut c1, w).max_line == want.max_line);
            let mut c2: Counts = Counts::new(Encoding::Utf8);
            let mut lp2: u64 = 3;
            let mut ml2: u64 = 0;
            let mut cap2: u64 = caps[ci as usize];
            let mut bad2: u64 = 0;
            let at2: u64 = scan_max_line_utf8_nonascii_cold(
                sv, 3, &mut c2, &mut lp2, &mut ml2, &mut cap2, &mut bad2,
            );
            assert_eq!((cap2 & 31), 0);
            c2.linepos = lp2;
            c2.max_line = ml2;
            for i in at2..sv.len() as u64 {
                step(&mut c2, sv[i as usize], w);
            }
            assert!(c2.linepos == 198 && finish(&mut c2, w).max_line == want.max_line);
        }
        // `start > n` returns `start` without modifying state.
        let mut c_oob: Counts = Counts::new(Encoding::Utf8);
        let mut lp_o: u64 = 5;
        let mut ml_o: u64 = 9;
        let mut cap_o: u64 = 131;
        let mut bad_o: u64 = 1;
        assert_eq!(
            scan_max_line_utf8_nonascii(
                sv, 250, &mut c_oob, &mut lp_o, &mut ml_o, &mut cap_o, &mut bad_o
            ),
            250
        );
        assert!(lp_o == 5 && ml_o == 9 && cap_o == 131 && bad_o == 1);
        // Invalid run saturates `bad_streak` to 2, then a valid UTF-8 span recovers `bad_streak` to 0.
        let inv: Vec<u8> = vec![0xff; 1400];
        let iv = &inv[..];
        let mut c_inv: Counts = Counts::new(Encoding::Utf8);
        let mut lp_i: u64 = 0;
        let mut ml_i: u64 = 0;
        let mut cap_i: u64 = UTF8_SPAN_MAX;
        let mut bad_i: u64 = 0;
        let at_i: u64 = scan_max_line_utf8_nonascii(
            iv, 0, &mut c_inv, &mut lp_i, &mut ml_i, &mut cap_i, &mut bad_i,
        );
        assert!(at_i > 0 && bad_i == 2 && cap_i == 128);
        let mut val: Vec<u8> = Vec::new();
        for _i in 0u64..160 {
            val.push(0xc3);
            val.push(0xa9);
        }
        let vv = &val[..];
        let mut c_val: Counts = Counts::new(Encoding::Utf8);
        let mut lp_v: u64 = 2;
        let mut ml_v: u64 = 0;
        let mut cap_v: u64 = 128;
        let mut bad_v: u64 = 2;
        let at_v: u64 = scan_max_line_utf8_nonascii(
            vv, 4, &mut c_val, &mut lp_v, &mut ml_v, &mut cap_v, &mut bad_v,
        );
        assert!(at_v > 4 && bad_v == 0 && cap_v > 128);
        c_val.linepos = lp_v;
        c_val.max_line = ml_v;
        for i in at_v..vv.len() as u64 {
            step(&mut c_val, vv[i as usize], w);
        }
        assert_eq!(finish(&mut c_val, w).max_line, 160);
        Ok(())
    });
}

#[test]
fn scan_words_utf8_wide_saturates_caller_counters_instead_of_wrapping() {
    rt::testing::check(|| {
        let mut one: Vec<u8> = vec![0x20; 66];
        one[0] = 0xff;
        one[1] = 0x0a;
        let sv1 = &one[..];
        // Exact overflow reproducer: u64.MAX + 1 saturates for both words and lines.
        let mut w_max: u64 = u64::MAX;
        let mut l_max: u64 = u64::MAX;
        let mut pw: u64 = 0;
        assert_eq!(
            scan_words_utf8_wide(sv1, 0, 64, true, &mut w_max, &mut l_max, &mut pw),
            64
        );
        assert!(w_max == u64::MAX && l_max == u64::MAX && pw == 0);
        let mut wc_max: u64 = u64::MAX;
        let mut lc_max: u64 = u64::MAX;
        let mut pwc: u64 = 0;
        assert_eq!(
            scan_words_utf8_wide_cold(sv1, 0, 64, true, &mut wc_max, &mut lc_max, &mut pwc),
            64
        );
        assert!(wc_max == u64::MAX && lc_max == u64::MAX && pwc == 0);
        // want_lines == false saturates words and leaves lines untouched.
        let mut w_nl: u64 = u64::MAX;
        let mut l_nl: u64 = 42;
        let mut pw_nl: u64 = 0;
        assert_eq!(
            scan_words_utf8_wide(sv1, 0, 64, false, &mut w_nl, &mut l_nl, &mut pw_nl),
            64
        );
        assert!(w_nl == u64::MAX && l_nl == 42 && pw_nl == 0);
        // u64.MAX - 1 + 2 saturates to u64.MAX (2 words, 2 lines).
        let mut two: Vec<u8> = vec![0x20; 66];
        two[0] = 0xff;
        two[1] = 0x0a;
        two[2] = 0xff;
        two[3] = 0x0a;
        let sv2 = &two[..];
        let mut w_near: u64 = u64::MAX - 1;
        let mut l_near: u64 = u64::MAX - 1;
        let mut pw_near: u64 = 0;
        assert_eq!(
            scan_words_utf8_wide(sv2, 0, 64, true, &mut w_near, &mut l_near, &mut pw_near),
            64
        );
        assert!(w_near == u64::MAX && l_near == u64::MAX && pw_near == 0);
        // Normal starting value increments accurately.
        let mut w_ok: u64 = 10;
        let mut l_ok: u64 = 10;
        let mut pw_ok: u64 = 0;
        assert_eq!(
            scan_words_utf8_wide(sv1, 0, 64, true, &mut w_ok, &mut l_ok, &mut pw_ok),
            64
        );
        assert!(w_ok == 11 && l_ok == 11 && pw_ok == 0);
        let mut w_ok2: u64 = 10;
        let mut l_ok2: u64 = 10;
        let mut pw_ok2: u64 = 0;
        assert_eq!(
            scan_words_utf8_wide(sv2, 0, 64, true, &mut w_ok2, &mut l_ok2, &mut pw_ok2),
            64
        );
        assert!(w_ok2 == 12 && l_ok2 == 12 && pw_ok2 == 0);
        Ok(())
    });
}

#[test]
fn count_stripes_nl_returns_none_when_descriptor_size_differs_from_end() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let lc: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false,
        };
        // 128-byte buffer with newlines at indices 31, 47, 63, 95, 127 so both
        // end=64 (target=32 -> cut=48) and end=128 (target=64 -> cut=96) split cleanly.
        let mut buf: Vec<u8> = vec![b'a'; 128];
        buf[31] = 10;
        for i in 32u64..47 {
            buf[i as usize] = b'b';
        }
        buf[47] = 10;
        for i in 48u64..63 {
            buf[i as usize] = b'c';
        }
        buf[63] = 10;
        for i in 64u64..95 {
            buf[i as usize] = b'd';
        }
        buf[95] = 10;
        for i in 96u64..127 {
            buf[i as usize] = b'e';
        }
        buf[127] = 10;
        let sv = &buf[..];
        let want64: Counts = ref_counts(&sv[..64], all, Encoding::Utf8);
        let want128: Counts = ref_counts(sv, all, Encoding::Utf8);
        assert!(want64.lines == 3 && want64.words == 3 && want64.bytes == 64);
        assert!(want128.lines == 5 && want128.words == 5 && want128.bytes == 128);
        {
            let _layer_306 = rt::sys::SystemFs::provide();
            let _layer_307 = rt::sys::SystemEnv::provide();
            let _layer_308 = rt::sys::stdio::Null::provide();

            {
                let td: TempDir = rt::TempDir::with_prefix("bwc-nl-grow")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let root: Str = rt::TempDir::path(td);
                let path: Str = rt::text(&[&root, &"/grow.txt"]);
                {
                    let wf: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
                    let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                    rt::os::write_all(wf, &sv[..64])?;
                }
                let path_b: Vec<u8> = path.as_bytes().to_vec();
                let fd: Fd = open_read_path(&path_b)?;
                let end_303__ = 'defer_303: {
                    let raw: i32 = fd.raw;
                    {
                        let _layer_304 = rt::tasks::deterministic();

                        let r64_ok = count_stripes_nl(raw, 64, all, Encoding::Utf8, 2);
                        assert!(
                            matches!(r64_ok, Some(g) if g.lines == want64.lines && g.words == want64.words && g.bytes == want64.bytes && g.chars == want64.chars && g.max_line == want64.max_line)
                        );
                        let a64_w1 = count_stripes(raw, 64, lc, Encoding::Utf8, 1, 64);
                        assert!(
                            matches!(a64_w1, Some(g64_1) if g64_1.lines == want64.lines && g64_1.bytes == want64.bytes)
                        );
                        let a64_w2 = count_stripes(raw, 64, lc, Encoding::Utf8, 2, 64);
                        assert!(
                            matches!(a64_w2, Some(g64_2) if g64_2.lines == want64.lines && g64_2.bytes == want64.bytes)
                        );
                    }
                    // Grow the same file from 64 bytes to 128 bytes while `fd` stays open.
                    {
                        let wf: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 Err(e.into()),
                        };
                        let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                        match rt::os::write_all(wf, sv) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 Err(e.into()),
                        };
                    }
                    // Confirm cut discovery and stripes over 0..64 still succeed, so `.None`
                    // comes strictly from the trailing descriptor size recheck (128 != 64).
                    assert!(matches!(find_newline_cut(raw, 32, 64), Some(48)));
                    assert!(matches!(
                        count_stripe_nl(raw, 0, 48, 64, all, Encoding::Utf8),
                        Some(_)
                    ));
                    assert!(matches!(
                        count_stripe_nl(raw, 48, 64, 64, all, Encoding::Utf8),
                        Some(_)
                    ));
                    assert!(matches!(
                        count_stripe(raw, 0, 64, 64, lc, Encoding::Utf8),
                        Some(_)
                    ));
                    assert!(matches!(
                        count_stripe(raw, 0, 32, 64, lc, Encoding::Utf8),
                        Some(_)
                    ));
                    assert!(matches!(
                        count_stripe(raw, 32, 64, 64, lc, Encoding::Utf8),
                        Some(_)
                    ));
                    {
                        let _layer_305 = rt::tasks::deterministic();

                        assert!(matches!(
                            count_stripes_nl(raw, 64, all, Encoding::Utf8, 2),
                            None
                        ));
                        let r128_ok = count_stripes_nl(raw, 128, all, Encoding::Utf8, 2);
                        assert!(
                            matches!(r128_ok, Some(g) if g.lines == want128.lines && g.words == want128.words && g.bytes == want128.bytes && g.chars == want128.chars && g.max_line == want128.max_line)
                        );
                        assert!(matches!(
                            count_stripes(raw, 64, lc, Encoding::Utf8, 1, 64),
                            None
                        ));
                        assert!(matches!(
                            count_stripes(raw, 64, lc, Encoding::Utf8, 2, 64),
                            None
                        ));
                        let a128_w1 = count_stripes(raw, 128, lc, Encoding::Utf8, 1, 128);
                        assert!(
                            matches!(a128_w1, Some(g128_1) if g128_1.lines == want128.lines && g128_1.bytes == want128.bytes)
                        );
                        let a128_w2 = count_stripes(raw, 128, lc, Encoding::Utf8, 2, 128);
                        assert!(
                            matches!(a128_w2, Some(g128_2) if g128_2.lines == want128.lines && g128_2.bytes == want128.bytes)
                        );
                        Ok(())
                    }
                };
                rt::sys::close_quiet(fd);
                end_303__
            }
        }
    });
}

#[test]
fn count_utf8_chars_simd_matches_ref_counts_across_all_b0_b1_pairs_and_chunk_boundaries() {
    rt::testing::check(|| {
        // Exhaustive sweep of all 256 x 256 (b0, b1) pairs with valid 4-byte continuation tails
        // (covers 1..6-byte leads, C0/C1 vs D0/D1, E0/ED, F0/F4..F7, F8..FD, and FE/FF).
        let mut pair_cont: Vec<u8> = Vec::with_capacity((256 * 256 * 7 + 16) as usize);
        let mut pair_ascii: Vec<u8> = Vec::with_capacity((256 * 256 * 4 + 16) as usize);
        for b0 in 0u64..256 {
            for b1 in 0u64..256 {
                pair_cont.push(b0 as u8);
                pair_cont.push(b1 as u8);
                pair_cont.push(0x80);
                pair_cont.push(0x80);
                pair_cont.push(0x80);
                pair_cont.push(0x80);
                pair_cont.push(0x41);
                pair_ascii.push(b0 as u8);
                pair_ascii.push(b1 as u8);
                pair_ascii.push(0x41);
                pair_ascii.push(0x80);
            }
        }
        for _i in 0u64..16 {
            pair_cont.push(0x41);
            pair_ascii.push(0x41);
        }
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let pc_v = &pair_cont[..];
        let pa_v = &pair_ascii[..];
        assert_eq!(
            counts_bytes(pc_v, m_only, Encoding::Utf8).chars,
            ref_counts(pc_v, m_only, Encoding::Utf8).chars
        );
        assert_eq!(
            counts_bytes(pa_v, m_only, Encoding::Utf8).chars,
            ref_counts(pa_v, m_only, Encoding::Utf8).chars
        );
        // Lane-saturation boundary at UTF8_COUNT_CHUNK (8128): all-invalid bytes push every lane of
        // `inv` to 254 (<= 255) without wrapping, and alternating ASCII/invalid counts exactly.
        let all_inv: Vec<u8> = vec![0xff; (UTF8_COUNT_CHUNK + 128) as usize];
        let (ai_at, ai_ch): (u64, u64) = count_utf8_chars_simd(&all_inv, 0, all_inv.len() as u64);
        assert!(ai_at == UTF8_COUNT_CHUNK + 64 && ai_ch == 0);
        let mut alt: Vec<u8> = Vec::with_capacity((UTF8_COUNT_CHUNK + 128) as usize);
        for i in 0u64..UTF8_COUNT_CHUNK + 128 {
            alt.push(if (i & 1) == 0 { 0x61 } else { 0xff });
        }
        let alt_v = &alt[..];
        let (al_at, al_ch): (u64, u64) = count_utf8_chars_simd(alt_v, 0, u64::MAX);
        assert!(al_at == UTF8_COUNT_CHUNK + 64 && al_ch == (UTF8_COUNT_CHUNK + 64) / 2);
        // Direct 6-byte extended UTF-8 (FC 84 80 80 80 80) straddling offset 63 skips all 5 trailing
        // continuations when exiting `count_utf8_chars_simd` and matches Linux glibc vs RFC rules.
        let mut ext: Vec<u8> = vec![0x61; 128];
        ext[63] = 0xfc;
        ext[64] = 0x84;
        ext[65] = 0x80;
        ext[66] = 0x80;
        ext[67] = 0x80;
        ext[68] = 0x80;
        let (ex_at, ex_ch): (u64, u64) = count_utf8_chars_simd(&ext, 0, 64);
        assert_eq!(ex_at, 69);
        assert_eq!(ex_ch, (if cfg!(target_os = "linux") { 64 } else { 63 }));
        Ok(())
    });
}

#[test]
fn scan_chars_only_saturates_u64_max_counters_and_drains_pending_multi_byte_state() {
    rt::testing::check(|| {
        let lm: Wants = Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        // Non-ASCII payload with aborted pending 3-byte lead followed by valid 2-byte 'é' and newline.
        let mut payload: Vec<u8> = vec![0x61; 128];
        payload[0] = 0xc3;
        payload[1] = 0xa9;
        payload[2] = 10;
        payload[3] = 0xff;
        let pv = &payload[..];
        // Positive control: pending sequence aborted at index 0 does not swallow 'é'.
        let mut c_ok: Counts = Counts::new(Encoding::Utf8);
        c_ok.chars = 10;
        c_ok.lines = 10;
        c_ok.need = 2;
        c_ok.lo = 0xa0;
        c_ok.hi = 0xbf;
        scan_chars_only(&mut c_ok, pv, lm);
        assert!(c_ok.need == 0 && c_ok.chars == 136 && c_ok.lines == 11);
        // Saturation at u64.MAX on both pending-drain + non-ASCII and pure-ASCII paths.
        let mut c_max: Counts = Counts::new(Encoding::Utf8);
        c_max.chars = u64::MAX;
        c_max.lines = u64::MAX;
        c_max.need = 1;
        let mut cont_buf: Vec<u8> = vec![0x61; 128];
        cont_buf[0] = 0x80;
        cont_buf[1] = 10;
        scan_chars_only(&mut c_max, &cont_buf, lm);
        assert!(c_max.need == 0 && c_max.chars == u64::MAX && c_max.lines == u64::MAX);
        let mut c_near: Counts = Counts::new(Encoding::Utf8);
        c_near.chars = u64::MAX - 1;
        scan_chars_only(&mut c_near, b"abc", m_only);
        assert_eq!(c_near.chars, u64::MAX);
        // Partial continuation-only 1-byte chunk preserves remaining `c.need`.
        let mut c_part: Counts = Counts::new(Encoding::Utf8);
        c_part.need = 3;
        let one_cont: Vec<u8> = vec![0x80];
        scan_chars_only(&mut c_part, &one_cont, m_only);
        assert!(c_part.need == 2 && c_part.chars == 0);
        Ok(())
    });
}

#[test]
fn count_stripe_into_plan_newline_cuts_and_count_stripes_nl_cuts_guard_bounds_and_reuse_buffer() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        assert!(NL_PROBE_MAX == 262_144 && STRIPE_MIN > NL_PROBE_MAX);
        {
            let _layer_316 = rt::sys::SystemFs::provide();
            let _layer_317 = rt::sys::SystemEnv::provide();
            let _layer_318 = rt::sys::stdio::Null::provide();

            let mut neg_buf: Bytes = Bytes::new();
            assert!(matches!(
                count_stripe_into(-1, 0, 16, 16, m_only, Encoding::Utf8, &mut neg_buf),
                None
            ));
            assert!(matches!(plan_newline_cuts(-1, 64, 2), None));
            {
                let td: TempDir = rt::TempDir::with_prefix("bwc-cuts-guard")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let root: Str = rt::TempDir::path(td);
                // 300,000-byte file with single newline at 280,000 (past NL_PROBE_MAX from offset 0,
                // within NL_PROBE_MAX from offset 20,000) to verify adaptive read and exact probe cap.
                let p_long: Str = rt::text(&[&root, &"/long.txt"]);
                let long_len: u64 = 300_000;
                let mut long_vec: Vec<u8> = vec![b'x'; long_len as usize];
                long_vec[280_000] = 10;
                {
                    let wf: Fd = rt::sys::fs::open(&p_long, OpenHow::ReadWriteCreate)?;
                    let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                    rt::os::write_all(wf, &long_vec)?;
                }
                let pl_b: Vec<u8> = p_long.as_bytes().to_vec();
                let lfd: Fd = open_read_path(&pl_b)?;
                let end_313__ = 'defer_313: {
                    let lraw: i32 = lfd.raw;
                    assert!(matches!(find_newline_cut(lraw, 0, long_len), None));
                    assert!(matches!(
                        find_newline_cut(lraw, 20_000, long_len),
                        Some(280_001)
                    ));
                    assert!(matches!(
                        find_newline_cut(lraw, 0x8000_0000_0000_0000, u64::MAX),
                        None
                    ));
                    // `count_stripe_into` guards degenerate ranges and reuses caller `buf`.
                    let mut rbuf: Bytes = Bytes::new();
                    assert!(matches!(
                        count_stripe_into(-1, 0, 16, 16, m_only, Encoding::Utf8, &mut rbuf),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_into(lraw, 10, 5, long_len, m_only, Encoding::Utf8, &mut rbuf),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_into(
                            lraw,
                            0,
                            long_len + 1,
                            long_len,
                            m_only,
                            Encoding::Utf8,
                            &mut rbuf
                        ),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_into(
                            lraw,
                            0,
                            1,
                            0x8000_0000_0000_0000,
                            m_only,
                            Encoding::Utf8,
                            &mut rbuf
                        ),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_into(lraw, 5, 5, long_len, m_only, Encoding::Utf8, &mut rbuf),
                        Some(_)
                    ));
                    assert_eq!(rbuf.capacity() as u64, 0);
                    let s_first = count_stripe_into(
                        lraw,
                        0,
                        long_len,
                        long_len,
                        m_only,
                        Encoding::Utf8,
                        &mut rbuf,
                    );
                    assert!(
                        matches!(s_first, Some(cf) if cf.chars == long_len && rbuf.capacity() as u64 >= STRIPE_CHUNK)
                    );
                    let cap_after: u64 = rbuf.capacity() as u64;
                    let s_second = count_stripe_into(
                        lraw,
                        0,
                        long_len,
                        long_len,
                        m_only,
                        Encoding::Utf8,
                        &mut rbuf,
                    );
                    assert!(
                        matches!(s_second, Some(cs) if cs.chars == long_len && rbuf.capacity() as u64 == cap_after)
                    );
                    // `plan_newline_cuts` and `count_stripes_nl_cuts` guards.
                    let p_small: Str = rt::text(&[&root, &"/small.txt"]);
                    let mut small_vec: Vec<u8> = vec![b'a'; 64];
                    small_vec[31] = 10;
                    small_vec[63] = 10;
                    {
                        let wf: Fd = match rt::sys::fs::open(&p_small, OpenHow::ReadWriteCreate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_313 Err(e.into()),
                        };
                        let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                        match rt::os::write_all(wf, &small_vec) {
                            Ok(v) => v,
                            Err(e) => break 'defer_313 Err(e.into()),
                        };
                    }
                    let ps_b: Vec<u8> = p_small.as_bytes().to_vec();
                    let sfd: Fd = match open_read_path(&ps_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_313 Err(e.into()),
                    };
                    let end_314__ = {
                        let sraw: i32 = sfd.raw;
                        assert!(matches!(plan_newline_cuts(-1, 64, 2), None));
                        assert!(matches!(plan_newline_cuts(sraw, 64, 1), None));
                        assert!(matches!(plan_newline_cuts(sraw, 64, MAX_STRIPES + 1), None));
                        assert!(matches!(
                            plan_newline_cuts(sraw, 0x8000_0000_0000_0000, 2),
                            None
                        ));
                        let want_s: Counts = ref_counts(&small_vec, all, Encoding::Utf8);
                        let c_ok: Vec<u64> = vec![0, 32, 64];
                        let c_short: Vec<u64> = vec![0, 64];
                        let c_bad0: Vec<u64> = vec![1, 32, 64];
                        let c_badend: Vec<u64> = vec![0, 32, 63];
                        let c_dup: Vec<u64> = vec![0, 32, 32, 64];
                        let c_dec: Vec<u64> = vec![0, 48, 32, 64];
                        let c_nonl: Vec<u64> = vec![0, 16, 64];
                        let c_grow: Vec<u64> = vec![0, 32, 128];
                        let c_tail: Vec<u64> = vec![0, 64, 64];
                        {
                            let _layer_315 = rt::tasks::deterministic();

                            assert!(matches!(
                                count_stripes_nl_cuts(-1, 64, all, Encoding::Utf8, &c_ok),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_short),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_bad0),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_badend),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_dup),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_dec),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_nonl),
                                None
                            ));
                            assert!(matches!(
                                count_stripes_nl_cuts(sraw, 128, all, Encoding::Utf8, &c_grow),
                                None
                            ));
                            let ok_c = count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_ok);
                            assert!(
                                matches!(ok_c, Some(g) if g.lines == want_s.lines && g.words == want_s.words && g.bytes == want_s.bytes && g.chars == want_s.chars && g.max_line == want_s.max_line)
                            );
                            let ok_tail =
                                count_stripes_nl_cuts(sraw, 64, all, Encoding::Utf8, &c_tail);
                            assert!(
                                matches!(ok_tail, Some(gt) if gt.lines == want_s.lines && gt.bytes == want_s.bytes)
                            );
                            Ok(())
                        }
                    };
                    rt::sys::close_quiet(sfd);
                    end_314__
                };
                rt::sys::close_quiet(lfd);
                end_313__
            }
        }
    });
}

#[test]
fn count_opened_fd_falls_back_sequentially_on_hugeline_file_and_stripes_lined_file() {
    rt::testing::check(|| {
        let ml_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        // Verify `scan_max_line_single` fast printable path, tabs, controls, and high bytes.
        let mut single_buf: Vec<u8> = vec![b'x'; 140];
        single_buf[10] = 10;
        single_buf[70] = 9;
        single_buf[80] = 12;
        single_buf[90] = 0xa0;
        single_buf[100] = 13;
        let sbv = &single_buf[..];
        assert_eq!(
            counts_bytes(sbv, ml_only, Encoding::Single).max_line,
            ref_counts(sbv, ml_only, Encoding::Single).max_line
        );
        {
            let _layer_323 = rt::sys::SystemFs::provide();
            let _layer_324 = rt::sys::SystemEnv::provide();
            let _layer_325 = rt::sys::stdio::Null::provide();

            assert!(matches!(find_newline_cut(-1, 0, STRIPE_MIN), None));
            {
                let td: TempDir = rt::TempDir::with_prefix("bwc-hugeline-fb")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let root: Str = rt::TempDir::path(td);
                let mut blk: Vec<u8> = vec![b'a'; 65_536];
                let n_blks: u64 = STRIPE_MIN / 65_536;
                let f_dupfd_cloexec: i32 = if cfg!(target_os = "linux") { 1030 } else { 67 };
                // `STRIPE_MIN` bytes with no newline: `plan_newline_cuts` (which requires no `Tasks`
                // service) returns `.None` before `Tasks.width()`, and `count_opened_fd` streams
                // sequentially (advancing the shared file description offset to `STRIPE_MIN`).
                let p_huge: Str = rt::text(&[&root, &"/huge.txt"]);
                {
                    let wf: Fd = rt::sys::fs::open(&p_huge, OpenHow::ReadWriteCreate)?;
                    let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                    for _i in 0u64..n_blks {
                        rt::os::write_all(wf, &blk)?;
                    }
                }
                let ph_b: Vec<u8> = p_huge.as_bytes().to_vec();
                let hfd: Fd = open_read_path(&ph_b)?;
                let end_320__ = 'defer_320: {
                    let hraw: i32 = hfd.raw;
                    assert!(matches!(plan_newline_cuts(hraw, STRIPE_MIN, 4), None));
                    let hdup: Fd = rt::os::from_raw(
                        match rt::host::os::libc::fcntl(hraw, f_dupfd_cloexec, 3) {
                            Ok(v) => v,
                            Err(e) => break 'defer_320 Err(e.into()),
                        },
                    );
                    let mut rbuf: Bytes = Bytes::new();
                    {
                        let got: Counts = match count_opened_fd(
                            hdup,
                            ml_only,
                            Encoding::Utf8,
                            Sized::missing(),
                            false,
                            false,
                            &mut rbuf,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_320 Err(e.into()),
                        };
                        assert!(got.bytes == STRIPE_MIN && got.max_line == STRIPE_MIN);
                    }
                    assert_eq!(
                        match hfd.lseek(0, rt::os::SEEK_CUR) {
                            Ok(v) => v,
                            Err(e) => break 'defer_320 Err(e.into()),
                        },
                        STRIPE_MIN
                    );
                    // Positive control: `STRIPE_MIN` bytes with newlines finds cuts and (when multi-CPU
                    // `PoolTasks.width() > 1`) uses positioned `read_at` stripes leaving offset at 0.
                    let p_nl: Str = rt::text(&[&root, &"/lined.txt"]);
                    blk[0] = 10;
                    {
                        let wf: Fd = match rt::sys::fs::open(&p_nl, OpenHow::ReadWriteCreate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_320 Err(e.into()),
                        };
                        let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                        for _i in 0u64..n_blks {
                            match rt::os::write_all(wf, &blk) {
                                Ok(v) => v,
                                Err(e) => break 'defer_320 Err(e.into()),
                            };
                        }
                    }
                    let pn_b: Vec<u8> = p_nl.as_bytes().to_vec();
                    let nfd: Fd = match open_read_path(&pn_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_320 Err(e.into()),
                    };
                    let end_322__ = 'defer_322: {
                        let nraw: i32 = nfd.raw;
                        assert!(matches!(plan_newline_cuts(nraw, STRIPE_MIN, 4), Some(_)));
                        let ndup: Fd = rt::os::from_raw(
                            match rt::host::os::libc::fcntl(nraw, f_dupfd_cloexec, 3) {
                                Ok(v) => v,
                                Err(e) => break 'defer_322 Err(e.into()),
                            },
                        );
                        let mut rbuf2: Bytes = Bytes::new();
                        let mut used_pool: bool = false;
                        {
                            used_pool = rt::os::cpu_count() > 1 && rt::tasks::width() > 1;
                            let got_nl: Counts = match count_opened_fd(
                                ndup,
                                ml_only,
                                Encoding::Utf8,
                                Sized::missing(),
                                false,
                                false,
                                &mut rbuf2,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_322 Err(e.into()),
                            };
                            assert!(got_nl.bytes == STRIPE_MIN && got_nl.max_line == 65_535);
                        }
                        assert_eq!(
                            match nfd.lseek(0, rt::os::SEEK_CUR) {
                                Ok(v) => v,
                                Err(e) => break 'defer_322 Err(e.into()),
                            },
                            (if used_pool { 0 } else { STRIPE_MIN })
                        );
                        Ok(())
                    };
                    rt::sys::close_quiet(nfd);
                    end_322__
                };
                rt::sys::close_quiet(hfd);
                end_320__
            }
        }
    });
}

#[test]
fn count_stripe_into_checked_rejects_descriptor_growth_non_regular_fd_and_preserves_offset() {
    rt::testing::check(|| {
        let lc: Wants = Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false,
        };
        let m_only: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        };
        // 128-byte buffer with 2-byte UTF-8 'é' (C3 A9) in each half so chars != bytes, plus newlines.
        let mut data: Vec<u8> = vec![b'a'; 128];
        data[0] = 0xc3;
        data[1] = 0xa9;
        data[31] = 10;
        data[63] = 10;
        data[64] = 0xc3;
        data[65] = 0xa9;
        data[127] = 10;
        let sv = &data[..];
        let want64_lc: Counts = ref_counts(&sv[..64], lc, Encoding::Utf8);
        let want64_m: Counts = ref_counts(&sv[..64], m_only, Encoding::Utf8);
        let want128_lc: Counts = ref_counts(sv, lc, Encoding::Utf8);
        let want128_m: Counts = ref_counts(sv, m_only, Encoding::Utf8);
        assert!(want64_lc.lines == 2 && want64_lc.bytes == 64 && want64_m.chars == 63);
        assert!(want128_lc.lines == 3 && want128_lc.bytes == 128 && want128_m.chars == 126);
        {
            let _layer_328 = rt::sys::SystemFs::provide();
            let _layer_329 = rt::sys::SystemEnv::provide();
            let _layer_330 = rt::sys::stdio::Null::provide();

            let mut rbuf: Bytes = Bytes::new();
            assert!(matches!(
                count_stripe_into_checked(-1, 64, lc, Encoding::Utf8, &mut rbuf),
                None
            ));
            assert!(matches!(
                count_stripe_into_checked(-1, 0, m_only, Encoding::Utf8, &mut rbuf),
                None
            ));
            {
                let td: TempDir = rt::TempDir::with_prefix("bwc-checked-grow")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let root: Str = rt::TempDir::path(td);
                let path: Str = rt::text(&[&root, &"/grow.txt"]);
                {
                    let wf: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
                    let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                    rt::os::write_all(wf, &sv[..64])?;
                }
                let path_b: Vec<u8> = path.as_bytes().to_vec();
                let fd: Fd = open_read_path(&path_b)?;
                let end_326__ = 'defer_326: {
                    let raw: i32 = fd.raw;
                    // Positive control on 64-byte file (both lc and UTF-8 chars_only).
                    let ok64_lc = count_stripe_into_checked(raw, 64, lc, Encoding::Utf8, &mut rbuf);
                    assert!(
                        matches!(ok64_lc, Some(g) if g.lines == want64_lc.lines && g.bytes == want64_lc.bytes)
                    );
                    let ok64_m =
                        count_stripe_into_checked(raw, 64, m_only, Encoding::Utf8, &mut rbuf);
                    assert!(matches!(ok64_m, Some(gm) if gm.chars == want64_m.chars));
                    assert_eq!(
                        match fd.lseek(0, rt::os::SEEK_CUR) {
                            Ok(v) => v,
                            Err(e) => break 'defer_326 Err(e.into()),
                        },
                        0
                    );
                    // Grow the same file from 64 to 128 bytes while `fd` stays open.
                    {
                        let wf: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_326 Err(e.into()),
                        };
                        let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                        match rt::os::write_all(wf, sv) {
                            Ok(v) => v,
                            Err(e) => break 'defer_326 Err(e.into()),
                        };
                    }
                    // Non-vacuity proof: raw count_stripe_into still returns .Some over 0..64,
                    // while count_stripe_into_checked returns .None for both lc and chars_only.
                    assert!(matches!(
                        count_stripe_into(raw, 0, 64, 64, lc, Encoding::Utf8, &mut rbuf),
                        Some(_)
                    ));
                    assert!(matches!(
                        count_stripe_into(raw, 0, 64, 64, m_only, Encoding::Utf8, &mut rbuf),
                        Some(_)
                    ));
                    assert!(matches!(
                        count_stripe_into_checked(raw, 64, lc, Encoding::Utf8, &mut rbuf),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_into_checked(raw, 64, m_only, Encoding::Utf8, &mut rbuf),
                        None
                    ));
                    assert!(matches!(
                        count_stripe_into_checked(raw, 0, lc, Encoding::Utf8, &mut rbuf),
                        None
                    ));
                    assert_eq!(
                        match fd.lseek(0, rt::os::SEEK_CUR) {
                            Ok(v) => v,
                            Err(e) => break 'defer_326 Err(e.into()),
                        },
                        0
                    );
                    // Matching the new 128-byte size succeeds again (and reuses rbuf).
                    let cap_before: u64 = rbuf.capacity() as u64;
                    let ok128_lc =
                        count_stripe_into_checked(raw, 128, lc, Encoding::Utf8, &mut rbuf);
                    assert!(
                        matches!(ok128_lc, Some(g128) if g128.lines == want128_lc.lines && g128.bytes == want128_lc.bytes)
                    );
                    let ok128_m =
                        count_stripe_into_checked(raw, 128, m_only, Encoding::Utf8, &mut rbuf);
                    assert!(matches!(ok128_m, Some(gm128) if gm128.chars == want128_m.chars));
                    assert!(
                        rbuf.capacity() as u64 == cap_before
                            && (match fd.lseek(0, rt::os::SEEK_CUR) {
                                Ok(v) => v,
                                Err(e) => break 'defer_326 Err(e.into()),
                            }) == 0
                    );
                    // Non-regular descriptor (directory fd) returns .None even when len == 0.
                    let root_b: Vec<u8> = root.as_bytes().to_vec();
                    let dfd: Fd = match open_read_path(&root_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_326 Err(e.into()),
                    };
                    let end_327__ = {
                        let draw: i32 = dfd.raw;
                        assert!(matches!(
                            count_stripe_into_checked(draw, 0, lc, Encoding::Utf8, &mut rbuf),
                            None
                        ));
                        assert!(matches!(
                            count_stripe_into_checked(draw, 16, lc, Encoding::Utf8, &mut rbuf),
                            None
                        ));
                        Ok(())
                    };
                    rt::sys::close_quiet(dfd);
                    end_327__
                };
                rt::sys::close_quiet(fd);
                end_326__
            }
        }
    });
}

#[test]
fn resolve_hard_max_line64_matches_fast_utf8_width_across_all_2_3_and_f0_9f_sequences() {
    rt::testing::check(|| {
        let mut buf: [u8; 67] = [0x20; 67];
        let mut pack: u64 = 0;
        let mut hard: u64 = 0;
        let mut want1: u64 = 0;
        let mut want2: u64 = 0;
        // Helper closure-free flush via loop: verify every packed batch of 16 4-byte-spaced leads.
        for b0 in 0xc2u64..0xe0 {
            for b1 in 0x80u64..0xc0 {
                let p: u64 = pack << 2u64;
                let b2: u8 = ((b0 + b1) & 0xff) as u8;
                buf[p as usize] = b0 as u8;
                buf[(p + 1) as usize] = b1 as u8;
                buf[(p + 2) as usize] = b2;
                buf[(p + 3) as usize] = 0x20;
                let cp: u32 = (((b0 & 0x1f) << 6u64) | (b1 & 0x3f)) as u32;
                let cw: u64 = fast_utf8_width(cp);
                hard = hard | (1u64 << p);
                if cw >= 1 {
                    want1 = want1 | (1u64 << p);
                }
                if cw == 2 {
                    want2 = want2 | (1u64 << p);
                }
                pack += 1;
                if pack == 16 {
                    let mut w1: u64 = 0xaaaa_aaaa_aaaa_aaaa | hard;
                    let mut w2: u64 = 0x2222_2222_2222_2222;
                    resolve_hard_max_line64(&buf[..67], 0, hard, &mut w1, &mut w2);
                    assert_eq!(w1, (0xaaaa_aaaa_aaaa_aaaa | want1));
                    assert_eq!(w2, (0x2222_2222_2222_2222 | want2));
                    pack = 0;
                    hard = 0;
                    want1 = 0;
                    want2 = 0;
                }
            }
        }
        assert_eq!(pack, 0);
        for b0 in 0xe0u64..0xf0 {
            for b1 in 0x80u64..0xc0 {
                if (b0 == 0xe0 && b1 < 0xa0) || (b0 == 0xed && b1 >= 0xa0) {
                    continue;
                }
                for b2 in 0x80u64..0xc0 {
                    let p: u64 = pack << 2u64;
                    buf[p as usize] = b0 as u8;
                    buf[(p + 1) as usize] = b1 as u8;
                    buf[(p + 2) as usize] = b2 as u8;
                    buf[(p + 3) as usize] = 0x20;
                    let cp: u32 =
                        (((b0 & 0x0f) << 12u64) | ((b1 & 0x3f) << 6u64) | (b2 & 0x3f)) as u32;
                    let cw: u64 = fast_utf8_width(cp);
                    hard = hard | (1u64 << p);
                    if cw >= 1 {
                        want1 = want1 | (1u64 << p);
                    }
                    if cw == 2 {
                        want2 = want2 | (1u64 << p);
                    }
                    pack += 1;
                    if pack == 16 {
                        let mut w1: u64 = hard;
                        let mut w2: u64 = 0;
                        resolve_hard_max_line64(&buf[..67], 0, hard, &mut w1, &mut w2);
                        assert!(w1 == want1 && w2 == want2);
                        pack = 0;
                        hard = 0;
                        want1 = 0;
                        want2 = 0;
                    }
                }
            }
        }
        assert_eq!(pack, 0);
        for b2 in 0x80u64..0xc0 {
            for b3 in 0x80u64..0xc0 {
                let p: u64 = pack << 2u64;
                buf[p as usize] = 0xf0;
                buf[(p + 1) as usize] = 0x9f;
                buf[(p + 2) as usize] = b2 as u8;
                buf[(p + 3) as usize] = b3 as u8;
                let cp: u32 = 0x1f000 + (((b2 & 0x3f) << 6u64) | (b3 & 0x3f)) as u32;
                let cw: u64 = fast_utf8_width(cp);
                hard = hard | (1u64 << p);
                if cw >= 1 {
                    want1 = want1 | (1u64 << p);
                }
                if cw == 2 {
                    want2 = want2 | (1u64 << p);
                }
                pack += 1;
                if pack == 16 {
                    let mut w1: u64 = hard;
                    let mut w2: u64 = 0;
                    resolve_hard_max_line64(&buf[..67], 0, hard, &mut w1, &mut w2);
                    assert!(w1 == want1 && w2 == want2);
                    pack = 0;
                    hard = 0;
                    want1 = 0;
                    want2 = 0;
                }
            }
        }
        assert_eq!(pack, 0);
        // Single-bit fast path (bit 0 and bit 63), non-F09F 4-byte planes, and stale w1 clearing.
        // U+200B width 0
        // U+0941 width 0
        // U+00A0 width 1
        // U+1F600 width 2
        // U+20000 width 2
        // U+10FFFF width 1
        let samples: [[u8; 4]; 6] = [
            [0xe2, 0x80, 0x8b, 0x20],
            [0xe0, 0xa5, 0x81, 0x20],
            [0xc2, 0xa0, 0x20, 0x20],
            [0xf0, 0x9f, 0x98, 0x80],
            [0xf0, 0xa0, 0x80, 0x80],
            [0xf4, 0x8f, 0xbf, 0xbf],
        ];
        let sample_w: [u64; 6] = [0, 0, 1, 2, 2, 1];
        let positions: [u64; 3] = [0, 31, 63];
        for si in 0u64..6 {
            for pi in 0u64..3 {
                let p: u64 = positions[pi as usize];
                let mut sbuf: [u8; 67] = [0x20; 67];
                sbuf[p as usize] = samples[si as usize][0];
                sbuf[(p + 1) as usize] = samples[si as usize][1];
                sbuf[(p + 2) as usize] = samples[si as usize][2];
                sbuf[(p + 3) as usize] = samples[si as usize][3];
                let bit: u64 = 1u64 << p;
                let keep: u64 = 1u64 << 17u64;
                let mut w1: u64 = bit | keep;
                let mut w2: u64 = keep;
                resolve_hard_max_line64(&sbuf[..67], 0, bit, &mut w1, &mut w2);
                assert_eq!(
                    w1,
                    (keep | (if sample_w[si as usize] >= 1 { bit } else { 0 }))
                );
                assert_eq!(
                    w2,
                    (keep | (if sample_w[si as usize] == 2 { bit } else { 0 }))
                );
            }
        }
        // Verify short-slice / hard==0 guards leave outputs untouched.
        let mut g1: u64 = 0x1234;
        let mut g2: u64 = 0x5678;
        resolve_hard_max_line64(&buf[..66], 0, 1, &mut g1, &mut g2);
        resolve_hard_max_line64(&buf[..67], 1, 1, &mut g1, &mut g2);
        resolve_hard_max_line64(&buf[..67], 0, 0, &mut g1, &mut g2);
        assert!(g1 == 0x1234 && g2 == 0x5678);
        Ok(())
    });
}

pub(crate) fn ref_advance_tabs_ascii(
    max_line: u64,
    linepos: u64,
    ends: u64,
    tab: u64,
) -> (u64, u64) {
    let mut best: u64 = max_line;
    let mut pos: u64 = linepos;
    for i in 0u64..64 {
        let bit: u64 = 1u64 << i;
        if (ends & bit) != 0 {
            if pos > best {
                best = pos;
            }
            pos = 0;
        } else if (tab & bit) != 0 {
            let step_col: u64 = 8 - (pos & 7);
            pos = if u64::MAX - pos < step_col {
                u64::MAX
            } else {
                pos + step_col
            };
        } else if pos < u64::MAX {
            pos += 1;
        }
    }
    (pos, best)
}

#[test]
fn advance_tabs_ascii_matches_scalar_reference_across_gaps_edges_and_saturation() {
    rt::testing::check(|| {
        let tab_masks: [u64; 10] = [
            0,
            1,
            1u64 << 63u64,
            1 | (1u64 << 1u64),
            1 | (1u64 << 7u64) | (1u64 << 8u64) | (1u64 << 16u64),
            1 | (1u64 << 9u64) | (1u64 << 25u64) | (1u64 << 41u64),
            1 | (1u64 << 17u64) | (1u64 << 50u64) | (1u64 << 63u64),
            0x5555_5555_5555_5555,
            0x0101_0101_0101_0101,
            u64::MAX,
        ];
        let end_masks: [u64; 7] = [
            0,
            1,
            1u64 << 63u64,
            (1u64 << 10u64) | (1u64 << 32u64) | (1u64 << 63u64),
            0x0001_0001_0001_0001,
            0x8000_0000_0000_0001,
            u64::MAX,
        ];
        let starts: [u64; 10] = [
            0,
            1,
            6,
            7,
            8,
            15,
            u64::MAX - 20,
            u64::MAX - 15,
            u64::MAX - 7,
            u64::MAX,
        ];
        for ti in 0u64..10 {
            for ei in 0u64..7 {
                let ends: u64 = end_masks[ei as usize];
                let tab: u64 = tab_masks[ti as usize] & !ends;
                for si in 0u64..10 {
                    let got: (u64, u64) = advance_tabs_ascii(12, starts[si as usize], ends, tab);
                    let want: (u64, u64) =
                        ref_advance_tabs_ascii(12, starts[si as usize], ends, tab);
                    assert!(got.0 == want.0 && got.1 == want.1);
                }
            }
        }
        Ok(())
    });
}

#[test]
fn scan_max_line_utf8_all_fused_ml_matches_ref_counts_across_splits_and_invalid_utf_8() {
    rt::testing::check(|| {
        let w_ml: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: true,
        };
        let w_all: Wants = Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: true,
            max_line: true,
        };
        // Build payload exercising: valid multi-script, early all-ASCII break (>128 B), tabs,
        // invalid/overlong/surrogate bytes, Linux 5/6-byte sequences, and 6+ trailing continuations.
        let mut v: Vec<u8> = Vec::new();
        let unit_str: Str = Str::lit(
            "a\u{00e9}\u{00a0}\u{05e9}\u{0645}\u{0928}\u{0941}\u{200b}\u{2014}\u{3042}\u{3093}\u{4e2d}\u{d55c}\u{ff01}\u{fe0f}\u{1f600}\u{1f680}\t\n",
        );
        let unit: Vec<u8> = unit_str.as_bytes().to_vec();
        let uv = &unit[..];
        for _r in 0u64..40 {
            for i in 0u64..uv.len() as u64 {
                v.push(uv[i as usize]);
            }
        }
        for _r in 0u64..320 {
            v.push(b'x');
        }
        v.push(b'\n');
        let bad: [u8; 24] = [
            0xc0, 0x80, 0xed, 0xa0, 0x80, 0xf0, 0x80, 0x80, 0x80, 0xf4, 0x90, 0x80, 0x80, 0xfc,
            0x84, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x0a,
        ];
        for _r in 0u64..12 {
            for i in 0u64..24 {
                v.push(bad[i as usize]);
            }
            for _k in 0u64..64 {
                v.push(b'y');
            }
            v.push(b'\t');
            v.push(b'\n');
        }
        let data = &v[..];
        let want_ml: Counts = ref_counts(data, w_ml, Encoding::Utf8);
        let want_all: Counts = ref_counts(data, w_all, Encoding::Utf8);
        let splits: [u64; 10] = [1, 2, 3, 63, 64, 65, 67, 96, 128, 512];
        for si in 0u64..10 {
            let sp: u64 = splits[si as usize];
            let mut c1: Counts = Counts::new(Encoding::Utf8);
            let mut c2: Counts = Counts::new(Encoding::Utf8);
            let mut at: u64 = 0;
            while at < data.len() as u64 {
                let next: u64 = if data.len() as u64 - at > sp {
                    at + sp
                } else {
                    data.len() as u64
                };
                scan_max_line_utf8_all(&mut c1, &data[at as usize..next as usize], w_ml);
                scan_max_line_utf8_all(&mut c2, &data[at as usize..next as usize], w_all);
                at = next;
            }
            let f1: Counts = finish(&mut c1, w_ml);
            let f2: Counts = finish(&mut c2, w_all);
            assert!(f1.chars == want_ml.chars && f1.max_line == want_ml.max_line);
            assert!(f2.lines == want_all.lines && f2.words == want_all.words);
            assert!(f2.chars == want_all.chars && f2.max_line == want_all.max_line);
        }
        // Saturation check near u64::MAX.
        let mut cs: Counts = Counts::new(Encoding::Utf8);
        cs.chars = u64::MAX - 2;
        scan_max_line_utf8_all(&mut cs, data, w_ml);
        assert_eq!(cs.chars, u64::MAX);
        Ok(())
    });
}

#[test]
fn valid_until_cache_reuse_across_sparse_utf_8_and_trailing_invalid_bytes() {
    rt::testing::check(|| {
        let w_l: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let w_ml: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: true,
        };
        let w_all: Wants = Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: true,
            max_line: true,
        };
        let mut v: Vec<u8> = Vec::new();
        let motif: Str = Str::lit(
            "plain ascii run with \ttabs\tand length to clear sixty-four byte blocks easily caf\u{00e9} \u{4e2d}\u{3042}\u{1f680}\n",
        );
        let mv: Vec<u8> = motif.as_bytes().to_vec();
        let mb = &mv[..];
        // Exceed UTF8_SPAN_MAX (16320) so valid_until is reused across multiple ASCII gaps and refilled.
        for _r in 0u64..160 {
            for i in 0u64..mb.len() as u64 {
                v.push(mb[i as usize]);
            }
        }
        // Invalid bytes placed directly after the valid span boundary plus 2/3/4-byte valid tails.
        let tail: [u8; 20] = [
            0xc3, 0xa9, 0xe4, 0xb8, 0xad, 0xc0, 0x80, 0xed, 0xa0, 0x80, 0x80, 0xf4, 0x90, 0x80,
            0x80, 0x09, 0x0b, 0x0c, 0x0d, 0x0a,
        ];
        for _r in 0u64..8 {
            for i in 0u64..20 {
                v.push(tail[i as usize]);
            }
            for _k in 0u64..128 {
                v.push(b'z');
            }
            v.push(b'\n');
        }
        let data = &v[..];
        let want_l: Counts = ref_counts(data, w_l, Encoding::Utf8);
        let want_ml: Counts = ref_counts(data, w_ml, Encoding::Utf8);
        let want_all: Counts = ref_counts(data, w_all, Encoding::Utf8);
        let splits: [u64; 9] = [63, 64, 65, 96, 128, 1024, 16319, 16320, 32768];
        for si in 0u64..9 {
            let sp: u64 = splits[si as usize];
            let mut cl: Counts = Counts::new(Encoding::Utf8);
            let mut cml: Counts = Counts::new(Encoding::Utf8);
            let mut call: Counts = Counts::new(Encoding::Utf8);
            let mut at: u64 = 0;
            while at < data.len() as u64 {
                let next: u64 = if data.len() as u64 - at > sp {
                    at + sp
                } else {
                    data.len() as u64
                };
                scan(&mut cl, &data[at as usize..next as usize], w_l);
                scan(&mut cml, &data[at as usize..next as usize], w_ml);
                scan(&mut call, &data[at as usize..next as usize], w_all);
                at = next;
            }
            let fl: Counts = finish(&mut cl, w_l);
            let fml: Counts = finish(&mut cml, w_ml);
            let fall: Counts = finish(&mut call, w_all);
            assert_eq!(fl.max_line, want_l.max_line);
            assert!(fml.max_line == want_ml.max_line && fml.chars == want_ml.chars);
            assert!(fall.lines == want_all.lines && fall.words == want_all.words);
            assert!(fall.chars == want_all.chars && fall.max_line == want_all.max_line);
        }
        Ok(())
    });
}

#[test]
fn has_ws_lead_64_skips_non_ws_high_bytes_and_splits_adjacent_unicode_spaces() {
    rt::testing::check(|| {
        let w_lwc: Wants = Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: false,
            max_line: false,
        };
        let w_w: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        // Non-whitespace high bytes (including lead-byte collisions C2 A1, E2 80 8B, E2 80 94, E3 80 81)
        // mixed with all 19 non-ASCII Unicode white-space code points shifted across 64-byte boundaries.
        let mut v: Vec<u8> = Vec::new();
        let body: Str = Str::lit(
            "caf\u{00e9}\u{00a1}\u{0153}\u{041f}\u{0928}\u{200b}\u{2014}\u{3001}\u{205e}\u{2061}\u{4e2d}\u{1f680}a\u{00a0}b\u{1680}c\u{2000}d\u{2001}e\u{2002}f\u{2003}g\u{2004}h\u{2005}i\u{2006}j\u{2007}k\u{2008}l\u{2009}m\u{200a}n\u{2028}o\u{2029}p\u{202f}q\u{205f}r\u{2060}s\u{3000}t\n",
        );
        let bv: Vec<u8> = body.as_bytes().to_vec();
        let bb = &bv[..];
        for pad in 0u64..8 {
            for _p in 0u64..pad {
                v.push(b'x');
            }
            for _r in 0u64..4 {
                for i in 0u64..bb.len() as u64 {
                    v.push(bb[i as usize]);
                }
            }
        }
        let data = &v[..];
        let want: Counts = ref_counts(data, w_lwc, Encoding::Utf8);
        let mut c1: Counts = Counts::new(Encoding::Utf8);
        let mut c2: Counts = Counts::new(Encoding::Utf8);
        scan(&mut c1, data, w_lwc);
        scan(&mut c2, data, w_w);
        let f1: Counts = finish(&mut c1, w_lwc);
        let f2: Counts = finish(&mut c2, w_w);
        assert!(f1.lines == want.lines && f1.words == want.words && f2.words == want.words);
        Ok(())
    });
}

#[test]
fn sticky_tab_run_transitions_and_saturation_near_u64_max() {
    rt::testing::check(|| {
        let w_l: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let w_lwcl: Wants = Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: false,
            max_line: true,
        };
        let w_ml: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: true,
        };
        let mut v: Vec<u8> = Vec::new();
        // Tab run -> 15 clean blocks (stays sticky) -> tab -> 17 clean blocks (exits) -> tab -> control break.
        for _r in 0u64..4 {
            for _k in 0u64..8 {
                v.push(b'a');
                v.push(b'b');
                v.push(b'\t');
            }
            v.push(b'\n');
        }
        for _k in 0u64..(15 * 64) {
            v.push(b'p');
        }
        v.push(b'\t');
        v.push(b'q');
        v.push(b'\n');
        for _k in 0u64..(17 * 64) {
            v.push(b'r');
        }
        v.push(b'\t');
        v.push(b'\x0b');
        v.push(b'\t');
        v.push(b'\x00');
        v.push(b'\x7f');
        v.push(b's');
        v.push(b'\n');
        for _r in 0u64..20 {
            v.push(b'x');
            v.push(b'\t');
            v.push(b'\t');
            v.push(b'\t');
            v.push(b'y');
            v.push(b'\t');
            for _k in 0u64..10 {
                v.push(b'z');
            }
        }
        v.push(b'\n');
        let data = &v[..];
        let want_c: Counts = ref_counts(data, w_lwcl, Encoding::Single);
        let want_u: Counts = ref_counts(data, w_ml, Encoding::Utf8);
        let mut cc: Counts = Counts::new(Encoding::Single);
        let mut cu: Counts = Counts::new(Encoding::Utf8);
        scan(&mut cc, data, w_lwcl);
        scan(&mut cu, data, w_ml);
        let fc: Counts = finish(&mut cc, w_lwcl);
        let fu: Counts = finish(&mut cu, w_ml);
        assert!(
            fc.lines == want_c.lines && fc.words == want_c.words && fc.max_line == want_c.max_line
        );
        assert!(fu.max_line == want_u.max_line && fu.chars == want_u.chars);
        // Saturation near u64.MAX must match step-by-step saturating reference without wrapping.
        let starts: [u64; 4] = [u64::MAX - 2048, u64::MAX - 64, u64::MAX - 1, u64::MAX];
        for si in 0u64..4 {
            let mut cs: Counts = Counts::new(Encoding::Single);
            cs.linepos = starts[si as usize];
            scan(&mut cs, data, w_l);
            let fs: Counts = finish(&mut cs, w_l);
            let mut rs: Counts = Counts::new(Encoding::Single);
            rs.linepos = starts[si as usize];
            for i in 0u64..data.len() as u64 {
                step(&mut rs, data[i as usize], w_l);
            }
            let fr: Counts = finish(&mut rs, w_l);
            assert!(fs.max_line == fr.max_line && fs.linepos == fr.linepos);
        }
        Ok(())
    });
}

#[test]
fn w23bwc_unreadable_mode_000_directory_prints_no_zero_row_while_readable_directory_does() {
    rt::testing::check(|| {
        {
            let _layer_375 = rt::sys::SystemFs::provide();
            let _layer_376 = rt::sys::SystemEnv::provide();
            let _layer_377 = rt::sys::stdio::Capture::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-eacces")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let sub: Str = rt::text(&[&root, &"/sub"]);
            rt::sys::fs::make_dir_all(&sub)?;
            rt::sys::stdio::Capture::clear_stdout();
            assert_eq!(exec_words(&vec![sub.clone()]), 1);
            let r_out: Str = rt::sys::stdio::Capture::stdout_text()?;
            assert!(r_out.contains("0") && r_out.contains(&*sub));
            let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
            let fd_res: Result<Fd, i32> = match 'try_371: {
                Ok(Ok(
                    match cwd.open_at_bytes(sub.clone().as_bytes(), rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_371 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => Err(code),
            };
            let _hb: i32 = rt::DirFd::into_raw(cwd);
            let Ok(dfd) = fd_res else {
                assert!(false);
                return Ok(());
            };
            let raw_fd: i32 = rt::os::into_raw(dfd);
            let keep: Fd = rt::os::from_raw(raw_fd);
            let end_372__ = 'defer_372: {
                let chmod_ok: bool = match 'try_373: {
                    match rt::os::fchmod(raw_fd, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_373 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => false,
                };
                assert!(chmod_ok);
                // Skip EACCES assertion only when running as a privileged user that bypasses mode 000.
                let cwd2: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
                let denied: bool = match 'try_374: {
                    let probe: Fd =
                        match cwd2.open_at_bytes(sub.clone().as_bytes(), rt::os::O_RDONLY, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_374 Err(e),
                        };
                    rt::sys::close_quiet(probe);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => true,
                };
                let _hb2: i32 = rt::DirFd::into_raw(cwd2);
                if denied {
                    rt::sys::stdio::Capture::clear_stdout();
                    assert_eq!(exec_words(&vec![sub.clone()]), 1);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_372 Err(e.into()),
                        }),
                        ""
                    );
                };
                Ok(())
            };
            {
                let _ = rt::os::fchmod(raw_fd, 493).ok();
                rt::sys::close_quiet(keep);
            }
            end_372__
        }
    });
}
