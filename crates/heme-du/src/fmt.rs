//! Sizes, bars, name sanitizing, and JSON string output.
use std::io::Write;

pub const REPLACEMENT: &[u8] = "\u{fffd}".as_bytes();

pub fn put_u64(out: &mut Vec<u8>, v: u64) {
    let _ = write!(out, "{v}");
}

/// `part * scale / total`, without overflow and optionally rounded.
pub fn scale_ratio(part: u64, total: u64, scale: u64, round: bool) -> u64 {
    if total == 0 {
        return 0;
    }
    let (mut p, mut t) = (part, total);
    while p > u64::MAX / 2 / scale || t > u64::MAX / 2 {
        p >>= 1;
        t = (t >> 1).max(1);
    }
    (p * scale + if round { t / 2 } else { 0 }) / t
}

/// Longest prefix of `raw` within `max` bytes that does not cut a UTF-8 sequence.
pub fn clamp_utf8(raw: &[u8], max: usize) -> usize {
    if raw.len() <= max {
        return raw.len();
    }
    let mut k = max;
    while k > 0 && raw[k] & 0xC0 == 0x80 {
        k -= 1;
    }
    k
}

/// Length of the valid UTF-8 character starting at `i`, or 0.
fn utf8_step(raw: &[u8], i: usize) -> usize {
    let n = match raw[i] {
        0..=0x7F => return 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return 0,
    };
    match raw.get(i..i + n) {
        Some(s) if std::str::from_utf8(s).is_ok() => n,
        _ => 0,
    }
}

/// Copies `raw`, replacing each invalid byte with U+FFFD.
pub fn put_lossy(out: &mut Vec<u8>, raw: &[u8]) {
    if std::str::from_utf8(raw).is_ok() {
        return out.extend_from_slice(raw);
    }
    let mut i = 0;
    while i < raw.len() {
        let n = utf8_step(raw, i);
        if n == 0 {
            out.extend_from_slice(REPLACEMENT);
        } else {
            out.extend_from_slice(&raw[i..i + n]);
        }
        i += n.max(1);
    }
}

/// Copies `raw` so a terminal can show it: control characters become escapes, bad bytes U+FFFD.
pub fn put_human(out: &mut Vec<u8>, raw: &[u8]) {
    if raw.iter().all(|b| (0x20..0x7F).contains(b)) {
        return out.extend_from_slice(raw);
    }
    let esc = |out: &mut Vec<u8>, b: u8| match b {
        b'\n' => out.extend_from_slice(b"\\n"),
        b'\r' => out.extend_from_slice(b"\\r"),
        b'\t' => out.extend_from_slice(b"\\t"),
        _ => {
            let _ = write!(out, "\\x{b:02x}");
        }
    };
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        if b < 0x20 || b == 0x7F {
            esc(out, b);
            i += 1;
            continue;
        }
        let n = utf8_step(raw, i);
        if n == 2 && b == 0xC2 && raw[i + 1] < 0xA0 {
            esc(out, raw[i + 1]);
        } else if n == 0 {
            out.extend_from_slice(REPLACEMENT);
        } else {
            out.extend_from_slice(&raw[i..i + n]);
        }
        i += n.max(1);
    }
}

/// A path as given on the command line: invalid bytes stay readable as `\xff`.
pub fn operand(raw: &[u8]) -> String {
    let mut out = String::new();
    for part in raw.utf8_chunks() {
        out.push_str(part.valid());
        for b in part.invalid() {
            out += &format!("\\x{b:02x}");
        }
    }
    out
}

pub fn human(raw: &[u8]) -> String {
    let mut out = Vec::with_capacity(raw.len());
    put_human(&mut out, raw);
    String::from_utf8_lossy(&out).into_owned()
}

/// Writes a JSON string, escaping only what JSON requires. Bytes above 0x7F pass through.
pub fn put_json_raw(out: &mut Vec<u8>, raw: &[u8]) {
    // Valid UTF-8 uses the short escapes; the ncdu form for other names is always `\u00XX`.
    let short = std::str::from_utf8(raw).is_ok();
    out.push(b'"');
    let mut from = 0;
    for (i, &b) in raw.iter().enumerate() {
        if b >= 0x20 && b != b'"' && b != b'\\' {
            continue;
        }
        out.extend_from_slice(&raw[from..i]);
        from = i + 1;
        let c = match b {
            b'"' | b'\\' => b,
            b'\n' if short => b'n',
            b'\r' if short => b'r',
            b'\t' if short => b't',
            8 if short => b'b',
            12 if short => b'f',
            _ => {
                let _ = write!(out, "\\u{b:04x}");
                continue;
            }
        };
        out.extend_from_slice(&[b'\\', c]);
    }
    out.extend_from_slice(&raw[from..]);
    out.push(b'"');
}

