//! Civil dates over a proleptic Gregorian calendar, and the wall clock.

pub use heme_rt::time::{Date, civil_from_days, days_from_civil, days_in_month};

/// A span of time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Duration {
    pub ns: i64,
}

/// Nanoseconds since 1970-01-01, in UTC.
pub fn clock_wall_now_ns() -> i64 {
    #[cfg(test)]
    if let Some(clock) = super::layers::active(&super::testing::CLOCK) {
        return clock.wall_ns();
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_round_trip() {
        assert_eq!(
            days_from_civil(Date {
                year: 1970,
                month: 1,
                day: 1
            }),
            0
        );
        assert_eq!(
            days_from_civil(Date {
                year: 2000,
                month: 3,
                day: 1
            }),
            11_017
        );
        let mut next = civil_from_days(-800_000);
        for n in -800_000..800_000 {
            let d = civil_from_days(n);
            assert_eq!(d, next);
            assert_eq!(days_from_civil(d), n);
            next = if d.day < days_in_month(d.year, d.month) {
                Date {
                    day: d.day + 1,
                    ..d
                }
            } else if d.month < 12 {
                Date {
                    month: d.month + 1,
                    day: 1,
                    ..d
                }
            } else {
                Date {
                    year: d.year + 1,
                    month: 1,
                    day: 1,
                }
            };
        }
    }
}
