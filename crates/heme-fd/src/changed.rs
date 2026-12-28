//! `apps/bfd/changed.blood`.
use crate::*;

/// A span with calendar units kept apart from nanoseconds, so `1mo` shifts a calendar month
/// rather than a fixed 30 days, the way `jiff` reads it for `fd`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChangeSpan {
pub(crate) years: i64,
pub(crate) months: i64,
pub(crate) days: i64,
pub(crate) nanos: i64,
}

/// One term's unit: its kind (`0` years, `1` months, `2` days, `3` fixed nanoseconds) and the
/// multiplier that kind applies (`1` for calendar units).
pub(crate) fn span_unit_ns(unit: &str) -> Option<(u8, i64)> {
if unit == "ns" {
return Some((3, 1));
}
if unit == "us" {
return Some((3, 1_000));
}
if unit == "ms" {
return Some((3, 1_000_000));
}
if unit == "s" || unit == "sec" || unit == "secs" || unit == "second" || unit == "seconds" {
return Some((3, 1_000_000_000));
}
if unit == "m" || unit == "min" || unit == "mins" || unit == "minute" || unit == "minutes" {
return Some((3, 60_000_000_000));
}
if unit == "h" || unit == "hr" || unit == "hrs" || unit == "hour" || unit == "hours" {
return Some((3, 3_600_000_000_000));
}
if unit == "d" || unit == "day" || unit == "days" {
return Some((2, 1));
}
if unit == "w" || unit == "wk" || unit == "wks" || unit == "week" || unit == "weeks" {
return Some((2, 7));
}
if unit == "mo" || unit == "mos" || unit == "month" || unit == "months" {
return Some((1, 1));
}
if unit == "y" || unit == "yr" || unit == "yrs" || unit == "year" || unit == "years" {
return Some((0, 1));
}
None
}

/// The most decimal digits a fraction may carry: nanoseconds are the finest unit bfd keeps, so
/// `1.2345678901s` (a tenth of a nanosecond) is refused rather than rounded, as `fd` refuses it.
pub(crate) const SPAN_FRAC_DIGITS: u64 = 9;

/// `10^k`, for the `k` a fraction's digit count bounds.
pub(crate) fn span_pow10(k: u64) -> i64 {
let mut n: i64 = 1;
for _ in 0..k {
n *= 10;
}
n
}

/// Reads one duration (`1h30m`, `2 hours`, `1.5h`): one or more <number><unit> terms, with
/// optional spaces anywhere between them. A fraction belongs to a fixed time unit (`1.5h`,
/// `0.25s`) and only to the last term, the way `jiff` reads `fd`'s durations: `1.5d` and
/// `1.5h30m` are refused. `.None` for a missing number, an unknown or missing unit, a fraction
/// finer than a nanosecond, or a value past `i64`.
pub fn parse_span(text: &str) -> Option<ChangeSpan> {
let s = text.trim_ascii();
let n: u64 = s.len() as u64;
if n == 0 {
return None;
}
let mut at: u64 = 0;
let mut span: ChangeSpan = ChangeSpan { years: 0, months: 0, days: 0, nanos: 0 };
let mut terms: u64 = 0;
let mut frac_term: bool = false;
while at < n {
while at < n && s.as_bytes()[at as usize] == b' ' {
at += 1;
}
if at >= n {
break;
}
// Only the last term may carry a fraction (`1.5h`), never a term before another.
if frac_term {
return None;
}
let digits_start: u64 = at;
let mut value: i64 = 0;
while at < n && s.as_bytes()[at as usize].is_ascii_digit() {
let digit: i64 = (s.as_bytes()[at as usize] - b'0') as i64;
value = match 'try_5: {
Ok(match (match value.checked_mul(10).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }).checked_add(digit).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_5 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
at += 1;
}
if at == digits_start {
return None;
}
let mut fraction: Option<(i64, u64)> = None;
if at < n && s.as_bytes()[at as usize] == b'.' {
let frac_start: u64 = at + 1;
at = frac_start;
let mut frac: i64 = 0;
while at < n && s.as_bytes()[at as usize].is_ascii_digit() {
let digit: i64 = (s.as_bytes()[at as usize] - b'0') as i64;
frac = match 'try_7: {
Ok(match (match frac.checked_mul(10).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }).checked_add(digit).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_7 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
at += 1;
}
let digits: u64 = at - frac_start;
if digits == 0 || digits > SPAN_FRAC_DIGITS {
return None;
}
fraction = Some((frac, digits));
}
while at < n && s.as_bytes()[at as usize] == b' ' {
at += 1;
}
let unit_start: u64 = at;
while at < n && s.as_bytes()[at as usize].is_ascii_alphabetic() {
at += 1;
}
if at == unit_start {
return None;
}
let unit: Str = Str::from(&s[unit_start as usize..at as usize]);
let Some((kind, scale)) = span_unit_ns(&unit) else {
return None;
};
terms += 1;
match fraction {
Some((frac, digits)) => {
// A fraction is a fixed time unit's alone: `1.5d`/`1.5mo` name no exact instant.
if kind != 3 {
return None;
}
let denom: i64 = span_pow10(digits);
// The unit's own scale must split by the fraction's digits exactly, so no value is
// ever rounded (nanoseconds are the finest unit, so `0.1ns` is refused).
if rt::i64_::rem_floor(scale, denom) != 0 {
return None;
}
let whole: i64 = match value.checked_mul(scale).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
let part: i64 = match frac.checked_mul(scale / denom).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
let scaled: i64 = match whole.checked_add(part).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
span.nanos = match span.nanos.checked_add(scaled).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
frac_term = true;
},
None => {
if kind == 0 {
span.years = match span.years.checked_add(value).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
} else if kind == 1 {
span.months = match span.months.checked_add(value).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
} else if kind == 2 {
let scaled: i64 = match value.checked_mul(scale).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
span.days = match span.days.checked_add(scaled).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
} else {
let scaled: i64 = match value.checked_mul(scale).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
span.nanos = match span.nanos.checked_add(scaled).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
}
},
}
}
if terms == 0 {
return None;
}
Some(span)
}

