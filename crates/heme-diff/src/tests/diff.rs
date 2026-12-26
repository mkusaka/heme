//! `diff_tests.blood`. Upstream drives many of these through `diff_lines`, which only its editor
//! API uses. Here the same inputs and checks go through the comparison that hdiff prints.
use super::tables::*;
use super::*;
use crate::compare::{Space, lowered};
use crate::content::{equal_lines, is_binary};
use crate::fold::{folded, same_lines};
use crate::lines::{
    common_prefix_with_lines, common_suffix_lines, count_newlines, rewind, snap_prefix,
};
use crate::patch::{Refusal, apply, header};
use crate::rows::{GREEN, Presentation, RED, Rows, Run};
use crate::script::classes::{DROP, Dictionary, FREQUENT, KEEP, prune};
use crate::script::search::{Range, Search, Work};
use crate::script::sparse::{self, similar, snake};
use crate::script::{Mode, Side, Solver, merge};
use crate::simd::same;

fn rules(space: Space, ignore_case: bool) -> Rules {
    Rules {
        space,
        ignore_case,
        ..PLAIN
    }
}

#[test]
fn unified_diff_output_matches_exact_diff_u_text_headers_quoting_and_raw_labels() {
    for (label, a, b, context, want) in UNIFIED_VECTORS {
        let p = unified(a.as_bytes(), b.as_bytes(), "A", "B", context);
        assert_eq!(String::from_utf8(p).unwrap(), want, "{label}");
    }
    for s in ["", "same\nsame\n"] {
        assert_eq!(
            unified(s.as_bytes(), s.as_bytes(), "A", "B", 3).capacity(),
            0
        );
    }
    let raw = unified_raw(b"a\n", b"b\n", b"old_\xff", b"new_\xfe", 0);
    assert_eq!(raw, b"--- old_\xff\n+++ new_\xfe\n@@ -1 +1 @@\n-a\n+b\n");
    let plain = unified(b"a\n", b"b\n", "old", "new", 0);
    assert_text(&plain, "--- old\n+++ new\n@@ -1 +1 @@\n-a\n+b\n");

    let (base, want) = (b"one\ntwo\nthree\n", b"one\nTWO\nthree\n");
    let body = "\n@@ -2 +2 @@\n-two\n+TWO\n";
    for (old, new, header) in [
        (
            &b"a\n--- b"[..],
            &b"c"[..],
            &b"--- \"a\\n--- b\"\n+++ c"[..],
        ),
        (
            b"a\r--- b",
            b"b\r\n\"q\\s\"\t\x00\x07\x08\x0b\x0c\x7f",
            b"--- \"a\\r--- b\"\n+++ \"b\\r\\n\\\"q\\\\s\\\"\\t\\000\\a\\b\\v\\f\\177\"",
        ),
        (
            b"a\n\xff--- b",
            b"plain \"q\" \\s\t\xfe",
            b"--- \"a\\n\\377--- b\"\n+++ plain \"q\" \\s\t\xfe",
        ),
    ] {
        let p = unified_raw(base, want, old, new, 0);
        assert_eq!(p, [header, body.as_bytes()].concat());
        assert_eq!(apply(base, &p).unwrap(), want);
    }
    let evil = unified(
        base,
        want,
        "a\ndiff --git x y",
        "b\n@@ -1 +1 @@\n-one\n+EVIL",
        0,
    );
    assert_eq!(apply(base, &evil).unwrap(), want);
    let mut o = unified_options(b"a\n--- b", b"", 0);
    o.look.color = true;
    let mut out = Out::new();
    fixed_pair().preamble(&mut out, &o);
    assert!(out.buf.starts_with(b"\x1b[1m--- \"a\\n--- b\"\x1b[0m\n"));

    for (line, a_start, a_count, b_count) in [
        ("@@ -12,3 +12,4 @@ fn context()\n", 12, 3, 4),
        ("@@ -7 +8 @@\n", 7, 1, 1),
        ("@@ -0,0 +1 @@\n", 0, 0, 1),
    ] {
        let h = header(line.as_bytes()).unwrap();
        assert_eq!(
            (h.a_start, h.a_count, h.b_count),
            (a_start, a_count, b_count)
        );
    }
}

#[track_caller]
fn assert_edits(a: &str, b: &str, want: &[Edit]) {
    let c = Comparison::new(a.as_bytes(), b.as_bytes(), PLAIN, 3);
    assert_eq!(c.edits, want);
}

