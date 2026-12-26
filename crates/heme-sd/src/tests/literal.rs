use super::*;
use crate::compile::make_fixed;
use crate::literal::{Bounds, ChunkStep, Fixed, WordEdge};

const REPL32: &str = "0123456789abcdef0123456789abcdef";
const REPL33: &str = "0123456789abcdef0123456789abcdef!";

fn run_literal(find: &str, repl: &str, input: &str, max: u64) -> (String, u64) {
    run_fixed(find, repl, input, true, Flags::default(), max)
}

#[track_caller]
fn assert_literal(find: &str, repl: &str, input: &str, count: u64, want: &str) {
    assert_eq!(run_literal(find, repl, input, 0), (want.into(), count));
}

fn fixed(needle: &str, repl: &str, whole_word: bool) -> Fixed {
    Fixed::new(needle.as_bytes(), repl.as_bytes(), whole_word, false)
}

#[test]
fn fixed_simd_literal_replace_preserves_dollars_and_group_names_verbatim() {
    assert_literal(
        "foo",
        "$$bar$0$1",
        "foo and foo!",
        2,
        "$$bar$0$1 and $$bar$0$1!",
    );
    assert_literal("a", "Z", "banana", 3, "bZnZnZ");
    assert_literal("a.b+c", "X", "a.b+c axb+c a.b+c", 2, "X axb+c X");
}

#[test]
fn overlapping_matches_are_replaced_non_overlapping_left_to_right() {
    assert_literal("aa", "X", "aaaaa", 2, "XXa");
    assert_literal("aba", "Z", "abababa", 2, "ZbZ");
    assert_run("aa", "X", "aaaaa", 2, "XXa");
}

#[test]
fn empty_input_and_empty_pattern_behave_cleanly_without_looping() {
    assert_literal("foo", "bar", "", 0, "");
    assert_run("[0-9]+", "N", "", 0, "");
    assert_literal("", "-", "ab", 3, "-a-b-");
    assert_eq!(run_literal("", "-", "ab", 2), ("-a-b".into(), 2));
    assert_literal("", "X", "", 1, "X");
}

#[test]
fn whole_word_simd_path_matches_unicode_word_boundaries_and_invalid_utf8_exactly() {
    // `é` is a word character, `—` is not.
    assert_run(
        r"\bcat\b",
        "DOG",
        "cat écat caté —cat— _cat cat_",
        2,
        "DOG écat caté —DOG— _cat cat_",
    );
    let words = run_fixed("cat", "DOG", "cat écat caté cat!", true, flags("w"), 0);
    assert_eq!(words, ("DOG écat caté DOG!".into(), 2));
    // Ill-formed bytes are no word characters.
    let e = engine(r"\bcat\b", "X");
    let want = (b"\xffX\xfeacat".to_vec(), 1);
    assert_eq!(replace_bytes(&e, b"\xffcat\xfeacat", 0), want);
}

#[test]
fn continuous_128_byte_simd_fixed_search_and_same_length_in_place_file_patch_match_boundaries() {
    let text: String = (0..420)
        .map(|i| match i {
            0 | 30 | 62 | 126 | 128 | 254 | 390 => "KEY=1",
            _ => ".",
        })
        .collect();
    let (out, count) = run_literal("KEY=1", "VAL=9", &text, 0);
    assert!(count == 7 && !out.contains("KEY=1"));
    assert_literal("aba", "X", "abababa", 2, "XbX");
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("same_len.txt");
    std::fs::write(&f, &text).unwrap();
    let words = ["-F", "KEY=1", "VAL=9", f.to_str().unwrap()];
    let (code, _, err) = run_cap(&words, "");
    assert_eq!((code, &err[..]), (0, ""));
    assert_eq!(read(&f), out);
}

