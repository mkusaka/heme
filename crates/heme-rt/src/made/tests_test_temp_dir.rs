//! Translated from `std.tests.test_temp_dir`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_new_creates_a_unique_canonical_directory_under_the_resolved_tmpdir_root() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::SystemEnv::provide();

            let root: Str = rt::test::tmp_root()?;
            let a: TempDir = rt::TempDir::new()?;
            let pa: Str = rt::TempDir::path(&a);
            // macOS spells /tmp /private/tmp, and the stored path is the resolved one, never the link.
            // macOS spells /tmp /private/tmp, and the stored path is the resolved one, never the link.
            let canon: bool = match 'try_1: {
                Ok((match rt::sys::fs::resolve(&pa) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == pa)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            assert!(canon);
            // Scratch directories in shared /tmp must be private (0o700 = 448), never world-readable.
            // Scratch directories in shared /tmp must be private (0o700 = 448), never world-readable.
            let st_ok: bool = match 'try_2: {
                let st: Stat = match rt::sys::fs::lstat(&pa) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(if !matches!(st.kind, FileKind::Dir) {
                    false
                } else {
                    (st.mode & 511) == 448
                })
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            assert!(st_ok);
            assert!(rt::path::is_abs_in(rt::path::host_flavor(), &pa));
            assert!(pa.starts_with(&*root));
            match rt::path::file_name_view_in(rt::path::host_flavor(), &pa) {
                Some(value) => {
                    let leaf: Str = rt::owned(&value);
                    assert!(
                        !leaf.is_empty() && leaf.as_bytes()[0] == 46 && leaf.contains(".heme-tmp-")
                    );
                }
                None => {
                    assert!(false);
                }
            }
            let kept: Str = rt::TempDir::keep(a);
            assert_eq!(&*kept, &*pa);
            // A second directory made beside the one this test kept cannot take its name.
            // A second directory made beside the one this test kept cannot take its name.
            let b: TempDir = rt::TempDir::new()?;
            let pb: Str = rt::TempDir::path(&b);
            assert!(pa != pb);
            rt::TempDir::close(b)?;
            assert!(!rt::sys::fs::exists(&pb)?);
            rt::sys::fs::remove_tree(&pa)?;
            assert!(!rt::sys::fs::exists(&pa)?);
            Ok(())
        }
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_with_prefix_names_the_directory_after_the_prefix_the_caller_gave() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();
        let _layer_2 = rt::sys::SystemEnv::provide();

        let d: TempDir = rt::TempDir::with_prefix("case")?;
        let p: Str = rt::TempDir::path(&d);
        match rt::path::file_name_view_in(rt::path::host_flavor(), &p) {
            Some(value) => {
                let leaf: Str = rt::owned(&value);
                assert!(leaf.starts_with(".case.heme-tmp-"));
            }
            None => {
                assert!(false);
            }
        }
        rt::TempDir::close(d)?;
        assert!(!rt::sys::fs::exists(&p)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_close_removes_the_directory_together_with_its_nested_files_and_subdirectories() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();
        let _layer_3 = rt::sys::SystemEnv::provide();

        let d: TempDir = rt::TempDir::with_prefix("tree")?;
        let p: Str = rt::TempDir::path(&d);
        let built: bool = match 'try_1: {
            let inner: Str = match rt::TempDir::join(&d, "a/b/c") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
            };
            match rt::sys::fs::make_dir_all(&inner) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
            };
            match rt::sys::fs::write_atomic(
                &(match rt::TempDir::join(&d, "a/b/c/leaf.txt") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                }),
                b"kept",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
            };
            match rt::sys::fs::write_atomic(
                &(match rt::TempDir::join(&d, "top.txt") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                }),
                b"top",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
            };
            Ok((match rt::sys::fs::read_text(
                &(match rt::TempDir::join(&d, "a/b/c/leaf.txt") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                }),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == "kept")
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(IoError { .. })) => false,
            Err(rt::OneOf2::B(Malformed { .. })) => false,
        };
        assert!(built);
        rt::TempDir::close(d)?;
        assert!(!rt::sys::fs::exists(&p)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
// `MemFs` is POSIX-flavored (`std.path.normalize`/`resolve_start`), while `TempDir` joins and
// canonicalizes under `std.path.host_flavor()`; on Windows the two canonical spellings differ and
// `tempdir_adopt` refuses the candidate. These MemFs-backed TempDir cases run on POSIX hosts.
#[test]
#[cfg(test)]
fn memfs_and_env_test_answer_tempdir_like_the_machine_layers_root_unique_names_clean_close() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::MemFs::provide();
            let _layer_3 = rt::sys::env::Test::provide();

            rt::sys::fs::make_dir_all("/tmp")?;
            rt::sys::env::Test::set("TMPDIR", "/tmp");
            assert_eq!(&*rt::test::tmp_root()?, "/tmp");
            let a: TempDir = rt::TempDir::new()?;
            assert_eq!(&*rt::TempDir::path(&a), "/tmp/.tmp.heme-tmp-0-0");
            let nested: bool = match 'try_1: {
                match rt::sys::fs::make_dir_all(
                    &(match rt::TempDir::join(&a, "deep/leaf") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            assert!(nested);
            rt::TempDir::close(a)?;
            assert!(!rt::sys::fs::exists("/tmp/.tmp.heme-tmp-0-0")?);
            let b: TempDir = rt::TempDir::with_prefix("case")?;
            let pb: Str = rt::TempDir::keep(b);
            assert_eq!(&*pb, "/tmp/.case.heme-tmp-0-0");
            // A virtual root seeds no entropy, so a name already taken steps to the next number.
            // A virtual root seeds no entropy, so a name already taken steps to the next number.
            let c: TempDir = rt::TempDir::new_in("/tmp", "case")?;
            let pc: Str = rt::TempDir::keep(c);
            assert_eq!(&*pc, "/tmp/.case.heme-tmp-0-1");
            rt::sys::fs::remove_tree(&pb)?;
            rt::sys::fs::remove_tree(&pc)?;
            assert!(!rt::sys::fs::exists(&pb)?);
            assert!(!rt::sys::fs::exists(&pc)?);
            assert!(matches!(rt::sys::fs::stat("/tmp")?.kind, FileKind::Dir));
            Ok(())
        }
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_new_in_refuses_an_empty_base_and_a_base_that_is_not_a_directory() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/file", &vec![1])?;
        assert!(
            (match 'try_1: {
                let d: TempDir = match rt::TempDir::new_in("", "x") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                rt::TempDir::close_quiet(d);
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            })
        );
        assert!(
            (match 'try_2: {
                let d: TempDir = match rt::TempDir::new_in("/file", "x") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::TempDir::close_quiet(d);
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotDir,
            })
        );
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_new_in_refuses_an_empty_slash_backslash_dot_or_nul_prefix() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        for &prefix in ["", "a/b", "a\\b", ".", "..", "bad\0p"].iter() {
            let kind: IoKind = match 'try_2: {
                let d: TempDir = match rt::TempDir::new_in("/tmp", prefix) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::TempDir::close_quiet(d);
                Ok(IoKind::Denied)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(kind == IoKind::Invalid);
        }
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_join_builds_a_child_path_and_refuses_empty_absolute_parent_and_nul_text() {
    rt::testing::check(|| {
        let _layer_7 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        let d: TempDir = rt::TempDir::new_in("/tmp", "join")?;
        let p: Str = rt::TempDir::path(&d);
        let built: bool = match 'try_1: {
            Ok((match rt::TempDir::join(&d, "a/b") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == rt::path::join(&p, "a/b")
                && (match rt::TempDir::join(&d, "leaf.txt") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == rt::path::join(&p, "leaf.txt"))
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        assert!(built);
        assert!(
            (match 'try_2: {
                let _ = match rt::TempDir::join(&d, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        assert!(
            (match 'try_3: {
                let _ = match rt::TempDir::join(&d, "/etc/passwd") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        assert!(
            (match 'try_4: {
                let _ = match rt::TempDir::join(&d, "..") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        assert!(
            (match 'try_5: {
                let _ = match rt::TempDir::join(&d, "a/../b") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        assert!(
            (match 'try_6: {
                let _ = match rt::TempDir::join(&d, "bad\0p") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        rt::TempDir::close(d)?;
        assert!(!rt::sys::fs::exists(&p)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_keep_hands_the_path_back_and_leaves_the_directory_in_place() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();
        let _layer_2 = rt::sys::SystemEnv::provide();

        let d: TempDir = rt::TempDir::with_prefix("keep")?;
        let p: Str = rt::TempDir::keep(d);
        assert!(matches!(rt::sys::fs::stat(&p)?.kind, FileKind::Dir));
        rt::sys::fs::write_atomic(&rt::path::join(&p, "still.txt"), b"here")?;
        assert_eq!(
            &*rt::sys::fs::read_text(&rt::path::join(&p, "still.txt"))?,
            "here"
        );
        rt::sys::fs::remove_tree(&p)?;
        assert!(!rt::sys::fs::exists(&p)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn with_temp_dir_removes_its_directory_after_the_scoped_work_returns() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();
        let _layer_2 = rt::sys::env::Test::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        rt::sys::env::Test::set("TMPDIR", "/tmp");
        let mut seen: Str = Str::new();
        let len: u64 =
            rt::test::with_temp_dir("scoped", |p: &str| -> Result<_, std::convert::Infallible> {
                seen = rt::owned(&p);
                Ok(p.len() as u64)
            })?;
        assert_eq!(len, seen.len() as u64);
        assert!(seen.starts_with("/tmp/.scoped.heme-tmp-"));
        assert!(!rt::sys::fs::exists(&seen)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn with_temp_dir_in_removes_its_directory_inside_the_base_it_was_given() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();
        let _layer_2 = rt::sys::SystemEnv::provide();

        let base: Str = rt::test::tmp_root()?;
        let mut seen: Str = Str::new();
        let len: u64 = rt::test::with_temp_dir_in(
            &base,
            "inner",
            |p: &str| -> Result<_, std::convert::Infallible> {
                seen = rt::owned(&p);
                Ok(p.len() as u64)
            },
        )?;
        assert_eq!(len, seen.len() as u64);
        assert!(seen.starts_with(&*base));
        assert!(!rt::sys::fs::exists(&seen)?);
        assert!(matches!(rt::sys::fs::stat(&base)?.kind, FileKind::Dir));
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_close_treats_an_already_removed_directory_as_done_and_refuses_a_path_replaced_by_a_file()
{
    rt::testing::check(|| {
        let _layer_4 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        let gone: TempDir = rt::TempDir::new_in("/tmp", "gone")?;
        let p: Str = rt::TempDir::path(&gone);
        let removed: bool = match 'try_1: {
            match rt::sys::fs::remove_tree(&p) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        assert!(removed);
        rt::TempDir::close(gone)?;
        assert!(!rt::sys::fs::exists(&p)?);
        let swapped: TempDir = rt::TempDir::new_in("/tmp", "swapped")?;
        let q: Str = rt::TempDir::path(&swapped);
        let planted: bool = match 'try_2: {
            match rt::sys::fs::remove_tree(&q) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match rt::sys::fs::write(&q, &vec![1]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        assert!(planted);
        assert!(
            (match 'try_3: {
                match rt::TempDir::close(swapped) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            })
        );
        assert!(matches!(rt::sys::fs::stat(&q)?.kind, FileKind::File));
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_close_refuses_a_directory_swapped_for_a_symlink_and_leaves_the_link_target_untouched() {
    rt::testing::check(|| {
        let _layer_5 = rt::sys::SystemFs::provide();
        let _layer_6 = rt::sys::SystemEnv::provide();

        let outer: TempDir = rt::TempDir::with_prefix("guard")?;
        let root: Str = rt::TempDir::keep(outer);
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&root, "target");
            let sentinel: Str = rt::path::join(&target, "keep.txt");
            let d: TempDir = match rt::TempDir::new_in(&root, "swap") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let p: Str = rt::TempDir::path(&d);
            let prepared: bool = match 'try_2: {
                match rt::sys::fs::create_dir(&target) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                };
                match rt::sys::fs::write_atomic(&sentinel, b"sentinel") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                };
                match rt::sys::fs::remove_tree(&p) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                };
                let _ = match rt::raw::sys::temp_dir_link_sys::symlink(&target, &p) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(rt::OneOf2::A(e)),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::B(IoError { .. })) => false,
                Err(_) => false,
            };
            let linked: bool = match 'try_3: {
                Ok(matches!(
                    (match rt::sys::fs::stat(&p) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    })
                    .kind,
                    FileKind::Symlink
                ))
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            assert!(prepared);
            assert!(linked);
            assert!(
                (match 'try_4: {
                    match rt::TempDir::close(d) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Denied,
                })
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "sentinel"
            );
            assert!(matches!(
                (match rt::sys::fs::stat(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .kind,
                FileKind::Dir
            ));
            match rt::sys::fs::remove_tree(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::sys::fs::exists(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root);
        end_1__
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_join_refuses_every_escape_and_accepts_names_that_merely_hold_dots() {
    rt::testing::check(|| {
        let _layer_5 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        let d: TempDir = rt::TempDir::new_in("/tmp", "join2")?;
        let p: Str = rt::TempDir::path(&d);
        for &bad in [
            "",
            "/abs",
            "/abs/x",
            "..",
            "../a",
            "a/..",
            "a/../b",
            "a/b/../../c",
            "bad\0p",
        ]
        .iter()
        {
            assert!(
                (match 'try_2: {
                    let _ = match rt::TempDir::join(&d, bad) {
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
        for &good in ["a..b", "dir/file..txt", ".hidden", "a/b/c", "...", "a.../b"].iter() {
            let built: bool = match 'try_4: {
                Ok((match rt::TempDir::join(&d, good) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == rt::path::join(&p, good))
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            assert!(built);
        }
        rt::TempDir::close(d)?;
        assert!(!rt::sys::fs::exists(&p)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn a_deferred_tempdir_close_quiet_removes_the_tree_when_the_body_exits_early_with() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        let bailed: bool = match 'try_1: {
            let _ = match rt::test_temp_dir_tests::fail_after_creating("/tmp") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(NotFound {})) => true,
            Err(rt::OneOf2::A(IoError { .. })) => false,
        };
        assert!(bailed);
        assert!(!rt::sys::fs::exists("/tmp/.bail.heme-tmp-0-0")?);
        assert!(matches!(rt::sys::fs::stat("/tmp")?.kind, FileKind::Dir));
        assert_eq!(rt::sys::fs::list("/tmp")?.len() as u64, 0);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tmp_root_and_tempdir_new_in_reject_relative_tmpdir_on_both_systemfs_and_memfs() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("TMPDIR", "scratch");
            let host_refused: bool = match 'try_1: {
                let _ = match rt::test::tmp_root() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "scratch",
            };
            assert!(host_refused);
            let host_in_refused: bool = match 'try_2: {
                let d: TempDir = match rt::TempDir::new_in("rel_base", "case") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::TempDir::close_quiet(d);
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    matches!(kind, IoKind::Invalid) && path == "rel_base"
                }
            };
            assert!(host_in_refused);
        }
        {
            let _layer_6 = rt::sys::MemFs::provide();
            let _layer_7 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("TMPDIR", "scratch");
            let mem_refused: bool = match 'try_5: {
                let _ = match rt::test::tmp_root() {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "scratch",
            };
            assert!(mem_refused);
            Ok(())
        }
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_join_rejects_backslash_dot_dot_traversal_on_every_platform() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        let d: TempDir = rt::TempDir::new_in("/tmp", "win_esc")?;
        let p: Str = rt::TempDir::path(&d);
        rt::test_temp_dir_tests::check_temp_dir_backslash_traversal(&d);
        rt::TempDir::close(d)?;
        assert!(!rt::sys::fs::exists(&p)?);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn windows_tempdir_env_precedence_checks_temp_tmp_then_tmpdir_and_preserves_drive_unc_and_verbatim_roots()
 {
    rt::testing::check(|| {
        let w: PathFlavor = PathFlavor::Windows;
        // When all Windows temp vars are unset or empty, fall back to SystemRoot/SYSTEMROOT + Temp (else C:\Windows\Temp).
        // When all Windows temp vars are unset or empty, fall back to SystemRoot/SYSTEMROOT + Temp (else C:\Windows\Temp).
        {
            let _layer_1 = rt::sys::env::Test::provide();

            assert_eq!(&*rt::test::tmp_base_in(w), "C:\\Windows\\Temp");
            rt::sys::env::Test::set("SYSTEMROOT", "E:\\WinSys\\");
            assert_eq!(&*rt::test::tmp_base_in(w), "E:\\WinSys\\Temp");
            rt::sys::env::Test::set("SystemRoot", "relative\\win");
            assert_eq!(&*rt::test::tmp_base_in(w), "C:\\Windows\\Temp");
            rt::sys::env::Test::set("SystemRoot", "D:\\Win\\");
            assert_eq!(&*rt::test::tmp_base_in(w), "D:\\Win\\Temp");
            rt::sys::env::Test::set("TEMP", "");
            rt::sys::env::Test::set("TMP", "");
            rt::sys::env::Test::set("TMPDIR", "");
            assert_eq!(&*rt::test::tmp_base_in(w), "D:\\Win\\Temp");
            assert_eq!(&*rt::test::tmp_base_in(PathFlavor::Posix), "/tmp");
        }
        // Env precedence: TEMP > TMP > TMPDIR > fallback.
        // Env precedence: TEMP > TMP > TMPDIR > fallback.
        {
            let _layer_2 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("TMPDIR", "C:\\FromTmpdir\\");
            assert_eq!(&*rt::test::tmp_base_in(w), "C:\\FromTmpdir");
            rt::sys::env::Test::set("TMP", "C:\\Users\\dev\\Tmp\\");
            assert_eq!(&*rt::test::tmp_base_in(w), "C:\\Users\\dev\\Tmp");
            rt::sys::env::Test::set("TEMP", "C:\\Users\\dev\\AppData\\Local\\Temp\\");
            assert_eq!(
                &*rt::test::tmp_base_in(w),
                "C:\\Users\\dev\\AppData\\Local\\Temp"
            );
            // Empty TEMP falls through to TMP.
            // Empty TEMP falls through to TMP.
            rt::sys::env::Test::set("TEMP", "");
            assert_eq!(&*rt::test::tmp_base_in(w), "C:\\Users\\dev\\Tmp");
        }
        // Trailing slash/backslash trimming preserves roots intact.
        // Trailing slash/backslash trimming preserves roots intact.
        assert_eq!(
            &*rt::path::temp_base_of_in(w, "C:\\Users\\dev\\Temp\\"),
            "C:\\Users\\dev\\Temp"
        );
        assert_eq!(
            &*rt::path::temp_base_of_in(w, "C:\\Users\\dev\\Temp///"),
            "C:\\Users\\dev\\Temp"
        );
        assert_eq!(&*rt::path::temp_base_of_in(w, "C:\\"), "C:\\");
        assert_eq!(&*rt::path::temp_base_of_in(w, "C:\\\\\\"), "C:\\");
        assert_eq!(&*rt::path::temp_base_of_in(w, "C:/"), "C:/");
        assert_eq!(
            &*rt::path::temp_base_of_in(w, "\\\\srv\\share\\tmp\\"),
            "\\\\srv\\share\\tmp"
        );
        assert_eq!(
            &*rt::path::temp_base_of_in(w, "\\\\srv\\share\\"),
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::path::temp_base_of_in(w, "\\\\?\\C:\\Temp\\"),
            "\\\\?\\C:\\Temp"
        );
        assert_eq!(&*rt::path::temp_base_of_in(w, "\\\\?\\C:\\"), "\\\\?\\C:\\");
        // Case-insensitive prefix containment and separator equivalence on Windows.
        // Case-insensitive prefix containment and separator equivalence on Windows.
        assert!(rt::path::is_under_in(
            w,
            "c:\\users\\dev\\temp\\.a.heme-tmp-1-0",
            "C:\\Users\\dev\\Temp"
        ));
        assert!(rt::path::is_under_in(
            w,
            "C:/Users/dev/Temp/.a.heme-tmp-1-0",
            "C:\\Users\\dev\\Temp\\"
        ));
        assert!(!rt::path::is_under_in(
            w,
            "C:\\Users\\dev\\Temp2\\.a.heme-tmp-1-0",
            "C:\\Users\\dev\\Temp"
        ));
        assert!(!rt::path::is_under_in(
            w,
            "C:\\Users\\dev\\Temp\\",
            "C:\\Users\\dev\\Temp"
        ));
        assert!(rt::path::is_under_in(w, "c:\\.a.heme-tmp-1-0", "C:\\"));
        assert!(!rt::path::is_under_in(w, "D:\\.a.heme-tmp-1-0", "C:\\"));
        assert!(!rt::path::is_under_in(w, "C:\\\\", "C:\\"));
        assert!(rt::path::is_under_in(
            w,
            "//SRV/SHARE/.a.heme-tmp-1-0",
            "\\\\srv\\share"
        ));
        assert!(rt::path::is_under_in(
            w,
            "\\\\?\\c:\\temp\\.a.heme-tmp-1-0",
            "\\\\?\\C:\\Temp"
        ));
        // Bare `\` root is refused explicitly so UNC, verbatim, and device paths can never match it.
        // Bare `\` root is refused explicitly so UNC, verbatim, and device paths can never match it.
        assert!(!rt::path::is_under_in(
            w,
            "\\\\evil\\share\\.a.heme-tmp-1-0",
            "\\"
        ));
        assert!(!rt::path::is_under_in(
            w,
            "\\\\?\\C:\\.a.heme-tmp-1-0",
            "\\"
        ));
        assert!(!rt::path::is_under_in(
            w,
            "\\\\.\\pipe\\.a.heme-tmp-1-0",
            "\\"
        ));
        assert!(!rt::path::is_under_in(w, "\\.a.heme-tmp-1-0", "\\"));
        // Leaf extraction on Windows paths via file_name_view_in.
        // Leaf extraction on Windows paths via file_name_view_in.
        assert!(
            matches!(rt::path::file_name_view_in(w, "C:\\Users\\Temp\\.a.heme-tmp-1-0"), Some(value) if value == ".a.heme-tmp-1-0")
        );
        assert!(
            matches!(rt::path::file_name_view_in(w, "C:\\Users\\Temp\\.a.heme-tmp-1-0\\"), Some(value) if value == ".a.heme-tmp-1-0")
        );
        assert!(
            matches!(rt::path::file_name_view_in(w, "\\\\srv\\sh\\.a.heme-tmp-1-0"), Some(value) if value == ".a.heme-tmp-1-0")
        );
        assert!(
            matches!(rt::path::file_name_view_in(w, "\\\\?\\C:\\.a.heme-tmp-1-0"), Some(value) if value == ".a.heme-tmp-1-0")
        );
        assert!(matches!(rt::path::file_name_view_in(w, "C:\\"), None));
        assert!(matches!(
            rt::path::file_name_view_in(w, "\\\\srv\\sh"),
            None
        ));
        // Windows child-path prefixes and roots are detected cleanly for TempDir.join guards.
        // Windows child-path prefixes and roots are detected cleanly for TempDir.join guards.
        for &abs_or_prefixed in [
            "C:\\abs",
            "c:/abs",
            "C:rel",
            "\\\\srv\\sh\\x",
            "//srv/sh/x",
            "\\\\?\\C:\\a",
            "\\root",
            "/root",
        ]
        .iter()
        {
            assert!(
                (rt::path::is_abs_in(w, abs_or_prefixed)
                    || rt::path::has_win_prefix(abs_or_prefixed))
            );
        }
        for &plain_rel in ["leaf.txt", "a\\b\\c", "a/b", "a..b", ".hidden"].iter() {
            assert!(!rt::path::is_abs_in(w, plain_rel) && !rt::path::has_win_prefix(plain_rel));
        }
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_adopt_refuses_a_link_standing_at_the_name_and_leaves_the_link_and_its_target_intact() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemFs::provide();
            let _layer_6 = rt::sys::SystemEnv::provide();

            let outer: TempDir = rt::TempDir::with_prefix("adopt_link")?;
            let root: Str = rt::TempDir::keep(outer);
            let end_1__ = 'defer_1: {
                let leaf: Str = Str::lit(".tmp.heme-tmp-7-7");
                let victim: Str = rt::path::join(&root, "victim_sub");
                let target: Str = rt::path::join(&victim, &leaf);
                let sentinel: Str = rt::path::join(&target, "keep.txt");
                let candidate: Str = rt::path::join(&root, &leaf);
                let prepared: bool = match 'try_2: {
                    match rt::sys::fs::make_dir_all(&target) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                    };
                    match rt::sys::fs::write_atomic(&sentinel, b"sentinel") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                    };
                    let _ = match rt::raw::sys::temp_dir_adopt_link_sys::symlink(
                        &rt::path::join("victim_sub", &leaf),
                        &candidate,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(rt::OneOf2::A(e)),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(rt::OneOf2::B(IoError { .. })) => false,
                    Err(_) => false,
                };
                assert!(prepared);
                let linked: bool = match 'try_3: {
                    Ok(matches!(
                        (match rt::sys::fs::stat(&candidate) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        })
                        .kind,
                        FileKind::Symlink
                    ))
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                assert!(linked);
                // The link names a same-leaf directory under the root, the shape a leaf-only check takes
                // for this process's own directory: adopting it would have handed close its target.
                // The link names a same-leaf directory under the root, the shape a leaf-only check takes
                // for this process's own directory: adopting it would have handed close its target.
                let refused: bool = match 'try_4: {
                    rt::TempDir::close_quiet(
                        match rt::test::tempdir_adopt(&candidate, root.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        },
                    );
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                };
                assert!(refused);
                // A refused adopt is side-effect free: the link and the tree it reaches both still stand.
                // A refused adopt is side-effect free: the link and the tree it reaches both still stand.
                assert!(matches!(
                    (match rt::sys::fs::stat(&candidate) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Symlink
                ));
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "sentinel"
                );
                assert!(matches!(
                    (match rt::sys::fs::stat(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                match rt::sys::fs::remove_tree(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    !(match rt::sys::fs::exists(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_1__
        }
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_adopt_refuses_a_path_reached_through_an_ancestor_link_and_deletes_nothing_under_it() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemEnv::provide();

            let outer: TempDir = rt::TempDir::with_prefix("adopt_anc")?;
            let root: Str = rt::TempDir::keep(outer);
            let end_1__ = 'defer_1: {
                let leaf: Str = Str::lit(".tmp.heme-tmp-7-7");
                let victim: Str = rt::path::join(&root, "victim_sub");
                let target: Str = rt::path::join(&victim, &leaf);
                let sentinel: Str = rt::path::join(&target, "keep.txt");
                let sub_link: Str = rt::path::join(&root, "sub_link");
                let prepared: bool = match 'try_2: {
                    match rt::sys::fs::make_dir_all(&target) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                    };
                    match rt::sys::fs::write_atomic(&sentinel, b"sentinel") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(rt::OneOf2::B(e)),
                    };
                    let _ = match rt::raw::sys::temp_dir_adopt_link_sys::symlink(
                        "victim_sub",
                        &sub_link,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(rt::OneOf2::A(e)),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(rt::OneOf2::B(IoError { .. })) => false,
                    Err(_) => false,
                };
                assert!(prepared);
                let candidate: Str = rt::path::join(&sub_link, &leaf);
                // `stat` is `lstat` only for the final component, so this name reads as a real directory
                // and only the canonical answer can refuse it. A refusal that cleaned up after itself
                // would `remove_tree` through `sub_link` and delete `victim_sub`'s contents.
                // `stat` is `lstat` only for the final component, so this name reads as a real directory
                // and only the canonical answer can refuse it. A refusal that cleaned up after itself
                // would `remove_tree` through `sub_link` and delete `victim_sub`'s contents.
                assert!(matches!(
                    (match rt::sys::fs::stat(&candidate) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                let refused: bool = match 'try_3: {
                    rt::TempDir::close_quiet(
                        match rt::test::tempdir_adopt(&candidate, root.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        },
                    );
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                };
                assert!(refused);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "sentinel"
                );
                assert!(matches!(
                    (match rt::sys::fs::stat(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                assert_eq!(
                    (match rt::sys::fs::list(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64,
                    1
                );
                match rt::sys::fs::remove_tree(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    !(match rt::sys::fs::exists(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_1__
        }
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_adopt_refuses_a_directory_this_module_never_named_and_deletes_nothing_in_it() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();
        let _layer_4 = rt::sys::SystemEnv::provide();

        let outer: TempDir = rt::TempDir::with_prefix("adopt_leaf")?;
        let root: Str = rt::TempDir::keep(outer);
        let end_1__ = 'defer_1: {
            let candidate: Str = rt::path::join(&root, "ordinary_dir");
            let sentinel: Str = rt::path::join(&candidate, "keep.txt");
            match rt::sys::fs::create_dir(&candidate) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::write_atomic(&sentinel, b"sentinel") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let refused: bool = match 'try_2: {
                rt::TempDir::close_quiet(match rt::test::tempdir_adopt(&candidate, root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                });
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
            };
            assert!(refused);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "sentinel"
            );
            assert!(matches!(
                (match rt::sys::fs::stat(&candidate) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .kind,
                FileKind::Dir
            ));
            match rt::sys::fs::remove_tree(&root) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::sys::fs::exists(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root);
        end_1__
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn with_temp_dir_in_under_fs_empty_stays_pure_and_vm_runnable() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::fs::Empty::provide();

        let denied: bool = match 'try_1: {
            let _ = match rt::test::with_temp_dir_in(
                "/",
                "pure",
                |_p: &str| -> Result<_, std::convert::Infallible> { Ok(1) },
            ) {
                Ok(v) => v,
                Err(e) => {
                    break 'try_1 Err(match e {
                        rt::OneOf2::A(e) => match e {},
                        rt::OneOf2::B(e) => e,
                    });
                }
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Denied,
                ..
            }) => true,
            Err(IoError { .. }) => false,
        };
        assert!(denied);
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_leaf_encodes_pid_and_nonce_in_compact_lowercase_base36_and_respects_name_max() {
    rt::testing::check(|| {
        assert_eq!(&*rt::test::tempdir_leaf("tmp", 0, 0), ".tmp.heme-tmp-0-0");
        assert_eq!(&*rt::test::tempdir_leaf("tmp", 0, 35), ".tmp.heme-tmp-0-z");
        assert_eq!(&*rt::test::tempdir_leaf("tmp", 0, 36), ".tmp.heme-tmp-0-10");
        assert_eq!(
            &*rt::test::tempdir_leaf("tmp", -1, 10),
            ".tmp.heme-tmp--1-a"
        );
        let wide = rt::test::tempdir_leaf("argos-k", 4194304, u64::MAX);
        assert_eq!(&*wide, ".argos-k.heme-tmp-2hwcg-3w5e11264sgsf");
        assert_eq!(wide.len() as u64, 37);
        let mut long_prefix = Str::new();
        for _i in 0u64..150 {
            long_prefix.push_str("\u{e9}");
        }
        let trimmed = rt::test::tempdir_leaf(&long_prefix, 4194304, u64::MAX);
        assert!(trimmed.len() <= 255);
        assert!(trimmed.ends_with(".heme-tmp-2hwcg-3w5e11264sgsf"));
        assert!(rt::bytes::is_valid_utf8(&trimmed.as_bytes().to_vec()));
        Ok(())
    });
}

// std/test/temp_dir_tests.blood
#[test]
#[cfg(test)]
fn tempdir_new_in_fails_exists_after_sixty_four_names_are_taken() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/tmp")?;
        for n in 0u64..64 {
            rt::sys::fs::create_dir(&rt::text(&[
                &"/tmp/",
                &rt::test::tempdir_leaf("full", 0, n),
            ]))?;
        }
        let kind = match 'try_2: {
            let d = match rt::TempDir::new_in("/tmp", "full") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            rt::TempDir::close_quiet(d);
            Ok(IoKind::Invalid)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(kind == IoKind::Exists);
        Ok(())
    });
}
