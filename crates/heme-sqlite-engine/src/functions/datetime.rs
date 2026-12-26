use crate::*;
use compact_str::ToCompactString;

// Date/time helpers for SQLite's date(), time(), datetime(), julianday(),
// unixepoch() and strftime(). Instants are Unix milliseconds in UTC.
pub const DT_MS_DAY: i64 = 86_400_000;

pub const DT_MS_MIN: i64 = -210_866_760_000_000;

pub const DT_MS_MAX: i64 = 253_402_300_800_000;

pub const DT_DEFAULT_YMD: DtYmd = DtYmd {
    year: 2000,
    month: 1,
    day: 1,
};

pub const DT_MOD_DAYS: f64 = 5_400_000.0;

pub const DT_MOD_HOURS: f64 = 130_000_000.0;

pub const DT_MOD_MINUTES: f64 = 7_800_000_000.0;

pub const DT_MOD_SECONDS: f64 = 470_000_000_000.0;

pub const DT_MOD_MONTHS: f64 = 180_000.0;

pub const DT_MOD_YEARS: f64 = 15_000.0;

pub fn dt_div_floor(a: i64, b: i64) -> i64 {
    a.div_euclid(b)
}

pub fn dt_rem_floor(a: i64, b: i64) -> i64 {
    a.rem_euclid(b)
}

pub fn dt_days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    // Callers keep m in 1..=12. Fold into one 400-year Gregorian era (146097 days)
    // so any i64 year fits i32; add (d - 1) after so SQLite day rollover stays exact.
    let era = dt_div_floor(y, 400);
    let base = days_from_civil(Date {
        year: dt_rem_floor(y, 400) as i32,
        month: m as u8,
        day: 1,
    });
    era * 146097 + (base + (d - 1))
}

pub fn dt_civil_from_days(days: i64) -> (i64, i64, i64) {
    // Fold via rem_floor (avoiding era * 146097 overflow near i64.MIN) so the offset
    // stays in 0..=146096, inside std.time.CIVIL_MIN_DAY..=CIVIL_MAX_DAY.
    let era = dt_div_floor(days, 146097);
    let d = civil_from_days(dt_rem_floor(days, 146097));
    (d.year as i64 + era * 400, d.month as i64, d.day as i64)
}