#[test]
fn replace_fixed_chunk_into_handles_match_extending_past_starts_limit_near_128b_and_32b_boundaries()
{
    let needle = "NEEDLE_SPAN";
    for pad in [28, 30, 124, 126, 155, 252] {
        let text = format!("{}{needle}tail", "x".repeat(pad));
        let bounds = Bounds {
            starts: pad + 4,
            flush_min: pad + 4,
        };
        let (mut hits, mut out) = (vec![], Buf::new());
        let step = fixed(needle, "R", false).replace_chunk(
            text.as_bytes(),
            bounds,
            WordEdge::Any,
            0,
            &mut hits,
            &mut out,
        );
        let emitted_to = pad + needle.len();
        assert_eq!(
            step,
            ChunkStep {
                count: 1,
                emitted_to
            }
        );
    }
}

#[test]
fn patch_fixed_in_place_handles_1_byte_same_byte_short_and_long_needles_and_whole_word_spaces() {
    let mut b = b"banana bandana".to_vec();
    assert_eq!(fixed("a", "A", false).patch(&mut b, 0), Some(6));
    assert_eq!(b, b"bAnAnA bAndAnA");
    assert_eq!(fixed("A", "A", false).patch(&mut b, 0), Some(6));
    let mut b = b"foo foo foofoo foo".to_vec();
    assert_eq!(fixed("foo", "   ", true).patch(&mut b, 0), Some(3));
    assert_eq!(b, b"        foofoo    ");
    let mut b = b"x oldvalue y oldvalue z".to_vec();
    assert_eq!(
        fixed("oldvalue", "NEWVALUE", false).patch(&mut b, 0),
        Some(2)
    );
    assert_eq!(b, b"x NEWVALUE y NEWVALUE z");
}

/// Replaces the matches that start before `starts`: the text up to `flush_min` or the end of the
/// last match, the number of matches, and where the text ends.
fn ref_replace_fixed(
    src: &[u8],
    needle: &str,
    repl: &str,
    starts: usize,
    flush_min: usize,
) -> (Vec<u8>, u64, usize) {
    let (mut out, mut pos, mut i, mut count) = (vec![], 0, 0, 0);
    while i < starts && i + needle.len() <= src.len() {
        if src[i..].starts_with(needle.as_bytes()) {
            out.extend_from_slice(&src[pos..i]);
            out.extend_from_slice(repl.as_bytes());
            count += 1;
            i += needle.len();
            pos = i;
        } else {
            i += 1;
        }
    }
    let end = pos.max(flush_min);
    out.extend_from_slice(&src[pos..end]);
    (out, count, end)
}

fn ref_replace_all(src: &[u8], needle: &str, repl: &str) -> (Vec<u8>, u64) {
    let (out, count, _) = ref_replace_fixed(src, needle, repl, src.len(), src.len());
    (out, count)
}

#[track_caller]
fn check_fixed_inplace(src: impl AsRef<[u8]>, needle: &str, repl: &str) {
    let mut work = src.as_ref().to_vec();
    let count = fixed(needle, repl, false).patch(&mut work, 0).unwrap();
    assert!((work, count) == ref_replace_all(src.as_ref(), needle, repl));
}

#[track_caller]
fn check_fixed_out(src: &[u8], needle: &str, repl: &str) {
    let (want, want_count) = ref_replace_all(src, needle, repl);
    let e = make_fixed(needle.as_bytes(), repl.as_bytes(), false);
    let (out, count) = replace_bytes(&e, src, 0);
    assert_eq!(count, want_count);
    assert!(if count == 0 { src } else { &out[..] } == want);
}

const LENGTHS: [usize; 14] = [0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257];