#[test]
fn edit_scripts_keep_exact_shape_on_empty_single_change_moved_block_and_merged_inputs() {
    let (equal, delete, insert) = (Edit::equal, Edit::delete, Edit::insert);
    assert_eq!(split_starts(b"a\nb\n"), [0, 2, 4]);
    assert_eq!(split_starts(b""), [0]);
    assert!(round_trip(b"", b"", 3).is_empty());
    assert_edits("", "a\nb\n", &[insert(0, 0, 2)]);
    assert_edits("a\nb\nc\n", "", &[delete(0, 3, 0)]);
    assert_edits("a\nb\n", "a\nb\n", &[equal(0, 0, 2)]);
    assert_edits(
        "a\nc\n",
        "a\nb\nc\n",
        &[equal(0, 0, 1), insert(1, 1, 1), equal(1, 2, 1)],
    );
    assert_edits(
        "a\nb\nc\n",
        "a\nc\n",
        &[equal(0, 0, 1), delete(1, 1, 1), equal(2, 1, 1)],
    );
    let replaced = [
        equal(0, 0, 1),
        delete(1, 1, 1),
        insert(2, 1, 3),
        equal(2, 4, 1),
    ];
    assert_edits("a\nb\nc\n", "a\nX\nY\nZ\nc\n", &replaced);
    assert_edits("a\nb\nc\n", "X\n", &[delete(0, 3, 0), insert(3, 0, 1)]);
    let moved = [insert(0, 0, 2), equal(0, 2, 3), delete(3, 2, 5)];
    assert_edits("a\nb\nc\nd\ne\n", "d\ne\na\nb\nc\n", &moved);
    let s = count(&round_trip(b"a\nb\nc\nd\n", b"a\nB\nc\nd\ne\n", 3));
    assert_eq!(
        s,
        Stats {
            added: 2,
            deleted: 1,
            equal: 3
        }
    );
    let raw = vec![insert(1, 1, 2), equal(1, 3, 0), delete(1, 3, 3)];
    assert_eq!(merge(raw), [delete(1, 3, 1), insert(4, 1, 2)]);
    let c = Comparison::new(b"a\nb\nc\n", b"a\nB\nc\n", PLAIN, usize::MAX);
    let hunks: Vec<_> = c.hunks(usize::MAX).collect();
    assert_eq!(hunks.len(), 1);
    assert_eq!((hunks[0].a0, hunks[0].a1, hunks[0].b1), (0, 3, 3));
    let s = count(&round_trip(b"a\r\nb\r\n", b"a\nb\n", 3));
    assert_eq!(
        s,
        Stats {
            added: 2,
            deleted: 2,
            equal: 0
        }
    );
    assert_eq!(
        round_trip(b"a\r\nb\r\nc\r\n", b"a\r\nB\r\nc\r\n", 3).len(),
        4
    );
    round_trip(b"a\nb\nc\nd\ne\n", b"d\ne\na\nb\nc\n", 3);
    round_trip(b"a\nb\nc\n", b"a\nB\nc\n", usize::MAX);
    round_trip(b"-- foo\n", b"++ bar\n", 3);
    round_trip(b"keep\n-- foo\nend\n", b"keep\n++ bar\nend\n", 3);
    assert!(is_binary(b"a\0b\n") && !is_binary(b"a\nb\n") && !is_binary(b""));
    // bdiff looks at 4 KiB, where the package's own check looks at 8.
    let mut edge = vec![b'x'; 4097];
    assert!(!is_binary(&edge));
    edge[4096] = 0;
    assert!(!is_binary(&edge));
    edge[4095] = 0;
    assert!(is_binary(&edge));
}

#[test]
fn all_empty_single_line_crlf_missing_newline_binary_and_trimmed_pairs_round_trip() {
    for a in EDGE_SAMPLES {
        for b in EDGE_SAMPLES {
            for context in [0, 3] {
                round_trip(a.as_bytes(), b.as_bytes(), context);
            }
        }
    }
    let a = [0, 255, 128, 192, 10, 254, 1, 13, 10, 224, 0];
    let b = [0, 255, 128, 192, 10, 127, 2, 10, 240, 159];
    round_trip(&a, &b, 0);
    round_trip(&a, &b, 3);
    round_trip(&b, &a, 3);
    let s = numbered("shared_prefix_or_suffix_line_", 0, 300);
    let middle = |tag: &str| format!("{s}same_head_{tag}_same_tail\n{s}eof_no_nl");
    let plus = s.clone() + "appended_tail\n";
    let before = "prepended_head\n".to_string() + &s;
    let (open, closed) = (s.clone() + "last_no_nl", s.clone() + "last_no_nl\n");
    for (a, b) in [
        (&s, &plus),
        (&open, &closed),
        (&before, &s),
        (&middle("AAA"), &middle("BBB")),
    ] {
        for context in [0, 1, 3, usize::MAX] {
            round_trip(a.as_bytes(), b.as_bytes(), context);
            round_trip(b.as_bytes(), a.as_bytes(), context);
        }
    }
}

const SEEDS: u64 = 16;