/// The `n` digits at `s[at..at + n]`, or `.None` when any is not a digit.
pub(crate) fn date_number(s: &str, at: u64, n: u64) -> Option<i64> {
if n == 0 || at + n > s.len() as u64 {
return None;
}
let mut value: i64 = 0;
for i in 0..n {
let b: u8 = s.as_bytes()[(at + i) as usize];
if !b.is_ascii_digit() {
return None;
}
value = match 'try_11: {
Ok(match (match value.checked_mul(10).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }).checked_add((b - b'0') as i64).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_11 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
}
Some(value)
}

/// `true` when `s` is shaped like a date rather than a duration: a compact `YYYYMMDD` or a
/// `YYYY-MM-DD` prefix.
pub(crate) fn looks_like_date(s: &str) -> bool {
if s.len() == 8 {
for i in 0u64..8 {
if !s.as_bytes()[i as usize].is_ascii_digit() {
return false;
}
}
return true;
}
s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-'
}

pub(crate) const SECS_PER_DAY: i64 = 86_400;

pub(crate) const NS_PER_SEC: i64 = 1_000_000_000;

/// Combines whole UTC seconds and a normalized nanosecond fraction (`0 <= nano < NS_PER_SEC`) into
/// an `i64` of nanoseconds so instants on `1677-09-21` (whose midnight sits below `i64.MIN`) do not
/// overflow before `nano` is added.
pub(crate) fn secs_nano_to_ns(total_secs: i64, nano: i64) -> Option<i64> {
match 'try_13: {
Ok(if total_secs < 0 && nano > 0 {
Some(match (match (total_secs + 1).checked_mul(NS_PER_SEC).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }).checked_sub(NS_PER_SEC - nano).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_13 Err(e) })
} else {
Some(match (match total_secs.checked_mul(NS_PER_SEC).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }).checked_add(nano).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_13 Err(e) })
})
} { Ok(v) => v, Err(Overflow {  }) => None, }
}

/// Clamps `(secs, nano)` (with `0 <= nano < NS_PER_SEC`) to `std.time.Timestamp` bounds so zone
/// probes near `1677` or `2262` still query `std.sys.Clock.zone_offset` without overflowing.
pub(crate) fn clamp_timestamp(secs: i64, nano: i64) -> Timestamp {
let ns: i64 = match secs_nano_to_ns(secs, nano) {
Some(v) => v,
None => if secs < 0 {
i64::MIN
} else {
i64::MAX
},
};
Timestamp { ns }
}

/// Seconds east of UTC at `ts`, defaulting to `0` when the clock cannot answer for that instant.
pub(crate) fn zone_offset_at(ts: Timestamp) -> i64 {
match rt::sys::clock::zone_offset(ts) { Ok(v) => v, Err(IoError { .. }) => 0, }
}

