//! Dates: UTC calendar arithmetic, glibc-style `strptime` and `strftime`, and local time.
use crate::eval::{R, fail};
use crate::ops::Op;
use crate::value::Value;

const EPOCH_ERR: &str = "error converting number of seconds since epoch to datetime";
/// Past this many seconds no 32-bit `tm_year` can name the date.
const SECS_LIMIT: i64 = 1 << 56;

pub fn now() -> f64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.map_or(0.0, |d| d.as_nanos() as f64 / 1e9)
}

/// Days since 1970-01-01 of a proleptic Gregorian date, with the day free to overflow.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468 + d - 1
}

/// The year, month, and day that `z` days since 1970-01-01 fall on, for any `z`.
pub fn civil(z: i64) -> (i64, i64, i64) {
    let day = z.rem_euclid(146_097) + 719_468;
    let era = z.div_euclid(146_097) + day / 146_097;
    let doe = day % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, doy - (153 * mp + 2) / 5 + 1)
}

#[derive(Clone, Copy)]
struct Tm {
    y: i64,
    /// 0-based.
    mo: i64,
    d: i64,
    hh: i64,
    mm: i64,
    ss: i64,
    wday: i64,
    yday: i64,
}

fn year_fits(y: i64) -> bool {
    i32::try_from(y - 1900).is_ok()
}

fn tm_of(secs: i64) -> Option<Tm> {
    if secs.abs() > SECS_LIMIT {
        return None;
    }
    let (day, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil(day);
    year_fits(y).then(|| Tm {
        y,
        mo: m - 1,
        d,
        hh: rem / 3600,
        mm: rem % 3600 / 60,
        ss: rem % 60,
        wday: (day + 4).rem_euclid(7),
        yday: day - days(y, 1, 1),
    })
}

fn epoch(t: &Tm) -> i64 {
    let months = t.y * 12 + t.mo;
    let first = days(months.div_euclid(12), months.rem_euclid(12) + 1, 1);
    (first + t.d - 1) * 86_400 + t.hh * 3600 + t.mm * 60 + t.ss
}

// ---- time zones

/// Seconds east of UTC in effect at `secs`, daylight saving included.
fn local_offset(secs: i64) -> Option<i64> {
    // Blood converts through nanoseconds in 64 bits, so its table ends in 1677 and 2262.
    if secs.abs() > 9_223_372_036 {
        return None;
    }
    let t = secs as libc::time_t;
    // SAFETY: an all-zero `tm` is valid, and both pointers outlive the call. The process has one
    // thread that reads the environment.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&raw const t, &raw mut tm).is_null() {
            return None;
        }
        tm
    };
    Some(i64::from(tm.tm_gmtoff as i32))
}

/// jq rebuilds a `tm` without daylight saving, so `%Z` and `%s` use the zone's standard time.
fn standard_offset(t: &Tm) -> i64 {
    let at = |m| local_offset(days(t.y, m, 16) * 86_400);
    let winter = at(1).unwrap_or(0);
    winter.min(at(7).unwrap_or(winter))
}

/// The name of the last non-DST type with this offset in a TZif file.
fn abbreviation(d: &[u8], offset: i64) -> Option<String> {
    let u32_at = |i: usize| Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?));
    if d.get(..4)? != b"TZif" {
        return None;
    }
    let count = |i| Some(u32_at(i)? as usize);
    let (times, types, chars) = (count(32)?, count(36)?, count(40)?);
    if types > 256 {
        return None;
    }
    let info = 44 + 5 * times;
    let names = info + 6 * types;
    let table = d.get(names..names + chars)?;
    (0..types).rev().find_map(|i| {
        let p = info + 6 * i;
        if d[p + 4] != 0 || i64::from(u32_at(p)?.cast_signed()) != offset {
            return None;
        }
        let rest = table.get(usize::from(d[p + 5])..)?;
        let n = memchr::memchr(0, rest).filter(|n| *n > 0)?;
        Some(String::from_utf8_lossy(&rest[..n]).into_owned())
    })
}

fn zone_name(offset: i64) -> String {
    let spec = std::env::var("TZ").unwrap_or_else(|_| "/etc/localtime".into());
    named_zone(&spec, offset)
}

