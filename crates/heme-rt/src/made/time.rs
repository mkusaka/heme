//! Translated from `std.time`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

/// `std.time.Hour`.
#[inline]
pub const fn Hour(v: u8) -> u8 {
    assert!(v < 24, "std.time.Hour");
    v
}

/// `std.time.Minute`.
#[inline]
pub const fn Minute(v: u8) -> u8 {
    assert!(v < 60, "std.time.Minute");
    v
}

/// `std.time.Nano`.
#[inline]
pub const fn Nano(v: u32) -> u32 {
    assert!(v < 1000000000, "std.time.Nano");
    v
}

/// `std.time.Second`.
#[inline]
pub const fn Second(v: u8) -> u8 {
    assert!(v < 60, "std.time.Second");
    v
}

// std/time.blood
/// [[add_days]] for a shift a caller was handed from outside: `.None` when `n` overflows
/// `i64` or lands past [[std.time.CIVIL_MIN_DAY]]/[[std.time.CIVIL_MAX_DAY]], so a duration no
/// calendar can name is refused rather than trapping. `add_days` keeps its contract.
pub fn add_days_checked(d: Date, n: i64) -> Option<Date> {
    let target: i64 = match rt::time::days_from_civil(d)
        .checked_add(n)
        .ok_or(Overflow {})
    {
        Ok(v) => v,
        Err(Overflow {}) => return None,
    };
    if target < -784_353_015_833i64 || target > 784_351_576_776i64 {
        return None;
    }
    Some(rt::time::civil_from_days(target))
}

// std/time.blood
/// The date and time of `t` on a clock `offset` seconds east of UTC. Adds `offset` in seconds
/// after splitting `t.ns`, so timestamps near `i64.MIN` and `i64.MAX` (1677 and 2262) shift
/// cleanly without nanosecond overflow.
#[inline]
pub fn at_offset(t: Timestamp, offset: i64) -> DateTime {
    let (total_secs, nano): (i64, u32) = rt::split_ns(t.ns);
    if (offset as u64).wrapping_add(86400) <= 172800 {
        let shifted: u64 = total_secs.wrapping_add(offset).wrapping_add(9223459200) as u64; // + 106,753 * 86,400
        let d: u64 = (shifted >> 7u64).wrapping_mul(1628906116) >> 40u64;
        rt::datetime_of_parts(
            (d as i64).wrapping_sub(106753),
            shifted.wrapping_sub(d.wrapping_mul(86400)) as u32,
            nano,
        )
    } else {
        rt::at_offset_wide(total_secs, nano, offset)
    }
}

// std/time.blood
/// The date `n` days after 1970-01-01, for any day of an `i32` year.
#[inline]
pub fn civil_from_days(n: i64) -> Date {
    assert!(n >= -784_353_015_833i64 && n <= 784_351_576_776i64);
    let (year, month, day): (i32, u8, u8) = rt::civil_parts_from_days(n);
    Date { year, month, day }
}

// std/time.blood
/// The date `year-month-day`. Fails `Malformed { at: 0 }` when the month has no such day
/// (`date(2023, Month(2), Day(29))`).
#[inline]
pub fn date(year: i32, month: u8, day: u8) -> Result<Date, Malformed> {
    if day > rt::days_in_month_u8(year, month) {
        Err(Malformed { at: 0 })
    } else {
        Ok(Date { year, month, day })
    }
}

// std/time.blood
/// Days from 1970-01-01 to `d`; negative before it.
#[inline]
pub fn days_from_civil(d: Date) -> i64 {
    let m: u64 = d.month as u64;
    let jan_feb: bool = m <= 2;
    let y0: u64 = ((d.year as i64).wrapping_add(rt::EPOCH_SHIFT_YEARS) as u64)
        .wrapping_sub((if jan_feb { 1 } else { 0 }));
    let m0: u64 = m.wrapping_add((if jan_feb { 12 } else { 0 }));
    let c0: u64 = mul_hi(y0, rt::M_DIV_100) >> 6u64;
    let y_days: u64 = (y0.wrapping_mul(1461) >> 2u64)
        .wrapping_sub(c0)
        .wrapping_add((c0 >> 2u64));
    let m_days: u64 = m0.wrapping_mul(979).wrapping_sub(2919) >> 5u64;
    (y_days.wrapping_add(m_days).wrapping_add(d.day as u64) as i64)
        .wrapping_sub(rt::EPOCH_SHIFT_DAYS.wrapping_add(1))
}

