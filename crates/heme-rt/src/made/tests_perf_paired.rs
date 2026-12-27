//! Translated from `std.tests.perf_paired`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/paired_tests.blood
#[test]
#[cfg(test)]
fn renew_restarts_the_stale_timeout() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();
        let _layer_3 = rt::sys::clock::Test::provide();

        let cfg: EpochLockConfig = EpochLockConfig {
            stale_after_ns: 1_000,
        };
        let mut a: EpochLock = rt::EpochLock::try_acquire("/l", "agent-a", cfg)?;
        let busy: Option<EpochRecord> = {
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    rt::sys::clock::Test::advance(rt::time::nanos(900));
                    match a.renew() {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    rt::sys::clock::Test::advance(rt::time::nanos(900));
                    match rt::perf::ptest_busy_holder("/l", "agent-b", cfg) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    }
                })
            };

            match end_1__ {
                rt::Flow::Value(v) => v,
                rt::Flow::Return(left_1__) => {
                    if left_1__.is_err() {
                        rt::EpochLock::release_quiet(a);
                    }
                    return left_1__;
                }
            }
        };
        rt::EpochLock::release(a)?;
        assert!(busy != None);
        Ok(())
    });
}

// std/perf/paired_tests.blood
#[test]
#[cfg(test)]
fn a_late_publish_under_an_epoch_older_than_the_top_is_withdrawn() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/l")?;
        let top: EpochRecord = EpochRecord {
            epoch: 3,
            owner: Str::lit("winner"),
            since_ns: 0,
            state: EpochState::Held,
        };
        assert!(rt::perf::elock_publish("/l", &top)?);
        let late: EpochRecord = EpochRecord {
            epoch: 2,
            owner: Str::lit("late"),
            since_ns: 0,
            state: EpochState::Held,
        };
        assert!(!rt::perf::elock_publish("/l", &late)?);
        let again: EpochRecord = EpochRecord {
            epoch: 3,
            owner: Str::lit("twin"),
            since_ns: 0,
            state: EpochState::Held,
        };
        assert!(!rt::perf::elock_publish("/l", &again)?);
        let names: Vec<DirEntry> = rt::sys::fs::list("/l")?;
        assert!(names.len() == 1 && names[0].name == rt::perf::epoch_lock_name(3));
        let Some(held) = rt::EpochLock::peek("/l")? else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(&*held.owner, "winner");
        Ok(())
    });
}

// std/perf/paired_tests.blood
#[test]
#[cfg(test)]
fn a_publish_never_opens_or_links_a_claim_another_contender_left_under_the_same_name() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::make_dir_all("/l")?;
        let theirs: EpochRecord = EpochRecord {
            epoch: 3,
            owner: Str::lit("theirs"),
            since_ns: 0,
            state: EpochState::Held,
        };
        let theirs_text: Str = rt::json::encode::<EpochRecord>(&theirs);
        let planted: Str = rt::path::join(
            "/l",
            &rt::text(&[&rt::perf::elock_digits(3), &".claim-0-0"]),
        );
        rt::sys::fs::write(&planted, &theirs_text.as_bytes().to_vec())?;
        let mine: EpochRecord = EpochRecord {
            epoch: 3,
            owner: Str::lit("mine"),
            since_ns: 0,
            state: EpochState::Held,
        };
        assert!(rt::perf::elock_publish("/l", &mine)?);
        let Some(held) = rt::EpochLock::peek("/l")? else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(&*held.owner, "mine");
        assert_eq!(&*rt::sys::fs::read_text(&planted)?, &*theirs_text);
        assert_eq!(rt::perf::ptest_lock_files("/l")?, 1);
        Ok(())
    });
}

// std/perf/paired_tests.blood
#[test]
#[cfg(test)]
fn a_caller_paused_after_reading_the_clock_fails_lockbusy_when_another_contender_acquires() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();
        let _layer_3 = rt::sys::clock::Test::provide();

        rt::sys::clock::Test::advance(rt::time::nanos(100));
        let cfg: EpochLockConfig = EpochLockConfig {
            stale_after_ns: 1_000,
        };
        let busy: Option<EpochRecord> = {
            let _layer_1 = rt::EpochRaceFs::provide();

            rt::perf::ptest_busy_holder("/l", "agent-a", cfg)?
        };
        let Some(holder) = &busy else {
            assert!(false);
            return Ok(());
        };
        assert!(holder.owner == "agent-b" && holder.epoch == 1 && holder.since_ns == 150);
        assert!(holder.state == EpochState::Held);
        assert_eq!(rt::sys::clock::Test::reading(), 150);
        let Some(held) = rt::EpochLock::peek("/l")? else {
            assert!(false);
            return Ok(());
        };
        assert!(held == *holder);
        assert_eq!(rt::perf::ptest_lock_files("/l")?, 1);
        Ok(())
    });
}
