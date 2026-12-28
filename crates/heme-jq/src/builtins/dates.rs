//! `apps/bjq/builtins/dates.blood`.
use crate::*;

/// One parse in flight: C `struct tm` plus glibc's `__strptime_state` bits. `wday`/`yday`
/// start at 8/367, the sentinels jq sets before calling `strptime`; every field is plain data.
#[derive(Debug)]
pub(crate) struct StrtimeState {
    pub(crate) year: i64,
    pub(crate) mon: i64,
    pub(crate) mday: i64,
    pub(crate) hour: i64,
    pub(crate) minute: i64,
    pub(crate) sec: i64,
    pub(crate) wday: i64,
    pub(crate) yday: i64,
    pub(crate) have_i: bool,
    pub(crate) have_wday: bool,
    pub(crate) have_yday: bool,
    pub(crate) have_mon: bool,
    pub(crate) have_mday: bool,
    pub(crate) have_uweek: bool,
    pub(crate) have_wweek: bool,
    pub(crate) is_pm: bool,
    pub(crate) want_century: bool,
    pub(crate) want_xday: bool,
    pub(crate) decided_raw: bool,
    pub(crate) century: i64,
    pub(crate) week_no: i64,
}

pub(crate) fn strptime_new() -> StrtimeState {
    StrtimeState {
        year: 0,
        mon: 0,
        mday: 0,
        hour: 0,
        minute: 0,
        sec: 0,
        wday: 8,
        yday: 367,
        have_i: false,
        have_wday: false,
        have_yday: false,
        have_mon: false,
        have_mday: false,
        have_uweek: false,
        have_wweek: false,
        is_pm: false,
        want_century: false,
        want_xday: false,
        decided_raw: false,
        century: -1,
        week_no: 0,
    }
}

/// C's `isspace` in the C locale: space, tab, newline, vertical tab, form feed, carriage return.
pub(crate) fn strptime_space(c: u8) -> bool {
    c == b' ' || (c >= b'\t' && c <= b'\r')
}

pub(crate) fn strptime_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

pub(crate) fn strptime_lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' { c + 32 } else { c }
}

/// `match_string` from glibc's strptime: a case-insensitive prefix match that consumes the
/// needle, returning the position just past it.
pub(crate) fn strptime_match_ci(s: &str, at: u64, needle: &str) -> Option<u64> {
    if at + needle.len() as u64 > s.len() as u64 {
        return None;
    }
    let mut k: u64 = 0;
    while k < needle.len() as u64 {
        if strptime_lower(s.as_bytes()[(at + k) as usize])
            != strptime_lower(needle.as_bytes()[k as usize])
        {
            return None;
        }
        k = k + 1;
    }
    Some(at + needle.len() as u64)
}

pub(crate) fn strptime_name(
    s: &str,
    rp: &mut u64,
    long_names: &[Str],
    short_names: &[Str],
) -> Option<u64> {
    let mut best_end: u64 = 0;
    let mut best_idx: u64 = 0;
    let mut found: bool = false;
    for i in 0..long_names.len() as u64 {
        if let Some(e) = strptime_match_ci(s, *rp, &long_names[i as usize])
            && e > best_end
        {
            best_end = e;
            best_idx = i;
            found = true;
        }
        if let Some(e) = strptime_match_ci(s, *rp, &short_names[i as usize])
            && e > best_end
        {
            best_end = e;
            best_idx = i;
            found = true;
        }
    }
    if !found {
        return None;
    }
    *rp = best_end;
    Some(best_idx)
}

/// glibc's `get_number`: skip whitespace, require a digit, then read at most `width` digits,
/// stopping before a digit would push the value past `to`; reject values outside `from..to`.
/// Advances `rp` only on success.
pub(crate) fn strptime_number(
    s: &str,
    rp: &mut u64,
    from: i64,
    to: i64,
    width: u64,
) -> Option<i64> {
    let mut cur: u64 = *rp;
    while cur < s.len() as u64 && strptime_space(s.as_bytes()[cur as usize]) {
        cur += 1;
    }
    if cur >= s.len() as u64 || !strptime_digit(s.as_bytes()[cur as usize]) {
        return None;
    }
    let mut val: i64 = 0;
    let mut left: u64 = width;
    while true {
        val = val * 10 + (s.as_bytes()[cur as usize] - 48) as i64;
        cur += 1;
        left -= 1;
        if left == 0
            || val * 10 > to
            || cur >= s.len() as u64
            || !strptime_digit(s.as_bytes()[cur as usize])
        {
            break;
        }
    }
    if val < from || val > to {
        return None;
    }
    *rp = cur;
    Some(val)
}

