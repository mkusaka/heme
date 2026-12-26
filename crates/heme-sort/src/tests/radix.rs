use super::compare::{filtered, reference_word, word_of};
use super::tables::*;
use super::*;
use crate::compare::{cmp_rows, month_of};
use crate::engine::{SLOP, gather, gather_words, tile_end};
use crate::external::MAX_RUN;
use crate::key::{filter, parse8};
use crate::radix::check::first_bad_plain;
use crate::radix::index::{Masks, count_lines, estimate_lines, index};
use crate::radix::keys::*;
use crate::radix::msd::*;
use crate::radix::refine::Whole;
use crate::radix::repack::{all_equal, cmp_plain, plain_word, repack_plain};
use crate::radix::ties::{Groups, Pass, jump_prefix, sort_buckets};
use crate::radix::version::{Anchor, anchor, same_start, version_word, version_word_from};
use crate::radix::{PAR_MIN, Stripe, may_estimate, primary, sort, sort_single};

/// Upstream's leaf size, which its tests exceed on purpose.
const REPEAT: usize = LEAF + 1;
const HOW: Whole = Whole {
    reverse: false,
    no_nul: true,
};

fn assert_sorts(input: &str, args: &[&str], want: &str) {
    let got = sorted_bytes(input.as_bytes(), &options(args));
    assert_eq!(String::from_utf8(got).unwrap(), want, "{args:?}");
}

#[track_caller]
fn assert_ordered(rows: &[Rec]) {
    let ok = |w: &[Rec]| w[0].key < w[1].key || w[0].key == w[1].key && w[0].off < w[1].off;
    assert!(rows.windows(2).all(ok));
}

#[track_caller]
fn assert_offsets(rows: &[Rec], want: &[u32]) {
    assert_eq!(rows.iter().map(|r| r.off).collect::<Vec<_>>(), want);
}

fn index_all(args: &[&str], data: &[u8], lines: usize) -> Stripe {
    index_range(args, data, 0, data.len(), lines)
}

fn index_range(args: &[&str], data: &[u8], lo: usize, hi: usize, lines: usize) -> Stripe {
    let o = options(args);
    index(data, (lo, hi), o.delim(), &primary(&o), lines)
}

fn stripe(rows: Vec<Rec>, ends: Vec<usize>) -> Stripe {
    Stripe {
        rows,
        ends,
        ..Stripe::default()
    }
}

fn indexed(sorted: Sorted) -> Vec<Stripe> {
    match sorted {
        Sorted::Indexed(stripes) => stripes,
        _ => panic!("expected an index"),
    }
}

#[test]
fn radix_sort_handles_whole_line_modes_numeric_values_multi_key_ties_and_blank_ignored_random() {
    assert_sorts("b\na\nc\n", &[], "a\nb\nc\n");
    assert_sorts("b\na\nb\na\nc\n", &[], "a\na\nb\nb\nc\n");
    for (flag, input, want) in RADIX_1FLAG_CASES {
        assert_sorts(input, &[flag], want);
    }
    assert_sorts("B\na\nA\nb\n", &["-f", "-s"], "a\nA\nB\nb\n");
    assert_sorts(
        "x:2:z\ny:1:z\nx:1:z\n",
        &["-t:", "-k2,2"],
        "x:1:z\ny:1:z\nx:2:z\n",
    );
    // The first word of field 1 ties, and field 2 alone would put B first.
    let text = "abcdefghB:9:z\nabcdefghA:1:y\nabcdefghA:2:x\nabcdefghA:02:w\n".repeat(REPEAT);
    let want = "abcdefghA:2:x\nabcdefghA:1:y\nabcdefghB:9:z\n";
    assert_sorts(&text, &["-u", "-t:", "-k1,1", "-k2,2nr"], want);
    // The fifth decimal is not part of the word.
    let text = "1.00002:0\n1.00001:9\n".repeat(REPEAT);
    assert_sorts(
        &text,
        &["-u", "-t:", "-k1,1n", "-k2,2n"],
        "1.00001:9\n1.00002:0\n",
    );
    let o = options(&["-b", "-R"]);
    let out = sorted_bytes(b"  x\nb\nx\n\tx\n  b\n", &o);
    let lines: Vec<&[u8]> = out
        .strip_suffix(b"\n")
        .unwrap()
        .split(|b| *b == b'\n')
        .collect();
    assert_eq!(lines.len(), 5);
    assert!(
        lines
            .windows(2)
            .all(|w| cmp_records(w[0], w[1], &o).is_le())
    );
}

