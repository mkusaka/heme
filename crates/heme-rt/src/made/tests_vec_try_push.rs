//! Translated from `std.tests.vec_try_push`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/try_push_tests.blood
#[test]
#[cfg(test)]
fn empty_buf_and_vec_return_err_intact_with_zero_allocations() {
    rt::testing::check(|| {
        let mut b: Vec<u64> = Vec::new();
        let mut v: Vec<u64> = Vec::new();
        let a0: u64 = heap_allocs();
        let be: bool = match rt::try_push(&mut b, 42) {
            Ok(..) => false,
            Err(e) => e == 42,
        };
        let ve: bool = match rt::try_push(&mut v, 42) {
            Ok(..) => false,
            Err(e) => e == 42,
        };
        assert_eq!(heap_allocs(), a0);
        assert!(be && ve && b.is_empty() && v.is_empty());
        rt::vec_try_push_tests::empty_zero_alloc();
        Ok(())
    });
}

// std/vec/try_push_tests.blood
#[test]
#[cfg(test)]
fn pre_reserved_buf_and_vec_fill_without_allocating_and_pop_frees_one_slot() {
    rt::testing::check(|| {
        let mut b: Vec<u64> = Vec::new();
        buf_reserve(&mut b, 4);
        let a_b: u64 = heap_allocs();
        let n_b: u64 = rt::vec_try_push_tests::fill_buf_u64(&mut b);
        assert_eq!(heap_allocs(), a_b);
        rt::vec_try_push_tests::pop_retry_buf(&mut b, n_b);
        assert_eq!(heap_allocs(), a_b);
        let mut v: Vec<u64> = Vec::with_capacity(4);
        let cap_v: u64 = v.capacity() as u64;
        let a_v: u64 = heap_allocs();
        let n_v: u64 = rt::vec_try_push_tests::fill_vec_u64(&mut v);
        assert!(heap_allocs() == a_v && n_v >= 4 && v.len() as u64 == n_v);
        if rt::vec_try_push_tests::is_native() {
            assert!(n_v == cap_v && v.capacity() as u64 == cap_v);
        }
        rt::vec_try_push_tests::pop_retry_vec(&mut v, n_v);
        assert_eq!(heap_allocs(), a_v);
        Ok(())
    });
}

// std/vec/try_push_tests.blood
#[test]
#[cfg(test)]
fn owning_str_payloads_return_intact_from_err_with_zero_try_push_allocations() {
    rt::testing::check(|| {
        let mut words: Vec<Str> = Vec::with_capacity(4);
        let cap_words: u64 = words.capacity() as u64;
        let mut i: u64 = 0;
        let mut full: bool = false;
        let mut rej_ok: bool = false;
        let mut rej_len: u64 = 0;
        while !full && i < rt::vec_try_push_tests::FILL_GUARD {
            let w: Str = rt::vec_try_push_tests::push_word(i);
            let a0: u64 = heap_allocs();
            let res: Result<(), Str> = rt::vec_try_push_tests::try_push_str(&mut words, w);
            assert_eq!(heap_allocs(), a0);
            let ok: bool = match &res {
                Ok(..) => true,
                Err(e) => {
                    rej_len = e.len() as u64;
                    rej_ok = matches!(
                        e.cmp(&rt::vec_try_push_tests::push_word(i)),
                        Ordering::Equal
                    );
                    false
                }
            };
            if ok {
                i = i + 1;
            } else {
                full = true;
            }
        }
        assert!(
            full && i >= 4 && i < rt::vec_try_push_tests::FILL_GUARD && words.len() as u64 == i
        );
        if rt::vec_try_push_tests::is_native() {
            assert!(i == cap_words && words.capacity() as u64 == cap_words);
        }
        assert!(rej_ok && rej_len == rt::vec_try_push_tests::push_word(i).len() as u64);
        for j in 0..i {
            assert!(matches!(
                words[j as usize].cmp(&rt::vec_try_push_tests::push_word(j)),
                Ordering::Equal
            ));
        }
        let mut empty: Vec<Str> = Vec::new();
        let extra: Str = rt::vec_try_push_tests::push_word(77);
        let want_len: u64 = rt::vec_try_push_tests::push_word(77).len() as u64;
        let a1: u64 = heap_allocs();
        let res: Result<(), Str> = rt::vec_try_push_tests::try_push_str(&mut empty, extra);
        let no_alloc: bool = heap_allocs() == a1;
        let rej: bool = match res {
            Ok(..) => {
                assert!(false);
                false
            }
            Err(e) => {
                e.len() as u64 == want_len
                    && matches!(
                        e.cmp(&rt::vec_try_push_tests::push_word(77)),
                        Ordering::Equal
                    )
            }
        };
        assert!(no_alloc && rej && empty.is_empty());
        Ok(())
    });
}