#[test]
fn random_line_pairs_satisfy_edit_invariants_hunk_grouping_lcs_and_round_trip() {
    for seed in 0..SEEDS {
        let mut t = Rng(seed);
        for max in [12, 24, 80] {
            for kinds in [2, 5, 20] {
                for tricky in [false, true].repeat(5) {
                    let context = t.from(&[0, 1, 2, 3, 7, 64, usize::MAX]);
                    let (a, b) = (
                        t.document(max, kinds, tricky),
                        t.document(max, kinds, tricky),
                    );
                    let s = count(&round_trip(&a, &b, context));
                    let c = Comparison::new(&a, &b, PLAIN, context);
                    let hunks: Vec<_> = c.hunks(context).collect();
                    if s.added + s.deleted == 0 {
                        assert!(hunks.is_empty());
                    } else {
                        assert!(context != usize::MAX || hunks.len() == 1);
                        assert!(hunks.iter().all(|h| h.a1 - h.a0 + h.b1 - h.b0 > 0));
                        assert!(
                            hunks
                                .windows(2)
                                .all(|w| w[1].a0 > w[0].a1 && w[1].b0 > w[0].b1)
                        );
                        let parts: Vec<Edit> = hunks.iter().flat_map(|h| c.parts(h)).collect();
                        let sum = count(&parts);
                        assert_eq!((sum.added, sum.deleted), (s.added, s.deleted));
                    }
                    if split_starts(&a).len() <= 21 && split_starts(&b).len() <= 21 {
                        let minimal = Comparison::new(&a, &b, MINIMAL, 3).stats();
                        assert_eq!(minimal.equal, lcs_length(&a, &b));
                    }
                }
            }
        }
    }
}

/// `line N`, some of them dropped, replaced or followed by another.
fn churned(n: usize) -> String {
    let mut out = String::new();
    for i in (0..n).filter(|i| i % 997 != 0) {
        out += &format!("{}{i}\n", if i % 1499 == 0 { "changed " } else { "line " });
        if i % 2003 == 0 {
            out += &format!("added after {i}\n");
        }
    }
    out
}

#[track_caller]
fn counts(a: &str, b: &str, context: usize) -> Stats {
    count(&round_trip(a.as_bytes(), b.as_bytes(), context))
}

#[test]
fn large_disjoint_skewed_and_moved_block_files_diff_and_reapply_cleanly() {
    let big = numbered("line ", 0, 20_000);
    let want = Stats {
        added: 22,
        deleted: 34,
        equal: 19_966,
    };
    assert_eq!(counts(&big, &churned(20_000), 3), want);

    let missing = numbered("line ", 0, 10_000) + &numbered("line ", 10_001, 20_000);
    let c = Comparison::new(big.as_bytes(), missing.as_bytes(), PLAIN, 3);
    let hunks: Vec<_> = c.hunks(3).collect();
    assert_eq!(hunks.len(), 1);
    let h = hunks[0];
    assert_eq!((h.a0 + 1, h.a1 - h.a0, h.b1 - h.b0), (9998, 7, 6));

    let s = counts(&numbered("left_", 0, 3500), &numbered("right_", 0, 3500), 3);
    assert_eq!(
        s,
        Stats {
            added: 3500,
            deleted: 3500,
            equal: 0
        }
    );

    let a = numbered("head_a_", 0, 10) + &numbered("tail_", 0, 2200);
    let tail = numbered("tail_", 0, 1100) + "tail_changed\n" + &numbered("tail_", 1101, 2200);
    assert_eq!(
        counts(&a, &(numbered("head_b_", 0, 6500) + &tail), 2).equal,
        2199
    );

    let (mut a, mut b) = (String::new(), "anchor_1800\n".to_string());
    for i in 0..2400 {
        let line = if i % 60 == 0 {
            format!("anchor_{i}\n")
        } else {
            "dup_line\n".into()
        };
        a += &line;
        match i {
            600 | 1800 => {}
            1205 => b += "inserted_unique\n",
            _ => b += &line,
        }
    }
    counts(&a, &b, 0);
    counts(&a, &b, 3);

    let block = |i: usize| numbered("blk_", i * 200, (i + 1) * 200);
    let b: String = [0, 3, 1, 2, 4, 7, 5, 6].map(block).concat();
    let s = counts(&numbered("blk_", 0, 1600), &b, 3);
    assert_eq!(
        s,
        Stats {
            added: 400,
            deleted: 400,
            equal: 1200
        }
    );

    // Long enough for the local search, whose window reaches past the end of one side.
    let shared = numbered("shared_", 0, 300);
    let a = ["head_a\n", &shared, &numbered("tail_a_", 0, 40)].concat();
    let b = ["head_b\n", &shared, &numbered("tail_b_", 0, 16)].concat();
    counts(&a, &b, 3);
}

#[test]
fn no_unique_fallback_peels_duplicates_and_clears_the_anchor_min_cliff() {
    let mut b = "y\n".repeat(2500);
    b.replace_range(2500..2501, "x");
    // Without `-d`, bdiff drops the single match as noise; `diff_lines` keeps it.
    let a = "x\n".repeat(2500);
    counts(&a, &b, 3);
    let s = Comparison::new(a.as_bytes(), b.as_bytes(), MINIMAL, 3).stats();
    assert_eq!(
        s,
        Stats {
            added: 2499,
            deleted: 2499,
            equal: 1
        }
    );
    let s = counts(&"a\nb\n".repeat(1500), &"a\nc\n".repeat(1500), 3);
    assert_eq!(
        s,
        Stats {
            added: 1500,
            deleted: 1500,
            equal: 1500
        }
    );
    let categories = |step: usize| -> String {
        (0..1001)
            .map(|i| format!("category-{}\n", i * step % 26))
            .collect()
    };
    assert!(counts(&categories(1), &categories(7), 3).equal >= 300);
}

