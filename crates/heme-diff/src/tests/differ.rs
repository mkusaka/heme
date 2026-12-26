//! `differ_tests.blood`. hdiff has no reusable `Differ`, so only the tests that are about the
//! scripts themselves are here.
use super::*;

#[test]
fn minimal_scripts_match_a_quadratic_oracle_before_and_after_the_sparse_trace_limit() {
    let mut t = Rng(0x6469_6666_0002);
    for _ in 0..80 {
        let base = t.document(95, 4, true);
        for _ in 0..4 {
            let b = t.document(90, 4, true);
            let c = Comparison::new(&base, &b, MINIMAL, 0);
            assert!(is_script(&base, &b, &c.edits));
            assert_eq!(count(&c.edits).equal, lcs_length(&base, &b));
        }
    }
}

#[test]
fn standard_resync_does_not_turn_repeated_structural_lines_into_a_long_rewrite() {
    let mut rng = Rng(571);
    let (mut a, mut b) = (String::new(), String::new());
    for i in 0..2000 {
        let flag = rng.next() & 1;
        let change = if i % 97 == 0 { 1 - flag } else { flag };
        for (text, value) in [(&mut a, flag), (&mut b, change)] {
            *text += &format!("{{\nvalue={value}\nmeta {{\nkey\n}}\n}}\n");
        }
    }
    let s = count(&round_trip(a.as_bytes(), b.as_bytes(), 3));
    assert_eq!((s.added, s.deleted), (21, 21));
}