pub(crate) const STRPTIME_MON_YDAY: [i64; 13] =
    [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365];

pub(crate) const STRPTIME_MON_YDAY_LEAP: [i64; 13] =
    [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335, 366];

pub(crate) fn strptime_leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

/// `__mon_yday[leap][mon]`. Month 12 is the whole-year total; index -1 (a negative day of year
/// from a week number) is 0, the value glibc's patched loop reads there.
pub(crate) fn strptime_mon_yday(leap: bool, mon: i64) -> i64 {
    if mon < 0 {
        return 0;
    }
    if mon > 12 {
        return 0;
    }
    if leap {
        STRPTIME_MON_YDAY_LEAP[mon as u64 as usize]
    } else {
        STRPTIME_MON_YDAY[mon as u64 as usize]
    }
}

/// glibc's `day_of_the_week`, including its truncating divisions and its treatment of January
/// and February as months 13 and 14 of the previous year.
pub(crate) fn strptime_day_of_week(year: i64, mon: i64, mday: i64) -> i64 {
    let corr_year: i64 = 1900 + year - (if mon < 2 { 1 } else { 0 });
    let q4: i64 = corr_year / 4;
    let q25: i64 = q4 / 25;
    let r25: i64 = q4 % 25;
    let neg25: i64 = if r25 < 0 { 1 } else { 0 };
    let raw: i64 = -473 + 365 * (year - 70) + q4 - q25
        + neg25
        + q25 / 4
        + strptime_mon_yday(false, mon)
        + mday
        - 1;
    let r: i64 = raw % 7;
    if r < 0 { r + 7 } else { r }
}

/// One recursive format (`%F`, `%c`, ...): parse `fmt` at `rp` into `st`, advancing `rp` on
/// success. Recursion shares the state exactly as glibc's `recursive` macro does; only the
/// outermost call finalizes.
pub(crate) fn strptime_recursive(s: &str, rp: &mut u64, fmt: &str, st: &mut StrtimeState) -> bool {
    match strptime_parse(s, *rp, fmt, st) {
        Some(next) => {
            *rp = next;
            true
        }
        None => false,
    }
}

pub(crate) fn strptime_skip_ws(s: &str, rp: &mut u64) {
    while *rp < s.len() as u64 && strptime_space(s.as_bytes()[*rp as usize]) {
        *rp += 1;
    }
}

pub(crate) fn strptime_parse_tz(s: &str, rp: &mut u64) -> bool {
    let mut zrp: u64 = *rp;
    strptime_skip_ws(s, &mut zrp);
    if zrp < s.len() as u64 && s.as_bytes()[zrp as usize] == b'Z' {
        *rp = zrp + 1;
        return true;
    }
    if zrp >= s.len() as u64 {
        return false;
    }
    let sign: u8 = s.as_bytes()[zrp as usize];
    if sign != b'+' && sign != b'-' {
        return false;
    }
    zrp += 1;
    let mut val: i64 = 0;
    let mut n: u64 = 0;
    while n < 4 && zrp < s.len() as u64 && strptime_digit(s.as_bytes()[zrp as usize]) {
        val = val * 10 + (s.as_bytes()[zrp as usize] - 48) as i64;
        zrp += 1;
        n += 1;
        if zrp < s.len() as u64
            && s.as_bytes()[zrp as usize] == b':'
            && n == 2
            && zrp + 1 < s.len() as u64
            && strptime_digit(s.as_bytes()[(zrp + 1) as usize])
        {
            zrp += 1;
        }
    }
    if n != 2 && (n != 4 || val % 100 >= 60) {
        return false;
    }
    *rp = zrp;
    true
}

pub(crate) fn strptime_parse_epoch(s: &str, rp: &mut u64, st: &mut StrtimeState) -> bool {
    if *rp >= s.len() as u64 || !strptime_digit(s.as_bytes()[*rp as usize]) {
        return false;
    }
    let mut secs: i64 = 0;
    let mut over: bool = false;
    while *rp < s.len() as u64 && strptime_digit(s.as_bytes()[*rp as usize]) {
        let d: i64 = (s.as_bytes()[*rp as usize] - 48) as i64;
        if secs > (9223372036854775807 - d) / 10 {
            over = true;
        } else {
            secs = secs * 10 + d;
        }
        *rp += 1;
    }
    if over {
        return false;
    }
    let Some(c) = checked_civil(secs) else {
        return false;
    };
    st.year = c.y - 1900;
    st.mon = c.mo;
    st.mday = c.d;
    st.hour = c.hh;
    st.minute = c.mm;
    st.sec = c.ss;
    st.wday = c.wday;
    st.yday = c.yday;
    true
}

