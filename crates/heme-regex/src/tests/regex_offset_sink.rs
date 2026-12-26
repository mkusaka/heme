//! Tests for `Matcher.find_bytes_at`, `Matcher.is_match_bytes_at`, `Matcher.find_all_bytes_into`,
//! `Matcher.find_bytes_at_scratch`, `Matcher.find_all_bytes_into_scratch`, and `Scratch`.
use super::*;
use crate::*;

pub(crate) fn os_span_eq(got: Option<Span>, lo: usize, hi: usize) -> bool {
    (if let Some(Span { lo: a, hi: b }) = got
        && a == lo
        && b == hi
    {
        true
    } else {
        false
    })
}

pub(crate) fn os_spans_eq(a: &[Span], b: &[Span]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        let x = a[i];
        let y = b[i];
        if x.lo != y.lo || x.hi != y.hi {
            return false;
        }
    }
    true
}

pub(crate) fn os_assert_is_match_parity(m: &Matcher, hay: &[u8]) {
    let mut from: usize = 0;
    while from <= hay.len() + 2 {
        let found: Option<Span> = m.find_bytes_at(hay, from);
        assert_eq!(m.is_match_bytes_at(hay, from), found.is_some());
        from += 1;
    }
}

#[test]
fn find_bytes_at_and_is_match_bytes_at_preserve_start_end_anchors_across_offsets() {
    let m_hat = Matcher::compile("^foo", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_hat.find_bytes_at("foofoo".as_bytes(), 0),
        0,
        3
    ));
    assert!(m_hat.is_match_bytes_at("foofoo".as_bytes(), 0));
    assert!(m_hat.find_bytes_at("foofoo".as_bytes(), 1).is_none());
    assert!(m_hat.find_bytes_at("foofoo".as_bytes(), 3).is_none());
    assert!(m_hat.find_bytes_at("foofoo".as_bytes(), 6).is_none());
    assert!(m_hat.find_bytes_at("foofoo".as_bytes(), 7).is_none());
    assert!(m_hat.find_bytes_at("xfoo".as_bytes(), 1).is_none());
    os_assert_is_match_parity(&m_hat, "foofoo".as_bytes());
    let m_bare_hat = Matcher::compile("^", CompileOptions::default()).unwrap();
    assert!(os_span_eq(m_bare_hat.find_bytes_at("".as_bytes(), 0), 0, 0));
    assert!(m_bare_hat.find_bytes_at("".as_bytes(), 1).is_none());
    assert!(os_span_eq(
        m_bare_hat.find_bytes_at("abc".as_bytes(), 0),
        0,
        0
    ));
    assert!(m_bare_hat.find_bytes_at("abc".as_bytes(), 1).is_none());
    assert!(m_bare_hat.find_bytes_at("abc".as_bytes(), 3).is_none());
    assert!(m_bare_hat.find_bytes_at("abc".as_bytes(), 4).is_none());
    os_assert_is_match_parity(&m_bare_hat, "abc".as_bytes());
    let m_dollar = Matcher::compile("foo$", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_dollar.find_bytes_at("foo foo".as_bytes(), 0),
        4,
        7
    ));
    assert!(os_span_eq(
        m_dollar.find_bytes_at("foo foo".as_bytes(), 1),
        4,
        7
    ));
    assert!(os_span_eq(
        m_dollar.find_bytes_at("foo foo".as_bytes(), 4),
        4,
        7
    ));
    assert!(m_dollar.find_bytes_at("foo foo".as_bytes(), 5).is_none());
    assert!(m_dollar.find_bytes_at("foo foo".as_bytes(), 7).is_none());
    assert!(m_dollar.find_bytes_at("foo foo".as_bytes(), 8).is_none());
    os_assert_is_match_parity(&m_dollar, "foo foo".as_bytes());
    let m_bare_dollar = Matcher::compile("$", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_bare_dollar.find_bytes_at("".as_bytes(), 0),
        0,
        0
    ));
    assert!(m_bare_dollar.find_bytes_at("".as_bytes(), 1).is_none());
    assert!(os_span_eq(
        m_bare_dollar.find_bytes_at("abc".as_bytes(), 0),
        3,
        3
    ));
    assert!(os_span_eq(
        m_bare_dollar.find_bytes_at("abc".as_bytes(), 2),
        3,
        3
    ));
    assert!(os_span_eq(
        m_bare_dollar.find_bytes_at("abc".as_bytes(), 3),
        3,
        3
    ));
    assert!(m_bare_dollar.find_bytes_at("abc".as_bytes(), 4).is_none());
    os_assert_is_match_parity(&m_bare_dollar, "abc".as_bytes());
    let m_mix = Matcher::compile("^foo|bar", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_mix.find_bytes_at("foo foo bar".as_bytes(), 0),
        0,
        3
    ));
    assert!(os_span_eq(
        m_mix.find_bytes_at("foo foo bar".as_bytes(), 1),
        8,
        11
    ));
    assert!(os_span_eq(
        m_mix.find_bytes_at("foo foo bar".as_bytes(), 4),
        8,
        11
    ));
    assert!(m_mix.find_bytes_at("foo foo bar".as_bytes(), 9).is_none());
    os_assert_is_match_parity(&m_mix, "foo foo bar".as_bytes());
    let m_ml = Matcher::compile("(?m)^foo", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_ml.find_bytes_at("foo\nfoo".as_bytes(), 0),
        0,
        3
    ));
    assert!(os_span_eq(
        m_ml.find_bytes_at("foo\nfoo".as_bytes(), 1),
        4,
        7
    ));
    assert!(os_span_eq(
        m_ml.find_bytes_at("foo\nfoo".as_bytes(), 4),
        4,
        7
    ));
    assert!(m_ml.find_bytes_at("foo\nfoo".as_bytes(), 5).is_none());
    os_assert_is_match_parity(&m_ml, "foo\nfoo".as_bytes());
}