#[test]
fn fast_byte_replace_inplace_and_1_byte_simd_replace_match_scalar_oracle_across_boundaries() {
    for n in LENGTHS {
        let none = vec![b'.'; n];
        check_fixed_inplace(&none, "a", "Z");
        check_fixed_out(&none, "a", "XY");

        let all = vec![b'a'; n];
        check_fixed_inplace(&all, "a", "Z");
        check_fixed_inplace(&all, "a", "a");
        check_fixed_out(&all, "a", "");
        check_fixed_out(&all, "a", "XY");

        let alt: Vec<u8> = (0..n).map(|i| [b'a', 0xff, b'a', 0][i % 4]).collect();
        check_fixed_inplace(&alt, "a", "Z");
        check_fixed_out(&alt, "a", "");
        check_fixed_out(&alt, "a", REPL32);
        check_fixed_out(&alt, "a", REPL33);

        for pos in [0, 1, 63, 64, 65, 128, n.saturating_sub(1)] {
            if pos < n {
                let mut b = vec![b'.'; n];
                b[pos] = b'a';
                check_fixed_inplace(&b, "a", "Q");
                check_fixed_out(&b, "a", "123");
            }
        }
    }
}

/// `n` dots with `text` at each of `spots`.
fn dotted(n: usize, text: &str, spots: &[usize]) -> Vec<u8> {
    let mut b = vec![b'.'; n];
    spots.iter().for_each(|at| put_bytes_at(&mut b, *at, text));
    b
}

#[test]
fn merged_fast_lit_replace_inplace_simd_path_matches_scalar_oracle_across_blocks_and_sparse_skips()
{
    for n in [0, 3].into_iter().chain(LENGTHS[2..].iter().copied()) {
        check_fixed_inplace(vec![b'.'; n], "abc", "XYZ");
        check_fixed_inplace(vec![b'a'; n], "aaa", "aba");

        let aba: Vec<u8> = b"ab".iter().copied().cycle().take(n).collect();
        check_fixed_inplace(&aba, "aba", "aab");
        check_fixed_inplace(&aba, "aba", "aba");

        let abc: Vec<u8> = b"abc".iter().copied().cycle().take(n).collect();
        check_fixed_inplace(&abc, "abc", "cab");

        if n >= 16 {
            check_fixed_inplace(dotted(n, "ab", &[0, n - 2]), "ab", "ba");
            let four = dotted(n, "ABCD", &[0, n / 2, n - 4]);
            check_fixed_inplace(four, "ABCD", "1234");
            let eight = dotted(n, "ABCDEFGH", &[0, n - 8]);
            check_fixed_inplace(eight, "ABCDEFGH", "87654321");
            let nine = dotted(n, "123456789", &[0, n - 9]);
            check_fixed_inplace(nine, "123456789", "abcdefghi");
        }
    }

    // Hits in either half of a block and across its edge, near misses, and a long gap.
    let mut sparse = dotted(420, "abc", &[0, 70, 130, 300, 332, 417]);
    put_bytes_at(&mut sparse, 10, "abx");
    put_bytes_at(&mut sparse, 15, "xbc");
    put_bytes_at(&mut sparse, 20, "axc");
    check_fixed_inplace(&sparse, "abc", "XYZ");

    // A gap that never ends.
    check_fixed_inplace(dotted(300, "abc", &[2]), "abc", "XYZ");
    check_fixed_inplace(dotted(300, "abcde", &[2]), "abcde", "VWXYZ");

    let cross = dotted(300, "zqz", &[0, 30, 62, 126, 128, 254, 297]);
    check_fixed_inplace(cross, "zqz", "9Q9");

    let dense = dotted(175, "abc", &[0, 10, 80, 140, 171]);
    check_fixed_inplace(dense, "abc", "123");

    let mut utf8 = vec![b'.'; 160];
    put_bytes_at(&mut utf8, 60, "éabcé");
    put_bytes_at(&mut utf8, 125, "—abc—");
    check_fixed_inplace(&utf8, "abc", "XYZ");

    // A replacement of another length is refused, and the text stays as it was.
    let mut guard = b"abc".to_vec();
    assert_eq!(fixed("abc", "XY", false).patch(&mut guard, 0), None);
    let bounds = Bounds::whole(3, 3);
    let (step, _) = fixed("abc", "XY", false).patch_chunk(&mut guard, bounds, WordEdge::Any, 0);
    assert_eq!(step.count, 0);
    assert_eq!(guard, b"abc");

    // A match that starts at the last allowed place ends behind the chunk; nothing after it moves.
    let mut chunk = dotted(140, "abc", &[0, 130, 135]);
    let bounds = Bounds {
        starts: 131,
        flush_min: 131,
    };
    let (step, last_end) =
        fixed("abc", "XYZ", false).patch_chunk(&mut chunk, bounds, WordEdge::Any, 0);
    let want = ChunkStep {
        count: 2,
        emitted_to: 133,
    };
    assert_eq!((step, last_end), (want, 133));
    assert_eq!(&chunk[130..133], b"XYZ");
    assert_eq!(&chunk[135..138], b"abc");
}

