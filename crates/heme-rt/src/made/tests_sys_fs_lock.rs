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
fn lock_path_within_with_zero_or_negative_timeout_attempts_once_without_sleeping() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();
        let _layer_3 = rt::FsProbeMemory::provide();
        let _layer_4 = rt::FsProbe::provide();
        let _layer_5 = rt::ClockProbe::provide();

        let timeouts = [
            rt::time::nanos(0),
            rt::Duration { ns: -5 * 1_000_000 },
            Duration { ns: i64::MIN },
        ];
        for &timeout in timeouts.iter() {
            rt::fs_probe_control::reset();
            rt::clock_probe_control::reset(100);
            let guard = rt::sys::fs::lock_path_within("/cfg", timeout, Kind::Exclusive)?;
            let held_fs = rt::fs_probe_control::snapshot();
            let held_clock = rt::clock_probe_control::snapshot();
            assert_eq!(held_fs.open_calls, 1);
            assert_eq!(held_fs.lock_calls, 1);
            assert_eq!(held_fs.close_calls, 0);
            assert_eq!(held_clock.now_calls, 0);
            assert!(held_clock.sleeps.is_empty());
            guard.release();
            let done_fs = rt::fs_probe_control::snapshot();
            assert_eq!(done_fs.unlock_calls, 1);
            assert_eq!(done_fs.close_calls, 1);
            rt::fs_probe_control::reset();
            rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
            rt::clock_probe_control::reset(100);
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_within_error("/cfg", timeout),
                IoKind::TimedOut,
                "/.cfg.lock",
            );
            let failed_fs = rt::fs_probe_control::snapshot();
            let failed_clock = rt::clock_probe_control::snapshot();
            assert_eq!(failed_fs.lock_calls, 1);
            failed_fs.assert_closed_without_unlock();
            assert_eq!(failed_clock.now_calls, 0);
            assert!(failed_clock.sleeps.is_empty());
        }
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn lock_path_within_uses_bounded_backoff_clamps_to_deadline_and_reuses_one_descriptor() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();
        let _layer_2 = rt::FsProbeMemory::provide();
        let _layer_3 = rt::FsProbe::provide();
        let _layer_4 = rt::ClockProbe::provide();

        let ms: i64 = 1_000_000;
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error(
                "/cfg",
                rt::Duration {
                    ns: 200 * 1_000_000,
                },
            ),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let record = rt::fs_probe_control::snapshot();
        let clock = rt::clock_probe_control::snapshot();
        let want_sleeps: Vec<i64> = vec![
            1 * ms,
            2 * ms,
            4 * ms,
            8 * ms,
            16 * ms,
            32 * ms,
            64 * ms,
            64 * ms,
            9 * ms,
        ];
        assert!(clock.sleeps == want_sleeps);
        assert_eq!(clock.now_ns, 200_000_000);
        assert_eq!(record.stat_calls, 1);
        assert_eq!(record.lock_calls, 10);
        record.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::time::nanos(500)),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let submillisecond_clock = rt::clock_probe_control::snapshot();
        let submillisecond_fs = rt::fs_probe_control::snapshot();
        let want_submillisecond: Vec<i64> = vec![500];
        assert!(submillisecond_clock.sleeps == want_submillisecond);
        assert_eq!(submillisecond_fs.lock_calls, 2);
        submillisecond_fs.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::ContendTimes(1));
        rt::clock_probe_control::reset(0);
        let boundary_guard =
            rt::sys::fs::lock_path_within("/cfg", rt::time::nanos(500), Kind::Exclusive)?;
        assert!(rt::clock_probe_control::snapshot().sleeps == want_submillisecond);
        assert_eq!(rt::clock_probe_control::snapshot().now_ns, 500);
        assert_eq!(rt::fs_probe_control::snapshot().lock_calls, 2);
        boundary_guard.release();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::ContendTimes(3));
        rt::clock_probe_control::reset(0);
        let guard = rt::sys::fs::lock_path_within(
            "/cfg",
            rt::Duration { ns: 50 * 1_000_000 },
            Kind::Shared,
        )?;
        let acquired_fs = rt::fs_probe_control::snapshot();
        let acquired_clock = rt::clock_probe_control::snapshot();
        let want_acquired: Vec<i64> = vec![1 * ms, 2 * ms, 4 * ms];
        assert!(acquired_clock.sleeps == want_acquired);
        assert_eq!(acquired_fs.open_calls, 1);
        assert_eq!(acquired_fs.stat_calls, 1);
        assert_eq!(acquired_fs.lock_calls, 4);
        assert!(matches!(
            acquired_fs.last_mode,
            Some(FlockMode::SharedNonBlocking)
        ));
        assert_eq!(acquired_fs.unlock_calls, 0);
        assert_eq!(acquired_fs.close_calls, 0);
        guard.release();
        let released = rt::fs_probe_control::snapshot();
        assert_eq!(released.unlock_calls, 1);
        assert_eq!(released.close_calls, 1);
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn lock_path_within_handles_clock_jumps_past_deadline_and_u64_max_saturation() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();
        let _layer_2 = rt::FsProbeMemory::provide();
        let _layer_3 = rt::FsProbe::provide();
        let _layer_4 = rt::ClockProbe::provide();

        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::clock_probe_control::jump_on_next_sleep(50_000_000);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 10 * 1_000_000 }),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let jump_sleep_clock = rt::clock_probe_control::snapshot();
        let jump_sleep_fs = rt::fs_probe_control::snapshot();
        let want_one_ms: Vec<i64> = vec![1_000_000];
        assert!(jump_sleep_clock.sleeps == want_one_ms);
        assert_eq!(jump_sleep_fs.lock_calls, 2);
        jump_sleep_fs.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::ContendTimes(1));
        rt::clock_probe_control::reset(0);
        rt::clock_probe_control::jump_on_next_sleep(50_000_000);
        let late_guard = rt::sys::fs::lock_path_within(
            "/cfg",
            rt::Duration { ns: 10 * 1_000_000 },
            Kind::Exclusive,
        )?;
        let late_fs = rt::fs_probe_control::snapshot();
        assert!(rt::clock_probe_control::snapshot().sleeps == want_one_ms);
        assert_eq!(late_fs.open_calls, 1);
        assert_eq!(late_fs.lock_calls, 2);
        assert_eq!(late_fs.close_calls, 0);
        late_guard.release();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::clock_probe_control::jump_after_next_now(50_000_000);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 10 * 1_000_000 }),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let jump_open_clock = rt::clock_probe_control::snapshot();
        let jump_open_fs = rt::fs_probe_control::snapshot();
        assert!(jump_open_clock.sleeps.is_empty());
        assert_eq!(jump_open_fs.lock_calls, 1);
        jump_open_fs.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(u64::MAX - 5_000_000);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 10 * 1_000_000 }),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let saturated_clock = rt::clock_probe_control::snapshot();
        let saturated_fs = rt::fs_probe_control::snapshot();
        let want_saturated: Vec<i64> = vec![1_000_000, 2_000_000, 2_000_000];
        assert!(saturated_clock.sleeps == want_saturated);
        assert_eq!(saturated_clock.now_ns, u64::MAX);
        saturated_fs.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(u64::MAX);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 10 * 1_000_000 }),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let max_clock = rt::clock_probe_control::snapshot();
        let max_fs = rt::fs_probe_control::snapshot();
        assert!(max_clock.sleeps.is_empty());
        assert_eq!(max_fs.lock_calls, 1);
        max_fs.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(u64::MAX - 1_000_000);
        let huge = Duration { ns: i64::MAX };
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", huge),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        let huge_clock = rt::clock_probe_control::snapshot();
        let huge_fs = rt::fs_probe_control::snapshot();
        assert!(huge_clock.sleeps == want_one_ms);
        huge_fs.assert_closed_without_unlock();
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn lock_errors_and_try_lock_path_contention_close_the_descriptor_and_attach_sentinel_path() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();
        let _layer_2 = rt::FsProbeMemory::provide();
        let _layer_3 = rt::FsProbe::provide();
        let _layer_4 = rt::ClockProbe::provide();

        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::sys::fs_lock_tests::assert_contended("/cfg", Kind::Exclusive)?;
        let contended = rt::fs_probe_control::snapshot();
        assert!(matches!(
            contended.last_mode,
            Some(FlockMode::ExclusiveNonBlocking)
        ));
        assert_eq!(contended.lock_calls, 1);
        contended.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::Denied));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error("/cfg"),
            IoKind::Denied,
            "/.cfg.lock",
        );
        let blocking = rt::fs_probe_control::snapshot();
        assert!(matches!(blocking.last_mode, Some(FlockMode::Exclusive)));
        blocking.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        let shared_guard = rt::sys::fs::lock_path("/cfg", Kind::Shared)?;
        assert!(matches!(
            rt::fs_probe_control::snapshot().last_mode,
            Some(FlockMode::Shared)
        ));
        shared_guard.release();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::Denied));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::nonblocking_lock_error("/cfg"),
            IoKind::Denied,
            "/.cfg.lock",
        );
        rt::fs_probe_control::snapshot().assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::Denied));
        rt::clock_probe_control::reset(0);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 20 * 1_000_000 }),
            IoKind::Denied,
            "/.cfg.lock",
        );
        assert!(rt::clock_probe_control::snapshot().sleeps.is_empty());
        rt::fs_probe_control::snapshot().assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_unlock_error(Some(IoKind::Denied));
        let unlock_guard = rt::sys::fs::lock_path("/cfg", Kind::Exclusive)?;
        unlock_guard.release();
        let after_unlock_error = rt::fs_probe_control::snapshot();
        assert_eq!(after_unlock_error.unlock_calls, 1);
        assert_eq!(after_unlock_error.close_calls, 1);
        assert!(after_unlock_error.last_closed_fd == after_unlock_error.last_opened_fd);
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn propagated_errors_keep_provider_paths_and_only_lock_wouldblock_counts_as_contention() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();
        let _layer_2 = rt::FsProbeMemory::provide();
        let _layer_3 = rt::FsProbe::provide();
        let _layer_4 = rt::ClockProbe::provide();

        let provider_path = "/provider/reported.lock";
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_error_path(provider_path);
        rt::fs_probe_control::set_open_error(Some(IoKind::Denied));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error("/cfg"),
            IoKind::Denied,
            provider_path,
        );
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_error_path(provider_path);
        rt::fs_probe_control::set_stat_fault(StatFault::Fail(IoKind::Denied));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error("/cfg"),
            IoKind::Denied,
            provider_path,
        );
        rt::fs_probe_control::snapshot().assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_error_path(provider_path);
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::Denied));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_error("/cfg"),
            IoKind::Denied,
            provider_path,
        );
        rt::fs_probe_control::snapshot().assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_error_path(provider_path);
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::Denied));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::nonblocking_lock_error("/cfg"),
            IoKind::Denied,
            provider_path,
        );
        rt::fs_probe_control::snapshot().assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_error_path(provider_path);
        rt::fs_probe_control::set_lock_fault(LockFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::time::nanos(0)),
            IoKind::TimedOut,
            "/.cfg.lock",
        );
        rt::fs_probe_control::snapshot().assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_open_error(Some(IoKind::WouldBlock));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::nonblocking_lock_error("/cfg"),
            IoKind::WouldBlock,
            "/.cfg.lock",
        );
        let open_try = rt::fs_probe_control::snapshot();
        assert_eq!(open_try.open_calls, 1);
        assert_eq!(open_try.lock_calls, 0);
        assert_eq!(open_try.close_calls, 0);
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_open_error(Some(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 20 * 1_000_000 }),
            IoKind::WouldBlock,
            "/.cfg.lock",
        );
        let open_within = rt::fs_probe_control::snapshot();
        let open_within_clock = rt::clock_probe_control::snapshot();
        assert_eq!(open_within.open_calls, 1);
        assert_eq!(open_within.lock_calls, 0);
        assert_eq!(open_within.close_calls, 0);
        assert_eq!(open_within_clock.now_calls, 1);
        assert!(open_within_clock.sleeps.is_empty());
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_stat_fault(StatFault::Fail(IoKind::WouldBlock));
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::nonblocking_lock_error("/cfg"),
            IoKind::WouldBlock,
            "/.cfg.lock",
        );
        let stat_try = rt::fs_probe_control::snapshot();
        assert_eq!(stat_try.lock_calls, 0);
        stat_try.assert_closed_without_unlock();
        rt::fs_probe_control::reset();
        rt::fs_probe_control::set_stat_fault(StatFault::Fail(IoKind::WouldBlock));
        rt::clock_probe_control::reset(0);
        rt::sys::fs_lock_tests::assert_error(
            &rt::sys::fs_lock_tests::lock_within_error("/cfg", rt::Duration { ns: 20 * 1_000_000 }),
            IoKind::WouldBlock,
            "/.cfg.lock",
        );
        let stat_within = rt::fs_probe_control::snapshot();
        assert_eq!(stat_within.lock_calls, 0);
        stat_within.assert_closed_without_unlock();
        assert!(rt::clock_probe_control::snapshot().sleeps.is_empty());
        Ok(())
    });
}

