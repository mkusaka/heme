//! Translated from `std.text_fmt_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static FMT_QUOTED_ESCAPED_CONST: std::sync::LazyLock<Str> = std::sync::LazyLock::new(|| {
    rt::text::fmt_quoted("plain_café_0123456789_\"\\\n\r\t\u{0}\u{1}\u{1f}\u{7f}_😀")
});

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static FMT_QUOTED_LONG_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::fmt_quoted("1234567890123456789012"));

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static FMT_QUOTED_SHORT_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::fmt_quoted("123456789012345678901"));

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fmt_quoted_inline_budget(x: &str) -> Str {
    let _budget = AllocBudget::new(0);
    rt::text::fmt_quoted(x)
}

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fmt_quoted_single_alloc_budget(x: &str) -> Str {
    let _budget = AllocBudget::new(1);
    rt::text::fmt_quoted(x)
}

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static FMT_QUOTED_SHORT_ESCAPED_CONST: std::sync::LazyLock<Str> =
    std::sync::LazyLock::new(|| rt::text::fmt_quoted("a\"\\\n\u{0}\u{1f}\u{7f}é"));

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_quoted_parity(x: &str) {
    let mut via_push: Str = Str::new();
    rt::text::push_quoted(&mut via_push, x);
    assert_eq!(&*rt::text::fmt_quoted(x), &*via_push);
    let mut prefixed: Str = Str::lit("k=");
    rt::text::push_quoted(&mut prefixed, x);
    assert_eq!(&*prefixed, &*rt::text(&[&"k=", &via_push]));
}

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fmt_quoted_short_zero_alloc(
    s21: &str,
    e23_n: &str,
    e23_x: &str,
) -> (Str, Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let r1: Str = rt::text::fmt_quoted(s21);
    let r2: Str = rt::text::fmt_quoted(e23_n);
    let r3: Str = rt::text::fmt_quoted(e23_x);
    let mut ps: Str = Str::lit("p=");
    rt::text::push_quoted(&mut ps, "hi\n!");
    (r1, r2, r3, ps)
}

// std/text/fmt_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_pad_sso_zero_alloc(zr: u32, sp: u32) -> (Str, Str) {
    let _budget = AllocBudget::new(0);
    let mut r1: Str = Str::new();
    rt::text::push_pad_start(&mut r1, "42", 23, zr);
    let mut r2: Str = Str::new();
    rt::text::push_pad_end(&mut r2, "café", 22, sp);
    (r1, r2)
}
