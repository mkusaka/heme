use super::*;
use crate::fuzzy::masks::Key;
use crate::fuzzy::scan::Skip;
use crate::plan::{Lead, Plan};
use crate::records::Search;

/// The scan of all lines that end before `to` by another way, one line after the other.
fn ref_scan(
    needle: &[u8],
    text: &[u8],
    (from, to): Span,
    separator: u8,
    (folded, scored): (bool, bool),
    max: usize,
) -> (usize, Vec<Hit>) {
    let mut out = Vec::new();
    let to = to.min(text.len());
    if from >= to {
        return (from, out);
    }
    if needle.is_empty() {
        return (to, out);
    }
    let mut m = M::new(Case::Smart);
    let mut at = from;
    while at < to {
        let line = &text[at..to];
        let len = line.iter().position(|b| *b == separator);
        let next = len.map_or(to, |n| at + n + 1);
        let mut line = &line[..len.unwrap_or(line.len())];
        let mut cr = false;
        if separator == b'\n'
            && len.is_some()
            && let Some(short) = line.strip_suffix(b"\r")
        {
            (line, cr) = (short, true);
        }
        let score = if scored {
            m.score_only_folded(needle, line, folded)
        } else {
            is_subseq(needle, line, folded).then_some(0)
        };
        if let Some(score) = score {
            out.push(Hit::new(at, line.len(), cr, score));
            if out.len() == max {
                return (next, out);
            }
        }
        at = next;
    }
    (to, out)
}

/// No byte to skip to.
const NO_SKIP: (u8, u8) = (0, 0);

/// Adds the hits of one fuzzy term with the bytes `needle` to `out`. The flags of `skip` are those
/// of Blood: 1 to skip to its byte, 2 in both cases, 4 for the first byte of the needle. With 8 the
/// text is ASCII.
#[expect(clippy::too_many_arguments)]
fn scan(
    needle: &[u8],
    text: &[u8],
    (from, to): Span,
    separator: u8,
    (folded, scored): (bool, bool),
    (byte, flags): (u8, u8),
    max: usize,
    out: &mut Vec<Hit>,
) -> usize {
    let mut term = Term::new(Kind::Fuzzy, false, "", Case::Sensitive);
    term.needle = Needle::new(needle, folded);
    term.plain = !term.needle.folds_wide || flags & 8 != 0;
    let ascii = term.needle.ascii;
    let mut key = Key::exact(byte);
    if flags & 2 != 0 {
        // Also for a byte that is no letter, which `Key::new` would not do.
        key = Key {
            byte: byte | 0x20,
            alpha: true,
        };
    }
    let skip = Skip {
        key,
        first: flags & 4 != 0,
    };
    let plan = Plan {
        query: Query {
            groups: vec![vec![term]],
        },
        lead: if ascii { Lead::Only } else { Lead::None },
        // Only a scan for ASCII gets one that a caller chose.
        skip: (ascii && flags & 1 != 0).then_some(skip),
        impossible: false,
    };
    let search = Search {
        text,
        plan: &plan,
        separator,
    };
    search.batch(&mut Matcher::new(), from, to, scored, max, out)
}

/// The number of hits, which are those of the reference.
#[track_caller]
fn check(
    needle: &[u8],
    text: &[u8],
    range: Span,
    separator: u8,
    how: (bool, bool),
    skip: (u8, u8),
    max: usize,
) -> usize {
    let mut out = Vec::new();
    let next = scan(needle, text, range, separator, how, skip, max, &mut out);
    let (want_next, want) = ref_scan(needle, text, range, separator, how, max);
    let fields = |hits: &[Hit]| {
        hits.iter()
            .map(|h| (h.start, h.len(), h.cr(), h.score))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (next, fields(&out)),
        (want_next, fields(&want)),
        "{needle:?} {text:?} {range:?}"
    );
    out.len()
}

