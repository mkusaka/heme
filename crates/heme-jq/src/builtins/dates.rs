//! `apps/bjq/builtins/dates.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum TimePad {
    Default,
    Space,
    Zero,
    Unpadded,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TimeFlags {
    pub(crate) pad: TimePad,
    pub(crate) upper: bool,
    pub(crate) change_case: bool,
    pub(crate) width: u64,
}

/// strptime accepts the same prefix as strftime but ignores its formatting.
pub(crate) fn time_flags(fmt: &str, at: &mut u64) -> TimeFlags {
    let mut flags = TimeFlags {
        pad: TimePad::Default,
        upper: false,
        change_case: false,
        width: 0,
    };
    while *at < fmt.len() as u64 {
        match fmt.as_bytes()[*at as usize] {
            b'-' => {
                flags.pad = TimePad::Unpadded;
            }
            b'_' => {
                flags.pad = TimePad::Space;
            }
            b'0' => {
                flags.pad = TimePad::Zero;
            }
            b'^' => {
                flags.upper = true;
            }
            b'#' => {
                flags.change_case = true;
            }
            _ => break,
        }
        *at += 1;
    }
    let start = *at;
    while *at < fmt.len() as u64 && fmt.as_bytes()[*at as usize].is_ascii_digit() {
        *at += 1;
    }
    if *at > start {
        flags.width = rt::num::parse_u64(&fmt[start as usize..*at as usize]).unwrap_or(u64::MAX);
    }
    flags
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WeekKind {
    Sunday,
    Monday,
}

/// Accumulated broken-down fields and presence bits for one `strptime` call.
#[derive(Debug)]
pub(crate) struct ParsedTime {
    pub(crate) year: i64,
    pub(crate) mon: i64,
    pub(crate) mday: i64,
    pub(crate) hour: i64,
    pub(crate) min: i64,
    pub(crate) sec: i64,
    pub(crate) wday: i64,
    pub(crate) yday: i64,
    pub(crate) century: i64,
    pub(crate) short_year: i64,
    pub(crate) week: i64,
    pub(crate) week_kind: Option<WeekKind>,
    pub(crate) has_date: bool,
    pub(crate) has_century: bool,
    pub(crate) has_short_year: bool,
    pub(crate) has_mon: bool,
    pub(crate) has_mday: bool,
    pub(crate) has_wday: bool,
    pub(crate) has_yday: bool,
    pub(crate) hour_12: bool,
    pub(crate) is_pm: bool,
}

pub(crate) fn skip_c_space(text: &str, pos: &mut u64) {
    while *pos < text.len() as u64 && rt::bytes::is_space(text.as_bytes()[*pos as usize]) {
        *pos += 1;
    }
}

pub(crate) fn match_ascii_ci(text: &str, pos: u64, lit: &str) -> bool {
    (lit.len() as u64) <= text.len() as u64 - pos
        && rt::bytes::eq_ignore_ascii_case(text.as_bytes(), pos, pos + lit.len() as u64, lit)
}

/// Scans an unsigned decimal integer in `min..=max` of 1..=`max_digits` ASCII digits
/// after optional leading C-locale whitespace. Stops early before another digit when
/// multiplying the current value by 10 would already exceed `max`.
pub(crate) fn scan_uint(
    text: &str,
    pos: &mut u64,
    min: i64,
    max: i64,
    max_digits: u64,
) -> Option<i64> {
    skip_c_space(text, pos);
    let mut val: i64 = 0;
    let mut count: u64 = 0;
    let step_limit: i64 = max / 10;
    while count < max_digits && *pos < text.len() as u64 {
        if count > 0 && val > step_limit {
            break;
        }
        let b = text.as_bytes()[*pos as usize];
        if !b.is_ascii_digit() {
            break;
        }
        val = val * 10 + (b - b'0') as i64;
        *pos += 1;
        count += 1;
    }
    if count == 0 || val < min || val > max {
        return None;
    }
    Some(val)
}

/// Matches the longest ASCII case-insensitive prefix across `long_names` and `short_names`.
pub(crate) fn scan_name(
    text: &str,
    pos: &mut u64,
    long_names: &[Str],
    short_names: &[Str],
) -> Option<i64> {
    let mut best_idx: i64 = -1;
    let mut best_len: u64 = 0;
    for i in 0..long_names.len() as u64 {
        let full = &long_names[i as usize];
        if full.len() as u64 > best_len && match_ascii_ci(text, *pos, full) {
            best_idx = i as i64;
            best_len = full.len() as u64;
        }
        let abbr = &short_names[i as usize];
        if abbr.len() as u64 > best_len && match_ascii_ci(text, *pos, abbr) {
            best_idx = i as i64;
            best_len = abbr.len() as u64;
        }
    }
    if best_idx < 0 {
        return None;
    }
    *pos += best_len;
    Some(best_idx)
}

/// Scans one or more unsigned ASCII digits (no leading whitespace or sign) as UTC
/// seconds since 1970-01-01 and converts via `checked_civil`.
pub(crate) fn scan_epoch(text: &str, pos: &mut u64) -> Option<CivilTime> {
    let start = *pos;
    let mut secs: i64 = 0;
    while *pos < text.len() as u64 {
        let b = text.as_bytes()[*pos as usize];
        if !b.is_ascii_digit() {
            break;
        }
        let d = (b - b'0') as i64;
        if secs > (CIVIL_SECS_LIMIT - d) / 10 {
            return None;
        }
        secs = secs * 10 + d;
        *pos += 1;
    }
    if *pos == start {
        return None;
    }
    checked_civil(secs)
}

/// Consumes a UTC offset: optional leading C-locale whitespace, then `Z`, or `+`/`-`
/// followed by `HH`, `HHMM`, or `HH:MM` with `MM < 60`. A colon after `HH` is
/// consumed only when followed by an ASCII digit.
pub(crate) fn scan_tz_offset(text: &str, pos: &mut u64) -> bool {
    skip_c_space(text, pos);
    if *pos >= text.len() as u64 {
        return false;
    }
    let first = text.as_bytes()[*pos as usize];
    if first == b'Z' {
        *pos += 1;
        return true;
    }
    if first != b'+' && first != b'-' {
        return false;
    }
    *pos += 1;
    if text.len() as u64 - *pos < 2 {
        return false;
    }
    if !text.as_bytes()[*pos as usize].is_ascii_digit()
        || !text.as_bytes()[(*pos + 1) as usize].is_ascii_digit()
    {
        return false;
    }
    *pos += 2;
    if *pos >= text.len() as u64 {
        return true;
    }
    let next = text.as_bytes()[*pos as usize];
    if next == b':' {
        if *pos + 1 >= text.len() as u64 || !text.as_bytes()[(*pos + 1) as usize].is_ascii_digit() {
            return true;
        }
        *pos += 1;
    } else if !next.is_ascii_digit() {
        return true;
    }
    if text.len() as u64 - *pos < 2 {
        return false;
    }
    let m0 = text.as_bytes()[*pos as usize];
    let m1 = text.as_bytes()[(*pos + 1) as usize];
    if !m0.is_ascii_digit() || !m1.is_ascii_digit() {
        return false;
    }
    let mm = (m0 - b'0') * 10 + (m1 - b'0');
    if mm >= 60 {
        return false;
    }
    *pos += 2;
    true
}

/// POSIX C-locale `E` and `O` modifier acceptance for `strptime`.
pub(crate) fn strptime_modifier_ok(modifier: u8, code: u8) -> bool {
    if modifier == b'E' {
        matches!(code, b'c' | b'C' | b'x' | b'X' | b'y' | b'Y')
    } else {
        matches!(
            code,
            b'b' | b'B'
                | b'd'
                | b'e'
                | b'h'
                | b'H'
                | b'I'
                | b'm'
                | b'M'
                | b'S'
                | b'U'
                | b'V'
                | b'w'
                | b'W'
                | b'y'
        )
    }
}

/// Applies one leaf (non-composite) conversion specifier at `pos`.
pub(crate) fn scan_leaf_directive(
    text: &str,
    pos: &mut u64,
    code: u8,
    st: &mut ParsedTime,
) -> bool {
    match code {
        b'%' => {
            if *pos >= text.len() as u64 || text.as_bytes()[*pos as usize] != b'%' {
                return false;
            }
            *pos += 1;
            true
        }
        b'a' | b'A' => {
            let Some(v) = scan_name(
                text,
                pos,
                &WEEKDAYS_LONG.map(Str::from),
                &WEEKDAYS_SHORT.map(Str::from),
            ) else {
                return false;
            };
            st.wday = v;
            st.has_wday = true;
            true
        }
        b'b' | b'B' | b'h' => {
            let Some(v) = scan_name(
                text,
                pos,
                &MONTHS_LONG.map(Str::from),
                &MONTHS_SHORT.map(Str::from),
            ) else {
                return false;
            };
            st.mon = v;
            st.has_mon = true;
            st.has_date = true;
            true
        }
        b'C' => {
            let Some(v) = scan_uint(text, pos, 0, 99, 2) else {
                return false;
            };
            st.century = v;
            st.has_century = true;
            st.has_date = true;
            true
        }
        b'd' | b'e' => {
            let Some(v) = scan_uint(text, pos, 1, 31, 2) else {
                return false;
            };
            st.mday = v;
            st.has_mday = true;
            st.has_date = true;
            true
        }
        b'g' => matches!(scan_uint(text, pos, 0, 99, 2), Some(_)),
        b'G' => {
            let start = *pos;
            while *pos < text.len() as u64 && text.as_bytes()[*pos as usize].is_ascii_digit() {
                *pos += 1;
            }
            *pos > start
        }
        b'H' | b'k' => {
            let Some(v) = scan_uint(text, pos, 0, 23, 2) else {
                return false;
            };
            st.hour = v;
            st.hour_12 = false;
            true
        }
        b'I' | b'l' => {
            let Some(v) = scan_uint(text, pos, 1, 12, 2) else {
                return false;
            };
            st.hour = if v == 12 { 0 } else { v };
            st.hour_12 = true;
            true
        }
        b'j' => {
            let Some(v) = scan_uint(text, pos, 1, 366, 3) else {
                return false;
            };
            st.yday = v - 1;
            st.has_yday = true;
            true
        }
        b'm' => {
            let Some(v) = scan_uint(text, pos, 1, 12, 2) else {
                return false;
            };
            st.mon = v - 1;
            st.has_mon = true;
            st.has_date = true;
            true
        }
        b'M' => {
            let Some(v) = scan_uint(text, pos, 0, 59, 2) else {
                return false;
            };
            st.min = v;
            true
        }
        b'n' | b't' => {
            skip_c_space(text, pos);
            true
        }
        b'p' => {
            if match_ascii_ci(text, *pos, "AM") {
                st.is_pm = false;
                *pos += 2;
                true
            } else if match_ascii_ci(text, *pos, "PM") {
                st.is_pm = true;
                *pos += 2;
                true
            } else {
                false
            }
        }
        b's' => {
            let Some(c) = scan_epoch(text, pos) else {
                return false;
            };
            st.year = c.y;
            st.mon = c.mo;
            st.mday = c.d;
            st.hour = c.hh;
            st.min = c.mm;
            st.sec = c.ss;
            st.wday = c.wday;
            st.yday = c.yday;
            st.week_kind = None;
            st.hour_12 = false;
            st.has_century = false;
            st.has_short_year = false;
            // Leave explicit-field bits clear so later %j, %U, or %W can still derive
            // month and day, and later %Y/%m/%d recomputes weekday and day-of-year.
            st.has_mon = false;
            st.has_mday = false;
            st.has_wday = false;
            st.has_yday = false;
            st.has_date = true;
            true
        }
        b'S' => {
            let Some(v) = scan_uint(text, pos, 0, 61, 2) else {
                return false;
            };
            st.sec = v;
            true
        }
        b'u' => {
            let Some(v) = scan_uint(text, pos, 1, 7, 1) else {
                return false;
            };
            st.wday = v % 7;
            st.has_wday = true;
            true
        }
        b'U' => {
            let Some(v) = scan_uint(text, pos, 0, 53, 2) else {
                return false;
            };
            st.week = v;
            st.week_kind = Some(WeekKind::Sunday);
            true
        }
        b'V' => matches!(scan_uint(text, pos, 1, 53, 2), Some(_)),
        b'w' => {
            let Some(v) = scan_uint(text, pos, 0, 6, 1) else {
                return false;
            };
            st.wday = v;
            st.has_wday = true;
            true
        }
        b'W' => {
            let Some(v) = scan_uint(text, pos, 0, 53, 2) else {
                return false;
            };
            st.week = v;
            st.week_kind = Some(WeekKind::Monday);
            true
        }
        b'y' => {
            let Some(v) = scan_uint(text, pos, 0, 99, 2) else {
                return false;
            };
            st.short_year = v;
            st.year = if v >= 69 { 1900 + v } else { 2000 + v };
            st.has_short_year = true;
            st.has_date = true;
            true
        }
        b'Y' => {
            let Some(v) = scan_uint(text, pos, 0, 9999, 4) else {
                return false;
            };
            st.year = v;
            st.has_short_year = false;
            st.has_century = false;
            st.has_date = true;
            true
        }
        b'z' => scan_tz_offset(text, pos),
        b'Z' => {
            skip_c_space(text, pos);
            while *pos < text.len() as u64 && !rt::bytes::is_space(text.as_bytes()[*pos as usize]) {
                *pos += 1;
            }
            true
        }
        _ => false,
    }
}

/// Returns the flat C-locale template for a composite conversion specifier.
pub(crate) fn composite_template(code: u8) -> Option<Str> {
    match code {
        b'c' => Some(Str::lit("%a %b %e %H:%M:%S %Y")),
        b'D' | b'x' => Some(Str::lit("%m/%d/%y")),
        b'F' => Some(Str::lit("%Y-%m-%d")),
        b'r' => Some(Str::lit("%I:%M:%S %p")),
        b'R' => Some(Str::lit("%H:%M")),
        b'T' | b'X' => Some(Str::lit("%H:%M:%S")),
        _ => None,
    }
}

/// Scans `text` starting at `pos` against `fmt` across full byte lengths.
/// Composite directives expand at most once (bounded depth 1) when
/// `allow_composite` is true, sharing `st` with no heap allocation.
pub(crate) fn scan_time_format(
    text: &str,
    pos: &mut u64,
    fmt: &str,
    st: &mut ParsedTime,
    allow_composite: bool,
) -> bool {
    let mut fi: u64 = 0;
    while fi < fmt.len() as u64 {
        let b = fmt.as_bytes()[fi as usize];
        fi += 1;
        if rt::bytes::is_space(b) {
            skip_c_space(text, pos);
            continue;
        }
        if b != b'%' {
            if *pos >= text.len() as u64 || text.as_bytes()[*pos as usize] != b {
                return false;
            }
            *pos += 1;
            continue;
        }
        let _ = time_flags(fmt, &mut fi);
        if fi >= fmt.len() as u64 {
            return false;
        }
        let mut code = fmt.as_bytes()[fi as usize];
        fi += 1;
        if matches!(code, b'E' | b'O') {
            if fi >= fmt.len() as u64 {
                return false;
            }
            let sub = fmt.as_bytes()[fi as usize];
            fi += 1;
            if !strptime_modifier_ok(code, sub) {
                return false;
            }
            code = sub;
        }
        let ok = match composite_template(code) {
            Some(sub_fmt) => allow_composite && scan_time_format(text, pos, &sub_fmt, st, false),
            None => scan_leaf_directive(text, pos, code, st),
        };
        if !ok {
            return false;
        }
    }
    true
}

/// Fills missing month and day from `target` (days since 1970-01-01). When
/// neither month nor day was explicitly parsed and `target` crosses a year
/// boundary, updates `year` and `yday` together so the date stays consistent.
pub(crate) fn fill_from_day(st: &mut ParsedTime, target: i64, jan1: i64, set_yday: bool) {
    let mut dy: i64 = 0;
    let mut dm: i64 = 0;
    let mut dd: i64 = 0;
    civil_from_days(target, &mut dy, &mut dm, &mut dd);
    if dy != st.year && !st.has_mon && !st.has_mday {
        st.year = dy;
        st.yday = target - days_from_civil(dy, 1, 1);
        st.has_yday = true;
    } else if set_yday {
        st.yday = target - jan1;
        st.has_yday = true;
    }
    if !st.has_mon {
        st.mon = dm - 1;
        st.has_mon = true;
    }
    if !st.has_mday {
        st.mday = dd;
        st.has_mday = true;
    }
}

/// Resolves 12-hour PM, century/year, day-of-year, week-number, and weekday once
/// after the full format has been scanned.
pub(crate) fn resolve_time(st: &mut ParsedTime) {
    if st.hour_12 && st.is_pm {
        st.hour += 12;
    }
    if st.has_century {
        let low = if st.has_short_year {
            st.short_year % 100
        } else {
            0
        };
        st.year = st.century * 100 + low;
    }
    if st.has_date && st.has_yday && (!st.has_mon || !st.has_mday) {
        let jan1 = days_from_civil(st.year, 1, 1);
        {
            let target = jan1 + st.yday;
            fill_from_day(st, target, jan1, false)
        };
    }
    if let Some(kind) = st.week_kind
        && st.has_wday
    {
        let jan1 = days_from_civil(st.year, 1, 1);
        let target = if st.has_yday {
            jan1 + st.yday
        } else {
            let jan1_wday = rt::i64_::rem_floor((jan1 + 4), 7);
            let (jan1_off, day_off) = match kind {
                WeekKind::Sunday => (jan1_wday, st.wday),
                WeekKind::Monday => ((jan1_wday + 6) % 7, (st.wday + 6) % 7),
            };
            let first_start = (7 - jan1_off) % 7;
            let yday = first_start + (st.week - 1) * 7 + day_off;
            jan1 + yday
        };
        if !st.has_mon || !st.has_mday {
            {
                let set_yday = !st.has_yday;
                fill_from_day(st, target, jan1, set_yday)
            };
        } else if !st.has_yday {
            st.yday = target - jan1;
            st.has_yday = true;
        }
    }
    if st.has_date && st.mon >= 0 && st.mon <= 11 {
        let days = days_from_civil(st.year, st.mon + 1, st.mday);
        if !st.has_wday {
            st.wday = rt::i64_::rem_floor((days + 4), 7);
        }
        if !st.has_yday {
            st.yday = days - days_from_civil(st.year, 1, 1);
        }
    }
}

/// A whitespace prefix on the unparsed tail makes the whole tail a ninth
/// element, including that whitespace.
pub(crate) fn parse_time(input: &Value, format: &Value) -> Result<Value, Fault> {
    let Value::Str(text) = input else {
        return Err(runtime("strptime/1 requires string inputs and arguments"));
    };
    let Value::Str(fmt) = format else {
        return Err(runtime("strptime/1 requires string inputs and arguments"));
    };
    let mut st = ParsedTime {
        year: 1900,
        mon: 0,
        mday: 0,
        hour: 0,
        min: 0,
        sec: 0,
        wday: 8,
        yday: 367,
        century: 0,
        short_year: 0,
        week: 0,
        week_kind: None,
        has_date: false,
        has_century: false,
        has_short_year: false,
        has_mon: false,
        has_mday: false,
        has_wday: false,
        has_yday: false,
        hour_12: false,
        is_pm: false,
    };
    let mut end: u64 = 0;
    if !scan_time_format(text, &mut end, fmt, &mut st, true) {
        return Err(runtime(&rt::text(&[
            &"date \"",
            &text,
            &"\" does not match format \"",
            &fmt,
            &"\"",
        ])));
    }
    if end < text.len() as u64 && !rt::bytes::is_space(text.as_bytes()[end as usize]) {
        return Err(runtime(&rt::text(&[
            &"date \"",
            &text,
            &"\" does not match format \"",
            &fmt,
            &"\"",
        ])));
    }
    resolve_time(&mut st);
    let mut items = Vec::new();
    let fields: [i64; 8] = [
        st.year, st.mon, st.mday, st.hour, st.min, st.sec, st.wday, st.yday,
    ];
    for &n in fields.iter() {
        items.push_grown(number_of(n as f64));
    }
    if end < text.len() as u64 {
        items.push_grown(Value::Str(Str::from(&text[end as usize..text.len()])));
    }
    Ok(list_of(items))
}
