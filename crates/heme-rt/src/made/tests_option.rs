//! Translated from `std.tests.option`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/option_tests.blood
#[test]
#[cfg(test)]
fn option_unwrap_or_returns_the_held_scalar_or_fallback_for_both_dot_and_qualified_calls() {
    rt::testing::check(|| {
        let some: Option<u64> = Some(42);
        let none: Option<u64> = None;
        assert_eq!(some.unwrap_or(7), 42);
        assert_eq!(none.unwrap_or(7), 7);
        assert!(Some(-15).unwrap_or(99) == -15);
        assert!(None.unwrap_or(99) == 99);
        let d: Option<Str> = Default::default();
        assert!(d.is_none() && !d.is_some());
        assert_eq!(&*d.unwrap_or(Str::lit("default-str")), "default-str");
        Ok(())
    });
}

// std/option_tests.blood
#[test]
#[cfg(test)]
fn option_unwrap_or_moves_non_clone_heap_owners_with_zero_allocations_and_drops_unused_fallbacks() {
    rt::testing::check(|| {
        let present: Option<OwnedNote> = Some(rt::option_tests::make_note(7, "alpha"));
        let fb1 = rt::option_tests::make_note(91, "unused-fallback");
        let absent: Option<OwnedNote> = None;
        let fb2 = rt::option_tests::make_note(13, "used-fallback");
        let (id1, len1, id2, len2) =
            rt::option_tests::unwrap_or_zero_alloc(present, fb1, absent, fb2);
        assert!(id1 == 7 && len1 == 38 + 3);
        assert!(id2 == 13 && len2 == 46 + 3);
        Ok(())
    });
}

// std/option_tests.blood
#[test]
#[cfg(test)]
fn option_take_leaves_none_and_returns_the_prior_value_for_copy_owned_str_and_linear_types() {
    rt::testing::check(|| {
        // Copy: None and Some, plus repeat take.
        // Copy: None and Some, plus repeat take.
        let mut n_u64: Option<u64> = None;
        assert!(rt::option_::take(&mut n_u64).is_none());
        assert!(n_u64.is_none());
        let mut s_u64: Option<u64> = Some(42);
        assert!(rt::option_::take(&mut s_u64) == Some(42));
        assert!(s_u64.is_none());
        assert!(rt::option_::take(&mut s_u64).is_none());
        // Owned str: inline and heap-backed (> 23 bytes).
        // Owned str: inline and heap-backed (> 23 bytes).
        let mut n_str: Option<Str> = None;
        assert!(rt::option_::take(&mut n_str).is_none());
        let mut short_s: Option<Str> = Some(Str::lit("hi"));
        assert!(rt::option_::take(&mut short_s) == Some(Str::lit("hi")));
        assert!(short_s.is_none());
        let long_val = rt::str_concat("option-take-heap-string-", "beyond-twenty-three-bytes");
        let mut long_s: Option<Str> = Some(long_val);
        let taken_s = rt::option_::take(&mut long_s);
        assert!(long_s.is_none());
        assert!(
            taken_s
                == Some(Str::lit(
                    "option-take-heap-string-beyond-twenty-three-bytes"
                ))
        );
        // Linear struct: None and Some, both returned value and emptied slot consumed cleanly.
        // Linear struct: None and Some, both returned value and emptied slot consumed cleanly.
        let mut n_tok: Option<Tok> = None;
        let taken_none = rt::option_::take(&mut n_tok);
        let n_empty = n_tok.is_none();
        let n_got = rt::option_tests::get_tok_or_zero(taken_none);
        let n_rem = rt::option_tests::get_tok_or_zero(n_tok);
        assert!(n_empty && n_got == 0 && n_rem == 0);
        let mut s_tok: Option<Tok> = Some(Tok { n: 77 });
        let taken_some = rt::option_::take(&mut s_tok);
        let s_empty = s_tok.is_none();
        let s_got = rt::option_tests::get_tok_or_zero(taken_some);
        let s_rem = rt::option_tests::get_tok_or_zero(s_tok);
        assert!(s_empty && s_got == 77 && s_rem == 0);
        // Zero-allocation move for Copy, owned str, and linear payloads.
        // Zero-allocation move for Copy, owned str, and linear payloads.
        let heap_s = rt::str_concat("zero-alloc-option-take-", "payload-over-inline-cap");
        let (r1, r2, r3, emptied) =
            rt::option_tests::option_take_zero_alloc(Some(9), Some(heap_s), Some(Tok { n: 13 }));
        assert!(r1 == 9 && r2 == 46 && r3 == 13 && emptied);
        Ok(())
    });
}
