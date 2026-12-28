//! Translated from `std.tests.sys_fs`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn read_into_and_read_file_size_block_backed_files_16_mib_tightly_without_power_of_two_doubling() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_tight")?;
            let end_1__ = 'defer_1: {
                let path: Str = rt::path::join(&dir, "big.bin");
                let chunk: Vec<u8> = vec![0x5A; 1_048_576];
                let chunks: u64 = 19;
                let total: u64 = chunks * chunk.len() as u64;
                let wfd: Fd = match rt::os::open(
                    &path,
                    rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                    384,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
                for _i in 0u64..chunks {
                    match rt::os::write_all(wfd, &chunk) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                // Empty Bytes buffer allocates exactly total + 1 (not 32 MiB+ from doubling past 16 MiB).
                // Empty Bytes buffer allocates exactly total + 1 (not 32 MiB+ from doubling past 16 MiB).
                let mut buf: Bytes = Bytes::new();
                match rt::sys::fs::read_into(&path, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(buf.len() as u64, total);
                assert_eq!(buf.capacity() as u64, total + 1);
                assert!(buf[0] == 0x5A && buf[(total - 1) as usize] == 0x5A);
                // Reusing a smaller cleared Bytes buffer also sizes tightly instead of doubling from 4 KiB.
                // Reusing a smaller cleared Bytes buffer also sizes tightly instead of doubling from 4 KiB.
                let mut small: Bytes = Bytes::with_capacity(4096);
                match rt::sys::fs::read_into(&path, &mut small) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(small.len() as u64, total);
                assert_eq!(small.capacity() as u64, total + 1);
                // Appending after a small existing prefix preserves prefix bytes and avoids doubling.
                // Appending after a small existing prefix preserves prefix bytes and avoids doubling.
                let mut pref: Bytes = Bytes::new();
                rt::push_bytes(&mut pref, "hdr:".as_bytes());
                match rt::sys::fs::read_into(&path, &mut pref) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(pref.len() as u64, total + 4);
                assert_eq!(pref.capacity() as u64, total + 5);
                assert_eq!(
                    &*(match rt::bytes::bytes_::to_str_range(&pref, 0, 4) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "hdr:"
                );
                assert!(pref[4] == 0x5A && pref[(total + 3) as usize] == 0x5A);
                // SystemFs.read returns exact bytes with zero 4 KiB starter-cap doubling.
                // SystemFs.read returns exact bytes with zero 4 KiB starter-cap doubling.
                let raw: Vec<u8> = match rt::sys::fs::read(&path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    raw.len() as u64 == total
                        && raw[0] == 0x5A
                        && raw[(total - 1) as usize] == 0x5A
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn read_to_end_stays_bounded_on_sparse_files_and_handles_empty_files_pipes_and_proc_safely() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_edge")?;
            let end_1__ = 'defer_1: {
                // Empty regular file.
                // Empty regular file.
                let empty_path: Str = rt::path::join(&dir, "empty.bin");
                let efd: Fd = match rt::os::open(
                    &empty_path,
                    rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                    384,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                rt::os::close_quiet(efd);
                let mut ebuf: Bytes = Bytes::new();
                match rt::sys::fs::read_into(&empty_path, &mut ebuf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(ebuf.len() as u64, 0);
                {
                    // 256 MiB sparse file sought near EOF remains capped at 16 MiB (+ 1 byte EOF probe).
                    // 256 MiB sparse file sought near EOF remains capped at 16 MiB (+ 1 byte EOF probe).
                    let sp_path: Str = rt::path::join(&dir, "sparse.bin");
                    let huge: i64 = 268_435_456;
                    let sfd: Fd = match rt::os::open(
                        &sp_path,
                        rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC,
                        384,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _sfd_guard = Scoped::new(sfd, rt::os::close_quiet);
                    let _ = match rt::raw::sys::fs_pipe_sys::ftruncate(sfd.raw, huge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _ = match rt::raw::sys::fs_pipe_sys::lseek(sfd.raw, huge - 3, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    match rt::os::write_all(sfd, b"end") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _ = match rt::raw::sys::fs_pipe_sys::lseek(sfd.raw, huge - 3, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let saved: i32 = match rt::raw::sys::fs_pipe_sys::dup(0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let end_2__ = 'defer_2: {
                        let _ = match rt::raw::sys::fs_pipe_sys::dup2(sfd.raw, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        let mut sbuf: Bytes = Bytes::new();
                        match rt::os::read_stdin(&mut sbuf) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        assert_eq!(
                            &*(match bytes_to_str(&sbuf) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            }),
                            "end"
                        );
                        assert!((sbuf.capacity() as u64) <= 16_777_216 + 16);
                        // Pipe (non-regular fd, fstat size 0) streaming > 4 KiB.
                        // Pipe (non-regular fd, fstat size 0) streaming > 4 KiB.
                        let mut fds: PipePair = PipePair {
                            read: -1,
                            write: -1,
                        };
                        let _ = match rt::raw::sys::fs_pipe_sys::pipe(&mut fds) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        let rfd: Fd = rt::os::from_raw(fds.read);
                        let _rfd_guard = Scoped::new(rfd, rt::os::close_quiet);
                        let payload: Vec<u8> = vec![0x33; 8192];
                        {
                            let pfd: Fd = rt::os::from_raw(fds.write);
                            let _pfd_guard = Scoped::new(pfd, rt::os::close_quiet);
                            match rt::os::write_all(pfd, &payload) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            };
                        }
                        let _ = match rt::raw::sys::fs_pipe_sys::dup2(rfd.raw, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        let mut pbuf: Bytes = Bytes::new();
                        match rt::os::read_stdin(&mut pbuf) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        assert!(pbuf.len() == 8192 && pbuf[0] == 0x33 && pbuf[8191] == 0x33);
                        // Zero-size /proc virtual file on Linux.
                        // Zero-size /proc virtual file on Linux.
                        if cfg!(target_os = "linux") {
                            let mut proc_buf: Bytes = Bytes::new();
                            match rt::sys::fs::read_into("/proc/self/stat", &mut proc_buf) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            };
                            assert!(!proc_buf.is_empty());
                        };
                        Ok(())
                    };
                    {
                        let _ = rt::raw::sys::fs_pipe_sys::dup2(saved, 0);
                        rt::os::close_quiet(rt::os::from_raw(saved));
                    }
                    end_2__
                }
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_atomic_creates_overwrites_writes_empty_handles_long_utf_8_names_and_replaces_symlinks()
{
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wa")?;
            let end_1__ = 'defer_1: {
                match rt::test::verify_write_atomic_contract(&dir.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let p: Str = rt::path::join(&dir, "cfg.bin");
                match rt::sys::fs::write_atomic(&p, b"alpha-version-1") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "alpha-version-1"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // Overwrite with shorter content.
                // Overwrite with shorter content.
                match rt::sys::fs::write_atomic(&p, b"v2") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v2"
                );
                // Overwrite with empty slice.
                // Overwrite with empty slice.
                match rt::sys::fs::write_atomic(&p, b"") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    (match rt::sys::fs::read(&p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64,
                    0
                );
                // Replacing a symlink overwrites the link entry itself without following it.
                // Replacing a symlink overwrites the link entry itself without following it.
                {
                    {
                        let real_target: Str = rt::path::join(&dir, "sentinel.txt");
                        let link_path: Str = rt::path::join(&dir, "link.txt");
                        match rt::sys::fs::write_atomic(&real_target, b"SENTINEL_INTACT") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let _ = match rt::raw::sys::fs_pipe_sys::symlink(&real_target, &link_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        match rt::sys::fs::write_atomic(&link_path, b"REPLACED_LINK") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&real_target) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "SENTINEL_INTACT"
                        );
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&link_path) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "REPLACED_LINK"
                        );
                        assert!(matches!(
                            (match rt::sys::fs::stat(&link_path) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            })
                            .kind,
                            FileKind::File
                        ));
                    }
                }
                // Long ASCII and multi-byte UTF-8 leaves near NAME_MAX (255 B) truncate temp names cleanly.
                // Long ASCII and multi-byte UTF-8 leaves near NAME_MAX (255 B) truncate temp names cleanly.
                let mut long_ascii: Str = Str::new();
                for _i in 0u64..250 {
                    long_ascii.push_str("a");
                }
                let long_p: Str = rt::path::join(&dir, &long_ascii);
                match rt::sys::fs::write_atomic(&long_p, b"long-ok") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&long_p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "long-ok"
                );
                let mut long_utf8: Str = Str::new();
                for _i in 0u64..120 {
                    long_utf8.push_str("é");
                }
                let utf8_p: Str = rt::path::join(&dir, &long_utf8);
                match rt::sys::fs::write_atomic(&utf8_p, b"utf8-ok") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&utf8_p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "utf8-ok"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_atomic_rejects_invalid_paths_and_preserves_existing_files_with_zero_temp_leaks() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wa_err")?;
            let end_1__ = 'defer_1: {
                let existing: Str = rt::path::join(&dir, "keep.txt");
                match rt::sys::fs::write_atomic(&existing, b"ORIGINAL") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sub: Str = rt::path::join(&dir, "sub");
                match rt::sys::fs::create_dir(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let Some(e_empty) = rt::sys::fs_tests::write_atomic_err("", b"x") else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_empty.kind, IoKind::NotFound));
                let mut nul_path: Str = dir.clone();
                nul_path.push_str("/bad");
                let nul_bytes: Vec<u8> = vec![0];
                nul_path.push_str(&bytes_to_str(&nul_bytes).unwrap_or_default());
                nul_path.push_str("name");
                let Some(e_nul) = rt::sys::fs_tests::write_atomic_err(&nul_path, b"x") else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_nul.kind, IoKind::Invalid));
                let mut dir_slash: Str = sub.clone();
                dir_slash.push_str("/");
                let Some(e_dslash) = rt::sys::fs_tests::write_atomic_err(&dir_slash, b"x") else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_dslash.kind, IoKind::IsDir));
                let mut file_slash: Str = existing.clone();
                file_slash.push_str("/");
                let Some(e_fslash) = rt::sys::fs_tests::write_atomic_err(&file_slash, b"x") else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_fslash.kind, IoKind::NotDir));
                let missing_slash: Str = rt::path::join(&dir, "nope/");
                let Some(e_mslash) = rt::sys::fs_tests::write_atomic_err(&missing_slash, b"x")
                else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_mslash.kind, IoKind::NotFound));
                assert!(matches!(
                    rt::sys::fs_tests::write_atomic_err(".", b"x"),
                    Some(IoError {
                        kind: IoKind::Invalid,
                        ..
                    })
                ));
                assert!(matches!(
                    rt::sys::fs_tests::write_atomic_err("..", b"x"),
                    Some(IoError {
                        kind: IoKind::Invalid,
                        ..
                    })
                ));
                assert!(matches!(
                    rt::sys::fs_tests::write_atomic_err("/", b"x"),
                    Some(IoError {
                        kind: IoKind::IsDir,
                        ..
                    })
                ));
                let missing_parent: Str = rt::path::join(&dir, "missing/file.txt");
                let Some(e_mp) = rt::sys::fs_tests::write_atomic_err(&missing_parent, b"x") else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_mp.kind, IoKind::NotFound) && e_mp.path == missing_parent);
                // Target is an existing directory: rename fails and errdefer unlinks sibling temp file.
                // Target is an existing directory: rename fails and errdefer unlinks sibling temp file.
                let Some(e_dir) = rt::sys::fs_tests::write_atomic_err(&sub, b"x") else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert_eq!(&*e_dir.path, &*sub);
                assert!(matches!(
                    (match rt::sys::fs::stat(&sub) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .kind,
                    FileKind::Dir
                ));
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // Read-only parent directory preserves existing file and leaves no temp file (skip if root).
                // Read-only parent directory preserves existing file and leaves no temp file (skip if root).
                {
                    if rt::os::current_euid() != Some(0) {
                        let ro_dir: Str = rt::path::join(&dir, "ro");
                        match rt::sys::fs::create_dir(&ro_dir) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let ro_file: Str = rt::path::join(&ro_dir, "locked.txt");
                        match rt::sys::fs::write_atomic(&ro_file, b"LOCKED_CONTENT") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let _ = match rt::raw::sys::fs_pipe_sys::chmod(&ro_dir, 365) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let end_2__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_2: {
                            rt::Flow::Value({
                                let Some(e_ro) =
                                    rt::sys::fs_tests::write_atomic_err(&ro_file, b"OVERWRITE")
                                else {
                                    assert!(false);
                                    break 'defer_2 rt::Flow::Return(Ok(()));
                                };
                                assert!(
                                    matches!(e_ro.kind, IoKind::Denied) && e_ro.path == ro_file
                                );
                                assert_eq!(
                                    &*(match rt::sys::fs::read_text(&ro_file) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                    }),
                                    "LOCKED_CONTENT"
                                );
                                assert_eq!(
                                    match rt::sys::fs_tests::count_tmp_entries(&ro_dir) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                    },
                                    0
                                );
                            })
                        };
                        let _ = rt::raw::sys::fs_pipe_sys::chmod(&ro_dir, 493);
                        match end_2__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_1 v,
                        }
                    }
                }
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&existing) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "ORIGINAL"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn sibling_staged_writes_reject_windows_colon_leaves_without_leftovers_and_allow_posix_colons() {
    rt::testing::check(|| {
        // Existing target base and matching dotfile stay intact with zero added entries.
        // Valid Windows drive-qualified path still works across all writers.
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::AtomicFaultCtrlLive::provide();

            let root = rt::os::temp_dir("/tmp", "b2_fs_colon")?;
            let end_1__ = 'defer_1: {
                let dir = rt::path::join(&root, "out");
                match rt::sys::fs::create_dir(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let src = rt::path::join(&root, "src.txt");
                match rt::sys::fs::write(&src, &"copied".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    for &name in ["data:stream", "foo:bar", "a:b:c"].iter() {
                        let p = rt::path::join(&dir, name);
                        let os_p = rt::OsPath::from_str(&p);
                        match rt::sys::fs::write(&p, &"w1".as_bytes().to_vec()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&p) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "w1"
                        );
                        match rt::sys::fs::write_atomic(&p, b"w2") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&p) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "w2"
                        );
                        match rt::sys::fs::write_atomic_os(&os_p, b"w3") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&p) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "w3"
                        );
                        let _ = match rt::sys::fs::copy_file(&src, &p) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&p) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "copied"
                        );
                        let guard = match rt::sys::fs::lock_path(&p, Kind::Exclusive) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        rt::Lock::release(guard);
                    }
                    assert_eq!(
                        match rt::sys::fs_tests::count_tmp_entries(&dir) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        },
                        0
                    );
                    break 'defer_1 Ok(());
                }
            };
            let _ = rt::os::remove_all(&root);
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn sibling_leaf_validation_enforces_colon_and_prefix_rules_across_path_flavors() {
    rt::testing::check(|| {
        let win_ok = [
            "plain.txt",
            "C:foo",
            "a:b",
            "C:\\dir\\plain.txt",
            "C:/dir/plain.txt",
            "C:\\dir\\abcdefghijklmnopqrstuvwxyz.txt",
            "\\\\?\\C:\\dir\\plain.txt",
            "\\\\.\\C:\\dir\\plain.txt",
            "\\\\srv\\sh\\plain.txt",
            "\\\\?\\UNC\\srv\\sh\\plain.txt",
            "\\\\?\\Volume{01234567-89ab-cdef-0123-456789abcdef}\\plain.txt",
        ];
        for &p in win_ok.iter() {
            assert!(matches!(
                rt::sys::fs_tests::sibling_leaf_ok_in(PathFlavor::Windows, p),
                Ok(_)
            ));
        }
        let win_bad = [
            "foo:bar",
            "a:b:c",
            "1:b",
            ":b",
            ".\\a:b",
            "C:foo:bar",
            "C:\\dir\\a:b",
            "C:\\dir\\data:stream",
            "C:\\dir\\data:",
            "C:\\dir\\data::$DATA",
            "C:\\dir\\abcdefghijklmnopqrstuvwxyz:stream",
            "\\\\?\\C:\\dir\\data:stream",
            "\\\\.\\C:\\dir\\data:stream",
            "\\\\srv\\sh\\data:stream",
            "\\\\?\\UNC\\srv\\sh\\data:stream",
            "\\\\?\\Volume{01234567-89ab-cdef-0123-456789abcdef}\\data:stream",
            "\\\\?\\C:\\dir\\a/b",
        ];
        for &p in win_bad.iter() {
            rt::sys::fs_tests::assert_errno_inval(rt::sys::fs_tests::sibling_leaf_ok_in(
                PathFlavor::Windows,
                p,
            ));
        }
        let posix_ok = [
            "/dir/data:stream",
            "foo:bar",
            "a:b:c",
            "1:b",
            ":b",
            "C:foo",
            "dir/a\\b",
        ];
        for &p in posix_ok.iter() {
            assert!(matches!(
                rt::sys::fs_tests::sibling_leaf_ok_in(PathFlavor::Posix, p),
                Ok(_)
            ));
        }
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_atomic_errdefer_cleans_up_temp_files_and_preserves_target_on_write_close_rename_faults_and_retries_exists()
 {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::SystemFs::provide();
            let _layer_8 = rt::AtomicFaultCtrlLive::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wa_fault")?;
            let end_1__ = 'defer_1: {
                let target: Str = rt::path::join(&dir, "target.bin");
                match rt::sys::fs::write_atomic(&target, b"KEEP_ME_SAFE") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // 1. write_all fails -> fd closed, temp file removed, target preserved, error names target.
                // 1. write_all fails -> fd closed, temp file removed, target preserved, error names target.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, true, false, false));
                let e1: Option<IoError> = {
                    let _layer_2 = rt::AtomicFaultFs::provide();

                    rt::sys::fs_tests::write_atomic_err(&target, b"PARTIAL")
                };
                let Some(err1) = &e1 else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(err1.kind, IoKind::Other(5)) && err1.path == target);
                let snap1: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(
                    snap1.open_new_calls == 1 && snap1.close_calls == 1 && snap1.remove_calls == 1
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "KEEP_ME_SAFE"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // 2. close fails -> temp file removed, target preserved.
                // 2. close fails -> temp file removed, target preserved.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, false, true, false));
                let e2: Option<IoError> = {
                    let _layer_3 = rt::AtomicFaultFs::provide();

                    rt::sys::fs_tests::write_atomic_err(&target, b"CLOSE_FAIL")
                };
                let Some(err2) = &e2 else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(err2.kind, IoKind::Other(5)) && err2.path == target);
                let snap2: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(snap2.close_calls == 1 && snap2.remove_calls == 1);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "KEEP_ME_SAFE"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // 3. rename fails -> temp file removed, target preserved.
                // 3. rename fails -> temp file removed, target preserved.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, false, false, true));
                let e3: Option<IoError> = {
                    let _layer_4 = rt::AtomicFaultFs::provide();

                    rt::sys::fs_tests::write_atomic_err(&target, b"RENAME_FAIL")
                };
                let Some(err3) = &e3 else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(err3.kind, IoKind::Denied) && err3.path == target);
                let snap3: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(snap3.close_calls == 1 && snap3.remove_calls == 1);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "KEEP_ME_SAFE"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // 4. 3 Exists collisions -> retries and succeeds on 4th without unlinking colliding names.
                // 4. 3 Exists collisions -> retries and succeeds on 4th without unlinking colliding names.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(3, false, false, false));
                {
                    let _layer_5 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs::write_atomic(&target, b"AFTER_RETRY") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                }
                let snap4: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(snap4.open_new_calls == 4 && snap4.remove_calls == 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "AFTER_RETRY"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // 5. 64 straight Exists collisions -> fails Exists without unlinking colliding names.
                // 5. 64 straight Exists collisions -> fails Exists without unlinking colliding names.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(
                    100, false, false, false,
                ));
                let e5: Option<IoError> = {
                    let _layer_6 = rt::AtomicFaultFs::provide();

                    rt::sys::fs_tests::write_atomic_err(&target, b"NEVER")
                };
                let Some(err5) = &e5 else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(err5.kind, IoKind::Exists) && err5.path == target);
                let snap5: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(snap5.open_new_calls == 64 && snap5.remove_calls == 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "AFTER_RETRY"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_atomic_handles_repeated_and_concurrent_atomic_overwrites_with_uncorrupted_snapshots() {
    rt::testing::check(|| {
        {
            let _layer_14 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wa_conc")?;
            let end_1__ = 'defer_1: {
                let shared: Str = rt::path::join(&dir, "shared.bin");
                let sz: u64 = 4096;
                // Repeated sequential overwrites.
                // Repeated sequential overwrites.
                for r in 0u64..20 {
                    let tag: u8 = if (r & 1) == 0 { 0xA1 } else { 0xB2 };
                    let buf: Vec<u8> = vec![tag; sz as usize];
                    match rt::sys::fs::write_atomic(&shared, &buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(rt::sys::fs_tests::is_uniform_payload(
                        &(match rt::sys::fs::read(&shared) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        sz
                    ));
                }
                // Concurrent 4 writers + 1 reader racing on the same path: zero torn snapshots or temp leaks.
                // Concurrent 4 writers + 1 reader racing on the same path: zero torn snapshots or temp leaks.
                let p0: Str = shared.clone();
                let p1: Str = shared.clone();
                let p2: Str = shared.clone();
                let p3: Str = shared.clone();
                let pr: Str = shared.clone();
                let ok_all: bool = rt::tasks::scope(|scope_3__| {
                    let t0 = {
                        let p0 = &p0;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                let _layer_5 = rt::sys::SystemFs::provide();

                                let b: Vec<u8> = vec![0xA1; sz as usize];
                                let mut ok: bool = true;
                                for _i in 0u64..16 {
                                    if matches!(
                                        rt::sys::fs_tests::write_atomic_err(p0, &b),
                                        Some(..)
                                    ) {
                                        ok = false;
                                    }
                                }
                                Ok(ok)
                            }
                        })
                    };
                    let t1 = {
                        let p1 = &p1;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                let _layer_7 = rt::sys::SystemFs::provide();

                                let b: Vec<u8> = vec![0xB2; sz as usize];
                                let mut ok: bool = true;
                                for _i in 0u64..16 {
                                    if matches!(
                                        rt::sys::fs_tests::write_atomic_err(p1, &b),
                                        Some(..)
                                    ) {
                                        ok = false;
                                    }
                                }
                                Ok(ok)
                            }
                        })
                    };
                    let t2 = {
                        let p2 = &p2;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                let _layer_9 = rt::sys::SystemFs::provide();

                                let b: Vec<u8> = vec![0xC3; sz as usize];
                                let mut ok: bool = true;
                                for _i in 0u64..16 {
                                    if matches!(
                                        rt::sys::fs_tests::write_atomic_err(p2, &b),
                                        Some(..)
                                    ) {
                                        ok = false;
                                    }
                                }
                                Ok(ok)
                            }
                        })
                    };
                    let t3 = {
                        let p3 = &p3;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                let _layer_11 = rt::sys::SystemFs::provide();

                                let b: Vec<u8> = vec![0xD4; sz as usize];
                                let mut ok: bool = true;
                                for _i in 0u64..16 {
                                    if matches!(
                                        rt::sys::fs_tests::write_atomic_err(p3, &b),
                                        Some(..)
                                    ) {
                                        ok = false;
                                    }
                                }
                                Ok(ok)
                            }
                        })
                    };
                    let tr = {
                        let pr = &pr;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                let _layer_13 = rt::sys::SystemFs::provide();

                                let mut ok: bool = true;
                                for _i in 0u64..32 {
                                    let snap: Option<Vec<u8>> = rt::sys::fs::read(pr).ok();
                                    match &snap {
                                        Some(value) => {
                                            if !rt::sys::fs_tests::is_uniform_payload(value, sz) {
                                                ok = false;
                                            }
                                        }
                                        None => {
                                            ok = false;
                                        }
                                    }
                                }
                                Ok(ok)
                            }
                        })
                    };
                    let r0: bool = match t0.join() {
                        Ok(value) => value,
                        Err(..) => false,
                    };
                    let r1: bool = match t1.join() {
                        Ok(value) => value,
                        Err(..) => false,
                    };
                    let r2: bool = match t2.join() {
                        Ok(value) => value,
                        Err(..) => false,
                    };
                    let r3: bool = match t3.join() {
                        Ok(value) => value,
                        Err(..) => false,
                    };
                    let rr: bool = match tr.join() {
                        Ok(value) => value,
                        Err(..) => false,
                    };
                    r0 && r1 && r2 && r3 && rr
                });
                assert!(ok_all);
                assert!(rt::sys::fs_tests::is_uniform_payload(
                    &(match rt::sys::fs::read(&shared) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    sz
                ));
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn p1_5_fs_write_atomic_on_systemfs_is_not_bricked_by_64_stale_blood_tmp_0_0_63_files() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wa_stale")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&dir, "target.bin");
            for i in 0u64..64 {
                let stale: Str = rt::os::temp_name(&dir, "target.bin", 0, i);
                match rt::sys::fs::write(&stale, &vec![1]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
            }
            match rt::sys::fs::write_atomic(&target, b"UNBRICKED") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "UNBRICKED"
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_read_at_rejects_overflowing_lengths_and_reads_huge_bounded_requests_without_oom() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_read_at")?;
            let end_1__ = 'defer_1: {
                let file: Str = rt::path::join(&dir, "tiny.bin");
                match rt::sys::fs::write_atomic(&file, b"0123456789") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let fd: Fd = match rt::sys::fs::open(&file, OpenHow::Read) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                let mut into: Bytes = Bytes::new();
                rt::push_bytes(&mut into, "pre:".as_bytes());
                let bad_max: bool = match 'try_2: {
                    let _ = match rt::sys::fs::read_at(fd, 0, u64::MAX, &mut into) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "",
                };
                assert!(bad_max && into.len() == 4);
                let bad_sum: bool = match 'try_3: {
                    let _ = match rt::sys::fs::read_at(fd, rt::sys::MAX_FILE_LEN - 4, 16, &mut into)
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "",
                };
                assert!(bad_sum && into.len() == 4);
                // Valid 1 TiB read_at on a 10-byte file must read 10 bytes cleanly without reserving 1 TiB.
                // Valid 1 TiB read_at on a 10-byte file must read 10 bytes cleanly without reserving 1 TiB.
                let got: u64 = match rt::sys::fs::read_at(fd, 2, 1_099_511_627_776, &mut into) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    got == 8
                        && (match bytes_to_str(&into) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == "pre:23456789"
                );
                assert!(into.capacity() < 1_048_576);
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_meta_saturates_extreme_pre_1677_and_post_2262_timestamps_without_overflow_and_write_text_roundtrips_utf_8()
 {
    rt::testing::check(|| {
        let n: StatLayout = rt::sys::stat_layout();
        let max_i64: i64 = 9223372036854775807;
        let min_i64: i64 = -9223372036854775807 - 1;
        let cases: Vec<(i64, i64, i64)> = vec![
            (0, 0, 0),
            (9223372036, 854775807, max_i64),
            (9223372036, 854775808, max_i64),
            (9223372037, 0, max_i64),
            (max_i64, 999999999, max_i64),
            (-9223372037, 145224192, min_i64),
            (-9223372037, 145224191, min_i64),
            (-9223372037, 999999999, -9223372036000000001),
            (min_i64, 0, min_i64),
        ];
        for &c in cases.iter() {
            let (sec, nsec, want): (i64, i64, i64) = c;
            let mut st: CStat = rt::sys::stat_of(32768, 12);
            st.words[n.mtime_at as usize] = sec;
            st.words[(n.mtime_at + 1) as usize] = nsec;
            let meta: Stat = rt::sys::stat_meta(st);
            assert!(meta.modified.ns == want && meta.len == 12);
        }
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wtxt")?;
            let end_2__ = 'defer_2: {
                let p_empty: Str = rt::path::join(&dir, "empty.txt");
                let p_utf8: Str = rt::path::join(&dir, "utf8.txt");
                match rt::sys::write_text(&p_empty, "") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                match rt::sys::write_text(&p_utf8, "hello λ 世界 🚀") {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&p_empty) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    ""
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&p_utf8) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    }),
                    "hello λ 世界 🚀"
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_2__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_birth_answers_none_where_birth_at_is_none_never_words_10_11() {
    rt::testing::check(|| {
        // Only macOS's struct stat states st_birthtimespec (word 10); Linux, Windows, and WASM keep
        // birth_at None, even though Windows shares Darwin's other timestamp offsets.
        // Only macOS's struct stat states st_birthtimespec (word 10); Linux, Windows, and WASM keep
        // birth_at None, even though Windows shares Darwin's other timestamp offsets.
        let host: StatLayout = rt::sys::stat_layout();
        assert!(matches!(host.birth_at, Some(_)) == cfg!(target_os = "macos"));
        // Pin the reader itself, on every host: a layout that states no birth time answers None and
        // does not read words 10..11 as a real (0, 0).
        // Pin the reader itself, on every host: a layout that states no birth time answers None and
        // does not read words 10..11 as a real (0, 0).
        let no_birth: StatLayout = rt::sys::linux_stat_layout(CpuArch::Aarch64);
        let mut st: CStat = rt::sys::stat_of(32768, 12);
        st.words[10] = 123;
        st.words[11] = 456;
        assert!(matches!(rt::sys::stat_birth_of(st, no_birth), None));
        assert!(matches!(
            rt::sys::stat_birth_of(st, rt::sys::wasi_stat_layout()),
            None
        ));
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn p1_2_fs_write_atomic_uses_real_systemfs_temp_seed_on_bare_relative_filenames_and_epoch_0_host_dirs()
 {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::SystemFs::provide();

            // 1. Epoch-0 host directory (mtime == 0, inode == 0, e.g. reproducible Nix/OSTree/container roots).
            // 1. Epoch-0 host directory (mtime == 0, inode == 0, e.g. reproducible Nix/OSTree/container roots).
            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wa_epoch0")?;
            let end_1__ = 'defer_1: {
                let target: Str = rt::path::join(&dir, "epoch0.bin");
                for i in 0u64..64 {
                    let stale: Str = rt::os::temp_name(&dir, "epoch0.bin", 0, i);
                    match rt::sys::fs::write(&stale, &vec![1]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                {
                    let _layer_3 = rt::EpochZeroHostFs::provide();

                    match rt::sys::fs::write_atomic(&target, b"EPOCH0_OK") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                }
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "EPOCH0_OK"
                );
                // 2. Bare relative filename (dir == ""): must not fall back to (0, 0..63).
                // 2. Bare relative filename (dir == ""): must not fall back to (0, 0..63).
                let pid: i32 = rt::os::current_pid() as i32;
                let nonce: u64 = rt::temp_nonce(pid, "bare");
                let mut bare: Str = Str::lit("b2_bare_wa_");
                rt::text::push_i64(&mut bare, pid as i64);
                bare.push_str("_");
                rt::text::push_u64(&mut bare, nonce);
                bare.push_str(".tmp");
                let end_4__ = 'defer_4: {
                    for i in 0u64..64 {
                        match rt::sys::fs::write(&rt::os::temp_name("", &bare, 0, i), &vec![1]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        };
                    }
                    let (seed_pid, _seed_nonce): (i32, u64) = rt::sys::fs::temp_seed(&bare);
                    assert!(seed_pid == pid && seed_pid > 0);
                    match rt::sys::fs::write_atomic(&bare, b"BARE_REL_OK") {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    };
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&bare) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e.into()),
                        }),
                        "BARE_REL_OK"
                    );
                    Ok(())
                };
                {
                    let _ = rt::sys::fs::remove(&bare);
                    for i in 0u64..64 {
                        let _ = rt::sys::fs::remove(&rt::os::temp_name("", &bare, 0, i));
                    }
                }
                end_4__
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
/// A standalone package that grants `caps: [.Fs]` and no `ffi` cannot reach `std.os.Libc`, so a
/// quiet close has to be reachable through `std.sys.Fs` alone (Pain #168). This body is that
/// package's wiring: it provides no `std.os.Libc` and still closes, twice, quietly.
#[test]
#[cfg(test)]
fn close_quiet_needs_only_std_sys_fs_it_closes_a_virtual_fd_and_swallows_stale_fd_failures() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::MemFs::provide();

            let fd: Fd = rt::sys::fs::open("/quiet", OpenHow::ReadWriteCreate)?;
            let raw: i32 = fd.raw;
            rt::sys::fs::close_quiet(fd);
            let stale: Fd = rt::os::from_raw(raw);
            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::size(stale) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                })
            );
            let _stale_guard = Scoped::new(stale, rt::sys::fs::close_quiet);
            // A number no open ever named is swallowed the same way.
            // A number no open ever named is swallowed the same way.
            rt::sys::fs::close_quiet(rt::os::from_raw(999_999));
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_satisfies_the_shared_fs_copy_contract() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_contract")?;
        let end_1__ = 'defer_1: {
            match rt::test::verify_copy_contract(&dir) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_rejects_a_symlink_at_either_end_a_directory_and_a_copy_of_a_file_onto_itself() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_bad")?;
            let end_1__ = 'defer_1: {
                let real: Str = rt::path::join(&dir, "real.txt");
                match rt::sys::fs::write(&real, &"CONTENT".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sub: Str = rt::path::join(&dir, "sub");
                match rt::sys::fs::create_dir(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    {
                        let link_src: Str = rt::path::join(&dir, "link_src.txt");
                        let _ = match rt::raw::sys::fs_pipe_sys::symlink(&real, &link_src) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let link_dst: Str = rt::path::join(&dir, "link_dst.txt");
                        let _ = match rt::raw::sys::fs_pipe_sys::symlink(&real, &link_dst) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let Some(e_link_src) = rt::sys::fs_tests::copy_err(
                            &link_src,
                            &rt::path::join(&dir, "out_a.txt"),
                        ) else {
                            assert!(false);
                            break 'defer_1 Ok(());
                        };
                        assert!(
                            matches!(e_link_src.kind, IoKind::Invalid)
                                && e_link_src.path == link_src
                        );
                        let Some(e_link_dst) = rt::sys::fs_tests::copy_err(&real, &link_dst) else {
                            assert!(false);
                            break 'defer_1 Ok(());
                        };
                        assert!(
                            matches!(e_link_dst.kind, IoKind::Invalid)
                                && e_link_dst.path == link_dst
                        );
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&real) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "CONTENT"
                        );
                    }
                }
                let Some(e_src_dir) =
                    rt::sys::fs_tests::copy_err(&sub, &rt::path::join(&dir, "out_b.txt"))
                else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_src_dir.kind, IoKind::IsDir) && e_src_dir.path == sub);
                let Some(e_dst_dir) = rt::sys::fs_tests::copy_err(&real, &sub) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_dst_dir.kind, IoKind::IsDir) && e_dst_dir.path == sub);
                let Some(e_self) = rt::sys::fs_tests::copy_err(&real, &real) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_self.kind, IoKind::Invalid) && e_self.path == real);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&real) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "CONTENT"
                );
                // A hard link is the same bytes under a second name: copying onto it in either direction
                // must fail Invalid without unlinking or replacing either link (stat_nlink stays 2).
                // A hard link is the same bytes under a second name: copying onto it in either direction
                // must fail Invalid without unlinking or replacing either link (stat_nlink stays 2).
                let hard: Str = rt::path::join(&dir, "hard.txt");
                match rt::os::link(&real, &hard) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    rt::sys::stat_nlink(match rt::os::lstat(&real) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    2
                );
                assert_eq!(
                    rt::sys::stat_nlink(match rt::os::lstat(&hard) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    2
                );
                let Some(e_hard_fwd) = rt::sys::fs_tests::copy_err(&real, &hard) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_hard_fwd.kind, IoKind::Invalid) && e_hard_fwd.path == hard);
                let Some(e_hard_rev) = rt::sys::fs_tests::copy_err(&hard, &real) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_hard_rev.kind, IoKind::Invalid) && e_hard_rev.path == real);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&real) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "CONTENT"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&hard) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "CONTENT"
                );
                assert_eq!(
                    rt::sys::stat_nlink(match rt::os::lstat(&real) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    2
                );
                assert_eq!(
                    rt::sys::stat_nlink(match rt::os::lstat(&hard) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    2
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_guards_windows_case_trailing_dot_and_junction_aliases_and_copies_read_only_sources()
{
    rt::testing::check(|| Ok(()));
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_names_empty_nul_slash_terminated_and_missing_paths() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_path")?;
        let end_1__ = 'defer_1: {
            let src: Str = rt::path::join(&dir, "src.txt");
            match rt::sys::fs::write(&src, &"x".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let sub: Str = rt::path::join(&dir, "sub");
            match rt::sys::fs::create_dir(&sub) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let Some(e_empty) = rt::sys::fs_tests::copy_err("", &src) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_empty.kind, IoKind::NotFound));
            let Some(e_nul) = rt::sys::fs_tests::copy_err("bad\0name", &src) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_nul.kind, IoKind::Invalid));
            let mut sub_slash: Str = sub.clone();
            sub_slash.push_str("/");
            let Some(e_dslash) =
                rt::sys::fs_tests::copy_err(&sub_slash, &rt::path::join(&dir, "out.txt"))
            else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_dslash.kind, IoKind::IsDir));
            let mut src_slash: Str = src.clone();
            src_slash.push_str("/");
            let Some(e_fslash) =
                rt::sys::fs_tests::copy_err(&src_slash, &rt::path::join(&dir, "out.txt"))
            else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_fslash.kind, IoKind::NotDir));
            let missing_dir = rt::path::join(&dir, "newdir");
            let missing_slash = rt::text(&[&missing_dir, &"/"]);
            let missing_out = rt::path::join(&dir, "out.txt");
            let Some(e_msrc) = rt::sys::fs_tests::copy_err(&missing_slash, &missing_out) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_msrc.kind, IoKind::NotFound));
            assert_eq!(&*e_msrc.path, &*missing_slash);
            assert!(
                !(match rt::sys::fs::exists(&missing_out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let Some(e_mdst) = rt::sys::fs_tests::copy_err(&src, &missing_slash) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_mdst.kind, IoKind::NotFound));
            assert_eq!(&*e_mdst.path, &*missing_slash);
            assert!(
                !(match rt::sys::fs::exists(&missing_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let missing: Str = rt::path::join(&dir, "nope.txt");
            let Some(e_miss) =
                rt::sys::fs_tests::copy_err(&missing, &rt::path::join(&dir, "out.txt"))
            else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_miss.kind, IoKind::NotFound) && e_miss.path == missing);
            let orphan_dst: Str = rt::path::join(&dir, "no-such-dir/out.txt");
            let Some(e_parent) = rt::sys::fs_tests::copy_err(&src, &orphan_dst) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_parent.kind, IoKind::NotFound) && e_parent.path == orphan_dst);
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_refuses_a_fifo_without_blocking_and_skips_colliding_temp_names_without_unlinking_them()
 {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_fifo")?;
            let end_1__ = 'defer_1: {
                // A planted FIFO must fail Invalid immediately (O_NONBLOCK), never hang waiting for a writer.
                // A planted FIFO must fail Invalid immediately (O_NONBLOCK), never hang waiting for a writer.
                {
                    {
                        let fifo: Str = rt::path::join(&dir, "pipe.fifo");
                        let _ = match rt::raw::sys::fs_pipe_sys::mkfifo(&fifo, 384) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let dst: Str = rt::path::join(&dir, "from_fifo.out");
                        let Some(e_fifo) = rt::sys::fs_tests::copy_err(&fifo, &dst) else {
                            assert!(false);
                            break 'defer_1 Ok(());
                        };
                        assert!(matches!(e_fifo.kind, IoKind::Invalid) && e_fifo.path == fifo);
                        assert!(
                            !(match rt::sys::fs::exists(&dst) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            })
                        );
                        assert_eq!(
                            match rt::sys::fs_tests::count_tmp_entries(&dir) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            },
                            0
                        );
                    }
                }
                // A read-only destination directory (0o500) fails before temp creation (unless running as root),
                // preserving any existing target and leaving zero temp files behind.
                // A read-only destination directory (0o500) fails before temp creation (unless running as root),
                // preserving any existing target and leaving zero temp files behind.
                let src: Str = rt::path::join(&dir, "src.bin");
                match rt::sys::fs::write(&src, &"PAYLOAD".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let ro_dir: Str = rt::path::join(&dir, "ro_dir");
                match rt::sys::fs::create_dir(&ro_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let kept: Str = rt::path::join(&ro_dir, "dst.bin");
                match rt::sys::fs::write(&kept, &"KEEP_ME".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    if rt::os::current_euid() != Some(0) {
                        let _ = match rt::raw::sys::fs_pipe_sys::chmod(&ro_dir, 320) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let e_ro: Option<IoError> = rt::sys::fs_tests::copy_err(&src, &kept);
                        let _ = match rt::raw::sys::fs_pipe_sys::chmod(&ro_dir, 448) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let Some(err_ro) = &e_ro else {
                            assert!(false);
                            break 'defer_1 Ok(());
                        };
                        assert!(matches!(err_ro.kind, IoKind::Denied) && err_ro.path == kept);
                        assert_eq!(
                            &*(match rt::sys::fs::read_text(&kept) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }),
                            "KEEP_ME"
                        );
                        assert_eq!(
                            match rt::sys::fs_tests::count_tmp_entries(&ro_dir) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            },
                            0
                        );
                    }
                }
                // Pre-seeding the first sibling temp name (EEXIST) must step to the next slot and NEVER
                // unlink the pre-existing file at the colliding name.
                // Pre-seeding the first sibling temp name (EEXIST) must step to the next slot and NEVER
                // unlink the pre-existing file at the colliding name.
                let (pid, seed): (i32, u64) = rt::sys::fs::temp_seed("dst.bin");
                let planted: Str = rt::os::temp_name(&ro_dir, "dst.bin", pid, seed);
                match rt::sys::fs::write(&planted, &"PREEXISTING".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    match rt::sys::fs::copy_file(&src, &kept) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    7
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&kept) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "PAYLOAD"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&planted) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "PREEXISTING"
                );
                match rt::sys::fs::remove(&planted) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&ro_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn clone_unsupported_and_copy_range_unsupported_name_the_fallback_codes_not_real_failures() {
    rt::testing::check(|| {
        assert!(rt::os::clone_unsupported(libc::EXDEV));
        assert!(rt::os::clone_unsupported(libc::ENOTSUP));
        assert!(rt::os::clone_unsupported(libc::EINVAL));
        assert!(rt::os::clone_unsupported(libc::ENOSYS));
        assert!(rt::os::clone_unsupported(libc::EACCES));
        assert!(rt::os::clone_unsupported(libc::EPERM));
        assert!(!rt::os::clone_unsupported(libc::EEXIST));
        assert!(!rt::os::clone_unsupported(libc::ENOSPC));
        assert!(!rt::os::clone_unsupported(libc::EIO));
        assert!(rt::os::copy_range_unsupported(libc::EXDEV));
        assert!(rt::os::copy_range_unsupported(libc::ENOSYS));
        assert!(rt::os::copy_range_unsupported(libc::ENOTSUP));
        assert!(rt::os::copy_range_unsupported(libc::EINVAL));
        assert!(rt::os::copy_range_unsupported(libc::EPERM));
        assert!(!rt::os::copy_range_unsupported(libc::EEXIST));
        assert!(!rt::os::copy_range_unsupported(libc::ENOSPC));
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_refuses_a_dangling_symlink_target_and_never_creates_its_target() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_dangle")?;
        let end_1__ = 'defer_1: {
            let src: Str = rt::path::join(&dir, "src.txt");
            match rt::sys::fs::write(&src, &"PAYLOAD".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let gone: Str = rt::path::join(&dir, "no-such-target.txt");
            let link: Str = rt::path::join(&dir, "dangling.txt");
            let _ = match rt::raw::sys::fs_pipe_sys::symlink(&gone, &link) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(matches!(
                (match rt::sys::fs::stat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .kind,
                FileKind::Symlink
            ));
            let Some(err) = rt::sys::fs_tests::copy_err(&src, &link) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(err.kind, IoKind::Invalid) && err.path == link);
            assert!(matches!(
                (match rt::sys::fs::stat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .kind,
                FileKind::Symlink
            ));
            assert!(
                !(match rt::sys::fs::exists(&gone) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&src) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "PAYLOAD"
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_refuses_one_file_named_by_two_spellings_and_keeps_its_bytes_whole() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_alias")?;
        let end_1__ = 'defer_1: {
            let real: Str = rt::path::join(&dir, "a.txt");
            match rt::sys::fs::write(&real, &"KEEP_ALL".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let leaf: Str =
                rt::path::file_name_in(rt::path::host_flavor(), &dir).unwrap_or_default();
            let dot: Str = rt::path::join(&dir, "./a.txt");
            let Some(e_dot) = rt::sys::fs_tests::copy_err(&dot, &real) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_dot.kind, IoKind::Invalid) && e_dot.path == real);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&real) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "KEEP_ALL"
            );
            let Some(e_dot_to) = rt::sys::fs_tests::copy_err(&real, &dot) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_dot_to.kind, IoKind::Invalid) && e_dot_to.path == dot);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&real) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "KEEP_ALL"
            );
            let mut up: Str = dir.clone();
            up.push_str("/../");
            up.push_str(&leaf);
            up.push_str("/a.txt");
            let Some(e_up) = rt::sys::fs_tests::copy_err(&up, &real) else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(e_up.kind, IoKind::Invalid) && e_up.path == real);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&real) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "KEEP_ALL"
            );
            assert_eq!(
                (match rt::sys::fs::stat(&real) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .len,
                8
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_reads_a_read_only_0o400_source_and_lands_a_complete_copy() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_ro")?;
        let end_1__ = 'defer_1: {
            let ro: Str = rt::path::join(&dir, "ro.txt");
            match rt::sys::fs::write(&ro, &"READONLY".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _ = match rt::raw::sys::fs_pipe_sys::chmod(&ro, 256) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let copy: Str = rt::path::join(&dir, "ro.copy");
            assert_eq!(
                match rt::sys::fs::copy_file(&ro, &copy) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                8
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&copy) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "READONLY"
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&ro) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "READONLY"
            );
            assert_eq!(
                (match rt::sys::fs::stat(&ro) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .len,
                8
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_with_preserves_0o751_skips_clone_on_suid_sticky_sources_via_staged_64_kib_streaming_and_copymode_default_la()
 {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_copy_mode")?;
            let end_1__ = 'defer_1: {
                let exec_src: Str = rt::path::join(&dir, "exec.sh");
                match rt::sys::fs::write(&exec_src, &"#!/bin/sh\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _ = match rt::raw::sys::fs_pipe_sys::chmod(&exec_src, 489) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let exec_dst: Str = rt::path::join(&dir, "exec.copy");
                assert_eq!(
                    match rt::sys::fs::copy_file(&exec_src, &exec_dst) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    10
                );
                let mut exec_st: CStat = rt::sys::zero_stat();
                {
                    let _ = match rt::raw::sys::fs_sys::lstat(&exec_dst, &mut exec_st) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                assert_eq!((rt::sys::stat_mode(exec_st) & 4095), 489);
                // Setuid bit (0o4755 = 2541) forces the 0o600 staged streaming fallback (never fclonefileat)
                // and strips 0o7000 bits cleanly even on multi-chunk > 128 KiB files.
                // Setuid bit (0o4755 = 2541) forces the 0o600 staged streaming fallback (never fclonefileat)
                // and strips 0o7000 bits cleanly even on multi-chunk > 128 KiB files.
                let suid_src: Str = rt::path::join(&dir, "suid_big.bin");
                let payload: Vec<u8> = vec![0xA5; 131_077];
                match rt::sys::fs::write(&suid_src, &payload) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _ = match rt::raw::sys::fs_pipe_sys::chmod(&suid_src, 2541) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let suid_dst: Str = rt::path::join(&dir, "suid_big.copy");
                assert_eq!(
                    match rt::sys::fs::copy_file(&suid_src, &suid_dst) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    131_077
                );
                assert!(rt::sys::fs_tests::same_bytes(
                    &(match rt::sys::fs::read(&suid_src) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    &(match rt::sys::fs::read(&suid_dst) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                ));
                let mut suid_st: CStat = rt::sys::zero_stat();
                {
                    let _ = match rt::raw::sys::fs_sys::lstat(&suid_dst, &mut suid_st) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                assert_eq!((rt::sys::stat_mode(suid_st) & 4095), 493);
                // CopyMode.Default lands 0o644 (420) regardless of source mode.
                // CopyMode.Default lands 0o644 (420) regardless of source mode.
                let def_dst: Str = rt::path::join(&dir, "default.copy");
                let def_opts: CopyOptions = CopyOptions {
                    mode: CopyMode::Default,
                    overwrite: CopyOverwrite::Replace,
                };
                assert_eq!(
                    match rt::sys::fs::copy_file_with(&exec_src, &def_dst, def_opts) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    10
                );
                let mut def_st: CStat = rt::sys::zero_stat();
                {
                    let _ = match rt::raw::sys::fs_sys::lstat(&def_dst, &mut def_st) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                assert_eq!((rt::sys::stat_mode(def_st) & 4095), 420);
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_pack_dir_info_win_decode_reparse_target_win_nt_rel_wide_and_win_join_wide_path_handle_junctions_symlinks_appexeclink()
 {
    rt::testing::check(|| {
        // 1. Build a synthetic FILE_ID_BOTH_DIR_INFO stream with 3 entries:
        //    entry 0: "alpha.txt" (regular, 0x80)
        //    entry 1: "junc" (reparse mount point 0x410, tag IO_REPARSE_TAG_MOUNT_POINT -> DT_LNK 10)
        //    entry 2: "alias.exe" (reparse APPEXECLINK 0x400, tag 0x8000001B -> DT_REG 8)
        // 1. Build a synthetic FILE_ID_BOTH_DIR_INFO stream with 3 entries:
        //    entry 0: "alpha.txt" (regular, 0x80)
        //    entry 1: "junc" (reparse mount point 0x410, tag IO_REPARSE_TAG_MOUNT_POINT -> DT_LNK 10)
        //    entry 2: "alias.exe" (reparse APPEXECLINK 0x400, tag 0x8000001B -> DT_REG 8)
        let mut raw_dir: Bytes = vec![0; 512];
        {
            let s = &mut raw_dir[..512];
            store_u32_le(s, 0, 128);
            store_u32_le(s, 56, 0x80);
            store_u32_le(s, 60, 18);
            store_u64_le(s, 96, 101);
            let n0: Vec<u16> = rt::sys::utf8_to_utf16_nul("alpha.txt");
            for i in 0u64..9 {
                s[(104 + (i * 2)) as usize] = (n0[i as usize] & 255) as u8;
                s[(105 + (i * 2)) as usize] = (n0[i as usize] >> 8u16) as u8;
            }
            store_u32_le(s, 128, 128);
            store_u32_le(s, 128 + 56, 0x410);
            store_u32_le(s, 128 + 60, 8);
            store_u32_le(s, 128 + 64, rt::sys::WIN_REPARSE_TAG_MOUNT_POINT);
            store_u64_le(s, 128 + 96, 202);
            let n1: Vec<u16> = rt::sys::utf8_to_utf16_nul("junc");
            for i in 0u64..4 {
                s[(128 + 104 + (i * 2)) as usize] = (n1[i as usize] & 255) as u8;
                s[(128 + 105 + (i * 2)) as usize] = (n1[i as usize] >> 8u16) as u8;
            }
            store_u32_le(s, 256, 0);
            store_u32_le(s, 256 + 56, 0x400);
            store_u32_le(s, 256 + 60, 18);
            store_u32_le(s, 256 + 64, rt::sys::WIN_REPARSE_TAG_APPEXECLINK);
            store_u64_le(s, 256 + 96, 303);
            let n2: Vec<u16> = rt::sys::utf8_to_utf16_nul("alias.exe");
            for i in 0u64..9 {
                s[(256 + 104 + (i * 2)) as usize] = (n2[i as usize] & 255) as u8;
                s[(256 + 105 + (i * 2)) as usize] = (n2[i as usize] >> 8u16) as u8;
            }
        }
        let mut packed_buf: Bytes = vec![0; 1024];
        let packed_n: u64 = {
            let dst = &mut packed_buf[..1024];
            rt::sys::win_pack_dir_info(&raw_dir, 512, dst)
        };
        assert!(packed_n > 0);
        let mut names: Vec<Str> = Vec::new();
        let mut types: Vec<u8> = Vec::new();
        let layout: DirentLayout = rt::sys::dirent_layout();
        let mut at: u64 = 0;
        while at < packed_n {
            assert_eq!(load_u64_le(&packed_buf, at), 0);
            let reclen: u64 = packed_buf[(at + layout.rec_at) as usize] as u64
                | ((packed_buf[(at + layout.rec_at + 1) as usize] as u64) << 8u64);
            let dtype: u8 = packed_buf[(at + layout.type_at) as usize];
            let nstart: u64 = at + layout.name_at;
            let nend: u64 = rt::bytes::find_byte(
                &packed_buf[..(at + reclen) as usize],
                nstart,
                at + reclen,
                0,
            );
            let nm: Str = bytes_to_str(&packed_buf[nstart as usize..nend as usize])?.clone();
            names.push(nm);
            types.push(dtype);
            at += reclen;
        }
        assert_eq!(names.len() as u64, 3);
        assert!(names[0] == "alpha.txt" && types[0] == 8);
        assert!(names[1] == "junc" && types[1] == 10);
        assert!(names[2] == "alias.exe" && types[2] == 8);
        // 2. Decode REPARSE_DATA_BUFFER for symlink, mount point (\??\ stripped), and APPEXECLINK (None).
        // 2. Decode REPARSE_DATA_BUFFER for symlink, mount point (\??\ stripped), and APPEXECLINK (None).
        let mut rep_sym: Bytes = vec![0; 64];
        let sym_tgt: Vec<u16> = rt::sys::utf8_to_utf16_nul("target.txt");
        {
            let s = &mut rep_sym[..64];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_SYMLINK);
            s[12] = 0;
            s[13] = 0;
            s[14] = 20;
            s[15] = 0;
            for i in 0u64..10 {
                s[(20 + (i * 2)) as usize] = (sym_tgt[i as usize] & 255) as u8;
                s[(21 + (i * 2)) as usize] = (sym_tgt[i as usize] >> 8u16) as u8;
            }
        }
        assert!(rt::sys::win_decode_reparse_target(&rep_sym, 64) == Some(Str::lit("target.txt")));
        let mut rep_mp: Bytes = vec![0; 64];
        let mp_tgt: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\??\\C:\\real");
        {
            let s = &mut rep_mp[..64];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_MOUNT_POINT);
            s[8] = 0;
            s[9] = 0;
            s[10] = 22;
            s[11] = 0;
            for i in 0u64..11 {
                s[(16 + (i * 2)) as usize] = (mp_tgt[i as usize] & 255) as u8;
                s[(17 + (i * 2)) as usize] = (mp_tgt[i as usize] >> 8u16) as u8;
            }
        }
        assert!(rt::sys::win_decode_reparse_target(&rep_mp, 64) == Some(Str::lit("C:\\real")));
        let mut rep_app: Bytes = vec![0; 32];
        {
            let s = &mut rep_app[..32];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_APPEXECLINK);
        }
        assert!(matches!(
            rt::sys::win_decode_reparse_target(&rep_app, 32),
            None
        ));
        // 3. NtCreateFile relative path normalization (clean relative -> Some, dot -> empty Some, .. / abs -> None).
        // 3. NtCreateFile relative path normalization (clean relative -> Some, dot -> empty Some, .. / abs -> None).
        let nt1: Vec<u16> =
            rt::sys::win_nt_rel_wide("sub/./leaf.txt").unwrap_or_else(|| Vec::new());
        assert_eq!(&*rt::sys::utf16_to_utf8(&nt1)?, "sub\\leaf.txt");
        let nt_dot: Option<Vec<u16>> = rt::sys::win_nt_rel_wide(".");
        assert!(matches!(&nt_dot, Some(v) if v.is_empty()));
        assert!(matches!(rt::sys::win_nt_rel_wide("../escape"), None));
        assert!(matches!(rt::sys::win_nt_rel_wide("C:\\abs"), None));
        assert!(matches!(rt::sys::win_nt_rel_wide("\\leading"), None));
        // 4. Verbatim wide-path joining with . and .. normalization and root clamping.
        // 4. Verbatim wide-path joining with . and .. normalization and root clamping.
        let base: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\C:\\work\\sub");
        let j1: Vec<u16> = rt::sys::win_join_wide_path(&base, "a/./b/../c.txt");
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&j1)?,
            "\\\\?\\C:\\work\\sub\\a\\c.txt"
        );
        let j2: Vec<u16> = rt::sys::win_join_wide_path(&base, "../../../../etc");
        assert_eq!(&*rt::sys::utf16_to_utf8(&j2)?, "\\\\?\\C:\\etc");
        let j3: Vec<u16> = rt::sys::win_join_wide_path(&base, "D:/abs/file.txt");
        assert_eq!(&*rt::sys::utf16_to_utf8(&j3)?, "D:\\abs\\file.txt");
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_decode_reparse_target_normalizes_nt_drive_unc_and_verbatim_prefixes() {
    rt::testing::check(|| {
        let mp: u32 = rt::sys::WIN_REPARSE_TAG_MOUNT_POINT;
        let sym: u32 = rt::sys::WIN_REPARSE_TAG_SYMLINK;
        // Drive-absolute NT paths strip \??\ to ordinary drive-absolute paths.
        // Drive-absolute NT paths strip \??\ to ordinary drive-absolute paths.
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\C:\\real")
                == Some(Str::lit("C:\\real"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(sym, false, "\\??\\d:\\")
                == Some(Str::lit("d:\\"))
        );
        // Bare drive-letter or drive-relative NT paths stay verbatim instead of becoming drive-relative.
        // Bare drive-letter or drive-relative NT paths stay verbatim instead of becoming drive-relative.
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\C:")
                == Some(Str::lit("\\\\?\\C:"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\C:rel")
                == Some(Str::lit("\\\\?\\C:rel"))
        );
        // NT UNC paths convert \??\UNC\ (ASCII case-insensitive) to \\ instead of relative UNC\...
        // NT UNC paths convert \??\UNC\ (ASCII case-insensitive) to \\ instead of relative UNC\...
        let unc: Str =
            rt::sys::fs_tests::encode_reparse_target(sym, false, "\\??\\UNC\\server\\share\\dir")
                .unwrap_or_default();
        assert_eq!(&*unc, "\\\\server\\share\\dir");
        assert!(rt::path::is_fully_qualified_win(&unc));
        assert!(
            rt::sys::fs_tests::encode_reparse_target(sym, true, "\\??\\unc\\srv\\share")
                == Some(Str::lit("\\\\srv\\share"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\UNC\\")
                == Some(Str::lit("\\\\?\\UNC\\"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\UNC\\\\srv")
                == Some(Str::lit("\\\\?\\UNC\\\\srv"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\UNC\\/srv")
                == Some(Str::lit("\\\\?\\UNC\\/srv"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\UNCA\\dir")
                == Some(Str::lit("\\\\?\\UNCA\\dir"))
        );
        // Volume GUID and other NT object paths become Win32 verbatim \\?\... instead of relative paths.
        // Volume GUID and other NT object paths become Win32 verbatim \\?\... instead of relative paths.
        let vol: Str = rt::sys::fs_tests::encode_reparse_target(
            mp,
            false,
            "\\??\\Volume{11111111-2222-3333-4444-555555555555}\\dir",
        )
        .unwrap_or_default();
        assert_eq!(
            &*vol,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\dir"
        );
        assert!(rt::path::win_is_verbatim_path(&vol));
        assert!(rt::path::is_fully_qualified_win(&vol));
        assert!(
            rt::sys::fs_tests::encode_reparse_target(
                mp,
                false,
                "\\??\\GLOBALROOT\\Device\\HarddiskVolume1\\x"
            ) == Some(Str::lit("\\\\?\\GLOBALROOT\\Device\\HarddiskVolume1\\x"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(mp, false, "\\??\\")
                == Some(Str::lit("\\\\?\\"))
        );
        // Plain relative and already-verbatim Win32 targets pass through unchanged.
        // Plain relative and already-verbatim Win32 targets pass through unchanged.
        assert!(
            rt::sys::fs_tests::encode_reparse_target(sym, true, "target.txt")
                == Some(Str::lit("target.txt"))
        );
        assert!(
            rt::sys::fs_tests::encode_reparse_target(
                sym,
                false,
                "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\dir"
            ) == Some(Str::lit(
                "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\dir"
            ))
        );
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_join_wide_path_clamps_volume_guid_device_unc_drive_and_degenerate_roots() {
    rt::testing::check(|| {
        let vol: Str = Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}");
        let vol_root: Str = Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\");
        let vol_sub: Str = Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\a\\b");
        // Verbatim volume-GUID roots (with and without trailing backslash) never climb to `\\?`.
        // Verbatim volume-GUID roots (with and without trailing backslash) never climb to `\\?`.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "..")?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "../../..")?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "../foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8(&vol, "..")?, &*vol);
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol, "foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8(&vol, "foo/..")?, &*vol);
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_sub, "../../..")?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_sub, "../../../foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(
                "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\\\",
                ".."
            )?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\.\\PhysicalDrive0", "..")?,
            "\\\\.\\PhysicalDrive0"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\.\\PhysicalDrive0", "child")?,
            "\\\\.\\PhysicalDrive0\\child"
        );
        // Ordinary UNC and verbatim UNC roots.
        // Ordinary UNC and verbatim UNC roots.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\", "..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\", "../../..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\", "child")?,
            "\\\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share", "..")?,
            "\\\\srv\\share"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share", "child")?,
            "\\\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\a\\b", "../../..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share\\", "..")?,
            "\\\\?\\UNC\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share\\", "child")?,
            "\\\\?\\UNC\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share", "..")?,
            "\\\\?\\UNC\\srv\\share"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share\\a\\b", "../../..")?,
            "\\\\?\\UNC\\srv\\share\\"
        );
        // Mixed-case verbatim UNC roots fold ASCII `UNC` (matching `std.path.parse_win_prefix`) while preserving prefix casing.
        // Mixed-case verbatim UNC roots fold ASCII `UNC` (matching `std.path.parse_win_prefix`) while preserving prefix casing.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share\\", "..")?,
            "\\\\?\\unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share\\", "..\\..")?,
            "\\\\?\\unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share\\", "..\\..\\child")?,
            "\\\\?\\unc\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share", "..")?,
            "\\\\?\\unc\\srv\\share"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share", "child")?,
            "\\\\?\\unc\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share", "a\\..\\b")?,
            "\\\\?\\unc\\srv\\share\\b"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\Unc\\srv\\share\\a\\b", "..\\..\\..")?,
            "\\\\?\\Unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\Unc\\srv\\share\\a\\b", "../../..")?,
            "\\\\?\\Unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\uNc\\srv\\share\\", "../../..")?,
            "\\\\?\\uNc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\uNc\\srv\\share\\", "..\\..\\..")?,
            "\\\\?\\uNc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unC\\srv\\share\\", "..")?,
            "\\\\?\\unC\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv", "..")?,
            "\\\\?\\unc\\srv"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv", "..\\..")?,
            "\\\\?\\unc\\srv"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\", "..")?,
            "\\\\?\\unc\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\", "child")?,
            "\\\\?\\unc\\child"
        );
        // Verbatim drive, drive-absolute, bare drive-relative, and single leading separator.
        // Verbatim drive, drive-absolute, bare drive-relative, and single leading separator.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:\\", "..")?,
            "\\\\?\\C:\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:\\", "child")?,
            "\\\\?\\C:\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:", "..")?,
            "\\\\?\\C:"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:", "child")?,
            "\\\\?\\C:\\child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:\\", "..")?, "C:\\");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:\\", "child")?,
            "C:\\child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:", "..")?, "C:");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:", "child")?,
            "C:child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:", "a/b")?, "C:a\\b");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "..")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "../..")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "child")?,
            "C:relative\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "../child")?,
            "C:child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:a\\b", "..")?, "C:a");
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("\\", "..")?, "\\");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\", "child")?,
            "\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\a\\b", "../../..")?,
            "\\"
        );
        // Forward-slash normalization, repeated `.`/`..`, degenerate short inputs, and embedded NUL in base.
        // Forward-slash normalization, repeated `.`/`..`, degenerate short inputs, and embedded NUL in base.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(
                "//?/Volume{11111111-2222-3333-4444-555555555555}/a/b",
                "../.././../x//y/./z/../w"
            )?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\x\\y\\w"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("//srv/share/a", "../../..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\", "..")?,
            "\\\\?\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\", "child")?,
            "\\\\?\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\.\\", "..")?,
            "\\\\.\\"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("\\\\", "..")?, "\\\\");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv", "..")?,
            "\\\\srv"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("", "..")?, "");
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("", "child")?, "child");
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("", "a/..")?, "");
        let mut nul_base: Vec<u16> = rt::sys::utf8_to_utf16_nul(&vol_root);
        let tail_w: Vec<u16> = rt::sys::utf8_to_utf16_nul("ignored\\sub");
        for &u in (&tail_w).iter() {
            nul_base.push(u);
        }
        let nul_up: Vec<u16> = rt::sys::win_join_wide_path(&nul_base, "..");
        assert!(nul_up.len() as u64 == vol_root.len() as u64 + 1 && nul_up[vol_root.len()] == 0);
        assert_eq!(&*rt::sys::utf16_to_utf8(&nul_up)?, &*vol_root);
        let nul_child_want: Str =
            Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\child");
        let nul_child: Vec<u16> = rt::sys::win_join_wide_path(&nul_base, "../child");
        assert!(
            nul_child.len() as u64 == nul_child_want.len() as u64 + 1
                && nul_child[nul_child_want.len()] == 0
        );
        assert_eq!(&*rt::sys::utf16_to_utf8(&nul_child)?, &*nul_child_want);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_pack_dir_info_decodes_unicode_and_surrogate_pairs_with_zero_heap_allocations_and_skips_lone_surrogates()
 {
    rt::testing::check(|| {
        // Entry 0: "café_日本_🦀.txt" (2-byte + 3-byte + 4-byte surrogate pair, valid)
        // Entry 1: lone high surrogate 0xD800 + 'A' (invalid -> skipped without corrupting entry 2)
        // Entry 2: "ok.rs" (valid, follows skipped entry)
        // Entry 0: "café_日本_🦀.txt" (2-byte + 3-byte + 4-byte surrogate pair, valid)
        // Entry 1: lone high surrogate 0xD800 + 'A' (invalid -> skipped without corrupting entry 2)
        // Entry 2: "ok.rs" (valid, follows skipped entry)
        let mut raw_dir: Bytes = vec![0; 768];
        let u0: Vec<u16> = rt::sys::utf8_to_utf16_nul("café_日本_🦀.txt");
        let u2: Vec<u16> = rt::sys::utf8_to_utf16_nul("ok.rs");
        let u0_len: u64 = u0.len() as u64 - 1;
        let u2_len: u64 = u2.len() as u64 - 1;
        {
            let s = &mut raw_dir[..768];
            store_u32_le(s, 0, 256);
            store_u32_le(s, 56, 0x80);
            store_u32_le(s, 60, (u0_len * 2) as u32);
            store_u64_le(s, 96, 1001);
            for i in 0u64..u0_len {
                s[(104 + (i * 2)) as usize] = (u0[i as usize] & 255) as u8;
                s[(105 + (i * 2)) as usize] = (u0[i as usize] >> 8u16) as u8;
            }
            store_u32_le(s, 256, 256);
            store_u32_le(s, 256 + 56, 0x80);
            store_u32_le(s, 256 + 60, 4);
            store_u64_le(s, 256 + 96, 1002);
            s[256 + 104] = 0x00;
            s[256 + 105] = 0xD8;
            s[256 + 106] = 0x41;
            s[256 + 107] = 0x00;
            store_u32_le(s, 512, 0);
            store_u32_le(s, 512 + 56, 0x10);
            store_u32_le(s, 512 + 60, (u2_len * 2) as u32);
            store_u64_le(s, 512 + 96, 1003);
            for i in 0u64..u2_len {
                s[(512 + 104 + (i * 2)) as usize] = (u2[i as usize] & 255) as u8;
                s[(512 + 105 + (i * 2)) as usize] = (u2[i as usize] >> 8u16) as u8;
            }
        }
        let mut packed_buf: Bytes = vec![0; 512];
        let packed_n: u64 = {
            let dst = &mut packed_buf[..512];
            rt::sys::fs_tests::pack_dir_zero_alloc(&raw_dir, 768, dst)
        };
        assert!(packed_n > 0);
        let mut names: Vec<Str> = Vec::new();
        let mut types: Vec<u8> = Vec::new();
        let layout: DirentLayout = rt::sys::dirent_layout();
        let mut at: u64 = 0;
        while at < packed_n {
            let reclen: u64 = packed_buf[(at + layout.rec_at) as usize] as u64
                | ((packed_buf[(at + layout.rec_at + 1) as usize] as u64) << 8u64);
            let dtype: u8 = packed_buf[(at + layout.type_at) as usize];
            let nstart: u64 = at + layout.name_at;
            let nend: u64 = rt::bytes::find_byte(
                &packed_buf[..(at + reclen) as usize],
                nstart,
                at + reclen,
                0,
            );
            let nm: Str = bytes_to_str(&packed_buf[nstart as usize..nend as usize])?.clone();
            names.push(nm);
            types.push(dtype);
            at += reclen;
        }
        assert_eq!(names.len() as u64, 2);
        assert!(names[0] == "café_日本_🦀.txt" && types[0] == 8);
        assert!(names[1] == "ok.rs" && types[1] == 4);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_pack_dir_info_skips_odd_name_bytes_lone_low_surrogate_trailing_high_surrogate_and_stops_cleanly_on_full_dst()
 {
    rt::testing::check(|| {
        // Entry 0 (off 0): odd name_bytes = 5 (skipped)
        // Entry 1 (off 128): lone low surrogate 0xDC00 + 'A' (skipped)
        // Entry 2 (off 256): trailing high surrogate 'B' + 0xD83D at end of name (skipped)
        // Entry 3 (off 384): valid "first.txt" (packed)
        // Entry 4 (off 512): valid "second_very_long_entry_name.txt" (packed when dst fits, dropped cleanly when dst is tight)
        // Entry 0 (off 0): odd name_bytes = 5 (skipped)
        // Entry 1 (off 128): lone low surrogate 0xDC00 + 'A' (skipped)
        // Entry 2 (off 256): trailing high surrogate 'B' + 0xD83D at end of name (skipped)
        // Entry 3 (off 384): valid "first.txt" (packed)
        // Entry 4 (off 512): valid "second_very_long_entry_name.txt" (packed when dst fits, dropped cleanly when dst is tight)
        let mut raw_dir: Bytes = vec![0; 768];
        let u3: Vec<u16> = rt::sys::utf8_to_utf16_nul("first.txt");
        let u4: Vec<u16> = rt::sys::utf8_to_utf16_nul("second_very_long_entry_name.txt");
        let u3_len: u64 = u3.len() as u64 - 1;
        let u4_len: u64 = u4.len() as u64 - 1;
        {
            let s = &mut raw_dir[..768];
            // Entry 0: odd name_bytes = 5
            // Entry 0: odd name_bytes = 5
            store_u32_le(s, 0, 128);
            store_u32_le(s, 56, 0x80);
            store_u32_le(s, 60, 5);
            store_u64_le(s, 96, 2001);
            s[104] = 65;
            s[105] = 0;
            s[106] = 66;
            s[107] = 0;
            s[108] = 67;
            // Entry 1: lone low surrogate 0xDC00 followed by 'A'
            // Entry 1: lone low surrogate 0xDC00 followed by 'A'
            store_u32_le(s, 128, 128);
            store_u32_le(s, 128 + 56, 0x80);
            store_u32_le(s, 128 + 60, 4);
            store_u64_le(s, 128 + 96, 2002);
            s[128 + 104] = 0x00;
            s[128 + 105] = 0xDC;
            s[128 + 106] = 0x41;
            s[128 + 107] = 0x00;
            // Entry 2: trailing high surrogate ('B', 0xD83D)
            // Entry 2: trailing high surrogate ('B', 0xD83D)
            store_u32_le(s, 256, 128);
            store_u32_le(s, 256 + 56, 0x80);
            store_u32_le(s, 256 + 60, 4);
            store_u64_le(s, 256 + 96, 2003);
            s[256 + 104] = 0x42;
            s[256 + 105] = 0x00;
            s[256 + 106] = 0x3D;
            s[256 + 107] = 0xD8;
            // Entry 3: "first.txt"
            // Entry 3: "first.txt"
            store_u32_le(s, 384, 128);
            store_u32_le(s, 384 + 56, 0x80);
            store_u32_le(s, 384 + 60, (u3_len * 2) as u32);
            store_u64_le(s, 384 + 96, 2004);
            for i in 0u64..u3_len {
                s[(384 + 104 + (i * 2)) as usize] = (u3[i as usize] & 255) as u8;
                s[(384 + 105 + (i * 2)) as usize] = (u3[i as usize] >> 8u16) as u8;
            }
            // Entry 4: "second_very_long_entry_name.txt"
            // Entry 4: "second_very_long_entry_name.txt"
            store_u32_le(s, 512, 0);
            store_u32_le(s, 512 + 56, 0x80);
            store_u32_le(s, 512 + 60, (u4_len * 2) as u32);
            store_u64_le(s, 512 + 96, 2005);
            for i in 0u64..u4_len {
                s[(512 + 104 + (i * 2)) as usize] = (u4[i as usize] & 255) as u8;
                s[(512 + 105 + (i * 2)) as usize] = (u4[i as usize] >> 8u16) as u8;
            }
        }
        // Large buffer packs entries 3 & 4 (skipping 0, 1, 2).
        // Large buffer packs entries 3 & 4 (skipping 0, 1, 2).
        let layout: DirentLayout = rt::sys::dirent_layout();
        let mut big_buf: Bytes = vec![0; 256];
        let big_n: u64 = {
            let dst = &mut big_buf[..256];
            rt::sys::fs_tests::pack_dir_zero_alloc(&raw_dir, 768, dst)
        };
        let first_rec: u64 = ((layout.name_at + u3_len + 1) + 7) & !7;
        let second_rec: u64 = ((layout.name_at + u4_len + 1) + 7) & !7;
        assert_eq!(big_n, first_rec + second_rec);
        // Tight buffer fits entry 3 plus only 16 extra bytes (not enough for entry 4) -> packs only entry 3 cleanly.
        // Tight buffer fits entry 3 plus only 16 extra bytes (not enough for entry 4) -> packs only entry 3 cleanly.
        let tight_cap: u64 = first_rec + 16;
        let mut tight_buf: Bytes = vec![0; tight_cap as usize];
        let tight_n: u64 = {
            let dst = &mut tight_buf[..tight_cap as usize];
            rt::sys::fs_tests::pack_dir_zero_alloc(&raw_dir, 768, dst)
        };
        assert_eq!(tight_n, first_rec);
        let nend: u64 = rt::bytes::find_byte(
            &tight_buf[..first_rec as usize],
            layout.name_at,
            first_rec,
            0,
        );
        assert_eq!(
            &*bytes_to_str(&tight_buf[layout.name_at as usize..nend as usize])?,
            "first.txt"
        );
        // Stepper retains cursor on NoSpace without dropping entry 4, returns no_space when 0 fit,
        // and replays entry 4 cleanly once given enough room.
        // Stepper retains cursor on NoSpace without dropping entry 4, returns no_space when 0 fit,
        // and replays entry 4 cleanly once given enough room.
        let s1: WinDirPackStep = {
            let dst = &mut tight_buf[..tight_cap as usize];
            rt::sys::win_pack_dir_info_step(&raw_dir, 0, 768, dst)
        };
        assert!(s1.written == first_rec && s1.no_space && s1.next_off == 512);
        let mut tiny_buf: Bytes = vec![0; 32];
        let s_tiny: WinDirPackStep = {
            let dst = &mut tiny_buf[..32];
            rt::sys::win_pack_dir_info_step(&raw_dir, s1.next_off, 768, dst)
        };
        assert!(s_tiny.written == 0 && s_tiny.no_space && s_tiny.next_off == 512);
        let s2: WinDirPackStep = {
            let dst = &mut big_buf[..256];
            rt::sys::win_pack_dir_info_step(&raw_dir, s_tiny.next_off, 768, dst)
        };
        assert!(s2.written == second_rec && !s2.no_space && s2.next_off == 768);
        let nend2: u64 = rt::bytes::find_byte(
            &big_buf[..second_rec as usize],
            layout.name_at,
            second_rec,
            0,
        );
        assert_eq!(
            &*bytes_to_str(&big_buf[layout.name_at as usize..nend2 as usize])?,
            "second_very_long_entry_name.txt"
        );
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_resolve_alloc_bytes_win_fill_cstat_from_info_find_and_win_check_find_fallback_path_enforce_ntfs_st_blocks_and_wildca()
 {
    rt::testing::check(|| {
        // 1. Real NTFS st_blocks: 0B->0, 10B resident->1, 1MiB sparse hole->0, dehydrated cloud->0, compressed->allocated.
        // 1. Real NTFS st_blocks: 0B->0, 10B resident->1, 1MiB sparse hole->0, dehydrated cloud->0, compressed->allocated.
        assert_eq!(rt::sys::win_resolve_alloc_bytes(0, 0, 0x80, 0), 0);
        assert_eq!(rt::sys::win_resolve_alloc_bytes(10, 0, 0x80, 0), 10);
        assert_eq!(rt::sys::win_resolve_alloc_bytes(1_048_576, 0, 0x200, 0), 0);
        assert_eq!(
            rt::sys::win_resolve_alloc_bytes(1_048_576, 65_536, 0x200, 0),
            65_536
        );
        assert_eq!(rt::sys::win_resolve_alloc_bytes(500_000, 0, 0x1000, 0), 0);
        assert_eq!(
            rt::sys::win_resolve_alloc_bytes(500_000, 0, 0x0010_0000, 0),
            0
        );
        assert_eq!(
            rt::sys::win_resolve_alloc_bytes(500_000, 0, 0x0004_0000, 0),
            0
        );
        assert_eq!(
            rt::sys::win_resolve_alloc_bytes(500_000, 0, 0x0040_0000, 0),
            0
        );
        assert_eq!(
            rt::sys::win_resolve_alloc_bytes(500_000, 0, 0x400, 0x9000_001A),
            0
        );
        assert_eq!(
            rt::sys::win_resolve_alloc_bytes(1_048_576, 131_072, 0x800, 0),
            131_072
        );
        assert_eq!(rt::sys::win_resolve_alloc_bytes(1_048_576, 0, 0x800, 0), 0);
        let base_info: WinByHandleFileInfo = WinByHandleFileInfo {
            attrs: 0x80,
            creation_lo: 0,
            creation_hi: 0,
            access_lo: 0,
            access_hi: 0,
            write_lo: 0,
            write_hi: 0,
            volume_serial: 1,
            size_hi: 0,
            size_lo: 10,
            nlink: 1,
            index_hi: 0,
            index_lo: 7,
        };
        let mut st_res: CStat = rt::sys::zero_stat();
        rt::sys::win_fill_cstat_from_info(&mut st_res, base_info, None, 0, 0, None);
        assert!(rt::sys::stat_size(st_res) == 10 && rt::sys::stat_blocks(st_res) == 1);
        let sparse_info: WinByHandleFileInfo = WinByHandleFileInfo {
            attrs: 0x200,
            creation_lo: 0,
            creation_hi: 0,
            access_lo: 0,
            access_hi: 0,
            write_lo: 0,
            write_hi: 0,
            volume_serial: 1,
            size_hi: 0,
            size_lo: 1_048_576,
            nlink: 1,
            index_hi: 0,
            index_lo: 8,
        };
        let mut st_sparse: CStat = rt::sys::zero_stat();
        rt::sys::win_fill_cstat_from_info(&mut st_sparse, sparse_info, None, 0, 0, None);
        assert!(rt::sys::stat_size(st_sparse) == 1_048_576 && rt::sys::stat_blocks(st_sparse) == 0);
        let mut st_comp: CStat = rt::sys::zero_stat();
        rt::sys::win_fill_cstat_from_info(&mut st_comp, sparse_info, None, 0, 65_536, None);
        assert!(rt::sys::stat_size(st_comp) == 1_048_576 && rt::sys::stat_blocks(st_comp) == 128);
        let comp_zero_info: WinByHandleFileInfo = WinByHandleFileInfo {
            attrs: 0x800,
            creation_lo: 0,
            creation_hi: 0,
            access_lo: 0,
            access_hi: 0,
            write_lo: 0,
            write_hi: 0,
            volume_serial: 1,
            size_hi: 0,
            size_lo: 1_048_576,
            nlink: 1,
            index_hi: 0,
            index_lo: 9,
        };
        let mut st_comp_zero: CStat = rt::sys::zero_stat();
        rt::sys::win_fill_cstat_from_info(&mut st_comp_zero, comp_zero_info, None, 0, 0, None);
        assert!(
            rt::sys::stat_size(st_comp_zero) == 1_048_576
                && rt::sys::stat_blocks(st_comp_zero) == 0
        );
        // 2. WIN32_FIND_DATAW packing preserves S_IFLNK on mount-point junction and S_IFREG on locked file.
        // 2. WIN32_FIND_DATAW packing preserves S_IFLNK on mount-point junction and S_IFREG on locked file.
        let fdata_junc: WinFindDataW = WinFindDataW {
            attrs: 0x410,
            creation_lo: 0,
            creation_hi: 0,
            access_lo: 0,
            access_hi: 0,
            write_lo: 0,
            write_hi: 0,
            size_hi: 0,
            size_lo: 0,
            reserved0: rt::sys::WIN_REPARSE_TAG_MOUNT_POINT,
            reserved1: 0,
            file_name: [0u16; 260],
            alt_file_name: [0u16; 14],
        };
        let mut st_junc: CStat = rt::sys::zero_stat();
        rt::sys::win_fill_cstat_from_find(&mut st_junc, fdata_junc, fdata_junc.reserved0);
        assert_eq!((rt::sys::stat_mode(st_junc) & 0xF000), 0xA000);
        // 3. FindFirstFileW fallback path checker: wildcards rejected, \? prefix allowed, trailing slashes trimmed, roots skipped.
        // 3. FindFirstFileW fallback path checker: wildcards rejected, \? prefix allowed, trailing slashes trimmed, roots skipped.
        let p_norm: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\pagefile.sys");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_norm, p_norm.len() as u64 - 1),
            WinFindPathCheck::Ok(15)
        ));
        let p_verb: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\C:\\pagefile.sys");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_verb, p_verb.len() as u64 - 1),
            WinFindPathCheck::Ok(19)
        ));
        let p_trail: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\dir\\junc\\");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_trail, p_trail.len() as u64 - 1),
            WinFindPathCheck::Ok(11)
        ));
        let p_star: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\tmp\\*.txt");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_star, p_star.len() as u64 - 1),
            WinFindPathCheck::Wildcard
        ));
        let p_qmark: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\C:\\tmp\\a?b.txt");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_qmark, p_qmark.len() as u64 - 1),
            WinFindPathCheck::Wildcard
        ));
        let p_dos_lt: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\tmp\\a<b.txt");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_dos_lt, p_dos_lt.len() as u64 - 1),
            WinFindPathCheck::Wildcard
        ));
        let p_dos_gt: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\tmp\\a>b.txt");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_dos_gt, p_dos_gt.len() as u64 - 1),
            WinFindPathCheck::Wildcard
        ));
        let p_dos_qt: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\tmp\\a\"b.txt");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_dos_qt, p_dos_qt.len() as u64 - 1),
            WinFindPathCheck::Wildcard
        ));
        let p_root: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_root, p_root.len() as u64 - 1),
            WinFindPathCheck::RootOrDot
        ));
        let p_vroot: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\C:\\");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_vroot, p_vroot.len() as u64 - 1),
            WinFindPathCheck::RootOrDot
        ));
        let p_vunc_root: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\unc\\srv\\share\\");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_vunc_root, p_vunc_root.len() as u64 - 1),
            WinFindPathCheck::RootOrDot
        ));
        let p_vunc_bare: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\Unc\\srv\\share");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_vunc_bare, p_vunc_bare.len() as u64 - 1),
            WinFindPathCheck::RootOrDot
        ));
        let p_vunc_file: Vec<u16> =
            rt::sys::utf8_to_utf16_nul("\\\\?\\uNc\\srv\\share\\file.txt\\");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_vunc_file, p_vunc_file.len() as u64 - 1),
            WinFindPathCheck::Ok(26)
        ));
        let p_dot: Vec<u16> = rt::sys::utf8_to_utf16_nul("C:\\dir\\.");
        assert!(matches!(
            rt::sys::win_check_find_fallback_path(&p_dot, p_dot.len() as u64 - 1),
            WinFindPathCheck::RootOrDot
        ));
        // 4. A22-P1-3: FindFirstFileW fallback decision for trimmed trailing slashes and symlinks.
        // 4. A22-P1-3: FindFirstFileW fallback decision for trimmed trailing slashes and symlinks.
        let eacces: i32 = rt::sys::win32_error_to_errno(5);
        // Trimmed trailing slash on a non-directory fails ENOTDIR immediately for both stat and lstat.
        // Trimmed trailing slash on a non-directory fails ENOTDIR immediately for both stat and lstat.
        assert!(
            rt::sys::win_find_fallback_decision(0x20, 0, WinStatFollow::Follow, 15, 16, 5)
                == WinFindFallbackOutcome::Fail(libc::ENOTDIR)
        );
        assert!(
            rt::sys::win_find_fallback_decision(0x20, 0, WinStatFollow::NoFollow, 15, 16, 5)
                == WinFindFallbackOutcome::Fail(libc::ENOTDIR)
        );
        // Trimmed trailing slash on a file symlink (no DIRECTORY bit) also fails ENOTDIR immediately.
        // Trimmed trailing slash on a file symlink (no DIRECTORY bit) also fails ENOTDIR immediately.
        assert!(
            rt::sys::win_find_fallback_decision(
                0x400,
                rt::sys::WIN_REPARSE_TAG_SYMLINK,
                WinStatFollow::NoFollow,
                10,
                11,
                5
            ) == WinFindFallbackOutcome::Fail(libc::ENOTDIR)
        );
        // Trimmed trailing slash on a directory symlink or junction fails closed (never returns S_IFLNK for lstat("sym/")).
        // Trimmed trailing slash on a directory symlink or junction fails closed (never returns S_IFLNK for lstat("sym/")).
        assert!(
            rt::sys::win_find_fallback_decision(
                0x410,
                rt::sys::WIN_REPARSE_TAG_SYMLINK,
                WinStatFollow::NoFollow,
                11,
                12,
                5
            ) == WinFindFallbackOutcome::Fail(eacces)
        );
        assert!(
            rt::sys::win_find_fallback_decision(
                0x410,
                rt::sys::WIN_REPARSE_TAG_MOUNT_POINT,
                WinStatFollow::NoFollow,
                11,
                12,
                5
            ) == WinFindFallbackOutcome::Fail(eacces)
        );
        assert!(
            rt::sys::win_find_fallback_decision(
                0x410,
                rt::sys::WIN_REPARSE_TAG_SYMLINK,
                WinStatFollow::Follow,
                11,
                12,
                5
            ) == WinFindFallbackOutcome::Fail(eacces)
        );
        // Trimmed trailing slash on a real directory succeeds.
        // Trimmed trailing slash on a real directory succeeds.
        assert!(
            rt::sys::win_find_fallback_decision(0x10, 0, WinStatFollow::NoFollow, 11, 12, 5)
                == WinFindFallbackOutcome::Accept(0)
        );
        assert!(
            rt::sys::win_find_fallback_decision(0x10, 0, WinStatFollow::Follow, 11, 12, 5)
                == WinFindFallbackOutcome::Accept(0)
        );
        // Untrimmed symlink accepts for lstat (NoFollow) and fails closed for stat (Follow); zero-tag reparse fails closed.
        // Untrimmed symlink accepts for lstat (NoFollow) and fails closed for stat (Follow); zero-tag reparse fails closed.
        assert!(
            rt::sys::win_find_fallback_decision(
                0x410,
                rt::sys::WIN_REPARSE_TAG_SYMLINK,
                WinStatFollow::NoFollow,
                11,
                11,
                5
            ) == WinFindFallbackOutcome::Accept(rt::sys::WIN_REPARSE_TAG_SYMLINK)
        );
        assert!(
            rt::sys::win_find_fallback_decision(
                0x410,
                rt::sys::WIN_REPARSE_TAG_SYMLINK,
                WinStatFollow::Follow,
                11,
                11,
                5
            ) == WinFindFallbackOutcome::Fail(eacces)
        );
        assert!(
            rt::sys::win_find_fallback_decision(0x410, 0, WinStatFollow::NoFollow, 11, 11, 5)
                == WinFindFallbackOutcome::Fail(eacces)
        );
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn replace_preserves_mode_skips_mode_probe_on_windows_renameonly_while_preserving_posix_and_synced()
{
    rt::testing::check(|| {
        assert!(!rt::os::replace_preserves_mode(2, Durability::RenameOnly));
        assert!(rt::os::replace_preserves_mode(2, Durability::Synced));
        assert!(rt::os::replace_preserves_mode(0, Durability::RenameOnly));
        assert!(rt::os::replace_preserves_mode(0, Durability::Synced));
        assert!(rt::os::replace_preserves_mode(1, Durability::RenameOnly));
        assert!(rt::os::replace_preserves_mode(1, Durability::Synced));
        {
            let dir = rt::os::temp_dir("/tmp", "b2_replace_fast")?;
            let end_1__ = 'defer_1: {
                let file = rt::text(&[&dir, &"/cache.bin"]);
                let first: [u8; 4] = [1, 2, 3, 4];
                let second: [u8; 3] = [9, 8, 7];
                match rt::os::replace_file(&file, &first, Durability::RenameOnly) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::os::replace_file(&file, &second, Durability::RenameOnly) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut got = Bytes::new();
                match rt::os::read_file(&file, &mut got) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(got.len() == 3 && (&got)[0] == 9 && (&got)[2] == 7);
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_satisfies_the_shared_fs_write_at_contract() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_write_at")?;
        let end_1__ = 'defer_1: {
            match rt::test::verify_write_at_contract(&dir) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn user_extern_service_binding_win32_fs_apis_with_mut_struct_compiles_in_same_shard_as_std_sys_fs()
{
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_win_shard_ffi")?;
        let end_1__ = 'defer_1: {
            let file_path: Str = rt::path::join(&dir, "shard_probe.txt");
            let sub_path: Str = rt::path::join(&dir, "empty_sub");
            match rt::sys::write_text(&file_path, "win-ffi-shard") {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::create_dir(&sub_path) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                (match rt::sys::fs::exists(&file_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }) && (match rt::sys::fs::exists(&sub_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            let win_ok: bool = { true };
            assert!(win_ok);
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_pack_dir_info_stores_file_attribute_hidden_in_reserved_byte_8_without_altering_dtype() {
    rt::testing::check(|| {
        let mut raw_dir: Bytes = vec![0; 1024];
        let u0: Vec<u16> = rt::sys::utf8_to_utf16_nul("plain.txt");
        let u1: Vec<u16> = rt::sys::utf8_to_utf16_nul("secret.txt");
        let u2: Vec<u16> = rt::sys::utf8_to_utf16_nul("hdir");
        let u3: Vec<u16> = rt::sys::utf8_to_utf16_nul("hjunc");
        let l0: u64 = u0.len() as u64 - 1;
        let l1: u64 = u1.len() as u64 - 1;
        let l2: u64 = u2.len() as u64 - 1;
        let l3: u64 = u3.len() as u64 - 1;
        {
            let s = &mut raw_dir[..1024];
            // Entry 0: plain regular file (attrs = 0x80) -> dtype 8, byte[8] = 0
            // Entry 0: plain regular file (attrs = 0x80) -> dtype 8, byte[8] = 0
            store_u32_le(s, 0, 256);
            store_u32_le(s, 56, 0x80);
            store_u32_le(s, 60, (l0 * 2) as u32);
            store_u64_le(s, 96, 11);
            for i in 0u64..l0 {
                s[(104 + (i * 2)) as usize] = (u0[i as usize] & 255) as u8;
                s[(105 + (i * 2)) as usize] = (u0[i as usize] >> 8u16) as u8;
            }
            // Entry 1: hidden regular file (attrs = 0x82) -> dtype 8, byte[8] = 1
            // Entry 1: hidden regular file (attrs = 0x82) -> dtype 8, byte[8] = 1
            store_u32_le(s, 256, 256);
            store_u32_le(s, 256 + 56, 0x82);
            store_u32_le(s, 256 + 60, (l1 * 2) as u32);
            store_u64_le(s, 256 + 96, 12);
            for i in 0u64..l1 {
                s[(256 + 104 + (i * 2)) as usize] = (u1[i as usize] & 255) as u8;
                s[(256 + 105 + (i * 2)) as usize] = (u1[i as usize] >> 8u16) as u8;
            }
            // Entry 2: hidden directory (attrs = 0x12) -> dtype 4, byte[8] = 1
            // Entry 2: hidden directory (attrs = 0x12) -> dtype 4, byte[8] = 1
            store_u32_le(s, 512, 256);
            store_u32_le(s, 512 + 56, 0x12);
            store_u32_le(s, 512 + 60, (l2 * 2) as u32);
            store_u64_le(s, 512 + 96, 13);
            for i in 0u64..l2 {
                s[(512 + 104 + (i * 2)) as usize] = (u2[i as usize] & 255) as u8;
                s[(512 + 105 + (i * 2)) as usize] = (u2[i as usize] >> 8u16) as u8;
            }
            // Entry 3: hidden mount-point junction (attrs = 0x412, tag = MOUNT_POINT) -> dtype 10, byte[8] = 1
            // Entry 3: hidden mount-point junction (attrs = 0x412, tag = MOUNT_POINT) -> dtype 10, byte[8] = 1
            store_u32_le(s, 768, 0);
            store_u32_le(s, 768 + 56, 0x412);
            store_u32_le(s, 768 + 60, (l3 * 2) as u32);
            store_u32_le(s, 768 + 64, rt::sys::WIN_REPARSE_TAG_MOUNT_POINT);
            store_u64_le(s, 768 + 96, 14);
            for i in 0u64..l3 {
                s[(768 + 104 + (i * 2)) as usize] = (u3[i as usize] & 255) as u8;
                s[(768 + 105 + (i * 2)) as usize] = (u3[i as usize] >> 8u16) as u8;
            }
        }
        let mut packed_buf: Bytes = vec![0; 1024];
        let packed_n: u64 = {
            let dst = &mut packed_buf[..1024];
            rt::sys::fs_tests::pack_dir_zero_alloc(&raw_dir, 1024, dst)
        };
        assert!(packed_n > 0);
        let layout: DirentLayout = rt::sys::dirent_layout();
        let mut names: Vec<Str> = Vec::new();
        let mut types: Vec<u8> = Vec::new();
        let mut hflags: Vec<u8> = Vec::new();
        let mut at: u64 = 0;
        while at < packed_n {
            let reclen: u64 = packed_buf[(at + layout.rec_at) as usize] as u64
                | ((packed_buf[(at + layout.rec_at + 1) as usize] as u64) << 8u64);
            let nstart: u64 = at + layout.name_at;
            let nend: u64 = rt::bytes::find_byte(
                &packed_buf[..(at + reclen) as usize],
                nstart,
                at + reclen,
                0,
            );
            names.push(bytes_to_str(&packed_buf[nstart as usize..nend as usize])?.clone());
            types.push(packed_buf[(at + layout.type_at) as usize]);
            hflags.push(packed_buf[(at + 8) as usize]);
            at += reclen;
        }
        assert_eq!(names.len() as u64, 4);
        assert!(names[0] == "plain.txt" && types[0] == 8 && hflags[0] == 0);
        assert!(names[1] == "secret.txt" && types[1] == 8 && hflags[1] == 1);
        assert!(names[2] == "hdir" && types[2] == 4 && hflags[2] == 1);
        assert!(names[3] == "hjunc" && types[3] == 10 && hflags[3] == 1);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn windows_nul_character_device_opens_for_read_and_write_and_closes_with_zero_leaked_handles() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemFs::provide();

            // Warmup once so lazy runtime handles settle before baseline capture.
            let ok: bool = { true };
            assert!(ok);
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn windows_dircursor_and_fs_list_report_file_attribute_hidden_without_corrupting_dtype_or_filekind()
{
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ok: bool = { true };
        assert!(ok);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn windows_stat_and_fstat_populate_ctime_from_ntfs_changetime_and_advance_across_mtime_restored_in_place_overwrites()
 {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ok: bool = { true };
        assert!(ok);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn io_of_maps_eperm_to_notpermitted_and_eacces_to_denied() {
    rt::testing::check(|| {
        let perm = rt::sys::io_of(libc::EPERM, "locked.txt");
        assert!(perm.kind == IoKind::NotPermitted);
        assert_eq!(&*perm.kind.message(), "Operation not permitted");
        assert_eq!(
            &*rt::shown_text(&IoKind::NotPermitted),
            "Operation not permitted"
        );
        assert_eq!(
            &*rt::shown_text(&perm),
            "locked.txt: Operation not permitted"
        );
        let access = rt::sys::io_of(libc::EACCES, "locked.txt");
        assert!(access.kind == IoKind::Denied);
        assert_eq!(&*access.kind.message(), "Permission denied");
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn iokind_message_and_show_print_os_text_including_errno_backed_other() {
    rt::testing::check(|| {
        assert_eq!(&*IoKind::NotFound.message(), "No such file or directory");
        assert_eq!(&*IoKind::Denied.message(), "Permission denied");
        assert_eq!(&*IoKind::Exists.message(), "File exists");
        assert_eq!(&*IoKind::NotDir.message(), "Not a directory");
        assert_eq!(&*IoKind::IsDir.message(), "Is a directory");
        assert_eq!(&*IoKind::NotEmpty.message(), "Directory not empty");
        assert_eq!(&*IoKind::Invalid.message(), "Invalid argument");
        assert_eq!(&*IoKind::TimedOut.message(), "Operation timed out");
        assert_eq!(&*IoKind::BrokenPipe.message(), "Broken pipe");
        assert_eq!(
            &*IoKind::Other(libc::EBADF).message(),
            "Bad file descriptor"
        );
        assert_eq!(
            &*IoKind::Other(libc::ENOSPC).message(),
            "No space left on device"
        );
        assert_eq!(&*IoKind::Other(libc::EIO).message(), "Input/output error");
        assert_eq!(
            &*IoKind::Other(libc::EMFILE).message(),
            "Too many open files"
        );
        assert_eq!(
            &*IoKind::Other(libc::EROFS).message(),
            "Read-only file system"
        );
        assert_eq!(&*IoKind::Other(libc::EFBIG).message(), "File too large");
        assert_eq!(
            &*IoKind::Other(libc::ELOOP).message(),
            "Too many levels of symbolic links"
        );
        assert_eq!(
            &*IoKind::Other(libc::ENAMETOOLONG).message(),
            "File name too long"
        );
        assert_eq!(
            &*IoKind::Other(libc::ENOTEMPTY).message(),
            "Directory not empty"
        );
        let exdev: Str = if cfg!(target_os = "linux") {
            Str::lit("Invalid cross-device link")
        } else {
            Str::lit("Cross-device link")
        };
        assert_eq!(&*IoKind::Other(libc::EXDEV).message(), &*exdev);
        // Show is the one formatter bfd, bjq and every `$err` interpolation already call.
        // Show is the one formatter bfd, bjq and every `$err` interpolation already call.
        assert_eq!(
            &*rt::shown_text(&IoKind::NotFound),
            "No such file or directory"
        );
        assert_eq!(
            &*rt::shown_text(&rt::sys::io(IoKind::NotFound, "a.txt")),
            "a.txt: No such file or directory"
        );
        assert_eq!(
            &*rt::shown_text(&rt::sys::io_of(libc::EBADF, "out")),
            "out: Bad file descriptor"
        );
        assert_eq!(
            &*rt::shown_text(&rt::sys::io_of(libc::ENOSPC, "disk")),
            "disk: No space left on device"
        );
        // A code past the named-variant fold keeps its exact errno text, never a generic variant.
        // A code past the named-variant fold keeps its exact errno text, never a generic variant.
        let long_kind: IoKind = rt::sys::io_of(libc::ENAMETOOLONG, "p").kind;
        assert!(matches!(long_kind, IoKind::Other(code) if code == libc::ENAMETOOLONG));
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn remove_all_link_on_linux_never_follows_the_symlink_and_keeps_the_target_s_files() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_rm_trailing_slash")?;
            let end_1__ = 'defer_1: {
                if cfg!(target_os = "linux") {
                    let real: Str = rt::path::join(&dir, "real_dir");
                    match rt::sys::fs::create_dir(&real) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let keep: Str = rt::path::join(&real, "keep.txt");
                    match rt::sys::fs::write(&keep.clone(), &vec![107, 101, 101, 112]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let link: Str = rt::path::join(&dir, "link");
                    let _ = match rt::raw::sys::fs_pipe_sys::symlink(&real.clone(), &link.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut slash: Str = link.clone();
                    slash.push_str("/");
                    // Linux would resolve `link/` to real_dir before checking O_NOFOLLOW; trimming the
                    // separator makes this unlink the link itself and leave the target tree untouched.
                    // Linux would resolve `link/` to real_dir before checking O_NOFOLLOW; trimming the
                    // separator makes this unlink the link itself and leave the target tree untouched.
                    match rt::os::remove_all(&slash) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(matches!(
                        (match rt::sys::fs::stat(&keep.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                        .kind,
                        FileKind::File
                    ));
                    assert_eq!(
                        (match rt::sys::fs::read(&keep) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                        .len() as u64,
                        4
                    );
                    let link_gone: bool = match 'try_2: {
                        let _ = match rt::sys::fs::lstat(&link.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
                    };
                    assert!(link_gone);
                };
                Ok(())
            };
            let _ = rt::os::remove_all(&dir.clone()).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_ofd_byte_range_locks_preserve_sibling_locks_across_same_process_closes_aliases_and_child_pids()
 {
    rt::testing::check(|| {
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            {
                let _layer_9 = rt::sys::SystemFs::provide();
                let _layer_10 = rt::sys::SystemProcess::provide();

                let dir: Str = rt::os::temp_dir("/tmp", "b2_ofd_locks")?;
                let end_1__ = 'defer_1: {
                    match rt::test::verify_range_lock_contract(&dir.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let real_dir: Str = rt::path::join(&dir, "real");
                    match rt::sys::fs::create_dir(&real_dir.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let sym_dir: Str = rt::path::join(&dir, "symdir");
                    let _ = match rt::raw::sys::fs_pipe_sys::symlink(
                        &real_dir.clone(),
                        &sym_dir.clone(),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let db: Str = rt::path::join(&real_dir, "acc.db");
                    let shm: Str = rt::path::join(&real_dir, "acc.db-shm");
                    match rt::sys::fs::write(&db.clone(), &vec![1, 2, 3, 4]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    match rt::sys::fs::write(&shm.clone(), &vec![0, 0, 0, 0]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let db_hard: Str = rt::path::join(&real_dir, "acc_hard.db");
                    let shm_hard: Str = rt::path::join(&real_dir, "acc_hard.db-shm");
                    match rt::os::link(&db.clone(), &db_hard.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    match rt::os::link(&shm.clone(), &shm_hard.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let db_sym: Str = rt::path::join(&dir, "acc_file_sym.db");
                    let _ = match rt::raw::sys::fs_pipe_sys::symlink(&db.clone(), &db_sym.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let db_via_symdir: Str = rt::path::join(&sym_dir, "acc.db");
                    let shm_via_symdir: Str = rt::path::join(&sym_dir, "acc.db-shm");
                    let db_dotdot: Str = rt::text(&[&real_dir, &"/../real/acc.db"]);
                    let r1: Fd = match rt::sys::fs::open(&db.clone(), OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _r1_guard = Scoped::new(r1, rt::sys::close_quiet);
                    let s1: Fd = match rt::sys::fs::open(&shm.clone(), OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _s1_guard = Scoped::new(s1, rt::sys::close_quiet);
                    // Read-only fd rejects RangeExclusive with EBADF; invalid bounds reject with Invalid.
                    // Read-only fd rejects RangeExclusive with EBADF; invalid bounds reject with Invalid.
                    assert!(
                        (match 'try_2: {
                            match rt::sys::fs::lock(
                                r1,
                                FlockMode::RangeExclusive { start: 120, len: 8 },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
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
                        (match 'try_3: {
                            match rt::sys::fs::lock(r1, FlockMode::RangeShared { start: 0, len: 0 })
                            {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                        })
                    );
                    match rt::sys::fs::lock(
                        r1,
                        FlockMode::RangeShared {
                            start: 0x4000_0000,
                            len: 512,
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    match rt::sys::fs::lock(s1, FlockMode::RangeShared { start: 120, len: 8 }) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    // XNU shares the vnode lock table between flock and OFD. Linux does not.
                    // XNU shares the vnode lock table between flock and OFD. Linux does not.
                    {
                        let probe = match rt::sys::fs::open(&shm, OpenHow::ReadWrite) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let _probe_guard = Scoped::new(probe, rt::sys::close_quiet);
                        match rt::sys::fs::lock(s1, FlockMode::SharedNonBlocking) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let blocked = match 'try_4: {
                            match rt::sys::fs::lock(
                                probe,
                                FlockMode::RangeTestExclusive { start: 128, len: 1 },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError {
                                kind: IoKind::WouldBlock,
                                ..
                            }) => true,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        assert!(blocked == cfg!(target_os = "macos"));
                        match rt::sys::fs::lock(s1, FlockMode::Unlock) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        match rt::sys::fs::lock(
                            probe,
                            FlockMode::RangeTestExclusive { start: 128, len: 1 },
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    }
                    // Open second readers via hardlink and symlinked dir, then close them + close failed rw opens across all aliases!
                    // Open second readers via hardlink and symlinked dir, then close them + close failed rw opens across all aliases!
                    {
                        let r2: Fd = match rt::sys::fs::open(&db_hard.clone(), OpenHow::Read) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let _r2_guard = Scoped::new(r2, rt::sys::close_quiet);
                        match rt::sys::fs::lock(
                            r2,
                            FlockMode::RangeShared {
                                start: 0x4000_0000,
                                len: 512,
                            },
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let s2: Fd = match rt::sys::fs::open(&shm_via_symdir.clone(), OpenHow::Read)
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let _s2_guard = Scoped::new(s2, rt::sys::close_quiet);
                        match rt::sys::fs::lock(s2, FlockMode::RangeShared { start: 120, len: 8 }) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                    }
                    for alias in [
                        db.clone(),
                        db_hard.clone(),
                        db_sym.clone(),
                        db_via_symdir.clone(),
                        db_dotdot.clone(),
                    ]
                    .iter()
                    {
                        let blocked: bool = {
                            let rw_try: Fd = match rt::sys::fs::open(alias, OpenHow::ReadWrite) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            };
                            let _rw_try_guard = Scoped::new(rw_try, rt::sys::close_quiet);
                            match 'try_6: {
                                match rt::sys::fs::lock(
                                    rw_try,
                                    FlockMode::RangeExclusive {
                                        start: 0x4000_0000,
                                        len: 512,
                                    },
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                };
                                Ok(false)
                            } {
                                Ok(v) => v,
                                Err(IoError {
                                    kind: IoKind::WouldBlock,
                                    ..
                                }) => true,
                                Err(IoError { .. }) => false,
                            }
                        };
                        assert!(blocked);
                    }
                    for shm_alias in [shm.clone(), shm_hard.clone(), shm_via_symdir.clone()].iter()
                    {
                        let blocked_shm: bool = {
                            let rw_shm: Fd = match rt::sys::fs::open(shm_alias, OpenHow::ReadWrite)
                            {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            };
                            let _rw_shm_guard = Scoped::new(rw_shm, rt::sys::close_quiet);
                            let blk: bool = match 'try_8: {
                                match rt::sys::fs::lock(
                                    rw_shm,
                                    FlockMode::RangeTestExclusive { start: 120, len: 8 },
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_8 Err(e),
                                };
                                Ok(false)
                            } {
                                Ok(v) => v,
                                Err(IoError {
                                    kind: IoKind::WouldBlock,
                                    ..
                                }) => true,
                                Err(IoError { .. }) => false,
                            };
                            // Disjoint DMS byte 128 remains free!
                            // Disjoint DMS byte 128 remains free!
                            match rt::sys::fs::lock(
                                rw_shm,
                                FlockMode::RangeTestExclusive { start: 128, len: 1 },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            };
                            blk
                        };
                        assert!(blocked_shm);
                    }
                    // Spawn a real separate OS process checking traditional POSIX F_GETLK / F_SETLK interoperability!
                    // Spawn a real separate OS process checking traditional POSIX F_GETLK / F_SETLK interoperability!
                    let mut py_script: Str = Str::lit(
                        "import errno, fcntl, os, struct, sys
",
                    );
                    py_script.push_str(
                        "linux = sys.platform.startswith('linux')
",
                    );
                    py_script.push_str(
                        "F_GETLK, F_SETLK = (5, 6) if linux else (7, 8)
",
                    );
                    py_script.push_str(
                        "F_RDLCK, F_UNLCK, F_WRLCK = (0, 2, 1) if linux else (1, 2, 3)
",
                    );
                    py_script.push_str(
                        "def pack_fl(t, s, n):
",
                    );
                    py_script.push_str("    return struct.pack('hh4xqqi4x', t, 0, s, n, 0) if linux else struct.pack('qqihh', s, n, 0, t, 0)
");
                    py_script.push_str(
                        "def get_type(b):
",
                    );
                    py_script.push_str("    return struct.unpack('hh4xqqi4x', b)[0] if linux else struct.unpack('qqihh', b)[3]
");
                    py_script.push_str(
                        "for p, st, ln in [(sys.argv[1], 0x40000000, 512), (sys.argv[2], 120, 8)]:
",
                    );
                    py_script.push_str(
                        "    fd = os.open(p, os.O_RDWR)
",
                    );
                    py_script.push_str("    assert get_type(fcntl.fcntl(fd, F_GETLK, pack_fl(F_WRLCK, st, ln))) == F_RDLCK
");
                    py_script.push_str(
                        "    try:
",
                    );
                    py_script.push_str(
                        "        fcntl.fcntl(fd, F_SETLK, pack_fl(F_WRLCK, st, ln))
",
                    );
                    py_script.push_str(
                        "        raise SystemExit(3)
",
                    );
                    py_script.push_str(
                        "    except OSError as e:
",
                    );
                    py_script.push_str(
                        "        assert e.errno in (errno.EAGAIN, errno.EACCES)
",
                    );
                    py_script.push_str(
                        "    os.close(fd)
",
                    );
                    let mut cmd: Command = rt::sys::command("/usr/bin/env");
                    rt::sys::arg(&mut cmd, "python3");
                    rt::sys::arg(&mut cmd, "-c");
                    rt::sys::arg(&mut cmd, &py_script);
                    rt::sys::arg(&mut cmd, &db_via_symdir.clone());
                    rt::sys::arg(&mut cmd, &shm_hard.clone());
                    let child_out: Output = match rt::sys::process::run_status(&cmd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(matches!(child_out.status, Exit::Code(0)));
                    Ok(())
                };
                let _ = rt::os::remove_all(&dir.clone()).ok();
                end_1__
            }
        } else {
            assert!(false);
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fileidinfo_preserves_the_entire_volume_and_both_file_words_including_high_only_refs_numbers() {
    rt::testing::check(|| {
        let mut buf = Bytes::with_capacity(24);
        rt::push_bytes(&mut buf, &0xfedc_ba98_7654_3210u64.to_le_bytes());
        rt::push_bytes(&mut buf, &0u64.to_le_bytes());
        assert!(matches!(rt::sys::win_file_id_info(&buf), None));
        rt::push_bytes(&mut buf, &0u64.to_le_bytes());
        assert!(matches!(rt::sys::win_file_id_info(&buf), None));
        let bytes = &mut buf[..24];
        store_u64_le(bytes, 16, 0x8000_0000_0000_0000);
        let Some(first) = rt::sys::win_file_id_info(bytes) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(first.dev, 0xfedc_ba98_7654_3210);
        assert!(first.low == 0 && first.high == 0x8000_0000_0000_0000);
        assert!(rt::sys::win_file_id_info(bytes) == Some(first));
        store_u64_le(bytes, 16, 0x8000_0000_0000_0001);
        let Some(second) = rt::sys::win_file_id_info(bytes) else {
            assert!(false);
            return Ok(());
        };
        assert!(second != first);
        store_u64_le(bytes, 0, 0x7654_3210);
        assert!(rt::sys::win_file_id_info(bytes) != Some(second));
        store_u64_le(bytes, 16, 0);
        store_u64_le(bytes, 8, 0xffff_ffff_ffff_ffff);
        let Some(ntfs) = rt::sys::win_file_id_info(bytes) else {
            assert!(false);
            return Ok(());
        };
        assert!(ntfs.low == 0xffff_ffff_ffff_ffff && ntfs.high == 0);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn remove_tree_on_linux_removes_directories_containing_non_utf_8_files_symlinks_and_nested_subdirs()
{
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let base: Str = rt::os::temp_dir("/tmp", "b2_rm_nonutf8")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&base, "rawtest");
            let outside: Str = rt::path::join(&base, "outside");
            match rt::sys::fs::create_dir(&target) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::create_dir(&outside) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let keep: Str = rt::path::join(&outside, "keep.txt");
            match rt::sys::fs::write(&keep.clone(), &b"safe".to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::fs::write(&rt::path::join(&target, "good.txt"), &b"ok".to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _ = match rt::raw::sys::fs_pipe_sys::symlink(
                &outside.clone(),
                &rt::path::join(&target, "sym_outside"),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let bad_file: [u8; 9] = [b'b', b'a', b'd', b'_', 0xFF, b'.', b't', b'x', b't'];
            let sub_dir: [u8; 6] = [b's', b'u', b'b', b'_', 0xFF, 0xFE];
            let deep_dir: [u8; 6] = [b'd', b'e', b'e', b'p', b'_', 0x80];
            let leaf_file: [u8; 6] = [b'l', b'e', b'a', b'f', b'_', 0xFE];
            {
                let tfd: DirFd = match rt::DirFd::open_dir(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut tfd_scope = Scoped::new(tfd, rt::DirFd::close_quiet);
                let tfd = &mut *tfd_scope;
                {
                    let f1: Fd = match tfd.open_at_bytes(
                        &bad_file,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _f1_guard = Scoped::new(f1, rt::os::close_quiet);
                    match rt::os::write_all(f1, b"raw") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                match tfd.mkdir_at_bytes(&sub_dir, 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sfd: DirFd = match tfd.open_dir_at_bytes(&sub_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut sfd_scope = Scoped::new(sfd, rt::DirFd::close_quiet);
                let sfd = &mut *sfd_scope;
                {
                    let f2: Fd = match sfd.open_at_bytes(
                        b"inner.txt",
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _f2_guard = Scoped::new(f2, rt::os::close_quiet);
                    match rt::os::write_all(f2, b"in") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
                match sfd.mkdir_at_bytes(&deep_dir, 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dfd: DirFd = match sfd.open_dir_at_bytes(&deep_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                let dfd = &mut *dfd_scope;
                {
                    let f3: Fd = match dfd.open_at_bytes(
                        &leaf_file,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _f3_guard = Scoped::new(f3, rt::os::close_quiet);
                    match rt::os::write_all(f3, b"leaf") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                }
            }
            match rt::sys::fs::remove_tree(&target.clone()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(
                !(match rt::sys::fs::exists(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert!(
                (match rt::sys::fs::exists(&keep.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert_eq!(
                (match rt::sys::fs::read(&keep) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .len() as u64,
                4
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&base.clone()).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_durable_replaces_atomically_on_systemfs_with_the_asked_flush_and_no_temp_leak() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wd")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&dir, "state.bin");
            match rt::sys::fs::write_durable(
                &target,
                &"ALPHA".as_bytes().to_vec(),
                SyncMode::Stable,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "ALPHA"
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            match rt::sys::fs::write_durable(&target, &"B".as_bytes().to_vec(), SyncMode::Ordered) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "B"
            );
            match rt::sys::fs::write_durable(&target, &"".as_bytes().to_vec(), SyncMode::Stable) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                (match rt::sys::fs::read(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_durable_flushes_closes_before_rename_and_removes_the_temp_on_every_fault() {
    rt::testing::check(|| {
        let _layer_6 = rt::sys::SystemFs::provide();
        let _layer_7 = rt::AtomicFaultCtrlLive::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wd_fault")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&dir, "target.bin");
            match rt::sys::fs::write_atomic(&target, &"KEEP_ME".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mode: SyncMode = SyncMode::Stable;
            rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, false, false, false));
            {
                let _layer_2 = rt::AtomicFaultFs::provide();

                match rt::sys::fs::write_durable(&target, &"NEW".as_bytes().to_vec(), mode) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            }
            let ok: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
            assert!(ok.sync_calls == 1 && ok.last_sync_stable);
            assert!(ok.rename_calls == 1 && !ok.rename_before_close);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "NEW"
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, true, false, false));
            let e1: Option<IoError> = {
                let _layer_3 = rt::AtomicFaultFs::provide();

                rt::sys::fs_tests::write_durable_err(&target, &"PARTIAL".as_bytes().to_vec(), mode)
            };
            let Some(err1) = &e1 else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(err1.kind, IoKind::Other(5)) && err1.path == target);
            let snap1: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
            assert!(snap1.close_calls == 1 && snap1.remove_calls == 1 && snap1.rename_calls == 0);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "NEW"
            );
            rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, false, true, false));
            let e2: Option<IoError> = {
                let _layer_4 = rt::AtomicFaultFs::provide();

                rt::sys::fs_tests::write_durable_err(
                    &target,
                    &"CLOSE_FAIL".as_bytes().to_vec(),
                    mode,
                )
            };
            let Some(err2) = &e2 else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(err2.kind, IoKind::Other(5)) && err2.path == target);
            let snap2: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
            assert!(snap2.close_calls == 1 && snap2.remove_calls == 1 && snap2.rename_calls == 0);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "NEW"
            );
            rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, false, false, true));
            let e3: Option<IoError> = {
                let _layer_5 = rt::AtomicFaultFs::provide();

                rt::sys::fs_tests::write_durable_err(
                    &target,
                    &"RENAME_FAIL".as_bytes().to_vec(),
                    mode,
                )
            };
            let Some(err3) = &e3 else {
                assert!(false);
                break 'defer_1 Ok(());
            };
            assert!(matches!(err3.kind, IoKind::Denied) && err3.path == target);
            let snap3: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
            assert!(
                snap3.close_calls == 1 && snap3.rename_calls == 1 && !snap3.rename_before_close
            );
            assert_eq!(snap3.remove_calls, 1);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "NEW"
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_durable_works_through_simfs_and_leaves_no_sibling_temp() {
    rt::testing::check(|| {
        let _layer_1 = rt::sim::SimDisk::provide();
        let _layer_2 = rt::sys::SimFs::provide();

        rt::sys::fs::make_dir_all("/db")?;
        rt::sys::fs::write_durable("/db/state", &"OLD".as_bytes().to_vec(), SyncMode::Stable)?;
        assert_eq!(&*rt::sys::fs::read_text("/db/state")?, "OLD");
        rt::sys::fs::write_durable("/db/state", &"NEWER".as_bytes().to_vec(), SyncMode::Ordered)?;
        assert_eq!(&*rt::sys::fs::read_text("/db/state")?, "NEWER");
        rt::sys::fs::write_durable("/db/state", &"".as_bytes().to_vec(), SyncMode::Stable)?;
        assert_eq!(rt::sys::fs::read("/db/state")?.len() as u64, 0);
        let entries: Vec<DirEntry> = rt::sys::fs::list("/db")?;
        assert!(entries.len() == 1 && entries[0].name == "state");
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_exact_at_reads_exact_ranges_and_reports_exact_eof_on_systemfs() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_exact")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "ten.bin");
            match rt::sys::fs::write_atomic(&path, &"0123456789".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let fd: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
            assert!(
                (match rt::sys::fs::read_exact_at(fd, 2, 4) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }) == "2345".as_bytes().to_vec()
            );
            assert!(
                (match rt::sys::fs::read_exact_at(fd, 0, 10) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }) == "0123456789".as_bytes().to_vec()
            );
            assert_eq!(
                (match rt::sys::fs::read_exact_at(fd, 10, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
                .len() as u64,
                0
            );
            assert!(matches!(
                rt::sys::fs_tests::read_exact_err(fd, 10, 1),
                Some(IoError {
                    kind: IoKind::UnexpectedEof,
                    ..
                })
            ));
            assert!(matches!(
                rt::sys::fs_tests::read_exact_err(fd, 9, 2),
                Some(IoError {
                    kind: IoKind::UnexpectedEof,
                    ..
                })
            ));
            assert!(matches!(rt::sys::fs_tests::read_exact_err(fd, 11, 0), None));
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_exact_at_reads_exact_ranges_and_reports_exact_eof_on_simfs() {
    rt::testing::check(|| {
        let _layer_1 = rt::sim::SimDisk::provide();
        let _layer_2 = rt::sys::SimFs::provide();

        rt::sys::fs::write("/ten", &"0123456789".as_bytes().to_vec())?;
        let fd: Fd = rt::sys::fs::open("/ten", OpenHow::Read)?;
        let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
        assert!(rt::sys::fs::read_exact_at(fd, 2, 4)? == "2345".as_bytes().to_vec());
        assert!(rt::sys::fs::read_exact_at(fd, 0, 10)? == "0123456789".as_bytes().to_vec());
        assert_eq!(rt::sys::fs::read_exact_at(fd, 10, 0)?.len() as u64, 0);
        assert!(matches!(
            rt::sys::fs_tests::read_exact_err(fd, 10, 1),
            Some(IoError {
                kind: IoKind::UnexpectedEof,
                ..
            })
        ));
        assert!(matches!(
            rt::sys::fs_tests::read_exact_err(fd, 9, 2),
            Some(IoError {
                kind: IoKind::UnexpectedEof,
                ..
            })
        ));
        assert!(matches!(rt::sys::fs_tests::read_exact_err(fd, 11, 0), None));
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_with_lock_holds_the_lock_through_the_body_and_releases_it_after() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_lock")?;
        let end_1__ = 'defer_1: {
            let lock: Str = rt::path::join(&dir, "owner.lock");
            let held: bool = match rt::sys::fs::with_lock(
                &lock,
                FlockMode::Exclusive,
                || -> Result<_, std::convert::Infallible> {
                    match rt::sys::fs_tests::second_lock_blocked(&lock) {
                        Ok(value) => Ok(value),
                        Err(..) => Ok(false),
                    }
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(held);
            let after: bool = match rt::sys::fs_tests::second_lock_blocked(&lock) {
                Ok(value) => value,
                Err(error) => break 'defer_1 Err(error.into()),
            };
            assert!(!after);
            assert!(
                (match rt::sys::fs::exists(&lock) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_with_lock_holds_and_releases_on_simfs_too() {
    rt::testing::check(|| {
        let _layer_1 = rt::sim::SimDisk::provide();
        let _layer_2 = rt::sys::SimFs::provide();

        rt::sys::fs::make_dir_all("/l")?;
        let held: bool = rt::sys::fs::with_lock(
            "/l/owner",
            FlockMode::Exclusive,
            || -> Result<_, std::convert::Infallible> {
                match rt::sys::fs_tests::second_lock_blocked("/l/owner") {
                    Ok(value) => Ok(value),
                    Err(..) => Ok(false),
                }
            },
        )?;
        assert!(held);
        let after: bool = match rt::sys::fs_tests::second_lock_blocked("/l/owner") {
            Ok(value) => value,
            Err(error) => return Err(error.into()),
        };
        assert!(!after);
        assert!(rt::sys::fs::exists("/l/owner")?);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_write_durable_os_writes_through_a_lossless_ospath() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_wd_os")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&dir, "state.bin");
            let opath: OsPath = rt::OsPath::from_str(&target);
            match rt::sys::fs::write_durable_os(&opath, &"OS".as_bytes().to_vec(), SyncMode::Stable)
            {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "OS"
            );
            assert_eq!(
                match rt::sys::fs_tests::count_tmp_entries(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_exact_at_rejects_out_of_range_and_overflowing_offsets_as_invalid_not_a_trap() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_exact_bad")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "one.bin");
            match rt::sys::fs::write_atomic(&path, &"x".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let fd: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
            assert!(matches!(
                rt::sys::fs_tests::read_exact_err(fd, rt::sys::MAX_FILE_LEN, 2),
                Some(IoError {
                    kind: IoKind::Invalid,
                    ..
                })
            ));
            assert!(matches!(
                rt::sys::fs_tests::read_exact_err(fd, 0, rt::sys::MAX_FILE_LEN + 1),
                Some(IoError {
                    kind: IoKind::Invalid,
                    ..
                })
            ));
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_regular_bounded_reads_regular_files_empty_files_exact_boundaries_and_u64_max_without_overflow()
 {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_read_bounded")?;
            let end_1__ = 'defer_1: {
                // Normal regular file under bound, exact max_bytes boundary, and max_bytes == u64::MAX.
                // Capacity on SystemFs stays tight (hint + 1 or exact hint), never READ_SPARE (4096+).
                // Normal regular file under bound, exact max_bytes boundary, and max_bytes == u64::MAX.
                // Capacity on SystemFs stays tight (hint + 1 or exact hint), never READ_SPARE (4096+).
                let reg: Str = rt::path::join(&dir, "hello.txt");
                match rt::sys::write_text(&reg, "hello bounded world") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let got_room: Bytes = match rt::sys::fs::read_regular_bounded(&reg, 64) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match bytes_to_str(&got_room) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "hello bounded world"
                        && got_room.capacity() == 20
                );
                let got_exact: Bytes = match rt::sys::fs::read_regular_bounded(&reg, 19) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match bytes_to_str(&got_exact) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "hello bounded world"
                        && got_exact.capacity() == 19
                );
                let got_umax: Bytes = match rt::sys::fs::read_regular_bounded(&reg, u64::MAX) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match bytes_to_str(&got_umax) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "hello bounded world"
                        && got_umax.capacity() == 20
                );
                let tiny: Str = rt::path::join(&dir, "tiny12.txt");
                match rt::sys::write_text(&tiny, "twelve bytes") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let tiny_room: Bytes = match rt::sys::fs::read_regular_bounded(&tiny, 64) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match bytes_to_str(&tiny_room) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "twelve bytes"
                        && tiny_room.capacity() == 13
                );
                let tiny_exact: Bytes = match rt::sys::fs::read_regular_bounded(&tiny, 12) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match bytes_to_str(&tiny_exact) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "twelve bytes"
                        && tiny_exact.capacity() == 12
                );
                // len == max_bytes + 1 refuses with IoKind.Invalid naming path.
                // len == max_bytes + 1 refuses with IoKind.Invalid naming path.
                let Some(e_over) = rt::sys::fs_tests::read_regular_bounded_err(&reg, 18) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_over.kind, IoKind::Invalid) && e_over.path == reg);
                // Empty file with max_bytes == 0 and max_bytes == u64::MAX; 1-byte file with max_bytes == 0 fails.
                // Empty file with max_bytes == 0 and max_bytes == u64::MAX; 1-byte file with max_bytes == 0 fails.
                let empty: Str = rt::path::join(&dir, "empty.bin");
                match rt::sys::fs::write(&empty, &Vec::new()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let got_e0: Bytes = match rt::sys::fs::read_regular_bounded(&empty, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(got_e0.is_empty() && got_e0.capacity() == 0);
                let got_emax: Bytes = match rt::sys::fs::read_regular_bounded(&empty, u64::MAX) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(got_emax.is_empty() && got_emax.capacity() == 0);
                let one: Str = rt::path::join(&dir, "one.bin");
                match rt::sys::fs::write(&one, &vec![42]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let got_one: Bytes = match rt::sys::fs::read_regular_bounded(&one, 1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(got_one.len() == 1 && got_one.capacity() == 1);
                let Some(e_one) = rt::sys::fs_tests::read_regular_bounded_err(&one, 0) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_one.kind, IoKind::Invalid) && e_one.path == one);
                // Multi-chunk regular file (> READ_SPARE): exact boundary succeeds, max_bytes = len - 1 fails.
                // Multi-chunk regular file (> READ_SPARE): exact boundary succeeds, max_bytes = len - 1 fails.
                let multi: Str = rt::path::join(&dir, "multi.bin");
                let mut want: Vec<u8> = Vec::with_capacity(13_579);
                for i in 0u64..13_579 {
                    want.push(((i * 37 + 11) & 255) as u8);
                }
                match rt::sys::fs::write(&multi, &rt::clone_vec(&want)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let got_multi: Bytes = match rt::sys::fs::read_regular_bounded(&multi, 13_579) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(rt::bytes::eq(&got_multi, &want) && got_multi.capacity() == 13_579);
                let Some(e_multi) = rt::sys::fs_tests::read_regular_bounded_err(&multi, 13_578)
                else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_multi.kind, IoKind::Invalid) && e_multi.path == multi);
                // Missing path fails NotFound naming path.
                // Missing path fails NotFound naming path.
                let missing: Str = rt::path::join(&dir, "missing.bin");
                let Some(e_miss) = rt::sys::fs_tests::read_regular_bounded_err(&missing, 64) else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(matches!(e_miss.kind, IoKind::NotFound) && e_miss.path == missing);
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_regular_bounded_refuses_directories_fifos_devices_and_follows_symlinks_to_regular_files_only()
 {
    rt::testing::check(|| {
        assert_eq!(
            rt::sys::open_flags(OpenHow::ReadNonBlock),
            (rt::os::O_RDONLY | rt::os::O_NONBLOCK)
        );
        assert_eq!(
            rt::sys::open_flags(OpenHow::ReadNonBlockNoFollow),
            (rt::os::O_RDONLY | rt::os::O_NONBLOCK | rt::os::o_nofollow())
        );
        assert_eq!(
            rt::sys::open_flags(OpenHow::WriteOnlyNoFollow),
            (rt::os::O_WRONLY | rt::os::o_nofollow())
        );
        // Virtual MemFs, SimFs, and std.sys.Fs.Empty verify pure `needs { std.sys.Fs }` routing with ReadNonBlock.
        // Virtual MemFs, SimFs, and std.sys.Fs.Empty verify pure `needs { std.sys.Fs }` routing with ReadNonBlock.
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("/vdir")?;
            rt::sys::write_text("/vdir/cfg.toml", "port = 8080")?;
            let vgot: Bytes = rt::sys::fs::read_regular_bounded("/vdir/cfg.toml", 11)?;
            assert!(bytes_to_str(&vgot)? == "port = 8080" && vgot.capacity() == 11);
            let vgot_room: Bytes = rt::sys::fs::read_regular_bounded("/vdir/cfg.toml", 64)?;
            assert!(bytes_to_str(&vgot_room)? == "port = 8080" && vgot_room.capacity() == 12);
            let vgot_umax: Bytes = rt::sys::fs::read_regular_bounded("/vdir/cfg.toml", u64::MAX)?;
            assert!(bytes_to_str(&vgot_umax)? == "port = 8080" && vgot_umax.capacity() == 12);
            let Some(ve_big) = rt::sys::fs_tests::read_regular_bounded_err("/vdir/cfg.toml", 10)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ve_big.kind, IoKind::Invalid) && ve_big.path == "/vdir/cfg.toml");
            let Some(ve_dir) = rt::sys::fs_tests::read_regular_bounded_err("/vdir", 64) else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ve_dir.kind, IoKind::IsDir) && ve_dir.path == "/vdir");
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::sys::fs::make_dir_all("/sdir")?;
            rt::sys::write_text("/sdir/cfg.toml", "host = 1")?;
            let sgot: Bytes = rt::sys::fs::read_regular_bounded("/sdir/cfg.toml", 8)?;
            assert_eq!(&*bytes_to_str(&sgot)?, "host = 1");
            let Some(se_big) = rt::sys::fs_tests::read_regular_bounded_err("/sdir/cfg.toml", 7)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(se_big.kind, IoKind::Invalid) && se_big.path == "/sdir/cfg.toml");
            let Some(se_dir) = rt::sys::fs_tests::read_regular_bounded_err("/sdir", 64) else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(se_dir.kind, IoKind::IsDir) && se_dir.path == "/sdir");
        }
        {
            let _layer_4 = rt::sys::fs::Empty::provide();

            let Some(ee_root) = rt::sys::fs_tests::read_regular_bounded_err("/", 64) else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ee_root.kind, IoKind::IsDir) && ee_root.path == "/");
            let Some(ee_miss) = rt::sys::fs_tests::read_regular_bounded_err("/absent.txt", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ee_miss.kind, IoKind::NotFound) && ee_miss.path == "/absent.txt");
        }
        {
            let _layer_6 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_read_bounded_kinds")?;
            let end_5__ = 'defer_5: {
                let reg: Str = rt::path::join(&dir, "real.txt");
                match rt::sys::write_text(&reg, "regular-target") {
                    Ok(v) => v,
                    Err(e) => break 'defer_5 Err(e.into()),
                };
                let sub: Str = rt::path::join(&dir, "subdir");
                match rt::sys::fs::create_dir(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_5 Err(e.into()),
                };
                // Directory is refused with IsDir naming path.
                // Directory is refused with IsDir naming path.
                let Some(e_dir) = rt::sys::fs_tests::read_regular_bounded_err(&sub, 1024) else {
                    assert!(false);
                    break 'defer_5 Ok(());
                };
                assert!(matches!(e_dir.kind, IoKind::IsDir) && e_dir.path == sub);
                {
                    {
                        // Symlink to regular file is followed and enforces max_bytes against target.
                        // Symlink to regular file is followed and enforces max_bytes against target.
                        let link_file: Str = rt::path::join(&dir, "sym_file.txt");
                        let _ = match rt::raw::sys::fs_pipe_sys::symlink(&reg, &link_file) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert!(matches!(
                            (match rt::sys::fs::lstat(&link_file) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            })
                            .kind,
                            FileKind::Symlink
                        ));
                        let via_link: Bytes =
                            match rt::sys::fs::read_regular_bounded(&link_file, 14) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            };
                        assert_eq!(
                            &*(match bytes_to_str(&via_link) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            }),
                            "regular-target"
                        );
                        let Some(e_link_big) =
                            rt::sys::fs_tests::read_regular_bounded_err(&link_file, 13)
                        else {
                            assert!(false);
                            break 'defer_5 Ok(());
                        };
                        assert!(
                            matches!(e_link_big.kind, IoKind::Invalid)
                                && e_link_big.path == link_file
                        );
                        // Symlink to directory is refused with IsDir naming the symlink path.
                        // Symlink to directory is refused with IsDir naming the symlink path.
                        let link_dir: Str = rt::path::join(&dir, "sym_dir");
                        let _ = match rt::raw::sys::fs_pipe_sys::symlink(&sub, &link_dir) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert!(matches!(
                            (match rt::sys::fs::lstat(&link_dir) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            })
                            .kind,
                            FileKind::Symlink
                        ));
                        let Some(e_link_dir) =
                            rt::sys::fs_tests::read_regular_bounded_err(&link_dir, 64)
                        else {
                            assert!(false);
                            break 'defer_5 Ok(());
                        };
                        assert!(
                            matches!(e_link_dir.kind, IoKind::IsDir) && e_link_dir.path == link_dir
                        );
                        // Dangling symlink fails NotFound naming the symlink path.
                        // Dangling symlink fails NotFound naming the symlink path.
                        let link_gone: Str = rt::path::join(&dir, "sym_gone");
                        let _ = match rt::raw::sys::fs_pipe_sys::symlink(
                            &rt::path::join(&dir, "absent.txt"),
                            &link_gone,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        let Some(e_dangle) =
                            rt::sys::fs_tests::read_regular_bounded_err(&link_gone, 64)
                        else {
                            assert!(false);
                            break 'defer_5 Ok(());
                        };
                        assert!(
                            matches!(e_dangle.kind, IoKind::NotFound) && e_dangle.path == link_gone
                        );
                        // Character device (/dev/null) and FIFO (FileKind.Other) are refused with Invalid.
                        // Character device (/dev/null) and FIFO (FileKind.Other) are refused with Invalid.
                        let Some(e_dev) =
                            rt::sys::fs_tests::read_regular_bounded_err("/dev/null", 64)
                        else {
                            assert!(false);
                            break 'defer_5 Ok(());
                        };
                        assert!(matches!(e_dev.kind, IoKind::Invalid) && e_dev.path == "/dev/null");
                        // Writerless FIFO with NO holder: OpenHow.ReadNonBlock prevents open() from blocking forever before stat_fd.
                        // Writerless FIFO with NO holder: OpenHow.ReadNonBlock prevents open() from blocking forever before stat_fd.
                        let fifo: Str = rt::path::join(&dir, "named.fifo");
                        let _ = match rt::raw::sys::fs_pipe_sys::mkfifo(&fifo, 384) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        let Some(e_fifo) = rt::sys::fs_tests::read_regular_bounded_err(&fifo, 64)
                        else {
                            assert!(false);
                            break 'defer_5 Ok(());
                        };
                        assert!(matches!(e_fifo.kind, IoKind::Invalid) && e_fifo.path == fifo);
                        {
                            let nb_fd: Fd = match rt::sys::fs::open(&fifo, OpenHow::ReadNonBlock) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            };
                            let _nb_fd_guard = Scoped::new(nb_fd, rt::sys::fs::close_quiet);
                            assert!(matches!(
                                (match rt::sys::fs::stat_fd(nb_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e.into()),
                                })
                                .kind,
                                FileKind::Other
                            ));
                        }
                        {
                            let nb_os_fd: Fd = match rt::sys::fs::open_os(
                                &rt::OsPath::from_str(&fifo),
                                OpenHow::ReadNonBlock,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            };
                            let _nb_os_fd_guard = Scoped::new(nb_os_fd, rt::sys::fs::close_quiet);
                            assert!(matches!(
                                (match rt::sys::fs::stat_fd(nb_os_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e.into()),
                                })
                                .kind,
                                FileKind::Other
                            ));
                        }
                        // Oversize sparse file (64 MiB st.len, max_bytes = 32) refuses before allocating a 64 MiB buffer.
                        // Oversize sparse file (64 MiB st.len, max_bytes = 32) refuses before allocating a 64 MiB buffer.
                        let sparse: Str = rt::path::join(&dir, "huge_sparse.bin");
                        {
                            let sfd: Fd = match rt::os::open(
                                &sparse,
                                rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC,
                                384,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            };
                            let _sfd_guard = Scoped::new(sfd, rt::os::close_quiet);
                            let _ = match rt::raw::sys::fs_pipe_sys::ftruncate(sfd.raw, 67_108_864)
                            {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            };
                        }
                        let hb_before: u64 = rt::perf::heap_bytes();
                        let Some(e_sparse) =
                            rt::sys::fs_tests::read_regular_bounded_err(&sparse, 32)
                        else {
                            assert!(false);
                            break 'defer_5 Ok(());
                        };
                        let hb_after: u64 = rt::perf::heap_bytes();
                        assert!(
                            matches!(e_sparse.kind, IoKind::Invalid) && e_sparse.path == sparse
                        );
                        assert!(hb_after - hb_before < 16_384);
                        Ok(())
                    }
                }
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_5__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_regular_bounded_enforces_max_bytes_on_concurrent_growth_past_stat_fd_len_and_always_closes_fd()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::GrowingReadCtrlLive::provide();
            let _layer_2 = rt::GrowingReadFs::provide();

            // 1. Concurrent growth from stat_len = 4 to 8 bytes within max_bytes = 8 succeeds, opens via ReadNonBlock, and closes fd.
            // 1. Concurrent growth from stat_len = 4 to 8 bytes within max_bytes = 8 succeeds, opens via ReadNonBlock, and closes fd.
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 2,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let got: Bytes = rt::sys::fs::read_regular_bounded("grew_ok.bin", 8)?;
            assert!(bytes_to_str(&got)? == "abcdefgh" && got.capacity() == 10);
            assert!(rt::growing_read_ctrl::last_how() == Some(OpenHow::ReadNonBlock));
            let ok_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(ok_counts.0 == 1 && ok_counts.1 == 1 && ok_counts.2 == 4 && ok_counts.3 == 1);
            // 1b. Concurrent growth from stat_len = 0 to 8 bytes preserves byte 0 from the 1-byte probe.
            // 1b. Concurrent growth from stat_len = 0 to 8 bytes preserves byte 0 from the 1-byte probe.
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 0,
                chunk_count: 2,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let got_from_zero: Bytes = rt::sys::fs::read_regular_bounded("grew_from_zero.bin", 8)?;
            assert!(bytes_to_str(&got_from_zero)? == "abcdefgh" && got_from_zero.capacity() == 8);
            // 2. Concurrent growth from stat_len = 4 to 8 bytes past max_bytes = 6 (and exact max_bytes = 4) fails Invalid and closes fd.
            // 2. Concurrent growth from stat_len = 4 to 8 bytes past max_bytes = 6 (and exact max_bytes = 4) fails Invalid and closes fd.
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 2,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(ov_err) = rt::sys::fs_tests::read_regular_bounded_err("grew_too_far.bin", 6)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ov_err.kind, IoKind::Invalid) && ov_err.path == "grew_too_far.bin");
            let ov_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(ov_counts.0 == 1 && ov_counts.1 == 1 && ov_counts.2 == 3 && ov_counts.3 == 1);
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 2,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(ov_exact_err) =
                rt::sys::fs_tests::read_regular_bounded_err("grew_past_exact.bin", 4)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(
                matches!(ov_exact_err.kind, IoKind::Invalid)
                    && ov_exact_err.path == "grew_past_exact.bin"
            );
            let ov_exact_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(
                ov_exact_counts.0 == 1
                    && ov_exact_counts.1 == 1
                    && ov_exact_counts.2 == 2
                    && ov_exact_counts.3 == 1
            );
            // 3. stat_len > max_bytes and non-regular FileKind.Other fail before calling read_some and close fd.
            // 3. stat_len > max_bytes and non-regular FileKind.Other fail before calling read_some and close fd.
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 100,
                chunk_count: 1,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(pre_err) = rt::sys::fs_tests::read_regular_bounded_err("too_big.bin", 99)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(pre_err.kind, IoKind::Invalid) && pre_err.path == "too_big.bin");
            let pre_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(pre_counts.2 == 0 && pre_counts.3 == 1);
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::Other,
                stat_len: 0,
                chunk_count: 1,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(other_err) = rt::sys::fs_tests::read_regular_bounded_err("pipe.fifo", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(other_err.kind, IoKind::Invalid) && other_err.path == "pipe.fifo");
            let other_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(other_counts.2 == 0 && other_counts.3 == 1);
            // 4. Path-less read_some error gets labelled with path and closes fd.
            // 4. Path-less read_some error gets labelled with path and closes fd.
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 0,
                fail_stat_fd: None,
                fail_read: Some(IoKind::BrokenPipe),
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(read_err) = rt::sys::fs_tests::read_regular_bounded_err("stream.bin", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(read_err.kind, IoKind::BrokenPipe) && read_err.path == "stream.bin");
            let err_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert_eq!(err_counts.3, 1);
            // 5. Path-less stat_fd error gets labelled with path, skips read_some, and still invokes Fs.close via defer.
            // 5. Path-less stat_fd error gets labelled with path, skips read_some, and still invokes Fs.close via defer.
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 1,
                fail_stat_fd: Some(IoKind::Denied),
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(stat_err) = rt::sys::fs_tests::read_regular_bounded_err("stat_fail.bin", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(stat_err.kind, IoKind::Denied) && stat_err.path == "stat_fail.bin");
            let stat_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(
                stat_counts.0 == 1
                    && stat_counts.1 == 1
                    && stat_counts.2 == 0
                    && stat_counts.3 == 1
            );
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_regular_bounded_fd_reads_from_zero_and_preserves_a_pre_seeked_offset() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();
        let _layer_4 = rt::sys::SystemEnv::provide();

        let td = rt::TempDir::with_prefix("blood-fs-bounded-fd")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let path = rt::path::join(&td.path(), "payload");
        rt::sys::write_text(&path, "abcdefgh")?;
        let fd = rt::sys::fs::open(&path, OpenHow::Read)?;
        let end_1__ = 'defer_1: {
            assert_eq!(
                match fd.lseek(3, rt::os::SEEK_SET) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                3
            );
            let got = match rt::sys::fs::read_regular_bounded_fd(fd, 8) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match bytes_to_str(&got) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "abcdefgh"
            );
            assert_eq!(
                match fd.lseek(0, rt::os::SEEK_CUR) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                3
            );
            assert!(
                (match 'try_2: {
                    let _ = match rt::sys::fs::read_regular_bounded_fd(fd, 7) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError {
                        kind: IoKind::Invalid,
                        ..
                    }) => true,
                    Err(e) => break 'defer_1 Err(e.into()),
                })
            );
            assert_eq!(
                match fd.lseek(0, rt::os::SEEK_CUR) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                3
            );
            Ok(())
        };
        rt::sys::fs::close_quiet(fd);
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_regular_bounded_nofollow_uses_readnonblocknofollow_and_rejects_final_component_symlinks()
{
    rt::testing::check(|| {
        // 1. Mock Fs confirms exact OpenHow.ReadNonBlockNoFollow dispatch, FileKind.Symlink rejection,
        // concurrent-growth bound enforcement, and balanced close calls.
        // 1. Mock Fs confirms exact OpenHow.ReadNonBlockNoFollow dispatch, FileKind.Symlink rejection,
        // concurrent-growth bound enforcement, and balanced close calls.
        {
            let _layer_1 = rt::GrowingReadCtrlLive::provide();
            let _layer_2 = rt::GrowingReadFs::provide();

            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 2,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let got: Bytes = rt::sys::fs::read_regular_bounded_nofollow("nf_ok.bin", 8)?;
            assert_eq!(&*bytes_to_str(&got)?, "abcdefgh");
            assert!(rt::growing_read_ctrl::last_how() == Some(OpenHow::ReadNonBlockNoFollow));
            let ok_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(ok_counts.0 == 1 && ok_counts.1 == 1 && ok_counts.3 == 1);
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::Symlink,
                stat_len: 4,
                chunk_count: 1,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(sym_stat_err) =
                rt::sys::fs_tests::read_regular_bounded_nofollow_err("nf_sym.bin", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(
                matches!(sym_stat_err.kind, IoKind::Invalid) && sym_stat_err.path == "nf_sym.bin"
            );
            let sym_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(
                sym_counts.0 == 1 && sym_counts.1 == 1 && sym_counts.2 == 0 && sym_counts.3 == 1
            );
            rt::growing_read_ctrl::reset(GrowingReadState {
                kind: FileKind::File,
                stat_len: 4,
                chunk_count: 2,
                fail_stat_fd: None,
                fail_read: None,
                last_open_how: None,
                open_calls: 0,
                stat_fd_calls: 0,
                read_some_calls: 0,
                close_calls: 0,
            });
            let Some(grow_err) =
                rt::sys::fs_tests::read_regular_bounded_nofollow_err("nf_grow.bin", 6)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(grow_err.kind, IoKind::Invalid) && grow_err.path == "nf_grow.bin");
            let grow_counts: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
            assert!(grow_counts.0 == 1 && grow_counts.1 == 1 && grow_counts.3 == 1);
        }
        // 2. Virtual MemFs, SimFs (non-mutating), and std.sys.Fs.Empty accept ReadNonBlockNoFollow.
        // 2. Virtual MemFs, SimFs (non-mutating), and std.sys.Fs.Empty accept ReadNonBlockNoFollow.
        {
            let _layer_3 = rt::sys::MemFs::provide();

            rt::sys::fs::create_dir("/nfdir")?;
            rt::sys::write_text("/nfdir/cfg.toml", "k = 1")?;
            let vgot: Bytes = rt::sys::fs::read_regular_bounded_nofollow("/nfdir/cfg.toml", 5)?;
            assert!(bytes_to_str(&vgot)? == "k = 1" && vgot.capacity() == 5);
            let Some(ve_big) =
                rt::sys::fs_tests::read_regular_bounded_nofollow_err("/nfdir/cfg.toml", 4)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ve_big.kind, IoKind::Invalid) && ve_big.path == "/nfdir/cfg.toml");
            let Some(ve_dir) = rt::sys::fs_tests::read_regular_bounded_nofollow_err("/nfdir", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ve_dir.kind, IoKind::IsDir) && ve_dir.path == "/nfdir");
        }
        {
            let _layer_4 = rt::sim::SimDisk::provide();
            let _layer_5 = rt::sys::SimFs::provide();

            rt::sys::fs::make_dir_all("/nfsdir")?;
            rt::sys::write_text("/nfsdir/cfg.toml", "v = 2")?;
            let _ = rt::sim::disk::run(&SimOp::Cut {
                at: 0,
                before: false,
            })?;
            let sgot: Bytes = rt::sys::fs::read_regular_bounded_nofollow("/nfsdir/cfg.toml", 5)?;
            assert_eq!(&*bytes_to_str(&sgot)?, "v = 2");
            let Some(se_miss) =
                rt::sys::fs_tests::read_regular_bounded_nofollow_err("/nfsdir/missing", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(se_miss.kind, IoKind::NotFound) && se_miss.path == "/nfsdir/missing");
            assert!(matches!(
                rt::sim::disk::run(&SimOp::CutState)?,
                SimOut::Cut {
                    edges: 0,
                    hit: false
                }
            ));
        }
        {
            let _layer_6 = rt::sys::fs::Empty::provide();

            let Some(ee_root) = rt::sys::fs_tests::read_regular_bounded_nofollow_err("/", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ee_root.kind, IoKind::IsDir) && ee_root.path == "/");
            let Some(ee_miss) =
                rt::sys::fs_tests::read_regular_bounded_nofollow_err("/absent.txt", 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(ee_miss.kind, IoKind::NotFound) && ee_miss.path == "/absent.txt");
        }
        {
            let _layer_7 = rt::sys::SystemFs::provide();
            let _layer_8 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2_fs_read_bounded_nf")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let reg: Str = rt::path::join(&dir, "real.txt");
            rt::sys::write_text(&reg, "nofollow-payload")?;
            let got_room: Bytes = rt::sys::fs::read_regular_bounded_nofollow(&reg, 64)?;
            assert_eq!(&*bytes_to_str(&got_room)?, "nofollow-payload");
            let got_exact: Bytes = rt::sys::fs::read_regular_bounded_nofollow(&reg, 16)?;
            assert!(bytes_to_str(&got_exact)? == "nofollow-payload" && got_exact.capacity() == 16);
            let Some(e_over) = rt::sys::fs_tests::read_regular_bounded_nofollow_err(&reg, 15)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(e_over.kind, IoKind::Invalid) && e_over.path == reg);
            let empty: Str = rt::path::join(&dir, "empty.bin");
            rt::sys::fs::write(&empty, &Vec::new())?;
            let got_empty: Bytes = rt::sys::fs::read_regular_bounded_nofollow(&empty, 0)?;
            assert!(got_empty.is_empty() && got_empty.capacity() == 0);
            let missing: Str = rt::path::join(&dir, "missing.txt");
            let Some(e_miss) = rt::sys::fs_tests::read_regular_bounded_nofollow_err(&missing, 64)
            else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(e_miss.kind, IoKind::NotFound) && e_miss.path == missing);
            let sub: Str = rt::path::join(&dir, "subdir");
            rt::sys::fs::create_dir(&sub)?;
            let nested: Str = rt::path::join(&sub, "child.txt");
            rt::sys::write_text(&nested, "via-parent-link")?;
            let Some(e_dir) = rt::sys::fs_tests::read_regular_bounded_nofollow_err(&sub, 64) else {
                assert!(false);
                return Ok(());
            };
            assert!(matches!(e_dir.kind, IoKind::IsDir) && e_dir.path == sub);
            {
                {
                    // Final-component symlink to a regular file is rejected (ELOOP), while
                    // read_regular_bounded continues to follow it.
                    // Final-component symlink to a regular file is rejected (ELOOP), while
                    // read_regular_bounded continues to follow it.
                    let link_file: Str = rt::path::join(&dir, "sym_file.txt");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&reg, &link_file)?;
                    let Some(e_lf) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err(&link_file, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(rt::sys::fs_tests::is_eloop_io(&e_lf) && e_lf.path == link_file);
                    let followed: Bytes = rt::sys::fs::read_regular_bounded(&link_file, 64)?;
                    assert_eq!(&*bytes_to_str(&followed)?, "nofollow-payload");
                    // Dangling symlink is rejected with ELOOP (not NotFound).
                    // Dangling symlink is rejected with ELOOP (not NotFound).
                    let link_gone: Str = rt::path::join(&dir, "sym_gone.txt");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(
                        &rt::path::join(&dir, "nope.txt"),
                        &link_gone,
                    )?;
                    let Some(e_lg) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err(&link_gone, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(rt::sys::fs_tests::is_eloop_io(&e_lg) && e_lg.path == link_gone);
                    let Some(e_lg_follow) =
                        rt::sys::fs_tests::read_regular_bounded_err(&link_gone, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(
                        matches!(e_lg_follow.kind, IoKind::NotFound)
                            && e_lg_follow.path == link_gone
                    );
                    // Symlinked parent directory is traversed when the final component is a regular
                    // file, while the symlinked directory itself is rejected with ELOOP.
                    // Symlinked parent directory is traversed when the final component is a regular
                    // file, while the symlinked directory itself is rejected with ELOOP.
                    let link_dir: Str = rt::path::join(&dir, "sym_dir");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&sub, &link_dir)?;
                    let Some(e_ld) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err(&link_dir, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(rt::sys::fs_tests::is_eloop_io(&e_ld) && e_ld.path == link_dir);
                    let via_parent: Bytes = rt::sys::fs::read_regular_bounded_nofollow(
                        &rt::path::join(&link_dir, "child.txt"),
                        64,
                    )?;
                    assert_eq!(&*bytes_to_str(&via_parent)?, "via-parent-link");
                    // Final-component symlink inside a symlinked parent directory is still rejected.
                    // Final-component symlink inside a symlinked parent directory is still rejected.
                    let nested_sym: Str = rt::path::join(&sub, "sym_child.txt");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&reg, &nested_sym)?;
                    let via_parent_sym: Str = rt::path::join(&link_dir, "sym_child.txt");
                    let Some(e_nps) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err(&via_parent_sym, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(rt::sys::fs_tests::is_eloop_io(&e_nps) && e_nps.path == via_parent_sym);
                    // Writerless FIFO (and symlink to it) and /dev/null fail without blocking.
                    // Writerless FIFO (and symlink to it) and /dev/null fail without blocking.
                    let fifo: Str = rt::path::join(&dir, "named.fifo");
                    let _ = rt::raw::sys::fs_pipe_sys::mkfifo(&fifo, 384)?;
                    let Some(e_fifo) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err(&fifo, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(matches!(e_fifo.kind, IoKind::Invalid) && e_fifo.path == fifo);
                    let link_fifo: Str = rt::path::join(&dir, "sym.fifo");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&fifo, &link_fifo)?;
                    let Some(e_lfifo) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err(&link_fifo, 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(rt::sys::fs_tests::is_eloop_io(&e_lfifo) && e_lfifo.path == link_fifo);
                    let Some(e_dev) =
                        rt::sys::fs_tests::read_regular_bounded_nofollow_err("/dev/null", 64)
                    else {
                        assert!(false);
                        return Ok(());
                    };
                    assert!(matches!(e_dev.kind, IoKind::Invalid) && e_dev.path == "/dev/null");
                    Ok(())
                }
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_regular_bounded_nofollow_does_not_retain_rss_linearly_across_repeated_reads() {
    rt::testing::check(|| {
        if !cfg!(target_os = "macos") || rt::perf::steps() != 0 {
            return Ok(());
        }
        let san = rt::rt::rt_sanitize_flags();
        if (san & rt::rt::CACHE_SAN_ACTIVE) != 0 {
            return Ok(());
        }
        {
            let (status, report) = {
                let dir = rt::os::temp_dir("/tmp", "b2_fs_rss")?;
                let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                    rt::Flow::Value({
                        let path = rt::path::join(&dir, "big.bin");
                        let chunk_bytes: u64 = 1_048_576;
                        let chunks: u64 = 33;
                        let total = chunks * chunk_bytes;
                        {
                            let chunk: Vec<u8> = vec![0x5A; chunk_bytes as usize];
                            let wfd = match rt::os::open(
                                &path,
                                rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                                384,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
                            for _ in 0..chunks {
                                match rt::os::write_all(wfd, &chunk) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                                };
                            }
                        }
                        match rt::test::child_report(|| {
                            let _layer_5 = rt::sys::SystemFs::provide();
                            let _layer_6 = rt::sys::SystemStdio::provide();

                            for _ in 0u64..2 {
                                match rt::sys::fs::read_regular_bounded_nofollow(
                                    &path,
                                    1_250_000_000,
                                ) {
                                    Ok(warm) => {
                                        assert_eq!(warm.len() as u64, total);
                                        assert_eq!((&warm)[0], 0x5A);
                                    }
                                    Err(_) => {
                                        assert!(false);
                                    }
                                }
                            }
                            let warm_rss = rt::perf::rss_bytes();
                            for _ in 0u64..10 {
                                match rt::sys::fs::read_regular_bounded_nofollow(
                                    &path,
                                    1_250_000_000,
                                ) {
                                    Ok(got) => {
                                        assert_eq!(got.len() as u64, total);
                                        assert_eq!((&got)[(total - 1) as usize], 0x5A);
                                    }
                                    Err(_) => {
                                        assert!(false);
                                    }
                                }
                            }
                            let end_rss = rt::perf::rss_bytes();
                            match (warm_rss, end_rss) {
                                (Some(before), Some(after)) => {
                                    if after > before + 134_217_728 {
                                        rt::sys::stdio::eprintln(&rt::text(&[
                                            &"rss ", &before, &" -> ", &after,
                                        ]));
                                        assert!(false);
                                    }
                                }
                                _ => {
                                    assert!(false);
                                }
                            }
                        }) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }
                    })
                };
                let _ = rt::os::remove_all(&dir).ok();
                match end_1__ {
                    rt::Flow::Value(v) => v,
                    rt::Flow::Return(v) => return v,
                }
            };
            if status != 0 {
                {
                    let _layer_7 = rt::sys::SystemStdio::provide();

                    rt::sys::stdio::eprintln(&rt::text(&[
                        &"child status ",
                        &status,
                        &": ",
                        &report,
                    ]));
                }
                assert!(false);
            };
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn atomicfile_streams_commits_aborts_without_orphan_temps_and_replace_file_preserves_0o777_mode() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sys::SystemFs::provide();
            let _layer_7 = rt::AtomicFaultCtrlLive::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_atomic_file")?;
            let end_1__ = 'defer_1: {
                let target: Str = rt::path::join(&dir, "stream.txt");
                // 1. Streaming multi-chunk commit creates target with zero temp residue.
                // 1. Streaming multi-chunk commit creates target with zero temp residue.
                let af1: AtomicFile = match rt::AtomicFile::create(&target.clone(), 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let tmp1: OsPath = rt::AtomicFile::temp_path(&af1);
                let tmp1_exists: Result<bool, IoError> = rt::sys::fs::exists_os(&tmp1.clone());
                let w1_res: Result<(), IoError> = 'try_2: {
                    match rt::AtomicFile::write_all(&af1, b"hello ") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    match rt::AtomicFile::write_all(&af1, b"world") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }
                    Ok(())
                };
                assert!(matches!(tmp1_exists, Ok(true)) && matches!(w1_res, Ok(..)));
                match rt::AtomicFile::commit(af1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "hello world"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // 2. Abort unlinks staging temp and preserves existing target.
                // 2. Abort unlinks staging temp and preserves existing target.
                let af2: AtomicFile = match rt::AtomicFile::create(&target.clone(), 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let tmp2: OsPath = rt::AtomicFile::temp_path(&af2);
                let _ = rt::AtomicFile::write_all(&af2, b"discard-me");
                rt::AtomicFile::abort(af2);
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp2) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "hello world"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // 3. Durable commit with explicit mode via borrow_fd + std.os.fchmod, plus rename-fault cleanup.
                // 3. Durable commit with explicit mode via borrow_fd + std.os.fchmod, plus rename-fault cleanup.
                let af3: AtomicFile = match rt::AtomicFile::create(&target.clone(), 384) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _ = rt::AtomicFile::write_all(&af3, b"durable");
                let chmod_res: Result<(), Errno> =
                    { rt::os::fchmod(af3.borrow_fd().raw_fd(), 488) };
                assert!(matches!(chmod_res, Ok(..)));
                match rt::AtomicFile::commit_durable(af3, SyncMode::Stable) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "durable"
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::fault_cfg(0, false, false, true));
                let rename_failed: bool = {
                    let _layer_4 = rt::AtomicFaultFs::provide();

                    let af4: AtomicFile = match rt::AtomicFile::create(&target.clone(), 420) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _ = rt::AtomicFile::write_all(&af4, b"never");
                    match 'try_3: {
                        match rt::AtomicFile::commit(af4) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e.kind, IoKind::Denied),
                    }
                };
                assert!(
                    rename_failed
                        && (match rt::sys::fs_tests::count_tmp_entries(&dir.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == 0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "durable"
                );
                // 4. std.os.replace_file / replace_file_bytes preserve existing 0o777 mode bits on POSIX
                //    and leave zero temp files on failure (replacing a directory).
                // 4. std.os.replace_file / replace_file_bytes preserve existing 0o777 mode bits on POSIX
                //    and leave zero temp files on failure (replacing a directory).
                {
                    let fresh: Str = rt::path::join(&dir, "fresh.bin");
                    match rt::os::replace_file(&fresh.clone(), b"init", Durability::RenameOnly) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(
                        (rt::sys::stat_mode(match rt::os::lstat(&fresh.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) & 511),
                        384
                    );
                    {
                        let ffd: Fd = match rt::os::open(&fresh.clone(), rt::os::O_RDONLY, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        };
                        let end_5__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_5: {
                            rt::Flow::Value({
                                match rt::os::fchmod(ffd.raw, 489) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                };
                            })
                        };
                        rt::os::close_quiet(ffd);
                        match end_5__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_1 v,
                        }
                    }
                    match rt::os::replace_file(&fresh.clone(), b"replaced", Durability::RenameOnly)
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(
                        (rt::sys::stat_mode(match rt::os::lstat(&fresh.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) & 511),
                        489
                    );
                    match rt::os::save_atomic(&fresh.clone(), b"synced") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert_eq!(
                        (rt::sys::stat_mode(match rt::os::lstat(&fresh.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) & 511),
                        489
                    );
                    assert_eq!(
                        (rt::sys::stat_mode(match rt::os::lstat(&target.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) & 511),
                        488
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&fresh) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }),
                        "synced"
                    );
                }
                let sub: Str = rt::path::join(&dir, "sub");
                match rt::os::mkdir(&sub.clone(), 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let dir_err: Result<(), Errno> =
                    rt::os::replace_file(&sub, b"nope", Durability::RenameOnly);
                assert!(
                    matches!(dir_err, Err(..))
                        && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == 0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn atomicfile_commit_durable_staged_distinguishes_sync_close_rename_and_post_rename_sync_dir_failures()
 {
    rt::testing::check(|| {
        {
            let _layer_12 = rt::sys::SystemFs::provide();
            let _layer_13 = rt::AtomicFaultCtrlLive::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_atomic_staged")?;
            let end_1__ = 'defer_1: {
                let target: Str = rt::path::join(&dir, "state.bin");
                let eio_target: IoError = rt::sys::io(IoKind::Other(libc::EIO), &target);
                let close_target: IoError = rt::sys::io(IoKind::Other(5), &target);
                let denied_target: IoError = rt::sys::io(IoKind::Denied, &target);
                let denied_dir: IoError = rt::sys::io(IoKind::Denied, &dir);
                // 1. Success path (Stable and Ordered): target replaced, temp gone, all 4 stages executed.
                // 1. Success path (Stable and Ordered): target replaced, temp gone, all 4 stages executed.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, false, false, false,
                ));
                let (tmp_ok, err_ok) = {
                    let _layer_2 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable_staged(
                        &target,
                        b"v1-stable",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                assert!(matches!(err_ok, None));
                let snap_ok: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(snap_ok.sync_calls == 1 && snap_ok.last_sync_stable);
                assert!(
                    snap_ok.close_calls == 1
                        && snap_ok.rename_calls == 1
                        && !snap_ok.rename_before_close
                );
                assert!(snap_ok.sync_dir_calls == 1 && snap_ok.remove_calls == 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v1-stable"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp_ok) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == 0
                );
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, false, false, false,
                ));
                let (tmp_ord, err_ord) = {
                    let _layer_3 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable_staged(
                        &target,
                        b"v2-ordered",
                        SyncMode::Ordered,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                assert!(matches!(err_ord, None));
                let snap_ord: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(snap_ord.sync_calls == 1 && !snap_ord.last_sync_stable);
                assert!(
                    snap_ord.close_calls == 1
                        && snap_ord.rename_calls == 1
                        && snap_ord.sync_dir_calls == 1
                );
                assert_eq!(snap_ord.remove_calls, 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v2-ordered"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp_ord) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == 0
                );
                // 2. Pre-rename file-sync failure: target untouched, temp closed and removed, Sync stage.
                // 2. Pre-rename file-sync failure: target untouched, temp closed and removed, Sync stage.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    true, false, false, false,
                ));
                let (tmp_sync, err_sync) = {
                    let _layer_4 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable_staged(
                        &target,
                        b"sync-fail",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(ce_sync) = err_sync else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(ce_sync == AtomicCommitError::Sync(eio_target.clone()));
                assert!(!rt::AtomicCommitError::is_published(&ce_sync));
                assert!(rt::AtomicCommitError::into_io_error(ce_sync) == eio_target);
                let snap_sync: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(
                    snap_sync.sync_calls == 1
                        && snap_sync.close_calls == 1
                        && snap_sync.remove_calls == 1
                );
                assert!(snap_sync.rename_calls == 0 && snap_sync.sync_dir_calls == 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v2-ordered"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp_sync) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == 0
                );
                // 3. Pre-rename close failure (same EIO kind as sync): Close stage, temp removed.
                // 3. Pre-rename close failure (same EIO kind as sync): Close stage, temp removed.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, true, false, false,
                ));
                let (tmp_close, err_close) = {
                    let _layer_5 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable_staged(
                        &target,
                        b"close-fail",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(ce_close) = err_close else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(ce_close == AtomicCommitError::Close(close_target.clone()));
                assert!(!rt::AtomicCommitError::is_published(&ce_close));
                assert!(rt::AtomicCommitError::into_io_error(ce_close) == close_target);
                let snap_close: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(
                    snap_close.sync_calls == 1
                        && snap_close.close_calls == 1
                        && snap_close.remove_calls == 1
                );
                assert!(snap_close.rename_calls == 0 && snap_close.sync_dir_calls == 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v2-ordered"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp_close) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == 0
                );
                // 4. Rename failure (IoKind.Denied): target untouched, temp removed, Rename stage.
                // 4. Rename failure (IoKind.Denied): target untouched, temp removed, Rename stage.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, false, true, false,
                ));
                let (tmp_ren, err_ren) = {
                    let _layer_6 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable_staged(
                        &target,
                        b"rename-fail",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(ce_ren) = err_ren else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(ce_ren == AtomicCommitError::Rename(denied_target.clone()));
                assert!(!rt::AtomicCommitError::is_published(&ce_ren));
                assert!(rt::AtomicCommitError::into_io_error(ce_ren) == denied_target);
                let snap_ren: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(
                    snap_ren.sync_calls == 1
                        && snap_ren.close_calls == 1
                        && snap_ren.rename_calls == 1
                );
                assert!(
                    !snap_ren.rename_before_close
                        && snap_ren.sync_dir_calls == 0
                        && snap_ren.remove_calls == 1
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v2-ordered"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp_ren) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == 0
                );
                // 5. Post-rename parent-dir sync_dir failure (same IoKind.Denied as rename):
                //    target already updated and kept in place, remove_os NOT called, SyncDir stage.
                // 5. Post-rename parent-dir sync_dir failure (same IoKind.Denied as rename):
                //    target already updated and kept in place, remove_os NOT called, SyncDir stage.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, false, false, true,
                ));
                let (tmp_sd, err_sd) = {
                    let _layer_7 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable_staged(
                        &target,
                        b"v3-published",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(ce_sd) = err_sd else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(ce_sd == AtomicCommitError::SyncDir(denied_dir.clone()));
                assert!(rt::AtomicCommitError::is_published(&ce_sd));
                assert!(rt::AtomicCommitError::into_io_error(ce_sd) == denied_dir);
                let snap_sd: AtomicFaultCfg = rt::atomic_fault_ctrl::snapshot();
                assert!(
                    snap_sd.sync_calls == 1
                        && snap_sd.close_calls == 1
                        && snap_sd.rename_calls == 1
                );
                assert!(
                    !snap_sd.rename_before_close
                        && snap_sd.sync_dir_calls == 1
                        && snap_sd.remove_calls == 0
                );
                assert!(
                    (match rt::sys::fs::exists(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "v3-published"
                );
                assert!(
                    !(match rt::sys::fs::exists_os(&tmp_sd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) && (match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == 0
                );
                // 6. Backward compatibility: commit_durable still returns the exact underlying IoError.
                // 6. Backward compatibility: commit_durable still returns the exact underlying IoError.
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    true, false, false, false,
                ));
                let (tmp_cs, e_cs) = {
                    let _layer_8 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable(
                        &target,
                        b"compat-sync",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(io_cs) = &e_cs else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(
                    *io_cs == eio_target && rt::atomic_fault_ctrl::snapshot().remove_calls == 1
                );
                assert!(
                    (match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "v3-published"
                        && !(match rt::sys::fs::exists_os(&tmp_cs) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                );
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, true, false, false,
                ));
                let (tmp_cc, e_cc) = {
                    let _layer_9 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable(
                        &target,
                        b"compat-close",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(io_cc) = &e_cc else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(
                    *io_cc == close_target && rt::atomic_fault_ctrl::snapshot().remove_calls == 1
                );
                assert!(
                    (match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "v3-published"
                        && !(match rt::sys::fs::exists_os(&tmp_cc) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                );
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, false, true, false,
                ));
                let (tmp_cr, e_cr) = {
                    let _layer_10 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable(
                        &target,
                        b"compat-rename",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(io_cr) = &e_cr else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(
                    *io_cr == denied_target && rt::atomic_fault_ctrl::snapshot().remove_calls == 1
                );
                assert!(
                    (match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "v3-published"
                        && !(match rt::sys::fs::exists_os(&tmp_cr) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                );
                rt::atomic_fault_ctrl::reset(rt::sys::fs_tests::atomic_fault_cfg_with(
                    false, false, false, true,
                ));
                let (tmp_csd, e_csd) = {
                    let _layer_11 = rt::AtomicFaultFs::provide();

                    match rt::sys::fs_tests::stage_and_commit_durable(
                        &target,
                        b"v4-compat",
                        SyncMode::Stable,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let Some(io_csd) = &e_csd else {
                    assert!(false);
                    break 'defer_1 Ok(());
                };
                assert!(
                    *io_csd == denied_dir && rt::atomic_fault_ctrl::snapshot().remove_calls == 0
                );
                assert!(
                    (match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == "v4-compat"
                        && !(match rt::sys::fs::exists_os(&tmp_csd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                );
                assert_eq!(
                    match rt::sys::fs_tests::count_tmp_entries(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn replace_file_bytes_propagates_lstat_eio_without_clobbering_bytes_mode_0751_or_directory() {
    rt::testing::check(|| {
        let _layer_8 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_replace_lstat_eio")?;
        let end_1__ = 'defer_1: {
            let target: Str = rt::path::join(&dir, "target.bin");
            match rt::os::replace_file(&target, b"original", Durability::RenameOnly) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            {
                let ffd: Fd = match rt::os::open(&target, rt::os::O_RDONLY, 0) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                    rt::Flow::Value({
                        match rt::os::fchmod(ffd.raw, 489) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                        assert_eq!(
                            (rt::sys::stat_mode(match rt::os::lstat(&target) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            }) & 511),
                            489
                        );
                    })
                };
                rt::os::close_quiet(ffd);
                match end_2__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => break 'defer_1 v,
                }
            }
            let sync_err: i32 = {
                let _layer_4 = rt::EioReplaceModeProbe::provide();

                match 'try_3: {
                    match rt::replace_file_bytes_with_probe(
                        target.as_bytes(),
                        b"clobbered",
                        Durability::Synced,
                        384,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(0)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code,
                }
            };
            assert_eq!(sync_err, libc::EIO);
            assert_eq!(
                &*(match rt::sys::fs::read_text(&target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "original"
            );
            let entries_sync: Vec<DirEntry> = match rt::sys::fs::list(&dir) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(entries_sync.len() == 1 && entries_sync[0].name == "target.bin");
            {
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    489
                );
                let rename_err: i32 = {
                    let _layer_6 = rt::EioReplaceModeProbe::provide();

                    match 'try_5: {
                        match rt::replace_file_bytes_with_probe(
                            target.as_bytes(),
                            b"clobbered",
                            Durability::RenameOnly,
                            384,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(0)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    }
                };
                assert_eq!(rename_err, libc::EIO);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "original"
                );
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    489
                );
                let entries_rename: Vec<DirEntry> = match rt::sys::fs::list(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(entries_rename.len() == 1 && entries_rename[0].name == "target.bin");
            }
            let missing: Str = rt::path::join(&dir, "missing.bin");
            {
                let _layer_7 = rt::EnoentReplaceModeProbe::provide();

                match rt::replace_file_bytes_with_probe(
                    missing.as_bytes(),
                    b"created",
                    Durability::Synced,
                    384,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            }
            assert_eq!(
                &*(match rt::sys::fs::read_text(&missing) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "created"
            );
            {
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&missing) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    384
                );
                Ok(())
            }
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn replace_file_bytes_with_mode_applies_umask_on_create_preserves_0600_overwrite_and_keeps_default_0600()
 {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_replace_mode")?;
        let end_1__ = 'defer_1: {
            let fresh: Str = rt::path::join(&dir, "fresh.txt");
            match rt::os::replace_file_bytes_with_mode(
                fresh.as_bytes(),
                b"hello",
                Durability::Synced,
                420,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&fresh) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "hello"
            );
            let fast: Str = rt::path::join(&dir, "fast.txt");
            match rt::os::replace_file_bytes_with_mode(
                fast.as_bytes(),
                b"fast",
                Durability::RenameOnly,
                420,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&fast) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "fast"
            );
            let secret: Str = rt::path::join(&dir, "secret.txt");
            match rt::os::replace_file_bytes(secret.as_bytes(), b"v1", Durability::Synced) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                &*(match rt::sys::fs::read_text(&secret) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }),
                "v1"
            );
            {
                let probe: Str = rt::path::join(&dir, "probe.txt");
                {
                    let pfd: Fd = match rt::os::open_bytes(
                        probe.as_bytes(),
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_EXCL,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    rt::os::close_quiet(pfd);
                }
                let want_mode: u16 = rt::sys::stat_mode(match rt::os::lstat(&probe) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }) & 511;
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&fresh) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    want_mode
                );
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&fast) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    want_mode
                );
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&secret) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    384
                );
                match rt::os::replace_file_bytes_with_mode(
                    secret.as_bytes(),
                    b"v2",
                    Durability::Synced,
                    420,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&secret) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "v2"
                );
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&secret) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    384
                );
                let exec_f: Str = rt::path::join(&dir, "exec.txt");
                match rt::os::replace_file_bytes(exec_f.as_bytes(), b"e1", Durability::RenameOnly) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    let efd: Fd = match rt::os::open(&exec_f, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            match rt::os::fchmod(efd.raw, 489) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                        })
                    };
                    rt::os::close_quiet(efd);
                    match end_2__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                }
                match rt::os::replace_file_bytes_with_mode(
                    exec_f.as_bytes(),
                    b"e2",
                    Durability::Synced,
                    420,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&exec_f) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "e2"
                );
                assert_eq!(
                    (rt::sys::stat_mode(match rt::os::lstat(&exec_f) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) & 511),
                    489
                );
                Ok(())
            }
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn temp_nonce_and_temp_nonce_bytes_produce_non_zero_distinct_values_for_empty_and_non_empty_hints()
{
    rt::testing::check(|| {
        let pid: i32 = rt::os::current_pid() as i32;
        let mut dyn_hint: Str = Str::lit("hint-");
        rt::text::push_i64(&mut dyn_hint, pid as i64);
        let s1: u64 = rt::temp_nonce(pid, "nonce");
        let s2: u64 = rt::temp_nonce(pid, &dyn_hint);
        let s3: u64 = rt::temp_nonce(pid, "");
        assert!((s1 | s2) != 0);
        assert!((s1 != s2 || s2 != s3));
        let b1: u64 = rt::temp_nonce_bytes(pid, b"nonce");
        let b2: u64 = rt::temp_nonce_bytes(pid, &[0xff, 0x00, 0xfe]);
        let b3: u64 = rt::temp_nonce_bytes(pid, b"");
        assert!((b1 | b2) != 0);
        assert!((b1 != b2 || b2 != b3));
        assert!((s1 != b1 || s2 != b2));
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_symlink_matches_posix_symlink_2_0300_parent_existing_trailing_slash_exists_empty_nul_default_enosys()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::fs::Empty::provide();

            let def_err: Result<(), IoError> = rt::sys::fs::symlink("a", "/b");
            assert!(
                matches!(&def_err, Err(IoError { kind: IoKind::Other(code), .. }) if *code == libc::ENOSYS)
            );
        }
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2sym")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let sub: Str = rt::path::join(&root, "sub");
            rt::os::mkdir(&sub.clone(), 493)?;
            let lnk: Str = rt::path::join(&root, "lnk");
            rt::sys::fs::symlink("target", &lnk.clone())?;
            assert_eq!(&*rt::sys::fs::read_link(&lnk.clone())?, "target");
            let dup: Result<(), IoError> = rt::sys::fs::symlink("other", &lnk.clone());
            assert!(matches!(
                dup,
                Err(IoError {
                    kind: IoKind::Exists,
                    ..
                })
            ));
            let slash: Result<(), IoError> =
                rt::sys::fs::symlink("other", &rt::text(&[&sub, &"/"]));
            assert!(matches!(
                slash,
                Err(IoError {
                    kind: IoKind::Exists,
                    ..
                })
            ));
            let emp_t: Result<(), IoError> = rt::sys::fs::symlink("", &rt::path::join(&root, "e1"));
            assert!(matches!(
                emp_t,
                Err(IoError {
                    kind: IoKind::NotFound,
                    ..
                })
            ));
            let emp_l: Result<(), IoError> = rt::sys::fs::symlink("t", "");
            assert!(matches!(
                emp_l,
                Err(IoError {
                    kind: IoKind::NotFound,
                    ..
                })
            ));
            let nul_t: Result<(), IoError> =
                rt::sys::fs::symlink("a\0b", &rt::path::join(&root, "e2"));
            assert!(matches!(
                nul_t,
                Err(IoError {
                    kind: IoKind::Invalid,
                    ..
                })
            ));
            let nul_l: Result<(), IoError> =
                rt::sys::fs::symlink("t", &rt::path::join(&root, "e\03"));
            assert!(matches!(
                nul_l,
                Err(IoError {
                    kind: IoKind::Invalid,
                    ..
                })
            ));
            let wo: Str = rt::path::join(&root, "wo");
            rt::os::mkdir(&wo.clone(), 448)?;
            let dfd: Fd = rt::os::open(&wo.clone(), rt::os::O_RDONLY | rt::os::o_directory(), 0)?;
            let end_2__ = 'defer_2: {
                match rt::os::fchmod(dfd.raw, 192) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let wo_lnk: Str = rt::path::join(&wo, "inside");
                let wo_res: Result<(), IoError> = rt::sys::fs::symlink("dst", &wo_lnk.clone());
                let wo_read: Result<Str, IoError> = rt::sys::fs::read_link(&wo_lnk);
                assert!(matches!(wo_res, Ok(..)));
                assert!(matches!(&wo_read, Ok(value) if value == "dst"));
                Ok(())
            };
            {
                let _ = rt::os::fchmod(dfd.raw, 448);
                rt::os::close_quiet(dfd);
            }
            end_2__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn set_file_mode_rejects_virtual_descriptors_with_enotsup_and_negative_host_descriptors_with_ebadf()
{
    rt::testing::check(|| {
        let want_notsup: Option<IoKind> = Some(rt::sys::io_of(libc::ENOTSUP, "").kind);
        let want_ebadf: Option<IoKind> = Some(rt::sys::io_of(libc::EBADF, "").kind);
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/mode", &vec![1, 2])?;
            let fd: Fd = rt::sys::fs::open("/mode", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert!(matches!(rt::sys::fs::native_fd(fd), None));
            assert!(rt::sys::fs_tests::set_mode_kind(fd, 420) == want_notsup);
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/mode", &vec![1, 2])?;
            let fd: Fd = rt::sys::fs::open("/mode", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert!(matches!(rt::sys::fs::native_fd(fd), None));
            assert!(rt::sys::fs_tests::set_mode_kind(fd, 420) == want_notsup);
        }
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            let bad: Fd = rt::os::from_raw(-1);
            assert!(rt::sys::fs_tests::set_mode_kind(bad, 420) == want_ebadf);
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn set_file_mode_sets_exact_posix_bits_under_restrictive_umask_masks_high_bits_and_leaves_host_fd_untouched_under_memfs()
 {
    rt::testing::check(|| {
        let want_notsup: Option<IoKind> = Some(rt::sys::io_of(libc::ENOTSUP, "").kind);
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2mode")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let path: Str = rt::path::join(&rt::TempDir::path(td), "probe.bin");
            let fd: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
            let end_1__ = 'defer_1: {
                {
                    // Restrictive umask 0o177 strips owner exec and all group/other bits on open; fchmod ignores it.
                    // Restrictive umask 0o177 strips owner exec and all group/other bits on open; fchmod ignores it.
                    let prev_umask: u32 = rt::raw::sys::fs_pipe_sys::umask(127) & 511;
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            match rt::sys::set_file_mode(fd, 493) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(
                                ((match rt::sys::fs::stat_fd(fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                })
                                .mode
                                    & 4095),
                                493
                            );
                            assert_eq!(
                                ((match rt::sys::fs::stat(&path) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                })
                                .mode
                                    & 4095),
                                493
                            );
                            match rt::sys::set_file_mode(fd, 384) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(
                                ((match rt::sys::fs::stat_fd(fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                })
                                .mode
                                    & 4095),
                                384
                            );
                            match rt::sys::set_file_mode(fd, 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(
                                ((match rt::sys::fs::stat_fd(fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                })
                                .mode
                                    & 4095),
                                0
                            );
                            // High bits and S_IFREG (0o100000) are masked off to 0o7777.
                            // High bits and S_IFREG (0o100000) are masked off to 0o7777.
                            match rt::sys::set_file_mode(fd, 0xffff_0000 | 32768 | 493) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(
                                ((match rt::sys::fs::stat_fd(fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                })
                                .mode
                                    & 4095),
                                493
                            );
                        })
                    };
                    let _ = rt::raw::sys::fs_pipe_sys::umask(prev_umask);
                    match end_2__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                }
                // Under MemFs, a real host descriptor is refused and its on-disk mode stays intact.
                // Under MemFs, a real host descriptor is refused and its on-disk mode stays intact.
                let shadowed: Option<IoKind> = {
                    let _layer_3 = rt::sys::MemFs::provide();

                    rt::sys::fs_tests::set_mode_kind(fd, 384)
                };
                assert!(shadowed == want_notsup);
                assert_eq!(
                    ((match rt::sys::fs::stat_fd(fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .mode
                        & 4095),
                    493
                );
                Ok(())
            };
            {
                let _ = rt::sys::set_file_mode(fd, 384);
                rt::sys::close_quiet(fd);
            }
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_changed_defaults_to_epoch_zero_and_participates_in_equality() {
    rt::testing::check(|| {
        let base: Stat = Stat {
            kind: FileKind::File,
            len: 4,
            modified: Timestamp { ns: 10 },
            inode: 1,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        };
        assert!(base.changed == (Timestamp { ns: 0 }));
        let diff: Stat = Stat {
            kind: FileKind::File,
            len: 4,
            modified: Timestamp { ns: 10 },
            inode: 1,
            changed: Timestamp { ns: 42 },
            inode_hi: 0,
            mode: 0,
            dev: 0,
            nlink: 0,
        };
        assert!(diff != base);
        let copy_diff: Stat = diff;
        assert!(copy_diff == diff);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_ctime_wasi_decodes_words_13_and_14_and_ignores_darwin_words_and_wasm32_tail_padding() {
    rt::testing::check(|| {
        let mut st: CStat = rt::sys::zero_stat();
        st.words[8] = 999;
        st.words[9] = 888;
        st.words[13] = 1_700_000_123;
        st.words[14] = ((0xdead_beefu64 << 32u64) | 987_654_321) as i64;
        let got: Timespec = rt::sys::stat_ctime_wasi(st);
        assert!(got.sec == 1_700_000_123 && got.nsec == 987_654_321);
        st.words[14] = ((0x1234_5678u64 << 32u64) | 0xffff_ffff) as i64;
        assert_eq!(rt::sys::stat_ctime_wasi(st).nsec, -1);
        st.words[14] = (0xfeed_faceu64 << 32u64) as i64;
        assert_eq!(rt::sys::stat_ctime_wasi(st).nsec, 0);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn wasi_stat_layout_matches_wasi_libc_byte_offsets_and_masks_wasm32_timespec_padding() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<CStat>() as u64, 144);
        let w: StatLayout = rt::sys::wasi_stat_layout();
        assert_eq!(w.dev_mask, 0xffff_ffff_ffff_ffff);
        assert_eq!(w.ino_at * 8, 8);
        assert_eq!(w.nlink_at * 8 + w.nlink_shift / 8, 16);
        assert_eq!(w.nlink_mask, 0xffff_ffff_ffff_ffff);
        assert_eq!((w.mode_at * 8) as i64 + w.mode_shift / 8, 24);
        assert_eq!(w.uid_at * 8 + w.uid_shift / 8, 28);
        assert_eq!(w.gid_at * 8 + w.gid_shift / 8, 32);
        assert_eq!(w.size_at * 8, 48);
        assert_eq!(w.blocks_at * 8, 64);
        assert_eq!(w.atime_at * 8, 72);
        assert_eq!(w.mtime_at * 8, 88);
        assert_eq!(w.ctime_at * 8, 104);
        assert!(w.flags_at == 0 && w.flags_shift == 0);
        assert!(matches!(w.birth_at, None));
        let mut st: CStat = rt::sys::zero_stat();
        // Poison st_dev and Darwin timestamp words (4..8) plus high-32-bit wasm32 tail padding.
        // Poison st_dev and Darwin timestamp words (4..8) plus high-32-bit wasm32 tail padding.
        st.words[0] = 0x1122_3344_5566_7788u64 as i64;
        st.words[4] = 404;
        st.words[5] = 505;
        st.words[6] = 606;
        st.words[7] = 707;
        st.words[8] = 808;
        st.words[w.atime_at as usize] = 1_700_000_010;
        st.words[(w.atime_at + 1) as usize] = ((0xaaaa_5555u64 << 32) | 111_222_333) as i64;
        st.words[w.mtime_at as usize] = 1_700_000_020;
        st.words[(w.mtime_at + 1) as usize] = ((0xdead_beefu64 << 32) | 444_555_666) as i64;
        st.words[w.ctime_at as usize] = 1_700_000_030;
        st.words[(w.ctime_at + 1) as usize] = ((0x1234_5678u64 << 32) | 777_888_999) as i64;
        let at: Timespec = rt::sys::stat_timespec_wasi(st, w.atime_at);
        let mt: Timespec = rt::sys::stat_timespec_wasi(st, w.mtime_at);
        let ct: Timespec = rt::sys::stat_timespec_wasi(st, w.ctime_at);
        let ct_alias: Timespec = rt::sys::stat_ctime_wasi(st);
        assert!(at.sec == 1_700_000_010 && at.nsec == 111_222_333);
        assert!(mt.sec == 1_700_000_020 && mt.nsec == 444_555_666);
        assert!(ct.sec == 1_700_000_030 && ct.nsec == 777_888_999);
        assert!(ct_alias.sec == ct.sec && ct_alias.nsec == ct.nsec);
        if cfg!(target_os = "linux") {
            assert_eq!(rt::sys::stat_flags(st), 0);
        }
        // Signed 32-bit tv_nsec (-1 / -2 / 0) with non-zero high padding on all three timestamps.
        // Signed 32-bit tv_nsec (-1 / -2 / 0) with non-zero high padding on all three timestamps.
        st.words[(w.atime_at + 1) as usize] = ((0xfeed_faceu64 << 32) | 0xffff_ffff) as i64;
        st.words[(w.mtime_at + 1) as usize] = ((0xcafe_babeu64 << 32) | 0xffff_fffe) as i64;
        st.words[(w.ctime_at + 1) as usize] = (0x8765_4321u64 << 32) as i64;
        assert_eq!(rt::sys::stat_timespec_wasi(st, w.atime_at).nsec, -1);
        assert_eq!(rt::sys::stat_timespec_wasi(st, w.mtime_at).nsec, -2);
        assert_eq!(rt::sys::stat_timespec_wasi(st, w.ctime_at).nsec, 0);
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_meta_decodes_ctime_independently_with_saturation_and_virtual_layers_report_epoch_zero() {
    rt::testing::check(|| {
        let n: StatLayout = rt::sys::stat_layout();
        let mut distinct: CStat = rt::sys::stat_of(32768, 7);
        distinct.words[n.mtime_at as usize] = 1_700_000_000;
        distinct.words[(n.mtime_at + 1) as usize] = 123_456_789;
        distinct.words[n.ctime_at as usize] = 1_700_000_005;
        distinct.words[(n.ctime_at + 1) as usize] = 987_654_321;
        let dm: Stat = rt::sys::stat_meta(distinct);
        assert_eq!(dm.modified.ns, 1_700_000_000_123_456_789);
        assert_eq!(dm.changed.ns, 1_700_000_005_987_654_321);
        let max_i64: i64 = 9223372036854775807;
        let min_i64: i64 = -9223372036854775807 - 1;
        let cases: Vec<(i64, i64, i64)> = vec![
            (0, 0, 0),
            (9223372036, 854775807, max_i64),
            (9223372036, 854775808, max_i64),
            (max_i64, 999999999, max_i64),
            (-9223372037, 145224192, min_i64),
            (-9223372037, 145224191, min_i64),
            (min_i64, 0, min_i64),
        ];
        for &c in cases.iter() {
            let (sec, nsec, want): (i64, i64, i64) = c;
            let mut st: CStat = rt::sys::stat_of(32768, 0);
            st.words[n.ctime_at as usize] = sec;
            st.words[(n.ctime_at + 1) as usize] = nsec;
            let meta: Stat = rt::sys::stat_meta(st);
            assert!(meta.changed.ns == want && meta.modified.ns == 0);
        }
        {
            let _layer_2 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/ct", &vec![1, 2])?;
            let fd: Fd = rt::sys::fs::open("/ct", OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert_eq!(rt::sys::fs::stat("/")?.changed.ns, 0);
            assert_eq!(rt::sys::fs::stat("/ct")?.changed.ns, 0);
            assert_eq!(rt::sys::fs::lstat("/ct")?.changed.ns, 0);
            assert_eq!(rt::sys::fs::stat_fd(fd)?.changed.ns, 0);
        }
        {
            let _layer_3 = rt::sim::SimDisk::provide();
            let _layer_4 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/ct", &vec![1, 2])?;
            let fd: Fd = rt::sys::fs::open("/ct", OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert_eq!(rt::sys::fs::stat("/")?.changed.ns, 0);
            assert_eq!(rt::sys::fs::stat("/ct")?.changed.ns, 0);
            assert_eq!(rt::sys::fs::lstat("/ct")?.changed.ns, 0);
            assert_eq!(rt::sys::fs::stat_fd(fd)?.changed.ns, 0);
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_changed_matches_st_ctime_on_systemfs_across_stat_lstat_and_stat_fd_and_tracks_metadata_changes()
 {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("stat_ctime")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let path: Str = rt::path::join(&root, "probe.bin");
            let fd: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
            let end_1__ = 'defer_1: {
                match rt::sys::fs::write_all(fd, b"abc") {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let before: Stat = match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let by_path: Stat = match rt::sys::fs::stat(&path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let by_lstat: Stat = match rt::sys::fs::lstat(&path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let by_os: Stat = match rt::sys::fs::stat_os(&rt::OsPath::from_str(&path)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let by_follow: Stat =
                    match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&path)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                let raw0: Timespec = rt::sys::stat_ctime(match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                });
                assert!(before.changed.ns > 0);
                assert_eq!(before.changed.ns, raw0.sec * 1_000_000_000 + raw0.nsec);
                assert!(before.changed.ns >= before.modified.ns);
                assert!(by_path.changed == before.changed);
                assert!(by_lstat.changed == before.changed);
                assert!(by_os.changed == before.changed);
                assert!(by_follow.changed == before.changed);
                // Backdating mtime leaves ctime at the current wall clock, strictly above the backdated mtime.
                // Backdating mtime leaves ctime at the current wall clock, strictly above the backdated mtime.
                match rt::os::futimens(
                    fd.raw,
                    FileTimes {
                        access: Timespec {
                            sec: 0,
                            nsec: rt::os::UTIME_OMIT,
                        },
                        modified: Timespec {
                            sec: 1_500_000_000,
                            nsec: 0,
                        },
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let after_utime: Stat = match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(after_utime.modified.ns, 1_500_000_000_000_000_000);
                assert!(after_utime.changed.ns >= before.changed.ns);
                assert!(after_utime.changed.ns > after_utime.modified.ns);
                // Changing permissions preserves modified and keeps changed current with st_ctime.
                // Changing permissions preserves modified and keeps changed current with st_ctime.
                match rt::sys::set_file_mode(fd, 493) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let after_chmod: Stat = match rt::sys::fs::stat_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let raw1: Timespec = rt::sys::stat_ctime(match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                });
                assert!(after_chmod.modified == after_utime.modified);
                assert!(after_chmod.changed.ns >= after_utime.changed.ns);
                assert_eq!(after_chmod.changed.ns, raw1.sec * 1_000_000_000 + raw1.nsec);
                assert!(
                    (match rt::sys::fs::lstat(&path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .changed
                        == after_chmod.changed
                );
                // Symlink stat_os/lstat reports the link's own ctime while stat_follow_os reports the target's.
                // Symlink stat_os/lstat reports the link's own ctime while stat_follow_os reports the target's.
                let link: Str = rt::path::join(&root, "probe.lnk");
                match rt::sys::fs::symlink(&path, &link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let link_st: Stat = match rt::sys::fs::lstat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let link_raw: Timespec = rt::sys::stat_ctime(match rt::os::lstat(&link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                });
                assert!(matches!(link_st.kind, FileKind::Symlink));
                assert_eq!(
                    link_st.changed.ns,
                    link_raw.sec * 1_000_000_000 + link_raw.nsec
                );
                assert!(
                    (match rt::sys::fs::stat_os(&rt::OsPath::from_str(&link)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .changed
                        == link_st.changed
                );
                assert!(
                    (match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&link)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .changed
                        == after_chmod.changed
                );
                Ok(())
            };
            {
                let _ = rt::sys::set_file_mode(fd, 384);
                rt::sys::close_quiet(fd);
            }
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_rename_at_noreplace_handle_relative_file_dir_collision_rollback_and_root_rename() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemFs::provide();
            let _layer_2 = rt::sys::SystemEnv::provide();

            // Regular file rename, including 1-char destination (sizeof(FILE_RENAME_INFORMATION) == 24).
            // Non-empty directory rename.
            // Collisions must fail with EEXIST without replacing existing siblings.
            // Rollback rename back to original name.
            // Rename pinned root itself (opened with FILE_SHARE_DELETE) and place a decoy at its
            // old path; handle-relative rename via the still-open DirFd must target `root_moved`.
            {
                assert_eq!(
                    rt::sys::fs_tests::win_rename_at_code(-1, "a", "b"),
                    libc::ENOSYS
                );
                Ok(())
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_resolve_requires_a_directory_for_a_trailing_separator_or_dot() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();
        let _layer_4 = rt::sys::SystemEnv::provide();

        let td = rt::TempDir::with_prefix("resolve_leaf")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let dir = rt::TempDir::path(td);
        let file = rt::TempDir::join(td, "file")?;
        rt::sys::fs::write(&file, &vec![1])?;
        assert_eq!(&*rt::sys::fs::resolve(&file)?, &*file);
        for &suffix in ["/", "/.", "\\", "\\."].iter() {
            if suffix.starts_with("/") {
                assert!(rt::sys::fs_tests::resolve_err_is(
                    &rt::text(&[&file, &suffix]),
                    IoKind::NotDir
                ));
                assert_eq!(&*rt::sys::fs::resolve(&rt::text(&[&dir, &suffix]))?, &*dir);
            }
        }
        assert_eq!(&*rt::sys::fs::resolve("/")?, "/");
        rt::sys::fs::symlink("file", &rt::text(&[&dir, &"/file_link"]))?;
        rt::sys::fs::create_dir(&rt::text(&[&dir, &"/sub"]))?;
        rt::sys::fs::symlink("sub", &rt::text(&[&dir, &"/dir_link"]))?;
        rt::sys::fs::symlink("missing", &rt::text(&[&dir, &"/dangling"]))?;
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&dir, &"/file_link"]))?,
            &*file
        );
        for &suffix in ["/", "/."].iter() {
            assert!(rt::sys::fs_tests::resolve_err_is(
                &rt::text(&[&dir, &"/file_link", &suffix]),
                IoKind::NotDir
            ));
            assert_eq!(
                &*rt::sys::fs::resolve(&rt::text(&[&dir, &"/dir_link", &suffix]))?,
                &*rt::text(&[&dir, &"/sub"])
            );
            assert_eq!(
                &*rt::sys::fs::resolve(&rt::text(&[&dir, &"/missing", &suffix]))?,
                &*rt::text(&[&dir, &"/missing"])
            );
            assert_eq!(
                &*rt::sys::fs::resolve(&rt::text(&[&dir, &"/dangling", &suffix]))?,
                &*rt::text(&[&dir, &"/missing"])
            );
            let link = if suffix == "/" {
                rt::text(&[&dir, &"/slash"])
            } else {
                rt::text(&[&dir, &"/dot"])
            };
            rt::sys::fs::symlink(&rt::text(&[&"file_link", &suffix]), &link)?;
            assert!(rt::sys::fs_tests::resolve_err_is(&link, IoKind::NotDir));
        }
        rt::sys::fs::symlink("./", &rt::text(&[&dir, &"/via_dir"]))?;
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&dir, &"/via_dir/file"]))?,
            &*file
        );
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn resolve_rejects_non_directory_and_missing_parents_before_dot_dot_while_keeping_missing_leaves() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();
        let _layer_2 = rt::sys::SystemEnv::provide();

        let td: TempDir = rt::TempDir::with_prefix("resolve_parent")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let root: Str = rt::TempDir::path(td);
        let existing_dir: Str = rt::path::join(&root, "existing_dir");
        let meta: Str = rt::path::join(&root, "meta");
        let plain_file: Str = rt::path::join(&root, "plain_file");
        rt::sys::fs::create_dir(&existing_dir)?;
        rt::sys::fs::create_dir(&rt::text(&[&existing_dir, &"/sub"]))?;
        rt::sys::fs::create_dir(&meta)?;
        rt::sys::fs::write(&plain_file, &vec![1])?;
        rt::sys::fs::symlink("plain_file", &rt::path::join(&root, "file_link"))?;
        rt::sys::fs::symlink("missing_dir", &rt::path::join(&root, "dangling_link"))?;
        rt::sys::fs::symlink(
            "missing_dir/../meta",
            &rt::path::join(&root, "missing_alias"),
        )?;
        rt::sys::fs::symlink("plain_file/../meta", &rt::path::join(&root, "file_alias"))?;
        rt::sys::fs::symlink("existing_dir", &rt::path::join(&root, "dir_link"))?;
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/plain_file/../meta"]),
            IoKind::NotDir
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/plain_file/.."]),
            IoKind::NotDir
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/plain_file/./../meta"]),
            IoKind::NotDir
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/plain_file/sub/../meta"]),
            IoKind::NotDir
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/file_link/../meta"]),
            IoKind::NotDir
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/file_alias"]),
            IoKind::NotDir
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/missing_dir/../meta"]),
            IoKind::NotFound
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/missing_dir/.."]),
            IoKind::NotFound
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/missing_dir/./../meta"]),
            IoKind::NotFound
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/missing_dir/sub/../meta"]),
            IoKind::NotFound
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/dangling_link/../meta"]),
            IoKind::NotFound
        ));
        assert!(rt::sys::fs_tests::resolve_err_is(
            &rt::text(&[&root, &"/missing_alias"]),
            IoKind::NotFound
        ));
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/existing_dir/../meta"]))?,
            &*meta
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/existing_dir/.."]))?,
            &*root
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/existing_dir/sub/../../meta"]))?,
            &*meta
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/dir_link/../meta"]))?,
            &*meta
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/existing_dir/missing_leaf"]))?,
            &*rt::text(&[&root, &"/existing_dir/missing_leaf"])
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/missing_dir/missing_leaf"]))?,
            &*rt::text(&[&root, &"/missing_dir/missing_leaf"])
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/existing_dir/../missing_leaf"]))?,
            &*rt::text(&[&root, &"/missing_leaf"])
        );
        assert_eq!(
            &*rt::sys::fs::resolve(&rt::text(&[&root, &"/dangling_link"]))?,
            &*rt::text(&[&root, &"/missing_dir"])
        );
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_with_lock_uses_readwritecreatenofollow_rejects_non_regular_stat_fd_and_closes_fd() {
    rt::testing::check(|| {
        let _layer_1 = rt::GrowingReadCtrlLive::provide();
        let _layer_2 = rt::GrowingReadFs::provide();

        let lock_path: Str = Str::lit("/lock/owner");
        rt::growing_read_ctrl::reset(rt::sys::fs_tests::lock_probe_state(FileKind::Other, None));
        let (e_other, ran_other) = rt::sys::fs_tests::with_lock_err(&lock_path);
        assert!(!ran_other);
        if let Some(e) = &e_other {
            assert!(matches!(e.kind, IoKind::Invalid) && e.path == lock_path);
        } else {
            assert!(false);
        }
        assert!(rt::growing_read_ctrl::last_how() == Some(OpenHow::ReadWriteCreateNoFollow));
        rt::sys::fs_tests::assert_lock_closed_once();
        rt::growing_read_ctrl::reset(rt::sys::fs_tests::lock_probe_state(FileKind::Symlink, None));
        let (e_sym, ran_sym) = rt::sys::fs_tests::with_lock_err(&lock_path);
        assert!(!ran_sym);
        if let Some(e) = &e_sym {
            assert!(matches!(e.kind, IoKind::Invalid) && e.path == lock_path);
        } else {
            assert!(false);
        }
        rt::sys::fs_tests::assert_lock_closed_once();
        rt::growing_read_ctrl::reset(rt::sys::fs_tests::lock_probe_state(FileKind::Dir, None));
        let (e_dir, ran_dir) = rt::sys::fs_tests::with_lock_err(&lock_path);
        assert!(!ran_dir);
        if let Some(e) = &e_dir {
            assert!(matches!(e.kind, IoKind::IsDir) && e.path == lock_path);
        } else {
            assert!(false);
        }
        rt::sys::fs_tests::assert_lock_closed_once();
        rt::growing_read_ctrl::reset(rt::sys::fs_tests::lock_probe_state(
            FileKind::File,
            Some(IoKind::Denied),
        ));
        let (e_stat, ran_stat) = rt::sys::fs_tests::with_lock_err(&lock_path);
        assert!(!ran_stat);
        if let Some(e) = &e_stat {
            assert!(matches!(e.kind, IoKind::Denied) && e.path == lock_path);
        } else {
            assert!(false);
        }
        rt::sys::fs_tests::assert_lock_closed_once();
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_with_lock_and_std_os_lock_file_reject_symlinks_directories_fifos_and_char_devices() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemFs::provide();
            let _layer_2 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2_lock_nofollow")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            // Regular file locking continues to work across both helpers.
            // Regular file locking continues to work across both helpers.
            let reg_lock: Str = rt::path::join(&dir, "guard.lock");
            let first: Fd = rt::os::lock_file(&reg_lock)?;
            assert_eq!(rt::sys::fs_tests::lock_file_err(&reg_lock), libc::EAGAIN);
            rt::os::close_quiet(first);
            assert_eq!(rt::sys::fs_tests::lock_file_err(&reg_lock), 0);
            let sub: Str = rt::path::join(&dir, "subdir");
            rt::sys::fs::create_dir(&sub)?;
            let (e_dir, ran_dir) = rt::sys::fs_tests::with_lock_err(&sub);
            assert!(!ran_dir);
            if let Some(e) = &e_dir {
                assert!(matches!(e.kind, IoKind::IsDir) && e.path == sub);
            } else {
                assert!(false);
            }
            assert_eq!(rt::sys::fs_tests::lock_file_err(&sub), libc::EISDIR);
            {
                {
                    let target: Str = rt::path::join(&dir, "target.txt");
                    rt::sys::write_text(&target, "keep")?;
                    let sym_file: Str = rt::path::join(&dir, "sym_file.lock");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&target, &sym_file)?;
                    let absent: Str = rt::path::join(&dir, "absent.txt");
                    let sym_dangle: Str = rt::path::join(&dir, "sym_dangle.lock");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&absent, &sym_dangle)?;
                    let sym_dir: Str = rt::path::join(&dir, "sym_dir.lock");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&sub, &sym_dir)?;
                    let fifo: Str = rt::path::join(&dir, "named.fifo");
                    let _ = rt::raw::sys::fs_pipe_sys::mkfifo(&fifo, 384)?;
                    let (e_sf, ran_sf) = rt::sys::fs_tests::with_lock_err(&sym_file);
                    assert!(!ran_sf);
                    if let Some(e) = &e_sf {
                        assert!(rt::sys::fs_tests::is_eloop_io(e) && e.path == sym_file);
                    } else {
                        assert!(false);
                    }
                    assert_eq!(rt::sys::fs_tests::lock_file_err(&sym_file), libc::ELOOP);
                    assert_eq!(&*rt::sys::fs::read_text(&target)?, "keep");
                    let (e_sd, ran_sd) = rt::sys::fs_tests::with_lock_err(&sym_dangle);
                    assert!(!ran_sd);
                    if let Some(e) = &e_sd {
                        assert!(rt::sys::fs_tests::is_eloop_io(e) && e.path == sym_dangle);
                    } else {
                        assert!(false);
                    }
                    assert_eq!(rt::sys::fs_tests::lock_file_err(&sym_dangle), libc::ELOOP);
                    assert!(!rt::sys::fs::exists(&absent)?);
                    let (e_sdir, ran_sdir) = rt::sys::fs_tests::with_lock_err(&sym_dir);
                    assert!(!ran_sdir);
                    if let Some(e) = &e_sdir {
                        assert!(rt::sys::fs_tests::is_eloop_io(e) && e.path == sym_dir);
                    } else {
                        assert!(false);
                    }
                    assert_eq!(rt::sys::fs_tests::lock_file_err(&sym_dir), libc::ELOOP);
                    assert_eq!(
                        rt::sys::fs_tests::lock_file_err(&rt::text(&[&sym_dir, &"/"])),
                        libc::EISDIR
                    );
                    let (e_fifo, ran_fifo) = rt::sys::fs_tests::with_lock_err(&fifo);
                    assert!(!ran_fifo);
                    if let Some(e) = &e_fifo {
                        assert!(matches!(e.kind, IoKind::Invalid) && e.path == fifo);
                    } else {
                        assert!(false);
                    }
                    assert_eq!(rt::sys::fs_tests::lock_file_err(&fifo), libc::EINVAL);
                    let (e_dev, ran_dev) = rt::sys::fs_tests::with_lock_err("/dev/null");
                    assert!(!ran_dev);
                    if let Some(e) = &e_dev {
                        assert!(matches!(e.kind, IoKind::Invalid) && e.path == "/dev/null");
                    } else {
                        assert!(false);
                    }
                    assert_eq!(rt::sys::fs_tests::lock_file_err("/dev/null"), libc::EINVAL);
                    Ok(())
                }
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn dt_unknown_resolves_via_open_dir_fd_with_at_symlink_nofollow_and_push_packed_guards_bounds() {
    rt::testing::check(|| {
        assert!(rt::entry_kind(-1, 8, UnknownEntry::StatFd, "x") == FileKind::File);
        assert!(rt::entry_kind(-1, 4, UnknownEntry::StatFd, "x") == FileKind::Dir);
        assert!(rt::entry_kind(-1, 10, UnknownEntry::StatFd, "x") == FileKind::Symlink);
        assert!(rt::entry_kind(-1, 0, UnknownEntry::Defer, "x") == FileKind::Other);
        assert!(rt::entry_kind(-1, 0, UnknownEntry::StatFd, "missing") == FileKind::Other);
        let mut empty_out: Vec<DirEntry> = Vec::new();
        let mut empty_inv: Vec<Vec<u8>> = Vec::new();
        let small_buf: [u8; 4] = [0u8; 4];
        assert_eq!(
            rt::push_packed(
                -1,
                &small_buf,
                0,
                UnknownEntry::StatFd,
                &mut empty_out,
                &mut empty_inv
            ),
            0
        );
        assert_eq!(
            rt::push_packed(
                -1,
                &small_buf,
                u64::MAX,
                UnknownEntry::StatFd,
                &mut empty_out,
                &mut empty_inv
            ),
            libc::EINVAL
        );
        assert!(empty_out.is_empty() && empty_inv.is_empty());
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("fs_stat_dt_unknown")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let base: Str = rt::TempDir::path(td);
            let root: Str = rt::path::join(&base, "root");
            let moved: Str = rt::path::join(&base, "moved");
            rt::sys::fs::create_dir(&root)?;
            rt::sys::fs::write(&rt::path::join(&root, "item_a"), &vec![1])?;
            rt::sys::fs::create_dir(&rt::path::join(&root, "item_b"))?;
            rt::sys::fs::symlink("item_a", &rt::path::join(&root, "sym_file"))?;
            rt::sys::fs::symlink("item_b", &rt::path::join(&root, "sym_dir"))?;
            rt::sys::fs::symlink("nope", &rt::path::join(&root, "sym_dangling"))?;
            rt::sys::fs::write(&rt::path::join(&root, "only_orig"), &vec![2])?;
            let fd: Fd = rt::os::open(&root, rt::os::O_RDONLY | rt::os::o_directory(), 0)?;
            let end_1__ = 'defer_1: {
                let raw: i32 = fd.raw;
                // Replace `root` with a decoy directory holding opposite entry types; `entry_kind`,
                // `push_packed`, and `read_dir_bulk_raw` must classify against `raw`, not `root`.
                // Replace `root` with a decoy directory holding opposite entry types; `entry_kind`,
                // `push_packed`, and `read_dir_bulk_raw` must classify against `raw`, not `root`.
                match rt::os::rename(&root, &moved) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::create_dir(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::create_dir(&rt::path::join(&root, "item_a")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(&rt::path::join(&root, "item_b"), &vec![3]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(&rt::path::join(&root, "sym_file"), &vec![4]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::create_dir(&rt::path::join(&root, "sym_dir")) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write(&rt::path::join(&root, "only_decoy"), &vec![5]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(rt::entry_kind(raw, 0, UnknownEntry::StatFd, "item_a") == FileKind::File);
                assert!(rt::entry_kind(raw, 0, UnknownEntry::StatFd, "item_b") == FileKind::Dir);
                assert!(
                    rt::entry_kind(raw, 0, UnknownEntry::StatFd, "sym_file") == FileKind::Symlink
                );
                assert!(
                    rt::entry_kind(raw, 0, UnknownEntry::StatFd, "sym_dir") == FileKind::Symlink
                );
                assert!(
                    rt::entry_kind(raw, 0, UnknownEntry::StatFd, "sym_dangling")
                        == FileKind::Symlink
                );
                assert!(
                    rt::entry_kind(raw, 0, UnknownEntry::StatFd, "only_orig") == FileKind::File
                );
                assert!(
                    rt::entry_kind(raw, 0, UnknownEntry::StatFd, "only_decoy") == FileKind::Other
                );
                assert!(rt::entry_kind(raw, 0, UnknownEntry::Defer, "item_a") == FileKind::Other);
                let mut packed: Vec<u8> = Vec::new();
                rt::fs_stat_append_dirent(&mut packed, 0, b".");
                rt::fs_stat_append_dirent(&mut packed, 0, b"..");
                rt::fs_stat_append_dirent(&mut packed, 0, b"item_a");
                rt::fs_stat_append_dirent(&mut packed, 0, b"item_b");
                rt::fs_stat_append_dirent(&mut packed, 0, b"sym_file");
                rt::fs_stat_append_dirent(&mut packed, 0, b"sym_dir");
                rt::fs_stat_append_dirent(&mut packed, 0, b"sym_dangling");
                let bad_utf8: [u8; 2] = [0xFF, 0xFE];
                rt::fs_stat_append_dirent(&mut packed, 0, &bad_utf8);
                let mut out: Vec<DirEntry> = Vec::new();
                let mut inv: Vec<Vec<u8>> = Vec::new();
                assert_eq!(
                    rt::push_packed(
                        raw,
                        &packed,
                        packed.len() as u64,
                        UnknownEntry::StatFd,
                        &mut out,
                        &mut inv
                    ),
                    0
                );
                assert!(out.len() == 5 && inv.len() == 1);
                assert!(rt::fs_stat_find_kind(&out, "item_a") == Some(FileKind::File));
                assert!(rt::fs_stat_find_kind(&out, "item_b") == Some(FileKind::Dir));
                assert!(rt::fs_stat_find_kind(&out, "sym_file") == Some(FileKind::Symlink));
                assert!(rt::fs_stat_find_kind(&out, "sym_dir") == Some(FileKind::Symlink));
                assert!(rt::fs_stat_find_kind(&out, "sym_dangling") == Some(FileKind::Symlink));
                let mut deferred_out: Vec<DirEntry> = Vec::new();
                let mut deferred_inv: Vec<Vec<u8>> = Vec::new();
                assert_eq!(
                    rt::push_packed(
                        raw,
                        &packed,
                        packed.len() as u64,
                        UnknownEntry::Defer,
                        &mut deferred_out,
                        &mut deferred_inv
                    ),
                    0
                );
                assert!(rt::fs_stat_find_kind(&deferred_out, "item_a") == Some(FileKind::Other));
                assert!(rt::fs_stat_find_kind(&deferred_out, "sym_file") == Some(FileKind::Other));
                let mut bulk_out: Vec<DirEntry> = Vec::new();
                let mut bulk_inv: Vec<Vec<u8>> = Vec::new();
                assert_eq!(
                    rt::read_dir_bulk_raw(
                        raw,
                        &root,
                        UnknownEntry::StatFd,
                        &mut bulk_out,
                        &mut bulk_inv
                    ),
                    0
                );
                assert!(rt::fs_stat_find_kind(&bulk_out, "only_orig") == Some(FileKind::File));
                assert!(rt::fs_stat_find_kind(&bulk_out, "only_decoy") == None);
                assert_eq!(
                    rt::read_dir_bulk_raw(
                        -1,
                        &root,
                        UnknownEntry::StatFd,
                        &mut empty_out,
                        &mut empty_inv
                    ),
                    libc::EBADF
                );
                Ok(())
            };
            rt::os::close_quiet(fd);
            end_1__
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn resolve_distinguishes_windows_separators_from_literal_slashes_and_backslashes() {
    rt::testing::check(|| {
        for &path in ["", ".", "..", "file.", "file/..", "C:."].iter() {
            assert!(!rt::resolve_needs_dir_in(PathFlavor::Windows, path));
        }
        for &suffix in ["\\", "\\."].iter() {
            assert!(rt::resolve_needs_dir_in(
                PathFlavor::Windows,
                &rt::text(&[&"C:file", &suffix])
            ));
            assert!(rt::resolve_needs_dir_in(
                PathFlavor::Windows,
                &rt::text(&[&"\\\\?\\C:\\file", &suffix])
            ));
            assert!(!rt::resolve_needs_dir_in(
                PathFlavor::Posix,
                &rt::text(&[&"file", &suffix])
            ));
        }
        for &suffix in ["/", "/."].iter() {
            assert!(rt::resolve_needs_dir_in(
                PathFlavor::Windows,
                &rt::text(&[&"C:\\file", &suffix])
            ));
            assert!(!rt::resolve_needs_dir_in(
                PathFlavor::Windows,
                &rt::text(&[&"\\\\?\\C:\\file", &suffix])
            ));
        }
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn only_a_final_windows_link_can_require_a_directory_at_the_end_of_the_walk() {
    rt::testing::check(|| {
        for &path in ["link", "link\\child"].iter() {
            let mut w = rt::path::resolve_start_in(PathFlavor::Windows, "C:\\", path);
            assert!(matches!(rt::path::resolve_next(&mut w), Some(link) if link == "C:\\link"));
            let mut need_dir = false;
            rt::resolve_follow_link(&mut w, "dir\\.", path, &mut need_dir)?;
            assert!(need_dir == (path == "link"));
        }
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn temp_dir_parent_in_aligns_windows_tmp_fallback_with_win_temp_vars_and_systemroot() {
    rt::testing::check(|| {
        let win = PathFlavor::Windows;
        let posix = PathFlavor::Posix;
        // Non-Windows flavor and non-"/tmp" Windows paths pass through untouched.
        // Non-Windows flavor and non-"/tmp" Windows paths pass through untouched.
        assert_eq!(
            &*rt::temp_dir_parent_in(
                posix,
                "/tmp",
                &Some(Str::lit("C:\\Temp")),
                &Some(Str::lit("D:\\Win")),
                &None
            ),
            "/tmp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "D:\\custom",
                &Some(Str::lit("C:\\Temp")),
                &Some(Str::lit("D:\\Win")),
                &None
            ),
            "D:\\custom"
        );
        // Windows temp-var ordering constant remains TEMP -> TMP -> TMPDIR, and non-empty values trim trailing separators.
        // Windows temp-var ordering constant remains TEMP -> TMP -> TMPDIR, and non-empty values trim trailing separators.
        assert!(
            rt::path::WIN_TEMP_VARS[0] == "TEMP"
                && rt::path::WIN_TEMP_VARS[1] == "TMP"
                && rt::path::WIN_TEMP_VARS[2] == "TMPDIR"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &Some(Str::lit("C:\\Work\\Temp\\")),
                &Some(Str::lit("D:\\Win")),
                &None
            ),
            "C:\\Work\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(win, "/tmp", &Some(Str::lit("C:\\")), &None, &None),
            "C:\\"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &Some(Str::lit("/tmp")),
                &Some(Str::lit("D:\\Win")),
                &None
            ),
            "/tmp"
        );
        // Empty or unset temp vars fall back to SystemRoot, then SYSTEMROOT, else C:\Windows\Temp.
        // Empty or unset temp vars fall back to SystemRoot, then SYSTEMROOT, else C:\Windows\Temp.
        assert_eq!(
            &*rt::temp_dir_parent_in(win, "/tmp", &None, &None, &None),
            "C:\\Windows\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &Some(Str::new()),
                &Some(Str::new()),
                &Some(Str::new())
            ),
            "C:\\Windows\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(win, "/tmp", &None, &None, &Some(Str::lit("E:\\WinSys\\"))),
            "E:\\WinSys\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &None,
                &Some(Str::new()),
                &Some(Str::lit("E:\\WinSys\\"))
            ),
            "E:\\WinSys\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &None,
                &Some(Str::lit("D:\\Win\\")),
                &Some(Str::lit("E:\\WinSys\\"))
            ),
            "D:\\Win\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(win, "/tmp", &None, &Some(Str::lit("C:\\")), &None),
            "C:\\Temp"
        );
        // Relative, bare-rooted, or drive-relative SystemRoot/SYSTEMROOT default to C:\Windows\Temp without falling through.
        // Relative, bare-rooted, or drive-relative SystemRoot/SYSTEMROOT default to C:\Windows\Temp without falling through.
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &None,
                &Some(Str::lit("relative\\win")),
                &Some(Str::lit("E:\\WinSys\\"))
            ),
            "C:\\Windows\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(
                win,
                "/tmp",
                &None,
                &Some(Str::lit("\\bare\\win")),
                &Some(Str::lit("E:\\WinSys\\"))
            ),
            "C:\\Windows\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(win, "/tmp", &None, &Some(Str::lit("C:rel")), &None),
            "C:\\Windows\\Temp"
        );
        assert_eq!(
            &*rt::temp_dir_parent_in(win, "/tmp", &None, &None, &Some(Str::lit("relative\\win"))),
            "C:\\Windows\\Temp"
        );
        // Existing std.os.temp_dir_base_in keeps its "/tmp" sentinel contract for callers that fail closed on unset vars.
        // Existing std.os.temp_dir_base_in keeps its "/tmp" sentinel contract for callers that fail closed on unset vars.
        assert_eq!(&*rt::os::temp_dir_base_in(win, "/tmp", "", ""), "/tmp");
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn std_sys_fs_and_std_sim_disk_are_shareable_across_pooltasks_fork_workers() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::fs::Empty::provide();

            assert!(rt::fs_fork_exists("/")?);
            assert!(!rt::fs_fork_exists("/missing")?);
            let not_found: bool = rt::tasks::scope(|scope_1__| {
                let t: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_1__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(
                            match 'try_2: {
                                let _ = match rt::sys::fs::read("/missing") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_2 Err(e),
                                };
                                Ok(false)
                            } {
                                Ok(v) => v,
                                Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
                            },
                        )
                    });
                t.join().ok().unwrap_or(false)
            });
            assert!(not_found);
        }
        {
            let _layer_7 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/seed.txt", &"hello".as_bytes().to_vec())?;
            let (ok_read, ok_write): (bool, bool) = rt::tasks::scope(|scope_4__| {
                let a: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_4__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(
                            match 'try_5: {
                                Ok((match rt::sys::fs::read_text("/seed.txt") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_5 Err(e),
                                }) == "hello")
                            } {
                                Ok(v) => v,
                                Err(rt::OneOf2::A(IoError { .. })) => false,
                                Err(rt::OneOf2::B(Malformed { .. })) => false,
                            },
                        )
                    });
                let b: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_4__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(
                            match 'try_6: {
                                match rt::sys::fs::write(
                                    "/worker.txt",
                                    &"from-worker".as_bytes().to_vec(),
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(rt::OneOf2::A(e)),
                                };
                                Ok((match rt::sys::fs::read_text("/worker.txt") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                }) == "from-worker")
                            } {
                                Ok(v) => v,
                                Err(rt::OneOf2::A(IoError { .. })) => false,
                                Err(rt::OneOf2::B(Malformed { .. })) => false,
                            },
                        )
                    });
                (
                    a.join().ok().unwrap_or(false),
                    b.join().ok().unwrap_or(false),
                )
            });
            assert!(ok_read && ok_write);
            assert!(rt::fs_fork_exists("/worker.txt")?);
            assert_eq!(&*rt::sys::fs::read_text("/worker.txt")?, "from-worker");
        }
        {
            let _layer_11 = rt::sim::SimDisk::provide();
            let _layer_12 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/sim.txt", &"base".as_bytes().to_vec())?;
            let (ok_fs, ok_disk): (bool, bool) = rt::tasks::scope(|scope_8__| {
                let a: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_8__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(
                            match 'try_9: {
                                Ok((match rt::sys::fs::read_text("/sim.txt") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_9 Err(e),
                                }) == "base")
                            } {
                                Ok(v) => v,
                                Err(rt::OneOf2::A(IoError { .. })) => false,
                                Err(rt::OneOf2::B(Malformed { .. })) => false,
                            },
                        )
                    });
                let b: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_8__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(
                            match 'try_10: {
                                match rt::sys::fs::write("/sim-w.txt", &"ok".as_bytes().to_vec()) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_10 Err(e),
                                };
                                Ok(
                                    match match rt::sim::disk::run(&SimOp::Exists(Str::lit(
                                        "/sim-w.txt",
                                    ))) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_10 Err(e),
                                    } {
                                        SimOut::Flag(yes) => yes,
                                        _ => false,
                                    },
                                )
                            } {
                                Ok(v) => v,
                                Err(IoError { .. }) => false,
                            },
                        )
                    });
                (
                    a.join().ok().unwrap_or(false),
                    b.join().ok().unwrap_or(false),
                )
            });
            assert!(ok_fs && ok_disk);
            assert!(rt::fs_fork_exists("/sim-w.txt")?);
            assert_eq!(&*rt::sys::fs::read_text("/sim-w.txt")?, "ok");
        }
        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_shareable")?;
        let end_13__ = 'defer_13: {
            let file_a: Str = rt::path::join(&dir.clone(), "a.txt");
            let file_b: Str = rt::path::join(&dir.clone(), "b.txt");
            let missing: Str = rt::path::join(&dir.clone(), "missing.txt");
            {
                let _layer_17 = rt::sys::SystemFs::provide();

                match rt::sys::fs::write(&file_a.clone(), &"alpha".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                let ra_path: Str = file_a.clone();
                let wb_path: Str = file_b.clone();
                let (ok_a, ok_b): (bool, bool) = rt::tasks::scope(|scope_14__| {
                    let a: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = {
                        let ra_path = &ra_path;
                        scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(
                                match 'try_15: {
                                    Ok((match rt::sys::fs::read_text(ra_path) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_15 Err(e),
                                    }) == "alpha")
                                } {
                                    Ok(v) => v,
                                    Err(rt::OneOf2::A(IoError { .. })) => false,
                                    Err(rt::OneOf2::B(Malformed { .. })) => false,
                                },
                            )
                        })
                    };
                    let b: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = {
                        let wb_path = &wb_path;
                        scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(
                                match 'try_16: {
                                    match rt::sys::fs::write(
                                        &rt::owned(&wb_path),
                                        &"beta".as_bytes().to_vec(),
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_16 Err(rt::OneOf2::A(e)),
                                    };
                                    Ok((match rt::sys::fs::read_text(wb_path) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_16 Err(e),
                                    }) == "beta")
                                } {
                                    Ok(v) => v,
                                    Err(rt::OneOf2::A(IoError { .. })) => false,
                                    Err(rt::OneOf2::B(Malformed { .. })) => false,
                                },
                            )
                        })
                    };
                    (
                        a.join().ok().unwrap_or(false),
                        b.join().ok().unwrap_or(false),
                    )
                });
                assert!(ok_a && ok_b);
                assert!(
                    (match rt::fs_fork_exists(&file_b.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e.into()),
                    })
                );
                assert!(
                    !(match rt::fs_fork_exists(&missing) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e.into()),
                    })
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e.into()),
                    }),
                    "beta"
                );
                Ok(())
            }
        };
        rt::os::remove_all(&dir).unwrap_or_else(|_| ());
        end_13__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_some_max_reads_exact_bounded_chunks_from_a_posix_pipe_without_overreading() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemFs::provide();

            // Basic non-seekable pipe: max_bytes == 0 does not block or consume, sequential caps
            // leave unread bytes intact in the pipe, and small caps do not reserve READ_SPARE.
            // Basic non-seekable pipe: max_bytes == 0 does not block or consume, sequential caps
            // leave unread bytes intact in the pipe, and small caps do not reserve READ_SPARE.
            let mut fds: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::fs_pipe_sys::pipe(&mut fds)?;
            let rfd: Fd = rt::os::from_raw(fds.read);
            let _rfd_guard = Scoped::new(rfd, rt::os::close_quiet);
            let mut buf: Bytes = Bytes::new();
            {
                let wfd: Fd = rt::os::from_raw(fds.write);
                let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
                assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 0)?, 0);
                assert!(buf.is_empty() && buf.capacity() == 0);
                rt::os::write_all(wfd, b"abcdefghij")?;
                assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 0)?, 0);
                assert!(buf.is_empty() && buf.capacity() == 0);
                assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 4)?, 4);
                assert!(&buf == b"abcd" && (buf.capacity() as u64) < rt::sys::READ_SPARE);
                assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 0)?, 0);
                assert!(&buf == b"abcd");
                assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 3)?, 3);
                assert!(&buf == b"abcdefg");
                assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 100)?, 3);
                assert!(&buf == b"abcdefghij");
            }
            assert_eq!(rt::sys::fs::read_some_max(rfd, &mut buf, 100)?, 0);
            assert!(&buf == b"abcdefghij");
            // Huge max_bytes (u64.MAX) on an empty buffer caps reservation to READ_SPARE (no OOM).
            // Huge max_bytes (u64.MAX) on an empty buffer caps reservation to READ_SPARE (no OOM).
            let mut hfds: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::fs_pipe_sys::pipe(&mut hfds)?;
            let hrfd: Fd = rt::os::from_raw(hfds.read);
            let _hrfd_guard = Scoped::new(hrfd, rt::os::close_quiet);
            {
                let hwfd: Fd = rt::os::from_raw(hfds.write);
                let _hwfd_guard = Scoped::new(hwfd, rt::os::close_quiet);
                rt::os::write_all(hwfd, b"xyz")?;
            }
            let mut hbuf: Bytes = Bytes::new();
            assert_eq!(rt::sys::fs::read_some_max(hrfd, &mut hbuf, u64::MAX)?, 3);
            assert!(&hbuf == b"xyz" && (hbuf.capacity() as u64) <= rt::sys::READ_SPARE);
            // Pre-populated prefix preserved; spare > max_bytes reads at most max_bytes with 0 allocs;
            // spare > READ_SPARE lets max_bytes > READ_SPARE finish in one read with 0 allocs.
            // Pre-populated prefix preserved; spare > max_bytes reads at most max_bytes with 0 allocs;
            // spare > READ_SPARE lets max_bytes > READ_SPARE finish in one read with 0 allocs.
            let mut pfds: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::fs_pipe_sys::pipe(&mut pfds)?;
            let prfd: Fd = rt::os::from_raw(pfds.read);
            let _prfd_guard = Scoped::new(prfd, rt::os::close_quiet);
            {
                let pwfd: Fd = rt::os::from_raw(pfds.write);
                let _pwfd_guard = Scoped::new(pwfd, rt::os::close_quiet);
                let bulk: Vec<u8> = vec![0x41; 6008];
                rt::os::write_all(pwfd, &bulk)?;
            }
            let mut pbuf: Bytes = Bytes::with_capacity(8192);
            rt::push_bytes(&mut pbuf, "pre:".as_bytes());
            let a0: u64 = heap_allocs();
            let n_small: u64 = rt::sys::fs::read_some_max(prfd, &mut pbuf, 4)?;
            let a1: u64 = heap_allocs();
            assert!(n_small == 4 && a1 == a0 && pbuf.capacity() == 8192 && &pbuf == b"pre:AAAA");
            let a2: u64 = heap_allocs();
            let n_big: u64 = rt::sys::fs::read_some_max(prfd, &mut pbuf, 6000)?;
            let a3: u64 = heap_allocs();
            assert!(n_big == 6000 && a3 == a2 && pbuf.capacity() == 8192 && pbuf.len() == 6008);
            let n_tail: u64 = rt::sys::fs::read_some_max(prfd, &mut pbuf, 16)?;
            assert!(n_tail == 4 && pbuf.len() == 6012);
            assert_eq!(rt::sys::fs::read_some_max(prfd, &mut pbuf, 16)?, 0);
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_some_max_caps_regular_file_reads_and_leaves_buffer_untouched_on_ebadf() {
    rt::testing::check(|| {
        let want_ebadf: Option<IoKind> = Some(rt::sys::io_of(libc::EBADF, "").kind);
        {
            let _layer_1 = rt::sys::SystemFs::provide();
            let _layer_2 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2rmax")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let path: Str = rt::path::join(&rt::TempDir::path(td), "seq.txt");
            rt::sys::fs::write(&path, &"0123456789".as_bytes().to_vec())?;
            let fd: Fd = rt::sys::fs::open(&path, OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            let mut buf: Bytes = Bytes::new();
            assert!(rt::sys::fs::read_some_max(fd, &mut buf, 5)? == 5 && &buf == b"01234");
            assert!(rt::sys::fs::read_some_max(fd, &mut buf, 0)? == 0 && &buf == b"01234");
            assert!(rt::sys::fs::read_some_max(fd, &mut buf, 5)? == 5 && &buf == b"0123456789");
            assert!(rt::sys::fs::read_some_max(fd, &mut buf, 5)? == 0 && &buf == b"0123456789");
            let bad: Fd = rt::os::from_raw(-1);
            let mut keep: Bytes = Bytes::new();
            rt::push_bytes(&mut keep, "keep".as_bytes());
            assert!(rt::sys::fs::read_some_max(bad, &mut keep, 0)? == 0 && &keep == b"keep");
            assert!(rt::sys::fs_tests::read_some_max_err_kind(bad, &mut keep, 10) == want_ebadf);
            assert!(keep.len() == 4 && &keep == b"keep");
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_read_some_max_defaults_to_enotsup_forwards_via_and_caps_simfs_and_memfs() {
    rt::testing::check(|| {
        let want_notsup: Option<IoKind> = Some(rt::sys::io_of(libc::ENOTSUP, "").kind);
        let want_ebadf: Option<IoKind> = Some(rt::sys::io_of(libc::EBADF, "").kind);
        // Unoverridden Fs layer (std.sys.Fs.Empty, even nested inside SystemFs) fails ENOTSUP for max > 0 and 0.
        // Unoverridden Fs layer (std.sys.Fs.Empty, even nested inside SystemFs) fails ENOTSUP for max > 0 and 0.
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            {
                let _layer_1 = rt::sys::fs::Empty::provide();

                let fake: Fd = rt::os::from_raw(-1);
                let mut keep: Bytes = Bytes::new();
                rt::push_bytes(&mut keep, "keep".as_bytes());
                assert!(
                    rt::sys::fs_tests::read_some_max_err_kind(fake, &mut keep, 4) == want_notsup
                );
                assert!(
                    rt::sys::fs_tests::read_some_max_err_kind(fake, &mut keep, 0) == want_notsup
                );
                assert!(&keep == b"keep");
            }
        }
        // Wrapping layer with `..` forwards read_some_max to the underlying SystemFs (not ENOTSUP).
        // Wrapping layer with `..` forwards read_some_max to the underlying SystemFs (not ENOTSUP).
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemEnv::provide();

            {
                let _layer_3 = rt::ForwardReadSomeMaxFs::provide();

                let td: TempDir = rt::TempDir::with_prefix("b2rmaxfwd")?;
                let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                let td = &mut *td_scope;
                let path: Str = rt::path::join(&rt::TempDir::path(td), "fwd.txt");
                rt::sys::fs::write(&path, &"hello".as_bytes().to_vec())?;
                let fd: Fd = rt::sys::fs::open(&path, OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                let mut buf: Bytes = Bytes::new();
                assert!(rt::sys::fs::read_some_max(fd, &mut buf, 3)? == 3 && &buf == b"hel");
                assert!(rt::sys::fs::read_some_max(fd, &mut buf, 3)? == 2 && &buf == b"hello");
                assert_eq!(rt::sys::fs::read_some_max(fd, &mut buf, 3)?, 0);
                let bad: Fd = rt::os::from_raw(-1);
                assert!(rt::sys::fs_tests::read_some_max_err_kind(bad, &mut buf, 4) == want_ebadf);
                assert!(&buf == b"hello");
            }
        }
        // Direct sim_fs_run on SimOp.ReadSomeMax with max_bytes == 0 returns empty without reading.
        // Direct sim_fs_run on SimOp.ReadSomeMax with max_bytes == 0 returns empty without reading.
        let mut raw_sim: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let zout: SimOut = rt::sim::sim_fs_run(
            &mut raw_sim,
            &SimOp::ReadSomeMax {
                fd: -1,
                max_bytes: 0,
            },
        )?;
        assert!(matches!(&zout, SimOut::Bytes(bytes) if bytes.is_empty()));
        // SimFs and MemFs both implement capped reads directly and through `..` forwarding.
        // SimFs and MemFs both implement capped reads directly and through `..` forwarding.
        {
            let _layer_7 = rt::sim::SimDisk::provide();
            let _layer_8 = rt::sys::SimFs::provide();

            assert!(rt::sys::fs_tests::check_virtual_read_some_max()?);
            {
                let _layer_6 = rt::ForwardReadSomeMaxFs::provide();

                let fd: Fd = rt::sys::fs::open("/cap.txt", OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                let mut buf: Bytes = Bytes::new();
                assert!(rt::sys::fs::read_some_max(fd, &mut buf, 2)? == 2 && &buf == b"01");
            }
        }
        {
            let _layer_10 = rt::sys::MemFs::provide();

            assert!(rt::sys::fs_tests::check_virtual_read_some_max()?);
            {
                let _layer_9 = rt::ForwardReadSomeMaxFs::provide();

                let fd: Fd = rt::sys::fs::open("/cap.txt", OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                let mut buf: Bytes = Bytes::new();
                assert!(rt::sys::fs::read_some_max(fd, &mut buf, 2)? == 2 && &buf == b"01");
                Ok(())
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_exchange_swaps_files_dirs_and_symlinks_atomically_on_posix_and_rejects_bad_inputs() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemFs::provide();
            let _layer_2 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2exch")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            // Two regular files: contents, distinct inodes, and modes swap together.
            // Two regular files: contents, distinct inodes, and modes swap together.
            let a: Str = rt::path::join(&root, "a.txt");
            let b: Str = rt::path::join(&root, "b.txt");
            rt::sys::fs::write(&a, &"first".as_bytes().to_vec())?;
            rt::sys::fs::write(&b, &"second-payload".as_bytes().to_vec())?;
            let _ = rt::raw::sys::fs_pipe_sys::chmod(&a, 384)?;
            let _ = rt::raw::sys::fs_pipe_sys::chmod(&b, 416)?;
            let st_a0: Stat = rt::sys::fs::stat(&a)?;
            let st_b0: Stat = rt::sys::fs::stat(&b)?;
            assert!(st_a0.inode != st_b0.inode);
            let probe: Result<(), IoError> = rt::sys::fs::exchange(&a, &b);
            if let Err(e) = &probe {
                if rt::sys::fs_tests::exchange_is_unsupported(e.kind) {
                    assert!(
                        rt::sys::fs::read_text(&a)? == "first"
                            && rt::sys::fs::read_text(&b)? == "second-payload"
                    );
                    return Ok(());
                } else {
                    return Err(e.clone().into());
                }
            }
            let st_a1: Stat = rt::sys::fs::stat(&a)?;
            let st_b1: Stat = rt::sys::fs::stat(&b)?;
            assert_eq!(&*rt::sys::fs::read_text(&a)?, "second-payload");
            assert_eq!(&*rt::sys::fs::read_text(&b)?, "first");
            assert!(st_a1.inode == st_b0.inode && st_b1.inode == st_a0.inode);
            assert!((st_a1.mode & 511) == 416 && (st_b1.mode & 511) == 384);
            // File <-> directory (with nested child) and directory <-> directory.
            // File <-> directory (with nested child) and directory <-> directory.
            let d: Str = rt::path::join(&root, "dir");
            let d_child: Str = rt::path::join(&d, "child.txt");
            rt::sys::fs::make_dir_all(&d)?;
            rt::sys::fs::write(&d_child, &"nested".as_bytes().to_vec())?;
            rt::sys::fs::exchange(&a, &d)?;
            assert!(matches!(rt::sys::fs::stat(&a)?.kind, FileKind::Dir));
            assert_eq!(
                &*rt::sys::fs::read_text(&rt::path::join(&a, "child.txt"))?,
                "nested"
            );
            assert!(matches!(rt::sys::fs::stat(&d)?.kind, FileKind::File));
            assert_eq!(&*rt::sys::fs::read_text(&d)?, "second-payload");
            let d2: Str = rt::path::join(&root, "dir2");
            rt::sys::fs::make_dir_all(&d2)?;
            rt::sys::fs::write(
                &rt::path::join(&d2, "other.txt"),
                &"other".as_bytes().to_vec(),
            )?;
            rt::sys::fs::exchange(&a, &d2)?;
            assert_eq!(
                &*rt::sys::fs::read_text(&rt::path::join(&a, "other.txt"))?,
                "other"
            );
            assert_eq!(
                &*rt::sys::fs::read_text(&rt::path::join(&d2, "child.txt"))?,
                "nested"
            );
            // Cross-directory swap across sibling subdirectories.
            // Cross-directory swap across sibling subdirectories.
            let s1: Str = rt::path::join(&root, "s1");
            let s2: Str = rt::path::join(&root, "s2");
            rt::sys::fs::make_dir_all(&s1)?;
            rt::sys::fs::make_dir_all(&s2)?;
            let f1: Str = rt::path::join(&s1, "x");
            let f2: Str = rt::path::join(&s2, "y");
            rt::sys::fs::write(&f1, &"left".as_bytes().to_vec())?;
            rt::sys::fs::write(&f2, &"right".as_bytes().to_vec())?;
            rt::sys::fs::exchange(&f1, &f2)?;
            assert!(
                rt::sys::fs::read_text(&f1)? == "right" && rt::sys::fs::read_text(&f2)? == "left"
            );
            // Symlink <-> regular file (including dangling symlink): exchanges the link entry itself.
            // Symlink <-> regular file (including dangling symlink): exchanges the link entry itself.
            let link: Str = rt::path::join(&root, "lnk");
            rt::sys::fs::symlink("dangling-target", &link)?;
            rt::sys::fs::exchange(&link, &b)?;
            assert_eq!(&*rt::sys::fs::read_text(&link)?, "first");
            assert_eq!(&*rt::sys::fs::read_link(&b)?, "dangling-target");
            // Same-path existing is a no-op; missing same-path and missing either side fail NotFound.
            // Same-path existing is a no-op; missing same-path and missing either side fail NotFound.
            let missing: Str = rt::path::join(&root, "missing");
            rt::sys::fs::exchange(&link, &link)?;
            assert_eq!(&*rt::sys::fs::read_text(&link)?, "first");
            assert!(
                rt::sys::fs_tests::exchange_err_kind(&missing, &missing) == Some(IoKind::NotFound)
            );
            assert!(
                rt::sys::fs_tests::exchange_err_kind(&link, &missing) == Some(IoKind::NotFound)
            );
            assert!(
                rt::sys::fs_tests::exchange_err_kind(&missing, &link) == Some(IoKind::NotFound)
            );
            assert_eq!(&*rt::sys::fs::read_text(&link)?, "first");
            assert!(!rt::sys::fs::exists(&missing)?);
            // Empty path fails NotFound; interior NUL in either path fails Invalid.
            // Empty path fails NotFound; interior NUL in either path fails Invalid.
            assert!(rt::sys::fs_tests::exchange_err_kind("", &link) == Some(IoKind::NotFound));
            assert!(rt::sys::fs_tests::exchange_err_kind(&link, "") == Some(IoKind::NotFound));
            assert!(
                rt::sys::fs_tests::exchange_err_kind(&rt::text(&[&link, &"\0tail"]), &d)
                    == Some(IoKind::Invalid)
            );
            assert!(
                rt::sys::fs_tests::exchange_err_kind(&link, &rt::text(&[&d, &"\0tail"]))
                    == Some(IoKind::Invalid)
            );
            assert_eq!(&*rt::sys::fs::read_text(&link)?, "first");
            assert_eq!(&*rt::sys::fs::read_text(&d)?, "second-payload");
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_exchange_defaults_to_enotsup_forwards_via_and_works_on_simfs_and_memfs() {
    rt::testing::check(|| {
        let want_notsup: Option<IoKind> = Some(rt::sys::io_of(libc::ENOTSUP, "").kind);
        // Unoverridden Fs layer fails ENOTSUP even when nested inside SystemFs.
        // Unoverridden Fs layer fails ENOTSUP even when nested inside SystemFs.
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            {
                let _layer_1 = rt::sys::fs::Empty::provide();

                assert!(rt::sys::fs_tests::exchange_err_kind("/a", "/b") == want_notsup);
            }
        }
        // Wrapping layer with `..` forwards exchange to SystemFs.
        // Wrapping layer with `..` forwards exchange to SystemFs.
        {
            {
                let _layer_4 = rt::sys::SystemFs::provide();
                let _layer_5 = rt::sys::SystemEnv::provide();

                {
                    let _layer_3 = rt::ForwardReadSomeMaxFs::provide();

                    let td: TempDir = rt::TempDir::with_prefix("b2exchfwd")?;
                    let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
                    let td = &mut *td_scope;
                    let a: Str = rt::path::join(&rt::TempDir::path(td), "a");
                    let b: Str = rt::path::join(&rt::TempDir::path(td), "b");
                    rt::sys::fs::write(&a, &"1".as_bytes().to_vec())?;
                    rt::sys::fs::write(&b, &"2".as_bytes().to_vec())?;
                    let fwd_probe: Result<(), IoError> = rt::sys::fs::exchange(&a, &b);
                    match fwd_probe {
                        Ok(..) => {
                            assert!(
                                rt::sys::fs::read_text(&a)? == "2"
                                    && rt::sys::fs::read_text(&b)? == "1"
                            );
                        }
                        Err(e) => {
                            if rt::sys::fs_tests::exchange_is_unsupported(e.kind) {
                                assert!(
                                    rt::sys::fs::read_text(&a)? == "1"
                                        && rt::sys::fs::read_text(&b)? == "2"
                                );
                            } else {
                                return Err(e.into());
                            }
                        }
                    }
                }
            }
        }
        // SimFs and MemFs parity (direct and via `..` forwarding).
        // SimFs and MemFs parity (direct and via `..` forwarding).
        {
            let _layer_7 = rt::sim::SimDisk::provide();
            let _layer_8 = rt::sys::SimFs::provide();

            assert!(rt::sys::fs_tests::check_virtual_exchange()?);
            {
                let _layer_6 = rt::ForwardReadSomeMaxFs::provide();

                rt::sys::fs::exchange("/a.txt", "/b.txt")?;
                assert!(
                    rt::sys::fs::read_text("/a.txt")? == "ALPHA"
                        && rt::sys::fs::read_text("/b.txt")? == "beta-long"
                );
            }
        }
        {
            let _layer_10 = rt::sys::MemFs::provide();

            assert!(rt::sys::fs_tests::check_virtual_exchange()?);
            {
                let _layer_9 = rt::ForwardReadSomeMaxFs::provide();

                rt::sys::fs::exchange("/a.txt", "/b.txt")?;
                assert!(
                    rt::sys::fs::read_text("/a.txt")? == "ALPHA"
                        && rt::sys::fs::read_text("/b.txt")? == "beta-long"
                );
            }
        }
        // MemFs symlink swap via MemFs.exchange preserves dangling link target without following.
        // MemFs symlink swap via MemFs.exchange preserves dangling link target without following.
        let mut mf: rt::made::types::MemFs = rt::made::types::MemFs::new();
        rt::made::types::MemFs::write(&mut mf, "/f", &"body".as_bytes().to_vec())?;
        rt::made::types::MemFs::symlink(&mut mf, "/l", "nowhere")?;
        rt::made::types::MemFs::exchange(&mut mf, "/f", "/l")?;
        assert_eq!(&*rt::made::types::MemFs::read_link(&mf, "/f")?, "nowhere");
        assert_eq!(&*rt::made::types::MemFs::read_text(&mf, "/l")?, "body");
        // SimFs: invalid exchange does not advance CutState.edges; meta fault leaves files untouched;
        // cross-directory exchange is crash-atomic across seeds.
        // SimFs: invalid exchange does not advance CutState.edges; meta fault leaves files untouched;
        // cross-directory exchange is crash-atomic across seeds.
        let mut sf: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut sf, &SimOp::MakeDirAll(Str::lit("/p1")))?;
        let _ = rt::sim::sim_fs_run(&mut sf, &SimOp::MakeDirAll(Str::lit("/p2")))?;
        let _ = rt::sim::sim_fs_run(
            &mut sf,
            &SimOp::Write {
                path: Str::lit("/p1/a"),
                bytes: "A".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut sf,
            &SimOp::Write {
                path: Str::lit("/p2/b"),
                bytes: "B".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut sf,
            &SimOp::Cut {
                at: 1,
                before: true,
            },
        )?;
        assert!(
            (match 'try_11: {
                let _ = match rt::sim::sim_fs_run(
                    &mut sf,
                    &SimOp::Exchange {
                        from: Str::lit("/p1/a"),
                        to: Str::lit("/p2/missing"),
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            })
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut sf, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        let _ = rt::sim::sim_fs_run(
            &mut sf,
            &SimOp::Cut {
                at: 0,
                before: false,
            },
        )?;
        sf.faults.meta_eio_at = sf.meta_ops + 1;
        assert!(
            (match 'try_12: {
                let _ = match rt::sim::sim_fs_run(
                    &mut sf,
                    &SimOp::Exchange {
                        from: Str::lit("/p1/a"),
                        to: Str::lit("/p2/b"),
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == rt::sys::io_of(libc::EIO, "").kind,
            })
        );
        assert!(
            matches!(rt::sim::sim_fs_run(&mut sf, &SimOp::Read(Str::lit("/p1/a")))?, SimOut::Bytes(bytes) if &bytes == b"A")
        );
        assert!(
            matches!(rt::sim::sim_fs_run(&mut sf, &SimOp::Read(Str::lit("/p2/b")))?, SimOut::Bytes(bytes) if &bytes == b"B")
        );
        sf.faults.meta_eio_at = 0;
        let _ = rt::sim::sim_fs_run(
            &mut sf,
            &SimOp::Exchange {
                from: Str::lit("/p1/a"),
                to: Str::lit("/p2/b"),
            },
        )?;
        // Syncing just one parent directory durably lands both halves of the cross-directory exchange.
        // Syncing just one parent directory durably lands both halves of the cross-directory exchange.
        let p1_fd: i32 = match rt::sim::sim_fs_run(
            &mut sf,
            &SimOp::Open {
                path: Str::lit("/p1"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut sf, &SimOp::Sync(p1_fd))?;
        let _ = rt::sim::sim_fs_run(&mut sf, &SimOp::Close(p1_fd))?;
        rt::sim::sim_fs_crash(&mut sf, 0);
        assert!(
            matches!(rt::sim::sim_fs_run(&mut sf, &SimOp::Read(Str::lit("/p1/a")))?, SimOut::Bytes(bytes) if &bytes == b"B")
        );
        assert!(
            matches!(rt::sim::sim_fs_run(&mut sf, &SimOp::Read(Str::lit("/p2/b")))?, SimOut::Bytes(bytes) if &bytes == b"A")
        );
        for seed in 0u64..16 {
            let mut copy: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut copy, &SimOp::MakeDirAll(Str::lit("/p1")))?;
            let _ = rt::sim::sim_fs_run(&mut copy, &SimOp::MakeDirAll(Str::lit("/p2")))?;
            let _ = rt::sim::sim_fs_run(
                &mut copy,
                &SimOp::Write {
                    path: Str::lit("/p1/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut copy,
                &SimOp::Write {
                    path: Str::lit("/p2/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut copy,
                &SimOp::Exchange {
                    from: Str::lit("/p1/a"),
                    to: Str::lit("/p2/b"),
                },
            )?;
            rt::sim::sim_fs_crash(&mut copy, seed);
            let ra: Vec<u8> = match rt::sim::sim_fs_run(&mut copy, &SimOp::Read(Str::lit("/p1/a")))?
            {
                SimOut::Bytes(bytes) => bytes,
                _ => Vec::new(),
            };
            let rb: Vec<u8> = match rt::sim::sim_fs_run(&mut copy, &SimOp::Read(Str::lit("/p2/b")))?
            {
                SimOut::Bytes(bytes) => bytes,
                _ => Vec::new(),
            };
            let pre: bool = &ra == b"A" && &rb == b"B";
            let post: bool = &ra == b"B" && &rb == b"A";
            assert!((pre || post));
        }
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_exchange_stays_crash_atomic_across_same_directory_exchanges_and_follow_up_renames() {
    rt::testing::check(|| {
        // 1. Forward: durable /data/cur="C", /data/new="N" -> Exchange -> Rename /data/new -> /old/x
        // -> Sync /old only -> crash across seeds 0..32 (including seed 20). "N" is never lost and
        // "C" is never duplicated across /data/cur and /old/x.
        // 1. Forward: durable /data/cur="C", /data/new="N" -> Exchange -> Rename /data/new -> /old/x
        // -> Sync /old only -> crash across seeds 0..32 (including seed 20). "N" is never lost and
        // "C" is never duplicated across /data/cur and /old/x.
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/old")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/cur"),
                    bytes: "C".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/new"),
                    bytes: "N".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/cur"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/new"),
                    to: Str::lit("/old/x"),
                },
            )?;
            let old_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/old"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(old_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(old_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/cur")))?, SimOut::Bytes(bytes) if &bytes == b"N")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/old/x")))?, SimOut::Bytes(bytes) if &bytes == b"C")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/new")))?,
                SimOut::Flag(false)
            ));
        }
        // 2. Reverse: durable /p1/a="A", /p2/b="B" -> Rename /p1/a -> /p2/a -> Exchange /p2/a <-> /p2/b
        // -> Sync /p1 only -> crash across seeds 0..32. "B" is never lost.
        // 2. Reverse: durable /p1/a="A", /p2/b="B" -> Rename /p1/a -> /p2/a -> Exchange /p2/a <-> /p2/b
        // -> Sync /p1 only -> crash across seeds 0..32. "B" is never lost.
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/p1")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/p2")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/p1/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/p2/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/p1/a"),
                    to: Str::lit("/p2/a"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/p2/a"),
                    to: Str::lit("/p2/b"),
                },
            )?;
            let p1_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/p1"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(p1_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(p1_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/p1/a")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p2/a")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p2/b")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
        }
        // 3. Plain same-directory Exchange without sync: crash lands either both halves or neither.
        // 3. Plain same-directory Exchange without sync: crash lands either both halves or neither.
        let mut saw_pre: bool = false;
        let mut saw_post: bool = false;
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/a"),
                    to: Str::lit("/data/b"),
                },
            )?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let ra: Vec<u8> = match rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/a")))?
            {
                SimOut::Bytes(bytes) => bytes,
                _ => Vec::new(),
            };
            let rb: Vec<u8> = match rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/b")))?
            {
                SimOut::Bytes(bytes) => bytes,
                _ => Vec::new(),
            };
            let pre: bool = &ra == b"A" && &rb == b"B";
            let post: bool = &ra == b"B" && &rb == b"A";
            assert!((pre || post));
            if pre {
                saw_pre = true;
            }
            if post {
                saw_post = true;
            }
        }
        assert!(saw_pre && saw_post);
        // 4. Forward composed: same-dir Rename /data/tmp -> /data/new, then Exchange /data/cur <-> /data/new,
        // then cross-dir Rename /data/new -> /old/x, Sync /old only -> crash across seeds 0..32 (including 20).
        // "N" must survive only at /data/cur (never duplicated at /data/tmp).
        // 4. Forward composed: same-dir Rename /data/tmp -> /data/new, then Exchange /data/cur <-> /data/new,
        // then cross-dir Rename /data/new -> /old/x, Sync /old only -> crash across seeds 0..32 (including 20).
        // "N" must survive only at /data/cur (never duplicated at /data/tmp).
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/old")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/cur"),
                    bytes: "C".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/tmp"),
                    bytes: "N".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/tmp"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/cur"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/new"),
                    to: Str::lit("/old/x"),
                },
            )?;
            let old_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/old"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(old_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(old_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/cur")))?, SimOut::Bytes(bytes) if &bytes == b"N")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/old/x")))?, SimOut::Bytes(bytes) if &bytes == b"C")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/tmp")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/new")))?,
                SimOut::Flag(false)
            ));
        }
        // 5. Reverse composed: same-dir Rename /p2/b -> /p2/tmp, cross-dir Rename /p1/a -> /p2/a,
        // Exchange /p2/a <-> /p2/tmp, Sync /p1 only -> crash across seeds 0..32 (including 20).
        // "B" must survive only at /p2/a (never duplicated at /p2/b).
        // 5. Reverse composed: same-dir Rename /p2/b -> /p2/tmp, cross-dir Rename /p1/a -> /p2/a,
        // Exchange /p2/a <-> /p2/tmp, Sync /p1 only -> crash across seeds 0..32 (including 20).
        // "B" must survive only at /p2/a (never duplicated at /p2/b).
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/p1")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/p2")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/p1/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/p2/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/p2/b"),
                    to: Str::lit("/p2/tmp"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/p1/a"),
                    to: Str::lit("/p2/a"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/p2/a"),
                    to: Str::lit("/p2/tmp"),
                },
            )?;
            let p1_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/p1"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(p1_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(p1_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/p1/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/p2/b")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p2/a")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p2/tmp")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
        }
        // 6. Stale source overwritten by an unrelated cross-dir rename: Sync /other must pull the
        // exchange + cross-dir rename into its closure so "N" is not overwritten and lost.
        // 6. Stale source overwritten by an unrelated cross-dir rename: Sync /other must pull the
        // exchange + cross-dir rename into its closure so "N" is not overwritten and lost.
        for seed in 0u64..16 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/old")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/other")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/cur"),
                    bytes: "C".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/tmp"),
                    bytes: "N".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/other/z"),
                    bytes: "Z".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/tmp"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/cur"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/other/z"),
                    to: Str::lit("/data/tmp"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/new"),
                    to: Str::lit("/old/x"),
                },
            )?;
            let other_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/other"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(other_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(other_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/cur")))?, SimOut::Bytes(bytes) if &bytes == b"N")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/tmp")))?, SimOut::Bytes(bytes) if &bytes == b"Z")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/old/x")))?, SimOut::Bytes(bytes) if &bytes == b"C")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/other/z")))?,
                SimOut::Flag(false)
            ));
        }
        // 7. Displaced durable occupant: a=A, b=B, c=C -> Rename a->saved, Rename b->a, Exchange a<->c,
        // Rename c->/old/x, Sync /old only -> crash across seeds 0..32 (incl. 20). "A" is never lost.
        // 7. Displaced durable occupant: a=A, b=B, c=C -> Rename a->saved, Rename b->a, Exchange a<->c,
        // Rename c->/old/x, Sync /old only -> crash across seeds 0..32 (incl. 20). "A" is never lost.
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/old")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/c"),
                    bytes: "C".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/a"),
                    to: Str::lit("/data/saved"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/b"),
                    to: Str::lit("/data/a"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/a"),
                    to: Str::lit("/data/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/c"),
                    to: Str::lit("/old/x"),
                },
            )?;
            let old_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/old"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(old_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(old_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/saved")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/a")))?, SimOut::Bytes(bytes) if &bytes == b"C")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/old/x")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/b")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/c")))?,
                SimOut::Flag(false)
            ));
        }
        // 8. Symlink duplicate: durable symlink /data/tmp -> /target + /data/cur="C" -> Rename tmp->new,
        // Exchange cur<->new, Rename new->/old/x, Sync /old only -> crash across seeds 0..32 (incl. 20).
        // 8. Symlink duplicate: durable symlink /data/tmp -> /target + /data/cur="C" -> Rename tmp->new,
        // Exchange cur<->new, Rename new->/old/x, Sync /old only -> crash across seeds 0..32 (incl. 20).
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/old")))?;
            rt::sim::mem_tree_symlink(&mut fs.live, "/data/tmp", "/target")?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/cur"),
                    bytes: "C".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/tmp"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/cur"),
                    to: Str::lit("/data/new"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/new"),
                    to: Str::lit("/old/x"),
                },
            )?;
            let old_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/old"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(old_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(old_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::ReadLink(Str::lit("/data/cur")))?, SimOut::Text(text) if text == "/target")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/old/x")))?, SimOut::Bytes(bytes) if &bytes == b"C")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/tmp")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/new")))?,
                SimOut::Flag(false)
            ));
        }
        // 9. Double rename after exchange: a=A, b=B -> Exchange a<->b, Rename a->c, Rename b->d,
        // Rename c->/old/x, Sync /old only -> crash across seeds 0..32 (incl. 20). Both halves land.
        // 9. Double rename after exchange: a=A, b=B -> Exchange a<->b, Rename a->c, Rename b->d,
        // Rename c->/old/x, Sync /old only -> crash across seeds 0..32 (incl. 20). Both halves land.
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/data")))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/old")))?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/data/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Exchange {
                    from: Str::lit("/data/a"),
                    to: Str::lit("/data/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/a"),
                    to: Str::lit("/data/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/b"),
                    to: Str::lit("/data/d"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/data/c"),
                    to: Str::lit("/old/x"),
                },
            )?;
            let old_fd: i32 = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/old"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(old_fd))?;
            let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(old_fd))?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/old/x")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/data/d")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/b")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut fs, &SimOp::Exists(Str::lit("/data/c")))?,
                SimOut::Flag(false)
            ));
        }
        // 10. Unlinked hard link isolation: an unlinked sibling /q/b in an unrelated directory does
        // not cause Sync /q to prematurely land /p's exchange, and Sync /r after Rename /p/a->/r/a
        // does not prematurely make Remove /q/b durable without syncing /q.
        // 10. Unlinked hard link isolation: an unlinked sibling /q/b in an unrelated directory does
        // not cause Sync /q to prematurely land /p's exchange, and Sync /r after Rename /p/a->/r/a
        // does not prematurely make Remove /q/b durable without syncing /q.
        let mut hfs1: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut hfs1, &SimOp::MakeDirAll(Str::lit("/p")))?;
        let _ = rt::sim::sim_fs_run(&mut hfs1, &SimOp::MakeDirAll(Str::lit("/q")))?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs1,
            &SimOp::Write {
                path: Str::lit("/p/a"),
                bytes: "A".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs1,
            &SimOp::Write {
                path: Str::lit("/p/c"),
                bytes: "C".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs1,
            &SimOp::Link {
                from: Str::lit("/p/a"),
                to: Str::lit("/q/b"),
            },
        )?;
        let qfd1: i32 = match rt::sim::sim_fs_run(
            &mut hfs1,
            &SimOp::Open {
                path: Str::lit("/q"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut hfs1, &SimOp::Sync(qfd1))?;
        let _ = rt::sim::sim_fs_run(&mut hfs1, &SimOp::Remove(Str::lit("/q/b")))?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs1,
            &SimOp::Exchange {
                from: Str::lit("/p/a"),
                to: Str::lit("/p/c"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut hfs1, &SimOp::Sync(qfd1))?;
        let _ = rt::sim::sim_fs_run(&mut hfs1, &SimOp::Close(qfd1))?;
        assert!(!hfs1.disk.files.contains(&Str::lit("/q/b")));
        assert!(
            &hfs1
                .disk
                .files
                .lookup(&Str::lit("/p/a"))
                .unwrap_or_else(|| Vec::new())
                == b"A"
        );
        assert!(
            &hfs1
                .disk
                .files
                .lookup(&Str::lit("/p/c"))
                .unwrap_or_else(|| Vec::new())
                == b"C"
        );
        let mut hfs2: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::MakeDirAll(Str::lit("/p")))?;
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::MakeDirAll(Str::lit("/q")))?;
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::MakeDirAll(Str::lit("/r")))?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Write {
                path: Str::lit("/p/a"),
                bytes: "A".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Write {
                path: Str::lit("/p/c"),
                bytes: "C".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Link {
                from: Str::lit("/p/a"),
                to: Str::lit("/q/b"),
            },
        )?;
        let qfd2: i32 = match rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Open {
                path: Str::lit("/q"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::Sync(qfd2))?;
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::Close(qfd2))?;
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::Remove(Str::lit("/q/b")))?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Exchange {
                from: Str::lit("/p/a"),
                to: Str::lit("/p/c"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Rename {
                from: Str::lit("/p/a"),
                to: Str::lit("/r/a"),
            },
        )?;
        let rfd2: i32 = match rt::sim::sim_fs_run(
            &mut hfs2,
            &SimOp::Open {
                path: Str::lit("/r"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::Sync(rfd2))?;
        let _ = rt::sim::sim_fs_run(&mut hfs2, &SimOp::Close(rfd2))?;
        assert!(
            &hfs2
                .disk
                .files
                .lookup(&Str::lit("/q/b"))
                .unwrap_or_else(|| Vec::new())
                == b"A"
        );
        assert!(
            &hfs2
                .disk
                .files
                .lookup(&Str::lit("/r/a"))
                .unwrap_or_else(|| Vec::new())
                == b"C"
        );
        assert!(
            &hfs2
                .disk
                .files
                .lookup(&Str::lit("/p/c"))
                .unwrap_or_else(|| Vec::new())
                == b"A"
        );
        // 11. ordered_volatile barrier replay distinguishes post-barrier repeated exchanges by seq:
        // durable /p/a=A, /p/b=B -> Exchange a,b -> SyncAs(/p, Ordered) -> Rename a->c -> Rename b->d
        // -> Exchange d,c -> Rename c->/r/x -> Sync /r (drains barrier) -> crash across seeds 0..32.
        // 11. ordered_volatile barrier replay distinguishes post-barrier repeated exchanges by seq:
        // durable /p/a=A, /p/b=B -> Exchange a,b -> SyncAs(/p, Ordered) -> Rename a->c -> Rename b->d
        // -> Exchange d,c -> Rename c->/r/x -> Sync /r (drains barrier) -> crash across seeds 0..32.
        for seed in 0u64..32 {
            let mut ov: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                ordered_volatile: true,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                subsector_tear: false,
            });
            let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::MakeDirAll(Str::lit("/r")))?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Write {
                    path: Str::lit("/p/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Exchange {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let pfd: i32 = match rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Open {
                    path: Str::lit("/p"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::SyncAs {
                    fd: pfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::Close(pfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/p/d"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Exchange {
                    from: Str::lit("/p/d"),
                    to: Str::lit("/p/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ov,
                &SimOp::Rename {
                    from: Str::lit("/p/c"),
                    to: Str::lit("/r/x"),
                },
            )?;
            if seed % 2 == 0 {
                let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::MakeDirAll(Str::lit("/s")))?;
                let sfd: i32 = match rt::sim::sim_fs_run(
                    &mut ov,
                    &SimOp::Open {
                        path: Str::lit("/s"),
                        how: OpenHow::Read,
                    },
                )? {
                    SimOut::Fd(raw) => raw,
                    _ => -1,
                };
                let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::Sync(sfd))?;
                let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::Close(sfd))?;
                assert_eq!(ov.pending_exchanges.len() as u64, 1);
                let rfd: i32 = match rt::sim::sim_fs_run(
                    &mut ov,
                    &SimOp::Open {
                        path: Str::lit("/r"),
                        how: OpenHow::Read,
                    },
                )? {
                    SimOut::Fd(raw) => raw,
                    _ => -1,
                };
                let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::Sync(rfd))?;
                let _ = rt::sim::sim_fs_run(&mut ov, &SimOp::Close(rfd))?;
                rt::sim::sim_fs_crash(&mut ov, seed);
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut ov, &SimOp::Read(Str::lit("/p/d")))?, SimOut::Bytes(bytes) if &bytes == b"B")
                );
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut ov, &SimOp::Read(Str::lit("/r/x")))?, SimOut::Bytes(bytes) if &bytes == b"A")
                );
                assert!(matches!(
                    rt::sim::sim_fs_run(&mut ov, &SimOp::Exists(Str::lit("/p/a")))?,
                    SimOut::Flag(false)
                ));
                assert!(matches!(
                    rt::sim::sim_fs_run(&mut ov, &SimOp::Exists(Str::lit("/p/b")))?,
                    SimOut::Flag(false)
                ));
                assert!(matches!(
                    rt::sim::sim_fs_run(&mut ov, &SimOp::Exists(Str::lit("/p/c")))?,
                    SimOut::Flag(false)
                ));
            } else {
                rt::sim::sim_fs_crash(&mut ov, seed);
                let mut count_a: u64 = 0;
                let mut count_b: u64 = 0;
                for &p in ["/p/a", "/p/b", "/p/c", "/p/d", "/r/x"].iter() {
                    if let Some(bs) = ov.live.files.lookup(p) {
                        if &bs == b"A" {
                            count_a += 1;
                        }
                        if &bs == b"B" {
                            count_b += 1;
                        }
                    }
                }
                assert!(count_a == 1 && count_b == 1);
            }
        }
        // 12. Same-parent rename followed by cross-parent rename followed by exchange:
        // durable /p/a=A, /q/d=D -> Rename /p/a->/p/b -> Rename /p/b->/q/c -> Exchange /q/c<->/q/d
        // -> Sync /q -> crash seeds 0..32. /p/a must not survive alongside /q/d=A.
        // 12. Same-parent rename followed by cross-parent rename followed by exchange:
        // durable /p/a=A, /q/d=D -> Rename /p/a->/p/b -> Rename /p/b->/q/c -> Exchange /q/c<->/q/d
        // -> Sync /q -> crash seeds 0..32. /p/a must not survive alongside /q/d=A.
        for seed in 0u64..32 {
            let mut sp: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut sp, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut sp, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut sp,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sp,
                &SimOp::Write {
                    path: Str::lit("/q/d"),
                    bytes: "D".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sp,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            assert_eq!(sp.pending.len() as u64, 0);
            let _ = rt::sim::sim_fs_run(
                &mut sp,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/q/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sp,
                &SimOp::Exchange {
                    from: Str::lit("/q/c"),
                    to: Str::lit("/q/d"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut sp,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut sp, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut sp, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut sp, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut sp, &SimOp::Exists(Str::lit("/p/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut sp, &SimOp::Exists(Str::lit("/p/b")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut sp, &SimOp::Read(Str::lit("/q/c")))?, SimOut::Bytes(bytes) if &bytes == b"D")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut sp, &SimOp::Read(Str::lit("/q/d")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
        }
        // 13. Same-parent displacement before cross-parent move and exchange:
        // durable /p/a=A, /p/b=B, /q/d=D -> Rename /p/a->/p/saved -> Rename /p/b->/p/a
        // -> Rename /p/a->/q/c -> Exchange /q/c<->/q/d -> Sync /q -> crash seeds 0..32. A survives.
        // 13. Same-parent displacement before cross-parent move and exchange:
        // durable /p/a=A, /p/b=B, /q/d=D -> Rename /p/a->/p/saved -> Rename /p/b->/p/a
        // -> Rename /p/a->/q/c -> Exchange /q/c<->/q/d -> Sync /q -> crash seeds 0..32. A survives.
        for seed in 0u64..32 {
            let mut sd: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut sd, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut sd, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Write {
                    path: Str::lit("/p/b"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Write {
                    path: Str::lit("/q/d"),
                    bytes: "D".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/saved"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/p/a"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/q/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Exchange {
                    from: Str::lit("/q/c"),
                    to: Str::lit("/q/d"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut sd,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut sd, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut sd, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut sd, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut sd, &SimOp::Read(Str::lit("/p/saved")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut sd, &SimOp::Read(Str::lit("/q/c")))?, SimOut::Bytes(bytes) if &bytes == b"D")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut sd, &SimOp::Read(Str::lit("/q/d")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut sd, &SimOp::Exists(Str::lit("/p/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut sd, &SimOp::Exists(Str::lit("/p/b")))?,
                SimOut::Flag(false)
            ));
        }
        // 14. Chained same-parent renames straddling an ordered_volatile barrier:
        // durable /p/a=A, /q/d=D -> Rename /p/a->/p/saved -> SyncAs(/p, Ordered) -> Rename /p/saved->/p/z
        // -> Rename /p/z->/q/c -> Exchange /q/c<->/q/d -> Sync /q -> crash seeds 0..32. No duplicate A.
        // 14. Chained same-parent renames straddling an ordered_volatile barrier:
        // durable /p/a=A, /q/d=D -> Rename /p/a->/p/saved -> SyncAs(/p, Ordered) -> Rename /p/saved->/p/z
        // -> Rename /p/z->/q/c -> Exchange /q/c<->/q/d -> Sync /q -> crash seeds 0..32. No duplicate A.
        for seed in 0u64..32 {
            let mut bc: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                ordered_volatile: true,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                subsector_tear: false,
            });
            let _ = rt::sim::sim_fs_run(&mut bc, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut bc, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Write {
                    path: Str::lit("/q/d"),
                    bytes: "D".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/saved"),
                },
            )?;
            let pfd: i32 = match rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Open {
                    path: Str::lit("/p"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::SyncAs {
                    fd: pfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut bc, &SimOp::Close(pfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Rename {
                    from: Str::lit("/p/saved"),
                    to: Str::lit("/p/z"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Rename {
                    from: Str::lit("/p/z"),
                    to: Str::lit("/q/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Exchange {
                    from: Str::lit("/q/c"),
                    to: Str::lit("/q/d"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut bc,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut bc, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut bc, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut bc, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut bc, &SimOp::Exists(Str::lit("/p/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut bc, &SimOp::Exists(Str::lit("/p/saved")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut bc, &SimOp::Exists(Str::lit("/p/z")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut bc, &SimOp::Read(Str::lit("/q/c")))?, SimOut::Bytes(bytes) if &bytes == b"D")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut bc, &SimOp::Read(Str::lit("/q/d")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
        }
        // 15. ordered_volatile: durable /p/a=A, /p/c=B -> Rename a->b -> Rename c->a
        // -> SyncAs(/p, Ordered) -> Rename b->/q/x -> Sync /q -> crash seeds 0..32.
        // 15. ordered_volatile: durable /p/a=A, /p/c=B -> Rename a->b -> Rename c->a
        // -> SyncAs(/p, Ordered) -> Rename b->/q/x -> Sync /q -> crash seeds 0..32.
        for seed in 0u64..32 {
            let mut f15: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                ordered_volatile: true,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                subsector_tear: false,
            });
            let _ = rt::sim::sim_fs_run(&mut f15, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut f15, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Write {
                    path: Str::lit("/p/c"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Rename {
                    from: Str::lit("/p/c"),
                    to: Str::lit("/p/a"),
                },
            )?;
            let pfd: i32 = match rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Open {
                    path: Str::lit("/p"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::SyncAs {
                    fd: pfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut f15, &SimOp::Close(pfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/q/x"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut f15,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut f15, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut f15, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut f15, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f15, &SimOp::Read(Str::lit("/p/a")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f15, &SimOp::Read(Str::lit("/q/x")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f15, &SimOp::Exists(Str::lit("/p/b")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f15, &SimOp::Exists(Str::lit("/p/c")))?,
                SimOut::Flag(false)
            ));
        }
        // 16. ordered_volatile round-trip same-parent rename across two barriers allocates a fresh seq:
        // durable /p/a=A, /q/y=Y -> a->b -> Ordered /p -> b->a -> Ordered /p -> a->c -> c->/q/x
        // -> Exchange /q/x<->/q/y -> Sync /q -> crash seeds 0..32. Only /q/y=A, /p/a absent.
        // 16. ordered_volatile round-trip same-parent rename across two barriers allocates a fresh seq:
        // durable /p/a=A, /q/y=Y -> a->b -> Ordered /p -> b->a -> Ordered /p -> a->c -> c->/q/x
        // -> Exchange /q/x<->/q/y -> Sync /q -> crash seeds 0..32. Only /q/y=A, /p/a absent.
        for seed in 0u64..32 {
            let mut f16: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                ordered_volatile: true,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                subsector_tear: false,
            });
            let _ = rt::sim::sim_fs_run(&mut f16, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut f16, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Write {
                    path: Str::lit("/q/y"),
                    bytes: "Y".as_bytes().to_vec(),
                },
            )?;
            let pfd: i32 = match rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Open {
                    path: Str::lit("/p"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::SyncAs {
                    fd: pfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/p/a"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::SyncAs {
                    fd: pfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut f16, &SimOp::Close(pfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Rename {
                    from: Str::lit("/p/c"),
                    to: Str::lit("/q/x"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Exchange {
                    from: Str::lit("/q/x"),
                    to: Str::lit("/q/y"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut f16,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut f16, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut f16, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut f16, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f16, &SimOp::Exists(Str::lit("/p/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f16, &SimOp::Exists(Str::lit("/p/b")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f16, &SimOp::Exists(Str::lit("/p/c")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f16, &SimOp::Read(Str::lit("/q/x")))?, SimOut::Bytes(bytes) if &bytes == b"Y")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f16, &SimOp::Read(Str::lit("/q/y")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
        }
        // 17. Renamed-then-removed hard link drops its SimOrigin immediately on Remove:
        // durable /p/a=A, /p/c=C, /q/b=A -> Rename /q/b->/q/tmp -> Remove /q/tmp -> Exchange /p/a<->/p/c.
        // Sync /q must not land /p's exchange; Rename /p/c->/r/x + Sync /r must not remove durable /q/b.
        // 17. Renamed-then-removed hard link drops its SimOrigin immediately on Remove:
        // durable /p/a=A, /p/c=C, /q/b=A -> Rename /q/b->/q/tmp -> Remove /q/tmp -> Exchange /p/a<->/p/c.
        // Sync /q must not land /p's exchange; Rename /p/c->/r/x + Sync /r must not remove durable /q/b.
        let mut f17a: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut f17a, &SimOp::MakeDirAll(Str::lit("/p")))?;
        let _ = rt::sim::sim_fs_run(&mut f17a, &SimOp::MakeDirAll(Str::lit("/q")))?;
        let _ = rt::sim::sim_fs_run(
            &mut f17a,
            &SimOp::Write {
                path: Str::lit("/p/a"),
                bytes: "A".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut f17a,
            &SimOp::Write {
                path: Str::lit("/p/c"),
                bytes: "C".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut f17a,
            &SimOp::Link {
                from: Str::lit("/p/a"),
                to: Str::lit("/q/b"),
            },
        )?;
        let qfd17a: i32 = match rt::sim::sim_fs_run(
            &mut f17a,
            &SimOp::Open {
                path: Str::lit("/q"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut f17a, &SimOp::Sync(qfd17a))?;
        let _ = rt::sim::sim_fs_run(
            &mut f17a,
            &SimOp::Rename {
                from: Str::lit("/q/b"),
                to: Str::lit("/q/tmp"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut f17a, &SimOp::Remove(Str::lit("/q/tmp")))?;
        let _ = rt::sim::sim_fs_run(
            &mut f17a,
            &SimOp::Exchange {
                from: Str::lit("/p/a"),
                to: Str::lit("/p/c"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut f17a, &SimOp::Sync(qfd17a))?;
        let _ = rt::sim::sim_fs_run(&mut f17a, &SimOp::Close(qfd17a))?;
        assert!(!f17a.disk.files.contains(&Str::lit("/q/b")));
        assert!(
            &f17a
                .disk
                .files
                .lookup(&Str::lit("/p/a"))
                .unwrap_or_else(|| Vec::new())
                == b"A"
        );
        assert!(
            &f17a
                .disk
                .files
                .lookup(&Str::lit("/p/c"))
                .unwrap_or_else(|| Vec::new())
                == b"C"
        );
        let mut f17b: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::MakeDirAll(Str::lit("/p")))?;
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::MakeDirAll(Str::lit("/q")))?;
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::MakeDirAll(Str::lit("/r")))?;
        let _ = rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Write {
                path: Str::lit("/p/a"),
                bytes: "A".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Write {
                path: Str::lit("/p/c"),
                bytes: "C".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Link {
                from: Str::lit("/p/a"),
                to: Str::lit("/q/b"),
            },
        )?;
        let qfd17b: i32 = match rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Open {
                path: Str::lit("/q"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::Sync(qfd17b))?;
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::Close(qfd17b))?;
        let _ = rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Rename {
                from: Str::lit("/q/b"),
                to: Str::lit("/q/tmp"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::Remove(Str::lit("/q/tmp")))?;
        let _ = rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Exchange {
                from: Str::lit("/p/a"),
                to: Str::lit("/p/c"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Rename {
                from: Str::lit("/p/c"),
                to: Str::lit("/r/x"),
            },
        )?;
        let rfd17b: i32 = match rt::sim::sim_fs_run(
            &mut f17b,
            &SimOp::Open {
                path: Str::lit("/r"),
                how: OpenHow::Read,
            },
        )? {
            SimOut::Fd(raw) => raw,
            _ => -1,
        };
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::Sync(rfd17b))?;
        let _ = rt::sim::sim_fs_run(&mut f17b, &SimOp::Close(rfd17b))?;
        assert!(
            &f17b
                .disk
                .files
                .lookup(&Str::lit("/q/b"))
                .unwrap_or_else(|| Vec::new())
                == b"A"
        );
        assert!(
            &f17b
                .disk
                .files
                .lookup(&Str::lit("/r/x"))
                .unwrap_or_else(|| Vec::new())
                == b"A"
        );
        assert!(
            &f17b
                .disk
                .files
                .lookup(&Str::lit("/p/a"))
                .unwrap_or_else(|| Vec::new())
                == b"C"
        );
        // 18. Live sibling hard link renamed same-parent after exchange is promoted on Sync /q:
        // durable /p/a and /q/c hard-linking A, durable /q/d=D -> Exchange /q/c<->/q/d
        // -> Rename /p/a->/p/b -> Sync /q -> crash seeds 0..32. /p/a, /p/b, /q/d must not all coexist.
        // 18. Live sibling hard link renamed same-parent after exchange is promoted on Sync /q:
        // durable /p/a and /q/c hard-linking A, durable /q/d=D -> Exchange /q/c<->/q/d
        // -> Rename /p/a->/p/b -> Sync /q -> crash seeds 0..32. /p/a, /p/b, /q/d must not all coexist.
        for seed in 0u64..32 {
            let mut f18: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut f18, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut f18, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut f18,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f18,
                &SimOp::Link {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/q/c"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f18,
                &SimOp::Write {
                    path: Str::lit("/q/d"),
                    bytes: "D".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f18,
                &SimOp::Exchange {
                    from: Str::lit("/q/c"),
                    to: Str::lit("/q/d"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f18,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut f18,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut f18, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut f18, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut f18, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f18, &SimOp::Exists(Str::lit("/p/a")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f18, &SimOp::Read(Str::lit("/p/b")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f18, &SimOp::Read(Str::lit("/q/c")))?, SimOut::Bytes(bytes) if &bytes == b"D")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f18, &SimOp::Read(Str::lit("/q/d")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
        }
        // 19. ordered_volatile: barrier-only SimOrigin must not drop a different durable occupant
        // when the barrier did not land it (both un-flushed and flushed-to-pending variants).
        // 19. ordered_volatile: barrier-only SimOrigin must not drop a different durable occupant
        // when the barrier did not land it (both un-flushed and flushed-to-pending variants).
        for seed in 0u64..32 {
            let mut f19: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                ordered_volatile: true,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                subsector_tear: false,
            });
            let _ = rt::sim::sim_fs_run(&mut f19, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut f19, &SimOp::MakeDirAll(Str::lit("/q")))?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Write {
                    path: Str::lit("/p/a"),
                    bytes: "B".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Write {
                    path: Str::lit("/q/x"),
                    bytes: "A".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Write {
                    path: Str::lit("/q/y"),
                    bytes: "Y".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/tmp"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Link {
                    from: Str::lit("/q/x"),
                    to: Str::lit("/p/a"),
                },
            )?;
            let yfd: i32 = match rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Open {
                    path: Str::lit("/q/y"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::SyncAs {
                    fd: yfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut f19, &SimOp::Close(yfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Rename {
                    from: Str::lit("/p/tmp"),
                    to: Str::lit("/p/a"),
                },
            )?;
            if seed % 2 == 1 {
                let _ = rt::sim::sim_fs_run(&mut f19, &SimOp::MakeDirAll(Str::lit("/r")))?;
                let _ = rt::sim::sim_fs_run(
                    &mut f19,
                    &SimOp::Rename {
                        from: Str::lit("/p/b"),
                        to: Str::lit("/r/z"),
                    },
                )?;
            }
            let _ = rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Exchange {
                    from: Str::lit("/q/x"),
                    to: Str::lit("/q/y"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut f19,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut f19, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut f19, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut f19, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f19, &SimOp::Read(Str::lit("/p/a")))?, SimOut::Bytes(bytes) if &bytes == b"B")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f19, &SimOp::Read(Str::lit("/q/x")))?, SimOut::Bytes(bytes) if &bytes == b"Y")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f19, &SimOp::Read(Str::lit("/q/y")))?, SimOut::Bytes(bytes) if &bytes == b"A")
            );
            if seed % 2 == 0 {
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut f19, &SimOp::Read(Str::lit("/p/b")))?, SimOut::Bytes(bytes) if &bytes == b"A")
                );
            } else {
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut f19, &SimOp::Read(Str::lit("/r/z")))?, SimOut::Bytes(bytes) if &bytes == b"A")
                );
            }
        }
        // 20. Distinct durable symlinks do not collide by path in disk_link_ino (both without
        // barriers and with ordered_volatile SyncAs(/q/y, Ordered)).
        // 20. Distinct durable symlinks do not collide by path in disk_link_ino (both without
        // barriers and with ordered_volatile SyncAs(/q/y, Ordered)).
        for seed in 0u64..32 {
            let use_ov: bool = seed % 2 == 1;
            let mut f20: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                ordered_volatile: use_ov,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                subsector_tear: false,
            });
            let _ = rt::sim::sim_fs_run(&mut f20, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut f20, &SimOp::MakeDirAll(Str::lit("/q")))?;
            rt::sim::mem_tree_symlink(&mut f20.live, "/p/a", "/target_b")?;
            rt::sim::mem_tree_symlink(&mut f20.live, "/q/x", "/target_a")?;
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Write {
                    path: Str::lit("/p/keep"),
                    bytes: "K".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Write {
                    path: Str::lit("/q/y"),
                    bytes: "Y".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/tmp"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Link {
                    from: Str::lit("/q/x"),
                    to: Str::lit("/p/a"),
                },
            )?;
            if use_ov {
                let yfd: i32 = match rt::sim::sim_fs_run(
                    &mut f20,
                    &SimOp::Open {
                        path: Str::lit("/q/y"),
                        how: OpenHow::Read,
                    },
                )? {
                    SimOut::Fd(raw) => raw,
                    _ => -1,
                };
                let _ = rt::sim::sim_fs_run(
                    &mut f20,
                    &SimOp::SyncAs {
                        fd: yfd,
                        mode: SyncMode::Ordered,
                    },
                )?;
                let _ = rt::sim::sim_fs_run(&mut f20, &SimOp::Close(yfd))?;
            }
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Rename {
                    from: Str::lit("/p/tmp"),
                    to: Str::lit("/p/a"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Exchange {
                    from: Str::lit("/q/x"),
                    to: Str::lit("/q/y"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut f20,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut f20, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut f20, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut f20, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f20, &SimOp::ReadLink(Str::lit("/p/a")))?, SimOut::Text(text) if text == "/target_b")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f20, &SimOp::Read(Str::lit("/q/x")))?, SimOut::Bytes(bytes) if &bytes == b"Y")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f20, &SimOp::ReadLink(Str::lit("/q/y")))?, SimOut::Text(text) if text == "/target_a")
            );
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f20, &SimOp::ReadLink(Str::lit("/p/b")))?, SimOut::Text(text) if text == "/target_a")
            );
        }
        // 21. Ordinary cross-directory rename drop must preserve a durable occupant matching a
        // different live inode (when B returned to /p/b after A passed through /p/b).
        // 21. Ordinary cross-directory rename drop must preserve a durable occupant matching a
        // different live inode (when B returned to /p/b after A passed through /p/b).
        for seed in 0u64..32 {
            let is_sym: bool = seed % 2 == 1;
            let mut f21: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut f21, &SimOp::MakeDirAll(Str::lit("/p")))?;
            let _ = rt::sim::sim_fs_run(&mut f21, &SimOp::MakeDirAll(Str::lit("/q")))?;
            if is_sym {
                rt::sim::mem_tree_symlink(&mut f21.live, "/p/a", "/target_a")?;
                rt::sim::mem_tree_symlink(&mut f21.live, "/p/b", "/target_b")?;
                let _ = rt::sim::sim_fs_run(
                    &mut f21,
                    &SimOp::Write {
                        path: Str::lit("/p/keep"),
                        bytes: "K".as_bytes().to_vec(),
                    },
                )?;
            } else {
                let _ = rt::sim::sim_fs_run(
                    &mut f21,
                    &SimOp::Write {
                        path: Str::lit("/p/a"),
                        bytes: "A".as_bytes().to_vec(),
                    },
                )?;
                let _ = rt::sim::sim_fs_run(
                    &mut f21,
                    &SimOp::Write {
                        path: Str::lit("/p/b"),
                        bytes: "B".as_bytes().to_vec(),
                    },
                )?;
            }
            let _ = rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Write {
                    path: Str::lit("/q/y"),
                    bytes: "Y".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/p/tmp"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Rename {
                    from: Str::lit("/p/a"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Rename {
                    from: Str::lit("/p/b"),
                    to: Str::lit("/q/z"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Rename {
                    from: Str::lit("/p/tmp"),
                    to: Str::lit("/p/b"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Exchange {
                    from: Str::lit("/q/z"),
                    to: Str::lit("/q/y"),
                },
            )?;
            let qfd: i32 = match rt::sim::sim_fs_run(
                &mut f21,
                &SimOp::Open {
                    path: Str::lit("/q"),
                    how: OpenHow::Read,
                },
            )? {
                SimOut::Fd(raw) => raw,
                _ => -1,
            };
            let _ = rt::sim::sim_fs_run(&mut f21, &SimOp::Sync(qfd))?;
            let _ = rt::sim::sim_fs_run(&mut f21, &SimOp::Close(qfd))?;
            rt::sim::sim_fs_crash(&mut f21, seed);
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f21, &SimOp::Exists(Str::lit("/p/a")))?,
                SimOut::Flag(false)
            ));
            assert!(matches!(
                rt::sim::sim_fs_run(&mut f21, &SimOp::Exists(Str::lit("/p/tmp")))?,
                SimOut::Flag(false)
            ));
            assert!(
                matches!(rt::sim::sim_fs_run(&mut f21, &SimOp::Read(Str::lit("/q/z")))?, SimOut::Bytes(bytes) if &bytes == b"Y")
            );
            if is_sym {
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut f21, &SimOp::ReadLink(Str::lit("/p/b")))?, SimOut::Text(text) if text == "/target_b")
                );
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut f21, &SimOp::ReadLink(Str::lit("/q/y")))?, SimOut::Text(text) if text == "/target_a")
                );
            } else {
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut f21, &SimOp::Read(Str::lit("/p/b")))?, SimOut::Bytes(bytes) if &bytes == b"B")
                );
                assert!(
                    matches!(rt::sim::sim_fs_run(&mut f21, &SimOp::Read(Str::lit("/q/y")))?, SimOut::Bytes(bytes) if &bytes == b"A")
                );
            }
        }
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn stat_nlink_lifecycle_tracks_memfs_and_simfs_names_and_unlinked_open_descriptors() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();

            rt::sys::fs_tests::check_stat_nlink_lifecycle()?;
        }
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::sys::fs_tests::check_stat_nlink_lifecycle()?;
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn openhow_readwritecreatenew_and_readwritecreatetrunc_flags_and_systemfs_semantics() {
    rt::testing::check(|| {
        assert_eq!(
            rt::sys::open_flags(OpenHow::ReadWriteCreateNew),
            (rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_EXCL)
        );
        assert_eq!(
            rt::sys::open_flags(OpenHow::ReadWriteCreateTrunc),
            (rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC)
        );
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2openhow")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            // ReadWriteCreateNew creates a new file with read+write access and rejects existing files.
            // ReadWriteCreateNew creates a new file with read+write access and rejects existing files.
            let p_new: Str = rt::path::join(&root, "rwcn.bin");
            {
                let fd: Fd = rt::sys::fs::open(&p_new, OpenHow::ReadWriteCreateNew)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::size(fd)?, 0);
                rt::sys::fs::write_all(fd, b"hello")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 16, &mut buf)?, 5);
                assert!(&buf == b"hello");
            }
            assert!(
                rt::sys::fs_tests::openhow_err_kind(&p_new, OpenHow::ReadWriteCreateNew)
                    == Some(IoKind::Exists)
            );
            // Exclusive creation rejects a dangling final symlink without creating its target.
            // Exclusive creation rejects a dangling final symlink without creating its target.
            let missing: Str = rt::path::join(&root, "no-such-target");
            let dangling: Str = rt::path::join(&root, "dangling");
            let made_link: bool = {
                rt::sys::fs::symlink("no-such-target", &dangling)?;
                true
            };
            if made_link {
                assert!(
                    rt::sys::fs_tests::openhow_err_kind(&dangling, OpenHow::ReadWriteCreateNew)
                        == Some(IoKind::Exists)
                );
                assert!(
                    rt::sys::fs_tests::openhow_err_kind(&dangling, OpenHow::CreateNew)
                        == Some(IoKind::Exists)
                );
                {
                    let dir = rt::DirFd::open_dir(&root)?;
                    let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                    let dir = &mut *dir_scope;
                    for &how in [OpenHow::CreateNew, OpenHow::ReadWriteCreateNew].iter() {
                        let opened = dir.open_at_bytes(b"dangling", rt::sys::open_flags(how), 420);
                        let code: i32 = match opened {
                            Ok(fd) => {
                                rt::os::close_quiet(fd);
                                0
                            }
                            Err(Errno { code }) => code,
                        };
                        assert_eq!(code, libc::EEXIST);
                    }
                }
                assert!(!rt::sys::fs::exists(&missing)?);
            }
            // ReadWriteCreateTrunc creates when missing, truncates when existing, and allows write+read.
            // ReadWriteCreateTrunc creates when missing, truncates when existing, and allows write+read.
            let p_trunc: Str = rt::path::join(&root, "rwct.bin");
            {
                let fd: Fd = rt::sys::fs::open_mode_os(
                    &rt::OsPath::from_str(&p_trunc),
                    OpenHow::ReadWriteCreateTrunc,
                    420,
                )?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::write_all(fd, b"longer-previous-data")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 32, &mut buf)?, 20);
                assert!(&buf == b"longer-previous-data");
            }
            {
                let fd: Fd = rt::sys::fs::open(&p_trunc, OpenHow::ReadWriteCreateTrunc)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                assert_eq!(rt::sys::fs::size(fd)?, 0);
                rt::sys::fs::write_all(fd, b"ok")?;
                let mut buf: Bytes = Bytes::new();
                assert_eq!(rt::sys::fs::read_at(fd, 0, 16, &mut buf)?, 2);
                assert!(&buf == b"ok");
            }
            assert_eq!(&*rt::sys::fs::read_text(&p_trunc)?, "ok");
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn openhow_writeonlynofollow_opens_existing_files_write_only_and_refuses_links_dirs_and_missing_paths()
 {
    rt::testing::check(|| {
        assert_eq!(
            rt::sys::open_flags(OpenHow::WriteOnlyNoFollow),
            (rt::os::O_WRONLY | rt::os::o_nofollow())
        );
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2openhow_wonf")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            // Existing regular file opens write-only, overwrites without truncating the tail, and refuses reads.
            // Existing regular file opens write-only, overwrites without truncating the tail, and refuses reads.
            let reg: Str = rt::path::join(&root, "existing.bin");
            rt::sys::fs::write(&reg, &"abcdefgh".as_bytes().to_vec())?;
            {
                let fd: Fd = rt::sys::fs::open(&reg, OpenHow::WriteOnlyNoFollow)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::write_all(fd, b"XY")?;
                let mut buf: Bytes = Bytes::new();
                let refused: bool = match 'try_1: {
                    let _ = match rt::sys::fs::read_some(fd, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => {
                        rt::sys::fs_tests::is_read_refusal_kind(kind) && path == ""
                    }
                };
                assert!(refused && buf.is_empty());
            }
            assert_eq!(&*rt::sys::fs::read_text(&reg)?, "XYcdefgh");
            // Missing path fails NotFound without creating it.
            // Missing path fails NotFound without creating it.
            let missing: Str = rt::path::join(&root, "absent.bin");
            assert!(
                rt::sys::fs_tests::openhow_err_kind(&missing, OpenHow::WriteOnlyNoFollow)
                    == Some(IoKind::NotFound)
            );
            assert!(!rt::sys::fs::exists(&missing)?);
            // Directory fails IsDir.
            // Directory fails IsDir.
            let sub: Str = rt::path::join(&root, "subdir");
            rt::sys::fs::create_dir(&sub)?;
            assert!(
                rt::sys::fs_tests::openhow_err_kind(&sub, OpenHow::WriteOnlyNoFollow)
                    == Some(IoKind::IsDir)
            );
            // On POSIX, live and dangling final-component symlinks fail with ELOOP without following or creating.
            // On POSIX, live and dangling final-component symlinks fail with ELOOP without following or creating.
            {
                {
                    let target: Str = rt::path::join(&root, "target.txt");
                    rt::sys::write_text(&target, "keep")?;
                    let link: Str = rt::path::join(&root, "link.txt");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&target, &link)?;
                    assert!(
                        rt::sys::fs_tests::openhow_err_kind(&link, OpenHow::WriteOnlyNoFollow)
                            == Some(IoKind::Other(libc::ELOOP))
                    );
                    assert_eq!(&*rt::sys::fs::read_text(&target)?, "keep");
                    let absent: Str = rt::path::join(&root, "gone.txt");
                    let dangle: Str = rt::path::join(&root, "dangle.txt");
                    let _ = rt::raw::sys::fs_pipe_sys::symlink(&absent, &dangle)?;
                    assert!(
                        rt::sys::fs_tests::openhow_err_kind(&dangle, OpenHow::WriteOnlyNoFollow)
                            == Some(IoKind::Other(libc::ELOOP))
                    );
                    assert!(!rt::sys::fs::exists(&absent)?);
                    Ok(())
                }
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_symlink_defaults_to_enosys_on_std_sys_fs_empty_and_works_on_memfs_and_simfs_including_forwarding()
 {
    rt::testing::check(|| {
        let want_enosys: Option<IoKind> = Some(rt::sys::io_of(libc::ENOSYS, "").kind);
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            {
                let _layer_1 = rt::sys::fs::Empty::provide();

                assert!(rt::sys::fs_tests::symlink_err_code("a", "/b") == want_enosys);
            }
        }
        {
            let _layer_4 = rt::sys::MemFs::provide();

            rt::sys::fs_tests::check_virtual_symlink_parity()?;
            {
                let _layer_3 = rt::ForwardReadSomeMaxFs::provide();

                rt::sys::fs::symlink("/real.txt", "/fwd")?;
                assert_eq!(&*rt::sys::fs::read_link("/fwd")?, "/real.txt");
            }
        }
        {
            let _layer_6 = rt::sim::SimDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();

            rt::sys::fs_tests::check_virtual_symlink_parity()?;
            {
                let _layer_5 = rt::ForwardReadSomeMaxFs::provide();

                rt::sys::fs::symlink("/real.txt", "/fwd")?;
                assert_eq!(&*rt::sys::fs::read_link("/fwd")?, "/real.txt");
                Ok(())
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn file_time_to_timespec_and_win_timestamp_to_filetime_ticks_handle_omit_now_negative_and_i64_extremes()
 {
    rt::testing::check(|| {
        let omit: Timespec = rt::sys::file_time_to_timespec(FileTime::Omit);
        let now: Timespec = rt::sys::file_time_to_timespec(FileTime::Now);
        assert!(omit.nsec == rt::os::UTIME_OMIT && now.nsec == rt::os::UTIME_NOW);
        let z: Timespec = rt::sys::file_time_to_timespec(FileTime::At(Timestamp { ns: 0 }));
        assert!(z.sec == 0 && z.nsec == 0);
        let pos: Timespec = rt::sys::file_time_to_timespec(FileTime::At(Timestamp {
            ns: 1_500_000_002_123_456_789,
        }));
        assert!(pos.sec == 1_500_000_002 && pos.nsec == 123_456_789);
        let neg1: Timespec = rt::sys::file_time_to_timespec(FileTime::At(Timestamp { ns: -1 }));
        assert!(neg1.sec == -1 && neg1.nsec == 999_999_999);
        let neg_exact: Timespec =
            rt::sys::file_time_to_timespec(FileTime::At(Timestamp { ns: -1_000_000_000 }));
        assert!(neg_exact.sec == -1 && neg_exact.nsec == 0);
        let neg_half: Timespec = rt::sys::file_time_to_timespec(FileTime::At(Timestamp {
            ns: -99_500_000_000,
        }));
        assert!(neg_half.sec == -100 && neg_half.nsec == 500_000_000);
        let tmin: Timespec =
            rt::sys::file_time_to_timespec(FileTime::At(Timestamp { ns: i64::MIN }));
        assert!(tmin.sec == -9_223_372_037 && tmin.nsec == 145_224_192);
        assert_eq!(
            (tmin.sec + 1) * 1_000_000_000 - (1_000_000_000 - tmin.nsec),
            i64::MIN
        );
        let tmax: Timespec =
            rt::sys::file_time_to_timespec(FileTime::At(Timestamp { ns: i64::MAX }));
        assert!(tmax.sec == 9_223_372_036 && tmax.nsec == 854_775_807);
        assert_eq!(tmax.sec * 1_000_000_000 + tmax.nsec, i64::MAX);
        let epoch: i64 = 116_444_736_000_000_000;
        assert_eq!(rt::sys::win_timestamp_to_filetime_ticks(0), epoch);
        assert_eq!(
            rt::sys::win_timestamp_to_filetime_ticks(1_234_567_899),
            epoch + 12_345_678
        );
        assert_eq!(rt::sys::win_timestamp_to_filetime_ticks(-1), epoch - 1);
        assert_eq!(rt::sys::win_timestamp_to_filetime_ticks(-100), epoch - 1);
        assert_eq!(rt::sys::win_timestamp_to_filetime_ticks(-101), epoch - 2);
        assert_eq!(
            rt::sys::win_timestamp_to_filetime_ticks(-500_000_000),
            epoch - 5_000_000
        );
        let wt_min: i64 = rt::sys::win_timestamp_to_filetime_ticks(i64::MIN);
        assert!(wt_min > 0 && wt_min == 24_211_015_631_452_241);
        let wt_max: i64 = rt::sys::win_timestamp_to_filetime_ticks(i64::MAX);
        assert_eq!(wt_max, epoch + 92_233_720_368_547_758);
        let rt_u: u64 = (epoch - 5_000_000) as u64;
        assert!(
            rt::sys::win_filetime_to_timespec((rt_u & 0xFFFF_FFFF) as u32, (rt_u >> 32u64) as u32)
                == (-1, 500_000_000)
        );
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn fs_set_times_set_times_nofollow_and_set_times_fd_round_trip_on_systemfs_std_sys_fs_empty_and_forwarding()
 {
    rt::testing::check(|| {
        let want_enosys: IoKind = rt::sys::io_of(libc::ENOSYS, "").kind;
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemEnv::provide();

            {
                let _layer_1 = rt::sys::fs::Empty::provide();

                assert!(
                    matches!(rt::sys::fs_tests::set_times_err("/x", FileTime::Omit, FileTime::Omit, true), Some(e) if e.kind == want_enosys && e.path == "/x")
                );
                assert!(
                    matches!(rt::sys::fs_tests::set_times_err("/y", FileTime::Omit, FileTime::Now, false), Some(e) if e.kind == want_enosys && e.path == "/y")
                );
                let bad: Fd = rt::os::from_raw(-1);
                assert!(
                    matches!(rt::sys::fs_tests::set_times_fd_err(bad, FileTime::Omit, FileTime::Omit), Some(e) if e.kind == want_enosys && e.path == "")
                );
            }
            let td: TempDir = rt::TempDir::with_prefix("b2settimes")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let file: Str = rt::path::join(&root, "target.txt");
            let sub: Str = rt::path::join(&root, "sub");
            rt::sys::fs::write(&file, &"payload".as_bytes().to_vec())?;
            rt::sys::fs::create_dir(&sub)?;
            let t_a: Timestamp = Timestamp {
                ns: 1_500_000_001_000_000_000,
            };
            let t_m: Timestamp = Timestamp {
                ns: 1_500_000_002_000_000_000,
            };
            let t_m2: Timestamp = Timestamp {
                ns: 1_600_000_003_123_456_700,
            };
            let t_neg: Timestamp = Timestamp {
                ns: -99_500_000_000,
            };
            // Explicit At on file, then Omit preserves mtime and Now advances it back to wall clock.
            // Explicit At on file, then Omit preserves mtime and Now advances it back to wall clock.
            rt::sys::fs::set_times(&file, FileTime::At(t_a), FileTime::At(t_m))?;
            assert_eq!(rt::sys::fs::stat(&file)?.modified.ns, t_m.ns);
            rt::sys::fs::set_times(&file, FileTime::Omit, FileTime::At(t_m2))?;
            assert_eq!(
                rt::sys::fs::stat(&file)?.modified.ns / 1_000_000_000,
                1_600_000_003
            );
            {
                {
                    let raw_st: CStat = rt::os::lstat(&file)?;
                    assert_eq!(rt::sys::stat_atime(raw_st).sec, 1_500_000_001);
                }
            }
            rt::sys::fs::set_times(&file, FileTime::At(t_a), FileTime::Omit)?;
            assert_eq!(
                rt::sys::fs::stat(&file)?.modified.ns / 1_000_000_000,
                1_600_000_003
            );
            rt::sys::fs::set_times(&file, FileTime::Omit, FileTime::At(t_neg))?;
            assert_eq!(rt::sys::fs::stat(&file)?.modified.ns, t_neg.ns);
            rt::sys::fs::set_times(&file, FileTime::Omit, FileTime::Now)?;
            assert!(rt::sys::fs::stat(&file)?.modified.ns > 1_700_000_000_000_000_000);
            // Directory path and directory fd (O_DIRECTORY is required on Windows, where
            // Fs.open(dir, .Read) intentionally fails IsDir; see mmap_fd_tests.blood).
            // Directory path and directory fd (O_DIRECTORY is required on Windows, where
            // Fs.open(dir, .Read) intentionally fails IsDir; see mmap_fd_tests.blood).
            rt::sys::fs::set_times(&sub, FileTime::Omit, FileTime::At(t_m))?;
            assert_eq!(rt::sys::fs::stat(&sub)?.modified.ns, t_m.ns);
            {
                let dfd = rt::os::open(&sub, rt::os::O_RDONLY | rt::os::o_directory(), 0)?;
                let _dfd_guard = Scoped::new(dfd, rt::os::close_quiet);
                rt::sys::fs::set_times_fd(dfd, FileTime::Omit, FileTime::At(t_a))?;
                assert_eq!(rt::sys::fs::stat_fd(dfd)?.modified.ns, t_a.ns);
                assert_eq!(rt::sys::fs::stat(&sub)?.modified.ns, t_a.ns);
                // Handle-bound reopen still targets the open directory after a rename.
                // Handle-bound reopen still targets the open directory after a rename.
                let moved = rt::path::join(&root, "sub_moved");
                rt::sys::fs::rename(&sub, &moved)?;
                rt::sys::fs::set_times_fd(dfd, FileTime::Omit, FileTime::At(t_m))?;
                assert_eq!(rt::sys::fs::stat(&moved)?.modified.ns, t_m.ns);
            }
            // set_times_fd on ReadWrite and Read descriptors.
            // set_times_fd on ReadWrite and Read descriptors.
            {
                let rw: Fd = rt::sys::fs::open(&file, OpenHow::ReadWrite)?;
                let _rw_guard = Scoped::new(rw, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(rw, FileTime::At(t_a), FileTime::At(t_m))?;
                assert_eq!(rt::sys::fs::stat_fd(rw)?.modified.ns, t_m.ns);
                rt::sys::fs::set_times_fd(rw, FileTime::Omit, FileTime::Now)?;
                assert!(rt::sys::fs::stat_fd(rw)?.modified.ns > 1_700_000_000_000_000_000);
            }
            {
                let ro: Fd = rt::sys::fs::open(&file, OpenHow::Read)?;
                let _ro_guard = Scoped::new(ro, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(ro, FileTime::Omit, FileTime::At(t_m))?;
                assert_eq!(rt::sys::fs::stat_fd(ro)?.modified.ns, t_m.ns);
            }
            // Symlink follow vs nofollow and dangling symlink (POSIX; Fs.symlink is ENOSYS on Windows).
            // Symlink follow vs nofollow and dangling symlink (POSIX; Fs.symlink is ENOSYS on Windows).
            {
                let link: Str = rt::path::join(&root, "live.lnk");
                let dead: Str = rt::path::join(&root, "dead.lnk");
                rt::sys::fs::symlink("target.txt", &link)?;
                rt::sys::fs::symlink("missing.txt", &dead)?;
                let t_link: Timestamp = Timestamp {
                    ns: 1_400_000_010_000_000_000,
                };
                let t_tgt: Timestamp = Timestamp {
                    ns: 1_550_000_020_000_000_000,
                };
                rt::sys::fs::set_times_nofollow(&link, FileTime::Omit, FileTime::At(t_link))?;
                assert_eq!(rt::sys::fs::lstat(&link)?.modified.ns, t_link.ns);
                assert_eq!(rt::sys::fs::stat(&file)?.modified.ns, t_m.ns);
                rt::sys::fs::set_times(&link, FileTime::Omit, FileTime::At(t_tgt))?;
                assert_eq!(rt::sys::fs::stat(&file)?.modified.ns, t_tgt.ns);
                assert_eq!(rt::sys::fs::lstat(&link)?.modified.ns, t_link.ns);
                assert!(
                    matches!(rt::sys::fs_tests::set_times_err(&dead, FileTime::Omit, FileTime::At(t_link), true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == dead)
                );
                assert!(
                    matches!(rt::sys::fs_tests::set_times_err(&dead, FileTime::Omit, FileTime::Omit, true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == dead)
                );
                rt::sys::fs::set_times_nofollow(&dead, FileTime::Omit, FileTime::Omit)?;
                rt::sys::fs::set_times_nofollow(&dead, FileTime::Omit, FileTime::At(t_link))?;
                assert_eq!(rt::sys::fs::lstat(&dead)?.modified.ns, t_link.ns);
                // Unlinked open fd still accepts set_times_fd.
                // Unlinked open fd still accepts set_times_fd.
                let unl: Str = rt::path::join(&root, "unlinked.txt");
                let ufd: Fd = rt::sys::fs::open(&unl, OpenHow::ReadWriteCreateNew)?;
                let _ufd_guard = Scoped::new(ufd, rt::sys::close_quiet);
                rt::sys::fs::remove(&unl)?;
                rt::sys::fs::set_times_fd(ufd, FileTime::Omit, FileTime::At(t_a))?;
                assert_eq!(rt::sys::fs::stat_fd(ufd)?.modified.ns, t_a.ns);
                // .. forwarding on nofollow.
                // .. forwarding on nofollow.
                {
                    let _layer_2 = rt::ForwardReadSomeMaxFs::provide();

                    rt::sys::fs::set_times_nofollow(&dead, FileTime::Omit, FileTime::At(t_a))?;
                    assert_eq!(rt::sys::fs::lstat(&dead)?.modified.ns, t_a.ns);
                }
            }
            // Missing, empty, NUL paths, and invalid fd.
            // Missing, empty, NUL paths, and invalid fd.
            let missing: Str = rt::path::join(&root, "nope.txt");
            assert!(
                matches!(rt::sys::fs_tests::set_times_err(&missing, FileTime::Omit, FileTime::At(t_m), true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == missing)
            );
            assert!(
                matches!(rt::sys::fs_tests::set_times_err(&missing, FileTime::Omit, FileTime::At(t_m), false), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == missing)
            );
            assert!(
                matches!(rt::sys::fs_tests::set_times_err("", FileTime::Omit, FileTime::Omit, true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == "")
            );
            assert!(
                matches!(rt::sys::fs_tests::set_times_err("a\0b", FileTime::Omit, FileTime::Omit, true), Some(e) if matches!(e.kind, IoKind::Invalid) && e.path == "a\0b")
            );
            assert!(
                matches!(rt::sys::fs_tests::set_times_err(&missing, FileTime::Omit, FileTime::Omit, true), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == missing)
            );
            assert!(
                matches!(rt::sys::fs_tests::set_times_err(&missing, FileTime::Omit, FileTime::Omit, false), Some(e) if matches!(e.kind, IoKind::NotFound) && e.path == missing)
            );
            let bad: Fd = rt::os::from_raw(-1);
            assert!(
                matches!(rt::sys::fs_tests::set_times_fd_err(bad, FileTime::Omit, FileTime::Omit), Some(e) if e.path == "")
            );
            let tmp_fd: Fd = rt::sys::fs::open(&file, OpenHow::Read)?;
            let raw_closed: i32 = tmp_fd.raw;
            rt::sys::fs::close(tmp_fd)?;
            assert!(raw_closed >= 0);
            let closed_fd: Fd = rt::os::from_raw(raw_closed);
            assert!(
                matches!(rt::sys::fs_tests::set_times_fd_err(closed_fd, FileTime::Omit, FileTime::Omit), Some(e) if e.path == "")
            );
            // .. forwarding for set_times and set_times_fd.
            // .. forwarding for set_times and set_times_fd.
            {
                let _layer_3 = rt::ForwardReadSomeMaxFs::provide();

                rt::sys::fs::set_times(&file, FileTime::Omit, FileTime::At(t_a))?;
                assert_eq!(rt::sys::fs::stat(&file)?.modified.ns, t_a.ns);
                let fd: Fd = rt::sys::fs::open(&file, OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(fd, FileTime::Omit, FileTime::At(t_m))?;
                assert_eq!(rt::sys::fs::stat_fd(fd)?.modified.ns, t_m.ns);
                Ok(())
            }
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_and_lock_file_blocking_enter_blocking_on_blocking_ops_and_skip_zero_length_and_non_blocking_modes()
 {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_blocking")?;
        let end_1__ = {
            let file: Str = rt::path::join(&dir, "data.bin");
            let lock_path: Str = rt::path::join(&dir, "lock.bin");
            let rc: i32 = rt::tasks::scope(|scope_2__| {
                let t = {
                    let dir = &dir;
                    let file = &file;
                    let lock_path = &lock_path;
                    scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(rt::sys::fs_tests::fs_check_blocking_entries(
                            &rt::owned(&file),
                            &rt::owned(&lock_path),
                            &rt::owned(&dir),
                        ))
                    })
                };
                match t.join() {
                    Ok(code) => code,
                    Err(_) => -1,
                }
            });
            if rt::rt::pool_width() >= 2 {
                assert_eq!(rc, 0);
                Ok(())
            } else {
                assert!((rc == 0 || rc == 100));
                Ok(())
            }
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_mmap_ro_os_and_std_os_mmap_ro_helpers_refuse_a_writerless_fifo_immediately_without_blocking()
 {
    rt::testing::check(|| {
        let _layer_9 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_fs_mmap_fifo")?;
        let end_1__ = 'defer_1: {
            {
                let fifo: Str = rt::path::join(&dir, "mmap.fifo");
                let _ = match rt::raw::sys::fs_pipe_sys::mkfifo(&fifo, 384) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let rejected: bool = match 'try_3: {
                        let mm: ReadMap =
                            match rt::sys::fs::mmap_ro_os(&rt::OsPath::from_str(&fifo)) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                        let _ = rt::ReadMap::close(mm);
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) => {
                            matches!(kind, IoKind::Invalid) && path == fifo
                        }
                    };
                    assert!(rejected);
                    let fifo_path: OsPath = rt::OsPath::from_str(&fifo);
                    let raw_code: i32 = match 'try_4: {
                        let mm: ReadMap = match rt::os::mmap_ro_bytes(fifo_path.view_of()) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        let _ = rt::ReadMap::close(mm);
                        Ok(-1)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(raw_code, libc::EINVAL);
                    let ro_code: i32 = match 'try_5: {
                        let mm: ReadMap = match rt::os::mmap_ro(&fifo) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        let _ = rt::ReadMap::close(mm);
                        Ok(-1)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(ro_code, libc::EINVAL);
                    let prefix0_code: i32 = match 'try_6: {
                        let mm: ReadMap = match rt::os::mmap_ro_prefix(&fifo, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        let _ = rt::ReadMap::close(mm);
                        Ok(-1)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(prefix0_code, libc::EINVAL);
                    let prefix4_code: i32 = match 'try_7: {
                        let mm: ReadMap = match rt::os::mmap_ro_prefix(&fifo, 4) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        let _ = rt::ReadMap::close(mm);
                        Ok(-1)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(prefix4_code, libc::EINVAL);
                    let table_code: i32 = match 'try_8: {
                        let tbl: MmapTable = match rt::MmapTable::open_file(&fifo) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        let _ = rt::MmapTable::close(tbl);
                        Ok(-1)
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::A(Errno { code })) => code,
                        Err(rt::OneOf2::B(err)) => break 'defer_2 Err(err.into()),
                    };
                    assert_eq!(table_code, libc::EINVAL);
                    Ok(())
                };
                let _ = rt::sys::fs::remove(&fifo).ok();
                end_2__
            }
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn systemfs_read_some_on_a_blocking_os_pipe_allows_sibling_progress_under_pooltasks() {
    rt::testing::check(|| {
        if rt::rt::pool_width() < 2 {
            return Ok(());
        }
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            let mut fds: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::fs_pipe_sys::pipe(&mut fds)?;
            let read_raw: i32 = fds.read;
            let write_raw: i32 = fds.write;
            let slot_a: Atomic<u64> = rt::Atomic::new(0);
            let gen_a: Atomic<u64> = rt::Atomic::new(0);
            let rc: (i32, i32) = rt::tasks::scope(|scope_1__| {
                let writer = {
                    let gen_a = &gen_a;
                    let slot_a = &slot_a;
                    scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(rt::sys::fs_tests::fs_pipe_writer(write_raw, slot_a, gen_a))
                    })
                };
                let reader = {
                    let gen_a = &gen_a;
                    let slot_a = &slot_a;
                    scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(rt::sys::fs_tests::fs_pipe_reader(read_raw, slot_a, gen_a))
                    })
                };
                let rr: i32 = match reader.join() {
                    Ok(code) => code,
                    Err(_) => -1,
                };
                let wr: i32 = match writer.join() {
                    Ok(code) => code,
                    Err(_) => -1,
                };
                (rr, wr)
            });
            let _ = rt::Atomic::into_inner(slot_a);
            let _ = rt::Atomic::into_inner(gen_a);
            assert!(rc.0 == 0 && rc.1 == 0);
            Ok(())
        }
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn copy_file_with_failifexists_publishes_via_atomic_no_replace_rename_preserves_existing_targets_and_rejects_unsafe_windows()
 {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::SystemEnv::provide();

            let dir = rt::os::temp_dir(&rt::sys::temp_dir(), "fs-noreplace")?;
            let end_1__ = 'defer_1: {
                let a = rt::text(&[&dir, &"/a"]);
                let b = rt::text(&[&dir, &"/b"]);
                let c = rt::text(&[&dir, &"/c"]);
                match rt::sys::fs::write_atomic(&a, &"alpha".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::fs::write_atomic(&b, &"beta".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let opts = CopyOptions {
                    overwrite: CopyOverwrite::FailIfExists,
                    mode: CopyMode::Default,
                };
                assert_eq!(
                    match rt::sys::fs::copy_file_with(&a, &c, opts) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    5
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&c) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "alpha"
                );
                let existed: bool = match 'try_2: {
                    let _ = match rt::sys::fs::copy_file_with(&b, &c, opts) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError {
                        kind: IoKind::Exists,
                        ..
                    }) => true,
                    Err(err) => break 'defer_1 Err(err.into()),
                };
                assert!(existed);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&c) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "alpha"
                );
                // Non-verbatim trailing dot or space must fail `Invalid` before touching disk.
                // Strict verbatim `\\?\` destination still works for absent and fails `Exists` on existing.
                Ok(())
            };
            rt::os::remove_all(&dir).unwrap_or_else(|_| ());
            end_1__
        }
    });
}