#[test]
fn find_bytes_at_preserves_word_boundary_context_before_nonzero_offsets() {
    let m_wb_foo = Matcher::compile("\\bfoo", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_wb_foo.find_bytes_at("xfoo foo".as_bytes(), 0),
        5,
        8
    ));
    assert!(os_span_eq(
        m_wb_foo.find_bytes_at("xfoo foo".as_bytes(), 1),
        5,
        8
    ));
    assert!(os_span_eq(
        m_wb_foo.find_bytes_at("xfoo foo".as_bytes(), 5),
        5,
        8
    ));
    assert!(m_wb_foo.find_bytes_at("xfoo foo".as_bytes(), 6).is_none());
    assert!(m_wb_foo.find_bytes_at("xfoo".as_bytes(), 1).is_none());
    assert!(os_span_eq(
        m_wb_foo.find_bytes_at("foobar foo".as_bytes(), 0),
        0,
        3
    ));
    assert!(os_span_eq(
        m_wb_foo.find_bytes_at("foobar foo".as_bytes(), 3),
        7,
        10
    ));
    assert!(os_span_eq(
        m_wb_foo.find_bytes_at("foobar foo".as_bytes(), 7),
        7,
        10
    ));
    os_assert_is_match_parity(&m_wb_foo, "xfoo foo".as_bytes());
    let m_wb_end = Matcher::compile("foo\\b", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_wb_end.find_bytes_at("foobar foo".as_bytes(), 0),
        7,
        10
    ));
    assert!(os_span_eq(
        m_wb_end.find_bytes_at("foobar foo".as_bytes(), 3),
        7,
        10
    ));
    os_assert_is_match_parity(&m_wb_end, "foobar foo".as_bytes());
    let m_wb = Matcher::compile("\\b", CompileOptions::default()).unwrap();
    assert!(os_span_eq(m_wb.find_bytes_at("foo".as_bytes(), 0), 0, 0));
    assert!(os_span_eq(m_wb.find_bytes_at("foo".as_bytes(), 1), 3, 3));
    assert!(os_span_eq(m_wb.find_bytes_at("foo".as_bytes(), 3), 3, 3));
    assert!(m_wb.find_bytes_at("foo".as_bytes(), 4).is_none());
    assert!(m_wb.find_bytes_at("foo ".as_bytes(), 4).is_none());
    assert!(m_wb.find_bytes_at("".as_bytes(), 0).is_none());
    os_assert_is_match_parity(&m_wb, "foo".as_bytes());
    let m_nwb_foo = Matcher::compile("\\Bfoo", CompileOptions::default()).unwrap();
    assert!(os_span_eq(
        m_nwb_foo.find_bytes_at("afoo foo bfoo".as_bytes(), 0),
        1,
        4
    ));
    assert!(os_span_eq(
        m_nwb_foo.find_bytes_at("afoo foo bfoo".as_bytes(), 1),
        1,
        4
    ));
    assert!(os_span_eq(
        m_nwb_foo.find_bytes_at("afoo foo bfoo".as_bytes(), 2),
        10,
        13
    ));
    assert!(os_span_eq(
        m_nwb_foo.find_bytes_at("afoo foo bfoo".as_bytes(), 5),
        10,
        13
    ));
    assert!(os_span_eq(
        m_nwb_foo.find_bytes_at("afoo foo bfoo".as_bytes(), 10),
        10,
        13
    ));
    assert!(
        m_nwb_foo
            .find_bytes_at("afoo foo bfoo".as_bytes(), 11)
            .is_none()
    );
    os_assert_is_match_parity(&m_nwb_foo, "afoo foo bfoo".as_bytes());
    let m_nwb = Matcher::compile("\\B", CompileOptions::default()).unwrap();
    assert!(os_span_eq(m_nwb.find_bytes_at("foo".as_bytes(), 0), 1, 1));
    assert!(os_span_eq(m_nwb.find_bytes_at("foo".as_bytes(), 1), 1, 1));
    assert!(os_span_eq(m_nwb.find_bytes_at("foo".as_bytes(), 2), 2, 2));
    assert!(m_nwb.find_bytes_at("foo".as_bytes(), 3).is_none());
    assert!(os_span_eq(m_nwb.find_bytes_at("café".as_bytes(), 1), 1, 1));
    assert!(os_span_eq(m_nwb.find_bytes_at("café".as_bytes(), 3), 3, 3));
    assert!(m_nwb.find_bytes_at("café".as_bytes(), 5).is_none());
    os_assert_is_match_parity(&m_nwb, "café".as_bytes());
    // Byte-mode (`(?-u)`) treats invalid UTF-8 bytes as non-word boundaries.
    let m_raw = Matcher::from_parsed(
        &parse_runtime("(?s-u)\\bfoo").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(os_span_eq(
        m_raw.find_bytes_at(b"\xfffoo xfoo foo", 0),
        1,
        4
    ));
    assert!(os_span_eq(
        m_raw.find_bytes_at(b"\xfffoo xfoo foo", 1),
        1,
        4
    ));
    assert!(os_span_eq(
        m_raw.find_bytes_at(b"\xfffoo xfoo foo", 4),
        10,
        13
    ));
    assert!(os_span_eq(
        m_raw.find_bytes_at(b"\xfffoo xfoo foo", 6),
        10,
        13
    ));
    assert!(m_raw.find_bytes_at(b"\xfffoo xfoo foo", 14).is_none());
    os_assert_is_match_parity(&m_raw, b"\xfffoo xfoo foo");
}