/// Appends `n` lines to both sides, every `stride`th of them different.
fn fill(
    t: &mut Rng,
    n: usize,
    kinds: usize,
    prefix: &str,
    stride: usize,
    a: &mut String,
    b: &mut String,
) {
    for i in 0..n {
        let k = t.pick(kinds);
        let other = if i % stride == 0 { (k + 1) % kinds } else { k };
        *a += &format!("{prefix}{k}\n");
        *b += &format!("{prefix}{other}\n");
    }
}

#[test]
fn no_unique_fallback_preserves_unmoved_blocks_and_never_starves_later_ranges() {
    for seed in 0..SEEDS / 4 {
        let mut t = Rng(seed);
        let (mut a, mut replaced, mut deleted) = (String::new(), String::new(), String::new());
        for i in 0..4000 {
            let k = t.pick(32);
            let line = format!("dup_{k}: payload\n");
            a += &line;
            if i % 20 == 7 {
                replaced += &format!("dup_{}: payload\n", (k + 1) & 31);
            } else {
                replaced += &line;
                deleted += &line;
            }
        }
        assert!(counts(&a, &replaced, 3).equal >= 3600);
        let want = Stats {
            added: 0,
            deleted: 200,
            equal: 3800,
        };
        assert_eq!(counts(&a, &deleted, 3), want);

        let rows: Vec<String> = (0..2500).map(|_| format!("msg-{}\n", t.pick(5))).collect();
        let rotated = [&rows[600..], &rows[..600]].concat().concat();
        assert!(counts(&rows.concat(), &rotated, 3).equal >= 1900);

        let noise = |t: &mut Rng, n: usize, kinds: usize, prefix: &str| -> [String; 2] {
            let mut sides = [String::new(), String::new()];
            for _ in 0..n {
                sides
                    .iter_mut()
                    .for_each(|s| *s += &format!("{prefix}{}\n", t.pick(kinds)));
            }
            sides
        };
        let [mut a, mut b] = noise(&mut t, 2700, 32, "dup-");
        fill(&mut t, 9300, 32, "dup-", 20, &mut a, &mut b);
        assert!(counts(&a, &b, 3).equal >= 8500);
        let [mut a, mut b] = noise(&mut t, 3000, 64, "row-")
            .map(|s| format!("=== HEADER-START ===\n{s}=== HEADER-MID ===\n"));
        fill(&mut t, 900, 64, "row-", 10, &mut a, &mut b);
        assert!(counts(&a, &b, 3).equal >= 750);
    }
}

#[test]
fn apply_unified_rejects_malformed_patches() {
    let refused = |base: &str, patch: &str| apply(base.as_bytes(), patch.as_bytes()).err();
    for h in BAD_HUNK_HEADERS {
        assert!(header(h.as_bytes()).is_none(), "{h}");
        assert_eq!(
            refused("a\n", &format!("{h}-a\n+b\n")),
            Some(Refusal::Bad),
            "{h}"
        );
    }
    for line in ["ab -1 +1 @@\n", "@ -1 +1 @@\n"] {
        assert!(header(line.as_bytes()).is_none());
        assert_eq!(refused("a\n", line), Some(Refusal::Bad));
    }
    for (i, (base, patch, want)) in PATCH_ERR_VECTORS.into_iter().enumerate() {
        assert_eq!(refused(base, patch), Some(want), "case {i}: {patch}");
    }
    let applies = |tag: &str, base: &str, patch: &str, want: &str| {
        let got = apply(base.as_bytes(), patch.as_bytes());
        assert_eq!(got.as_deref(), Ok(want.as_bytes()), "{tag}");
    };
    for (tag, base, patch, want) in VALID_PATCH_VECTORS {
        applies(tag, base, patch, want);
    }
    let row = "x".repeat(50) + "\n";
    let grow = |old: &str| {
        let added = format!("+{row}").repeat(100);
        format!("--- a\n+++ b\n@@ -1,1 +1,101 @@\n head\n{added}@@ -3 +103 @@\n-{old}\n+TAIL\n")
    };
    let base = "head\nmid\ntail\n";
    applies(
        "grow",
        base,
        &grow("tail"),
        &format!("head\n{}mid\nTAIL\n", row.repeat(100)),
    );
    assert_eq!(refused(base, &grow("WRONG")), Some(Refusal::Mismatch));
}

fn hunk_range(t: &mut Rng) -> String {
    if t.bool() {
        return t.span(1, 200).to_string();
    }
    let count = if t.pick(5) == 0 { 0 } else { t.span(1, 200) };
    format!("{},{count}", t.span(usize::from(count > 0), 200))
}

fn hunk_header(t: &mut Rng) -> Vec<u8> {
    let mut out = "@@".to_string();
    for mark in ["-", "+", "@@"] {
        out += &" ".repeat(t.span(1, 3));
        out += mark;
        if mark != "@@" {
            out += &hunk_range(t);
        }
    }
    out += t.from(&["", " fn demo()", "\tsec", " "]);
    out += if t.bool() { "\r\n" } else { "\n" };
    out.into_bytes()
}