// std/vec/try_push_tests.blood
#[test]
#[cfg(test)]
fn linear_payloads_move_through_ok_and_return_intact_from_err() {
    rt::testing::check(|| {
        let mut empty: Vec<rt::vec_try_push_tests::Token> = Vec::new();
        let empty_err: bool =
            match rt::try_push(&mut empty, rt::vec_try_push_tests::Token { id: 7 }) {
                Ok(..) => {
                    assert!(false);
                    false
                }
                Err(e) => rt::vec_try_push_tests::token_id(e) == 7,
            };
        let empty_len: u64 = empty.len() as u64;
        let empty_freed: bool = match rt::into_empty(empty) {
            Ok(..) => true,
            Err(rest) => {
                rest.into_iter().for_each(|t| {
                    let _ = rt::vec_try_push_tests::token_id(t);
                });
                false
            }
        };
        assert!(empty_err && empty_len == 0 && empty_freed);
        let mut b0: Vec<rt::vec_try_push_tests::Token> = Vec::new();
        let buf_err: bool = match rt::try_push(&mut b0, rt::vec_try_push_tests::Token { id: 8 }) {
            Ok(..) => {
                assert!(false);
                false
            }
            Err(e) => rt::vec_try_push_tests::token_id(e) == 8,
        };
        let b0_len: u64 = b0.len() as u64;
        let b0_freed: bool = match rt::into_empty(b0) {
            Ok(..) => true,
            Err(rest) => {
                rest.into_iter().for_each(|t| {
                    let _ = rt::vec_try_push_tests::token_id(t);
                });
                false
            }
        };
        assert!(buf_err && b0_len == 0 && b0_freed);
        let mut rb: Vec<rt::vec_try_push_tests::Token> = Vec::new();
        buf_reserve(&mut rb, 4);
        let moved_buf: bool = match rt::try_push(&mut rb, rt::vec_try_push_tests::Token { id: 9 }) {
            Ok(..) => true,
            Err(e) => {
                let _ = rt::vec_try_push_tests::token_id(e);
                false
            }
        };
        assert!(moved_buf && rb.len() == 1);
        assert_eq!(
            rt::vec_try_push_tests::token_id(rb.pop().expect("pop of an empty buffer")),
            9
        );
        let rb_freed: bool = match rt::into_empty(rb) {
            Ok(..) => true,
            Err(rest) => {
                rest.into_iter().for_each(|t| {
                    let _ = rt::vec_try_push_tests::token_id(t);
                });
                false
            }
        };
        assert!(rb_freed);
        let mut v: Vec<rt::vec_try_push_tests::Token> = Vec::with_capacity(4);
        let cap_tok: u64 = v.capacity() as u64;
        let a0: u64 = heap_allocs();
        let n: u64 = rt::vec_try_push_tests::fill_lin_vec(&mut v);
        assert!(heap_allocs() == a0 && n >= 4 && v.len() as u64 == n);
        if rt::vec_try_push_tests::is_native() {
            assert!(n == cap_tok && v.capacity() as u64 == cap_tok);
        }
        let mut left: u64 = n;
        let mut ids_ok: bool = true;
        while left > 0 {
            left = left - 1;
            let got: u64 = match v.pop() {
                Some(tok) => rt::vec_try_push_tests::token_id(tok),
                None => {
                    ids_ok = false;
                    0
                }
            };
            if got != 100 + left {
                ids_ok = false;
            }
        }
        let v_empty: bool = v.is_empty();
        let v_freed: bool = match rt::into_empty(v) {
            Ok(..) => true,
            Err(rest) => {
                rest.into_iter().for_each(|t| {
                    let _ = rt::vec_try_push_tests::token_id(t);
                });
                false
            }
        };
        assert!(ids_ok && v_empty && v_freed);
        Ok(())
    });
}

