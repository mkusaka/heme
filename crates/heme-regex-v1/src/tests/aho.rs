//! Partial-dense and boundary tests for the unified tagged Aho-Corasick scanner.
use super::*;
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AhoCase {
    Exact,
    Fold,
}

pub(crate) fn opt_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
    match a {
        None => b.is_none(),
        Some(sa) => match b {
            Some(sb) => sa.lo == sb.lo && sa.hi == sb.hi,
            None => false,
        },
    }
}

pub(crate) fn ref_aho_find(
    needles: &[String],
    d: &[u8],
    from: usize,
    tie: AcTie,
    casing: AhoCase,
) -> Option<Span> {
    if from > d.len() {
        return None;
    }
    for lo in from..d.len() {
        let mut found = false;
        let mut best_hi: usize = 0;
        for needle in needles {
            let pat = needle.as_bytes();
            if pat.len() > d.len() - lo {
                continue;
            }
            let mut ok = true;
            for k in 0..pat.len() {
                let hb: u8 = if casing == AhoCase::Fold {
                    ascii_lower(d[lo + k])
                } else {
                    d[lo + k]
                };
                let pb: u8 = if casing == AhoCase::Fold {
                    ascii_lower(pat[k])
                } else {
                    pat[k]
                };
                if hb != pb {
                    ok = false;
                    break;
                }
            }
            if ok {
                let hi = lo + pat.len();
                if tie == AcTie::First {
                    return Some(Span { lo, hi });
                }
                if !found || hi > best_hi {
                    found = true;
                    best_hi = hi;
                }
            }
        }
        if found {
            return Some(Span { lo, hi: best_hi });
        }
    }
    None
}

pub(crate) fn push_num4(out: &mut Vec<u8>, i: usize) {
    out.push(b'0' + ((i / 1000) % 10) as u8);
    out.push(b'0' + ((i / 100) % 10) as u8);
    out.push(b'0' + ((i / 10) % 10) as u8);
    out.push(b'0' + (i % 10) as u8);
}

pub(crate) fn push_fillers(
    out: &mut Vec<String>,
    prefixes: &[u8],
    count: usize,
    suffix: &str,
) -> Result<(), Malformed> {
    let mut s = Vec::new();
    for i in 0..count {
        s.clear();
        s.push(prefixes[i % prefixes.len()]);
        s.push(b'_');
        push_num4(&mut s, i);
        s.extend_from_slice(suffix.as_bytes());
        out.push(to_str(&s)?);
    }
    Ok(())
}

pub(crate) fn walk_node(ac: &AhoCorasick, s: &[u8]) -> u32 {
    let mut st: u32 = 0;
    for b in s {
        st = ac_child(&ac.nodes, &ac.edges, st, *b);
        if st == AC_NONE {
            return AC_NONE;
        }
    }
    st
}

pub(crate) fn is_sparse(ac: &AhoCorasick, s: &[u8]) -> bool {
    let node = walk_node(ac, s);
    node != AC_NONE && ac.dense_row[node as usize] == AC_NONE
}

pub(crate) fn is_dense_nonroot(ac: &AhoCorasick, s: &[u8]) -> bool {
    let node = walk_node(ac, s);
    node != AC_NONE && node != 0 && ac.dense_row[node as usize] != AC_NONE
}

pub(crate) fn check_all(
    ac: &AhoCorasick,
    m: &Matcher,
    needles: &[String],
    d: &[u8],
    from: usize,
    casing: AhoCase,
) {
    let want_first: Option<Span> = ref_aho_find(needles, d, from, AcTie::First, casing);
    let want_long: Option<Span> = ref_aho_find(needles, d, from, AcTie::Longest, casing);
    assert!(opt_span_eq(ac.find_bytes_at(d, from), want_first));
    assert!(opt_span_eq(ac.find_at(m, d, from), want_first));
    assert!(opt_span_eq(ac.find_at_mode(m, d, from, true), want_long));
}