/// The name that the zone `spec` of `TZ` gives an offset.
pub fn named_zone(spec: &str, offset: i64) -> String {
    if spec.is_empty() || spec == "UTC" {
        return "UTC".into();
    }
    let tz = spec.strip_prefix(':').unwrap_or(spec);
    let path = if tz.starts_with('/') {
        tz.into()
    } else {
        format!("/usr/share/zoneinfo/{tz}")
    };
    let table = std::fs::metadata(&path)
        .ok()
        .filter(|m| m.is_file() && m.len() <= 1 << 20)
        .and_then(|_| std::fs::read(&path).ok());
    table
        .and_then(|d| abbreviation(&d, offset))
        .unwrap_or_else(|| {
            // A POSIX rule such as `EST5EDT` starts with its standard name.
            let n = tz.bytes().take_while(u8::is_ascii_alphabetic).count();
            if n >= 3 && tz.as_bytes().get(n) != Some(&b'/') {
                tz[..n].into()
            } else {
                "UTC".into()
            }
        })
}

fn calendar(secs: f64, local: bool) -> R<Tm> {
    let s = secs as i64;
    let limit = 9_223_372_036_854_775_808.0;
    if secs.is_nan() || !(-limit..limit).contains(&secs) || s.abs() > SECS_LIMIT {
        return fail(EPOCH_ERR);
    }
    let off = if local {
        local_offset(s).unwrap_or(0)
    } else {
        0
    };
    tm_of(s + off).map_or_else(|| fail(EPOCH_ERR), Ok)
}

// ---- builtins

pub fn broken_down(op: Op, v: &Value) -> R<Value> {
    let Some(x) = v.as_f64() else {
        return fail(format!("{}() requires numeric inputs", op.name()));
    };
    let t = calendar(x, op == Op::Localtime)?;
    let i = Value::Int;
    Ok(Value::arr(vec![
        i(t.y),
        i(t.mo),
        i(t.d),
        i(t.hh),
        i(t.mm),
        Value::Num(t.ss as f64 + (x - x.floor())),
        i(t.wday),
        i(t.yday),
    ]))
}

/// Eight numbers as a `tm`; `None` when `v` has another shape.
fn from_array(v: &Value) -> R<Option<Tm>> {
    let Value::Arr(a) = v else { return Ok(None) };
    if a.len() < 8 {
        return Ok(None);
    }
    let mut n = [0i64; 8];
    for (slot, x) in n.iter_mut().zip(a.iter()) {
        let Some(f) = x.as_f64() else {
            return Ok(None);
        };
        let i = f as i64;
        if f.is_nan() || i32::try_from(i).is_err() {
            return fail(EPOCH_ERR);
        }
        *slot = i;
    }
    if !year_fits(n[0]) {
        return fail(EPOCH_ERR);
    }
    let [y, mo, d, hh, mm, ss, wday, yday] = n;
    Ok(Some(Tm {
        y,
        mo,
        d,
        hh,
        mm,
        ss,
        wday,
        yday,
    }))
}

pub fn mktime(v: &Value) -> R<Value> {
    if !matches!(v, Value::Arr(_)) {
        return fail("mktime requires array inputs");
    }
    let Some(t) = from_array(v)? else {
        return fail("mktime requires parsed datetime inputs");
    };
    let s = epoch(&t);
    // -1 is also `timegm`'s failure value.
    if s == -1 || tm_of(s).is_none() {
        return fail("invalid gmtime representation");
    }
    Ok(Value::Num(s as f64))
}

fn noun(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Str(_) => "a string",
        Value::Arr(_) => "an array",
        Value::Obj(_) => "an object",
        _ => "a number",
    }
}

const ISO: &str = "%Y-%m-%dT%H:%M:%SZ";

