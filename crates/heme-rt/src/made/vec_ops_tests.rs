//! Translated from `std.vec_ops_tests`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/ops_tests.blood
#[cfg(test)]
/// Whether `sort_u64` puts `v` in the comparison sort's order, keeping every item.
#[cfg(test)]
pub(crate) fn agrees(v: &mut Vec<u64>) -> bool {
    let want: Vec<u64> = rt::vec_ops_tests::reference(v);
    v.sort_unstable();
    if v.len() != want.len() {
        return false;
    }
    {
        let mut i: u64 = 0;
        loop {
            if i == v.len() as u64 {
                break true;
            } else if v[i as usize] != want[i as usize] {
                break false;
            } else {
                {
                    i = i + 1;
                    continue;
                };
            }
        }
    }
}

// std/vec/ops_tests.blood
#[cfg(test)]
/// Whether `v` holds exactly `long_strs(tag, 0, n)`, in order.
#[cfg(test)]
pub(crate) fn holds_long(v: &Vec<Str>, tag: &str, n: u64) -> bool {
    if v.len() as u64 != n {
        return false;
    }
    for i in 0..n {
        if v[i as usize] != rt::text(&[&tag, &"-owned-heap-string-payload-", &i, &"-0123456789"]) {
            return false;
        }
    }
    true
}

// std/vec/ops_tests.blood
#[cfg(test)]
/// `n` owned strings past the 23-byte inline limit, tagged `tag` and numbered from `from`.
#[cfg(test)]
pub(crate) fn long_strs(tag: &str, from: u64, n: u64) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::with_capacity(n as usize);
    let end: u64 = from + n;
    for i in from..end {
        out.push(rt::text(&[
            &tag,
            &"-owned-heap-string-payload-",
            &i,
            &"-0123456789",
        ]));
    }
    out
}

// std/vec/ops_tests.blood
#[cfg(test)]
/// `v` copied and sorted by comparison: the order `sort_u64` must match.
#[cfg(test)]
pub(crate) fn reference(v: &Vec<u64>) -> Vec<u64> {
    let mut r: Vec<u64> = Vec::new();
    for i in 0..v.len() as u64 {
        r.push(v[i as usize]);
    }
    r.sort();
    r
}