/// Like [`put_json_raw`], but always valid UTF-8.
pub fn put_json(out: &mut Vec<u8>, raw: &[u8]) {
    if std::str::from_utf8(raw).is_ok() {
        return put_json_raw(out, raw);
    }
    let mut tmp = vec![];
    put_lossy(&mut tmp, raw);
    put_json_raw(out, &tmp);
}

/// Adds `,"key":"<hex>"` when `raw` is not UTF-8, so the exact bytes stay recoverable.
pub fn put_raw_hex(out: &mut Vec<u8>, key: &str, raw: &[u8]) {
    if std::str::from_utf8(raw).is_ok() {
        return;
    }
    let _ = write!(out, ",\"{key}\":\"");
    for b in raw {
        let _ = write!(out, "{b:02x}");
    }
    out.push(b'"');
}

pub struct BadSize(pub String);

fn unit(suffix: &[u8], si: bool) -> Option<u64> {
    let s = suffix.to_ascii_lowercase();
    if matches!(&s[..], b"" | b"b") {
        return Some(1);
    }
    let exp = b"kmgtpe".iter().position(|c| *c == s[0])? as u32 + 1;
    let base: u64 = match &s[1..] {
        b"" if si => 1000,
        b"" | b"ib" => 1024,
        b"b" => 1000,
        _ => return None,
    };
    Some(base.pow(exp))
}

