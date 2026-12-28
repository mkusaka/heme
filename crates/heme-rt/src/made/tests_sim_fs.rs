//! Translated from `std.tests.sim_fs`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_flushed_save_renamed_into_place_survives_a_crash_at_each_of_64_seeds() {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            assert_eq!(
                {
                    let _layer_2 = rt::sim::SimDisk::provide();

                    rt::simfs_outcome(seed, true)
                },
                0
            );
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn an_unflushed_save_is_kept_lost_or_torn_by_the_seed_so_the_crash_oracle_catches_it() {
    rt::testing::check(|| {
        let mut seen: Vec<u64> = vec![0, 0, 0, 0];
        for seed in 0u64..64 {
            let o: u64 = {
                let _layer_2 = rt::sim::SimDisk::provide();

                rt::simfs_outcome(seed, false)
            };
            {
                let at__ = o;
                let item__ = seen[o as usize] + 1;
                set_at(&mut seen, at__, item__)
            }?;
        }
        assert!(seen[0] > 0 && seen[1] > 0 && seen[2] > 0 && seen[3] == 0);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_wal_that_flushes_each_record_recovers_all_of_them_after_a_crash_at_each_of_64_seeds() {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            assert!(rt::simfs_wal_round(seed));
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn the_wal_recovery_holds_for_any_seed() {
    fn run(seed: u64) -> TestResult {
        assert!(rt::simfs_wal_round(seed));
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn faults_fail_the_chosen_op_eio_a_full_disk_enospc_and_a_held_lock_eagain_until_it_closes() {
    rt::testing::check(|| {
        let codes: Vec<i32> = {
            let _layer_1 = rt::sim::SimDisk::provide();

            rt::sim::disk::faults(SimFsFaults {
                eio_at: 2,
                space: 4,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            });
            let one: Vec<u8> = vec![1];
            let five: Vec<u8> = vec![1, 2, 3, 4, 5];
            let ex: FlockMode = FlockMode::ExclusiveNonBlocking;
            vec![
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: rt::clone_vec(&one),
                }),
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/g"),
                    bytes: rt::clone_vec(&one),
                }),
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/h"),
                    bytes: five,
                }),
                rt::simfs_errno(&SimOp::Open {
                    path: Str::lit("/lock"),
                    how: OpenHow::ReadCreate,
                }),
                rt::simfs_errno(&SimOp::Open {
                    path: Str::lit("/lock"),
                    how: OpenHow::ReadCreate,
                }),
                rt::simfs_errno(&SimOp::Lock { fd: 3, how: ex }),
                rt::simfs_errno(&SimOp::Lock { fd: 4, how: ex }),
                rt::simfs_errno(&SimOp::Close(3)),
                rt::simfs_errno(&SimOp::Lock { fd: 4, how: ex }),
            ]
        };
        assert!(codes[1] == libc::EIO && codes[2] == libc::ENOSPC && codes[6] == libc::EAGAIN);
        assert!(
            codes[0] == 0
                && codes[3] == 0
                && codes[4] == 0
                && codes[5] == 0
                && codes[7] == 0
                && codes[8] == 0
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
/// The space a write is charged is the bytes the store would hold after it: the 100 bytes a
/// 120-byte store already counts come off before the compare, so rewriting them cannot fail `ENOSPC`
/// for the 200 they would be counted as. A write past the cap still fails.
#[test]
#[cfg(test)]
fn a_capped_simfs_charges_an_overwrite_only_the_bytes_it_adds() {
    rt::testing::check(|| {
        let codes: Vec<i32> = {
            let _layer_2 = rt::sim::SimDisk::provide();

            rt::sim::disk::faults(SimFsFaults {
                eio_at: 0,
                space: 120,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            });
            let mut over: Vec<u8> = Vec::new();
            for _ in 0u64..121 {
                over.push(7);
            }
            let hundred: Vec<u8> = over[..100].to_vec();
            vec![
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: rt::clone_vec(&hundred),
                }),
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: rt::clone_vec(&hundred),
                }),
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: over,
                }),
            ]
        };
        assert!(codes[0] == 0 && codes[1] == 0 && codes[2] == libc::ENOSPC);
        Ok(())
    });
}