#[test]
fn radix_byte_table_numeric_and_swar_key_packers_match_exact_parity() {
    let exact = |s: &str| number_slow(s.as_bytes());
    let fast = |s: &str| number_word(s.as_bytes(), 0, s.len());
    for s in NUM_EXACT_CASES {
        assert_eq!(exact(s) & 1, 0, "{s}");
        assert_eq!(fast(s), exact(s), "{s}");
    }
    for (a, b) in [
        ("0", "-0.000000"),
        ("1", "01.000000"),
        ("42", "42abc"),
        ("42", "  42"),
    ] {
        assert_eq!(exact(a), exact(b));
    }
    assert!(
        NUM_ORDERED_CASES
            .windows(2)
            .all(|w| exact(w[0]) < exact(w[1]))
    );
    for s in ["0.00001", "-0.00001", "100000000000000"] {
        assert_eq!(exact(s) & 1, 1);
    }
    for s in ["-", "", "12.34"].iter().chain(&NUM_FAST_CASES) {
        assert_eq!(fast(s), exact(s), "{s}");
    }
    assert_eq!(exact(&"9".repeat(16_405)), u64::MAX);
    let raw = b"ab\x00defghijklmnop";
    for lo in 0..=raw.len() {
        for hi in lo..=raw.len().min(lo + 12) {
            assert_eq!(bytes_word(raw, lo, hi), reference_word(&raw[lo..hi], 0));
        }
    }
    let sample = b"!a B\x009";
    let dfold = filter(Flags {
        dictionary: true,
        fold: true,
        ..Flags::default()
    });
    assert_eq!(filtered_word(sample, dfold, 0), 0x4120_4239_0000_0000);
    assert_eq!(filtered_word(sample, dfold, 2), 0x4239_0000_0000_0000);
    for s in [&b"123\xfa5678"[..], b"12\x0045678"] {
        assert_eq!(number_word(s, 0, s.len()), number_slow(s));
    }
    for (word, n, want) in [
        (0xffff_ffff_ffff_ff30, 1, Some(0)),
        (0xffff_ffff_ffff_ff39, 1, Some(9)),
        (0x2f, 1, None),
        (0x3a, 1, None),
        (0x3837_3635_3433_3231, 8, Some(12_345_678)),
        (0x3837_3635_3433_3231, 4, Some(1234)),
        (0x3837_3635_3433_3231, 7, Some(1_234_567)),
    ] {
        assert_eq!(parse8(word, n), want);
    }
    let d = b"1234567,-987654321012,0,-0,42.5,42.50000,42.50001,-736880.245447,22973.7272,12abc,                ";
    assert_eq!(number_word(d, 0, 0), SIGN);
    assert_eq!(number_word(b"-12", 0, 3), number_slow(b"-12"));
    let (mut lo, mut checked) = (0, 0);
    for field in d.split(|b| *b == b',') {
        let hi = lo + field.len();
        assert_eq!(number_word(d, lo, hi), number_slow(field));
        assert_eq!(number_word(field, 0, field.len()), number_slow(field));
        (lo, checked) = (hi + 1, checked + 1);
    }
    assert!(checked >= 10);
}

#[test]
fn radix_human_month_and_version_key_packers_match_slow_paths_and_tie_ordering() {
    for s in HUMAN_KEY_INPUTS {
        for fold in [false, true] {
            assert_eq!(
                human_word(s.as_bytes(), fold),
                human_slow(s.as_bytes(), fold),
                "{s}"
            );
        }
    }
    let m = human_word(b"1.5M", false);
    let more = human_word(b"1.50001M", false);
    assert_eq!((m & 1, more & 1), (0, 1));
    assert_eq!(human_word(b"1.5000M", false), m);
    assert_eq!(human_word(b"1.5m", true), human_word(b"1.5M", true));
    assert!(m < more && human_word(b"1.5m", false) < m);
    for (name, want) in MONTH_TOP3_CASES {
        assert_eq!(month_of(name), want, "{name:x}");
    }

    let mut lines = String::new();
    for i in 0..10 {
        lines += "Mar 10\njan 02\n  FEB 01\nDec 99\n";
        if i == 0 {
            lines += "Jan 01\n\nzzz\n";
        }
    }
    let o = options(&["-M"]);
    let mut plan = primary(&o);
    plan.tie_month = true;
    let st = index(lines.as_bytes(), (0, lines.len()), b'\n', &plan, 64);
    assert!(st.rows.len() == 43 && !st.has_nul);
    let pairs = [(5, 0), (6, 0), (4, 1), (1, 1), (2, 2), (0, 3), (3, 12)];
    for (row, month) in pairs {
        assert_eq!(st.rows[row].key >> 60, month);
    }
    assert!(
        pairs
            .windows(2)
            .all(|w| st.rows[w[0].0].key < st.rows[w[1].0].key)
    );
    let mt = b"\tJan 0| Jan 0|JAN 0|JAn 0|JaN 0|Jan 0|jAN 0|jAn 0|jaN 0|jan 0|Jan 123456|Jan 123457|Jan|Feb 0|";
    let word = |off: usize, len: usize| month_tie_word(mt, off, off + len);
    let chain = [
        (0, 6),
        (7, 6),
        (14, 5),
        (20, 5),
        (26, 5),
        (32, 5),
        (62, 10),
        (73, 10),
        (38, 5),
        (56, 5),
        (88, 5),
    ];
    for w in chain.windows(2) {
        assert!(word(w[0].0, w[0].1) < word(w[1].0, w[1].1), "{w:?}");
    }
    assert_eq!(word(0, 0), 0);
    assert!(word(84, 3) < word(32, 5));

    for (s, ends) in [
        ("a.b.c", true),
        ("a.b-1.c", false),
        ("a.1.b", false),
        ("..tar", true),
        (".a", false),
        ("a..b", false),
        ("pkg-1.2.3.tar.gz", false),
        ("", true),
    ] {
        let (_, more) = version_word(s.as_bytes(), 0);
        assert!(!ends || !more, "{s}");
    }
    assert!(version_word(b"abcdefg\xff", 0).1);
    let (word, more) = version_word(b"abcdefg\xff", 8);
    assert!(word >> 56 == 0xff && !more);
    for (c, want) in VER_CODE_PINS {
        // A leading letter keeps the byte from being a dotfile's first.
        let digit = c.is_ascii_digit();
        let code = version_word(&[b'a', c], 0).0 >> 48 & 0xFF;
        assert_eq!(
            code,
            if digit {
                6 + u64::from(c != b'0')
            } else {
                u64::from(want)
            }
        );
    }
    let ends = 0x0606_0606_0606_0606;
    assert_eq!(version_word(b"abcdefg\xff\x80z", usize::MAX), (ends, false));
    for s in VERSION_0_CASES.iter().chain(&VERSION_ANCHOR_CASES) {
        let s = s.as_bytes();
        for skip in 0..20 {
            let from = anchor(s, skip);
            assert!(from.at <= s.len() && from.pos <= skip);
            if s.first() == Some(&b'.') {
                assert_eq!(from, Anchor::default());
            }
            assert_eq!(
                version_word_from(s, skip, from),
                version_word(s, skip),
                "{s:?} {skip}"
            );
        }
        for (at, pos) in [(0, 0), (s.len() + 5, 0), (1, 99)] {
            assert_eq!(
                version_word_from(s, 8, Anchor { at, pos }),
                version_word(s, 8)
            );
        }
        let _ = version_word_from(s, usize::MAX, Anchor { at: 1, pos: 0 });
    }
    let e = b"abcdefgh01234567abcdefgh01234567";
    for n in 0..17 {
        assert!(same_start(&e[16..], &e[..n]));
    }
    for n in [1, 4, 7, 8] {
        assert!(!same_start(&e[1..], &e[..n]));
    }
    assert!(!same_start(e, &[e, &e[..]].concat()));
}

