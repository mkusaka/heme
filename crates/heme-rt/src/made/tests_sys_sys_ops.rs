//! Translated from `std.tests.sys_sys_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn fs_sizes_reads_at_an_offset_and_truncates_a_file_by_descriptor() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_ops_fd")?;
        let file: Str = rt::path::join(&root, "f.bin");
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            rt::sys::write_text(&file, "hello world")?;
            let fd: Fd = rt::sys::fs::open(&file, OpenHow::ReadWrite)?;
            let failed: Option<IoError> = match 'try_1: {
                assert_eq!(
                    match rt::sys::fs::size(fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    11
                );
                let mut got: Bytes = Bytes::with_capacity(4);
                rt::push_bytes(&mut got, ">".as_bytes());
                assert_eq!(
                    match rt::sys::fs::read_at(fd, 6, 5, &mut got) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    5
                );
                assert_eq!(
                    &*(match bytes_to_str(&got) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::B(e)),
                    }),
                    ">world"
                );
                assert_eq!(
                    match rt::sys::fs::read_at(fd, 4, 100, &mut got) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    7
                );
                assert_eq!(
                    &*(match bytes_to_str(&got) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::B(e)),
                    }),
                    ">worldo world"
                );
                assert_eq!(
                    match rt::sys::fs::read_at(fd, 11, 8, &mut got) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    0
                );
                assert_eq!(
                    match rt::sys::fs::read_at(fd, 500, 8, &mut got) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    0
                );
                assert_eq!(got.len() as u64, 13);
                match rt::sys::fs::truncate(fd, 5) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                assert_eq!(
                    match rt::sys::fs::size(fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    5
                );
                match rt::sys::fs::truncate(fd, 8) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                };
                assert_eq!(
                    match rt::sys::fs::size(fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(rt::OneOf2::A(e)),
                    },
                    8
                );
                Ok(None)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(IoError { kind, path })) => Some(rt::sys::io(kind, &path)),
                Err(rt::OneOf2::B(Malformed { .. })) => Some(rt::sys::io(IoKind::Invalid, &file)),
            };
            rt::sys::fs::close(fd)?;
            if let Some(value) = &failed {
                return Err(value.clone().into());
            }
            let back: Vec<u8> = rt::sys::fs::read(&file)?;
            assert!(back.len() == 8 && back[4] == b'o' && back[5] == 0 && back[7] == 0);
            let r: Fd = rt::sys::fs::open(&file, OpenHow::Read)?;
            let refused: bool = match 'try_2: {
                match rt::sys::fs::truncate(r, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => true,
            };
            let kept: u64 = match rt::sys::fs::size(r) {
                Ok(v) => v,
                Err(IoError { .. }) => 0,
            };
            rt::sys::fs::close(r)?;
            assert!(refused && kept == 8);
            rt::sys::fs::remove_tree(&root)?;
            Ok(())
        }
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn fs_stats_a_descriptor_as_it_stats_the_path_inode_and_all() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_ops_stat_fd")?;
        let file: Str = rt::path::join(&root, "f.bin");
        {
            let _layer_5 = rt::sys::SystemFs::provide();

            rt::sys::write_text(&file, "hello world")?;
            let by_path: Stat = rt::sys::fs::stat(&file)?;
            let fd: Fd = rt::sys::fs::open(&file, OpenHow::Read)?;
            let failed: bool = match 'try_1: {
                let by_fd: Stat = match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert!(by_fd.kind == FileKind::File && by_path.kind == FileKind::File);
                assert!(by_fd.len == 11 && by_fd.len == by_path.len);
                assert!(matches!(by_fd.file_id(), Some(_)) && by_fd.file_id() == by_path.file_id());
                assert_eq!(by_fd.modified.ns, by_path.modified.ns);
                assert_eq!(by_fd.changed.ns, by_path.changed.ns);
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => true,
            };
            rt::sys::fs::close(fd)?;
            assert!(!failed);
            let reopened = rt::sys::fs::open(&file, OpenHow::ReadWrite)?;
            let stable = match 'try_2: {
                Ok((match rt::sys::fs::stat_fd(reopened) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                })
                .file_id()
                    == by_path.file_id())
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            rt::sys::fs::close(reopened)?;
            assert!(stable);
            {
                let dir: Fd = rt::sys::fs::open(&root, OpenHow::Read)?;
                let dir_ok: bool = match 'try_3: {
                    let dst: Stat = match rt::sys::fs::stat_fd(dir) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    assert!(
                        dst.kind == FileKind::Dir
                            && matches!(dst.file_id(), Some(_))
                            && dst.file_id()
                                == (match rt::sys::fs::stat(&root) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_3 Err(e),
                                })
                                .file_id()
                    );
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                rt::sys::fs::close(dir)?;
                assert!(dir_ok);
            }
            let bad: Fd = rt::os::from_raw(-1);
            let refused: bool = match 'try_4: {
                let _ = match rt::sys::fs::stat_fd(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => true,
            };
            let _ = rt::os::into_raw(bad);
            assert!(refused);
            rt::sys::fs::remove_tree(&root)?;
            Ok(())
        }
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn process_asks_after_a_pid_without_signalling_a_group_and_ignores_sigpipe() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            let mine: u32 = rt::sys::process::pid();
            rt::sys::process::kill(mine as u64, 0)?;
            rt::sys::process::ignore_sigpipe();
            rt::sys::process::ignore_sigpipe();
            assert!(
                (match 'try_1: {
                    match rt::sys::process::kill(0, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code == libc::EINVAL,
                })
            );
            assert!(
                (match 'try_2: {
                    match rt::sys::process::kill(rt::sys::PID_MAX + 1, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code == libc::EINVAL,
                })
            );
            assert!(
                (match 'try_3: {
                    match rt::sys::process::kill(rt::sys::PID_MAX, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code == libc::ESRCH,
                })
            );
        }
        {
            let _layer_6 = rt::sys::process::Test::provide();

            assert!(
                (match 'try_5: {
                    match rt::sys::process::kill(1, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code == libc::ESRCH,
                })
            );
            rt::sys::process::ignore_sigpipe();
            Ok(())
        }
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn fs_makes_nested_directories_sees_what_exists_and_removes_a_whole_tree() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_ops_tree")?;
        let deep: Str = rt::path::join(&root, "a/b/c");
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            assert!(rt::sys::fs::exists(&root)?);
            assert!(!rt::sys::fs::exists(&rt::path::join(&root, "missing"))?);
            assert!(!rt::sys::fs::exists("")?);
            rt::sys::fs::make_dir_all(&deep)?;
            rt::sys::fs::make_dir_all(&deep)?;
            rt::sys::fs::make_dir_all(&rt::path::join(&root, "a/b/"))?;
            assert!(rt::sys::fs::stat(&deep)?.kind == FileKind::Dir);
            let leaf: Str = rt::path::join(&deep, "f");
            rt::sys::write_text(&leaf, "x")?;
            rt::sys::write_text(&rt::path::join(&root, "a/g"), "y")?;
            assert!(rt::sys::fs::exists(&leaf)?);
            assert!(!rt::sys::fs::exists(&rt::path::join(
                &leaf,
                "under-a-file"
            ))?);
            assert!(
                (match 'try_1: {
                    match rt::sys::fs::make_dir_all(&rt::path::join(&leaf, "d")) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotDir || kind == IoKind::Exists,
                })
            );
            assert!(
                (match 'try_2: {
                    match rt::sys::fs::make_dir_all(&leaf) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => kind == IoKind::Exists && path == leaf,
                })
            );
            rt::sys::fs::remove_tree(&leaf)?;
            assert!(!rt::sys::fs::exists(&leaf)?);
            rt::sys::fs::remove_tree(&rt::path::join(&root, "a"))?;
            assert!(!rt::sys::fs::exists(&rt::path::join(&root, "a"))?);
            rt::sys::fs::remove_tree(&rt::path::join(&root, "a"))?;
            assert_eq!(rt::sys::fs::list(&root)?.len() as u64, 0);
            rt::sys::fs::remove_tree(&root)?;
            assert!(!rt::sys::fs::exists(&root)?);
            Ok(())
        }
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn memory_fs_makes_nested_directories_sees_what_exists_and_removes_a_whole_tree() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::MemFs::provide();

        assert!(rt::sys::fs::exists("/")? && rt::sys::fs::exists(".")?);
        assert!(!rt::sys::fs::exists("/a")? && !rt::sys::fs::exists("")?);
        rt::sys::fs::make_dir_all("/a/b/c")?;
        rt::sys::fs::make_dir_all("/a/b/c/")?;
        rt::sys::fs::make_dir_all("/a//b")?;
        rt::sys::fs::make_dir_all("rel/x")?;
        assert!(rt::sys::fs::stat("/a/b/c")?.kind == FileKind::Dir);
        assert!(rt::sys::fs::exists("rel/x")?);
        rt::sys::fs::write("/a/b/c/f", &vec![1])?;
        rt::sys::fs::write("/a/g", &vec![2])?;
        rt::sys::fs::write("/ab", &vec![3])?;
        assert!(rt::sys::fs::exists("/a/b/c/f")? && rt::sys::fs::exists("/a/b/c/")?);
        assert!(rt::sys::fs::exists("/a/g")? && !rt::sys::fs::exists("/a/g/")?);
        assert!(
            (match 'try_1: {
                match rt::sys::fs::make_dir_all("/a/g/d") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => kind == IoKind::Exists && path == "/a/g",
            })
        );
        rt::sys::fs::remove_tree("/a/g")?;
        assert!(!rt::sys::fs::exists("/a/g")?);
        rt::sys::fs::remove_tree("/a")?;
        assert!(
            !rt::sys::fs::exists("/a")?
                && !rt::sys::fs::exists("/a/b")?
                && !rt::sys::fs::exists("/a/b/c/f")?
        );
        assert!(rt::sys::fs::exists("/ab")?);
        rt::sys::fs::remove_tree("/a")?;
        assert!(
            (match 'try_2: {
                match rt::sys::fs::remove_tree("/") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::IsDir,
            })
        );
        let names: Vec<DirEntry> = rt::sys::fs::list("/")?;
        assert!(names.len() == 1 && names[0].name == "ab");
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn memfs_and_simfs_visit_each_directory_before_a_parent_step() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::sys_ops_tests::verify_parent_steps()?;
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::sys_ops_tests::verify_parent_steps()?;
            Ok(())
        }
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn memory_and_empty_fs_have_no_descriptors_so_stat_fd_size_read_at_and_truncate_fail_invalid() {
    rt::testing::check(|| {
        let mut kinds: Vec<IoKind> = Vec::new();
        let fd: Fd = rt::os::from_raw(-1);
        let mut into: Bytes = Bytes::with_capacity(4);
        {
            let _layer_4 = rt::sys::MemFs::provide();

            match 'try_1: {
                let _ = match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            };
            match 'try_2: {
                let _ = match rt::sys::fs::size(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            };
            match 'try_3: {
                let _ = match rt::sys::fs::read_at(fd, 0, 4, &mut into) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            };
            match rt::sys::fs::truncate(fd, 0) {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            }
        }
        {
            let _layer_8 = rt::sys::fs::Empty::provide();

            match 'try_5: {
                let _ = match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            };
            match 'try_6: {
                let _ = match rt::sys::fs::size(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            };
            match 'try_7: {
                let _ = match rt::sys::fs::read_at(fd, 0, 4, &mut into) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(())
            } {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            };
            match rt::sys::fs::truncate(fd, 0) {
                Ok(()) => {}
                Err(IoError { kind, .. }) => kinds.push(kind),
            }
        }
        let _ = rt::os::into_raw(fd);
        assert!(kinds.len() == 8 && into.is_empty());
        for &k in kinds.iter() {
            assert!(k == IoKind::Invalid);
        }
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn empty_fs_has_only_its_roots_and_refuses_every_tree_mutation() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::fs::Empty::provide();

        assert!(rt::sys::fs::exists("/")? && !rt::sys::fs::exists("/x")?);
        rt::sys::fs::make_dir_all("/")?;
        assert!(
            (match 'try_1: {
                match rt::sys::fs::make_dir_all("/x/y") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            })
        );
        assert!(
            (match 'try_2: {
                match rt::sys::fs::remove_tree("/x") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            })
        );
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn env_reads_variables_rejects_nul_names_without_failing_and_names_the_host() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemEnv::provide();

        assert!(matches!(rt::sys::env::var("PATH"), Some(_)));
        assert!(matches!(
            rt::sys::env::var("BLOOD_SYS_OPS_TESTS_DEFINITELY_UNSET_99182"),
            None
        ));
        assert!(matches!(rt::sys::env::var("A\0B"), None));
        let host: Str = rt::sys::env::hostname()?;
        assert!(!host.is_empty() && !host.contains("\0"));
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn read_to_end_caps_initial_st_size_pre_allocation_at_16_mib_on_a_1_gib_sparse_file() {
    rt::testing::check(|| {
        let dir: Str = rt::os::temp_dir("/tmp", "b2_sparse_cap")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "sparse.bin");
            let huge: i64 = 1_073_741_824;
            let wfd: Fd = match rt::os::open(
                &path,
                rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC,
                384,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
            let _ = match rt::raw::sys::sparse_seek_sys::ftruncate(wfd.raw, huge) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _ = match rt::raw::sys::sparse_seek_sys::lseek(wfd.raw, huge - 5, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::write_all(wfd, b"hello") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _ = match rt::raw::sys::sparse_seek_sys::lseek(wfd.raw, huge - 5, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(rt::os::regular_file_size(wfd), huge as u64);
            let saved_stdin: i32 = match rt::raw::sys::sparse_seek_sys::dup(0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let _ = match rt::raw::sys::sparse_seek_sys::dup2(wfd.raw, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                {
                    let _layer_3 = rt::sys::SystemFs::provide();

                    assert!(
                        matches!(rt::sys::stdio::stdin_stat(), Some(st) if matches!(st.kind, FileKind::File) && st.len == huge as u64)
                    );
                }
                let mut out: Bytes = Bytes::new();
                match rt::os::read_stdin(&mut out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert!(
                    out.len() == 5
                        && (match bytes_to_str(&out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        }) == "hello"
                );
                assert!((out.capacity() as u64) <= 16_777_216 + 16_384);
                Ok(())
            };
            {
                let _ = rt::raw::sys::sparse_seek_sys::dup2(saved_stdin, 0);
                rt::os::close_quiet(rt::os::from_raw(saved_stdin));
            }
            end_2__
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn uname_s_nodename_is_read_at_the_target_s_offset_up_to_its_nul() {
    rt::testing::check(|| {
        let at: u64 = if cfg!(target_os = "linux") { 65 } else { 256 };
        let mut name: UtsName = UtsName { bytes: [0u8; 1536] };
        name.bytes[0] = 88;
        name.bytes[at as usize] = 98;
        name.bytes[(at + 1) as usize] = 111;
        name.bytes[(at + 2) as usize] = 120;
        assert_eq!(&*rt::sys::uts_nodename(name)?, "box");
        let none: UtsName = UtsName { bytes: [0u8; 1536] };
        assert_eq!(&*rt::sys::uts_nodename(none)?, "");
        name.bytes[(at + 3) as usize] = 255;
        assert!(
            (match 'try_1: {
                let _ = match rt::sys::uts_nodename(name) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            })
        );
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn process_names_its_own_pid_and_the_fake_process_is_pid_1() {
    rt::testing::check(|| {
        let mine: u32 = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::process::pid()
        };
        let raw: u32 = rt::os::current_pid();
        assert!(mine > 0 && mine == raw);
        let fake: u32 = {
            let _layer_2 = rt::sys::process::Test::provide();

            rt::sys::process::pid()
        };
        assert_eq!(fake, 1);
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
/// A symlink whose target is not valid UTF-8 must fail `Fs.resolve` with `Invalid` instead of
/// being mistaken for a plain (non-symlink) component because both used `EINVAL`.
#[test]
#[cfg(test)]
fn fs_resolve_refuses_non_utf_8_symlink_target_and_embedded_nul_with_invalid() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_ops_badlink")?;
        let end_1__ = 'defer_1: {
            {
                let _layer_6 = rt::sys::SystemFs::provide();

                let nul_kind: Option<IoKind> = match 'try_2: {
                    let _ = match rt::sys::fs::resolve(&rt::path::join(&root, "a\0b")) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(nul_kind, Some(IoKind::Invalid)));
                {
                    let link: Str = rt::path::join(&root, "bad_utf8_link");
                    let mut cmd: Command = rt::sys::command("/bin/sh");
                    rt::sys::arg(&mut cmd, "-c");
                    rt::sys::arg(&mut cmd, "ln -s \"$(printf '/nonexistent/\\377')\" \"$1\"");
                    rt::sys::arg(&mut cmd, "sh");
                    rt::sys::arg(&mut cmd, &link.clone());
                    let mk: Output = {
                        let _layer_3 = rt::sys::SystemProcess::provide();

                        match rt::sys::process::run_status(&cmd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }
                    };
                    assert!(matches!(mk.status, Exit::Code(0)));
                    let bad_link_kind: Option<IoKind> = match 'try_4: {
                        let _ = match rt::sys::fs::resolve(&link.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => Some(kind),
                    };
                    assert!(matches!(bad_link_kind, Some(IoKind::Invalid)));
                    // Reading the raw link also stays Invalid (EINVAL).
                    // Reading the raw link also stays Invalid (EINVAL).
                    let read_kind: Option<IoKind> = match 'try_5: {
                        let _ = match rt::sys::fs::read_link(&link.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => Some(kind),
                    };
                    assert!(matches!(read_kind, Some(IoKind::Invalid)));
                    Ok(())
                }
            }
        };
        let _ = match 'try_7: {
            Ok({
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                0i32
            })
        } {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        end_1__
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn stat_meta_saturates_extreme_posix_timestamps_instead_of_trapping_on_overflow() {
    rt::testing::check(|| {
        let layout: StatLayout = rt::sys::stat_layout();
        let max_i64: i64 = 9223372036854775807;
        let min_i64: i64 = -9223372036854775807 - 1;
        let mut hi: CStat = rt::sys::zero_stat();
        hi.words[layout.mtime_at as usize] = 16725225600; // year 2500
        hi.words[(layout.mtime_at + 1) as usize] = 123;
        assert_eq!(rt::sys::stat_meta(hi).modified.ns, max_i64);
        let mut edge_hi: CStat = rt::sys::zero_stat();
        edge_hi.words[layout.mtime_at as usize] = 9223372036;
        edge_hi.words[(layout.mtime_at + 1) as usize] = 854775808;
        assert_eq!(rt::sys::stat_meta(edge_hi).modified.ns, max_i64);
        let mut lo: CStat = rt::sys::zero_stat();
        lo.words[layout.mtime_at as usize] = -20000000000;
        lo.words[(layout.mtime_at + 1) as usize] = 0;
        assert_eq!(rt::sys::stat_meta(lo).modified.ns, min_i64);
        let mut exact_min: CStat = rt::sys::zero_stat();
        exact_min.words[layout.mtime_at as usize] = -9223372037;
        exact_min.words[(layout.mtime_at + 1) as usize] = 145224192;
        assert_eq!(rt::sys::stat_meta(exact_min).modified.ns, min_i64);
        let mut above_min: CStat = rt::sys::zero_stat();
        above_min.words[layout.mtime_at as usize] = -9223372037;
        above_min.words[(layout.mtime_at + 1) as usize] = 145224193;
        assert_eq!(rt::sys::stat_meta(above_min).modified.ns, min_i64 + 1);
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn mkdir_all_and_replace_file_reject_embedded_nul_upfront_without_partial_writes_and_read_at_checks_off_t()
 {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_ops_nul")?;
        let end_1__ = 'defer_1: {
            {
                let _layer_7 = rt::sys::SystemFs::provide();

                let partial: Str = rt::path::join(&root, "must_not_exist");
                let bad_dir: Str = rt::path::join(&partial, "bad\0leaf");
                let mk_err: Option<IoKind> = match 'try_2: {
                    match rt::sys::fs::make_dir_all(&bad_dir) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(mk_err, Some(IoKind::Invalid)));
                assert!(
                    !(match rt::sys::fs::exists(&partial) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                // Consecutive slashes work cleanly.
                // Consecutive slashes work cleanly.
                let dbl: Str = rt::path::join(&root, "x//y///z");
                match rt::sys::fs::make_dir_all(&dbl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match rt::sys::fs::stat(&rt::path::join(&root, "x/y/z")) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind
                        == FileKind::Dir
                );
                // Long filename with embedded NUL past the temp_name truncation point fails Invalid cleanly.
                // Long filename with embedded NUL past the temp_name truncation point fails Invalid cleanly.
                let mut long_leaf: Str = Str::new();
                for _i in 0u64..230 {
                    long_leaf.push_str("a");
                }
                long_leaf.push_str("\0evil");
                let bad_file: Str = rt::path::join(&root, &long_leaf);
                let wr_err: Option<IoKind> = match 'try_4: {
                    match rt::sys::write_text(&bad_file, "payload") {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(wr_err, Some(IoKind::Invalid)));
                // read_at rejects offsets above i64::MAX (even for len == 0) before reserving buffer space.
                // read_at rejects offsets above i64::MAX (even for len == 0) before reserving buffer space.
                let f: Str = rt::path::join(&root, "ok.bin");
                match rt::sys::write_text(&f, "abc") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let fd: Fd = match rt::sys::fs::open(&f, OpenHow::Read) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut buf: Bytes = Bytes::with_capacity(4);
                let ra0: Option<IoKind> = match 'try_5: {
                    let _ = match rt::sys::fs::read_at(fd, rt::sys::MAX_FILE_LEN + 1, 0, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                let ra1: Option<IoKind> = match 'try_6: {
                    let _ = match rt::sys::fs::read_at(fd, rt::sys::MAX_FILE_LEN + 1, 16, &mut buf)
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                match rt::sys::fs::close(fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(ra0, Some(IoKind::Invalid)));
                assert!(matches!(ra1, Some(IoKind::Invalid)));
                assert_eq!(buf.len() as u64, 0);
                Ok(())
            }
        };
        let _ = match 'try_8: {
            Ok({
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                0i32
            })
        } {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        end_1__
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn mkdir_all_fast_path_accepts_existing_dirs_dir_symlinks_and_dangling_symlinks_and_rejects_files()
{
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_ops_mkdir_all")?;
        let end_1__ = 'defer_1: {
            {
                let nested: Str = rt::path::join(&root, "a/b/c");
                match rt::os::mkdir_all(&nested) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(
                    rt::sys::stat_meta(match rt::os::lstat(&nested) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                match rt::os::mkdir_all(&nested) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::str_concat(&nested, "/")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::str_concat(&nested, "///")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dir: Str = rt::path::join(&root, "dir");
                match rt::os::mkdir_all(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let link_dir: Str = rt::path::join(&root, "link_dir");
                match rt::os::symlink(&dir, &link_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&link_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::str_concat(&link_dir, "/")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dangling_target: Str = rt::path::join(&root, "missing_target");
                let dangling_link: Str = rt::path::join(&root, "dangling");
                match rt::os::symlink(&dangling_target, &dangling_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&dangling_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(&rt::str_concat(&dangling_link, "/")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(
                    rt::sys::stat_meta(match rt::os::lstat(&dangling_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Symlink
                ));
                let mut missing_st: CStat = rt::sys::zero_stat();
                assert_eq!(
                    rt::os::lstat_code(&dangling_target, &mut missing_st),
                    libc::ENOENT
                );
                let file: Str = rt::path::join(&root, "file");
                {
                    let _layer_2 = rt::sys::SystemFs::provide();

                    match rt::sys::write_text(&file, "x") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                }
                let file_err: i32 = match 'try_3: {
                    match rt::os::mkdir_all(&file) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(file_err, libc::EEXIST);
                let file_child: Str = rt::path::join(&file, "child");
                let file_child_err: i32 = match 'try_4: {
                    match rt::os::mkdir_all(&file_child) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(file_child_err, libc::EEXIST);
                {
                    let _layer_5 = rt::sys::SystemFs::provide();

                    assert!(
                        !(match rt::sys::fs::exists(&file_child) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                    );
                }
                let dangling_child: Str = rt::path::join(&dangling_link, "child");
                let dangling_child_err: i32 = match 'try_6: {
                    match rt::os::mkdir_all(&dangling_child) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(dangling_child_err, libc::ENOENT);
                {
                    let _layer_7 = rt::sys::SystemFs::provide();

                    assert!(
                        !(match rt::sys::fs::exists(&dangling_child) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                    );
                }
                assert!(matches!(
                    rt::sys::stat_meta(match rt::os::lstat(&dangling_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Symlink
                ));
                let mut target_st: CStat = rt::sys::zero_stat();
                assert_eq!(
                    rt::os::lstat_code(&dangling_target, &mut target_st),
                    libc::ENOENT
                );
                match rt::os::mkdir_all("/") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all("////") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // Borrowed view slices (parent view and trailing slash) must not escape mkdir_all.
                // Borrowed view slices (parent view and trailing slash) must not escape mkdir_all.
                let nested_path: Str = rt::path::join(&root, "view/file");
                let Some(nested_view) =
                    rt::path::parent_view_in(rt::path::host_flavor(), &nested_path)
                else {
                    break 'defer_1 Err(Errno { code: libc::EINVAL }.into());
                };
                match rt::os::mkdir_all(nested_view) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::mkdir_all(nested_view) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let nested_dir: Str = rt::path::join(&root, "view");
                assert!(matches!(
                    rt::sys::stat_meta(match rt::os::lstat(&nested_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                let trailing: Str = rt::path::join(&root, "slash_view/");
                let slash_view = &trailing[..trailing.len()];
                match rt::os::mkdir_all(slash_view) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let slash_dir: Str = rt::path::join(&root, "slash_view");
                assert!(matches!(
                    rt::sys::stat_meta(match rt::os::lstat(&slash_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                Ok(())
            }
        };
        let _ = match 'try_8: {
            Ok({
                match rt::os::remove_all(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                0i32
            })
        } {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        end_1__
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn mkdir_all_creates_a_missing_leaf_through_a_symlink_and_preserves_parent_steps() {
    rt::testing::check(|| {
        let root = rt::os::temp_dir("/tmp", "mkdir_leaf")?;
        let end_1__ = 'defer_1: {
            match rt::os::mkdir_all(&rt::text(&[&root, &"/real/sub"])) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::symlink("real/sub", &rt::text(&[&root, &"/link"])) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::os::mkdir_all(&rt::text(&[&root, &"/link/../leaf///"])) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(matches!(
                rt::sys::stat_meta(match rt::os::lstat(&rt::text(&[&root, &"/real/leaf"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .kind,
                FileKind::Dir
            ));
            assert!(
                !(match rt::os::exists(&rt::text(&[&root, &"/leaf"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            // A missing step before ".." must still be created.
            // A missing step before ".." must still be created.
            match rt::os::mkdir_all(&rt::text(&[&root, &"/missing/../other"])) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::os::exists(&rt::text(&[&root, &"/missing"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                (match rt::os::exists(&rt::text(&[&root, &"/other"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            if rt::os::current_euid() != Some(0) {
                match rt::os::mkdir(&rt::text(&[&root, &"/readonly"]), 365) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }; // 0555
                let err = match 'try_2: {
                    match rt::os::mkdir_all(&rt::text(&[&root, &"/readonly/leaf"])) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                };
                assert_eq!(err, libc::EACCES);
                assert!(
                    !(match rt::os::exists(&rt::text(&[&root, &"/readonly/leaf"])) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
            };
            Ok(())
        };
        let _ = rt::os::remove_all(&root).ok();
        end_1__
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn mkdir_all_handles_windows_verbatim_prefix_fast_path_and_incomplete_prefixes() {
    rt::testing::check(|| Ok(()));
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn win_env_var_handles_5_unit_271_unit_stack_boundary_400_unit_heap_spill_empty_and_unset_values_on_windows()
 {
    rt::testing::check(|| {
        assert_eq!(rt::sys_ops_tests::verify_win_env_stack_boundaries(), 0);
        Ok(())
    });
}

// std/sys/sys_ops_tests.blood
#[test]
#[cfg(test)]
fn iokind_is_interrupted_and_ioerror_is_interrupted_match_eintr_only() {
    rt::testing::check(|| {
        assert!(IoKind::Other(libc::EINTR).is_interrupted());
        assert!(!IoKind::Other(libc::EINTR + 1).is_interrupted());
        assert!(!IoKind::Other(libc::EAGAIN).is_interrupted());
        assert!(!IoKind::WouldBlock.is_interrupted());
        assert!(!IoKind::NotFound.is_interrupted());
        assert!(!IoKind::TimedOut.is_interrupted());
        assert!(rt::sys::io_of(libc::EINTR, "poll").is_interrupted());
        assert!(
            !(IoError {
                kind: IoKind::Other(0),
                path: Str::new()
            })
            .is_interrupted()
        );
        assert!(
            !(IoError {
                kind: IoKind::BrokenPipe,
                path: Str::lit("sock")
            })
            .is_interrupted()
        );
        Ok(())
    });
}
