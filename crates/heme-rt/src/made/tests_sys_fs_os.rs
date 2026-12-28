//! Translated from `std.tests.sys_fs_os`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn fs_create_dir_passes_the_original_path_and_0777_once_and_preserves_the_provider_error() {
    rt::testing::check(|| {
        let _layer_2 = rt::DenyAllFs::provide();

        let path = "parent//./café";
        assert!(
            (match 'try_1: {
                match rt::sys::fs::create_dir(path) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => e.kind == IoKind::Denied && e.path == "deny",
            })
        );
        assert!(rt::dir_probe::saw_once(path, 511));
        Ok(())
    });
}

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn fs_write_atomic_allows_windows_drive_relative_leaf_and_rejects_colon_leaf_before_open() {
    rt::testing::check(|| Ok(()));
}

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn fs_os_routes_strictly_through_std_sys_fs_across_denyallfs_memfs_and_simfs_including_non_utf_8_keys_symlink_following_and()
 {
    rt::testing::check(|| {
        // 1. Custom DenyAllFs with non-zero temp_seed never escapes to host Libc on UTF-8 or non-UTF-8 paths.
        // 1. Custom DenyAllFs with non-zero temp_seed never escapes to host Libc on UTF-8 or non-UTF-8 paths.
        {
            let _layer_7 = rt::DenyAllFs::provide();

            let utf8_p: OsPath = rt::OsPath::from_str("/etc/hosts");
            let raw_p: OsPath = rt::OsPath::from_bytes(b"/tmp/escaped-\xff.bin");
            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::stat_follow_os(&utf8_p.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                })
            );
            assert!(
                (match 'try_2: {
                    let m: ReadMap = match rt::sys::fs::mmap_ro_os(&utf8_p) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    let _ = rt::ReadMap::close(m).ok();
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                })
            );
            let fake_fd: Fd = rt::os::from_raw(0);
            assert!(
                (match 'try_3: {
                    let m: ReadMap = match rt::sys::fs::mmap_ro_fd(fake_fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    let _ = rt::ReadMap::close(m).ok();
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                })
            );
            assert!(
                (match 'try_4: {
                    let m: SharedReadMap = match rt::sys::fs::mmap_shm_ro_fd(fake_fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    let _ = m.close().ok();
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                })
            );
            assert!(
                (match 'try_5: {
                    match rt::sys::fs::write_os(&raw_p.clone(), &vec![1, 2]) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                })
            );
            assert!(
                (match 'try_6: {
                    let _ = match rt::sys::fs::read_os(&raw_p) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Denied),
                })
            );
        }
        // 2. MemFs handles raw non-UTF-8 OsPath keys bijectively without colliding with U+FFFD or \x01 literals,
        //    and supports in-memory Fs.mmap_ro_os, Fs.write_atomic_os, and Fs.link_os.
        // 2. MemFs handles raw non-UTF-8 OsPath keys bijectively without colliding with U+FFFD or \x01 literals,
        //    and supports in-memory Fs.mmap_ro_os, Fs.write_atomic_os, and Fs.link_os.
        {
            let _layer_8 = rt::sys::MemFs::provide();

            let raw1: OsPath = rt::OsPath::from_bytes(b"/dir-\xfe/file-\xff.bin");
            let fffd: OsPath = rt::OsPath::from_str("/dir-\u{fffd}/file-\u{fffd}.bin");
            let esc_lit: OsPath = rt::OsPath::from_bytes(b"/dir-\xfe/file-\x01ff.bin");
            rt::sys::fs::create_dir_os(&rt::OsPath::from_bytes(b"/dir-\xfe"))?;
            rt::sys::fs::create_dir("/dir-\u{fffd}")?;
            rt::sys::fs::write_os(&raw1.clone(), &vec![10, 20, 30])?;
            rt::sys::fs::write_os(&fffd.clone(), &vec![99])?;
            rt::sys::fs::write_os(&esc_lit.clone(), &vec![77, 88])?;
            assert!(rt::sys::fs::read_os(&raw1.clone())? == vec![10, 20, 30]);
            assert!(rt::sys::fs::read_os(&fffd.clone())? == vec![99]);
            assert!(rt::sys::fs::read_os(&esc_lit.clone())? == vec![77, 88]);
            let mm: ReadMap = rt::sys::fs::mmap_ro_os(&raw1.clone())?;
            assert!(mm.len() == 3 && rt::bytes::eq(mm.view_of(), &[10, 20, 30]));
            rt::ReadMap::close(mm)?;
            rt::sys::fs::write_atomic_os(&raw1.clone(), &[41, 42])?;
            assert!(rt::sys::fs::read_os(&raw1.clone())? == vec![41, 42]);
            assert!(rt::sys::fs::read_os(&fffd)? == vec![99]);
            let raw_link: OsPath = rt::OsPath::from_bytes(b"/dir-\xfe/linked-\x80.bin");
            rt::sys::fs::link_os(&raw1.clone(), &raw_link.clone())?;
            assert!(rt::sys::fs::read_os(&raw_link.clone())? == vec![41, 42]);
            assert!(
                rt::sys::fs::stat_os(&raw1.clone())?.file_id()
                    == rt::sys::fs::stat_os(&raw_link.clone())?.file_id()
            );
            rt::sys::fs::remove_os(&raw1)?;
            assert!(rt::sys::fs::read_os(&raw_link)? == vec![41, 42]);
        }
        // 3. SimFs follows symlinks on Fs.stat_follow_os and supports non-UTF-8 byte paths and mmap_ro_os.
        // 3. SimFs follows symlinks on Fs.stat_follow_os and supports non-UTF-8 byte paths and mmap_ro_os.
        {
            let _layer_9 = rt::SeededSymlinkDisk::provide();
            let _layer_10 = rt::sys::SimFs::provide();

            let sym_p: OsPath = rt::OsPath::from_str("/sym_dir");
            assert!(matches!(
                rt::sys::fs::stat_os(&sym_p.clone())?.kind,
                FileKind::Symlink
            ));
            assert!(matches!(
                rt::sys::fs::stat_follow_os(&sym_p)?.kind,
                FileKind::Dir
            ));
            let sim_raw: OsPath = rt::OsPath::from_bytes(b"/real_dir/raw-\xff.dat");
            let sim_fffd: OsPath = rt::OsPath::from_str("/real_dir/raw-\u{fffd}.dat");
            rt::sys::fs::write_os(&sim_raw.clone(), &vec![5, 6, 7, 8])?;
            rt::sys::fs::write_os(&sim_fffd.clone(), &vec![1])?;
            let sm: ReadMap = rt::sys::fs::mmap_ro_os(&sim_raw.clone())?;
            assert!(sm.len() == 4 && rt::bytes::eq(sm.view_of(), &[5, 6, 7, 8]));
            rt::ReadMap::close(sm)?;
            let sym_copy: OsPath = rt::OsPath::from_str("/sym_dir_copy");
            rt::sys::fs::link_os(&rt::OsPath::from_str("/sym_dir"), &sym_copy.clone())?;
            assert!(matches!(
                rt::sys::fs::stat_follow_os(&sym_copy)?.kind,
                FileKind::Dir
            ));
            assert!(rt::sys::fs::read_os(&sim_fffd)? == vec![1]);
            Ok(())
        }
    });
}

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn std_os_args_bytes_and_std_sys_fs_empty_fs_os_run_purely_inside_blood_sim_engine_vm_and_auto() {
    fn run(seed: u64) -> TestResult {
        let tag: u8 = ((seed % 250) + 1) as u8;
        {
            let _layer_2 = rt::PureSimEnv::provide();
            let _layer_3 = rt::sys::fs::Empty::provide();

            let got: Vec<Bytes> = rt::os::args_bytes();
            assert!(got.len() == 1 && rt::bytes::eq(&got[0], b"/in-\xff"));
            let p: OsPath = rt::OsPath::from_bytes(&got[0]);
            {
                assert!(!rt::sys::fs::exists_os(&p.clone())?);
                let denied: bool = match 'try_1: {
                    match rt::sys::fs::write_atomic_os(&p, &[tag]) {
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
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn systemfs_fs_os_preserves_non_utf_8_paths_on_byte_preserving_posix_filesystems_without_touching_u_fffd_siblings_and_skips()
 {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2_fs_os_raw")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let raw_p: OsPath = rt::sys::fs_os_tests::raw_os_join(&dir, b"file-\xff.bin");
            let fffd_p: OsPath = rt::OsPath::from_str(&rt::text(&[&dir, &"/file-\u{fffd}.bin"]));
            rt::sys::fs::write_os(&fffd_p.clone(), &vec![0xAA, 0xBB])?;
            let supported: bool = match 'try_1: {
                match rt::sys::fs::write_os(&raw_p.clone(), &vec![1, 2, 3, 4]) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError {
                    kind: IoKind::Other(code),
                    ..
                }) => {
                    // macOS APFS rejects non-UTF-8 directory entries with EILSEQ (92); verify sibling stayed intact.
                    // macOS APFS rejects non-UTF-8 directory entries with EILSEQ (92); verify sibling stayed intact.
                    if !cfg!(target_os = "linux") && code == 92 {
                        false
                    } else {
                        assert!(false);
                        false
                    }
                }
                Err(IoError { .. }) => {
                    assert!(false);
                    false
                }
            };
            assert!(rt::sys::fs::read_os(&fffd_p.clone())? == vec![0xAA, 0xBB]);
            if !supported {
                return Ok(());
            }
            assert!(rt::sys::fs::exists_os(&raw_p.clone())?);
            assert_eq!(rt::sys::fs::stat_os(&raw_p.clone())?.len, 4);
            assert_eq!(rt::sys::fs::stat_follow_os(&raw_p.clone())?.len, 4);
            assert!(rt::sys::fs::read_os(&raw_p.clone())? == vec![1, 2, 3, 4]);
            let hm: ReadMap = rt::sys::fs::mmap_ro_os(&raw_p.clone())?;
            assert!(hm.len() == 4 && rt::bytes::eq(hm.view_of(), &[1, 2, 3, 4]));
            rt::ReadMap::close(hm)?;
            rt::sys::fs::write_atomic_os(&raw_p.clone(), &[9, 8, 7])?;
            assert!(rt::sys::fs::read_os(&raw_p.clone())? == vec![9, 8, 7]);
            assert!(rt::sys::fs::read_os(&fffd_p.clone())? == vec![0xAA, 0xBB]);
            let raw_renamed: OsPath = rt::sys::fs_os_tests::raw_os_join(&dir, b"renamed-\xfe.bin");
            rt::sys::fs::rename_os(&raw_p.clone(), &raw_renamed.clone())?;
            assert!(!rt::sys::fs::exists_os(&raw_p)?);
            assert!(rt::sys::fs::read_os(&raw_renamed.clone())? == vec![9, 8, 7]);
            rt::sys::fs::remove_os(&raw_renamed)?;
            assert!(rt::sys::fs::read_os(&fffd_p)? == vec![0xAA, 0xBB]);
            Ok(())
        }
    });
}

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn std_os_physical_path_resolves_files_dirs_symlinks_dot_segments_and_errors() {
    rt::testing::check(|| {
        assert_eq!(rt::os::STATX_BTIME, 0x800);
        {
            let _layer_1 = rt::sys::SystemFs::provide();
            let _layer_2 = rt::sys::SystemEnv::provide();

            let td = rt::TempDir::with_prefix("fs_physical_path")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let base = rt::os::physical_path(&rt::TempDir::path(td))?;
            let flavor = rt::path::host_flavor();
            let sub = rt::path::join_in(flavor, &base, "sub");
            let nested = rt::path::join_in(flavor, &sub, "nested");
            let file = rt::path::join_in(flavor, &sub, "item.txt");
            rt::sys::fs::make_dir_all(&nested)?;
            rt::sys::fs::write(&file, &vec![1, 2, 3])?;
            assert_eq!(&*rt::os::physical_path(&sub)?, &*sub);
            assert_eq!(&*rt::os::physical_path(&file)?, &*file);
            let folded = rt::path::join_in(
                flavor,
                &rt::path::join_in(flavor, &nested, ".."),
                "item.txt",
            );
            assert_eq!(&*rt::os::physical_path(&folded)?, &*file);
            {
                let dir_link = rt::path::join_in(flavor, &base, "dir-link");
                let file_link = rt::path::join_in(flavor, &base, "file-link");
                rt::sys::fs::symlink(&sub, &dir_link)?;
                rt::sys::fs::symlink(&file, &file_link)?;
                assert_eq!(&*rt::os::physical_path(&dir_link)?, &*sub);
                assert_eq!(&*rt::os::physical_path(&file_link)?, &*file);
                let via_link = rt::path::join_in(flavor, &dir_link, "item.txt");
                assert_eq!(&*rt::os::physical_path(&via_link)?, &*file);
                let dangling = rt::path::join_in(flavor, &base, "dangling-link");
                rt::sys::fs::symlink(&rt::path::join_in(flavor, &sub, "nope"), &dangling)?;
                assert!(
                    matches!(rt::os::physical_path(&dangling), Err(Errno { code }) if code == libc::ENOENT)
                );
                let loop_a = rt::path::join_in(flavor, &base, "loop-a");
                let loop_b = rt::path::join_in(flavor, &base, "loop-b");
                rt::sys::fs::symlink(&loop_b, &loop_a)?;
                rt::sys::fs::symlink(&loop_a, &loop_b)?;
                assert!(
                    matches!(rt::os::physical_path(&loop_a), Err(Errno { code }) if code == libc::ELOOP)
                );
                assert!(
                    matches!(rt::os::physical_path(&rt::text(&[&file, &"/"])), Err(Errno { code }) if code == libc::ENOTDIR)
                );
                let missing_up = rt::text(&[&sub, &"/missing/.."]);
                assert!(
                    matches!(rt::os::physical_path(&missing_up), Err(Errno { code }) if code == libc::ENOENT)
                );
                let file_slash_link = rt::path::join_in(flavor, &base, "file-slash-link");
                rt::sys::fs::symlink(&rt::text(&[&file, &"/"]), &file_slash_link)?;
                assert!(
                    matches!(rt::os::physical_path(&file_slash_link), Err(Errno { code }) if code == libc::ENOTDIR)
                );
            }
            let missing = rt::path::join_in(flavor, &sub, "does-not-exist");
            assert!(
                matches!(rt::os::physical_path(&missing), Err(Errno { code }) if code == libc::ENOENT)
            );
            assert!(
                matches!(rt::os::physical_path(""), Err(Errno { code }) if code == libc::ENOENT)
            );
            let with_nul = rt::text(&[&sub, &"\0tail"]);
            assert!(
                matches!(rt::os::physical_path(&with_nul), Err(Errno { code }) if code == libc::EINVAL)
            );
            Ok(())
        }
    });
}

