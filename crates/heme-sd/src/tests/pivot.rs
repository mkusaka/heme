use super::*;
use crate::pivot::Pivot;
use crate::replace::CapPart;

const PAIR: &str = "([a-z]+)=([0-9]+)";

#[test]
fn pivot_pair_fast_path_handles_disjoint_overlapping_swap_preview_limits_and_fallbacks() {
    assert!(matches!(engine(PAIR, "$1:$2"), Engine::PivotPair(_)));
    assert!(matches!(engine(PAIR, "$2=$1"), Engine::PivotPair(_)));
    let overlapping = engine("([a-z=]+)=([0-9]+)", "$1:$2");
    assert!(matches!(overlapping, Engine::RegexCap(_)));
    for f in ["i", "w"] {
        let e = engine_with(PAIR, "$1:$2", false, flags(f));
        assert!(matches!(e, Engine::RegexCap(_)));
    }
    assert!(rejects_template(PAIR, "$3"));
    assert!(matches!(engine(PAIR, "$01"), Engine::RegexCap(_)));
    // A swapped separator, and separators that do not match.
    assert_run(
        PAIR,
        "$1:$2",
        "=1 a= a=1 ab=12 == a==1 a=1=b=2",
        4,
        "=1 a= a:1 ab:12 == a==1 a:1=b:2",
    );
    assert_run(PAIR, "$1:$2", "= == a= =1 A=1", 0, "= == a= =1 A=1");
    // Overlapping classes: the leftmost match takes all it can.
    let same = "([a-z]+)=([a-z]+)";
    assert_run(same, "$1:$2", "a=b=c=d x=y", 3, "a:b=c:d x:y");
    let wider = "([a-z]+)=([a-z0-9]+)";
    assert_run(wider, "$1:$2", "a=1b=2 c=d3", 2, "a:1b=2 c:d3");
    // A general template, a limit, and a preview.
    assert_run(PAIR, "$2=${1}:$$:[$0]", "k=9", 1, "9=k:$:[k=9]");
    let capped = run_str(PAIR, "$1:$2", "a=1 b=2 c=3", 2);
    assert_eq!(capped, ("a:1 b:2 c=3".into(), 2));
    let (found, diff) = preview(&engine(PAIR, "$2=$1"), "k=42\n", 0);
    assert_eq!(found.spans.len(), 1);
    assert!(diff.contains("-k=42\n+42=k\n"));
}

fn ref_replace_pivot(src: &[u8], p: &Pivot, max: u64) -> (Vec<u8>, u64) {
    let (mut out, mut count) = (vec![], 0);
    let (n, mut done, mut at) = (src.len(), 0, 1);
    while at + 1 < n && (max == 0 || count < max) {
        if src[at] == p.byte && at > done && p.left.has(src[at - 1]) && p.right.has(src[at + 1]) {
            let (mut lo, mut hi) = (at - 1, at + 2);
            while lo > done && p.left.has(src[lo - 1]) {
                lo -= 1;
            }
            while hi < n && p.right.has(src[hi]) {
                hi += 1;
            }
            out.extend_from_slice(&src[done..lo]);
            for part in &p.parts {
                out.extend_from_slice(match part {
                    CapPart::Literal(t) => t,
                    CapPart::Group(0) => &src[lo..hi],
                    CapPart::Group(1) => &src[lo..at],
                    CapPart::Group(_) => &src[at + 1..hi],
                });
            }
            (done, at) = (hi, hi);
            count += 1;
        } else {
            at += 1;
        }
    }
    out.extend_from_slice(&src[done..]);
    (out, count)
}

#[track_caller]
fn check_pivot_swap(src: &[u8], pattern: &str, with: char, max: u64) {
    let repl = format!("${{1}}{with}${{2}}");
    let Engine::PivotPair(p) = engine(pattern, &repl) else {
        panic!("{pattern} is no pivot pair");
    };
    assert_eq!(p.swap, Some(with as u8));
    let (want, want_count) = ref_replace_pivot(src, &p, max);
    let mut work = src.to_vec();
    assert_eq!(p.patch_byte(&mut work, with as u8, max), want_count);
    assert!(work == want);

    // The regex engine, which the prefix `(?:)` selects, agrees.
    let regex = engine(&format!("(?:){pattern}"), &repl);
    assert!(matches!(regex, Engine::RegexCap(_)));
    let (out, count) = replace_bytes(&regex, src, max);
    assert_eq!(count, want_count);
    assert!(count == 0 || work == out);
}

