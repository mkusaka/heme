//! Translated from `std.tests.test_memfs`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_layer_answers_std_sys_fs_write_read_list_stat_rename_and_remove_in_memory() {
    rt::testing::check(|| {
        let ok: bool = {
            let _layer_2 = rt::sys::MemFs::provide();

            match 'try_1: {
                match rt::sys::fs::create_dir("/d") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                match rt::sys::fs::write("/d/a", &vec![1, 2, 3]) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                let back: Vec<u8> = match rt::sys::fs::read("/d/a") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                let st: Stat = match rt::sys::fs::stat("/d/a") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                match rt::sys::fs::rename("/d/a", "/d/b") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                let names: Vec<DirEntry> = match rt::sys::fs::list("/d") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                let text: Str = match rt::sys::fs::read_text("/d/b") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::sys::fs::remove("/d/b") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                Ok(back.len() == 3
                    && back[2] == 3
                    && st.len == 3
                    && names.len() == 1
                    && names[0].name == "b"
                    && text.len() == 3
                    && (match rt::sys::fs::list("/d") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    })
                    .is_empty())
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(IoError { .. })) => false,
                Err(rt::OneOf2::B(Malformed { .. })) => false,
            }
        };
        assert!(ok);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_layer_fails_with_each_iokind_and_names_the_path_and_a_fresh_provide_starts_empty() {
    rt::testing::check(|| {
        let kinds: Vec<IoKind> = {
            let _layer_6 = rt::sys::MemFs::provide();

            let mut out: Vec<IoKind> = Vec::new();
            for &path in ["/none", "/"].iter() {
                match 'try_2: {
                    let _ = match rt::sys::fs::read(path) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(())
                } {
                    Ok(()) => {}
                    Err(IoError { kind, .. }) => out.push(kind),
                };
            }
            match 'try_3: {
                match rt::sys::fs::write("/f", &vec![7]) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                match rt::sys::fs::create_dir("/f") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => out.push(kind),
            };
            match 'try_4: {
                let _ = match rt::sys::fs::read_link("/f") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => out.push(kind),
            };
            match 'try_5: {
                match rt::sys::fs::create_dir("/d") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match rt::sys::fs::rename("/f", "/d") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, path }) => {
                    out.push(kind);
                    if path != "/d" {
                        out.push(IoKind::Denied);
                    }
                }
            };
            out
        };
        assert!(
            kinds.len() == 5
                && kinds[0] == IoKind::NotFound
                && kinds[1] == IoKind::IsDir
                && kinds[2] == IoKind::Exists
                && kinds[3] == IoKind::Invalid
                && kinds[4] == IoKind::IsDir
        );
        let fresh: bool = {
            let _layer_8 = rt::sys::MemFs::provide();

            match 'try_7: {
                let _ = match rt::sys::fs::read("/f") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => true,
            }
        };
        assert!(fresh);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_virtual_fd_table_supports_open_offset_free_read_at_size_stat_fd_close_and_fails_invalid_on_closed_fd()
 {
    rt::testing::check(|| {
        let _layer_12 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/data", &vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100])?;
        let fd: Fd = rt::sys::fs::open("/data", OpenHow::Read)?;
        let raw: i32 = fd.raw;
        let mut buf: Bytes = Bytes::new();
        let mut seq: Bytes = Bytes::new();
        let ok_reads: bool = match 'try_1: {
            let sz: u64 = match rt::sys::fs::size(fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let st: Stat = match rt::sys::fs::stat_fd(fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let r1: u64 = match rt::sys::fs::read_at(fd, 5, 3, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let r2: u64 = match rt::sys::fs::read_at(fd, 0, 2, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let r3: u64 = match rt::sys::fs::read_at(fd, 8, 99, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let r4: u64 = match rt::sys::fs::read_at(fd, 10, 4, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let r5: u64 = match rt::sys::fs::read_at(fd, 500, 4, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let s1: u64 = match rt::sys::fs::read_some(fd, &mut seq) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let s2: u64 = match rt::sys::fs::read_some(fd, &mut seq) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(sz == 10
                && st.kind == FileKind::File
                && st.len == 10
                && r1 == 3
                && r2 == 2
                && r3 == 2
                && r4 == 0
                && r5 == 0
                && s1 == 10
                && s2 == 0)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        rt::sys::fs::close(fd)?;
        assert!(
            ok_reads
                && buf.len() == 7
                && buf[0] == 60
                && buf[2] == 80
                && buf[3] == 10
                && buf[4] == 20
                && buf[5] == 90
                && buf[6] == 100
        );
        assert!(seq.len() == 10 && seq[0] == 10 && seq[9] == 100);
        let stale: Fd = rt::os::from_raw(raw);
        let r_err = match 'try_2: {
            let _ = match rt::sys::fs::read_at(stale, 0, 2, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
        };
        let s_err = match 'try_3: {
            let _ = match rt::sys::fs::size(stale) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
        };
        let t_err = match 'try_4: {
            let _ = match rt::sys::fs::stat_fd(stale) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
        };
        let c_err = match 'try_5: {
            match rt::sys::fs::close(stale) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
        };
        assert!(r_err && s_err && t_err && c_err && buf.len() == 7);
        assert!(
            (match 'try_6: {
                let f = match rt::sys::fs::open("/nope", OpenHow::Read) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                match rt::sys::fs::close(f) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            })
        );
        assert!(
            (match 'try_7: {
                let f = match rt::sys::fs::open("/data", OpenHow::CreateNew) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match rt::sys::fs::close(f) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Exists,
            })
        );
        let wfd: Fd = rt::sys::fs::open("/created", OpenHow::CreateNew)?;
        let w_err = match 'try_8: {
            let _ = match rt::sys::fs::read_at(wfd, 0, 1, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
        };
        rt::sys::fs::close(wfd)?;
        assert!(w_err && rt::sys::fs::exists("/created")?);
        rt::sys::fs::create_dir("/dir")?;
        assert!(
            (match 'try_9: {
                let d = match rt::sys::fs::open("/dir", OpenHow::ReadWrite) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                match rt::sys::fs::close(d) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::IsDir,
            })
        );
        let dfd: Fd = rt::sys::fs::open("/dir", OpenHow::Read)?;
        let d_ok: bool = match 'try_10: {
            Ok((match rt::sys::fs::stat_fd(dfd) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            })
            .kind
                == FileKind::Dir
                && (match rt::sys::fs::size(dfd) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) == 0)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        let d_err = match 'try_11: {
            let _ = match rt::sys::fs::read_at(dfd, 0, 1, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::IsDir,
        };
        rt::sys::fs::close(dfd)?;
        assert!(d_ok && d_err);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_rejects_embedded_nul_across_every_op_without_partial_mkdir_all() {
    rt::testing::check(|| {
        {
            let _layer_17 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/ok", &vec![1, 2])?;
            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::read("/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_2: {
                    match rt::sys::fs::write("/bad\0p", &vec![1]) {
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
                    let _ = match rt::sys::fs::stat("/bad\0p") {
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
                    let _ = match rt::sys::fs::list("/bad\0p") {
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
                    match rt::sys::fs::create_dir("/bad\0p") {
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
                    match rt::sys::fs::remove("/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_7: {
                    match rt::sys::fs::remove_tree("/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_8: {
                    match rt::sys::fs::rename("/bad\0p", "/dst") {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_9: {
                    match rt::sys::fs::rename("/ok", "/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_10: {
                    let _ = match rt::sys::fs::read_link("/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_11: {
                    let _ = match rt::sys::fs::resolve("/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_12: {
                    let _ = match rt::sys::fs::exists("/bad\0p") {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_13: {
                    let f = match rt::sys::fs::open("/bad\0p", OpenHow::CreateNew) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    match rt::sys::fs::close(f) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_14: {
                    match rt::sys::fs::make_dir_all("/must_not_exist/bad\0leaf") {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(!rt::sys::fs::exists("/must_not_exist")?);
            // read_at rejects offsets past MAX_FILE_LEN (even for len == 0), matching SystemFs.
            // read_at rejects offsets past MAX_FILE_LEN (even for len == 0), matching SystemFs.
            let fd: Fd = rt::sys::fs::open("/ok", OpenHow::Read)?;
            let mut buf: Bytes = Bytes::new();
            let hi_zero: bool = match 'try_15: {
                let _ = match rt::sys::fs::read_at(fd, rt::sys::MAX_FILE_LEN + 1, 0, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            let hi_some: bool = match 'try_16: {
                let _ = match rt::sys::fs::read_at(fd, rt::sys::MAX_FILE_LEN + 1, 4, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            rt::sys::fs::close(fd)?;
            assert!(hi_zero && hi_some && buf.is_empty());
            // Consecutive slashes collapse cleanly, including UTF-8 segments.
            // Consecutive slashes collapse cleanly, including UTF-8 segments.
            rt::sys::fs::make_dir_all("/x//y///z")?;
            assert!(rt::sys::fs::stat("/x/y/z")?.kind == FileKind::Dir);
            rt::sys::fs::make_dir_all("///café//naïve")?;
            assert!(rt::sys::fs::stat("/café/naïve")?.kind == FileKind::Dir);
        }
        let mut raw: rt::made::types::MemFs = rt::made::types::MemFs::new();
        assert!(
            (match 'try_18: {
                match rt::made::types::MemFs::symlink(&mut raw, "/bad\0link", "/target") {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        assert!(
            (match 'try_19: {
                match rt::made::types::MemFs::symlink(&mut raw, "/link", "/bad\0target") {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_createnew_fails_exists_on_dangling_symlink_live_symlink_file_and_dir_write_rename_replace_symlinks_cleanly()
 {
    rt::testing::check(|| {
        let mut m: MemFsBox = MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        };
        rt::sim::mem_tree_create_dir(&mut m.tree, "/dir")?;
        rt::sim::mem_tree_write(&mut m.tree, "/real", &vec![9])?;
        rt::sim::mem_tree_symlink(&mut m.tree, "/live", "/real")?;
        rt::sim::mem_tree_symlink(&mut m.tree, "/dangling", "/missing")?;
        for &p in ["/real", "/dir", "/live", "/dangling"].iter() {
            let refused: bool = match 'try_2: {
                let _ = match rt::test::memfs_open_fd(&mut m, p, OpenHow::CreateNew) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Exists,
            };
            assert!(refused);
        }
        assert!(
            m.tree.links.contains(&Str::lit("/dangling"))
                && !m.tree.files.contains(&Str::lit("/dangling"))
        );
        // ReadWriteCreateNoFollow and ReadNonBlockNoFollow are ELOOP (Invalid) at a link.
        // ReadWriteCreateNoFollow and ReadNonBlockNoFollow are ELOOP (Invalid) at a link.
        for &p in ["/live", "/dangling"].iter() {
            for &how in [
                OpenHow::ReadWriteCreateNoFollow,
                OpenHow::ReadNonBlockNoFollow,
            ]
            .iter()
            {
                let refused: bool = match 'try_5: {
                    let _ = match rt::test::memfs_open_fd(&mut m, p, how) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                };
                assert!(refused);
            }
        }
        assert!(
            m.tree.links.contains(&Str::lit("/dangling"))
                && !m.tree.files.contains(&Str::lit("/dangling"))
        );
        // ReadWriteNoFollow rejects links (ELOOP -> Invalid) and refuses missing paths without creating them.
        // ReadWriteNoFollow rejects links (ELOOP -> Invalid) and refuses missing paths without creating them.
        for &p in ["/live", "/dangling"].iter() {
            let refused: bool = match 'try_7: {
                let _ = match rt::test::memfs_open_fd(&mut m, p, OpenHow::ReadWriteNoFollow) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(refused);
        }
        let miss_rwnf: bool = match 'try_8: {
            let _ = match rt::test::memfs_open_fd(
                &mut m,
                "/missing_rwnf",
                OpenHow::ReadWriteNoFollow,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::NotFound,
        };
        assert!(miss_rwnf && !m.tree.files.contains(&Str::lit("/missing_rwnf")));
        // WriteOnlyNoFollow also rejects links (ELOOP -> Invalid), missing paths, and directories.
        // WriteOnlyNoFollow also rejects links (ELOOP -> Invalid), missing paths, and directories.
        for &p in ["/live", "/dangling"].iter() {
            let refused: bool = match 'try_10: {
                let _ = match rt::test::memfs_open_fd(&mut m, p, OpenHow::WriteOnlyNoFollow) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(refused);
        }
        let miss_wonf: bool = match 'try_11: {
            let _ = match rt::test::memfs_open_fd(
                &mut m,
                "/missing_wonf",
                OpenHow::WriteOnlyNoFollow,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::NotFound,
        };
        assert!(miss_wonf && !m.tree.files.contains(&Str::lit("/missing_wonf")));
        let dir_wonf: bool = match 'try_12: {
            let _ = match rt::test::memfs_open_fd(&mut m, "/dir", OpenHow::WriteOnlyNoFollow) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind == IoKind::IsDir,
        };
        assert!(dir_wonf);
        // Writing over a symlink replaces it with a file without leaving a duplicate symlink entry.
        // Writing over a symlink replaces it with a file without leaving a duplicate symlink entry.
        rt::sim::mem_tree_write(&mut m.tree, "/dangling", &vec![4, 5])?;
        assert!(
            m.tree.files.contains(&Str::lit("/dangling"))
                && !m.tree.links.contains(&Str::lit("/dangling"))
        );
        assert!(rt::sim::mem_tree_stat(&m.tree, "/dangling")?.kind == FileKind::File);
        // Renaming a file over a symlink and a symlink over a file leave single-kind entries.
        // Renaming a file over a symlink and a symlink over a file leave single-kind entries.
        rt::sim::mem_tree_rename(&mut m.tree, "/dangling", "/live")?;
        assert!(
            m.tree.files.contains(&Str::lit("/live")) && !m.tree.links.contains(&Str::lit("/live"))
        );
        rt::sim::mem_tree_symlink(&mut m.tree, "/s2", "/target")?;
        rt::sim::mem_tree_rename(&mut m.tree, "/s2", "/live")?;
        assert!(
            m.tree.links.contains(&Str::lit("/live")) && !m.tree.files.contains(&Str::lit("/live"))
        );
        assert_eq!(&*rt::sim::mem_tree_read_link(&m.tree, "/live")?, "/target");
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_openhow_writeonlynofollow_opens_existing_files_write_only_and_refuses_reads() {
    rt::testing::check(|| {
        assert_eq!(
            rt::sys::open_flags(OpenHow::WriteOnlyNoFollow),
            (rt::os::O_WRONLY | rt::os::o_nofollow())
        );
        {
            let _layer_2 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/wonf.bin", &vec![97, 98, 99, 100, 101, 102])?;
            let fd: Fd = rt::sys::fs::open("/wonf.bin", OpenHow::WriteOnlyNoFollow)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            rt::sys::fs::write_all(fd, &[88, 89])?;
            let mut buf: Bytes = Bytes::new();
            let read_kind: IoKind = match 'try_1: {
                let _ = match rt::sys::fs::read_some(fd, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(read_kind, IoKind::Invalid) && buf.is_empty());
            assert!(rt::sys::fs::read("/wonf.bin")? == vec![88, 89, 99, 100, 101, 102]);
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_clamps_parent_steps_at_the_working_directory() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::MemFs::provide();

            rt::sys::fs::make_dir_all("a/b")?;
            rt::sys::fs::create_dir("/a")?;
            assert!(rt::sys::fs::stat("a")?.inode != rt::sys::fs::stat("/a")?.inode);
            for (path, key) in [
                (Str::lit(".."), Str::lit(".")),
                (Str::lit("./.."), Str::lit(".")),
                (Str::lit("../a"), Str::lit("a")),
                (Str::lit("a/b/../../../a"), Str::lit("a")),
                (Str::lit("/.."), Str::lit("/")),
                (Str::lit("/../a"), Str::lit("/a")),
            ]
            .iter()
            {
                let st = rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(path))?;
                assert!(matches!(st.kind, FileKind::Dir));
                assert_eq!(st.inode, rt::sys::fs::stat(key)?.inode);
            }
            rt::sys::fs::make_dir_all("..")?;
            rt::sys::fs::make_dir_all("..\\..\\shared")?;
            rt::sys::fs::write("shared/config", &vec![1])?;
            let old = rt::sys::fs::stat("shared/config")?;
            rt::sys::fs::write("../shared/config", &vec![2])?;
            assert!(rt::sys::fs::read("../../shared/config")? == vec![2]);
            assert!(rt::sys::fs::stat("shared/config")?.inode != old.inode);
            rt::sys::fs::symlink("../../shared", "a/link")?;
            assert_eq!(&*rt::sys::fs::resolve("../a/link/config")?, "shared/config");
            rt::sys::fs::symlink("/a", "absolute")?;
            assert_eq!(&*rt::sys::fs::resolve("../absolute/../..")?, "/");
            rt::sys::fs::symlink("../../../missing", "a/dangling")?;
            assert_eq!(&*rt::sys::fs::resolve("a/dangling")?, "missing");
            assert!(
                (match 'try_2: {
                    let _ = match rt::sys::fs::resolve("a/dangling/..") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
                })
            );
            assert!(
                (match 'try_3: {
                    let _ = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str("a/dangling")) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
                })
            );
            assert!(
                (match 'try_4: {
                    match rt::sys::fs::make_dir_all("a/dangling/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
                })
            );
            assert!(!rt::sys::fs::exists("missing")?);
        }
        {
            let _layer_8 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("a")?;
            rt::sys::fs::write("a/c", &vec![1])?;
            for &blocked in ["a/b/../c", "../a/b/../c"].iter() {
                assert!(
                    (match 'try_7: {
                        match rt::sys::fs::make_dir_all(blocked) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) =>
                            matches!(kind, IoKind::Exists) && path == "a/c",
                    })
                );
            }
            assert!(matches!(rt::sys::fs::stat("a/b")?.kind, FileKind::Dir));
        }
        {
            let _layer_11 = rt::sys::MemFs::provide();

            rt::sys::fs::write("a", &vec![1])?;
            for &blocked in ["a/b/../c", "../a/b/../c"].iter() {
                assert!(
                    (match 'try_10: {
                        match rt::sys::fs::make_dir_all(blocked) {
                            Ok(v) => v,
                            Err(e) => break 'try_10 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) =>
                            matches!(kind, IoKind::Exists) && path == "a",
                    })
                );
            }
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_normalizes_dot_dot_dot_paths_validates_traversed_dirs_and_rejects_resolve_past_file_or_symlink_loops()
 {
    rt::testing::check(|| {
        {
            let _layer_9 = rt::sys::MemFs::provide();

            rt::sys::fs::make_dir_all("/a/./b/../c")?;
            assert!(rt::sys::fs::exists("/a/b")?);
            assert!(rt::sys::fs::exists("/a/c")?);
            rt::sys::fs::write("/a/c/file", &vec![11, 22])?;
            assert!(rt::sys::fs::read("/a/c/./file")? == vec![11, 22]);
            assert!(rt::sys::fs::read("/a/c/../c/file")? == vec![11, 22]);
            assert!(rt::sys::fs::read("/../../a/c/file")? == vec![11, 22]);
            // Relative dot-prefix normalization matches bare names.
            // Relative dot-prefix normalization matches bare names.
            rt::sys::fs::write("./rel.txt", &vec![3])?;
            assert!(rt::sys::fs::read("rel.txt")? == vec![3]);
            assert!(rt::sys::fs::read("./rel.txt")? == vec![3]);
            // Stepping through missing dir or regular file via '..' fails cleanly.
            // Stepping through missing dir or regular file via '..' fails cleanly.
            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::read("/missing/../a/c/file") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotFound,
                })
            );
            assert!(
                (match 'try_2: {
                    let _ = match rt::sys::fs::read("/a/c/file/../file") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(!rt::sys::fs::exists("/missing/../a/c/file")?);
            assert!(!rt::sys::fs::exists("/a/c/file/../file")?);
            assert!(
                (match 'try_3: {
                    let _ = match rt::sys::fs::read("/a/c/file/") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(
                (match 'try_4: {
                    match rt::sys::fs::write("/a/c/new/", &vec![1]) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(
                (match 'try_5: {
                    let _ = match rt::sys::fs::resolve("/a/c/file/..") {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(
                (match 'try_6: {
                    let _ = match rt::sys::fs::resolve("/a/c/file/.") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(
                (match 'try_7: {
                    let _ = match rt::sys::fs::resolve("/a/c/file/") {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(
                (match 'try_8: {
                    let _ = match rt::sys::fs::read("") {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotFound,
                })
            );
        }
        // Symlink loop triggers ELOOP and symlink-to-file with trailing slash triggers NotDir.
        // Symlink loop triggers ELOOP and symlink-to-file with trailing slash triggers NotDir.
        let mut raw: rt::made::types::MemFs = rt::made::types::MemFs::new();
        rt::made::types::MemFs::write(&mut raw, "/f", &vec![1])?;
        rt::made::types::MemFs::symlink(&mut raw, "/loop_a", "/loop_b")?;
        rt::made::types::MemFs::symlink(&mut raw, "/loop_b", "/loop_a")?;
        rt::made::types::MemFs::symlink(&mut raw, "/to_f_slash", "/f/")?;
        let loop_r: Result<bool, IoError> = match 'try_10: {
            let _ = match rt::made::types::MemFs::resolve(&raw, "/loop_a") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(Ok(false))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        let loop_ok: bool = match loop_r {
            Ok(..) => false,
            Err(error) => match error {
                IoError {
                    kind: IoKind::Other(code),
                    ..
                } => code == libc::ELOOP,
                _ => false,
            },
        };
        assert!(loop_ok);
        assert!(
            (match 'try_11: {
                let _ = match rt::made::types::MemFs::resolve(&raw, "/to_f_slash") {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotDir,
            })
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_supports_directory_renames_and_pins_open_fds_across_unlink_rename_and_atomic_overwrite() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sys::MemFs::provide();

            rt::sys::fs::make_dir_all("/src/sub")?;
            rt::sys::fs::write("/src/sub/k", &vec![1, 2, 3])?;
            rt::sys::fs::create_dir("/empty_dst")?;
            rt::sys::fs::make_dir_all("/full_dst")?;
            rt::sys::fs::write("/full_dst/x", &vec![9])?;
            rt::sys::fs::write("/file_dst", &vec![8])?;
            assert!(
                (match 'try_1: {
                    match rt::sys::fs::rename("/", "/x") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                })
            );
            assert!(
                (match 'try_2: {
                    match rt::sys::fs::rename("/src", "/src/sub/in") {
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
                    match rt::sys::fs::rename("/src", "/file_dst") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir,
                })
            );
            assert!(
                (match 'try_4: {
                    match rt::sys::fs::rename("/src", "/full_dst") {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotEmpty,
                })
            );
            rt::sys::fs::rename("/src", "/src")?;
            rt::sys::fs::rename("/src", "/empty_dst")?;
            assert!(
                !rt::sys::fs::exists("/src")?
                    && rt::sys::fs::read("/empty_dst/sub/k")? == vec![1, 2, 3]
            );
            // Open FD survives unlink, rename, and atomic write replacement without seeing new file bytes.
            // Open FD survives unlink, rename, and atomic write replacement without seeing new file bytes.
            let fd: Fd = rt::sys::fs::open("/empty_dst/sub/k", OpenHow::Read)?;
            let mut out: Bytes = Bytes::new();
            let ok: bool = match 'try_5: {
                match rt::sys::fs::remove("/empty_dst/sub/k") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match rt::sys::fs::write("/empty_dst/sub/k", &vec![99, 98, 97, 96]) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                let sz: u64 = match rt::sys::fs::size(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                let n: u64 = match rt::sys::fs::read_at(fd, 0, 10, &mut out) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(sz == 3 && n == 3 && out[0] == 1 && out[2] == 3)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            rt::sys::fs::close(fd)?;
            assert!(ok);
            assert!(rt::sys::fs::read("/empty_dst/sub/k")? == vec![99, 98, 97, 96]);
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_satisfies_the_shared_fs_write_atomic_contract() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::test::verify_write_atomic_contract("")?;
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_stat_follows_a_trailing_slash_through_a_symlink_to_its_target_kind() {
    rt::testing::check(|| {
        let mut m: rt::made::types::MemFs = rt::made::types::MemFs::new();
        rt::made::types::MemFs::create_dir(&mut m, "/real_dir")?;
        rt::made::types::MemFs::write(&mut m, "/real_file", &vec![7])?;
        rt::made::types::MemFs::symlink(&mut m, "/link_dir", "/real_dir")?;
        rt::made::types::MemFs::symlink(&mut m, "/link_file", "/real_file")?;
        assert!(rt::made::types::MemFs::stat(&m, "/link_dir")?.kind == FileKind::Symlink);
        assert!(rt::made::types::MemFs::stat(&m, "/link_dir/")?.kind == FileKind::Dir);
        assert!(rt::made::types::MemFs::stat(&m, "/link_file")?.kind == FileKind::Symlink);
        assert!(
            (match 'try_1: {
                let _ = match rt::made::types::MemFs::stat(&m, "/link_file/") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotDir,
            })
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_stat_answers_kind_length_and_stable_inode_across_files_dirs_symlinks_and_trailing_slashes()
{
    rt::testing::check(|| {
        let mut m: rt::made::types::MemFs = rt::made::types::MemFs::new();
        rt::made::types::MemFs::write(&mut m, "/plain", &vec![1, 2, 3, 4, 5])?;
        rt::made::types::MemFs::create_dir(&mut m, "/dir")?;
        rt::made::types::MemFs::symlink(&mut m, "/link_file", "/plain")?;
        rt::made::types::MemFs::symlink(&mut m, "/link_dir", "/dir")?;
        rt::made::types::MemFs::symlink(&mut m, "/dangling", "/nope")?;
        assert!(matches!(
            rt::made::types::MemFs::stat(&m, "/")?.kind,
            FileKind::Dir
        ));
        assert!(
            matches!(
                rt::made::types::MemFs::stat(&m, "/dangling")?.kind,
                FileKind::Symlink
            ) && rt::made::types::MemFs::stat(&m, "/dangling")?.len == "/nope".len() as u64
        );
        assert!(
            matches!(
                rt::made::types::MemFs::stat(&m, "/plain")?.kind,
                FileKind::File
            ) && rt::made::types::MemFs::stat(&m, "/plain")?.len == 5
        );
        assert!(
            matches!(
                rt::made::types::MemFs::stat(&m, "/dir")?.kind,
                FileKind::Dir
            ) && rt::made::types::MemFs::stat(&m, "/dir")?.len == 0
        );
        let link_st: Stat = rt::made::types::MemFs::stat(&m, "/link_file")?;
        assert!(matches!(link_st.kind, FileKind::Symlink) && link_st.len == "/plain".len() as u64);
        assert!(matches!(
            rt::made::types::MemFs::stat(&m, "/link_dir")?.kind,
            FileKind::Symlink
        ));
        assert!(matches!(
            rt::made::types::MemFs::stat(&m, "/link_dir/")?.kind,
            FileKind::Dir
        ));
        assert!(
            (match 'try_1: {
                let _ = match rt::made::types::MemFs::stat(&m, "/missing") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
            })
        );
        // The layer binds virtual inodes and resolves trailing-slash stat once.
        // The layer binds virtual inodes and resolves trailing-slash stat once.
        let MemFs { tree } = m;
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree,
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        let file1: Stat = rt::test::memfs_locked_stat(fs, "/plain")?;
        let file2: Stat = rt::test::memfs_locked_stat(fs, "/./plain")?;
        let dir1: Stat = rt::test::memfs_locked_stat(fs, "/dir")?;
        let dir2: Stat = rt::test::memfs_locked_stat(fs, "/dir/")?;
        let link1: Stat = rt::test::memfs_locked_stat(fs, "/link_file")?;
        let link2: Stat = rt::test::memfs_locked_stat(fs, "/link_dir/")?;
        assert!(matches!(file1.kind, FileKind::File) && file1.len == 5 && file1.inode != 0);
        assert!(file2.inode == file1.inode && file2.len == 5);
        assert!(
            matches!(dir1.kind, FileKind::Dir)
                && dir1.len == 0
                && dir1.inode != 0
                && dir1.inode != file1.inode
        );
        assert_eq!(dir2.inode, dir1.inode);
        assert!(
            matches!(link1.kind, FileKind::Symlink)
                && link1.len == "/plain".len() as u64
                && link1.inode != 0
                && link1.inode != file1.inode
        );
        assert!(matches!(link2.kind, FileKind::Dir) && link2.len == 0 && link2.inode == dir1.inode);
        assert!(
            (match 'try_2: {
                let _ = match rt::test::memfs_locked_stat(fs, "/missing") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
            })
        );
        assert!(
            (match 'try_3: {
                let _ = match rt::test::memfs_locked_stat(fs, "/plain/") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::NotDir),
            })
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn p1_5_memfs_write_all_preserves_tail_on_readwrite_partial_overwrite_and_tracks_renamed_open_fds()
{
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::MemFs::provide();

            let orig: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
            rt::sys::fs::write("/rw.bin", &orig)?;
            let fd: Fd = rt::sys::fs::open("/rw.bin", OpenHow::ReadWrite)?;
            let w1_ok: bool = match 'try_1: {
                match rt::sys::fs::write_all(fd, &[99, 98, 97]) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            rt::sys::fs::close(fd)?;
            assert!(w1_ok);
            let after: Vec<u8> = rt::sys::fs::read("/rw.bin")?;
            assert_eq!(after.len() as u64, 10);
            assert!(after[0] == 99 && after[1] == 98 && after[2] == 97);
            assert!(after[3] == 3 && after[9] == 9);
            // Open FD renamed before write_all updates the renamed live path via inode id.
            // Open FD renamed before write_all updates the renamed live path via inode id.
            rt::sys::fs::write("/before.bin", &vec![1, 2, 3, 4])?;
            let rfd: Fd = rt::sys::fs::open("/before.bin", OpenHow::ReadWrite)?;
            let w2_ok: bool = match 'try_2: {
                match rt::sys::fs::rename("/before.bin", "/after.bin") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                match rt::sys::fs::write_all(rfd, &[77, 88]) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            rt::sys::fs::close(rfd)?;
            assert!(w2_ok);
            assert!(!rt::sys::fs::exists("/before.bin")?);
            let renamed: Vec<u8> = rt::sys::fs::read("/after.bin")?;
            assert!(
                renamed.len() == 4
                    && renamed[0] == 77
                    && renamed[1] == 88
                    && renamed[2] == 3
                    && renamed[3] == 4
            );
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn p1_2_memfs_fs_write_atomic_stays_pure_and_vm_runnable_without_host_caps() {
    fn run(seed: u64) -> TestResult {
        let b: u8 = (seed & 0xFF) as u8;
        {
            let _layer_2 = rt::sys::MemFs::provide();

            assert!(rt::sys::fs::temp_seed("one") == (0, 0));
            rt::sys::fs::make_dir_all("/p")?;
            rt::sys::fs::write_atomic("/p/one", &[b, 1])?;
            assert!(rt::sys::fs::read("/p/one")? == vec![b, 1]);
            {
                let _layer_1 = rt::RealisticStatMemFs::provide();

                rt::sys::fs::write_atomic("/p/two", &[b, 2])?;
                assert!(rt::sys::fs::read("/p/two")? == vec![b, 2]);
            }
            assert_eq!(rt::sys::fs::list("/p")?.len() as u64, 2);
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn p1_2_std_sys_fs_empty_fs_write_atomic_stays_non_hosteffectful_under_blood_sim_engine_auto() {
    fn run(seed: u64) -> TestResult {
        let b: u8 = (seed & 0xFF) as u8;
        {
            let _layer_2 = rt::sys::fs::Empty::provide();

            assert!(rt::sys::fs::temp_seed("x") == (0, 0));
            let denied: bool = match 'try_1: {
                match rt::sys::fs::write_atomic("/x", &[b]) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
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
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_sync_is_a_quiet_flush_and_truncate_resizes_the_open_file_by_descriptor() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/db")?;
        rt::sys::fs::write("/db/data", &vec![1, 2, 3, 4])?;
        let fd: Fd = rt::sys::fs::open("/db/data", OpenHow::ReadWrite)?;
        let ok: bool = match 'try_1: {
            match rt::sys::fs::sync(fd, SyncMode::Ordered) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::sync(fd, SyncMode::Stable) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(
                match rt::sys::fs::size(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                4
            );
            match rt::sys::fs::truncate(fd, 2) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match rt::sys::fs::size(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 2
                    && (match rt::sys::fs::read("/db/data") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == vec![1, 2]
            );
            match rt::sys::fs::truncate(fd, 5) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match rt::sys::fs::read("/db/data") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == vec![1, 2, 0, 0, 0]
            );
            match rt::sys::fs::truncate(fd, 5) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(
                match rt::sys::fs::size(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                5
            );
            match rt::sys::fs::truncate(fd, 0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok((match rt::sys::fs::size(fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == 0
                && (match rt::sys::fs::read("/db/data") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                })
                .is_empty())
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        rt::sys::fs::close(fd)?;
        assert!(ok);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_lock_tracks_shared_and_exclusive_holders_per_inode_and_releases_on_close() {
    rt::testing::check(|| {
        let mut m: MemFsBox = MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        };
        rt::sim::mem_tree_write(&mut m.tree, "/lockf", &vec![0])?;
        let a: i32 = rt::test::memfs_open_fd(&mut m, "/lockf", OpenHow::ReadWrite)?;
        let b: i32 = rt::test::memfs_open_fd(&mut m, "/lockf", OpenHow::Read)?;
        let c: i32 = rt::test::memfs_open_fd(&mut m, "/lockf", OpenHow::ReadWrite)?;
        // Two shared holders coexist; an exclusive ask beside them is refused as EAGAIN.
        // Two shared holders coexist; an exclusive ask beside them is refused as EAGAIN.
        assert_eq!(rt::test::memfs_lock_code(&mut m, a, FlockMode::Shared), 0);
        assert_eq!(rt::test::memfs_lock_code(&mut m, b, FlockMode::Shared), 0);
        assert_eq!(
            rt::test::memfs_lock_code(&mut m, c, FlockMode::ExclusiveNonBlocking),
            libc::EAGAIN
        );
        // Releasing both shared asks lets the exclusive one in; a second exclusive is refused.
        // Releasing both shared asks lets the exclusive one in; a second exclusive is refused.
        assert_eq!(rt::test::memfs_lock_code(&mut m, a, FlockMode::Unlock), 0);
        assert_eq!(rt::test::memfs_lock_code(&mut m, b, FlockMode::Unlock), 0);
        assert_eq!(
            rt::test::memfs_lock_code(&mut m, c, FlockMode::ExclusiveNonBlocking),
            0
        );
        assert_eq!(
            rt::test::memfs_lock_code(&mut m, a, FlockMode::ExclusiveNonBlocking),
            libc::EAGAIN
        );
        // Closing the exclusive holder frees the inode for the next asker.
        // Closing the exclusive holder frees the inode for the next asker.
        set_at(&mut m.fds, rt::test::memfs_slot(c), None).unwrap_or_else(|_| ());
        assert_eq!(
            rt::test::memfs_lock_code(&mut m, a, FlockMode::ExclusiveNonBlocking),
            0
        );
        assert_eq!(rt::test::memfs_lock_code(&mut m, a, FlockMode::Unlock), 0);
        // Unlock on a descriptor that never took a lock is quiet.
        // Unlock on a descriptor that never took a lock is quiet.
        assert_eq!(rt::test::memfs_lock_code(&mut m, b, FlockMode::Unlock), 0);
        // A closed descriptor is Invalid and names the file it held.
        // A closed descriptor is Invalid and names the file it held.
        let closed_ok: bool = match 'try_1: {
            match rt::test::memfs_lock(&mut m, c, FlockMode::Shared) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/lockf",
        };
        assert!(closed_ok);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_fd_errors_name_the_open_file_s_path_including_closed_read_only_and_directory_descriptors()
{
    rt::testing::check(|| {
        let _layer_14 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/db", &vec![1])?;
        let ro: Fd = rt::sys::fs::open("/db", OpenHow::Read)?;
        let ro_raw: i32 = ro.raw;
        let ro_ok: bool = match 'try_1: {
            match rt::sys::fs::sync(ro, SyncMode::Ordered) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::lock(ro, FlockMode::Shared) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::lock(ro, FlockMode::Unlock) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        assert!(ro_ok);
        assert!(
            (match 'try_2: {
                match rt::sys::fs::truncate(ro, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_3: {
                match rt::sys::fs::write_all(ro, &[2]) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_4: {
                match rt::sys::fs::write_all(ro, b"") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        let mut buf: Bytes = Bytes::new();
        let first: u64 = match rt::sys::fs::read_some(ro, &mut buf) {
            Ok(v) => v,
            Err(IoError { .. }) => 0,
        };
        assert_eq!(first, 1);
        rt::sys::fs::close(ro)?;
        let stale: Fd = rt::os::from_raw(ro_raw);
        assert!(
            (match 'try_5: {
                match rt::sys::fs::sync(stale, SyncMode::Stable) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_6: {
                match rt::sys::fs::truncate(stale, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_7: {
                match rt::sys::fs::lock(stale, FlockMode::Shared) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_8: {
                match rt::sys::fs::write_all(stale, &[3]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_9: {
                match rt::sys::fs::write_all(stale, b"") {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        assert!(
            (match 'try_10: {
                let _ = match rt::sys::fs::read_some(stale, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/db",
            })
        );
        rt::sys::close_quiet(stale);
        rt::sys::fs::create_dir("/dir")?;
        let dfd: Fd = rt::sys::fs::open("/dir", OpenHow::Read)?;
        assert!(
            (match 'try_11: {
                match rt::sys::fs::truncate(dfd, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::IsDir) && path == "/dir",
            })
        );
        assert!(
            (match 'try_12: {
                match rt::sys::fs::write_all(dfd, b"") {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::IsDir) && path == "/dir",
            })
        );
        rt::sys::fs::close(dfd)?;
        let bad: Fd = rt::os::from_raw(-1);
        assert!(
            (match 'try_13: {
                match rt::sys::fs::write_all(bad, b"") {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "",
            })
        );
        rt::sys::close_quiet(bad);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_runs_a_wal_style_append_sync_truncate_and_exclusive_lock_cycle() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/data")?;
        let wal: Fd = rt::sys::fs::open("/data/wal", OpenHow::Append)?;
        let ok: bool = match 'try_1: {
            match rt::sys::fs::lock(wal, FlockMode::Exclusive) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::write_all(wal, &[1, 2, 3]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::sync(wal, SyncMode::Stable) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::write_all(wal, &[4, 5]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::sync(wal, SyncMode::Stable) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match rt::sys::fs::read("/data/wal") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == vec![1, 2, 3, 4, 5]
            );
            match rt::sys::fs::truncate(wal, 3) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sys::fs::sync(wal, SyncMode::Stable) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match rt::sys::fs::read("/data/wal") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == vec![1, 2, 3]
            );
            match rt::sys::fs::lock(wal, FlockMode::Unlock) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        rt::sys::fs::close(wal)?;
        assert!(ok && rt::sys::fs::read("/data/wal")? == vec![1, 2, 3]);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_satisfies_the_shared_fs_copy_contract() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::test::verify_copy_contract("")?;
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_copy_file_with_rejects_live_and_dangling_symlinks_at_either_end_via_memfs_symlink() {
    rt::testing::check(|| {
        let mut m: MemFsBox = MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        };
        rt::sim::mem_tree_write(&mut m.tree, "/real", &vec![1, 2, 3])?;
        rt::sim::mem_tree_symlink(&mut m.tree, "/live_link", "/real")?;
        rt::sim::mem_tree_symlink(&mut m.tree, "/dangling_link", "/missing")?;
        let opts: CopyOptions = CopyOptions {
            overwrite: CopyOverwrite::Replace,
            mode: CopyMode::Preserve,
        };
        // Source is live symlink or dangling symlink -> Invalid naming the link.
        // Source is live symlink or dangling symlink -> Invalid naming the link.
        assert!(
            (match 'try_1: {
                let _ = match rt::test::memfs_copy_in_box(&mut m, "/live_link", "/out", opts) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) =>
                    matches!(kind, IoKind::Invalid) && path == "/live_link",
            })
        );
        assert!(
            (match 'try_2: {
                let _ = match rt::test::memfs_copy_in_box(&mut m, "/dangling_link", "/out", opts) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) =>
                    matches!(kind, IoKind::Invalid) && path == "/dangling_link",
            })
        );
        // Destination is live symlink or dangling symlink -> Invalid naming the link; target untouched.
        // Destination is live symlink or dangling symlink -> Invalid naming the link; target untouched.
        assert!(
            (match 'try_3: {
                let _ = match rt::test::memfs_copy_in_box(&mut m, "/real", "/live_link", opts) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) =>
                    matches!(kind, IoKind::Invalid) && path == "/live_link",
            })
        );
        assert!(
            (match 'try_4: {
                let _ = match rt::test::memfs_copy_in_box(&mut m, "/real", "/dangling_link", opts) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) =>
                    matches!(kind, IoKind::Invalid) && path == "/dangling_link",
            })
        );
        // Real file and links remain intact; nothing created at /out or /missing.
        // Real file and links remain intact; nothing created at /out or /missing.
        assert!(rt::sim::mem_tree_read(&m.tree, "/real")? == vec![1, 2, 3]);
        assert!(
            m.tree.links.contains(&Str::lit("/live_link"))
                && m.tree.links.contains(&Str::lit("/dangling_link"))
        );
        assert!(
            !m.tree.files.contains(&Str::lit("/out"))
                && !m.tree.files.contains(&Str::lit("/missing"))
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_and_simfs_normalize_backslash_separators_to_slash_bit_identically() {
    rt::testing::check(|| {
        let mut fs: rt::made::types::MemFs = rt::made::types::MemFs::new();
        rt::made::types::MemFs::make_dir_all(&mut fs, "\\work\\sub\\deep")?;
        rt::made::types::MemFs::write(&mut fs, "\\work\\sub\\deep\\hello.txt", &vec![104, 105])?;
        assert!(rt::made::types::MemFs::read(&fs, "/work/sub/deep/hello.txt")? == vec![104, 105]);
        assert!(
            rt::made::types::MemFs::read(&fs, "\\work/sub\\deep\\hello.txt")? == vec![104, 105]
        );
        assert!(rt::made::types::MemFs::exists(
            &fs,
            "\\work\\sub\\deep\\hello.txt"
        )?);
        assert!(matches!(
            rt::made::types::MemFs::stat(&fs, "\\work\\sub\\deep\\hello.txt")?.kind,
            FileKind::File
        ));
        assert_eq!(
            &*rt::made::types::MemFs::resolve(&fs, "\\work\\sub\\..\\sub\\deep\\hello.txt")?,
            "/work/sub/deep/hello.txt"
        );
        // Trailing backslash on a regular file rejects with NotDir just like trailing slash.
        // Trailing backslash on a regular file rejects with NotDir just like trailing slash.
        assert!(
            (match 'try_1: {
                let _ = match rt::made::types::MemFs::read(&fs, "\\work\\sub\\deep\\hello.txt\\") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::NotDir),
            })
        );
        // Symlink target with backslashes resolves to canonical slash path.
        // Symlink target with backslashes resolves to canonical slash path.
        rt::made::types::MemFs::symlink(&mut fs, "\\work\\link", "sub\\deep\\hello.txt")?;
        assert_eq!(
            &*rt::made::types::MemFs::resolve(&fs, "\\work\\link")?,
            "/work/sub/deep/hello.txt"
        );
        // Rename and remove_tree work across mixed separators.
        // Rename and remove_tree work across mixed separators.
        rt::made::types::MemFs::rename(
            &mut fs,
            "\\work\\sub\\deep\\hello.txt",
            "/work/sub/deep/moved.txt",
        )?;
        assert!(
            rt::made::types::MemFs::read(&fs, "\\work\\sub\\deep\\moved.txt")? == vec![104, 105]
        );
        rt::made::types::MemFs::remove_tree(&mut fs, "\\work\\sub")?;
        assert!(!rt::made::types::MemFs::exists(&fs, "/work/sub")?);
        // SimFs open/write/read/stat with backslashes matches slash keys.
        // SimFs open/write/read/stat with backslashes matches slash keys.
        let mut sim: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(&mut sim, &SimOp::MakeDirAll(Str::lit("\\sim\\dir")))?;
        let opened: SimOut = rt::sim::sim_fs_run(
            &mut sim,
            &SimOp::Open {
                path: Str::lit("\\sim\\dir\\a.txt"),
                how: OpenHow::Truncate,
            },
        )?;
        let fd: i32 = match opened {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        assert!(fd >= 0);
        let _ = rt::sim::sim_fs_run(
            &mut sim,
            &SimOp::WriteFd {
                fd,
                bytes: vec![65, 66],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut sim, &SimOp::Close(fd))?;
        let r1: SimOut = rt::sim::sim_fs_run(&mut sim, &SimOp::Read(Str::lit("/sim/dir/a.txt")))?;
        let r2: SimOut =
            rt::sim::sim_fs_run(&mut sim, &SimOp::Read(Str::lit("\\sim\\dir\\a.txt")))?;
        assert!(matches!(&r1, SimOut::Bytes(bytes) if *bytes == vec![65, 66]));
        assert!(matches!(&r2, SimOut::Bytes(bytes) if *bytes == vec![65, 66]));
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_write_at_satisfies_the_shared_contract() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        rt::test::verify_write_at_contract("")?;
        rt::sys::fs::make_dir_all("/dir_fd")?;
        let dfd: Fd = rt::sys::fs::open("/dir_fd", OpenHow::Read)?;
        let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
        assert!(
            (match 'try_1: {
                let _ = match rt::sys::fs::write_at(dfd, 0, &[1]) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::IsDir),
            })
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_satisfies_the_shared_fs_byte_range_lock_contract() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::test::verify_range_lock_contract("")?;
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_stat_and_stat_fd_agree_on_a_virtual_inode_and_diverge_when_a_rename_replaces_the_name() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/inode", &vec![9])?;
        let fd: Fd = rt::sys::fs::open("/inode", OpenHow::Read)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let s_path: Stat = rt::sys::fs::stat("/inode")?;
        let s_fd: Stat = rt::sys::fs::stat_fd(fd)?;
        assert!(s_path.inode != 0 && s_path.inode == s_fd.inode);
        rt::sys::fs::write("/other", &vec![7])?;
        rt::sys::fs::rename("/other", "/inode")?;
        let s_new: Stat = rt::sys::fs::stat("/inode")?;
        let s_old: Stat = rt::sys::fs::stat_fd(fd)?;
        assert!(s_old.inode == s_fd.inode && s_new.inode != s_old.inode);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn mounting_a_memory_volume_restores_locks_and_unlinked_open_files_and_isolates_equal_paths() {
    rt::testing::check(|| {
        let a = rt::MemoryVolume::new();
        let mut a_scope = Scoped::new(a, rt::MemoryVolume::close);
        let a = &mut *a_scope;
        let b = rt::MemoryVolume::new();
        let mut b_scope = Scoped::new(b, rt::MemoryVolume::close);
        let b = &mut *b_scope;
        let fd = {
            let _layer_3 = rt::sys::MemFs::provide();

            rt::sys::volume_swap::swap(a);
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    match rt::sys::fs::write("/db", &vec![1, 2, 3]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let opened = match rt::sys::fs::open("/db", OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            match rt::sys::fs::lock(
                                opened,
                                FlockMode::RangeShared { start: 1, len: 1 },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            opened
                        })
                    };

                    match end_2__ {
                        rt::Flow::Value(v) => v,
                        rt::Flow::Return(left_2__) => {
                            if left_2__.is_err() {
                                rt::sys::close_quiet(opened);
                            }
                            break 'defer_1 rt::Flow::Return(left_2__);
                        }
                    }
                })
            };
            rt::sys::volume_swap::swap(a);
            match end_1__ {
                rt::Flow::Value(v) => v,
                rt::Flow::Return(v) => return v,
            }
        };
        let altered = {
            let _layer_7 = rt::sys::MemFs::provide();

            'try_4: {
                {
                    rt::sys::volume_swap::swap(b);
                    let end_5__: rt::Flow<
                        _,
                        std::convert::Infallible,
                        _,
                        std::convert::Infallible,
                    > = 'defer_5: {
                        rt::Flow::Value({
                            assert!(
                                !(match rt::sys::fs::exists("/db") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Fail(e),
                                })
                            );
                            match rt::sys::fs::write("/db", &vec![8]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Fail(e),
                            };
                        })
                    };
                    rt::sys::volume_swap::swap(b);
                    match end_5__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Fail(e) => break 'try_4 Err(e),
                    }
                }
                rt::sys::volume_swap::swap(a);
                let end_6__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_6: {
                    rt::Flow::Value({
                        let rival = match rt::sys::fs::open("/db", OpenHow::ReadWrite) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Fail(e),
                        };
                        let _rival_guard = Scoped::new(rival, rt::sys::close_quiet);
                        assert!(rt::test::fs_contract_eagain(
                            &rt::test::fs_contract_lock_err(
                                rival,
                                FlockMode::RangeExclusive { start: 1, len: 1 }
                            )
                        ));
                        match rt::sys::fs::remove("/db") {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Fail(e),
                        };
                        match rt::sys::fs::write("/db", &vec![4, 5]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Fail(e),
                        }
                        Ok(())
                    })
                };
                rt::sys::volume_swap::swap(a);
                match end_6__ {
                    rt::Flow::Value(v) => v,
                    rt::Flow::Fail(e) => Err(e),
                }
            }
        };
        {
            let _layer_10 = rt::sys::MemFs::provide();

            {
                rt::sys::volume_swap::swap(a);
                let end_8__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_8: {
                    rt::Flow::Value({
                        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                        if let Err(e) = &altered {
                            break 'defer_8 rt::Flow::Return(Err(e.clone().into()));
                        }
                        let mut row = Bytes::new();
                        assert_eq!(
                            match rt::sys::fs::read_at(fd, 1, 2, &mut row) {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 rt::Flow::Return(Err(e.into())),
                            },
                            2
                        );
                        assert!(row.len() == 2 && (&row)[0] == 2 && (&row)[1] == 3);
                        assert_eq!(
                            (match rt::sys::fs::read("/db") {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 rt::Flow::Return(Err(e.into())),
                            })[0],
                            4
                        );
                    })
                };
                rt::sys::volume_swap::swap(a);
                match end_8__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            {
                rt::sys::volume_swap::swap(b);
                let end_9__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_9: {
                    rt::Flow::Value({
                        assert_eq!(
                            (match rt::sys::fs::read("/db") {
                                Ok(v) => v,
                                Err(e) => break 'defer_9 rt::Flow::Return(Err(e.into())),
                            })[0],
                            8
                        );
                    })
                };
                rt::sys::volume_swap::swap(b);
                match end_9__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            assert!(!rt::sys::fs::exists("/db")?);
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_openhow_readnonblock_matches_read_permissions_and_supports_fs_read_regular_bounded() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sys::MemFs::provide();

            rt::sys::fs::make_dir_all("/nb_dir")?;
            rt::sys::fs::write("/nb_dir/f.bin", &vec![10, 20, 30])?;
            // Missing file fails NotFound and does not create an empty entry.
            // Missing file fails NotFound and does not create an empty entry.
            assert!(
                (match 'try_1: {
                    let f: Fd = match rt::sys::fs::open("/nb_dir/missing", OpenHow::ReadNonBlock) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    match rt::sys::fs::close(f) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
                })
            );
            assert!(!rt::sys::fs::exists("/nb_dir/missing")?);
            // Directory opens read-only with ReadNonBlock just like Read.
            // Directory opens read-only with ReadNonBlock just like Read.
            let dfd: Fd = rt::sys::fs::open("/nb_dir", OpenHow::ReadNonBlock)?;
            let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
            assert!(matches!(rt::sys::fs::stat_fd(dfd)?.kind, FileKind::Dir));
            // File descriptor opened with ReadNonBlock reads, allows shared range locks, and refuses writes/truncation/exclusive range locks.
            // File descriptor opened with ReadNonBlock reads, allows shared range locks, and refuses writes/truncation/exclusive range locks.
            let rfd: Fd = rt::sys::fs::open_os(
                &rt::OsPath::from_str("/nb_dir/f.bin"),
                OpenHow::ReadNonBlock,
            )?;
            let _rfd_guard = Scoped::new(rfd, rt::sys::close_quiet);
            let mut buf: Bytes = Bytes::new();
            let n: u64 = rt::sys::fs::read_some(rfd, &mut buf)?;
            assert!(n == 3 && rt::bytes::eq(&buf, &[10, 20, 30]));
            assert!(
                (match 'try_2: {
                    match rt::sys::fs::write_all(rfd, &[1]) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                })
            );
            assert!(
                (match 'try_3: {
                    let _ = match rt::sys::fs::write_at(rfd, 0, &[1]) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError {
                        kind: IoKind::Other(code),
                        ..
                    }) => code == libc::EBADF,
                    Err(IoError { .. }) => false,
                })
            );
            assert!(
                (match 'try_4: {
                    match rt::sys::fs::truncate(rfd, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                })
            );
            rt::sys::fs::lock(rfd, FlockMode::RangeShared { start: 0, len: 2 })?;
            rt::sys::fs::lock(rfd, FlockMode::RangeUnlock { start: 0, len: 2 })?;
            assert!(
                (match 'try_5: {
                    match rt::sys::fs::lock(rfd, FlockMode::RangeExclusive { start: 0, len: 2 }) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError {
                        kind: IoKind::Other(code),
                        ..
                    }) => code == libc::EBADF,
                    Err(IoError { .. }) => false,
                })
            );
            let bounded: Bytes = rt::sys::fs::read_regular_bounded("/nb_dir/f.bin", 3)?;
            assert!(rt::bytes::eq(&bounded, &[10, 20, 30]));
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_descriptor_writes_reach_stat_a_second_descriptor_path_reads_and_mmap_ro_os() {
    rt::testing::check(|| {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        let fd_a: i32 = rt::test::memfs_locked_open(fs, "/a", OpenHow::ReadWriteCreate)?;
        let fd_b: i32 = rt::test::memfs_locked_open(fs, "/b", OpenHow::ReadWriteCreate)?;
        assert_eq!(rt::test::memfs_locked_write_at(fs, fd_a, 0, b"hello")?, 5);
        assert_eq!(rt::test::memfs_locked_write_at(fs, fd_b, 0, b"world!")?, 6);
        // stat answers each inode's written length.
        // stat answers each inode's written length.
        assert_eq!(rt::test::memfs_locked_stat(fs, "/a")?.len, 5);
        assert_eq!(rt::test::memfs_locked_stat(fs, "/b")?.len, 6);
        assert_eq!(rt::test::memfs_locked_stat_follow(fs, "/a")?.len, 5);
        // Opening, writing, and removing a sibling file leaves /a and /b alone.
        // Opening, writing, and removing a sibling file leaves /a and /b alone.
        let fd_j: i32 = rt::test::memfs_locked_open(fs, "/journal", OpenHow::CreateNew)?;
        assert_eq!(rt::test::memfs_locked_write_at(fs, fd_j, 0, b"j")?, 1);
        rt::test::memfs_locked_close(fs, fd_j)?;
        rt::test::memfs_locked_remove(fs, "/journal")?;
        // A second descriptor on /a reads the written bytes.
        // A second descriptor on /a reads the written bytes.
        let fd_a2: i32 = rt::test::memfs_locked_open(fs, "/a", OpenHow::Read)?;
        let mut peek: Bytes = Bytes::new();
        assert_eq!(
            rt::test::memfs_locked_read_at(fs, fd_a2, 0, 16, &mut peek)?,
            5
        );
        assert!(rt::bytes::eq(&peek, b"hello"));
        // Path reads and mmap_ro_os see descriptor writes; an empty write past EOF extends nothing.
        // Path reads and mmap_ro_os see descriptor writes; an empty write past EOF extends nothing.
        assert!(rt::test::memfs_locked_read(fs, "/a")? == vec![104, 101, 108, 108, 111]);
        assert_eq!(rt::test::memfs_locked_write_at(fs, fd_a, 100, b"")?, 0);
        assert_eq!(rt::test::memfs_locked_stat(fs, "/a")?.len, 5);
        assert!(rt::test::memfs_locked_mmap_bytes(fs, "/b")? == vec![119, 111, 114, 108, 100, 33]);
        rt::test::memfs_locked_close(fs, fd_a2)?;
        rt::test::memfs_locked_close(fs, fd_a)?;
        rt::test::memfs_locked_close(fs, fd_b)?;
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_hard_links_share_one_in_place_copy_and_a_large_truncate_releases_its_capacity() {
    rt::testing::check(|| {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        // A write through /a reaches hard link /b at once, and neither path holds a second copy.
        // A write through /a reaches hard link /b at once, and neither path holds a second copy.
        let fd: i32 = rt::test::memfs_locked_open(fs, "/a", OpenHow::ReadWriteCreate)?;
        let half: Vec<u8> = vec![7; 131072];
        assert_eq!(rt::test::memfs_locked_write_at(fs, fd, 0, &half)?, 131072);
        rt::test::memfs_locked_link(fs, "/a", "/b")?;
        assert_eq!(rt::test::memfs_locked_write_at(fs, fd, 131071, &[9])?, 1);
        let via_b: Vec<u8> = rt::test::memfs_locked_read(fs, "/b")?;
        assert!(via_b.len() == 131072 && via_b[0] == 7 && via_b[131071] == 9);
        let id: u64 = rt::test::memfs_locked_stat(fs, "/b")?.inode;
        assert_eq!(rt::test::memfs_locked_stat(fs, "/a")?.inode, id);
        let mut tree_empty: bool = false;
        (|m: &mut MemFsBox| -> () {
            let a_empty: bool = match m.tree.files.get_view_str("/a") {
                Some(value) => value.is_empty(),
                None => false,
            };
            let b_empty: bool = match m.tree.files.get_view_str("/b") {
                Some(value) => value.is_empty(),
                None => false,
            };
            tree_empty = a_empty && b_empty;
        })(&mut *fs.lock());
        assert!(tree_empty);
        // Copying one hard link over the other is a self-copy.
        // Copying one hard link over the other is a self-copy.
        assert!(
            (match 'try_1: {
                let _ = match rt::test::memfs_locked_copy_file(
                    fs,
                    "/a",
                    "/b",
                    CopyOptions {
                        overwrite: CopyOverwrite::Replace,
                        mode: CopyMode::Preserve,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/b",
            })
        );
        // Growing to 256 KiB and truncating to zero leaves at most 64 KiB reserved.
        // Growing to 256 KiB and truncating to zero leaves at most 64 KiB reserved.
        assert_eq!(
            rt::test::memfs_locked_write_at(fs, fd, 131072, &half)?,
            131072
        );
        rt::test::memfs_locked_truncate(fs, fd, 0)?;
        assert_eq!(rt::test::memfs_locked_stat(fs, "/b")?.len, 0);
        let mut cap: u64 = 18446744073709551615;
        (|m: &mut MemFsBox| {
            if let Some(value) = m.files_by_id.get_view(&id) {
                cap = value.capacity() as u64;
            }
        })(&mut *fs.lock());
        assert!(cap <= 65536);
        rt::test::memfs_locked_close(fs, fd)?;
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_dirty_inodes_stay_coherent_across_unlink_rename_dir_rename_copy_truncate_write_link_and_volume_swap()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            // 1. Unlinked open fd keeps its dirty bytes; recreating the same path yields a fresh empty inode.
            // 1. Unlinked open fd keeps its dirty bytes; recreating the same path yields a fresh empty inode.
            {
                let fd1: Fd = rt::sys::fs::open("/u", OpenHow::ReadWriteCreate)?;
                let _fd1_guard = Scoped::new(fd1, rt::sys::close_quiet);
                let ino1: u64 = rt::sys::fs::stat("/u")?.inode;
                assert_eq!(rt::sys::fs::write_at(fd1, 0, b"pinned")?, 6);
                rt::sys::fs::remove("/u")?;
                assert!(!rt::sys::fs::exists("/u")?);
                let mut unlinked: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd1, 0, 16, &mut unlinked)?, 6);
                assert!(rt::bytes::eq(&unlinked, b"pinned"));
                let fresh: Fd = rt::sys::fs::open("/u", OpenHow::CreateNew)?;
                let _fresh_guard = Scoped::new(fresh, rt::sys::close_quiet);
                assert!(rt::sys::fs::stat("/u")?.inode != ino1);
                assert_eq!(rt::sys::fs::stat("/u")?.len, 0);
                assert_eq!(rt::sys::fs::read("/u")?.len() as u64, 0);
                assert_eq!(rt::sys::fs::write_at(fd1, 6, b"!")?, 1);
                assert_eq!(rt::sys::fs::read("/u")?.len() as u64, 0);
            }
            // 2. Rename of a dirty file preserves contents and subsequent writes to the open fd;
            //    overwriting another dirty file keeps the overwritten target pinned on its open fd.
            // 2. Rename of a dirty file preserves contents and subsequent writes to the open fd;
            //    overwriting another dirty file keeps the overwritten target pinned on its open fd.
            {
                let src_fd: Fd = rt::sys::fs::open("/r1", OpenHow::ReadWriteCreate)?;
                let _src_fd_guard = Scoped::new(src_fd, rt::sys::close_quiet);
                let dst_fd: Fd = rt::sys::fs::open("/r2", OpenHow::ReadWriteCreate)?;
                let _dst_fd_guard = Scoped::new(dst_fd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::write_at(src_fd, 0, b"alpha")?, 5);
                assert_eq!(rt::sys::fs::write_at(dst_fd, 0, b"old-dst")?, 7);
                rt::sys::fs::rename("/r1", "/r2")?;
                assert!(!rt::sys::fs::exists("/r1")?);
                assert_eq!(rt::sys::fs::stat("/r2")?.len, 5);
                assert_eq!(&*rt::sys::fs::read_text("/r2")?, "alpha");
                assert_eq!(rt::sys::fs::write_at(src_fd, 5, b"-beta")?, 5);
                assert_eq!(rt::sys::fs::stat("/r2")?.len, 10);
                assert_eq!(&*rt::sys::fs::read_text("/r2")?, "alpha-beta");
                let mut old_dst: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(dst_fd, 0, 16, &mut old_dst)?, 7);
                assert!(rt::bytes::eq(&old_dst, b"old-dst"));
            }
            // 3. Directory rename preserves dirty descendants and tracks further writes.
            // 3. Directory rename preserves dirty descendants and tracks further writes.
            {
                rt::sys::fs::create_dir("/d1")?;
                let dfd: Fd = rt::sys::fs::open("/d1/item", OpenHow::ReadWriteCreate)?;
                let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::write_at(dfd, 0, b"one")?, 3);
                rt::sys::fs::rename("/d1", "/d2")?;
                assert_eq!(rt::sys::fs::stat("/d2/item")?.len, 3);
                assert_eq!(&*rt::sys::fs::read_text("/d2/item")?, "one");
                assert_eq!(rt::sys::fs::write_at(dfd, 3, b"-two")?, 4);
                assert_eq!(&*rt::sys::fs::read_text("/d2/item")?, "one-two");
                rt::sys::fs::remove_tree("/d2")?;
                assert!(!rt::sys::fs::exists("/d2")?);
                let mut after_rt: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(dfd, 0, 16, &mut after_rt)?, 7);
                assert!(rt::bytes::eq(&after_rt, b"one-two"));
            }
            // 4. copy_file reads dirty source and replaces dirty target without disturbing old target fd.
            // 4. copy_file reads dirty source and replaces dirty target without disturbing old target fd.
            {
                let c_src: Fd = rt::sys::fs::open("/csrc", OpenHow::ReadWriteCreate)?;
                let _c_src_guard = Scoped::new(c_src, rt::sys::close_quiet);
                let c_dst: Fd = rt::sys::fs::open("/cdst", OpenHow::ReadWriteCreate)?;
                let _c_dst_guard = Scoped::new(c_dst, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::write_at(c_src, 0, b"copied")?, 6);
                assert_eq!(rt::sys::fs::write_at(c_dst, 0, b"stale")?, 5);
                assert_eq!(rt::sys::fs::copy_file("/csrc", "/cdst")?, 6);
                assert_eq!(&*rt::sys::fs::read_text("/cdst")?, "copied");
                let mut old_cdst: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(c_dst, 0, 16, &mut old_cdst)?, 5);
                assert!(rt::bytes::eq(&old_cdst, b"stale"));
            }
            // 5. OpenHow.Truncate empties a dirty file and hard-link siblings.
            // 5. OpenHow.Truncate empties a dirty file and hard-link siblings.
            {
                let tfd: Fd = rt::sys::fs::open("/tr", OpenHow::ReadWriteCreate)?;
                let _tfd_guard = Scoped::new(tfd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::write_at(tfd, 0, b"abcdef")?, 6);
                rt::sys::fs::link_os(
                    &rt::OsPath::from_str("/tr"),
                    &rt::OsPath::from_str("/tr_hl"),
                )?;
                assert_eq!(&*rt::sys::fs::read_text("/tr_hl")?, "abcdef");
                assert_eq!(rt::sys::fs::write_at(tfd, 0, b"XYZ")?, 3);
                assert_eq!(&*rt::sys::fs::read_text("/tr_hl")?, "XYZdef");
                let tr2: Fd = rt::sys::fs::open("/tr", OpenHow::Truncate)?;
                let _tr2_guard = Scoped::new(tr2, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::stat("/tr")?.len, 0);
                assert_eq!(rt::sys::fs::stat("/tr_hl")?.len, 0);
                assert_eq!(rt::sys::fs::size(tfd)?, 0);
                assert_eq!(rt::sys::fs::read("/tr")?.len() as u64, 0);
                assert_eq!(rt::sys::fs::read("/tr_hl")?.len() as u64, 0);
            }
            // 6. Fs.write replaces path with a fresh inode while keeping open fd on old dirty bytes.
            // 6. Fs.write replaces path with a fresh inode while keeping open fd on old dirty bytes.
            {
                let wfd: Fd = rt::sys::fs::open("/wr", OpenHow::ReadWriteCreate)?;
                let _wfd_guard = Scoped::new(wfd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::write_at(wfd, 0, b"dirty-old")?, 9);
                let mapped: ReadMap = rt::sys::fs::mmap_ro_fd(wfd)?;
                let mapped_ok: bool = rt::bytes::eq(mapped.view_of(), b"dirty-old");
                rt::ReadMap::close(mapped)?;
                assert!(mapped_ok);
                rt::sys::fs::write("/wr", &vec![102, 114, 101, 115, 104])?;
                assert_eq!(&*rt::sys::fs::read_text("/wr")?, "fresh");
                let mut old_wr: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(wfd, 0, 16, &mut old_wr)?, 9);
                assert!(rt::bytes::eq(&old_wr, b"dirty-old"));
            }
        }
        // 7. Dirty state travels cleanly with VolumeSwap.swap.
        // 7. Dirty state travels cleanly with VolumeSwap.swap.
        let v = rt::MemoryVolume::new();
        let mut v_scope = Scoped::new(v, rt::MemoryVolume::close);
        let v = &mut *v_scope;
        {
            let _layer_3 = rt::sys::MemFs::provide();

            rt::sys::volume_swap::swap(v);
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    let fd: Fd = match rt::sys::fs::open("/vol", OpenHow::ReadWriteCreate) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                    assert_eq!(
                        match rt::sys::fs::write_at(fd, 0, b"persisted") {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        },
                        9
                    );
                })
            };
            rt::sys::volume_swap::swap(v);
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_5 = rt::sys::MemFs::provide();

            rt::sys::volume_swap::swap(v);
            let end_4__ = 'defer_4: {
                assert_eq!(
                    (match rt::sys::fs::stat("/vol") {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    })
                    .len,
                    9
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text("/vol") {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    }),
                    "persisted"
                );
                Ok(())
            };
            rt::sys::volume_swap::swap(v);
            end_4__
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_rename_of_an_untracked_raw_tree_file_over_a_dirty_inode_clears_the_stale_inode_binding() {
    rt::testing::check(|| {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        let fd: i32 = rt::test::memfs_locked_open(fs, "/dst", OpenHow::ReadWriteCreate)?;
        assert_eq!(
            rt::test::memfs_locked_write_at(fs, fd, 0, b"dirty-target")?,
            12
        );
        (|m: &mut MemFsBox| -> () {
            let _ = rt::sim::mem_tree_write(&mut m.tree, "/raw_src", &vec![7, 8]);
        })(&mut *fs.lock());
        rt::test::memfs_locked_rename(fs, "/raw_src", "/dst")?;
        assert_eq!(rt::test::memfs_locked_stat(fs, "/dst")?.len, 2);
        assert!(rt::test::memfs_locked_read(fs, "/dst")? == vec![7, 8]);
        let mut old: Bytes = Bytes::new();
        assert_eq!(rt::test::memfs_locked_read_at(fs, fd, 0, 32, &mut old)?, 12);
        assert!(rt::bytes::eq(&old, b"dirty-target"));
        rt::test::memfs_locked_close(fs, fd)?;
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_in_place_write_at_write_all_and_truncate_handle_sparse_holes_overlaps_errors_and_1_mib_sequential_pages()
 {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::MemFs::provide();

            let fd: Fd = rt::sys::fs::open("/p", OpenHow::ReadWriteCreate)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            // Append, straddling EOF overlap, in-place overwrite, and sparse hole.
            // Append, straddling EOF overlap, in-place overwrite, and sparse hole.
            assert_eq!(rt::sys::fs::write_at(fd, 0, b"abcd")?, 4);
            assert_eq!(rt::sys::fs::write_at(fd, 2, b"CDEF")?, 4);
            assert!(rt::sys::fs::read("/p")? == vec![97, 98, 67, 68, 69, 70]);
            assert_eq!(rt::sys::fs::write_at(fd, 1, b"BB")?, 2);
            assert!(rt::sys::fs::read("/p")? == vec![97, 66, 66, 68, 69, 70]);
            assert_eq!(rt::sys::fs::write_at(fd, 10, b"ZZ")?, 2);
            assert_eq!(rt::sys::fs::stat("/p")?.len, 12);
            assert!(rt::sys::fs::read("/p")? == vec![97, 66, 66, 68, 69, 70, 0, 0, 0, 0, 90, 90]);
            // Rejected write_at and truncate leave existing inode and bytes untouched.
            // Rejected write_at and truncate leave existing inode and bytes untouched.
            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::write_at(fd, rt::sys::MAX_FILE_LEN, b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                })
            );
            assert!(
                (match 'try_2: {
                    match rt::sys::fs::truncate(fd, rt::sys::MAX_FILE_LEN + 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                })
            );
            assert_eq!(rt::sys::fs::stat("/p")?.len, 12);
            // Truncate shrink, zero-fill grow past 4 KiB cache class, then write_at.
            // Truncate shrink, zero-fill grow past 4 KiB cache class, then write_at.
            rt::sys::fs::truncate(fd, 3)?;
            assert_eq!(rt::sys::fs::stat("/p")?.len, 3);
            rt::sys::fs::truncate(fd, 5000)?;
            assert_eq!(rt::sys::fs::stat("/p")?.len, 5000);
            assert_eq!(rt::sys::fs::write_at(fd, 4999, &[0xEE])?, 1);
            let grown: Vec<u8> = rt::sys::fs::read("/p")?;
            assert!(grown.len() == 5000 && grown[0] == b'a' && grown[2] == b'B');
            assert!(grown[3] == 0 && grown[4096] == 0 && grown[4998] == 0 && grown[4999] == 0xEE);
            // Multi-chunk 1 MiB sequential write_at (256 x 4 KiB pages) interleaved with stat.
            // Multi-chunk 1 MiB sequential write_at (256 x 4 KiB pages) interleaved with stat.
            rt::sys::fs::truncate(fd, 0)?;
            let mut page: Vec<u8> = vec![0x55; 4096];
            for i in 0u64..256 {
                let tag: u8 = (i & 255) as u8;
                set_at(&mut page, 0, tag).unwrap_or_else(|_| ());
                set_at(&mut page, 4095, tag ^ 0xA5).unwrap_or_else(|_| ());
                assert_eq!(rt::sys::fs::write_at(fd, i * 4096, &page)?, 4096);
                assert_eq!(rt::sys::fs::stat("/p")?.len, (i + 1) * 4096);
            }
            let all: Vec<u8> = rt::sys::fs::read("/p")?;
            assert_eq!(all.len() as u64, 256 * 4096);
            for i in 0u64..256 {
                let tag: u8 = (i & 255) as u8;
                assert!(
                    all[(i * 4096) as usize] == tag
                        && all[(i * 4096 + 100) as usize] == 0x55
                        && all[(i * 4096 + 4095) as usize] == (tag ^ 0xA5)
                );
            }
            // write_all append, empty write, and read_some direct copy.
            // write_all append, empty write, and read_some direct copy.
            {
                let afd: Fd = rt::sys::fs::open("/app", OpenHow::Append)?;
                let _afd_guard = Scoped::new(afd, rt::sys::close_quiet);
                rt::sys::fs::write_all(afd, b"")?;
                rt::sys::fs::write_all(afd, b"hi")?;
                rt::sys::fs::write_all(afd, b"-there")?;
                assert_eq!(rt::sys::fs::stat("/app")?.len, 8);
            }
            {
                let rfd: Fd = rt::sys::fs::open("/app", OpenHow::Read)?;
                let _rfd_guard = Scoped::new(rfd, rt::sys::close_quiet);
                let mut out: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_some(rfd, &mut out)?, 8);
                assert_eq!(rt::sys::fs::read_some(rfd, &mut out)?, 0);
                assert!(rt::bytes::eq(&out, b"hi-there"));
                Ok(())
            }
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_rename_across_same_inode_regular_hard_links_is_a_no_op() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::MemFs::provide();

            let fd: Fd = rt::sys::fs::open("/a", OpenHow::ReadWriteCreate)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert_eq!(rt::sys::fs::write_at(fd, 0, b"hello")?, 5);
            rt::sys::fs::link_os(&rt::OsPath::from_str("/a"), &rt::OsPath::from_str("/b"))?;
            let ino: u64 = rt::sys::fs::stat("/a")?.inode;
            assert!(ino != 0 && rt::sys::fs::stat("/b")?.inode == ino);
            rt::sys::fs::rename("/a", "/b")?;
            rt::sys::fs::rename_os(&rt::OsPath::from_str("/b"), &rt::OsPath::from_str("/a"))?;
            assert!(rt::sys::fs::exists("/a")? && rt::sys::fs::exists("/b")?);
            assert!(rt::sys::fs::stat("/a")?.inode == ino && rt::sys::fs::stat("/b")?.inode == ino);
            assert!(
                rt::sys::fs::read_text("/a")? == "hello"
                    && rt::sys::fs::read_text("/b")? == "hello"
            );
            // Subsequent write through /a stays visible through /b.
            // Subsequent write through /a stays visible through /b.
            assert_eq!(rt::sys::fs::write_at(fd, 5, b"-world")?, 6);
            assert!(
                rt::sys::fs::read_text("/a")? == "hello-world"
                    && rt::sys::fs::read_text("/b")? == "hello-world"
            );
            // Trailing slashes still fail NotDir; self-rename remains a no-op.
            // Trailing slashes still fail NotDir; self-rename remains a no-op.
            assert!(
                (match 'try_1: {
                    match rt::sys::fs::rename("/a", "/b/") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotDir),
                })
            );
            assert!(
                (match 'try_2: {
                    match rt::sys::fs::rename("/a/", "/b") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotDir),
                })
            );
            rt::sys::fs::rename("/a", "/a")?;
            assert!(
                (match 'try_3: {
                    match rt::sys::fs::rename("/a", "/a/") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::NotDir),
                })
            );
            // Renaming to a missing name still moves the link and keeps its inode.
            // Renaming to a missing name still moves the link and keeps its inode.
            rt::sys::fs::rename("/b", "/c")?;
            assert!(!rt::sys::fs::exists("/b")? && rt::sys::fs::exists("/c")?);
            assert!(
                rt::sys::fs::stat("/c")?.inode == ino
                    && rt::sys::fs::read_text("/c")? == "hello-world"
            );
            // Whole-file write replaces /c with a fresh inode, so rename replaces it normally.
            // Whole-file write replaces /c with a fresh inode, so rename replaces it normally.
            rt::sys::fs::write("/c", &vec![42])?;
            assert!(rt::sys::fs::stat("/c")?.inode != ino);
            rt::sys::fs::rename("/a", "/c")?;
            assert!(!rt::sys::fs::exists("/a")? && rt::sys::fs::stat("/c")?.inode == ino);
            assert_eq!(&*rt::sys::fs::read_text("/c")?, "hello-world");
            // Distinct-inode files still replace the destination and remove the source.
            // Distinct-inode files still replace the destination and remove the source.
            rt::sys::fs::write("/x", &vec![1, 2])?;
            rt::sys::fs::write("/y", &vec![9])?;
            let x_ino: u64 = rt::sys::fs::stat("/x")?.inode;
            assert!(rt::sys::fs::stat("/y")?.inode != x_ino);
            rt::sys::fs::rename("/x", "/y")?;
            assert!(!rt::sys::fs::exists("/x")? && rt::sys::fs::stat("/y")?.inode == x_ino);
            assert!(rt::sys::fs::read("/y")? == vec![1, 2]);
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_rename_across_hard_linked_symlinks_is_a_no_op_while_symlink_over_target_replaces() {
    rt::testing::check(|| {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        (|m: &mut MemFsBox| -> () {
            let _ = rt::sim::mem_tree_symlink(&mut m.tree, "/s1", "/target");
        })(&mut *fs.lock());
        rt::test::memfs_locked_link(fs, "/s1", "/s2")?;
        let s_ino: u64 = rt::test::memfs_locked_stat(fs, "/s1")?.inode;
        assert!(s_ino != 0 && rt::test::memfs_locked_stat(fs, "/s2")?.inode == s_ino);
        rt::test::memfs_locked_rename(fs, "/s1", "/s2")?;
        assert!(
            rt::test::memfs_locked_exists(fs, "/s1")? && rt::test::memfs_locked_exists(fs, "/s2")?
        );
        assert!(
            rt::test::memfs_locked_stat(fs, "/s1")?.inode == s_ino
                && rt::test::memfs_locked_stat(fs, "/s2")?.inode == s_ino
        );
        assert!(
            rt::test::memfs_locked_read_link(fs, "/s1")? == "/target"
                && rt::test::memfs_locked_read_link(fs, "/s2")? == "/target"
        );
        assert!(
            (match 'try_1: {
                match rt::test::memfs_locked_rename(fs, "/s1", "/s2/") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::NotDir),
            })
        );
        // A symlink pointing at a regular file is not a hard link to it.
        // A symlink pointing at a regular file is not a hard link to it.
        rt::test::memfs_locked_write(fs, "/real", &vec![7])?;
        (|m: &mut MemFsBox| -> () {
            let _ = rt::sim::mem_tree_symlink(&mut m.tree, "/sym", "/real");
        })(&mut *fs.lock());
        rt::test::memfs_locked_rename(fs, "/sym", "/real")?;
        assert!(!rt::test::memfs_locked_exists(fs, "/sym")?);
        assert!(matches!(
            rt::test::memfs_locked_stat(fs, "/real")?.kind,
            FileKind::Symlink
        ));
        assert_eq!(&*rt::test::memfs_locked_read_link(fs, "/real")?, "/real");
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_rename_ignores_stale_shared_inode_bindings_after_direct_tree_mutation() {
    rt::testing::check(|| {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        // File hard-link pair whose target was directly swapped for a symlink.
        // File hard-link pair whose target was directly swapped for a symlink.
        rt::test::memfs_locked_write(fs, "/f", &vec![3, 4])?;
        rt::test::memfs_locked_link(fs, "/f", "/t")?;
        (|m: &mut MemFsBox| -> () {
            let _ = m.tree.files.shift_remove(&Str::lit("/t"));
            let _ = rt::sim::mem_tree_symlink(&mut m.tree, "/t", "/other");
        })(&mut *fs.lock());
        rt::test::memfs_locked_rename(fs, "/f", "/t")?;
        assert!(!rt::test::memfs_locked_exists(fs, "/f")?);
        assert!(matches!(
            rt::test::memfs_locked_stat(fs, "/t")?.kind,
            FileKind::File
        ));
        assert!(rt::test::memfs_locked_read(fs, "/t")? == vec![3, 4]);
        // Symlink hard-link pair whose target was directly swapped for a regular file.
        // Symlink hard-link pair whose target was directly swapped for a regular file.
        (|m: &mut MemFsBox| -> () {
            let _ = rt::sim::mem_tree_symlink(&mut m.tree, "/sl1", "/dest");
        })(&mut *fs.lock());
        rt::test::memfs_locked_link(fs, "/sl1", "/sl2")?;
        (|m: &mut MemFsBox| -> () {
            let _ = m.tree.links.shift_remove(&Str::lit("/sl2"));
            let _ = rt::sim::mem_tree_write(&mut m.tree, "/sl2", &vec![1]);
        })(&mut *fs.lock());
        rt::test::memfs_locked_rename(fs, "/sl1", "/sl2")?;
        assert!(!rt::test::memfs_locked_exists(fs, "/sl1")?);
        assert!(matches!(
            rt::test::memfs_locked_stat(fs, "/sl2")?.kind,
            FileKind::Symlink
        ));
        assert_eq!(&*rt::test::memfs_locked_read_link(fs, "/sl2")?, "/dest");
        // File hard-link pair whose target was directly removed from m.tree.
        // File hard-link pair whose target was directly removed from m.tree.
        rt::test::memfs_locked_write(fs, "/g1", &vec![5])?;
        rt::test::memfs_locked_link(fs, "/g1", "/g2")?;
        (|m: &mut MemFsBox| -> () {
            let _ = m.tree.files.shift_remove(&Str::lit("/g2"));
        })(&mut *fs.lock());
        rt::test::memfs_locked_rename(fs, "/g1", "/g2")?;
        assert!(
            !rt::test::memfs_locked_exists(fs, "/g1")?
                && rt::test::memfs_locked_read(fs, "/g2")? == vec![5]
        );
        // File hard-link pair whose target was directly replaced by a directory.
        // File hard-link pair whose target was directly replaced by a directory.
        rt::test::memfs_locked_write(fs, "/d1", &vec![6])?;
        rt::test::memfs_locked_link(fs, "/d1", "/d2")?;
        (|m: &mut MemFsBox| -> () {
            let _ = m.tree.files.shift_remove(&Str::lit("/d2"));
            let _ = rt::sim::mem_tree_create_dir(&mut m.tree, "/d2");
        })(&mut *fs.lock());
        assert!(
            (match 'try_1: {
                match rt::test::memfs_locked_rename(fs, "/d1", "/d2") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::IsDir),
            })
        );
        assert!(rt::test::memfs_locked_exists(fs, "/d1")?);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_stat_follow_rejects_dot_dot_across_missing_or_non_dir_segments_including_via_symlinks() {
    rt::testing::check(|| {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(MemFsBox {
            tree: rt::sim::mem_tree(),
            fds: Vec::new(),
            ranges: Vec::new(),
            slot_paths: Vec::new(),
            ino: rt::Map::new(),
            files_by_id: rt::Map::new(),
            mtime_by_id: rt::Map::new(),
            clock_ns: 0,
            next_id: 0,
        }));
        let mut fs_scope = Scoped::new(fs, drop);
        let fs = &mut *fs_scope;
        rt::test::memfs_locked_create_dir(fs, "/dir")?;
        rt::test::memfs_locked_create_dir(fs, "/meta")?;
        rt::test::memfs_locked_create_dir(fs, "/repo")?;
        rt::test::memfs_locked_write(fs, "/plain-file", &vec![1])?;
        (|m: &mut MemFsBox| -> () {
            let _ = rt::sim::mem_tree_symlink(&mut m.tree, "/alias", "missing/../meta");
        })(&mut *fs.lock());
        assert!(
            matches!(rt::test::memfs_locked_stat_follow(fs, "/dir/../meta"), Ok(st) if matches!(st.kind, FileKind::Dir))
        );
        assert!(matches!(
            rt::test::memfs_locked_stat_follow(fs, "/alias"),
            Err(IoError {
                kind: IoKind::NotFound,
                ..
            })
        ));
        assert!(matches!(
            rt::test::memfs_locked_stat_follow(fs, "/repo/../alias"),
            Err(IoError {
                kind: IoKind::NotFound,
                ..
            })
        ));
        assert!(matches!(
            rt::test::memfs_locked_stat_follow(fs, "/repo/../missing/../meta"),
            Err(IoError {
                kind: IoKind::NotFound,
                ..
            })
        ));
        assert!(matches!(
            rt::test::memfs_locked_stat_follow(fs, "/repo/../plain-file/../meta"),
            Err(IoError {
                kind: IoKind::NotDir,
                ..
            })
        ));
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_read_only_ops_borrow_the_backing_tree_without_deep_cloning_containers() {
    rt::testing::check(|| {
        let mut m: rt::made::types::MemFs = rt::made::types::MemFs::new();
        let mut payload_buf: Bytes = Bytes::with_capacity(1024);
        payload_buf.resize(1024, 42);
        let payload: Vec<u8> = payload_buf;
        for i in 0u64..64 {
            rt::made::types::MemFs::create_dir(&mut m, &rt::text(&[&"/d", &i]))?;
            rt::made::types::MemFs::write(&mut m, &rt::text(&[&"/f", &i]), &payload)?;
            rt::made::types::MemFs::symlink(
                &mut m,
                &rt::text(&[&"/l", &i]),
                &rt::text(&[&"/f", &i]),
            )?;
        }
        rt::made::types::MemFs::create_dir(&mut m, "/dir")?;
        rt::made::types::MemFs::create_dir(&mut m, "/meta")?;
        rt::made::types::MemFs::write(&mut m, "/plain", &vec![104, 105])?;
        rt::made::types::MemFs::symlink(&mut m, "/alias", "missing/../meta")?;
        rt::made::types::MemFs::symlink(&mut m, "/alias-file", "plain/../meta")?;
        rt::made::types::MemFs::symlink(&mut m, "/alias-ok", "dir/../meta")?;
        let mut buf: Bytes = Bytes::with_capacity(2048);
        let a0: u64 = heap_allocs();
        let b0: u64 = rt::perf::heap_bytes();
        assert!(rt::made::types::MemFs::exists(&m, "/f0")?);
        assert!(!rt::made::types::MemFs::exists(&m, "/missing")?);
        assert_eq!(rt::made::types::MemFs::stat(&m, "/f0")?.len, 1024);
        rt::sim::mem_tree_require_parent(&m.tree, "/dir/x", "/dir/x")?;
        rt::made::types::MemFs::read_into(&m, "/plain", &mut buf)?;
        assert_eq!(&*rt::made::types::MemFs::read_text(&m, "/plain")?, "hi");
        assert_eq!(&*rt::made::types::MemFs::read_link(&m, "/l0")?, "/f0");
        assert_eq!(
            &*rt::made::types::MemFs::resolve(&m, "/dir/../meta")?,
            "/meta"
        );
        assert_eq!(&*rt::made::types::MemFs::resolve(&m, "/alias-ok")?, "/meta");
        let allocs: u64 = heap_allocs() - a0;
        let bytes: u64 = rt::perf::heap_bytes() - b0;
        assert!(buf.len() == 2 && allocs < 64 && bytes < 8192);
        let b1: u64 = rt::perf::heap_bytes();
        assert_eq!(rt::made::types::MemFs::list(&m, "/dir")?.len() as u64, 0);
        assert!(rt::perf::heap_bytes() - b1 < 32768);
        // Read returns an isolated copy and failed writes leave existing entries intact.
        // Read returns an isolated copy and failed writes leave existing entries intact.
        let mut copy: Vec<u8> = rt::made::types::MemFs::read(&m, "/plain")?;
        copy.push(33);
        assert!(rt::made::types::MemFs::read(&m, "/plain")? == vec![104, 105]);
        assert!(
            matches!(rt::made::types::MemFs::write(&mut m, "/dir", &vec![1]), Err(IoError { kind: IoKind::IsDir, path }) if path == "/dir")
        );
        assert!(rt::made::types::MemFs::read(&m, "/plain")? == vec![104, 105]);
        // Error paths/kinds and dot-dot resolution checks remain exact.
        // Error paths/kinds and dot-dot resolution checks remain exact.
        assert!(
            matches!(rt::sim::mem_tree_require_parent(&m.tree, "/nope/x", "/nope/x"), Err(IoError { kind: IoKind::NotFound, path }) if path == "/nope/x")
        );
        assert!(
            matches!(rt::made::types::MemFs::resolve(&m, "/alias"), Err(IoError { kind: IoKind::NotFound, path }) if path == "/alias")
        );
        assert!(
            matches!(rt::made::types::MemFs::resolve(&m, "/missing/../meta"), Err(IoError { kind: IoKind::NotFound, path }) if path == "/missing/../meta")
        );
        assert!(
            matches!(rt::made::types::MemFs::resolve(&m, "/alias-file"), Err(IoError { kind: IoKind::NotDir, path }) if path == "/alias-file")
        );
        assert!(
            matches!(rt::made::types::MemFs::resolve(&m, "/plain/../meta"), Err(IoError { kind: IoKind::NotDir, path }) if path == "/plain/../meta")
        );
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn checks_memfs_and_simfs_parity_for_open_lock_range_op_copy_and_trailing_separator_stat() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::test::verify_mem_sim_unified_ops()?;
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::test::verify_mem_sim_unified_ops()?;
        }
        // `simfs_stat` uses `mem_tree_stat_key` so trailing `/` and `\` on a symlink-to-dir bind the target inode.
        // `simfs_stat` uses `mem_tree_stat_key` so trailing `/` and `\` on a symlink-to-dir bind the target inode.
        let mut sim: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        rt::sim::mem_tree_create_dir(&mut sim.live, "/real_dir")?;
        rt::sim::mem_tree_symlink(&mut sim.live, "/sym_dir", "/real_dir")?;
        let real_st: Stat =
            match rt::sim::sim_fs_run(&mut sim, &SimOp::Stat(Str::lit("/real_dir")))? {
                SimOut::Meta(stat) => stat,
                _ => {
                    assert!(false);
                    return Ok(());
                }
            };
        let link_st: Stat = match rt::sim::sim_fs_run(&mut sim, &SimOp::Stat(Str::lit("/sym_dir")))?
        {
            SimOut::Meta(stat) => stat,
            _ => {
                assert!(false);
                return Ok(());
            }
        };
        let slash_st: Stat =
            match rt::sim::sim_fs_run(&mut sim, &SimOp::Stat(Str::lit("/sym_dir/")))? {
                SimOut::Meta(stat) => stat,
                _ => {
                    assert!(false);
                    return Ok(());
                }
            };
        let back_st: Stat =
            match rt::sim::sim_fs_run(&mut sim, &SimOp::Stat(Str::lit("\\sym_dir\\")))? {
                SimOut::Meta(stat) => stat,
                _ => {
                    assert!(false);
                    return Ok(());
                }
            };
        assert!(matches!(link_st.kind, FileKind::Symlink) && link_st.inode != real_st.inode);
        assert!(matches!(slash_st.kind, FileKind::Dir) && slash_st.inode == real_st.inode);
        assert!(matches!(back_st.kind, FileKind::Dir) && back_st.inode == real_st.inode);
        Ok(())
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_symlink_matches_posix_symlink_semantics_and_error_paths() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("/dir")?;
            rt::sys::fs::write("/target", &"hello".as_bytes().to_vec())?;
            // Live symlink: read_link, lstat/stat vs stat_follow_os, resolve, and open.
            // Live symlink: read_link, lstat/stat vs stat_follow_os, resolve, and open.
            rt::sys::fs::symlink("/target", "/link")?;
            assert_eq!(&*rt::sys::fs::read_link("/link")?, "/target");
            let lst: Stat = rt::sys::fs::lstat("/link")?;
            let st: Stat = rt::sys::fs::stat("/link")?;
            assert!(matches!(lst.kind, FileKind::Symlink) && lst.len == 7 && lst.inode != 0);
            assert!(st == lst);
            let fst: Stat = rt::sys::fs::stat_follow_os(&rt::OsPath::from_str("/link"))?;
            assert!(matches!(fst.kind, FileKind::File) && fst.len == 5 && fst.inode != lst.inode);
            assert_eq!(&*rt::sys::fs::resolve("/link")?, "/target");
            {
                let rfd: Fd = rt::sys::fs::open("/link", OpenHow::Read)?;
                let _rfd_guard = Scoped::new(rfd, rt::sys::close_quiet);
                let mut buf: Bytes = Bytes::new();
                let n: u64 = rt::sys::fs::read_at(rfd, 0, 16, &mut buf)?;
                assert!(n == 5 && bytes_to_str(&buf)? == "hello");
            }
            // Relative target is stored verbatim and resolves against link parent.
            // Relative target is stored verbatim and resolves against link parent.
            rt::sys::fs::symlink("../target", "/dir/rel")?;
            assert_eq!(&*rt::sys::fs::read_link("/dir/rel")?, "../target");
            assert_eq!(&*rt::sys::fs::resolve("/dir/rel")?, "/target");
            // Dangling target is allowed without requiring target to exist.
            // Dangling target is allowed without requiring target to exist.
            rt::sys::fs::symlink("/no-such", "/dangling")?;
            assert_eq!(&*rt::sys::fs::read_link("/dangling")?, "/no-such");
            assert!(matches!(
                rt::sys::fs::lstat("/dangling")?.kind,
                FileKind::Symlink
            ));
            assert!(rt::sys::fs::exists("/dangling")?);
            assert!(matches!(
                rt::sys::fs::stat_follow_os(&rt::OsPath::from_str("/dangling")),
                Err(IoError {
                    kind: IoKind::NotFound,
                    ..
                })
            ));
            // Existing entries (file, dir, live/dangling symlink, roots, trailing-slash dir) -> Exists.
            // Existing entries (file, dir, live/dangling symlink, roots, trailing-slash dir) -> Exists.
            for &taken in ["/target", "/dir", "/link", "/dangling", "/", ".", "/dir/"].iter() {
                assert!(
                    matches!(rt::test::memfs_symlink_err("/other", taken), Some(IoError { kind: IoKind::Exists, path }) if path == *taken)
                );
            }
            assert_eq!(&*rt::sys::fs::read_link("/dangling")?, "/no-such");
            // Missing parent, empty target, and empty link -> NotFound naming link.
            // Missing parent, empty target, and empty link -> NotFound naming link.
            assert!(
                matches!(rt::test::memfs_symlink_err("/target", "/missing/sub"), Some(IoError { kind: IoKind::NotFound, path }) if path == "/missing/sub")
            );
            assert!(
                matches!(rt::test::memfs_symlink_err("", "/e1"), Some(IoError { kind: IoKind::NotFound, path }) if path == "/e1")
            );
            assert!(
                matches!(rt::test::memfs_symlink_err("/target", ""), Some(IoError { kind: IoKind::NotFound, path }) if path == "")
            );
            // Non-directory parent or trailing slash on non-dir/missing leaf -> NotDir.
            // Non-directory parent or trailing slash on non-dir/missing leaf -> NotDir.
            for &bad_dir in [
                "/target/sub",
                "/link/sub",
                "/dir/new/",
                "/target/",
                "/dangling/",
            ]
            .iter()
            {
                assert!(
                    matches!(rt::test::memfs_symlink_err("/other", bad_dir), Some(IoError { kind: IoKind::NotDir, path }) if path == *bad_dir)
                );
            }
            // Embedded NUL in target or link -> Invalid naming link.
            // Embedded NUL in target or link -> Invalid naming link.
            assert!(
                matches!(rt::test::memfs_symlink_err("a\0b", "/e2"), Some(IoError { kind: IoKind::Invalid, path }) if path == "/e2")
            );
            assert!(
                matches!(rt::test::memfs_symlink_err("/target", "/e\03"), Some(IoError { kind: IoKind::Invalid, path }) if path == "/e\03")
            );
            // remove deletes only the symlink; target stays intact, and recreating gets a fresh inode.
            // remove deletes only the symlink; target stays intact, and recreating gets a fresh inode.
            rt::sys::fs::remove("/link")?;
            assert!(!rt::sys::fs::exists("/link")?);
            assert_eq!(&*rt::sys::fs::read_text("/target")?, "hello");
            rt::sys::fs::symlink("/target", "/link")?;
            let lst2: Stat = rt::sys::fs::lstat("/link")?;
            assert!(
                matches!(lst2.kind, FileKind::Symlink)
                    && lst2.inode != 0
                    && lst2.inode != lst.inode
            );
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_openhow_readwritecreatenew_and_readwritecreatetrunc_semantics() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("/dir")?;
            rt::sys::fs::write("/existing", &"seed".as_bytes().to_vec())?;
            rt::sys::fs::symlink("/existing", "/live")?;
            rt::sys::fs::symlink("/missing_target", "/dangling")?;
            // ReadWriteCreateNew rejects file, dir, live symlink, and dangling symlink with Exists.
            // ReadWriteCreateNew rejects file, dir, live symlink, and dangling symlink with Exists.
            for &taken in ["/existing", "/dir", "/live", "/dangling"].iter() {
                assert!(matches!(
                    rt::test::parity_open_err(taken, OpenHow::ReadWriteCreateNew),
                    Some(IoError {
                        kind: IoKind::Exists,
                        ..
                    })
                ));
            }
            assert!(matches!(
                rt::sys::fs::lstat("/dangling")?.kind,
                FileKind::Symlink
            ));
            assert!(!rt::sys::fs::exists("/missing_target")?);
            // ReadWriteCreateNew creates a new file and allows both write and read on the same fd.
            // ReadWriteCreateNew creates a new file and allows both write and read on the same fd.
            {
                let fd: Fd = rt::sys::fs::open("/rwcn", OpenHow::ReadWriteCreateNew)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::size(fd)?, 0);
                rt::sys::fs::write_all(fd, b"abc")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 16, &mut buf)?, 3);
                assert_eq!(&*bytes_to_str(&buf)?, "abc");
            }
            assert_eq!(&*rt::sys::fs::read_text("/rwcn")?, "abc");
            assert!(matches!(
                rt::test::parity_open_err("/rwcn", OpenHow::ReadWriteCreateNew),
                Some(IoError {
                    kind: IoKind::Exists,
                    ..
                })
            ));
            // ReadWriteCreateTrunc creates a missing file with read+write access.
            // ReadWriteCreateTrunc creates a missing file with read+write access.
            {
                let fd: Fd = rt::sys::fs::open("/rwct_new", OpenHow::ReadWriteCreateTrunc)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::write_all(fd, b"fresh")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 16, &mut buf)?, 5);
                assert_eq!(&*bytes_to_str(&buf)?, "fresh");
            }
            // ReadWriteCreateTrunc truncates an existing file and hard-link sibling to 0, read+write.
            // ReadWriteCreateTrunc truncates an existing file and hard-link sibling to 0, read+write.
            rt::sys::fs::write("/rwct_old", &"stale-payload".as_bytes().to_vec())?;
            rt::sys::fs::link_os(
                &rt::OsPath::from_str("/rwct_old"),
                &rt::OsPath::from_str("/rwct_sib"),
            )?;
            {
                let fd: Fd = rt::sys::fs::open_mode_os(
                    &rt::OsPath::from_str("/rwct_old"),
                    OpenHow::ReadWriteCreateTrunc,
                    384,
                )?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::size(fd)?, 0);
                rt::sys::fs::write_all(fd, b"xy")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 16, &mut buf)?, 2);
                assert_eq!(&*bytes_to_str(&buf)?, "xy");
            }
            assert_eq!(&*rt::sys::fs::read_text("/rwct_old")?, "xy");
            assert_eq!(&*rt::sys::fs::read_text("/rwct_sib")?, "xy");
            // ReadWriteCreateTrunc rejects a directory with IsDir and creates through a dangling symlink.
            // ReadWriteCreateTrunc rejects a directory with IsDir and creates through a dangling symlink.
            assert!(matches!(
                rt::test::parity_open_err("/dir", OpenHow::ReadWriteCreateTrunc),
                Some(IoError {
                    kind: IoKind::IsDir,
                    ..
                })
            ));
            {
                let fd: Fd = rt::sys::fs::open("/dangling", OpenHow::ReadWriteCreateTrunc)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::write_all(fd, b"created")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 16, &mut buf)?, 7);
                assert_eq!(&*bytes_to_str(&buf)?, "created");
            }
            assert_eq!(&*rt::sys::fs::read_link("/dangling")?, "/missing_target");
            assert_eq!(&*rt::sys::fs::read_text("/missing_target")?, "created");
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_set_times_set_times_nofollow_and_set_times_fd_support_parity_links_renames_and_forwarding()
{
    rt::testing::check(|| {
        let eloop_kind: IoKind = rt::sys::io_of(libc::ELOOP, "").kind;
        {
            let _layer_3 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("/dir")?;
            rt::sys::fs::write("/dir/f.txt", &"hi".as_bytes().to_vec())?;
            rt::sys::fs::symlink("/dir/f.txt", "/live")?;
            rt::sys::fs::symlink("/dir", "/dlink")?;
            rt::sys::fs::symlink("/nope", "/dead")?;
            rt::sys::fs::symlink("/loop", "/loop")?;
            // Default epoch 0, At (positive, negative, reset to 0), Omit, and deterministic Now ticks.
            // Default epoch 0, At (positive, negative, reset to 0), Omit, and deterministic Now ticks.
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 0);
            rt::sys::fs::set_times(
                "/dir/f.txt",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 123_456 }),
            )?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 123_456);
            assert_eq!(
                rt::sys::fs::stat_follow_os(&rt::OsPath::from_str("/live"))?
                    .modified
                    .ns,
                123_456
            );
            rt::sys::fs::set_times("/dir/f.txt", FileTime::Now, FileTime::Omit)?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 123_456);
            rt::sys::fs::set_times(
                "/dir/f.txt",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: -42 }),
            )?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, -42);
            rt::sys::fs::set_times(
                "/dir/f.txt",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 0 }),
            )?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 0);
            rt::sys::fs::set_times("/dir/f.txt", FileTime::Omit, FileTime::Now)?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 1);
            rt::sys::fs::set_times("/dir/f.txt", FileTime::Omit, FileTime::Now)?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 2);
            // Symlink follow vs nofollow, dangling symlink, trailing slash, and symlink loop.
            // Symlink follow vs nofollow, dangling symlink, trailing slash, and symlink loop.
            rt::sys::fs::set_times_nofollow(
                "/live",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 500 }),
            )?;
            assert_eq!(rt::sys::fs::lstat("/live")?.modified.ns, 500);
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 2);
            rt::sys::fs::set_times("/live", FileTime::Omit, FileTime::At(Timestamp { ns: 700 }))?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 700);
            assert_eq!(rt::sys::fs::lstat("/live")?.modified.ns, 500);
            assert!(
                matches!(rt::test::mem_set_times_err("/dead", FileTime::Omit, FileTime::At(Timestamp { ns: 9 }), true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == "/dead")
            );
            rt::sys::fs::set_times_nofollow(
                "/dead",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 9 }),
            )?;
            assert_eq!(rt::sys::fs::lstat("/dead")?.modified.ns, 9);
            assert!(
                matches!(rt::test::mem_set_times_err("/live/", FileTime::Omit, FileTime::At(Timestamp { ns: 1 }), false), Some(e) if matches!(e.kind, IoKind::NotDir) && e.path == "/live/")
            );
            rt::sys::fs::set_times_nofollow(
                "/dlink/",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 333 }),
            )?;
            assert!(
                rt::sys::fs::stat("/dir")?.modified.ns == 333
                    && rt::sys::fs::lstat("/dlink")?.modified.ns == 0
            );
            assert!(
                matches!(rt::test::mem_set_times_err("/loop", FileTime::Omit, FileTime::Omit, true), Some(e) if e.kind == eloop_kind && e.path == "/loop")
            );
            rt::sys::fs::set_times_nofollow(
                "/loop",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 444 }),
            )?;
            assert_eq!(rt::sys::fs::lstat("/loop")?.modified.ns, 444);
            // Invalid paths report path unchanged.
            // Invalid paths report path unchanged.
            assert!(
                matches!(rt::test::mem_set_times_err("/missing", FileTime::Omit, FileTime::Omit, true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == "/missing")
            );
            assert!(
                matches!(rt::test::mem_set_times_err("", FileTime::Omit, FileTime::Omit, false), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == "")
            );
            assert!(
                matches!(rt::test::mem_set_times_err("/a\0b", FileTime::Omit, FileTime::Omit, false), Some(e) if matches!(e.kind, IoKind::Invalid) && e.path == "/a\0b")
            );
            // set_times_fd on Read, dir, unlinked open fd, and invalid fd.
            // set_times_fd on Read, dir, unlinked open fd, and invalid fd.
            {
                let rfd: Fd = rt::sys::fs::open("/dir/f.txt", OpenHow::Read)?;
                let _rfd_guard = Scoped::new(rfd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(
                    rfd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 888 }),
                )?;
                assert_eq!(rt::sys::fs::stat_fd(rfd)?.modified.ns, 888);
                assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 888);
            }
            {
                let dfd: Fd = rt::sys::fs::open("/dir", OpenHow::Read)?;
                let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(
                    dfd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 999 }),
                )?;
                assert!(
                    rt::sys::fs::stat_fd(dfd)?.modified.ns == 999
                        && rt::sys::fs::stat("/dir")?.modified.ns == 999
                );
            }
            {
                let ufd: Fd = rt::sys::fs::open("/tmp", OpenHow::ReadWriteCreateNew)?;
                let _ufd_guard = Scoped::new(ufd, rt::sys::close_quiet);
                rt::sys::fs::remove("/tmp")?;
                rt::sys::fs::set_times_fd(
                    ufd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 555 }),
                )?;
                assert_eq!(rt::sys::fs::stat_fd(ufd)?.modified.ns, 555);
            }
            let bad: Fd = rt::os::from_raw(99);
            assert!(
                (match 'try_1: {
                    match rt::sys::fs::set_times_fd(bad, FileTime::Omit, FileTime::Omit) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                })
            );
            // Hard links share mtime; rename & exchange preserve it; Fs.write replacement resets new inode.
            // Hard links share mtime; rename & exchange preserve it; Fs.write replacement resets new inode.
            rt::sys::fs::link_os(
                &rt::OsPath::from_str("/dir/f.txt"),
                &rt::OsPath::from_str("/dir/hard.txt"),
            )?;
            assert_eq!(rt::sys::fs::stat("/dir/hard.txt")?.modified.ns, 888);
            rt::sys::fs::set_times(
                "/dir/hard.txt",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 1001 }),
            )?;
            assert_eq!(rt::sys::fs::stat("/dir/f.txt")?.modified.ns, 1001);
            rt::sys::fs::rename("/dir/hard.txt", "/dir/moved.txt")?;
            assert_eq!(rt::sys::fs::stat("/dir/moved.txt")?.modified.ns, 1001);
            rt::sys::fs::write("/dir/other.txt", &"o".as_bytes().to_vec())?;
            rt::sys::fs::set_times(
                "/dir/other.txt",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 2002 }),
            )?;
            rt::sys::fs::exchange("/dir/moved.txt", "/dir/other.txt")?;
            assert!(
                rt::sys::fs::stat("/dir/moved.txt")?.modified.ns == 2002
                    && rt::sys::fs::stat("/dir/other.txt")?.modified.ns == 1001
            );
            {
                let keep: Fd = rt::sys::fs::open("/dir/moved.txt", OpenHow::Read)?;
                let _keep_guard = Scoped::new(keep, rt::sys::close_quiet);
                rt::sys::fs::write("/dir/moved.txt", &"new".as_bytes().to_vec())?;
                assert_eq!(rt::sys::fs::stat("/dir/moved.txt")?.modified.ns, 0);
                assert_eq!(rt::sys::fs::stat_fd(keep)?.modified.ns, 2002);
            }
            // .. forwarding.
            // .. forwarding.
            {
                let _layer_2 = rt::ForwardSetTimesMemFs::provide();

                rt::sys::fs::set_times(
                    "/dir/f.txt",
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 3003 }),
                )?;
                rt::sys::fs::set_times_nofollow(
                    "/dead",
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 4004 }),
                )?;
                let fd: Fd = rt::sys::fs::open("/dir/f.txt", OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(
                    fd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 5005 }),
                )?;
                assert!(
                    rt::sys::fs::stat_fd(fd)?.modified.ns == 5005
                        && rt::sys::fs::lstat("/dead")?.modified.ns == 4004
                );
                Ok(())
            }
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_simfs_and_systemfs_match_on_symlink_list_intermediate_segments_dot_dot_after_link_dangling_and_file_links()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::test::verify_symlink_traversal_parity("root")?;
            rt::test::verify_symlink_traversal_parity("/abs_root")?;
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::test::verify_symlink_traversal_parity("/sim_root")?;
        }
        {
            {
                let _layer_5 = rt::sys::SystemFs::provide();

                let dir = rt::TempDir::new_in("/tmp", "memfs_symlink_parity")?;
                let end_4__ = 'defer_4: {
                    match rt::test::verify_symlink_traversal_parity(&dir.path().clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    };
                    Ok(())
                };
                dir.close_quiet();
                end_4__
            }
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_bounds_symlink_loops_in_final_and_intermediate_positions_preserves_fd_pinning_through_links_and_supports_exchange()
 {
    rt::testing::check(|| {
        let eloop: IoKind = rt::sys::io_of(libc::ELOOP, "").kind;
        {
            let _layer_36 = rt::sys::MemFs::provide();

            // Self, mutual, and relative `..` symlink loops fail ELOOP without hanging.
            // Self, mutual, and relative `..` symlink loops fail ELOOP without hanging.
            rt::sys::fs::symlink("self", "/self")?;
            rt::sys::fs::symlink("loop_b", "/loop_a")?;
            rt::sys::fs::symlink("loop_a", "/loop_b")?;
            rt::sys::fs::create_dir("/sub")?;
            rt::sys::fs::symlink("../sub/up", "/sub/up")?;
            // Non-following ops on bare loop symlinks still succeed.
            // Non-following ops on bare loop symlinks still succeed.
            assert!(matches!(
                rt::sys::fs::lstat("/loop_a")?.kind,
                FileKind::Symlink
            ));
            assert_eq!(&*rt::sys::fs::read_link("/loop_a")?, "loop_b");
            assert!(rt::sys::fs::exists("/loop_a")?);
            // Following and intermediate-segment ops hit ELOOP.
            // Following and intermediate-segment ops hit ELOOP.
            assert!(
                rt::test::symlink_err_kind(&'try_2: {
                    let _ = match rt::sys::fs::list("/self") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_4: {
                    let _ = match rt::sys::fs::list("/loop_a") {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_6: {
                    let _ = match rt::sys::fs::list("/loop_a/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_8: {
                    let _ = match rt::sys::fs::list("/sub/up") {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_10: {
                    let _ = match rt::sys::fs::read("/self") {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_12: {
                    let _ = match rt::sys::fs::read("/loop_a") {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_14: {
                    let _ = match rt::sys::fs::read("/loop_a/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_16: {
                    let _ = match rt::sys::fs::read("/sub/up/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::write("/loop_a/child", &vec![1]))
                    == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_18: {
                    let _ = match rt::sys::fs::stat("/loop_a/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_20: {
                    let _ = match rt::sys::fs::stat("/loop_a/") {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_22: {
                    let _ = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str("/loop_a")) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_24: {
                    let _ = match rt::sys::fs::read_link("/loop_a/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::create_dir("/loop_a/new")) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::make_dir_all("/loop_a/new/deep"))
                    == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::remove("/loop_a/child")) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::remove_tree("/loop_a/child"))
                    == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::rename("/loop_a/a", "/x")) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::rename("/sub", "/loop_a/b"))
                    == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::symlink("/t", "/loop_a/s")) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_26: {
                    let fd = match rt::sys::fs::open("/loop_a", OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    };
                    match rt::sys::fs::close(fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    }
                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_28: {
                    let fd = match rt::sys::fs::open("/loop_a/child", OpenHow::ReadWriteNoFollow) {
                        Ok(v) => v,
                        Err(e) => break 'try_28 Err(e),
                    };
                    match rt::sys::fs::close(fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_28 Err(e),
                    }
                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_30: {
                    let _ = match rt::sys::fs::exists("/loop_a/child") {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            // Exact MAX_SYMLINKS (40) chain succeeds; 41 hops fails ELOOP.
            // Exact MAX_SYMLINKS (40) chain succeeds; 41 hops fails ELOOP.
            rt::sys::fs::create_dir("/chain")?;
            rt::sys::fs::create_dir("/chain/d0")?;
            rt::sys::fs::write("/chain/d0/v", &vec![7])?;
            for i in 1u64..42 {
                let prev: u64 = i - 1;
                rt::sys::fs::symlink(&rt::text(&[&"d", &prev]), &rt::text(&[&"/chain/d", &i]))?;
            }
            assert!(rt::sys::fs::read("/chain/d40/v")? == vec![7]);
            assert!(rt::test::symlink_list_has(
                &rt::sys::fs::list("/chain/d40")?,
                "v",
                FileKind::File
            ));
            assert!(
                rt::test::symlink_err_kind(&'try_33: {
                    let _ = match rt::sys::fs::read("/chain/d41/v") {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            assert!(
                rt::test::symlink_err_kind(&'try_35: {
                    let _ = match rt::sys::fs::list("/chain/d41") {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    };

                    Ok(())
                }) == Some(eloop)
            );
            // Open-FD pinning across write through intermediate symlink + live FD visibility through final symlink.
            // Open-FD pinning across write through intermediate symlink + live FD visibility through final symlink.
            rt::sys::fs::make_dir_all("/real_pin/sub")?;
            rt::sys::fs::write("/real_pin/f", &"old".as_bytes().to_vec())?;
            rt::sys::fs::symlink("/real_pin", "rel_link")?;
            {
                let fd: Fd = rt::sys::fs::open("/real_pin/f", OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::write("rel_link/f", &"new".as_bytes().to_vec())?;
                let mut pinned: Bytes = Bytes::new();
                let _ = rt::sys::fs::read_at(fd, 0, 16, &mut pinned)?;
                assert_eq!(&*bytes_to_str(&pinned)?, "old");
                assert_eq!(&*rt::sys::fs::read_text("/real_pin/f")?, "new");
                assert_eq!(&*rt::sys::fs::read_text("rel_link/f")?, "new");
                assert!(rt::sys::fs::stat("/real_pin/f")?.inode != rt::sys::fs::stat_fd(fd)?.inode);
            }
            rt::sys::fs::symlink("/real_pin/f", "/f_link")?;
            {
                let rw: Fd = rt::sys::fs::open("/real_pin/f", OpenHow::ReadWrite)?;
                let _rw_guard = Scoped::new(rw, rt::sys::close_quiet);
                rt::sys::fs::write_all(rw, b"live!")?;
                assert_eq!(&*rt::sys::fs::read_text("/f_link")?, "live!");
            }
            // exchange and remove_tree through intermediate symlinks (without touching target on bare link).
            // exchange and remove_tree through intermediate symlinks (without touching target on bare link).
            rt::sys::fs::write("/real_pin/a", &"A".as_bytes().to_vec())?;
            rt::sys::fs::write("/real_pin/b", &"B".as_bytes().to_vec())?;
            rt::sys::fs::exchange("rel_link/a", "rel_link/b")?;
            assert!(
                rt::sys::fs::read_text("/real_pin/a")? == "B"
                    && rt::sys::fs::read_text("/real_pin/b")? == "A"
            );
            rt::sys::fs::write("/real_pin/sub/x", &vec![1])?;
            rt::sys::fs::remove_tree("rel_link/sub")?;
            assert!(!rt::sys::fs::exists("/real_pin/sub")?);
            rt::sys::fs::remove_tree("rel_link")?;
            assert!(!rt::sys::fs::exists("rel_link")? && rt::sys::fs::exists("/real_pin/a")?);
            Ok(())
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_simfs_and_systemfs_reject_terminal_dot_dot_dot_mutations_and_trailing_slash_symlink_open_creates()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::test::verify_dot_leaf_and_trailing_target_parity("dot_root")?;
            rt::test::verify_dot_leaf_and_trailing_target_parity("/dot_abs")?;
            // MemFs also rejects loop/.. on remove_tree, remove, rename, and exchange before resolving the loop.
            // MemFs also rejects loop/.. on remove_tree, remove, rename, and exchange before resolving the loop.
            rt::sys::fs::symlink("loop", "/loop")?;
            rt::sys::fs::create_dir("/other")?;
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::remove_tree("/loop/.."))
                    == Some(IoKind::Invalid)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::remove("/loop/.."))
                    == Some(IoKind::Invalid)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::rename("/loop/..", "/out"))
                    == Some(IoKind::Invalid)
            );
            assert!(
                rt::test::symlink_err_kind(&rt::sys::fs::exchange("/loop/..", "/other"))
                    == Some(IoKind::Invalid)
            );
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::test::verify_dot_leaf_and_trailing_target_parity("/dot_sim")?;
        }
        {
            {
                let _layer_5 = rt::sys::SystemFs::provide();

                let dir = rt::TempDir::new_in("/tmp", "memfs_dot_leaf_parity")?;
                let end_4__ = 'defer_4: {
                    match rt::test::verify_dot_leaf_and_trailing_target_parity(&dir.path().clone())
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    };
                    Ok(())
                };
                dir.close_quiet();
                end_4__
            }
        }
    });
}

// std/test/memfs_tests.blood
#[test]
#[cfg(test)]
fn memfs_simfs_and_systemfs_reject_hard_linking_a_directory_with_notpermitted() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("/dir")?;
            let got = rt::sys::fs::link_os(
                &rt::OsPath::from_str("/dir"),
                &rt::OsPath::from_str("/dir_link"),
            );
            assert!(rt::test::symlink_err_kind(&got) == Some(IoKind::NotPermitted));
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::sys::fs::create_dir("/dir")?;
            let got = rt::sys::fs::link_os(
                &rt::OsPath::from_str("/dir"),
                &rt::OsPath::from_str("/dir_link"),
            );
            assert!(rt::test::symlink_err_kind(&got) == Some(IoKind::NotPermitted));
        }
        {
            {
                let _layer_4 = rt::sys::SystemEnv::provide();
                let _layer_5 = rt::sys::SystemFs::provide();

                let root = rt::TempDir::with_prefix("memfs_link_dir_parity")?;
                let mut root_scope = Scoped::new(root, rt::TempDir::close_quiet);
                let root = &mut *root_scope;
                let dir = rt::text(&[&root.path(), &"/dir"]);
                rt::sys::fs::create_dir(&dir)?;
                let got = rt::sys::fs::link_os(
                    &rt::OsPath::from_str(&dir),
                    &rt::OsPath::from_str(&rt::text(&[&root.path(), &"/dir_link"])),
                );
                assert!(rt::test::symlink_err_kind(&got) == Some(IoKind::NotPermitted));
                Ok(())
            }
        }
    });
}