// std/sim/fs_tests.blood
/// A descriptor names its inode, not its path: renaming its file must not charge the budget for
/// bytes it already counts, so an overwrite through the descriptor stays under the cap it is under.
#[test]
#[cfg(test)]
fn a_capped_simfs_charges_an_overwrite_through_a_renamed_file_s_descriptor_once() {
    rt::testing::check(|| {
        let codes: Vec<i32> = {
            let _layer_1 = rt::sim::SimDisk::provide();

            rt::sim::disk::faults(SimFsFaults {
                eio_at: 0,
                space: 120,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            });
            let hundred: Vec<u8> = vec![7; 100];
            let two: Vec<u8> = vec![1, 2];
            let over: Vec<u8> = vec![9; 21];
            vec![
                rt::simfs_errno(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: rt::clone_vec(&hundred),
                }),
                rt::simfs_errno(&SimOp::Open {
                    path: Str::lit("/f"),
                    how: OpenHow::Append,
                }),
                rt::simfs_errno(&SimOp::Rename {
                    from: Str::lit("/f"),
                    to: Str::lit("/g"),
                }),
                rt::simfs_errno(&SimOp::WriteFd { fd: 3, bytes: two }),
                rt::simfs_errno(&SimOp::WriteFd { fd: 3, bytes: over }),
            ]
        };
        assert!(codes[0] == 0 && codes[1] == 0 && codes[2] == 0);
        assert!(codes[3] == 0 && codes[4] == libc::ENOSPC);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_reads_a_descriptor_by_offset_and_by_cursor_and_its_stat_agrees_with_the_path_s() {
    rt::testing::check(|| {
        let ok: bool = {
            let _layer_4 = rt::sim::SimDisk::provide();

            {
                let _layer_3 = rt::sys::SimFs::provide();

                match 'try_1: {
                    match rt::sys::fs::make_dir_all("/a/b") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    match rt::simfs_put_file(
                        "/a/b/f",
                        OpenHow::CreateNew,
                        &vec![1, 2, 3, 4, 5],
                        true,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let fd: Fd = match rt::sys::fs::open("/a/b/f", OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let mut into: Bytes = Bytes::new();
                    let (some, at, size, inode): (u64, u64, u64, u64) = match 'try_2: {
                        Ok((
                            match rt::sys::fs::read_some(fd, &mut into) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            },
                            match rt::sys::fs::read_at(fd, 3, 9, &mut into) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            },
                            match rt::sys::fs::size(fd) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            },
                            (match rt::sys::fs::stat_fd(fd) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            })
                            .inode,
                        ))
                    } {
                        Ok(v) => v,
                        Err(IoError { .. }) => (0, 0, 0, 0),
                    };
                    match rt::sys::fs::close(fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let same: bool = (match rt::sys::fs::stat("/a/b/f") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
                    .inode
                        == inode
                        && inode != 0;
                    let names: Vec<DirEntry> = match rt::sys::fs::list("/a/b") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    match rt::sys::fs::remove_tree("/a") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(some == 5
                        && at == 2
                        && size == 5
                        && same
                        && into.len() == 7
                        && names.len() == 1
                        && !(match rt::sys::fs::exists("/a/b/f") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        }))
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            }
        };
        assert!(ok);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn an_open_descriptor_outlives_its_name_and_stays_pinned_to_its_inode() {
    rt::testing::check(|| {
        let ok: bool = {
            let _layer_2 = rt::sim::SimDisk::provide();

            match 'try_1: {
                let _ = match rt::sim::disk::run(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![1, 2, 3],
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let fd: i32 = rt::simfs_test_raw(
                    &(match rt::sim::disk::run(&SimOp::Open {
                        path: Str::lit("/f"),
                        how: OpenHow::ReadWrite,
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }),
                );
                let _ = match rt::sim::disk::run(&SimOp::Remove(Str::lit("/f"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let _ = match rt::sim::disk::run(&SimOp::WriteFd {
                    fd,
                    bytes: vec![7, 7],
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let torn: Vec<u8> = rt::simfs_test_got(
                    match rt::sim::disk::run(&SimOp::ReadAt { fd, at: 0, len: 3 }) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                );
                let _ = match rt::sim::disk::run(&SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![4, 5, 6],
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let _ = match rt::sim::disk::run(&SimOp::Rename {
                    from: Str::lit("/f"),
                    to: Str::lit("/g"),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let pinned: Vec<u8> = rt::simfs_test_got(
                    match rt::sim::disk::run(&SimOp::ReadAt { fd, at: 0, len: 3 }) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                );
                let _ = match rt::sim::disk::run(&SimOp::Close(fd)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let want: Vec<u8> = vec![7, 7, 3];
                Ok(torn == rt::clone_vec(&want) && pinned == want)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            }
        };
        assert!(ok);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn unlocking_never_conflicts_and_a_freed_exclusive_lock_admits_the_next_descriptor() {
    rt::testing::check(|| {
        let codes: Vec<i32> = {
            let _layer_1 = rt::sim::SimDisk::provide();

            let a: i32 = rt::simfs_test_raw(&rt::sim::disk::run(&SimOp::Open {
                path: Str::lit("/lk"),
                how: OpenHow::ReadCreate,
            })?);
            let b: i32 = rt::simfs_test_raw(&rt::sim::disk::run(&SimOp::Open {
                path: Str::lit("/lk"),
                how: OpenHow::ReadCreate,
            })?);
            let ex: FlockMode = FlockMode::Exclusive;
            vec![
                rt::simfs_errno(&SimOp::Lock { fd: a, how: ex }),
                rt::simfs_errno(&SimOp::Lock { fd: b, how: ex }),
                rt::simfs_errno(&SimOp::Lock {
                    fd: b,
                    how: FlockMode::Unlock,
                }),
                rt::simfs_errno(&SimOp::Lock {
                    fd: a,
                    how: FlockMode::Unlock,
                }),
                rt::simfs_errno(&SimOp::Lock { fd: b, how: ex }),
            ]
        };
        assert!(
            codes[0] == 0
                && codes[1] == libc::EAGAIN
                && codes[2] == 0
                && codes[3] == 0
                && codes[4] == 0
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_cross_directory_rename_survives_a_crash_under_one_name_at_each_of_64_seeds() {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            assert_eq!(
                {
                    let _layer_2 = rt::sim::SimDisk::provide();

                    rt::simfs_cross(seed)
                },
                0
            );
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_directory_rename_survives_a_crash_as_one_name_with_its_whole_tree_at_each_of_64_seeds() {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            assert_eq!(
                {
                    let _layer_2 = rt::sim::SimDisk::provide();

                    rt::simfs_dir_move(seed)
                },
                0
            );
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_directory_rename_moves_the_tree_and_keeps_every_name_s_inode() {
    rt::testing::check(|| {
        let ok: bool = {
            let _layer_3 = rt::sim::SimDisk::provide();

            match 'try_1: {
                Ok({
                    let _layer_2 = rt::sys::SimFs::provide();

                    match rt::sys::fs::make_dir_all("/db/sub") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    match rt::simfs_put_file("/db/a", OpenHow::CreateNew, &vec![7], true) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let before: u64 = (match rt::sys::fs::stat("/db/a") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
                    .inode;
                    match rt::sys::fs::rename("/db", "/db2") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let after: u64 = (match rt::sys::fs::stat("/db2/a") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
                    .inode;
                    let gone: bool = !(match rt::sys::fs::exists("/db") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    });
                    after == before
                        && after != 0
                        && gone
                        && (match rt::sys::fs::read("/db2/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        }) == vec![7]
                })
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            }
        };
        assert!(ok);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn two_names_no_descriptor_ever_opened_still_carry_their_own_inode_never_a_shared_zero() {
    rt::testing::check(|| {
        let inodes: Vec<u64> = {
            let _layer_2 = rt::sim::SimDisk::provide();

            match 'try_1: {
                let _ = match rt::sim::disk::run(&SimOp::MakeDirAll(Str::lit("/a"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let _ = match rt::sim::disk::run(&SimOp::MakeDirAll(Str::lit("/b"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let one: u64 =
                    rt::simfs_test_meta(match rt::sim::disk::run(&SimOp::Stat(Str::lit("/a"))) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
                    .inode;
                let two: u64 =
                    rt::simfs_test_meta(match rt::sim::disk::run(&SimOp::Stat(Str::lit("/b"))) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
                    .inode;
                Ok(vec![one, two])
            } {
                Ok(v) => v,
                Err(IoError { .. }) => vec![0, 0],
            }
        };
        assert!(inodes[0] != 0 && inodes[1] != 0 && inodes[0] != inodes[1]);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn syncing_one_directory_lands_only_the_pending_renames_that_touch_it() {
    rt::testing::check(|| {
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
        let ok: bool = rt::simfs_test_ok(&mut fs, &SimOp::MakeDirAll(Str::lit("/a")))
            && rt::simfs_test_ok(&mut fs, &SimOp::MakeDirAll(Str::lit("/b")))
            && rt::simfs_test_ok(&mut fs, &SimOp::MakeDirAll(Str::lit("/c")))
            && rt::simfs_test_ok(&mut fs, &SimOp::MakeDirAll(Str::lit("/d")))
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/a/x"),
                    bytes: vec![1],
                },
            )
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/c/z"),
                    bytes: vec![2],
                },
            )
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/a/x"),
                    to: Str::lit("/b/y"),
                },
            )
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/c/z"),
                    to: Str::lit("/d/w"),
                },
            );
        let fd: i32 = match 'try_1: {
            Ok(rt::simfs_test_raw(
                &(match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::Open {
                        path: Str::lit("/b"),
                        how: OpenHow::Read,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }),
            ))
        } {
            Ok(v) => v,
            Err(IoError { .. }) => 0,
        };
        let synced: bool = rt::simfs_test_ok(&mut fs, &SimOp::Sync(fd));
        assert!(
            ok && synced
                && fs.disk.files.contains(&Str::lit("/b/y"))
                && !fs.disk.files.contains(&Str::lit("/a/x"))
        );
        assert!(
            fs.disk.files.contains(&Str::lit("/c/z"))
                && !fs.disk.files.contains(&Str::lit("/d/w"))
                && fs.pending.len() == 1
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_remove_forgets_the_bytes_of_every_inode_no_name_or_open_descriptor_still_reaches() {
    rt::testing::check(|| {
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
        let ok: bool = rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1],
            },
        ) && rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/g"),
                bytes: vec![2],
            },
        ) && rt::simfs_test_ok(&mut fs, &SimOp::Remove(Str::lit("/f")));
        assert!(ok && fs.files_by_id.len() == 1 && fs.synced.len() == 1);
        let tree: bool = rt::simfs_test_ok(&mut fs, &SimOp::MakeDirAll(Str::lit("/d")))
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/d/a"),
                    bytes: vec![1],
                },
            )
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/d/b"),
                    bytes: vec![2],
                },
            )
            && rt::simfs_test_ok(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/d/c"),
                    bytes: vec![3],
                },
            )
            && rt::simfs_test_ok(&mut fs, &SimOp::RemoveTree(Str::lit("/d")));
        assert!(
            tree && fs.files_by_id.len() == 1
                && fs.synced.len() == 1
                && !fs.ino.contains(&Str::lit("/d/a"))
                && !fs.ino.contains(&Str::lit("/d/b"))
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
/// The oracle that keeps `SimOp.Write` a whole-file replacement: a crash model that held those
/// bytes back until a later `fsync` would call a durable save torn, and this test goes red.
#[test]
#[cfg(test)]
fn a_whole_file_write_is_durable_the_moment_it_returns_a_crash_at_each_of_64_seeds_keeping_it() {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            assert!({
                let _layer_2 = rt::sim::SimDisk::provide();

                rt::simfs_write_kept(seed)
            });
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn syncing_a_subdir_inside_a_renamed_directory_lands_the_move_atomically_with_zero_orphans() {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            let ok: bool = {
                let _layer_5 = rt::sim::SimDisk::provide();

                match 'try_2: {
                    {
                        let _layer_3 = rt::sys::SimFs::provide();

                        match rt::sys::fs::make_dir_all("/db-old/sub") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::simfs_put_file("/db-old/a", OpenHow::CreateNew, &vec![1], true) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::simfs_put_file(
                            "/db-old/sub/b",
                            OpenHow::CreateNew,
                            &vec![2],
                            true,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::simfs_put_file("/db-old/sub", OpenHow::Read, &Vec::new(), true) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::simfs_put_file("/db-old", OpenHow::Read, &Vec::new(), true) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::rename("/db-old", "/db-new") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }
                    }
                    rt::sim::disk::crash(seed);
                    Ok({
                        let _layer_4 = rt::sys::SimFs::provide();

                        let old: bool = match rt::sys::fs::exists("/db-old") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        let new: bool = match rt::sys::fs::exists("/db-new") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        let old_files: bool = (match rt::sys::fs::exists("/db-old/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) || (match rt::sys::fs::exists("/db-old/sub/b") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        });
                        let new_files: bool = (match rt::sys::fs::exists("/db-new/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) || (match rt::sys::fs::exists("/db-new/sub/b") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        });
                        if old && !new {
                            !new_files && old_files
                        } else if new && !old {
                            !old_files && new_files
                        } else {
                            false
                        }
                    })
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
            assert!(ok);
        }
        // Explicit sync on renamed child dir and transitive file-then-dir rename.
        // Explicit sync on renamed child dir and transitive file-then-dir rename.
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
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::MakeDirAll(Str::lit("/src"))
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::MakeDirAll(Str::lit("/dst"))
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/src/f"),
                bytes: vec![9]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/src/f"),
                to: Str::lit("/dst/f")
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/dst"),
                to: Str::lit("/dst2")
            }
        ));
        let src_fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/src"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(src_fd)));
        assert!(
            fs.disk.dirs.contains(&Str::lit("/dst2"))
                && fs.disk.files.contains(&Str::lit("/dst2/f"))
                && !fs.disk.dirs.contains(&Str::lit("/dst"))
                && !fs.disk.files.contains(&Str::lit("/src/f"))
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn renaming_a_directory_into_its_own_subtree_fails_invalid_and_self_rename_is_a_no_op() {
    rt::testing::check(|| {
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
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::MakeDirAll(Str::lit("/a/b"))
        ));
        let self_sub: IoKind = match 'try_1: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Rename {
                    from: Str::lit("/a"),
                    to: Str::lit("/a/sub"),
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(self_sub, IoKind::Invalid));
        assert!(
            fs.live.dirs.contains(&Str::lit("/a")) && !fs.live.dirs.contains(&Str::lit("/a/sub"))
        );
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a"),
                to: Str::lit("/a")
            }
        ));
        assert!(fs.live.dirs.contains(&Str::lit("/a")) && fs.live.dirs.contains(&Str::lit("/a/b")));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_fault_rejects_u64_max_truncate_and_unlinked_fd_growth_without_overflow() {
    rt::testing::check(|| {
        let codes: Vec<i32> = {
            let _layer_1 = rt::sim::SimDisk::provide();

            rt::sim::disk::faults(SimFsFaults {
                eio_at: 0,
                space: 120,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            });
            let hundred: Vec<u8> = vec![7; 100];
            let fifty: Vec<u8> = vec![8; 50];
            let _ = rt::sim::disk::run(&SimOp::Write {
                path: Str::lit("/f"),
                bytes: hundred,
            })?;
            let fd: i32 = rt::simfs_test_raw(&rt::sim::disk::run(&SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::Append,
            })?);
            let c_huge: i32 = rt::simfs_errno(&SimOp::Truncate { fd, len: u64::MAX });
            let _ = rt::sim::disk::run(&SimOp::Remove(Str::lit("/f")))?;
            let c_unlinked: i32 = rt::simfs_errno(&SimOp::WriteFd { fd, bytes: fifty });
            rt::sim::disk::faults(SimFsFaults {
                eio_at: 0,
                space: u64::MAX,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            });
            let c_max_cap: i32 = rt::simfs_errno(&SimOp::Write {
                path: Str::lit("/g"),
                bytes: vec![1, 2],
            });
            vec![c_huge, c_unlinked, c_max_cap]
        };
        assert!(codes[0] == libc::ENOSPC && codes[1] == libc::ENOSPC && codes[2] == 0);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_rejects_paths_containing_embedded_nul_bytes_with_invalid() {
    rt::testing::check(|| {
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
        let ops: Vec<SimOp> = vec![
            SimOp::Read(Str::lit("/a\0b")),
            SimOp::Write {
                path: Str::lit("/a\0b"),
                bytes: vec![1],
            },
            SimOp::Exists(Str::lit("/a\0b")),
            SimOp::CreateDir(Str::lit("/a\0b")),
            SimOp::MakeDirAll(Str::lit("/a\0b")),
            SimOp::Open {
                path: Str::lit("/a\0b"),
                how: OpenHow::CreateNew,
            },
            SimOp::Rename {
                from: Str::lit("/a"),
                to: Str::lit("/b\0c"),
            },
            SimOp::Stat(Str::lit("/a\0b")),
            SimOp::Resolve(Str::lit("/a\0b")),
        ];
        for op in ops.iter() {
            let kind: IoKind = match 'try_2: {
                let _ = match rt::sim::sim_fs_run(&mut fs, op) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(kind, IoKind::Invalid));
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_tracks_symlinks_across_sync_open_write_and_cross_dir_rename_without_dual_entries() {
    rt::testing::check(|| {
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
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::MakeDirAll(Str::lit("/a"))
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::MakeDirAll(Str::lit("/b"))
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/target"),
                bytes: vec![42]
            }
        ));
        rt::sim::mem_tree_symlink(&mut fs.live, "/a/ln", "/target")?;
        // Open CreateNew on a symlink must fail Exists and never create a dual file entry.
        // Open CreateNew on a symlink must fail Exists and never create a dual file entry.
        let ex: IoKind = match 'try_1: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/a/ln"),
                    how: OpenHow::CreateNew,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(ex, IoKind::Exists) && !fs.live.files.contains(&Str::lit("/a/ln")));
        // ReadWriteCreateNoFollow is the kernel's O_NOFOLLOW (ELOOP reads as Invalid) and never
        // follows the link, while the plain ReadWriteCreate still resolves it.
        // ReadWriteCreateNoFollow is the kernel's O_NOFOLLOW (ELOOP reads as Invalid) and never
        // follows the link, while the plain ReadWriteCreate still resolves it.
        let nl: IoKind = match 'try_2: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/a/ln"),
                    how: OpenHow::ReadWriteCreateNoFollow,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(nl, IoKind::Invalid) && !fs.live.files.contains(&Str::lit("/a/ln")));
        let rnl: IoKind = match 'try_3: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/a/ln"),
                    how: OpenHow::ReadNonBlockNoFollow,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(rnl, IoKind::Invalid));
        assert_eq!(
            rt::sys::open_flags(OpenHow::ReadWriteNoFollow),
            (rt::os::O_RDWR | rt::os::o_nofollow())
        );
        assert_eq!(
            rt::sys::open_flags(OpenHow::WriteOnlyNoFollow),
            (rt::os::O_WRONLY | rt::os::o_nofollow())
        );
        let rwnl: IoKind = match 'try_4: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/a/ln"),
                    how: OpenHow::ReadWriteNoFollow,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(rwnl, IoKind::Invalid) && !fs.live.files.contains(&Str::lit("/a/ln")));
        let rwnl_miss: IoKind = match 'try_5: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/a/missing"),
                    how: OpenHow::ReadWriteNoFollow,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(IoKind::Invalid)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(
            matches!(rwnl_miss, IoKind::NotFound)
                && !fs.live.files.contains(&Str::lit("/a/missing"))
        );
        let rwnl_ok: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/target"),
                how: OpenHow::ReadWriteNoFollow,
            },
        )?);
        assert!(rwnl_ok > 2);
        let followed: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a/ln"),
                how: OpenHow::ReadWriteCreate,
            },
        )?);
        assert!(followed > 2);
        // Syncing /a lands the symlink on disk.
        // Syncing /a lands the symlink on disk.
        let da: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(da)));
        assert!(fs.disk.links.contains(&Str::lit("/a/ln")));
        // Stat binds an inode on the symlink; cross-dir rename must land as a symlink, not an empty file.
        // Stat binds an inode on the symlink; cross-dir rename must land as a symlink, not an empty file.
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a/ln")))?;
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/ln"),
                to: Str::lit("/b/ln")
            }
        ));
        let db: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(db)));
        assert!(
            fs.disk.links.contains(&Str::lit("/b/ln"))
                && !fs.disk.files.contains(&Str::lit("/b/ln"))
                && !fs.disk.links.contains(&Str::lit("/a/ln"))
        );
        // Atomic Write over a symlink replaces it with a regular file (no dual entry).
        // Atomic Write over a symlink replaces it with a regular file (no dual entry).
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/b/ln"),
                bytes: vec![7]
            }
        ));
        assert!(
            fs.live.files.contains(&Str::lit("/b/ln"))
                && !fs.live.links.contains(&Str::lit("/b/ln"))
        );
        assert!(
            fs.disk.files.contains(&Str::lit("/b/ln"))
                && !fs.disk.links.contains(&Str::lit("/b/ln"))
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn openhow_writeonlynofollow_opens_existing_files_write_only_and_refuses_links_dirs_and_missing_paths_on_simfs()
 {
    rt::testing::check(|| {
        assert_eq!(
            rt::sys::open_flags(OpenHow::WriteOnlyNoFollow),
            (rt::os::O_WRONLY | rt::os::o_nofollow())
        );
        {
            let _layer_6 = rt::sim::SimDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();

            rt::sys::fs::make_dir_all("/swo")?;
            rt::sys::fs::write("/swo/target", &vec![97, 98, 99, 100, 101, 102])?;
            rt::sys::fs::symlink("/swo/target", "/swo/live")?;
            rt::sys::fs::symlink("/swo/absent", "/swo/dead")?;
            rt::sys::fs::create_dir("/swo/dir")?;
            // Live and dangling symlinks fail Invalid without following or creating anything.
            // Live and dangling symlinks fail Invalid without following or creating anything.
            let live_kind: IoKind = match 'try_1: {
                let live_fd: Fd = match rt::sys::fs::open("/swo/live", OpenHow::WriteOnlyNoFollow) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                rt::sys::close_quiet(live_fd);
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(live_kind, IoKind::Invalid));
            assert!(rt::sys::fs::read("/swo/target")? == vec![97, 98, 99, 100, 101, 102]);
            let dead_kind: IoKind = match 'try_2: {
                let dead_fd: Fd = match rt::sys::fs::open("/swo/dead", OpenHow::WriteOnlyNoFollow) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                rt::sys::close_quiet(dead_fd);
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(dead_kind, IoKind::Invalid) && !rt::sys::fs::exists("/swo/absent")?);
            // Missing path fails NotFound without creating it.
            // Missing path fails NotFound without creating it.
            let miss_kind: IoKind = match 'try_3: {
                let miss_fd: Fd =
                    match rt::sys::fs::open("/swo/missing", OpenHow::WriteOnlyNoFollow) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                rt::sys::close_quiet(miss_fd);
                Ok(IoKind::Invalid)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(miss_kind, IoKind::NotFound) && !rt::sys::fs::exists("/swo/missing")?);
            // Directory fails IsDir.
            // Directory fails IsDir.
            let dir_kind: IoKind = match 'try_4: {
                let dir_fd: Fd = match rt::sys::fs::open("/swo/dir", OpenHow::WriteOnlyNoFollow) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                rt::sys::close_quiet(dir_fd);
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(dir_kind, IoKind::IsDir));
            // Opening an existing file is non-mutating; writes overwrite without truncating, reads fail.
            // Opening an existing file is non-mutating; writes overwrite without truncating, reads fail.
            let _ = rt::sim::disk::run(&SimOp::Cut {
                at: 0,
                before: false,
            })?;
            let fd: Fd = rt::sys::fs::open("/swo/target", OpenHow::WriteOnlyNoFollow)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            assert!(matches!(
                rt::sim::disk::run(&SimOp::CutState)?,
                SimOut::Cut {
                    edges: 0,
                    hit: false
                }
            ));
            rt::sys::fs::write_all(fd, &[88, 89])?;
            let mut buf: Bytes = Bytes::new();
            let read_kind: IoKind = match 'try_5: {
                let _ = match rt::sys::fs::read_some(fd, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(read_kind, IoKind::Invalid) && buf.is_empty());
            assert!(rt::sys::fs::read("/swo/target")? == vec![88, 89, 99, 100, 101, 102]);
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn open_directory_fd_follows_renames_for_statfd_and_sync() {
    rt::testing::check(|| {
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
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::MakeDirAll(Str::lit("/old"))
        ));
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/old"),
                how: OpenHow::Read,
            },
        )?);
        let before: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::StatFd(dfd))?).inode;
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/old"),
                to: Str::lit("/new")
            }
        ));
        let after: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::StatFd(dfd))?).inode;
        assert!(after == before && after != 0);
        let ffd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/new/x"),
                how: OpenHow::CreateNew,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: ffd,
                bytes: vec![5]
            }
        ));
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(ffd)));
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(dfd)));
        assert!(
            fs.disk.dirs.contains(&Str::lit("/new"))
                && fs.disk.files.contains(&Str::lit("/new/x"))
                && !fs.disk.dirs.contains(&Str::lit("/old"))
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_recreating_a_renamed_dir_and_writing_inside_never_leaves_orphan_files_or_ghost_dirs_on_crash()
 {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            let ok: bool = {
                let _layer_5 = rt::sim::SimDisk::provide();

                match 'try_2: {
                    {
                        let _layer_3 = rt::sys::SimFs::provide();

                        match rt::sys::fs::create_dir("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::write("/a/old", &vec![1, 2]) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::rename("/a", "/b") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::create_dir("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::write("/a/new", &vec![3, 4]) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }
                    }
                    rt::sim::disk::crash(seed);
                    Ok({
                        let _layer_4 = rt::sys::SimFs::provide();

                        (match rt::sys::fs::exists("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) && (match rt::sys::fs::exists("/b") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) && (match rt::sys::fs::list("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        })
                        .len()
                            == 1
                            && (match rt::sys::fs::read("/a/new") {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }) == vec![3, 4]
                            && (match rt::sys::fs::read("/b/old") {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }) == vec![1, 2]
                    })
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
            assert!(ok);
        }
        // Unrelated CreateDir after unsynced dir rename must NOT leak a ghost copy of the rename target.
        // Unrelated CreateDir after unsynced dir rename must NOT leak a ghost copy of the rename target.
        for seed in 0u64..64 {
            let ok: bool = {
                let _layer_10 = rt::sim::SimDisk::provide();

                match 'try_7: {
                    {
                        let _layer_8 = rt::sys::SimFs::provide();

                        match rt::sys::fs::create_dir("/old") {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        match rt::sys::fs::write("/old/f", &vec![7]) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        match rt::sys::fs::rename("/old", "/new") {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        match rt::sys::fs::create_dir("/unrelated") {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        }
                    }
                    rt::sim::disk::crash(seed);
                    Ok({
                        let _layer_9 = rt::sys::SimFs::provide();

                        let ho: bool = match rt::sys::fs::exists("/old") {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        let hn: bool = match rt::sys::fs::exists("/new") {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        let hu: bool = match rt::sys::fs::exists("/unrelated") {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        hu && (ho != hn)
                            && (if ho {
                                (match rt::sys::fs::read("/old/f") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_7 Err(e),
                                }) == vec![7]
                            } else {
                                (match rt::sys::fs::read("/new/f") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_7 Err(e),
                                }) == vec![7]
                            })
                    })
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
            assert!(ok);
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_cross_dir_file_move_followed_by_parent_dir_rename_or_remove_never_loses_durable_file_on_crash()
 {
    rt::testing::check(|| {
        for seed in 0u64..64 {
            // Case 1: rename /a/x -> /b/y, then rename /a -> /a2, sync /a2, crash.
            // Case 1: rename /a/x -> /b/y, then rename /a -> /a2, sync /a2, crash.
            let ok1: bool = {
                let _layer_5 = rt::sim::SimDisk::provide();

                match 'try_2: {
                    {
                        let _layer_3 = rt::sys::SimFs::provide();

                        match rt::sys::fs::create_dir("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::create_dir("/b") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::write("/a/x", &vec![9, 8, 7]) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::rename("/a/x", "/b/y") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::sys::fs::rename("/a", "/a2") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        match rt::simfs_put_file("/a2", OpenHow::Read, &Vec::new(), true) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }
                    }
                    rt::sim::disk::crash(seed);
                    Ok({
                        let _layer_4 = rt::sys::SimFs::provide();

                        (match rt::sys::fs::exists("/b/y") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) && (match rt::sys::fs::read("/b/y") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == vec![9, 8, 7]
                            && !(match rt::sys::fs::exists("/a/x") {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            })
                            && !(match rt::sys::fs::exists("/a2/x") {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            })
                    })
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
            assert!(ok1);
            // Case 2: rename /a/x -> /b/y, then remove empty /a, sync /, crash.
            // Case 2: rename /a/x -> /b/y, then remove empty /a, sync /, crash.
            let ok2: bool = {
                let _layer_9 = rt::sim::SimDisk::provide();

                match 'try_6: {
                    {
                        let _layer_7 = rt::sys::SimFs::provide();

                        match rt::sys::fs::create_dir("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match rt::sys::fs::create_dir("/b") {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match rt::sys::fs::write("/a/x", &vec![4, 5]) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match rt::sys::fs::rename("/a/x", "/b/y") {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match rt::sys::fs::remove("/a") {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match rt::simfs_put_file("/", OpenHow::Read, &Vec::new(), true) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }
                    }
                    rt::sim::disk::crash(seed);
                    Ok({
                        let _layer_8 = rt::sys::SimFs::provide();

                        (match rt::sys::fs::exists("/b/y") {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) && (match rt::sys::fs::read("/b/y") {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == vec![4, 5]
                            && !(match rt::sys::fs::exists("/a") {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            })
                    })
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
            assert!(ok2);
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_cross_dir_symlink_rename_is_atomic_without_prior_stat_fd_permissions_truncate_limit_hole_write_and_close_prune()
 {
    rt::testing::check(|| {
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
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::CreateDir(Str::lit("/a"))
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::CreateDir(Str::lit("/b"))
        ));
        rt::sim::mem_tree_symlink(&mut fs.live, "/a/ln", "/target")?;
        let da: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(da)));
        // Rename symlink WITHOUT calling Stat first.
        // Rename symlink WITHOUT calling Stat first.
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/ln"),
                to: Str::lit("/b/ln")
            }
        ));
        let db: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Sync(db)));
        assert!(
            fs.disk.links.contains(&Str::lit("/b/ln"))
                && !fs.disk.links.contains(&Str::lit("/a/ln"))
        );
        // CreateNew on dir fails Exists; reading dir fd fails IsDir; reading write-only fd fails Invalid.
        // CreateNew on dir fails Exists; reading dir fd fails IsDir; reading write-only fd fails Invalid.
        assert!(
            (match 'try_1: {
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::Open {
                        path: Str::lit("/a"),
                        how: OpenHow::CreateNew,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Exists,
            })
        );
        assert!(
            (match 'try_2: {
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::ReadAt {
                        fd: da,
                        at: 0,
                        len: 1,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::IsDir,
            })
        );
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/w"),
                how: OpenHow::Truncate,
            },
        )?);
        assert!(
            (match 'try_3: {
                let _ = match rt::sim::sim_fs_run(&mut fs, &SimOp::ReadSome(wfd)) {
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
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::ReadAt {
                        fd: wfd,
                        at: 0,
                        len: 1,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        // Uncapped Truncate past MAX_FILE_LEN fails Invalid without OOM/hang.
        // Uncapped Truncate past MAX_FILE_LEN fails Invalid without OOM/hang.
        assert!(
            (match 'try_5: {
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::Truncate {
                        fd: wfd,
                        len: rt::sys::MAX_FILE_LEN + 1,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        // Write after truncate past EOF zero-fills the gap (POSIX hole semantics).
        // Write after truncate past EOF zero-fills the gap (POSIX hole semantics).
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: vec![1, 2, 3, 4]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Truncate { fd: wfd, len: 1 }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: vec![9]
            }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/w")))?)
                == vec![1, 0, 0, 0, 9]
        );
        // Closing an unlinked file descriptor prunes its bytes immediately.
        // Closing an unlinked file descriptor prunes its bytes immediately.
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Remove(Str::lit("/w"))));
        assert_eq!(fs.files_by_id.len(), 1);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(wfd)));
        assert!(fs.files_by_id.len() == 0 && fs.synced.len() == 0);
        // ReadAt past MAX_FILE_LEN fails Invalid.
        // ReadAt past MAX_FILE_LEN fails Invalid.
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/r"),
                bytes: vec![5]
            }
        ));
        let rfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/r"),
                how: OpenHow::Read,
            },
        )?);
        assert!(
            (match 'try_6: {
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::ReadAt {
                        fd: rfd,
                        at: rt::sys::MAX_FILE_LEN + 1,
                        len: 0,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(rfd)));
        // Directory rename error kinds & empty-dir replacement.
        // Directory rename error kinds & empty-dir replacement.
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::CreateDir(Str::lit("/d1"))
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/d1/k"),
                bytes: vec![6]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::CreateDir(Str::lit("/d_empty"))
        ));
        assert!(
            (match 'try_7: {
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::Rename {
                        from: Str::lit("/d1"),
                        to: Str::lit("/r"),
                    },
                ) {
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
                let _ = match rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::Rename {
                        from: Str::lit("/d_empty"),
                        to: Str::lit("/d1"),
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotEmpty,
            })
        );
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/d1"),
                to: Str::lit("/d_empty")
            }
        ));
        assert!(
            !fs.live.dirs.contains(&Str::lit("/d1"))
                && rt::simfs_test_got(rt::sim::sim_fs_run(
                    &mut fs,
                    &SimOp::Read(Str::lit("/d_empty/k"))
                )?) == vec![6]
        );
        // Two unlinked open fds cannot jointly exceed the space cap.
        // Two unlinked open fds cannot jointly exceed the space cap.
        let mut cap_fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 100,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let u1: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut cap_fs,
            &SimOp::Open {
                path: Str::lit("/u1"),
                how: OpenHow::Truncate,
            },
        )?);
        let u2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut cap_fs,
            &SimOp::Open {
                path: Str::lit("/u2"),
                how: OpenHow::Truncate,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut cap_fs,
            &SimOp::WriteFd {
                fd: u1,
                bytes: vec![1; 60]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut cap_fs,
            &SimOp::Remove(Str::lit("/u1"))
        ));
        let enospc_r: Result<bool, IoError> = match 'try_9: {
            let _ = match rt::sim::sim_fs_run(
                &mut cap_fs,
                &SimOp::WriteFd {
                    fd: u2,
                    bytes: vec![2; 60],
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(Ok(false))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        let enospc: bool = match enospc_r {
            Ok(..) => false,
            Err(error) => match error {
                IoError {
                    kind: IoKind::Other(code),
                    ..
                } => code == libc::ENOSPC,
                _ => false,
            },
        };
        assert!(enospc);
        assert!(rt::simfs_test_ok(&mut cap_fs, &SimOp::Close(u1)));
        assert!(rt::simfs_test_ok(
            &mut cap_fs,
            &SimOp::WriteFd {
                fd: u2,
                bytes: vec![2; 60]
            }
        ));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_tape_driven_faults_and_crash_replay_identically_from_recorded_draws() {
    rt::testing::check(|| {
        let mut t1: Tape = Tape::fresh(77);
        let f1: SimFsFaults = rt::sim::sim_fs_faults_from(&mut t1, 5, 1024);
        let mut t_zero: Tape = Tape::replaying(&[0, 0]);
        let f_zero: SimFsFaults = rt::sim::sim_fs_faults_from(&mut t_zero, 5, 1024);
        assert!(f_zero.eio_at == 0 && f_zero.space == 0);
        let mut t2: Tape = Tape::replaying_strict(&t1.draws);
        let f2: SimFsFaults = rt::sim::sim_fs_faults_from(&mut t2, 5, 1024);
        assert!(f1.eio_at == f2.eio_at && f1.space == f2.space);
        assert!(matches!(rt::tape::check_exact(&t2), None));
        let mut ct1: Tape = Tape::fresh(19);
        let out1: Vec<u8> = rt::simfs_tape_crash_run(&mut ct1);
        let mut ct2: Tape = Tape::replaying_strict(&ct1.draws);
        let out2: Vec<u8> = rt::simfs_tape_crash_run(&mut ct2);
        assert!(out1 == out2 && out1.len() == 4);
        assert!(matches!(rt::tape::check_exact(&ct2), None));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn p1_2_simfs_fs_write_atomic_stays_pure_deterministic_and_vm_runnable() {
    fn run(seed: u64) -> TestResult {
        let b: u8 = (seed & 0xFF) as u8;
        {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();

            rt::test::verify_write_atomic_contract("")?;
            assert!(rt::sys::fs::temp_seed("a") == (0, 0));
            rt::sys::fs::make_dir_all("/w")?;
            rt::sys::fs::write_atomic("/w/a", &[b, 1, 2])?;
            assert!(rt::sys::fs::read("/w/a")? == vec![b, 1, 2]);
            rt::sys::fs::write_atomic("/w/a", &[b, 9])?;
            assert!(rt::sys::fs::read("/w/a")? == vec![b, 9]);
            let entries: Vec<DirEntry> = rt::sys::fs::list("/w")?;
            assert!(entries.len() == 1 && entries[0].name == "a");
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_satisfies_the_shared_fs_copy_contract() {
    rt::testing::check(|| {
        let _layer_1 = rt::sim::SimDisk::provide();
        let _layer_2 = rt::sys::SimFs::provide();

        rt::test::verify_copy_contract("")?;
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_fs_copy_file_rejects_a_real_symlink_at_either_end_and_leaves_target_intact_on_mid_copy_fault()
 {
    rt::testing::check(|| {
        // 1. Real symlink planted in SimFs.live via MemFs.symlink is rejected at both ends.
        // 1. Real symlink planted in SimFs.live via MemFs.symlink is rejected at both ends.
        {
            let _layer_3 = rt::SimSymDisk::provide();
            let _layer_4 = rt::sys::SimFs::provide();

            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::copy_file("/sym", "/out") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) =>
                        matches!(kind, IoKind::Invalid) && path == "/sym",
                })
            );
            assert!(
                (match 'try_2: {
                    let _ = match rt::sys::fs::copy_file("/real", "/sym") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) =>
                        matches!(kind, IoKind::Invalid) && path == "/sym",
                })
            );
            assert!(rt::sys::fs::read("/real")? == vec![7, 8]);
            assert!(!rt::sys::fs::exists("/out")?);
        }
        // 2. Mid-copy ENOSPC fault during SimOp.Write preserves previous destination bytes.
        // 2. Mid-copy ENOSPC fault during SimOp.Write preserves previous destination bytes.
        {
            let _layer_6 = rt::sim::SimDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/src", &vec![9, 9, 9])?;
            rt::sys::fs::write("/dst", &vec![1, 2])?;
            rt::sim::disk::faults(SimFsFaults {
                eio_at: 0,
                space: 5,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            });
            let failed: bool = match 'try_5: {
                let _ = match rt::sys::fs::copy_file("/src", "/dst") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError {
                    kind: IoKind::Other(code),
                    ..
                }) => code == libc::ENOSPC,
                Err(IoError { .. }) => false,
            };
            rt::sim::disk::faults(SimFsFaults {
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
            assert!(failed);
            assert!(rt::sys::fs::read("/dst")? == vec![1, 2]);
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_write_at_writes_at_offset_without_moving_cursor_stays_dirty_until_sync_and_enforces_ebadf_invalid_isdir()
 {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sim::SimDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();

            rt::sys::fs::make_dir_all("/d")?;
            rt::sys::fs::write("/d/f", &vec![10, 20, 30, 40])?;
            {
                let fd: Fd = rt::sys::fs::open("/d/f", OpenHow::ReadWrite)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                // Write 1 byte sequentially to advance cursor to 1.
                // Write 1 byte sequentially to advance cursor to 1.
                rt::sys::fs::write_all(fd, &[11])?;
                // Positional write_at at offset 5 zero-fills gap 4 and does NOT move cursor from 1.
                // Positional write_at at offset 5 zero-fills gap 4 and does NOT move cursor from 1.
                assert_eq!(rt::sys::fs::write_at(fd, 5, &[99, 98])?, 2);
                // Next sequential write_all lands at offset 1.
                // Next sequential write_all lands at offset 1.
                rt::sys::fs::write_all(fd, &[22])?;
                assert!(rt::sys::fs::read("/d/f")? == vec![11, 22, 30, 40, 0, 99, 98]);
                // Validation: Read -> EBADF, Append -> Invalid, Dir -> IsDir, > MAX_FILE_LEN -> Invalid.
                // Validation: Read -> EBADF, Append -> Invalid, Dir -> IsDir, > MAX_FILE_LEN -> Invalid.
                let ro_ebadf: bool = {
                    let ro: Fd = rt::sys::fs::open("/d/f", OpenHow::Read)?;
                    let _ro_guard = Scoped::new(ro, rt::sys::close_quiet);
                    match 'try_1: {
                        let _ = match rt::sys::fs::write_at(ro, 0, &[1]) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError {
                            kind: IoKind::Other(code),
                            ..
                        }) => code == libc::EBADF,
                        Err(IoError { .. }) => false,
                    }
                };
                let ap_inv: bool = {
                    let ap: Fd = rt::sys::fs::open("/d/f", OpenHow::Append)?;
                    let _ap_guard = Scoped::new(ap, rt::sys::close_quiet);
                    match 'try_2: {
                        let _ = match rt::sys::fs::write_at(ap, 0, &[1]) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                    }
                };
                let (dir_err, dir_wa_err): (bool, bool) = {
                    let dfd: Fd = rt::sys::fs::open("/d", OpenHow::Read)?;
                    let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
                    let e1: bool = match 'try_3: {
                        let _ = match rt::sys::fs::write_at(dfd, 0, &[1]) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => matches!(kind, IoKind::IsDir),
                    };
                    let e2: bool = match 'try_4: {
                        match rt::sys::fs::write_all(dfd, &[1]) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => matches!(kind, IoKind::IsDir),
                    };
                    (e1, e2)
                };
                let ov_err: bool = match 'try_5: {
                    let _ = match rt::sys::fs::write_at(fd, rt::sys::MAX_FILE_LEN + 1, &[1]) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                };
                assert!(ro_ebadf && ap_inv && dir_err && dir_wa_err && ov_err);
                // Sync makes write_at durable across crash; subsequent unsynced write_at is dirty.
                // Sync makes write_at durable across crash; subsequent unsynced write_at is dirty.
                rt::sys::fs::sync(fd, SyncMode::Stable)?;
                assert_eq!(rt::sys::fs::write_at(fd, 0, &[77])?, 1);
            }
            let mut tape: Tape = Tape::replaying(&[0, 0, 0, 0]);
            rt::sim::disk::crash_from(&mut tape);
            assert!(rt::sys::fs::read("/d/f")? == vec![11, 22, 30, 40, 0, 99, 98]);
            rt::test::verify_write_at_contract("")?;
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_clears_byte_range_locks_on_crash_and_satisfies_the_shared_lock_contract() {
    rt::testing::check(|| {
        let _layer_2 = rt::sim::SimDisk::provide();

        {
            let _layer_1 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/crash_lock", &vec![0, 0, 0, 0])?;
            let leaked: Fd = rt::sys::fs::open("/crash_lock", OpenHow::ReadWrite)?;
            let leaked_raw: i32 = rt::os::into_raw(leaked);
            let leaked_ref: Fd = rt::os::from_raw(leaked_raw);
            rt::sys::fs::lock(leaked_ref, FlockMode::RangeExclusive { start: 128, len: 1 })?;
            let mut tape: Tape = Tape::replaying(&[1, 1, 1, 1]);
            rt::sim::disk::crash_from(&mut tape);
            let fresh: Fd = rt::sys::fs::open("/crash_lock", OpenHow::Read)?;
            let _fresh_guard = Scoped::new(fresh, rt::sys::close_quiet);
            rt::sys::fs::lock(fresh, FlockMode::RangeTestExclusive { start: 128, len: 1 })?;
            rt::test::verify_range_lock_contract("")?;
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_cut_sweep_passes_fs_write_durable_at_every_write_sync_and_rename_cut_edge() {
    rt::testing::check(|| {
        let sweep: CutSweep = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();
            let _layer_3 = rt::DurableCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sweep.baseline());
        assert!(sweep.passed());
        assert!(sweep.edges() >= 4 && sweep.checks() > sweep.edges() * 2);
        let (bad_at, bad_before): (u64, bool) = sweep.first_bad();
        assert!(bad_at == 0 && !bad_before);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_cut_sweep_rejects_an_in_place_truncate_and_write() {
    rt::testing::check(|| {
        let sweep: CutSweep = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();
            let _layer_3 = rt::InplaceCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sweep.baseline());
        assert!(!sweep.passed());
        assert!(sweep.edges() >= 1);
        let (bad_at, _before): (u64, bool) = sweep.first_bad();
        assert!(bad_at > 0);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_cut_sweep_rejects_a_rename_without_a_file_or_directory_sync() {
    rt::testing::check(|| {
        let sweep: CutSweep = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();
            let _layer_3 = rt::RenameCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sweep.baseline());
        assert!(!sweep.passed());
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_cut_sweep_preserves_post_completion_first_bad_when_later_edge_checks_also_fail() {
    rt::testing::check(|| {
        let sweep: CutSweep = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();
            let _layer_3 = rt::PostAndEdgeFailCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sweep.baseline());
        assert!(!sweep.passed());
        assert!(sweep.edges() >= 1);
        assert_eq!(
            sweep.checks(),
            rt::sim::CUT_CRASH_SEEDS * (1 + 2 * sweep.edges())
        );
        let (bad_at, bad_before): (u64, bool) = sweep.first_bad();
        assert!(bad_at == 0 && bad_before);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn a_fired_cut_freezes_further_mutations_so_a_temp_file_survives_the_crash() {
    rt::testing::check(|| {
        let _layer_4 = rt::sim::SimDisk::provide();
        let _layer_5 = rt::sys::SimFs::provide();

        let _ = rt::sim::disk::run(&SimOp::Reset)?;
        let _ = rt::sim::disk::run(&SimOp::MakeDirAll(Str::lit("/db")))?;
        let _ = rt::sim::disk::run(&SimOp::Write {
            path: Str::lit("/db/tmp"),
            bytes: vec![7],
        })?;
        let _ = rt::sim::disk::run(&SimOp::Cut {
            at: 1,
            before: false,
        })?;
        let write_blocked: bool = match 'try_1: {
            let _ = match rt::sim::disk::run(&SimOp::Write {
                path: Str::lit("/db/other"),
                bytes: vec![8],
            }) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Other(code),
                ..
            }) => code == rt::sim::CUT_ERRNO,
            Err(IoError { .. }) => false,
        };
        assert!(write_blocked);
        let remove_blocked: bool = match 'try_2: {
            let _ = match rt::sim::disk::run(&SimOp::Remove(Str::lit("/db/tmp"))) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Other(code),
                ..
            }) => code == rt::sim::CUT_ERRNO,
            Err(IoError { .. }) => false,
        };
        assert!(remove_blocked);
        let open_blocked: bool = match 'try_3: {
            let _ = match rt::sim::disk::run(&SimOp::Open {
                path: Str::lit("/db/new"),
                how: OpenHow::ReadWriteCreate,
            }) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Other(code),
                ..
            }) => code == rt::sim::CUT_ERRNO,
            Err(IoError { .. }) => false,
        };
        assert!(open_blocked);
        let _ = rt::sim::disk::run(&SimOp::CutCrash(0))?;
        assert!(rt::sys::fs::exists("/db/tmp")?);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_openhow_readnonblock_is_non_mutating_matches_read_permissions_and_supports_fs_read_regular_bounded()
 {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sim::SimDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();

            let _ = rt::sim::disk::run(&SimOp::Reset)?;
            rt::sys::fs::make_dir_all("/nb_sim")?;
            rt::sys::fs::write("/nb_sim/f.bin", &vec![4, 5, 6])?;
            // Arm cut tracking: ReadNonBlock opens must record zero mutating edges.
            // Arm cut tracking: ReadNonBlock opens must record zero mutating edges.
            let _ = rt::sim::disk::run(&SimOp::Cut {
                at: 0,
                before: false,
            })?;
            // Missing file fails NotFound and does not create an empty entry.
            // Missing file fails NotFound and does not create an empty entry.
            assert!(
                (match 'try_1: {
                    let f: Fd = match rt::sys::fs::open("/nb_sim/missing", OpenHow::ReadNonBlock) {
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
            assert!(!rt::sys::fs::exists("/nb_sim/missing")?);
            // Directory opens read-only with ReadNonBlock just like Read.
            // Directory opens read-only with ReadNonBlock just like Read.
            let dfd: Fd = rt::sys::fs::open("/nb_sim", OpenHow::ReadNonBlock)?;
            let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
            assert!(matches!(rt::sys::fs::stat_fd(dfd)?.kind, FileKind::Dir));
            // File descriptor opened with ReadNonBlock reads, allows shared range locks, and refuses writes/truncation/exclusive range locks.
            // File descriptor opened with ReadNonBlock reads, allows shared range locks, and refuses writes/truncation/exclusive range locks.
            let rfd: Fd = rt::sys::fs::open_os(
                &rt::OsPath::from_str("/nb_sim/f.bin"),
                OpenHow::ReadNonBlock,
            )?;
            let _rfd_guard = Scoped::new(rfd, rt::sys::close_quiet);
            let mut buf: Bytes = Bytes::new();
            let n: u64 = rt::sys::fs::read_some(rfd, &mut buf)?;
            assert!(n == 3 && rt::bytes::eq(&buf, &[4, 5, 6]));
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
            let bounded: Bytes = rt::sys::fs::read_regular_bounded("/nb_sim/f.bin", 3)?;
            assert!(rt::bytes::eq(&bounded, &[4, 5, 6]));
            assert!(matches!(
                rt::sim::disk::run(&SimOp::CutState)?,
                SimOut::Cut {
                    edges: 0,
                    hit: false
                }
            ));
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_crash_and_crash_from_produce_512b_sector_subset_single_sector_tear_and_zeroed_extension()
{
    rt::testing::check(|| {
        let base: Vec<u8> = rt::simfs_test_fill(2048, 0x11);
        let cur: Vec<u8> = rt::simfs_test_fill(2048, 0x22);
        let mut saw_base: bool = false;
        let mut saw_cur: bool = false;
        let mut saw_reorder: bool = false;
        let mut saw_tear: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&base, &cur)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            assert_eq!(got.len() as u64, 2048);
            if got == base {
                saw_base = true;
            } else if got == cur {
                saw_cur = true;
            } else if rt::simfs_test_reorder(&got, 4, 0x11, 0x22) {
                saw_reorder = true;
            } else if rt::simfs_test_single_tear(&got, 4, 0x11, 0x22) {
                saw_tear = true;
            }
        }
        assert!(saw_base && saw_cur && saw_reorder && saw_tear);
        let ext_base: Vec<u8> = rt::simfs_test_fill(512, 0x33);
        let mut ext_cur: Vec<u8> = rt::clone_vec(&ext_base);
        rt::append_move(&mut ext_cur, rt::simfs_test_fill(1024, 0x44));
        let mut ext_zero: Vec<u8> = rt::clone_vec(&ext_base);
        rt::append_move(&mut ext_zero, rt::simfs_test_fill(1024, 0x00));
        let mut saw_zero_ext: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&ext_base, &ext_cur)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            if got == ext_zero {
                saw_zero_ext = true;
            }
        }
        assert!(saw_zero_ext);
        // Shrinking never fabricates zero bytes in the retained base tail.
        // Shrinking never fabricates zero bytes in the retained base tail.
        let big: Vec<u8> = rt::simfs_test_fill(1024, 0x55);
        let small: Vec<u8> = rt::simfs_test_fill(512, 0x66);
        for seed in 0u64..64 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&big, &small)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            for &b in got.iter() {
                assert!(b != 0);
            }
        }
        // Tape-driven crash hits all three new modes and replays identically.
        // Tape-driven crash hits all three new modes and replays identically.
        let mut tape_reorder: bool = false;
        let mut tape_tear: bool = false;
        for seed in 0u64..128 {
            let mut t1: Tape = Tape::fresh(seed);
            let mut f1: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&base, &cur)?;
            rt::sim::sim_fs_crash_from(&mut f1, &mut t1);
            let g1: Vec<u8> = rt::simfs_test_read_f(&mut f1)?;
            let hit_r: bool = !tape_reorder && rt::simfs_test_reorder(&g1, 4, 0x11, 0x22);
            let hit_t: bool = !tape_tear && rt::simfs_test_single_tear(&g1, 4, 0x11, 0x22);
            if hit_r || hit_t {
                let mut t2: Tape = Tape::replaying_strict(&t1.draws);
                let mut f2: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&base, &cur)?;
                rt::sim::sim_fs_crash_from(&mut f2, &mut t2);
                assert!(rt::simfs_test_read_f(&mut f2)? == g1);
                assert!(matches!(rt::tape::check_exact(&t2), None));
                if hit_r {
                    tape_reorder = true;
                }
                if hit_t {
                    tape_tear = true;
                }
            }
        }
        let mut tape_zero: bool = false;
        for seed in 0u64..128 {
            let mut t1: Tape = Tape::fresh(seed);
            let mut f1: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&ext_base, &ext_cur)?;
            rt::sim::sim_fs_crash_from(&mut f1, &mut t1);
            let g1: Vec<u8> = rt::simfs_test_read_f(&mut f1)?;
            if !tape_zero && g1 == ext_zero {
                let mut t2: Tape = Tape::replaying_strict(&t1.draws);
                let mut f2: rt::made::types::SimFs =
                    rt::simfs_test_dirty_setup(&ext_base, &ext_cur)?;
                rt::sim::sim_fs_crash_from(&mut f2, &mut t2);
                assert!(rt::simfs_test_read_f(&mut f2)? == g1);
                assert!(matches!(rt::tape::check_exact(&t2), None));
                tape_zero = true;
            }
        }
        assert!(tape_reorder && tape_tear && tape_zero);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_read_eio_at_meta_eio_at_eintr_mask_short_write_at_and_drop_dirty_on_sync_eio_stay_isolated_from_ops()
 {
    rt::testing::check(|| {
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
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![1, 2, 3, 4]
                }
            ),
            0
        );
        assert_eq!(fs.ops, 1);
        fs.faults = SimFsFaults {
            eio_at: 2,
            space: 0,
            read_eio_at: 2,
            meta_eio_at: 2,
            eintr_mask: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert_eq!(
            rt::simfs_test_err(&mut fs, &SimOp::Stat(Str::lit("/f"))),
            libc::EIO
        );
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::StatFd(fd)), 0);
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::Read(Str::lit("/f"))), 0);
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::ReadSome(fd)), libc::EIO);
        assert_eq!(
            rt::simfs_test_err(&mut fs, &SimOp::ReadAt { fd, at: 1, len: 2 }),
            0
        );
        assert_eq!(fs.ops, 1);
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/g"),
                    bytes: vec![9]
                }
            ),
            libc::EIO
        );
        assert_eq!(fs.ops, 2);
        // EINTR mask fails chosen calls without mutating state or advancing fs.ops.
        // EINTR mask fails chosen calls without mutating state or advancing fs.ops.
        fs.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 5,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(&mut fs, &SimOp::Read(Str::lit("/f"))),
            libc::EINTR
        );
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::Read(Str::lit("/f"))), 0);
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd,
                    at: 0,
                    bytes: vec![7, 7]
                }
            ),
            libc::EINTR
        );
        assert_eq!(fs.ops, 2);
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd,
                    at: 0,
                    bytes: vec![7, 7]
                }
            ),
            0
        );
        assert_eq!(fs.ops, 3);
        // Short write applies the leading half prefix and then returns EIO.
        // Short write applies the leading half prefix and then returns EIO.
        fs.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 2,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteFd {
                    fd,
                    bytes: vec![10, 20, 30, 40, 50, 60]
                }
            ),
            libc::EIO
        );
        assert!(rt::simfs_test_read_f(&mut fs)? == vec![10, 20, 30, 4]);
        fs.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 3,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd,
                    at: 0,
                    bytes: vec![80, 81, 82, 83]
                }
            ),
            libc::EIO
        );
        assert!(rt::simfs_test_read_f(&mut fs)? == vec![80, 81, 30, 4]);
        // drop_dirty_on_sync_eio reverts live file bytes to last Stable snapshot when sync fails EIO.
        // drop_dirty_on_sync_eio reverts live file bytes to last Stable snapshot when sync fails EIO.
        let next_op: u64 = fs.ops + 1;
        fs.faults = SimFsFaults {
            eio_at: next_op,
            space: 0,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::Sync(fd)), libc::EIO);
        assert!(rt::simfs_test_read_f(&mut fs)? == vec![1, 2, 3, 4]);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn subsector_tear_is_opt_in_and_draws_cuts_past_the_sector_s_first_differing_byte() {
    rt::testing::check(|| {
        let base: Vec<u8> = rt::simfs_test_fill(200, 0x11);
        let mut cur: Vec<u8> = rt::clone_vec(&base);
        rt::append_move(&mut cur, rt::simfs_test_fill(200, 0x22));
        let mut zero_ext: Vec<u8> = rt::clone_vec(&base);
        rt::append_move(&mut zero_ext, rt::simfs_test_fill(200, 0x00));
        // Default subsector_tear=false never emits a full-length mid-sector zero-padded tear.
        // Default subsector_tear=false never emits a full-length mid-sector zero-padded tear.
        let mut saw_base_or_zero: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_dirty_setup_with(
                &base,
                &cur,
                SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    eintr_mask: 0,
                    read_eio_at: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                },
            )?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            if got == base || got == zero_ext {
                saw_base_or_zero = true;
            } else if got.len() == cur.len() {
                assert!(got == cur);
            }
        }
        assert!(saw_base_or_zero);
        // With subsector_tear=true, mode 4 picks a cut strictly in 201..400 (never collapsing to zero_ext).
        // With subsector_tear=true, mode 4 picks a cut strictly in 201..400 (never collapsing to zero_ext).
        let mut saw_mid_tear: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_dirty_setup(&base, &cur)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            if got.len() == cur.len() && got != cur && got != zero_ext {
                let mut k: u64 = 200;
                while k < 400 && got[k as usize] == 0x22 {
                    k = k + 1;
                }
                assert!(k > 200 && k < 400);
                for j in k..400 {
                    assert_eq!(got[j as usize], 0x00);
                }
                saw_mid_tear = true;
            }
        }
        assert!(saw_mid_tear);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn syncmode_ordered_defaults_to_durable_and_enforces_cross_file_barriers_when_ordered_volatile_is_set()
 {
    rt::testing::check(|| {
        let base: Vec<u8> = rt::simfs_test_fill(1024, 0x11);
        let mut mid: Vec<u8> = rt::simfs_test_fill(512, 0x22);
        rt::append_move(&mut mid, rt::simfs_test_fill(512, 0x11));
        let mut both: Vec<u8> = rt::simfs_test_fill(512, 0x22);
        rt::append_move(&mut both, rt::simfs_test_fill(512, 0x33));
        // Default ordered_volatile=false: Fs.sync(Ordered) and write_durable(Ordered) persist cleanly.
        // Default ordered_volatile=false: Fs.sync(Ordered) and write_durable(Ordered) persist cleanly.
        {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();

            rt::sys::fs::write("/f", &rt::clone_vec(&base))?;
            let fd: Fd = rt::sys::fs::open("/f", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            let seg0: Vec<u8> = rt::simfs_test_fill(512, 0x22);
            let _ = rt::sys::fs::write_at(fd, 0, &seg0)?;
            rt::sys::fs::sync(fd, SyncMode::Ordered)?;
            match rt::sim::disk::run(&SimOp::Dump)? {
                SimOut::Files(files) => {
                    assert!(files.len() == 1 && files[0].1 == mid);
                }
                _ => {
                    assert!(false);
                }
            }
            rt::sys::fs::write("/g", &"OLD".as_bytes().to_vec())?;
            rt::sys::fs::write_durable("/g", &"NEW".as_bytes().to_vec(), SyncMode::Ordered)?;
            rt::sim::disk::crash(7);
            assert!(rt::sys::fs::read("/g")? == "NEW".as_bytes().to_vec());
        }
        let sw_def: CutSweep = {
            let _layer_3 = rt::sim::SimDisk::provide();
            let _layer_4 = rt::sys::SimFs::provide();
            let _layer_5 = rt::OrderedDurableDefaultTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sw_def.baseline() && sw_def.passed() && sw_def.edges() >= 2);
        // Opt-in ordered_volatile=true: write_durable(Ordered) never lands empty or torn across any cut edge.
        // Opt-in ordered_volatile=true: write_durable(Ordered) never lands empty or torn across any cut edge.
        let sw_vol: CutSweep = {
            let _layer_6 = rt::sim::SimDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();
            let _layer_8 = rt::OrderedDurableVolatileTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sw_vol.baseline() && sw_vol.passed() && sw_vol.edges() >= 2);
        // Opt-in ordered_volatile=true: Ordered stays out of Dump, advances epoch, and orders single-file writes.
        // Opt-in ordered_volatile=true: Ordered stays out of Dump, advances epoch, and orders single-file writes.
        let mut probe: rt::made::types::SimFs = rt::simfs_test_ordered_setup(true)?;
        assert_eq!(probe.ordered_epoch, 1);
        let snap: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut probe)?;
        assert!(snap.len() == 1 && snap[0].1 == base);
        let mut saw_base: bool = false;
        let mut saw_both: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_ordered_setup(true)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            if rt::simfs_test_has_byte(&got, 512, 1024, 0x33) {
                assert_eq!(rt::simfs_test_sector_val(&got, 0), 0x22);
            }
            if got == base {
                saw_base = true;
            }
            if got == both {
                saw_both = true;
            }
        }
        assert!(saw_base && saw_both);
        // Without an Ordered barrier, sector 1 can land ahead of sector 0.
        // Without an Ordered barrier, sector 1 can land ahead of sector 0.
        let mut saw_reordered: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_ordered_setup(false)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let got: Vec<u8> = rt::simfs_test_read_f(&mut fs)?;
            if rt::simfs_test_has_byte(&got, 512, 1024, 0x33)
                && rt::simfs_test_sector_val(&got, 0) == 0x11
            {
                saw_reordered = true;
            }
        }
        assert!(saw_reordered);
        // Cross-file ordering: /main never sees any 0xBB byte unless /wal holds the full 0xAA barrier.
        // Cross-file ordering: /main never sees any 0xBB byte unless /wal holds the full 0xAA barrier.
        let mut saw_pre: bool = false;
        let mut saw_post: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_wal_main_setup(true)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let wal: Vec<u8> = rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/wal")),
            )?);
            let main_b: Vec<u8> = rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/main")),
            )?);
            if rt::simfs_test_has_byte(&main_b, 0, 512, 0xBB) {
                assert_eq!(rt::simfs_test_sector_val(&wal, 0), 0xAA);
                saw_post = true;
            } else if rt::simfs_test_sector_val(&wal, 0) == 0x10
                && rt::simfs_test_sector_val(&main_b, 0) == 0x20
            {
                saw_pre = true;
            }
        }
        assert!(saw_pre && saw_post);
        let mut saw_cross_reorder: bool = false;
        for seed in 0u64..128 {
            let mut fs: rt::made::types::SimFs = rt::simfs_test_wal_main_setup(false)?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            let wal: Vec<u8> = rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/wal")),
            )?);
            let main_b: Vec<u8> = rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/main")),
            )?);
            if rt::simfs_test_has_byte(&main_b, 0, 512, 0xBB)
                && rt::simfs_test_sector_val(&wal, 0) == 0x10
            {
                saw_cross_reorder = true;
            }
        }
        assert!(saw_cross_reorder);
        // Stable via SyncAs persists to Dump and survives every crash seed; Fs.sync(Ordered) honors ordered_volatile.
        // Stable via SyncAs persists to Dump and survives every crash seed; Fs.sync(Ordered) honors ordered_volatile.
        for seed in 0u64..32 {
            let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: rt::simfs_test_fill(1024, 0x11),
                },
            )?;
            let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/f"),
                    how: OpenHow::ReadWrite,
                },
            )?);
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::WriteAt {
                    fd,
                    at: 0,
                    bytes: rt::simfs_test_fill(512, 0x22),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::SyncAs {
                    fd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::SyncAs {
                    fd,
                    mode: SyncMode::Stable,
                },
            )?;
            rt::sim::sim_fs_crash(&mut fs, seed);
            assert_eq!(
                rt::simfs_test_sector_val(&rt::simfs_test_read_f(&mut fs)?, 0),
                0x22
            );
        }
        {
            let _layer_14 = rt::sim::SimDisk::provide();
            let _layer_15 = rt::sys::SimFs::provide();

            rt::sim::disk::faults(SimFsFaults {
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
            rt::sys::fs::write("/f", &rt::clone_vec(&base))?;
            let fd: Fd = rt::sys::fs::open("/f", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
            let seg: Vec<u8> = rt::simfs_test_fill(512, 0x22);
            let _ = rt::sys::fs::write_at(fd, 0, &seg)?;
            rt::sys::fs::sync(fd, SyncMode::Ordered)?;
            match rt::sim::disk::run(&SimOp::Dump)? {
                SimOut::Files(files) => {
                    assert!(files.len() == 1 && files[0].1 == base);
                }
                _ => {
                    assert!(false);
                }
            }
            rt::sys::fs::write("/g", &"OLD".as_bytes().to_vec())?;
            rt::sys::fs::write_durable("/g", &"NEW".as_bytes().to_vec(), SyncMode::Ordered)?;
            rt::sim::disk::crash(11);
            assert!(rt::sys::fs::read("/g")? == "NEW".as_bytes().to_vec());
        }
        // Tape-driven crash respects cross-file barriers, and drop_dirty_on_sync_eio reverts only the failing inode.
        // Tape-driven crash respects cross-file barriers, and drop_dirty_on_sync_eio reverts only the failing inode.
        for seed in 0u64..64 {
            let mut t: Tape = Tape::fresh(seed);
            let mut fs: rt::made::types::SimFs = rt::simfs_test_wal_main_setup(true)?;
            rt::sim::sim_fs_crash_from(&mut fs, &mut t);
            let wal: Vec<u8> = rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/wal")),
            )?);
            let main_b: Vec<u8> = rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/main")),
            )?);
            if rt::simfs_test_has_byte(&main_b, 0, 512, 0xBB) {
                assert_eq!(rt::simfs_test_sector_val(&wal, 0), 0xAA);
            }
        }
        let mut efs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            ordered_volatile: true,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Write {
                path: Str::lit("/w"),
                bytes: vec![3, 4],
            },
        )?;
        let ffd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/w"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: ffd,
                at: 0,
                bytes: vec![9, 9],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::SyncAs {
                fd: ffd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: wfd,
                at: 0,
                bytes: vec![8, 8],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::SyncAs {
                fd: wfd,
                mode: SyncMode::Ordered,
            },
        )?;
        efs.faults = SimFsFaults {
            eio_at: efs.ops + 1,
            space: 0,
            ordered_volatile: true,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut efs, &SimOp::Sync(ffd)), libc::EIO);
        assert!(rt::simfs_test_read_f(&mut efs)? == vec![1, 2]);
        assert_eq!(efs.barriers.len() as u64, 1);
        rt::sim::sim_fs_crash(&mut efs, 0);
        assert!(rt::simfs_test_read_f(&mut efs)? == vec![1, 2]);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simop_dump_returns_durable_files_sorted_by_path_without_advancing_counters() {
    rt::testing::check(|| {
        let mut a: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut a, &SimOp::MakeDirAll(Str::lit("/m")))?;
        let _ = rt::sim::sim_fs_run(
            &mut a,
            &SimOp::Write {
                path: Str::lit("/z"),
                bytes: vec![3],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut a,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut a,
            &SimOp::Write {
                path: Str::lit("/m/1"),
                bytes: vec![2],
            },
        )?;
        let fa: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut a,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut a,
            &SimOp::WriteAt {
                fd: fa,
                at: 0,
                bytes: vec![99],
            },
        )?;
        let fu: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut a,
            &SimOp::Open {
                path: Str::lit("/u"),
                how: OpenHow::CreateNew,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut a,
            &SimOp::WriteFd {
                fd: fu,
                bytes: vec![42],
            },
        )?;
        let dr: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut a,
            &SimOp::Open {
                path: Str::lit("/"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut a, &SimOp::Sync(dr))?;
        let mut b: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut b, &SimOp::MakeDirAll(Str::lit("/m")))?;
        let _ = rt::sim::sim_fs_run(
            &mut b,
            &SimOp::Write {
                path: Str::lit("/m/1"),
                bytes: vec![2],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut b,
            &SimOp::Write {
                path: Str::lit("/u"),
                bytes: Vec::new(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut b,
            &SimOp::Write {
                path: Str::lit("/z"),
                bytes: vec![3],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut b,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1],
            },
        )?;
        let ops0: u64 = a.ops;
        let rops0: u64 = a.read_ops;
        let mops0: u64 = a.meta_ops;
        let da: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut a)?;
        let db: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut b)?;
        assert!(a.ops == ops0 && a.read_ops == rops0 && a.meta_ops == mops0);
        assert!(da.len() == 4 && db.len() == 4);
        assert!(da[0].0 == "/a" && da[0].1 == vec![1]);
        assert!(da[1].0 == "/m/1" && da[1].1 == vec![2]);
        assert!(da[2].0 == "/u" && da[2].1.is_empty());
        assert!(da[3].0 == "/z" && da[3].1 == vec![3]);
        for i in 0u64..4 {
            assert!(da[i as usize].0 == db[i as usize].0 && da[i as usize].1 == db[i as usize].1);
        }
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simop_write_atomically_replaces_its_target_while_in_place_writes_and_truncates_sync_hardlinks() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1, 2, 3, 4],
            },
        )?;
        let ino0: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/c"),
            },
        )?;
        let fda: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::Read,
            },
        )?);
        let fdb: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::Read,
            },
        )?);
        // Atomic replacement gives /a a fresh inode and leaves hardlinks and open fds on the old inode.
        // Atomic replacement gives /a a fresh inode and leaves hardlinks and open fds on the old inode.
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![9, 8, 7],
            },
        )?;
        let ino_a: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode;
        assert!(ino_a != 0 && ino_a != ino0);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?)
                == vec![9, 8, 7]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/b")))?).inode,
            ino0
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/c")))?).inode,
            ino0
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?)
                == vec![1, 2, 3, 4]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/c")))?)
                == vec![1, 2, 3, 4]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::StatFd(fda))?).inode,
            ino0
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::StatFd(fdb))?).inode,
            ino0
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: fda,
                    at: 0,
                    len: 16
                }
            )?) == vec![1, 2, 3, 4]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: fdb,
                    at: 0,
                    len: 16
                }
            )?) == vec![1, 2, 3, 4]
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(fda))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(fdb))?;
        // Replacing a sole-link file still allocates a fresh inode, keeps an open fd alive, and prunes on close.
        // Replacing a sole-link file still allocates a fresh inode, keeps an open fd alive, and prunes on close.
        let fda2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![6, 5],
            },
        )?;
        let ino_a2: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode;
        assert!(ino_a2 != ino_a && ino_a2 != ino0);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?)
                == vec![6, 5]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::StatFd(fda2))?).inode,
            ino_a
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: fda2,
                    at: 0,
                    len: 16
                }
            )?) == vec![9, 8, 7]
        );
        assert!(fs.files_by_id.contains(&ino_a));
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(fda2))?;
        assert!(!fs.files_by_id.contains(&ino_a) && !fs.synced.contains(&ino_a));
        // Replacing a sole-link file with no open fd immediately prunes the replaced inode.
        // Replacing a sole-link file with no open fd immediately prunes the replaced inode.
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![4],
            },
        )?;
        assert!(!fs.files_by_id.contains(&ino_a2) && !fs.synced.contains(&ino_a2));
        // WriteAt, WriteFd, Truncate, and OpenHow.Truncate sync every live alias and open fd in place.
        // WriteAt, WriteFd, Truncate, and OpenHow.Truncate sync every live alias and open fd in place.
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/p"),
                bytes: vec![9, 8, 7],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/p"),
                to: Str::lit("/q"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/p"),
                to: Str::lit("/r"),
            },
        )?;
        let rfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/q"),
                how: OpenHow::Read,
            },
        )?);
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/p"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: wfd,
                at: 1,
                bytes: vec![42],
            },
        )?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p")))?)
                == vec![9, 42, 7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/q")))?)
                == vec![9, 42, 7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/r")))?)
                == vec![9, 42, 7]
        );
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: vec![11, 12],
            },
        )?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p")))?)
                == vec![11, 12, 7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/q")))?)
                == vec![11, 12, 7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/r")))?)
                == vec![11, 12, 7]
        );
        let qfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/q"),
                how: OpenHow::Append,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteFd {
                fd: qfd,
                bytes: vec![99],
            },
        )?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p")))?)
                == vec![11, 12, 7, 99]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/q")))?)
                == vec![11, 12, 7, 99]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/r")))?)
                == vec![11, 12, 7, 99]
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(qfd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Truncate { fd: wfd, len: 2 })?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p")))?)
                == vec![11, 12]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/q")))?)
                == vec![11, 12]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/r")))?)
                == vec![11, 12]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: rfd,
                    at: 0,
                    len: 16
                }
            )?) == vec![11, 12]
        );
        let tfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/p"),
                how: OpenHow::Truncate,
            },
        )?);
        assert_eq!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/p")))?).len()
                as u64,
            0
        );
        assert_eq!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/q")))?).len()
                as u64,
            0
        );
        assert_eq!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/r")))?).len()
                as u64,
            0
        );
        assert_eq!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: rfd,
                    at: 0,
                    len: 16
                }
            )?)
            .len() as u64,
            0
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(tfd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(wfd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(rfd))?;
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn unlinking_hardlinks_while_an_fd_is_open_preserves_updates_until_close_and_respects_barrier_pins()
{
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1, 2],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        let id: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode;
        let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 0,
                bytes: vec![5, 6, 7],
            },
        )?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?)
                == vec![5, 6, 7]
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/b")))?;
        assert!(fs.files_by_id.contains(&id) && fs.synced.contains(&id));
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 3,
                bytes: vec![8],
            },
        )?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt { fd, at: 0, len: 16 }
            )?) == vec![5, 6, 7, 8]
        );
        assert_eq!(fs.live.files.len(), 0);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(fd))?;
        assert!(!fs.files_by_id.contains(&id) && !fs.synced.contains(&id));
        // An ordered barrier still pins an unlinked, closed inode until drained.
        // An ordered barrier still pins an unlinked, closed inode until drained.
        let mut bfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(
            &mut bfs,
            &SimOp::Write {
                path: Str::lit("/p"),
                bytes: vec![1],
            },
        )?;
        let bid: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut bfs, &SimOp::Stat(Str::lit("/p")))?).inode;
        let pfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut bfs,
            &SimOp::Open {
                path: Str::lit("/p"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut bfs,
            &SimOp::WriteAt {
                fd: pfd,
                at: 0,
                bytes: vec![2],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut bfs,
            &SimOp::SyncAs {
                fd: pfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut bfs, &SimOp::Remove(Str::lit("/p")))?;
        let _ = rt::sim::sim_fs_run(&mut bfs, &SimOp::Close(pfd))?;
        assert!(bfs.files_by_id.contains(&bid) && bfs.synced.contains(&bid));
        let _ = rt::sim::sim_fs_run(
            &mut bfs,
            &SimOp::Write {
                path: Str::lit("/other"),
                bytes: vec![3],
            },
        )?;
        assert!(!bfs.files_by_id.contains(&bid) && !bfs.synced.contains(&bid));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_fault_counts_hardlinked_inodes_once_credits_only_unpinned_replaces_and_counts_seeded_files()
 {
    rt::testing::check(|| {
        let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 120,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let hundred: Vec<u8> = vec![7; 100];
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/a"),
                    bytes: rt::clone_vec(&hundred)
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Link {
                    from: Str::lit("/a"),
                    to: Str::lit("/b")
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Link {
                    from: Str::lit("/a"),
                    to: Str::lit("/c")
                }
            ),
            0
        );
        // Atomic replacement does not credit the old inode while /b and /c still hold it.
        // Atomic replacement does not credit the old inode while /b and /c still hold it.
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/a"),
                    bytes: vec![9; 21]
                }
            ),
            libc::ENOSPC
        );
        // In-place writes count three links to one inode as 100 B (not 300 B) and credit the inode's bytes.
        // In-place writes count three links to one inode as 100 B (not 300 B) and credit the inode's bytes.
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd: wfd,
                    at: 0,
                    bytes: vec![8; 120]
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd: wfd,
                    at: 0,
                    bytes: vec![8; 121]
                }
            ),
            libc::ENOSPC
        );
        assert_eq!(
            rt::simfs_test_err(&mut fs, &SimOp::Truncate { fd: wfd, len: 100 }),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/d"),
                    bytes: vec![1; 20]
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/e"),
                    bytes: vec![1]
                }
            ),
            libc::ENOSPC
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd: wfd,
                    at: 100,
                    bytes: vec![8]
                }
            ),
            libc::ENOSPC
        );
        // An unbound file seeded directly into live.files (absent from fs.ino) is still charged.
        // An unbound file seeded directly into live.files (absent from fs.ino) is still charged.
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/d")))?;
        fs.live.files.insert(Str::lit("/seeded"), vec![3; 15]);
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd: wfd,
                    at: 0,
                    bytes: vec![4; 105]
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd: wfd,
                    at: 0,
                    bytes: vec![4; 106]
                }
            ),
            libc::ENOSPC
        );
        // Atomic replacement also does not credit a sole link while an open fd still holds it.
        // Atomic replacement also does not credit a sole link while an open fd still holds it.
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/c")))?;
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/a"),
                    bytes: vec![1]
                }
            ),
            libc::ENOSPC
        );
        // Unlinked open inode remains charged until closed.
        // Unlinked open inode remains charged until closed.
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/a")))?;
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![1]
                }
            ),
            libc::ENOSPC
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(wfd))?;
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![5; 105]
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![6; 105]
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: vec![6; 106]
                }
            ),
            libc::ENOSPC
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_fault_charges_and_credits_canonical_files_by_id_length_after_divergent_hardlink_crash() {
    rt::testing::check(|| {
        let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 10,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1],
            },
        )?;
        let id: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dfd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dfd))?;
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let ten: Vec<u8> = vec![2; 10];
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: wfd,
                at: 0,
                bytes: rt::clone_vec(&ten),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(wfd))?;
        // Drop both root dirs ("/", "."), keep base (1 B) for /a, and take live (10 B) for /b.
        // Drop both root dirs ("/", "."), keep base (1 B) for /a, and take live (10 B) for /b.
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 1]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?)
                == rt::clone_vec(&ten)
        );
        assert_eq!(
            fs.files_by_id
                .lookup(&id)
                .unwrap_or_else(|| Vec::new())
                .len() as u64,
            10
        );
        // Quota sees canonical 10 B in files_by_id (not /a's 1 B first-alias entry).
        // Quota sees canonical 10 B in files_by_id (not /a's 1 B first-alias entry).
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/c"),
                    bytes: vec![3; 9]
                }
            ),
            libc::ENOSPC
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/c"),
                    bytes: vec![3]
                }
            ),
            libc::ENOSPC
        );
        // After removing /b, replacing sole alias /a credits the same canonical 10 B.
        // After removing /b, replacing sole alias /a credits the same canonical 10 B.
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/b")))?;
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/c"),
                    bytes: vec![3]
                }
            ),
            libc::ENOSPC
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/a"),
                    bytes: vec![4; 10]
                }
            ),
            0
        );
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/a"),
                    bytes: vec![4; 11]
                }
            ),
            libc::ENOSPC
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn renaming_between_hardlinks_of_the_same_inode_is_a_no_op() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1, 2, 3],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        let ino: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode;
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a"),
                to: Str::lit("/b")
            }
        ));
        assert!(fs.live.files.contains(&Str::lit("/a")) && fs.live.files.contains(&Str::lit("/b")));
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/a")))?).inode,
            ino
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/b")))?).inode,
            ino
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1, 2, 3]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?)
                == vec![1, 2, 3]
        );
        // Hardlinked symlinks also treat same-inode rename as a no-op.
        // Hardlinked symlinks also treat same-inode rename as a no-op.
        fs.live.links.insert(Str::lit("/s1"), Str::lit("/a"));
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/s1"),
                to: Str::lit("/s2"),
            },
        )?;
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/s1"),
                to: Str::lit("/s2")
            }
        ));
        assert!(
            fs.live.links.contains(&Str::lit("/s1")) && fs.live.links.contains(&Str::lit("/s2"))
        );
        // Distinct inodes with equal bytes still rename normally.
        // Distinct inodes with equal bytes still rename normally.
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/c"),
                bytes: vec![1, 2, 3],
            },
        )?;
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a"),
                to: Str::lit("/c")
            }
        ));
        assert!(
            !fs.live.files.contains(&Str::lit("/a"))
                && fs.live.files.contains(&Str::lit("/b"))
                && fs.live.files.contains(&Str::lit("/c"))
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/c")))?).inode,
            ino
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn atomic_simop_write_retires_displaced_pending_cross_dir_rename_without_touching_unrelated_moves()
{
    rt::testing::check(|| {
        // 1. Displaced pending rename is retired and removed from disk; unrelated move stays pending.
        // 1. Displaced pending rename is retired and removed from disk; unrelated move stays pending.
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/u")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/v")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/u/p"),
                bytes: vec![9],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/u/p"),
                to: Str::lit("/v/q"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/b/y"),
                bytes: vec![2],
            },
        )?;
        let d: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut fs)?;
        assert!(d.len() == 2 && d[0].0 == "/b/y" && d[0].1 == vec![2]);
        assert!(d[1].0 == "/u/p" && d[1].1 == vec![9]);
        assert!(fs.pending.len() == 1 && fs.pending[0].from == "/u/p");
        // 2. Under space = 1, crash_from dropping all 4 dirs ("/", ".", "/a", "/b") recovers only /b/y.
        // 2. Under space = 1, crash_from dropping all 4 dirs ("/", ".", "/a", "/b") recovers only /b/y.
        let mut cfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(&mut cfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut cfs, &SimOp::MakeDirAll(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(
            &mut cfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut cfs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        assert_eq!(
            rt::simfs_test_err(
                &mut cfs,
                &SimOp::Write {
                    path: Str::lit("/b/y"),
                    bytes: vec![2]
                }
            ),
            0
        );
        let cd: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut cfs)?;
        assert!(cd.len() == 1 && cd[0].0 == "/b/y" && cd[0].1 == vec![2]);
        assert_eq!(cfs.pending.len() as u64, 0);
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut cfs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(!cfs.live.files.contains(&Str::lit("/a/x")));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut cfs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![2]
        );
        // 3. Chained cross-dir rename is retired whole on replacement.
        // 3. Chained cross-dir rename is retired whole on replacement.
        let mut rfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(
            &mut rfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut rfs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut rfs,
            &SimOp::Rename {
                from: Str::lit("/b/y"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut rfs,
            &SimOp::Write {
                path: Str::lit("/c/z"),
                bytes: vec![3],
            },
        )?;
        let rd: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut rfs)?;
        assert!(rd.len() == 1 && rd[0].0 == "/c/z" && rd[0].1 == vec![3]);
        assert_eq!(rfs.pending.len() as u64, 0);
        // 4. Sibling hardlink in another dir keeps old_id and bytes while /a/x is dropped and /b/y gets [2].
        // 4. Sibling hardlink in another dir keeps old_id and bytes while /a/x is dropped and /b/y gets [2].
        let mut hfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut hfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut hfs, &SimOp::MakeDirAll(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut hfs, &SimOp::MakeDirAll(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let old_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut hfs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut hfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut hfs,
            &SimOp::Write {
                path: Str::lit("/b/y"),
                bytes: vec![2],
            },
        )?;
        assert!(
            !hfs.live.files.contains(&Str::lit("/a/x"))
                && !hfs.disk.files.contains(&Str::lit("/a/x"))
        );
        assert_eq!(hfs.pending.len() as u64, 0);
        let new_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut hfs,
            &SimOp::Stat(Str::lit("/b/y")),
        )?)
        .inode;
        assert!(new_id != 0 && new_id != old_id);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut hfs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![2]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut hfs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            old_id
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut hfs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![1]
        );
        assert!(hfs.disk.files.contains(&Str::lit("/c/z")));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_rename_place_lands_all_live_hardlink_aliases_when_a_displaced_rename_retires() {
    rt::testing::check(|| {
        // 1. Three aliases where /d/w precedes /b/y in fs.ino and /b is never explicitly synced.
        // 1. Three aliases where /d/w precedes /b/y in fs.ino and /b is never explicitly synced.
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let old_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/d/w"),
            },
        )?;
        let dc: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/c"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dc))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dc))?;
        let dd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/d"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dd))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/c/z"),
                bytes: vec![2],
            },
        )?;
        assert_eq!(fs.pending.len() as u64, 0);
        assert!(!fs.disk.files.contains(&Str::lit("/a/x")));
        let d: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut fs)?;
        assert_eq!(d.len() as u64, 3);
        assert!(d[0].0 == "/b/y" && d[0].1 == vec![1]);
        assert!(d[1].0 == "/c/z" && d[1].1 == vec![2]);
        assert!(d[2].0 == "/d/w" && d[2].1 == vec![1]);
        let new_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/c/z")),
        )?)
        .inode;
        assert!(new_id != 0 && new_id != old_id);
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/b/y")).unwrap_or(0), old_id);
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/d/w")).unwrap_or(0), old_id);
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/c/z")).unwrap_or(0), new_id);
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(!fs.live.files.contains(&Str::lit("/a/x")));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/d/w"))
            )?) == vec![1]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/b/y"))
            )?)
            .inode,
            old_id
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/d/w"))
            )?)
            .inode,
            old_id
        );
        // 2. Destination parent /b is genuinely absent from disk (pending dir rename /b0 -> /b).
        // 2. Destination parent /b is genuinely absent from disk (pending dir rename /b0 -> /b).
        let mut pfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/b0")))?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Write {
                path: Str::lit("/b0/keep"),
                bytes: vec![7],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/d/w"),
            },
        )?;
        let pdc: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Open {
                path: Str::lit("/c"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Sync(pdc))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Close(pdc))?;
        let pdd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Open {
                path: Str::lit("/d"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Sync(pdd))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Close(pdd))?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Rename {
                from: Str::lit("/b0"),
                to: Str::lit("/b"),
            },
        )?;
        assert!(!pfs.disk.dirs.contains(&Str::lit("/b")));
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Write {
                path: Str::lit("/c/z"),
                bytes: vec![2],
            },
        )?;
        assert_eq!(pfs.pending.len() as u64, 0);
        assert!(
            !pfs.disk.dirs.contains(&Str::lit("/b0")) && pfs.disk.dirs.contains(&Str::lit("/b"))
        );
        assert!(!pfs.disk.files.contains(&Str::lit("/a/x")));
        let pd: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut pfs)?;
        assert_eq!(pd.len() as u64, 4);
        assert!(pd[0].0 == "/b/keep" && pd[0].1 == vec![7]);
        assert!(pd[1].0 == "/b/y" && pd[1].1 == vec![1]);
        assert!(pd[2].0 == "/c/z" && pd[2].1 == vec![2]);
        assert!(pd[3].0 == "/d/w" && pd[3].1 == vec![1]);
        let mut ptape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut pfs, &mut ptape);
        assert!(matches!(rt::tape::check_exact(&ptape), None));
        assert!(
            !pfs.live.dirs.contains(&Str::lit("/b0"))
                && !pfs.live.files.contains(&Str::lit("/a/x"))
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/b/keep"))
            )?) == vec![7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/d/w"))
            )?) == vec![1]
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_sync_dir_with_pulls_pending_ancestor_dir_rename_source_before_placing_later_alias() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let old_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/d/w"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/b/y"),
                bytes: vec![7],
            },
        )?;
        let db: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(db))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(db))?;
        let dc: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/c"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dc))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dc))?;
        let dd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/d"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dd))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/b"),
                to: Str::lit("/saved"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        assert!(
            !fs.disk.dirs.contains(&Str::lit("/saved"))
                && fs.disk.files.contains(&Str::lit("/b/y"))
        );
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/c/z"),
                bytes: vec![2],
            },
        )?;
        assert_eq!(fs.pending.len() as u64, 0);
        assert!(
            fs.disk.dirs.contains(&Str::lit("/saved")) && fs.disk.dirs.contains(&Str::lit("/b"))
        );
        assert!(!fs.disk.files.contains(&Str::lit("/a/x")));
        let new_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/c/z")),
        )?)
        .inode;
        assert!(new_id != 0 && new_id != old_id);
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert_eq!(fs.pending.len() as u64, 0);
        assert!(!fs.live.files.contains(&Str::lit("/a/x")));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/saved/y"))
            )?) == vec![7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/d/w"))
            )?) == vec![1]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/b/y"))
            )?)
            .inode,
            old_id
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            new_id
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/d/w"))
            )?)
            .inode,
            old_id
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_rename_place_one_drops_stale_durable_dir_at_later_alias() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let old_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/d/w"),
            },
        )?;
        let dc: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/c"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dc))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dc))?;
        let dd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/d"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b/y")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/b/y")))?;
        assert!(fs.disk.dirs.contains(&Str::lit("/b/y")));
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/c/z"),
                bytes: vec![2],
            },
        )?;
        assert_eq!(fs.pending.len() as u64, 0);
        assert!(
            !fs.disk.dirs.contains(&Str::lit("/b/y")) && fs.disk.files.contains(&Str::lit("/b/y"))
        );
        assert!(!fs.disk.files.contains(&Str::lit("/a/x")));
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(!fs.live.files.contains(&Str::lit("/a/x")));
        assert!(!fs.live.dirs.contains(&Str::lit("/b/y")));
        let st: Stat = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/b/y")),
        )?);
        assert!(matches!(st.kind, FileKind::File));
        assert_eq!(st.inode, old_id);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/d/w"))
            )?) == vec![1]
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_ensure_disk_dir_ancestors_keeps_durable_ancestor_file_after_unqueued_same_parent_rename() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/b"),
                bytes: vec![7],
            },
        )?;
        let b_id: u64 =
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::Stat(Str::lit("/b")))?).inode;
        let dr: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dr))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dr))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let old_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/d/w"),
            },
        )?;
        let dc: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/c"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dc))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dc))?;
        let dd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/d"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(dd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(dd))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/b"),
                to: Str::lit("/saved"),
            },
        )?;
        assert_eq!(fs.pending.len() as u64, 0);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        assert!(fs.disk.files.contains(&Str::lit("/b")) && fs.disk.dirs.contains(&Str::lit("/b")));
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/c/z"),
                bytes: vec![2],
            },
        )?;
        assert_eq!(fs.pending.len() as u64, 0);
        assert!(fs.disk.dirs.contains(&Str::lit("/b")) && fs.disk.files.contains(&Str::lit("/b")));
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == vec![7]
        );
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/b")).unwrap_or(0), b_id);
        assert!(
            !fs.disk.files.contains(&Str::lit("/saved"))
                && !fs.disk.files.contains(&Str::lit("/a/x"))
        );
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/b/y"))
                .unwrap_or_else(|| Vec::new())
                == vec![1]
        );
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/c/z"))
                .unwrap_or_else(|| Vec::new())
                == vec![2]
        );
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/d/w"))
                .unwrap_or_else(|| Vec::new())
                == vec![1]
        );
        let new_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/c/z")),
        )?)
        .inode;
        assert!(new_id != 0 && new_id != old_id);
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/b/y")).unwrap_or(0), old_id);
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/c/z")).unwrap_or(0), new_id);
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/d/w")).unwrap_or(0), old_id);
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(
            fs.live
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == vec![7]
        );
        assert!(fs.live.dirs.contains(&Str::lit("/b")));
        assert!(
            !fs.live.files.contains(&Str::lit("/saved"))
                && !fs.live.files.contains(&Str::lit("/a/x"))
        );
        assert!(
            fs.live
                .files
                .lookup(&Str::lit("/b/y"))
                .unwrap_or_else(|| Vec::new())
                == vec![1]
        );
        assert_eq!(fs.ino.lookup(&Str::lit("/b/y")).unwrap_or(0), old_id);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![2]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            new_id
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/d/w"))
            )?) == vec![1]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/d/w"))
            )?)
            .inode,
            old_id
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_touches_matches_cross_dir_rename_of_secondary_hardlink_on_destination_sync() {
    rt::testing::check(|| {
        // 1. Renaming a secondary alias (/b/y -> /c/z) leaves /a/x first in fs.ino; syncing an
        // unrelated dir (/u) keeps the rename pending, while syncing /c retires it atomically.
        // 1. Renaming a secondary alias (/b/y -> /c/z) leaves /a/x first in fs.ino; syncing an
        // unrelated dir (/u) keeps the rename pending, while syncing /c retires it atomically.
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/u")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1, 2],
            },
        )?;
        let id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut fs, "/b")?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Rename {
                from: Str::lit("/b/y"),
                to: Str::lit("/c/z"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut fs, "/u")?;
        assert!(fs.pending.len() == 1 && fs.pending[0].from == "/b/y");
        assert!(
            fs.disk.files.contains(&Str::lit("/b/y")) && !fs.disk.files.contains(&Str::lit("/c/z"))
        );
        rt::simfs_test_sync_dir(&mut fs, "/c")?;
        assert_eq!(fs.pending.len() as u64, 0);
        assert!(
            !fs.disk.files.contains(&Str::lit("/b/y")) && !fs.disk_ino.contains(&Str::lit("/b/y"))
        );
        assert!(
            fs.disk.files.contains(&Str::lit("/a/x")) && fs.disk.files.contains(&Str::lit("/c/z"))
        );
        assert_eq!(fs.disk_ino.lookup(&Str::lit("/c/z")).unwrap_or(0), id);
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(!fs.live.files.contains(&Str::lit("/b/y")));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/a/x"))
            )?) == vec![1, 2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![1, 2]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/a/x"))
            )?)
            .inode,
            id
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            id
        );
        // 2. Syncing the primary untouched alias's dir (/a) also retires the inode-keyed pending
        // rename atomically without touching an unrelated inode's pending move (/u/p -> /v/q).
        // 2. Syncing the primary untouched alias's dir (/a) also retires the inode-keyed pending
        // rename atomically without touching an unrelated inode's pending move (/u/p -> /v/q).
        let mut pfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/u")))?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::CreateDir(Str::lit("/v")))?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![3],
            },
        )?;
        let pid: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut pfs, "/b")?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Write {
                path: Str::lit("/u/p"),
                bytes: vec![9],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Rename {
                from: Str::lit("/u/p"),
                to: Str::lit("/v/q"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Rename {
                from: Str::lit("/b/y"),
                to: Str::lit("/c/z"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut pfs, "/a")?;
        assert!(pfs.pending.len() == 1 && pfs.pending[0].from == "/u/p");
        assert!(
            !pfs.disk.files.contains(&Str::lit("/b/y"))
                && pfs.disk.files.contains(&Str::lit("/a/x"))
                && pfs.disk.files.contains(&Str::lit("/c/z"))
        );
        assert!(
            pfs.disk.files.contains(&Str::lit("/u/p"))
                && !pfs.disk.files.contains(&Str::lit("/v/q"))
        );
        let mut ptape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut pfs, &mut ptape);
        assert!(matches!(rt::tape::check_exact(&ptape), None));
        assert!(
            !pfs.live.files.contains(&Str::lit("/b/y"))
                && !pfs.live.files.contains(&Str::lit("/v/q"))
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/a/x"))
            )?) == vec![3]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![3]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            pid
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Read(Str::lit("/u/p"))
            )?) == vec![9]
        );
        // 3. Three aliases where the renamed destination lands third in fs.ino after shift_remove + insert.
        // 3. Three aliases where the renamed destination lands third in fs.ino after shift_remove + insert.
        let mut tfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut tfs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut tfs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut tfs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(&mut tfs, &SimOp::CreateDir(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut tfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![5],
            },
        )?;
        let tid: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut tfs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut tfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut tfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/d/w"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut tfs, "/b")?;
        rt::simfs_test_sync_dir(&mut tfs, "/d")?;
        let _ = rt::sim::sim_fs_run(
            &mut tfs,
            &SimOp::Rename {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut tfs, "/c")?;
        assert!(tfs.pending.is_empty() && !tfs.disk.files.contains(&Str::lit("/a/x")));
        let mut ttape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut tfs, &mut ttape);
        assert!(matches!(rt::tape::check_exact(&ttape), None));
        assert!(!tfs.live.files.contains(&Str::lit("/a/x")));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut tfs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![5]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut tfs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![5]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut tfs,
                &SimOp::Read(Str::lit("/d/w"))
            )?) == vec![5]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut tfs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            tid
        );
        // 4. Long (>23 B) destination directory path uses zero-copy `parent_view` matching.
        // 4. Long (>23 B) destination directory path uses zero-copy `parent_view` matching.
        let mut lfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(
            &mut lfs,
            &SimOp::CreateDir(Str::lit("/long_directory_name_exceeding_sso")),
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut lfs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![6],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut lfs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut lfs, "/")?;
        let _ = rt::sim::sim_fs_run(
            &mut lfs,
            &SimOp::Rename {
                from: Str::lit("/b"),
                to: Str::lit("/long_directory_name_exceeding_sso/renamed_alias"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut lfs, "/long_directory_name_exceeding_sso")?;
        assert!(
            lfs.pending.is_empty()
                && !lfs.disk.files.contains(&Str::lit("/b"))
                && lfs.disk.files.contains(&Str::lit(
                    "/long_directory_name_exceeding_sso/renamed_alias"
                ))
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_sync_and_ordered_barriers_update_and_revert_all_durable_hardlink_aliases() {
    rt::testing::check(|| {
        // 1. Stable Sync updates every durable hardlink alias (not only the first key in disk_ino).
        // 1. Stable Sync updates every durable hardlink alias (not only the first key in disk_ino).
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::CreateDir(Str::lit("/c")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/a/x")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/c/z"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut fs, "/b")?;
        rt::simfs_test_sync_dir(&mut fs, "/c")?;
        let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/b/y"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 0,
                bytes: vec![9, 8, 7],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(fd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(fd))?;
        let d: Vec<(Str, Vec<u8>)> = rt::simfs_test_dump(&mut fs)?;
        assert_eq!(d.len() as u64, 3);
        assert!(d[0].0 == "/a/x" && d[0].1 == vec![9, 8, 7]);
        assert!(d[1].0 == "/b/y" && d[1].1 == vec![9, 8, 7]);
        assert!(d[2].0 == "/c/z" && d[2].1 == vec![9, 8, 7]);
        // Zero file-cut draws confirms no durable alias remained dirty.
        // Zero file-cut draws confirms no durable alias remained dirty.
        let mut tape: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut tape);
        assert!(matches!(rt::tape::check_exact(&tape), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/a/x"))
            )?) == vec![9, 8, 7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![9, 8, 7]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/c/z"))
            )?) == vec![9, 8, 7]
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/b/y"))
            )?)
            .inode,
            id
        );
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/c/z"))
            )?)
            .inode,
            id
        );
        // 2. Applying an ordered file barrier (both at crash select and on drain) updates all durable aliases.
        // 2. Applying an ordered file barrier (both at crash select and on drain) updates all durable aliases.
        let mut ofs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut ofs, "/b")?;
        let ofd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::Open {
                path: Str::lit("/a/x"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::WriteAt {
                fd: ofd,
                at: 0,
                bytes: vec![4, 5],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::SyncAs {
                fd: ofd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::WriteAt {
                fd: ofd,
                at: 0,
                bytes: vec![6, 7],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(ofd))?;
        let mut otape: Tape = Tape::replaying_strict(&[1, 0, 0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut ofs, &mut otape);
        assert!(matches!(rt::tape::check_exact(&otape), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Read(Str::lit("/a/x"))
            )?) == vec![4, 5]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Read(Str::lit("/b/y"))
            )?) == vec![4, 5]
        );
        let mut dfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::CreateDir(Str::lit("/a")))?;
        let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::CreateDir(Str::lit("/b")))?;
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Write {
                path: Str::lit("/a/x"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Link {
                from: Str::lit("/a/x"),
                to: Str::lit("/b/y"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut dfs, "/b")?;
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Open {
                path: Str::lit("/a/x"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::WriteAt {
                fd: dfd,
                at: 0,
                bytes: vec![4, 5],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::SyncAs {
                fd: dfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::Close(dfd))?;
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Write {
                path: Str::lit("/other"),
                bytes: vec![9],
            },
        )?;
        assert!(
            dfs.disk
                .files
                .lookup(&Str::lit("/a/x"))
                .unwrap_or_else(|| Vec::new())
                == vec![4, 5]
        );
        assert!(
            dfs.disk
                .files
                .lookup(&Str::lit("/b/y"))
                .unwrap_or_else(|| Vec::new())
                == vec![4, 5]
        );
        // 3. Reverting queued ordered barriers on drop_dirty_on_sync_eio reverts every live alias snapshot.
        // 3. Reverting queued ordered barriers on drop_dirty_on_sync_eio reverts every live alias snapshot.
        let mut efs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            ordered_volatile: true,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1, 2],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut efs, "/")?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Write {
                path: Str::lit("/w"),
                bytes: vec![3, 4],
            },
        )?;
        let fda: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let fdw: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/w"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: fda,
                at: 0,
                bytes: vec![9, 9],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::SyncAs {
                fd: fda,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: fdw,
                at: 0,
                bytes: vec![8, 8],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::SyncAs {
                fd: fdw,
                mode: SyncMode::Ordered,
            },
        )?;
        efs.faults = SimFsFaults {
            eio_at: efs.ops + 1,
            space: 0,
            ordered_volatile: true,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut efs, &SimOp::Sync(fda)), libc::EIO);
        assert_eq!(efs.barriers.len() as u64, 1);
        assert!(
            efs.live
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == vec![1, 2]
        );
        assert!(
            efs.live
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == vec![1, 2]
        );
        assert!(
            efs.barriers[0]
                .live
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == vec![1, 2]
        );
        assert!(
            efs.barriers[0]
                .live
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == vec![1, 2]
        );
        let mut etape: Tape = Tape::replaying_strict(&[0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut efs, &mut etape);
        assert!(matches!(rt::tape::check_exact(&etape), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut efs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1, 2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut efs, &SimOp::Read(Str::lit("/b")))?)
                == vec![1, 2]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut efs, &SimOp::Read(Str::lit("/w")))?)
                == vec![3, 4]
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_sync_reconciles_divergent_hardlink_aliases_across_two_crashes() {
    rt::testing::check(|| {
        let ten: Vec<u8> = vec![2; 10];
        let plain: SimFsFaults = SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        let ordered: SimFsFaults = SimFsFaults {
            eio_at: 0,
            space: 0,
            ordered_volatile: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            subsector_tear: false,
        };
        // 1. Stable Sync on /b without writing reconciles stale live /a, disk, and synced to files_by_id
        // without moving open fd offsets, so a second crash makes zero file-cut draws (preventing the
        // prior [0, 0, 1, 1] regression that reverted both synced copies back to [1u8]).
        // 1. Stable Sync on /b without writing reconciles stale live /a, disk, and synced to files_by_id
        // without moving open fd offsets, so a second crash makes zero file-cut draws (preventing the
        // prior [0, 0, 1, 1] regression that reverted both synced copies back to [1u8]).
        let (mut fs, id) = rt::simfs_test_divergent_pair(plain, 0, 1)?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        let rfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::ReadSome(rfd))?) == ten);
        let bfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(bfd))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(bfd))?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        assert!(fs.synced.lookup(&id).unwrap_or_else(|| Vec::new()) == ten);
        assert!(fs.files_by_id.lookup(&id).unwrap_or_else(|| Vec::new()) == ten);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::ReadSome(rfd))?).is_empty()
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(rfd))?;
        let mut t2: Tape = Tape::replaying_strict(&[0, 0]);
        rt::sim::sim_fs_crash_from(&mut fs, &mut t2);
        assert!(matches!(rt::tape::check_exact(&t2), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        // Seeded crash loop also preserves both aliases after stable Sync.
        // Seeded crash loop also preserves both aliases after stable Sync.
        for seed in 0u64..8 {
            let (mut sfs, _) = rt::simfs_test_divergent_pair(plain, 0, 1)?;
            let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut sfs,
                &SimOp::Open {
                    path: Str::lit("/b"),
                    how: OpenHow::ReadWrite,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut sfs, &SimOp::Sync(fd))?;
            let _ = rt::sim::sim_fs_run(&mut sfs, &SimOp::Close(fd))?;
            rt::sim::sim_fs_crash(&mut sfs, seed);
            assert!(
                rt::simfs_test_got(rt::sim::sim_fs_run(&mut sfs, &SimOp::Read(Str::lit("/a")))?)
                    == ten
            );
            assert!(
                rt::simfs_test_got(rt::sim::sim_fs_run(&mut sfs, &SimOp::Read(Str::lit("/b")))?)
                    == ten
            );
        }
        // 2. Syncing through the stale alias /a (forward and reverse divergence) also reconciles live to disk.
        // 2. Syncing through the stale alias /a (forward and reverse divergence) also reconciles live to disk.
        let (mut afs, _) = rt::simfs_test_divergent_pair(plain, 0, 1)?;
        let afd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut afs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut afs, &SimOp::Sync(afd))?;
        let _ = rt::sim::sim_fs_run(&mut afs, &SimOp::Close(afd))?;
        let mut at2: Tape = Tape::replaying_strict(&[0, 0]);
        rt::sim::sim_fs_crash_from(&mut afs, &mut at2);
        assert!(matches!(rt::tape::check_exact(&at2), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut afs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut afs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        let (mut rfs, _) = rt::simfs_test_divergent_pair(plain, 1, 0)?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut rfs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut rfs, &SimOp::Read(Str::lit("/b")))?)
                == vec![1]
        );
        let rvfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut rfs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(rvfd))?;
        let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(rvfd))?;
        let mut rt2: Tape = Tape::replaying_strict(&[0, 0]);
        rt::sim::sim_fs_crash_from(&mut rfs, &mut rt2);
        assert!(matches!(rt::tape::check_exact(&rt2), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut rfs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut rfs, &SimOp::Read(Str::lit("/b")))?)
                == vec![1]
        );
        // 3. Ordered barrier with ordered_volatile: keep barrier (sole or before a later dropped barrier),
        // drain before crash, drop barrier (keep=0), and post-barrier dirty write (preserving independent draws).
        // 3. Ordered barrier with ordered_volatile: keep barrier (sole or before a later dropped barrier),
        // drain before crash, drop barrier (keep=0), and post-barrier dirty write (preserving independent draws).
        let (mut ofs, _) = rt::simfs_test_divergent_pair(ordered, 0, 1)?;
        let ofd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut ofs,
            &SimOp::SyncAs {
                fd: ofd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(ofd))?;
        assert!(
            ofs.live
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        assert!(
            ofs.barriers[0]
                .live
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        let mut ot1: Tape = Tape::replaying_strict(&[1, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut ofs, &mut ot1);
        assert!(matches!(rt::tape::check_exact(&ot1), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut ofs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut ofs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        let (mut mfs, _) = rt::simfs_test_divergent_pair(ordered, 0, 1)?;
        let mfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut mfs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut mfs,
            &SimOp::SyncAs {
                fd: mfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::Close(mfd))?;
        let mdfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut mfs,
            &SimOp::Open {
                path: Str::lit("/"),
                how: OpenHow::Read,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut mfs,
            &SimOp::SyncAs {
                fd: mdfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::Close(mdfd))?;
        let mut mt1: Tape = Tape::replaying_strict(&[1, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut mfs, &mut mt1);
        assert!(matches!(rt::tape::check_exact(&mt1), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut mfs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut mfs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        let (mut dfs, _) = rt::simfs_test_divergent_pair(ordered, 0, 1)?;
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::SyncAs {
                fd: dfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::Close(dfd))?;
        let _ = rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Write {
                path: Str::lit("/other"),
                bytes: vec![9],
            },
        )?;
        let mut dt1: Tape = Tape::replaying_strict(&[0, 0]);
        rt::sim::sim_fs_crash_from(&mut dfs, &mut dt1);
        assert!(matches!(rt::tape::check_exact(&dt1), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut dfs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut dfs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        let (mut kfs, _) = rt::simfs_test_divergent_pair(ordered, 0, 1)?;
        let kfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut kfs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut kfs,
            &SimOp::SyncAs {
                fd: kfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut kfs, &SimOp::Close(kfd))?;
        // Dropping barrier 0 leaves /a dirty against disk [1u8] (pick 0 keeps [1u8]) while /b stays ten.
        // Dropping barrier 0 leaves /a dirty against disk [1u8] (pick 0 keeps [1u8]) while /b stays ten.
        let mut kt0: Tape = Tape::replaying_strict(&[0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut kfs, &mut kt0);
        assert!(matches!(rt::tape::check_exact(&kt0), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut kfs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut kfs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        let (mut pfs, _) = rt::simfs_test_divergent_pair(ordered, 0, 1)?;
        let pfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::SyncAs {
                fd: pfd,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut pfs,
            &SimOp::WriteAt {
                fd: pfd,
                at: 0,
                bytes: vec![7, 7],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Close(pfd))?;
        let mut expected_post: Vec<u8> = vec![2; 10];
        expected_post[0] = 7;
        expected_post[1] = 7;
        let mut pt1: Tape = Tape::replaying_strict(&[1, 0, 0, 0, 1]);
        rt::sim::sim_fs_crash_from(&mut pfs, &mut pt1);
        assert!(matches!(rt::tape::check_exact(&pt1), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut pfs, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut pfs, &SimOp::Read(Str::lit("/b")))?)
                == expected_post
        );
        // 4. Without any sync or write, a second crash reads each alias's own live entry (zero file cuts).
        // 4. Without any sync or write, a second crash reads each alias's own live entry (zero file cuts).
        let (mut ufs, _) = rt::simfs_test_divergent_pair(plain, 0, 1)?;
        let mut ut2: Tape = Tape::replaying_strict(&[0, 0]);
        rt::sim::sim_fs_crash_from(&mut ufs, &mut ut2);
        assert!(matches!(rt::tape::check_exact(&ut2), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut ufs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut ufs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        // 5. EIO rollback with drop_dirty_on_sync_eio after a divergent crash reverts live and later barriers to synced.
        // 5. EIO rollback with drop_dirty_on_sync_eio after a divergent crash reverts live and later barriers to synced.
        let mut efs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            ordered_volatile: true,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Write {
                path: Str::lit("/a"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Link {
                from: Str::lit("/a"),
                to: Str::lit("/b"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Write {
                path: Str::lit("/w"),
                bytes: vec![3],
            },
        )?;
        let ew0: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: ew0,
                at: 0,
                bytes: rt::clone_vec(&ten),
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut efs, &SimOp::Close(ew0))?;
        let mut et0: Tape = Tape::replaying_strict(&[0, 0, 0, 1]);
        rt::sim::sim_fs_crash_from(&mut efs, &mut et0);
        assert!(matches!(rt::tape::check_exact(&et0), None));
        let efd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: efd,
                at: 0,
                bytes: vec![9, 9],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::SyncAs {
                fd: efd,
                mode: SyncMode::Ordered,
            },
        )?;
        let ewfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::Open {
                path: Str::lit("/w"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::WriteAt {
                fd: ewfd,
                at: 0,
                bytes: vec![8],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut efs,
            &SimOp::SyncAs {
                fd: ewfd,
                mode: SyncMode::Ordered,
            },
        )?;
        efs.faults = SimFsFaults {
            eio_at: efs.ops + 1,
            space: 0,
            ordered_volatile: true,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut efs, &SimOp::Sync(efd)), libc::EIO);
        assert_eq!(efs.barriers.len() as u64, 1);
        assert!(
            efs.live
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        assert!(
            efs.live
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        assert!(
            efs.barriers[0]
                .live
                .files
                .lookup(&Str::lit("/a"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        assert!(
            efs.barriers[0]
                .live
                .files
                .lookup(&Str::lit("/b"))
                .unwrap_or_else(|| Vec::new())
                == ten
        );
        let mut et1: Tape = Tape::replaying_strict(&[0, 0, 0, 0, 0]);
        rt::sim::sim_fs_crash_from(&mut efs, &mut et1);
        assert!(matches!(rt::tape::check_exact(&et1), None));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut efs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut efs, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut efs, &SimOp::Read(Str::lit("/w")))?)
                == vec![3]
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_live_is_std_sim_memtree_and_std_sim_mem_tree_helpers_operate_without_std_test() {
    rt::testing::check(|| {
        let fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let mut t: MemTree = fs.live;
        rt::sim::mem_tree_create_dir(&mut t, "/sub")?;
        rt::sim::mem_tree_write(&mut t, "/sub/f", &vec![1, 2, 3])?;
        rt::sim::mem_tree_symlink(&mut t, "/sub/ln", "f")?;
        assert_eq!(&*rt::sim::mem_tree_read_link(&t, "/sub/ln")?, "f");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/sub/ln")?, "/sub/f");
        assert!(rt::sim::mem_tree_read(&t, "/sub/f")? == vec![1, 2, 3]);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn mem_tree_resolve_rejects_dot_dot_across_missing_or_non_dir_segments_and_keeps_root_and_relative_walks()
 {
    rt::testing::check(|| {
        let mut t = rt::sim::mem_tree();
        rt::sim::mem_tree_create_dir(&mut t, "/dir")?;
        rt::sim::mem_tree_create_dir(&mut t, "/meta")?;
        rt::sim::mem_tree_create_dir(&mut t, "/repo")?;
        rt::sim::mem_tree_make_dir_all(&mut t, "/deep/wt")?;
        rt::sim::mem_tree_create_dir(&mut t, "/deep/common")?;
        rt::sim::mem_tree_write(&mut t, "/plain-file", &vec![1])?;
        rt::sim::mem_tree_symlink(&mut t, "/alias", "missing/../meta")?;
        rt::sim::mem_tree_symlink(&mut t, "/alias-file", "plain-file/../meta")?;
        rt::sim::mem_tree_symlink(&mut t, "/alias-ok", "dir/../meta")?;
        rt::sim::mem_tree_symlink(&mut t, "/repo/wt-link", "../deep/wt")?;
        rt::sim::mem_tree_symlink(&mut t, "/dangling", "no-such")?;
        rt::sim::mem_tree_symlink(&mut t, "/chain-dangling", "dangling")?;
        rt::sim::mem_tree_symlink(&mut t, "/file-link", "plain-file")?;
        rt::sim::mem_tree_symlink(&mut t, "/file-dot-link", "/plain-file/.")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop-a", "loop-b")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop-b", "loop-a")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop-dot", "loop-dot/..")?;
        // Regression cases: alias -> missing/../meta, ../missing/../meta, ../plain-file/../meta.
        // Regression cases: alias -> missing/../meta, ../missing/../meta, ../plain-file/../meta.
        assert!(rt::resolve_err_kind(&t, "/alias") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/repo/../alias") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/repo/../missing/../meta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/missing/../meta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/missing/..") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/missing/./../meta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/missing//../meta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/a/b/../c") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/dir/b/../c") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/repo/../plain-file/../meta") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "/plain-file/../meta") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "/plain-file/./..") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "/alias-file") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "/plain-file/b/../c") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "/file-dot-link") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "/file-link/../meta") == Some(IoKind::NotDir));
        // Backslash separators honor the same POSIX component checks.
        // Backslash separators honor the same POSIX component checks.
        assert!(
            rt::resolve_err_kind(&t, "\\repo\\..\\missing\\..\\meta") == Some(IoKind::NotFound)
        );
        assert!(
            rt::resolve_err_kind(&t, "\\repo\\..\\plain-file\\..\\meta") == Some(IoKind::NotDir)
        );
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "\\dir\\..\\meta")?, "/meta");
        // Valid dot-dot folding, symlink-before-dot-dot, and root clamping stay intact.
        // Valid dot-dot folding, symlink-before-dot-dot, and root clamping stay intact.
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/dir/../meta")?, "/meta");
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "/repo/../dir/../meta")?,
            "/meta"
        );
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/alias-ok")?, "/meta");
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "/repo/wt-link/../common")?,
            "/deep/common"
        );
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/dir/..")?, "/");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/")?, "/");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/..")?, "/");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/../a")?, "/a");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/../../meta")?, "/meta");
        assert!(rt::resolve_err_kind(&t, "/../missing/../meta") == Some(IoKind::NotFound));
        // Dangling symlinks and missing trailing components without `..` stay folded; `..` after them fails.
        // Dangling symlinks and missing trailing components without `..` stay folded; `..` after them fails.
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "/dangling")?, "/no-such");
        assert!(rt::resolve_err_kind(&t, "/dangling/../meta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "/chain-dangling/..") == Some(IoKind::NotFound));
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "/dir/new-leaf")?,
            "/dir/new-leaf"
        );
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "/missing/tail")?,
            "/missing/tail"
        );
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "/dir/../missing/tail")?,
            "/missing/tail"
        );
        // Relative paths: valid dir/../meta succeeds, extra parents stay at `.`, missing/file `..` fails.
        // Relative paths: valid dir/../meta succeeds, extra parents stay at `.`, missing/file `..` fails.
        rt::sim::mem_tree_make_dir_all(&mut t, "rdir/sub")?;
        rt::sim::mem_tree_create_dir(&mut t, "rmeta")?;
        rt::sim::mem_tree_write(&mut t, "rplain", &vec![2])?;
        rt::sim::mem_tree_symlink(&mut t, "ralias", "missing/../rmeta")?;
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, ".")?, ".");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "..")?, ".");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "../rmeta")?, "rmeta");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "rdir/..")?, ".");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "rdir/../rmeta")?, "rmeta");
        assert_eq!(&*rt::sim::mem_tree_resolve(&t, "./rdir/../rmeta")?, "rmeta");
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "rdir/sub/../rmeta")?,
            "rdir/rmeta"
        );
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "rdir/../../rmeta")?,
            "rmeta"
        );
        rt::sim::mem_tree_symlink(&mut t, "cycle", "../cycle")?;
        assert!(rt::resolve_err_kind(&t, "cycle") == Some(IoKind::Other(libc::ELOOP)));
        rt::sim::mem_tree_symlink(&mut t, "rdir/climb-dangling", "../../../no-such")?;
        assert_eq!(
            &*rt::sim::mem_tree_resolve(&t, "rdir/climb-dangling")?,
            "no-such"
        );
        assert!(rt::resolve_err_kind(&t, "rdir/climb-dangling/..") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "ralias") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "missing/../rmeta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "../missing/../rmeta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "rdir/../missing/../rmeta") == Some(IoKind::NotFound));
        assert!(rt::resolve_err_kind(&t, "rplain/../rmeta") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "rdir/../rplain/../rmeta") == Some(IoKind::NotDir));
        assert!(rt::resolve_err_kind(&t, "../rplain/../rmeta") == Some(IoKind::NotDir));
        // Symlink-loop detection remains intact, including cycles traversing `..`.
        // Symlink-loop detection remains intact, including cycles traversing `..`.
        assert!(rt::resolve_err_kind(&t, "/loop-a") == Some(IoKind::Other(libc::ELOOP)));
        assert!(rt::resolve_err_kind(&t, "/loop-dot") == Some(IoKind::Other(libc::ELOOP)));
        rt::sim::mem_tree_make_dir_all(&mut t, "/mk/./first/../second")?;
        assert!(rt::sim::mem_tree_exists(&t, "/mk/first")?);
        assert!(rt::sim::mem_tree_exists(&t, "/mk/second")?);
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn checks_simfs_self_copy_dispatches_resolve_before_invalid_and_propagates_resolve_faults() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::SimCopySpyDisk::provide();
            let _layer_7 = rt::sys::SimFs::provide();

            let replace: CopyOptions = CopyOptions {
                overwrite: CopyOverwrite::Replace,
                mode: CopyMode::Preserve,
            };
            let fail_exists: CopyOptions = CopyOptions {
                overwrite: CopyOverwrite::FailIfExists,
                mode: CopyMode::Preserve,
            };
            // Same-path overwrite copy dispatches Stat(from), Stat(to), Resolve(from), Resolve(to), never Read/Write.
            // Same-path overwrite copy dispatches Stat(from), Stat(to), Resolve(from), Resolve(to), never Read/Write.
            rt::sim_copy_spy_ctrl::reset_trace(0);
            assert!(
                (match 'try_1: {
                    let _ = match rt::sys::fs::copy_file_with("/a", "/a", replace) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/a",
                })
            );
            assert!(
                rt::sim_copy_spy_ctrl::take_trace()
                    == vec![
                        Str::lit("stat:/a"),
                        Str::lit("stat:/a"),
                        Str::lit("resolve:/a"),
                        Str::lit("resolve:/a")
                    ]
            );
            assert!(rt::sim_copy_spy_ctrl::read_live("/a") == vec![1, 2, 3, 4]);
            // Hard-link overwrite copy dispatches both Resolves before rejecting Invalid.
            // Hard-link overwrite copy dispatches both Resolves before rejecting Invalid.
            rt::sim_copy_spy_ctrl::reset_trace(0);
            assert!(
                (match 'try_2: {
                    let _ = match rt::sys::fs::copy_file_with("/a", "/b", replace) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "/b",
                })
            );
            assert!(
                rt::sim_copy_spy_ctrl::take_trace()
                    == vec![
                        Str::lit("stat:/a"),
                        Str::lit("stat:/b"),
                        Str::lit("resolve:/a"),
                        Str::lit("resolve:/b")
                    ]
            );
            assert!(rt::sim_copy_spy_ctrl::read_live("/a") == vec![1, 2, 3, 4]);
            assert!(rt::sim_copy_spy_ctrl::read_live("/b") == vec![1, 2, 3, 4]);
            // Injected error on Resolve(from) propagates instead of Invalid.
            // Injected error on Resolve(from) propagates instead of Invalid.
            rt::sim_copy_spy_ctrl::reset_trace(1);
            assert!(
                (match 'try_3: {
                    let _ = match rt::sys::fs::copy_file_with("/a", "/a", replace) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError {
                        kind: IoKind::Other(code),
                        path,
                    }) => code == libc::EIO && path == "/a",
                    Err(IoError { .. }) => false,
                })
            );
            assert!(
                rt::sim_copy_spy_ctrl::take_trace()
                    == vec![
                        Str::lit("stat:/a"),
                        Str::lit("stat:/a"),
                        Str::lit("resolve:/a")
                    ]
            );
            assert!(rt::sim_copy_spy_ctrl::read_live("/a") == vec![1, 2, 3, 4]);
            // Injected error on Resolve(to) propagates instead of Invalid.
            // Injected error on Resolve(to) propagates instead of Invalid.
            rt::sim_copy_spy_ctrl::reset_trace(2);
            assert!(
                (match 'try_4: {
                    let _ = match rt::sys::fs::copy_file_with("/a", "/b", replace) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError {
                        kind: IoKind::Other(code),
                        path,
                    }) => code == libc::EIO && path == "/b",
                    Err(IoError { .. }) => false,
                })
            );
            assert!(
                rt::sim_copy_spy_ctrl::take_trace()
                    == vec![
                        Str::lit("stat:/a"),
                        Str::lit("stat:/b"),
                        Str::lit("resolve:/a"),
                        Str::lit("resolve:/b")
                    ]
            );
            assert!(rt::sim_copy_spy_ctrl::read_live("/a") == vec![1, 2, 3, 4]);
            // FailIfExists still fails at Dst before either Resolve runs.
            // FailIfExists still fails at Dst before either Resolve runs.
            rt::sim_copy_spy_ctrl::reset_trace(1);
            assert!(
                (match 'try_5: {
                    let _ = match rt::sys::fs::copy_file_with("/a", "/a", fail_exists) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) => matches!(kind, IoKind::Exists) && path == "/a",
                })
            );
            assert!(
                rt::sim_copy_spy_ctrl::take_trace()
                    == vec![Str::lit("stat:/a"), Str::lit("stat:/a")]
            );
            assert!(rt::sim_copy_spy_ctrl::read_live("/a") == vec![1, 2, 3, 4]);
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_reuses_closed_fd_slots_patches_writes_in_place_and_reconciles_diverged_hardlinks() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3],
            },
        )?;
        for _ in 0u64..200 {
            let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/f"),
                    how: OpenHow::Read,
                },
            )?);
            assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(fd)));
        }
        assert!(fs.fds.len() <= 2);
        // Double-close on a closed descriptor still fails Invalid.
        // Double-close on a closed descriptor still fails Invalid.
        assert!(!rt::simfs_test_ok(&mut fs, &SimOp::Close(3)));
        assert_eq!(fs.files_by_id.len(), 1);
        // Closing the last fd of an unlinked inode still prunes its bytes immediately.
        // Closing the last fd of an unlinked inode still prunes its bytes immediately.
        let ufd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Remove(Str::lit("/f"))));
        assert_eq!(fs.files_by_id.len(), 1);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(ufd)));
        assert!(fs.files_by_id.len() == 0 && fs.synced.len() == 0);
        // Even if a test clears an unlinked fd slot directly in fs.fds, a later Close still prunes it.
        // Even if a test clears an unlinked fd slot directly in fs.fds, a later Close still prunes it.
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/keep"),
                bytes: vec![1],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/orphan"),
                bytes: vec![2, 3],
            },
        )?;
        let kfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/keep"),
                how: OpenHow::Read,
            },
        )?);
        let ofd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/orphan"),
                how: OpenHow::Read,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Remove(Str::lit("/orphan"))
        ));
        assert_eq!(fs.files_by_id.len(), 2);
        set_at(&mut fs.fds, (ofd - 3) as u64, None).unwrap_or_else(|_| ());
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(kfd)));
        assert_eq!(fs.files_by_id.len(), 1);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Remove(Str::lit("/keep"))
        ));
        assert_eq!(fs.files_by_id.len(), 0);
        // In-place append, sparse gap pad, overwrite, and truncate grow/shrink match across reads.
        // In-place append, sparse gap pad, overwrite, and truncate grow/shrink match across reads.
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/g"),
                how: OpenHow::Truncate,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: vec![10, 11]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteAt {
                fd: wfd,
                at: 5,
                bytes: vec![20, 21]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteAt {
                fd: wfd,
                at: 1,
                bytes: vec![99, 98, 97]
            }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/g")))?)
                == vec![10, 99, 98, 97, 0, 20, 21]
        );
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Truncate { fd: wfd, len: 9 }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/g")))?)
                == vec![10, 99, 98, 97, 0, 20, 21, 0, 0]
        );
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Truncate { fd: wfd, len: 3 }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/g")))?)
                == vec![10, 99, 98]
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(wfd)));
        // Writing to a 1-byte short write past EOF preserves the zero-padded prefix.
        // Writing to a 1-byte short write past EOF preserves the zero-padded prefix.
        let mut sfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let sfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut sfs,
            &SimOp::Open {
                path: Str::lit("/s"),
                how: OpenHow::Truncate,
            },
        )?);
        assert_eq!(
            rt::simfs_test_err(
                &mut sfs,
                &SimOp::WriteAt {
                    fd: sfd,
                    at: 4,
                    bytes: vec![7]
                }
            ),
            libc::EIO
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut sfs, &SimOp::Read(Str::lit("/s")))?)
                == vec![0, 0, 0, 0]
        );
        assert!(rt::simfs_test_ok(&mut sfs, &SimOp::Close(sfd)));
        // Writing through a diverged post-crash hardlink reconciles both live aliases.
        // Writing through a diverged post-crash hardlink reconciles both live aliases.
        let (mut dfs, did) = rt::simfs_test_divergent_pair(
            SimFsFaults {
                eio_at: 0,
                space: 0,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            },
            0,
            1,
        )?;
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut dfs,
            &SimOp::Open {
                path: Str::lit("/b"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut dfs,
            &SimOp::WriteAt {
                fd: dfd,
                at: 0,
                bytes: vec![42]
            }
        ));
        assert!(rt::simfs_test_ok(&mut dfs, &SimOp::Close(dfd)));
        let want: Vec<u8> = vec![42, 2, 2, 2, 2, 2, 2, 2, 2, 2];
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut dfs, &SimOp::Read(Str::lit("/a")))?)
                == want
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut dfs, &SimOp::Read(Str::lit("/b")))?)
                == want
        );
        assert!(!dfs.diverged_inodes.contains(&did));
        // Truncating after unlinking one half of a diverged pair still reconciles the survivor to files_by_id.
        // Truncating after unlinking one half of a diverged pair still reconciles the survivor to files_by_id.
        let (mut tfs, _) = rt::simfs_test_divergent_pair(
            SimFsFaults {
                eio_at: 0,
                space: 0,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            },
            0,
            1,
        )?;
        assert!(rt::simfs_test_ok(&mut tfs, &SimOp::Remove(Str::lit("/b"))));
        let tfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut tfs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut tfs,
            &SimOp::Truncate { fd: tfd, len: 3 }
        ));
        assert!(rt::simfs_test_ok(&mut tfs, &SimOp::Close(tfd)));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut tfs, &SimOp::Read(Str::lit("/a")))?)
                == vec![2, 2, 2]
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_write_all_with_empty_bytes_preserves_size_and_cursor_past_eof_and_still_validates_fd() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sim::SimDisk::provide();
            let _layer_6 = rt::sys::SimFs::provide();

            rt::sys::fs::make_dir_all("/empty_dir")?;
            {
                let fd: Fd = rt::sys::fs::open("/empty_w", OpenHow::ReadWriteCreate)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::write_all(fd, b"abc")?;
                rt::sys::fs::truncate(fd, 1)?;
                rt::sys::fs::write_all(fd, b"")?;
                assert_eq!(rt::sys::fs::size(fd)?, 1);
                assert!(rt::sys::fs::read("/empty_w")? == vec![97]);
                rt::sys::fs::write_all(fd, b"x")?;
                assert_eq!(rt::sys::fs::size(fd)?, 4);
                assert!(rt::sys::fs::read("/empty_w")? == vec![97, 0, 0, 120]);
            }
            // Empty write_all still rejects read-only, closed, invalid, and directory descriptors.
            // Empty write_all still rejects read-only, closed, invalid, and directory descriptors.
            let ro: Fd = rt::sys::fs::open("/empty_w", OpenHow::Read)?;
            let ro_raw: i32 = ro.raw;
            assert!(
                (match 'try_1: {
                    match rt::sys::fs::write_all(ro, b"") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) =>
                        matches!(kind, IoKind::Invalid) && path == "/empty_w",
                })
            );
            rt::sys::fs::close(ro)?;
            {
                let stale: Fd = rt::os::from_raw(ro_raw);
                let _stale_guard = Scoped::new(stale, rt::sys::close_quiet);
                assert!(
                    (match 'try_2: {
                        match rt::sys::fs::write_all(stale, b"") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                    })
                );
            }
            {
                let bad: Fd = rt::os::from_raw(-1);
                let _bad_guard = Scoped::new(bad, rt::sys::close_quiet);
                assert!(
                    (match 'try_3: {
                        match rt::sys::fs::write_all(bad, b"") {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
                    })
                );
            }
            {
                let dfd: Fd = rt::sys::fs::open("/empty_dir", OpenHow::Read)?;
                let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
                assert!(
                    (match 'try_4: {
                        match rt::sys::fs::write_all(dfd, b"") {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) =>
                            matches!(kind, IoKind::IsDir) && path == "/empty_dir",
                    })
                );
            }
        }
        // Empty WriteFd does not charge space past EOF, advance write_ops, or move the cursor.
        // Empty WriteFd does not charge space past EOF, advance write_ops, or move the cursor.
        let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 3,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let wfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWriteCreate,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: vec![97, 98, 99]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Truncate { fd: wfd, len: 1 }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/g"),
                bytes: vec![1, 2]
            }
        ));
        let ops_before: u64 = fs.write_ops;
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: Vec::new()
            }
        ));
        assert_eq!(fs.write_ops, ops_before);
        let rw_pos_ok: bool = match &fs.fds[(wfd - 3) as u64 as usize] {
            Some(d) => d.pos == 3,
            None => false,
        };
        assert!(rw_pos_ok);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/f")))?)
                == vec![97]
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Remove(Str::lit("/g"))));
        fs.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: wfd,
                bytes: vec![120]
            }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/f")))?)
                == vec![97, 0, 0, 120]
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(wfd)));
        // Empty WriteFd on an Append descriptor also leaves its cursor untouched.
        // Empty WriteFd on an Append descriptor also leaves its cursor untouched.
        let afd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::Append,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: afd,
                bytes: Vec::new()
            }
        ));
        let ap_pos_ok: bool = match &fs.fds[(afd - 3) as u64 as usize] {
            Some(d) => d.pos == 0,
            None => false,
        };
        assert!(ap_pos_ok);
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(afd)));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn mem_tree_open_resolves_trailing_slash_symlink_to_dir_while_keeping_notdir_createnew_o_nofollow_and_loop_errors()
 {
    rt::testing::check(|| {
        let mut t: MemTree = rt::sim::mem_tree();
        let mut ino: Map<Str, u64> = rt::Map::new();
        let mut next_id: u64 = 0;
        let mut fds: Vec<Option<SimFd>> = Vec::new();
        rt::sim::mem_tree_create_dir(&mut t, "/real_dir")?;
        rt::sim::mem_tree_write(&mut t, "/real_file", &vec![1, 2])?;
        rt::sim::mem_tree_symlink(&mut t, "/link_dir", "/real_dir")?;
        rt::sim::mem_tree_symlink(&mut t, "/link_file", "/real_file")?;
        rt::sim::mem_tree_symlink(&mut t, "/link_dangling", "/nope")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop_a", "/loop_b")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop_b", "/loop_a")?;
        // Symlink-to-dir with trailing slash opens the target directory for read modes.
        // Symlink-to-dir with trailing slash opens the target directory for read modes.
        let opened: MemTreeOpened = rt::sim::mem_tree_open(
            &mut t,
            &mut ino,
            &mut next_id,
            &mut fds,
            "/link_dir/",
            OpenHow::Read,
        )?;
        assert!(opened.is_dir && !opened.existed && opened.path == "/real_dir");
        let opened_nb: MemTreeOpened = rt::sim::mem_tree_open(
            &mut t,
            &mut ino,
            &mut next_id,
            &mut fds,
            "/link_dir/",
            OpenHow::ReadNonBlock,
        )?;
        assert!(opened_nb.is_dir && opened_nb.path == "/real_dir" && opened_nb.id == opened.id);
        // Write mode on symlink-to-dir with trailing slash fails IsDir.
        // Write mode on symlink-to-dir with trailing slash fails IsDir.
        let is_dir_err: IoKind = match 'try_1: {
            let _ = match rt::sim::mem_tree_open(
                &mut t,
                &mut ino,
                &mut next_id,
                &mut fds,
                "/link_dir/",
                OpenHow::WriteOnly,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(is_dir_err, IoKind::IsDir));
        // CreateNew fails Exists and O_NOFOLLOW fails Invalid on symlink-to-dir with trailing slash.
        // CreateNew fails Exists and O_NOFOLLOW fails Invalid on symlink-to-dir with trailing slash.
        let cn_err: IoKind = match 'try_2: {
            let _ = match rt::sim::mem_tree_open(
                &mut t,
                &mut ino,
                &mut next_id,
                &mut fds,
                "/link_dir/",
                OpenHow::CreateNew,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(cn_err, IoKind::Exists));
        for &how in [
            OpenHow::ReadWriteCreateNoFollow,
            OpenHow::ReadWriteNoFollow,
            OpenHow::ReadNonBlockNoFollow,
            OpenHow::WriteOnlyNoFollow,
        ]
        .iter()
        {
            let nf_err: IoKind = match 'try_4: {
                let _ = match rt::sim::mem_tree_open(
                    &mut t,
                    &mut ino,
                    &mut next_id,
                    &mut fds,
                    "/link_dir/",
                    how,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(nf_err, IoKind::Invalid));
        }
        // Regular file and symlink-to-file with trailing slash keep NotDir (including CreateNew on file).
        // Regular file and symlink-to-file with trailing slash keep NotDir (including CreateNew on file).
        for &p in ["/real_file/", "/link_file/"].iter() {
            let nd_err: IoKind = match 'try_6: {
                let _ = match rt::sim::mem_tree_open(
                    &mut t,
                    &mut ino,
                    &mut next_id,
                    &mut fds,
                    p,
                    OpenHow::Read,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(IoKind::NotFound)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(matches!(nd_err, IoKind::NotDir));
        }
        let file_cn_err: IoKind = match 'try_7: {
            let _ = match rt::sim::mem_tree_open(
                &mut t,
                &mut ino,
                &mut next_id,
                &mut fds,
                "/real_file/",
                OpenHow::CreateNew,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(file_cn_err, IoKind::NotDir));
        // Dangling symlink with trailing slash fails NotFound on read and NotDir without creating target on create.
        // Dangling symlink with trailing slash fails NotFound on read and NotDir without creating target on create.
        let dang_r: IoKind = match 'try_8: {
            let _ = match rt::sim::mem_tree_open(
                &mut t,
                &mut ino,
                &mut next_id,
                &mut fds,
                "/link_dangling/",
                OpenHow::Read,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(IoKind::Invalid)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(dang_r, IoKind::NotFound));
        let dang_c: IoKind = match 'try_9: {
            let _ = match rt::sim::mem_tree_open(
                &mut t,
                &mut ino,
                &mut next_id,
                &mut fds,
                "/link_dangling/",
                OpenHow::ReadWriteCreate,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(matches!(dang_c, IoKind::NotDir) && !t.files.contains(&Str::lit("/nope")));
        // Symlink loop with trailing slash reports ELOOP.
        // Symlink loop with trailing slash reports ELOOP.
        let loop_err: IoKind = match 'try_10: {
            let _ = match rt::sim::mem_tree_open(
                &mut t,
                &mut ino,
                &mut next_id,
                &mut fds,
                "/loop_a/",
                OpenHow::Read,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(
            (match loop_err {
                IoKind::Other(code) => code == libc::ELOOP,
                _ => false,
            })
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn mem_tree_exists_follows_trailing_slash_while_preserving_lstat_semantics_for_bare_symlinks() {
    rt::testing::check(|| {
        let mut t: MemTree = rt::sim::mem_tree();
        rt::sim::mem_tree_create_dir(&mut t, "/dir")?;
        rt::sim::mem_tree_write(&mut t, "/file", &vec![7])?;
        rt::sim::mem_tree_symlink(&mut t, "/link_dir", "/dir")?;
        rt::sim::mem_tree_symlink(&mut t, "/link_file", "/file")?;
        rt::sim::mem_tree_symlink(&mut t, "/dangling", "/nope")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop_a", "/loop_b")?;
        rt::sim::mem_tree_symlink(&mut t, "/loop_b", "/loop_a")?;
        // Without trailing slash: lstat semantics (all entries exist, including dangling and loop links).
        // Without trailing slash: lstat semantics (all entries exist, including dangling and loop links).
        assert!(rt::sim::mem_tree_exists(&t, "/")?);
        assert!(rt::sim::mem_tree_exists(&t, "/dir")?);
        assert!(rt::sim::mem_tree_exists(&t, "/file")?);
        assert!(rt::sim::mem_tree_exists(&t, "/link_dir")?);
        assert!(rt::sim::mem_tree_exists(&t, "/link_file")?);
        assert!(rt::sim::mem_tree_exists(&t, "/dangling")?);
        assert!(rt::sim::mem_tree_exists(&t, "/loop_a")?);
        assert!(!rt::sim::mem_tree_exists(&t, "/missing")?);
        assert!(!rt::sim::mem_tree_exists(&t, "")?);
        // With trailing slash: only directories and symlinks to directories exist; non-dirs/dangling return false.
        // With trailing slash: only directories and symlinks to directories exist; non-dirs/dangling return false.
        assert!(rt::sim::mem_tree_exists(&t, "/dir/")?);
        assert!(rt::sim::mem_tree_exists(&t, "/link_dir/")?);
        assert!(rt::sim::mem_tree_exists(&t, "\\link_dir\\")?);
        assert!(!rt::sim::mem_tree_exists(&t, "/file/")?);
        assert!(!rt::sim::mem_tree_exists(&t, "/file\\")?);
        assert!(!rt::sim::mem_tree_exists(&t, "/link_file/")?);
        assert!(!rt::sim::mem_tree_exists(&t, "/dangling/")?);
        assert!(!rt::sim::mem_tree_exists(&t, "/missing/")?);
        // Trailing slash on a symlink loop propagates ELOOP.
        // Trailing slash on a symlink loop propagates ELOOP.
        let loop_err: IoKind = match 'try_1: {
            let _ = match rt::sim::mem_tree_exists(&t, "/loop_a/") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(
            (match loop_err {
                IoKind::Other(code) => code == libc::ELOOP,
                _ => false,
            })
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_run_rolls_back_fs_edges_on_failing_mutations_so_sim_fs_cut_sweep_passes() {
    rt::testing::check(|| {
        let base: CutSweep = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();
            let _layer_3 = rt::DurableCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        let with_fails: CutSweep = {
            let _layer_4 = rt::sim::SimDisk::provide();
            let _layer_5 = rt::sys::SimFs::provide();
            let _layer_6 = rt::FailingEdgeCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(with_fails.baseline());
        assert!(with_fails.passed());
        assert_eq!(with_fails.edges(), base.edges());
        let (bad_at, bad_before): (u64, bool) = with_fails.first_bad();
        assert!(bad_at == 0 && !bad_before);
        // Direct SimFs check: failing mutations (error or injected fault) leave edges unchanged when cut did not fire.
        // Direct SimFs check: failing mutations (error or injected fault) leave edges unchanged when cut did not fire.
        let mut fs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 1,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/d")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Cut {
                at: 1,
                before: false,
            },
        )?;
        assert!(!rt::simfs_test_ok(
            &mut fs,
            &SimOp::Remove(Str::lit("/d/missing"))
        ));
        assert!(!rt::simfs_test_ok(
            &mut fs,
            &SimOp::CreateDir(Str::lit("/d"))
        ));
        assert!(!rt::simfs_test_ok(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/d/f"),
                bytes: vec![1]
            }
        ));
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        // The first succeeding mutation still hits edge 1 (after) and keeps edges == 1 and hit == true.
        // The first succeeding mutation still hits edge 1 (after) and keeps edges == 1 and hit == true.
        let cut_fired: bool = match 'try_7: {
            let _ = match rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Write {
                    path: Str::lit("/d/f"),
                    bytes: vec![1],
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Other(code),
                ..
            }) => code == rt::sim::CUT_ERRNO,
            Err(IoError { .. }) => false,
        };
        assert!(cut_fired);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        // Empty WriteAt early return still counts as a completed edge (not rolled back by errdefer).
        // Empty WriteAt early return still counts as a completed edge (not rolled back by errdefer).
        let mut fs2: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs2,
            &SimOp::Open {
                path: Str::lit("/e"),
                how: OpenHow::ReadWriteCreate,
            },
        )?);
        let _ = rt::sim::sim_fs_run(
            &mut fs2,
            &SimOp::Cut {
                at: 0,
                before: false,
            },
        )?;
        assert!(rt::simfs_test_ok(
            &mut fs2,
            &SimOp::WriteAt {
                fd,
                at: 0,
                bytes: Vec::new()
            }
        ));
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs2, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(&mut fs2, &SimOp::Close(fd)));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_run_keeps_edges_and_fires_after_cut_on_mutating_short_writes_and_drop_dirty_on_sync_eio()
{
    rt::testing::check(|| {
        // sim_fs_cut_sweep sees both the short write and retry and stops on the intermediate prefix at (1, false).
        // sim_fs_cut_sweep sees both the short write and retry and stops on the intermediate prefix at (1, false).
        let sweep: CutSweep = {
            let _layer_1 = rt::sim::SimDisk::provide();
            let _layer_2 = rt::sys::SimFs::provide();
            let _layer_3 = rt::ShortWriteCutTarget::provide();

            rt::sim::sim_fs_cut_sweep()?
        };
        assert!(sweep.baseline());
        assert_eq!(sweep.edges(), 2);
        assert!(!sweep.passed());
        let (bad_at, bad_before): (u64, bool) = sweep.first_bad();
        assert!(bad_at == 1 && !bad_before);
        // WriteAt short write followed by retry counts both edges.
        // WriteAt short write followed by retry counts both edges.
        let mut wa: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        assert!(rt::simfs_test_ok(
            &mut wa,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let wafd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut wa,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut wa,
            &SimOp::Cut {
                at: 0,
                before: false
            }
        ));
        assert_eq!(
            rt::simfs_test_err(
                &mut wa,
                &SimOp::WriteAt {
                    fd: wafd,
                    at: 0,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            libc::EIO
        );
        assert!(rt::simfs_test_read_f(&mut wa)? == vec![10, 20, 3, 4]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wa, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut wa,
            &SimOp::WriteAt {
                fd: wafd,
                at: 0,
                bytes: vec![10, 20, 30, 40]
            }
        ));
        assert!(rt::simfs_test_read_f(&mut wa)? == vec![10, 20, 30, 40]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wa, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 2,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(&mut wa, &SimOp::Close(wafd)));
        // WriteAt after-cut (at: 1, before: false) stops on the applied half-prefix and freezes retries.
        // WriteAt after-cut (at: 1, before: false) stops on the applied half-prefix and freezes retries.
        let mut wac: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        assert!(rt::simfs_test_ok(
            &mut wac,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let wacfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut wac,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut wac,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        assert_eq!(
            rt::simfs_test_err(
                &mut wac,
                &SimOp::WriteAt {
                    fd: wacfd,
                    at: 0,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wac, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        assert!(rt::simfs_test_read_f(&mut wac)? == vec![10, 20, 3, 4]);
        assert_eq!(
            rt::simfs_test_err(
                &mut wac,
                &SimOp::WriteAt {
                    fd: wacfd,
                    at: 0,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            rt::sim::CUT_ERRNO
        );
        assert!(rt::simfs_test_read_f(&mut wac)? == vec![10, 20, 3, 4]);
        assert!(rt::simfs_test_ok(&mut wac, &SimOp::Close(wacfd)));
        // WriteFd short write counts the edge, advances cursor by len / 2, and cuts on the half-prefix.
        // WriteFd short write counts the edge, advances cursor by len / 2, and cuts on the half-prefix.
        let mut wf: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        assert!(rt::simfs_test_ok(
            &mut wf,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let wffd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut wf,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut wf,
            &SimOp::Cut {
                at: 0,
                before: false
            }
        ));
        assert_eq!(
            rt::simfs_test_err(
                &mut wf,
                &SimOp::WriteFd {
                    fd: wffd,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            libc::EIO
        );
        assert!(rt::simfs_test_read_f(&mut wf)? == vec![10, 20, 3, 4]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wf, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut wf,
            &SimOp::WriteFd {
                fd: wffd,
                bytes: vec![30, 40]
            }
        ));
        assert!(rt::simfs_test_read_f(&mut wf)? == vec![10, 20, 30, 40]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wf, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 2,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(&mut wf, &SimOp::Close(wffd)));
        let mut wfc: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        assert!(rt::simfs_test_ok(
            &mut wfc,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let wfcfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut wfc,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut wfc,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        assert_eq!(
            rt::simfs_test_err(
                &mut wfc,
                &SimOp::WriteFd {
                    fd: wfcfd,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wfc, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        assert!(rt::simfs_test_read_f(&mut wfc)? == vec![10, 20, 3, 4]);
        assert!(rt::simfs_test_ok(&mut wfc, &SimOp::Close(wfcfd)));
        // Non-mutating 1-byte short writes in place and pre-mutation EIO still roll back fs.edges;
        // a 1-byte short write past EOF zero-pads and keeps the edge.
        // Non-mutating 1-byte short writes in place and pre-mutation EIO still roll back fs.edges;
        // a 1-byte short write past EOF zero-pads and keeps the edge.
        let mut nm: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        assert!(rt::simfs_test_ok(
            &mut nm,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let nmfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut nm,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut nm,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        nm.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: nm.write_ops + 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut nm,
                &SimOp::WriteAt {
                    fd: nmfd,
                    at: 0,
                    bytes: vec![99]
                }
            ),
            libc::EIO
        );
        assert!(rt::simfs_test_read_f(&mut nm)? == vec![1, 2, 3, 4]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut nm, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        nm.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: nm.write_ops + 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut nm,
                &SimOp::WriteFd {
                    fd: nmfd,
                    bytes: vec![99]
                }
            ),
            libc::EIO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut nm, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        nm.faults = SimFsFaults {
            eio_at: nm.ops + 1,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut nm,
                &SimOp::WriteAt {
                    fd: nmfd,
                    at: 0,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            libc::EIO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut nm, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        nm.faults = SimFsFaults {
            eio_at: nm.ops + 1,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut nm,
                &SimOp::WriteFd {
                    fd: nmfd,
                    bytes: vec![10, 20, 30, 40]
                }
            ),
            libc::EIO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut nm, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        nm.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: nm.write_ops + 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut nm,
                &SimOp::WriteAt {
                    fd: nmfd,
                    at: 6,
                    bytes: vec![99]
                }
            ),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut nm, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        assert!(rt::simfs_test_read_f(&mut nm)? == vec![1, 2, 3, 4, 0, 0]);
        assert!(rt::simfs_test_ok(&mut nm, &SimOp::Close(nmfd)));
        // drop_dirty_on_sync_eio keeps the edge and fires after-cut when it reverts dirty live bytes
        // or drops a queued ordered barrier, and rolls back when sync EIO leaves state unchanged.
        // drop_dirty_on_sync_eio keeps the edge and fires after-cut when it reverts dirty live bytes
        // or drops a queued ordered barrier, and rolls back when sync EIO leaves state unchanged.
        let mut ds: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        assert!(rt::simfs_test_ok(
            &mut ds,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let dsfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut ds,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut ds,
            &SimOp::WriteAt {
                fd: dsfd,
                at: 0,
                bytes: vec![9, 9, 9, 9]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut ds,
            &SimOp::Cut {
                at: 0,
                before: false
            }
        ));
        ds.faults = SimFsFaults {
            eio_at: ds.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: false,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut ds, &SimOp::Sync(dsfd)), libc::EIO);
        assert!(rt::simfs_test_read_f(&mut ds)? == vec![9, 9, 9, 9]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut ds, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        ds.faults = SimFsFaults {
            eio_at: ds.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut ds, &SimOp::Sync(dsfd)), libc::EIO);
        assert!(rt::simfs_test_read_f(&mut ds)? == vec![1, 2, 3, 4]);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut ds, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut ds,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        ds.faults = SimFsFaults {
            eio_at: ds.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut ds, &SimOp::Sync(dsfd)), libc::EIO);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut ds, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(&mut ds, &SimOp::Close(dsfd)));
        let mut dsc: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        assert!(rt::simfs_test_ok(
            &mut dsc,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let dscfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut dsc,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut dsc,
            &SimOp::WriteAt {
                fd: dscfd,
                at: 0,
                bytes: vec![9, 9, 9, 9]
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut dsc,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        dsc.faults = SimFsFaults {
            eio_at: dsc.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(&mut dsc, &SimOp::Sync(dscfd)),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut dsc, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        assert!(rt::simfs_test_read_f(&mut dsc)? == vec![1, 2, 3, 4]);
        assert!(rt::simfs_test_ok(&mut dsc, &SimOp::Close(dscfd)));
        let mut dsb: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
        assert!(rt::simfs_test_ok(
            &mut dsb,
            &SimOp::Write {
                path: Str::lit("/f"),
                bytes: vec![1, 2, 3, 4]
            }
        ));
        let dsbfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut dsb,
            &SimOp::Open {
                path: Str::lit("/f"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut dsb,
            &SimOp::SyncAs {
                fd: dsbfd,
                mode: SyncMode::Ordered
            }
        ));
        assert_eq!(dsb.barriers.len() as u64, 1);
        assert!(rt::simfs_test_ok(
            &mut dsb,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        dsb.faults = SimFsFaults {
            eio_at: dsb.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: true,
            ordered_volatile: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(&mut dsb, &SimOp::Sync(dsbfd)),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut dsb, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        assert_eq!(dsb.barriers.len() as u64, 0);
        assert!(rt::simfs_test_ok(&mut dsb, &SimOp::Close(dsbfd)));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_run_rolls_back_edges_on_1_byte_short_write_over_identical_post_crash_hardlinks() {
    rt::testing::check(|| {
        let (mut wa, wa_id) = rt::simfs_test_synced_hardlink_pair()?;
        let wafd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut wa,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut wa,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        wa.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut wa,
                &SimOp::WriteAt {
                    fd: wafd,
                    at: 0,
                    bytes: vec![99]
                }
            ),
            libc::EIO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wa, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        assert!(!wa.diverged_inodes.contains(&wa_id));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut wa, &SimOp::Read(Str::lit("/a")))?)
                == vec![1, 2, 3, 4]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut wa, &SimOp::Read(Str::lit("/b")))?)
                == vec![1, 2, 3, 4]
        );
        assert!(rt::simfs_test_ok(&mut wa, &SimOp::Close(wafd)));
        let (mut wf, wf_id) = rt::simfs_test_synced_hardlink_pair()?;
        let wffd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut wf,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut wf,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        wf.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut wf,
                &SimOp::WriteFd {
                    fd: wffd,
                    bytes: vec![99]
                }
            ),
            libc::EIO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut wf, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        assert!(!wf.diverged_inodes.contains(&wf_id));
        assert!(rt::simfs_test_ok(&mut wf, &SimOp::Close(wffd)));
        let (mut div, _) = rt::simfs_test_divergent_pair(
            SimFsFaults {
                eio_at: 0,
                space: 0,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            },
            0,
            1,
        )?;
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut div,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut div,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        div.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: div.write_ops + 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(
                &mut div,
                &SimOp::WriteAt {
                    fd: dfd,
                    at: 0,
                    bytes: vec![99]
                }
            ),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut div, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        let ten: Vec<u8> = vec![2; 10];
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut div, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut div, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        assert!(rt::simfs_test_ok(&mut div, &SimOp::Close(dfd)));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn sim_fs_run_rolls_back_edges_on_drop_dirty_on_sync_eio_over_identical_post_crash_hardlinks() {
    rt::testing::check(|| {
        let (mut fs, id) = rt::simfs_test_synced_hardlink_pair()?;
        let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        fs.faults = SimFsFaults {
            eio_at: fs.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::Sync(fd)), libc::EIO);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        assert!(!fs.diverged_inodes.contains(&id));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/a")))?)
                == vec![1, 2, 3, 4]
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/b")))?)
                == vec![1, 2, 3, 4]
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(fd)));
        let (mut div, _) = rt::simfs_test_divergent_pair(
            SimFsFaults {
                eio_at: 0,
                space: 0,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            },
            0,
            1,
        )?;
        let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut div,
            &SimOp::Open {
                path: Str::lit("/a"),
                how: OpenHow::ReadWrite,
            },
        )?);
        assert!(rt::simfs_test_ok(
            &mut div,
            &SimOp::Cut {
                at: 1,
                before: false
            }
        ));
        div.faults = SimFsFaults {
            eio_at: div.ops + 1,
            space: 0,
            drop_dirty_on_sync_eio: true,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert_eq!(
            rt::simfs_test_err(&mut div, &SimOp::Sync(dfd)),
            rt::sim::CUT_ERRNO
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut div, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: true
            }
        ));
        let ten: Vec<u8> = vec![2; 10];
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut div, &SimOp::Read(Str::lit("/a")))?) == ten
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut div, &SimOp::Read(Str::lit("/b")))?) == ten
        );
        assert!(rt::simfs_test_ok(&mut div, &SimOp::Close(dfd)));
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_symlink_and_simop_symlink_assign_inodes_gate_edges_faults_and_persist_on_parent_sync() {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/sub")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/sub/file"),
                bytes: "v".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Cut {
                at: 0,
                before: false,
            },
        )?;
        let meta0: u64 = fs.meta_ops;
        fs.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            meta_eio_at: meta0 + 1,
            eintr_mask: 0,
            read_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        // Invalid requests fail before touching edges or meta_eio_at.
        // Invalid requests fail before touching edges or meta_eio_at.
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::new(),
                    link: Str::lit("/sub/e1")
                }
            ) == Some(IoKind::NotFound)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::new()
                }
            ) == Some(IoKind::NotFound)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("a\0b"),
                    link: Str::lit("/sub/e2")
                }
            ) == Some(IoKind::Invalid)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/sub/e\03")
                }
            ) == Some(IoKind::Invalid)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/missing/ln")
                }
            ) == Some(IoKind::NotFound)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/sub/file/ln")
                }
            ) == Some(IoKind::NotDir)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/sub/file")
                }
            ) == Some(IoKind::Exists)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/sub")
                }
            ) == Some(IoKind::Exists)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/")
                }
            ) == Some(IoKind::Exists)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/sub/")
                }
            ) == Some(IoKind::Exists)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/t"),
                    link: Str::lit("/sub/new/")
                }
            ) == Some(IoKind::NotDir)
        );
        assert_eq!(fs.meta_ops, meta0);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        // Valid request hits armed meta_eio_at, leaves state clean, and rolls back edges.
        // Valid request hits armed meta_eio_at, leaves state clean, and rolls back edges.
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/target"),
                    link: Str::lit("/sub/ln")
                }
            ),
            libc::EIO
        );
        assert!(
            !fs.live.links.contains(&Str::lit("/sub/ln")) && !fs.ino.contains(&Str::lit("/sub/ln"))
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        // Subsequent valid request succeeds, assigns a distinct inode, and advances edges by 1.
        // Subsequent valid request succeeds, assigns a distinct inode, and advances edges by 1.
        let dir_ino: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Stat(Str::lit("/sub")),
        )?)
        .inode;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Symlink {
                target: Str::lit("/target"),
                link: Str::lit("/sub/ln"),
            },
        )?;
        let ln_ino: u64 = fs.ino.get_cloned(&Str::lit("/sub/ln")).unwrap_or(0);
        assert!(ln_ino != 0 && ln_ino != dir_ino);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Symlink {
                    target: Str::lit("/other"),
                    link: Str::lit("/sub/ln")
                }
            ) == Some(IoKind::Exists)
        );
        assert!(
            matches!(rt::sim::sim_fs_run(&mut fs, &SimOp::ReadLink(Str::lit("/sub/ln")))?, SimOut::Text(text) if text == "/target")
        );
        // Unsynced symlink may drop on crash; once parent directory is synced it survives every seed.
        // Unsynced symlink may drop on crash; once parent directory is synced it survives every seed.
        let mut saw_drop: bool = false;
        for seed in 0u64..16 {
            let mut unsynced: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut unsynced, &SimOp::MakeDirAll(Str::lit("/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut unsynced,
                &SimOp::Symlink {
                    target: Str::lit("/target"),
                    link: Str::lit("/sub/ln"),
                },
            )?;
            rt::sim::sim_fs_crash(&mut unsynced, seed);
            if unsynced.live.links.contains(&Str::lit("/sub/ln")) {
                assert!(
                    unsynced.live.links.get_cloned(&Str::lit("/sub/ln"))
                        == Some(Str::lit("/target"))
                );
            } else {
                saw_drop = true;
                assert!(!unsynced.ino.contains(&Str::lit("/sub/ln")));
            }
            let mut synced: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::MakeDirAll(Str::lit("/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Symlink {
                    target: Str::lit("/target"),
                    link: Str::lit("/sub/ln"),
                },
            )?;
            let sid: u64 = synced.ino.get_cloned(&Str::lit("/sub/ln")).unwrap_or(0);
            assert!(sid != 0);
            let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Sync(dfd))?;
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Close(dfd))?;
            rt::sim::sim_fs_crash(&mut synced, seed);
            assert!(
                matches!(rt::sim::sim_fs_run(&mut synced, &SimOp::ReadLink(Str::lit("/sub/ln")))?, SimOut::Text(text) if text == "/target")
            );
            assert!(synced.ino.get_cloned(&Str::lit("/sub/ln")) == Some(sid));
        }
        assert!(saw_drop);
        // OpenHow.ReadWriteCreateNew and ReadWriteCreateTrunc count as mutating edges on SimFs.
        // OpenHow.ReadWriteCreateNew and ReadWriteCreateTrunc count as mutating edges on SimFs.
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Cut {
                at: 0,
                before: false,
            },
        )?;
        let cn: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/sub/cn"),
                how: OpenHow::ReadWriteCreateNew,
            },
        )?);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: cn,
                bytes: "rw".as_bytes().to_vec()
            }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: cn,
                    at: 0,
                    len: 8
                }
            )?) == "rw".as_bytes().to_vec()
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(cn)));
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/sub/cn"),
                    how: OpenHow::ReadWriteCreateNew
                }
            ) == Some(IoKind::Exists)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/sub/ln"),
                    how: OpenHow::ReadWriteCreateNew
                }
            ) == Some(IoKind::Exists)
        );
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/sub/cn"),
                to: Str::lit("/sub/cn_sib"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Cut {
                at: 0,
                before: false,
            },
        )?;
        let ct: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/sub/cn"),
                how: OpenHow::ReadWriteCreateTrunc,
            },
        )?);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(&mut fs, &SimOp::StatFd(ct))?).len,
            0
        );
        assert!(rt::simfs_test_ok(
            &mut fs,
            &SimOp::WriteFd {
                fd: ct,
                bytes: "z".as_bytes().to_vec()
            }
        ));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::ReadAt {
                    fd: ct,
                    at: 0,
                    len: 8
                }
            )?) == "z".as_bytes().to_vec()
        );
        assert!(rt::simfs_test_ok(&mut fs, &SimOp::Close(ct)));
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/sub/cn_sib"))
            )?) == "z".as_bytes().to_vec()
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::ReadWriteCreateTrunc
                }
            ) == Some(IoKind::IsDir)
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_set_times_set_times_nofollow_and_set_times_fd_support_parity_faults_edges_and_crash_durability()
 {
    rt::testing::check(|| {
        // 1. Layer parity (At, Omit, Now, symlink vs target, dangling, trailing slash, fd ops, .. forwarding).
        // 1. Layer parity (At, Omit, Now, symlink vs target, dangling, trailing slash, fd ops, .. forwarding).
        {
            let _layer_2 = rt::sim::SimDisk::provide();
            let _layer_3 = rt::sys::SimFs::provide();

            rt::sys::fs::create_dir("/sub")?;
            rt::sys::fs::write("/sub/f", &"v".as_bytes().to_vec())?;
            rt::sys::fs::symlink("/sub/f", "/ln")?;
            rt::sys::fs::symlink("/sub", "/dln")?;
            rt::sys::fs::symlink("/gone", "/dead")?;
            assert_eq!(rt::sys::fs::stat("/sub/f")?.modified.ns, 0);
            rt::sys::fs::set_times(
                "/sub/f",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 111 }),
            )?;
            assert_eq!(rt::sys::fs::stat("/sub/f")?.modified.ns, 111);
            rt::sys::fs::set_times("/sub/f", FileTime::Now, FileTime::Omit)?;
            assert_eq!(rt::sys::fs::stat("/sub/f")?.modified.ns, 111);
            rt::sys::fs::set_times("/sub/f", FileTime::Omit, FileTime::Now)?;
            assert_eq!(rt::sys::fs::stat("/sub/f")?.modified.ns, 1);
            rt::sys::fs::set_times("/sub/f", FileTime::Omit, FileTime::Now)?;
            assert_eq!(rt::sys::fs::stat("/sub/f")?.modified.ns, 2);
            rt::sys::fs::set_times_nofollow(
                "/ln",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 222 }),
            )?;
            assert!(
                rt::sys::fs::lstat("/ln")?.modified.ns == 222
                    && rt::sys::fs::stat("/sub/f")?.modified.ns == 2
            );
            rt::sys::fs::set_times("/ln", FileTime::Omit, FileTime::At(Timestamp { ns: 333 }))?;
            assert!(
                rt::sys::fs::stat("/sub/f")?.modified.ns == 333
                    && rt::sys::fs::lstat("/ln")?.modified.ns == 222
            );
            rt::sys::fs::set_times_nofollow(
                "/dead",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 444 }),
            )?;
            assert_eq!(rt::sys::fs::lstat("/dead")?.modified.ns, 444);
            rt::sys::fs::set_times_nofollow(
                "/dln/",
                FileTime::Omit,
                FileTime::At(Timestamp { ns: 555 }),
            )?;
            assert!(
                rt::sys::fs::stat("/sub")?.modified.ns == 555
                    && rt::sys::fs::lstat("/dln")?.modified.ns == 0
            );
            rt::sys::fs::link_os(
                &rt::OsPath::from_str("/sub/f"),
                &rt::OsPath::from_str("/sub/h"),
            )?;
            assert_eq!(rt::sys::fs::stat("/sub/h")?.modified.ns, 333);
            rt::sys::fs::rename("/sub/h", "/sub/m")?;
            assert_eq!(rt::sys::fs::stat("/sub/m")?.modified.ns, 333);
            {
                let rfd: Fd = rt::sys::fs::open("/sub/f", OpenHow::Read)?;
                let _rfd_guard = Scoped::new(rfd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(
                    rfd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 666 }),
                )?;
                assert!(
                    rt::sys::fs::stat_fd(rfd)?.modified.ns == 666
                        && rt::sys::fs::stat("/sub/f")?.modified.ns == 666
                );
            }
            {
                let dfd: Fd = rt::sys::fs::open("/sub", OpenHow::Read)?;
                let _dfd_guard = Scoped::new(dfd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(
                    dfd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 777 }),
                )?;
                assert_eq!(rt::sys::fs::stat_fd(dfd)?.modified.ns, 777);
            }
            {
                let ufd: Fd = rt::sys::fs::open("/sub/u", OpenHow::ReadWriteCreateNew)?;
                let _ufd_guard = Scoped::new(ufd, rt::sys::close_quiet);
                rt::sys::fs::remove("/sub/u")?;
                rt::sys::fs::set_times_fd(
                    ufd,
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 888 }),
                )?;
                assert_eq!(rt::sys::fs::stat_fd(ufd)?.modified.ns, 888);
            }
            {
                let _layer_1 = rt::ForwardSetTimesSimFs::provide();

                rt::sys::fs::set_times(
                    "/sub/f",
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 901 }),
                )?;
                rt::sys::fs::set_times_nofollow(
                    "/dead",
                    FileTime::Omit,
                    FileTime::At(Timestamp { ns: 902 }),
                )?;
                let fd: Fd = rt::sys::fs::open("/sub/f", OpenHow::Read)?;
                let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
                rt::sys::fs::set_times_fd(fd, FileTime::Omit, FileTime::At(Timestamp { ns: 903 }))?;
                assert!(
                    rt::sys::fs::stat_fd(fd)?.modified.ns == 903
                        && rt::sys::fs::lstat("/dead")?.modified.ns == 902
                );
            }
        }
        // 2. SimOp validation, edge counting, and meta_eio_at rollback.
        // 2. SimOp validation, edge counting, and meta_eio_at rollback.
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/sub")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/sub/f"),
                bytes: "x".as_bytes().to_vec(),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Symlink {
                target: Str::lit("/gone"),
                link: Str::lit("/sub/dead"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Symlink {
                target: Str::lit("/sub/f"),
                link: Str::lit("/sub/ln"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Cut {
                at: 0,
                before: false,
            },
        )?;
        let meta0: u64 = fs.meta_ops;
        fs.faults = SimFsFaults {
            eio_at: 0,
            space: 0,
            meta_eio_at: meta0 + 1,
            eintr_mask: 0,
            read_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        };
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::SetTimes {
                    path: Str::new(),
                    atime: FileTime::Omit,
                    mtime: FileTime::Now,
                    follow: true
                }
            ) == Some(IoKind::NotFound)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/a\0b"),
                    atime: FileTime::Omit,
                    mtime: FileTime::Now,
                    follow: false
                }
            ) == Some(IoKind::Invalid)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/missing"),
                    atime: FileTime::Omit,
                    mtime: FileTime::Now,
                    follow: true
                }
            ) == Some(IoKind::NotFound)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/dead"),
                    atime: FileTime::Omit,
                    mtime: FileTime::Now,
                    follow: true
                }
            ) == Some(IoKind::NotFound)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/ln/"),
                    atime: FileTime::Omit,
                    mtime: FileTime::Now,
                    follow: false
                }
            ) == Some(IoKind::NotDir)
        );
        assert!(
            rt::simfs_test_err_kind(
                &mut fs,
                &SimOp::SetTimesFd {
                    fd: 77,
                    atime: FileTime::Omit,
                    mtime: FileTime::Now
                }
            ) == Some(IoKind::Invalid)
        );
        assert!(fs.meta_ops == meta0 && fs.clock_ns == 0);
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/f"),
                    atime: FileTime::Omit,
                    mtime: FileTime::Now,
                    follow: true
                }
            ),
            libc::EIO
        );
        assert_eq!(fs.clock_ns, 0);
        assert_eq!(
            rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Stat(Str::lit("/sub/f"))
            )?)
            .modified
            .ns,
            0
        );
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 0,
                hit: false
            }
        ));
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::SetTimes {
                path: Str::lit("/sub/f"),
                atime: FileTime::Omit,
                mtime: FileTime::At(Timestamp { ns: 42 }),
                follow: true,
            },
        )?;
        assert!(matches!(
            rt::sim::sim_fs_run(&mut fs, &SimOp::CutState)?,
            SimOut::Cut {
                edges: 1,
                hit: false
            }
        ));
        // 3. Crash durability: unsynced mtime drops; synced file and parent-synced symlink survive all seeds.
        // 3. Crash durability: unsynced mtime drops; synced file and parent-synced symlink survive all seeds.
        for seed in 0u64..16 {
            let mut unsynced: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(
                &mut unsynced,
                &SimOp::Write {
                    path: Str::lit("/f"),
                    bytes: "a".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut unsynced,
                &SimOp::SetTimes {
                    path: Str::lit("/f"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 77 }),
                    follow: true,
                },
            )?;
            rt::sim::sim_fs_crash(&mut unsynced, seed);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut unsynced,
                    &SimOp::Stat(Str::lit("/f"))
                )?)
                .modified
                .ns,
                0
            );
            let mut synced: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::MakeDirAll(Str::lit("/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Write {
                    path: Str::lit("/sub/f"),
                    bytes: "a".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Symlink {
                    target: Str::lit("/sub/f"),
                    link: Str::lit("/sub/ln"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/f"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 77 }),
                    follow: true,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/ln"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 88 }),
                    follow: false,
                },
            )?;
            let fd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Open {
                    path: Str::lit("/sub/f"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Sync(fd))?;
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Close(fd))?;
            let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Sync(dfd))?;
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Close(dfd))?;
            rt::sim::sim_fs_crash(&mut synced, seed);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut synced,
                    &SimOp::Stat(Str::lit("/sub/f"))
                )?)
                .modified
                .ns,
                77
            );
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut synced,
                    &SimOp::Stat(Str::lit("/sub/ln"))
                )?)
                .modified
                .ns,
                88
            );
            // Synced reset back to epoch 0 clears durable mtime too.
            // Synced reset back to epoch 0 clears durable mtime too.
            let fd2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::Open {
                    path: Str::lit("/sub/f"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(
                &mut synced,
                &SimOp::SetTimesFd {
                    fd: fd2,
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 0 }),
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Sync(fd2))?;
            let _ = rt::sim::sim_fs_run(&mut synced, &SimOp::Close(fd2))?;
            rt::sim::sim_fs_crash(&mut synced, seed);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut synced,
                    &SimOp::Stat(Str::lit("/sub/f"))
                )?)
                .modified
                .ns,
                0
            );
        }
        // 4. Synced directory mtime survives crash and reset-to-0 clears it.
        // 4. Synced directory mtime survives crash and reset-to-0 clears it.
        {
            let mut dfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::MakeDirAll(Str::lit("/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut dfs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 555 }),
                    follow: false,
                },
            )?;
            let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut dfs,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::Sync(dfd))?;
            let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::Close(dfd))?;
            rt::sim::sim_fs_crash(&mut dfs, 3);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut dfs,
                    &SimOp::Stat(Str::lit("/sub"))
                )?)
                .modified
                .ns,
                555
            );
            let dfd2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut dfs,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(
                &mut dfs,
                &SimOp::SetTimesFd {
                    fd: dfd2,
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 0 }),
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::Sync(dfd2))?;
            let _ = rt::sim::sim_fs_run(&mut dfs, &SimOp::Close(dfd2))?;
            rt::sim::sim_fs_crash(&mut dfs, 3);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut dfs,
                    &SimOp::Stat(Str::lit("/sub"))
                )?)
                .modified
                .ns,
                0
            );
        }
        // 5. ordered_volatile barrier snapshots preserve symlink/dir/file mtimes at barrier time,
        //    and crash-time directory landing never promotes unsynced symlink or directory mtimes.
        // 5. ordered_volatile barrier snapshots preserve symlink/dir/file mtimes at barrier time,
        //    and crash-time directory landing never promotes unsynced symlink or directory mtimes.
        {
            let mut ofs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::MakeDirAll(Str::lit("/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Write {
                    path: Str::lit("/sub/f"),
                    bytes: "f".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Write {
                    path: Str::lit("/other"),
                    bytes: "o".as_bytes().to_vec(),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Symlink {
                    target: Str::lit("/sub/f"),
                    link: Str::lit("/sub/ln"),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/ln"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 10 }),
                    follow: false,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 60 }),
                    follow: false,
                },
            )?;
            let dfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SyncAs {
                    fd: dfd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(dfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/ln"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 20 }),
                    follow: false,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 70 }),
                    follow: false,
                },
            )?;
            let ofd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Open {
                    path: Str::lit("/other"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Sync(ofd))?;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(ofd))?;
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut ofs,
                    &SimOp::Stat(Str::lit("/sub/ln"))
                )?)
                .modified
                .ns,
                20
            );
            rt::sim::sim_fs_crash(&mut ofs, 0);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut ofs,
                    &SimOp::Stat(Str::lit("/sub/ln"))
                )?)
                .modified
                .ns,
                10
            );
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut ofs,
                    &SimOp::Stat(Str::lit("/sub"))
                )?)
                .modified
                .ns,
                60
            );
            let ffd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Open {
                    path: Str::lit("/sub/f"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimesFd {
                    fd: ffd,
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 30 }),
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SyncAs {
                    fd: ffd,
                    mode: SyncMode::Ordered,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimesFd {
                    fd: ffd,
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 40 }),
                },
            )?;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(ffd))?;
            let ofd2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Open {
                    path: Str::lit("/other"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Sync(ofd2))?;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(ofd2))?;
            rt::sim::sim_fs_crash(&mut ofs, 0);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut ofs,
                    &SimOp::Stat(Str::lit("/sub/f"))
                )?)
                .modified
                .ns,
                30
            );
            // Tape-driven crash that chooses to land every directory still leaves unsynced 50 unpromoted.
            // Tape-driven crash that chooses to land every directory still leaves unsynced 50 unpromoted.
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub/ln"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 50 }),
                    follow: false,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 90 }),
                    follow: false,
                },
            )?;
            let mut tape: Tape = Tape::replaying(&[1, 1, 1, 1, 1, 1]);
            rt::sim::sim_fs_crash_from(&mut ofs, &mut tape);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut ofs,
                    &SimOp::Stat(Str::lit("/sub/ln"))
                )?)
                .modified
                .ns,
                10
            );
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut ofs,
                    &SimOp::Stat(Str::lit("/sub"))
                )?)
                .modified
                .ns,
                60
            );
            // Directory rename replacement and explicit sync after remove prune orphaned mtime entries.
            // Directory rename replacement and explicit sync after remove prune orphaned mtime entries.
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::MakeDirAll(Str::lit("/d_src")))?;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::MakeDirAll(Str::lit("/d_dst")))?;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::SetTimes {
                    path: Str::lit("/d_dst"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 123 }),
                    follow: false,
                },
            )?;
            let dst_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Stat(Str::lit("/d_dst")),
            )?)
            .inode;
            let _ = rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Rename {
                    from: Str::lit("/d_src"),
                    to: Str::lit("/d_dst"),
                },
            )?;
            assert!(!ofs.mtime_by_id.contains(&dst_id));
            let f_id: u64 = rt::simfs_test_meta(rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Stat(Str::lit("/sub/f")),
            )?)
            .inode;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Remove(Str::lit("/sub/f")))?;
            let sdfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut ofs,
                &SimOp::Open {
                    path: Str::lit("/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Sync(sdfd))?;
            let _ = rt::sim::sim_fs_run(&mut ofs, &SimOp::Close(sdfd))?;
            assert!(!ofs.disk_mtime.contains(&f_id));
        }
        // 6. Recreated directories after Remove / RemoveTree do not inherit stale durable mtimes,
        //    and crash-time .Skip landing of a renamed directory subtree preserves synced mtimes
        //    without promoting unsynced updates.
        // 6. Recreated directories after Remove / RemoveTree do not inherit stale durable mtimes,
        //    and crash-time .Skip landing of a renamed directory subtree preserves synced mtimes
        //    without promoting unsynced updates.
        {
            let mut rfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
            let _ = rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 555 }),
                    follow: false,
                },
            )?;
            let afd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/a"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(afd))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(afd))?;
            // Remove + MakeDirAll + Sync "/" + crash -> 0.
            // Remove + MakeDirAll + Sync "/" + crash -> 0.
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Remove(Str::lit("/a")))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
            let rfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(rfd))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(rfd))?;
            rt::sim::sim_fs_crash(&mut rfs, 0);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(&mut rfs, &SimOp::Stat(Str::lit("/a")))?)
                    .modified
                    .ns,
                0
            );
            // RemoveTree (with synced child /a/sub) + MakeDirAll + Sync "/" + crash -> 0.
            // RemoveTree (with synced child /a/sub) + MakeDirAll + Sync "/" + crash -> 0.
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 555 }),
                    follow: false,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 666 }),
                    follow: false,
                },
            )?;
            let afd2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/a"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(afd2))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(afd2))?;
            let sfd2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/a/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(sfd2))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(sfd2))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::RemoveTree(Str::lit("/a")))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
            let rfd2: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(rfd2))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(rfd2))?;
            rt::sim::sim_fs_crash(&mut rfs, 0);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(&mut rfs, &SimOp::Stat(Str::lit("/a")))?)
                    .modified
                    .ns,
                0
            );
            // Pre-existing model gap: simfs_sync_dir_with leaves a stale "/a/sub" entry in fs.disk.dirs
            // after RemoveTree /a + MakeDirAll /a + Sync /; if present, it must keep mtime 0.
            // Pre-existing model gap: simfs_sync_dir_with leaves a stale "/a/sub" entry in fs.disk.dirs
            // after RemoveTree /a + MakeDirAll /a + Sync /; if present, it must keep mtime 0.
            if let Ok(sub_out) = rt::sim::sim_fs_run(&mut rfs, &SimOp::Stat(Str::lit("/a/sub"))) {
                assert_eq!(rt::simfs_test_meta(sub_out).modified.ns, 0);
            }
            // Recreated child synced before syncing its replaced parent keeps its new mtime (888).
            // Recreated child synced before syncing its replaced parent keeps its new mtime (888).
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 555 }),
                    follow: false,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 666 }),
                    follow: false,
                },
            )?;
            let afd3: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/a"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(afd3))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(afd3))?;
            let sfd3: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/a/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(sfd3))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(sfd3))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::RemoveTree(Str::lit("/a")))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::MakeDirAll(Str::lit("/a/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 888 }),
                    follow: false,
                },
            )?;
            let sfd4: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/a/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(sfd4))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(sfd4))?;
            let rfd3: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut rfs,
                &SimOp::Open {
                    path: Str::lit("/"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Sync(rfd3))?;
            let _ = rt::sim::sim_fs_run(&mut rfs, &SimOp::Close(rfd3))?;
            rt::sim::sim_fs_crash(&mut rfs, 0);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(&mut rfs, &SimOp::Stat(Str::lit("/a")))?)
                    .modified
                    .ns,
                0
            );
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut rfs,
                    &SimOp::Stat(Str::lit("/a/sub"))
                )?)
                .modified
                .ns,
                888
            );
            // Pending directory subtree rename landed during crash (.Skip) keeps 555 / 666, not 0 or 999.
            // Pending directory subtree rename landed during crash (.Skip) keeps 555 / 666, not 0 or 999.
            let mut mfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::MakeDirAll(Str::lit("/a/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut mfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 555 }),
                    follow: false,
                },
            )?;
            let mafd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut mfs,
                &SimOp::Open {
                    path: Str::lit("/a"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::Sync(mafd))?;
            let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::Close(mafd))?;
            let _ = rt::sim::sim_fs_run(
                &mut mfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 666 }),
                    follow: false,
                },
            )?;
            let msfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut mfs,
                &SimOp::Open {
                    path: Str::lit("/a/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::Sync(msfd))?;
            let _ = rt::sim::sim_fs_run(&mut mfs, &SimOp::Close(msfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut mfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 999 }),
                    follow: false,
                },
            )?;
            let _ = rt::sim::sim_fs_run(
                &mut mfs,
                &SimOp::Rename {
                    from: Str::lit("/a"),
                    to: Str::lit("/b"),
                },
            )?;
            let mut tape: Tape = Tape::replaying(&[1, 1, 1, 1, 1, 1]);
            rt::sim::sim_fs_crash_from(&mut mfs, &mut tape);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(&mut mfs, &SimOp::Stat(Str::lit("/b")))?)
                    .modified
                    .ns,
                555
            );
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut mfs,
                    &SimOp::Stat(Str::lit("/b/sub"))
                )?)
                .modified
                .ns,
                666
            );
            // Replacing /a via Sync "/" while a synced recreated child has a pending rename (/a/sub -> /a/moved)
            // preserves disk_dir_ino["/a/sub"] and its synced mtime (888) when crash drops the pending rename.
            // Replacing /a via Sync "/" while a synced recreated child has a pending rename (/a/sub -> /a/moved)
            // preserves disk_dir_ino["/a/sub"] and its synced mtime (888) when crash drops the pending rename.
            let mut pfs: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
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
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::MakeDirAll(Str::lit("/a")))?;
            let pafd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Open {
                    path: Str::lit("/a"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Sync(pafd))?;
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Close(pafd))?;
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Remove(Str::lit("/a")))?;
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::MakeDirAll(Str::lit("/a/sub")))?;
            let _ = rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::SetTimes {
                    path: Str::lit("/a/sub"),
                    atime: FileTime::Omit,
                    mtime: FileTime::At(Timestamp { ns: 888 }),
                    follow: false,
                },
            )?;
            let psfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Open {
                    path: Str::lit("/a/sub"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Sync(psfd))?;
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Close(psfd))?;
            let _ = rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Rename {
                    from: Str::lit("/a/sub"),
                    to: Str::lit("/a/moved"),
                },
            )?;
            let prfd: i32 = rt::simfs_test_raw(&rt::sim::sim_fs_run(
                &mut pfs,
                &SimOp::Open {
                    path: Str::lit("/"),
                    how: OpenHow::Read,
                },
            )?);
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Sync(prfd))?;
            let _ = rt::sim::sim_fs_run(&mut pfs, &SimOp::Close(prfd))?;
            let mut zero_tape: Tape = Tape::replaying(&[0, 0, 0, 0, 0, 0]);
            rt::sim::sim_fs_crash_from(&mut pfs, &mut zero_tape);
            assert_eq!(
                rt::simfs_test_meta(rt::sim::sim_fs_run(
                    &mut pfs,
                    &SimOp::Stat(Str::lit("/a/sub"))
                )?)
                .modified
                .ns,
                888
            );
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_follows_symlinks_in_list_and_intermediate_paths_and_syncs_the_resolved_parent_dir_on_write()
 {
    rt::testing::check(|| {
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
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/real/sub")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Symlink {
                target: Str::lit("real"),
                link: Str::lit("/link"),
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Write {
                path: Str::lit("/link/data.txt"),
                bytes: "durable".as_bytes().to_vec(),
            },
        )?;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/link/data.txt"))
            )?) == "durable".as_bytes().to_vec()
        );
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/real/data.txt"))
            )?) == "durable".as_bytes().to_vec()
        );
        let entries: Vec<DirEntry> =
            match rt::sim::sim_fs_run(&mut fs, &SimOp::List(Str::lit("/link")))? {
                SimOut::Entries(entries) => entries,
                _ => Vec::new(),
            };
        assert_eq!(entries.len() as u64, 2);
        // SimOp.Write syncs the resolved parent directory (`/real`), so `/real/data.txt` survives crash.
        // SimOp.Write syncs the resolved parent directory (`/real`), so `/real/data.txt` survives crash.
        rt::sim::sim_fs_crash(&mut fs, 0);
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(
                &mut fs,
                &SimOp::Read(Str::lit("/real/data.txt"))
            )?) == "durable".as_bytes().to_vec()
        );
        Ok(())
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn mem_tree_norm_and_simfs_clamp_parent_steps_at_and() {
    rt::testing::check(|| {
        for (raw, want) in [
            (Str::lit(".."), Str::lit(".")),
            (Str::lit("./.."), Str::lit(".")),
            (Str::lit("../a"), Str::lit("a")),
            (Str::lit("a/../../b"), Str::lit("b")),
            (Str::lit("..\\..\\a"), Str::lit("a")),
            (Str::lit("/.."), Str::lit("/")),
            (Str::lit("/../a"), Str::lit("/a")),
            (Str::lit("/a/../../b"), Str::lit("/b")),
        ]
        .iter()
        {
            assert_eq!(&*rt::sim::mem_tree_norm(raw)?, AsRef::<str>::as_ref(&want));
        }
        {
            let _layer_7 = rt::sim::SimDisk::provide();
            let _layer_8 = rt::sys::SimFs::provide();

            rt::sys::fs::make_dir_all("..")?;
            rt::sys::fs::make_dir_all("../a/b")?;
            rt::sys::fs::create_dir("/a")?;
            assert!(rt::sys::fs::stat("a")?.inode != rt::sys::fs::stat("/a")?.inode);
            for (path, key) in [
                (Str::lit(".."), Str::lit(".")),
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
            rt::sys::fs::write("../a/data", &vec![7])?;
            assert!(rt::sys::fs::read("../../a/data")? == vec![7]);
            rt::sys::fs::symlink("../../../missing", "a/dangling")?;
            assert_eq!(&*rt::sys::fs::resolve("../a/dangling")?, "missing");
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
            rt::sys::fs::write("a/c", &vec![1])?;
            for &blocked in ["a/b/../c", "../a/b/../c"].iter() {
                assert!(
                    (match 'try_6: {
                        match rt::sys::fs::make_dir_all(blocked) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) =>
                            matches!(kind, IoKind::Exists) && path == "a/c",
                    })
                );
            }
            Ok(())
        }
    });
}