fn parse_iso(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 20 {
        return None;
    }
    let shape = b"0000-00-00T00:00:00Z";
    let fits = |(c, p): (&u8, &u8)| {
        if *p == b'0' {
            c.is_ascii_digit()
        } else {
            c == p
        }
    };
    if !b.iter().zip(shape).all(fits) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| b[r].iter().fold(0, |a, c| a * 10 + i64::from(c - b'0'));
    let (y, m, d) = (n(0..4), n(5..7), n(8..10));
    let (hh, mm, ss) = (n(11..13), n(14..16), n(17..19));
    let ok = (1..=12).contains(&m) && (1..=31).contains(&d) && hh < 24 && mm < 60 && ss < 61;
    ok.then(|| days(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss)
}

pub fn from_iso(v: &Value) -> R<Value> {
    let Value::Str(s) = v else {
        return fail(format!("{} is not a date string", noun(v)));
    };
    match parse_iso(s) {
        Some(n) => Ok(Value::Int(n)),
        None => fail(format!("date \"{s}\" does not match \"{ISO}\"")),
    }
}

pub fn to_iso(v: &Value) -> R<Value> {
    let Some(x) = v.as_f64() else {
        return fail(format!("{} is not a number of seconds", noun(v)));
    };
    if !(-62_135_596_800.0..=253_402_300_799.0).contains(&x) {
        return fail("the date's seconds are out of range");
    }
    let t = calendar(x, false)?;
    let (y, m, d) = (t.y, t.mo + 1, t.d);
    let (hh, mm, ss) = (t.hh, t.mm, t.ss);
    Ok(Value::from(format!(
        "{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z"
    )))
}

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

// ---- strptime

/// C `struct tm` with glibc's bookkeeping. `wday` and `yday` start at jq's sentinels.
struct Scan<'a> {
    s: &'a [u8],
    i: usize,
    year: i64,
    mon: i64,
    mday: i64,
    hour: i64,
    min: i64,
    sec: i64,
    wday: i64,
    yday: i64,
    twelve: bool,
    pm: bool,
    have_wday: bool,
    have_yday: bool,
    have_mon: bool,
    have_mday: bool,
    want_xday: bool,
    want_century: bool,
    era_seen: bool,
    century: Option<i64>,
    /// `%U` (offset 0) or `%W` (offset 1) with its week number.
    week: Option<(i64, i64)>,
}

fn c_space(c: u8) -> bool {
    c == b' ' || (9..=13).contains(&c)
}

fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

/// Days before a month; month 12 is the whole year.
fn month_start(leap: bool, m: i64) -> i64 {
    const T: [i64; 13] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365];
    let base = usize::try_from(m).ok().and_then(|m| T.get(m));
    base.map_or(0, |d| d + i64::from(leap && m > 1))
}

fn day_of_week(year: i64, mon: i64, mday: i64) -> i64 {
    let y = 1900 + year - i64::from(mon < 2);
    let q4 = y / 4;
    let q25 = q4 / 25;
    let raw = -473 + 365 * (year - 70) + q4 - q25 + i64::from(q4 % 25 < 0) + q25 / 4;
    (raw + month_start(false, mon) + mday - 1).rem_euclid(7)
}

/// Skips the flags and width that `strptime` ignores and `strftime` obeys.
fn flags(f: &[u8], at: &mut usize) -> Flags {
    let mut out = Flags::default();
    while let Some(c) = f.get(*at) {
        match c {
            b'-' | b'_' | b'0' => out.pad = *c,
            b'^' => out.upper = true,
            b'#' => out.swap = true,
            _ => break,
        }
        *at += 1;
    }
    while let Some(c) = f.get(*at).filter(|c| c.is_ascii_digit()) {
        out.width = out
            .width
            .saturating_mul(10)
            .saturating_add(usize::from(c - b'0'));
        *at += 1;
    }
    out
}