#[test]
fn find_bytes_at_handles_empty_matches_multi_byte_utf_8_and_all_fast_path_dispatchers() {
    let m_empty = Matcher::compile("", CompileOptions::default()).unwrap();
    assert!(os_span_eq(m_empty.find_bytes_at("ab".as_bytes(), 0), 0, 0));
    assert!(os_span_eq(m_empty.find_bytes_at("ab".as_bytes(), 1), 1, 1));
    assert!(os_span_eq(m_empty.find_bytes_at("ab".as_bytes(), 2), 2, 2));
    assert!(m_empty.find_bytes_at("ab".as_bytes(), 3).is_none());
    assert!(os_span_eq(
        m_empty.find_bytes_at("é漢😀".as_bytes(), 1),
        2,
        2
    ));
    assert!(os_span_eq(
        m_empty.find_bytes_at("é漢😀".as_bytes(), 3),
        5,
        5
    ));
    assert!(os_span_eq(
        m_empty.find_bytes_at("é漢😀".as_bytes(), 6),
        9,
        9
    ));
    assert!(os_span_eq(
        m_empty.find_bytes_at("é漢😀".as_bytes(), 9),
        9,
        9
    ));
    assert!(m_empty.find_bytes_at("é漢😀".as_bytes(), 10).is_none());
    let m_astar = Matcher::compile("a*", CompileOptions::default()).unwrap();
    assert!(os_span_eq(m_astar.find_bytes_at("baa".as_bytes(), 1), 1, 3));
    assert!(os_span_eq(m_astar.find_bytes_at("baa".as_bytes(), 3), 3, 3));
    assert!(m_astar.find_bytes_at("baa".as_bytes(), 4).is_none());
    // Mid-scalar `from` snaps up to next scalar boundary while keeping prior Unicode word context.
    let m_word = Matcher::compile("\\b\\w+\\b", CompileOptions::default()).unwrap();
    assert!(m_word.find_bytes_at("ſervice".as_bytes(), 1).is_none());
    assert!(!m_word.is_match_bytes_at("ſervice".as_bytes(), 1));
    assert!(os_span_eq(
        m_word.find_bytes_at("ſervice ok".as_bytes(), 1),
        9,
        11
    ));
    assert!(os_span_eq(
        m_word.find_bytes_at("😀abc".as_bytes(), 2),
        4,
        7
    ));
    // Exact-lead, fold-lead, skip, Teddy, counted run, lazy Pike.
    os_assert_is_match_parity(
        &Matcher::compile("needle", CompileOptions::default()).unwrap(),
        "xxneedleyy".as_bytes(),
    );
    os_assert_is_match_parity(
        &Matcher::compile("(?i)needle", CompileOptions::default()).unwrap(),
        "xxNeEdLeyy".as_bytes(),
    );
    os_assert_is_match_parity(
        &Matcher::compile("a[0-9]+b", CompileOptions::default()).unwrap(),
        "zz a12b qq a3b".as_bytes(),
    );
    os_assert_is_match_parity(
        &Matcher::compile("alpha|beta|gamma", CompileOptions::default()).unwrap(),
        "xx beta yy gamma".as_bytes(),
    );
    os_assert_is_match_parity(
        &Matcher::compile("a{20}", CompileOptions::default()).unwrap(),
        "xxaaaaaaaaaaaaaaaaaaaayy".as_bytes(),
    );
    os_assert_is_match_parity(
        &Matcher::compile("a+?", CompileOptions::default()).unwrap(),
        "bbaabb".as_bytes(),
    );
}

