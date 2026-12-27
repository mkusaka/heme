//! The metadata filters: `-S`, `--changed-*` and `-o`.
use crate::sys::zone_offset;
use heme_walk::Stat;
use std::process::{Command, Stdio};

/// One `-S` constraint, inclusive on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeRange {
    pub(crate) min: u64,
    pub(crate) max: u64,
}

impl SizeRange {
    pub fn contains(self, len: u64) -> bool {
        (self.min..=self.max).contains(&len)
    }

    /// Parses `[+|-]N` followed by a mandatory unit.
    pub fn parse(spec: &str) -> Option<SizeRange> {
        let (sign, rest) = match spec.as_bytes().first()? {
            s @ (b'+' | b'-') => (Some(*s), &spec[1..]),
            _ => (None, spec),
        };
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let value: u64 = rest[..digits].parse().ok()?;
        let unit = rest[digits..].to_ascii_lowercase();
        let mult = if unit == "b" {
            1
        } else {
            let short = unit.strip_suffix('b').unwrap_or(&unit);
            let (short, step) = match short.strip_suffix('i') {
                Some(s) => (s, 1024u64),
                None => (short, 1000),
            };
            step.pow(match short {
                "k" => 1,
                "m" => 2,
                "g" => 3,
                "t" => 4,
                _ => return None,
            })
        };
        let size = value.checked_mul(mult)?;
        Some(SizeRange {
            min: if sign == Some(b'-') { 0 } else { size },
            max: if sign == Some(b'+') { u64::MAX } else { size },
        })
    }
}

const DAY: i64 = 86_400;
const NS: i64 = 1_000_000_000;

/// Days from 1970-01-01 to a proleptic Gregorian date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn year_month_day(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, doy - (153 * mp + 2) / 5 + 1)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The offset in force at a local civil time. Around a transition `later` picks the second
/// reading of a repeated hour; a skipped hour takes the offset from before the jump.
fn civil_offset(local: i64, later: bool) -> i64 {
    let (before, after) = (zone_offset(local - DAY), zone_offset(local + DAY));
    let order = if later {
        [after, before]
    } else {
        [before, after]
    };
    order
        .into_iter()
        .find(|o| zone_offset(local - o) == *o)
        .unwrap_or(before)
}

fn to_ns(secs: i64, nano: i64) -> Option<i64> {
    i64::try_from(i128::from(secs) * i128::from(NS) + i128::from(nano)).ok()
}

fn saturate(secs: i64, nano: i64) -> i64 {
    to_ns(secs, nano).unwrap_or(if secs < 0 { i64::MIN } else { i64::MAX })
}

fn looks_like_date(s: &[u8]) -> bool {
    s.len() == 8 && s.iter().all(u8::is_ascii_digit)
        || s.len() >= 10 && s[4] == b'-' && s[7] == b'-'
}

/// A date or time, local unless it names a zone.
pub(crate) fn parse_date(s: &[u8]) -> Option<i64> {
    let num = |at: usize, n: usize| -> Option<i64> {
        let d = s.get(at..at + n)?;
        let all = !d.is_empty() && d.iter().all(u8::is_ascii_digit);
        all.then(|| d.iter().fold(0, |v, b| v * 10 + i64::from(b - b'0')))
    };
    let compact = s.len() == 8;
    let (m_at, d_at) = if compact { (4, 6) } else { (5, 8) };
    let (y, mo, d) = (num(0, 4)?, num(m_at, 2)?, num(d_at, 2)?);
    let mut at = if compact { 8 } else { 10 };
    let (mut tod, mut nano, mut zone) = (0, 0, None);
    if at < s.len() {
        if !matches!(s[at], b' ' | b'T' | b't') || s.get(at + 3) != Some(&b':') {
            return None;
        }
        let (h, mi) = (num(at + 1, 2)?, num(at + 4, 2)?);
        at += 6;
        let mut sec = 0;
        if s.get(at) == Some(&b':') {
            sec = num(at + 1, 2)?;
            at += 3;
            if s.get(at) == Some(&b'.') {
                let n = s[at + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count();
                if n > 9 {
                    return None;
                }
                nano = num(at + 1, n)? * 10i64.pow(9 - n as u32);
                at += 1 + n;
            }
        }
        if h > 23 || mi > 59 || sec > 59 {
            return None;
        }
        tod = h * 3600 + mi * 60 + sec;
    }
    match s.get(at) {
        None => {}
        Some(b'Z' | b'z') => (zone, at) = (Some(0), at + 1),
        Some(sign @ (b'+' | b'-')) => {
            let colon = usize::from(s.get(at + 3) == Some(&b':'));
            let (h, m) = (num(at + 1, 2)?, num(at + 3 + colon, 2)?);
            if h > 23 || m > 59 {
                return None;
            }
            let secs = h * 3600 + m * 60;
            zone = Some(if *sign == b'-' { -secs } else { secs });
            at += 5 + colon;
        }
        Some(_) => return None,
    }
    if at != s.len() || !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) {
        return None;
    }
    let local = days_from_civil(y, mo, d) * DAY + tod;
    let off = zone.unwrap_or_else(|| civil_offset(local, true));
    to_ns(local - off, nano)
}