// std/sim/fs_tests.blood
#[test]
#[cfg(test)]
fn simfs_incremental_sync_avoids_whole_file_copies_and_matches_across_edits_and_faults() {
    rt::testing::check(|| {
        let mut fs = rt::sim::sim_fs(SimFsFaults {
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
        let open_rw = SimOp::Open {
            path: Str::lit("/f"),
            how: OpenHow::ReadWriteCreate,
        };
        let fd = rt::simfs_test_raw(&rt::sim::sim_fs_run(&mut fs, &open_rw)?);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 0,
                bytes: vec![1; 4096],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(fd))?;
        rt::simfs_test_sync_dir(&mut fs, "/")?;
        // Clean, mid-file overwrite, shrink-truncate, and warmed append syncs all allocate 0 buffers.
        // Clean, mid-file overwrite, shrink-truncate, and warmed append syncs all allocate 0 buffers.
        rt::sync_stable_zero_alloc(&mut fs, fd)?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 100,
                bytes: vec![7, 8],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 200,
                bytes: vec![9],
            },
        )?;
        rt::sync_stable_zero_alloc(&mut fs, fd)?;
        let mid: Vec<u8> = fs
            .disk
            .files
            .lookup(&Str::lit("/f"))
            .unwrap_or_else(|| Vec::new());
        assert_eq!(mid[100], 7);
        assert_eq!(mid[101], 8);
        assert_eq!(mid[200], 9);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 4100,
                bytes: vec![5],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(fd))?;
        let sparse: Vec<u8> = fs
            .disk
            .files
            .lookup(&Str::lit("/f"))
            .unwrap_or_else(|| Vec::new());
        assert_eq!(sparse.len() as u64, 4101);
        assert_eq!(sparse[4099], 0);
        assert_eq!(sparse[4100], 5);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Truncate { fd, len: 102 })?;
        rt::sync_stable_zero_alloc(&mut fs, fd)?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd,
                at: 102,
                bytes: vec![11, 12],
            },
        )?;
        rt::sync_stable_zero_alloc(&mut fs, fd)?;
        let app: Vec<u8> = fs
            .disk
            .files
            .lookup(&Str::lit("/f"))
            .unwrap_or_else(|| Vec::new());
        assert_eq!(app.len() as u64, 104);
        assert_eq!(app[102], 11);
        assert_eq!(app[103], 12);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Truncate { fd, len: 102 })?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Truncate { fd, len: 104 })?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Link {
                from: Str::lit("/f"),
                to: Str::lit("/h"),
            },
        )?;
        rt::simfs_test_sync_dir(&mut fs, "/")?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(fd))?;
        let want: Vec<u8> = fs
            .disk
            .files
            .lookup(&Str::lit("/f"))
            .unwrap_or_else(|| Vec::new());
        assert_eq!(want[102], 0);
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/h"))
                .unwrap_or_else(|| Vec::new())
                == want
        );
        // Short 1-byte write past EOF (take == 0) zero-extends and syncs.
        // Short 1-byte write past EOF (take == 0) zero-extends and syncs.
        fs.faults.short_write_at = fs.write_ops + 1;
        assert_eq!(
            rt::simfs_test_err(
                &mut fs,
                &SimOp::WriteAt {
                    fd,
                    at: 108,
                    bytes: vec![3]
                }
            ),
            libc::EIO
        );
        fs.faults.short_write_at = 0;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(fd))?;
        assert_eq!(
            fs.disk
                .files
                .lookup(&Str::lit("/h"))
                .unwrap_or_else(|| Vec::new())
                .len() as u64,
            108
        );
        // Open-truncate, ordered barrier drain, drop_dirty_on_sync_eio, crash, and unlinked prune.
        // Open-truncate, ordered barrier drain, drop_dirty_on_sync_eio, crash, and unlinked prune.
        let open_tr = SimOp::Open {
            path: Str::lit("/f"),
            how: OpenHow::ReadWriteCreateTrunc,
        };
        let tf = rt::simfs_test_raw(&rt::sim::sim_fs_run(&mut fs, &open_tr)?);
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: tf,
                at: 0,
                bytes: vec![4, 5, 6],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(tf))?;
        fs.faults.ordered_volatile = true;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: tf,
                at: 1,
                bytes: vec![2],
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::SyncAs {
                fd: tf,
                mode: SyncMode::Ordered,
            },
        )?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: tf,
                at: 2,
                bytes: vec![9],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(tf))?;
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/h"))
                .unwrap_or_else(|| Vec::new())
                == vec![4, 2, 9]
        );
        fs.faults.drop_dirty_on_sync_eio = true;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: tf,
                at: 0,
                bytes: vec![8],
            },
        )?;
        fs.faults.eio_at = fs.ops + 1;
        assert_eq!(rt::simfs_test_err(&mut fs, &SimOp::Sync(tf)), libc::EIO);
        fs.faults.eio_at = 0;
        assert!(
            rt::simfs_test_got(rt::sim::sim_fs_run(&mut fs, &SimOp::Read(Str::lit("/f")))?)
                == vec![4, 2, 9]
        );
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: tf,
                at: 0,
                bytes: vec![6],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(tf))?;
        rt::sim::sim_fs_crash(&mut fs, 0);
        let uf = rt::simfs_test_raw(&rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::Open {
                path: Str::lit("/h"),
                how: OpenHow::ReadWrite,
            },
        )?);
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(uf))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/f")))?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Remove(Str::lit("/h")))?;
        let _ = rt::sim::sim_fs_run(
            &mut fs,
            &SimOp::WriteAt {
                fd: uf,
                at: 1,
                bytes: vec![7],
            },
        )?;
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Sync(uf))?;
        assert!(
            fs.disk
                .files
                .lookup(&Str::lit("/h"))
                .unwrap_or_else(|| Vec::new())
                == vec![6, 7, 9]
        );
        let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Close(uf))?;
        assert!(fs.synced.is_empty());
        Ok(())
    });
}
