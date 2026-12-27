//! Translated from `std.tests.time`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/time_tests.blood
#[test]
#[cfg(test)]
fn clock_sleep_returns_at_once_for_zero_and_negative_durations_and_nanos_saturates() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::clock::Test::provide();

            rt::sys::clock::sleep(Duration { ns: 0 });
            rt::sys::clock::sleep(Duration { ns: -1 });
            rt::sys::clock::sleep(Duration { ns: i64::MIN });
            assert_eq!(rt::sys::clock::now(), 0);
            rt::sys::clock::sleep(rt::time::nanos(7));
            assert_eq!(rt::sys::clock::now(), 7);
        }
        // A sign slip here (i64.MIN as u64) would block for centuries; the bound only catches that.
        // A sign slip here (i64.MIN as u64) would block for centuries; the bound only catches that.
        {
            let _layer_2 = rt::sys::clock::Live::provide();

            let start: u64 = rt::sys::clock::now();
            rt::sys::clock::sleep(Duration { ns: 0 });
            rt::sys::clock::sleep(Duration { ns: i64::MIN });
            assert!(rt::sys::clock::now() - start < 60_000_000_000);
        }
        assert_eq!(rt::time::nanos(0).ns, 0);
        assert_eq!(rt::time::nanos(i64::MAX as u64).ns, i64::MAX);
        assert_eq!(rt::time::nanos(i64::MAX as u64 + 1).ns, i64::MAX);
        assert_eq!(rt::time::nanos(u64::MAX).ns, i64::MAX);
        Ok(())
    });
}

// std/time_tests.blood
#[test]
#[cfg(test)]
fn at_offset_and_local_handle_i64_min_and_i64_max_without_nanosecond_overflow() {
    rt::testing::check(|| {
        let hi: DateTime = rt::time::at_offset(Timestamp { ns: i64::MAX }, 7200);
        assert!(hi.date.year == 2262 && hi.date.month as u64 == 4 && hi.date.day as u64 == 12);
        assert!(
            hi.time.hour as u64 == 1
                && hi.time.minute as u64 == 47
                && hi.time.second as u64 == 16
                && hi.time.nano as u64 == 854775807
        );
        let lo: DateTime = rt::time::at_offset(Timestamp { ns: i64::MIN }, -28800);
        assert!(lo.date.year == 1677 && lo.date.month as u64 == 9 && lo.date.day as u64 == 20);
        assert!(
            lo.time.hour as u64 == 16
                && lo.time.minute as u64 == 12
                && lo.time.second as u64 == 43
                && lo.time.nano as u64 == 145224192
        );
        let loc_hi: DateTime = {
            let _layer_1 = rt::PlusTwoZone::provide();

            rt::time::local(Timestamp { ns: i64::MAX })?
        };
        assert!(
            loc_hi.date.year == 2262
                && loc_hi.date.day as u64 == 12
                && loc_hi.time.hour as u64 == 1
        );
        let day_back: DateTime = rt::time::at_offset(Timestamp { ns: 0 }, -86400);
        assert!(
            day_back.date.year == 1969
                && day_back.date.month as u64 == 12
                && day_back.date.day as u64 == 31
                && day_back.time.hour as u64 == 0
        );
        Ok(())
    });
}

// std/time_tests.blood
#[test]
#[cfg(test)]
fn timer_elapsed_ns_saturates_to_zero_when_clock_precedes_start_ns() {
    rt::testing::check(|| {
        let future_timer: Timer = Timer {
            start_ns: 5000000000,
        };
        let ns: u64 = {
            let _layer_1 = rt::sys::clock::Fixed::provide();

            future_timer.elapsed_ns()
        };
        let ms: u64 = {
            let _layer_2 = rt::sys::clock::Fixed::provide();

            future_timer.elapsed_ms()
        };
        assert!(ns == 0 && ms == 0);
        Ok(())
    });
}
