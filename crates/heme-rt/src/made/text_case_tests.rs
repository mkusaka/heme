//! Translated from `std.text_case_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/case_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lower_at_most_one_alloc(s: &str) -> Str {
    let _budget = AllocBudget::new(1);
    rt::text::lower(s)
}

// std/text/case_tests.blood
#[cfg(test)]
/// Builds a `total`-byte ASCII string of non-alpha bytes (`@`, `[`, `_`, backtick, `{`, `]`, `0`,
/// `9`) with `piece` spliced at `at` (or pure filler when `at >= total`).
#[cfg(test)]
pub(crate) fn fold_hay(total: u64, at: u64, piece: &str) -> Str {
    let base: Str = rt::text::repeat("@[_`{]09", 8);
    if at >= total {
        return rt::str_concat(&base[..total as usize], "");
    }
    let head: Str = rt::str_concat(&base[..at as usize], piece);
    let after: u64 = at + piece.len() as u64;
    rt::str_concat(&head, &base[after as usize..total as usize])
}

// std/text/case_tests.blood
#[cfg(test)]
/// Runs `std.text.find_fold_from` and maps `NotFound` to `999u64`.
#[cfg(test)]
pub(crate) fn fold_pos(s: &str, needle: &str, from: u64) -> u64 {
    rt::text::find_fold_from(s, needle, from).unwrap_or(999)
}

// std/text/case_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn text_sso_zero_alloc_ok(s: &str, parts: &Vec<Str>) -> bool {
    let _budget = AllocBudget::new(0);
    rt::text::ascii_lower_str(s) == "hello, world! 123"
        && rt::text::ascii_upper_str(s) == "HELLO, WORLD! 123"
        && rt::text::lower(s) == "hello, world! 123"
        && rt::text::upper(s) == "HELLO, WORLD! 123"
        && rt::text::repeat("ab", 10) == "abababababababababab"
        && rt::text::repeat("xyz", 6) == "xyzxyzxyzxyzxyzxyz"
        && rt::text::replace(s, "l", "x") == "Hexxo, Worxd! 123"
        && rt::text::replace(s, "l", "") == "Heo, Word! 123"
        && rt::text::join(parts, ",") == "foo,bar,baz"
}

// std/text/case_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_short_case_zero_alloc() {
    let _budget = AllocBudget::new(0);
    let r1: Str = rt::text::lower("X-Custom-Header-Key-123");
    let r2: Str = rt::text::upper("x-custom-header-key-123");
    let r3: Str = rt::text::ascii_lower_str("0123456789ABCDEFÉ");
    assert!(r1.len() == 23 && r2.len() == 23 && r3 == "0123456789abcdefÉ");
}

// std/text/case_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn camel_case_inline_zero_alloc() -> (Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let r1: Str = rt::text::camel_case("ByteSlice", b'_');
    let r2: Str = rt::text::camel_case("ABCDEFGHIJKL", b'_');
    let r3: Str = rt::text::camel_case("abcdefghijklmnopqrstuvw", b'_');
    (r1, r2, r3)
}

// std/text/case_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn join_inline_zero_alloc(
    p2: &Vec<Str>,
    p4: &Vec<Str>,
    p23: &Vec<Str>,
) -> (Str, Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let r1: Str = rt::text::join(p2, "::");
    let r2: Str = rt::text::join(p4, "");
    let r3: Str = rt::text::join(p4, ", ");
    let r4: Str = rt::text::join(p23, "::");
    (r1, r2, r3, r4)
}

// std/text/case_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_ascii_upper_sso_zero_alloc() -> bool {
    let _budget = AllocBudget::new(0);
    rt::text::ascii_upper_str("") == ""
        && rt::text::ascii_upper_str("ALREADY_UPPER_123") == "ALREADY_UPPER_123"
        && rt::text::ascii_upper_str("0123456789abcde") == "0123456789ABCDE"
        && rt::text::ascii_upper_str("0123456789abcdef") == "0123456789ABCDEF"
        && rt::text::ascii_upper_str("x-custom-header-key-123") == "X-CUSTOM-HEADER-KEY-123"
}