/// Apply one plain `strptime` conversion specifier (also shared by `%E`/`%O` modifiers).
pub(crate) fn strptime_spec(s: &str, rp: &mut u64, st: &mut StrtimeState, code: u8) -> bool {
    match code {
        b'%' => {
            if *rp >= s.len() as u64 || s.as_bytes()[*rp as usize] != b'%' {
                return false;
            }
            *rp += 1;
        }
        b'a' | b'A' => {
            let Some(idx) = strptime_name(
                s,
                rp,
                &WEEKDAYS_LONG.map(Str::from),
                &WEEKDAYS_SHORT.map(Str::from),
            ) else {
                return false;
            };
            st.wday = idx as i64;
            st.have_wday = true;
        }
        b'b' | b'B' | b'h' => {
            let Some(idx) = strptime_name(
                s,
                rp,
                &MONTHS_LONG.map(Str::from),
                &MONTHS_SHORT.map(Str::from),
            ) else {
                return false;
            };
            st.mon = idx as i64;
            st.have_mon = true;
            st.want_xday = true;
        }
        b'c' => {
            if !strptime_recursive(s, rp, "%a %b %e %H:%M:%S %Y", st) {
                return false;
            }
            st.want_xday = true;
        }
        b'C' => {
            let Some(v) = strptime_number(s, rp, 0, 99, 2) else {
                return false;
            };
            st.century = v;
            st.want_xday = true;
        }
        b'd' | b'e' => {
            let Some(v) = strptime_number(s, rp, 1, 31, 2) else {
                return false;
            };
            st.mday = v;
            st.have_mday = true;
            st.want_xday = true;
        }
        b'F' => {
            if !strptime_recursive(s, rp, "%Y-%m-%d", st) {
                return false;
            }
            st.want_xday = true;
        }
        b'x' | b'D' => {
            if !strptime_recursive(s, rp, "%m/%d/%y", st) {
                return false;
            }
            st.want_xday = true;
        }
        b'k' | b'H' => {
            let Some(v) = strptime_number(s, rp, 0, 23, 2) else {
                return false;
            };
            st.hour = v;
            st.have_i = false;
        }
        b'l' | b'I' => {
            let Some(v) = strptime_number(s, rp, 1, 12, 2) else {
                return false;
            };
            st.hour = v % 12;
            st.have_i = true;
        }
        b'j' => {
            let Some(v) = strptime_number(s, rp, 1, 366, 3) else {
                return false;
            };
            st.yday = v - 1;
            st.have_yday = true;
        }
        b'm' => {
            let Some(v) = strptime_number(s, rp, 1, 12, 2) else {
                return false;
            };
            st.mon = v - 1;
            st.have_mon = true;
            st.want_xday = true;
        }
        b'M' => {
            let Some(v) = strptime_number(s, rp, 0, 59, 2) else {
                return false;
            };
            st.minute = v;
        }
        b'n' | b't' => strptime_skip_ws(s, rp),
        b'p' => {
            if let Some(next) = strptime_match_ci(s, *rp, "AM") {
                st.is_pm = false;
                *rp = next;
            } else if let Some(next) = strptime_match_ci(s, *rp, "PM") {
                st.is_pm = true;
                *rp = next;
            } else {
                return false;
            }
        }
        b'r' => return strptime_recursive(s, rp, "%I:%M:%S %p", st),
        b'R' => return strptime_recursive(s, rp, "%H:%M", st),
        b's' => return strptime_parse_epoch(s, rp, st),
        b'S' => {
            let Some(v) = strptime_number(s, rp, 0, 61, 2) else {
                return false;
            };
            st.sec = v;
        }
        b'T' | b'X' => return strptime_recursive(s, rp, "%H:%M:%S", st),
        b'u' => {
            let Some(v) = strptime_number(s, rp, 1, 7, 1) else {
                return false;
            };
            st.wday = v % 7;
            st.have_wday = true;
        }
        b'g' => {
            let Some(_) = strptime_number(s, rp, 0, 99, 2) else {
                return false;
            };
        }
        b'G' => {
            if *rp >= s.len() as u64 || !strptime_digit(s.as_bytes()[*rp as usize]) {
                return false;
            }
            while *rp < s.len() as u64 && strptime_digit(s.as_bytes()[*rp as usize]) {
                *rp += 1;
            }
        }
        b'U' => {
            let Some(v) = strptime_number(s, rp, 0, 53, 2) else {
                return false;
            };
            st.week_no = v;
            st.have_uweek = true;
        }
        b'W' => {
            let Some(v) = strptime_number(s, rp, 0, 53, 2) else {
                return false;
            };
            st.week_no = v;
            st.have_wweek = true;
        }
        b'V' => {
            let Some(_) = strptime_number(s, rp, 0, 53, 2) else {
                return false;
            };
        }
        b'w' => {
            let Some(v) = strptime_number(s, rp, 0, 6, 1) else {
                return false;
            };
            st.wday = v;
            st.have_wday = true;
        }
        b'y' => {
            let Some(v) = strptime_number(s, rp, 0, 99, 2) else {
                return false;
            };
            st.year = if v >= 69 { v } else { v + 100 };
            st.want_century = true;
            st.want_xday = true;
        }
        b'Y' => {
            let Some(v) = strptime_number(s, rp, 0, 9999, 4) else {
                return false;
            };
            st.year = v - 1900;
            st.want_century = false;
            st.want_xday = true;
        }
        b'Z' => {
            strptime_skip_ws(s, rp);
            while *rp < s.len() as u64 && !strptime_space(s.as_bytes()[*rp as usize]) {
                *rp += 1;
            }
        }
        b'z' => return strptime_parse_tz(s, rp),
        _ => return false,
    }
    true
}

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
    while *at < fmt.len() as u64 && strptime_digit(fmt.as_bytes()[*at as usize]) {
        *at += 1;
    }
    if *at > start {
        flags.width = rt::num::parse_u64(&fmt[start as usize..*at as usize]).unwrap_or(u64::MAX);
    }
    flags
}