/// How an ambiguous local civil time is resolved across a DST transition:
/// - `Compatible`: earlier occurrence in a fall-back fold, pre-transition offset in a
///   spring-forward gap (`jiff`'s `Zoned::checked_sub` for calendar durations in `fd`).
/// - `Later`: later occurrence in a fall-back fold, pre-transition offset in a spring-forward
///   gap (`jiff`'s `AmbiguousZoned::later` for explicit local dates in `fd`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum CivilDisambiguation {
Compatible,
Later,
}

pub(crate) fn valid_civil_offset(local_secs: i64, nano: i64, offset: i64) -> bool {
let utc_secs: i64 = match local_secs.checked_sub(offset).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return false, };
zone_offset_at(clamp_timestamp(utc_secs, nano)) == offset
}

/// Resolves the local UTC offset (seconds east of UTC) for a civil instant `local_secs` + `nano`
/// since `1970-01-01T00:00:00`, probing one day on either side to capture transitions within
/// `±24h`. In a fall-back fold, `fd` chooses the later occurrence for explicit local dates
/// (`CivilDisambiguation.Later`) and the earlier one for calendar subtraction
/// (`CivilDisambiguation.Compatible`); both use the pre-transition offset in a spring-forward gap.
pub(crate) fn local_offset_for_civil(local_secs: i64, nano: i64, mode: CivilDisambiguation) -> i64 {
let lo_secs: i64 = match local_secs.checked_sub(SECS_PER_DAY).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => i64::MIN, };
let hi_secs: i64 = match local_secs.checked_add(SECS_PER_DAY).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => i64::MAX, };
let off_lo: i64 = zone_offset_at(clamp_timestamp(lo_secs, nano));
let off_hi: i64 = zone_offset_at(clamp_timestamp(hi_secs, nano));
if off_lo == off_hi {
return off_lo;
}
let (first, second): (i64, i64) = match mode {
CivilDisambiguation::Compatible => (off_lo, off_hi),
CivilDisambiguation::Later => (off_hi, off_lo),
};
if valid_civil_offset(local_secs, nano, first) {
return first;
}
if valid_civil_offset(local_secs, nano, second) {
return second;
}
off_lo
}

/// A zone-less date as local time, resolved with the local zone offset at that target date and time
/// via `std.sys.Clock`. An explicit `Z` or `±HH:MM`/`±HHMM` zone is preserved without consulting
/// the clock.
pub fn parse_date(s: &str) -> Option<i64> {
let n: u64 = s.len() as u64;
let mut at: u64 = 0;
let mut year: i64 = 0;
let mut month: i64 = 0;
let mut day: i64 = 0;
if n == 8 {
let Some(y) = date_number(s, 0, 4) else {
return None;
};
let Some(mo) = date_number(s, 4, 2) else {
return None;
};
let Some(d) = date_number(s, 6, 2) else {
return None;
};
year = y;
month = mo;
day = d;
at = 8;
} else {
if n < 10 || s.as_bytes()[4] != b'-' || s.as_bytes()[7] != b'-' {
return None;
}
let Some(y) = date_number(s, 0, 4) else {
return None;
};
let Some(mo) = date_number(s, 5, 2) else {
return None;
};
let Some(d) = date_number(s, 8, 2) else {
return None;
};
year = y;
month = mo;
day = d;
at = 10;
}
let mut hour: i64 = 0;
let mut minute: i64 = 0;
let mut second: i64 = 0;
let mut nano: i64 = 0;
if at < n {
let sep: u8 = s.as_bytes()[at as usize];
if sep != b' ' && sep != b'T' && sep != b't' {
return None;
}
at += 1;
let Some(h) = date_number(s, at, 2) else {
return None;
};
if at + 2 >= n || s.as_bytes()[(at + 2) as usize] != b':' {
return None;
}
let Some(mi) = date_number(s, at + 3, 2) else {
return None;
};
hour = h;
minute = mi;
at += 5;
if at < n && s.as_bytes()[at as usize] == b':' {
let Some(se) = date_number(s, at + 1, 2) else {
return None;
};
second = se;
at += 3;
if at < n && s.as_bytes()[at as usize] == b'.' {
let start: u64 = at + 1;
let end: u64 = {
let mut i: u64 = start;
loop {
if i < n && s.as_bytes()[i as usize].is_ascii_digit() {
{
i = i + 1;
continue;
};
} else {
break i;
}
}
};
if end == start || end - start > 9 {
return None;
}
let Some(frac) = date_number(s, start, end - start) else {
return None;
};
let mut scale: i64 = 1;
let mut k: u64 = end - start;
while k < 9 {
scale *= 10;
k += 1;
}
nano = frac * scale;
at = end;
}
}
}
let mut explicit_off: Option<i64> = None;
if at < n {
let z: u8 = s.as_bytes()[at as usize];
if z == b'Z' || z == b'z' {
explicit_off = Some(0);
at += 1;
} else if z == b'+' || z == b'-' {
// RFC 3339 spells the zone `±HH:MM`; `±HHMM` names the same instant and reads the same.
let colon: bool = at + 3 < n && s.as_bytes()[(at + 3) as usize] == b':';
let Some(oh) = date_number(s, at + 1, 2) else {
return None;
};
let Some(om) = date_number(s, if colon {
at + 4
} else {
at + 3
}, 2) else {
return None;
};
if oh > 23 || om > 59 {
return None;
}
let secs: i64 = oh * 3600 + om * 60;
explicit_off = Some(if z == b'-' {
0 - secs
} else {
secs
});
at += 5;
if colon {
at += 1;
}
} else {
return None;
}
}
if at != n {
return None;
}
if month < 1 || month > 12 || day < 1 || day > 31 {
return None;
}
if hour > 23 || minute > 59 || second > 59 {
return None;
}
let d: Date = match rt::time::date(year as i32, month as u8, day as u8) { Ok(v) => v, Err(Malformed { .. }) => return None, };
let days: i64 = rt::time::days_from_civil(d);
let tod_secs: i64 = hour * 3600 + minute * 60 + second;
let local_secs: i64 = match 'try_16: {
Ok(match (match days.checked_mul(SECS_PER_DAY).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }).checked_add(tod_secs).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_16 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
let off: i64 = match explicit_off {
Some(v) => v,
None => local_offset_for_civil(local_secs, nano, CivilDisambiguation::Later),
};
let utc_secs: i64 = match local_secs.checked_sub(off).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
secs_nano_to_ns(utc_secs, nano)
}

