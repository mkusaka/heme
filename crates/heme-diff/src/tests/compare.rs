//! `compare_tests.blood`.
use super::*;
use crate::compare::{Space, context_gap};
use crate::fold::same_lines;
use crate::lines::Window;
use crate::patch::apply;
use crate::rows::{CYAN, GREEN, PLAIN as NO_INK, Presentation, RED, Rows, Run, colored};

#[test]
fn context_changes_the_last_legal_alignment_of_an_ambiguous_trailing_blank() {
    let (a, b) = (b"x\n\nA\n\n", b"x\n\n\nA\n\n\n");
    let zero = unified(a, b, "A", "B", 0);
    assert_text(&zero, "--- A\n+++ B\n@@ -2,0 +3 @@\n+\n@@ -3,0 +5 @@\n+\n");
    let one = unified(a, b, "A", "B", 1);
    assert_text(&one, "--- A\n+++ B\n@@ -2,3 +2,5 @@\n \n+\n A\n \n+\n");
    let all = unified(a, b, "A", "B", usize::MAX);
    assert_eq!(apply(a, &all).unwrap(), b);
}

#[test]
fn a_lone_frequent_line_inside_a_rewrite_is_noise_unless_minimal_was_requested() {
    let (a, b) = (b"x\nx\nx\na\ny\ny\ny\n", b"a\na\na\na\na\na\na\na\n");
    assert_eq!(Comparison::new(a, b, PLAIN, 0).stats().equal, 0);
    assert_eq!(Comparison::new(a, b, MINIMAL, 0).stats().equal, 1);
}

#[test]
fn minimal_crossings_agree_with_lcs_on_skewed_rectangles_and_duplicate_lines() {
    let mut contexts = 0u8;
    let mut t = Rng(0x6469_6666_0001);
    for _ in 0..160 {
        let max_b = t.span(1, 53);
        let context = t.pick(8);
        contexts |= 1 << context;
        let (a, b) = (t.document(47, 3, false), t.document(max_b, 3, false));
        let c = Comparison::new(&a, &b, MINIMAL, context);
        assert_eq!(c.stats().equal, lcs_length(&a, &b), "context {context}");
    }
    assert_eq!(contexts, 0xFF);
}

#[test]
fn unified_suppressed_empty_context_round_trips_and_still_requires_real_base_lines() {
    let (a, b) = (b"one\n\nold\n\nend\n", b"one\n\nnew\n\nend\n");
    let mut o = unified_options(b"", b"", 3);
    o.look.suppress_blank_empty = true;
    let mut out = Out::new();
    render(&mut out, &Comparison::new(a, b, PLAIN, 3), &o, 0).unwrap();
    assert_text(&out.buf, "@@ -1,5 +1,5 @@\n one\n\n-old\n+new\n\n end\n");
    assert_eq!(apply(a, &out.buf).unwrap(), b);
    assert!(apply(b"one\nx\nold\n\nend\n", &out.buf).is_err());
    assert!(apply(a, b"@@ -1,2 +1,2 @@\n one\n").is_err());
    let marked = b"@@ -1,2 +1,2 @@\n one\n\n\\ No newline at end of file\n";
    assert!(apply(a, marked).is_err());
}

#[test]
fn a_one_byte_drain_can_stop_inside_a_colored_line_but_never_repeat_a_leader_or_lose_an_eof_marker()
{
    let (a, b) = (b"a\nx\tbbb\rA\nend", b"a\nnew\trow\nother");
    let c = Comparison::new(a, b, PLAIN, 1);
    let mut hunks = c.hunks(1);
    let h = hunks.next().unwrap();
    let look = Presentation {
        color: true,
        expand_tabs: true,
        ..Presentation::default()
    };
    let mut all = vec![];
    colored(&mut all, true, CYAN, |out| {
        out.extend_from_slice(b"@@ -1,3 +1,3 @@")
    });
    all.push(b'\n');
    for e in c.parts(&h) {
        let old = |prefix, ink| Run {
            lines: c.left(),
            from: e.a,
            to: e.a + e.a_len,
            prefix,
            ink,
        };
        let run = match e.op {
            Op::Equal => old(" ", NO_INK),
            Op::Delete => old("-", RED),
            Op::Insert => Run {
                lines: c.right(),
                from: e.b,
                to: e.b + e.b_len,
                prefix: "+",
                ink: GREEN,
            },
        };
        let mut rows = Rows::default();
        let mut chunk = vec![];
        if run.from == run.to {
            continue;
        }
        loop {
            let done = rows.push(&mut chunk, &run, look, 1);
            assert!(!chunk.is_empty() && chunk.len() < 64);
            all.append(&mut chunk);
            if done {
                break;
            }
            assert!(all.len() < 256);
        }
    }
    assert_text(
        &all,
        "\x1b[36m@@ -1,3 +1,3 @@\x1b[0m\n a\n\x1b[31m-x       bbb\rA\x1b[0m\n\x1b[31m-end\x1b[0m\n\\ No newline at end of file\n\x1b[32m+new     row\x1b[0m\n\x1b[32m+other\x1b[0m\n\\ No newline at end of file\n",
    );
    assert!(hunks.next().is_none());
    // In one go it is the same.
    let mut o = unified_options(b"", b"", 1);
    o.look = look;
    let mut out = Out::new();
    render(&mut out, &c, &o, 0).unwrap();
    assert_eq!(out.buf, all);
}

