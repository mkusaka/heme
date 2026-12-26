//! Regression tests for bounded character-class range accumulation, eager distinct-atom
//! enforcement during parsing, and the runtime pattern-length cap on `compile_pcre_with`.
use super::*;
use crate::*;

pub(crate) fn pb_distinct_scalars(n: usize) -> String {
    let mut out = String::new();
    // U+0100..U+D7FF gives 55,040 valid non-ASCII, non-metacharacter, non-surrogate scalars.
    for i in 0..n {
        out.push(char::from_u32((0x0100 + i) as u32).unwrap());
    }
    out
}

pub(crate) fn pb_repeat_class(unit: &str, n: usize) -> String {
    format!("[{}]", repeat_str(unit, n))
}

pub(crate) fn pb_comment_pat(total_len: usize) -> String {
    // `(?#` (3 bytes) + body + `)a` (2 bytes) = total_len bytes.
    format!("(?#{})a", repeat_str("a", total_len - 5))
}

pub(crate) fn pb_parse_eq(a: &str, b: &str) -> Result<bool, Refused> {
    let pa = parse_runtime(a)?;
    let pb = parse_runtime(b)?;
    if pa.sets.len() != 1 || pb.sets.len() != 1 {
        return Ok(false);
    }
    Ok(pat_set_eq(&pa.sets[0], &pb.sets[0]))
}

pub(crate) fn pb_check_match_parity(m1: &Matcher, m2: &Matcher) {
    let samples: &[String] = &[
        "a".to_string(),
        "Z".to_string(),
        "0".to_string(),
        "_".to_string(),
        "-".to_string(),
        " ".to_string(),
        "\n".to_string(),
        "\r".to_string(),
        "!".to_string(),
        ".".to_string(),
        "&".to_string(),
        "~".to_string(),
        "é".to_string(),
        "É".to_string(),
        "ſ".to_string(),
        "K".to_string(),
        "丁".to_string(),
        "٠".to_string(),
        "—".to_string(),
        "😀".to_string(),
        "́".to_string(),
    ];
    for s in samples {
        assert_eq!(m1.matches(s), m2.matches(s));
        assert_eq!(is_match(m1, s), is_match(m2, s));
    }
    assert_eq!(is_match_bytes(m1, b"\xff"), is_match_bytes(m2, b"\xff"));
    assert_eq!(is_match_bytes(m1, b"a\xff"), is_match_bytes(m2, b"a\xff"));
}

pub(crate) fn pb_check_pcre_parity(m1: &PcreMatcher, m2: &PcreMatcher) {
    let samples: &[String] = &[
        "a".to_string(),
        "Z".to_string(),
        "0".to_string(),
        "_".to_string(),
        "-".to_string(),
        " ".to_string(),
        "\n".to_string(),
        "!".to_string(),
        "é".to_string(),
        "丁".to_string(),
        "٠".to_string(),
        "—".to_string(),
        "😀".to_string(),
        "́".to_string(),
    ];
    for s in samples {
        assert_eq!(m1.is_match(s.as_bytes()), m2.is_match(s.as_bytes()));
    }
    assert_eq!(m1.is_match(b"\xff"), m2.is_match(b"\xff"));
}