/// `now_ns` shifted back by `span`: calendar years, months and days move across the local civil
/// calendar and resolve in the target date's zone offset (so `1mo` keeps its wall-clock time across
/// DST), while hours and smaller units are exact spans.
pub(crate) fn span_cutoff(span: ChangeSpan, now_ns: i64) -> Option<i64> {
if span.years == 0 && span.months == 0 && span.days == 0 {
// A fixed span this long lands before 1677, which an `i64` of nanoseconds cannot name:
// the cutoff is that side's bound, so every file is newer than it, as in `fd`.
return match 'try_17: {
Ok(Some(match now_ns.checked_sub(span.nanos).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }))
} { Ok(v) => v, Err(Overflow {  }) => Some(i64::MIN), };
}
let now_offset: i64 = zone_offset_at(Timestamp { ns: now_ns });
let local: DateTime = rt::time::at_offset(Timestamp { ns: now_ns }, now_offset);
let months_back: i64 = match 'try_18: {
Ok(match (match span.years.checked_mul(12).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_18 Err(e) }).checked_add(span.months).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_18 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
let total_months: i64 = match 'try_19: {
Ok(match (match (match (local.date.year as i64).checked_mul(12).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_19 Err(e) }).checked_add(local.date.month as i64 - 1).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_19 Err(e) }).checked_sub(months_back).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_19 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return None, };
let year: i64 = rt::i64_::div_floor(total_months, 12);
let month: i64 = rt::i64_::rem_floor(total_months, 12) + 1;
if year < -9999 || year > 9999 {
return None;
}
let in_month: i64 = rt::time::days_in_month(year as i32, month as u8) as i64;
let mut day: i64 = local.date.day as i64;
if day > in_month {
day = in_month;
}
let d0: Date = match rt::time::date(year as i32, month as u8, day as u8) { Ok(v) => v, Err(Malformed { .. }) => return None, };
// A span of days is a calendar shift, so it must land on a date the calendar names: a
// million-year term is refused here, never handed to a conversion that contracts on it.
let d1: Date = match rt::time::add_days_checked(d0, 0 - span.days) {
Some(d) => d,
None => return None,
};
// `jiff` (what `fd` reads) names years -9999..9999, and so does bfd: a shift past that is no
// duration at all, while a date inside it that no `i64` of nanoseconds can hold (before 1677
// or after 2262) is still a real cutoff and saturates below.
if d1.year < -9999 || d1.year > 9999 {
return None;
}
let days_count: i64 = rt::time::days_from_civil(d1);
let tod_secs: i64 = local.time.hour as i64 * 3600 + local.time.minute as i64 * 60 + local.time.second as i64;
let nano: i64 = local.time.nano as i64;
// The cutoff the calendar named is a real instant, but a file time is an `i64` of
// nanoseconds (1677..2262): one past either side becomes that bound, so `--changed-within
// 400y` still matches every file instead of turning a valid duration into an error.
let local_secs: i64 = match 'try_20: {
Ok(match (match days_count.checked_mul(SECS_PER_DAY).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_20 Err(e) }).checked_add(tod_secs).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_20 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return Some(if days_count < 0 {
i64::MIN
} else {
i64::MAX
}), };
let target_offset: i64 = local_offset_for_civil(local_secs, nano, CivilDisambiguation::Compatible);
let sub_secs: i64 = rt::i64_::div_floor(span.nanos, NS_PER_SEC);
let sub_nano: i64 = rt::i64_::rem_floor(span.nanos, NS_PER_SEC);
let rem_nano: i64 = nano - sub_nano;
let borrow: i64 = if rem_nano < 0 {
1
} else {
0
};
let norm_nano: i64 = if rem_nano < 0 {
rem_nano + NS_PER_SEC
} else {
rem_nano
};
let utc_secs: i64 = match local_secs.checked_sub(target_offset).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return Some(if target_offset > 0 {
i64::MIN
} else {
i64::MAX
}), };
let total_secs: i64 = match 'try_21: {
Ok(match (match utc_secs.checked_sub(sub_secs).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }).checked_sub(borrow).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_21 Err(e) })
} { Ok(v) => v, Err(Overflow {  }) => return Some(if sub_secs < 0 {
i64::MAX
} else {
i64::MIN
}), };
Some(clamp_timestamp(total_secs, norm_nano).ns)
}