impl Scan<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c_space(*c)) {
            self.i += 1;
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.i;
        while self.s.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        self.i - start
    }

    fn num(&mut self, from: i64, to: i64, width: usize) -> Option<i64> {
        let mut i = self.i;
        while self.s.get(i).is_some_and(|c| c_space(*c)) {
            i += 1;
        }
        let (start, mut v) = (i, 0);
        while let Some(c) = self.s.get(i).filter(|c| c.is_ascii_digit()) {
            if i - start == width || (i > start && v * 10 > to) {
                break;
            }
            v = v * 10 + i64::from(c - b'0');
            i += 1;
        }
        if i == start || v < from || v > to {
            return None;
        }
        self.i = i;
        Some(v)
    }

    fn text(&mut self, t: &str) -> bool {
        let got = self.s.get(self.i..self.i + t.len());
        let hit = got.is_some_and(|g| g.eq_ignore_ascii_case(t.as_bytes()));
        self.i += if hit { t.len() } else { 0 };
        hit
    }

    fn name(&mut self, names: &[&str]) -> Option<i64> {
        let i = names.iter().position(|n| {
            let short = &n[..3];
            self.text(n) || self.text(short)
        })?;
        Some(i as i64)
    }

    fn two_digit_year(&mut self) -> Option<()> {
        let v = self.num(0, 99, 2)?;
        self.year = if v >= 69 { v } else { v + 100 };
        self.want_xday = true;
        Some(())
    }

    fn zone(&mut self) -> Option<()> {
        self.ws();
        let sign = *self.s.get(self.i)?;
        self.i += 1;
        if sign == b'Z' {
            return Some(());
        }
        if sign != b'+' && sign != b'-' {
            return None;
        }
        let (mut v, mut n) = (0, 0);
        while let Some(c) = self.s.get(self.i).filter(|c| n < 4 && c.is_ascii_digit()) {
            v = v * 10 + i64::from(c - b'0');
            n += 1;
            self.i += 1;
            let colon = self.s.get(self.i) == Some(&b':') && n == 2;
            if colon && self.s.get(self.i + 1).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
        }
        (n == 2 || (n == 4 && v % 100 < 60)).then_some(())
    }

    fn since_epoch(&mut self) -> Option<()> {
        let start = self.i;
        if self.digits() == 0 {
            return None;
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).ok()?;
        let t = tm_of(text.parse().ok()?)?;
        (self.year, self.mon, self.mday) = (t.y - 1900, t.mo, t.d);
        (self.hour, self.min, self.sec) = (t.hh, t.mm, t.ss);
        (self.wday, self.yday) = (t.wday, t.yday);
        Some(())
    }

    fn spec(&mut self, c: u8) -> Option<()> {
        match c {
            b'%' => return self.text("%").then_some(()),
            b'a' | b'A' => {
                self.wday = self.name(&DAYS)?;
                self.have_wday = true;
            }
            b'b' | b'B' | b'h' => {
                self.mon = self.name(&MONTHS)?;
                (self.have_mon, self.want_xday) = (true, true);
            }
            b'c' => {
                self.run(b"%a %b %e %H:%M:%S %Y")?;
                self.want_xday = true;
            }
            b'C' => {
                self.century = Some(self.num(0, 99, 2)?);
                self.want_xday = true;
            }
            b'd' | b'e' => {
                self.mday = self.num(1, 31, 2)?;
                (self.have_mday, self.want_xday) = (true, true);
            }
            b'F' => {
                self.run(b"%Y-%m-%d")?;
                self.want_xday = true;
            }
            b'x' | b'D' => {
                self.run(b"%m/%d/%y")?;
                self.want_xday = true;
            }
            b'k' | b'H' => {
                self.hour = self.num(0, 23, 2)?;
                self.twelve = false;
            }
            b'l' | b'I' => {
                self.hour = self.num(1, 12, 2)? % 12;
                self.twelve = true;
            }
            b'j' => {
                self.yday = self.num(1, 366, 3)? - 1;
                self.have_yday = true;
            }
            b'm' => {
                self.mon = self.num(1, 12, 2)? - 1;
                (self.have_mon, self.want_xday) = (true, true);
            }
            b'M' => self.min = self.num(0, 59, 2)?,
            b'n' | b't' => self.ws(),
            b'p' => {
                self.pm = !self.text("AM");
                if self.pm && !self.text("PM") {
                    return None;
                }
            }
            b'r' => return self.run(b"%I:%M:%S %p"),
            b'R' => return self.run(b"%H:%M"),
            b's' => return self.since_epoch(),
            b'S' => self.sec = self.num(0, 61, 2)?,
            b'T' | b'X' => return self.run(b"%H:%M:%S"),
            b'u' => {
                self.wday = self.num(1, 7, 1)? % 7;
                self.have_wday = true;
            }
            b'g' => {
                self.num(0, 99, 2)?;
            }
            b'G' => return (self.digits() > 0).then_some(()),
            b'U' => self.week = Some((0, self.num(0, 53, 2)?)),
            b'W' => {
                let n = self.num(0, 53, 2)?;
                // `%U` wins when both are given.
                let first = self.week.is_none_or(|w| w.0 == 1);
                self.week = Some((i64::from(first), n));
            }
            b'V' => {
                self.num(0, 53, 2)?;
            }
            b'w' => {
                self.wday = self.num(0, 6, 1)?;
                self.have_wday = true;
            }
            b'y' => {
                self.two_digit_year()?;
                self.want_century = true;
            }
            b'Y' => {
                self.year = self.num(0, 9999, 4)? - 1900;
                (self.want_century, self.want_xday) = (false, true);
            }
            b'Z' => {
                self.ws();
                while self.s.get(self.i).is_some_and(|c| !c_space(*c)) {
                    self.i += 1;
                }
            }
            b'z' => return self.zone(),
            _ => return None,
        }
        Some(())
    }

    fn run(&mut self, f: &[u8]) -> Option<()> {
        let mut at = 0;
        while let Some(&c) = f.get(at) {
            at += 1;
            if c_space(c) {
                self.ws();
                continue;
            }
            if c != b'%' {
                if self.s.get(self.i) != Some(&c) {
                    return None;
                }
                self.i += 1;
                continue;
            }
            flags(f, &mut at);
            let code = *f.get(at)?;
            at += 1;
            if code != b'E' && code != b'O' {
                self.spec(code)?;
                continue;
            }
            let sub = *f.get(at)?;
            at += 1;
            match (code, sub) {
                (b'E', b'c' | b'x' | b'X') => self.spec(sub)?,
                (b'E', b'C' | b'Y') => {
                    self.era_seen = true;
                    self.spec(sub)?;
                }
                (b'E', b'y') => {
                    if !self.era_seen {
                        self.num(0, 9999, 4)?;
                        self.era_seen = true;
                    }
                    self.spec(b'y')?;
                }
                (b'O', b'y') => self.two_digit_year()?,
                (b'O', c) if b"bBhdeHImMSUWVw".contains(&c) => self.spec(c)?,
                _ => return None,
            }
        }
        Some(())
    }

    fn date_from_yday(&mut self) {
        let leap = leap(1900 + self.year);
        let mut m = 0;
        while m < 12 && month_start(leap, m) <= self.yday {
            m += 1;
        }
        if !self.have_mon {
            self.mon = m - 1;
        }
        if !self.have_mday {
            self.mday = self.yday - month_start(leap, m - 1) + 1;
        }
    }

    /// glibc's one pass after parsing: the 12-hour clock, the century, and derived fields.
    fn finish(&mut self) {
        if self.twelve && self.pm {
            self.hour += 12;
        }
        if let Some(c) = self.century {
            let y = if self.want_century {
                self.year % 100
            } else {
                0
            };
            self.year = y + (c - 19) * 100;
        }
        if self.want_xday && !self.have_wday {
            if !(self.have_mon && self.have_mday) && self.have_yday {
                self.date_from_yday();
                (self.have_mon, self.have_mday) = (true, true);
            }
            self.wday = day_of_week(self.year, self.mon, self.mday);
        }
        if self.want_xday && !self.have_yday {
            self.yday = month_start(leap(1900 + self.year), self.mon) + self.mday - 1;
        }
        if let Some((off, n)) = self.week.filter(|_| self.have_wday) {
            let first = day_of_week(self.year, 0, 1);
            if !self.have_yday {
                self.yday = (7 - (first - off)) % 7 + (n - 1) * 7 + (self.wday - off + 7) % 7;
            }
            if !self.have_mday || !self.have_mon {
                let (mon, mday) = (self.mon, self.mday);
                self.date_from_yday();
                if self.have_mon {
                    self.mon = mon;
                }
                if self.have_mday {
                    self.mday = mday;
                }
            }
        }
    }
}

