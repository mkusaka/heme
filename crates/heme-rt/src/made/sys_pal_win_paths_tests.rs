//! Translated from `std.sys.pal_win_paths_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/paths_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn walk_offline(flavor: PathFlavor, base: &str, path: &str) -> Str {
    let mut w: ResolveWalk = rt::path::resolve_start_in(flavor, base, path);
    loop {
        match rt::path::resolve_next(&mut w) {
            None => break rt::path::resolve_finish(&w),
            Some(..) => continue,
        }
    }
}

// std/sys/pal/win/paths_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn join_wide_utf8(base: &str, rel: &str) -> Result<Str, Utf16Invalid> {
    let base_w: Vec<u16> = rt::sys::utf8_to_utf16_nul(base);
    let got: Vec<u16> = rt::sys::win_join_wide_path(&base_w, rel);
    assert!(!got.is_empty() && got[got.len() - 1] == 0);
    rt::sys::utf16_to_utf8(&got)
}
