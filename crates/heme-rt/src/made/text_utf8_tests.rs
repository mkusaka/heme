//! Translated from `std.text_utf8_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/utf8_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn utf8_zero_alloc_check(long_utf8: &str) -> bool {
    let _budget = AllocBudget::new(0);
    let lens_ok: bool = rt::text::scalar_len(0x41) == 1
        && rt::text::scalar_len(0xc3) == 2
        && rt::text::scalar_len(0xe2) == 3
        && rt::text::scalar_len(0xf0) == 4;
    let scalars_ok: bool = rt::text::scalar_char(1, 1, 65, true) == rt::text::Char(65)
        && rt::text::scalar_char(2, 2, 233, true) == rt::text::Char(233)
        && rt::text::scalar_char(3, 3, 8364, true) == rt::text::Char(8364)
        && rt::text::scalar_char(4, 4, 128512, true) == rt::text::Char(128512)
        && rt::text::scalar_char(3, 3, 55296, true) == rt::text::Char(65533)
        && rt::text::scalar_char(2, 2, 47, true) == rt::text::Char(65533)
        && rt::text::scalar_char(4, 4, 1114112, true) == rt::text::Char(65533)
        && rt::text::scalar_char(3, 3, 8364, false) == rt::text::Char(65533)
        && rt::text::scalar_char(3, 2, 130, true) == rt::text::Char(65533);
    let short: Str = Str::lit("aé€😀");
    let d1: Decoded = rt::text::decode_char(&short, 0);
    let d2: Decoded = rt::text::decode_char(&short, 1);
    let d3: Decoded = rt::text::decode_char(&short, 3);
    let d4: Decoded = rt::text::decode_char(&short, 6);
    let db: Decoded = rt::text::decode_char_bounded(&short, 3, 5);
    let short_ok: bool = rt::text::char_count(&short) == 4
        && rt::text::is_char_boundary(&short, 0)
        && !rt::text::is_char_boundary(&short, 2)
        && rt::text::is_char_boundary(&short, 6)
        && rt::text::floor_char_boundary(&short, 8) == 6
        && d1.c == rt::text::Char(97)
        && d1.len == 1
        && d2.c == rt::text::Char(233)
        && d2.len == 2
        && d3.c == rt::text::Char(8364)
        && d3.len == 3
        && d4.c == rt::text::Char(128512)
        && d4.len == 4
        && db.c == rt::text::Char(65533)
        && db.len == 2;
    // Zero-alloc chars(s) on long owned strings is covered separately below.
    // Zero-alloc chars(s) on long owned strings is covered separately below.
    let dl: Decoded = rt::text::decode_char(long_utf8, 1);
    let long_ok: bool = rt::text::char_count(long_utf8) == 16
        && !rt::text::is_char_boundary(long_utf8, 2)
        && rt::text::floor_char_boundary(long_utf8, 5) == 3
        && dl.c == rt::text::Char(233)
        && dl.len == 2;
    lens_ok && scalars_ok && short_ok && long_ok
}

// std/text/utf8_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sub_get_view(v: &str, from: u64, to: u64) -> Option<&str> {
    rt::text::get_view(v, from, to)
}

// std/text/utf8_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn view_eq(opt: Option<&str>, want: &str) -> bool {
    if let Some(v) = opt { v == want } else { false }
}

// std/text/utf8_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn get_view_zero_alloc_check(long_utf8: &str) -> bool {
    let _budget = AllocBudget::new(0);
    let ok_lit: bool = rt::text_utf8_tests::view_eq(rt::text::get_view("aé€😀", 1, 10), "é€😀")
        && matches!(rt::text::get_view("aé€😀", 1, 7), None);
    let ok_long: bool =
        rt::text_utf8_tests::view_eq(rt::text::get_view(long_utf8, 10, 40), "aé€😀aé€😀aé€😀")
            && rt::text_utf8_tests::view_eq(rt::text::get_view(long_utf8, 40, 40), "")
            && matches!(rt::text::get_view(long_utf8, 12, 40), None)
            && matches!(rt::text::get_view(long_utf8, 10, 39), None)
            && matches!(rt::text::get_view(long_utf8, 30, 10), None)
            && matches!(rt::text::get_view(long_utf8, 0, 41), None);
    let sub = &long_utf8[10..40];
    let ok_sub: bool = rt::text_utf8_tests::view_eq(rt::text::get_view(sub, 3, 10), "€😀")
        && matches!(rt::text::get_view(sub, 4, 10), None);
    ok_lit && ok_long && ok_sub
}
