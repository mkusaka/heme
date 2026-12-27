//! Translated from `std.tests.sys_mmap_fd`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/mmap_fd_tests.blood
#[test]
#[cfg(test)]
fn systemfs_mmap_ro_fd_maps_an_already_open_descriptor_read_only_and_rejects_directory_descriptors()
{
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_mmap_fd")?;
            let end_1__ = 'defer_1: {
                let path: Str = rt::path::join(&dir, "data.bin");
                {
                    let fd: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                    assert_eq!(
                        match rt::sys::fs::write_at(fd, 0, &rt::sys::mmap_fd_tests::SHARED_BYTES) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        },
                        16
                    );
                }
                let fd: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                let map: ReadMap = match rt::sys::fs::mmap_ro_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    map.len() == 16
                        && rt::bytes::eq(map.view_of(), &rt::sys::mmap_fd_tests::SHARED_BYTES)
                );
                match rt::ReadMap::close(map) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let empty_path: Str = rt::path::join(&dir, "empty.bin");
                let efd: Fd = match rt::sys::fs::open(&empty_path, OpenHow::ReadWriteCreate) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _efd_guard = Scoped::new(efd, rt::sys::close_quiet);
                let emap: ReadMap = match rt::sys::fs::mmap_ro_fd(efd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(emap.len(), 0);
                match rt::ReadMap::close(emap) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                // Windows refuses opening a directory without OpenHow.Directory with EISDIR.
                {
                    let dfd: Fd = match rt::sys::fs::open(&dir, OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
                    let bad_ro: Option<IoKind> = match 'try_2: {
                        let m: ReadMap = match rt::sys::fs::mmap_ro_fd(dfd) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        let _ = rt::ReadMap::close(m).ok();
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.kind),
                    };
                    assert!(matches!(bad_ro, Some(kind) if matches!(kind, IoKind::Invalid)));
                    let bad_shm: Option<IoKind> = match 'try_3: {
                        let m: SharedReadMap = match rt::sys::fs::mmap_shm_ro_fd(dfd) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        let _ = m.close().ok();
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.kind),
                    };
                    assert!(matches!(bad_shm, Some(kind) if matches!(kind, IoKind::Invalid)));
                    Ok(())
                }
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/mmap_fd_tests.blood
#[test]
#[cfg(test)]
fn systemfs_mmap_shm_ro_fd_stays_live_after_closing_the_mapping_descriptor_and_sharedreadmap_reads_are_bounds_checked()
 {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_mmap_shm_fd")?;
            let end_1__ = 'defer_1: {
                let path: Str = rt::path::join(&dir, "index-shm");
                {
                    let fd: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                    assert_eq!(
                        match rt::sys::fs::write_at(fd, 0, &rt::sys::mmap_fd_tests::SHARED_BYTES) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        },
                        16
                    );
                }
                // Map over one descriptor, close it, and keep reading the shared mapping.
                // Map over one descriptor, close it, and keep reading the shared mapping.
                let sm: SharedReadMap = {
                    let map_fd: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let _map_fd_guard = Scoped::new(map_fd, rt::sys::close_quiet);
                    match rt::sys::fs::mmap_shm_ro_fd(map_fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }
                };
                let end_2__ = 'defer_2: {
                    assert!(sm.len() == 16 && sm.is_live());
                    assert_eq!(sm.load_u32_le(0), 0x04030201);
                    assert_eq!(sm.load_u32_le(1), 0x05040302);
                    assert_eq!(sm.load_u32_le(4), 0x08070605);
                    assert_eq!(sm.load_u64_le(0), 0x0807060504030201);
                    assert_eq!(sm.load_u64_le(1), 0x0908070605040302);
                    assert!(sm.load_u32_le(13) == 0 && sm.load_u32_le(16) == 0);
                    assert!(sm.load_u64_le(9) == 0 && sm.load_u64_le(100) == 0);
                    assert!(sm.load_u32_le(u64::MAX) == 0 && sm.load_u64_le(u64::MAX) == 0);
                    let mut dst: [u8; 4] = [0xAA; 4];
                    assert!(sm.copy_out(2, &mut dst) == 4 && rt::bytes::eq(&dst, &[3, 4, 5, 6]));
                    let mut oob: [u8; 8] = [0xAA; 8];
                    assert_eq!(sm.copy_out(10, &mut oob), 0);
                    assert!(oob[0] == 0xAA && oob[7] == 0xAA);
                    let mut tail: [u8; 1] = [0xBB];
                    assert!(sm.copy_out(15, &mut tail) == 1 && tail[0] == 16);
                    let mut limit: [u8; 4] = [0xAA; 4];
                    assert!(sm.copy_out(u64::MAX, &mut limit) == 0 && limit[0] == 0xAA);
                    let mut zero: [u8; 0] = [];
                    assert_eq!(sm.copy_out(0, &mut zero), 0);
                    assert_eq!(sm.copy_out(16, &mut zero), 0);
                    // A real second descriptor writes through to the live shared mapping.
                    // A real second descriptor writes through to the live shared mapping.
                    let writer: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWrite) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let _writer_guard = Scoped::new(writer, rt::sys::close_quiet);
                    assert_eq!(
                        match rt::sys::fs::write_at(writer, 0, &[0xAA, 0xBB, 0xCC, 0xDD]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        4
                    );
                    assert_eq!(sm.load_u32_le(0), 0xDDCCBBAA);
                    assert_eq!(
                        match rt::sys::fs::write_at(
                            writer,
                            4,
                            &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        8
                    );
                    assert_eq!(sm.load_u64_le(4), 0x8877665544332211);
                    Ok(())
                };
                let _ = sm.close().ok();
                end_2__
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/sys/mmap_fd_tests.blood
#[test]
#[cfg(test)]
fn sharedreadmap_copy_out_copies_unaligned_boundary_crossing_and_long_ranges_through_aligned_word_loads()
 {
    rt::testing::check(|| {
        let _layer_7 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b2_mmap_copy_out")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "ranges-shm");
            let mut data: Vec<u8> = vec![0; 160];
            for i in 0..160u64 {
                data[i as usize] = (i * 7 + 3) as u8;
            }
            {
                let cfd: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _cfd_guard = Scoped::new(cfd, rt::sys::close_quiet);
                assert_eq!(
                    match rt::sys::fs::write_at(cfd, 0, &data) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    160
                );
            }
            let fd: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            let sm: SharedReadMap = match rt::sys::fs::mmap_shm_ro_fd(fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_3__ = {
                let lengths: [u64; 10] = [0, 1, 3, 7, 8, 9, 15, 16, 136, 160];
                let offsets: [u64; 20] = [
                    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 127, 144, 152,
                ];
                for &off in offsets.iter() {
                    for &n in lengths.iter() {
                        if off + n <= 160 {
                            let mut full: Vec<u8> = vec![0xAA; 160];
                            if n == 0 {
                                let empty = &mut full[..0];
                                assert!(sm.copy_out(off, empty) == 0 && full[0] == 0xAA);
                            } else {
                                let part = &mut full[..n as usize];
                                assert_eq!(sm.copy_out(off, part), n);
                                let mut ok: bool = true;
                                for i in 0..n {
                                    if part[i as usize] != data[(off + i) as usize] {
                                        ok = false;
                                    }
                                }
                                assert!(ok && (n == 160 || full[n as usize] == 0xAA));
                            }
                        }
                    }
                }
                let mut oob: [u8; 8] = [0x55; 8];
                assert!(sm.copy_out(153, &mut oob) == 0 && oob[0] == 0x55 && oob[7] == 0x55);
                assert!(sm.copy_out(160, &mut oob) == 0 && oob[0] == 0x55);
                assert!(sm.copy_out(u64::MAX, &mut oob) == 0 && oob[0] == 0x55);
                let mut zero: [u8; 0] = [];
                assert!(sm.copy_out(0, &mut zero) == 0 && sm.copy_out(160, &mut zero) == 0);
                Ok(())
            };
            let _ = sm.close().ok();
            end_3__
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/sys/mmap_fd_tests.blood
#[test]
#[cfg(test)]
fn empty_files_map_as_zero_length_shared_maps_across_systemfs_memfs_and_simfs() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_mmap_shm_empty")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let path: Str = rt::path::join(&dir, "empty-shm");
                    {
                        let cfd: Fd = match rt::sys::fs::open(&path, OpenHow::ReadWriteCreate) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        let _cfd_guard = Scoped::new(cfd, rt::sys::close_quiet);
                    }
                    let fd: Fd = match rt::sys::fs::open(&path, OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                    let sm: SharedReadMap = match rt::sys::fs::mmap_shm_ro_fd(fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    {
                        assert_eq!(sm.len(), 0);
                        assert!(sm.load_u32_le(0) == 0 && sm.load_u64_le(0) == 0);
                        let mut zero: [u8; 0] = [];
                        assert_eq!(sm.copy_out(0, &mut zero), 0);
                        let mut one: [u8; 1] = [0xAA];
                        assert!(sm.copy_out(0, &mut one) == 0 && one[0] == 0xAA);
                    }
                    let _ = sm.close().ok();
                })
            };
            let _ = rt::os::remove_all(&dir).ok();
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_5 = rt::sys::MemFs::provide();

            rt::sys::fs::write("/empty-shm", &Vec::new())?;
            let fd: Fd = rt::sys::fs::open("/empty-shm", OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            let sm: SharedReadMap = rt::sys::fs::mmap_shm_ro_fd(fd)?;
            {
                assert_eq!(sm.len(), 0);
                assert!(sm.load_u32_le(0) == 0 && sm.load_u64_le(0) == 0);
                let mut zero: [u8; 0] = [];
                assert_eq!(sm.copy_out(0, &mut zero), 0);
                let mut one: [u8; 1] = [0xAA];
                assert!(sm.copy_out(0, &mut one) == 0 && one[0] == 0xAA);
            }
            let _ = sm.close().ok();
        }
        {
            let _layer_7 = rt::sim::SimDisk::provide();
            let _layer_8 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/empty-shm", &Vec::new())?;
            let fd: Fd = rt::sys::fs::open("/empty-shm", OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            let sm: SharedReadMap = rt::sys::fs::mmap_shm_ro_fd(fd)?;
            let end_6__ = {
                assert_eq!(sm.len(), 0);
                assert!(sm.load_u32_le(0) == 0 && sm.load_u64_le(0) == 0);
                let mut zero: [u8; 0] = [];
                assert_eq!(sm.copy_out(0, &mut zero), 0);
                let mut one: [u8; 1] = [0xAA];
                assert!(sm.copy_out(0, &mut one) == 0 && one[0] == 0xAA);
                Ok(())
            };
            let _ = sm.close().ok();
            end_6__
        }
    });
}

// std/sys/mmap_fd_tests.blood
#[test]
#[cfg(test)]
fn memfs_mmap_ro_fd_and_mmap_shm_ro_fd_snapshot_the_open_descriptor_and_reject_directory_descriptors()
 {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/shared", &rt::sys::mmap_fd_tests::SHARED_BYTES.to_vec())?;
        let fd: Fd = rt::sys::fs::open("/shared", OpenHow::Read)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let rm: ReadMap = rt::sys::fs::mmap_ro_fd(fd)?;
        assert!(
            rm.len() == 16 && rt::bytes::eq(rm.view_of(), &rt::sys::mmap_fd_tests::SHARED_BYTES)
        );
        rt::ReadMap::close(rm)?;
        let sm: SharedReadMap = rt::sys::fs::mmap_shm_ro_fd(fd)?;
        assert!(sm.len() == 16 && !sm.is_live());
        assert_eq!(sm.load_u32_le(0), 0x04030201);
        assert_eq!(sm.load_u32_le(1), 0x05040302);
        assert_eq!(sm.load_u64_le(0), 0x0807060504030201);
        assert_eq!(sm.load_u64_le(1), 0x0908070605040302);
        assert!(sm.load_u32_le(13) == 0 && sm.load_u64_le(9) == 0);
        assert!(sm.load_u32_le(u64::MAX) == 0 && sm.load_u64_le(u64::MAX) == 0);
        let mut dst: [u8; 4] = [0xAA; 4];
        assert!(sm.copy_out(2, &mut dst) == 4 && rt::bytes::eq(&dst, &[3, 4, 5, 6]));
        let mut oob: [u8; 8] = [0xAA; 8];
        assert!(sm.copy_out(10, &mut oob) == 0 && oob[0] == 0xAA);
        let mut zero: [u8; 0] = [];
        assert_eq!(sm.copy_out(0, &mut zero), 0);
        sm.close()?;
        let dfd: Fd = rt::sys::fs::open("/", OpenHow::Read)?;
        let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
        let bad_ro: Option<IoKind> = match 'try_1: {
            let m: ReadMap = match rt::sys::fs::mmap_ro_fd(dfd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = rt::ReadMap::close(m).ok();
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e.kind),
        };
        assert!(matches!(bad_ro, Some(kind) if matches!(kind, IoKind::Invalid)));
        let bad_shm: Option<IoKind> = match 'try_2: {
            let m: SharedReadMap = match rt::sys::fs::mmap_shm_ro_fd(dfd) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = m.close().ok();
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e.kind),
        };
        assert!(matches!(bad_shm, Some(kind) if matches!(kind, IoKind::Invalid)));
        Ok(())
    });
}