pub fn strptime(v: &Value, f: &Value) -> R<Value> {
    let (Value::Str(s), Value::Str(f)) = (v, f) else {
        return fail("strptime/1 requires string inputs and arguments");
    };
    let mut p = Scan {
        s: s.as_bytes(),
        i: 0,
        year: 0,
        mon: 0,
        mday: 0,
        hour: 0,
        min: 0,
        sec: 0,
        wday: 8,
        yday: 367,
        twelve: false,
        pm: false,
        have_wday: false,
        have_yday: false,
        have_mon: false,
        have_mday: false,
        want_xday: false,
        want_century: false,
        era_seen: false,
        century: None,
        week: None,
    };
    let ok = p.run(f.as_bytes()).is_some();
    let rest = &s.as_bytes()[p.i..];
    if !ok || rest.first().is_some_and(|c| !c_space(*c)) {
        return fail(format!("date \"{s}\" does not match format \"{f}\""));
    }
    p.finish();
    let fields = [
        p.year + 1900,
        p.mon,
        p.mday,
        p.hour,
        p.min,
        p.sec,
        p.wday,
        p.yday,
    ];
    let mut out: Vec<Value> = fields.iter().map(|n| Value::Num(*n as f64)).collect();
    if !rest.is_empty() {
        out.push(Value::from(&s[p.i..]));
    }
    Ok(Value::arr(out))
}

