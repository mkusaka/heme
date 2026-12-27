//! Translated from `std.text_float_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/float_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shortest_compact_f64(x: f64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f64_shortest_compact(&mut out, x);
    out
}

// std/text/float_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn shortest_f64(x: f64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_f64_shortest(&mut out, x);
    out
}

// std/text/float_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_shortest_compact(x: f64) -> Result<(), Malformed> {
    let full: Str = rt::text_float_tests::shortest_f64(x);
    let got: Str = rt::text_float_tests::shortest_compact_f64(x);
    let expected: Str = if full.ends_with(".0") {
        Str::from(&full[..full.len() - 2])
    } else {
        full.clone()
    };
    assert_eq!(&*got, &*expected);
    if x.is_nan() {
        assert_eq!(&*got, "NaN");
        Ok(())
    } else if x == 1.0 / 0.0 || x == -1.0 / 0.0 {
        assert_eq!(
            &*got,
            &*(if x > 0.0 {
                Str::lit("inf")
            } else {
                Str::lit("-inf")
            })
        );
        Ok(())
    } else {
        let back: f64 = rt::num::parse_f64(&got)?;
        assert_eq!(back.to_bits(), x.to_bits());
        Ok(())
    }
}

// std/text/float_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fmt_f64_inline_fast_zero_alloc(below64: f64) -> (Str, Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let f1: Str = rt::text::fmt_f64_fixed(-12345.678901, 6);
    let f2: Str = rt::text::fmt_f64_fixed(18.0, 18);
    let f3: Str = rt::text::fmt_f64_fixed(-below64, 0);
    let mut f4: Str = Str::new();
    rt::text::push_f64_trimmed(&mut f4, -0.0009765625, 18);
    (f1, f2, f3, f4)
}

// std/text/float_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fmt_f64_sci_inline_zero_alloc() -> (Str, Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let a: Str = rt::text::fmt_f64_sci(-12345.678901, 6);
    let b: Str = rt::text::fmt_f64_sci(0.0, 2);
    let c: Str = rt::text::fmt_f64_sci(f64::from_bits(1), 15);
    let d: Str = rt::text::fmt_f64_sci(f64::from_bits(0x7fef_ffff_ffff_ffff), 2);
    (a, b, c, d)
}

// std/text/float_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fmt_f64_ties_even_inline_zero_alloc() -> (Str, Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let a: Str = rt::text::fmt_f64_fixed_ties_even(12.25, 1);
    let b: Str = rt::text::fmt_f64_fixed_ties_even(-0.5, 0);
    let c: Str = rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3ec0_0000_0000_0000), 18);
    let d: Str = rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3e10_0000_0000_0000), 18);
    (a, b, c, d)
}