/// A duration with its calendar parts kept apart, so `1mo` moves one calendar month.
#[derive(Default)]
pub(crate) struct Span {
    pub(crate) years: i64,
    pub(crate) months: i64,
    pub(crate) days: i64,
    pub(crate) nanos: i64,
}

pub(crate) fn parse_span(s: &[u8]) -> Option<Span> {
    let (mut span, mut at, mut terms, mut fraction_seen) = (Span::default(), 0, 0, false);
    let run = |at: usize, f: fn(&u8) -> bool| s[at..].iter().take_while(|b| f(b)).count();
    let number = |d: &[u8]| std::str::from_utf8(d).ok()?.parse::<i64>().ok();
    loop {
        at += run(at, |b| *b == b' ');
        if at == s.len() {
            break;
        }
        // Only the last term may carry a fraction.
        if fraction_seen {
            return None;
        }
        let n = run(at, u8::is_ascii_digit);
        let value = number(&s[at..at + n])?;
        at += n;
        let mut fraction = None;
        if s.get(at) == Some(&b'.') {
            let n = run(at + 1, u8::is_ascii_digit);
            if n == 0 || n > 9 {
                return None;
            }
            fraction = Some((number(&s[at + 1..at + 1 + n])?, 10i64.pow(n as u32)));
            at += 1 + n;
        }
        at += run(at, |b| *b == b' ');
        let n = run(at, u8::is_ascii_alphabetic);
        let unit = &s[at..at + n];
        at += n;
        terms += 1;
        let (slot, scale) = match unit {
            b"ns" => (&mut span.nanos, 1),
            b"us" => (&mut span.nanos, 1_000),
            b"ms" => (&mut span.nanos, 1_000_000),
            b"s" | b"sec" | b"secs" | b"second" | b"seconds" => (&mut span.nanos, NS),
            b"m" | b"min" | b"mins" | b"minute" | b"minutes" => (&mut span.nanos, 60 * NS),
            b"h" | b"hr" | b"hrs" | b"hour" | b"hours" => (&mut span.nanos, 3600 * NS),
            b"d" | b"day" | b"days" => (&mut span.days, 1),
            b"w" | b"wk" | b"wks" | b"week" | b"weeks" => (&mut span.days, 7),
            b"mo" | b"mos" | b"month" | b"months" => (&mut span.months, 1),
            b"y" | b"yr" | b"yrs" | b"year" | b"years" => (&mut span.years, 1),
            _ => return None,
        };
        let mut add = value.checked_mul(scale)?;
        if let Some((frac, denom)) = fraction {
            // Calendar units (scales 1 and 7) never divide, so `1.5d` is refused here too.
            if scale % denom != 0 {
                return None;
            }
            add = add.checked_add(frac.checked_mul(scale / denom)?)?;
            fraction_seen = true;
        }
        *slot = slot.checked_add(add)?;
    }
    (terms > 0).then_some(span)
}

