//! Translated from `std.tests.vec_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn append_move_moves_owned_strings_in_order_into_an_empty_pre_sized_or_non_empty_vec() {
    rt::testing::check(|| {
        let mut a: Vec<Str> = Vec::new();
        rt::append_move(&mut a, rt::vec_ops_tests::long_strs("x", 0, 40));
        assert!(rt::vec_ops_tests::holds_long(&a, "x", 40));
        let mut b: Vec<Str> = Vec::with_capacity(40);
        rt::append_move(&mut b, rt::vec_ops_tests::long_strs("x", 0, 10));
        rt::append_move(&mut b, rt::vec_ops_tests::long_strs("x", 10, 25));
        rt::append_move(&mut b, rt::vec_ops_tests::long_strs("x", 35, 5));
        assert!(rt::vec_ops_tests::holds_long(&b, "x", 40));
        let mut c: Vec<Str> = rt::vec_ops_tests::long_strs("x", 0, 3);
        rt::append_move(&mut c, rt::vec_ops_tests::long_strs("x", 3, 37));
        assert!(rt::vec_ops_tests::holds_long(&c, "x", 40));
        rt::append_move(&mut c, Vec::new());
        assert!(rt::vec_ops_tests::holds_long(&c, "x", 40));
        let mut d: Vec<Str> = Vec::new();
        rt::append_move(&mut d, Vec::new());
        assert!(d.is_empty());
        let mut e: Vec<Str> = rt::vec_ops_tests::long_strs("y", 0, 1);
        let parts: Vec<Vec<Str>> = vec![
            rt::vec_ops_tests::long_strs("y", 1, 1),
            rt::vec_ops_tests::long_strs("y", 2, 30),
            Vec::new(),
            rt::vec_ops_tests::long_strs("y", 32, 8),
        ];
        for part in parts {
            rt::append_move(&mut e, part);
        }
        assert!(rt::vec_ops_tests::holds_long(&e, "y", 40));
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn append_move_into_an_empty_vec_steals_more_without_allocating_at_zero_or_equal_capacity() {
    rt::testing::check(|| {
        let native: bool = rt::perf::steps() == 0;
        let src: Vec<Str> = rt::vec_ops_tests::long_strs("z", 0, 64);
        let mut v: Vec<Str> = Vec::new();
        let a0: u64 = heap_allocs();
        rt::append_move(&mut v, src);
        if native {
            assert_eq!(heap_allocs(), a0);
        }
        assert!(rt::vec_ops_tests::holds_long(&v, "z", 64));
        let same: Vec<Str> = rt::vec_ops_tests::long_strs("z", 0, 64);
        let mut w: Vec<Str> = Vec::with_capacity(64);
        let a1: u64 = heap_allocs();
        rt::append_move(&mut w, same);
        if native {
            assert_eq!(heap_allocs(), a1);
        }
        assert!(rt::vec_ops_tests::holds_long(&w, "z", 64));
        Ok(())
    });
}

// std/vec/ops_tests.blood
#[test]
#[cfg(test)]
fn append_move_onto_a_non_empty_vec_reserves_at_most_once_and_keeps_both_halves_in_order() {
    rt::testing::check(|| {
        let native: bool = rt::perf::steps() == 0;
        let mut v: Vec<Str> = rt::vec_ops_tests::long_strs("g", 0, 2);
        let more: Vec<Str> = rt::vec_ops_tests::long_strs("g", 2, 62);
        let a0: u64 = heap_allocs();
        rt::append_move(&mut v, more);
        if native {
            assert!(heap_allocs() - a0 <= 1);
        }
        assert!(rt::vec_ops_tests::holds_long(&v, "g", 64));
        let mut roomy: Vec<u64> = Vec::with_capacity(100);
        roomy.push(0);
        let mut tail: Vec<u64> = Vec::with_capacity(3);
        for i in 1..4u64 {
            tail.push(i);
        }
        let a1: u64 = heap_allocs();
        rt::append_move(&mut roomy, tail);
        if native {
            assert_eq!(heap_allocs(), a1);
        }
        assert_eq!(roomy.len() as u64, 4);
        for i in 0..4u64 {
            assert_eq!(roomy[i as usize], i);
        }
        Ok(())
    });
}
