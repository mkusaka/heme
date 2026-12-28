//! Translated from `std.tests.path`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path_tests.blood
#[test]
#[cfg(test)]
fn path_views_answer_exactly_what_the_owned_readers_answer_on_every_edge_shape() {
    rt::testing::check(|| {
        let ps: [Str; 8] = [
            Str::new(),
            Str::lit("/"),
            Str::lit("foo"),
            Str::lit("foo.tar.gz"),
            Str::lit(".hidden"),
            Str::lit("a/b/c.blood"),
            Str::lit("a/b/"),
            Str::lit("/a"),
        ];
        let names: [Str; 8] = [
            Str::new(),
            Str::new(),
            Str::lit("foo"),
            Str::lit("foo.tar.gz"),
            Str::lit(".hidden"),
            Str::lit("c.blood"),
            Str::lit("b"),
            Str::lit("a"),
        ];
        let parents: [Str; 8] = [
            Str::new(),
            Str::new(),
            Str::new(),
            Str::new(),
            Str::new(),
            Str::lit("a/b"),
            Str::lit("a"),
            Str::lit("/"),
        ];
        let extensions: [Str; 8] = [
            Str::new(),
            Str::new(),
            Str::new(),
            Str::lit("gz"),
            Str::new(),
            Str::lit("blood"),
            Str::new(),
            Str::new(),
        ];
        for i in 0u64..8 {
            let p = &ps[i as usize];
            assert_eq!(
                &*rt::path::file_name(p).unwrap_or_default(),
                &*names[i as usize]
            );
            assert_eq!(
                &*rt::path::parent(p).unwrap_or_default(),
                &*parents[i as usize]
            );
            assert_eq!(
                &*rt::path::extension(p).unwrap_or_default(),
                &*extensions[i as usize]
            );
            match rt::path::file_name_view(p) {
                Some(value) => {
                    assert_eq!(AsRef::<str>::as_ref(&value), &*names[i as usize]);
                }
                None => {
                    assert_eq!(&*names[i as usize], "");
                }
            }
            match rt::path::parent_view(p) {
                Some(value) => {
                    assert_eq!(AsRef::<str>::as_ref(&value), &*parents[i as usize]);
                }
                None => {
                    assert_eq!(&*parents[i as usize], "");
                }
            }
            match rt::path::extension_view(p) {
                Some(value) => {
                    assert_eq!(AsRef::<str>::as_ref(&value), &*extensions[i as usize]);
                }
                None => {
                    assert_eq!(&*extensions[i as usize], "");
                }
            }
        }
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn a_path_view_reads_a_lend_of_the_same_bytes() {
    rt::testing::check(|| {
        assert_eq!(&*rt::path_tests::extension_of("a/b.tar.gz"), "gz");
        assert_eq!(&*rt::path_tests::extension_of(".hidden"), "");
        assert_eq!(&*rt::path_tests::extension_of("a/b/"), "");
        Ok(())
    });
}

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
fn path_readers_handle_dotfiles_parent_dots_dot_segments_and_repeated_slashes() {
    rt::testing::check(|| {
        assert_eq!(
            &*rt::path::file_name(".gitignore").unwrap_or_default(),
            ".gitignore"
        );
        assert_eq!(&*rt::path::extension(".gitignore").unwrap_or_default(), "");
        assert!(matches!(rt::path::extension_view(".gitignore"), None));
        assert_eq!(
            &*rt::path::extension(".env.local").unwrap_or_default(),
            "local"
        );
        assert_eq!(&*rt::path_tests::extension_of(".env.local"), "local");
        assert_eq!(&*rt::path::extension("/a/b.c/leaf").unwrap_or_default(), "");
        assert!(matches!(rt::path::extension_view("/a/b.c/leaf"), None));
        assert_eq!(
            &*rt::path::extension("trailing.").unwrap_or_else(|_| Str::lit("miss")),
            ""
        );
        assert!(matches!(rt::path::extension_view("trailing."), Some(value) if value == ""));
        assert_eq!(&*rt::path::extension("..foo").unwrap_or_default(), "foo");
        assert!(matches!(rt::path::file_name_view("///"), None));
        assert!(matches!(rt::path::file_name_view("."), None));
        assert!(matches!(rt::path::file_name_view(".."), None));
        assert!(matches!(rt::path::file_name_view("a/."), None));
        assert!(matches!(rt::path::file_name_view("a/.."), None));
        assert!(matches!(rt::path::parent_view("///"), None));
        assert!(matches!(rt::path::parent_view("///a///"), Some(value) if value == "/"));
        assert!(matches!(rt::path::parent_view("a///b///"), Some(value) if value == "a"));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn path_normalize_and_relative_cover_clean_fast_paths_dots_and_shared_escapes() {
    rt::testing::check(|| {
        assert_eq!(&*rt::path::normalize(""), ".");
        assert_eq!(&*rt::path::normalize("."), ".");
        assert_eq!(&*rt::path::normalize("./"), ".");
        assert_eq!(&*rt::path::normalize(".."), "..");
        assert_eq!(&*rt::path::normalize("../"), "..");
        assert_eq!(&*rt::path::normalize("../a/b/.."), "../a");
        assert_eq!(&*rt::path::normalize("../../a"), "../../a");
        assert_eq!(&*rt::path::normalize("/"), "/");
        assert_eq!(&*rt::path::normalize("///"), "/");
        assert_eq!(&*rt::path::normalize("/../../a//b/./c/"), "/a/b/c");
        assert_eq!(&*rt::path::normalize(".gitignore"), ".gitignore");
        assert_eq!(&*rt::path::normalize("a/..."), "a/...");
        assert_eq!(&*rt::path::relative("/repo", "/repo"), ".");
        assert_eq!(
            &*rt::path::relative("/repo/", "/repo/src/main.blood/"),
            "src/main.blood"
        );
        assert_eq!(
            &*rt::path::relative("/repo", "/repository/a"),
            "../repository/a"
        );
        assert_eq!(&*rt::path::relative("/repo", "sub/../file"), "file");
        assert_eq!(&*rt::path::relative("rel", "/abs/x/"), "/abs/x");
        assert_eq!(&*rt::path::relative("../a", "../b"), "../b");
        assert_eq!(&*rt::path::relative("..", ".."), ".");
        assert_eq!(&*rt::path::relative("a", "../b"), "../../b");
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn relative_returns_an_empty_path_when_it_would_need_an_unknown_directory_name() {
    rt::testing::check(|| {
        assert_eq!(&*rt::path::relative("../b", "c/d"), "");
        assert_eq!(&*rt::path::relative("..", "b"), "");
        assert_eq!(&*rt::path::relative("../x", "a"), "");
        assert_eq!(&*rt::path::relative("../../x", ".."), "");
        assert_eq!(&*rt::path::relative("..", "."), "");
        assert_eq!(&*rt::path::relative("a/../../x", "b/../c"), "");
        // Shared parents cancel, and the target can still climb further.
        // Shared parents cancel, and the target can still climb further.
        assert_eq!(&*rt::path::relative("../../x", "../../y"), "../y");
        assert_eq!(&*rt::path::relative("../x", "../../y"), "../../y");
        assert_eq!(&*rt::path::relative("../x", "a/../../y"), "../y");
        assert_eq!(&*rt::path::relative("/../x", "/y"), "../y");
        assert_eq!(&*rt::path::relative("../x", "/y"), "/y");
        let w = PathFlavor::Windows;
        assert_eq!(&*rt::path::relative_in(w, "..\\b", "c\\d"), "");
        assert_eq!(&*rt::path::relative_in(w, "C:a/../../x", "c:y"), "");
        assert_eq!(&*rt::path::relative_in(w, "C:..\\x", "c:../y"), "..\\y");
        assert_eq!(
            &*rt::path::relative_in(w, "C:..\\x", "c:../../y"),
            "..\\..\\y"
        );
        assert_eq!(&*rt::path::relative_in(w, "C:\\..\\x", "c:/y"), "..\\y");
        assert_eq!(&*rt::path::relative_in(w, "C:..\\x", "D:a/../y"), "D:y");
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn resolvewalk_walks_components_resets_on_absolute_symlink_and_fails_eloop_past_max_symlinks() {
    rt::testing::check(|| {
        let mut empty: ResolveWalk = rt::path::resolve_start("", "");
        assert!(matches!(rt::path::resolve_next(&mut empty), None));
        assert_eq!(&*rt::path::resolve_finish(&empty), ".");
        let mut w: ResolveWalk = rt::path::resolve_start("/base", "dir/link/../leaf");
        assert!(matches!(rt::path::resolve_next(&mut w), Some(value) if value == "/base"));
        assert!(matches!(rt::path::resolve_next(&mut w), Some(value) if value == "/base/dir"));
        assert!(matches!(rt::path::resolve_next(&mut w), Some(value) if value == "/base/dir/link"));
        rt::path::resolve_link(&mut w, "/real/sub", "dir/link/../leaf")?;
        assert!(matches!(rt::path::resolve_next(&mut w), Some(value) if value == "/real"));
        assert!(matches!(rt::path::resolve_next(&mut w), Some(value) if value == "/real/sub"));
        assert!(matches!(rt::path::resolve_next(&mut w), Some(value) if value == "/real/leaf"));
        assert!(matches!(rt::path::resolve_next(&mut w), None));
        assert_eq!(&*rt::path::resolve_finish(&w), "/real/leaf");
        let mut cyc: ResolveWalk = rt::path::resolve_start("/", "loop");
        let hit_eloop: bool = match 'try_1: {
            Ok(loop {
                match rt::path::resolve_next(&mut cyc) {
                    None => break false,
                    Some(..) => match rt::path::resolve_link(&mut cyc, "loop", "/loop") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                }
            })
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => matches!(kind, IoKind::Other(code) if code == libc::ELOOP),
        };
        assert!(hit_eloop);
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
fn path_normalize_and_relative_spill_cleanly_past_24_inline_segments_and_recover_after_pop_to_empty()
 {
    rt::testing::check(|| {
        let mut deep: Str = Str::new();
        for i in 0u64..40 {
            deep.push_str("/d");
            rt::text::push_u64(&mut deep, i);
        }
        let mut deep_dirty: Str = deep.clone();
        deep_dirty.push_str("/../x//./y/");
        let expected: Str =
            rt::path_tests::ref_join(true, &rt::path_tests::ref_fold(&deep_dirty, true), 0, 0);
        assert_eq!(&*rt::path::normalize(&deep_dirty), &*expected);
        // Spill past 24 segments, pop all the way back to empty, then push fresh components.
        // Spill past 24 segments, pop all the way back to empty, then push fresh components.
        let mut unwind: Str = Str::new();
        for i in 0u64..30 {
            unwind.push_str("/s");
            rt::text::push_u64(&mut unwind, i);
        }
        for _i in 0u64..35 {
            unwind.push_str("/..");
        }
        unwind.push_str("/fresh/leaf.blood");
        assert_eq!(&*rt::path::normalize(&unwind), "/fresh/leaf.blood");
        let mut deep_sib: Str = Str::new();
        for i in 0u64..38 {
            deep_sib.push_str("/d");
            rt::text::push_u64(&mut deep_sib, i);
        }
        deep_sib.push_str("/alt/z.blood");
        assert_eq!(&*rt::path::relative(&deep, &deep_sib), "../../alt/z.blood");
        assert_eq!(
            &*rt::path::relative(&deep_dirty, &deep_sib),
            "../../../alt/z.blood"
        );
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn resolvewalk_handles_root_relative_escapes_absolute_target_override_and_exact_max_symlinks() {
    rt::testing::check(|| {
        let mut r1: ResolveWalk = rt::path::resolve_start("/", "");
        assert!(matches!(rt::path::resolve_next(&mut r1), None));
        assert_eq!(&*rt::path::resolve_finish(&r1), "/");
        let mut r2: ResolveWalk = rt::path::resolve_start("/ignored", "/abs/x");
        assert!(matches!(rt::path::resolve_next(&mut r2), Some(value) if value == "/abs"));
        assert!(matches!(rt::path::resolve_next(&mut r2), Some(value) if value == "/abs/x"));
        assert!(matches!(rt::path::resolve_next(&mut r2), None));
        assert_eq!(&*rt::path::resolve_finish(&r2), "/abs/x");
        let mut r3: ResolveWalk = rt::path::resolve_start("", "../../a");
        assert!(matches!(rt::path::resolve_next(&mut r3), Some(value) if value == "../../a"));
        assert!(matches!(rt::path::resolve_next(&mut r3), None));
        assert_eq!(&*rt::path::resolve_finish(&r3), "../../a");
        // Relative symlink pointing to `..` in a relative walk.
        // Relative symlink pointing to `..` in a relative walk.
        let mut r4: ResolveWalk = rt::path::resolve_start("", "link/file");
        assert!(matches!(rt::path::resolve_next(&mut r4), Some(value) if value == "link"));
        rt::path::resolve_link(&mut r4, "..", "link/file")?;
        assert!(matches!(rt::path::resolve_next(&mut r4), Some(value) if value == "../file"));
        assert_eq!(&*rt::path::resolve_finish(&r4), "../file");
        // Exactly MAX_SYMLINKS expansions succeed; the next one fails ELOOP.
        // Exactly MAX_SYMLINKS expansions succeed; the next one fails ELOOP.
        let mut lim: ResolveWalk = rt::path::resolve_start("/", "start");
        for _h in 0u64..rt::path::MAX_SYMLINKS {
            assert!(matches!(rt::path::resolve_next(&mut lim), Some(_)));
            rt::path::resolve_link(&mut lim, "next", "/start")?;
        }
        assert!(matches!(rt::path::resolve_next(&mut lim), Some(value) if value == "/next"));
        let over: bool = match 'try_2: {
            match rt::path::resolve_link(&mut lim, "too_far", "/start") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => matches!(kind, IoKind::Other(code) if code == libc::ELOOP),
        };
        assert!(over);
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn path_torture_empty_slashes_dotfiles_dot_dot_folding_spill_reuse_and_embedded_nul() {
    rt::testing::check(|| {
        assert_eq!(&*rt::path::normalize(""), ".");
        assert_eq!(&*rt::path::normalize("/"), "/");
        assert_eq!(&*rt::path::normalize("//"), "/");
        assert_eq!(&*rt::path::normalize("///"), "/");
        assert_eq!(&*rt::path::normalize("."), ".");
        assert_eq!(&*rt::path::normalize(".."), "..");
        assert_eq!(&*rt::path::normalize("/.."), "/");
        assert_eq!(&*rt::path::normalize("/../.."), "/");
        assert_eq!(&*rt::path::normalize("a/../../b"), "../b");
        assert_eq!(&*rt::path::normalize("a/b/../../"), ".");
        assert_eq!(&*rt::path::normalize("/a/b///c/./../d/"), "/a/b/d");
        // Dotfiles, directory dots, trailing dot, and '..' leaf semantics.
        // Dotfiles, directory dots, trailing dot, and '..' leaf semantics.
        assert_eq!(
            &*rt::path::file_name(".bashrc").unwrap_or_default(),
            ".bashrc"
        );
        assert_eq!(
            &*rt::path::extension(".bashrc").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::extension(".env.local").unwrap_or_else(|_| Str::lit("NONE")),
            "local"
        );
        assert_eq!(
            &*rt::path::extension("dir.d/file").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::extension("dir.d/file.txt").unwrap_or_else(|_| Str::lit("NONE")),
            "txt"
        );
        assert_eq!(
            &*rt::path::extension("foo.").unwrap_or_else(|_| Str::lit("NONE")),
            ""
        );
        assert_eq!(
            &*rt::path::file_name("..").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::file_name(".").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::file_name("/").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::file_name("//").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent("/").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent("//").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent("").unwrap_or_else(|_| Str::lit("NONE")),
            "NONE"
        );
        assert_eq!(
            &*rt::path::parent("..").unwrap_or_else(|_| Str::lit("NONE")),
            ""
        );
        assert_eq!(
            &*rt::path::parent("/a//").unwrap_or_else(|_| Str::lit("NONE")),
            "/"
        );
        assert_eq!(
            &*rt::path::parent("/a//b/").unwrap_or_else(|_| Str::lit("NONE")),
            "/a"
        );
        // Spill past INLINE_SEGS (24), pop all the way back to 0, then push again.
        // Spill past INLINE_SEGS (24), pop all the way back to 0, then push again.
        let mut deep: Str = Str::new();
        for _i in 0u64..30 {
            deep.push_str("seg/");
        }
        for _i in 0u64..30 {
            deep.push_str("../");
        }
        deep.push_str("tail");
        assert_eq!(&*rt::path::normalize(&deep), "tail");
        // Embedded NUL byte does not crash or truncate lexical path operations.
        // Embedded NUL byte does not crash or truncate lexical path operations.
        let with_nul: Str = Str::lit("a/b\u{0}c/../d.txt");
        assert_eq!(&*rt::path::normalize(&with_nul), "a/d.txt");
        assert_eq!(
            &*rt::path::file_name("dir/x\u{0}y.z").unwrap_or_default(),
            "x\u{0}y.z"
        );
        assert_eq!(
            &*rt::path::extension("dir/x\u{0}y.z").unwrap_or_default(),
            "z"
        );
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
fn windows_normalize_preserves_unc_and_verbatim_prefixes_clamps_dot_dot_at_drive_root_and_folds_mixed_separators()
 {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        let px: PathFlavor = PathFlavor::Posix;
        // Drive-absolute clamping (must clamp at C:\, never ".").
        // Drive-absolute clamping (must clamp at C:\, never ".").
        assert_eq!(&*rt::path::normalize_in(w, "C:\\"), "C:\\");
        assert_eq!(&*rt::path::normalize_in(w, "C:/"), "C:\\");
        assert_eq!(&*rt::path::normalize_in(w, "C:\\.."), "C:\\");
        assert_eq!(&*rt::path::normalize_in(w, "C:\\a\\.."), "C:\\");
        assert_eq!(&*rt::path::normalize_in(w, "C:/a/.."), "C:\\");
        assert_eq!(&*rt::path::normalize_in(w, "C:\\a\\..\\..\\.."), "C:\\");
        assert_eq!(&*rt::path::normalize_in(w, "C:\\a\\b\\..\\c\\"), "C:\\a\\c");
        assert_eq!(
            &*rt::path::normalize_in(w, "C:/a\\b/../c/./d//"),
            "C:\\a\\c\\d"
        );
        // Drive-relative keeps "C:" as "C:" and does not clamp leading `..`.
        // Drive-relative keeps "C:" as "C:" and does not clamp leading `..`.
        assert_eq!(&*rt::path::normalize_in(w, "C:"), "C:");
        assert_eq!(&*rt::path::normalize_in(w, "C:."), "C:");
        assert_eq!(&*rt::path::normalize_in(w, "C:a\\.."), "C:");
        assert_eq!(&*rt::path::normalize_in(w, "C:a/b/../c"), "C:a\\c");
        assert_eq!(&*rt::path::normalize_in(w, "C:..\\a"), "C:..\\a");
        assert_eq!(&*rt::path::normalize_in(w, "C:a\\..\\..\\b"), "C:..\\b");
        // UNC never loses double-leading slashes and clamps at share root.
        // UNC never loses double-leading slashes and clamps at share root.
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\server\\share"),
            "\\\\server\\share"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\server\\share\\"),
            "\\\\server\\share\\"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\server\\share\\a\\.."),
            "\\\\server\\share\\"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\server\\share\\a\\..\\b"),
            "\\\\server\\share\\b"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "//server/share"),
            "\\\\server\\share"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "//server/share/a/../b/"),
            "\\\\server\\share\\b"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "//server/share/a/../.."),
            "\\\\server\\share\\"
        );
        // Verbatim `\\?\` paths are NOT normalized by Win32: `..`, `.`, and `/` are preserved verbatim.
        // Verbatim `\\?\` paths are NOT normalized by Win32: `..`, `.`, and `/` are preserved verbatim.
        assert_eq!(&*rt::path::normalize_in(w, "\\\\?\\C:\\"), "\\\\?\\C:\\");
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\?\\C:\\.."),
            "\\\\?\\C:\\.."
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\?\\C:\\a\\.."),
            "\\\\?\\C:\\a\\.."
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\?\\C:\\a\\b\\..\\c"),
            "\\\\?\\C:\\a\\b\\..\\c"
        );
        assert_eq!(&*rt::path::normalize_in(w, "\\\\?\\C:"), "\\\\?\\C:");
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\?\\C:\\a/b"),
            "\\\\?\\C:\\a/b"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\?\\UNC\\srv\\sh\\a\\..\\b"),
            "\\\\?\\UNC\\srv\\sh\\a\\..\\b"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\?\\UNC\\srv\\sh\\a\\.."),
            "\\\\?\\UNC\\srv\\sh\\a\\.."
        );
        // Device `\\.\` paths are returned exactly as written too (no `..` or `.` folding), though
        // unlike `\\?\` their `/` still separates components.
        // Device `\\.\` paths are returned exactly as written too (no `..` or `.` folding), though
        // unlike `\\?\` their `/` still separates components.
        assert_eq!(&*rt::path::normalize_in(w, "\\\\.\\COM1"), "\\\\.\\COM1");
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\.\\pipe\\foo\\..\\bar"),
            "\\\\.\\pipe\\foo\\..\\bar"
        );
        assert_eq!(
            &*rt::path::normalize_in(w, "\\\\.\\pipe\\foo\\.."),
            "\\\\.\\pipe\\foo\\.."
        );
        // Rooted and relative with mixed separators.
        // Rooted and relative with mixed separators.
        assert_eq!(&*rt::path::normalize_in(w, "\\"), "\\");
        assert_eq!(&*rt::path::normalize_in(w, "/"), "\\");
        assert_eq!(&*rt::path::normalize_in(w, "///"), "\\");
        assert_eq!(&*rt::path::normalize_in(w, "\\a\\.."), "\\");
        assert_eq!(&*rt::path::normalize_in(w, "a/b\\../c"), "a\\c");
        assert_eq!(&*rt::path::normalize_in(w, "a\\..\\..\\b"), "..\\b");
        assert_eq!(&*rt::path::normalize_in(w, ""), ".");
        // POSIX preserves backslashes literally.
        // POSIX preserves backslashes literally.
        assert_eq!(&*rt::path::normalize_in(px, "a\\..\\b"), "a\\..\\b");
        // Deep (>24 segments) Windows spill and idempotence.
        // Deep (>24 segments) Windows spill and idempotence.
        let mut deep: Str = Str::lit("C:\\");
        for _i in 0u64..30 {
            deep.push_str("seg\\");
        }
        for _i in 0u64..35 {
            deep.push_str("..\\");
        }
        assert_eq!(&*rt::path::normalize_in(w, &deep), "C:\\");
        deep.push_str("leaf/ok");
        let norm_deep: Str = rt::path::normalize_in(w, &deep);
        assert_eq!(&*norm_deep, "C:\\leaf\\ok");
        assert_eq!(&*rt::path::normalize_in(w, &norm_deep), &*norm_deep);
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn windows_relative_compares_drive_letters_case_insensitively_and_handles_differing_drives_and_prefixes()
 {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        assert_eq!(&*rt::path::relative_in(w, "C:\\repo", "C:\\repo"), ".");
        assert_eq!(&*rt::path::relative_in(w, "C:\\repo\\", "c:/repo"), ".");
        assert_eq!(
            &*rt::path::relative_in(w, "C:\\repo", "c:\\repo\\src\\main.blood"),
            "src\\main.blood"
        );
        assert_eq!(
            &*rt::path::relative_in(w, "C:\\repo\\sub", "c:/repo/src/main.blood"),
            "..\\src\\main.blood"
        );
        assert_eq!(&*rt::path::relative_in(w, "C:\\a\\b", "C:\\"), "..\\..");
        assert_eq!(&*rt::path::relative_in(w, "C:\\", "c:\\a\\b"), "a\\b");
        assert_eq!(&*rt::path::relative_in(w, "C:\\", "c:/"), ".");
        // Differing drives and incompatible prefixes return normalized target.
        // Differing drives and incompatible prefixes return normalized target.
        assert_eq!(&*rt::path::relative_in(w, "C:\\a", "D:\\b"), "D:\\b");
        assert_eq!(&*rt::path::relative_in(w, "C:\\a", "d:/b/../c/"), "d:\\c");
        assert_eq!(
            &*rt::path::relative_in(w, "C:\\a", "\\\\srv\\sh\\b"),
            "\\\\srv\\sh\\b"
        );
        assert_eq!(
            &*rt::path::relative_in(w, "\\\\srv\\sh\\a", "//SRV/SH/b"),
            "..\\b"
        );
        assert_eq!(
            &*rt::path::relative_in(w, "\\\\srv\\sh\\a", "\\\\other\\sh\\b"),
            "\\\\other\\sh\\b"
        );
        assert_eq!(
            &*rt::path::relative_in(w, "\\\\?\\C:\\a\\b", "\\\\?\\c:\\a\\c"),
            "..\\c"
        );
        assert_eq!(
            &*rt::path::relative_in(w, "\\\\?\\C:\\a", "\\\\?\\D:\\b"),
            "\\\\?\\D:\\b"
        );
        // Absolute base + relative target, relative base + absolute target, and drive-relative.
        // Absolute base + relative target, relative base + absolute target, and drive-relative.
        assert_eq!(
            &*rt::path::relative_in(w, "C:\\repo", "sub/../file"),
            "file"
        );
        assert_eq!(&*rt::path::relative_in(w, "C:\\repo", "..\\repo\\a"), "a");
        assert_eq!(&*rt::path::relative_in(w, "C:\\", "..\\a"), "a");
        assert_eq!(&*rt::path::relative_in(w, "rel", "C:/a/../b"), "C:\\b");
        assert_eq!(&*rt::path::relative_in(w, "C:a\\b", "c:a\\c"), "..\\c");
        assert_eq!(&*rt::path::relative_in(w, "C:a", "D:b"), "D:b");
        assert_eq!(&*rt::path::relative_in(w, "a\\b", "a/c"), "..\\c");
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn windows_containment_refuses_both_spellings_of_the_current_drive_root() {
    rt::testing::check(|| {
        let win = PathFlavor::Windows;
        assert!(!rt::path::is_under_in(win, "/child", "/"));
        assert!(!rt::path::is_under_in(win, "\\child", "/"));
        assert!(!rt::path::is_under_in(win, "/child", "\\"));
        assert!(!rt::path::is_under_in(win, "\\child", "\\"));
        assert!(rt::path::is_under_in(win, "\\base\\child", "/base"));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn windows_containment_accepts_bare_drive_relative_bases_without_a_separator() {
    rt::testing::check(|| {
        let win = PathFlavor::Windows;
        assert!(rt::path::is_under_in(win, "C:foo", "C:"));
        assert!(rt::path::is_under_in(win, "C:foo\\bar", "C:"));
        assert!(rt::path::is_under_in(win, "C:foo/bar", "C:"));
        assert!(rt::path::is_under_in(win, "c:foo", "C:"));
        assert!(rt::path::is_under_in(win, "C:foo", "c:"));
        assert!(rt::path::is_under_in(win, "C:foo\\", "C:"));
        assert!(rt::path::is_under_in(
            win,
            &rt::path::join_in(win, "C:", "foo"),
            "C:"
        ));
        // Textual-only contract: does not resolve `.` or `..`, matching `C:a` bases.
        // Textual-only contract: does not resolve `.` or `..`, matching `C:a` bases.
        assert!(rt::path::is_under_in(win, "C:..", "C:"));
        assert!(rt::path::is_under_in(win, "C:..\\foo", "C:"));
        assert!(rt::path::is_under_in(win, "C:.", "C:"));
        assert!(rt::path::is_under_in(win, "C:foo\\..\\bar", "C:"));
        // Self, different prefix kind, different drive, and non-bare drive-relative boundaries.
        // Self, different prefix kind, different drive, and non-bare drive-relative boundaries.
        assert!(!rt::path::is_under_in(win, "C:", "C:"));
        assert!(!rt::path::is_under_in(win, "c:", "C:"));
        assert!(!rt::path::is_under_in(win, "C:\\foo", "C:"));
        assert!(!rt::path::is_under_in(win, "C:/foo", "C:"));
        assert!(!rt::path::is_under_in(win, "C:\\", "C:"));
        assert!(!rt::path::is_under_in(win, "C:/", "C:"));
        assert!(!rt::path::is_under_in(win, "C:foo", "C:\\"));
        assert!(!rt::path::is_under_in(win, "C:foo", "C:/"));
        assert!(!rt::path::is_under_in(win, "D:foo", "C:"));
        assert!(!rt::path::is_under_in(win, "foo", "C:"));
        assert!(!rt::path::is_under_in(win, "\\foo", "C:"));
        assert!(!rt::path::is_under_in(win, "\\\\?\\C:\\foo", "C:"));
        assert!(!rt::path::is_under_in(win, "\\\\?\\C:foo", "C:"));
        assert!(!rt::path::is_under_in(win, "C:foo", "C:f"));
        assert!(!rt::path::is_under_in(win, "C:foo", "C:f\\"));
        assert!(rt::path::is_under_in(win, "C:f\\x", "C:f"));
        assert!(rt::path::is_under_in(win, "C:f\\x", "C:f\\"));
        assert!(!rt::path::is_under_in(win, "C:f\\", "C:f"));
        assert!(!rt::path::is_under_in(win, "1:foo", "1:"));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn posix_is_under_in_trims_trailing_separators_on_dir_while_preserving_root_and_rejecting_self() {
    rt::testing::check(|| {
        let px: PathFlavor = PathFlavor::Posix;
        assert!(rt::path::is_under_in(px, "/tmp/x", "/tmp"));
        assert!(rt::path::is_under_in(px, "/tmp/x", "/tmp/"));
        assert!(rt::path::is_under_in(px, "/tmp/x/y", "/tmp///"));
        assert!(!rt::path::is_under_in(px, "/tmp", "/tmp/"));
        assert!(!rt::path::is_under_in(px, "/tmp/", "/tmp/"));
        assert!(!rt::path::is_under_in(px, "/tmp///", "/tmp"));
        assert!(!rt::path::is_under_in(px, "/tmp2/x", "/tmp/"));
        assert!(!rt::path::is_under_in(px, "/tmp2/x", "/tmp"));
        assert!(rt::path::is_under_in(px, "/a", "/"));
        assert!(rt::path::is_under_in(px, "/a/b", "///"));
        assert!(!rt::path::is_under_in(px, "/", "/"));
        assert!(!rt::path::is_under_in(px, "///", "/"));
        assert!(!rt::path::is_under_in(px, "relative", "/"));
        assert!(rt::path::is_under_in(px, "sub/file", "sub/"));
        assert!(rt::path::is_under_in(px, "sub/file", "sub"));
        assert!(!rt::path::is_under_in(px, "sub/", "sub/"));
        assert!(!rt::path::is_under_in(px, "/tmp/x", ""));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn resolvewalk_on_windows_preserves_drive_unc_and_verbatim_prefixes_and_clamps_at_drive_root() {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        // Clamping `..` at C:\ yields C:\ (never ".").
        // Clamping `..` at C:\ yields C:\ (never ".").
        let mut clamp: ResolveWalk = rt::path::resolve_start_in(w, "C:\\a", "..\\..");
        assert!(matches!(rt::path::resolve_next(&mut clamp), Some(value) if value == "C:\\a"));
        assert!(matches!(rt::path::resolve_next(&mut clamp), None));
        assert_eq!(&*rt::path::resolve_finish(&clamp), "C:\\");
        // Symlink redirecting from C: to D: and relative follow-up.
        // Symlink redirecting from C: to D: and relative follow-up.
        let mut walk: ResolveWalk = rt::path::resolve_start_in(w, "C:\\base", "dir/link\\..\\leaf");
        assert!(matches!(rt::path::resolve_next(&mut walk), Some(value) if value == "C:\\base"));
        assert!(
            matches!(rt::path::resolve_next(&mut walk), Some(value) if value == "C:\\base\\dir")
        );
        assert!(
            matches!(rt::path::resolve_next(&mut walk), Some(value) if value == "C:\\base\\dir\\link")
        );
        rt::path::resolve_link(&mut walk, "D:\\real\\sub", "dir/link\\..\\leaf")?;
        assert!(matches!(rt::path::resolve_next(&mut walk), Some(value) if value == "D:\\real"));
        assert!(
            matches!(rt::path::resolve_next(&mut walk), Some(value) if value == "D:\\real\\sub")
        );
        assert!(
            matches!(rt::path::resolve_next(&mut walk), Some(value) if value == "D:\\real\\leaf")
        );
        assert!(matches!(rt::path::resolve_next(&mut walk), None));
        assert_eq!(&*rt::path::resolve_finish(&walk), "D:\\real\\leaf");
        // Rooted symlink (`\other\sub`) retains current drive prefix `C:`.
        // Rooted symlink (`\other\sub`) retains current drive prefix `C:`.
        let mut rooted: ResolveWalk = rt::path::resolve_start_in(w, "C:\\base", "link\\x");
        assert!(matches!(rt::path::resolve_next(&mut rooted), Some(value) if value == "C:\\base"));
        assert!(
            matches!(rt::path::resolve_next(&mut rooted), Some(value) if value == "C:\\base\\link")
        );
        rt::path::resolve_link(&mut rooted, "\\other", "link\\x")?;
        assert!(matches!(rt::path::resolve_next(&mut rooted), Some(value) if value == "C:\\other"));
        assert!(
            matches!(rt::path::resolve_next(&mut rooted), Some(value) if value == "C:\\other\\x")
        );
        assert_eq!(&*rt::path::resolve_finish(&rooted), "C:\\other\\x");
        // UNC and verbatim `\\?\C:\` preserve double-leading prefixes.
        // UNC and verbatim `\\?\C:\` preserve double-leading prefixes.
        let mut unc: ResolveWalk = rt::path::resolve_start_in(w, "//srv/sh/", "a\\..\\b");
        assert!(
            matches!(rt::path::resolve_next(&mut unc), Some(value) if value == "\\\\srv\\sh\\a")
        );
        assert!(
            matches!(rt::path::resolve_next(&mut unc), Some(value) if value == "\\\\srv\\sh\\b")
        );
        assert_eq!(&*rt::path::resolve_finish(&unc), "\\\\srv\\sh\\b");
        let mut verb: ResolveWalk = rt::path::resolve_start_in(w, "\\\\?\\C:\\base", "a\\..\\b");
        assert!(
            matches!(rt::path::resolve_next(&mut verb), Some(value) if value == "\\\\?\\C:\\base")
        );
        assert!(
            matches!(rt::path::resolve_next(&mut verb), Some(value) if value == "\\\\?\\C:\\base\\a")
        );
        assert!(
            matches!(rt::path::resolve_next(&mut verb), Some(value) if value == "\\\\?\\C:\\base\\b")
        );
        assert_eq!(&*rt::path::resolve_finish(&verb), "\\\\?\\C:\\base\\b");
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn std_path_is_fully_qualified_win_accepts_drive_abs_unc_verbatim_device_and_rejects_bare_rooted_and_drive_relative()
 {
    rt::testing::check(|| {
        assert!(rt::path::is_fully_qualified_win("C:\\foo\\bar"));
        assert!(rt::path::is_fully_qualified_win("C:/foo/bar"));
        assert!(rt::path::is_fully_qualified_win("c:\\"));
        assert!(rt::path::is_fully_qualified_win("\\\\srv\\share"));
        assert!(rt::path::is_fully_qualified_win("\\\\srv\\share\\dir"));
        assert!(rt::path::is_fully_qualified_win("//srv/share/dir"));
        assert!(rt::path::is_fully_qualified_win("\\\\?\\C:\\foo"));
        assert!(rt::path::is_fully_qualified_win(
            "\\\\?\\UNC\\srv\\share\\foo"
        ));
        assert!(rt::path::is_fully_qualified_win("\\\\?\\Volume{abc}\\dir"));
        assert!(rt::path::is_fully_qualified_win("\\\\.\\COM1"));
        assert!(rt::path::is_fully_qualified_win("\\\\.\\pipe\\blood"));
        assert!(!rt::path::is_fully_qualified_win(""));
        assert!(!rt::path::is_fully_qualified_win("."));
        assert!(!rt::path::is_fully_qualified_win("foo\\bar"));
        assert!(!rt::path::is_fully_qualified_win("\\foo"));
        assert!(!rt::path::is_fully_qualified_win("/foo"));
        assert!(!rt::path::is_fully_qualified_win("\\"));
        assert!(!rt::path::is_fully_qualified_win("/"));
        assert!(!rt::path::is_fully_qualified_win("C:"));
        assert!(!rt::path::is_fully_qualified_win("C:foo"));
        assert!(!rt::path::is_fully_qualified_win("C:foo\\bar"));
        assert!(!rt::path::is_fully_qualified_win("\\\\srv"));
        assert!(!rt::path::is_fully_qualified_win("\\\\srv\\"));
        assert!(!rt::path::is_fully_qualified_win("\\\\?\\C:"));
        assert!(!rt::path::is_fully_qualified_win("\\\\?\\"));
        assert!(!rt::path::is_fully_qualified_win("\\\\?\\UNC\\srv"));
        assert!(!rt::path::is_fully_qualified_win("\\\\.\\"));
        assert!(!rt::path::is_fully_qualified_win("\\\\.\\UNC"));
        assert!(!rt::path::is_fully_qualified_win("\\\\.\\UNC\\srv"));
        assert!(rt::path::is_fully_qualified_win("\\\\.\\UNC\\srv\\share"));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn normalize_in_keeps_zero_allocation_fast_paths_for_posix_and_windows_shapes() {
    rt::testing::check(|| {
        let px: PathFlavor = PathFlavor::Posix;
        let w: PathFlavor = PathFlavor::Windows;
        let posix_zero: [Str; 17] = [
            Str::new(),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("/"),
            Str::lit("//"),
            Str::lit("///"),
            Str::lit("a"),
            Str::lit("a/"),
            Str::lit("/a/"),
            Str::lit("./a/b"),
            Str::lit("..//.."),
            Str::lit("a/.."),
            Str::lit("/a/.."),
            Str::lit("../a/.."),
            Str::lit("a///"),
            Str::lit("./a/../b"),
            Str::lit("a/b/.."),
        ];
        for s in posix_zero.iter() {
            let out: Str = rt::path_tests::normalize_in_zero_alloc(px, s);
            assert_eq!(&*rt::path::normalize_in(px, &out), &*out);
        }
        let win_zero: [Str; 10] = [
            Str::new(),
            Str::lit("."),
            Str::lit("a\\.."),
            Str::lit("a/b/../.."),
            Str::lit("a\\b\\../.."),
            Str::lit("a/./.."),
            Str::lit("./"),
            Str::lit("\\\\?\\C:\\a\\.."),
            Str::lit("\\\\.\\COM1"),
            Str::lit("\\\\.\\pipe\\a\\.."),
        ];
        for s in win_zero.iter() {
            let out: Str = rt::path_tests::normalize_in_zero_alloc(w, s);
            assert_eq!(&*rt::path::normalize_in(w, &out), &*out);
        }
        // The same fast paths on owned strings, not just static literals.
        // The same fast paths on owned strings, not just static literals.
        let mut dyn_p: Str = Str::new();
        dyn_p.push_str("std");
        dyn_p.push_str("/");
        let np: Str = rt::path_tests::normalize_in_zero_alloc(px, &dyn_p);
        assert_eq!(&*np, "std");
        let mut dyn_w: Str = Str::new();
        dyn_w.push_str("std");
        dyn_w.push_str("\\");
        dyn_w.push_str("..");
        let nw: Str = rt::path_tests::normalize_in_zero_alloc(w, &dyn_w);
        assert_eq!(&*nw, ".");
        // Long cancellations still fold to static or inline results without allocating.
        // Long cancellations still fold to static or inline results without allocating.
        let mut long_seg: Str = Str::new();
        for _i in 0u64..40 {
            long_seg.push_str("segment");
        }
        let mut long_dot: Str = long_seg.clone();
        long_dot.push_str("/..");
        let ld: Str = rt::path_tests::normalize_in_zero_alloc(px, &long_dot);
        assert_eq!(&*ld, ".");
        let mut long_leaf: Str = long_seg.clone();
        long_leaf.push_str("/../leaf");
        let ll: Str = rt::path_tests::normalize_in_zero_alloc(px, &long_leaf);
        assert_eq!(&*ll, "leaf");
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

// std/path_tests.blood
#[test]
#[cfg(test)]
fn win_kind_seps_literal_is_true_only_for_verbatim_winprefixkind_variants() {
    rt::testing::check(|| {
        assert!(!rt::path::win_kind_seps_literal(WinPrefixKind::Relative));
        assert!(!rt::path::win_kind_seps_literal(WinPrefixKind::Rooted));
        assert!(!rt::path::win_kind_seps_literal(WinPrefixKind::DriveRel));
        assert!(!rt::path::win_kind_seps_literal(WinPrefixKind::DriveAbs));
        assert!(!rt::path::win_kind_seps_literal(WinPrefixKind::Unc));
        assert!(!rt::path::win_kind_seps_literal(WinPrefixKind::Device));
        assert!(rt::path::win_kind_seps_literal(
            WinPrefixKind::VerbatimDrive
        ));
        assert!(rt::path::win_kind_seps_literal(WinPrefixKind::VerbatimUnc));
        assert!(rt::path::win_kind_seps_literal(WinPrefixKind::Verbatim));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn win_kind_is_verbatim_is_true_for_verbatim_and_device_winprefixkind_variants() {
    rt::testing::check(|| {
        assert!(!rt::path::win_kind_is_verbatim(WinPrefixKind::Relative));
        assert!(!rt::path::win_kind_is_verbatim(WinPrefixKind::Rooted));
        assert!(!rt::path::win_kind_is_verbatim(WinPrefixKind::DriveRel));
        assert!(!rt::path::win_kind_is_verbatim(WinPrefixKind::DriveAbs));
        assert!(!rt::path::win_kind_is_verbatim(WinPrefixKind::Unc));
        assert!(rt::path::win_kind_is_verbatim(WinPrefixKind::Device));
        assert!(rt::path::win_kind_is_verbatim(WinPrefixKind::VerbatimDrive));
        assert!(rt::path::win_kind_is_verbatim(WinPrefixKind::VerbatimUnc));
        assert!(rt::path::win_kind_is_verbatim(WinPrefixKind::Verbatim));
        Ok(())
    });
}

// std/path_tests.blood
#[test]
#[cfg(test)]
fn is_normalized_matches_normalize_p_p_across_scalar_swar_and_simd_lengths() {
    rt::testing::check(|| {
        let cases: [Str; 31] = [
            Str::new(),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("../.."),
            Str::lit("../a"),
            Str::lit("..//a"),
            Str::lit("../."),
            Str::lit("./a"),
            Str::lit("..."),
            Str::lit(".a"),
            Str::lit("/"),
            Str::lit("//"),
            Str::lit("/."),
            Str::lit("/.."),
            Str::lit("/..."),
            Str::lit("/a"),
            Str::lit("/a/"),
            Str::lit("/a//b"),
            Str::lit("/a/.b"),
            Str::lit("/a/."),
            Str::lit("/a/.."),
            Str::lit("/1234567"),
            Str::lit("/12345//"),
            Str::lit("/12345678901234"),
            Str::lit("/123456789012/."),
            Str::lit("/123456789012345"),
            Str::lit("/1234567890123456"),
            Str::lit("/12345678901234//6"),
            Str::lit("/0123456789abcdef/0123456789abc"),
            Str::lit("/0123456789abcdef/0123456789abcd"),
            Str::lit("/0123456789abcdef/0123456789ab/.."),
        ];
        for p in cases.iter() {
            assert!(
                rt::path_tests::check_is_normalized_no_alloc(p) == (rt::path::normalize(p) == *p)
            );
        }
        assert!(rt::path_tests::check_is_normalized_no_alloc("/"));
        assert!(rt::path_tests::check_is_normalized_no_alloc(
            "/usr/include/x86_64-linux-gnu/.cache/bits/types.h"
        ));
        assert!(!rt::path_tests::check_is_normalized_no_alloc(
            "/usr/include/x86_64-linux-gnu//bits/types.h"
        ));
        assert!(!rt::path_tests::check_is_normalized_no_alloc(""));
        Ok(())
    });
}
