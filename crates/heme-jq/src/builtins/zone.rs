//! `apps/bjq/builtins/zone.blood`.
use crate::*;

/// Host offsets include daylight saving. The command layer converts seconds
/// to the host's signed nanosecond Timestamp only in its representable range.
pub(crate) fn host_offset(seconds: i64) -> Option<i64> {
    if seconds < -9223372036 || seconds > 9223372036 {
        return None;
    }
    let stamp = Timestamp {
        ns: seconds * 1000000000,
    };
    let offset = match rt::sys::clock::zone_offset(stamp) {
        Ok(v) => v,
        Err(_) => return None,
    };
    Some(offset)
}

/// Only a zone abbreviation needs the local zoneinfo table. Read the
/// non-DST ttinfo names from the portable TZif header (RFC 9636 §3).
/// Never index from a file count until the entire section fits.
pub(crate) fn zone_u32(data: &[u8], at: u64) -> u64 {
    let a = data[at as usize] as u64 * 256 + data[(at + 1) as usize] as u64;
    let b = data[(at + 2) as usize] as u64 * 256 + data[(at + 3) as usize] as u64;
    a * 65536 + b
}

pub(crate) fn zone_abbreviation(data: &[u8], offset: i64) -> Option<Str> {
    if data.len() < 44 || zone_u32(data, 0) != 0x545a6966 {
        return None;
    }
    let times = zone_u32(data, 32);
    let types = zone_u32(data, 36);
    let info = 44 + 5 * times;
    let names = info + 6 * types;
    let end = names + zone_u32(data, 40);
    if end > data.len() as u64 || types > 256 {
        return None;
    }
    let mut n = types;
    while n > 0 {
        n -= 1;
        let pos = info + n * 6;
        let v = zone_u32(data, pos);
        let seconds = if v >= 2147483648 {
            v as i64 - 4294967296
        } else {
            v as i64
        };
        if data[(pos + 4) as usize] != 0 || seconds != offset {
            continue;
        }
        let start = names + data[(pos + 5) as usize] as u64;
        if start >= end {
            continue;
        }
        let stop = rt::bytes::find_byte(data, start, end, 0);
        if stop > start && stop < end {
            return Some(rt::text::from_utf8_lossy(
                &data[start as usize..stop as usize],
            ));
        }
    }
    None
}

pub(crate) fn host_zone_name(offset: i64) -> Str {
    let spec = rt::sys::env::var("TZ").unwrap_or_else(|| Str::lit("/etc/localtime"));
    if spec == "" || spec == "UTC" {
        return Str::lit("UTC");
    }
    let tz = if spec.starts_with(":") {
        Str::from(&spec[1..spec.len()])
    } else {
        spec.clone()
    };
    let path = if tz.starts_with("/") {
        tz.clone()
    } else {
        rt::str_concat("/usr/share/zoneinfo/", &tz)
    };
    // TZ may also be a POSIX rule such as EST5EDT rather than an IANA name.
    let fallback = local_label(&tz);
    let stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&path.clone())) {
        Ok(v) => v,
        Err(_) => return fallback,
    };
    if !matches!(stat.kind, FileKind::File) || stat.len > 1048576 {
        return fallback;
    }
    let data = match rt::sys::fs::read(&path) {
        Ok(v) => v,
        Err(_) => return fallback,
    };
    zone_abbreviation(&data, offset).unwrap_or(fallback)
}

pub(crate) fn local_label(tz: &str) -> Str {
    let mut end = 0u64;
    while end < tz.len() as u64 && is_ascii_letter(tz.as_bytes()[end as usize]) {
        end += 1;
    }
    if end >= 3 && (end == tz.len() as u64 || tz.as_bytes()[end as usize] != b'/') {
        return Str::from(&tz[..end as usize]);
    }
    Str::lit("UTC")
}

pub(crate) fn calendar_seconds(seconds: i64, local: bool) -> Result<CivilTime, Fault> {
    if !local {
        return civil_of_seconds(seconds);
    }
    if seconds < -CIVIL_SECS_LIMIT || seconds > CIVIL_SECS_LIMIT {
        return Err(runtime(
            "error converting number of seconds since epoch to datetime",
        ));
    }
    let offset = query_host::zone_offset(seconds).unwrap_or(0);
    civil_of_seconds(seconds + offset)
}

/// jq reconstructs a `tm` with isdst=0 and gmtoff=0 for strftime, even
/// for fields first produced by localtime. `%z` is therefore +0000; `%Z`
/// and `%s` use local standard time. Sample both seasons for that year.
pub(crate) fn standard_offset(c: CivilTime) -> i64 {
    let winter = query_host::zone_offset(days_of_civil(c.y, 0, 15) * 86400).unwrap_or(0);
    let summer = query_host::zone_offset(days_of_civil(c.y, 6, 15) * 86400).unwrap_or(winter);
    if winter < summer { winter } else { summer }
}

pub(crate) fn is_ascii_letter(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z')
}
