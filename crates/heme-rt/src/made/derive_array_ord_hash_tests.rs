//! Translated from `std.derive_array_ord_hash_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/meta/derive_array_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_strict_order<T: PartialEq + Ord + rt::Hash>(xs: &[T]) {
    let n: u64 = xs.len() as u64;
    for i in 0u64..n {
        assert!(xs[i as usize] == xs[i as usize]);
        assert!(xs[i as usize].cmp(&xs[i as usize]) == Ordering::Equal);
        assert_eq!(
            rt::Hash::hash(&xs[i as usize]),
            rt::Hash::hash(&xs[i as usize])
        );
        for j in i + 1..n {
            assert!(xs[i as usize] != xs[j as usize]);
            assert!(xs[i as usize].cmp(&xs[j as usize]) == Ordering::Less);
            assert!(xs[j as usize].cmp(&xs[i as usize]) == Ordering::Greater);
            for k in j + 1..n {
                assert!(xs[i as usize].cmp(&xs[k as usize]) == Ordering::Less);
            }
        }
    }
}