#[test]
fn fast_lit_replace_dst_shrinking_and_growing_matches_scalar_oracle() {
    for n in [0, 31, 32, 33, 64, 127, 128, 129, 255, 257] {
        let mut b = vec![b'.'; n];
        for (least, at, text) in [
            (3, 0, "abc"),
            (35, 30, "abc"),
            (132, 126, "abc"),
            (200, 190, "abx"),
        ] {
            if n >= least {
                put_bytes_at(&mut b, at, text);
            }
        }
        if n >= 6 {
            put_bytes_at(&mut b, n - 3, "abc");
        }
        for repl in ["", "X", "WXYZ99", REPL32, REPL33] {
            check_fixed_out(&b, "abc", repl);
        }
    }
}

#[test]
fn merged_in_place_literal_path_covers_lengths_limits_overlap_crlf_tails_and_chunk_boundaries() {
    // 1. Needles of 1 to 16 bytes, with and without a limit.
    for (needle, repl) in [
        ("a", "Z"),
        ("ab", "XY"),
        ("abc", "123"),
        ("abcd", "WXYZ"),
        ("abcde", "12345"),
        ("abcdefgh", "HGFEDCBA"),
        ("abcdefghi", "987654321"),
        ("0123456789abcdef", "FEDCBA9876543210"),
    ] {
        let m = needle.len();
        let middle = if m <= 15 { 31 } else { 63 };
        let text = dotted(320, needle, &[0, m, middle, 127, 280, 320 - m]);
        check_fixed_inplace(&text, needle, repl);

        let e = make_fixed(needle.as_bytes(), repl.as_bytes(), false);
        for limit in [1, 2] {
            let mut limited = text.clone();
            assert_eq!(e.try_patch_in_place(&mut limited, limit), Some(limit));
            let end = m * limit as usize;
            assert_eq!(limited[..end], *repl.repeat(limit as usize).as_bytes());
            assert_eq!(limited[end..], text[end..]);
        }

        let mut clean = vec![b'.'; 320];
        assert_eq!(e.try_patch_in_place(&mut clean, 0), Some(0));
        assert_eq!(clean, vec![b'.'; 320]);
    }

    // 2. Shorter and longer replacements are not done in place.
    for (repl, all, first) in [("X", "X-X", "X-abc"), ("VWXYZ", "VWXYZ-VWXYZ", "")] {
        let mut b = b"abc-abc".to_vec();
        assert_eq!(fixed("abc", repl, false).patch(&mut b, 0), None);
        let e = make_fixed(b"abc", repl.as_bytes(), false);
        assert_eq!(e.try_patch_in_place(&mut b, 0), None);
        assert_eq!(b, b"abc-abc");
        assert_literal("abc", repl, "abc-abc", 2, all);
        if !first.is_empty() {
            assert_eq!(run_literal("abc", repl, "abc-abc", 1), (first.into(), 1));
        }
    }

    // 3. An empty needle.
    let mut b = b"ab".to_vec();
    assert_eq!(fixed("", "", false).patch(&mut b, 0), None);
    let e = make_fixed(b"", b"!", false);
    assert_eq!(e.try_patch_in_place(&mut b, 0), None);
    assert_eq!(b, b"ab");
    assert_literal("", "!", "ab", 3, "!a!b!");
    assert_eq!(run_literal("", "!", "ab", 1), ("!ab".into(), 1));

    // 4. Overlapping and adjacent matches, also where the replacement completes a new one.
    check_fixed_inplace("ababa", "aba", "XYZ");
    check_fixed_inplace("ababa", "aba", "aab");
    check_fixed_inplace("aaaaa", "aaa", "aba");
    check_fixed_inplace("aaaaaaaaa", "aaaa", "aaba");
    check_fixed_inplace("ababababa", "ababa", "12345");
    check_fixed_inplace("abcabcabc", "abc", "XYZ");
    let mut b = b"ababa".to_vec();
    assert_eq!(fixed("aba", "XYZ", false).patch(&mut b, 0), Some(1));
    assert_eq!(b, b"XYZba");

    // 5. CRLF, NUL, 0xff and a cut character next to matches.
    let crlf = "foo\r\nbar\r\nfoo\r\n";
    check_fixed_inplace(crlf, "\r\n", "\n\n");
    check_fixed_inplace(crlf, "foo\r\n", "BAZ\r\n");
    let mut tail = dotted(160, "abc", &[155]);
    tail.extend_from_slice(b"\0\xff\xc3");
    check_fixed_inplace(&tail, "abc", "XYZ");
    tail.extend_from_slice(b"abc");
    check_fixed_inplace(&tail, "abc", "XYZ");

    // 6. The same text in chunks of several sizes.
    for (needle, repl) in [
        ("ab", "XY"),
        ("abc", "123"),
        ("abcd", "WXYZ"),
        ("abcdefghi", "987654321"),
    ] {
        let m = needle.len();
        let src = dotted(280, needle, &[0, m, 63, 128, 280 - m]);
        let want = ref_replace_all(&src, needle, repl);
        let e = make_fixed(needle.as_bytes(), repl.as_bytes(), false);
        for size in [1, 5, 13, 64, 129] {
            let (mut input, mut work) = (Buf::new(), Scratch::default());
            let (mut got, mut total) = (vec![], 0);
            let chunks = src.chunks(size).map(|c| (c, false));
            for (chunk, eof) in chunks.chain([(&b""[..], true)]) {
                input.push(chunk);
                let (r, text) = step(&e, &mut input, eof, 0, &mut work);
                assert!(!r.used_out);
                got.extend_from_slice(&text);
                input.consume(r.consumed);
                total += r.count;
            }
            assert!((got, total) == want);
        }
    }

    // Whole words across chunks: the word before the chunk is remembered.
    let e = make_fixed(b"foo", b"BAR", true);
    let (mut input, mut work) = (buf("foo    "), Scratch::default());
    let (r1, mut got) = step(&e, &mut input, false, 0, &mut work);
    assert!(r1.consumed == 3 && work.prev_word);
    input.consume(r1.consumed);
    input.push(b"foobar foo");
    let (r2, text) = step(&e, &mut input, true, 0, &mut work);
    got.extend_from_slice(&text);
    assert_eq!(r1.count + r2.count, 2);
    assert_eq!(got, b"BAR    foobar BAR");
    work.prev_word = true;
    let (r, text) = step(&e, &mut buf("foo foo"), true, 0, &mut work);
    assert_eq!((r.count, &text[..]), (1, &b"foo BAR"[..]));

    // 7. The other engines that can or cannot patch in place.
    let mut b = b"k=42 m=7".to_vec();
    let pivot = "([a-z]+)=([0-9]+)";
    let swap = engine(pivot, "$1:$2");
    assert_eq!(swap.try_patch_in_place(&mut b, 0), Some(2));
    assert_eq!(b, b"k:42 m:7");
    let grow = engine(pivot, "$1==$2");
    assert_eq!(grow.try_patch_in_place(&mut b, 0), None);
    let class = engine("[0-9]+", "N");
    assert_eq!(class.try_patch_in_place(&mut b, 0), None);
}

