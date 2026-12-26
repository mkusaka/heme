use super::*;
use crate::units::{space_at, space_before};

#[test]
fn rank_lines_matches_the_filter_score_sort_model_on_seeded_queries_and_corpora() {
    let syms = [
        "a", "b", "s", "k", "A", "/", "_", " ", "é", "É", "\u{17f}", "\u{212a}",
    ];
    let prefixes = ["", "'", "^", "!", "!'", "!^", "", "", "", ""];
    seeded(|mut t| {
        for _ in 0..60 {
            let (mode, exact) = (t.of(&MODES), t.bool());
            let n = t.pick(40);
            let mut line = || (0..t.pick(16)).map(|_| t.of(&syms)).collect::<String>();
            let lines: Vec<String> = (0..n).map(|_| line()).collect();
            let mut query = String::new();
            for i in 0..t.pick(5) {
                if i > 0 {
                    query.push(' ');
                }
                query += t.of(&prefixes);
                let word: String = (0..t.pick(4)).map(|_| t.of(&syms[..10])).collect();
                query += &word.replace(' ', "\\ ");
                if t.pick(5) == 0 {
                    query.push('$');
                }
            }
            let limit = t.of(&[0, 1, 2, 5, n, n + 3]);
            let got = rank_lines(mode, &query, &lines, limit, exact);
            let want = ref_rank_lines(mode, &query, &lines, limit, exact);
            assert_eq!(got, want, "{query:?} {lines:?}");
        }
    });
}