fn digits(s: &[u8]) -> Option<(u64, usize)> {
    let n = s.iter().take_while(|b| b.is_ascii_digit()).count();
    let mut v = 0u64;
    for b in &s[..n] {
        v = v.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    Some((v, n))
}

fn size(s: &[u8], si: bool) -> Option<u64> {
    let (whole, mut i) = digits(s)?;
    let mut saw = i > 0;
    let (mut frac, mut scale) = (0u64, 1u64);
    if s.get(i) == Some(&b'.') {
        i += 1;
        while let Some(b) = s.get(i).filter(|b| b.is_ascii_digit()) {
            saw = true;
            if scale < 1_000_000 {
                frac = frac * 10 + (b - b'0') as u64;
                scale *= 10;
            }
            i += 1;
        }
    }
    if !saw {
        return None;
    }
    while s.get(i) == Some(&b' ') {
        i += 1;
    }
    let mult = unit(&s[i..], si)?;
    let part = frac * (mult / scale) + frac * (mult % scale) / scale;
    whole.checked_mul(mult)?.checked_add(part)
}

pub fn parse_size(text: &str, si: bool) -> Result<u64, BadSize> {
    size(text.trim().as_bytes(), si).ok_or_else(|| BadSize(text.into()))
}

/// `-t SIZE`: `Ok(v)` keeps entries of at least `v`, `Err(v)` keeps entries of at most `v`.
pub fn parse_threshold(text: &str, si: bool) -> Result<Result<u64, u64>, BadSize> {
    let s = text.trim().as_bytes();
    let bad = || BadSize(text.into());
    match s.first() {
        None => Err(bad()),
        Some(sign @ (b'-' | b'+')) => {
            if !s.get(1).is_some_and(|b| b.is_ascii_digit() || *b == b'.') {
                return Err(bad());
            }
            let v = size(&s[1..], si).ok_or_else(bad)?;
            match (sign, v) {
                (b'+', v) => Ok(Ok(v)),
                (_, 0) => Err(bad()),
                (_, v) => Ok(Err(v)),
            }
        }
        Some(_) => size(s, si).map(Ok).ok_or_else(bad),
    }
}

/// `-B SIZE`: an optional positive count and an optional unit.
pub fn parse_block(text: &str) -> Option<u64> {
    let s = text.trim().as_bytes();
    if s.is_empty() {
        return None;
    }
    let (count, n) = digits(s)?;
    let count = if n == 0 { 1 } else { count };
    count.checked_mul(unit(&s[n..], false)?).filter(|v| *v > 0)
}

/// `4.0 KiB`, or `4.1 kB`-style decimal units with `si`.
pub fn put_size(out: &mut Vec<u8>, bytes: u64, si: bool) {
    let base: u64 = if si { 1000 } else { 1024 };
    if bytes < base {
        let _ = write!(out, "{bytes} B");
        return;
    }
    let (mut div, mut u) = (base, 0);
    while u < 3 && bytes / div >= base {
        div *= base;
        u += 1;
    }
    let extra = ((bytes % div) * 10 + div / 2) / div;
    let (mut whole, mut tenth) = (bytes / div + extra / 10, extra % 10);
    if whole >= base && u < 3 {
        (whole, tenth) = (1, 0);
        u += 1;
    }
    let letter = b"KMGT"[u] as char;
    let _ = write!(
        out,
        "{whole}.{tenth} {letter}{}B",
        if si { "" } else { "i" }
    );
}

pub fn size_string(bytes: u64, si: bool) -> String {
    let mut v = Vec::with_capacity(16);
    put_size(&mut v, bytes, si);
    String::from_utf8(v).unwrap_or_default()
}

/// `du -h`'s compact form, which rounds up.
pub fn put_du_human(out: &mut Vec<u8>, bytes: u64, si: bool) {
    let base: u64 = if si { 1000 } else { 1024 };
    if bytes < base {
        return put_u64(out, bytes);
    }
    let (mut div, mut u) = (base, 0);
    while u < 5 && bytes / div >= base {
        div *= base;
        u += 1;
    }
    let (whole, rem) = (bytes / div, bytes % div);
    let ceil = whole + (rem > 0) as u64;
    if ceil >= base && u < 5 {
        u += 1;
        out.extend_from_slice(b"1.0");
    } else if whole < 10 {
        // Widened: `rem * 10` overflows above 1.8 EiB.
        let tenth = (rem as u128 * 10).div_ceil(div as u128) as u64;
        match tenth {
            10.. if whole == 9 => put_u64(out, 10),
            10.. => {
                let _ = write!(out, "{}.0", whole + 1);
            }
            _ => {
                let _ = write!(out, "{whole}.{tenth}");
            }
        }
    } else {
        put_u64(out, ceil);
    }
    out.push(if si { b"kMGTPE"[u] } else { b"KMGTPE"[u] });
}

/// A bar of `width` cells drawn in eighths.
pub fn put_bar(out: &mut Vec<u8>, milli: u64, width: u64) {
    let eighths = (milli.min(1000) * width * 8 + 500) / 1000;
    for i in 0..width {
        match eighths.saturating_sub(i * 8) {
            0 => out.push(b' '),
            n => out.extend_from_slice(&[0xE2, 0x96, 0x90 - n.min(8) as u8]),
        }
    }
}

/// A percentage padded to six columns.
pub fn put_pct(out: &mut Vec<u8>, part: u64, total: u64) {
    let t = scale_ratio(part, total, 1000, true).min(1000);
    let _ = write!(out, "{:>3}.{}%", t / 10, t % 10);
}

/// `YYYY-MM-DD HH:MM` in local time.
pub fn put_time(out: &mut Vec<u8>, sec: i64) {
    // SAFETY: `tm` is plain data for which all-zero is valid; `localtime_r` only writes to it.
    let (tm, ok) = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let t = sec as libc::time_t;
        let ok = !libc::localtime_r(&t, &mut tm).is_null();
        (tm, ok)
    };
    if !ok {
        return out.extend_from_slice(b"1970-01-01 00:00");
    }
    let _ = write!(
        out,
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year as i64 + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(f: impl FnOnce(&mut Vec<u8>)) -> String {
        let mut v = vec![];
        f(&mut v);
        String::from_utf8(v).unwrap()
    }

    #[test]
    fn sizes_round_and_promote() {
        assert_eq!(size_string(1023, false), "1023 B");
        assert_eq!(size_string(1536, false), "1.5 KiB");
        assert_eq!(size_string((1 << 20) - 1, false), "1.0 MiB");
        assert_eq!(size_string(999_999, true), "1.0 MB");
        assert_eq!(s(|o| put_du_human(o, 4097, false)), "4.1K");
        assert_eq!(s(|o| put_du_human(o, 10_239, false)), "10K");
        assert_eq!(s(|o| put_du_human(o, u64::MAX, false)), "16E");
    }

    #[test]
    fn size_parsing_covers_units_and_overflow() {
        let p = |t, si| parse_size(t, si).ok();
        assert_eq!(p("1.5G", false), Some(3 << 29));
        assert_eq!(p("1k", true), Some(1000));
        assert_eq!(p("2 KB", false), Some(2000));
        assert_eq!(p(".5K", false), Some(512));
        for bad in ["", "K", "1X", "1KiBs", "99999999999999999999", "16E", "."] {
            assert_eq!(p(bad, false), None, "{bad}");
        }
        assert_eq!(parse_block("KB"), Some(1000));
        assert_eq!(parse_block("0"), None);
        assert!(parse_threshold("-0", false).is_err());
        assert!(matches!(parse_threshold("-1K", false), Ok(Err(1024))));
    }

    #[test]
    fn unsafe_names_are_escaped() {
        assert_eq!(human(b"a\nb\x1b\xff\xc2\x9b"), "a\\nb\\x1b\u{fffd}\\x9b");
        assert_eq!(s(|o| put_json(o, b"\x01\"\xff")), "\"\\u0001\\\"\u{fffd}\"");
    }

    #[test]
    fn bars_use_eighths() {
        assert_eq!(s(|o| put_bar(o, 333, 12)), "████        ");
        assert_eq!(s(|o| put_bar(o, 10, 12)), "▏           ");
        assert_eq!(s(|o| put_pct(o, 1, 3)), " 33.3%");
    }
}