#[test]
fn mutated_patches_never_trap_and_agree_with_hunk_header() {
    const INJECTED: [&str; 6] = [
        "\n--- x\n+++ y\n",
        "\ndiff --git a/x b/x\n",
        "\n\\ No newline at end of file\n",
        "\n\\ stray\n",
        "\n@@ -0 +1 @@\n",
        "\n+extra\n",
    ];
    const TOKENS: [&str; 12] = [
        " ",
        "\t",
        "-",
        "+",
        ",",
        "0",
        "1",
        "9",
        "999999999999999999",
        "x",
        "@@",
        "\r",
    ];
    const BYTES: &[u8] = b"\0\n\r -+@\\";
    for seed in 0..SEEDS {
        let mut t = Rng(seed);
        for _ in 0..120 {
            let (mut a, b) = (t.document(12, 4, true), t.document(12, 4, true));
            let context = t.pick(4);
            let mut p = unified(&a, &b, "a/f", "b/f", context);
            let n = p.len();
            match t.pick(6) {
                0 if n > 0 => p.truncate(t.pick(n)),
                1 if n > 0 => p[t.pick(n)] = t.from(BYTES),
                2 => p.extend(t.from(&INJECTED).bytes()),
                3 if n > 1 => {
                    let at = t.pick(n - 1);
                    p.splice(at..at, t.from(&INJECTED).bytes());
                }
                4 if !a.is_empty() => {
                    let at = t.pick(a.len());
                    a[at] ^= 1;
                }
                5 if p.ends_with(b"\n") => p.truncate(n - 1),
                _ => {}
            }
            // Whatever it says, it returns.
            let _ = apply(&a, &p);
            let mut h = hunk_header(&mut t);
            let kind = t.pick(3);
            let body = h.len() - 1;
            match (kind, t.pick(3)) {
                (0, _) => {}
                (1, 0) => {
                    let c = t.from(BYTES);
                    h[2 + t.pick(body - 2)] = if c == b'\n' { b'x' } else { c };
                }
                (1, 1) => drop(h.remove(2 + t.pick(body - 2))),
                (1, _) => {
                    let at = 2 + t.pick(body - 1);
                    h.splice(at..at, t.from(&TOKENS).bytes());
                }
                _ => {
                    let n = t.span(1, 8);
                    let tokens: String = (0..n).map(|_| t.from(&TOKENS)).collect();
                    h = format!("@@{tokens}\n").into_bytes();
                }
            }
            let parsed = header(&h).is_some();
            assert!(parsed || kind != 0);
            if !parsed {
                assert_eq!(
                    apply(b"a\n", &[&h[..], b"-a\n+b\n"].concat()),
                    Err(Refusal::Bad)
                );
            }
        }
    }
}

fn is_white(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | 11 | 12)
}

/// The folded text, one byte at a time.
fn reference_fold(d: &[u8], r: Rules) -> Vec<u8> {
    let lower = |b: &u8| {
        if r.ignore_case {
            b.to_ascii_lowercase()
        } else {
            *b
        }
    };
    if r.space == Space::Exact {
        return d.iter().map(lower).collect();
    }
    let mut out = vec![];
    for line in d.split_inclusive(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let end = line
            .iter()
            .rposition(|b| !is_white(*b))
            .map_or(0, |i| i + 1);
        let mut gap = false;
        for b in &line[..end] {
            if r.space != Space::Trailing && is_white(*b) {
                gap = r.space == Space::Change;
                continue;
            }
            if std::mem::take(&mut gap) {
                out.push(b' ');
            }
            out.push(lower(b));
        }
        out.push(b'\n');
    }
    out
}

/// The text hdiff compares under the rules.
fn normalized(d: &[u8], r: Rules) -> Vec<u8> {
    match r.space {
        Space::Exact if r.ignore_case => lowered(d).into_owned(),
        Space::Exact => d.to_vec(),
        _ => folded(d, r, 0).0,
    }
}

const SPACES: [Space; 4] = [Space::Exact, Space::Trailing, Space::Change, Space::All];

#[test]
fn same_lines_normalized_and_byte_equality_cover_byte_seams() {
    let pad = "abcdefghijklmnopqrstuvwxyz0123456789";
    let eq = |a: &str, b: &str, r| same_lines(a.as_bytes(), b.as_bytes(), r);
    for (a, b, space, case, want) in SAME_LINES_VECTORS {
        assert_eq!(eq(a, b, rules(space, case)), want, "{a:?} {b:?} {space:?}");
    }
    let change = rules(Space::Change, true);
    assert!(eq(
        &format!("{pad}  A\tB \n{pad}"),
        &format!("{pad} a b\n{pad}"),
        change
    ));
    let (joined, split) = (format!("{pad} ab\n"), format!("{pad} a b\n"));
    assert!(!eq(&joined, &split, rules(Space::Change, false)));
    let blank = Rules {
        ignore_blank: true,
        ..rules(Space::Trailing, true)
    };
    assert!(eq("A \t\nB\r\n", "a\r\nb \n", blank));
    assert!(!eq("a \n\nb\t\n", "a\nb\n", blank));
    assert!(!Comparison::new(b"A \t\n\nB\r\n", b"a\nb \n", blank, 3).changed());
    let case = rules(Space::Exact, true);
    assert_eq!(normalized(b"AbC_XyZ\n", PLAIN), b"AbC_XyZ\n");
    assert_eq!(normalized(b"AbC_XyZ\n", case), b"abc_xyz\n");

    let fill = |table: &[u8], n: usize| table.iter().copied().cycle().take(n).collect::<Vec<u8>>();
    for n in 0..80 {
        let u: Vec<u8> = (0..n).map(|i| 33 + (i % 90) as u8).collect();
        let mut v = u.clone();
        assert!(same(&u, &v));
        for at in 0..n {
            v[at] ^= 1;
            assert!(!same(&u, &v));
            v[at] ^= 1;
        }
        let low = fill(b"az@[`{\xc1mmm", n);
        let high = fill(b"AZ@[`{\xc1MMM", n);
        assert!(same_lines(&low, &high, case));
        assert_eq!(normalized(&high, case), low);
        if n > 0 {
            let (mut last, mut at, mut quote) = (high, low.clone(), low.clone());
            last[n - 1] = 0xe1;
            at[0] = b'@';
            quote[0] = b'`';
            assert!(!same_lines(&low, &last, case));
            assert!(!same_lines(&at, &quote, case));
        }
    }
    let a = [b'a'; 270];
    for space in SPACES {
        for case in [false, true] {
            assert!(same_lines(&a, &a, rules(space, case)));
        }
    }
}