/// `now` moved back by `span`: calendar units on the local calendar, the rest exactly.
pub(crate) fn before_now(span: &Span, now: i64) -> Option<i64> {
    let months = span.years.checked_mul(12)?.checked_add(span.months)?;
    if months == 0 && span.days == 0 {
        return Some(now.saturating_sub(span.nanos));
    }
    let (utc, nano) = (now.div_euclid(NS), now.rem_euclid(NS));
    let local = utc + zone_offset(utc);
    let (y, m, d) = year_month_day(local.div_euclid(DAY));
    let total = (y * 12 + m - 1).checked_sub(months)?;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let named = |y: i64| (-9999..=9999).contains(&y);
    if !named(y) {
        return None;
    }
    let days = days_from_civil(y, m, d.min(days_in_month(y, m))).checked_sub(span.days)?;
    if days.unsigned_abs() > 10_000_000 || !named(year_month_day(days).0) {
        return None;
    }
    let local = days * DAY + local.rem_euclid(DAY);
    let utc = local - civil_offset(local, false);
    let nano = nano - span.nanos.rem_euclid(NS);
    let secs = utc
        .saturating_sub(span.nanos.div_euclid(NS))
        .saturating_add(nano.div_euclid(NS));
    Some(saturate(secs, nano.rem_euclid(NS)))
}

/// The instant a `--changed-*` value names, in nanoseconds since the epoch.
pub(crate) fn cutoff(text: &str, now: i64) -> Option<i64> {
    let s = text.trim_ascii().as_bytes();
    if let [b'@', rest @ ..] = s {
        let rest = rest.strip_prefix(b"+").unwrap_or(rest);
        if rest.is_empty() || !rest.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let secs: i64 = std::str::from_utf8(rest).ok()?.parse().ok()?;
        return Some(saturate(secs, 0));
    }
    if looks_like_date(s) {
        return parse_date(s);
    }
    before_now(&parse_span(s)?, now)
}

#[derive(Clone, Copy)]
enum Check {
    Is(u32),
    IsNot(u32),
}

impl Check {
    fn accepts(self, id: u32) -> bool {
        match self {
            Check::Is(v) => v == id,
            Check::IsNot(v) => v != id,
        }
    }
}

/// `-o USER:GROUP`, each side optional.
#[derive(Clone, Copy)]
pub struct Owner {
    user: Option<Check>,
    group: Option<Check>,
}

pub(crate) struct Side {
    table: &'static str,
    word: &'static str,
    record: &'static str,
    attr: &'static str,
}

pub(crate) const USER: Side = Side {
    table: "/etc/passwd",
    word: "user",
    record: "/Users",
    attr: "UniqueID",
};
pub(crate) const GROUP: Side = Side {
    table: "/etc/group",
    word: "group",
    record: "/Groups",
    attr: "PrimaryGroupID",
};

/// Whether `name` can only name one record below `/Users` or `/Groups`.
pub(crate) fn is_record_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.bytes().any(|b| b == b'/' || b.is_ascii_control())
}

/// The number that `dscl -read` printed for the attribute `attr`.
pub(crate) fn parse_directory_id(answer: &str, attr: &str) -> Option<u32> {
    answer.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim_ascii() == attr).then(|| value.trim_ascii().parse().ok())?
    })
}

/// Asks Directory Services for an account the flat files do not list.
fn directory_id(name: &str, side: &Side) -> Option<u32> {
    if !cfg!(target_os = "macos") || !is_record_name(name) {
        return None;
    }
    #[cfg(test)]
    crate::tests::host::check_process_allowed();
    let out = Command::new("/usr/bin/dscl")
        .args([".", "-read", &format!("{}/{name}", side.record), side.attr])
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    parse_directory_id(std::str::from_utf8(&out.stdout).ok()?, side.attr)
}

pub(crate) fn id_of(name: &str, side: &Side) -> Option<u32> {
    let table = std::fs::read_to_string(side.table).unwrap_or_default();
    table
        .lines()
        .find_map(|l| {
            let mut f = l.split(':');
            (f.next() == Some(name)).then(|| f.nth(1)?.parse().ok())?
        })
        .or_else(|| directory_id(name, side))
}

