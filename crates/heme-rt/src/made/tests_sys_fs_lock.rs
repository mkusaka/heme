//! Translated from `std.tests.sys_fs_lock`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn qualified_fs_lock_kind_supports_copy_eq_show_and_fs_lock_supports_both_release_forms() {
    rt::testing::check(|| {
        let shared = Kind::Shared;
        let shared_copy = shared;
        let exclusive = Kind::Exclusive;
        assert!(shared == shared_copy);
        assert!(shared == Kind::Shared);
        assert!(shared != exclusive);
        assert!(exclusive == Kind::Exclusive);
        let shared_text = rt::shown_text(&shared);
        let exclusive_text = rt::shown_text(&exclusive);
        assert!(shared_text != exclusive_text);
        assert!(shared_text.ends_with(".Shared"));
        assert!(exclusive_text.ends_with(".Exclusive"));
        {
            let _layer_1 = rt::sys::MemFs::provide();

            let first: Lock = rt::sys::fs::lock_path("/item", shared)?;
            first.release();
            let second = rt::sys::fs::lock_path("/item", exclusive)?;
            rt::Lock::release(second);
            Ok(())
        }
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn lock_path_holds_exclusively_keeps_the_sentinel_on_release_and_does_not_borrow_path() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();
        let _layer_3 = rt::sys::SystemEnv::provide();
        let _layer_4 = rt::sys::clock::Fixed::provide();

        let temp_dir = rt::TempDir::with_prefix("blood_fs_lock_excl")?;
        let mut temp_dir_scope = Scoped::new(temp_dir, rt::TempDir::close_quiet);
        let temp_dir = &mut *temp_dir_scope;
        let directory = temp_dir.path();
        let target = rt::sys::fs_lock_tests::host_join(&directory, "config.toml");
        let sentinel = rt::sys::fs_lock_tests::host_join(&directory, ".config.toml.lock");
        {
            let guard = {
                let mut transient = rt::sys::fs_lock_tests::host_join(&directory, "config.toml");
                let held = rt::sys::fs::lock_path(&transient, Kind::Exclusive)?;
                transient.push_str(".dropped");
                held
            };
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    assert!(
                        (match rt::sys::fs::exists(&sentinel) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        })
                    );
                    assert!(
                        !(match rt::sys::fs::exists(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        })
                    );
                    match rt::sys::fs_lock_tests::assert_contended(&target, Kind::Exclusive) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    rt::sys::fs_lock_tests::assert_error(
                        &rt::sys::fs_lock_tests::lock_within_error(&target, rt::time::nanos(0)),
                        IoKind::TimedOut,
                        &sentinel,
                    );
                })
            };
            guard.release();
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert!(rt::sys::fs::exists(&sentinel)?);
        let Some(second) = rt::sys::fs::try_lock_path(&target, Kind::Exclusive)? else {
            assert!(false);
            return Ok(());
        };
        rt::Lock::release(second);
        let third = rt::sys::fs::lock_path_within(&target, rt::time::nanos(0), Kind::Exclusive)?;
        third.release();
        assert!(rt::sys::fs::exists(&sentinel)?);
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn shared_locks_coexist_and_exclude_exclusive_locks_in_both_directions() {
    rt::testing::check(|| {
        let _layer_4 = rt::sys::SystemFs::provide();
        let _layer_5 = rt::sys::SystemEnv::provide();

        let temp_dir = rt::TempDir::with_prefix("blood_fs_lock_shared")?;
        let mut temp_dir_scope = Scoped::new(temp_dir, rt::TempDir::close_quiet);
        let temp_dir = &mut *temp_dir_scope;
        let target = rt::sys::fs_lock_tests::host_join(&temp_dir.path(), "state.db");
        {
            let second_reader = {
                let first_reader = rt::sys::fs::lock_path(&target, Kind::Shared)?;
                let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                    rt::Flow::Value({
                        let Some(reader) = (match rt::sys::fs::try_lock_path(&target, Kind::Shared)
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) else {
                            assert!(false);
                            break 'defer_1 rt::Flow::Return(Ok(()));
                        };
                        match rt::sys::fs_lock_tests::assert_contended(&target, Kind::Exclusive) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        reader
                    })
                };
                first_reader.release();
                match end_1__ {
                    rt::Flow::Value(v) => v,
                    rt::Flow::Return(v) => return v,
                }
            };
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    match rt::sys::fs_lock_tests::assert_contended(&target, Kind::Exclusive) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                })
            };
            second_reader.release();
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let Some(writer) = rt::sys::fs::try_lock_path(&target, Kind::Exclusive)? else {
                assert!(false);
                return Ok(());
            };
            let end_3__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_3: {
                rt::Flow::Value({
                    match rt::sys::fs_lock_tests::assert_contended(&target, Kind::Shared) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs_lock_tests::assert_contended(&target, Kind::Exclusive) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                    };
                })
            };
            writer.release();
            match end_3__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        let Some(after) = rt::sys::fs::try_lock_path(&target, Kind::Shared)? else {
            assert!(false);
            return Ok(());
        };
        after.release();
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn lock_path_stays_held_across_atomic_rename_of_the_target_file() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();
        let _layer_3 = rt::sys::SystemEnv::provide();

        let temp_dir = rt::TempDir::with_prefix("blood_fs_lock_rename")?;
        let mut temp_dir_scope = Scoped::new(temp_dir, rt::TempDir::close_quiet);
        let temp_dir = &mut *temp_dir_scope;
        let directory = temp_dir.path();
        let target = rt::sys::fs_lock_tests::host_join(&directory, "data.json");
        let sentinel = rt::sys::fs_lock_tests::host_join(&directory, ".data.json.lock");
        rt::sys::fs::write_atomic(&target, b"v1")?;
        let before_id = rt::sys::fs::stat(&target)?.file_id();
        assert!(before_id.is_some());
        {
            let guard = rt::sys::fs::lock_path(&target, Kind::Exclusive)?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let sentinel_before = (match rt::sys::fs::stat(&sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    })
                    .file_id();
                    assert!(sentinel_before.is_some());
                    match rt::sys::fs::write_atomic(&target, b"v2-replaced") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "v2-replaced"
                    );
                    let after_id = (match rt::sys::fs::stat(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    })
                    .file_id();
                    assert!(after_id.is_some());
                    assert!(after_id != before_id);
                    assert!(
                        (match rt::sys::fs::stat(&sentinel) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        })
                        .file_id()
                            == sentinel_before
                    );
                    match rt::sys::fs_lock_tests::assert_contended(&target, Kind::Exclusive) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                })
            };
            guard.release();
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        let Some(next) = rt::sys::fs::try_lock_path(&target, Kind::Exclusive)? else {
            assert!(false);
            return Ok(());
        };
        next.release();
        assert!(rt::sys::fs::exists(&sentinel)?);
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn path_locking_uses_readwritecreatenofollow_rejects_non_regular_stat_fd_and_closes_fd() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();
        let _layer_3 = rt::FsProbeMemory::provide();
        let _layer_4 = rt::FsProbe::provide();

        let cases: Vec<(StatFault, IoKind)> = vec![
            (StatFault::Kind(FileKind::Other), IoKind::Invalid),
            (StatFault::Kind(FileKind::Symlink), IoKind::Invalid),
            (StatFault::Kind(FileKind::Dir), IoKind::IsDir),
            (StatFault::Fail(IoKind::Denied), IoKind::Denied),
        ];
        for &(fault, want_kind) in cases.iter() {
            rt::fs_probe_control::reset();
            rt::fs_probe_control::set_stat_fault(fault);
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error("/owner"),
                want_kind,
                "/.owner.lock",
            );
            let record = rt::fs_probe_control::snapshot();
            assert!(record.last_how == Some(OpenHow::ReadWriteCreateNoFollow));
            assert_eq!(record.lock_calls, 0);
            record.assert_closed_without_unlock();
        }
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn systemfs_rejects_directory_symlink_and_fifo_sentinels() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();
        let _layer_2 = rt::sys::SystemEnv::provide();

        let temp_dir = rt::TempDir::with_prefix("blood_fs_lock_sentinel")?;
        let mut temp_dir_scope = Scoped::new(temp_dir, rt::TempDir::close_quiet);
        let temp_dir = &mut *temp_dir_scope;
        let directory = temp_dir.path();
        let directory_target = rt::sys::fs_lock_tests::host_join(&directory, "dir_item");
        let directory_sentinel = rt::sys::fs_lock_tests::host_join(&directory, ".dir_item.lock");
        rt::sys::fs::create_dir(&directory_sentinel)?;
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error(&directory_target),
            IoKind::IsDir,
            &directory_sentinel,
        );
        {
            let eloop = IoKind::Other(libc::ELOOP);
            let victim = rt::sys::fs_lock_tests::host_join(&directory, "victim.txt");
            rt::sys::write_text(&victim, "keep")?;
            let symlink_file_target = rt::sys::fs_lock_tests::host_join(&directory, "sym_file");
            let symlink_file_sentinel =
                rt::sys::fs_lock_tests::host_join(&directory, ".sym_file.lock");
            rt::sys::fs::symlink(&victim, &symlink_file_sentinel)?;
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error(&symlink_file_target),
                eloop,
                &symlink_file_sentinel,
            );
            assert_eq!(&*rt::sys::fs::read_text(&victim)?, "keep");
            let absent = rt::sys::fs_lock_tests::host_join(&directory, "absent.txt");
            let dangling_symlink_target =
                rt::sys::fs_lock_tests::host_join(&directory, "sym_dangle");
            let dangling_symlink_sentinel =
                rt::sys::fs_lock_tests::host_join(&directory, ".sym_dangle.lock");
            rt::sys::fs::symlink(&absent, &dangling_symlink_sentinel)?;
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error(&dangling_symlink_target),
                eloop,
                &dangling_symlink_sentinel,
            );
            assert!(!rt::sys::fs::exists(&absent)?);
            let symlink_directory_target = rt::sys::fs_lock_tests::host_join(&directory, "sym_dir");
            let symlink_directory_sentinel =
                rt::sys::fs_lock_tests::host_join(&directory, ".sym_dir.lock");
            rt::sys::fs::symlink(&directory_sentinel, &symlink_directory_sentinel)?;
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error(&symlink_directory_target),
                eloop,
                &symlink_directory_sentinel,
            );
            let fifo_target = rt::sys::fs_lock_tests::host_join(&directory, "pipe_item");
            let fifo_sentinel = rt::sys::fs_lock_tests::host_join(&directory, ".pipe_item.lock");
            {
                let _ = rt::raw::sys::posix_fifo::mkfifo(&fifo_sentinel, 384)?;
            }
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error(&fifo_target),
                IoKind::Invalid,
                &fifo_sentinel,
            );
            Ok(())
        }
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn simfs_supports_lock_path_try_lock_path_shared_mode_rename_and_sentinel_checks() {
    rt::testing::check(|| {
        let _layer_4 = rt::sim::SimDisk::provide();
        let _layer_5 = rt::sys::SimFs::provide();

        rt::sys::fs::make_dir_all("/l")?;
        rt::sys::fs::write_atomic("/l/owner", b"one")?;
        {
            let guard = rt::sys::fs::lock_path("/l/owner", Kind::Exclusive)?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    match rt::sys::fs_lock_tests::assert_contended("/l/owner", Kind::Exclusive) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs_lock_tests::assert_contended("/l/owner", Kind::Shared) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    rt::sys::fs_lock_tests::assert_error(
                        &rt::sys::fs_lock_tests::lock_error("/l/owner"),
                        IoKind::WouldBlock,
                        "/l/.owner.lock",
                    );
                    match rt::sys::fs::write_atomic("/l/owner", b"two") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(
                        &*(match rt::sys::fs::read_text("/l/owner") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "two"
                    );
                    match rt::sys::fs_lock_tests::assert_contended("/l/owner", Kind::Exclusive) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                })
            };
            guard.release();
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert!(rt::sys::fs::exists("/l/.owner.lock")?);
        {
            let Some(first_reader) = rt::sys::fs::try_lock_path("/l/owner", Kind::Shared)? else {
                assert!(false);
                return Ok(());
            };
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    let Some(second_reader) =
                        (match rt::sys::fs::try_lock_path("/l/owner", Kind::Shared) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                    else {
                        assert!(false);
                        break 'defer_2 rt::Flow::Return(Ok(()));
                    };
                    let end_3__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_3: {
                        rt::Flow::Value({
                            match rt::sys::fs_lock_tests::assert_contended(
                                "/l/owner",
                                Kind::Exclusive,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            };
                        })
                    };
                    second_reader.release();
                    match end_3__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_2 rt::Flow::Return(v),
                    }
                })
            };
            first_reader.release();
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        let Some(again) = rt::sys::fs::try_lock_path("/l/owner", Kind::Exclusive)? else {
            assert!(false);
            return Ok(());
        };
        again.release();
        rt::sys::fs::create_dir("/.dir_item.lock")?;
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error("/dir_item"),
            IoKind::IsDir,
            "/.dir_item.lock",
        );
        rt::sys::fs::symlink("/l/owner", "/.link_item.lock")?;
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error("/link_item"),
            IoKind::Invalid,
            "/.link_item.lock",
        );
        Ok(())
    });
}