pub(crate) fn wide_needles() -> Result<Vec<String>, Malformed> {
    let mut ns = Vec::with_capacity(720);
    ns.push("ab".to_string());
    ns.push("abcdefghijklmnop".to_string());
    ns.push("cd_efghijklmnopq".to_string());
    ns.push("cd".to_string());
    ns.push("zzzzzzzzzzzzqqqq_end".to_string());
    ns.push("qqqq".to_string());
    ns.push("ppppppppppppuv_end".to_string());
    ns.push("uv_win".to_string());
    ns.push("mm_shallow".to_string());
    push_fillers(
        &mut ns,
        b"abcdefghijklmnopqrstuvwxyz0123456789",
        700,
        "_padxyz",
    )?;
    Ok(ns)
}

#[test]
fn aho_partial_dense_plain_scan_matches_brute_force_oracle() {
    let ns = wide_needles().unwrap();
    let ac = match aho_build(&ns) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac.dense_row.len() > AC_DENSE_ROWS_MAX);
    assert_eq!(ac.row_node.len(), AC_DENSE_ROWS_MAX);
    assert_eq!(ac.dense.len(), AC_DENSE_ROWS_MAX * 256);
    assert_eq!(ac.first_n, 0);
    assert!(!ac.first_nib_ok);
    assert!(is_dense_nonroot(&ac, b"ab"));
    assert!(is_dense_nonroot(&ac, b"uv_w"));
    assert!(is_sparse(&ac, b"abcdefghijklmnop"));
    assert!(is_sparse(&ac, b"cd_efghijklmnopq"));
    assert!(is_sparse(&ac, b"zzzzzzzzzzzzqqqq"));
    assert!(is_sparse(&ac, b"ppppppppppppuv_"));
    let bounce_node = walk_node(&ac, b"ppppppppppppuv_");
    assert_eq!(ac.nodes[bounce_node as usize].out, AC_NONE);
    assert_eq!(ac.nodes[bounce_node as usize].out_link, AC_NONE);
    let m = Matcher::compile("a", CompileOptions::default()).unwrap();
    let cases: &[String] = &[
        String::new(),
        ".".to_string(),
        "no hit anywhere in this buffer!".to_string(),
        "..ab..".to_string(),
        "..abcdefghijklmnop..".to_string(),
        "..cd_efghijklmnopq..".to_string(),
        "..cd_efghijklmnoX..".to_string(),
        "..zzzzzzzzzzzzqqqq!".to_string(),
        "..zzzzzzzzzzzzqqqq_end!".to_string(),
        "..ppppppppppppuv_win....".to_string(),
        "..pppppppppppp!....uv_win....".to_string(),
        "..ppppppppppppuv_end..".to_string(),
        "..pppppppppppp".to_string(),
        "..a_0000_padxyz..".to_string(),
        "..p_0699_padxyz..".to_string(),
        "..p_0699_padxy".to_string(),
        "....mm_shallow....".to_string(),
    ];
    for c in cases {
        check_all(&ac, &m, &ns, c.as_bytes(), 0, AhoCase::Exact);
    }
    let cores: &[String] = &[
        "abcdefghijklmnop".to_string(),
        "cd_efghijklmnopq".to_string(),
        "zzzzzzzzzzzzqqqq!".to_string(),
        "ppppppppppppuv_win".to_string(),
        "pppppppppppp!ab".to_string(),
        "pppppppppppp".to_string(),
        "cd_efghijklmno".to_string(),
    ];
    let mut hb = Vec::new();
    for core in cores {
        for off in 0..8 {
            for tail in 0..4 {
                hb.clear();
                for _p in 0..off {
                    hb.push(b'.');
                }
                hb.extend_from_slice(core.as_bytes());
                for _t in 0..tail {
                    hb.push(b'.');
                }
                check_all(&ac, &m, &ns, &hb[..], 0, AhoCase::Exact);
            }
        }
    }
    let hay = b"..ab..cd_efghijklmnopq..zzzzzzzzzzzzqqqq!";
    let froms: &[usize] = &[
        0,
        1,
        2,
        3,
        6,
        7,
        24,
        hay.len() - 1,
        hay.len(),
        hay.len() + 1,
        hay.len() + 50,
    ];
    for from in froms {
        check_all(&ac, &m, &ns, hay, *from, AhoCase::Exact);
    }
}