// std/sys/mmap_fd_tests.blood
#[test]
#[cfg(test)]
fn simfs_mmap_ro_fd_and_mmap_shm_ro_fd_snapshot_the_open_descriptor_and_reject_directory_descriptors()
 {
    rt::testing::check(|| {
        let _layer_3 = rt::sim::SimDisk::provide();
        let _layer_4 = rt::sys::SimFs::provide();

        rt::sys::fs::write(
            "/sim-shared",
            &rt::sys::mmap_fd_tests::SHARED_BYTES.to_vec(),
        )?;
        let fd: Fd = rt::sys::fs::open("/sim-shared", OpenHow::Read)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let rm: ReadMap = rt::sys::fs::mmap_ro_fd(fd)?;
        assert!(
            rm.len() == 16 && rt::bytes::eq(rm.view_of(), &rt::sys::mmap_fd_tests::SHARED_BYTES)
        );
        rt::ReadMap::close(rm)?;
        let sm: SharedReadMap = rt::sys::fs::mmap_shm_ro_fd(fd)?;
        assert_eq!(sm.len(), 16);
        assert_eq!(sm.load_u32_le(0), 0x04030201);
        assert_eq!(sm.load_u32_le(1), 0x05040302);
        assert_eq!(sm.load_u64_le(0), 0x0807060504030201);
        assert_eq!(sm.load_u64_le(1), 0x0908070605040302);
        assert!(sm.load_u32_le(13) == 0 && sm.load_u64_le(9) == 0);
        assert!(sm.load_u32_le(u64::MAX) == 0 && sm.load_u64_le(u64::MAX) == 0);
        let mut dst: [u8; 4] = [0xAA; 4];
        assert!(sm.copy_out(2, &mut dst) == 4 && rt::bytes::eq(&dst, &[3, 4, 5, 6]));
        let mut oob: [u8; 8] = [0xAA; 8];
        assert!(sm.copy_out(10, &mut oob) == 0 && oob[0] == 0xAA);
        let mut zero: [u8; 0] = [];
        assert_eq!(sm.copy_out(0, &mut zero), 0);
        sm.close()?;
        let dfd: Fd = rt::sys::fs::open("/", OpenHow::Read)?;
        let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
        let bad_ro: Option<IoKind> = match 'try_1: {
            let m: ReadMap = match rt::sys::fs::mmap_ro_fd(dfd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = rt::ReadMap::close(m).ok();
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e.kind),
        };
        assert!(matches!(bad_ro, Some(kind) if matches!(kind, IoKind::Invalid)));
        let bad_shm: Option<IoKind> = match 'try_2: {
            let m: SharedReadMap = match rt::sys::fs::mmap_shm_ro_fd(dfd) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = m.close().ok();
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e.kind),
        };
        assert!(matches!(bad_shm, Some(kind) if matches!(kind, IoKind::Invalid)));
        Ok(())
    });
}
