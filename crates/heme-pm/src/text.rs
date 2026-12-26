//! Escaping for names that processes choose themselves, number formats, and width-aware cuts.
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Characters a terminal could act on or a reader could miss: controls, line separators, and
/// bidirectional overrides.
pub fn is_hazard(c: char) -> bool {
    matches!(c as u32,
        0..=0x1F | 0x7F..=0x9F | 0x61C | 0x200E..=0x200F | 0x2028..=0x202E | 0x2066..=0x2069)
}

/// `s` with every hazard and backslash written as an escape.
pub fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{1b}' => out.push_str("\\e"),
            c if is_hazard(c) && c.is_ascii() => out += &format!("\\x{:02x}", c as u32),
            c if is_hazard(c) => out += &format!("\\u{{{:04x}}}", c as u32),
            c => out.push(c),
        }
    }
    out
}

pub fn json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if is_hazard(c) => *out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn width(s: &str) -> usize {
    s.width()
}

/// Length in bytes of the longest prefix within `w` columns.
pub fn prefix(s: &str, w: usize) -> usize {
    let mut used = 0;
    for (i, c) in s.char_indices() {
        used += c.width().unwrap_or(0);
        if used > w {
            return i;
        }
    }
    s.len()
}

/// Length in bytes of what remains before the longest suffix within `w` columns.
fn suffix(s: &str, w: usize) -> usize {
    let (mut used, mut at) = (0, s.len());
    for (i, c) in s.char_indices().rev() {
        used += c.width().unwrap_or(0);
        if used > w {
            break;
        }
        at = i;
    }
    at
}

/// `s` in at most `w` columns, ending in `…` when it was cut.
pub fn fit(s: &str, w: usize) -> String {
    if width(s) <= w {
        return s.into();
    }
    match w {
        0 => String::new(),
        _ => format!("{}…", s[..prefix(s, w - 1)].trim_end_matches(' ')),
    }
}

/// `s` in at most `w` columns, losing its middle.
pub fn fit_middle(s: &str, w: usize) -> String {
    if width(s) <= w || w == 0 {
        return if w == 0 { String::new() } else { s.into() };
    }
    let back = (w - 1) / 2;
    format!(
        "{}…{}",
        s[..prefix(s, w - 1 - back)].trim_end_matches(' '),
        s[suffix(s, back)..].trim_start_matches(' ')
    )
}

/// Tenths as a decimal: 998 is `99.8`.
pub fn tenths(t: u64) -> String {
    format!("{}.{}", t / 10, t % 10)
}

/// A byte count in at most five columns: `512B`, `6.5M`, `594M`.
pub fn bytes(n: u64) -> String {
    let (mut v, mut rem, mut unit) = (n, 0, 0);
    while v >= 1024 && unit < 6 {
        (rem, v) = (v % 1024, v / 1024);
        unit += 1;
    }
    let letter = b"BKMGTPE"[unit] as char;
    match (rem * 10 + 512) / 1024 {
        _ if unit == 0 || v >= 10 => format!("{v}{letter}"),
        10.. => format!("{}{letter}", v + 1),
        t => format!("{v}.{t}{letter}"),
    }
}

/// Seconds as `ps` writes an elapsed time: `mm:ss`, `hh:mm:ss`, `d-hh:mm:ss`.
pub fn elapsed(s: u64) -> String {
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    let tail = format!("{m:02}:{:02}", s % 60);
    match (d, h) {
        (0, 0) => tail,
        (0, h) => format!("{h:02}:{tail}"),
        (d, h) => format!("{d}-{h:02}:{tail}"),
    }
}

/// Seconds as an age in at most six columns: `45s`, `10m35s`, `11h39m`, `19d01h`, `412d`.
pub fn age(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m{:02}s", s / 60, s % 60),
        3600..86400 => format!("{}h{:02}m", s / 3600, s / 60 % 60),
        86400..8_640_000 => format!("{}d{:02}h", s / 86400, s / 3600 % 24),
        _ => format!("{}d", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_names_are_escaped() {
        assert_eq!(
            visible("a\u{1b}[31m\n\\\u{7}\u{202e}\u{9b}é"),
            "a\\e[31m\\n\\\\\\x07\\u{202e}\\u{009b}é"
        );
        let mut s = String::new();
        json_string(&mut s, "\"\u{1b}\u{2066}日");
        assert_eq!(s, "\"\\\"\\u001b\\u2066日\"");
    }

    #[test]
    fn numbers_stay_narrow() {
        let got = [0, 1023, 1024, 10_188, 10_239, 10_240, 1 << 30].map(bytes);
        assert_eq!(got, ["0B", "1023B", "1.0K", "9.9K", "10K", "10K", "1.0G"]);
        assert_eq!(
            [59, 3661, 90_061].map(elapsed),
            ["00:59", "01:01:01", "1-01:01:01"]
        );
        assert_eq!(
            [59, 635, 41_940, 8_640_000].map(age),
            ["59s", "10m35s", "11h39m", "100d"]
        );
    }

    #[test]
    fn cuts_respect_wide_characters() {
        assert_eq!(fit("日本語", 4), "日…");
        assert_eq!(fit("ab cd", 4), "ab…");
        assert_eq!(fit_middle("abcdefgh", 5), "ab…gh");
        assert_eq!(fit("abc", 0), "");
    }
}