#[test]
fn aho_partial_dense_ascii_fold_matches_oracle_across_dense_and_sparse_states() {
    let ns = wide_needles().unwrap();
    let ac = match aho_build_fold(&ns, true) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac.dense_row.len() > AC_DENSE_ROWS_MAX);
    assert_eq!(ac.row_node.len(), AC_DENSE_ROWS_MAX);
    assert_eq!(ac.dense.len(), AC_DENSE_ROWS_MAX * 256);
    assert!(ac.fold);
    assert_eq!(ac.first_n, 0);
    assert!(!ac.first_nib_ok);
    let m = Matcher::compile("a", CompileOptions::default()).unwrap();
    let cases: &[String] = &[
        "..AbCdEfGhIjKlMnOp..".to_string(),
        "...Cd_EfGhIjKlMnOpQ!".to_string(),
        ".cD_eFgHiJkLmNoX.".to_string(),
        "....ZzZzZzZzZzZzQqQq!".to_string(),
        "....ZzZzZzZzZzZzQqQq_EnD!".to_string(),
        "..PpPpPpPpPpPpUv_WiN....".to_string(),
        "..PPPPPPPPPPPP!....uV_wIn....".to_string(),
        "..PPPPPPPPPPPP".to_string(),
        "..A_0000_PaDxYz..".to_string(),
        "..Z_0025_PADXYZ..".to_string(),
        "....NO_MATCH_HERE....".to_string(),
    ];
    for c in cases {
        check_all(&ac, &m, &ns, c.as_bytes(), 0, AhoCase::Fold);
        check_all(&ac, &m, &ns, c.as_bytes(), 3, AhoCase::Fold);
    }
}

#[test]
fn aho_partial_dense_first_n_mask64_skip_handles_sparse_transitions() {
    let mut ns = Vec::with_capacity(710);
    ns.push("q_deep".to_string());
    ns.push("q_deep_sparse_hit_123".to_string());
    ns.push("z_deep_sparse_hit_456".to_string());
    ns.push("z_deep".to_string());
    push_fillers(&mut ns, b"qz", 700, "_padxyz").unwrap();
    let ac = match aho_build(&ns) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac.dense_row.len() > AC_DENSE_ROWS_MAX);
    assert_eq!(ac.row_node.len(), AC_DENSE_ROWS_MAX);
    assert_eq!(ac.dense.len(), AC_DENSE_ROWS_MAX * 256);
    assert_eq!(ac.first_n, 2);
    assert!(!ac.first_nib_ok);
    assert!(is_sparse(&ac, b"q_deep_sparse_hit_123"));
    assert!(is_sparse(&ac, b"z_deep_sparse_hit_456"));
    let m = Matcher::compile("a", CompileOptions::default()).unwrap();
    let pad80 = repeat_str(".", 80);
    let pad140 = repeat_str(".", 140);
    let h1 = format!("{pad80}q_deep_sparse_hit_123..");
    let h2 = format!("{pad140}z_deep_sparse_hit_456..");
    let h3 = format!("{pad80}q_0000_padxy!{pad80}z_deep_sparse_hit_456");
    let h4 = format!("{pad80}z_deep_sparse_hit_45");
    let h5 = format!("{pad140}q_0000_padxy");
    let hays: Vec<String> = vec![h1, h2, h3, h4, h5];
    for h in &hays {
        check_all(&ac, &m, &ns, h.as_bytes(), 0, AhoCase::Exact);
        check_all(&ac, &m, &ns, h.as_bytes(), 10, AhoCase::Exact);
    }
    let mut ns1 = Vec::with_capacity(705);
    ns1.push("q_only_sparse_target_99".to_string());
    push_fillers(&mut ns1, b"q", 700, "_padxyz").unwrap();
    let ac1 = match aho_build(&ns1) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac1.dense_row.len() > AC_DENSE_ROWS_MAX);
    assert_eq!(ac1.first_n, 1);
    let h6 = format!("{pad80}q_only_sparse_target_99..");
    check_all(&ac1, &m, &ns1, h6.as_bytes(), 0, AhoCase::Exact);
}