pub(crate) fn os_warm_find_all_into(m: &Matcher, hay: &[u8], out: &mut Vec<Span>) -> usize {
    heap_budget(0, || {
        out.clear();
        m.find_all_bytes_into(hay, out);
        out.len()
    })
}

pub(crate) fn os_warm_find_all_into_scratch(
    m: &Matcher,
    hay: &[u8],
    sc: &mut Scratch,
    out: &mut Vec<Span>,
) -> usize {
    heap_budget(0, || {
        out.clear();
        m.find_all_bytes_into_scratch(hay, sc, out);
        out.len()
    })
}

pub(crate) fn os_warm_find_at_scratch(
    m: &Matcher,
    hay: &[u8],
    from: usize,
    sc: &mut Scratch,
) -> bool {
    heap_budget(0, || m.find_bytes_at_scratch(hay, from, sc).is_some())
}

#[test]
fn find_all_bytes_into_matches_find_all_bytes_appends_and_allocates_zero_on_warm_reuse() {
    let pats: [String; 8] = [
        "foo".to_string(),
        "(?i)foo".to_string(),
        "[a-z]+[0-9]+".to_string(),
        "\\bfoo\\b".to_string(),
        "alpha|beta|gamma".to_string(),
        "(?m)^foo".to_string(),
        "a*?".to_string(),
        String::new(),
    ];
    let hays: [String; 4] = [
        String::new(),
        "foo xfoo foo bar1 baz22".to_string(),
        "foo\nbar\nfoo".to_string(),
        "alpha é beta".to_string(),
    ];
    let mut sink: Vec<Span> = Vec::new();
    let mut sc = Scratch::new();
    for pi in 0..8 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for hi in 0..4 {
            let want = find_all_bytes(&m, hays[hi].as_bytes());
            sink.clear();
            m.find_all_bytes_into(hays[hi].as_bytes(), &mut sink);
            assert!(os_spans_eq(&sink, &want));
            sink.clear();
            m.find_all_bytes_into_scratch(hays[hi].as_bytes(), &mut sc, &mut sink);
            assert!(os_spans_eq(&sink, &want));
        }
    }
    // Appends without clearing until caller calls `clear()`.
    let m_lit = Matcher::compile("ab", CompileOptions::default()).unwrap();
    let mut acc: Vec<Span> = Vec::new();
    m_lit.find_all_bytes_into("abab".as_bytes(), &mut acc);
    m_lit.find_all_bytes_into("xab".as_bytes(), &mut acc);
    assert!(acc.len() == 3 && acc[2].lo == 1 && acc[2].hi == 3);
    // Warm flat-DFA and exact-lead calls run with zero heap allocations.
    let m_dfa = Matcher::compile("[a-z]+[0-9]+", CompileOptions::default()).unwrap();
    let m_wb = Matcher::compile("\\bfoo\\b", CompileOptions::default()).unwrap();
    let mut warm: Vec<Span> = Vec::new();
    let line = "a1 b22 c333 d4444 e55555".to_string();
    m_dfa.find_all_bytes_into(line.as_bytes(), &mut warm);
    assert_eq!(warm.len(), 5);
    assert_eq!(
        os_warm_find_all_into(&m_dfa, "x9 y88 z777".as_bytes(), &mut warm),
        3
    );
    assert_eq!(
        os_warm_find_all_into(&m_dfa, "no matches here".as_bytes(), &mut warm),
        0
    );
    assert_eq!(
        os_warm_find_all_into(&m_wb, "foo xfoo foo".as_bytes(), &mut warm),
        2
    );
    assert_eq!(
        os_warm_find_all_into(&m_lit, "ab ab ab".as_bytes(), &mut warm),
        3
    );
    // Warm Pike-routed calls (multiline, lazy, Unicode `\B` on non-ASCII) run with zero heap allocs via Scratch.
    let m_ml = Matcher::compile("(?m)^foo", CompileOptions::default()).unwrap();
    let mut sc_ml = m_ml.scratch();
    m_ml.find_all_bytes_into_scratch("foo\nfoo\nfoo".as_bytes(), &mut sc_ml, &mut warm);
    assert_eq!(
        os_warm_find_all_into_scratch(&m_ml, "foo\nbar\nfoo".as_bytes(), &mut sc_ml, &mut warm),
        2
    );
    assert!(os_warm_find_at_scratch(
        &m_ml,
        "foo\nbar\nfoo".as_bytes(),
        1,
        &mut sc_ml
    ));
    assert!(!os_warm_find_at_scratch(
        &m_ml,
        "foo\nbar\nfoo".as_bytes(),
        9,
        &mut sc_ml
    ));
    let m_lazy = Matcher::compile("a+?", CompileOptions::default()).unwrap();
    let mut sc_lazy = m_lazy.scratch();
    m_lazy.find_all_bytes_into_scratch("aaaa".as_bytes(), &mut sc_lazy, &mut warm);
    assert_eq!(
        os_warm_find_all_into_scratch(&m_lazy, "baab".as_bytes(), &mut sc_lazy, &mut warm),
        2
    );
    let m_nwb = Matcher::compile("\\B", CompileOptions::default()).unwrap();
    let mut sc_nwb = m_nwb.scratch();
    m_nwb.find_all_bytes_into_scratch("café".as_bytes(), &mut sc_nwb, &mut warm);
    assert_eq!(
        os_warm_find_all_into_scratch(&m_nwb, "café".as_bytes(), &mut sc_nwb, &mut warm),
        3
    );
}
