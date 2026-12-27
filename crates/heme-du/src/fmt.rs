//! Human byte formatting, size parsing (`10M`, `1.5GiB`), 1/8th subcell bars, UTF-8 sanitization,
//! JSON escaping, and pure path normalization for parent climbing.
use crate::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadSize {
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threshold {
    Min { bytes: usize },
    Max { bytes: usize },
}

#[inline]
pub fn add_sat(a: usize, b: usize) -> usize {
    if usize::MAX - a < b {
        usize::MAX
    } else {
        a + b
    }
}

#[inline]
pub fn scale_ratio(part: usize, total: usize, scale: usize, round: bool) -> usize {
    if total == 0 || scale == 0 {
        return 0;
    }
    let lim = (usize::MAX / 2) / scale;
    let mut p = part;
    let mut t = total;
    while p > lim || t > usize::MAX / 2 {
        p >>= 1;
        t = if t > 1 { t >> 1 } else { 1 };
    }
    (p * scale + (if round { t / 2 } else { 0 })) / t
}

pub fn clamp_utf8_prefix(raw: &[u8], max_len: usize) -> usize {
    if raw.len() <= max_len {
        return raw.len();
    }
    let mut k = max_len;
    while k > 0 && (raw[k] & 0xC0) == 0x80 {
        k -= 1;
    }
    k
}

#[inline(always)]
pub fn is_ascii_printable(raw: &[u8]) -> bool {
    for i in 0..raw.len() {
        let b = raw[i];
        if !(32..127).contains(&b) {
            return false;
        }
    }
    true
}

pub fn push_utf8_sanitized(
    raw: &[u8],
    max_bytes: usize,
    escape_ctrl: bool,
    out: &mut Vec<u8>,
) -> usize {
    let start = out.len();
    if is_ascii_printable(raw) {
        let take: usize = if raw.len() <= max_bytes {
            raw.len()
        } else {
            max_bytes
        };
        out.extend_from_slice(&raw[..take]);
        return take;
    }
    if std::str::from_utf8(raw).is_ok() && (!escape_ctrl || !has_ctrl_bytes(raw)) {
        let take = clamp_utf8_prefix(raw, max_bytes);
        out.extend_from_slice(&raw[..take]);
        return take;
    }
    let mut i: usize = 0;
    while i < raw.len() {
        let avail = max_bytes - (out.len() - start);
        let b = raw[i];
        if escape_ctrl && (b < b' ' || b == 127) {
            if !push_ctrl_esc(out, b, avail) {
                break;
            }
            i += 1;
            continue;
        }
        let step = utf8_step(raw, i).unwrap_or_default();
        if escape_ctrl && step == 2 && is_c1_pair(b, raw[i + 1]) {
            if !push_ctrl_esc(out, raw[i + 1], avail) {
                break;
            }
            i += 2;
        } else if step > 0 {
            if step > avail {
                break;
            }
            out.extend_from_slice(&raw[i..(i + step)]);
            i += step;
        } else {
            if avail < 3 {
                break;
            }
            out.push(0xEF);
            out.push(0xBF);
            out.push(0xBD);
            i += 1;
        }
    }
    out.len() - start
}

pub fn push_sanitized_utf8(raw: &[u8], max_bytes: usize, out: &mut Vec<u8>) -> usize {
    push_utf8_sanitized(raw, max_bytes, false, out)
}

pub fn bytes_to_str_lossy(b: &[u8], from: usize, to: usize) -> String {
    if to <= from {
        return String::new();
    }
    from_utf8_lossy(&b[from..to])
}

#[inline]
pub fn is_c1_pair(b0: u8, b1: u8) -> bool {
    b0 == 0xC2 && (0x80..=0x9F).contains(&b1)
}

pub fn has_ctrl_bytes(raw: &[u8]) -> bool {
    for i in 0..raw.len() {
        let b = raw[i];
        if b < b' ' || b == 127 || (i + 1 < raw.len() && is_c1_pair(b, raw[i + 1])) {
            return true;
        }
    }
    false
}

pub fn push_ctrl_esc(out: &mut Vec<u8>, b: u8, avail: usize) -> bool {
    let sc: u8 = if b == b'\n' {
        110
    } else if b == b'\r' {
        114
    } else if b == b'\t' {
        116
    } else {
        0
    };
    if sc != 0 {
        if avail < 2 {
            return false;
        }
        out.push(92);
        out.push(sc);
        return true;
    }
    if avail < 4 {
        return false;
    }
    out.push(92);
    out.push(120);
    out.push(hex_digit_lower(b >> 4));
    out.push(hex_digit_lower(b));
    true
}

pub fn push_human_sanitized(raw: &[u8], max_bytes: usize, out: &mut Vec<u8>) {
    let _ = push_utf8_sanitized(raw, max_bytes, true, out);
}

pub fn push_human_str(s: &str, out: &mut Vec<u8>) {
    let mut tmp = Vec::with_capacity(s.len());
    tmp.extend_from_slice(s.as_bytes());
    push_human_sanitized(&tmp[..], usize::MAX, out);
}

pub fn human_sanitize_str(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    push_human_str(s, &mut out);
    bytes_to_str_lossy(&out, 0, out.len())
}

pub fn push_json_bytes(out: &mut Vec<u8>, raw: &[u8]) {
    if std::str::from_utf8(raw).is_ok() {
        json::push_str_bytes(out, raw);
        return;
    }
    let mut tmp = Vec::with_capacity(raw.len() + 8);
    let _ = push_sanitized_utf8(raw, usize::MAX, &mut tmp);
    json::push_str_bytes(out, &tmp[..]);
}

/// An entry's name inside the `ncdu` export: the exact bytes the filesystem holds, the way
/// `ncdu 2.9.2` writes them (a name the filesystem accepted is not the exporter's to rewrite).
/// Only JSON syntax is escaped — `"`, `\`, and `0x00..0x1f` as `\u00XX` — while `0x80..0xff`
/// go out raw; valid UTF-8 is written exactly as `push_json_bytes` writes it, so every export
/// that was valid before is byte-for-byte unchanged.
pub fn push_json_raw_bytes(out: &mut Vec<u8>, raw: &[u8]) {
    if std::str::from_utf8(raw).is_ok() {
        json::push_str_bytes(out, raw);
        return;
    }
    out.reserve(raw.len() + 2);
    out.push(34);
    for i in 0..raw.len() {
        let b = raw[i];
        if b == b'"' || b == b'\\' {
            out.push(92);
            out.push(b);
        } else if b < b' ' {
            out.push(92);
            out.push(117);
            out.push(48);
            out.push(48);
            out.push(hex_digit_lower(b >> 4));
            out.push(hex_digit_lower(b));
        } else {
            out.push(b);
        }
    }
    out.push(34);
}

/// A quoted lowercase-hex string of `raw`, the shape `--json`'s `"name_raw_hex"` /
/// `"path_raw_hex"` / `"root_raw_hex"` fields take: RFC 8259 cannot carry a non-UTF-8 name, so
/// the document names those bytes instead of replacing them, and two entries that a lossy
/// `"name"` renders alike stay distinct and reversible.
pub fn push_hex_quoted(out: &mut Vec<u8>, raw: &[u8]) {
    out.reserve(raw.len() * 2 + 2);
    out.push(34);
    for i in 0..raw.len() {
        let b = raw[i];
        out.push(hex_digit_lower(b >> 4));
        out.push(hex_digit_lower(b));
    }
    out.push(34);
}

pub fn parse_size_from(s: &str, start: usize, orig: &str, si: bool) -> Result<usize, BadSize> {
    if start >= s.len() {
        return Err(BadSize {
            text: orig.to_string(),
        });
    }
    let mut i = start;
    let mut whole: usize = 0;
    let mut saw_digit = false;
    while i < s.len() && is_ascii_digit(s.as_bytes()[i]) {
        saw_digit = true;
        let d = (s.as_bytes()[i] - 48) as usize;
        if whole > (usize::MAX - d) / 10 {
            return Err(BadSize {
                text: orig.to_string(),
            });
        }
        whole = whole * 10 + d;
        i += 1;
    }
    let mut frac: usize = 0;
    let mut frac_scale: usize = 1;
    if i < s.len() && s.as_bytes()[i] == b'.' {
        i += 1;
        while i < s.len() && is_ascii_digit(s.as_bytes()[i]) {
            saw_digit = true;
            if frac_scale < 1_000_000 {
                frac = frac * 10 + (s.as_bytes()[i] - 48) as usize;
                frac_scale *= 10;
            }
            i += 1;
        }
    }
    if !saw_digit {
        return Err(BadSize {
            text: orig.to_string(),
        });
    }
    while i < s.len() && s.as_bytes()[i] == b' ' {
        i += 1;
    }
    let Some(mult) = parse_unit_mult(s, i, si) else {
        return Err(BadSize {
            text: orig.to_string(),
        });
    };
    if whole > usize::MAX / mult {
        return Err(BadSize {
            text: orig.to_string(),
        });
    }
    let base_val = whole * mult;
    let frac_val = frac * (mult / frac_scale) + (frac * (mult % frac_scale)) / frac_scale;
    if frac_val > usize::MAX - base_val {
        return Err(BadSize {
            text: orig.to_string(),
        });
    }
    Ok(base_val + frac_val)
}

pub fn parse_size(text: &str, si: bool) -> Result<usize, BadSize> {
    parse_size_from(text.trim_ascii(), 0, text, si)
}

/// Bytes named by the unit suffix `raw[from..]`: empty or `B` (`1`), `K`/`M`/`G`/`T`/`P`/`E`
/// (1000-based when `si`, else 1024-based), `*B` (1000-based), or `*iB` (1024-based), ASCII
/// case-insensitive. Returns `.None` for any other spelling.
pub fn parse_unit_mult(raw: &str, from: usize, si: bool) -> Option<usize> {
    let n = raw.len() - from;
    if n == 0 || (n == 1 && ascii_lower(raw.as_bytes()[from]) == b'b') {
        return Some(1);
    }
    let p = ascii_lower(raw.as_bytes()[from]);
    let exp: usize = if p == b'k' {
        1
    } else if p == b'm' {
        2
    } else if p == b'g' {
        3
    } else if p == b't' {
        4
    } else if p == b'p' {
        5
    } else if p == b'e' {
        6
    } else {
        return None;
    };
    let base: usize = if n == 1 {
        if si { 1000 } else { 1024 }
    } else if n == 2 && ascii_lower(raw.as_bytes()[from + 1]) == b'b' {
        1000
    } else if n == 3
        && ascii_lower(raw.as_bytes()[from + 1]) == b'i'
        && ascii_lower(raw.as_bytes()[from + 2]) == b'b'
    {
        1024
    } else {
        return None;
    };
    let mut m: usize = 1;
    for _k in 0..exp {
        m *= base;
    }
    Some(m)
}

/// Parses GNU `du -t/--threshold SIZE`: a non-negative `SIZE` (or `+SIZE`) sets a lower bound
/// (`>= SIZE`), while `-SIZE` sets an upper bound (`<= SIZE`). `-0` is refused like GNU `du`.
pub fn parse_threshold(text: &str, si: bool) -> Result<Threshold, BadSize> {
    let s = text.trim_ascii();
    if s.is_empty() {
        return Err(BadSize {
            text: text.to_string(),
        });
    }
    let b0 = s.as_bytes()[0];
    if b0 == b'-' || b0 == b'+' {
        if s.len() <= 1 || (!is_ascii_digit(s.as_bytes()[1]) && s.as_bytes()[1] != b'.') {
            return Err(BadSize {
                text: text.to_string(),
            });
        }
        let mag = parse_size_from(s, 1, text, si)?;
        if b0 == b'-' {
            if mag == 0 {
                return Err(BadSize {
                    text: text.to_string(),
                });
            }
            return Ok(Threshold::Max { bytes: mag });
        }
        return Ok(Threshold::Min { bytes: mag });
    }
    Ok(Threshold::Min {
        bytes: parse_size_from(s, 0, text, si)?,
    })
}

/// GNU `du -B SIZE`'s multiplier: an optional positive decimal count (default `1`, so a bare unit
/// such as `K` means 1024) times an optional unit suffix — `K`/`KiB` = 1024, `KB` = 1000, and the
/// same pair for `M`, `G`, `T`, `P` and `E`, with a lone `B` = 1. Case is ignored like GNU `du`.
/// `.None` for an empty spec, a zero count, a product that overflows `u64`, or any other
/// spelling, so the caller can refuse it as a usage error instead of silently guessing.
pub fn parse_block_size(text: &str) -> Option<usize> {
    let s = text.trim_ascii();
    if s.is_empty() {
        return None;
    }
    let mut i: usize = 0;
    let mut count: usize = 0;
    let mut saw_digit = false;
    while i < s.len() && is_ascii_digit(s.as_bytes()[i]) {
        let d = (s.as_bytes()[i] - 48) as usize;
        if count > (usize::MAX - d) / 10 {
            return None;
        }
        count = count * 10 + d;
        saw_digit = true;
        i += 1;
    }
    let mult = parse_unit_mult(s, i, false)?;
    // A spec with no count is one unit (`-BK` = 1024); an explicit `0` is never a block size.
    let scalar: usize = if saw_digit { count } else { 1 };
    if scalar == 0 {
        return None;
    }
    if scalar > usize::MAX / mult {
        return None;
    }
    Some(scalar * mult)
}

pub fn push_bytes_human(out: &mut Vec<u8>, bytes: usize, si: bool) {
    let base: usize = if si { 1000 } else { 1024 };
    if bytes < base {
        push_u64(out, bytes);
        out.extend_from_slice(b" B");
        return;
    }
    let mut div = base;
    let mut u: usize = 0;
    while u < 3 && bytes / div >= base {
        div *= base;
        u += 1;
    }
    let extra = ((bytes % div) * 10 + div / 2) / div;
    let mut whole = bytes / div + extra / 10;
    let mut tenth = extra % 10;
    if whole >= base && u < 3 {
        whole = 1;
        tenth = 0;
        u += 1;
    }
    push_u64(out, whole);
    out.push(46);
    push_u64(out, tenth);
    out.push(32);
    let letters: [u8; 4] = [75, 77, 71, 84];
    out.push(letters[u]);
    if !si {
        out.push(105);
    }
    out.push(66);
}

/// `du -h` / `du --si`'s compact size field: rounds up (ceiling) like GNU `du` (`4.0K`/`21k`/
/// `1.0M`), one decimal below ten units and none at or above ten, promoting on ceiling overflow,
/// with lowercase `k` for SI 1000 and uppercase `K` for binary 1024.
pub fn push_du_human(out: &mut Vec<u8>, bytes: usize, si: bool) {
    let base: usize = if si { 1000 } else { 1024 };
    if bytes < base {
        push_u64(out, bytes);
        return;
    }
    let mut div = base;
    let mut u: usize = 0;
    while u < 5 && bytes / div >= base {
        div *= base;
        u += 1;
    }
    let whole = bytes / div;
    let rem = bytes % div;
    let ceil_whole: usize = if rem == 0 { whole } else { whole + 1 };
    if ceil_whole >= base && u < 5 {
        u += 1;
        out.extend_from_slice(b"1.0");
    } else if whole < 10 {
        let tenth: usize = if rem == 0 {
            0
        } else {
            (rem * 10).div_ceil(div)
        };
        if tenth >= 10 {
            let bumped = whole + 1;
            if bumped >= 10 {
                push_u64(out, bumped);
            } else {
                push_u64(out, bumped);
                out.extend_from_slice(b".0");
            }
        } else {
            push_u64(out, whole);
            out.push(46);
            push_u64(out, tenth);
        }
    } else {
        push_u64(out, ceil_whole);
    }
    let k_ch: u8 = if si { 107 } else { 75 };
    let letters: [u8; 6] = [k_ch, 77, 71, 84, 80, 69];
    out.push(letters[u]);
}

pub fn format_bytes_str(bytes: usize, si: bool) -> String {
    let mut b = Vec::with_capacity(16);
    push_bytes_human(&mut b, bytes, si);
    bytes_to_str_lossy(&b, 0, b.len())
}

/// Appends `mtime_sec`, in seconds since 1970, as GNU `du --time` does by default:
/// `YYYY-MM-DD HH:MM` in the local time zone.
pub fn push_du_time(out: &mut Vec<u8>, mtime_sec: i64) {
    // Blood keeps an instant in nanoseconds. Outside of that range it takes UTC.
    let in_range = (-9_223_372_036..=9_223_372_036).contains(&mtime_sec);
    let local = in_range.then(|| sys::local_minute(mtime_sec)).flatten();
    let (year, month, day, hour, minute) = local.unwrap_or_else(|| sys::utc_minute(mtime_sec));
    let text = format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}");
    out.extend_from_slice(text.as_bytes());
}

