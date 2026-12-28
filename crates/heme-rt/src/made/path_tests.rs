//! Translated from `std.path_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path_tests.blood
#[cfg(test)]
/// The view readers take a lend of their caller's bytes: in this helper `p` is a borrow the
/// whole way down to the returned text.
#[cfg(test)]
pub(crate) fn extension_of(p: &str) -> Str {
    match rt::path::extension_view(p) {
        Some(value) => rt::owned(&value),
        None => Str::new(),
    }
}

// std/path_tests.blood
#[cfg(test)]
/// Reference lexical folder used to cross-check `normalize` and `relative` against a simple
/// component-vector specification across edge cases and deep (>24-segment) paths.
#[cfg(test)]
pub(crate) fn ref_fold(p: &str, abs: bool) -> Vec<Str> {
    let mut parts: Vec<Str> = Vec::new();
    let n: u64 = p.len() as u64;
    let mut i: u64 = 0;
    while i < n {
        if p.as_bytes()[i as usize] == b'/' {
            i = i + 1;
        } else {
            let mut j: u64 = i;
            while j < n && p.as_bytes()[j as usize] != b'/' {
                j = j + 1;
            }
            let seg = &p[i as usize..j as usize];
            if seg == "." {
            } else if seg == ".." {
                let len: u64 = parts.len() as u64;
                if len > 0 && parts[(len - 1) as usize] != ".." {
                    parts.truncate((len - 1) as usize);
                } else if !abs {
                    parts.push(Str::lit(".."));
                }
            } else {
                parts.push(rt::owned(&seg));
            }
            i = j;
        }
    }
    parts
}

// std/path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_join(abs: bool, parts: &Vec<Str>, from: u64, dots: u64) -> Str {
    let n: u64 = parts.len() as u64;
    if dots + (n - from) == 0 {
        return if abs { Str::lit("/") } else { Str::lit(".") };
    }
    let mut out: Str = Str::new();
    for d in 0u64..dots {
        if abs || d > 0 {
            out.push_str("/");
        }
        out.push_str("..");
    }
    for k in from..n {
        if abs || dots > 0 || k > from {
            out.push_str("/");
        }
        out.push_str(&parts[k as usize]);
    }
    out
}

// std/path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_relative(base: &str, path: &str) -> Str {
    let ba: bool = rt::path::is_abs(base);
    let pa: bool = rt::path::is_abs(path);
    if !ba && pa {
        return rt::path_tests::ref_join(true, &rt::path_tests::ref_fold(path, true), 0, 0);
    }
    let target: Str = if ba && !pa {
        rt::path::join(base, path)
    } else {
        rt::owned(&path)
    };
    let b: Vec<Str> = rt::path_tests::ref_fold(base, ba);
    let t: Vec<Str> = rt::path_tests::ref_fold(&target, ba);
    let mut c: u64 = 0;
    while c < b.len() as u64 && c < t.len() as u64 && b[c as usize] == t[c as usize] {
        c = c + 1;
    }
    if c < b.len() as u64 && b[c as usize] == ".." {
        return Str::new();
    }
    rt::path_tests::ref_join(false, &t, c, b.len() as u64 - c)
}

// std/path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn normalize_in_zero_alloc(flavor: PathFlavor, s: &str) -> Str {
    let _budget = AllocBudget::new(0);
    rt::path::normalize_in(flavor, s)
}

// std/path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PATH_SIMD_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::path_tests::path_simd_const_probe());

// std/path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_is_normalized_no_alloc(p: &str) -> bool {
    let _budget = AllocBudget::new(0);
    rt::path::is_normalized(p)
}

// std/path_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn path_simd_const_probe() -> bool {
    let px: PathFlavor = PathFlavor::Posix;
    let wn: PathFlavor = PathFlavor::Windows;
    let long_px: Str = Str::lit("/0123456789abcdef/0123456789abcdef/file.blood");
    let long_wn: Str = Str::lit("C:\\0123456789abcdef\\0123456789abcdef\\file.blood");
    let p_ok: bool = rt::path::normalize_in(px, "") == "."
        && rt::path::normalize_in(px, "/") == "/"
        && rt::path::normalize_in(px, "//") == "/"
        && rt::path::normalize_in(px, &long_px) == long_px
        && rt::path::normalize_in(px, "/a/b/../c") == "/a/c"
        && rt::path::normalize_in(px, "/0123456789abcdef0123456789abcdef/..") == "/"
        && rt::path::normalize_in(px, "/0123456789abcdef0123456789abcdef/.x")
            == "/0123456789abcdef0123456789abcdef/.x"
        && rt::path::normalize_in(px, "../../a/b") == "../../a/b";
    let w_ok: bool = rt::path::normalize_in(wn, "") == "."
        && rt::path::normalize_in(wn, "C:") == "C:"
        && rt::path::normalize_in(wn, "C:.") == "C:"
        && rt::path::normalize_in(wn, "C:..") == "C:.."
        && rt::path::normalize_in(wn, "C:..\\a") == "C:..\\a"
        && rt::path::normalize_in(wn, "C:\\a\\..\\b") == "C:\\b"
        && rt::path::normalize_in(wn, &long_wn) == long_wn
        && rt::path::normalize_in(wn, "\\\\?\\C:\\a\\..\\b") == "\\\\?\\C:\\a\\..\\b"
        && rt::path::normalize_in(wn, "\\\\srv\\sh\\a\\..\\b") == "\\\\srv\\sh\\b";
    let j_ok: bool = rt::path::join("0123456789abcde", "0123456") == "0123456789abcde/0123456"
        && rt::path::join("0123456789abcdef", "0123456") == "0123456789abcdef/0123456"
        && rt::path::join_in(wn, "C:\\a", "b") == "C:\\a\\b"
        && rt::path::join_in(wn, "\\\\?\\C:", "/foo") == "\\\\?\\C:\\foo";
    let r_ok: bool = rt::path::relative("/a/..x", "/a/..") == "../..";
    let v_ok: bool = rt::path::is_under_in(wn, "C:\\Users\\Dev\\a", "c:/users/dev/")
        && !rt::path::is_under_in(px, "/repo2/a", "/repo")
        && rt::path::trim_dir_in(px, "///") == "/"
        && rt::path::parse_win_prefix(b"\\\\?\\UNC\\s\\sh\\x").prefix_end == 12
        && (match rt::path::extension_view(&long_px) {
            Some(e) => e == "blood",
            None => false,
        })
        && (match rt::path::parent_view(&long_px) {
            Some(d) => d == "/0123456789abcdef/0123456789abcdef",
            None => false,
        })
        && (match rt::path::file_name_view(&long_px) {
            Some(f) => f == "file.blood",
            None => false,
        })
        && rt::path::split_paths_in(px, ":::").is_empty()
        && rt::path::split_paths_in(wn, "C:\\a;D:\\b").len() == 2;
    p_ok && w_ok && j_ok && r_ok && v_ok
}
