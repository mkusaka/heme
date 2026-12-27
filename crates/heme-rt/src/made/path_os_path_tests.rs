//! Translated from `std.path.os_path_tests`.
pub use crate::made::types::*;
use crate::path::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path/os_path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stem_is(s: &str, expected: Option<&[u8]>) -> bool {
    let p: OsPath = rt::OsPath::from_str(s);
    rt::path::os_path_tests::opt_bytes_eq(p.file_stem(), expected)
}

// std/path/os_path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_posix_parts(
    s: &str,
    parent: &Option<Str>,
    name: &Option<Str>,
    ext: &Option<Str>,
) {
    let px = PathFlavor::Posix;
    let p = rt::OsPath::from_str(s);
    assert!(rt::path::is_abs(s) == p.is_absolute_in(px));
    assert!(rt::path::parent(s).ok() == *parent);
    assert!(rt::path::file_name(s).ok() == *name);
    assert!(rt::path::extension(s).ok() == *ext);
    assert!(rt::path::os_path_tests::posix_part_matches(
        p.parent_in(px),
        parent
    ));
    assert!(rt::path::os_path_tests::posix_part_matches(
        p.file_name_in(px),
        name
    ));
    assert!(rt::path::os_path_tests::posix_part_matches(
        p.extension_in(px),
        ext
    ));
}

// std/path/os_path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn opt_bytes_eq(got: Option<&[u8]>, expected: Option<&[u8]>) -> bool {
    match got {
        Some(g) => match expected {
            Some(e) => rt::bytes::eq(g, e),
            None => false,
        },
        None => matches!(expected, None),
    }
}

// std/path/os_path_tests.blood
#[cfg(test)]
/// Simple component-vector reference oracle for raw-byte lexical normalization.
#[cfg(test)]
pub(crate) fn ref_normalize_bytes(raw: &[u8]) -> Bytes {
    let abs: bool = !raw.is_empty() && raw[0] == b'/';
    let mut parts: Vec<Bytes> = Vec::new();
    let mut i: u64 = 0;
    while i < raw.len() as u64 {
        if raw[i as usize] == b'/' {
            i += 1;
        } else {
            let mut j: u64 = i;
            while j < raw.len() as u64 && raw[j as usize] != b'/' {
                j += 1;
            }
            let seg = &raw[i as usize..j as usize];
            if seg.len() == 1 && seg[0] == b'.' {
            } else if seg.len() == 2 && seg[0] == b'.' && seg[1] == b'.' {
                let len: u64 = parts.len() as u64;
                if len > 0 && !rt::bytes::eq(&parts[(len - 1) as usize], b"..") {
                    parts.truncate((len - 1) as usize);
                } else if !abs {
                    let mut dd: Bytes = Bytes::with_capacity(2);
                    rt::push_bytes(&mut dd, "..".as_bytes());
                    parts.push(dd);
                }
            } else {
                let mut item: Bytes = Bytes::with_capacity(seg.len());
                rt::push_bytes(&mut item, seg);
                parts.push(item);
            }
            i = j;
        }
    }
    let mut out: Bytes = Bytes::new();
    if parts.is_empty() {
        rt::push_byte(&mut out, if abs { b'/' } else { b'.' });
        return out;
    }
    for k in 0..parts.len() as u64 {
        if abs || k > 0 {
            rt::push_byte(&mut out, b'/');
        }
        rt::push_bytes(&mut out, &parts[k as usize]);
    }
    out
}

// std/path/os_path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn os_path_readers_zero_alloc(
    posix_p: &OsPath,
    win_p: &OsPath,
    root: &OsPath,
    empty: &OsPath,
    dash: &OsPath,
    raw_bad: &OsPath,
) -> bool {
    let _budget = AllocBudget::new(0);
    let px: PathFlavor = PathFlavor::Posix;
    let wn: PathFlavor = PathFlavor::Windows;
    let host = rt::path::host_flavor();
    let posix_bytes = *b"/0123456789abcdef0123456789abcdef/archive.tar.gz";
    let posix_dir = *b"/0123456789abcdef0123456789abcdef";
    let win_dir = *b"C:\\0123456789abcdef0123456789abcdef";
    let basics = rt::bytes::eq(posix_p.view_of(), &posix_bytes)
        && posix_p.len() == posix_bytes.len() as u64
        && !posix_p.is_empty()
        && empty.is_empty()
        && posix_p.is_absolute_in(px)
        && !dash.is_absolute_in(px)
        && win_p.is_absolute_in(wn)
        && !dash.is_absolute_in(wn)
        && posix_p.is_absolute() == posix_p.is_absolute_in(host)
        && !empty.is_absolute()
        && !posix_p.has_nul()
        && raw_bad.has_nul()
        && posix_p.is_valid_utf8()
        && !raw_bad.is_valid_utf8()
        && dash.is_dash()
        && !posix_p.is_dash();
    let parts = rt::path::os_path_tests::opt_bytes_eq(posix_p.parent_in(px), Some(&posix_dir))
        && rt::path::os_path_tests::opt_bytes_eq(win_p.parent_in(wn), Some(&win_dir))
        && matches!(root.parent_in(px), None)
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.parent(), posix_p.parent_in(host))
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.file_name_in(px), Some(b"archive.tar.gz"))
        && rt::path::os_path_tests::opt_bytes_eq(win_p.file_name_in(wn), Some(b"archive.tar.gz"))
        && matches!(root.file_name_in(px), None)
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.file_name(), posix_p.file_name_in(host))
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.extension_in(px), Some(b"gz"))
        && rt::path::os_path_tests::opt_bytes_eq(win_p.extension_in(wn), Some(b"gz"))
        && matches!(root.extension_in(px), None)
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.extension(), posix_p.extension_in(host))
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.file_stem_in(px), Some(b"archive.tar"))
        && rt::path::os_path_tests::opt_bytes_eq(win_p.file_stem_in(wn), Some(b"archive.tar"))
        && matches!(root.file_stem_in(px), None)
        && rt::path::os_path_tests::opt_bytes_eq(posix_p.file_stem(), posix_p.file_stem_in(host));
    let matches = posix_p.starts_with_bytes(&posix_dir)
        && !posix_p.starts_with_bytes(b"/other")
        && posix_p.ends_with_bytes(b".tar.gz")
        && !posix_p.ends_with_bytes(b".zip")
        && posix_p.eq_bytes(&posix_bytes)
        && !posix_p.eq_bytes(&posix_dir);
    basics && parts && matches
}

// std/path/os_path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn posix_part_matches(raw: Option<&[u8]>, expected: &Option<Str>) -> bool {
    match expected {
        Some(text) => matches!(raw, Some(bytes) if rt::bytes::eq(bytes, text.as_bytes())),
        None => matches!(raw, None),
    }
}