pub fn push_bar(out: &mut Vec<u8>, frac_milli: usize, width: usize) {
    let clamped: usize = if frac_milli > 1000 { 1000 } else { frac_milli };
    let eighths = (clamped * width * 8 + 500) / 1000;
    if eighths == 0 && width == 12 {
        out.extend_from_slice(b"            ");
        return;
    }
    let full = eighths / 8;
    let rem = eighths % 8;
    out.reserve(width * 3);
    for i in 0..width {
        if i < full || (i == full && rem > 0) {
            out.push(0xE2);
            out.push(0x96);
            out.push(if i < full { 0x88 } else { (0x90 - rem) as u8 });
        } else {
            out.push(32);
        }
    }
}

pub fn push_pct(out: &mut Vec<u8>, part: usize, total: usize) {
    if part == 0 || total == 0 {
        out.extend_from_slice(b"  0.0%");
        return;
    }
    let tenths = scale_ratio(part, total, 1000, true);
    if tenths == 0 {
        out.extend_from_slice(b"  0.0%");
        return;
    }
    let clamped: usize = if tenths > 1000 { 1000 } else { tenths };
    let w = clamped / 10;
    if w < 10 {
        out.extend_from_slice(b"  ");
    } else if w < 100 {
        out.push(32);
    }
    push_u64(out, w);
    out.push(46);
    push_u64(out, clamped % 10);
    out.push(37);
}