/// The statistics of `a` against `b`, whose patch must also work.
#[track_caller]
fn checked(a: &str, b: &str) -> Stats {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let patch = unified(a, b, "a", "b", 3);
    assert!(apply(a, &patch).as_deref() == Ok(b));
    Comparison::new(a, b, PLAIN, 3).stats()
}

#[test]
fn patience_anchoring_keeps_unmoved_lines_on_a_large_moved_block() {
    const N: usize = 5000;
    let rows = |lo, hi| {
        (lo..hi)
            .map(|i| format!("unique_row_{i}_payload\n"))
            .collect::<String>()
    };
    let b = [
        rows(0, 1000),
        rows(1400, 3800),
        rows(1000, 1400),
        rows(3800, N),
    ]
    .concat();
    let want = Stats {
        added: 400,
        deleted: 400,
        equal: N - 400,
    };
    assert_eq!(checked(&rows(0, N), &b), want);
}

#[test]
fn histogram_sub_box_splitting_aligns_a_moved_block_even_when_zero_lines_are_unique() {
    let rows = |lo, hi| {
        (lo..hi)
            .map(|i| format!("dup_token_line_{i}_body\n"))
            .collect::<String>()
    };
    let b = [rows(0, 100), rows(160, 300), rows(100, 160), rows(0, 300)].concat();
    let want = Stats {
        added: 60,
        deleted: 60,
        equal: 540,
    };
    assert_eq!(checked(&rows(0, 300).repeat(2), &b), want);
}

#[test]
fn sync_range_handles_scattered_edits_and_missing_trailing_newline_across_4096_lines() {
    const N: usize = 4500;
    let (mut a, mut b) = (String::new(), String::new());
    for i in 0..N {
        let line = format!("line_{i}_content_data\n");
        a += if i + 1 == N { line.trim_end() } else { &line };
        match i {
            100 | 2200 | 4300 => b += &format!("line_{i}_EDITED_data\nline_{i}_EXTRA_row\n"),
            1500 => {}
            _ => b += &line,
        }
    }
    let s = checked(&a, &b);
    assert_eq!((s.deleted, s.added), (5, 7));
}

#[test]
fn compare_pretrimmed_keeps_trailing_context_on_mid_file_insertion_before_repeated_suffix() {
    let text = |line: &str, repeats: usize| {
        let parts = [&numbered("u", 0, 1600), line, &numbered("u", 1601, 1650)];
        parts.concat() + &"rep\n".repeat(repeats) + &numbered("v", 0, 200)
    };
    let (a, b) = (text("old\n", 200), text("new\n", 227));
    let (a, b) = (a.as_bytes(), b.as_bytes());
    for rules in [PLAIN, MINIMAL] {
        let w = Window::new(a, b, context_gap(3));
        let (a, b) = (&a[w.start..w.a_end], &b[w.start..w.b_end]);
        let c = Comparison::trimmed(a, b, rules, &w, 3);
        let last = c.hunks(3).last().unwrap();
        // Three lines of context on both sides.
        assert_eq!((last.a1 - last.a0, last.b1 - last.b0), (6, 33));
    }
}

const TOKENS: [&str; 5] = ["x\n", "y\n", "{\n", "}\n", "return\n"];

#[test]
fn low_entropy_20k_line_file_with_a_moved_unique_or_rare_line_stays_close_to_minimal_edits() {
    for rare in [1, 2] {
        let mut rng = Rng(123_456_789 + rare as u64);
        let rows: Vec<&str> = (0..20_000).map(|_| TOKENS[rng.below(5) as usize]).collect();
        let marker = "rare_marker\n".repeat(rare);
        let a = [
            &rows[..10_016].concat(),
            &marker,
            &rows[10_016 + rare..].concat()[..],
        ]
        .concat();
        let b = [
            &rows[..10].concat()[..],
            &marker,
            &TOKENS.concat().repeat(6),
            &rows[10..].concat(),
        ]
        .concat();
        let s = checked(&a, &b);
        assert!(s.deleted < 200 && s.added < 200, "{s:?}");
    }
}

