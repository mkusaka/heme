//! Functions of `std` against those of Rust, or against plain loops, on inputs made for their edges: every length around
//! the width of a vector, a wrong byte at every place, numbers halfway between two others.
//!
//! The values of `property` come from Blood. The tests of Blood itself are in `src/made/tests_*.rs`.

mod utf8 {
    use heme_rt::bytes::*;

    fn same(b: &[u8]) {
        assert_eq!(is_valid_utf8(b), std::str::from_utf8(b).is_ok(), "{b:x?}");
    }

    #[test]
    fn every_two_bytes_and_the_edges_of_longer_forms_agree_with_rust() {
        for a in 0..=255 {
            for b in 0..=255 {
                same(&[a, b]);
                let mut long = vec![b'x'; 100];
                for at in [0, 15, 31, 62, 63, 64, 95, 98] {
                    long[at] = a;
                    long[at + 1] = b;
                    same(&long);
                    long[at] = b'x';
                    long[at + 1] = b'x';
                }
            }
        }
        let edges = [0, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];
        for a in 0xe0..=0xff {
            for b in edges {
                for c in edges {
                    for d in edges {
                        same(&[a, b, c]);
                        same(&[a, b, c, d]);
                        for at in [0, 29, 30, 31, 61, 70] {
                            let mut long = vec![b'x'; 75];
                            long[at..at + 4].copy_from_slice(&[a, b, c, d]);
                            same(&long);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn text_cut_or_damaged_at_any_place_agrees_with_rust() {
        let text = "\u{434}\u{6771}a\u{1f600}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff} ".repeat(8);
        for from in 0..30 {
            for to in from..text.len() {
                same(&text.as_bytes()[from..to]);
            }
        }
        for at in 0..text.len() {
            for c in [0, 0x80, 0xbf, 0xc3, 0xe0, 0xed, 0xf4, 0xff] {
                let mut b = text.clone().into_bytes();
                b[at] = c;
                same(&b);
            }
        }
    }
}

mod dates {
    use heme_rt::time::*;

    #[test]
    fn civil_dates_round_trip() {
        assert_eq!(
            days_from_civil(Date {
                year: 1970,
                month: 1,
                day: 1
            }),
            0
        );
        assert_eq!(
            days_from_civil(Date {
                year: 2000,
                month: 3,
                day: 1
            }),
            11_017
        );
        let mut next = civil_from_days(-800_000);
        for n in -800_000..800_000 {
            let d = civil_from_days(n);
            assert_eq!(d, next);
            assert_eq!(days_from_civil(d), n);
            next = if d.day < days_in_month(d.year, d.month) {
                Date {
                    day: d.day + 1,
                    ..d
                }
            } else if d.month < 12 {
                Date {
                    month: d.month + 1,
                    day: 1,
                    ..d
                }
            } else {
                Date {
                    year: d.year + 1,
                    month: 1,
                    day: 1,
                }
            };
        }
    }
}

mod find {
    use heme_rt::bytes::find;

    /// Every branch by needle length, with few letters so that parts of the needle are everywhere.
    #[test]
    fn long_needles_are_found_where_a_plain_search_finds_them() {
        let mut seed = 11u64;
        let mut below = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut hits = 0;
        for _ in 0..20_000 {
            let letters = 1 + below(4);
            let len = below(700);
            let d: Vec<u8> = (0..len).map(|_| b'a' + below(letters) as u8).collect();
            let m = below(40).min(len);
            let cut = below(len - m + 1);
            let mut n = d[cut as usize..(cut + m) as usize].to_vec();
            if m > 0 && below(2) == 0 {
                n[below(m) as usize] = b'a' + below(5) as u8;
            }
            let to = below(len + 1);
            let from = below(to + 1);
            let part = &d[from as usize..to as usize];
            let at = match n.len() {
                0 => Some(0),
                k => part.windows(k).position(|w| w == n),
            };
            hits += u32::from(at.is_some());
            let want = at.map_or(to, |i| from + i as u64);
            assert_eq!(find(&d, from, to, &n), want, "{d:?} {from} {to} {n:?}");
        }
        assert!(hits > 5_000);
    }
}

mod json {
    use heme_rt::json::*;

    /// The rule of RFC 8259 and Blood, byte by byte.
    fn slow(b: &[u8]) -> Vec<u8> {
        let mut out = vec![b'"'];
        for &c in b {
            match c {
                b'"' | b'\\' => out.extend([b'\\', c]),
                8 => out.extend(b"\\b"),
                9 => out.extend(b"\\t"),
                10 => out.extend(b"\\n"),
                12 => out.extend(b"\\f"),
                13 => out.extend(b"\\r"),
                0..32 => out.extend(format!("\\u{c:04x}").bytes()),
                _ => out.push(c),
            }
        }
        out.push(b'"');
        out
    }

    fn same(b: &[u8]) {
        let want = slow(b);
        for before in [&b""[..], b"x"] {
            let mut out = before.to_vec();
            push_str_bytes(&mut out, b);
            assert_eq!(&out[before.len()..], want, "{b:?}");
        }
        assert_eq!(bytes_encoded_len(b), want.len() as u64, "{b:?}");
    }

    #[test]
    fn every_byte_is_written_as_the_rule_says_at_every_place() {
        for c in 0..=255 {
            for n in [1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 65] {
                for at in 0..n {
                    let mut b = vec![b'a'; n];
                    b[at] = c;
                    same(&b);
                }
            }
        }
    }

    #[test]
    fn two_escapes_at_any_distance_are_both_found() {
        for n in (0..70).chain([127, 128, 129, 159, 160, 161, 255, 256, 257, 300]) {
            let plain: Vec<u8> = "\u{434}\u{7f}z\u{6771} ".bytes().cycle().take(n).collect();
            same(&plain);
            for i in 0..n {
                for j in [i, i + 1, i + 2, i + 7, i + 16, i + 31, i + 33, n - 1] {
                    let mut b = plain.clone();
                    b[i] = b'\n';
                    if j < n {
                        b[j] = 0x1f;
                    }
                    same(&b);
                }
            }
        }
    }
}

mod int {
    use heme_rt::num::*;
    use heme_rt::{Malformed, OneOf2, Overflow};

    use std::num::{IntErrorKind, ParseIntError};

    #[derive(Debug, PartialEq)]
    enum ParseError {
        Malformed,
        Overflow,
    }
    fn kind<T>(r: Result<T, OneOf2<Malformed, Overflow>>) -> Result<T, ParseError> {
        r.map_err(|e| match e {
            OneOf2::A(_) => ParseError::Malformed,
            OneOf2::B(_) => ParseError::Overflow,
        })
    }
    fn of<T>(r: Result<T, ParseIntError>) -> Result<T, ParseError> {
        r.map_err(|e| match e.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => ParseError::Overflow,
            _ => ParseError::Malformed,
        })
    }

    /// Rust's parsers have the same grammar. They say which error comes first in another order when a
    /// number is too large and has a wrong byte as well, so only success counts there.
    fn same(s: &str) {
        assert_eq!(parse_i64(s).ok(), s.parse::<i64>().ok(), "{s:?}");
        assert_eq!(
            parse_i64_bytes(s.as_bytes()).ok(),
            s.parse::<i64>().ok(),
            "{s:?}"
        );
        assert_eq!(parse_u64(s).ok(), s.parse::<u64>().ok(), "{s:?}");
        for radix in [2, 8, 10, 16, 36] {
            let want = u64::from_str_radix(s, radix).ok();
            assert_eq!(
                parse_u64_radix(s, radix as u8).ok(),
                want,
                "{s:?} in {radix}"
            );
        }
        let digits = s.trim_start_matches(['+', '-']);
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && s.len() - digits.len() < 2
        {
            assert_eq!(kind(parse_i64(s)), of(s.parse::<i64>()), "{s:?}");
            if !s.starts_with('-') {
                assert_eq!(kind(parse_u64(s)), of(s.parse::<u64>()), "{s:?}");
            }
        }
    }

    #[test]
    fn numbers_of_every_length_agree_with_rust() {
        let mut x = 7u64;
        for i in 0..60_000 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let v = (x ^ (x >> 29)) >> (i % 64);
            for s in [
                format!("{v}"),
                format!("-{v}"),
                format!("+{v}"),
                format!("{v:x}"),
                format!("{v:o}"),
                format!("{v:b}"),
                format!("{v:030}"),
            ] {
                same(&s);
            }
        }
        for v in [
            i128::from(i64::MIN),
            i128::from(i64::MAX),
            i128::from(u64::MAX),
            0,
        ] {
            for d in -3..=3 {
                same(&(v + d).to_string());
                same(&format!("{:x}", (v + d).unsigned_abs()));
                same(&format!("{:o}", (v + d).unsigned_abs()));
                same(&format!("{:b}", (v + d).unsigned_abs()));
            }
        }
    }

    #[test]
    fn a_wrong_byte_at_any_place_is_refused() {
        for n in 0..70 {
            for plain in ["1".repeat(n), "0".repeat(n), "7".repeat(n)] {
                same(&plain);
                for at in 0..n {
                    for c in [
                        "/", ":", " ", "+", "-", "_", "g", "G", "@", "`", "a", "F", "\0", "\u{e9}",
                    ] {
                        same(&format!("{}{c}{}", &plain[..at], &plain[at + 1..]));
                    }
                }
            }
        }
        for s in ["", "+", "-", "+-1", "--1", "-0", "+0", "0x10", " 1", "1 "] {
            same(s);
        }
    }
}

mod float {
    use heme_rt::num::*;

    /// Rust's parser documents the same grammar and rounding.
    fn same(s: &str) {
        let got = parse_f64_bytes(s.as_bytes()).ok().map(f64::to_bits);
        let want = s.parse::<f64>().ok().map(f64::to_bits);
        let nan = |x: Option<u64>| x.is_some_and(|x| f64::from_bits(x).is_nan());
        assert!(
            got == want || nan(got) && nan(want),
            "{s:?}: {got:x?} {want:x?}"
        );
    }

    fn next(x: &mut u64) -> u64 {
        *x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *x ^ (*x >> 29)
    }

    #[test]
    fn numbers_of_all_sizes_read_back_and_agree_with_rust() {
        let mut r = 7;
        for _ in 0..40_000 {
            let x = f64::from_bits(next(&mut r));
            if x.is_finite() {
                same(&format!("{x}"));
                same(&format!("{x:e}"));
                same(&format!("{x:.17e}"));
                same(&format!("{x:.25e}"));
            }
            let (a, b) = (next(&mut r) >> (r % 64), next(&mut r) >> (r % 61));
            same(&format!("{a}.{b}"));
            same(&format!("-{a}.{b}e{}", (r % 700) as i64 - 350));
            same(&format!("+.{b}"));
            same(&format!("{a}{b}{a}"));
        }
    }

    #[test]
    fn ties_and_limits_agree_with_rust() {
        for bits in [
            0,
            1,
            2,
            0xf_ffff_ffff_ffff,
            0x10_0000_0000_0000,
            0x7fef_ffff_ffff_ffff,
            0x3ff0_0000_0000_0000,
        ] {
            // Exactly between two neighbors, and one digit to each side of it.
            let x = f64::from_bits(bits);
            let up = f64::from_bits(bits + 1);
            if up.is_finite() {
                let (a, b) = (format!("{x:.1100}"), format!("{up:.1100}"));
                let mut mid = Vec::new();
                let mut rem = 0;
                for (p, q) in a.bytes().zip(b.bytes()).skip(a.len().abs_diff(b.len())) {
                    if p == b'.' {
                        mid.push(b'.');
                        continue;
                    }
                    let sum = rem * 10 + (p - b'0') + (q - b'0');
                    mid.push(b'0' + sum / 2 % 10);
                    rem = sum % 2;
                }
                let mid = String::from_utf8(mid).unwrap();
                for s in [mid.clone(), format!("{mid}1"), format!("{mid}0")] {
                    same(&s);
                }
            }
        }
        for s in [
            "",
            "+",
            "-",
            ".",
            "e",
            "1e",
            "1e+",
            "1e-",
            ".e1",
            "1.",
            ".1",
            "1..2",
            "1.2.3",
            " 1",
            "1 ",
            "0x1",
            "1_0",
            "inf",
            "-Infinity",
            "+iNf",
            "nan",
            "-NaN",
            "infinit",
            "nano",
            "1e400",
            "1e-400",
            "-0",
            "-0.0e5",
            "0e999999999999999999999",
            "1e99999999999999999999",
            "1e-99999999999999999999",
            "2.2250738585072011e-308",
            "4.9406564584124654e-324",
            "2.4703282292062327e-324",
            "2.4703282292062328e-324",
            "1.7976931348623157e308",
            "1.7976931348623159e308",
            "9007199254740993",
            "9007199254740992.99999999999999999999",
            "18446744073709551616",
            "0.000000000000000000000000000001",
        ] {
            same(s);
        }
        for n in 0..60 {
            let (zeros, nines) = ("0".repeat(n), "9".repeat(n));
            for s in [
                format!("{zeros}1"),
                format!("0.{zeros}1"),
                format!("1{zeros}"),
                format!("1{zeros}.5"),
                nines.clone(),
                format!("{nines}.{nines}"),
                format!("0.{nines}"),
                format!("{nines}x"),
                format!("{nines}."),
                format!("{nines}e-{n}"),
            ] {
                same(&s);
            }
        }
    }
}

mod sort {
    use heme_rt::slice::*;

    fn check(v: &[u64]) {
        let mut want = v.to_vec();
        want.sort_unstable();
        let mut got = v.to_vec();
        sort_u64(&mut got);
        assert!(got == want, "sort_u64 of {}", v.len());
        let mut got = v.to_vec();
        sort_unstable(&mut got);
        assert!(got == want, "sort_unstable_u64 of {}", v.len());
        let signed: Vec<i64> = v.iter().map(|&x| x as i64).collect();
        let mut want = signed.clone();
        want.sort_unstable();
        let mut got = signed;
        sort_i64(&mut got);
        assert!(got == want, "sort_i64 of {}", v.len());
    }

    #[test]
    fn all_lengths_and_shapes_are_sorted_as_rust_sorts_them() {
        let mut x = 7u64;
        let mut next = || {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            x ^ (x >> 29)
        };
        let lengths = (0..=130).chain([
            255, 256, 257, 511, 512, 513, 1023, 1024, 1025, 4095, 4096, 4097, 9000, 16384, 16385,
            40_000,
        ]);
        for n in lengths {
            let random: Vec<u64> = (0..n).map(|_| next()).collect();
            check(&random);
            for shift in [1, 20, 33, 48, 56, 60, 63] {
                check(&random.iter().map(|v| v >> shift).collect::<Vec<_>>());
                check(&random.iter().map(|v| v << shift).collect::<Vec<_>>());
            }
            // Many equal keys, keys that differ only at one end, and one crowded bucket.
            check(&random.iter().map(|v| (v & 3) << 40 | 5).collect::<Vec<_>>());
            check(
                &random
                    .iter()
                    .map(|v| if v & 7 == 0 { *v } else { v & 0xffff })
                    .collect::<Vec<_>>(),
            );
            let mut sorted = random.clone();
            sorted.sort_unstable();
            check(&sorted);
            for _ in 0..3 {
                if n > 1 {
                    let (i, j) = (next() as usize % n, next() as usize % n);
                    sorted.swap(i, j);
                    check(&sorted);
                }
            }
            sorted.reverse();
            check(&sorted);
        }
    }
}

mod text {
    use heme_rt::Bytes;
    use heme_rt::bytes::{
        find as find_seq, find_byte, find_byte2, find_byte3, find_non_ascii, mask64,
    };
    use heme_rt::json::{bytes_encoded_len as json_encoded_len, push_str_bytes as push_json_str};
    use heme_rt::text::{fmt_f64_fixed, write_i64};

    #[test]
    fn fixed_formatting_rounds_ties_away_from_zero() {
        for (x, p, want) in [
            (0.5, 0, "1"),
            (-0.5, 0, "-1"),
            (2.5, 0, "3"),
            (0.125, 2, "0.13"),
            (9.5, 0, "10"),
            (-99.5, 0, "-100"),
            (0.9999999, 2, "1.00"),
            (1.005, 2, "1.00"),
            (2.0 / 3.0, 2, "0.67"),
            (-0.0, 1, "-0.0"),
            (1e300, 0, &format!("{:.0}", 1e300)),
        ] {
            assert_eq!(fmt_f64_fixed(x, p), want, "{x} at {p}");
        }
    }

    #[test]
    fn integers_are_written_in_place() {
        let mut b = [0; 24];
        for x in [0, 7, -7, 10, 99, 100, i64::MAX, i64::MIN] {
            let end = write_i64(&mut b, 1, x) as usize;
            assert_eq!(&b[1..end], x.to_string().as_bytes());
        }
    }

    #[test]
    fn hex_is_filled_to_its_width() {
        for x in [0, 1, 15, 16, 255, 0x1234_5678_9abc_def0, u64::MAX] {
            for w in 0..20 {
                let mut out = Bytes::new();
                heme_rt::bytes_::push_hex(&mut out, x, w, heme_rt::Case::Lower);
                assert_eq!(out, format!("{x:0w$x}", w = w as usize).as_bytes());
            }
        }
    }

    #[test]
    fn json_strings_measure_what_they_write() {
        let all: Vec<u8> = (0..128).collect();
        let mut out = Vec::new();
        push_json_str(&mut out, &all);
        assert_eq!(out.len() as u64, json_encoded_len(&all));
        assert!(out.starts_with(b"\"\\u0000\\u0001"));
        assert!(out.windows(4).any(|w| w == b"\\b\\t"));
        assert!(out.ends_with(b"}~\x7f\""));
    }

    #[test]
    fn searches_stop_at_their_bound() {
        assert_eq!(find_seq(b"abcabd", 0, 6, b"abd"), 3);
        assert_eq!(find_seq(b"abcabd", 0, 5, b"abd"), 5);
        assert_eq!(find_non_ascii("abcdefghijk\u{e9}".as_bytes(), 0, 13), 11);
        assert_eq!(find_non_ascii(b"abcdefghijk", 2, 11), 11);
    }

    /// The searches against plain ones: near and far hits, every bound, partial matches.
    #[test]
    fn searches_agree_with_plain_loops() {
        let mut seed = 7u64;
        let mut below = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for _ in 0..20_000 {
            let letters = 3 * (1 + below(3));
            let len = below(300);
            let mut letter = |high: u64| match below(high) {
                0 => 0x80 + below(3) as u8,
                _ => b'a' + below(letters) as u8,
            };
            let d: Vec<u8> = (0..len).map(|_| letter(9)).collect();
            let n: Vec<u8> = (0..len % 6).map(|_| letter(u64::MAX)).collect();
            let to = below(len + 1);
            let from = below(to + 1);
            let part = &d[from as usize..to as usize];
            let first = |f: &dyn Fn(u8) -> bool| {
                let at = part.iter().position(|c| f(*c));
                at.map_or(to, |i| from + i as u64)
            };
            assert_eq!(find_byte(&d, from, to, b'c'), first(&|c| c == b'c'));
            let two = first(&|c| c == b'c' || c == b'd');
            assert_eq!(find_byte2(&d, from, to, b'c', b'd'), two);
            let three = first(&|c| c == b'c' || c == b'd' || c == 0x81);
            assert_eq!(find_byte3(&d, from, to, b'c', b'd', 0x81), three);
            assert_eq!(find_non_ascii(&d, from, to), first(&|c| c >= 0x80));
            let at = match n.len() {
                0 => Some(0),
                k => part.windows(k).position(|w| w == n),
            };
            let want = at.map_or(to, |i| from + i as u64);
            assert_eq!(find_seq(&d, from, to, &n), want, "{d:?} {from} {to} {n:?}");
        }
        let line = [b"ab\n".repeat(21), b"\n".to_vec()].concat();
        let want = (0..64).fold(0, |m, i| m | u64::from(line[i] == b'\n') << i);
        assert_eq!(mask64(&line, 0, b'\n'), want);
    }
}

mod property {
    use heme_rt::Tape;
    use heme_rt::testing::property;

    /// The values come from a Blood program that calls the same functions of its `std`: the seed of a
    /// run, the trial, the seed of the trial, and what a fresh tape gives for `pick(1000)` and then
    /// `uint_span(5, 90)`.
    #[test]
    fn property_draws_what_blood_draws() {
        let want = [
            (5, 0, 7_687_626_429_108_956_431, 704, 86),
            (5, 1, 9_893_497_053_500_765_580, 547, 63),
            (5, 2, 14_449_662_404_081_437_896, 355, 40),
            (
                1_311_768_467_463_790_321,
                0,
                16_431_377_225_426_611_534,
                874,
                16,
            ),
            (
                1_311_768_467_463_790_321,
                1,
                3_943_967_015_477_376_802,
                80,
                14,
            ),
            (
                1_311_768_467_463_790_321,
                2,
                15_030_693_473_877_699_472,
                576,
                47,
            ),
        ];
        for (_, _, derived, picked, spanned) in want {
            let mut t = Tape::fresh(derived);
            assert_eq!((t.pick(1000), t.uint_span(5, 90)), (picked, spanned));
        }
        for run in want.chunks(3) {
            let mut drawn = Vec::new();
            property("drawn", run[0].0, 3, |t| {
                drawn.push((t.pick(1000), t.uint_span(5, 90)));
                true
            });
            let expected: Vec<(u64, u64)> = run.iter().map(|w| (w.3, w.4)).collect();
            assert_eq!(drawn, expected);
        }
        // The seed 0 stands for the hash of the name.
        let draws = |seed| {
            let mut all = Vec::new();
            property("property", seed, 3, |t| {
                all.push(t.pick_any());
                true
            });
            all
        };
        assert_eq!(draws(0), draws(6_402_547_591_711_310_984));
        assert_ne!(draws(0), draws(7));
    }
}

mod map {
    use heme_rt::{SecureMap, SipHash, SipKey};

    use std::collections::HashMap;

    /// The reference vectors' key, and the first bytes 0, 1, 2, ...
    fn key() -> SipKey {
        SipKey::from_bytes(std::array::from_fn(|i| i as u8))
    }

    #[test]
    fn short_words_hash_like_their_bytes() {
        for n in 0..=8u64 {
            let b: Vec<u8> = (0..n as u8).map(|i| i.wrapping_mul(37) ^ 0xa5).collect();
            assert_eq!(b.sip_hash(key()), key().hash13(&b), "length {n}");
        }
        assert_eq!(7u64.sip_hash(key()), key().hash13(&7u64.to_le_bytes()));
        assert_eq!(
            (-2i32).sip_hash(key()),
            key().hash13(&(-2i32).to_le_bytes())
        );
    }

    #[test]
    fn random_edits_match_a_model() {
        let mut m = SecureMap::with_key(key());
        let mut model = HashMap::new();
        let mut x = 0x1234_5678_9abc_def0u64;
        for step in 0..60_000u64 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            // The key range breathes, so tables grow, drain and refill.
            let k = (x >> 20) % if step % 20_000 < 10_000 { 3000 } else { 40 };
            if x % 5 < 3 {
                m.insert(k, step);
                model.insert(k, step);
            } else {
                assert_eq!(m.remove(&k), model.remove(&k));
            }
            assert_eq!(m.len(), model.len() as u64);
            assert_eq!(m.get_view(&k), model.get(&k));
        }
        for (k, v) in m.keys.iter().zip(&m.values) {
            assert_eq!(model.get(k), Some(v));
        }
    }

    #[test]
    fn owned_keys_answer_borrowed_lookups() {
        let mut m = SecureMap::with_key(key());
        for i in 0..50u64 {
            m.insert(heme_rt::text(&[&"name", &i]), i);
        }
        assert_eq!(m.get_cloned_str("name31"), Some(31));
        assert!(!m.contains_str("name50"));
        assert_eq!(&*m.keys[7], "name7");
    }
}

mod fixed {
    use heme_rt::text::fmt_f64_fixed;

    /// The same through the exact formatter of the standard library.
    fn plain(x: f64, decimals: u64) -> String {
        let p = decimals.min(18) as usize;
        if !x.is_finite() {
            return if x.is_nan() {
                "NaN".to_string()
            } else {
                (if x < 0.0 { "-inf" } else { "inf" }).to_string()
            };
        }
        // The formatter rounds exact ties to even. A tie has one more digit, a 5,
        // and a power-of-two denominator no larger than 2^(p + 1).
        let scaled = x * (1u64 << (p + 1)) as f64;
        if scaled.is_finite() && scaled.fract() == 0.0 {
            let s = format!("{x:.*}", p + 1);
            if s.ends_with('5') {
                return round_up_last(s, p);
            }
        }
        format!("{x:.p$}")
    }

    /// Drop the final digit of `s` and add one in the place before it.
    fn round_up_last(s: String, p: usize) -> String {
        let mut b = s.into_bytes();
        b.pop();
        if p == 0 {
            b.pop();
        }
        let mut i = b.len();
        loop {
            if i == 0 || b[i - 1] == b'-' {
                b.insert(i, b'1');
                break;
            }
            i -= 1;
            match b[i] {
                b'.' => {}
                b'9' => b[i] = b'0',
                _ => {
                    b[i] += 1;
                    break;
                }
            }
        }
        String::from_utf8(b).expect("digits are ASCII")
    }

    #[test]
    fn fixed_formatting_agrees_with_the_exact_formatter() {
        let check = |x: f64| {
            for p in [0, 1, 2, 3, 6, 15, 17, 18, 40] {
                assert_eq!(fmt_f64_fixed(x, p), plain(x, p), "{x:e} at {p}");
            }
        };
        for x in [
            0.0,
            0.5,
            2.5,
            0.125,
            1.005,
            9.5,
            0.9999999999,
            5e-324,
            f64::MIN_POSITIVE,
            f64::MAX,
            f64::INFINITY,
            f64::NAN,
            4503599627370495.5,
            4503599627370496.0,
            9007199254740991.0,
            18446744073709551615.0,
        ] {
            check(x);
            check(-x);
        }
        // Around every power of two, where the shift changes.
        for e in 0..2047u64 {
            for m in [0, 1, (1 << 52) - 1, 1 << 51] {
                check(f64::from_bits(e << 52 | m));
            }
        }
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for i in 0..20_000u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            check(f64::from_bits(state));
            // Everyday sizes, and exact ties at each precision.
            check((state >> 24) as f64 / 1e6);
            check((state >> 40) as f64 / (1u64 << (i % 20)) as f64);
        }
    }
}