#[test]
fn aho_partial_dense_nibble_simd_skip_handles_sparse_transitions() {
    let mut ns = Vec::with_capacity(710);
    ns.push("q_nib_sparse_target_01".to_string());
    ns.push("x_nib_sparse_target_02".to_string());
    ns.push("z_nib".to_string());
    ns.push("z_nib_sparse_target_03".to_string());
    push_fillers(&mut ns, b"qxzjk", 700, "_padxyz").unwrap();
    let ac = match aho_build(&ns) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac.dense_row.len() > AC_DENSE_ROWS_MAX);
    assert_eq!(ac.row_node.len(), AC_DENSE_ROWS_MAX);
    assert_eq!(ac.dense.len(), AC_DENSE_ROWS_MAX * 256);
    assert_eq!(ac.first_n, 0);
    assert!(ac.first_nib_ok);
    assert!(is_sparse(&ac, b"q_nib_sparse_target_01"));
    assert!(is_sparse(&ac, b"x_nib_sparse_target_02"));
    assert!(is_sparse(&ac, b"z_nib_sparse_target_03"));
    let m = Matcher::compile("a", CompileOptions::default()).unwrap();
    let pad48 = repeat_str(".", 48);
    let pad96 = repeat_str(".", 96);
    let h1 = format!("{pad48}q_nib_sparse_target_01..");
    let h2 = format!("{pad96}z_nib_sparse_target_03..");
    let h3 = format!("{pad48}q_nib_sparse_target_0!{pad48}x_nib_sparse_target_02");
    let h4 = format!("{pad48}q_nib_sparse_target_0");
    let h5 = format!("{pad96}");
    let hays: Vec<String> = vec![h1, h2, h3, h4, h5];
    for h in &hays {
        check_all(&ac, &m, &ns, h.as_bytes(), 0, AhoCase::Exact);
        check_all(&ac, &m, &ns, h.as_bytes(), 5, AhoCase::Exact);
    }
}

