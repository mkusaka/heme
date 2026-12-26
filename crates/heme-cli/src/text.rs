//! Small text functions of the other modules.
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// The bytes of the character that starts with `b`, or 0 when none does.
pub fn char_width(b: u8) -> usize {
    match b {
        0..0x80 => 1,
        0xc0..0xe0 => 2,
        0xe0..0xf0 => 3,
        0xf0..0xf8 => 4,
        _ => 0,
    }
}

/// The text up to its first line break.
pub fn first_line(text: &str) -> &str {
    let line = text.split_once('\n').map_or(text, |(line, _)| line);
    line.strip_suffix('\r').unwrap_or(line)
}

/// Whether an alias is a whole argument (`+i`, `-safe`) and not a name after `--`.
pub fn is_exact_alias(alias: &str) -> bool {
    alias.starts_with(['+', '-'])
}

/// A name in kebab case: `noColor` and `no_color` become `no-color`, `HTTPServer` `http-server`.
pub fn kebab_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    // Whether the last character was a small letter or a digit.
    let mut small = false;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        let dash = !out.is_empty() && !out.ends_with('-');
        match c {
            '_' | '-' => {
                if dash {
                    out.push('-');
                }
                small = false;
            }
            'A'..='Z' => {
                let next = chars
                    .peek()
                    .is_some_and(|n| n.is_ascii_lowercase() || !n.is_ascii());
                if dash && (small || next) {
                    out.push('-');
                }
                out.push(c.to_ascii_lowercase());
                small = false;
            }
            _ => {
                out.push(c);
                small = !c.is_ascii() || c.is_ascii_lowercase() || c.is_ascii_digit();
            }
        }
    }
    out
}

/// The columns that `text` takes in a terminal.
pub fn width(text: &str) -> usize {
    text.width()
}

/// Breaks a word into lines of at most `width` columns. Returns the columns of the last line.
fn break_word(out: &mut String, word: &str, width: usize) -> usize {
    let mut at = 0;
    for g in word.graphemes(true) {
        let n = g.width();
        if at > 0 && at + n > width {
            out.push('\n');
            at = 0;
        }
        out.push_str(g);
        at += n;
    }
    at
}

/// Wraps text at `limit` columns and keeps its line breaks. 0 leaves it as it is.
pub fn wrap(text: &str, limit: usize) -> String {
    if limit == 0 {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let mut at = 0;
        for (k, word) in line.split_whitespace().enumerate() {
            let n = width(word);
            if n > limit {
                if k > 0 {
                    out.push('\n');
                }
                at = break_word(&mut out, word, limit);
                continue;
            }
            if k > 0 && at + 1 + n <= limit {
                out.push(' ');
                at += 1;
            } else if k > 0 {
                out.push('\n');
                at = 0;
            }
            out.push_str(word);
            at += n;
        }
    }
    out
}

/// Edits that turn `a` into `b`: insert, delete, replace, or swap two neighbors. `None` above
/// `cap`.
pub fn distance(a: &str, b: &str, cap: usize) -> Option<usize> {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len().abs_diff(b.len()) > cap {
        return None;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let replace = last[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = replace.min(last[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(before[j - 2] + 1);
            }
            row.push(best);
        }
        before = std::mem::replace(&mut last, row);
    }
    Some(last[b.len()]).filter(|d| *d <= cap)
}

/// `text` as a JSON string.
pub fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