/// The cutoff instant `text` names: `@<secs>` (with an optional leading `+`) and zone-bearing dates
/// are absolute, a zone-less date is resolved in the local zone at that date, and a duration is
/// `now_ns` shifted back by it.
pub fn changed_cutoff(text: &str, now_ns: i64) -> Option<i64> {
let s = text.trim_ascii();
let n: u64 = s.len() as u64;
if n == 0 {
return None;
}
if s.as_bytes()[0] == b'@' {
// `fd` parses `@<secs>` as unsigned seconds, accepting a single leading `+`.
let start: u64 = if n > 1 && s.as_bytes()[1] == b'+' {
2
} else {
1
};
let Some(secs) = date_number(s, start, n - start) else {
return None;
};
// An instant past what an `i64` of nanoseconds holds is still a real cutoff (fd reads
// `@<secs>` the same way), so it saturates at the side it passed.
return match 'try_22: {
Ok(Some(match secs.checked_mul(NS_PER_SEC).ok_or(Overflow {}) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }))
} { Ok(v) => v, Err(Overflow {  }) => Some(i64::MAX), };
}
if looks_like_date(s) {
return parse_date(s);
}
match parse_span(s) {
Some(span) => span_cutoff(span, now_ns),
None => None,
}
}

/// The modification-time window one search applies: strictly newer than `within`, strictly older
/// than `before`, either side absent when the flag was not given.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChangedWindow {
pub(crate) within: Option<i64>,
pub(crate) before: Option<i64>,
}

/// The window `opts` resolved to (both sides absent when neither flag was given).
#[inline]
pub(crate) fn window_of(opts: &Options) -> ChangedWindow {
ChangedWindow { within: opts.changed_within, before: opts.changed_before }
}

/// Whether an entry modified at `mtime_ns` is inside the window.
pub fn changed_ok(mtime_ns: i64, w: ChangedWindow) -> bool {
let within_ok: bool = match w.within {
Some(cutoff) => mtime_ns > cutoff,
None => true,
};
let before_ok: bool = match w.before {
Some(cutoff) => mtime_ns < cutoff,
None => true,
};
within_ok && before_ok
}

/// Resolves both `--changed-*` specs against the clock into `opts`' cutoffs, answering the first
/// spec `fd` would refuse (its text, for the error line) or `.None` when both resolved or neither
/// was given.
pub fn resolve_changed(opts: &mut Options, now_ns: i64) -> Option<Str> {
if let Some(ref spec) = opts.changed_within_spec {
match changed_cutoff(&rt::owned(&spec), now_ns) {
Some(cutoff) => { opts.changed_within = Some(cutoff); },
None => return Some(rt::owned(&spec)),
}
}
if let Some(ref spec) = opts.changed_before_spec {
match changed_cutoff(&rt::owned(&spec), now_ns) {
Some(cutoff) => { opts.changed_before = Some(cutoff); },
None => return Some(rt::owned(&spec)),
}
}
None
}
