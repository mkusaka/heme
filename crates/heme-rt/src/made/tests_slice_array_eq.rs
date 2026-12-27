//! Translated from `std.tests.slice_array_eq`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/slice_array_eq_tests.blood
#[test]
#[cfg(test)]
fn fixed_arrays_compare_item_by_item_with_and_std_eq_eq() {
    rt::testing::check(|| {
        let a = rt::array_eq_tests::uuid(1);
        let b = rt::array_eq_tests::uuid(1);
        let c = rt::array_eq_tests::uuid(2);
        assert!(a == b);
        assert!(!(a != b));
        assert!(a != c);
        assert!(!(a == c));
        assert!(a == b && !(a == c));
        Ok(())
    });
}

// std/slice_array_eq_tests.blood
#[test]
#[cfg(test)]
fn optional_fixed_arrays_compare_inside_std_option_none_included() {
    rt::testing::check(|| {
        let a: Option<[u8; 16]> = Some(rt::array_eq_tests::uuid(1));
        let b: Option<[u8; 16]> = Some(rt::array_eq_tests::uuid(1));
        let c: Option<[u8; 16]> = Some(rt::array_eq_tests::uuid(2));
        let n: Option<[u8; 16]> = None;
        assert!(a == b);
        assert!(!(a != b));
        assert!(a != c);
        assert!(a != n && n != a);
        assert!(n == None);
        assert!(
            rt::array_eq_tests::same(&a, &b)
                && !rt::array_eq_tests::same(&a, &c)
                && !rt::array_eq_tests::same(&a, &n)
        );
        assert!(a == b && !(c == n));
        Ok(())
    });
}

// std/slice_array_eq_tests.blood
#[test]
#[cfg(test)]
fn a_t_std_eq_bound_takes_fixed_arrays_nested_and_empty_ones_too() {
    rt::testing::check(|| {
        let a = rt::array_eq_tests::uuid(3);
        let b = rt::array_eq_tests::uuid(3);
        let c = rt::array_eq_tests::uuid(4);
        assert!(rt::array_eq_tests::same(&a, &b) && !rt::array_eq_tests::same(&a, &c));
        assert!(rt::array_eq_tests::same_eq(&a, &b) && !rt::array_eq_tests::same_eq(&a, &c));
        let g1: [[u8; 2]; 3] = [[1, 2], [3, 4], [5, 6]];
        let g2: [[u8; 2]; 3] = [[1, 2], [3, 4], [5, 6]];
        let g3: [[u8; 2]; 3] = [[1, 2], [3, 4], [5, 7]];
        assert!(&g1[..] == &g2[..] && &g1[..] != &g3[..]);
        assert!(rt::array_eq_tests::same(&g1, &g2) && !rt::array_eq_tests::same(&g1, &g3));
        assert!(rt::array_eq_tests::same_eq(&g1, &g2) && !rt::array_eq_tests::same_eq(&g1, &g3));
        let e1: [u8; 0] = [];
        let e2: [u8; 0] = [];
        assert!(&e1[..] == &e2[..] && !(&e1[..] != &e2[..]));
        assert!(rt::array_eq_tests::same(&e1, &e2) && &e1[..] == &e2[..]);
        Ok(())
    });
}

// std/slice_array_eq_tests.blood
#[test]
#[cfg(test)]
fn fixed_arrays_of_owned_items_compare_by_value() {
    rt::testing::check(|| {
        let s1: [Str; 2] = [Str::lit("lc"), Str::lit("uuid")];
        let s2: [Str; 2] = [Str::lit("lc"), Str::lit("uuid")];
        let s3: [Str; 2] = [Str::lit("lc"), Str::lit("dsym")];
        assert!(&s1[..] == &s2[..] && &s1[..] != &s3[..]);
        assert!(rt::array_eq_tests::same(&s1, &s2) && !rt::array_eq_tests::same(&s1, &s3));
        let v1: [Vec<u8>; 2] = [
            rt::array_eq_tests::pair(1, 2),
            rt::array_eq_tests::pair(3, 4),
        ];
        let v2: [Vec<u8>; 2] = [
            rt::array_eq_tests::pair(1, 2),
            rt::array_eq_tests::pair(3, 4),
        ];
        let v3: [Vec<u8>; 2] = [
            rt::array_eq_tests::pair(1, 2),
            rt::array_eq_tests::pair(3, 5),
        ];
        assert!(&v1[..] == &v2[..] && &v1[..] != &v3[..]);
        assert!(rt::array_eq_tests::same(&v1, &v2) && !rt::array_eq_tests::same(&v1, &v3));
        Ok(())
    });
}

// std/slice_array_eq_tests.blood
#[test]
#[cfg(test)]
fn a_derived_eq_holding_a_fixed_array_compares_it_also_inside_std_option_and_vec() {
    rt::testing::check(|| {
        let a = Image {
            uuid: rt::array_eq_tests::uuid(1),
            name: Str::lit("a.out"),
        };
        let b = Image {
            uuid: rt::array_eq_tests::uuid(1),
            name: Str::lit("a.out"),
        };
        let c = Image {
            uuid: rt::array_eq_tests::uuid(2),
            name: Str::lit("a.out"),
        };
        assert!(a == b && a != c);
        let oa: Option<Image> = Some(a.clone());
        let ob: Option<Image> = Some(b.clone());
        let oc: Option<Image> = Some(c.clone());
        assert!(oa == ob && oa != oc);
        let ia: Vec<Image> = vec![a.clone(), c.clone()];
        let ib: Vec<Image> = vec![b.clone(), c.clone()];
        let ic: Vec<Image> = vec![a.clone(), b.clone()];
        assert!(ia == ib && ia != ic);
        let xs: Vec<[u8; 16]> = vec![rt::array_eq_tests::uuid(1), rt::array_eq_tests::uuid(2)];
        let ys: Vec<[u8; 16]> = vec![rt::array_eq_tests::uuid(1), rt::array_eq_tests::uuid(2)];
        let zs: Vec<[u8; 16]> = vec![rt::array_eq_tests::uuid(1), rt::array_eq_tests::uuid(3)];
        assert!(xs == ys && xs != zs);
        Ok(())
    });
}
