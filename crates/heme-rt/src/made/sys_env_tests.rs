//! Translated from `std.sys.env_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_str_bytes(s: &str) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(s.len());
    rt::push_bytes(&mut b, s.as_bytes());
    b
}

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn patch_set_err(k: &str, v: &str) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::EnvPatch::new().set(k, v) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn set_bytes_err(k: &[u8], v: &[u8]) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::EnvMap::empty_in(EnvCase::Exact).set_bytes(k, v) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn set_err(k: &str, v: &str) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::EnvMap::empty_in(EnvCase::Exact).set(k, v) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_bytes(xs: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(xs.len());
    rt::push_bytes(&mut b, xs);
    b
}

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn opt_bytes_eq(got: &Option<Bytes>, want: &[u8]) -> bool {
    match got {
        Some(b) => rt::bytes::eq(b, want),
        None => false,
    }
}
