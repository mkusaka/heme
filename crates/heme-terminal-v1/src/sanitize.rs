//! Text from elsewhere, made safe to show.
use std::fmt::Write;

/// Characters a terminal could act on or a reader could miss: controls, line separators, and
/// bidirectional overrides.
pub fn is_hazard(c: char) -> bool {
    matches!(c as u32,
        0..=0x1F | 0x7F..=0x9F | 0x61C | 0x200E..=0x200F | 0x2028..=0x202E | 0x2066..=0x2069)
}

/// `s` with every hazard and backslash written as an escape.
pub fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut rest = s;
    while let Some(at) = rest.find(|c| c == '\\' || is_hazard(c)) {
        out.push_str(&rest[..at]);
        let c = rest[at..].chars().next().unwrap_or('\\');
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{1b}' => out.push_str("\\e"),
            // Writing to a string cannot fail.
            c if c.is_ascii() => drop(write!(out, "\\x{:02x}", c as u32)),
            c => drop(write!(out, "\\u{{{:04x}}}", c as u32)),
        }
        rest = &rest[at + c.len_utf8()..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hazards_become_escapes() {
        assert_eq!(
            visible("a\\b\u{1b}[31m\n\t\r\u{7}\u{9b}\u{202e}é"),
            "a\\\\b\\e[31m\\n\\t\\r\\x07\\u{009b}\\u{202e}é"
        );
    }
}