#[test]
fn aho_partial_dense_wrap_word_rejects_invalid_sparse_hits_without_hiding_valid_ones() {
    let mut ns = Vec::with_capacity(710);
    ns.push("alpha-long-sparse-word".to_string());
    ns.push("alpha".to_string());
    ns.push("beta".to_string());
    ns.push("beta_long_sparse_word".to_string());
    ns.push("gamma_long_sparse_word".to_string());
    ns.push("delta_long_sparse_word".to_string());
    push_fillers(
        &mut ns,
        b"abcdefghijklmnopqrstuvwxyz0123456789",
        700,
        "_padxyz",
    )
    .unwrap();
    let mut pat = String::new();
    for i in 0..ns.len() {
        if i > 0 {
            pat.push(b'|' as char);
        }
        pat.push_str(&ns[i]);
    }
    let m = Matcher::compile(
        &pat,
        CompileOptions {
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    match &m.wide {
        Some(ac) => {
            assert!(ac.dense_row.len() > AC_DENSE_ROWS_MAX);
            assert_eq!(ac.row_node.len(), AC_DENSE_ROWS_MAX);
            assert!(is_sparse(ac, b"alpha-long-sparse-word"));
            assert!(is_sparse(ac, b"beta_long_sparse_word"));
            assert!(is_sparse(ac, b"gamma_long_sparse_word"));
        }
        None => {
            unreachable!();
            return;
        }
    }
    assert!(matches!(
        find(&m, "alpha-long-sparse-word!"),
        Some(Span { lo: 0, hi: 22 })
    ));
    assert!(matches!(
        find(&m, "alpha-long-sparse-wordx"),
        Some(Span { lo: 0, hi: 5 })
    ));
    assert!(matches!(
        find(&m, "beta_long_sparse_word!"),
        Some(Span { lo: 0, hi: 21 })
    ));
    assert!(matches!(
        find(&m, "xgamma_long_sparse_word gamma_long_sparse_word!"),
        Some(Span { lo: 24, hi: 46 })
    ));
    assert!(matches!(
        find(&m, "gamma_long_sparse_word9 delta_long_sparse_word"),
        Some(Span { lo: 24, hi: 46 })
    ));
    assert!(find(&m, "xgamma_long_sparse_word9").is_none());
}

#[test]
fn aho_switches_cleanly_at_exact_ac_dense_rows_max_boundary() {
    let a1024 = repeat_str("a", 1024);
    let e1024 = repeat_str("e", 1024);
    let t1024 = repeat_str("t", 1024);
    let o1023 = repeat_str("o", 1023);
    let o1024 = repeat_str("o", 1024);
    let ns_eq: Vec<String> = vec![a1024.clone(), e1024.clone(), t1024.clone(), o1023.clone()];
    let ac_eq = match aho_build(&ns_eq) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert_eq!(ac_eq.nodes.len(), AC_DENSE_ROWS_MAX);
    assert_eq!(ac_eq.dense_row.len(), 0);
    assert_eq!(ac_eq.row_node.len(), 0);
    assert_eq!(ac_eq.dense.len(), AC_DENSE_ROWS_MAX * 256);
    assert_eq!(ac_eq.first_n, 0);
    assert!(!ac_eq.first_nib_ok);
    let ns_gt: Vec<String> = vec![a1024.clone(), e1024.clone(), t1024.clone(), o1024.clone()];
    let ac_gt = match aho_build(&ns_gt) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert_eq!(ac_gt.nodes.len(), AC_DENSE_ROWS_MAX + 1);
    assert_eq!(ac_gt.dense_row.len(), AC_DENSE_ROWS_MAX + 1);
    assert_eq!(ac_gt.row_node.len(), AC_DENSE_ROWS_MAX);
    assert_eq!(ac_gt.dense.len(), AC_DENSE_ROWS_MAX * 256);
    assert_eq!(ac_gt.first_n, 0);
    assert!(!ac_gt.first_nib_ok);
    let ha = format!("...{a1024}..");
    let he = format!("...{e1024}..");
    let ht = format!("...{t1024}..");
    let ho_short = format!("...{o1023}..");
    let ho_long = format!("...{o1024}..");
    let ha_short = repeat_str("a", 1023);
    assert!(matches!(
        ac_eq.find_bytes_at(ha.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(matches!(
        ac_gt.find_bytes_at(ha.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(matches!(
        ac_eq.find_bytes_at(he.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(matches!(
        ac_gt.find_bytes_at(he.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(matches!(
        ac_eq.find_bytes_at(ht.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(matches!(
        ac_gt.find_bytes_at(ht.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(matches!(
        ac_eq.find_bytes_at(ho_short.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1026 })
    ));
    assert!(ac_gt.find_bytes_at(ho_short.as_bytes(), 0).is_none());
    assert!(matches!(
        ac_gt.find_bytes_at(ho_long.as_bytes(), 0),
        Some(Span { lo: 3, hi: 1027 })
    ));
    assert!(ac_eq.find_bytes_at(ha_short.as_bytes(), 0).is_none());
    assert!(ac_gt.find_bytes_at(ha_short.as_bytes(), 0).is_none());
}