// std/vec/try_push_tests.blood
#[test]
#[cfg(test)]
fn field_projection_try_push_succeeds_within_capacity_and_fails_cleanly_when_full() {
    rt::testing::check(|| {
        let mut w: Wrap = Wrap {
            v: Vec::with_capacity(4),
        };
        let cap_w: u64 = w.v.capacity() as u64;
        let a0: u64 = heap_allocs();
        rt::vec_try_push_tests::wrap_first_try_push(&mut w);
        let n: u64 = rt::vec_try_push_tests::wrap_fill_until_full(&mut w);
        assert!(heap_allocs() == a0 && n >= 4 && w.v[0] == 7);
        if rt::vec_try_push_tests::is_native() {
            assert!(n == cap_w && w.v.capacity() as u64 == cap_w);
        }
        for i in 1..n {
            assert_eq!(w.v[i as usize], 200 + i);
        }
        Ok(())
    });
}

// std/vec/try_push_tests.blood
#[test]
#[cfg(test)]
fn u8_payloads_and_static_str_literals_push_with_zero_allocations() {
    rt::testing::check(|| {
        let mut b: Vec<u8> = Vec::new();
        let mut v: Vec<u8> = Vec::new();
        let a0: u64 = heap_allocs();
        let u8_rej: bool = rt::vec_try_push_tests::empty_u8_reject(&mut b, &mut v);
        assert!(heap_allocs() == a0 && u8_rej && b.is_empty() && v.is_empty());
        let mut rb: Vec<u8> = Vec::new();
        buf_reserve(&mut rb, 4);
        let mut rv: Vec<u8> = Vec::with_capacity(4);
        let cap_u8: u64 = rv.capacity() as u64;
        let a1: u64 = heap_allocs();
        let nb: u64 = rt::vec_try_push_tests::fill_buf_u8(&mut rb);
        let nv: u64 = rt::vec_try_push_tests::fill_vec_u8(&mut rv);
        assert!(
            heap_allocs() == a1
                && nb >= 4
                && nv >= 4
                && rb.len() as u64 == nb
                && rv.len() as u64 == nv
        );
        if rt::vec_try_push_tests::is_native() {
            assert!(nv == cap_u8 && rv.capacity() as u64 == cap_u8);
        }
        let mut sb: Vec<Str> = Vec::new();
        let mut sv: Vec<Str> = Vec::new();
        let a2: u64 = heap_allocs();
        let str_rej: bool = rt::vec_try_push_tests::empty_static_str_reject(&mut sb, &mut sv);
        assert!(heap_allocs() == a2 && str_rej && sb.is_empty() && sv.is_empty());
        let mut wb: Vec<Str> = Vec::new();
        buf_reserve(&mut wb, 2);
        let mut wv: Vec<Str> = Vec::with_capacity(2);
        let wv_cap: u64 = wv.capacity() as u64;
        let a3: u64 = heap_allocs();
        let fb: u64 = rt::vec_try_push_tests::fill_static_buf(&mut wb);
        let fv: u64 = rt::vec_try_push_tests::fill_static_vec(&mut wv);
        assert!(heap_allocs() == a3 && fb >= 2 && fv >= 2);
        if rt::vec_try_push_tests::is_native() {
            assert!(fv == wv_cap && wv.capacity() as u64 == wv_cap);
        }
        for i in 0..fb {
            if (i & 1) == 0 {
                assert_eq!(&*wb[i as usize], "static-even");
            } else {
                assert_eq!(&*wb[i as usize], "static-odd");
            }
        }
        for i in 0..fv {
            if (i & 1) == 0 {
                assert_eq!(&*wv[i as usize], "static-even");
            } else {
                assert_eq!(&*wv[i as usize], "static-odd");
            }
        }
        Ok(())
    });
}