// std/time.blood
#[inline]
pub fn days_in_month(year: i32, month: u8) -> u8 {
    rt::days_in_month_u8(year, month)
}

// std/time.blood
/// Formats `dt` according to `fmt`; see [[std.time.push_civil]] for supported directives.
pub fn format_civil(dt: DateTime, fmt: &str) -> Str {
    let mut buf: [u8; 64] = [0u8; 64];
    let mut out: Str = Str::new();
    let (pos, flushed): (u64, bool) = rt::render_civil(&mut out, &mut buf, dt, fmt);
    if !flushed {
        return Str::from(rt::raw_str_view(&buf[..pos as usize]));
    }
    if pos > 0 {
        rt::push_utf8_buf(&mut out, &buf, pos);
    }
    out
}

// std/time.blood
/// The local date and time of `t`, in the zone the program is given (`std.sys.Clock.Live`
/// for the machine's own). Fails `IoError` when the zone can't answer, rather than reading UTC.
pub fn local(t: Timestamp) -> Result<DateTime, IoError> {
    Ok(rt::time::at_offset(t, rt::sys::clock::zone_offset(t)?))
}

// std/time.blood
/// A `Duration` of `ns` nanoseconds, saturated at `std.i64.MAX` (about 292 years) so a
/// `u64` count never wraps negative.
pub fn nanos(ns: u64) -> Duration {
    Duration {
        ns: ns.min(i64::MAX as u64) as i64,
    }
}

// std/time.blood
/// A `Duration` of `n` whole seconds (`n * 1_000_000_000` nanoseconds).
#[inline]
pub fn seconds(n: i64) -> Duration {
    Duration { ns: n * 1000000000 }
}

// std/time.blood
/// The UTC date and time of `t`.
#[inline]
pub fn utc(t: Timestamp) -> DateTime {
    let (days, secs, nano): (i64, u32, u32) = rt::utc_day_secs(t);
    rt::datetime_of_parts(days, secs, nano)
}

// std/time.blood
/// Wall-clock time now, in nanoseconds since 1970-01-01T00:00:00Z: `std.sys.Clock.wall().ns`.
/// Wire `provide { std.sys.Clock.Live }` for the machine's clock (interpreter and native) or
/// `std.sys.Clock.Fixed` in a test. It can jump; time a span with `std.sys.Clock` or
/// `std.perf.now_ns`, which are monotonic.
#[inline]
pub fn wall_ns() -> i64 {
    rt::sys::clock::wall().ns
}

// std/time.blood
#[inline]
pub fn weekday(d: Date) -> Weekday {
    // 7 * 112,050,430,834 + 3: > -CIVIL_MIN_DAY and congruent to Thu (3) mod 7.
    // 7 * 112,050,430,834 + 3: > -CIVIL_MIN_DAY and congruent to Thu (3) mod 7.
    rt::WEEKDAYS[(rt::time::days_from_civil(d).wrapping_add(784353015841) as u64 % 7) as usize]
}

// std/time.blood
/// Appends `d` as ISO 8601 `YYYY-MM-DD`, formatting negative `i32` years with a leading `'-'`
/// and at least four zero-padded digits.
pub fn push_date(out: &mut Str, d: Date) {
    out.push_str(&rt::date_sso(d));
}

// std/time.blood
#[inline]
pub fn is_leap(year: i32) -> bool {
    let u: u64 = (year as i64).wrapping_add(rt::EPOCH_SHIFT_YEARS) as u64;
    (u & 3) == 0 && (u.wrapping_mul(rt::INV25_U64) > rt::MAX_DIV25_U64 || (u & 15) == 0)
}
