//! Translated from `std.vec_try_push_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn empty_zero_alloc() {
    let _budget = AllocBudget::new(0);
    let mut b: Vec<u64> = Vec::new();
    let be: bool = match rt::try_push(&mut b, 42) {
        Ok(..) => false,
        Err(e) => e == 42,
    };
    let mut v: Vec<u64> = Vec::new();
    let ve: bool = match rt::try_push(&mut v, 42) {
        Ok(..) => false,
        Err(e) => e == 42,
    };
    assert!(be && ve && b.is_empty() && v.is_empty());
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_buf_u64(b: &mut Vec<u64>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut rej: u64 = 0;
    let mut guard: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let ok: bool = match rt::try_push(b, 1000 + n) {
            Ok(..) => true,
            Err(e) => {
                rej = e;
                false
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(
        full && n >= 4
            && n < rt::vec_try_push_tests::FILL_GUARD
            && rej == 1000 + n
            && b.len() as u64 == n
    );
    for i in 0..n {
        assert_eq!(b[i as usize], 1000 + i);
    }
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_vec_u64(v: &mut Vec<u64>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut rej: u64 = 0;
    let mut guard: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let ok: bool = match rt::try_push(v, 1000 + n) {
            Ok(..) => true,
            Err(e) => {
                rej = e;
                false
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(
        full && n >= 4
            && n < rt::vec_try_push_tests::FILL_GUARD
            && rej == 1000 + n
            && v.len() as u64 == n
    );
    for i in 0..n {
        assert_eq!(v[i as usize], 1000 + i);
    }
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn is_native() -> bool {
    rt::perf::steps() == 0
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pop_retry_buf(b: &mut Vec<u64>, n: u64) {
    let _budget = AllocBudget::new(0);
    let last: u64 = b.pop().expect("pop of an empty buffer");
    assert!(last == 1000 + n - 1 && b.len() as u64 == n - 1);
    let ok: bool = match rt::try_push(b, 5000) {
        Ok(..) => true,
        Err(e) => {
            assert_eq!(e, 5000);
            false
        }
    };
    assert!(ok && b.len() as u64 == n && b[(n - 1) as usize] == 5000);
    let rej: bool = match rt::try_push(b, 5001) {
        Ok(..) => {
            assert!(false);
            false
        }
        Err(e) => e == 5001,
    };
    let keep: u64 = n - 1;
    assert!(rej && b.len() as u64 == n && b[(n - 1) as usize] == 5000);
    for i in 0..keep {
        assert_eq!(b[i as usize], 1000 + i);
    }
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pop_retry_vec(v: &mut Vec<u64>, n: u64) {
    let _budget = AllocBudget::new(0);
    let last: u64 = v.pop().ok_or(NotFound {}).unwrap_or(0);
    assert!(last == 1000 + n - 1 && v.len() as u64 == n - 1);
    let ok: bool = match rt::try_push(v, 5000) {
        Ok(..) => true,
        Err(e) => {
            assert_eq!(e, 5000);
            false
        }
    };
    assert!(ok && v.len() as u64 == n && v[(n - 1) as usize] == 5000);
    let rej: bool = match rt::try_push(v, 5001) {
        Ok(..) => {
            assert!(false);
            false
        }
        Err(e) => e == 5001,
    };
    let keep: u64 = n - 1;
    assert!(rej && v.len() as u64 == n && v[(n - 1) as usize] == 5000);
    for i in 0..keep {
        assert_eq!(v[i as usize], 1000 + i);
    }
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const FILL_GUARD: u64 = 4096;

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_word(i: u64) -> Str {
    let mut s: Str = Str::lit("try-push-heap-item-0123456789abcdef-");
    rt::text::push_u64(&mut s, i);
    s
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn try_push_str(v: &mut Vec<Str>, s: Str) -> Result<(), Str> {
    let _budget = AllocBudget::new(0);
    rt::try_push(v, s)
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_lin_vec(v: &mut Vec<rt::vec_try_push_tests::Token>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut guard: u64 = 0;
    let mut got: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let ok: bool = match rt::try_push(v, rt::vec_try_push_tests::Token { id: 100 + n }) {
            Ok(..) => true,
            Err(e) => {
                got = rt::vec_try_push_tests::token_id(e);
                false
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(full && n >= 4 && n < rt::vec_try_push_tests::FILL_GUARD && got == 100 + n);
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn token_id(t: rt::vec_try_push_tests::Token) -> u64 {
    let rt::vec_try_push_tests::Token { id } = t;
    id
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wrap_fill_until_full(w: &mut Wrap) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = w.v.len() as u64;
    let mut full: bool = false;
    let mut guard: u64 = 0;
    let mut rej: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let ok: bool = match rt::try_push(&mut w.v, 200 + n) {
            Ok(..) => true,
            Err(e) => {
                rej = e;
                false
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(
        full && n >= 4
            && n < rt::vec_try_push_tests::FILL_GUARD
            && rej == 200 + n
            && w.v.len() as u64 == n
    );
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wrap_first_try_push(w: &mut Wrap) {
    let _budget = AllocBudget::new(0);
    let ok: bool = match rt::try_push(&mut w.v, 7) {
        Ok(..) => true,
        Err(e) => {
            assert_eq!(e, 7);
            false
        }
    };
    assert!(ok && w.v.len() == 1 && w.v[0] == 7);
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn empty_static_str_reject(b: &mut Vec<Str>, v: &mut Vec<Str>) -> bool {
    let _budget = AllocBudget::new(0);
    let be: bool = match rt::try_push(b, Str::lit("static")) {
        Ok(..) => false,
        Err(e) => e == "static",
    };
    let ve: bool = match rt::try_push(v, Str::lit("static")) {
        Ok(..) => false,
        Err(e) => e == "static",
    };
    be && ve
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn empty_u8_reject(b: &mut Vec<u8>, v: &mut Vec<u8>) -> bool {
    let _budget = AllocBudget::new(0);
    let be: bool = match rt::try_push(b, 7) {
        Ok(..) => false,
        Err(e) => e == 7,
    };
    let ve: bool = match rt::try_push(v, 7) {
        Ok(..) => false,
        Err(e) => e == 7,
    };
    be && ve
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_buf_u8(b: &mut Vec<u8>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut rej: u8 = 0;
    let mut guard: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let byte: u8 = ((0x81 + n * 37) & 255) as u8;
        let ok: bool = match rt::try_push(b, byte) {
            Ok(..) => true,
            Err(e) => {
                assert_eq!(e, byte);
                rej = e;
                false
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(
        full && n >= 4
            && n < rt::vec_try_push_tests::FILL_GUARD
            && rej == ((0x81 + n * 37) & 255) as u8
            && b.len() as u64 == n
    );
    for i in 0u64..n {
        assert_eq!(b[i as usize], ((0x81 + i * 37) & 255) as u8);
    }
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_static_buf(b: &mut Vec<Str>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut guard: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let ok: bool = if (n & 1) == 0 {
            match rt::try_push(b, Str::lit("static-even")) {
                Ok(..) => true,
                Err(e) => {
                    assert_eq!(&*e, "static-even");
                    false
                }
            }
        } else {
            match rt::try_push(b, Str::lit("static-odd")) {
                Ok(..) => true,
                Err(e) => {
                    assert_eq!(&*e, "static-odd");
                    false
                }
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(full && n >= 2 && n < rt::vec_try_push_tests::FILL_GUARD && b.len() as u64 == n);
    for i in 0u64..n {
        if (i & 1) == 0 {
            assert_eq!(&*b[i as usize], "static-even");
        } else {
            assert_eq!(&*b[i as usize], "static-odd");
        }
    }
    let rej: bool = match rt::try_push(b, Str::lit("static-rejected")) {
        Ok(..) => {
            assert!(false);
            false
        }
        Err(e) => e == "static-rejected",
    };
    assert!(rej && b.len() as u64 == n);
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_static_vec(v: &mut Vec<Str>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut guard: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let ok: bool = if (n & 1) == 0 {
            match rt::try_push(v, Str::lit("static-even")) {
                Ok(..) => true,
                Err(e) => {
                    assert_eq!(&*e, "static-even");
                    false
                }
            }
        } else {
            match rt::try_push(v, Str::lit("static-odd")) {
                Ok(..) => true,
                Err(e) => {
                    assert_eq!(&*e, "static-odd");
                    false
                }
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(full && n >= 2 && n < rt::vec_try_push_tests::FILL_GUARD && v.len() as u64 == n);
    for i in 0u64..n {
        if (i & 1) == 0 {
            assert_eq!(&*v[i as usize], "static-even");
        } else {
            assert_eq!(&*v[i as usize], "static-odd");
        }
    }
    let rej: bool = match rt::try_push(v, Str::lit("static-rejected")) {
        Ok(..) => {
            assert!(false);
            false
        }
        Err(e) => e == "static-rejected",
    };
    assert!(rej && v.len() as u64 == n);
    n
}

// std/vec/try_push_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_vec_u8(v: &mut Vec<u8>) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut n: u64 = 0;
    let mut full: bool = false;
    let mut rej: u8 = 0;
    let mut guard: u64 = 0;
    while !full && guard < rt::vec_try_push_tests::FILL_GUARD {
        let byte: u8 = ((0x81 + n * 37) & 255) as u8;
        let ok: bool = match rt::try_push(v, byte) {
            Ok(..) => true,
            Err(e) => {
                assert_eq!(e, byte);
                rej = e;
                false
            }
        };
        if ok {
            n = n + 1;
        } else {
            full = true;
        }
        guard = guard + 1;
    }
    assert!(
        full && n >= 4
            && n < rt::vec_try_push_tests::FILL_GUARD
            && rej == ((0x81 + n * 37) & 255) as u8
            && v.len() as u64 == n
    );
    for i in 0u64..n {
        assert_eq!(v[i as usize], ((0x81 + i * 37) & 255) as u8);
    }
    n
}

// std/vec/try_push_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct Token {
    pub id: u64,
}
