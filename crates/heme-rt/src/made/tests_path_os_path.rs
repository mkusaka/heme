//! Translated from `std.tests.path_os_path`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_constructors_views_ownership_transfers_and_basic_predicates() {
    rt::testing::check(|| {
        let empty: OsPath = rt::OsPath::new();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert!(!empty.is_absolute());
        assert!(!empty.has_nul());
        assert!(empty.is_valid_utf8());
        assert_eq!(empty.view_of().len() as u64, 0);
        assert_eq!(empty.view_of().len() as u64, 0);
        assert_eq!(&*empty.to_str()?, "");
        assert_eq!(&*empty.to_str_lossy(), "");
        let cap_empty: OsPath = rt::OsPath::with_capacity(64);
        assert!(cap_empty.is_empty());
        assert!(cap_empty == empty);
        let from_s: OsPath = rt::OsPath::from_str("/usr/local/bin");
        assert!(!from_s.is_empty());
        assert_eq!(from_s.len(), 14);
        assert!(from_s.is_absolute());
        assert!(!from_s.has_nul());
        assert!(from_s.is_valid_utf8());
        assert_eq!(&*from_s.to_str()?, "/usr/local/bin");
        assert_eq!(&*from_s.to_str_lossy(), "/usr/local/bin");
        let rel: OsPath = rt::OsPath::from_bytes(b"src/main.blood");
        assert!(!rel.is_absolute());
        assert_eq!(rel.len(), 14);
        assert!(rt::bytes::eq(rel.view_of(), b"src/main.blood"));
        assert!(rt::bytes::eq(rel.view_of(), b"src/main.blood"));
        let mut raw_in: Bytes = Bytes::new();
        rt::push_bytes(&mut raw_in, &[47, 0x80, 0xFF]);
        let owned: OsPath = rt::OsPath::from_owned_bytes(raw_in);
        assert!(owned.is_absolute());
        assert_eq!(owned.len(), 3);
        assert!(!owned.is_valid_utf8());
        assert!(rt::bytes::eq(owned.view_of(), &[47, 0x80, 0xFF]));
        let cloned: OsPath = owned.clone();
        assert!(cloned == owned);
        let back: Bytes = rt::OsPath::into_bytes(owned);
        assert!(rt::bytes::eq(&back, &[47, 0x80, 0xFF]));
        assert_eq!(cloned.len(), 3);
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_strict_and_lossy_utf_8_conversion_preserves_valid_utf_8_and_replaces_invalid_bytes() {
    rt::testing::check(|| {
        let utf8_path: OsPath = rt::OsPath::from_str("/tmp/café-日本.blood");
        assert!(utf8_path.is_valid_utf8());
        assert_eq!(&*utf8_path.to_str()?, "/tmp/café-日本.blood");
        assert_eq!(&*utf8_path.to_str_lossy(), "/tmp/café-日本.blood");
        // Non-UTF-8 bytes `[0x80, 0xFF]` fail `to_str` with exact `Malformed { at }` offset
        // and decode lossily with U+FFFD without panicking.
        // Non-UTF-8 bytes `[0x80, 0xFF]` fail `to_str` with exact `Malformed { at }` offset
        // and decode lossily with U+FFFD without panicking.
        let bad: OsPath = rt::OsPath::from_bytes(&[47, 97, 47, 0x80, 0xFF, 46, 98]);
        assert!(!bad.is_valid_utf8());
        let err_at: u64 = match 'try_1: {
            let _ = match bad.to_str() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(err_at, 3);
        assert_eq!(&*bad.to_str_lossy(), "/a/\u{fffd}\u{fffd}.b");
        // Truncated 3-byte UTF-8 sequence at end (maximal ill-formed subsequence -> single U+FFFD).
        // Truncated 3-byte UTF-8 sequence at end (maximal ill-formed subsequence -> single U+FFFD).
        let trunc: OsPath = rt::OsPath::from_bytes(&[120, 0xE2, 0x82]);
        assert!(!trunc.is_valid_utf8());
        assert_eq!(&*trunc.to_str_lossy(), "x\u{fffd}");
        // Overlong 2-byte sequence `[0xC0, 0xAF]` and lone surrogate `[0xED, 0xA0, 0x80]`.
        // Overlong 2-byte sequence `[0xC0, 0xAF]` and lone surrogate `[0xED, 0xA0, 0x80]`.
        let overlong: OsPath = rt::OsPath::from_bytes(&[0xC0, 0xAF]);
        assert!(!overlong.is_valid_utf8());
        assert_eq!(&*overlong.to_str_lossy(), "\u{fffd}\u{fffd}");
        let surr: OsPath = rt::OsPath::from_bytes(&[0xED, 0xA0, 0x80]);
        assert!(!surr.is_valid_utf8());
        assert_eq!(&*surr.to_str_lossy(), "\u{fffd}\u{fffd}\u{fffd}");
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_join_and_push_match_std_path_join_on_utf_8_and_non_utf_8_bytes() {
    rt::testing::check(|| {
        let px: PathFlavor = PathFlavor::Posix;
        let host: PathFlavor = rt::path::host_flavor();
        let pairs: [(Str, Str); 12] = [
            (Str::new(), Str::lit("a/b")),
            (Str::lit("a/b"), Str::new()),
            (Str::new(), Str::new()),
            (Str::lit("a"), Str::lit("b")),
            (Str::lit("a/"), Str::lit("b")),
            (Str::lit("/"), Str::lit("a")),
            (Str::lit("///"), Str::lit("a")),
            (Str::lit("a/b"), Str::lit("/abs")),
            (Str::lit("123456789012345678901"), Str::lit("a")),
            (Str::lit("123456789012345678901"), Str::lit("ab")),
            (Str::lit("123456789012345678901/"), Str::lit("a")),
            (Str::lit("123456789012345678901/"), Str::lit("ab")),
        ];
        for (base, seg) in pairs.iter() {
            let expected_px: Str = rt::path::join(base, seg);
            let expected_host: Str = rt::path::join_in(host, base, seg);
            let p: OsPath = rt::OsPath::from_str(base);
            assert_eq!(&*p.join_str_in(px, seg).to_str()?, &*expected_px);
            assert_eq!(&*p.join_str(seg).to_str()?, &*expected_host);
            let seg_p: OsPath = rt::OsPath::from_str(seg);
            assert_eq!(&*p.join(seg_p.view_of()).to_str()?, &*expected_host);
            assert_eq!(&*p.join_path(&seg_p).to_str()?, &*expected_host);
            let mut m1: OsPath = rt::OsPath::from_str(base);
            m1.push_str(seg);
            assert_eq!(&*m1.to_str()?, &*expected_host);
            let mut m2: OsPath = rt::OsPath::from_str(base);
            m2.push(seg_p.view_of());
            assert_eq!(&*m2.to_str()?, &*expected_host);
            let mut m3: OsPath = rt::OsPath::from_str(base);
            m3.push_path(&seg_p);
            assert_eq!(&*m3.to_str()?, &*expected_host);
        }
        // Non-UTF-8 join and push under POSIX rules: no double slashes, absolute segment replaces.
        // Non-UTF-8 join and push under POSIX rules: no double slashes, absolute segment replaces.
        let dir: OsPath = rt::OsPath::from_bytes(&[47, 0x80]);
        let joined: OsPath = dir.join_in(px, &[0xFF, 46, 98]);
        assert!(rt::bytes::eq(
            joined.view_of(),
            &[47, 0x80, 47, 0xFF, 46, 98]
        ));
        let dir_slash: OsPath = rt::OsPath::from_bytes(&[47, 0x80, 47]);
        let joined_slash: OsPath = dir_slash.join_in(px, &[0xFF]);
        assert!(rt::bytes::eq(joined_slash.view_of(), &[47, 0x80, 47, 0xFF]));
        let replaced: OsPath = dir.join_in(px, &[47, 0xFE]);
        assert!(rt::bytes::eq(replaced.view_of(), &[47, 0xFE]));
        let mut mut_p: OsPath = rt::OsPath::from_bytes(&[0x80]);
        mut_p.push_in(px, &[0x81]);
        assert!(rt::bytes::eq(mut_p.view_of(), &[0x80, 47, 0x81]));
        mut_p.push_in(px, b"");
        assert!(rt::bytes::eq(mut_p.view_of(), &[0x80, 47, 0x81]));
        mut_p.push_in(px, &[47, 0xFF]);
        assert!(rt::bytes::eq(mut_p.view_of(), &[47, 0xFF]));
        mut_p.push_in(px, &[0x90]);
        assert!(rt::bytes::eq(mut_p.view_of(), &[47, 0xFF, 47, 0x90]));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_parent_file_name_extension_and_file_stem_match_std_path_on_every_utf_8_edge_shape() {
    rt::testing::check(|| {
        let shapes: [Str; 22] = [
            Str::new(),
            Str::lit("/"),
            Str::lit("///"),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("a/."),
            Str::lit("a/.."),
            Str::lit("foo"),
            Str::lit("foo.tar.gz"),
            Str::lit(".hidden"),
            Str::lit(".bashrc"),
            Str::lit(".env.local"),
            Str::lit("..foo"),
            Str::lit("trailing."),
            Str::lit("/a/b.c/leaf"),
            Str::lit("a/b/c.blood"),
            Str::lit("a/b/"),
            Str::lit("/a"),
            Str::lit("///a///"),
            Str::lit("a///b///"),
            Str::lit("/a//"),
            Str::lit("/a//b/"),
        ];
        for s in shapes.iter() {
            let p: OsPath = rt::OsPath::from_str(s);
            match rt::path::parent_view(s) {
                Some(exp) => {
                    let exp_p: OsPath = rt::OsPath::from_str(&rt::owned(&exp));
                    assert!(matches!(p.parent(), Some(got) if rt::bytes::eq(got, exp_p.view_of())));
                }
                None => {
                    assert!(matches!(p.parent(), None));
                }
            }
            match rt::path::file_name_view(s) {
                Some(exp) => {
                    let exp_p: OsPath = rt::OsPath::from_str(&rt::owned(&exp));
                    assert!(
                        matches!(p.file_name(), Some(got) if rt::bytes::eq(got, exp_p.view_of()))
                    );
                }
                None => {
                    assert!(matches!(p.file_name(), None));
                }
            }
            match rt::path::extension_view(s) {
                Some(exp) => {
                    let exp_p: OsPath = rt::OsPath::from_str(&rt::owned(&exp));
                    assert!(
                        matches!(p.extension(), Some(got) if rt::bytes::eq(got, exp_p.view_of()))
                    );
                }
                None => {
                    assert!(matches!(p.extension(), None));
                }
            }
            // Algebraic law: whenever `file_name` is `Some(name)`:
            // - if `extension` is `Some(ext)`, then `file_stem` is `Some(stem)` and `stem + "." + ext == name`;
            // - if `extension` is `None`, then `file_stem` is `Some(name)`.
            // Algebraic law: whenever `file_name` is `Some(name)`:
            // - if `extension` is `Some(ext)`, then `file_stem` is `Some(stem)` and `stem + "." + ext == name`;
            // - if `extension` is `None`, then `file_stem` is `Some(name)`.
            match p.file_name() {
                None => {
                    assert!(matches!(p.file_stem(), None));
                }
                Some(name) => match p.file_stem() {
                    None => {
                        assert!(false);
                    }
                    Some(stem) => match p.extension() {
                        None => {
                            assert!(rt::bytes::eq(stem, name));
                        }
                        Some(ext) => {
                            let mut rebuilt: Bytes =
                                Bytes::with_capacity(stem.len() + 1 + ext.len());
                            rt::push_bytes(&mut rebuilt, stem);
                            rt::push_byte(&mut rebuilt, b'.');
                            rt::push_bytes(&mut rebuilt, ext);
                            assert!(rt::bytes::eq(&rebuilt, name));
                        }
                    },
                },
            }
        }
        // Spot-check specific `file_stem` expectations.
        // Spot-check specific `file_stem` expectations.
        assert!(rt::path::os_path_tests::stem_is(
            ".bashrc",
            Some(b".bashrc")
        ));
        assert!(rt::path::os_path_tests::stem_is(
            ".env.local",
            Some(b".env")
        ));
        assert!(rt::path::os_path_tests::stem_is(
            "foo.tar.gz",
            Some(b"foo.tar")
        ));
        assert!(rt::path::os_path_tests::stem_is(
            "trailing.",
            Some(b"trailing")
        ));
        assert!(rt::path::os_path_tests::stem_is("..foo", Some(b".")));
        assert!(rt::path::os_path_tests::stem_is("a/..", None));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn posix_string_and_byte_readers_distinguish_missing_components_from_empty_ones_on_every_host() {
    rt::testing::check(|| {
        rt::path::os_path_tests::check_posix_parts("", &None, &None, &None);
        rt::path::os_path_tests::check_posix_parts("/", &None, &None, &None);
        rt::path::os_path_tests::check_posix_parts("///", &None, &None, &None);
        rt::path::os_path_tests::check_posix_parts(".", &Some(Str::new()), &None, &None);
        rt::path::os_path_tests::check_posix_parts("..", &Some(Str::new()), &None, &None);
        rt::path::os_path_tests::check_posix_parts(
            "dir///..//",
            &Some(Str::lit("dir")),
            &None,
            &None,
        );
        rt::path::os_path_tests::check_posix_parts(
            "///.gitignore///",
            &Some(Str::lit("/")),
            &Some(Str::lit(".gitignore")),
            &None,
        );
        rt::path::os_path_tests::check_posix_parts(
            "a.tar.gz/",
            &Some(Str::new()),
            &Some(Str::lit("a.tar.gz")),
            &Some(Str::lit("gz")),
        );
        rt::path::os_path_tests::check_posix_parts(
            "é//.env.local/",
            &Some(Str::lit("é")),
            &Some(Str::lit(".env.local")),
            &Some(Str::lit("local")),
        );
        rt::path::os_path_tests::check_posix_parts(
            "C:\\dir\\file.",
            &Some(Str::new()),
            &Some(Str::lit("C:\\dir\\file.")),
            &Some(Str::new()),
        );
        assert!(
            matches!(rt::path::file_name_view("C:\\dir\\file."), Some(name) if name == "C:\\dir\\file.")
        );
        assert!(matches!(rt::path::parent_view("C:\\dir\\file."), Some(dir) if dir == ""));
        assert!(matches!(rt::path::extension_view("C:\\dir\\file."), Some(ext) if ext == ""));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_parent_file_name_extension_and_file_stem_work_identically_on_non_utf_8_bytes() {
    rt::testing::check(|| {
        // `/\x80/\x90\xff.bin`
        // `/\x80/\x90\xff.bin`
        let p1: OsPath = rt::OsPath::from_bytes(&[47, 0x80, 47, 0x90, 0xFF, 46, 98, 105, 110]);
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p1.parent(),
            Some(&[47, 0x80])
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p1.file_name(),
            Some(&[0x90, 0xFF, 46, 98, 105, 110])
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p1.extension(),
            Some(b"bin")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p1.file_stem(),
            Some(&[0x90, 0xFF])
        ));
        // Non-UTF-8 extension: `a/file.\xfe\xff`
        // Non-UTF-8 extension: `a/file.\xfe\xff`
        let p2: OsPath = rt::OsPath::from_bytes(&[97, 47, 102, 46, 0xFE, 0xFF]);
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p2.parent(),
            Some(b"a")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p2.file_name(),
            Some(&[102, 46, 0xFE, 0xFF])
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p2.extension(),
            Some(&[0xFE, 0xFF])
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p2.file_stem(),
            Some(b"f")
        ));
        // Non-UTF-8 dotfile: `/dir/.\x80\xff` -> extension is None, stem is `.\x80\xff`
        // Non-UTF-8 dotfile: `/dir/.\x80\xff` -> extension is None, stem is `.\x80\xff`
        let dot: OsPath = rt::OsPath::from_bytes(&[47, 100, 47, 46, 0x80, 0xFF]);
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            dot.parent(),
            Some(b"/d")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            dot.file_name(),
            Some(&[46, 0x80, 0xFF])
        ));
        assert!(matches!(dot.extension(), None));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            dot.file_stem(),
            Some(&[46, 0x80, 0xFF])
        ));
        // Trailing slashes on non-UTF-8 directory: `/\x80///\xff///`
        // Trailing slashes on non-UTF-8 directory: `/\x80///\xff///`
        let trail: OsPath = rt::OsPath::from_bytes(&[47, 0x80, 47, 47, 47, 0xFF, 47, 47]);
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            trail.parent(),
            Some(&[47, 0x80])
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            trail.file_name(),
            Some(&[0xFF])
        ));
        assert!(matches!(trail.extension(), None));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            trail.file_stem(),
            Some(&[0xFF])
        ));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_normalize_matches_std_path_normalize_and_reference_oracle_across_utf_8_non_utf_8_and_deep_spills()
 {
    rt::testing::check(|| {
        let px: PathFlavor = PathFlavor::Posix;
        let host: PathFlavor = rt::path::host_flavor();
        let samples: [Str; 32] = [
            Str::new(),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("..."),
            Str::lit("/"),
            Str::lit("//"),
            Str::lit("////"),
            Str::lit("/."),
            Str::lit("/.."),
            Str::lit("/..."),
            Str::lit("./"),
            Str::lit("../"),
            Str::lit("../.."),
            Str::lit("../../"),
            Str::lit("../."),
            Str::lit("..//a"),
            Str::lit("../.a"),
            Str::lit("../.a/.."),
            Str::lit("../..a"),
            Str::lit(".bashrc"),
            Str::lit("/.bashrc"),
            Str::lit("foo.tar.gz"),
            Str::lit("a/"),
            Str::lit("a///"),
            Str::lit("a/.."),
            Str::lit("a/../.."),
            Str::lit("/a/b/c/"),
            Str::lit("/a/b/c///"),
            Str::lit("/a/b/../c/./d//"),
            Str::lit("a/.b/..c/...d"),
            Str::lit("/a/b\u{0}c/../d"),
            Str::lit("a\u{0}b"),
        ];
        for s in samples.iter() {
            let p: OsPath = rt::OsPath::from_str(s);
            let norm: OsPath = p.normalize_in(px);
            assert_eq!(&*norm.to_str()?, &*rt::path::normalize(s));
            let oracle: Bytes = rt::path::os_path_tests::ref_normalize_bytes(p.view_of());
            assert!(rt::bytes::eq(norm.view_of(), &oracle));
            assert!(norm.normalize_in(px) == norm);
            assert_eq!(&*p.normalize().to_str()?, &*rt::path::normalize_in(host, s));
        }
        // Differential check on raw non-UTF-8 byte shapes (clean, trailing slashes, multi-dot-dot, embedded NUL).
        // Differential check on raw non-UTF-8 byte shapes (clean, trailing slashes, multi-dot-dot, embedded NUL).
        let raw_cases: Vec<OsPath> = vec![
            rt::OsPath::from_bytes(&[0x80]),
            rt::OsPath::from_bytes(&[0x80, 47]),
            rt::OsPath::from_bytes(&[47, 0x80, 47, 0xFF]),
            rt::OsPath::from_bytes(&[47, 0x80, 47, 0xFF, 47, 47]),
            rt::OsPath::from_bytes(&[
                47, 97, 47, 0x80, 47, 46, 46, 47, 0xFF, 47, 46, 47, 98, 47, 47,
            ]),
            rt::OsPath::from_bytes(&[0x80, 47, 46, 46, 47, 46, 46, 47, 0xFF, 47]),
            rt::OsPath::from_bytes(&[46, 46, 47, 0x80, 47, 46, 46, 47, 46, 46, 47, 0xFE]),
            rt::OsPath::from_bytes(&[47, 0x80, 0, 0x81, 47, 46, 46, 47, 0xFF]),
        ];
        for case_p in raw_cases.iter() {
            let norm: OsPath = case_p.normalize_in(px);
            let oracle: Bytes = rt::path::os_path_tests::ref_normalize_bytes(case_p.view_of());
            assert!(rt::bytes::eq(norm.view_of(), &oracle));
            assert!(norm.normalize_in(px) == norm);
        }
        // Deep (> 24 inline segments) spill, pop to empty, and push fresh non-UTF-8 tail.
        // Deep (> 24 inline segments) spill, pop to empty, and push fresh non-UTF-8 tail.
        let mut deep: OsPath = rt::OsPath::new();
        for _i in 0u64..30 {
            deep.push_in(px, &[0x80]);
        }
        for _i in 0u64..30 {
            deep.push_str_in(px, "..");
        }
        deep.push_in(px, &[0xFF, 97]);
        let norm_deep: OsPath = deep.normalize_in(px);
        assert!(rt::bytes::eq(norm_deep.view_of(), &[0xFF, 97]));
        let mut deep_abs: OsPath = rt::OsPath::from_str("/");
        for i in 0u64..35 {
            deep_abs.push_str_in(px, &rt::text(&[&"s", &i]));
        }
        deep_abs.push_str_in(px, "../leaf");
        let norm_abs: OsPath = deep_abs.normalize_in(px);
        assert!(norm_abs.ends_with_bytes(b"/s33/leaf"));
        let abs_oracle: Bytes = rt::path::os_path_tests::ref_normalize_bytes(deep_abs.view_of());
        assert!(rt::bytes::eq(norm_abs.view_of(), &abs_oracle));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_starts_with_bytes_and_ends_with_bytes_handle_empty_exact_overlong_and_non_utf_8() {
    rt::testing::check(|| {
        let p: OsPath = rt::OsPath::from_bytes(&[47, 0x80, 47, 97, 46, 0xFF]);
        assert!(p.starts_with_bytes(b""));
        assert!(p.ends_with_bytes(b""));
        assert!(p.starts_with_bytes(&[47, 0x80]));
        assert!(!p.starts_with_bytes(&[47, 0x81]));
        assert!(p.ends_with_bytes(&[46, 0xFF]));
        assert!(!p.ends_with_bytes(&[46, 0xFE]));
        assert!(p.starts_with_bytes(p.view_of()));
        assert!(p.ends_with_bytes(p.view_of()));
        assert!(!p.starts_with_bytes(&[47, 0x80, 47, 97, 46, 0xFF, 0]));
        assert!(!p.ends_with_bytes(&[0, 47, 0x80, 47, 97, 46, 0xFF]));
        let empty: OsPath = rt::OsPath::new();
        assert!(empty.starts_with_bytes(b""));
        assert!(empty.ends_with_bytes(b""));
        assert!(!empty.starts_with_bytes(b"/"));
        assert!(!empty.ends_with_bytes(b"/"));
        assert!(p.eq_bytes(&[47, 0x80, 47, 97, 46, 0xFF]));
        assert!(!p.eq_bytes(&[47, 0x80, 47, 97, 46, 0xFE]));
        assert!(empty.eq_bytes(b""));
        assert!(rt::OsPath::from_str("-").eq_bytes(b"-"));
        assert!(!rt::OsPath::from_str("--").eq_bytes(b"-"));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_implements_default_eq_ord_hash_and_show_cleanly_ignoring_spare_capacity() {
    rt::testing::check(|| {
        let d: OsPath = Default::default();
        assert!(d == rt::OsPath::new());
        // Two OsPaths with different spare capacities but identical bytes must be equal and hash alike.
        // Two OsPaths with different spare capacities but identical bytes must be equal and hash alike.
        let a: OsPath = rt::OsPath::from_bytes(&[47, 0x80]);
        let mut b: OsPath = rt::OsPath::with_capacity(256);
        b.push(&[47, 0x80]);
        assert!(a == b);
        assert_eq!(rt::Hash::hash(&a), rt::Hash::hash(&b));
        assert!(matches!(a.cmp(&b), Ordering::Equal));
        // Byte-lexicographic ordering, Vec.sort(), Map, and Set usability.
        // Byte-lexicographic ordering, Vec.sort(), Map, and Set usability.
        let lo: OsPath = rt::OsPath::from_bytes(&[47, 0x7F]);
        let hi: OsPath = rt::OsPath::from_bytes(&[47, 0x80]);
        let longer: OsPath = rt::OsPath::from_bytes(&[47, 0x80, 47]);
        assert!(matches!(lo.cmp(&hi), Ordering::Less));
        assert!(matches!(hi.cmp(&lo), Ordering::Greater));
        assert!(matches!(hi.cmp(&longer), Ordering::Less));
        assert!(
            !({
                let _ = &hi;
                false
            })
        );
        let mut sorted: Vec<OsPath> = vec![longer.clone(), hi.clone(), lo.clone()];
        rt::vec_::sort(&mut sorted);
        assert!(sorted[0] == lo && sorted[1] == hi && sorted[2] == longer);
        let mut m: Map<OsPath, u64> = rt::Map::new();
        m.insert(a.clone(), 42);
        m.insert(lo.clone(), 7);
        assert_eq!(m.get(&b)?, 42);
        assert_eq!(m.get(&lo)?, 7);
        let mut seen: Set<OsPath> = rt::Set::new();
        let _ = seen.insert(a.clone());
        assert!(seen.contains(&b));
        assert!(!seen.contains(&lo));
        // Show formats lossily without panicking.
        // Show formats lossily without panicking.
        let shown: Str = rt::text(&[&hi]);
        assert_eq!(&*shown, "/\u{fffd}");
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_join_and_push_root_a_forward_slash_child_on_a_verbatim_base_with_a_backslash() {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        // `\\?\C:/foo` would re-parse as a generic verbatim prefix, since `/` does not separate there.
        // `\\?\C:/foo` would re-parse as a generic verbatim prefix, since `/` does not separate there.
        let drv: OsPath = rt::OsPath::from_str("\\\\?\\C:\\dir").join_str_in(w, "/foo");
        assert_eq!(&*drv.to_str()?, "\\\\?\\C:\\foo");
        assert!(rt::path::parse_win_prefix(drv.view_of()).kind == WinPrefixKind::VerbatimDrive);
        assert_eq!(
            &*rt::OsPath::from_str("\\\\?\\C:\\dir")
                .join_str_in(w, "\\foo")
                .to_str()?,
            "\\\\?\\C:\\foo"
        );
        assert_eq!(
            &*rt::OsPath::from_str("\\\\?\\UNC\\srv\\sh\\dir")
                .join_str_in(w, "/foo/bar")
                .to_str()?,
            "\\\\?\\UNC\\srv\\sh\\foo/bar"
        );
        let mut mp: OsPath = rt::OsPath::from_str("\\\\?\\C:\\dir");
        mp.push_str_in(w, "/foo");
        assert_eq!(&*mp.to_str()?, "\\\\?\\C:\\foo");
        // Non-verbatim bases keep the child's bytes as written: `/` already separates there.
        // Non-verbatim bases keep the child's bytes as written: `/` already separates there.
        assert_eq!(
            &*rt::OsPath::from_str("C:\\dir")
                .join_str_in(w, "/root")
                .to_str()?,
            "C:/root"
        );
        let mut np: OsPath = rt::OsPath::from_str("C:\\dir");
        np.push_str_in(w, "/root");
        assert_eq!(&*np.to_str()?, "C:/root");
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_windows_flavor_handles_drive_roots_unc_verbatim_mixed_separators_join_push_and_readers() {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        // is_absolute_in
        // is_absolute_in
        assert!(rt::OsPath::from_str("C:\\a").is_absolute_in(w));
        assert!(rt::OsPath::from_str("c:/a").is_absolute_in(w));
        assert!(!rt::OsPath::from_str("C:foo").is_absolute_in(w));
        assert!(rt::OsPath::from_str("\\\\server\\share").is_absolute_in(w));
        assert!(rt::OsPath::from_str("//server/share/a").is_absolute_in(w));
        assert!(rt::OsPath::from_str("\\\\?\\C:\\a").is_absolute_in(w));
        assert!(rt::OsPath::from_str("\\\\?\\UNC\\srv\\sh").is_absolute_in(w));
        assert!(rt::OsPath::from_str("\\\\.\\COM1").is_absolute_in(w));
        assert!(rt::OsPath::from_str("\\root").is_absolute_in(w));
        assert!(!rt::OsPath::from_str("rel\\path").is_absolute_in(w));
        // join_in and push_in
        // join_in and push_in
        assert_eq!(
            &*rt::OsPath::from_str("C:\\Users")
                .join_str_in(w, "dev")
                .to_str()?,
            "C:\\Users\\dev"
        );
        assert_eq!(
            &*rt::OsPath::from_str("C:\\")
                .join_str_in(w, "Users")
                .to_str()?,
            "C:\\Users"
        );
        assert_eq!(
            &*rt::OsPath::from_str("C:").join_str_in(w, "foo").to_str()?,
            "C:foo"
        );
        assert_eq!(
            &*rt::OsPath::from_str("C:\\dir")
                .join_str_in(w, "\\top")
                .to_str()?,
            "C:\\top"
        );
        assert_eq!(
            &*rt::OsPath::from_str("C:\\dir")
                .join_str_in(w, "D:\\other")
                .to_str()?,
            "D:\\other"
        );
        assert_eq!(
            &*rt::OsPath::from_str("\\\\srv\\sh")
                .join_str_in(w, "sub")
                .to_str()?,
            "\\\\srv\\sh\\sub"
        );
        let mut mp: OsPath = rt::OsPath::from_str("C:\\Users");
        mp.push_str_in(w, "dev");
        assert_eq!(&*mp.to_str()?, "C:\\Users\\dev");
        mp.push_str_in(w, "\\Windows");
        assert_eq!(&*mp.to_str()?, "C:\\Windows");
        mp.push_str_in(w, "\\\\srv\\sh\\dir");
        assert_eq!(&*mp.to_str()?, "\\\\srv\\sh\\dir");
        mp.push_str_in(w, "leaf.txt");
        assert_eq!(&*mp.to_str()?, "\\\\srv\\sh\\dir\\leaf.txt");
        // parent_in, file_name_in, extension_in, file_stem_in
        // parent_in, file_name_in, extension_in, file_stem_in
        let p_file: OsPath = rt::OsPath::from_str("C:\\dir.d\\foo.tar.gz");
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_file.parent_in(w),
            Some(b"C:\\dir.d")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_file.file_name_in(w),
            Some(b"foo.tar.gz")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_file.extension_in(w),
            Some(b"gz")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_file.file_stem_in(w),
            Some(b"foo.tar")
        ));
        let p_root: OsPath = rt::OsPath::from_str("C:\\");
        assert!(matches!(p_root.parent_in(w), None));
        assert!(matches!(p_root.file_name_in(w), None));
        assert!(matches!(p_root.extension_in(w), None));
        assert!(matches!(p_root.file_stem_in(w), None));
        let p_under_root: OsPath = rt::OsPath::from_str("C:\\leaf");
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_under_root.parent_in(w),
            Some(b"C:\\")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_under_root.file_name_in(w),
            Some(b"leaf")
        ));
        let p_unc: OsPath = rt::OsPath::from_str("\\\\srv\\sh\\a\\b.blood");
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_unc.parent_in(w),
            Some(b"\\\\srv\\sh\\a")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_unc.file_name_in(w),
            Some(b"b.blood")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_unc.extension_in(w),
            Some(b"blood")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_unc.file_stem_in(w),
            Some(b"b")
        ));
        let p_unc_root: OsPath = rt::OsPath::from_str("\\\\srv\\sh");
        assert!(matches!(p_unc_root.parent_in(w), None));
        assert!(matches!(p_unc_root.file_name_in(w), None));
        let p_verb: OsPath = rt::OsPath::from_str("\\\\?\\C:\\a\\.env.local");
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_verb.parent_in(w),
            Some(b"\\\\?\\C:\\a")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_verb.file_name_in(w),
            Some(b".env.local")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_verb.extension_in(w),
            Some(b"local")
        ));
        assert!(rt::path::os_path_tests::opt_bytes_eq(
            p_verb.file_stem_in(w),
            Some(b".env")
        ));
        // normalize_in parity against std.path.normalize_in(Windows, ...)
        // normalize_in parity against std.path.normalize_in(Windows, ...)
        let win_cases: [Str; 18] = [
            Str::new(),
            Str::lit("C:\\"),
            Str::lit("C:/"),
            Str::lit("C:\\.."),
            Str::lit("C:\\a\\.."),
            Str::lit("C:/a\\b/../c/"),
            Str::lit("C:"),
            Str::lit("C:a\\.."),
            Str::lit("C:..\\a"),
            Str::lit("\\\\server\\share"),
            Str::lit("\\\\server\\share\\a\\.."),
            Str::lit("//server/share/a/../b"),
            Str::lit("\\\\?\\C:\\a\\.."),
            Str::lit("\\\\?\\C:\\a\\b\\..\\c"),
            Str::lit("\\\\?\\UNC\\srv\\sh\\a\\..\\b"),
            Str::lit("\\\\.\\COM1"),
            Str::lit("\\\\.\\pipe\\a\\..\\b"),
            Str::lit("a/b\\../c"),
        ];
        for s in win_cases.iter() {
            let norm: OsPath = rt::OsPath::from_str(s).normalize_in(w);
            assert_eq!(&*norm.to_str()?, &*rt::path::normalize_in(w, s));
            assert!(norm.normalize_in(w) == norm);
        }
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_to_win32_wide_encodes_utf_16_with_backslash_translation_verbatim_prefix_and_fails_closed_on_invalid_bytes()
 {
    rt::testing::check(|| {
        let short: OsPath = rt::OsPath::from_str("C:/Users/café/file.blood");
        let wide: Vec<u16> = short.to_win32_wide()?;
        assert_eq!(wide[wide.len() - 1], 0);
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&wide)?,
            "C:\\Users\\café\\file.blood"
        );
        // Long drive-absolute path (>= 248 UTF-16 units) gets \\?\ automatically.
        // Long drive-absolute path (>= 248 UTF-16 units) gets \\?\ automatically.
        let mut long_p: OsPath = rt::OsPath::from_str("C:/");
        let mut seg: Str = Str::new();
        for _i in 0u64..245 {
            seg.push_str("a");
        }
        long_p.push_str_in(PathFlavor::Windows, &seg);
        let long_w: Vec<u16> = long_p.to_win32_wide()?;
        assert!(long_w[0] == 92 && long_w[1] == 92 && long_w[2] == 63 && long_w[3] == 92);
        assert_eq!(long_w[long_w.len() - 1], 0);
        let mut exp: Str = Str::lit("\\\\?\\C:\\");
        for _i in 0u64..245 {
            exp.push_str("a");
        }
        assert_eq!(&*rt::sys::utf16_to_utf8(&long_w)?, &*exp);
        // Long UNC path gets \\?\UNC\ automatically.
        // Long UNC path gets \\?\UNC\ automatically.
        let mut unc_s: Str = Str::lit("\\\\srv\\share\\");
        for _i in 0u64..240 {
            unc_s.push_str("b");
        }
        let unc_w: Vec<u16> = rt::OsPath::from_str(&unc_s).to_win32_wide()?;
        let mut unc_exp: Str = Str::lit("\\\\?\\UNC\\srv\\share\\");
        for _i in 0u64..240 {
            unc_exp.push_str("b");
        }
        assert_eq!(&*rt::sys::utf16_to_utf8(&unc_w)?, &*unc_exp);
        // Already-verbatim path is never double-prefixed.
        // Already-verbatim path is never double-prefixed.
        let verb_w: Vec<u16> = rt::OsPath::from_str(&exp).to_win32_wide()?;
        assert_eq!(&*rt::sys::utf16_to_utf8(&verb_w)?, &*exp);
        // Invalid UTF-8 fails closed with Malformed { at } instead of rewriting to U+FFFD.
        // Invalid UTF-8 fails closed with Malformed { at } instead of rewriting to U+FFFD.
        let bad: OsPath = rt::OsPath::from_bytes(&[67, 58, 47, 0xFF]);
        let bad_at: u64 = match 'try_5: {
            let _ = match bad.to_win32_wide() {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(bad_at, 3);
        // Embedded NUL fails closed with Malformed { at } (matching to_cstr).
        // Embedded NUL fails closed with Malformed { at } (matching to_cstr).
        let nul: OsPath = rt::OsPath::from_bytes(&[67, 58, 92, 0, 97]);
        let nul_at: u64 = match 'try_6: {
            let _ = match nul.to_win32_wide() {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(nul_at, 3);
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_display_safe_and_is_dash_preserve_valid_literal_u_fffd_and_hex_escape_ill_formed_bytes_without_u_fffd_aliasing()
 {
    rt::testing::check(|| {
        let dash: OsPath = rt::OsPath::from_str("-");
        assert!(dash.is_dash());
        assert!(!rt::OsPath::from_str("--").is_dash());
        let lit_fffd: OsPath = rt::OsPath::from_str("photo_\u{fffd}.png");
        assert_eq!(&*lit_fffd.display_safe(), "photo_\u{fffd}.png");
        let raw_ff: OsPath = rt::OsPath::from_bytes(b"photo_\xff.png");
        assert_eq!(&*raw_ff.display_safe(), "photo_\\xff.png");
        assert!(raw_ff.display_safe() != lit_fffd.display_safe());
        let mixed: OsPath = rt::OsPath::from_bytes(b"caf\xc3\xa9_\xfe_\x80.txt");
        assert_eq!(&*mixed.display_safe(), "café_\\xfe_\\x80.txt");
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_display_safe_escapes_ill_formed_multi_byte_sequences_without_dropping_bytes() {
    rt::testing::check(|| {
        // Surrogate encoding: the validator blames the second byte, but the lead byte is
        // ill-formed too, so every byte of the rejected sequence is escaped.
        // Surrogate encoding: the validator blames the second byte, but the lead byte is
        // ill-formed too, so every byte of the rejected sequence is escaped.
        let surrogate: OsPath = rt::OsPath::from_bytes(&[0xED, 0xA0, 0x80]);
        assert_eq!(&*surrogate.display_safe(), "\\xed\\xa0\\x80");
        // Bad continuation after a 3-byte lead: the ASCII space between them stays verbatim and
        // both ill-formed bytes are escaped.
        // Bad continuation after a 3-byte lead: the ASCII space between them stays verbatim and
        // both ill-formed bytes are escaped.
        let bad_cont: OsPath = rt::OsPath::from_bytes(&[0xE2, 32, 0x82]);
        assert_eq!(&*bad_cont.display_safe(), "\\xe2 \\x82");
        // Valid UTF-8 around an ill-formed byte stays verbatim; literal U+FFFD is not aliased.
        // Valid UTF-8 around an ill-formed byte stays verbatim; literal U+FFFD is not aliased.
        let mixed: OsPath = rt::OsPath::from_bytes(&[
            99, 97, 102, 0xC3, 0xA9, 0xFE, 0xE2, 32, 0x82, 0xEF, 0xBF, 0xBD,
        ]);
        assert_eq!(&*mixed.display_safe(), "café\\xfe\\xe2 \\x82\u{fffd}");
        // Overlong lead bytes are each escaped.
        // Overlong lead bytes are each escaped.
        let overlong: OsPath = rt::OsPath::from_bytes(&[0xC0, 0xAF]);
        assert_eq!(&*overlong.display_safe(), "\\xc0\\xaf");
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_display_safe_escapes_truncated_utf_8_at_the_end_of_a_path() {
    rt::testing::check(|| {
        let trunc_lead: OsPath = rt::OsPath::from_bytes(&[0xE2]);
        assert_eq!(&*trunc_lead.display_safe(), "\\xe2");
        let trunc_three: OsPath = rt::OsPath::from_bytes(&[120, 0xE2, 0x82]);
        assert_eq!(&*trunc_three.display_safe(), "x\\xe2\\x82");
        let trunc_four: OsPath = rt::OsPath::from_bytes(&[0xF0, 0x9F, 0xA6]);
        assert_eq!(&*trunc_four.display_safe(), "\\xf0\\x9f\\xa6");
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_with_extension_in_preserves_non_utf_8_bytes_and_matches_flavor_rules() {
    rt::testing::check(|| {
        let px = PathFlavor::Posix;
        let wn = PathFlavor::Windows;
        let raw = rt::OsPath::from_bytes(b"/dir/\xffname.txt");
        assert!(
            matches!(raw.with_extension_in(px, b"rs"), Some(r1) if r1.eq_bytes(b"/dir/\xffname.rs"))
        );
        assert!(
            matches!(raw.with_extension_in(px, b".rs"), Some(r1d) if r1d.eq_bytes(b"/dir/\xffname.rs"))
        );
        assert!(
            matches!(raw.with_extension_in(px, b""), Some(r2) if r2.eq_bytes(b"/dir/\xffname"))
        );
        assert!(
            matches!(raw.with_extension_in(px, b"."), Some(r2d) if r2d.eq_bytes(b"/dir/\xffname"))
        );
        assert!(
            matches!(raw.with_extension_in(px, b"\xfe"), Some(r3) if r3.eq_bytes(b"/dir/\xffname.\xfe"))
        );
        assert!(
            matches!(raw.with_extension_in(px, b".\xfe"), Some(r3d) if r3d.eq_bytes(b"/dir/\xffname.\xfe"))
        );
        assert!(
            matches!(raw.with_extension_str_in(px, "o"), Some(r4) if r4.eq_bytes(b"/dir/\xffname.o"))
        );
        let win = rt::OsPath::from_str("C:\\dir.d\\file");
        assert!(
            matches!(win.with_extension_str_in(wn, "rs"), Some(w1) if w1.eq_bytes(b"C:\\dir.d\\file.rs"))
        );
        assert!(
            matches!(rt::OsPath::from_str("C:\\dir.d\\file.rs").with_extension_in(wn, b""), Some(w2) if w2.eq_bytes(b"C:\\dir.d\\file"))
        );
        assert!(matches!(
            rt::OsPath::from_str("C:\\").with_extension_str_in(wn, "rs"),
            None
        ));
        assert!(matches!(
            rt::OsPath::from_str("/").with_extension_str_in(px, "rs"),
            None
        ));
        assert!(matches!(
            rt::OsPath::from_str("a/..").with_extension_str_in(px, "rs"),
            None
        ));
        let host = rt::OsPath::from_str("sample.txt");
        assert!(matches!(host.with_extension_str("bin"), Some(h1) if h1.eq_bytes(b"sample.bin")));
        assert!(matches!(host.with_extension(b""), Some(h2) if h2.eq_bytes(b"sample")));
        Ok(())
    });
}

// std/path/os_path_tests.blood
#[test]
#[cfg(test)]
fn ospath_readers_and_byte_predicates_do_not_allocate_on_the_heap() {
    rt::testing::check(|| {
        let posix_p = rt::OsPath::from_str("/0123456789abcdef0123456789abcdef/archive.tar.gz");
        let win_p = rt::OsPath::from_str("C:\\0123456789abcdef0123456789abcdef\\archive.tar.gz");
        let root = rt::OsPath::from_str("/");
        let empty = rt::OsPath::new();
        let dash = rt::OsPath::from_str("-");
        let raw_bad = rt::OsPath::from_bytes(b"/dir/\xff\x00file.txt");
        assert!(rt::path::os_path_tests::os_path_readers_zero_alloc(
            &posix_p, &win_p, &root, &empty, &dash, &raw_bad
        ));
        Ok(())
    });
}