/// Walk `fmt` against `s` starting at `rp`, returning the position parsing stopped at or `None`
/// on the first mismatch. No finalization happens here.
pub(crate) fn strptime_parse(s: &str, start: u64, fmt: &str, st: &mut StrtimeState) -> Option<u64> {
    let mut rp: u64 = start;
    let mut at: u64 = 0;
    while at < fmt.len() as u64 {
        let f: u8 = fmt.as_bytes()[at as usize];
        if strptime_space(f) {
            strptime_skip_ws(s, &mut rp);
            at += 1;
            continue;
        }
        if f != b'%' {
            if rp >= s.len() as u64 || s.as_bytes()[rp as usize] != f {
                return None;
            }
            rp += 1;
            at += 1;
            continue;
        }
        at += 1;
        let _ = time_flags(fmt, &mut at);
        if at >= fmt.len() as u64 {
            return None;
        }
        let code: u8 = fmt.as_bytes()[at as usize];
        at += 1;
        if code == b'E' {
            if at >= fmt.len() as u64 {
                return None;
            }
            let sub: u8 = fmt.as_bytes()[at as usize];
            at += 1;
            match sub {
                b'c' => {
                    if !strptime_spec(s, &mut rp, st, b'c') {
                        return None;
                    }
                }
                b'C' | b'Y' => {
                    st.decided_raw = true;
                    if !strptime_spec(s, &mut rp, st, sub) {
                        return None;
                    }
                }
                b'y' => {
                    if !st.decided_raw {
                        let Some(_) = strptime_number(s, &mut rp, 0, 9999, 4) else {
                            return None;
                        };
                        st.decided_raw = true;
                    }
                    if !strptime_spec(s, &mut rp, st, b'y') {
                        return None;
                    }
                }
                b'x' => {
                    if !strptime_recursive(s, &mut rp, "%m/%d/%y", st) {
                        return None;
                    }
                }
                b'X' => {
                    if !strptime_recursive(s, &mut rp, "%H:%M:%S", st) {
                        return None;
                    }
                }
                _ => return None,
            }
        } else if code == b'O' {
            if at >= fmt.len() as u64 {
                return None;
            }
            let sub: u8 = fmt.as_bytes()[at as usize];
            at += 1;
            match sub {
                b'b' | b'B' | b'h' | b'd' | b'e' | b'H' | b'I' | b'm' | b'M' | b'S' | b'U'
                | b'W' | b'V' | b'w' => {
                    if !strptime_spec(s, &mut rp, st, sub) {
                        return None;
                    }
                }
                b'y' => {
                    let Some(v) = strptime_number(s, &mut rp, 0, 99, 2) else {
                        return None;
                    };
                    st.year = if v >= 69 { v } else { v + 100 };
                    st.want_xday = true;
                }
                _ => return None,
            }
        } else if !strptime_spec(s, &mut rp, st, code) {
            return None;
        }
    }
    Some(rp)
}