// std/sys/fs/lock_tests.blood
#[test]
#[cfg(test)]
fn sentinel_naming_maps_sibling_paths_and_rejects_invalid_paths_before_opening() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::MemFs::provide();
        let _layer_4 = rt::FsProbeMemory::provide();
        let _layer_5 = rt::FsProbe::provide();
        let _layer_6 = rt::ClockProbe::provide();

        let cases: Vec<(Str, Str)> = {
            vec![
                (Str::lit("foo"), Str::lit(".foo.lock")),
                (Str::lit("/foo"), Str::lit("/.foo.lock")),
                (
                    Str::lit("/a/b/config.toml"),
                    Str::lit("/a/b/.config.toml.lock"),
                ),
                (Str::lit("a/b"), Str::lit("a/.b.lock")),
                (Str::lit("./foo"), Str::lit("./.foo.lock")),
                (Str::lit(".foo"), Str::lit("..foo.lock")),
                (Str::lit("/a/.foo"), Str::lit("/a/..foo.lock")),
                (Str::lit("foo:bar"), Str::lit(".foo:bar.lock")),
            ]
        };
        for (input, expected) in cases.iter() {
            rt::fs_probe_control::reset();
            rt::fs_probe_control::set_open_error(Some(IoKind::Denied));
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error(input),
                IoKind::Denied,
                expected,
            );
            let record = rt::fs_probe_control::snapshot();
            assert_eq!(record.open_calls, 1);
            assert_eq!(&*record.last_path, AsRef::<str>::as_ref(&expected));
            assert!(record.last_how == Some(OpenHow::ReadWriteCreateNoFollow));
        }
        let invalid: Vec<Str> = vec![
            Str::new(),
            Str::lit("/"),
            Str::lit("/a/b/"),
            Str::lit("foo/"),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("/a/."),
            Str::lit("/a/.."),
            Str::lit("\0"),
            Str::lit("a\0b"),
            Str::lit("/a/b\0"),
        ];
        for bad in invalid.iter() {
            rt::fs_probe_control::reset();
            rt::clock_probe_control::reset(0);
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_error(bad),
                IoKind::Invalid,
                bad,
            );
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::nonblocking_lock_error(bad),
                IoKind::Invalid,
                bad,
            );
            rt::sys::fs_lock_tests::assert_error(
                &rt::sys::fs_lock_tests::lock_within_error(
                    bad,
                    rt::Duration { ns: 10 * 1_000_000 },
                ),
                IoKind::Invalid,
                bad,
            );
            assert_eq!(rt::fs_probe_control::snapshot().open_calls, 0);
            assert_eq!(rt::clock_probe_control::snapshot().now_calls, 0);
            assert!(rt::clock_probe_control::snapshot().sleeps.is_empty());
        }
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