fn owner_side(text: &str, side: &Side) -> Result<Option<Check>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let invalid = || format!("invalid value '{text}' for '--owner <user:group>'");
    let (negate, body) = match text.strip_prefix('!') {
        Some(b) => (true, b),
        None => (false, text),
    };
    if body.is_empty() {
        return Err(invalid());
    }
    let id = match body.parse::<u64>() {
        Ok(n) => u32::try_from(n).map_err(|_| invalid())?,
        Err(_) => id_of(body, side)
            .ok_or_else(|| format!("'{body}' is not a recognized {} name", side.word))?,
    };
    Ok(Some(if negate {
        Check::IsNot(id)
    } else {
        Check::Is(id)
    }))
}

impl Owner {
    /// `Ok(None)` is a filter that names nobody, such as `:`.
    pub fn parse(spec: &str) -> Result<Option<Owner>, String> {
        let fields: Vec<&str> = spec.split(':').collect();
        if fields.len() > 2 {
            return Err(format!(
                "more than one ':' present in owner string '{spec}'. See 'hfd --help'."
            ));
        }
        let user = owner_side(fields[0], &USER)?;
        let group = owner_side(fields.get(1).unwrap_or(&""), &GROUP)?;
        Ok((user.is_some() || group.is_some()).then_some(Owner { user, group }))
    }

    pub fn accepts(self, st: &Stat) -> bool {
        self.user.is_none_or(|c| c.accepts(st.uid()))
            && self.group.is_none_or(|c| c.accepts(st.gid()))
    }
}

/// Everything a result's own metadata must satisfy.
#[derive(Default, Clone)]
pub struct MetaFilter {
    pub sizes: Vec<SizeRange>,
    pub newer: Option<i64>,
    pub older: Option<i64>,
    pub owner: Option<Owner>,
}

impl MetaFilter {
    pub fn timed(&self) -> bool {
        self.newer.is_some() || self.older.is_some()
    }

    pub fn size_ok(&self, len: u64) -> bool {
        self.sizes.iter().all(|r| r.contains(len))
    }

    pub fn time_ok(&self, mtime: i64) -> bool {
        self.newer.is_none_or(|c| mtime > c) && self.older.is_none_or(|c| mtime < c)
    }

    pub fn stat_ok(&self, st: &Stat) -> bool {
        self.size_ok(st.len())
            && self.time_ok(st.mtime_ns())
            && self.owner.is_none_or(|o| o.accepts(st))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_need_a_unit_and_stay_in_range() {
        let parse = SizeRange::parse;
        assert_eq!(parse("1KiB"), parse("1024b"));
        assert_eq!(
            parse("+1kb"),
            Some(SizeRange {
                min: 1000,
                max: u64::MAX
            })
        );
        for bad in [
            "",
            "+",
            "100",
            "1x",
            "1ib",
            "1bb",
            "99999999999999999999b",
            "20000000t",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn civil_dates_round_trip() {
        for days in (-3_000_000..3_000_000).step_by(997) {
            let (y, m, d) = year_month_day(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    }

    #[test]
    fn zoned_dates_are_absolute() {
        let want = 1_577_880_000 * NS;
        for s in [
            "2020-01-01T12:00:00Z",
            "2020-01-01T14:00:00+02:00",
            "2020-01-01 07:00-0500",
        ] {
            assert_eq!(cutoff(s, 0), Some(want), "{s}");
        }
        for s in [
            "2020-02-30",
            "2020-1-1",
            "2020-01-01T",
            "2020-01-01T25:00",
            "@",
            "@-1",
        ] {
            assert_eq!(cutoff(s, 0), None, "{s}");
        }
    }

    #[test]
    fn durations_follow_jiff() {
        let now = 1_700_000_000 * NS;
        assert_eq!(cutoff("1.5h", now), Some(now - 5400 * NS));
        assert_eq!(cutoff("1h 30 min", now), Some(now - 5400 * NS));
        for s in [
            "1.5d",
            "1.5h30m",
            "0.1ns",
            "5",
            "h",
            "999999999999d",
            "1 fortnight",
        ] {
            assert_eq!(cutoff(s, now), None, "{s}");
        }
        assert_eq!(cutoff("400y", now), Some(i64::MIN));
    }
}