/// `input` as two reads split at `cut`: the output and the number of replacements.
fn replace_in_two_reads(e: &Engine, input: &[u8], cut: usize) -> (Vec<u8>, u64) {
    let (mut pending, mut work) = (buf(&input[..cut]), Scratch::default());
    let (mut out, mut count) = (vec![], 0);
    for eof in [false, true] {
        if eof {
            pending.push(&input[cut..]);
        }
        let (r, text) = step(e, &mut pending, eof, 0, &mut work);
        out.extend_from_slice(&text);
        count += r.count;
        pending.consume(r.consumed);
    }
    (out, count)
}

#[test]
fn whole_word_literals_match_the_regex_engine_on_every_short_byte_string_whole_or_in_two_reads() {
    // Up to four pieces, with or without an earlier match, put a letter, a space or a broken
    // character next to each word. The stray bytes end a two-byte letter after `\xc3` and a
    // four-byte one after `\xf0\x9d\x90`, and four of them in a row are more than `\b` looks back
    // over. Three pieces are plenty to check the wide scan, which needs a longer text.
    for (word, typed, ignore_case) in [
        ("f-o", "f-o", false),
        ("f-o", "F-o", true),
        ("f", "f", false),
        ("f", "F", true),
    ] {
        let pieces: [&[u8]; 7] = [
            typed.as_bytes(),
            b"a",
            b" ",
            b"\xc3",
            b"\xf0\x9d\x90",
            b"\x80",
            b"\xbf\xbf",
        ];
        let truth_flags = Flags {
            ignore_case,
            ..Flags::default()
        };
        let fast_flags = Flags {
            whole_word: true,
            ..truth_flags
        };
        for repl in ["...", "."] {
            let truth = engine_with(&format!(r"\b(?:{word})\b"), repl, false, truth_flags);
            let fast = engine_with(word, repl, true, fast_flags);
            assert!(matches!(truth, Engine::Regex(_)));
            assert!(if ignore_case {
                matches!(fast, Engine::FixedCi { .. })
            } else {
                matches!(fast, Engine::Fixed(_))
            });
            for earlier in [String::new(), format!("{word} ")] {
                for n in 0..5 {
                    for code in 0..7usize.pow(n) {
                        let mut input = earlier.clone().into_bytes();
                        for i in 0..n {
                            input.extend_from_slice(pieces[code / 7usize.pow(i) % 7]);
                        }
                        let want = replace_bytes(&truth, &input, 0);
                        assert_eq!(replace_bytes(&fast, &input, 0), want);
                        assert!(want.1 > 0 || want.0.is_empty());
                        let text = if want.1 == 0 { &input } else { &want.0 };
                        for cut in 0..=input.len() {
                            let (out, count) = replace_in_two_reads(&fast, &input, cut);
                            assert_eq!((&out, count), (text, want.1), "{input:?} {cut}");
                        }
                        if n == 4 {
                            continue;
                        }
                        input.extend_from_slice(&[b' '; 128]);
                        let want = replace_bytes(&truth, &input, 0);
                        assert_eq!(replace_bytes(&fast, &input, 0), want);
                    }
                }
            }
        }
    }
    // The other ways to ask for a whole word reach the same engine.
    let exact =
        |find, f| matches!(engine_with(find, "X", false, f), Engine::Fixed(l) if l.whole_word);
    let folded = |find, f| {
        let e = engine_with(find, "X", false, f);
        matches!(e, Engine::FixedCi { lit, .. } if lit.whole_word)
    };
    assert!(exact("foo", flags("w")));
    assert!(folded("foo", flags("wi")));
    assert!(exact(r"\bfoo\b", Flags::default()));
    assert!(folded(r"\bfoo\b", flags("i")));
}
