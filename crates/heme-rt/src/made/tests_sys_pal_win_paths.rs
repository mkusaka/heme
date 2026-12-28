//! Translated from `std.tests.sys_pal_win_paths`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn ascii_text_encodes_to_utf_16_with_a_nul_terminator_and_decodes_back() {
    rt::testing::check(|| {
        let u: Vec<u16> = rt::sys::utf8_to_utf16_nul("src/check/infer.blood");
        assert_eq!(u.len() as u64, 22);
        assert!(u[0] == 115 && u[3] == 47 && u[20] == 100);
        assert_eq!(u[21], 0);
        assert_eq!(&*rt::sys::utf16_to_utf8(&u)?, "src/check/infer.blood");
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn accented_latin_cjk_and_an_emoji_encode_as_one_unit_or_a_surrogate_pair_and_round_trip() {
    rt::testing::check(|| {
        let text: Str = Str::lit("café 日本 🦀");
        let u: Vec<u16> = rt::sys::utf8_to_utf16_nul(&text);
        assert_eq!(u.len() as u64, 11);
        assert_eq!(u[3], 0x00E9);
        assert!(u[5] == 0x65E5 && u[6] == 0x672C);
        assert!(u[8] == 0xD83E && u[9] == 0xDD80);
        assert_eq!(u[10], 0);
        assert_eq!(&*rt::sys::utf16_to_utf8(&u)?, &*text);
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn a_lone_surrogate_fails_closed_instead_of_decoding_replacement_text() {
    rt::testing::check(|| {
        let mut high: Vec<u16> = Vec::new();
        high.push(0xD800);
        assert!(
            (match 'try_1: {
                let _ = match rt::sys::utf16_to_utf8(&high) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Utf16Invalid { at }) => at == 0,
            })
        );
        let mut low: Vec<u16> = Vec::new();
        low.push(0xDC00);
        assert!(
            (match 'try_2: {
                let _ = match rt::sys::utf16_to_utf8(&low) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Utf16Invalid { .. }) => true,
            })
        );
        let mut unpaired: Vec<u16> = Vec::new();
        unpaired.push(0xD83E);
        unpaired.push(0x0041);
        assert!(
            (match 'try_3: {
                let _ = match rt::sys::utf16_to_utf8(&unpaired) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Utf16Invalid { at }) => at == 0,
            })
        );
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn decoding_stops_at_the_first_nul_without_reading_past_it() {
    rt::testing::check(|| {
        let mut u: Vec<u16> = Vec::new();
        u.push(65);
        u.push(0);
        u.push(66);
        assert_eq!(&*rt::sys::utf16_to_utf8(&u)?, "A");
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn a_short_path_becomes_backslashes_and_one_nul() {
    rt::testing::check(|| {
        let w: Vec<u16> = rt::sys::to_win32_wide_path("src/check");
        assert_eq!(w.len() as u64, 10);
        assert!(w[0] == 115 && w[3] == 92 && w[9] == 0);
        assert_eq!(&*rt::sys::utf16_to_utf8(&w)?, "src\\check");
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn the_verbatim_prefix_applies_only_to_normalized_long_drive_absolute_and_unc_paths() {
    rt::testing::check(|| {
        let mut under: Str = Str::lit("C:\\");
        for _i in 0u64..244 {
            under.push_str("a");
        }
        let short: Vec<u16> = rt::sys::to_win32_wide_path(&under);
        assert!(short.len() == 248 && short[0] == 67);
        let mut at_limit: Str = Str::lit("C:/");
        for _i in 0u64..245 {
            at_limit.push_str("a");
        }
        let long: Vec<u16> = rt::sys::to_win32_wide_path(&at_limit);
        assert_eq!(long.len() as u64, 253);
        assert!(long[0] == 92 && long[1] == 92 && long[2] == 63 && long[3] == 92);
        assert_eq!(long[252], 0);
        let mut expected: Str = Str::lit("\\\\?\\C:\\");
        for _i in 0u64..245 {
            expected.push_str("a");
        }
        assert_eq!(&*rt::sys::utf16_to_utf8(&long)?, &*expected);
        // Long UNC path uses \\?\UNC\server\share, never \\?\\\server\share.
        // Long UNC path uses \\?\UNC\server\share, never \\?\\\server\share.
        let mut unc: Str = Str::lit("\\\\srv\\share\\");
        for _i in 0u64..240 {
            unc.push_str("b");
        }
        let unc_w: Vec<u16> = rt::sys::to_win32_wide_path(&unc);
        let mut unc_exp: Str = Str::lit("\\\\?\\UNC\\srv\\share\\");
        for _i in 0u64..240 {
            unc_exp.push_str("b");
        }
        assert_eq!(&*rt::sys::utf16_to_utf8(&unc_w)?, &*unc_exp);
        // Already-prefixed verbatim or device paths are never double-prefixed.
        // Already-prefixed verbatim or device paths are never double-prefixed.
        let mut already: Str = Str::lit("\\\\?\\C:\\");
        for _i in 0u64..250 {
            already.push_str("c");
        }
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&rt::sys::to_win32_wide_path(&already))?,
            &*already
        );
        let mut dev: Str = Str::lit("\\\\.\\pipe\\");
        for _i in 0u64..250 {
            dev.push_str("d");
        }
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&rt::sys::to_win32_wide_path(&dev))?,
            &*dev
        );
        // Long relative paths and paths with dot segments are never prefixed with \\?\.
        // Long relative paths and paths with dot segments are never prefixed with \\?\.
        let mut rel: Str = Str::new();
        for _i in 0u64..250 {
            rel.push_str("r");
        }
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&rt::sys::to_win32_wide_path(&rel))?,
            &*rel
        );
        let mut dotted: Str = Str::lit("C:\\dir\\..\\");
        for _i in 0u64..245 {
            dotted.push_str("e");
        }
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&rt::sys::to_win32_wide_path(&dotted))?,
            &*dotted
        );
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn utf16_decode_chunk_into_preserves_embedded_and_leading_u_0000() {
    rt::testing::check(|| {
        let embedded: Vec<u16> = vec![0x0041, 0x0000, 0x0042];
        let mut pending: u16 = 0;
        let mut out: Bytes = Bytes::new();
        rt::sys::utf16_decode_chunk_into(&embedded, &mut pending, &mut out)?;
        rt::sys::utf16_decode_finish(pending)?;
        assert_eq!(pending, 0);
        assert_eq!(out.len() as u64, 3);
        assert!(out[0] == 0x41 && out[1] == 0x00 && out[2] == 0x42);
        let leading: Vec<u16> = vec![0x0000, 0x0041];
        let mut out2: Bytes = Bytes::new();
        rt::sys::utf16_decode_chunk_into(&leading, &mut pending, &mut out2)?;
        rt::sys::utf16_decode_finish(pending)?;
        assert_eq!(pending, 0);
        assert_eq!(out2.len() as u64, 2);
        assert!(out2[0] == 0x00 && out2[1] == 0x41);
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn utf16_decode_chunk_into_pairs_surrogate_scalars_split_across_chunk_boundaries() {
    rt::testing::check(|| {
        // Rocket U+1F680 = 0xD83D 0xDE80 -> UTF-8 F0 9F 9A 80; Crab U+1F980 = 0xD83E 0xDD80.
        // Rocket U+1F680 = 0xD83D 0xDE80 -> UTF-8 F0 9F 9A 80; Crab U+1F980 = 0xD83E 0xDD80.
        let c1: Vec<u16> = vec![0x0041, 0xD83D];
        let c2: Vec<u16> = vec![0xDE80, 0x00E9, 0x65E5, 0xD83E];
        let c3: Vec<u16> = vec![0xDD80, 0x0042];
        let mut pending: u16 = 0;
        let mut out: Bytes = Bytes::new();
        rt::sys::utf16_decode_chunk_into(&c1, &mut pending, &mut out)?;
        assert_eq!(pending, 0xD83D);
        assert_eq!(out.len() as u64, 1);
        rt::sys::utf16_decode_chunk_into(&c2, &mut pending, &mut out)?;
        assert_eq!(pending, 0xD83E);
        rt::sys::utf16_decode_chunk_into(&c3, &mut pending, &mut out)?;
        rt::sys::utf16_decode_finish(pending)?;
        assert_eq!(pending, 0);
        assert_eq!(&*bytes_to_str(&out)?, "A🚀é日🦀B");
        // Single-unit surrogate split ([0xD83D] followed by [0xDE80]).
        // Single-unit surrogate split ([0xD83D] followed by [0xDE80]).
        let hi_only: Vec<u16> = vec![0xD83D];
        let lo_only: Vec<u16> = vec![0xDE80];
        let mut solo: Bytes = Bytes::new();
        rt::sys::utf16_decode_chunk_into(&hi_only, &mut pending, &mut solo)?;
        assert!(pending == 0xD83D && solo.is_empty());
        rt::sys::utf16_decode_chunk_into(&lo_only, &mut pending, &mut solo)?;
        rt::sys::utf16_decode_finish(pending)?;
        assert!(pending == 0 && solo.len() == 4);
        assert_eq!(&*bytes_to_str(&solo)?, "🚀");
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn utf16_decode_chunk_into_and_utf16_decode_finish_fail_closed_on_unpaired_surrogates() {
    rt::testing::check(|| {
        // Trailing high surrogate left pending at EOF fails finish.
        // Trailing high surrogate left pending at EOF fails finish.
        let hi: Vec<u16> = vec![0x0041, 0xD83D];
        let mut pending: u16 = 0;
        let mut out: Bytes = Bytes::new();
        rt::sys::utf16_decode_chunk_into(&hi, &mut pending, &mut out)?;
        assert_eq!(pending, 0xD83D);
        let eof_rejected: bool = match 'try_1: {
            match rt::sys::utf16_decode_finish(pending) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { at }) => at == 0,
        };
        assert!(eof_rejected);
        // Pending high surrogate followed by non-low unit fails without modifying out or pending.
        // Pending high surrogate followed by non-low unit fails without modifying out or pending.
        let bad_next: Vec<u16> = vec![0x0042];
        let saved_len: u64 = out.len() as u64;
        let bad_pair: bool = match 'try_2: {
            match rt::sys::utf16_decode_chunk_into(&bad_next, &mut pending, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { at }) => at == 0,
        };
        assert!(bad_pair && out.len() as u64 == saved_len && pending == 0xD83D);
        // Mid-chunk lone low surrogate fails at exact index and rolls back out atomically.
        // Mid-chunk lone low surrogate fails at exact index and rolls back out atomically.
        let mut fresh_pending: u16 = 0;
        let mut rollback: Bytes = Bytes::new();
        rt::push_bytes(&mut rollback, "keep".as_bytes());
        let bad_low: Vec<u16> = vec![0x0041, 0xDC00, 0x0042];
        let low_rejected: bool = match 'try_3: {
            match rt::sys::utf16_decode_chunk_into(&bad_low, &mut fresh_pending, &mut rollback) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { at }) => at == 1,
        };
        assert!(low_rejected && bytes_to_str(&rollback)? == "keep" && fresh_pending == 0);
        // Mid-chunk high surrogate followed by non-low surrogate rolls back atomically.
        // Mid-chunk high surrogate followed by non-low surrogate rolls back atomically.
        let bad_mid_hi: Vec<u16> = vec![0x0041, 0xD83D, 0x0042];
        let hi_rejected: bool = match 'try_4: {
            match rt::sys::utf16_decode_chunk_into(&bad_mid_hi, &mut fresh_pending, &mut rollback) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { at }) => at == 1,
        };
        assert!(hi_rejected && bytes_to_str(&rollback)? == "keep" && fresh_pending == 0);
        // Invalid non-zero pending_hi is rejected.
        // Invalid non-zero pending_hi is rejected.
        let mut bogus_pending: u16 = 0x0041;
        let bogus_rejected: bool = match 'try_5: {
            match rt::sys::utf16_decode_chunk_into(&bad_next, &mut bogus_pending, &mut rollback) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { at }) => at == 0,
        };
        assert!(bogus_rejected);
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn utf16_to_utf8_handles_empty_nul_inputs_and_reports_exact_index_on_trailing_lone_high_surrogate()
{
    rt::testing::check(|| {
        let empty: Vec<u16> = Vec::new();
        assert_eq!(&*rt::sys::utf16_to_utf8(&empty)?, "");
        let nul_only: Vec<u16> = vec![0];
        assert_eq!(&*rt::sys::utf16_to_utf8(&nul_only)?, "");
        // Trailing lone high surrogate at non-zero index reports exact index `at == 1`.
        // Trailing lone high surrogate at non-zero index reports exact index `at == 1`.
        let tail_hi: Vec<u16> = vec![0x0041, 0xD800];
        assert!(
            (match 'try_1: {
                let _ = match rt::sys::utf16_to_utf8(&tail_hi) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Utf16Invalid { at }) => at == 1,
            })
        );
        // High surrogate immediately before NUL is unpaired even if a low surrogate follows the NUL.
        // High surrogate immediately before NUL is unpaired even if a low surrogate follows the NUL.
        let hi_before_nul: Vec<u16> = vec![0x0041, 0xD83D, 0, 0xDE80];
        assert!(
            (match 'try_2: {
                let _ = match rt::sys::utf16_to_utf8(&hi_before_nul) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Utf16Invalid { at }) => at == 1,
            })
        );
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn device_prefixed_paths_keep_forward_slashes_and_are_never_long_path_prefixed() {
    rt::testing::check(|| {
        let dev: Str = Str::lit("\\\\.\\pipe\\keep/slash");
        assert!(rt::path::win_is_verbatim_path(&dev));
        assert!(rt::path::win_long_prefix(&dev, 250, false) == WinLongPrefix::None);
        let wide: Vec<u16> = rt::sys::to_win32_wide_path(&dev);
        assert_eq!(&*rt::sys::utf16_to_utf8(&wide)?, &*dev);
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn windows_resolve_needs_cwd_in_temp_name_in_and_temp_dir_base_in_handle_drive_and_rooted_paths() {
    rt::testing::check(|| {
        let win: PathFlavor = PathFlavor::Windows;
        let posix: PathFlavor = PathFlavor::Posix;
        // Prefixed Windows paths skip cwd(); bare rooted \foo and relative paths require cwd() for drive prefix.
        // Prefixed Windows paths skip cwd(); bare rooted \foo and relative paths require cwd() for drive prefix.
        assert!(!rt::sys::resolve_needs_cwd_in(win, "C:\\dir\\file.blood"));
        assert!(!rt::sys::resolve_needs_cwd_in(win, "\\\\srv\\share\\a"));
        assert!(!rt::sys::resolve_needs_cwd_in(win, "\\\\?\\C:\\dir\\file"));
        assert!(rt::sys::resolve_needs_cwd_in(win, "\\rooted\\file.blood"));
        assert!(rt::sys::resolve_needs_cwd_in(win, "/rooted/file.blood"));
        assert!(rt::sys::resolve_needs_cwd_in(win, "rel\\file.blood"));
        assert!(!rt::sys::resolve_needs_cwd_in(posix, "/abs/file"));
        assert!(rt::sys::resolve_needs_cwd_in(posix, "rel/file"));
        // End-to-end offline resolve walk with Windows drive and rooted paths.
        // End-to-end offline resolve walk with Windows drive and rooted paths.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::walk_offline(win, "", "C:\\dir\\sub\\..\\file.blood"),
            "C:\\dir\\file.blood"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::walk_offline(win, "D:\\repo", "\\rooted\\file.blood"),
            "D:\\rooted\\file.blood"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::walk_offline(win, "D:\\repo", "sub\\..\\a.blood"),
            "D:\\repo\\a.blood"
        );
        // Sibling temp file beside C:\dir\file must land in C:\dir, never .C:\dir\file.heme-tmp-...
        // Sibling temp file beside C:\dir\file must land in C:\dir, never .C:\dir\file.heme-tmp-...
        let leaf: Str = rt::path::file_name_in(win, "C:\\dir\\file.txt")?;
        let dir: Str = rt::path::parent_in(win, "C:\\dir\\file.txt")?;
        assert!(leaf == "file.txt" && dir == "C:\\dir");
        let tmp: Str = rt::os::temp_name_in(win, &dir, &leaf, 42, 7);
        assert_eq!(&*tmp, "C:\\dir\\.file.txt.heme-tmp-42-7");
        assert_eq!(
            &*rt::os::temp_name_in(win, "C:\\", "root.txt", 1, 2),
            "C:\\.root.txt.heme-tmp-1-2"
        );
        assert_eq!(
            &*rt::os::temp_name_in(win, "", "bare.txt", 1, 2),
            ".bare.txt.heme-tmp-1-2"
        );
        // std.os.temp_dir redirects "/tmp" on Windows to TEMP/TMP via temp_base_of_in.
        // std.os.temp_dir redirects "/tmp" on Windows to TEMP/TMP via temp_base_of_in.
        assert_eq!(
            &*rt::os::temp_dir_base_in(win, "/tmp", "C:\\Users\\dev\\Temp\\", "D:\\Tmp"),
            "C:\\Users\\dev\\Temp"
        );
        assert_eq!(
            &*rt::os::temp_dir_base_in(win, "/tmp", "", "D:\\FallbackTmp\\"),
            "D:\\FallbackTmp"
        );
        assert_eq!(&*rt::os::temp_dir_base_in(win, "/tmp", "", ""), "/tmp");
        assert_eq!(
            &*rt::os::temp_dir_base_in(win, "D:\\custom", "C:\\Temp", ""),
            "D:\\custom"
        );
        assert_eq!(
            &*rt::os::temp_dir_base_in(posix, "/tmp", "C:\\Temp", ""),
            "/tmp"
        );
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn winpatherror_implements_show() {
    rt::testing::check(|| {
        assert!(rt::shown_text(&WinPathError::Empty).contains("Empty"));
        let nul_s: Str = rt::shown_text(&WinPathError::EmbeddedNul(3));
        assert!(nul_s.contains("EmbeddedNul") && nul_s.contains("3"));
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn win_nt_rel_wide_and_win_join_wide_path_preserve_trailing_directory_suffixes() {
    rt::testing::check(|| {
        for &rel in ["file/", "file\\", "file//", "file/.", "file\\.", "file/./"].iter() {
            let got = rt::sys::win_nt_rel_wide(rel);
            assert!(matches!(&got, Some(v) if rt::sys::utf16_to_utf8(v)? == "file\\"));
            assert_eq!(
                &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", rel)?,
                "C:\\dir\\file\\"
            );
            assert_eq!(
                &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", rel)?,
                "\\\\?\\C:\\dir\\file\\"
            );
        }
        let sub = rt::sys::win_nt_rel_wide("sub/file/.");
        assert!(matches!(&sub, Some(v) if rt::sys::utf16_to_utf8(v)? == "sub\\file\\"));
        let sym = rt::sys::win_nt_rel_wide("sym/");
        assert!(matches!(&sym, Some(v) if rt::sys::utf16_to_utf8(v)? == "sym\\"));
        let dot_leaf = rt::sys::win_nt_rel_wide("file.");
        assert!(matches!(&dot_leaf, Some(v) if rt::sys::utf16_to_utf8(v)? == "file."));
        for &cur in [".", "./", ".\\", "./."].iter() {
            let got = rt::sys::win_nt_rel_wide(cur);
            assert!(matches!(&got, Some(v) if v.is_empty()));
        }
        assert!(matches!(rt::sys::win_nt_rel_wide(""), None));
        // Fallback joins keep a trailing backslash only past the immutable root prefix.
        // Fallback joins keep a trailing backslash only past the immutable root prefix.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", "sub/../file/")?,
            "\\\\?\\C:\\dir\\file\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", "sub/../file/.")?,
            "\\\\?\\C:\\dir\\file\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "/file/")?,
            "C:\\file\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "file.")?,
            "C:\\dir\\file."
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", ".")?,
            "C:\\dir\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "")?,
            "C:\\dir"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:", ".")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:", "./")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:a", "../")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:a\\b", "../")?,
            "C:a\\"
        );
        assert_eq!(&*rt::sys::pal_win_paths_tests::join_wide_utf8("", ".")?, "");
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", "/")?,
            "\\\\?\\C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "D:/abs/file/")?,
            "D:\\abs\\file\\"
        );
        // The 65534-byte UNICODE_STRING cap includes the preserved trailing backslash.
        // The 65534-byte UNICODE_STRING cap includes the preserved trailing backslash.
        let mut edge = Str::new();
        for _ in 0u64..32766 {
            edge.push_str("a");
        }
        let edge_ok = rt::sys::win_nt_rel_wide(&rt::str_concat(&edge, "/"));
        assert!(matches!(&edge_ok, Some(v) if v.len() == 32767));
        edge.push_str("a");
        assert!(matches!(rt::sys::win_nt_rel_wide(&edge), Some(_)));
        edge.push_str("/");
        assert!(matches!(rt::sys::win_nt_rel_wide(&edge), None));
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn win_join_wide_path_anchors_root_relative_paths_to_base_root_while_preserving_unc_verbatim_and_drive_relative()
 {
    rt::testing::check(|| {
        // Verbatim drive, ordinary drive, UNC, verbatim UNC, and volume GUID roots.
        // Verbatim drive, ordinary drive, UNC, verbatim UNC, and volume GUID roots.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work\\sub", "/foo")?,
            "\\\\?\\C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work\\sub", "\\foo")?,
            "\\\\?\\C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work\\sub", "/")?,
            "\\\\?\\C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8(
                "\\\\?\\C:\\work\\sub",
                "/../../a/../b"
            )?,
            "\\\\?\\C:\\b"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\work\\sub", "/foo")?,
            "C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\work\\sub", "\\foo\\bar")?,
            "C:\\foo\\bar"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\UNC\\srv\\share\\a\\b", "/foo")?,
            "\\\\?\\UNC\\srv\\share\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\srv\\share\\a\\b", "\\foo")?,
            "\\\\srv\\share\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8(
                "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\a\\b",
                "/foo"
            )?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        // Drive-relative and rootless bases get a root backslash and clamp `..` at it.
        // Drive-relative and rootless bases get a root backslash and clamp `..` at it.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:relative", "/foo")?,
            "C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:relative", "/..")?,
            "C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:", "/")?,
            "C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("rel\\dir", "/foo")?,
            "\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("", "/foo")?,
            "\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\a\\b", "/foo")?,
            "\\foo"
        );
        // Existing drive-absolute, UNC, verbatim, and drive-relative semantics remain unchanged.
        // Existing drive-absolute, UNC, verbatim, and drive-relative semantics remain unchanged.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "D:/other")?,
            "D:\\other"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "\\\\srv\\share\\x")?,
            "\\\\srv\\share\\x"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "//srv/share/x")?,
            "\\\\srv\\share\\x"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "\\\\?\\E:\\x")?,
            "\\\\?\\E:\\x"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:relative", "child")?,
            "C:relative\\child"
        );
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn win_decode_reparse_target_rejects_odd_offsets_and_odd_lengths_for_symlink_and_mount_point_buffers()
 {
    rt::testing::check(|| {
        let mut buf: Bytes = vec![0; 64];
        {
            let s = &mut buf[..64];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_SYMLINK);
            // PrintNameOffset = 1 (odd), PrintNameLength = 4 (even), fits within 64 bytes.
            // PrintNameOffset = 1 (odd), PrintNameLength = 4 (even), fits within 64 bytes.
            s[12] = 1;
            s[13] = 0;
            s[14] = 4;
            s[15] = 0;
            s[21] = 97;
            s[22] = 0;
            s[23] = 98;
            s[24] = 0;
        }
        assert!(matches!(rt::sys::win_decode_reparse_target(&buf, 64), None));
        // Even PrintNameOffset = 2 succeeds when UTF-16LE bytes start at 20 + 2.
        // Even PrintNameOffset = 2 succeeds when UTF-16LE bytes start at 20 + 2.
        {
            let s = &mut buf[..64];
            s[12] = 2;
            s[13] = 0;
            s[22] = 97;
            s[23] = 0;
            s[24] = 98;
            s[25] = 0;
        }
        assert!(rt::sys::win_decode_reparse_target(&buf, 64) == Some(Str::lit("ab")));
        // Mount point with odd SubstituteNameOffset = 1 (and PrintNameLength = 0) is rejected.
        // Mount point with odd SubstituteNameOffset = 1 (and PrintNameLength = 0) is rejected.
        let mut mp: Bytes = vec![0; 64];
        {
            let s = &mut mp[..64];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_MOUNT_POINT);
            s[8] = 1;
            s[9] = 0;
            s[10] = 4;
            s[11] = 0;
        }
        assert!(matches!(rt::sys::win_decode_reparse_target(&mp, 64), None));
        // Odd length with even offset is rejected, and out-of-bounds offset/length is rejected.
        // Odd length with even offset is rejected, and out-of-bounds offset/length is rejected.
        {
            let s = &mut mp[..64];
            s[8] = 0;
            s[10] = 3;
        }
        assert!(matches!(rt::sys::win_decode_reparse_target(&mp, 64), None));
        {
            let s = &mut mp[..64];
            s[8] = 48;
            s[10] = 2;
        }
        assert!(matches!(rt::sys::win_decode_reparse_target(&mp, 64), None));
        Ok(())
    });
}