#[test]
fn rank_lines_pins_tie_breaks_limits_anchors_negation_and_cross_width_fast_paths() {
    // Core semantics: empty query/corpus, tie-breaks, limits, anchors, negation, tier invariance.
    let mut ms = M::new(Case::Smart);
    let empty: [&str; 0] = [];
    assert!(rank_lines(Case::Smart, "abc", &empty, 0, false).is_empty());
    assert!(order("", &["b", "a", "cc"]) == [0, 1, 2]);
    assert!(order("", &["", "a", ""]) == [0, 2, 1]);
    assert!(order("!a", &["", "a", ""]) == [0, 2]);
    assert!(order("a", &["b/a/deep/path", "a/b", "a/c"]) == [1, 2, 0]);
    let syn = [
        "src/fuzzy/fuzzy.txt",
        "tests/fuzzy_test.md",
        "blood",
        "srv/blood",
    ];
    assert!(order("^src", &syn) == [0]);
    assert!(order("blood$", &syn) == [2, 3]);
    assert!(order("'fuzzy", &syn) == [0, 1]);
    assert!(order("^blood$", &syn) == [2]);
    assert!(
        order(
            "blood !test",
            &["compiler blood", "compiler test", "blood test"]
        ) == [0]
    );
    assert!(
        order(
            "compiler blood",
            &["compiler blood", "compiler", "blood", "compiler blood test"]
        ) == [0, 3]
    );
    let lim_lines = ["abc", "/abc", "xabc", "aXbXc", "zzz"];
    let full = rank_lines(Case::Smart, "abc", &lim_lines, 0, false);
    assert!(full.len() == 4);
    assert_eq!(
        rank_lines(Case::Smart, "abc", &lim_lines, 2, false),
        full[0..2]
    );
    assert_eq!(rank_lines(Case::Smart, "abc", &lim_lines, 5, false), full);
    assert_eq!(rank_lines(Case::Smart, "abc", &lim_lines, 8, false), full);
    let corpus = ["src/a_test", "src/a", "test/a", "src/bad_a"];
    assert!(order("a !^test !_test$ !'bad", &corpus) == [1]);
    assert!(rank_lines(Case::Smart, "a !^test !_test$ !'bad", &corpus, 99, false).len() == 1);
    let tier_lines = [
        "pkg/fuzzy/score_test.blood",
        "pkg/fuzzy/score.blood",
        "std/text/score.blood",
        "pkg/my score.blood",
    ];
    let tier_want = ref_rank_lines(Case::Smart, "pkg 'score !test", &tier_lines, 0, false);
    let r1 = rank_lines(Case::Smart, "pkg 'score !test", &tier_lines, 0, false);
    let r2 = rank_lines(Case::Smart, "!test 'score pkg", &tier_lines, 0, false);
    assert!(r1.len() == 2);
    assert!(r1[0].0 == 1);
    assert!(r1[1].0 == 3);
    assert_eq!(r1, tier_want);
    assert_eq!(r2, tier_want);
    assert!(order("my\\ score ^pkg/", &tier_lines) == [3]);
    let fast_lines = [
        "",
        "main",
        "src/0123456789/main.blood",
        "src/0123456789/MAIN.blood",
        "pkg/0123456789/0123456789/0123456789/0123456789/0123456789/main.blood",
    ];
    assert!(order("'main", &fast_lines).len() == 4);
    assert!(order("'Main", &fast_lines).is_empty());
    assert_eq!(
        rank_lines(Case::Smart, "main", &fast_lines, 0, true),
        rank_lines(Case::Smart, "'main", &fast_lines, 0, false)
    );
    assert!(order("'", &fast_lines).len() == 5);
    assert!(order("", &fast_lines).len() == 5);
    assert!(order(".blood$", &fast_lines) == [2, 3, 4]);
    assert!(order("^src/", &fast_lines) == [2, 3]);
    assert!(order("^main$", &fast_lines) == [1]);
    // Counting sort (160 rows) and heapsort fallback (max_l > 1024 on 70 rows).
    let kinds = [
        "compiler/ab.blood",
        "compiler/longer_ab_name.blood",
        "COMPILER/AB.blood",
        "pkg/ab/0123456789abcdef.blood",
        "x/y/z.txt",
    ];
    let mut pool = vec!["ab", "ab_x", "x/ab", "ab/z"];
    pool.extend((0..156).map(|i| kinds[i % 5]));
    let pv = pool;
    let e_all = rank_lines(Case::Smart, "", &pv, 0, false);
    assert!(e_all.len() == 160);
    assert!(e_all[0].0 == 0);
    assert!(e_all[1].0 == 1);
    for q in [
        "ab",
        "abc",
        "compiler",
        "^compiler/",
        ".blood$",
        "'ab.blood",
        "'ab",
        "",
    ] {
        let pf = ref_rank_lines(Case::Smart, q, &pv, 0, false);
        assert_eq!(rank_lines(Case::Smart, q, &pv, 0, false), pf);
        for lim in [1, 3, 10, 40, 100] {
            let k = lim.min(pf.len());
            assert_eq!(rank_lines(Case::Smart, q, &pv, lim, false), pf[0..k]);
        }
    }
    let long_row = repeat_str(1100, "a", "b");
    let kinds = [&long_row[..], "ab", "aab", "x/ab", "AB"];
    let big: Vec<&str> = (0..70).map(|i| kinds[i % 5]).collect();
    let big_sc: Vec<i64> = big
        .iter()
        .map(|line| ms.score_only("ab", line).unwrap())
        .collect();
    let br = rank_lines(Case::Smart, "ab", &big, 0, false);
    assert!(br.len() == 70);
    let mut seen = [false; 70];
    for k in 0..70 {
        let cur = br[k];
        assert!(cur.0 < 70);
        assert!(!seen[cur.0]);
        assert!(cur.1 == big_sc[cur.0]);
        seen[cur.0] = true;
        if k > 0 {
            let prev = br[k - 1];
            let pl = big[prev.0].len();
            let cl = big[cur.0].len();
            assert!(
                prev.1 > cur.1 || (prev.1 == cur.1 && (pl < cl || (pl == cl && prev.0 < cur.0)))
            );
        }
    }
    assert_eq!(rank_lines(Case::Smart, "ab", &big, 69, false), br[0..69]);
    // s/k non-ASCII fold guards across n=1, n=2, leading-s/k n>=3, hoisted tail, and anchors.
    let sk_cases = [
        ("s", "s", "\u{017f}"),
        ("k", "k", "\u{212a}"),
        ("as", "as", "a\u{017f}"),
        ("sa", "sa", "\u{017f}a"),
        ("ak", "ak", "a\u{212a}"),
        ("ka", "ka", "\u{212a}a"),
        ("sab", "sab", "\u{017f}ab"),
        ("kab", "kab", "\u{212a}ab"),
    ];
    for c in sk_cases {
        let mut ls = Vec::new();
        for p in [0, 18, 36, 70] {
            ls.push(repeat_str(p, "x", c.1));
            ls.push(repeat_str(p, "x", c.2));
            ls.push(repeat_str(p, "x", "é"));
        }
        let rs = rank_lines(Case::Smart, c.0, &ls, 0, false);
        assert!(rs.len() == 8);
        for r in &rs {
            assert!((r.0 % 3) != 2);
            assert!(score_of(c.0, &ls[r.0]) == Some(r.1));
        }
        let rc = rank_lines(Case::Sensitive, c.0, &ls, 0, false);
        assert!(rc.len() == 4);
        let mut m_rc = M::new(Case::Sensitive);
        for r in rc {
            assert!((r.0 % 3) == 0);
            assert!(m_rc.score_only(c.0, &ls[r.0]) == Some(r.1));
        }
    }
    let tail_sk = [
        repeat_str(20, "x", "abss"),
        repeat_str(20, "x", "ab\u{017f}s"),
        repeat_str(40, "x", "abss"),
        repeat_str(40, "x", "ab\u{017f}s"),
        repeat_str(40, "x", "ssab"),
        repeat_str(40, "x", "\u{017f}sab"),
    ];
    let rt = rank_lines(Case::Smart, "abss", &tail_sk, 0, false);
    assert!(rt.len() == 4);
    for r in rt {
        assert!(score_of("abss", &tail_sk[r.0]) == Some(r.1));
    }
    let sk_lines = [
        "\u{017f}rc/main.blood",
        "src/0123456789/foo\u{212a}",
        "src/0123456789/bar",
    ];
    assert!(order("^src/", &sk_lines).len() == 3);
    assert!(order("k$", &sk_lines) == [1]);
    assert!(order("'fook", &sk_lines) == [1]);
    assert!(
        order(
            "k$",
            &["\u{212A}", "a\u{212A}", "x", "0123456789abcdef\u{212A}"]
        )
        .len()
            == 3
    );
    assert!(
        order(
            "s$",
            &["\u{017F}", "a\u{017F}", "café", "0123456789abcdef\u{017F}"]
        )
        .len()
            == 3
    );
    assert!(order("ka$", &["\u{212A}a", "ka", "xa"]).len() == 2);
    assert!(
        order(
            "ks$",
            &["\u{212A}s", "k\u{017F}", "\u{212A}\u{017F}", "ks", "kx"]
        )
        .len()
            == 4
    );
    assert!(order("^s", &["\u{017F}rc", "src", "xrc"]).len() == 2);
    assert!(order("^k$", &["\u{212A}", "k", "kk"]).len() == 2);
    assert!(
        order(
            "'test",
            &[
                "0123456789abc_te\u{017F}t",
                "0123456789abc_café_test",
                "0123456789abc_none"
            ]
        )
        .len()
            == 2
    );
    assert!(
        order(
            "'test'",
            &[
                "0123456789abc/étest",
                "0123456789abc/test",
                "0123456789abc/testx"
            ]
        ) == [1]
    );
    // A term that is longer than the line, unless a character folds to fewer bytes.
    let k = |n: usize| "k".repeat(n);
    let lines = [k(1023), format!("é{}", k(1021)), k(1024)];
    assert_eq!(order(format!("^{}", k(1024)), &lines), [2]);
    let ranked = rank_lines(Case::Smart, format!("!^{}", k(1024)), &lines, 0, false);
    assert_eq!(ranked, [(0, 0), (1, 0)]);
    let one = |query: &str, line: &str| !order(query, &[line]).is_empty();
    assert!(one("^k", "\u{212a}") && !one("^kk", "\u{212a}") && !one("^kkkk", "\u{212a}"));
    assert!(order("^k", &["\u{212a}"]) == [0]);
    assert!(order("^kk", &["\u{212a}"]).is_empty());
    assert!(rank_lines(Case::Insensitive, "^\u{212a}", &["k"], 0, false).len() == 1);
    // Folded non-ASCII ceil(n/3) min-len reject and edge-only anchored s/k inspection.
    let long_eq = repeat_str(8192, "é", "$");
    let mut eq_lines = vec!["a".to_string(); 200];
    eq_lines.push("É".repeat(8192));
    let req = rank_lines(Case::Insensitive, long_eq, &eq_lines, 0, false);
    assert!(req.len() == 1);
    assert!(req[0].0 == 200);
    assert!(
        rank_lines(
            Case::Insensitive,
            "\u{212a}\u{212a}\u{212a}$",
            &["kk", "kkk", "xxkkk"],
            0,
            false
        )
        .len()
            == 2
    );
    let pa = repeat_str(4096, "a", "");
    let pl = [
        format!("src{}é", pa),
        format!("\u{017f}rc{}", pa),
        format!("x{}", pa),
    ];
    let sl = [
        format!("é{}src", pa),
        format!("{}\u{017f}rc", pa),
        format!("{}x", pa),
    ];
    let wl = [
        "\u{017f}rc".to_string(),
        format!("src{}", pa),
        "SRC".to_string(),
    ];
    assert!(rank_lines(Case::Smart, "^src", &pl, 0, false).len() == 2);
    assert!(rank_lines(Case::Smart, "src$", &sl, 0, false).len() == 2);
    assert!(rank_lines(Case::Insensitive, "^src$", &wl, 0, false).len() == 2);
    // ASCII prefix must not poison ascii_state for a later fuzzy s/k term.
    let rmz = rank_lines(
        Case::Insensitive,
        "^src z",
        &[format!("src{}\u{017f}", pa), format!("src{}z", pa)],
        0,
        false,
    );
    assert!(rmz.len() == 1);
    assert!(rmz[0].0 == 1);
    let rmk = rank_lines(
        Case::Insensitive,
        "^src_ k",
        &[format!("src_{}\u{212a}", pa), format!("src_{}z", pa)],
        0,
        false,
    );
    assert!(rmk.len() == 1);
    assert!(rmk[0].0 == 0);
    assert!(slot_span("src", &pl[0], true, Anchor::Prefix) == Some((0, 3)));
    assert!(slot_span("src", &pl[1], true, Anchor::Prefix) == Some((0, 4)));
    assert!(slot_span("src", &pl[2], true, Anchor::Prefix).is_none());
    assert!(slot_span("src", &sl[0], true, Anchor::Suffix).is_some());
    assert!(slot_span("src", &sl[1], true, Anchor::Suffix).is_some());
    assert!(slot_span("src", &sl[2], true, Anchor::Suffix).is_none());
    assert!(slot_span("k", format!("\u{212a}{}", pa), true, Anchor::Prefix) == Some((0, 3)));
    assert!(slot_score("src", &wl[1], true, Anchor::Whole).is_none());
    assert!(slot_score("src", &wl[0], true, Anchor::Whole).is_some());
}