#[test]
fn scan_ascii_records_matches_the_scalar_reference_on_seeded_inputs() {
    let syms = [
        "a", "b", "s", "k", "x", "A", "B", "\r", "\n", "\r\n", "\0", "é", "É", "\u{17f}",
        "\u{212a}",
    ];
    seeded(|mut t| {
        for _ in 0..80 {
            let mut text: String = (0..t.pick(80)).map(|_| t.of(&syms)).collect();
            let len = text.len();
            if t.bool() {
                text += &"x".repeat(64);
            }
            let text = text.as_bytes();
            let separator = t.of(b"\n\0a");
            let range = (t.pick(len + 4), t.pick(text.len() + 8));
            let needle: String = (0..t.pick(6)).map(|_| t.of(&syms[..13])).collect();
            let needle = needle.as_bytes();
            let how = (t.bool(), t.bool());
            let max = t.of(&[0, 1, 2, 5]);
            let mut skip = match t.pick(4) {
                1 => (separator, 1),
                2 => (separator ^ 32, 3),
                3 if !needle.is_empty() && needle.is_ascii() && !how.0 => {
                    let k = t.pick(needle.len());
                    (needle[k], if k == 0 && t.bool() { 5 } else { 1 })
                }
                _ => NO_SKIP,
            };
            let to = range.1.min(text.len());
            if range.0 < to && text[range.0..to].is_ascii() && t.bool() {
                skip.1 |= 8;
            }
            check(needle, text, range, separator, how, skip, max);
        }
    });
}

