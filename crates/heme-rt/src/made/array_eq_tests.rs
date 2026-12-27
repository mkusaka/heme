//! Translated from `std.array_eq_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/slice_array_eq_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn uuid(last: u8) -> [u8; 16] {
    let mut u: [u8; 16] = [0u8; 16];
    u[0] = 0xa5;
    u[15] = last;
    u
}

// std/slice_array_eq_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

// std/slice_array_eq_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn same_eq<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

// std/slice_array_eq_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pair(a: u8, b: u8) -> Vec<u8> {
    let v: Vec<u8> = vec![a, b];
    v
}