#[test]
fn same_lines_normalized_and_byte_equality_match_scalar_references() {
    for seed in 0..SEEDS {
        let mut t = Rng(seed);
        let text = |t: &mut Rng| -> Vec<u8> {
            let n = if t.bool() {
                t.from(&WS_SEAMS)
            } else {
                t.span(0, 130)
            };
            (0..n).map(|_| t.from(&WS_ALPHA)).collect()
        };
        for _ in 0..80 {
            let a = text(&mut t);
            let b = if t.bool() {
                let mut b = a.clone();
                for _ in 0..if b.is_empty() { 0 } else { t.span(1, 3) } {
                    let at = t.pick(b.len());
                    b[at] = t.from(&WS_ALPHA);
                }
                if t.pick(3) == 0 {
                    b.push(t.from(&WS_ALPHA));
                }
                b
            } else {
                text(&mut t)
            };
            assert_eq!(same(&a, &b), a.iter().eq(&b));
            for space in SPACES {
                for case in [false, true] {
                    let r = rules(space, case);
                    let (na, nb) = (reference_fold(&a, r), reference_fold(&b, r));
                    assert_eq!(normalized(&a, r), na, "{space:?}");
                    let texts = (a.escape_ascii(), b.escape_ascii());
                    assert_eq!(same_lines(&a, &b, r), na == nb, "{space:?} {texts:?}");
                }
            }
        }
    }
}

#[test]
fn line_probe_snake_and_fused_prefix_suffix_counters_match_at_every_byte_seam() {
    for n in 1..41 {
        let a = vec![b'a'; n];
        let mut b = a.clone();
        let starts = [0, n];
        let follow = |b: &[u8]| snake(lines(&a, &starts), lines(b, &starts), 0, 0);
        assert!(similar(&a, &b) && follow(&b) == 1);
        for at in 0..n {
            b[at] = b'b';
            assert_eq!(follow(&b), 0);
            // Exact up to 24 bytes; above, the first, middle and last words are looked at.
            let middle = (n.max(8) - 8) >> 1;
            if n <= 24 || at < 8 || at >= n - 8 || (middle..middle + 8).contains(&at) {
                assert!(!similar(&a, &b), "{n} {at}");
            }
            b[at] = b'a';
        }
    }
    let base: String = (0..512).map(|i| format!("abcd{}efgh\n", i % 10)).collect();
    let a = base.as_bytes();
    assert_eq!(common_prefix_with_lines(a, a), (a.len(), 512));
    for at in [
        0, 1, 9, 10, 15, 16, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 2560, 4863,
        4864, 5110, 5118, 5119,
    ] {
        let mut b = a.to_vec();
        b[at] = if b[at] == b'Z' { b'Y' } else { b'Z' };
        let (prefix, newlines) = common_prefix_with_lines(a, &b);
        assert_eq!((prefix, newlines), (at, count_newlines(&a[..at])));
        let (suffix, newlines) = common_suffix_lines(a, &b, snap_prefix(a, prefix));
        assert_eq!(newlines, count_newlines(&a[a.len() - suffix..]));
        // Whole lines after the changed one, which a changed newline joins with the next.
        let after = &a[at + 1..];
        let rest = after
            .iter()
            .position(|c| *c == b'\n')
            .map_or(0, |i| after.len() - i - 1);
        assert_eq!(suffix, rest);
        round_trip(a, &b, 3);
    }
    round_trip(a, &[&a[..2560], b"X", &a[2560..]].concat(), 3);
    let mut long = vec![b'x'; 300];
    for p in [0, 1, 31, 32, 63, 64, 65, 128, 299, 300] {
        assert_eq!(snap_prefix(&long, p), 0);
    }
    (long[100], long[200]) = (b'\n', b'\n');
    for (p, want) in [(100, 0), (101, 101), (200, 101), (201, 201), (300, 201)] {
        assert_eq!(snap_prefix(&long, p), want);
    }
    assert_eq!((rewind(&long, 201, 1), rewind(&long, 201, 2)), (101, 0));
    assert_eq!(equal_lines(&long, &long), Some(2));
}