#[test]
fn patch_pivot_byte_in_place_matches_scalar_and_regex_oracles_across_boundaries_overlaps_limits_and_utf8()
 {
    for n in [
        0, 1, 2, 3, 63, 64, 65, 66, 127, 128, 129, 192, 255, 256, 257,
    ] {
        let mut b = vec![b' '; n];
        for (least, at, text) in [
            (3, 0, "a=1"),
            (67, 62, "x=9"),
            (68, 65, "a=b=c"),
            (132, 126, "k=7"),
            (200, 190, "a=1b=2"),
        ] {
            if n >= least {
                put_bytes_at(&mut b, at, text);
            }
        }
        if n >= 6 {
            put_bytes_at(&mut b, n - 3, "z=0");
        }
        check_pivot_swap(&b, PAIR, ':', 0);
        check_pivot_swap(&b, PAIR, '=', 0);
        check_pivot_swap(&b, PAIR, 'a', 0);
        check_pivot_swap(&b, PAIR, '0', 0);
        check_pivot_swap(&b, PAIR, ':', 2);
        check_pivot_swap(&b, "([a-z]+)=([a-z]+)", ':', 0);
        check_pivot_swap(&b, "([a-z]+)=([a-z]+)", ':', 1);
        check_pivot_swap(&b, "([a-z]+)=([a-z0-9]+)", ':', 0);
        check_pivot_swap(&b, "([a-z0-9]+)=([0-9]+)", ':', 0);
    }

    // Separators at both ends, next to multi-byte and ill-formed text, and after a greedy run
    // that crosses a block.
    let mut ov = vec![b' '; 140];
    put_bytes_at(&mut ov, 0, "=1 a= == a==1 ");
    put_bytes_at(&mut ov, 59, "a=");
    ov[61..70].fill(b'b');
    put_bytes_at(&mut ov, 70, "=c");
    put_bytes_at(&mut ov, 74, "é=1 a=é");
    put_bytes_at(&mut ov, 100, b"\xff=1 a=\x80");
    put_bytes_at(&mut ov, 139, "=");
    check_pivot_swap(&ov, "([a-z]+)=([a-z]+)", ':', 0);
    check_pivot_swap(&ov, PAIR, ':', 0);
    check_pivot_swap(&ov, "([a-z]+)=([a-z]+)", ':', 3);

    // Text behind the limit is left alone. (A slice cannot reach past the text, so Blood's check
    // of such a limit has no counterpart.)
    let Engine::PivotPair(p) = engine(PAIR, "$1:$2") else {
        panic!("no pivot pair");
    };
    let mut sub = *b"a=1 b=2 c=3";
    assert_eq!(p.patch_byte(&mut sub[..4], b':', 0), 1);
    assert_eq!(&sub, b"a:1 b=2 c=3");

    // A small file is patched in place too.
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("kv.txt");
    std::fs::write(&f, "a=1 b=2 c=3\n").unwrap();
    let (code, _, err) = run_cap(&[PAIR, "$1:$2", f.to_str().unwrap()], "");
    assert_eq!((code, &err[..]), (0, ""));
    assert_eq!(read(&f), "a:1 b:2 c:3\n");
}

#[test]
fn fast_pivot_replace_dst_64b_loop_matches_scalar_and_regex_oracles_for_swap_shrink_expand_and_long_spans()
 {
    let long = "$1----0123456789abcdef0123456789abcdef----$2";
    for n in [0, 3, 63, 64, 65, 127, 128, 129, 255, 257] {
        let mut b = vec![b' '; n];
        for (least, at, text) in [
            (3, 0, &b"a=1"[..]),
            (68, 63, b"k=9"),
            (132, 126, b"ab=12"),
            (160, 140, b"\xc3\xa9=5 x=\xff"),
        ] {
            if n >= least {
                put_bytes_at(&mut b, at, text);
            }
        }
        if n >= 6 {
            put_bytes_at(&mut b, n - 3, "z=0");
        }
        for repl in ["$2=$1", "$1$2", "$1", "[$0:$1]", "$1$1:$2$2", long] {
            let Engine::PivotPair(p) = engine(PAIR, repl) else {
                panic!("no pivot pair");
            };
            let (want, want_count) = ref_replace_pivot(&b, &p, 0);
            let mut out = buf("KEEP");
            assert_eq!(p.replace_into(&b, 0, &mut out), want_count);
            if want_count == 0 {
                assert_eq!(out.text(), b"KEEP");
            } else {
                assert!(out.text() == want);
            }
        }
    }

    // An empty template deletes the matches.
    let Engine::PivotPair(mut p) = engine(PAIR, "$1:$2") else {
        panic!("no pivot pair");
    };
    p.parts.clear();
    let mut del = vec![b' '; 140];
    put_bytes_at(&mut del, 0, "a=1");
    put_bytes_at(&mut del, 63, "b=2");
    put_bytes_at(&mut del, 130, "c=3");
    let mut out = Buf::new();
    let count = p.replace_into(&del, 0, &mut out);
    assert_eq!((out.text().to_vec(), count), ref_replace_pivot(&del, &p, 0));
    assert_eq!(count, 3);

    // Groups over 32 bytes, and overlapping classes across a block.
    let big = format!("{}={}=tail x=y=z", "a".repeat(40), "b".repeat(40));
    assert_eq!(
        replace_bytes(&engine("([a-z]+)=([a-z]+)", "$2:$1"), &big, 0),
        replace_bytes(&engine("(?:)([a-z]+)=([a-z]+)", "$2:$1"), &big, 0)
    );
}
