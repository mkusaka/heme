//! `pkg/diff/differ_tests.blood`.
#[allow(unused_imports)]
use crate::tests_compare::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_ffi::*;
#[allow(unused_imports)]
use crate::tests_merge3::*;
#[allow(unused_imports)]
use crate::tests_merge3_slide::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_patch_crlf::*;
use crate::*;

pub(crate) fn verify_script(a: &[u8], b: &[u8], edits: &[Edit]) -> bool {
    let sa = split_starts(a);
    let sb = split_starts(b);
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    for k in 0..edits.len() as u64 {
        let e = edits[k as usize];
        if e.a_start != i || e.b_start != j || e.a_len + e.b_len == 0 {
            return false;
        }
        if k > 0
            && (edits[(k - 1) as usize].op == e.op
                || (matches!(edits[(k - 1) as usize].op, EditOp::Insert)
                    && matches!(e.op, EditOp::Delete)))
        {
            return false;
        }
        match e.op {
            EditOp::Equal => {
                if e.a_len != e.b_len
                    || !(&a[sa[i as usize] as usize..sa[(i + e.a_len) as usize] as usize]
                        == &b[sb[j as usize] as usize..sb[(j + e.b_len) as usize] as usize])
                {
                    return false;
                }
            }
            EditOp::Delete => {
                if e.b_len != 0 {
                    return false;
                }
            }
            EditOp::Insert => {
                if e.a_len != 0 {
                    return false;
                }
            }
        }
        i += e.a_len;
        j += e.b_len;
    }
    i + 1 == sa.len() as u64 && j + 1 == sb.len() as u64
}

#[test]
fn differ_retains_its_base_across_empty_unterminated_and_changing_revisions() {
    rt::testing::check(|| {
        let mut base: Vec<u8> = Vec::new();
        base.extend_from_slice(b"x\ny\nz\nlast");
        let mut d = Differ::new(base);
        for &text in [
            "",
            "x\ny\nz\nlast\n",
            "x\ny\nz\nlast",
            "x\ny\nz\nlonger",
            "x\nz\nlast",
            "y\ny\n",
        ]
        .iter()
        {
            d.update(text.as_bytes(), Algorithm::Standard);
            assert!(d.original() == b"x\ny\nz\nlast");
            assert!(verify_script(d.original(), text.as_bytes(), d.edits()));
            assert_eq!(
                stats(d.edits()).equal,
                lcs_length(d.original(), text.as_bytes())
            );
        }
        let mut empty = Differ::new(Vec::new());
        empty.update(b"", Algorithm::Minimal);
        assert_eq!(empty.edits().len() as u64, 0);
        empty.update(b"new", Algorithm::Standard);
        assert_eq!(stats(empty.edits()).added, 1);
        Ok(())
    });
}

pub(crate) fn differ_update_zero_alloc(d: &mut Differ, target: &[u8], effort: Algorithm) {
    let _budget = AllocBudget::new(0);
    d.update(target, effort);
}

#[test]
fn differ_reuses_the_trace_on_scattered_changes_with_exactly_five_repeated_rows() {
    rt::testing::check(|| {
        let mut a: Vec<u8> = Vec::new();
        let mut b: Vec<u8> = Vec::new();
        let rows: [Str; 5] = [
            Str::lit("{\n"),
            Str::lit("}\n"),
            Str::lit("x\n"),
            Str::lit("y\n"),
            Str::lit("z\n"),
        ];
        for i in 0u64..10000 {
            a.extend_from_slice(rows[(i % 5) as usize].as_bytes());
            b.extend_from_slice(
                rows[(if i % 521 == 0 { (i + 1) % 5 } else { i % 5 }) as usize].as_bytes(),
            );
        }
        let mut d = Differ::new(a);
        d.update(&b, Algorithm::Standard);
        differ_update_zero_alloc(&mut d, &b, Algorithm::Minimal);
        assert!(verify_script(d.original(), &b, d.edits()));
        assert!(stats(d.edits()).deleted == 20 && stats(d.edits()).added == 20);
        Ok(())
    });
}