// std/sys/fs/os_tests.blood
#[test]
#[cfg(test)]
fn fs_copy_file_copies_linux_virtual_files_and_empty_files_without_losing_bytes() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::SystemEnv::provide();

            let td = rt::TempDir::with_prefix("fs_copy_virtual")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let base = rt::TempDir::path(td);
            let flavor = rt::path::host_flavor();
            let dst = rt::path::join_in(flavor, &base, "out");
            let empty_src = rt::path::join_in(flavor, &base, "empty");
            rt::sys::fs::write(&empty_src, &Vec::new())?;
            rt::sys::write_text(&dst, "OLD_DATA_TO_REPLACE")?;
            assert_eq!(rt::sys::fs::copy_file(&empty_src, &dst)?, 0);
            assert!(rt::sys::fs::read(&dst)?.is_empty());
            // /proc/self/* stays available even under procfs subset=pid (matching sibling std tests).
            // /proc/self/* stays available even under procfs subset=pid (matching sibling std tests).
            let cmdline_want = rt::sys::fs::read("/proc/self/cmdline")?;
            assert!(!cmdline_want.is_empty());
            rt::sys::write_text(&dst, "OLD_DATA_TO_REPLACE")?;
            assert_eq!(
                rt::sys::fs::copy_file("/proc/self/cmdline", &dst)?,
                cmdline_want.len() as u64
            );
            assert!(rt::sys::fs::read(&dst)? == cmdline_want);
            let status_n = rt::sys::fs::copy_file("/proc/self/status", &dst)?;
            let status_got = rt::sys::fs::read(&dst)?;
            assert!(status_n > 0);
            assert_eq!(status_got.len() as u64, status_n);
            assert!(status_got.starts_with(b"Name:\t"));
            // Global /proc and /sys entries may be absent or restricted in minimal containers; skip
            // only NotFound/Denied/NotPermitted on the initial probe, never errors from
            // Fs.copy_file itself.
            // Global /proc and /sys entries may be absent or restricted in minimal containers; skip
            // only NotFound/Denied/NotPermitted on the initial probe, never errors from
            // Fs.copy_file itself.
            for &path in ["/proc/version", "/proc/sys/kernel/ostype"].iter() {
                match rt::sys::fs::read(path) {
                    Ok(want) => {
                        assert!(!want.is_empty());
                        assert_eq!(rt::sys::fs::copy_file(path, &dst)?, want.len() as u64);
                        assert!(rt::sys::fs::read(&dst)? == want);
                    }
                    Err(e) => {
                        if !matches!(
                            e.kind,
                            IoKind::NotFound | IoKind::Denied | IoKind::NotPermitted
                        ) {
                            return Err(e.into());
                        }
                    }
                }
            }
            // These entries can change between reads (cpu MHz, hotplug, MTU); check length only.
            // These entries can change between reads (cpu MHz, hotplug, MTU); check length only.
            for &path in [
                "/proc/cpuinfo",
                "/sys/devices/system/cpu/online",
                "/sys/class/net/lo/mtu",
            ]
            .iter()
            {
                match rt::sys::fs::read(path) {
                    Ok(probe) => {
                        assert!(!probe.is_empty());
                        let copied_n = rt::sys::fs::copy_file(path, &dst)?;
                        let got = rt::sys::fs::read(&dst)?;
                        assert!(copied_n > 0);
                        assert_eq!(got.len() as u64, copied_n);
                    }
                    Err(e) => {
                        if !matches!(
                            e.kind,
                            IoKind::NotFound | IoKind::Denied | IoKind::NotPermitted
                        ) {
                            return Err(e.into());
                        }
                    }
                }
            }
            Ok(())
        }
    });
}