#[test]
fn radix_indexers_clamp_hints_track_nuls_and_match_table_parity() {
    let empty = Stripe::default();
    assert!(empty.rows.is_empty() && empty.ends.is_empty() && empty.has_nul);
    assert_eq!((empty.min, empty.max), (u64::MAX, 0));
    let mut nuls = b"1234567\x00,b\n1234567,a\n12345678\x00,b\n12345678,a\n".to_vec();
    nuls.extend(b"grp0001,clean_padding_line_012345\n".repeat(6));
    nuls.extend(b"a\x00\na\n");
    let field = ["-t,", "-k1,1"];
    assert!(index_all(&field, &nuls, 0).has_nul);
    let clean = b"grp0001,clean_padding_line_012345\ngrp0002,other\n";
    assert!(!index_all(&field, clean, 0).has_nul);
    assert!(!index_all(&["-z"], &nuls, 0).has_nul);

    let two = b"  b 2\n  a 1\n";
    for args in [&["-b"][..], &["-f"], &["-V"], &["-n"], &["-d"], &["-k2,2"]] {
        for hint in [usize::MAX, 0, 4] {
            assert_eq!(index_all(args, two, hint).rows.len(), 2, "{args:?}");
        }
        assert!(index_range(args, two, 6, 6, usize::MAX).rows.is_empty());
    }
    for len in 70..76 {
        let mut data = b"a,b\n".repeat(len / 4);
        data.resize(len, b'x');
        let st = index_all(&[], &data, 0);
        assert_eq!(
            st.rows.len(),
            index_all(&["-t,", "-k2,2"], &data, 0).rows.len()
        );
        assert!(st.rows.len() >= 17);
        assert!(st.rows.iter().all(|r| r.key == word_of(r.line(&data))));
    }
    let d = b"hello,12,z\nabcdefghij,99,a\n";
    for hint in [usize::MAX, 0] {
        for args in [
            &[][..],
            &["-t,", "-k1,1"],
            &["-t,", "-k2,2n"],
            &["-i"],
            &["-i", "-f"],
            &["-g"],
            &["-h"],
            &["-h", "-f"],
            &["-M"],
        ] {
            assert_eq!(index_all(args, d, hint).rows.len(), 2, "{args:?}");
        }
    }
    let st = index_all(&[], &b"a\n".repeat(150), 0);
    assert!(st.rows.len() == 150 && !st.has_nul);
    let st = index_all(&["-z"], &b"a\x00".repeat(150), 150);
    assert!(st.rows.len() == 150 && !st.has_nul);

    let dd = b"a!@#b$%^c\n........................................Alpha99\n  \tZebra-123\nplain8bytes\n!@#$%^&*()\n\ntail-short\n";
    for args in [&["-d"][..], &["-d", "-f", "-r"]] {
        let (st, f) = (index_all(args, dd, 16), options(args).global);
        let words: Vec<u64> = (dd[..dd.len() - 1].split(|b| *b == b'\n'))
            .map(|l| word_of(&filtered(l, f)))
            .map(|w| if f.reverse { !w } else { w })
            .collect();
        assert_eq!(st.rows.iter().map(|r| r.key).collect::<Vec<_>>(), words);
        assert_eq!(Some(&st.min), words.iter().min());
        assert_eq!(Some(&st.max), words.iter().max());
    }
    let pad = "padding_line_for_simd_window_12345678901234567890123456789012345678901234567890\n";
    let s = format!(
        ",empty_first\nabc,rest\n1234567,8\n12345678,9\n1234567890,z\n\nshort_no_sep\nabcd\nx,y\n{pad}"
    );
    let st = index_all(&field, s.as_bytes(), 16);
    assert!(st.rows.len() == 10 && !st.has_nul);
    for (row, want) in [
        (0, 0),
        (1, 0x6162_6300_0000_0000),
        (2, 0x3132_3334_3536_3700),
        (3, 0x3132_3334_3536_3738),
        (4, 0x3132_3334_3536_3738),
        (5, 0),
        (7, 0x6162_6364_0000_0000),
    ] {
        assert_eq!(st.rows[row].key, want);
    }
    // Bytes that differ from the separator in the lowest bit, right before it.
    let c = format!("-,a\na-,b\na--,b\na!,c\na,d\na------,z\na-------,z\n{pad}");
    let st = index_all(&field, c.as_bytes(), 16);
    for (row, want) in st.rows.iter().zip([
        0x2d00_0000_0000_0000,
        0x612d_0000_0000_0000,
        0x612d_2d00_0000_0000,
        0x6121_0000_0000_0000,
        0x6100_0000_0000_0000,
        0x612d_2d2d_2d2d_2d00,
        0x612d_2d2d_2d2d_2d2d,
    ]) {
        assert_eq!(row.key, want);
    }
    for (body, delim, sep, first) in SEP_XOR_CASES {
        let mut data = format!("{body}{pad}").into_bytes();
        let mut args = vec!["-k1,1".to_string(), format!("-t{}", char::from(sep))];
        if delim == 0 {
            data.push(0);
            args.push("-z".into());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let st = index_all(&args, &data, 8);
        assert_eq!(st.rows[0].key, first, "{args:?}");
        if sep == b':' {
            assert_eq!(st.rows[1].key, 0x613b_3b00_0000_0000);
        }
    }
    assert_eq!(estimate_lines(b"", b'\n'), 0);
    assert_eq!(estimate_lines(b"a\nb\nc", b'\n'), 3);
    assert_eq!(estimate_lines(&[0; 70_000], b'\n'), 256);

    let masks = Masks {
        at: 64,
        now: 1 << 2,
        before: Some(1 << 62 | 1 << 63),
    };
    for (n, span) in [(1, (61, 62)), (2, (63, 63)), (3, (64, 66)), (4, (67, 68))] {
        assert_eq!(masks.field(61, 68, n), Some(span));
    }
    assert_eq!(masks.field(61, 68, 5), None);
    assert_eq!(masks.field(61, 125, 1), None);
    let first = Masks {
        at: 64,
        ..Masks::default()
    };
    assert_eq!(first.field(64, 64, 2), Some((64, 64)));
    let alone = Masks {
        at: 64,
        now: 1 << 2,
        before: None,
    };
    assert_eq!(alone.field(61, 68, 2), None);
}

fn xorshift(mut x: u64) -> impl FnMut() -> u64 {
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

/// One radix pass of `bits`, whose result ends up in `b` when `to_b`.
fn one_level(rows: &[Rec], bits: u32, to_b: bool) -> Vec<Rec> {
    let (mut a, mut b) = (rows.to_vec(), vec![Rec::BLANK; rows.len()]);
    let (min, max) = bounds(rows);
    level(
        &mut a,
        &mut b,
        &mut vec![0; (1 << bits) + 1],
        to_b,
        min,
        max - min,
        bits,
    );
    if to_b { b } else { a }
}

#[test]
fn radix_small_buckets_distribution_and_levels_are_stable_and_in_place_partitioning_permutes() {
    let src = [rec(2, 0, 1), rec(1, 1, 1), rec(2, 2, 1), rec(1, 3, 1)];
    assert_offsets(&sort3([src[0], src[1], src[2]]), &[1, 0, 2]);
    assert_offsets(&sort4(src), &[1, 3, 0, 2]);
    let mut out = [Rec::BLANK; 4];
    insertion_into(&src, &mut out);
    assert_offsets(&out, &[1, 3, 0, 2]);
    for n in 0..19 {
        let mut a: Vec<Rec> = (0..n).map(|i| rec((i as u64 * 7 + 3) % 5, i, 1)).collect();
        let mut b = vec![Rec::BLANK; n];
        insertion_into(&a, &mut b);
        insertion(&mut a);
        assert_eq!(a, b);
        assert_ordered(&a);
    }
    let scatter = |src: &[Rec], min: u64| {
        let (mut dst, mut ends) = (vec![Rec::BLANK; src.len()], [0; 257]);
        distribute(src, &mut dst, &mut ends, min, 0);
        (dst, ends)
    };
    assert_offsets(&scatter(&src, 1).0, &[1, 3, 0, 2]);
    let five = [src[0], rec(0, 1, 1), src[2], rec(1, 3, 1), rec(0, 4, 1)];
    let (dst, ends) = scatter(&five, 0);
    assert_ordered(&dst);
    assert_offsets(&dst, &[1, 4, 3, 0, 2]);
    assert_eq!(ends[..4], [0, 2, 3, 5]);
    assert!(ends[4..].iter().all(|e| *e == 5));
    let (dst, ends) = scatter(&[rec(255, 10, 1), rec(1, 11, 1), rec(255, 12, 1)], 0);
    assert_offsets(&dst, &[11, 10, 12]);
    assert_eq!([0, 1, 2, 255, 256].map(|b| ends[b]), [0, 0, 1, 1, 3]);
    assert_eq!(scatter(&[], 0), (vec![], [0; 257]));
    let (mut a, mut b) = ([Rec::BLANK; 4], src);
    finish(&mut a[..0], &mut b[..0], true);
    finish(&mut a, &mut b, true);
    assert_offsets(&a, &[1, 3, 0, 2]);
    let (mut a, mut b) = (src, [Rec::BLANK; 4]);
    level(&mut a, &mut b, &mut [0; 257], false, 1, 1, 8);
    assert_offsets(&a, &[1, 3, 0, 2]);
    let (mut a, mut b) = ([rec(5, 0, 0), rec(2, 1, 0)], [Rec::BLANK; 2]);
    sort_between(&mut a, &mut b, false, 2, 5);
    assert_eq!(a.map(|r| r.key), [2, 5]);
    sort_between(&mut a, &mut b, true, 2, 5);
    assert_eq!(b.map(|r| r.key), [2, 5]);

    for to_b in [true, false] {
        let rows: Vec<Rec> = (0..100)
            .map(|i| rec(((99 - i as u64) * 13 % 17) << 20, i, 1))
            .collect();
        assert_ordered(&one_level(&rows, 4, to_b));
        let key = |i: u64| ((127 - i) * 37 % 29) << 56 | i & 3;
        let rows: Vec<Rec> = (0..128).map(|i| rec(key(i as u64), i, 1)).collect();
        assert_ordered(&one_level(&rows, 4, to_b));
    }
    let same: Vec<Rec> = (0..40).map(|i| rec(42, i, 1)).collect();
    assert_eq!(one_level(&same, 4, true), same);
    let one = [rec(99, 7, 1)];
    assert_eq!(one_level(&one, 4, true), one);
    assert_eq!(one_level(&one, 4, false), one);

    let mut next = xorshift(0x1234_5678_9abc_def0);
    let rows: Vec<Rec> = (0..512)
        .map(|i| 0x1000_0000_0000_0000 + ((next() >> 40 & 0xff) << 16) + (i & 3))
        .enumerate()
        .map(|(i, key)| rec(key, i, 1))
        .collect();
    let want = one_level(&rows, 6, false);
    assert_ordered(&want);
    assert_eq!(one_level(&rows, 11, false), want);
    assert_eq!(one_level(&rows, 15, false), want);
    assert_eq!(one_level(&rows, 11, true), want);

    let ends = partition_in_place(&mut [], 0, 0);
    assert_eq!((ends[0], ends[256]), (0, 0));
    for (n, base, shift) in [(1024, 1000, 8), (262_144, 0, 40)] {
        let mut next = xorshift(0xcafe_babe_dead_beef);
        let mut key = |i: u64| {
            let x = next();
            if n == 1024 {
                base + (((i * 97 + 31) & 255) << 8) + (i & 255)
            } else {
                x >> 16
            }
        };
        let rows: Vec<Rec> = (0..n).map(|i| rec(key(i as u64), i, i & 7)).collect();
        let mut got = rows.clone();
        let ends = partition_in_place(&mut got, base, shift);
        assert_eq!((ends[0], ends[256]), (0, n));
        for b in 0..256 {
            let bucket = &got[ends[b]..ends[b + 1]];
            assert!(
                bucket
                    .iter()
                    .all(|r| ((r.key - base) >> shift & 255) as usize == b)
            );
        }
        got.sort_by_key(|r| r.off);
        assert!(got == rows);
    }
}

fn pass<'a>(data: &'a [u8], o: &'a Options) -> Pass<'a> {
    Pass {
        data,
        o,
        scratch: vec![],
    }
}

#[test]
fn radix_multi_key_refinement_stripe_checks_ordered_field_probes_and_refine_plain_keep_order() {
    let mut data = String::new();
    for i in (0..300).rev() {
        let sign = if i % 2 == 1 { "-" } else { "" };
        data += &format!(
            "grp0000,{sign}{},{},padding_for_32byte_simd_window\n",
            i % 5,
            1000 + i
        );
    }
    let data = data.as_bytes();
    let o = options(&["-r", "-t,", "-k1,1", "-k2,2n"]);
    let rows = &indexed(sorted_with(data, &o, 1))[0].rows;
    assert_eq!(rows.len(), 300);
    assert!(
        rows.windows(2)
            .all(|w| cmp_rows(data, w[0], w[1], &o, 0).is_le())
    );
    let o = options(&["-s", "-t,", "-k1,1"]);
    let rows = &indexed(sorted_with(data, &o, 1))[0].rows;
    assert_eq!(rows.len(), 300);
    assert!(rows.windows(2).all(|w| w[0].off < w[1].off));
    let mut long = vec![];
    for i in 0..40 {
        long.resize(long.len() + 110, b'k');
        long.extend([b'z' - i % 26, b'\n']);
    }
    let rows = &indexed(sorted_with(&long, &options(&[]), 1))[0].rows;
    assert_eq!(rows.len(), 40);
    assert!(
        rows.windows(2)
            .all(|w| w[0].line(&long) <= w[1].line(&long))
    );

    let sd = ["1\n", "2\n", "3a\n", "3b\n"]
        .map(|t| "a".repeat(71) + t)
        .concat();
    let check = |reverse| {
        first_bad_plain(sd.as_bytes(), (0, sd.len()), b'\n', reverse, false, || {
            false
        })
        .unwrap()
    };
    assert_eq!(check(false), Ok(4));
    assert_eq!(check(true).unwrap_err().0, 2);

    // Tied fields: the last resort upwards, downwards, and input order.
    let kd = b"row_0001,grp_0000,zzzzzzzzzzzzzz\nrow_0002,grp_0000,aaaaaaaaaaaaaa\nrow_0002,grp_0000,bbbbbbbbbbbbbb\n";
    let rows = [rec(0, 0, 32), rec(0, 33, 32)];
    let back = [rows[1], rows[0]];
    let in_order = |data: &[u8], args: &[&str], rows: &[Rec]| {
        let o = options(args);
        pass(data, &o).in_order(rows, &primary(&o), 8)
    };
    for (args, up, down) in [
        (&["-t,", "-k2,2"][..], true, false),
        (&["-t,", "-k2,2", "-r"], false, true),
        (&["-t,", "-k2,2", "-s"], true, false),
    ] {
        assert_eq!(in_order(kd, args, &rows), up, "{args:?}");
        assert_eq!(in_order(kd, args, &back), down, "{args:?}");
    }
    let bd = b"  a1   sameKEY1 1   padding_padding_padding\n  a2   sameKEY1 2   padding_padding_padding\n";
    let rows = [rec(0, 0, 43), rec(0, 44, 43)];
    assert!(in_order(bd, &["-k2,2"], &rows));
    assert!(!in_order(bd, &["-k2,2"], &[rows[1], rows[0]]));

    let mut data = vec![];
    let mut rows = vec![];
    for _ in 0..40 {
        rows.push(rec(0, data.len(), 100));
        push_repeated(&mut data, b'x', 100);
    }
    let small = data.len();
    data.resize(small + 99, b'x');
    data.extend(b"a\n");
    rows.push(rec(0, small, 100));
    let o = options(&[]);
    pass(&data, &o).refine_plain(&mut rows, &mut [Rec::BLANK; 41], 0, HOW);
    assert_eq!(rows[0].off as usize, small);
    assert!(rows[1..].windows(2).all(|w| w[0].off < w[1].off));

    let three = b"c\na\nb\n";
    let mut st = index_all(&[], three, 3);
    let mut plan = primary(&o);
    plan.no_nul = true;
    sort_single(three, plan, &o, &mut st, true);
    assert_offsets(&st.rows, &[2, 4, 0]);
}

fn keys(rows: &[Rec]) -> Vec<u64> {
    rows.iter().map(|r| r.key).collect()
}

fn groups(ranges: &[(usize, usize)]) -> Groups {
    let mut groups = Groups::default();
    ranges.iter().for_each(|(lo, hi)| groups.push(*lo, *hi));
    groups
}

#[test]
fn radix_repack_plain_equality_prefix_jump_and_tie_flush_kernels_handle_boundaries() {
    let repack = |args: &[&str], data: &[u8], rows: &mut [Rec], skip: usize| {
        primary(&options(args)).repack(data, rows, skip, &mut vec![])
    };
    let text = b"  abc\nDEF\n";
    // The last record is empty, so its word undoes the order.
    let fresh = [
        rec(0xdead_beef, 0, 5),
        rec(0xdead_beef, 6, 3),
        rec(0xdead_beef, 10, 0),
    ];
    let mut rows = fresh;
    let (st, _) = repack(&["-b", "-f"], text, &mut rows, 0);
    assert!(!st.sorted);
    assert_eq!(
        keys(&rows),
        [0x4142_4300_0000_0000, 0x4445_4600_0000_0000, 0]
    );
    let mut rows = fresh;
    let (st, _) = repack(&["-f"], text, &mut rows, 0);
    assert!(!st.sorted);
    assert_eq!(
        keys(&rows),
        [0x2020_4142_4300_0000, 0x4445_4600_0000_0000, 0]
    );

    let src: Vec<u8> = (0..200).map(|i| b' ' + i % 97).collect();
    assert!(repack_plain(&src, &mut [], 0, 0).sorted);
    assert_eq!(plain_word(&src, rec(0, 0, 10), usize::MAX), 0);
    // An empty record: the words of missing text, of a missing number and of
    // missing fields are constants.
    for (args, want) in [
        (&[][..], 0),
        (&["-t,", "-k2,2n"], SIGN),
        (&["-t,", "-k2,2"], 0),
        (&["-k2,2b"], 0),
    ] {
        let mut row = [rec(0x5555_5555, 200, 0)];
        let (st, _) = repack(args, &src, &mut row, 0);
        assert_eq!((row[0].key, st.min, st.max), (want, want, want), "{args:?}");
        assert!(st.sorted && (st.short, st.long) == (0, 0));
    }

    let block = "01234567abcdefghijklmnopqrstuvwxyz0123456789ABC";
    let data = format!("{block}D").repeat(10) + block + "E";
    let data = data.as_bytes();
    let mut rows: Vec<Rec> = (0..10).map(|i| rec(0, i * 48, 48)).collect();
    for skip in [8, 24, 36, 48] {
        assert!(all_equal(data, &rows, skip));
    }
    rows[9] = rec(0, 480, 48);
    for skip in [8, 24, 36] {
        assert!(!all_equal(data, &rows, skip));
    }

    let vd = b"pkg-1.2.10\npkg-1.2.2\npkg-1.2.100\npkg-1.2.3\npkg-1.2.1\n";
    assert!(!repack(&["-V"], vd, &mut [], 8).1);
    let mut rows = [(0, 10), (11, 9), (21, 11), (33, 9), (43, 9)].map(|(o, n)| rec(0, o, n));
    let (st, _) = repack(&["-V"], vd, &mut rows, 8);
    assert!(!st.sorted);
    assert!(rows.iter().all(|r| r.key == version_word(r.line(vd), 8).0));

    let field = options(&["-t,", "-k2,2"]);
    let plain = options(&[]);
    let pd = b"prefix__z\nprefix__a\nprefix__c\nprefix__b\n";
    let mut rows = [0, 10, 20, 30].map(|at| rec(0, at, 9));
    let mut tmp = [Rec::BLANK; 4];
    pass(pd, &plain).flush_plain(&mut rows, &mut tmp, 8, HOW, &mut groups(&[(0, 2), (2, 4)]));
    assert_offsets(&rows, &[10, 0, 30, 20]);
    let fd = b"a,12345678z\nb,12345678a\n                    ";
    let mut fields = [rec(0, 0, 11), rec(0, 12, 11)];
    let mut group = groups(&[(0, 2)]);
    let plan = primary(&field);
    pass(fd, &field).flush_field(&mut fields, &mut tmp[..2], &plan, 8, &mut group);
    assert_offsets(&fields, &[12, 0]);
    for skip in [usize::MAX - 8, usize::MAX - 1] {
        assert!(cmp_plain(pd, rows[0], rows[1], skip, false).is_eq());
    }
    assert!(cmp_plain(pd, rec(0, 0, 2), rows[0], usize::MAX - 8, false).is_lt());

    let (mut same16, mut same24) = (String::new(), String::new());
    for i in 0..4100u32 {
        let c = char::from(b'a' + (i % 26) as u8);
        same16 += &match i {
            2048 => "aaaaaaaa_DIFF_00_xyz\n".into(),
            _ => format!("aaaaaaaabbbbbbbb_00{c}\n"),
        };
        same24 += &format!("aaaaaaaabbbbbbbbcccccccc{c}\n");
    }
    let mut st = index_all(&[], same16.as_bytes(), 0);
    assert_eq!(jump_prefix(same16.as_bytes(), &mut st.rows, 0), None);
    let run = indexed(sorted_with(same16.as_bytes(), &plain, 1));
    assert!(run.len() == 1 && run[0].rows.len() == 4100);
    let first = run[0].rows[0].line(same16.as_bytes());
    assert!(first.len() == 20 && first.starts_with(b"aaaaaaaa_DIFF_"));
    let mut st = index_all(&[], same24.as_bytes(), 0);
    let (skip, min, max) = jump_prefix(same24.as_bytes(), &mut st.rows, 0).unwrap();
    assert!(skip == 32 && min < max);
}

#[test]
fn radix_heavy_bucket_selection_and_balance_split_heavy_buckets_clamp_workers_and_finish_unique() {
    let heavy = |ends: &[usize], limit| heavy_bucket(&stripe(vec![], ends.to_vec()), limit);
    assert_eq!(heavy(&[], 3), None);
    assert_eq!(heavy(&[0], 3), None);
    assert_eq!(heavy(&[0, 2, 9, 10], 7), None);
    assert_eq!(heavy(&[0, 2, 9, 10], 5), Some((2, 9)));

    let min_split = 2 * PAR_MIN;
    let split = |stripes, workers| balance(stripes, &mut vec![], workers, min_split);
    assert!(split(vec![], 0).is_empty());
    assert_eq!(split(vec![Stripe::default()], 1).len(), 1);
    let mut rows = Vec::with_capacity(70_200);
    rows.extend((0..100).map(|i| rec(0x0010_0000_0000_0000 + i as u64, i, 1)));
    let key = |i: u64| 0x0100_0000_0000_0000 + (((i * 73) % 251) << 40);
    rows.extend((0..70_000).map(|i| rec(key(i as u64), 100 + i, 1)));
    rows.extend((0..100).map(|i| rec(0x0200_0000_0000_0000 + i as u64, 70_100 + i, 1)));
    let out = split(vec![stripe(rows, vec![0, 100, 70_100, 70_200])], 4);
    assert!(out.len() >= 3);
    for s in &out {
        assert!(s.ends.len() >= 2 && s.ends[0] == 0);
        assert_eq!(*s.ends.last().unwrap(), s.rows.len());
        assert!(s.ends.is_sorted());
    }
    let offsets = |s: &Stripe| s.rows.iter().map(|r| r.off).collect::<Vec<_>>();
    let [first, middle @ .., last] = &out[..] else {
        panic!("three parts");
    };
    assert_eq!(offsets(first), (0..100).collect::<Vec<_>>());
    assert_eq!(offsets(last), (70_100..70_200).collect::<Vec<_>>());
    let middle: Vec<Rec> = middle.iter().flat_map(|s| s.rows.clone()).collect();
    assert_eq!(middle.len(), 70_000);
    assert_ordered(&middle);
    assert_eq!(
        middle.iter().map(|r| u64::from(r.off)).sum::<u64>(),
        (100..70_100).sum()
    );
    for (workers, mask) in [(usize::MAX, 255), (366, 63)] {
        let key = |i: u64| 0x0100_0000_0000_0000 + ((i & mask) << 40);
        let rows = (0..65_537).map(|i| rec(key(i as u64), i, 1)).collect();
        let out = split(vec![stripe(rows, vec![0, 65_537])], workers);
        assert!((2..=32).contains(&out.len()));
        assert!(
            out.iter()
                .all(|s| s.ends[0] == 0 && s.ends.last() == Some(&s.rows.len()))
        );
        assert_eq!(out.iter().map(|s| s.rows.len()).sum::<usize>(), 65_537);
    }

    let data = b"aa\naa\nbb\nbb\n";
    for (args, rows, ends) in [(&["-u"][..], 2, &[0, 2][..]), (&[], 4, &[0, 2, 4])] {
        let mut st = index_all(args, data, 4);
        st.ends = vec![0, 2, 4];
        let o = options(args);
        sort_buckets(data, &primary(&o), &o, 8, &mut st, vec![]);
        assert_eq!((st.rows.len(), &st.ends[..]), (rows, ends));
    }
}

#[test]
fn bounded_sort_respects_skip_count_guards_skewed_sample_windows_and_explicit_s() {
    let plain = options(&[]);
    let numeric = options(&["-n"]);
    let buffered = options(&["-n", "-S", "64M"]);
    let limit = MAX_RUN / 33;
    assert!(may_estimate(limit, &plain, limit));
    assert!(may_estimate(limit, &plain, usize::MAX));
    assert!(!may_estimate(limit + 1, &plain, usize::MAX));
    assert!(!may_estimate(100_000, &plain, 99_999));
    assert!(!may_estimate(268_435_456, &numeric, 8_388_608));
    for size in [33_554_432, 1_048_576, 1024] {
        assert!(!may_estimate(size, &buffered, usize::MAX));
    }
    const N: usize = 300_000;
    let step = (N - 4096) / 3;
    let skewed: Vec<u8> = (0..N)
        .map(|i| match i {
            4096 => b'b',
            4098 => b'a',
            _ if i > 4096 && i < step => b'\n',
            _ => b'a',
        })
        .collect();
    let windows = [0, step, step * 2, N - 4096];
    let dense: Vec<u8> = (0..N)
        .map(|i| match i {
            0 => b'b',
            2 => b'a',
            _ if windows.iter().any(|w| (*w..w + 4096).contains(&i)) => b'\n',
            _ => b'a',
        })
        .collect();
    let actual = count_lines(&skewed, b'\n');
    let actual_dense = count_lines(&dense, b'\n');
    assert!(actual > 90_000);
    assert_eq!(estimate_lines(&skewed, b'\n'), 256);
    assert_eq!(actual_dense, 16_382);
    assert_eq!(estimate_lines(&dense, b'\n'), N);
    assert_eq!(index_all(&["-n"], &dense, 0).rows.len(), actual_dense);
    let rows = |sorted: Option<Sorted>| {
        indexed(sorted.unwrap())
            .iter()
            .map(|s| s.rows.len())
            .sum::<usize>()
    };
    for w in [1, 4] {
        assert!(sort(&skewed, &plain, w, actual - 1).is_none());
        assert!(sort(&skewed, &numeric, w, 10_000).is_none());
        assert!(sort(&skewed, &plain, w, actual).is_some());
        assert_eq!(rows(sort(&skewed, &numeric, w, N)), actual);
        assert_eq!(rows(sort(&dense, &buffered, w, usize::MAX)), actual_dense);
    }
}

#[test]
fn engine_gather_copy_tile_end_and_prefix8_kernels_handle_boundary_lengths() {
    let gather_to = |data: &[u8], rows: &[Rec], cap: usize| {
        let mut out = vec![0; cap + SLOP];
        let (n, len) = gather(data, rows, b'\n', cap, &mut out);
        out.truncate(len);
        (n, out)
    };
    assert_eq!(gather_to(b"", &[], 0), (0, vec![]));
    let mut data = vec![];
    for n in COPY_REV_LENS {
        data.extend((0..n).map(|j| b'a' + ((n + j) % 26) as u8));
        data.push(b'\n');
    }
    data.extend(b"tail_no_nl");
    let back = reversed(&data, b'\n');
    assert!(back.len() == data.len() + 1 && back.starts_with(b"tail_no_nl\n"));
    data.push(b'\n');
    assert_eq!(reversed(&back, b'\n'), data);

    assert_eq!(tile_end(&[], 0, 100), 0);
    let rows = [rec(0, 0, 10), rec(0, 11, 20), rec(0, 32, 63)];
    for (start, cap, want) in [
        (3, 100, 3),
        (0, 0, 0),
        (0, 10, 0),
        (0, 11, 1),
        (0, 31, 1),
        (0, 32, 2),
        (0, 96, 3),
    ] {
        assert_eq!(tile_end(&rows, start, cap), want);
    }
    let (mut data, mut rows) = (vec![], vec![]);
    for n in 64..128 {
        rows.push(rec(0, data.len(), n));
        data.extend((0..n).map(|j| b'!' + ((n * 7 + j) % 90) as u8));
        data.push(b'\n');
    }
    let want = data.clone();
    data.resize(want.len() + 128, 0);
    assert_eq!(gather_to(&data, &rows, want.len()), (64, want));
    let mut data: Vec<u8> = (0..200).map(|i| b'a' + i % 26).collect();
    data.extend(b"\nshort_tail");
    let rows = [rec(0, 0, 200), rec(0, 201, 10)];
    assert_eq!(gather_to(&data, &rows, 100), (0, vec![]));
    assert_eq!(gather_to(&data, &rows, 0), (0, vec![]));
    data.push(b'\n');
    assert_eq!(gather_to(&data[..211], &rows, 256), (2, data));

    let (mut data, mut rows) = (vec![], vec![]);
    for s in ["", "a", "1234567", "abcdefgh"] {
        rows.push(rec(word_of(s.as_bytes()), data.len(), s.len()));
        data.extend(s.bytes());
        data.push(b'\n');
    }
    for rev in [0, u64::MAX] {
        let rows: Vec<Rec> = rows
            .iter()
            .map(|r| Rec {
                key: r.key ^ rev,
                ..*r
            })
            .collect();
        let mut out = vec![0xaa; 64 + SLOP];
        assert_eq!(
            gather_words(&rows, b'\n', rev, 64, &mut out),
            (4, data.len())
        );
        assert_eq!(out[..data.len()], data);
    }
    assert!(crate::radix::all_le8(&rows));
    rows.push(rec(0, 0, 9));
    assert!(!crate::radix::all_le8(&rows));
}