pub fn push_pad_left(out: &mut Vec<u8>, text: &str, width: usize) {
    if text.len() < width {
        for _i in 0..(width - text.len()) {
            out.push(32);
        }
    }
    out.extend_from_slice(text.as_bytes());
}

pub fn push_kv_u64(out: &mut Vec<u8>, key: &str, val: usize) {
    out.extend_from_slice(b",\"");
    out.extend_from_slice(key.as_bytes());
    out.extend_from_slice(b"\":");
    push_u64(out, val);
}

pub fn push_kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
    out.extend_from_slice(b",\"");
    out.extend_from_slice(key.as_bytes());
    out.extend_from_slice(b"\":");
    json::push_str_bytes(out, val.as_bytes());
}

pub fn push_path_sep_if_needed(out: &mut Vec<u8>) {
    if out.last().is_some_and(|b| *b != b'/') {
        out.push(b'/');
    }
}

pub fn is_root_path(p: &str) -> bool {
    path::is_root(p)
}

pub fn normalize_abs_path(cwd: &str, p: &str) -> String {
    path::normalize(&path::join(cwd, p))
}

/// The parent of `p` and its own name in there. `None` at a root.
pub fn climb_parent_path(p: &str, cwd: &str) -> Option<(String, String)> {
    let abs = normalize_abs_path(cwd, p);
    if path::is_root(&abs) {
        return None;
    }
    let (parent, leaf) = path::split_leaf(&abs)?;
    Some((parent.to_string(), leaf.to_string()))
}
