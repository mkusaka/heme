//! Translated from `std.tests.path`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path_tests.blood
#[test]
#[cfg(test)]
fn path_join_trim_slashes_is_root_and_is_abs_cover_empty_root_and_trailing_slashes() {
    rt::testing::check(|| {
        assert_eq!(&*rt::path::join("", "a/b"), "a/b");
        assert_eq!(&*rt::path::join("a/b", ""), "a/b");
        assert_eq!(&*rt::path::join("", ""), "");
        assert_eq!(&*rt::path::join("a", "b"), "a/b");
        assert_eq!(&*rt::path::join("a/", "b"), "a/b");
        assert_eq!(&*rt::path::join("/", "a"), "/a");
        assert_eq!(&*rt::path::join("///", "a"), "///a");
        assert_eq!(&*rt::path::join("a/b", "/abs"), "/abs");
        assert_eq!(rt::path::trim_slashes(""), 0);
        assert_eq!(rt::path::trim_slashes("/"), 0);
        assert_eq!(rt::path::trim_slashes("///"), 0);
        assert_eq!(rt::path::trim_slashes("a/b///"), 3);
        assert!(
            rt::path::is_root("/")
                && rt::path::is_root(".")
                && !rt::path::is_root("")
                && !rt::path::is_root("/a")
        );
        assert!(
            rt::path::is_abs("/")
                && rt::path::is_abs("/a")
                && !rt::path::is_abs("")
                && !rt::path::is_abs("a")
        );
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn path_normalize_and_relative_match_reference_oracle_across_tricky_edge_shapes() {
    rt::testing::check(|| {
        let samples: [Str; 30] = [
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
        ];
        for p in samples.iter() {
            let abs: bool = rt::path::is_abs(p);
            assert_eq!(
                &*rt::path::normalize(p),
                &*rt::path_tests::ref_join(abs, &rt::path_tests::ref_fold(p, abs), 0, 0)
            );
        }
        assert_eq!(&*rt::path::normalize("/a/b\0c/../d"), "/a/d");
        assert_eq!(&*rt::path::normalize("a\0b"), "a\0b");
        assert_eq!(&*rt::path::normalize("a"), "a");
        // Explicit regressions for re-matching base after leading `..`, clamping at `/`, and 4+ `..`.
        // Explicit regressions for re-matching base after leading `..`, clamping at `/`, and 4+ `..`.
        assert_eq!(&*rt::path::relative("/repo", "../repo/a"), "a");
        assert_eq!(&*rt::path::relative("/a/b", "../b/c"), "c");
        assert_eq!(&*rt::path::relative("/a", "../../a/c"), "c");
        assert_eq!(&*rt::path::relative("/a", "../../x/../../y"), "../y");
        assert_eq!(&*rt::path::relative("/", "../a"), "a");
        assert_eq!(&*rt::path::relative("/a/b/c/d/e", "/a/x"), "../../../../x");
        assert_eq!(&*rt::path::relative("/a/b/c/d/e", "/"), "../../../../..");
        assert_eq!(&*rt::path::relative("a/b/c/d", "x"), "../../../../x");
        assert_eq!(&*rt::path::relative("a", "ab"), "../ab");
        assert_eq!(&*rt::path::relative("ab", "ac"), "../ac");
        // Full cross-product differential check over representative absolute and relative shapes.
        // Full cross-product differential check over representative absolute and relative shapes.
        let bases: [Str; 16] = [
            Str::new(),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("../.."),
            Str::lit("a"),
            Str::lit("a/b"),
            Str::lit("../a"),
            Str::lit("../a/b"),
            Str::lit("/"),
            Str::lit("//"),
            Str::lit("/a"),
            Str::lit("/a/b"),
            Str::lit("/a/b/"),
            Str::lit("/a/b/.."),
            Str::lit("/repo"),
            Str::lit("/a/b/c/d"),
        ];
        let paths: [Str; 18] = [
            Str::new(),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("../.."),
            Str::lit("a"),
            Str::lit("ab"),
            Str::lit("a/b"),
            Str::lit("a/c"),
            Str::lit("./a"),
            Str::lit("../a"),
            Str::lit("../b"),
            Str::lit("../b/c"),
            Str::lit("../../a/c"),
            Str::lit("../../b"),
            Str::lit("/"),
            Str::lit("/a"),
            Str::lit("/a/b/c/"),
            Str::lit("/repository/a"),
        ];
        for b in bases.iter() {
            for p in paths.iter() {
                assert_eq!(
                    &*rt::path::relative(b, p),
                    &*rt::path_tests::ref_relative(b, p)
                );
            }
        }
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn windows_prefix_parsing_absoluteness_roots_join_and_readers_handle_drive_unc_verbatim_and_device_paths()
 {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        let px: PathFlavor = PathFlavor::Posix;
        // Prefix kinds and absoluteness.
        // Prefix kinds and absoluteness.
        let p_drv_abs: WinPrefix = rt::path::parse_win_prefix(b"C:\\Users\\a");
        assert!(
            p_drv_abs.kind == WinPrefixKind::DriveAbs
                && p_drv_abs.drive == b'C'
                && p_drv_abs.has_root
                && p_drv_abs.prefix_end == 2
                && p_drv_abs.root_end == 3
        );
        let p_drv_fwd: WinPrefix = rt::path::parse_win_prefix(b"c:/Users/a");
        assert!(
            p_drv_fwd.kind == WinPrefixKind::DriveAbs
                && p_drv_fwd.drive == b'C'
                && p_drv_fwd.has_root
        );
        let p_drv_rel: WinPrefix = rt::path::parse_win_prefix(b"C:foo\\bar");
        assert!(
            p_drv_rel.kind == WinPrefixKind::DriveRel
                && p_drv_rel.drive == b'C'
                && !p_drv_rel.has_root
                && p_drv_rel.root_end == 2
        );
        let p_unc: WinPrefix = rt::path::parse_win_prefix(b"\\\\server\\share\\dir");
        assert!(
            p_unc.kind == WinPrefixKind::Unc
                && p_unc.has_root
                && p_unc.prefix_end == 14
                && p_unc.root_end == 15
        );
        let p_unc_fwd: WinPrefix = rt::path::parse_win_prefix(b"//server/share/dir");
        assert!(
            p_unc_fwd.kind == WinPrefixKind::Unc
                && p_unc_fwd.has_root
                && p_unc_fwd.prefix_end == 14
                && p_unc_fwd.root_end == 15
        );
        let p_verb_drv: WinPrefix = rt::path::parse_win_prefix(b"\\\\?\\C:\\dir\\f.txt");
        assert!(
            p_verb_drv.kind == WinPrefixKind::VerbatimDrive
                && p_verb_drv.drive == b'C'
                && p_verb_drv.prefix_end == 6
                && p_verb_drv.root_end == 7
        );
        let p_verb_unc: WinPrefix = rt::path::parse_win_prefix(b"\\\\?\\UNC\\srv\\sh\\f.txt");
        assert!(
            p_verb_unc.kind == WinPrefixKind::VerbatimUnc
                && p_verb_unc.prefix_end == 14
                && p_verb_unc.root_end == 15
        );
        let p_dev: WinPrefix = rt::path::parse_win_prefix(b"\\\\.\\pipe\\my.pipe");
        assert!(
            p_dev.kind == WinPrefixKind::Device && p_dev.prefix_end == 8 && p_dev.root_end == 9
        );
        let p_dev_q1: WinPrefix = rt::path::parse_win_prefix(b"\\\\?/GLOBALROOT/x");
        assert!(
            p_dev_q1.kind == WinPrefixKind::Device
                && p_dev_q1.prefix_end == 14
                && p_dev_q1.root_end == 15
        );
        let p_dev_q2: WinPrefix = rt::path::parse_win_prefix(b"//?/GLOBALROOT/x");
        assert!(
            p_dev_q2.kind == WinPrefixKind::Device
                && p_dev_q2.prefix_end == 14
                && p_dev_q2.root_end == 15
        );
        let p_dev_bare_q: WinPrefix = rt::path::parse_win_prefix(b"//?");
        assert!(
            p_dev_bare_q.kind == WinPrefixKind::Device
                && p_dev_bare_q.prefix_end == 3
                && p_dev_bare_q.root_end == 3
        );
        let p_dev_bare_d: WinPrefix = rt::path::parse_win_prefix(b"\\\\.");
        assert!(
            p_dev_bare_d.kind == WinPrefixKind::Device
                && p_dev_bare_d.prefix_end == 3
                && p_dev_bare_d.root_end == 3
        );
        // Win32 folds `/` to `\` in non-verbatim device paths, so `//?/GLOBALROOT/x` lies under
        // `\\?/GLOBALROOT`, but never under the strictly verbatim `\\?\GLOBALROOT`.
        // Win32 folds `/` to `\` in non-verbatim device paths, so `//?/GLOBALROOT/x` lies under
        // `\\?/GLOBALROOT`, but never under the strictly verbatim `\\?\GLOBALROOT`.
        assert!(rt::path::is_under_in(
            w,
            "//?/GLOBALROOT/x",
            "\\\\?/GLOBALROOT"
        ));
        assert!(!rt::path::is_under_in(
            w,
            "//?/GLOBALROOT/x",
            "\\\\?\\GLOBALROOT"
        ));
        assert!(!rt::path::is_under_in(
            w,
            "\\\\.\\GLOBALROOT\\x",
            "//?/GLOBALROOT"
        ));
        let p_triple: WinPrefix = rt::path::parse_win_prefix(b"///not-unc");
        assert!(p_triple.kind == WinPrefixKind::Rooted && p_triple.has_root);
        // is_abs_in and has_win_prefix.
        // is_abs_in and has_win_prefix.
        assert!(
            rt::path::is_abs_in(w, "C:\\a")
                && rt::path::is_abs_in(w, "c:/a")
                && rt::path::is_abs_in(w, "C:\\")
        );
        assert!(
            !rt::path::is_abs_in(w, "C:foo")
                && !rt::path::is_abs_in(w, "C:")
                && rt::path::has_win_prefix("C:foo")
        );
        assert!(
            rt::path::is_abs_in(w, "\\\\server\\share")
                && rt::path::is_abs_in(w, "//server/share/a")
        );
        assert!(
            rt::path::is_abs_in(w, "\\\\?\\C:\\a")
                && rt::path::is_abs_in(w, "\\\\?\\UNC\\s\\sh")
                && rt::path::is_abs_in(w, "\\\\.\\COM1")
        );
        assert!(
            rt::path::is_abs_in(w, "\\a")
                && rt::path::is_abs_in(w, "/a")
                && !rt::path::is_abs_in(w, "a\\b")
                && !rt::path::is_abs_in(w, "")
        );
        // POSIX treats backslashes and drive letters as ordinary filename characters.
        // POSIX treats backslashes and drive letters as ordinary filename characters.
        assert!(
            !rt::path::is_abs_in(px, "C:\\a")
                && !rt::path::is_abs_in(px, "\\\\server\\share")
                && !rt::path::is_abs_in(px, "\\a")
        );
        // is_root_in on Windows roots vs non-roots.
        // is_root_in on Windows roots vs non-roots.
        assert!(
            rt::path::is_root_in(w, "C:\\")
                && rt::path::is_root_in(w, "C:/")
                && rt::path::is_root_in(w, "C:\\\\\\")
        );
        assert!(
            rt::path::is_root_in(w, "\\\\server\\share")
                && rt::path::is_root_in(w, "\\\\server\\share\\")
        );
        assert!(
            rt::path::is_root_in(w, "\\\\?\\C:\\")
                && rt::path::is_root_in(w, "\\\\?\\UNC\\s\\sh\\")
                && rt::path::is_root_in(w, "\\\\.\\COM1")
        );
        assert!(
            rt::path::is_root_in(w, "\\")
                && rt::path::is_root_in(w, "/")
                && rt::path::is_root_in(w, ".")
        );
        assert!(
            !rt::path::is_root_in(w, "C:\\a")
                && !rt::path::is_root_in(w, "C:")
                && !rt::path::is_root_in(w, "\\\\server\\share\\a")
                && !rt::path::is_root_in(w, "")
        );
        // join_in on Windows.
        // join_in on Windows.
        assert_eq!(&*rt::path::join_in(w, "C:\\Users", "dev"), "C:\\Users\\dev");
        assert_eq!(&*rt::path::join_in(w, "C:\\", "Users"), "C:\\Users");
        assert_eq!(&*rt::path::join_in(w, "C:/", "Users"), "C:/Users");
        assert_eq!(&*rt::path::join_in(w, "C:", "foo"), "C:foo");
        assert_eq!(&*rt::path::join_in(w, "C:\\dir", "\\root"), "C:\\root");
        assert_eq!(&*rt::path::join_in(w, "C:\\dir", "/root"), "C:/root");
        assert_eq!(&*rt::path::join_in(w, "C:\\dir", "D:\\other"), "D:\\other");
        assert_eq!(&*rt::path::join_in(w, "C:\\dir", "D:rel"), "D:rel");
        assert_eq!(
            &*rt::path::join_in(w, "C:\\dir", "\\\\srv\\sh\\f"),
            "\\\\srv\\sh\\f"
        );
        assert_eq!(
            &*rt::path::join_in(w, "\\\\srv\\sh", "dir"),
            "\\\\srv\\sh\\dir"
        );
        assert_eq!(
            &*rt::path::join_in(w, "\\\\srv\\sh\\", "dir"),
            "\\\\srv\\sh\\dir"
        );
        assert_eq!(&*rt::path::join_in(w, "a", "b"), "a\\b");
        // A rooted child on a verbatim base keeps the verbatim prefix and roots with `\`.
        // A rooted child on a verbatim base keeps the verbatim prefix and roots with `\`.
        assert_eq!(
            &*rt::path::join_in(w, "\\\\?\\C:\\dir", "/foo"),
            "\\\\?\\C:\\foo"
        );
        assert_eq!(
            &*rt::path::join_in(w, "\\\\?\\C:\\dir", "\\foo"),
            "\\\\?\\C:\\foo"
        );
        // parent, file_name, extension (both owned and zero-copy view).
        // parent, file_name, extension (both owned and zero-copy view).
        assert_eq!(
            &*rt::path::parent_in(w, "C:\\a\\b.blood").unwrap_or_else(|_| Str::lit("NONE")),
            "C:\\a"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "C:\\a").unwrap_or_else(|_| Str::lit("NONE")),
            "C:\\"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "C:\\a\\").unwrap_or_else(|_| Str::lit("NONE")),
            "C:\\"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "C:\\").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "C:").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "C:foo.txt").unwrap_or_else(|_| Str::lit("NONE")),
            "C:"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\srv\\sh").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\srv\\sh\\").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\srv\\sh\\a").unwrap_or_else(|_| Str::lit("NONE")),
            "\\\\srv\\sh\\"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\srv\\sh\\a\\b").unwrap_or_else(|_| Str::lit("NONE")),
            "\\\\srv\\sh\\a"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\?\\C:\\").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\?\\C:\\a\\b").unwrap_or_else(|_| Str::lit("NONE")),
            "\\\\?\\C:\\a"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "a/b\\c.blood").unwrap_or_else(|_| Str::lit("NONE")),
            "a/b"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "C:\\a\\b.blood").unwrap_or_else(|_| Str::lit("NONE")),
            "b.blood"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "C:\\a\\").unwrap_or_else(|_| Str::lit("NONE")),
            "a"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "C:\\").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "C:").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "C:foo.txt").unwrap_or_else(|_| Str::lit("NONE")),
            "foo.txt"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "\\\\srv\\sh").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "\\\\srv\\sh\\leaf.rs")
                .unwrap_or_else(|_| Str::lit("NONE")),
            "leaf.rs"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "\\\\?\\UNC\\srv\\sh\\leaf.rs")
                .unwrap_or_else(|_| Str::lit("NONE")),
            "leaf.rs"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "C:\\a\\..").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::extension_in(w, "C:\\dir.d\\file.blood")
                .unwrap_or_else(|_| Str::lit("NONE")),
            "blood"
        );
        assert_eq!(
            &*rt::path::extension_in(w, "C:\\dir.d\\leaf").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::extension_in(w, "C:\\.gitignore").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert!(matches!(rt::path::parent_view_in(w, "C:\\a\\b"), Some(value) if value == "C:\\a"));
        assert!(
            matches!(rt::path::file_name_view_in(w, "a/b\\c.txt"), Some(value) if value == "c.txt")
        );
        assert!(
            matches!(rt::path::extension_view_in(w, "a/b\\c.txt"), Some(value) if value == "txt")
        );
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn device_prefixed_windows_paths_are_kept_as_written_but_split_on_forward_slashes_unlike_verbatim_paths()
 {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        assert!(rt::path::win_is_verbatim_path("\\\\.\\pipe\\my.pipe"));
        assert!(rt::path::win_is_verbatim_path("\\\\?\\C:\\dir\\f.txt"));
        assert!(rt::path::win_is_verbatim_path("\\\\?\\UNC\\srv\\sh\\f.txt"));
        assert!(rt::path::win_is_verbatim_path("\\\\."));
        assert!(!rt::path::win_is_verbatim_path("C:\\dir\\f.txt"));
        assert!(!rt::path::win_is_verbatim_path("\\\\srv\\sh\\f.txt"));
        assert!(!rt::path::win_is_verbatim_path("a\\b"));
        // Only `\\?\` is verbatim: Win32 converts `/` to `\` in `\\.\` and `//./` device paths, so
        // `/` separates there. The leaf of `\\.\pipe\a/b` is `b` and its parent is `\\.\pipe\a`.
        // Only `\\?\` is verbatim: Win32 converts `/` to `\` in `\\.\` and `//./` device paths, so
        // `/` separates there. The leaf of `\\.\pipe\a/b` is `b` and its parent is `\\.\pipe\a`.
        assert_eq!(
            &*rt::path::file_name_in(w, "\\\\.\\pipe\\a/b").unwrap_or_else(|_| Str::lit("NONE")),
            "b"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\.\\pipe\\a/b").unwrap_or_else(|_| Str::lit("NONE")),
            "\\\\.\\pipe\\a"
        );
        assert_eq!(
            &*rt::path::file_name_in(w, "//./pipe/a/b").unwrap_or_else(|_| Str::lit("NONE")),
            "b"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "//./pipe/a/b").unwrap_or_else(|_| Str::lit("NONE")),
            "//./pipe/a"
        );
        assert!(rt::path::is_under_in(
            w,
            "\\\\.\\pipe\\a/b",
            "\\\\.\\pipe\\a"
        ));
        assert_eq!(
            &*rt::path::trim_dir_in(w, "\\\\.\\pipe\\a/"),
            "\\\\.\\pipe\\a"
        );
        // `\\?\` stays strictly verbatim: `/` is a literal name byte, never a separator.
        // `\\?\` stays strictly verbatim: `/` is a literal name byte, never a separator.
        assert_eq!(
            &*rt::path::file_name_in(w, "\\\\?\\C:\\dir\\a/b").unwrap_or_else(|_| Str::lit("NONE")),
            "a/b"
        );
        assert_eq!(
            &*rt::path::parent_in(w, "\\\\?\\C:\\dir\\a/b").unwrap_or_else(|_| Str::lit("NONE")),
            "\\\\?\\C:\\dir"
        );
        assert!(!rt::path::is_under_in(
            w,
            "\\\\?\\C:\\dir\\a/b",
            "\\\\?\\C:\\dir\\a"
        ));
        assert_eq!(
            &*rt::path::trim_dir_in(w, "\\\\?\\C:\\dir/"),
            "\\\\?\\C:\\dir/"
        );
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn join_in_roots_a_forward_slash_child_on_a_verbatim_base_with_a_backslash_so_the_prefix_kind_survives()
 {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        // `\\?\C:/foo` would re-parse as a generic `Verbatim` prefix, since `/` does not separate there.
        // `\\?\C:/foo` would re-parse as a generic `Verbatim` prefix, since `/` does not separate there.
        let drv: Str = rt::path::join_in(w, "\\\\?\\C:\\dir", "/foo");
        assert_eq!(&*drv, "\\\\?\\C:\\foo");
        let drv_p: WinPrefix = rt::path::parse_win_prefix(drv.as_bytes());
        assert!(
            drv_p.kind == WinPrefixKind::VerbatimDrive
                && drv_p.drive == b'C'
                && drv_p.root_end == 7
        );
        assert_eq!(
            &*rt::path::file_name_in(w, &drv).unwrap_or_else(|_| Str::lit("NONE")),
            "foo"
        );
        let unc: Str = rt::path::join_in(w, "\\\\?\\UNC\\srv\\sh\\dir", "/foo/bar");
        assert_eq!(&*unc, "\\\\?\\UNC\\srv\\sh\\foo/bar");
        assert!(rt::path::parse_win_prefix(unc.as_bytes()).kind == WinPrefixKind::VerbatimUnc);
        // Non-verbatim bases keep the child's bytes as written: `/` already separates there.
        // Non-verbatim bases keep the child's bytes as written: `/` already separates there.
        assert_eq!(&*rt::path::join_in(w, "C:\\dir", "/root"), "C:/root");
        assert_eq!(
            &*rt::path::join_in(w, "\\\\.\\pipe\\x", "/y"),
            "\\\\.\\pipe/y"
        );
        assert_eq!(
            &*rt::path::join_in(w, "\\\\srv\\sh\\d", "/y"),
            "\\\\srv\\sh/y"
        );
        // Relative child with '/' stays unchanged on a verbatim base; device base ending in '/' is preserved.
        // Relative child with '/' stays unchanged on a verbatim base; device base ending in '/' is preserved.
        assert_eq!(
            &*rt::path::join_in(w, "\\\\?\\C:\\dir", "foo/bar"),
            "\\\\?\\C:\\dir\\foo/bar"
        );
        assert_eq!(&*rt::path::join_in(w, "\\\\.\\pipe/", "x"), "\\\\.\\pipe/x");
        // Non-verbatim '?' device prefixes must not be promoted to literal '\\?\\' by win_prefix_str.
        // Non-verbatim '?' device prefixes must not be promoted to literal '\\?\\' by win_prefix_str.
        assert_eq!(
            &*rt::path::resolve_start_in(w, "C:\\work", "//?/C:/dir").prefix,
            "//?/C:"
        );
        assert_eq!(
            &*rt::path::resolve_start_in(w, "C:\\work", "\\\\?/C:/dir").prefix,
            "\\\\?/C:"
        );
        assert_eq!(
            &*rt::path::resolve_start_in(w, "C:\\work", "//?").prefix,
            "//?"
        );
        assert_eq!(
            &*rt::path::resolve_start_in(w, "C:\\work", "//./pipe/x").prefix,
            "\\\\.\\pipe"
        );
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn normalize_in_matches_ospath_byte_normalization_on_repo_fixtures_and_seeded_random_paths() {
    rt::testing::check(|| {
        let px: PathFlavor = PathFlavor::Posix;
        let w: PathFlavor = PathFlavor::Windows;
        let fixtures: [Str; 27] = [
            Str::lit("std/path.blood"),
            Str::lit("std/path/os_path.blood"),
            Str::lit("std/path_tests.blood"),
            Str::lit("compiler/drive/main.blood"),
            Str::lit("apps/word/src/cli.blood"),
            Str::lit("docs/README.md"),
            Str::lit("./std//path/../path.blood"),
            Str::lit("std/path/./os_path.blood/"),
            Str::lit("std/path/os_path.blood///"),
            Str::lit("/Users/dev/repo/std/path.blood"),
            Str::lit("/repo///a/./b/../c/"),
            Str::lit("../repo/std/path.blood"),
            Str::lit("..//..//std//path.blood"),
            Str::lit("/a/b/c/d/e/../../../../x"),
            Str::lit("std/caf\u{00e9}/\u{65e5}\u{672c}.blood"),
            Str::lit("C:\\repo\\blood\\std\\path.blood"),
            Str::lit("C:/repo//blood/./std/../path.blood"),
            Str::lit("C:\\"),
            Str::lit("C:/"),
            Str::lit("C:"),
            Str::lit("C:a/../b\\c"),
            Str::lit("c:\\repo\\..\\repo\\std\\path.blood"),
            Str::lit("\\\\server\\share\\repo\\std\\path.blood"),
            Str::lit("//server/share/a/../b/"),
            Str::lit("\\\\?\\C:\\repo\\..\\std\\path.blood"),
            Str::lit("\\\\.\\pipe\\std\\path.blood"),
            Str::lit("a/b\\../c/./d//"),
        ];
        for s in fixtures.iter() {
            let p: OsPath = rt::OsPath::from_str(s);
            let np: Str = rt::path::normalize_in(px, s);
            let nw: Str = rt::path::normalize_in(w, s);
            assert_eq!(&*np, &*p.normalize_in(px).to_str()?);
            assert_eq!(&*nw, &*p.normalize_in(w).to_str()?);
            assert_eq!(&*rt::path::normalize_in(px, &np), &*np);
            assert_eq!(&*rt::path::normalize_in(w, &nw), &*nw);
        }
        let alphabet: [Str; 12] = [
            Str::lit("/"),
            Str::lit("/"),
            Str::lit("\\"),
            Str::lit("."),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("c"),
            Str::lit("C"),
            Str::lit(":"),
            Str::lit(" "),
        ];
        let mut seed: u64 = 1193612851;
        for _i in 0u64..256 {
            seed = (seed * 1103515245 + 12345) % 2147483648;
            let len: u64 = (seed % 96) + 1;
            let mut s: Str = Str::new();
            for _j in 0u64..len {
                seed = (seed * 1103515245 + 12345) % 2147483648;
                s.push_str(&alphabet[(seed % alphabet.len() as u64) as usize]);
            }
            let p: OsPath = rt::OsPath::from_str(&s);
            let np: Str = rt::path::normalize_in(px, &s);
            let nw: Str = rt::path::normalize_in(w, &s);
            assert_eq!(&*np, &*p.normalize_in(px).to_str()?);
            assert_eq!(&*nw, &*p.normalize_in(w).to_str()?);
            assert_eq!(&*rt::path::normalize_in(px, &np), &*np);
            assert_eq!(&*rt::path::normalize_in(w, &nw), &*nw);
        }
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn std_path_split_paths_in_handles_posix_colons_and_windows_quoted_semicolons() {
    rt::testing::check(|| {
        let p: PathFlavor = PathFlavor::Posix;
        let w: PathFlavor = PathFlavor::Windows;
        assert_eq!(rt::path::split_paths_in(p, "").len() as u64, 0);
        assert_eq!(rt::path::split_paths_in(p, ":::").len() as u64, 0);
        assert!(
            rt::path::split_paths_in(p, ":/usr/bin::/bin:")
                == vec![Str::lit("/usr/bin"), Str::lit("/bin")]
        );
        assert!(
            rt::path::split_paths_in(p, "/a/\"b\":/c")
                == vec![Str::lit("/a/\"b\""), Str::lit("/c")]
        );
        assert_eq!(rt::path::split_paths_in(w, "").len() as u64, 0);
        assert_eq!(rt::path::split_paths_in(w, ";;;").len() as u64, 0);
        assert!(rt::path::split_paths_in(w, "\"\";C:\\bin;\"\"") == vec![Str::lit("C:\\bin")]);
        assert!(
            rt::path::split_paths_in(
                w,
                "\"C:\\Program Files;v2\\bin\";C:\\Windows;D:\\\"My Tools\"\\bin"
            ) == vec![
                Str::lit("C:\\Program Files;v2\\bin"),
                Str::lit("C:\\Windows"),
                Str::lit("D:\\My Tools\\bin")
            ]
        );
        let sample: Str = { Str::lit("/a:/b") };
        assert!(
            rt::path::split_paths(&sample)
                == rt::path::split_paths_in(rt::path::host_flavor(), &sample)
        );
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn std_path_simd_swar_boundaries_sso_joins_windows_clean_fast_paths_and_const_eval() {
    rt::testing::check(|| {
        assert!((*rt::path_tests::PATH_SIMD_CONST_OK));
        let px: PathFlavor = PathFlavor::Posix;
        let wn: PathFlavor = PathFlavor::Windows;
        // Exact SSO boundary (21..26 bytes) for POSIX and Windows joins
        // Exact SSO boundary (21..26 bytes) for POSIX and Windows joins
        assert_eq!(
            &*rt::path::join("0123456789abcd", "012345"),
            "0123456789abcd/012345"
        );
        assert_eq!(
            &*rt::path::join("0123456789abcde", "012345"),
            "0123456789abcde/012345"
        );
        assert_eq!(
            &*rt::path::join("0123456789abcde", "0123456"),
            "0123456789abcde/0123456"
        );
        assert_eq!(
            &*rt::path::join("0123456789abcdef", "0123456"),
            "0123456789abcdef/0123456"
        );
        assert_eq!(
            &*rt::path::join_in(wn, "C:\\0123456789ab", "0123456"),
            "C:\\0123456789ab\\0123456"
        );
        assert_eq!(
            &*rt::path::join_in(wn, "C:\\0123456789abc", "0123456"),
            "C:\\0123456789abc\\0123456"
        );
        // Extension 32-byte single-load boundary (dot at end-32, end-31, end-33, leading dotfile)
        // Extension 32-byte single-load boundary (dot at end-32, end-31, end-33, leading dotfile)
        let p32_dot: Str = Str::lit("/.0123456789abcdef0123456789abcde");
        assert!(matches!(rt::path::extension_view(&p32_dot), None));
        assert!(
            (match rt::path::extension_view("/a.0123456789abcdef0123456789abcde") {
                Some(e) => e == "0123456789abcdef0123456789abcde",
                None => false,
            })
        );
        assert!(
            (match rt::path::extension_view("/x/.0123456789abcdef0123456789ab") {
                Some(_) => false,
                None => true,
            })
        );
        assert!(matches!(
            rt::path::extension_view("/0123456789abcdef0123456789abcdef/.."),
            None
        ));
        assert!(
            (match rt::path::extension_view("/0123456789abcdef0123456789abcdef/a..") {
                Some(e) => e == "",
                None => false,
            })
        );
        assert!(
            (match rt::path::extension_view_in(wn, "C:\\0123456789abcdef0123456789abcdef\\x.rs") {
                Some(e) => e == "rs",
                None => false,
            })
        );
        // relative_in partial-component prefix & Windows clean fast path
        // relative_in partial-component prefix & Windows clean fast path
        assert_eq!(&*rt::path::relative("/a/..x", "/a/.."), "../..");
        assert_eq!(&*rt::path::relative("/a/.x", "/a/."), "..");
        assert_eq!(&*rt::path::relative("/a/foo", "/a/foobar"), "../foobar");
        assert_eq!(&*rt::path::relative("/a/b", "/a/b/"), ".");
        assert_eq!(
            &*rt::path::relative_in(
                wn,
                "C:\\0123456789abcdef\\sub\\a",
                "c:\\0123456789abcdef\\sub\\b"
            ),
            "..\\b"
        );
        assert_eq!(
            &*rt::path::relative_in(wn, "C:\\a\\b", "C:\\a\\b\\c\\d"),
            "c\\d"
        );
        assert_eq!(
            &*rt::path::relative_in(wn, "C:\\a\\b\\c", "C:\\a"),
            "..\\.."
        );
        // 32+ separator sweep & SIMD clean boundary sweep 0..70
        // 32+ separator sweep & SIMD clean boundary sweep 0..70
        let a: Str = rt::text::repeat("a", 70);
        assert_eq!(
            &*rt::path::trim_dir_in(px, &rt::str_concat("/d", &rt::text::repeat("/", 48))),
            "/d"
        );
        assert_eq!(
            &*rt::path::trim_dir_in(wn, &rt::str_concat("C:\\d", &rt::text::repeat("\\", 48))),
            "C:\\d"
        );
        assert!(rt::path::is_under_in(
            px,
            &rt::str_concat(&rt::text::repeat("/", 40), "x"),
            "/"
        ));
        assert!(!rt::path::is_under_in(px, &rt::text::repeat("/", 40), "/"));
        assert_eq!(
            rt::path::split_paths_in(px, &rt::text::repeat(":", 80)).len() as u64,
            0
        );
        assert_eq!(
            rt::path::split_paths_in(wn, &rt::text::repeat(";", 80)).len() as u64,
            0
        );
        for len in 0u64..70 {
            let s: Str = Str::from(&a[..len as usize]);
            let ok: Str = rt::str_concat("/", &s);
            assert_eq!(
                &*rt::path::normalize_in(px, &rt::str_concat(&ok, "/..")),
                "/"
            );
            assert_eq!(
                &*rt::path::normalize_in(px, &rt::str_concat(&ok, "/.h")),
                &*(if len == 0 {
                    Str::lit("/.h")
                } else {
                    rt::str_concat(&ok, "/.h")
                })
            );
            let wok: Str = rt::str_concat("C:\\", &s);
            assert_eq!(&*rt::path::normalize_in(wn, &wok), &*wok);
            assert_eq!(
                &*rt::path::normalize_in(wn, &rt::str_concat(&wok, "/x")),
                &*(if len == 0 {
                    Str::lit("C:\\x")
                } else {
                    rt::str_concat(&wok, "\\x")
                })
            );
        }
        // OsPath display_safe rewind across long ASCII + multibyte + invalid byte & Ord.cmp
        // OsPath display_safe rewind across long ASCII + multibyte + invalid byte & Ord.cmp
        let mut vb: Bytes = Bytes::new();
        rt::push_bytes(&mut vb, "/0123456789abcdef0123456789abcdef/café".as_bytes());
        rt::push_byte(&mut vb, 0xff);
        rt::push_bytes(&mut vb, "/end".as_bytes());
        let op: OsPath = rt::OsPath::from_owned_bytes(vb);
        assert_eq!(
            &*op.display_safe(),
            "/0123456789abcdef0123456789abcdef/café\\xff/end"
        );
        assert!(matches!(
            rt::OsPath::from_str("/0123456789abcdef0123456789abcdef/a")
                .cmp(&rt::OsPath::from_str("/0123456789abcdef0123456789abcdef/b")),
            Ordering::Less
        ));
        assert!(rt::OsPath::from_str("-").is_dash() && !rt::OsPath::from_str("--").is_dash());
        Ok(())
    });
}