#[test]
fn repeated_w_class_stays_bounded_in_allocations_and_matches_w() {
    let one_pat = "[\\w]".to_string();
    let many_pat = pb_repeat_class("\\w", 2048);
    // Warm any process-wide UCD state outside the measured window.
    let warm = parse_runtime(&one_pat).unwrap();
    let word_ranges = warm.sets[0].ranges.len();
    assert!(word_ranges > 0 && word_ranges < 2048);
    let a0 = heap_allocs();
    let b0 = heap_bytes();
    let p1 = parse_runtime(&one_pat).unwrap();
    let a_one = heap_allocs() - a0;
    let b_one = heap_bytes() - b0;
    let a1 = heap_allocs();
    let b1 = heap_bytes();
    let pn = parse_runtime(&many_pat).unwrap();
    let a_many = heap_allocs() - a1;
    let b_many = heap_bytes() - b1;
    assert!(p1.sets.len() == 1 && pn.sets.len() == 1);
    assert!(pat_set_eq(&p1.sets[0], &pn.sets[0]));
    assert_eq!(pn.sets[0].ranges.len(), word_ranges);
    // Repeated `\w` must not amplify allocations or heap bytes with repetition count
    // (before the fix, N=2048 allocated >100 MiB of transient `Chars` buffers and >2000 allocs).
    assert!(b_many <= b_one + 65_536);
    assert!(a_many <= a_one + 16);
    // Same parity and bounded allocation on the PCRE compile path.
    let _pw = compile_pcre(&one_pat).unwrap();
    let pa0 = heap_allocs();
    let pb0 = heap_bytes();
    let pm1 = compile_pcre(&one_pat).unwrap();
    let pa_one = heap_allocs() - pa0;
    let pb_one = heap_bytes() - pb0;
    let pa1 = heap_allocs();
    let pb1 = heap_bytes();
    let pmn = compile_pcre(&many_pat).unwrap();
    let pa_many = heap_allocs() - pa1;
    let pb_many = heap_bytes() - pb1;
    assert!(pa_many <= pa_one + 16);
    assert!(pb_many <= pb_one + 65_536);
    pb_check_pcre_parity(&pm1, &pmn);
    let m1 = Matcher::compile(
        &one_pat,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mn = Matcher::compile(
        &many_pat,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    pb_check_match_parity(&m1, &mn);
}

#[test]
fn repeated_large_non_shorthand_classes_nested_classes_negation_and_set_ops_stay_exact() {
    assert!(pb_parse_eq(&pb_repeat_class("\\W", 128), "[\\W]").unwrap());
    assert!(pb_parse_eq(&pb_repeat_class("\\d", 128), "[\\d]").unwrap());
    assert!(pb_parse_eq(&pb_repeat_class("\\s", 128), "[\\s]").unwrap());
    assert!(pb_parse_eq(&pb_repeat_class("\\w\\W", 64), "[\\w\\W]").unwrap());
    assert!(pb_parse_eq(&pb_repeat_class("\\p{L}", 64), "[\\p{L}]").unwrap());
    assert!(pb_parse_eq(&pb_repeat_class("[\\w]", 64), "[\\w]").unwrap());
    assert!(pb_parse_eq(&format!("[^{}]", repeat_str("\\w", 128)), "[^\\w]").unwrap());
    assert!(
        pb_parse_eq(
            &format!("(?-u){}", pb_repeat_class("\\w", 128)),
            "(?-u)[\\w]"
        )
        .unwrap()
    );
    assert!(pb_parse_eq(&pb_repeat_class("-", 1024), "[-]").unwrap());
    assert!(
        pb_parse_eq(
            &format!(
                "[{}&&[a-z{}]]",
                repeat_str("\\w", 64),
                repeat_str("\\d", 64)
            ),
            "[\\w&&[a-z\\d]]"
        )
        .unwrap()
    );
    assert!(
        pb_parse_eq(
            &format!("[{}--[{}]]", repeat_str("\\w", 64), repeat_str("\\d", 64)),
            "[\\w--\\d]"
        )
        .unwrap()
    );
    assert!(
        pb_parse_eq(
            &format!("[{}~~[{}a!]]", repeat_str("\\w", 64), repeat_str("\\d", 64)),
            "[\\w~~[\\da!]]"
        )
        .unwrap()
    );
    // Non-shorthand repetition `[\\w]` nested 256 times must still coalesce without duplicating cur.
    let nested_one = "[\\w]".to_string();
    let nested_many = pb_repeat_class("[\\w]", 256);
    let _nw = parse_runtime(&nested_one).unwrap();
    let nb0 = heap_bytes();
    let np = parse_runtime(&nested_many).unwrap();
    let nb_many = heap_bytes() - nb0;
    assert_eq!(np.sets.len(), 1);
    // Before the fix, 256 copies of 796 ranges also expanded `cur` + sort `Vec` (~38 MiB total).
    // With incremental merging, only the per-item cached `pat_word` clones (~3.1 MiB) happen.
    assert!(nb_many < 6_000_000);
    // `\w\W` collapses to a single full-scalar range.
    let all_w = parse_runtime(&pb_repeat_class("\\w\\W", 64)).unwrap();
    assert_eq!(all_w.sets[0].ranges.len(), 1);
    // Invalid range after repeated shorthand stays refused in default dialect (including under
    // `(?x)` with an intervening comment), `--` set diff still triggers, and PCRE2 reads `-` literally.
    let bad_range = match (|| {
        let _ = parse_runtime("[\\w\\w-a]")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(bad_range);
    let bad_range_x = match (|| {
        let _ = parse_runtime("(?x)[\\w\\w # gap\n -a]")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(bad_range_x);
    assert!(pb_parse_eq("[\\w\\w--a]", "[\\w--a]").unwrap());
    let pcre_dash = compile_pcre("[\\w\\w-a]").unwrap();
    assert!(
        pcre_dash.is_match("-".as_bytes())
            && pcre_dash.is_match("a".as_bytes())
            && pcre_dash.is_match("é".as_bytes())
            && !pcre_dash.is_match("!".as_bytes())
    );
    // Disjoint-scalar class exceeding `PAT_ACC_COMPACT_MIN` compacts cleanly and stays exact.
    let mut odd_a = "[".to_string();
    let mut odd_b = "[".to_string();
    for i in 0..400 {
        let cp = (0x0100 + i * 2) as u32;
        odd_a.push(char::from_u32(cp).unwrap());
        odd_a.push(char::from_u32(cp).unwrap());
        odd_b.push(char::from_u32(cp).unwrap());
    }
    odd_a.push_str("]");
    odd_b.push_str("]");
    assert!(pb_parse_eq(&odd_a, &odd_b).unwrap());
    let p_odd = parse_runtime(&odd_a).unwrap();
    assert_eq!(p_odd.sets[0].ranges.len(), 400);
    // Also exercise `ClassAcc` with interleaved non-adjacent scalars forcing a merge after `merged`
    // is already populated, plus `pat_ranges_subset` boundary cases.
    let mut mix_a = "[".to_string();
    for i in 0..400 {
        mix_a.push(char::from_u32((0x0100 + i * 2) as u32).unwrap());
    }
    for i in 0..400 {
        mix_a.push(char::from_u32((0x0100 + (399 - i) * 2) as u32).unwrap());
    }
    mix_a.push_str("]");
    assert!(pb_parse_eq(&mix_a, &odd_b).unwrap());
    assert!(pat_ranges_subset(
        &p_odd.sets[0].ranges[..],
        &p_odd.sets[0].ranges[..]
    ));
    assert!(!pat_ranges_subset(
        &p_odd.sets[0].ranges[..],
        &pat_one(0x0101).ranges[..]
    ));
    // Parity across negation, nesting, and set operations.
    let pairs: &[(String, String)] = &[
        (
            format!("[^{}]", repeat_str("\\w", 64)),
            "[^\\w]".to_string(),
        ),
        (
            format!("[[{}][{}]]", repeat_str("\\w", 32), repeat_str("\\d", 32)),
            "[\\w\\d]".to_string(),
        ),
        (
            format!("[{}--[{}]]", repeat_str("\\w", 32), repeat_str("\\d", 32)),
            "[\\w--\\d]".to_string(),
        ),
        (
            format!("[{}&&[a-z0-9_]]", repeat_str("\\w", 32)),
            "[\\w&&[a-z0-9_]]".to_string(),
        ),
        (
            format!("[{}~~[a-z!]]", repeat_str("\\w", 32)),
            "[\\w~~[a-z!]]".to_string(),
        ),
    ];
    let opts = CompileOptions {
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    for pair in pairs {
        let (a, b) = pair;
        pb_check_match_parity(
            &Matcher::compile(a, opts).unwrap(),
            &Matcher::compile(b, opts).unwrap(),
        );
    }
    // POSIX ERE UCP bracket class reuses `pat_push_set` and stays exact.
    let posix_opts = CompileOptions {
        budget: BudgetMode::Runtime,
        ucp: true,
        dialect: Dialect::PosixEre,
        ..CompileOptions::default()
    };
    let pm1 = Matcher::compile("[[:alpha:]]", posix_opts).unwrap();
    let pm2 = Matcher::compile(&pb_repeat_class("[:alpha:]", 64), posix_opts).unwrap();
    pb_check_match_parity(&pm1, &pm2);
}

#[test]
fn distinct_atom_cap_is_enforced_eagerly_during_parsing_without_breaking_the_exact_cap() {
    // ConstBounded: 512 distinct atoms plus a repeated atom succeeds; 513th fails eagerly.
    let mut c512 = pb_distinct_scalars(PAT_ATOMS);
    c512.push(char::from_u32(0x0100).unwrap());
    let pc = parse_unicode(&c512).unwrap();
    assert_eq!(pc.sets.len(), PAT_ATOMS);
    let c513_tail = pb_distinct_scalars(PAT_ATOMS + 100);
    let mut cp = pat_parser(&c513_tail, true);
    let mut cast = pcre_ast_new();
    let c_refused = match (|| {
        let _ = pat_tree(&mut cp, &empty_unicode(), &mut cast)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 0
                && to == c513_tail.len()
                && why == "a pattern may name at most 512 distinct atoms"
        }
    };
    assert!(c_refused && cp.sets.len() == PAT_ATOMS && cp.at < c513_tail.len());
    // Runtime: 16,384 distinct atoms plus a repeated atom succeeds.
    let r_cap = PAT_RUNTIME_ATOMS;
    assert_eq!(r_cap, 16_384);
    let mut r_ok = pb_distinct_scalars(r_cap);
    r_ok.push(char::from_u32(0x0100).unwrap());
    let pr = parse_runtime(&r_ok).unwrap();
    assert_eq!(pr.sets.len(), r_cap);
    // Runtime: 16,385+ distinct atoms fails inside `pat_tree` right at atom 16,385,
    // before reading trailing atoms or a trailing unclosed `(`.
    let mut r_over = pb_distinct_scalars(r_cap + 4096);
    r_over.push_str("(");
    let mut rp = pat_parser(&r_over, true);
    rp.budget = BudgetMode::Runtime;
    let mut rast = pcre_ast_new();
    let r_refused = match (|| {
        let _ = pat_tree(&mut rp, &empty_unicode(), &mut rast)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 0
                && to == r_over.len()
                && why == "a pattern may name at most 16384 distinct atoms"
        }
    };
    assert!(r_refused && rp.sets.len() == r_cap && rp.at < r_over.len());
    // `parse_runtime` surfaces the same eager refusal instead of reaching the trailing `(`.
    let pr_refused = match (|| {
        let _ = parse_runtime(&r_over)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 0
                && to == r_over.len()
                && why == "a pattern may name at most 16384 distinct atoms"
        }
    };
    assert!(pr_refused);
}

#[test]
fn compile_pcre_with_enforces_the_1_mib_runtime_pattern_length_cap() {
    let limit = PAT_RUNTIME_BYTES;
    assert_eq!(limit, 1_048_576);
    // Exact 1 MiB comment pattern succeeds.
    let at_cap = pb_comment_pat(limit);
    assert_eq!(at_cap.len(), limit);
    let ok_m = compile_pcre_with(&at_cap, PcreOptions::default()).unwrap();
    assert!(ok_m.is_match("a".as_bytes()) && !ok_m.is_match("b".as_bytes()));
    // 1 byte over 1 MiB fails with the same runtime byte-limit refusal as `parse_runtime`.
    let over_one = pb_comment_pat(limit + 1);
    let r1 = match (|| {
        let _ = compile_pcre_with(&over_one, PcreOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == limit && to == over_one.len() && why == "a pattern may be at most 1048576 bytes"
        }
    };
    assert!(r1);
    // 1.1 MiB comment pattern is refused.
    let over_big = format!("(?#{})a", repeat_str("a", 1_100_000));
    let r_big = match (|| {
        let _ = compile_pcre_with(&over_big, PcreOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == limit && to == over_big.len() && why == "a pattern may be at most 1048576 bytes"
        }
    };
    assert!(r_big);
    // Plain 1 MiB + 1 literal hits the byte cap before the AST node cap.
    let over_lit = repeat_str("a", limit + 1);
    let r_lit = match (|| {
        let _ = compile_pcre_with(&over_lit, PcreOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == limit && to == over_lit.len() && why == "a pattern may be at most 1048576 bytes"
        }
    };
    assert!(r_lit);
    // Refusal span widens cleanly to enclosing UTF-8 scalar boundary when a scalar straddles the cap.
    let utf8_pat = format!("(?#{}é)a", repeat_str("a", limit - 4));
    let r_utf8 = match (|| {
        let _ = compile_pcre_with(&utf8_pat, PcreOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == limit - 1
                && to == utf8_pat.len()
                && &utf8_pat[from..to] == "é)a"
                && why == "a pattern may be at most 1048576 bytes"
        }
    };
    assert!(r_utf8);
}

pub(crate) fn pb_assert_pcre_node_cap_refused(pat: &str) {
    let refused = match (|| {
        let _ = compile_pcre_with(pat, PcreOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => why == "pattern exceeds the 16384 AST node budget",
    };
    assert!(refused);
}

pub(crate) fn pb_assert_pcre_atom_cap_refused(pat: &str, cap: usize) {
    let refused = match (|| {
        let _ = compile_pcre_with(pat, PcreOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 0
                && to == pat.len()
                && why == format!("a pattern may name at most {cap} distinct atoms")
        }
    };
    assert!(refused);
}

pub(crate) fn pb_assert_parse_atom_cap_refused(pat: &str, cap: usize) {
    let refused = match (|| {
        let _ = parse_unicode(pat)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 0
                && to == pat.len()
                && why == format!("a pattern may name at most {cap} distinct atoms")
        }
    };
    assert!(refused);
}

pub(crate) fn pb_assert_dialect_atom_cap_refused(pat: &str, dialect: Dialect, cap: usize) {
    let refused = match (|| {
        let _ = parse_with_dialect(
            pat,
            &empty_unicode(),
            true,
            BudgetMode::ConstBounded,
            Flags {
                icase: false,
                unicode: true,
                dotall: false,
                multiline: false,
                crlf: false,
                extended: false,
                swap_greed: false,
            },
            false,
            false,
            dialect,
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 0
                && to == pat.len()
                && why == format!("a pattern may name at most {cap} distinct atoms")
        }
    };
    assert!(refused);
}

#[test]
fn compile_pcre_with_posix_dialects_and_non_symbol_escapes_enforce_distinct_atom_caps() {
    let r_cap = PAT_RUNTIME_ATOMS;
    // 16,383 distinct scalars plus the enclosing Series is exactly PCRE's 16,384-node budget.
    let ok_p = pb_distinct_scalars(PCRE_MAX_NODES - 1);
    let ok_m = compile_pcre_with(&ok_p, PcreOptions::default()).unwrap();
    assert!(ok_m.is_match(ok_p.as_bytes()));
    // 16,384 distinct atoms fit the atom set, but the enclosing Series is node 16,385.
    let base_p = pb_distinct_scalars(r_cap);
    pb_assert_pcre_node_cap_refused(&base_p);
    // A repeated scalar is still a new AST node and is refused at the node cap.
    let mut dup_p = base_p.clone();
    dup_p.push(char::from_u32(0x0100).unwrap());
    pb_assert_pcre_node_cap_refused(&dup_p);
    // The 16,385th distinct atom fails inside pat_set before pat_checked_part.
    let mut over_p = base_p.clone();
    over_p.push(char::from_u32((0x0100 + r_cap) as u32).unwrap());
    pb_assert_pcre_atom_cap_refused(&over_p, r_cap);
    // PCRE sites that call pat_set directly (not via pat_symbol) hit the same cap.
    let mut b_p = base_p.clone();
    b_p.push_str("\\b");
    pb_assert_pcre_atom_cap_refused(&b_p, r_cap);
    let mut nb_p = base_p.clone();
    nb_p.push_str("\\B");
    pb_assert_pcre_atom_cap_refused(&nb_p, r_cap);
    let mut oct_p = base_p.clone();
    oct_p.push_str("\\01");
    pb_assert_pcre_atom_cap_refused(&oct_p, r_cap);
    let mut r_p = base_p.clone();
    r_p.push_str("\\R");
    pb_assert_pcre_atom_cap_refused(&r_p, r_cap);
    let mut r_two = pb_distinct_scalars(r_cap - 1);
    r_two.push_str("\\R");
    pb_assert_pcre_atom_cap_refused(&r_two, r_cap);
    let mut r_three = pb_distinct_scalars(r_cap - 2);
    r_three.push_str("\\R");
    pb_assert_pcre_atom_cap_refused(&r_three, r_cap);
    let mut r_four = pb_distinct_scalars(r_cap - 3);
    r_four.push_str("\\R");
    pb_assert_pcre_node_cap_refused(&r_four);
    // Non-pat_symbol \b / \B in parse_tree.blood hit the 512-atom const-bounded cap.
    let mut ub_p = pb_distinct_scalars(PAT_ATOMS);
    ub_p.push_str("\\b");
    pb_assert_parse_atom_cap_refused(&ub_p, PAT_ATOMS);
    let mut ub_upper_p = pb_distinct_scalars(PAT_ATOMS);
    ub_upper_p.push_str("\\B");
    pb_assert_parse_atom_cap_refused(&ub_upper_p, PAT_ATOMS);
    // POSIX BRE and ERE accept exactly 512 distinct literal atoms and refuse the 513th.
    let bre_pat = pb_distinct_scalars(PAT_ATOMS);
    let bre_ok = parse_with_dialect(
        &bre_pat,
        &empty_unicode(),
        true,
        BudgetMode::ConstBounded,
        Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        false,
        false,
        Dialect::PosixBre,
    )
    .unwrap();
    assert_eq!(bre_ok.sets.len(), PAT_ATOMS);
    let ere_ok = parse_with_dialect(
        &bre_pat,
        &empty_unicode(),
        true,
        BudgetMode::ConstBounded,
        Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        false,
        false,
        Dialect::PosixEre,
    )
    .unwrap();
    assert_eq!(ere_ok.sets.len(), PAT_ATOMS);
    let over_atoms = pb_distinct_scalars(PAT_ATOMS + 1);
    pb_assert_dialect_atom_cap_refused(&over_atoms, Dialect::PosixBre, PAT_ATOMS);
    pb_assert_dialect_atom_cap_refused(&over_atoms, Dialect::PosixEre, PAT_ATOMS);
}
