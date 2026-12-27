//! Translated from `std.text_split_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/split_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_join(parts: &Vec<Str>, sep: &str) {
    let want: Str = rt::text_split_tests::ref_join(parts, sep);
    let got: Str = rt::text::join(parts, sep);
    assert!(got.len() == want.len() && got == want);
}

// std/text/split_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_token(seed: u64, len: u64) -> Str {
    let alphabet: Str =
        Str::lit("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_");
    let mut out: Str = Str::new();
    let mut x: u64 = seed.wrapping_add(1);
    for _i in 0..len {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let at: u64 = (x >> 40u64) % 64;
        out.push_str(&alphabet[at as usize..at.wrapping_add(1) as usize]);
    }
    out
}

// std/text/split_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_join(parts: &Vec<Str>, sep: &str) -> Str {
    let mut out: Str = Str::new();
    for i in 0..parts.len() as u64 {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(&parts[i as usize]);
    }
    out
}