// ---- strftime

#[derive(Default, Clone, Copy)]
struct Flags {
    /// `-`, `_`, `0`, or 0 when unset.
    pad: u8,
    upper: bool,
    swap: bool,
    width: usize,
}

fn put_number(out: &mut String, f: Flags, v: i64, digits: usize) {
    let width = if f.pad == b'-' {
        f.width
    } else {
        f.width.max(digits)
    };
    if matches!(f.pad, b'_' | b'-') {
        out.push_str(&format!("{v:>width$}"));
    } else {
        out.push_str(&format!("{v:0width$}"));
    }
}

fn pad_text(out: &mut String, f: Flags, t: &str, width: usize) {
    let n = width.saturating_sub(t.chars().count());
    let fill = if f.pad == b'0' { "0" } else { " " };
    out.push_str(&fill.repeat(n));
    out.push_str(t);
}

fn put_text(out: &mut String, f: Flags, code: u8, t: &str) {
    // glibc measures zone names in bytes.
    let width = if code == b'Z' {
        f.width.saturating_sub(t.len() - t.chars().count())
    } else {
        f.width
    };
    let t = if code == b'P' || (f.swap && matches!(code, b'p' | b'Z')) {
        t.to_ascii_lowercase()
    } else if f.upper || (f.swap && b"AaBbh".contains(&code)) {
        t.to_ascii_uppercase()
    } else {
        t.into()
    };
    pad_text(out, f, &t, width);
}

fn iso_week(t: &Tm) -> (i64, i64) {
    // The week's Thursday decides its year.
    let thursday = days(t.y, 1, 1) + t.yday + 3 - (t.wday + 6) % 7;
    let y = civil(thursday).0;
    (y, (thursday - days(y, 1, 1)) / 7 + 1)
}

