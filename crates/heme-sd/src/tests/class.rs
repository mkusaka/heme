use super::*;
use crate::class::{AsciiBits, ClassAscii, ClassRange};
use crate::compile::parse_ascii_class_ex;

#[test]
fn class_ascii_fast_path_matches_multi_range_ascii_classes_and_rejects_edge_syntax() {
    assert!(matches!(engine("[a-z0-9]+", "W"), Engine::ClassAscii(_)));
    assert!(matches!(engine("[-a-z]+", ""), Engine::ClassAscii(_)));
    assert!(matches!(engine("[^0-9]+", "X"), Engine::Regex(_)));
    assert!(matches!(engine("[a-z0-9]+?", "X"), Engine::Regex(_)));
    assert!(matches!(engine("[a-z0-9]+", "[$0]"), Engine::Regex(_)));
    let icase = engine_with("[a-z0-9]+", "W", false, flags("i"));
    assert!(matches!(icase, Engine::Regex(_)));
    assert_run("[a-z0-9]+", "W", "foo123 BAR baz_9 0a!", 4, "W BAR W_W W!");
    assert_run("[a-z0-9]+", "W", "NO MATCHES HERE!", 0, "NO MATCHES HERE!");
    let capped = run_str("[a-z0-9]+", "W", "a1 b2 c3", 2);
    assert_eq!(capped, ("W W c3".into(), 2));
    // Multi-byte characters stay whole across blocks of 64 bytes.
    let dots = ".".repeat(64);
    assert_run(
        "[a-z0-9]+",
        "X",
        &format!("{dots}café a1b2 z9!"),
        3,
        &format!("{dots}Xé X X!"),
    );
    let (found, diff) = preview(&engine("[a-z0-9]+", "X"), "ab1 CD\n", 0);
    assert_eq!(found.spans.len(), 1);
    assert!(diff.contains("-ab1 CD\n+X CD\n"));
}

fn ref_replace_class(src: &[u8], has: impl Fn(u8) -> bool, repl: &[u8]) -> (Vec<u8>, u64) {
    let (mut out, mut count, mut i) = (vec![], 0, 0);
    while i < src.len() {
        if has(src[i]) {
            out.extend_from_slice(repl);
            count += 1;
            i += 1;
            while i < src.len() && has(src[i]) {
                i += 1;
            }
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    (out, count)
}

fn check(
    src: &[u8],
    has: impl Fn(u8) -> bool,
    repl: &str,
    replace: impl Fn(&[u8], u64, &mut Buf) -> u64,
) {
    let (want, want_count) = ref_replace_class(src, has, repl.as_bytes());
    let mut out = buf("SENTINEL");
    assert_eq!(replace(src, 0, &mut out), want_count);
    if want_count == 0 {
        assert_eq!(out.text(), b"SENTINEL");
    } else {
        assert_eq!(out.text(), want);
    }
}

/// `[0-9]+`.
fn check_class_range(src: &[u8], repl: &str) {
    let class = ClassRange {
        lo: b'0',
        hi: b'9',
        repl: repl.into(),
    };
    check(
        src,
        |b| b.is_ascii_digit(),
        repl,
        |d, max, out| class.replace_into(d, max, out),
    );
}

fn check_class_ascii(src: &[u8], set: AsciiBits, repl: &str) {
    let class = ClassAscii::new(set, repl.into());
    check(
        src,
        |b| set.has(b),
        repl,
        |d, max, out| class.replace_into(d, max, out),
    );
}

#[test]
fn fast_class_walk_dst_and_64b_class_loops_match_scalar_oracle_across_all_bytes_and_boundaries() {
    let repl32 = "0123456789abcdef0123456789abcdef";
    let repl33 = "0123456789abcdef0123456789abcdef!";
    let (_, set, _) = parse_ascii_class_ex("[a-z0-9_-]", 0, false).unwrap();
    assert!(set.has(b'-') && set.has(b'a'));

    let all256: Vec<u8> = (0..=255).collect();
    for r in ["", "X", "NUM", repl32, repl33] {
        check_class_range(&all256, r);
        check_class_ascii(&all256, set, r);
    }

    for n in [0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129, 193, 255, 257] {
        let none = vec![b'!'; n];
        check_class_range(&none, "N");
        check_class_ascii(&none, set, "W");

        let all_match = vec![b'5'; n];
        check_class_range(&all_match, "N");
        check_class_ascii(&all_match, set, "W");

        // The most runs that fit, which is what the output is sized for.
        let alt: Vec<u8> = (0..n).map(|i| b"7."[i % 2]).collect();
        check_class_range(&alt, "");
        check_class_range(&alt, "AB");
        check_class_ascii(&alt, set, "CD");

        if n > 0 {
            let mut late = vec![b'.'; n];
            late[n - 1] = b'9';
            check_class_range(&late, "Z");
            check_class_ascii(&late, set, "Z");
        }
    }

    // Runs that start or end at the edges of a block, or span a whole one.
    let mut tr = vec![b'.'; 220];
    put_bytes_at(&mut tr, 0, "0");
    put_bytes_at(&mut tr, 63, "1");
    put_bytes_at(&mut tr, 66, "23");
    put_bytes_at(&mut tr, 120, "44444444");
    tr[128..195].fill(b'5');
    put_bytes_at(&mut tr, 200, "6");
    put_bytes_at(&mut tr, 210, "é");
    put_bytes_at(&mut tr, 218, "89");
    check_class_range(&tr, "R");
    check_class_ascii(&tr, set, "R");

    // `(?:)` keeps the pattern away from the class engines.
    let regex = engine("(?:)[0-9]+", "R");
    assert!(matches!(regex, Engine::Regex(_)));
    let class = engine("[0-9]+", "R");
    assert!(matches!(class, Engine::ClassRange(_)));
    assert_eq!(replace_bytes(&class, &tr, 0), replace_bytes(&regex, &tr, 0));
}