/// The finalization pass glibc runs once, after recursion unwinds: the 12-hour adjustment, the
/// century pair, the `%j`/week derivation of month and day, and the recomputed weekday/year day.
pub(crate) fn strptime_finalize(st: &mut StrtimeState) {
    if st.have_i && st.is_pm {
        st.hour = st.hour + 12;
    }
    if st.century != -1 {
        if st.want_century {
            st.year = st.year % 100 + (st.century - 19) * 100;
        } else {
            st.year = (st.century - 19) * 100;
        }
    }
    if st.want_xday && !st.have_wday {
        if !(st.have_mon && st.have_mday) && st.have_yday {
            let leap: bool = strptime_leap(1900 + st.year);
            let mut t_mon: i64 = 0;
            while t_mon < 12 && strptime_mon_yday(leap, t_mon) <= st.yday {
                t_mon = t_mon + 1;
            }
            if !st.have_mon {
                st.mon = t_mon - 1;
            }
            if !st.have_mday {
                st.mday = st.yday - strptime_mon_yday(leap, t_mon - 1) + 1;
            }
            st.have_mon = true;
            st.have_mday = true;
        }
        if st.have_mon || (st.mon >= 0 && st.mon <= 11) {
            st.wday = strptime_day_of_week(st.year, st.mon, st.mday);
        }
    }
    if st.want_xday && !st.have_yday && (st.have_mon || (st.mon >= 0 && st.mon <= 11)) {
        st.yday = strptime_mon_yday(strptime_leap(1900 + st.year), st.mon) + st.mday - 1;
    }
    if (st.have_uweek || st.have_wweek) && st.have_wday {
        let save_wday: i64 = st.wday;
        let save_mday: i64 = st.mday;
        let save_mon: i64 = st.mon;
        let w_offset: i64 = if st.have_uweek { 0 } else { 1 };
        st.mday = 1;
        st.mon = 0;
        st.wday = strptime_day_of_week(st.year, st.mon, st.mday);
        if st.have_mday {
            st.mday = save_mday;
        }
        if st.have_mon {
            st.mon = save_mon;
        }
        if !st.have_yday {
            st.yday = (7 - (st.wday - w_offset)) % 7
                + (st.week_no - 1) * 7
                + (save_wday - w_offset + 7) % 7;
        }
        if !st.have_mday || !st.have_mon {
            let leap: bool = strptime_leap(1900 + st.year);
            let mut t_mon: i64 = 0;
            while t_mon < 12 && strptime_mon_yday(leap, t_mon) <= st.yday {
                t_mon = t_mon + 1;
            }
            if !st.have_mon {
                st.mon = t_mon - 1;
            }
            if !st.have_mday {
                st.mday = st.yday - strptime_mon_yday(leap, t_mon - 1) + 1;
            }
        }
        st.wday = save_wday;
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
    let mut st = strptime_new();
    let Some(end) = strptime_parse(text, 0, fmt, &mut st) else {
        return Err(runtime(&rt::text(&[
            &"date \"",
            &text,
            &"\" does not match format \"",
            &fmt,
            &"\"",
        ])));
    };
    if end < text.len() as u64 && !strptime_space(text.as_bytes()[end as usize]) {
        return Err(runtime(&rt::text(&[
            &"date \"",
            &text,
            &"\" does not match format \"",
            &fmt,
            &"\"",
        ])));
    }
    strptime_finalize(&mut st);
    let mut items = Vec::new();
    for &n in [
        st.year + 1900,
        st.mon,
        st.mday,
        st.hour,
        st.minute,
        st.sec,
        st.wday,
        st.yday,
    ]
    .iter()
    {
        items.push_grown(number_of(n as f64));
    }
    if end < text.len() as u64 {
        items.push_grown(Value::Str(Str::from(&text[end as usize..text.len()])));
    }
    Ok(list_of(items))
}