fn field(out: &mut String, t: &Tm, code: u8, f: Flags, literal: &str) {
    let hour12 = if t.hh % 12 == 0 { 12 } else { t.hh % 12 };
    let two = |y: i64| y.rem_euclid(100);
    let (v, digits) = match code {
        b'Y' => (t.y, 1),
        b'C' => (t.y.div_euclid(100), 1),
        b'y' => (two(t.y), 2),
        b'm' => (t.mo + 1, 2),
        b'd' | b'e' => (t.d, 2),
        b'H' | b'k' => (t.hh, 2),
        b'I' | b'l' => (hour12, 2),
        b'M' => (t.mm, 2),
        b'S' => (t.ss, 2),
        b'j' => (t.yday + 1, 3),
        b'u' => (if t.wday == 0 { 7 } else { t.wday }, 1),
        b'w' => (t.wday, 1),
        b'U' => ((t.yday + 7 - t.wday) / 7, 2),
        b'W' => ((t.yday + 7 - (t.wday + 6) % 7) / 7, 2),
        b'G' => (iso_week(t).0, 1),
        b'g' => (two(iso_week(t).0), 2),
        b'V' => (iso_week(t).1, 2),
        b'z' => {
            // glibc pads the sign and the offset separately.
            pad_text(out, f, "+", f.width);
            (0, 4)
        }
        _ => {
            let name = |names: &[&str], i: i64, short: bool| {
                let n = usize::try_from(i).ok().and_then(|i| names.get(i));
                n.map_or("?", |n| if short { &n[..3] } else { n })
                    .to_string()
            };
            let text = match code {
                b'A' => name(&DAYS, t.wday, false),
                b'a' => name(&DAYS, t.wday, true),
                b'B' => name(&MONTHS, t.mo, false),
                b'b' | b'h' => name(&MONTHS, t.mo, true),
                b'p' | b'P' => if t.hh < 12 { "AM" } else { "PM" }.into(),
                b's' => (epoch(t) - standard_offset(t)).to_string(),
                b'Z' => zone_name(standard_offset(t)),
                b'F' => render(t, "%Y-%m-%d"),
                b'T' | b'X' => render(t, "%H:%M:%S"),
                b'R' => render(t, "%H:%M"),
                b'D' | b'x' => render(t, "%m/%d/%y"),
                b'c' => render(t, "%a %b %e %T %Y"),
                b'r' => render(t, "%I:%M:%S %p"),
                b'n' => "\n".into(),
                b't' => "\t".into(),
                b'%' => "%".into(),
                _ => literal.into(),
            };
            return put_text(out, f, code, &text);
        }
    };
    put_number(out, f, v, digits);
}

/// Which directives take `%E` or `%O` in the C locale.
fn modifies(m: u8, code: u8) -> bool {
    match code {
        b'c' | b'x' | b'X' | b'Y' => m == b'E',
        c if b"%ntpPrRTsuzZCy".contains(&c) => true,
        c => m == b'O' && b"bBhdegGHIjklmMSUVwW".contains(&c),
    }
}

/// jq's buffer holds the format's length plus 99 bytes; an overflow yields nothing.
fn render(t: &Tm, f: &str) -> String {
    let b = f.as_bytes();
    let limit = b.len() + 99;
    let mut out = String::new();
    let mut at = 0;
    while at < b.len() {
        let Some(n) = memchr::memchr(b'%', &b[at..]) else {
            out.push_str(&f[at..]);
            break;
        };
        let start = at + n;
        out.push_str(&f[at..start]);
        at = start + 1;
        let mut fl = flags(b, &mut at);
        if out.len() > limit || fl.width > limit - out.len() {
            return String::new();
        }
        let take = |at: &mut usize| {
            let c = b[*at];
            *at += f[*at..].chars().next().map_or(1, char::len_utf8);
            c
        };
        if at == b.len() {
            pad_text(&mut out, fl, &f[start..], fl.width);
            break;
        }
        let mut code = take(&mut at);
        if matches!(code, b'E' | b'O') && at < b.len() {
            let sub = take(&mut at);
            if modifies(code, sub) {
                code = sub;
            } else if fl.swap && matches!(sub, b'b' | b'h') {
                fl.upper = true;
            }
        }
        if fl.pad == 0 && matches!(code, b'e' | b'k' | b'l') {
            fl.pad = b'_';
        }
        field(&mut out, t, code, fl, &f[start..at]);
    }
    if out.len() > limit {
        String::new()
    } else {
        out
    }
}

pub fn strftime(op: Op, v: &Value, f: &Value) -> R<Value> {
    let name = op.name();
    let Value::Str(f) = f else {
        return fail(format!("{name}/1 requires a string format"));
    };
    let t = match v.as_f64() {
        Some(x) => calendar(x, op == Op::Strflocaltime)?,
        None => match from_array(v)? {
            Some(t) => t,
            None => return fail(format!("{name}/1 requires parsed datetime inputs")),
        },
    };
    let out = render(&t, crate::json::before_nul(f));
    if out.is_empty() {
        return fail(format!("{name}/1: unknown system failure"));
    }
    Ok(Value::from(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_round_trip() {
        for z in (-1_000_000..1_000_000).step_by(97) {
            let (y, m, d) = civil(z);
            assert_eq!(days(y, m, d), z);
        }
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(-719_162), (1, 1, 1));
    }
}