#[test]
fn scan_ascii_records_handles_non_ascii_needles_crlf_bounds_skip_hints_and_folded_exists() {
    // Non-ASCII needles across short SIMD and long paths, split UTF-8, CRLF, and max_hits = 1.
    let long = repeat_str(70, "z", "Éxab");
    let records = [
        &b"s"[..],
        "é".as_bytes(),
        "É\r".as_bytes(),
        b"\xc3x\xa9",
        "Éxab".as_bytes(),
        "éab".as_bytes(),
        "abcdefghijklmnopÉ".as_bytes(),
        long.as_bytes(),
        "Éxab".as_bytes(),
    ];
    let text = &records.join(&b'\n')[..];
    let uni_needles = [
        &b"\xa9"[..],
        b"\xc3\xa9",
        b"\xc5\xbf",
        b"\xc3\xa9ab",
        b"abcdefghijklmnop\xc3\xa9",
    ];
    for q in uni_needles {
        for folded in FOLDS {
            for scored in [true, false] {
                check(
                    q,
                    text,
                    (0, text.len()),
                    b'\n',
                    (folded, scored),
                    (0xC5, 1),
                    0,
                );
            }
        }
    }
    let mut one = Vec::new();
    assert!(
        scan(
            b"\xc5\xbf",
            text,
            (0, text.len()),
            b'\n',
            (true, true),
            NO_SKIP,
            1,
            &mut one
        ) == 2
    );
    assert!(one.len() == 1);
    assert!(one[0].start == 0);
    // Lone trailing CR preserved at bounded stop; CRLF stripped only when stop is past LF.
    let simd_x = bytes_with_tail(b"foo\r", b"x\n", 64);
    let simd_nl = bytes_with_tail(b"foo\r", b"\n", 64);
    let long_x = bytes_with_tail(b"foo\r", b"x", 64);
    let long_nl = bytes_with_tail(repeat_bytes(65, b"a", b"\r\n"), b"", 64);
    let cr_qs = [&b"foo\r"[..], b"\r", b"foo"];
    let cr_uqs = [&b"\xc3\xa9\r"[..], b"\xc3\xa9"];
    for scored in [true, false] {
        for folded in FOLDS {
            for q in cr_qs {
                assert!(check(q, &simd_x, (0, 4), b'\n', (folded, scored), NO_SKIP, 0) == 1);
                assert!(check(q, &simd_nl, (0, 4), b'\n', (folded, scored), NO_SKIP, 0) == 1);
                assert!(check(q, b"foo\rx", (0, 4), b'\n', (folded, scored), NO_SKIP, 0) == 1);
                assert!(check(q, b"foo\r\n", (0, 4), b'\n', (folded, scored), NO_SKIP, 0) == 1);
            }
            assert!(
                check(
                    b"foo\r",
                    &long_x,
                    (0, 4),
                    b'\n',
                    (folded, scored),
                    NO_SKIP,
                    0
                ) == 1
            );
            assert!(
                check(
                    b"a\r",
                    &long_nl,
                    (0, 66),
                    b'\n',
                    (folded, scored),
                    NO_SKIP,
                    0
                ) == 1
            );
            for q in cr_uqs {
                assert!(
                    check(
                        q,
                        b"\xc3\xa9\rx",
                        (0, 3),
                        b'\n',
                        (folded, scored),
                        NO_SKIP,
                        0
                    ) == 1
                );
                assert!(
                    check(
                        q,
                        b"\xc3\xa9\r\n",
                        (0, 3),
                        b'\n',
                        (folded, scored),
                        NO_SKIP,
                        0
                    ) == 1
                );
            }
        }
    }
    let mut hits = Vec::new();
    assert!(
        scan(
            b"foo",
            &simd_nl,
            (0, 4),
            b'\n',
            (false, true),
            NO_SKIP,
            0,
            &mut hits
        ) == 4
    );
    assert!(hits.len() == 1);
    assert!(hits[0].start == 0);
    assert_eq!((hits[0].len(), hits[0].cr()), (4, 0));
    hits.clear();
    assert!(
        scan(
            b"\xc3\xa9",
            b"\xc3\xa9\r\n",
            (0, 3),
            b'\n',
            (false, true),
            NO_SKIP,
            0,
            &mut hits
        ) == 3
    );
    assert!(hits.len() == 1);
    assert_eq!((hits[0].len(), hits[0].cr()), (3, 0));
    hits.clear();
    assert!(
        scan(
            b"foo\r",
            b"zz\nfoo\r\n",
            (3, 7),
            b'\n',
            (false, true),
            NO_SKIP,
            0,
            &mut hits
        ) == 7
    );
    assert!(hits.len() == 1);
    assert!(hits[0].start == 3);
    assert_eq!((hits[0].len(), hits[0].cr()), (4, 0));
    let crlf_simd = bytes_with_tail(b"foo\r\nbar", b"", 64);
    hits.clear();
    assert!(
        scan(
            b"foo",
            b"foo\r\nbar",
            (0, 5),
            b'\n',
            (false, true),
            NO_SKIP,
            0,
            &mut hits
        ) == 5
    );
    assert!(hits.len() == 1);
    assert_eq!((hits[0].len(), hits[0].cr()), (3, 1));
    assert!(
        check(
            b"foo",
            b"foo\r\nbar",
            (0, 8),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 1
    );
    assert!(
        check(
            b"foo\r",
            b"foo\r\nbar",
            (0, 5),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 0
    );
    assert!(check(b"foo", &crlf_simd, (0, 5), b'\n', (false, true), NO_SKIP, 0) == 1);
    assert!(
        check(
            b"foo\r",
            &crlf_simd,
            (0, 5),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 0
    );
    hits.clear();
    assert!(
        scan(
            b"\xc3\xa9",
            b"\xc3\xa9\r\nbar",
            (0, 4),
            b'\n',
            (false, true),
            NO_SKIP,
            0,
            &mut hits
        ) == 4
    );
    assert!(hits.len() == 1);
    assert_eq!((hits[0].len(), hits[0].cr()), (2, 1));
    assert!(
        check(
            b"\xc3\xa9\r",
            b"\xc3\xa9\r\nbar",
            (0, 4),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 0
    );
    // Separator-colliding skip hints disabled and bounds clamped.
    assert!(
        check(
            b"ab",
            b"a\nb\n",
            (0, 4),
            b'\n',
            (false, true),
            (b'\n', 1),
            0
        ) == 0
    );
    assert!(
        check(
            b"ab",
            b"a\nb\n",
            (0, 4),
            b'\n',
            (false, true),
            (b'\n', 5),
            0
        ) == 0
    );
    assert!(
        check(
            b"ab",
            &bytes_with_tail(b"a\nb\n", b"", 64),
            (0, 4),
            b'\n',
            (false, true),
            (b'\n', 1),
            0
        ) == 0
    );
    assert!(
        check(
            b"ab",
            b"a\nb\nab\n",
            (0, 7),
            b'\n',
            (false, true),
            (b'\n', 1),
            0
        ) == 1
    );
    assert!(
        check(
            b"ab",
            b"a\nb\nab\n",
            (0, 7),
            b'\n',
            (false, true),
            (b'*', 3),
            0
        ) == 1
    );
    assert!(check(b"xy", b"xayaxy", (0, 6), b'a', (false, true), (b'A', 3), 0) == 1);
    assert!(check(b"ab", b"a\x00b\x00", (0, 4), 0, (false, true), (b' ', 3), 0) == 0);
    assert!(
        check(
            b"foo",
            b"foo\nbar",
            (7, 7),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 0
    );
    assert!(
        check(
            b"foo",
            b"foo\nbar",
            (5, 3),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 0
    );
    assert!(
        check(
            b"foo",
            b"foo\nbar",
            (12, 20),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 0
    );
    assert!(check(b"", b"foo\nbar", (5, 3), b'\n', (false, true), NO_SKIP, 0) == 0);
    assert!(check(b"", b"foo\nbar", (0, 100), b'\n', (false, true), NO_SKIP, 0) == 0);
    assert!(
        check(
            b"bar",
            b"foo\nbar",
            (0, 100),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 1
    );
    assert!(
        check(
            b"\xc3\xa9",
            b"a\n\xc3\xa9",
            (0, 100),
            b'\n',
            (false, true),
            NO_SKIP,
            0
        ) == 1
    );
    // Pre-reached max_hits returns pos0 without scanning.
    let mut pre = vec![Hit::new(99, 1, false, 1)];
    assert!(
        scan(
            b"a",
            b"a\nb\n",
            (0, 4),
            b'\n',
            (false, true),
            NO_SKIP,
            1,
            &mut pre
        ) == 0
    );
    assert!(
        scan(
            b"a",
            b"xx\na\nb\n",
            (3, 7),
            b'\n',
            (false, true),
            NO_SKIP,
            1,
            &mut pre
        ) == 3
    );
    assert!(
        scan(
            b"\xc3\xa9",
            b"\xc3\xa9\n",
            (0, 3),
            b'\n',
            (false, true),
            NO_SKIP,
            1,
            &mut pre
        ) == 0
    );
    let simd_pre = bytes_with_tail(b"foo\nbar", b"", 64);
    assert!(
        scan(
            b"foo",
            &simd_pre,
            (0, simd_pre.len()),
            b'\n',
            (false, true),
            NO_SKIP,
            1,
            &mut pre
        ) == 0
    );
    assert!(
        scan(
            b"",
            b"a\n",
            (0, 2),
            b'\n',
            (false, true),
            NO_SKIP,
            1,
            &mut pre
        ) == 0
    );
    assert!(pre.len() == 1);
    assert!(pre[0].start == 99);
    // Branchless multi-line skip sweep and 64-byte multi-record drain.
    let raw = bytes_with_tail(
        b"aaa\nbbb\r\n\nccc\nddd\nmain\r\neee\nfff\n",
        b"ggg\nte\xc5\xbft\nhhh\n\xe2\x84\xaa\niii\njjj\n",
        64,
    );
    let sw_qs = [
        &b"main"[..],
        b"test",
        b"zzz",
        b"s\r",
        b"bbb",
        b"kkk",
        b"sss",
    ];
    for nd in sw_qs {
        for st in 1..70 {
            check(nd, &raw, (0, st), b'\n', (true, true), NO_SKIP, 0);
            check(nd, &raw, (0, st), b'\n', (false, false), NO_SKIP, 0);
        }
    }
    let long_rec = repeat_bytes(80, b"x", b"\nmain\nzzzz\n");
    hits.clear();
    assert!(
        scan(
            b"main",
            &long_rec,
            (0, long_rec.len()),
            b'\n',
            (true, true),
            NO_SKIP,
            1,
            &mut hits
        ) == 86
    );
    assert!(hits.len() == 1);
    assert!(hits[0].start == 81);
    let drain =
        "a\r\nab\nb\r\nxa\r\nxb\nabc\r\n\u{017f}\n0123456789012345678901234567890123456789\n";
    for nd in [&b"a"[..], b"ab", b"s", b"abc"] {
        check(
            nd,
            drain.as_bytes(),
            (0, drain.len()),
            b'\n',
            (true, true),
            NO_SKIP,
            0,
        );
        check(
            nd,
            drain.as_bytes(),
            (0, drain.len()),
            b'\n',
            (true, false),
            NO_SKIP,
            0,
        );
    }
    // Short (< 16 B) and long (> 64 B) folded Exists scans must reach forward_scan_unicode with fold=true.
    let short_s = "\u{017f}\n";
    let short_k = "\u{212a}\n";
    let long_s = repeat_bytes(70, b"x", b"\xc5\xbf\n");
    let long_k = repeat_bytes(70, b"x", b"\xe2\x84\xaa\n");
    assert!(
        check(
            b"s",
            short_s.as_bytes(),
            (0, short_s.len()),
            b'\n',
            (true, false),
            NO_SKIP,
            0
        ) == 1
    );
    assert!(
        check(
            b"k",
            short_k.as_bytes(),
            (0, short_k.len()),
            b'\n',
            (true, false),
            NO_SKIP,
            0
        ) == 1
    );
    assert!(
        check(
            b"s",
            &long_s,
            (0, long_s.len()),
            b'\n',
            (true, false),
            NO_SKIP,
            0
        ) == 1
    );
    assert!(
        check(
            b"k",
            &long_k,
            (0, long_k.len()),
            b'\n',
            (true, false),
            NO_SKIP,
            0
        ) == 1
    );
    hits.clear();
    scan(
        b"a",
        drain.as_bytes(),
        (0, drain.len()),
        b'\n',
        (true, true),
        NO_SKIP,
        2,
        &mut hits,
    );
    assert!(hits.len() == 2);
    assert!(hits[0].start == 0);
}
