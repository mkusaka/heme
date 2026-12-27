//! Translated from `std.tests.meta_derive_array`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/meta/derive_array_tests.blood
#[test]
#[cfg(test)]
fn derived_ord_and_hash_on_mixed_struct_fields_break_ties_in_declaration_order() {
    rt::testing::check(|| {
        let a = TaggedOid {
            raw: [1u8; 20],
            tag: 1,
        };
        let b = TaggedOid {
            raw: [1u8; 20],
            tag: 2,
        };
        let c = TaggedOid {
            raw: [2u8; 20],
            tag: 0,
        };
        rt::derive_array_ord_hash_tests::check_strict_order(&[a, b, c]);
        assert!(rt::Hash::hash(&a) != rt::Hash::hash(&b));
        assert!(rt::Hash::hash(&b) != rt::Hash::hash(&c));
        Ok(())
    });
}

// std/meta/derive_array_tests.blood
#[test]
#[cfg(test)]
fn derived_ord_and_hash_on_wide_u32_and_signed_i8_fixed_arrays_respect_element_ordering() {
    rt::testing::check(|| {
        let w0 = Words3 {
            words: [0, 0x0000_00ff, 0],
        };
        let w1 = Words3 {
            words: [0, 0x0000_0100, 0],
        };
        let w2 = Words3 {
            words: [0, 0x0000_0100, 1],
        };
        let w3 = Words3 {
            words: [0xffff_ffff, 0, 0],
        };
        rt::derive_array_ord_hash_tests::check_strict_order(&[w0, w1, w2, w3]);
        assert!(rt::Hash::hash(&w0) != rt::Hash::hash(&w1));
        let s0 = Signed2 { vals: [-128, 127] };
        let s1 = Signed2 { vals: [-1, -1] };
        let s2 = Signed2 { vals: [-1, 0] };
        let s3 = Signed2 { vals: [0, -128] };
        let s4 = Signed2 { vals: [127, 0] };
        rt::derive_array_ord_hash_tests::check_strict_order(&[s0, s1, s2, s3, s4]);
        assert!(rt::Hash::hash(&s1) != rt::Hash::hash(&s2));
        Ok(())
    });
}

// std/meta/derive_array_tests.blood
#[test]
#[cfg(test)]
fn derived_ord_and_hash_on_nested_fixed_arrays_and_arrays_of_derived_structs() {
    rt::testing::check(|| {
        let g0 = Grid2 {
            cells: [[0, 1], [9, 9]],
        };
        let g1 = Grid2 {
            cells: [[0, 2], [0, 0]],
        };
        let g2 = Grid2 {
            cells: [[0, 2], [0, 1]],
        };
        let g3 = Grid2 {
            cells: [[1, 0], [0, 0]],
        };
        rt::derive_array_ord_hash_tests::check_strict_order(&[g0, g1, g2, g3]);
        assert!(rt::Hash::hash(&g0) != rt::Hash::hash(&g1));
        let c0 = Cube {
            cells: [[[1], [2]], [[3], [4]]],
        };
        let c1 = Cube {
            cells: [[[1], [2]], [[3], [5]]],
        };
        rt::derive_array_ord_hash_tests::check_strict_order(&[c0, c1]);
        assert!(rt::Hash::hash(&c0) != rt::Hash::hash(&c1));
        let o0 = OuterKeys {
            keys: [InnerKey { raw: [1, 2, 3] }, InnerKey { raw: [0, 0, 0] }],
        };
        let o1 = OuterKeys {
            keys: [InnerKey { raw: [1, 2, 3] }, InnerKey { raw: [0, 0, 1] }],
        };
        rt::derive_array_ord_hash_tests::check_strict_order(&[o0, o1]);
        assert!(rt::Hash::hash(&o0) != rt::Hash::hash(&o1));
        Ok(())
    });
}

// std/meta/derive_array_tests.blood
#[test]
#[cfg(test)]
fn derived_ord_and_hash_handle_enum_variants_with_same_shaped_and_distinct_fixed_arrays() {
    rt::testing::check(|| {
        let e0 = Entry::Empty;
        let e1 = Entry::Blob([1, 2, 3, 0x7f]);
        let e2 = Entry::Blob([1, 2, 3, 0x80]);
        let e3 = Entry::Tree([1, 2, 3, 0x7f]);
        let e4 = Entry::Tree([2, 0, 0, 0]);
        let e5 = Entry::Wide([0u8; 8]);
        rt::derive_array_ord_hash_tests::check_strict_order(&[e0, e1, e2, e3, e4, e5]);
        assert!(rt::Hash::hash(&e1) != rt::Hash::hash(&e3));
        assert!(rt::Hash::hash(&e1) != rt::Hash::hash(&e2));
        assert!(rt::Hash::hash(&e0) != rt::Hash::hash(&e5));
        Ok(())
    });
}