#[test]
fn histogram_skips_overflowed_low_entropy_tokens_so_a_20k_line_block_move_stays_exact() {
    let mut rng = Rng(18_000_061);
    let rows: Vec<&str> = (0..20_000).map(|_| TOKENS[rng.below(5) as usize]).collect();
    let part = |lo: usize, hi: usize| rows[lo..hi].concat();
    let b = [
        part(0, 345),
        part(16_950, 17_475),
        part(345, 16_950),
        part(17_475, 20_000),
    ]
    .concat();
    let s = checked(&rows.concat(), &b);
    assert!(s.deleted <= 550 && s.added <= 550, "{s:?}");
}

#[test]
fn eight_moved_blocks_on_a_four_symbol_alphabet_do_not_lock_in_expensive_resync_jumps() {
    let mut seed = 119u64;
    let mut next = || {
        // The output is the next seed.
        seed = splitmix(seed.wrapping_add(GAMMA));
        seed
    };
    let mut rows: Vec<&str> = vec![];
    for _ in 0..2000 {
        rows.push(["a\n", "b\n", "c\n", "d\n"][(next() & 3) as usize]);
    }
    let a = rows.concat();
    for _ in 0..8 {
        let (start, to) = (next() % 1901, next() % 1901);
        let block: Vec<&str> = rows.drain(start as usize..start as usize + 100).collect();
        rows.splice(to as usize..to as usize, block);
    }
    let s = checked(&a, &rows.concat());
    assert!(s.added + s.deleted <= 800, "{s:?}");
}

#[test]
fn compare_pretrimmed_resets_edge_horizons_when_they_exceed_slice_line_counts() {
    let text = |line: &str| [&numbered("p", 0, 30)[..], line, &numbered("s", 0, 30)].concat();
    let w = Window::new(text("old\n").as_bytes(), text("new\n").as_bytes(), 20);
    assert_eq!((w.lead, w.trail), (20, 20));
    let c = Comparison::trimmed(b"x\n", b"y\n", PLAIN, &w, 0);
    assert!(c.changed());
    assert_eq!(
        c.stats(),
        Stats {
            added: 1,
            deleted: 1,
            equal: 0
        }
    );
    assert!(!Comparison::trimmed(b"", b"", PLAIN, &w, 0).changed());
    let all = Rules {
        space: Space::All,
        ..PLAIN
    };
    let c = Comparison::trimmed(b"a\nb\n", b"a\nb\n", all, &w, 0);
    assert!(!c.changed() && c.stats().equal == 2);
    let huge = Window {
        lead: usize::MAX,
        trail: usize::MAX,
        start: 0,
        a_end: 0,
        b_end: 0,
        base: 0,
    };
    let s = Comparison::trimmed(b"x\n", b"y\n", PLAIN, &huge, 0).stats();
    assert_eq!((s.deleted, s.added), (1, 1));
}

#[test]
fn compare_shares_prefix_and_suffix_starts_and_same_lines_handles_simd_boundaries() {
    let part = |p: &str| {
        (0..300)
            .map(|i| format!("{p}_line_{i}_padding_text\n"))
            .collect::<String>()
    };
    let text = |middle: &str| [&part("pref"), middle, &part("suff"), "tail_no_nl"].concat();
    let a = text("removed_long_middle_line_1\nremoved_long_middle_line_2\n").into_bytes();
    let (short, deleted) = (text("x\n").into_bytes(), text("").into_bytes());
    let c = Comparison::new(&a, &short, PLAIN, 3);
    assert_eq!(c.right().starts, split_starts(&short));
    assert_eq!(c.left().starts, split_starts(&a));
    let c = Comparison::new(&a, &deleted, PLAIN, 3);
    assert_eq!(c.right().starts, split_starts(&deleted));
    let rules = |space, ignore_case| Rules {
        space,
        ignore_case,
        ..PLAIN
    };
    let c = Comparison::new(&a, &a, rules(Space::All, true), usize::MAX);
    assert!(!c.changed() && c.right().starts == c.left().starts);
    assert!(same_lines(&a, &a, rules(Space::All, false)));
    assert!(!same_lines(&a, &short, rules(Space::Trailing, false)));
    for (x, y, rules) in [
        (
            "alpha\nbeta  \t\ngamma",
            "alpha\nbeta\ngamma  ",
            rules(Space::Trailing, false),
        ),
        (
            "ALPHA\nbeta   \n",
            "alpha\nbeta\n",
            rules(Space::Trailing, true),
        ),
        ("a  b\ncd\n", "a b\ncd   \n", rules(Space::Change, false)),
    ] {
        assert!(same_lines(x.as_bytes(), y.as_bytes(), rules), "{x:?}");
    }
}