/// The script of the bounded search, unless there are too many changes for it.
fn sparse_script(a: &[u8], b: &[u8]) -> Option<Vec<Edit>> {
    let (sa, sb) = (split_starts(a), split_starts(b));
    let mut out = vec![];
    sparse::append(lines(a, &sa), lines(b, &sb), 0, 0, &mut out).then(|| merge(out))
}

#[test]
fn sparse_script_aligned_and_compare_match_their_reference_paths() {
    let a = numbered("row_", 0, 400);
    for extra in [0, 1, 3, 12, 25] {
        let mut b = String::new();
        for i in 0..400 {
            b += &format!("{}{i}\n", if i % 10 == 0 { "mod_" } else { "row_" });
            if i < extra {
                b += &format!("ins_{i}\n");
            }
        }
        for (a, b) in [(&a, &b), (&b, &a)] {
            // Eighty changes are over the limit for 800 lines, so the full search decides.
            let (a, b) = (a.as_bytes(), b.as_bytes());
            assert_eq!(sparse_script(a, b), None);
            assert_eq!(count(&round_trip(a, b, 3)).equal, lcs_length(a, b));
        }
    }
    let a = numbered("a_row_", 0, 2100);
    let changed = |i: usize| i % 40 == 5 && i < 2000;
    let b: String = (0..2100)
        .map(|i| format!("{}{i}\n", if changed(i) { "b_row_" } else { "a_row_" }))
        .collect();
    let edits = sparse_script(a.as_bytes(), b.as_bytes()).unwrap();
    assert_eq!(
        count(&edits),
        Stats {
            added: 50,
            deleted: 50,
            equal: 2050
        }
    );
    assert!(is_script(a.as_bytes(), b.as_bytes(), &edits));

    // The shortcut for a single change against the full search.
    for (a, b) in [
        ("a\nb\nc\n", "a\nX\nc\n"),
        ("a\na\nc\n", "a\nX\nc\n"),
        ("a\nb\nb\nc\n", "a\nb\nc\n"),
        ("a\nb\nc\n", "a\nb\nb\nc\n"),
        ("a\nb\nc\n", "a\nX\nY\nb\nc\n"),
        ("a\nX\nY\nc\n", "a\nc\n"),
        ("a\nb\na\nb\nc\n", "a\nb\nc\n"),
        ("a\nb\nc\n", "a\nb\nc\n"),
    ] {
        let (sa, sb) = (split_starts(a.as_bytes()), split_starts(b.as_bytes()));
        let (x, y) = (lines(a.as_bytes(), &sa), lines(b.as_bytes(), &sb));
        let mut solver = Solver {
            mode: Mode::Standard,
            work: Work::new(false),
            search: Search::default(),
            dictionary: Dictionary::default(),
            left: Side::default(),
            right: Side::default(),
        };
        let mut want = vec![];
        solver.solve(x, y, 0, 0, &mut want);
        assert_eq!(
            crate::script::diff(x, y, 0, 0, false),
            merge(want),
            "{a:?} {b:?}"
        );
    }

    let pad = |line: &str| {
        let (pre, post) = ("prefix_line_0123456789_\n", "suffix_line_9876543210_\n");
        [&pre.repeat(300), line, &post.repeat(300)].concat()
    };
    let (a, b) = (pad("MID_OLD  X\n"), pad("mid_old x\n"));
    let changed = |a: &str, b: &str, r| Comparison::new(a.as_bytes(), b.as_bytes(), r, 3).changed();
    let case = rules(Space::Exact, true);
    assert!(!changed(&a, &b, rules(Space::Change, true)));
    assert!(changed(&a, &b, case));
    assert!(!changed(&a, &a, rules(Space::All, false)));
    let (a, b) = (pad("mid_old_lower\n"), pad("mid_new_lower\n"));
    let c = Comparison::new(a.as_bytes(), b.as_bytes(), case, 3);
    assert!(c.changed());
    assert_eq!((c.stats().added, c.stats().deleted), (1, 1));
    assert_eq!(
        c.edits,
        Comparison::new(a.as_bytes(), b.as_bytes(), PLAIN, 3).edits
    );

    let c = Comparison::new(b"u1\nx\nu2\ny\nu3\n", b"u1\nz\nu2\nw\nu3\n", MINIMAL, 3);
    assert!(c.changed() && (c.stats().added, c.stats().deleted) == (2, 2));
    assert_eq!(c.edits.len(), 7);
    for i in 0..3 {
        assert_eq!(c.edits[3 * i], Edit::equal(2 * i, 2 * i, 1));
    }
    let c = Comparison::new(b"a\nb\n", b"b\na\n", MINIMAL, 3);
    assert_eq!(
        c.stats(),
        Stats {
            added: 1,
            deleted: 1,
            equal: 1
        }
    );
}

