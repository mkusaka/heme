//! Translated from `std.test_temp_dir_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/temp_dir_tests.blood
#[cfg(test)]
/// Creates a temporary directory under `base`, registers `defer TempDir.close_quiet`, writes one
/// file into it and then fails: a test reads back that the cleanup ran on the early exit.
#[cfg(test)]
pub(crate) fn fail_after_creating(base: &str) -> Result<Str, rt::OneOf2<IoError, NotFound>> {
    let d: TempDir = rt::TempDir::new_in(base, "bail").map_err(rt::OneOf2::A)?;
    let mut d_scope = Scoped::new(d, rt::TempDir::close_quiet);
    let d = &mut *d_scope;
    rt::sys::fs::write(
        &rt::TempDir::join(d, "leaf.txt").map_err(rt::OneOf2::A)?,
        &"kept".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    Err(rt::OneOf2::B(NotFound {}))
}

// std/test/temp_dir_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_temp_dir_backslash_traversal(d: &TempDir) {
    for &bad in ["a\\..\\b", "..\\a", "a\\..", "a/..\\b", "a\\../b"].iter() {
        assert!(
            (match 'try_2: {
                let _ = match rt::TempDir::join(d, bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
    }
    for &good in ["a\\b\\c", "a\\file..txt"].iter() {
        let ok: bool = match 'try_4: {
            let _ = match rt::TempDir::join(d, good) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        assert!(ok);
    }
}