#[test]
fn rank_lines_trims_unicode_whitespace_on_anchored_edges_like_fzf() {
    // Issue #3051 repro: ^, $, ^...$, and negated !^ / !$.
    let fruit = ["apple", "  apple", "apple  ", "pineapple", "fig"];
    assert!(order("^apple", &fruit) == [0, 1, 2]);
    assert!(order("apple$", &fruit) == [0, 2, 1, 3]);
    assert!(order("^apple$", &fruit) == [0, 1, 2]);
    assert!(order("!^apple", &fruit) == [4, 3]);
    assert!(order("!apple$", &fruit) == [4]);
    assert!(order("!^apple$", &fruit) == [4, 3]);
    // Trimmed ^ and ^...$ score with BONUS_FIRST at offset 0; ties break on raw line length.
    let tied = [" foo  ", "foo", " foo "];
    let rt = rank_lines(Case::Smart, "^foo$", &tied, 0, false);
    assert!(rt.len() == 3);
    assert!(rt[0].0 == 1 && rt[1].0 == 2 && rt[2].0 == 0);
    assert!(rt[0].1 == rt[1].1 && rt[1].1 == rt[2].1);
    let rp = rank_lines(Case::Smart, "^foo", &["  foo", "foo"], 0, false);
    assert!(rp.len() == 2 && rp[0].0 == 1 && rp[1].0 == 0);
    assert!(rp[0].1 == rp[1].1);
    // ASCII and Unicode White_Space scalars are trimmed; non-White_Space (U+001C, U+FEFF) are not.
    let ws_lines = [
        " foo ",
        "\tfoo\t",
        "\u{000b}foo\u{000c}",
        "\rfoo\n",
        "\u{00a0}foo\u{00a0}",
        "\u{2003}foo\u{3000}",
        "\u{001c}foo",
        "\u{feff}foo",
        "foo\u{001c}",
        "foo\u{feff}",
    ];
    assert!(order("^foo", &ws_lines).len() == 8);
    assert!(order("foo$", &ws_lines).len() == 8);
    assert!(order("^foo$", &ws_lines).len() == 6);
    assert!(order("!^foo$", &ws_lines).len() == 4);
    // Leading/trailing whitespace in the term itself disables trimming on that edge only.
    let pad = [" foo ", "  foo", "foo ", "foo  ", " foo  ", "foo"];
    assert!(order("^\\ foo", &pad) == [0, 4]);
    assert!(order("^\\ foo$", &pad) == [0, 4]);
    assert!(order("foo\\ $", &pad) == [2, 0]);
    assert!(order("^foo\\ $", &pad) == [2, 0]);
    assert!(order("^\\ $", &["", " ", "  ", "\t"]) == [1]);
    assert!(order("^\u{00a0}foo", &["\u{00a0}foo", " \u{00a0}foo", "foo"]) == [0]);
    assert!(order("foo\u{00a0}$", &["foo\u{00a0}", "foo\u{00a0} ", "foo"]) == [0]);
    // Empty and all-whitespace lines.
    let blanks = ["", " ", "   ", "\t\u{00a0}"];
    assert!(order("^foo", &blanks).is_empty());
    assert!(order("foo$", &blanks).is_empty());
    assert!(order("^foo$", &blanks).is_empty());
    assert!(order("!^foo", &blanks) == [0, 1, 2, 3]);
    assert!(order("!foo$", &blanks) == [0, 1, 2, 3]);
    assert!(order("!^foo$", &blanks) == [0, 1, 2, 3]);
    // Multi-term AND queries, non-ASCII needles, and cross-width s/k folds.
    let code = [
        "    fn run() {",
        "\tfn skip() {  ",
        "  let x = 1  ",
        "fn run() { //",
    ];
    assert!(order("^fn {$", &code) == [0, 1]);
    assert!(order("^fn {$ !skip", &code) == [0]);
    assert!(order("^fn !{$", &code) == [3]);
    let uni = [
        "\u{00a0}\u{212a}\u{00a0}",
        "  \u{017f}rc  ",
        "\tÉa\u{3000}",
        "  x  ",
    ];
    assert!(order("^k$", &uni) == [0]);
    assert!(order("^s", &uni) == [1]);
    assert!(order("k$", &uni) == [0]);
    assert!(order("^éa$", &uni) == [2]);
    assert!(order("^é", &uni) == [2]);
    assert!(order("éa$", &uni) == [2]);
    // Whole with trimmed non-ASCII whitespace: ASCII body (sub.len == tlen == 3) and wider
    // folded body (sub.len == 4 != 3), plus equal-byte-length non-ASCII body ("\u{017f}a", 3B)
    // followed by a fuzzy s term so ascii_state stays accurate across both branches.
    assert!(
        order(
            "^src$ s",
            &["\u{00a0}src\u{00a0}", "\u{00a0}\u{017f}rc\u{00a0}", "x"]
        ) == [0, 1]
    );
    assert!(
        order(
            "!^sxx$ s",
            &["\u{00a0}sxx\u{00a0}", "\u{00a0}\u{017f}a\u{00a0}", "abc"]
        ) == [1]
    );
    // Invalid UTF-8 and truncated multi-byte boundaries stop trimming instead of being skipped.
    let trimmed = |line: &'static [u8], kind: Kind| {
        let (from, to) = Term::new(kind, false, "foo", Case::Smart).window(line);
        &line[from..to]
    };
    assert_eq!(trimmed(b" \xfffoo", Kind::Prefix), b"\xfffoo");
    assert_eq!(trimmed(b"foo\xff ", Kind::Suffix), b"foo\xff");
    assert_eq!(
        trimmed(b"foo\xc2\xa0\x80", Kind::Suffix),
        b"foo\xc2\xa0\x80"
    );
    assert_eq!(
        trimmed(b"\x80\xc2\xa0foo", Kind::Prefix),
        b"\x80\xc2\xa0foo"
    );
    assert_eq!(trimmed(b" \xc2\xa0foo\xc2\xa0 ", Kind::Whole), b"foo");
    assert_eq!(space_at(b"\xc2", 0), 0);
    assert_eq!(space_before(b"foo\xc2", 4), 0);
    // Single-term fast path matches rank_one and ref_rank_lines identically (indices and scores).
    let parity_lines = [
        "",
        "   ",
        "  src  ",
        "\u{00a0}\u{017f}rc\t",
        "src",
        " src",
        "src ",
    ];
    let parity_qs = [
        "^src", "src$", "^src$", "^\\ src", "src\\ $", "^\\ src$", "^s", "c$",
    ];
    for q in parity_qs {
        let want = ref_rank_lines(Case::Smart, q, &parity_lines, 0, false);
        assert_eq!(
            rank_lines(Case::Smart, q, &parity_lines, 0, false),
            want,
            "{q}"
        );
    }
    // Direct Anchor helpers remain exact (untrimmed).
    assert!(slot_score("foo", " foo", true, Anchor::Prefix).is_none());
    assert!(slot_score("foo", "foo ", true, Anchor::Suffix).is_none());
    assert!(slot_score("foo", " foo ", true, Anchor::Whole).is_none());
    assert!(slot_span("foo", " foo", true, Anchor::Prefix).is_none());
    assert!(anchored("foo", " foo", Case::Smart, Anchor::Prefix).is_none());
}

#[test]
fn term_order_by_tier_and_rank_lines_stay_linear_and_stable_across_20k_terms() {
    let query = vec!["a"; 10_000].join(" ") + &" ^b".repeat(10_000);
    assert_eq!(
        Query::parse(&query, false, Case::Smart).groups.len(),
        20_000
    );
    let rank = |lines: &[&str]| rank_lines(Case::Smart, &query, lines, 0, false);
    assert!(rank(&[]).is_empty());
    let ranked = rank(&["ba"]);
    assert!(ranked.len() == 1 && ranked[0].0 == 0);
    assert!(rank(&["ab"]).is_empty());
}