/// All rows in pieces of about `limit` bytes, and the number of pieces.
fn stream(data: &[u8], prefix: &'static str, look: Presentation, limit: usize) -> (Vec<u8>, usize) {
    let starts = split_starts(data);
    let run = Run {
        lines: lines(data, &starts),
        from: 0,
        to: starts.len() - 1,
        prefix,
        ink: if prefix == "+" { GREEN } else { RED },
    };
    let (mut rows, mut all, mut steps) = (Rows::default(), vec![], 0);
    loop {
        let mut part = vec![];
        let done = rows.push(&mut part, &run, look, limit);
        all.append(&mut part);
        steps += 1;
        if done {
            return (all, steps);
        }
    }
}

#[test]
fn rows_and_unified_streaming_match_single_shot_references_and_finish_in_one_push() {
    let mut text: String = [1, 7, 16, 31, 32, 33, 48, 63, 64, 65, 96]
        .map(|n| "a".repeat(n - 1) + "\n")
        .concat();
    text += "tail_no_nl";
    let plain = Presentation::default();
    let (full, steps) = stream(text.as_bytes(), "+", plain, usize::MAX);
    assert_eq!(steps, 1);
    for limit in [1, 5, 32, 64, 128, 512] {
        assert_eq!(
            stream(text.as_bytes(), "+", plain, limit).0,
            full,
            "{limit}"
        );
    }
    let a = b"keep\nold\tline\ntail_a";
    let tabs = Presentation {
        expand_tabs: true,
        ..plain
    };
    let (full, steps) = stream(a, "-", tabs, usize::MAX);
    assert_eq!(steps, 1);
    let (parts, steps) = stream(a, "-", tabs, 1);
    assert!(steps > 1 && parts == full);

    let (a, b) = (b"k1\nk2\nk3\nold1\nold2\n", b"k1\nk2\nk3\nnew1\nnew2\n");
    let mut o = unified_options(b"", b"", 3);
    o.look.color = true;
    let mut out = Out::new();
    render(&mut out, &Comparison::new(a, b, PLAIN, 3), &o, 0).unwrap();
    let text = String::from_utf8(out.buf).unwrap();
    assert!(text.contains(" k1\n k2\n k3\n"));
    assert!(text.contains("\x1b[31m-old1\x1b[0m\n"));
}

#[test]
fn dictionary_indexing_shrinks_its_table_on_reuse() {
    let mut d = Dictionary::default();
    let mut classify = |a: &str, b: &str| {
        let (sa, sb) = (split_starts(a.as_bytes()), split_starts(b.as_bytes()));
        let (mut left, mut right) = (vec![], vec![]);
        let (a, b) = (lines(a.as_bytes(), &sa), lines(b.as_bytes(), &sb));
        let shared = d.classify(a, b, &mut left, &mut right);
        (
            shared,
            left,
            right,
            d.items.len(),
            d.small.len(),
            d.small.capacity(),
        )
    };
    let (shared, left, _, kinds, ..) = classify("a\nb\n", "a\nb\n");
    assert!(shared && left.len() == 2 && kinds == 2);
    let big = numbered("dict_big_", 0, 500);
    let (_, _, _, _, slots, _) = classify(&big, "other\n");
    assert_eq!(slots, 1024);
    let small = numbered("dict_sm_", 0, 20);
    let (shared, left, right, _, slots, memory) =
        classify(&small, &(small.clone() + "dict_big_42\n"));
    assert!(shared && slots == 64 && memory >= 1024);
    assert_eq!((left.len(), right.len()), (20, 21));
    // Nothing is left of the first text.
    assert_eq!(right[20], 0);
    assert_eq!(right[..20], left);
    assert!(left.iter().all(|id| *id != 0));
}

#[test]
fn standard_mode_compaction_prunes_noise_while_keeping_frequent_runs() {
    let mut solo = [DROP; 30];
    solo[15] = FREQUENT;
    prune(&mut solo);
    assert_eq!(solo[15], FREQUENT);
    let mut run = [DROP; 30];
    run[10..15].fill(FREQUENT);
    prune(&mut run);
    assert_eq!(run[10..15], [KEEP; 5]);
}

#[test]
fn mark_changes_queue_charges_histogram_splits_against_work_budget_with_saturation() {
    let case = |second: Option<(usize, u32)>, budget: u64, want: u32| {
        const N: usize = 140;
        let side = |base: u32| -> Vec<u32> {
            (0..N as u32)
                .map(|i| if i == 70 { 870 } else { i + base })
                .collect()
        };
        let (mut a, mut b) = (side(1), side(300));
        if let Some((at, _)) = second {
            (a[at], b[at]) = (800 + at as u32, 800 + at as u32);
        }
        let mut search = Search::default();
        search.todo.push(Range {
            a0: 0,
            a1: N,
            b0: 0,
            b1: N,
            mode: Mode::Standard,
        });
        let mut work = Work(budget);
        search.drain(&mut a, &mut b, 1000, &mut work);
        assert_eq!(work.0, 0);
        assert_eq!((a[70], b[70]), (want, want));
        if let Some((at, want)) = second {
            assert_eq!((a[at], b[at]), (want, want));
        }
    };
    case(None, 300, 870);
    case(Some((105, 0)), 10, 870);
    case(None, 0, 0);
}