#[derive(Clone, Copy, Debug)]
pub struct DtParts {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub milli: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct DtYmd {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

impl DtYmd {
    pub fn from_ms(ms: i64) -> DtYmd {
        let (year, month, day) = dt_civil_from_days(dt_div_floor(ms, DT_MS_DAY));
        DtYmd { year, month, day }
    }
}

impl DtYmd {
    /// Shifts `p` by whole `delta_months`, keeping `p.day` unclamped and without
    /// checking `dt_year_in_range` so callers can apply their own range policy.
    pub fn add_months(self, delta_months: i64) -> DtYmd {
        let total_months: i64 = self.year * 12 + (self.month - 1) + delta_months;
        DtYmd {
            year: dt_div_floor(total_months, 12),
            month: dt_rem_floor(total_months, 12) + 1,
            day: self.day,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum DtZone {
    Unset,
    Utc,
    Local,
}

/// Tracks SQLite `date.c`'s `(validJD, validYMD, validHMS)` civil-date state.
#[derive(Clone, Copy, Debug)]
pub enum DtYmdState {
    /// Julian instant is materialized; derive civil date from `ms` (`validJD = 1, validYMD = 0`).
    FromMs,
    /// Cached civil date kept until invalidated (`validYMD = 1`).
    Cached(DtYmd),
    /// Time-only input before `computeJD` (`validJD = 0, validYMD = 0, validHMS = 1`);
    /// carries the parsed timezone offset in ms (already subtracted from `ms`).
    TimeOnly(i64),
}

#[derive(Clone, Copy, Debug)]
pub struct DtState {
    pub ms: i64,
    pub subsec: bool,
    /// Tracks whether the timestamp is already UTC or local (SQLite `tzSet`),
    /// so redundant `utc` / `localtime` modifiers act as no-ops.
    pub zone: DtZone,
    pub n_floor: i64,
    pub ymd_state: DtYmdState,
}

impl DtState {
    pub fn advance(self, ms: i64, n_floor: i64) -> DtState {
        let mut next = self;
        if let DtYmdState::TimeOnly(tz) = self.ymd_state
            && tz != 0
        {
            next.zone = DtZone::Utc;
        }
        next.ms = ms;
        next.n_floor = n_floor;
        next.ymd_state = DtYmdState::FromMs;
        next
    }
}

impl DtState {
    pub fn ymd(self) -> Option<DtYmd> {
        if let DtYmdState::Cached(ymd) = self.ymd_state {
            return Some(ymd);
        }
        if !dt_ms_in_range(self.ms) {
            return None;
        }
        Some(DtYmd::from_ms(self.ms))
    }
}

impl DtState {
    /// Returns the civil date without forcing `computeJD` on `.TimeOnly` inputs
    /// (used by `start of *` and `±YYYY-MM-DD`, which call `computeYMD` directly).
    pub fn civil_ymd(self) -> Option<DtYmd> {
        if matches!(self.ymd_state, DtYmdState::TimeOnly(_)) {
            return Some(DT_DEFAULT_YMD);
        }
        self.ymd()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum DtStartUnit {
    Day,
    Month,
    Year,
}

impl DtState {
    pub fn start_of(self, unit: DtStartUnit) -> Option<DtState> {
        let p = self.civil_ymd()?;
        let target = match unit {
            DtStartUnit::Day => p,
            DtStartUnit::Month => DtYmd {
                year: p.year,
                month: p.month,
                day: 1,
            },
            DtStartUnit::Year => DtYmd {
                year: p.year,
                month: 1,
                day: 1,
            },
        };
        let mut next = self;
        next.ms = dt_days_from_civil(target.year, target.month, target.day) * DT_MS_DAY;
        // SQLite 3.55 preserves pending n_floor across start of day only.
        if !matches!(unit, DtStartUnit::Day) {
            next.n_floor = 0;
        }
        next.ymd_state = DtYmdState::Cached(target);
        Some(next)
    }
}

impl DtState {
    /// Shifts `p` by `delta_months`, validates the target civil year, and returns
    /// `(base_ms, new_n_floor)` preserving `st.ms`'s offset from `p`'s midnight.
    pub fn shift_months(self, p: DtYmd, delta_months: i64) -> Option<(i64, i64)> {
        let tod: i64 = self.ms - dt_days_from_civil(p.year, p.month, p.day) * DT_MS_DAY;
        let next = p.add_months(delta_months);
        if !dt_year_in_range(next.year) {
            return None;
        }
        let new_floor = dt_compute_floor(next.year, next.month, next.day);
        let base: i64 = dt_days_from_civil(next.year, next.month, next.day) * DT_MS_DAY + tod;
        Some((base, new_floor))
    }
}

pub fn dt_parts(ms: i64) -> DtParts {
    let days = dt_div_floor(ms, DT_MS_DAY);
    let rem = dt_rem_floor(ms, DT_MS_DAY);
    let (y, m, d) = dt_civil_from_days(days);
    let secs: i64 = rem / 1000;
    DtParts {
        year: y,
        month: m,
        day: d,
        hour: secs / 3600,
        minute: (secs / 60) % 60,
        second: secs % 60,
        milli: rem % 1000,
    }
}

pub fn dt_ms_in_range(ms: i64) -> bool {
    ms >= DT_MS_MIN && ms < DT_MS_MAX
}

/// Civil-year domain (`-4713..=9999`), distinct from `dt_ms_in_range`. Enforced
/// eagerly at parse time (after dated `24:00` rollover) and on month/year shifts;
/// does not reproduce SQLite's deferred `toLocaltime` recovery on out-of-range years.
pub fn dt_year_in_range(year: i64) -> bool {
    year >= -4713 && year <= 9999
}

pub fn julian_day_in_range(jd: f64) -> bool {
    jd >= 0.0 && jd < 5373484.5
}

pub fn dt_jd_to_ms(jd: f64) -> Option<i64> {
    if !julian_day_in_range(jd) {
        return None;
    }
    let julian_ms = (jd * DT_MS_DAY as f64).round() as i64;
    Some(julian_ms + DT_MS_MIN)
}

pub fn dt_unix_to_ms(sec: f64) -> Option<i64> {
    if sec.is_nan() || sec.is_infinite() {
        return None;
    }
    if sec < -210_866_760_000.0 || sec > 300_000_000_000.0 {
        return None;
    }
    let msf = (sec * 1000.0).round();
    if msf < DT_MS_MIN as f64 || msf >= DT_MS_MAX as f64 {
        return None;
    }
    Some(msf as i64)
}

pub fn dt_eq_ci(a: &[u8], b: &str) -> bool {
    a[0..a.len()].eq_ignore_ascii_case(b.as_bytes())
}

pub fn dt_trim(b: &[u8]) -> &[u8] {
    let mut s: u64 = 0;
    let mut e = b.len() as u64;
    while s < e && is_space(b[s as usize]) {
        s += 1;
    }
    while e > s && is_space(b[(e - 1) as usize]) {
        e -= 1;
    }
    &b[s as usize..e as usize]
}

pub fn dt_digit(b: &[u8], i: u64) -> i64 {
    if i < b.len() as u64 && is_digit(b[i as usize]) {
        return (b[i as usize] - b'0') as i64;
    }
    -1
}

pub fn dt_parse_uint(b: &[u8], from: u64, want: u64) -> Option<(i64, u64)> {
    if from + want > b.len() as u64 {
        return None;
    }
    let mut v: i64 = 0;
    for i in 0..want {
        let d = dt_digit(b, from + i);
        if d < 0 {
            return None;
        }
        v = v * 10 + d;
    }
    Some((v, from + want))
}

#[inline]
pub fn dt_is_ws(c: u8) -> bool {
    c == b' ' || (c >= 9 && c <= 13)
}

pub fn dt_skip_ws(b: &[u8], from: u64) -> u64 {
    let mut i = from;
    while i < b.len() as u64 && dt_is_ws(b[i as usize]) {
        i += 1;
    }
    i
}

/// Day-of-month overflow (`nFloor` in SQLite `date.c`) before Julian-day normalization.
pub fn dt_compute_floor(y: i64, m: i64, d: i64) -> i64 {
    if d <= 28 {
        return 0;
    }
    let dim = days_in_month(dt_rem_floor(y, 400) as i32, m as u8) as i64;
    if d > dim { d - dim } else { 0 }
}

pub fn dt_skip_space(b: &[u8], from: u64) -> u64 {
    let mut i = from;
    while i < b.len() as u64 && is_space(b[i as usize]) {
        i += 1;
    }
    i
}

/// Parses `HH:MM[:SS[.fff]]` at `from` into `(hour, minute, second, milli, end)`.
/// Enforces an exact digit-level check rejecting hour `24` with any nonzero minute,
/// second, or fractional digit (stricter than SQLite's `double` underflow at 309+ digits).
pub fn dt_parse_hms(b: &[u8], from: u64) -> Option<(i64, i64, i64, i64, u64)> {
    let Some((h, q1)) = dt_parse_uint(b, from, 2) else {
        return None;
    };
    if q1 >= b.len() as u64 || b[q1 as usize] != b':' {
        return None;
    }
    let Some((mi, q2)) = dt_parse_uint(b, q1 + 1, 2) else {
        return None;
    };
    if h > 24 || mi > 59 {
        return None;
    }
    let mut second: i64 = 0;
    let mut milli: i64 = 0;
    let mut frac_nonzero = false;
    let mut pos = q2;
    if pos < b.len() as u64 && b[pos as usize] == b':' {
        let Some((se, q3)) = dt_parse_uint(b, pos + 1, 2) else {
            return None;
        };
        if se > 59 {
            return None;
        }
        second = se;
        pos = q3;
        if pos < b.len() as u64 && b[pos as usize] == b'.' {
            pos += 1;
            let start = pos;
            let mut ms: f64 = 0.0;
            let mut r_scale: f64 = 1.0;
            while pos < b.len() as u64 && is_digit(b[pos as usize]) {
                if b[pos as usize] != b'0' {
                    frac_nonzero = true;
                }
                if r_scale < 1.0e300 {
                    ms = ms * 10.0 + (b[pos as usize] - b'0') as f64;
                    r_scale *= 10.0;
                }
                pos += 1;
            }
            if pos == start {
                return None;
            }
            ms /= r_scale;
            if ms > 0.999 {
                ms = 0.999;
            }
            let sec_ms = ((second as f64 + ms) * 1000.0 + 0.5) as i64;
            milli = sec_ms - second * 1000;
        }
    }
    if h == 24 && (mi != 0 || second != 0 || frac_nonzero) {
        return None;
    }
    Some((h, mi, second, milli, pos))
}

/// Parses `HH:MM[:SS[.fff]]` (with optional trailing whitespace, no timezone)
/// for a shift modifier and returns its time-of-day offset in `0..=DT_MS_DAY` ms.
pub fn dt_parse_shift_hms(b: &[u8], from: u64) -> Option<i64> {
    let Some((h, mi, se, ml, q)) = dt_parse_hms(b, from) else {
        return None;
    };
    let pos = dt_skip_ws(b, q);
    if pos != b.len() as u64 {
        return None;
    }
    Some((h * 3600 + mi * 60 + se) * 1000 + ml)
}

pub fn dt_parse_iso_bytes(b0: &[u8], now_ms: i64) -> Option<DtState> {
    let b = b0;
    if b.is_empty() {
        return None;
    }
    if dt_eq_ci(b, "now") {
        return Some(DtState {
            ms: now_ms,
            zone: DtZone::Utc,
            subsec: false,
            n_floor: 0,
            ymd_state: DtYmdState::FromMs,
        });
    }
    let mut pos: u64 = 0;
    let mut year: i64 = 0;
    let mut month: i64 = 0;
    let mut day: i64 = 0;
    let mut mut_have_date = false;
    let ystart: u64 = if b[0] == b'-' { 1 } else { 0 };
    if b.len() as u64 >= ystart + 5 && b[(ystart + 4) as usize] == b'-' {
        let Some((y, p1)) = dt_parse_uint(b, ystart, 4) else {
            return None;
        };
        let Some((m, p2)) = dt_parse_uint(b, p1 + 1, 2) else {
            return None;
        };
        if p2 >= b.len() as u64 || b[p2 as usize] != b'-' {
            return None;
        }
        let Some((d, p3)) = dt_parse_uint(b, p2 + 1, 2) else {
            return None;
        };
        if m < 1 || m > 12 || d < 1 || d > 31 {
            return None;
        }
        year = if b[0] == b'-' { 0 - y } else { y };
        month = m;
        day = d;
        mut_have_date = true;
        pos = p3;
    }
    let mut hour: i64 = 0;
    let mut minute: i64 = 0;
    let mut second: i64 = 0;
    let mut milli: i64 = 0;
    let mut tz_off_ms: i64 = 0;
    let mut have_time: bool = !mut_have_date;
    if mut_have_date {
        let after = pos;
        if after < b.len() as u64
            && (b[after as usize] == b' '
                || b[after as usize] == b'\t'
                || b[after as usize] == b'T')
        {
            pos = dt_skip_space(b, after + 1);
            // A time followed by a timezone may also start directly after a space.
            if pos < b.len() as u64
                && b[pos as usize] != b'Z'
                && b[pos as usize] != b'z'
                && b[pos as usize] != b'+'
                && b[pos as usize] != b'-'
            {
                let Some((h, mi, se, ml, q)) = dt_parse_hms(b, pos) else {
                    return None;
                };
                hour = h;
                minute = mi;
                second = se;
                milli = ml;
                have_time = true;
                pos = q;
            }
        }
    } else {
        year = DT_DEFAULT_YMD.year;
        month = DT_DEFAULT_YMD.month;
        day = DT_DEFAULT_YMD.day;
        let Some((h, mi, se, ml, q)) = dt_parse_hms(b, 0) else {
            return None;
        };
        hour = h;
        minute = mi;
        second = se;
        milli = ml;
        pos = q;
    }
    let mut has_tz = false;
    pos = dt_skip_space(b, pos);
    if have_time && pos < b.len() as u64 {
        let c = b[pos as usize];
        if c == b'Z' || c == b'z' {
            tz_off_ms = 0;
            has_tz = true;
            pos += 1;
        } else if c == b'+' || c == b'-' {
            let sign: i64 = if c == b'-' { -1 } else { 1 };
            let Some((oh, p1)) = dt_parse_uint(b, pos + 1, 2) else {
                return None;
            };
            if p1 >= b.len() as u64 || b[p1 as usize] != b':' {
                return None;
            }
            let Some((om, p2)) = dt_parse_uint(b, p1 + 1, 2) else {
                return None;
            };
            if oh > 14 || om > 59 {
                return None;
            }
            tz_off_ms = sign * (oh * 3600 + om * 60) * 1000;
            has_tz = true;
            pos = p2;
        }
    }
    pos = dt_skip_space(b, pos);
    if pos != b.len() as u64 {
        return None;
    }
    let n_floor: i64 = if mut_have_date && hour < 24 {
        dt_compute_floor(year, month, day)
    } else {
        0
    };
    if mut_have_date && hour == 24 {
        let (ny, nm, nd) = dt_civil_from_days(dt_days_from_civil(year, month, day) + 1);
        year = ny;
        month = nm;
        day = nd;
        hour = 0;
    }
    if !dt_year_in_range(year) {
        return None;
    }
    let zone = if has_tz && (mut_have_date || tz_off_ms == 0) {
        DtZone::Utc
    } else {
        DtZone::Unset
    };
    let ymd_state = if !mut_have_date {
        DtYmdState::TimeOnly(tz_off_ms)
    } else if tz_off_ms == 0 {
        DtYmdState::Cached(DtYmd { year, month, day })
    } else {
        DtYmdState::FromMs
    };
    let days = dt_days_from_civil(year, month, day);
    let total: i64 =
        days * DT_MS_DAY + (hour * 3600 + minute * 60 + second) * 1000 + milli - tz_off_ms;
    Some(DtState {
        ms: total,
        zone,
        n_floor,
        ymd_state,
        subsec: false,
    })
}

pub fn dt_eq_ci_str(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

pub fn dt_parse_number(s: &str) -> Option<(f64, u64)> {
    let b = s.as_bytes();
    let mut i: u64 = 0;
    let mut neg = false;
    if i < b.len() as u64 && (b[i as usize] == b'+' || b[i as usize] == b'-') {
        neg = b[i as usize] == b'-';
        i += 1;
    }
    let start = i;
    let mut mut_digits = false;
    let mut val: f64 = 0.0;
    while i < b.len() as u64 && is_digit(b[i as usize]) {
        val = val * 10.0 + (b[i as usize] - b'0') as f64;
        i += 1;
        mut_digits = true;
    }
    if i < b.len() as u64 && b[i as usize] == b'.' {
        i += 1;
        let mut scale: f64 = 0.1;
        while i < b.len() as u64 && is_digit(b[i as usize]) {
            val += (b[i as usize] - b'0') as f64 * scale;
            scale *= 0.1;
            i += 1;
            mut_digits = true;
        }
    }
    if !mut_digits {
        return None;
    }
    if i == start {
        return None;
    }
    if i < b.len() as u64 && (b[i as usize] == b'e' || b[i as usize] == b'E') {
        let save = i;
        i += 1;
        let mut mut_exp = false;
        let esign: i64 = if i < b.len() as u64 && (b[i as usize] == b'+' || b[i as usize] == b'-') {
            let sign_val: i64 = if b[i as usize] == b'-' { -1 } else { 1 };
            i += 1;
            sign_val
        } else {
            1
        };
        let mut ev: i64 = 0;
        while i < b.len() as u64 && is_digit(b[i as usize]) {
            ev = ev * 10 + (b[i as usize] - b'0') as i64;
            if ev > 308 {
                ev = 308;
            }
            i += 1;
            mut_exp = true;
        }
        if !mut_exp {
            i = save;
        } else {
            let mut factor: f64 = 1.0;
            for _ in 0..ev as u64 {
                factor *= 10.0;
            }
            if esign < 0 {
                val /= factor;
            } else {
                val *= factor;
            }
        }
    }
    Some((if neg { 0.0 - val } else { val }, i))
}

/// Parses and applies a `±YYYY-MM-DD[ HH:MM[:SS[.fff]]]` (or 5-digit year `00000..=14712`)
/// date-shift modifier, returning `(new_ms, new_n_floor)`.
pub fn dt_try_shift_ymd(st: DtState, b: &[u8]) -> Option<(i64, i64)> {
    if b.len() < 11 || (b[0] != b'+' && b[0] != b'-') {
        return None;
    }
    let sign: i64 = if b[0] == b'-' { -1 } else { 1 };
    let mut_yy: i64;
    let mut_pos: u64;
    if b[5] == b'-' {
        let Some((y4, p1)) = dt_parse_uint(b, 1, 4) else {
            return None;
        };
        mut_yy = y4;
        mut_pos = p1;
    } else if b.len() >= 12 && b[6] == b'-' {
        let Some((y5, p1)) = dt_parse_uint(b, 1, 5) else {
            return None;
        };
        if y5 > 14712 {
            return None;
        }
        mut_yy = y5;
        mut_pos = p1;
    } else {
        return None;
    }
    let Some((mm, p2)) = dt_parse_uint(b, mut_pos + 1, 2) else {
        return None;
    };
    if mm >= 12 || p2 >= b.len() as u64 || b[p2 as usize] != b'-' {
        return None;
    }
    let Some((dd, p3)) = dt_parse_uint(b, p2 + 1, 2) else {
        return None;
    };
    if dd >= 31 {
        return None;
    }
    let mut mut_tod_ms: i64 = 0;
    if p3 < b.len() as u64 {
        if !dt_is_ws(b[p3 as usize]) || p3 + 1 >= b.len() as u64 || !is_digit(b[(p3 + 1) as usize])
        {
            return None;
        }
        let Some(t_ms) = dt_parse_shift_hms(b, p3 + 1) else {
            return None;
        };
        mut_tod_ms = t_ms;
    }
    let p = st.civil_ymd()?;
    let (ym_ms, new_floor) = st.shift_months(p, sign * (mut_yy * 12 + mm))?;
    let Some(after_days) = dt_add_bounded(ym_ms, sign * dd * DT_MS_DAY) else {
        return None;
    };
    let Some(after_time) = dt_add_bounded(after_days, sign * mut_tod_ms) else {
        return None;
    };
    Some((after_time, new_floor))
}

/// Parses and applies a `[+/-]HH:MM[:SS[.fff]]` time-shift modifier.
pub fn dt_try_shift_hms(ms: i64, b: &[u8]) -> Option<i64> {
    if b.len() < 5 {
        return None;
    }
    let mut mut_sign: i64 = 1;
    let mut mut_at: u64 = 0;
    if b[0] == b'+' || b[0] == b'-' {
        if b[0] == b'-' {
            mut_sign = -1;
        }
        mut_at = 1;
    }
    if mut_at + 5 > b.len() as u64 || b[(mut_at + 2) as usize] != b':' {
        return None;
    }
    let Some(tod_ms) = dt_parse_shift_hms(b, mut_at) else {
        return None;
    };
    dt_add_bounded(ms, mut_sign * tod_ms)
}

pub fn dt_apply_modifier(st: DtState, zone_offset_s: i64, mod_: &str) -> Option<DtState> {
    let b = mod_.as_bytes();
    if dt_eq_ci(b, "floor") {
        let Some(next) = dt_add_bounded(st.ms, 0 - st.n_floor * DT_MS_DAY) else {
            return None;
        };
        return Some(st.advance(next, 0));
    }
    if dt_eq_ci(b, "ceiling") {
        return Some(st.advance(st.ms, 0));
    }
    if let Some((next, nf)) = dt_try_shift_ymd(st, b) {
        return Some(st.advance(next, nf));
    }
    if let Some(next) = dt_try_shift_hms(st.ms, b) {
        return Some(st.advance(next, 0));
    }
    let s = dt_trim(b);
    if dt_eq_ci(s, "subsec") {
        let mut next = st;
        next.subsec = true;
        return Some(next);
    }
    if dt_eq_ci(s, "utc") {
        if matches!(st.zone, DtZone::Utc) {
            return Some(st);
        }
        // SQLite probes toLocaltime on both the input and converted UTC instants.
        let _ = dt_to_local(st.ms, zone_offset_s)?;
        let utc_ms = dt_to_utc(st.ms, zone_offset_s);
        let _ = dt_to_local(utc_ms, zone_offset_s)?;
        let mut next = st.advance(utc_ms, 0);
        next.zone = DtZone::Utc;
        return Some(next);
    }
    if dt_eq_ci(s, "localtime") {
        if matches!(st.zone, DtZone::Local) {
            return Some(st);
        }
        let local_ms: i64 = dt_to_local(st.ms, zone_offset_s)?;
        let mut next = st.advance(local_ms, st.n_floor);
        next.ymd_state = DtYmdState::Cached(DtYmd::from_ms(local_ms));
        next.zone = DtZone::Local;
        return Some(next);
    }
    if dt_eq_ci(s, "start of day") {
        return st.start_of(DtStartUnit::Day);
    }
    if dt_eq_ci(s, "start of month") {
        return st.start_of(DtStartUnit::Month);
    }
    if dt_eq_ci(s, "start of year") {
        return st.start_of(DtStartUnit::Year);
    }
    if s.len() >= 9 && dt_eq_ci(&s[..7], "weekday") {
        let rest = dt_trim(&s[7..s.len()]);
        if rest.len() != 1 || !is_digit(rest[0]) {
            return None;
        }
        let target = (rest[0] - b'0') as i64;
        if target < 0 || target > 6 {
            return None;
        }
        let base_ms: i64 = match st.ymd_state {
            DtYmdState::TimeOnly(tz) => st.ms + tz,
            DtYmdState::FromMs | DtYmdState::Cached(_) => {
                let _ = st.ymd()?;
                st.ms
            }
        };
        let ijd: i64 = base_ms - DT_MS_MIN;
        // Match SQLite date.c signed truncating division/remainder for pre-epoch dates.
        let wd: i64 = ((ijd + 129_600_000) / DT_MS_DAY) % 7;
        let advance: i64 = if target >= wd {
            target - wd
        } else {
            target - wd + 7
        };
        let Some(next_ms) = dt_add_bounded(base_ms, advance * DT_MS_DAY) else {
            return None;
        };
        let mut next = st;
        next.ms = next_ms;
        next.n_floor = 0;
        next.ymd_state = DtYmdState::FromMs;
        return Some(next);
    }
    // Numeric offset: [+/-]N unit
    if s.is_empty() || (s[0] != b'+' && s[0] != b'-' && (s[0] < b'0' || s[0] > b'9')) {
        return None;
    }
    let text = CompactString::from_utf8(s).unwrap_or_default();
    let Some((num, used)) = dt_parse_number(&text) else {
        return None;
    };
    if num.is_nan() || num.is_infinite() {
        return None;
    }
    let ws_end = dt_skip_space(s, used);
    if ws_end == used {
        return None;
    }
    let rest = dt_trim(&s[ws_end as usize..s.len()]);
    if rest.is_empty() {
        return None;
    }
    let unit = CompactString::from_utf8(rest).unwrap_or_default();
    if dt_eq_ci_str(&unit, "years") || dt_eq_ci_str(&unit, "year") {
        if num.abs() > DT_MOD_YEARS {
            return None;
        }
        let Some((next, nf)) = dt_shift_months_with_floor(st, num, 12.0) else {
            return None;
        };
        return Some(st.advance(next, nf));
    }
    if dt_eq_ci_str(&unit, "months") || dt_eq_ci_str(&unit, "month") {
        if num.abs() > DT_MOD_MONTHS {
            return None;
        }
        let Some((next, nf)) = dt_shift_months_with_floor(st, num, 1.0) else {
            return None;
        };
        return Some(st.advance(next, nf));
    }
    if dt_eq_ci_str(&unit, "days") || dt_eq_ci_str(&unit, "day") {
        if num.abs() > DT_MOD_DAYS {
            return None;
        }
        let Some(next) = dt_shift_fixed(st.ms, num * 86400000.0) else {
            return None;
        };
        return Some(st.advance(next, 0));
    }
    if dt_eq_ci_str(&unit, "hours") || dt_eq_ci_str(&unit, "hour") {
        if num.abs() > DT_MOD_HOURS {
            return None;
        }
        let Some(next) = dt_shift_fixed(st.ms, num * 3600000.0) else {
            return None;
        };
        return Some(st.advance(next, 0));
    }
    if dt_eq_ci_str(&unit, "minutes") || dt_eq_ci_str(&unit, "minute") {
        if num.abs() > DT_MOD_MINUTES {
            return None;
        }
        let Some(next) = dt_shift_fixed(st.ms, num * 60000.0) else {
            return None;
        };
        return Some(st.advance(next, 0));
    }
    if dt_eq_ci_str(&unit, "seconds") || dt_eq_ci_str(&unit, "second") {
        if num.abs() > DT_MOD_SECONDS {
            return None;
        }
        let Some(next) = dt_shift_fixed(st.ms, num * 1000.0) else {
            return None;
        };
        return Some(st.advance(next, 0));
    }
    None
}

pub fn dt_add_bounded(ms: i64, delta: i64) -> Option<i64> {
    if delta > 0 && ms > i64::MAX - delta {
        return None;
    }
    if delta < 0 && ms < i64::MIN - delta {
        return None;
    }
    Some(ms + delta)
}

pub fn dt_shift_fixed(ms: i64, delta_f: f64) -> Option<i64> {
    if delta_f.is_nan() || delta_f.is_infinite() {
        return None;
    }
    if delta_f.abs() > 4_000_000_000_000_000_000.0 {
        return None;
    }
    let delta = delta_f.round() as i64;
    dt_add_bounded(ms, delta)
}

pub fn dt_shift_months_with_floor(
    st: DtState,
    num: f64,
    months_per_unit: f64,
) -> Option<(i64, i64)> {
    if num.is_nan() || num.is_infinite() {
        return None;
    }
    let p = st.ymd()?;
    let whole_units = num.trunc() as i64;
    let frac = num - whole_units as f64;
    let (base, new_floor) = st.shift_months(p, whole_units * months_per_unit as i64)?;
    // SQLite converts fractional years and months at 365 and 30 days.
    let frac_days = if months_per_unit > 1.0 {
        frac * 365.0
    } else {
        frac * 30.0
    };
    let frac_ms = (frac_days * 86400000.0).round() as i64;
    let Some(next) = dt_add_bounded(base, frac_ms) else {
        return None;
    };
    Some((next, new_floor))
}

/// Fixed local-time offset in milliseconds (clamped to ±24 h); positive east
/// of UTC, so `localtime` adds it and `utc` subtracts it.
pub fn dt_zone_offset(_ms: i64, offset_s: i64) -> i64 {
    let secs: i64 = if offset_s < -86_400 {
        -86_400
    } else if offset_s > 86_400 {
        86_400
    } else {
        offset_s
    };
    secs * 1000
}

pub fn dt_to_utc(ms: i64, offset_s: i64) -> i64 {
    let off = dt_zone_offset(ms, offset_s);
    ms - off
}

/// Rejects `ms` outside `DT_MS_MIN..DT_MS_MAX` and `local_ms >= DT_MS_MAX`, while
/// keeping `local_ms < DT_MS_MIN` for cached-YMD `localtime` recovery. Applies the
/// fixed `offset_s` in exact proleptic Gregorian (no POSIX `localtime_r` proxy years).
pub fn dt_to_local(ms: i64, offset_s: i64) -> Option<i64> {
    if !dt_ms_in_range(ms) {
        return None;
    }
    let local_ms: i64 = ms + dt_zone_offset(ms, offset_s);
    if local_ms >= DT_MS_MAX {
        return None;
    }
    Some(local_ms)
}

#[derive(Clone, Copy, Debug)]
pub enum DateInput {
    Default,
    JulianDay,
    UnixEpoch,
    Auto,
}

pub fn dt_parse_input(v: Val, buf: Buf<'_>, now_ms: i64, mode: DateInput) -> Option<DtState> {
    if matches!(v, Val::Null) {
        return None;
    }
    let x = if is_num(v) {
        real_of(v)
    } else {
        let text = until_nul(val_bytes(v, buf));
        if matches!(mode, DateInput::Default | DateInput::Auto)
            && let Some(iso) = dt_parse_iso_bytes(text, now_ms)
        {
            return Some(iso);
        }
        real_of(parse_numeric(text, true)?)
    };
    let ms = match mode {
        DateInput::UnixEpoch => dt_unix_to_ms(x),
        DateInput::Auto if !julian_day_in_range(x) => dt_unix_to_ms(x),
        DateInput::Default | DateInput::JulianDay | DateInput::Auto => dt_jd_to_ms(x),
    };
    Some(DtState {
        ms: ms?,
        subsec: false,
        zone: DtZone::Unset,
        n_floor: 0,
        ymd_state: DtYmdState::FromMs,
    })
}

pub fn dt_is_now_val(v: Val, buf: Buf<'_>) -> bool {
    if matches!(v, Val::Null) || is_num(v) {
        return false;
    }
    let s = CompactString::from_utf8(until_nul(val_bytes(v, buf))).unwrap_or_default();
    dt_eq_ci_str(s.trim(), "now")
}

pub fn dt_parse_args(
    q: &Query,
    row: RowView<'_>,
    args: &[ExprId],
    first: u64,
    tmp: &mut Bytes,
    now_ms: i64,
    zone_offset_s: i64,
) -> Result<Option<(i64, bool)>, Error> {
    let time = arg_at(q, row, args, first, tmp)?;
    if matches!(time, Val::Null) {
        return Ok(None);
    }
    let tbuf0 = row.buf(q, tmp);
    if row.sql.schema && dt_is_now_val(time, tbuf0) {
        return Err(Error::Sql(0));
    }
    let mut mods: Vec<Vec<u8>> = Vec::new();
    let mut mode: DateInput = DateInput::Default;
    for mi in first + 1..args.len() as u64 {
        let mv = arg_at(q, row, args, mi, tmp)?;
        if matches!(mv, Val::Null) {
            return Ok(None);
        }
        let mbuf = row.buf(q, tmp);
        let mut mb = Bytes::new();
        let mbytes = until_nul(arg_text(mv, mbuf, &mut mb));
        let ms = CompactString::from_utf8(mbytes).unwrap_or_default();
        let mt = ms.trim();
        if row.sql.schema
            && (dt_eq_ci_str(mt, "localtime")
                || dt_eq_ci_str(mt, "utc")
                || dt_eq_ci_str(mt, "subsec"))
        {
            return Err(Error::Sql(0));
        }
        // SQLite rejects whitespace around "julianday". Keep the existing trimming for "unixepoch" and "auto".
        if dt_eq_ci(mbytes, "julianday") {
            mode = DateInput::JulianDay;
        } else if dt_eq_ci_str(mt, "unixepoch") {
            mode = DateInput::UnixEpoch;
        } else if dt_eq_ci_str(mt, "auto") {
            mode = DateInput::Auto;
        } else {
            let mut owned: Vec<u8> = Vec::new();
            owned.extend_from_slice(mbytes);
            mods.push(owned);
            continue;
        }
        if mi != first + 1 {
            return Ok(None);
        }
    }
    let tbuf = row.buf(q, tmp);
    let Some(mut st) = dt_parse_input(time, tbuf, now_ms, mode) else {
        return Ok(None);
    };
    for m in mods.iter() {
        let mstr = CompactString::from_utf8(m).unwrap_or_default();
        let Some(next) = dt_apply_modifier(st, zone_offset_s, &mstr) else {
            return Ok(None);
        };
        st = next;
    }
    if !dt_ms_in_range(st.ms) {
        return Ok(None);
    }
    Ok(Some((st.ms, st.subsec)))
}

pub fn dt_push_uint(out: &mut Bytes, v: i64, width: u64) {
    let mut digits = CompactString::default();
    if v < 0 {
        digits.push('-');
    }
    let mag: i64 = if v < 0 { 0 - v } else { v };
    let mut raw = CompactString::default();
    raw.push_str(&(mag as u64).to_compact_string());
    if !digits.is_empty() {
        out.extend_from_slice(digits.as_bytes());
        if (raw.len() as u64) < width {
            for _ in raw.len() as u64..width {
                out.push(b'0');
            }
        }
    } else if (raw.len() as u64) < width {
        for _ in raw.len() as u64..width {
            out.push(b'0');
        }
    }
    out.extend_from_slice(raw.as_bytes());
}

pub fn dt_push_year(out: &mut Bytes, y: i64) {
    if y < 0 {
        out.push(b'-');
        dt_push_uint(out, 0 - y, 4);
    } else {
        dt_push_uint(out, y, 4);
    }
}

pub fn dt_push_date(out: &mut Bytes, p: DtParts) {
    dt_push_year(out, p.year);
    out.push(b'-');
    dt_push_uint(out, p.month, 2);
    out.push(b'-');
    dt_push_uint(out, p.day, 2);
}

pub fn dt_push_time(out: &mut Bytes, p: DtParts, subsec: bool) {
    dt_push_uint(out, p.hour, 2);
    out.push(b':');
    dt_push_uint(out, p.minute, 2);
    out.push(b':');
    dt_push_uint(out, p.second, 2);
    if subsec {
        out.push(b'.');
        dt_push_uint(out, p.milli, 3);
    }
}

/// Caller must ensure `0 <= v <= 99` (enforced by [[dt_date_fits_stack]] / [[dt_time_fits_stack]]).
#[inline]
pub fn dt_write_2d(dst: &mut [u8; 24], at: u64, v: i64) {
    dst[at as usize] = (48 + v / 10) as u8;
    dst[(at + 1) as usize] = (48 + v % 10) as u8;
}

#[inline]
pub fn dt_write_date_4y(dst: &mut [u8; 24], p: DtParts) {
    let hi: i64 = p.year / 100;
    let lo: i64 = p.year % 100;
    dt_write_2d(dst, 0, hi);
    dt_write_2d(dst, 2, lo);
    dst[4] = b'-';
    dt_write_2d(dst, 5, p.month);
    dst[7] = b'-';
    dt_write_2d(dst, 8, p.day);
}

#[inline]
pub fn dt_write_time_at(dst: &mut [u8; 24], at: u64, p: DtParts, subsec: bool) -> u64 {
    dt_write_2d(dst, at, p.hour);
    dst[(at + 2) as usize] = b':';
    dt_write_2d(dst, at + 3, p.minute);
    dst[(at + 5) as usize] = b':';
    dt_write_2d(dst, at + 6, p.second);
    if subsec {
        dst[(at + 8) as usize] = b'.';
        dst[(at + 9) as usize] = (48 + p.milli / 100) as u8;
        dt_write_2d(dst, at + 10, p.milli % 100);
        at + 12
    } else {
        at + 8
    }
}

#[inline]
pub fn dt_date_fits_stack(p: DtParts) -> bool {
    p.year >= 0 && p.year <= 9999 && p.month >= 1 && p.month <= 12 && p.day >= 1 && p.day <= 31
}

#[inline]
pub fn dt_time_fits_stack(p: DtParts) -> bool {
    p.hour >= 0
        && p.hour <= 23
        && p.minute >= 0
        && p.minute <= 59
        && p.second >= 0
        && p.second <= 59
        && p.milli >= 0
        && p.milli <= 999
}

pub fn dt_date_str(ms: i64) -> CompactString {
    let p = dt_parts(ms);
    if dt_date_fits_stack(p) {
        let mut buf = [0; 24];
        dt_write_date_4y(&mut buf, p);
        return CompactString::from_utf8(&buf[..10]).unwrap_or_default();
    }
    let mut out = Bytes::with_capacity(16);
    dt_push_date(&mut out, p);
    CompactString::from_utf8(out).unwrap_or_default()
}

pub fn dt_time_str(ms: i64, subsec: bool) -> CompactString {
    let p = dt_parts(ms);
    if dt_time_fits_stack(p) {
        let mut buf = [0; 24];
        let len = dt_write_time_at(&mut buf, 0, p, subsec);
        return CompactString::from_utf8(&buf[..len as usize]).unwrap_or_default();
    }
    let mut out = Bytes::with_capacity(16);
    dt_push_time(&mut out, p, subsec);
    CompactString::from_utf8(out).unwrap_or_default()
}

pub fn dt_datetime_str(ms: i64, subsec: bool) -> CompactString {
    let p = dt_parts(ms);
    if dt_date_fits_stack(p) && dt_time_fits_stack(p) {
        let mut buf = [0; 24];
        dt_write_date_4y(&mut buf, p);
        buf[10] = b' ';
        let len = dt_write_time_at(&mut buf, 11, p, subsec);
        return CompactString::from_utf8(&buf[..len as usize]).unwrap_or_default();
    }
    let mut out = Bytes::with_capacity(24);
    dt_push_date(&mut out, p);
    out.push(b' ');
    dt_push_time(&mut out, p, subsec);
    CompactString::from_utf8(out).unwrap_or_default()
}

pub fn dt_computed_date(p: DtParts, tmp: &mut Bytes) -> Result<Val, Error> {
    if dt_date_fits_stack(p) {
        let mut buf = [0; 24];
        dt_write_date_4y(&mut buf, p);
        return computed(&buf[..10], true, tmp);
    }
    let mut out = Bytes::with_capacity(16);
    dt_push_date(&mut out, p);
    computed(&out, true, tmp)
}

pub fn dt_computed_time(p: DtParts, subsec: bool, tmp: &mut Bytes) -> Result<Val, Error> {
    if dt_time_fits_stack(p) {
        let mut buf = [0; 24];
        let len = dt_write_time_at(&mut buf, 0, p, subsec);
        return computed(&buf[..len as usize], true, tmp);
    }
    let mut out = Bytes::with_capacity(16);
    dt_push_time(&mut out, p, subsec);
    computed(&out, true, tmp)
}

pub fn dt_computed_datetime(p: DtParts, subsec: bool, tmp: &mut Bytes) -> Result<Val, Error> {
    if dt_date_fits_stack(p) && dt_time_fits_stack(p) {
        let mut buf = [0; 24];
        dt_write_date_4y(&mut buf, p);
        buf[10] = b' ';
        let len = dt_write_time_at(&mut buf, 11, p, subsec);
        return computed(&buf[..len as usize], true, tmp);
    }
    let mut out = Bytes::with_capacity(24);
    dt_push_date(&mut out, p);
    out.push(b' ');
    dt_push_time(&mut out, p, subsec);
    computed(&out, true, tmp)
}

pub fn current_date_text(now_ns: i64) -> String {
    dt_date_str(dt_div_floor(now_ns, 1_000_000)).into()
}

pub fn current_time_text(now_ns: i64) -> String {
    dt_time_str(dt_div_floor(now_ns, 1_000_000), false).into()
}

pub fn current_timestamp_text(now_ns: i64) -> String {
    dt_datetime_str(dt_div_floor(now_ns, 1_000_000), false).into()
}

pub fn dt_weekday_sun(days: i64) -> i64 {
    dt_rem_floor(days + 4, 7)
}

pub fn dt_weekday_mon(days: i64) -> i64 {
    dt_rem_floor(days + 3, 7)
}

pub fn dt_push_year_2(out: &mut Bytes, y: i64) {
    let v = dt_rem_floor(y, 100);
    dt_push_uint(out, v, 2);
}

pub fn dt_strftime(ms: i64, fmt: &[u8], out: &mut Bytes) -> bool {
    let p = dt_parts(ms);
    let days = dt_div_floor(ms, DT_MS_DAY);
    let jan1 = dt_days_from_civil(p.year, 1, 1);
    let doy: i64 = days - jan1 + 1;
    let wd_sun = dt_weekday_sun(days);
    let wd_mon0 = dt_weekday_mon(days);
    let mut i: u64 = 0;
    while i < fmt.len() as u64 {
        let c = fmt[i as usize];
        if c != b'%' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= fmt.len() as u64 {
            return false;
        }
        let s = fmt[i as usize];
        i += 1;
        if s == b'%' {
            out.push(b'%');
        } else if s == b'Y' {
            dt_push_year(out, p.year);
        } else if s == b'm' {
            dt_push_uint(out, p.month, 2);
        } else if s == b'd' {
            dt_push_uint(out, p.day, 2);
        } else if s == b'H' {
            dt_push_uint(out, p.hour, 2);
        } else if s == b'M' {
            dt_push_uint(out, p.minute, 2);
        } else if s == b'S' {
            dt_push_uint(out, p.second, 2);
        } else if s == b'f' {
            dt_push_uint(out, p.second, 2);
            out.push(b'.');
            dt_push_uint(out, p.milli, 3);
        } else if s == b'j' {
            dt_push_uint(out, doy, 3);
        } else if s == b'w' {
            dt_push_uint(out, wd_sun, 1);
        } else if s == b'u' {
            dt_push_uint(out, wd_mon0 + 1, 1);
        } else if s == b'W' {
            dt_push_uint(out, (doy + 6 - wd_mon0) / 7, 2);
        } else if s == b'U' {
            dt_push_uint(out, (doy + 6 - wd_sun) / 7, 2);
        } else if s == b's' {
            dt_push_uint(out, dt_div_floor(ms, 1000), 1);
        } else if s == b'J' {
            let jd = 2440587.5 + ms as f64 / 86400000.0;
            if jd < 0.0 {
                out.push(b'-');
            }
            general_body(jd.abs(), 16, false, NumAlt::Plain, out);
        } else if s == b'e' {
            if p.day < 10 {
                out.push(b' ');
            }
            dt_push_uint(out, p.day, 1);
        } else if s == b'k' {
            if p.hour < 10 {
                out.push(b' ');
            }
            dt_push_uint(out, p.hour, 1);
        } else if s == b'l' {
            let h12: i64 = if p.hour % 12 == 0 { 12 } else { p.hour % 12 };
            if h12 < 10 {
                out.push(b' ');
            }
            dt_push_uint(out, h12, 1);
        } else if s == b'I' {
            let h12: i64 = if p.hour % 12 == 0 { 12 } else { p.hour % 12 };
            dt_push_uint(out, h12, 2);
        } else if s == b'p' {
            out.extend_from_slice(
                (if p.hour < 12 {
                    "AM".to_string()
                } else {
                    "PM".to_string()
                })
                .as_bytes(),
            );
        } else if s == b'P' {
            out.extend_from_slice(
                (if p.hour < 12 {
                    "am".to_string()
                } else {
                    "pm".to_string()
                })
                .as_bytes(),
            );
        } else if s == b'R' {
            dt_push_uint(out, p.hour, 2);
            out.push(b':');
            dt_push_uint(out, p.minute, 2);
        } else if s == b'T' {
            dt_push_uint(out, p.hour, 2);
            out.push(b':');
            dt_push_uint(out, p.minute, 2);
            out.push(b':');
            dt_push_uint(out, p.second, 2);
        } else if s == b'F' {
            dt_push_date(out, p);
        } else if s == b'V' || s == b'G' || s == b'g' {
            // ISO week: the week belongs to the year of its Thursday.
            let iso_wd: i64 = wd_mon0 + 1;
            let thu: i64 = days + (4 - iso_wd);
            let (ty, _tm, _td) = dt_civil_from_days(thu);
            let tx = dt_days_from_civil(ty, 1, 1);
            let tdoy: i64 = thu - tx + 1;
            let week: i64 = (tdoy + 6) / 7;
            if s == b'V' {
                dt_push_uint(out, week, 2);
            } else if s == b'G' {
                dt_push_year(out, ty);
            } else {
                dt_push_year_2(out, ty);
            }
        } else {
            return false;
        }
    }
    true
}

/// Shifts a parsed instant by whole `delta_months` using SQLite's non-clamping
/// day rollover without enforcing the output year range, so `timediff` can
/// detect and trim a backward candidate that overshoots below `DT_MS_MIN`.
pub fn dt_timediff_shift_months(p: DtParts, tod: i64, delta_months: i64) -> i64 {
    let next = (DtYmd {
        year: p.year,
        month: p.month,
        day: p.day,
    })
    .add_months(delta_months);
    dt_days_from_civil(next.year, next.month, next.day) * DT_MS_DAY + tod
}

pub fn eval_date(
    q: &Query,
    row: RowView<'_>,
    f: DateFn,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let strict = row.sql.schema;
    if strict
        && (matches!(f, DateFn::CurrentDate)
            || matches!(f, DateFn::CurrentTime)
            || matches!(f, DateFn::CurrentTimestamp))
    {
        return Err(Error::Sql(0));
    }
    let ns = state_now_ns(row.sql);
    let now_ms = dt_div_floor(ns, 1_000_000);
    if matches!(f, DateFn::CurrentDate) {
        return dt_computed_date(dt_parts(now_ms), tmp);
    }
    if matches!(f, DateFn::CurrentTime) {
        return dt_computed_time(dt_parts(now_ms), false, tmp);
    }
    if matches!(f, DateFn::CurrentTimestamp) {
        return dt_computed_datetime(dt_parts(now_ms), false, tmp);
    }
    if matches!(f, DateFn::Timediff) {
        // timediff(A,B) is A - B rendered as +/-YYYY-MM-DD HH:MM:SS.SSS.
        let first = arg_at(q, row, args, 0, tmp)?;
        let second = arg_at(q, row, args, 1, tmp)?;
        if matches!(first, Val::Null) || matches!(second, Val::Null) {
            return Ok(Val::Null);
        }
        let b0 = row.buf(q, tmp);
        if strict && (dt_is_now_val(first, b0) || dt_is_now_val(second, b0)) {
            return Err(Error::Sql(0));
        }
        let Some(a) = dt_parse_input(first, b0, now_ms, DateInput::Default) else {
            return Ok(Val::Null);
        };
        let b1 = row.buf(q, tmp);
        let Some(b) = dt_parse_input(second, b1, now_ms, DateInput::Default) else {
            return Ok(Val::Null);
        };
        let am = a.ms;
        let bm = b.ms;
        if !dt_ms_in_range(am) || !dt_ms_in_range(bm) {
            return Ok(Val::Null);
        }
        let neg = am < bm;
        let lo: i64 = if neg { am } else { bm };
        let hi: i64 = if neg { bm } else { am };
        let lp = dt_parts(lo);
        let hp = dt_parts(hi);
        let months: i64 = (hp.year - lp.year) * 12 + (hp.month - lp.month);
        let months2: i64 = if months < 0 { 0 } else { months };
        let mut used_months = months2;
        // Step whole months from B toward A so datetime(A) = datetime(B, timediff(A, B)).
        let bp = if neg { hp } else { lp };
        let b_tod = dt_rem_floor(bm, DT_MS_DAY);
        let dir: i64 = if neg { -1 } else { 1 };
        let mut adv = dt_timediff_shift_months(bp, b_tod, dir * used_months);
        while used_months > 0 && (if neg { adv < lo } else { adv > hi }) {
            used_months -= 1;
            adv = dt_timediff_shift_months(bp, b_tod, dir * used_months);
        }
        let years: i64 = used_months / 12;
        let mos: i64 = used_months % 12;
        let rem: i64 = if neg { adv - lo } else { hi - adv };
        let dd = dt_div_floor(rem, DT_MS_DAY);
        let tod = dt_rem_floor(rem, DT_MS_DAY);
        if years >= 0
            && years <= 9999
            && mos >= 0
            && mos <= 99
            && dd >= 0
            && dd <= 99
            && tod >= 0
            && tod < DT_MS_DAY
        {
            let mut buf = [0; 24];
            let hh: i64 = tod / 3600000;
            let mm: i64 = (tod / 60000) % 60;
            let ss: i64 = (tod / 1000) % 60;
            let ms_rem: i64 = tod % 1000;
            buf[0] = if neg { b'-' } else { b'+' };
            buf[1] = (48 + (years / 1000)) as u8;
            buf[2] = (48 + ((years / 100) % 10)) as u8;
            buf[3] = (48 + ((years / 10) % 10)) as u8;
            buf[4] = (48 + (years % 10)) as u8;
            buf[5] = b'-';
            buf[6] = (48 + (mos / 10)) as u8;
            buf[7] = (48 + (mos % 10)) as u8;
            buf[8] = b'-';
            buf[9] = (48 + (dd / 10)) as u8;
            buf[10] = (48 + (dd % 10)) as u8;
            buf[11] = b' ';
            buf[12] = (48 + (hh / 10)) as u8;
            buf[13] = (48 + (hh % 10)) as u8;
            buf[14] = b':';
            buf[15] = (48 + (mm / 10)) as u8;
            buf[16] = (48 + (mm % 10)) as u8;
            buf[17] = b':';
            buf[18] = (48 + (ss / 10)) as u8;
            buf[19] = (48 + (ss % 10)) as u8;
            buf[20] = b'.';
            buf[21] = (48 + (ms_rem / 100)) as u8;
            buf[22] = (48 + ((ms_rem / 10) % 10)) as u8;
            buf[23] = (48 + (ms_rem % 10)) as u8;
            return computed(&buf[..24], true, tmp);
        }
        let mut out = Bytes::with_capacity(32);
        out.push(if neg { b'-' } else { b'+' });
        dt_push_uint(&mut out, years, 4);
        out.push(b'-');
        dt_push_uint(&mut out, mos, 2);
        out.push(b'-');
        dt_push_uint(&mut out, dd, 2);
        out.push(b' ');
        dt_push_uint(&mut out, tod / 3600000, 2);
        out.push(b':');
        dt_push_uint(&mut out, (tod / 60000) % 60, 2);
        out.push(b':');
        dt_push_uint(&mut out, (tod / 1000) % 60, 2);
        out.push(b'.');
        dt_push_uint(&mut out, tod % 1000, 3);
        return computed(&out, true, tmp);
    }
    if matches!(f, DateFn::Strftime) {
        let fmtv = arg_at(q, row, args, 0, tmp)?;
        if matches!(fmtv, Val::Null) {
            return Ok(Val::Null);
        }
        let mut fmt_owned: Vec<u8> = Vec::new();
        {
            let fbuf = row.buf(q, tmp);
            let mut fr = Bytes::new();
            fmt_owned.extend_from_slice(until_nul(arg_text(fmtv, fbuf, &mut fr)));
        }
        let fmt = &fmt_owned;
        let parsed = if args.len() == 1 {
            if strict {
                return Err(Error::Sql(0));
            }
            Some((now_ms, false))
        } else {
            dt_parse_args(q, row, args, 1, tmp, now_ms, row.sql.zone_offset_s)?
        };
        let Some((ms, _)) = parsed else {
            return Ok(Val::Null);
        };
        let mut out = Bytes::new();
        if !dt_strftime(ms, fmt, &mut out) {
            return Ok(Val::Null);
        }
        return computed(&out, true, tmp);
    }
    let parsed = if args.is_empty() {
        if strict {
            return Err(Error::Sql(0));
        }
        Some((now_ms, false))
    } else {
        dt_parse_args(q, row, args, 0, tmp, now_ms, row.sql.zone_offset_s)?
    };
    let Some((ms, sub)) = parsed else {
        return Ok(Val::Null);
    };
    if matches!(f, DateFn::Date) {
        return dt_computed_date(dt_parts(ms), tmp);
    }
    if matches!(f, DateFn::Time) {
        return dt_computed_time(dt_parts(ms), sub, tmp);
    }
    if matches!(f, DateFn::Datetime) {
        return dt_computed_datetime(dt_parts(ms), sub, tmp);
    }
    if matches!(f, DateFn::JulianDay) {
        return Ok(Val::Real(2440587.5 + ms as f64 / 86400000.0));
    }
    if matches!(f, DateFn::UnixEpoch) {
        if sub {
            return Ok(Val::Real(ms as f64 / 1000.0));
        }
        return Ok(Val::Int(dt_div_floor(ms, 1000)));
    }
    Ok(Val::Null)
}