#[test]
fn differ_resets_the_dictionary_anchor_piles_and_frontier_between_dense_edits() {
    rt::testing::check(|| {
        let mut base = Bytes::new();
        let mut shifted = Bytes::new();
        let mut changed = Bytes::new();
        for i in 0u64..512 {
            rt::push_bytes(&mut base, rt::text(&[&"key-", &i, &"\n"]).as_bytes());
            rt::push_bytes(
                &mut shifted,
                rt::text(&[&"key-", &((i + 200) % 512), &"\n"]).as_bytes(),
            );
            if i % 2 == 0 {
                rt::push_bytes(&mut changed, rt::text(&[&"key-", &i, &"\n"]).as_bytes());
            } else {
                rt::push_bytes(&mut changed, rt::text(&[&"new-", &i, &"\n"]).as_bytes());
            }
        }
        let mut d = Differ::new(base);
        d.update(&shifted, Algorithm::Standard);
        assert_eq!(stats(d.edits()).equal, 312);
        d.update(&changed, Algorithm::Minimal);
        assert_eq!(stats(d.edits()).equal, 256);
        assert!(verify_script(d.original(), &changed, d.edits()));
        differ_update_zero_alloc(&mut d, &shifted, Algorithm::Standard);
        assert_eq!(stats(d.edits()).equal, 312);
        assert!(verify_script(d.original(), &shifted, d.edits()));
        Ok(())
    });
}

#[test]
fn minimal_scripts_match_a_quadratic_oracle_before_and_after_the_sparse_trace_limit() {
    rt::testing::check(|| {
        let proof = rt::testing::property(
            "differ_minimal_matches_lcs",
            0x6469_6666_0002,
            80,
            |t: &mut Tape| {
                let base = gen_doc_tape(t, 95, 4, DocStyle::Tricky);
                let mut d = Differ::new(base);
                let mut ok: bool = true;
                for j in 0u64..4 {
                    let b = gen_doc_tape(t, 90, 4, DocStyle::Tricky);
                    d.update(&b, Algorithm::Minimal);
                    let valid: bool = verify_script(d.original(), &b, d.edits());
                    let got: u64 = stats(d.edits()).equal;
                    let want: u64 = lcs_length(d.original(), &b);
                    if !valid || got != want {
                        t.show("revision", j);
                        t.show("valid", valid);
                        t.show("got", got);
                        t.show("want", want);
                        ok = false;
                        break;
                    }
                }
                ok
            },
        );
        let () = proof;
        Ok(())
    });
}

#[test]
fn standard_resync_does_not_turn_repeated_structural_lines_into_a_long_rewrite() {
    rt::testing::check(|| {
        let mut a = Bytes::new();
        let mut b = Bytes::new();
        let mut rng: Rng = rt::rand::seeded(571);
        for i in 0u64..2000 {
            let flag = rng.next() & 1;
            let change = if i % 97 == 0 { 1 - flag } else { flag };
            rt::push_bytes(
                &mut a,
                rt::text(&[&"{\nvalue=", &flag, &"\nmeta {\nkey\n}\n}\n"]).as_bytes(),
            );
            rt::push_bytes(
                &mut b,
                rt::text(&[&"{\nvalue=", &change, &"\nmeta {\nkey\n}\n}\n"]).as_bytes(),
            );
        }
        let c = compare(
            &a,
            &b,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        assert!(verify_script(&a, &b, &c.edits));
        assert!(stats(&c.edits).added == 21 && stats(&c.edits).deleted == 21);
        let patch = format_unified(&a, &b, "a", "b", 3);
        let applied = apply_unified(&a, &patch)?;
        assert!(&applied == &b);
        Ok(())
    });
}
