//! `pkg/git/config/lex.blood`.
use super::*;

/// One parsed `[section]`, `[section.sub]`, or `[section "sub"]` header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    /// Half-open byte span `data[from..to]` of the base section name (before `.` or `"..."`).
    pub from: u64,
    pub to: u64,
    pub has_subsection: bool,
}
rt::shown_piece!(Section);
impl std::fmt::Display for Section {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Section {{ from: {}, to: {}, has_subsection: {} }}",
            self.from, self.to, self.has_subsection
        )
    }
}

/// One top-level token returned by [[next_item]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Section(Section),
    /// Bare key with no `=` (implicit boolean `true`); `data[from..to]`.
    BareKey {
        from: u64,
        to: u64,
    },
    /// Key followed by `=`; `at` stops right after `=` for `scan_value_into` or `skip_value`.
    Key {
        from: u64,
        to: u64,
    },
}
rt::shown_piece!(Item);
impl std::fmt::Display for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Item::Section(v0) => write!(f, "Item.Section {{ 0: {} }}", v0),
            Item::BareKey { from: v0, to: v1 } => {
                write!(f, "Item.BareKey {{ from: {}, to: {} }}", v0, v1)
            }
            Item::Key { from: v0, to: v1 } => write!(f, "Item.Key {{ from: {}, to: {} }}", v0, v1),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ValueMode {
    Skip,
    Collect,
}

pub(crate) fn is_key_char(c: u8) -> bool {
    rt::text::is_ascii_alnum(c) || c == b'-'
}

pub(crate) fn is_section_char(c: u8) -> bool {
    is_key_char(c) || c == b'.'
}

pub(crate) fn is_hws(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

pub(crate) fn skip_comment(data: &[u8], at: &mut u64) -> Result<(), Malformed> {
    let n = data.len() as u64;
    *at += 1;
    while *at < n && data[*at as usize] != b'\n' {
        if data[*at as usize] == 0 {
            return Err(Malformed { at: *at });
        }
        *at += 1;
    }
    if *at < n {
        *at += 1;
    };
    Ok(())
}

/// Parses a `[section]` header at `at` (pointing at `[`), advancing `at` past the closing `]`.
/// Space, tab, or bare CR may separate the section name from a quoted subsection. Subsection
/// quotes accept `\"` and `\\` and pass through other escaped non-newline, non-NUL bytes,
/// rejecting newlines, NUL, and empty headers such as `[]` or `[ "x"]`.
pub(crate) fn scan_section(data: &[u8], at: &mut u64) -> Result<Section, Malformed> {
    let n = data.len() as u64;
    if *at >= n || data[*at as usize] != b'[' {
        return Err(Malformed { at: *at });
    }
    *at += 1;
    let name_start = *at;
    while *at < n && is_section_char(data[*at as usize]) {
        *at += 1;
    }
    if *at == name_start || *at >= n {
        return Err(Malformed { at: *at });
    }
    let dot = rt::bytes::find_byte(data, name_start, *at, b'.');
    let mut has_subsection = dot < *at;
    if data[*at as usize] == b']' {
        *at += 1;
    } else if is_hws(data[*at as usize]) || data[*at as usize] == b'\r' {
        while *at < n && (is_hws(data[*at as usize]) || data[*at as usize] == b'\r') {
            *at += 1;
        }
        if *at >= n || data[*at as usize] != b'"' {
            return Err(Malformed { at: *at });
        }
        has_subsection = true;
        *at += 1;
        while *at < n {
            let c = data[*at as usize];
            if c == b'\n' || c == 0 {
                return Err(Malformed { at: *at });
            }
            if c == b'\\' {
                *at += 1;
                if *at >= n || data[*at as usize] == b'\n' || data[*at as usize] == 0 {
                    return Err(Malformed { at: *at });
                }
                *at += 1;
            } else if c == b'"' {
                *at += 1;
                break;
            } else {
                *at += 1;
            }
        }
        if *at >= n || data[*at as usize] != b']' {
            return Err(Malformed { at: *at });
        }
        *at += 1;
    } else {
        return Err(Malformed { at: *at });
    }
    Ok(Section {
        from: name_start,
        to: dot,
        has_subsection,
    })
}

/// Scans the next section header, bare key, or assigned key starting at `at`, returning `.None`
/// at EOF. Skips a single leading UTF-8 BOM only when `at == 0`, plus spaces, tabs, CR, LF, and
/// standalone `#`/`;` comments. Inline headers and assignments after `]` are yielded on
/// subsequent calls. Bare keys reject trailing inline comments; `[include]` and `[includeIf]` are
/// not followed. Fails with `std.Malformed` at the first invalid byte (or `data.len()` on
/// truncated input), including any NUL byte or empty section header.
pub fn next_item(data: &[u8], at: &mut u64) -> Result<Option<Item>, Malformed> {
    let n = data.len() as u64;
    if *at == 0 && n >= 3 && data[0] == 0xEF && data[1] == 0xBB && data[2] == 0xBF {
        *at = 3;
    }
    while *at < n {
        let b = data[*at as usize];
        if is_hws(b) || b == b'\r' || b == b'\n' {
            *at += 1;
            continue;
        }
        if b == b'#' || b == b';' {
            skip_comment(data, at)?;
            continue;
        }
        if b == b'[' {
            return Ok(Some(Item::Section(scan_section(data, at)?)));
        }
        if !b.is_ascii_alphabetic() {
            return Err(Malformed { at: *at });
        }
        let from = *at;
        *at += 1;
        while *at < n && is_key_char(data[*at as usize]) {
            *at += 1;
        }
        let to = *at;
        while *at < n && is_hws(data[*at as usize]) {
            *at += 1;
        }
        let is_bare = *at >= n
            || data[*at as usize] == b'\n'
            || (data[*at as usize] == b'\r' && *at + 1 < n && data[(*at + 1) as usize] == b'\n');
        if is_bare {
            if *at < n && data[*at as usize] == b'\r' {
                *at += 1;
            }
            if *at < n && data[*at as usize] == b'\n' {
                *at += 1;
            }
            return Ok(Some(Item::BareKey { from, to }));
        }
        if data[*at as usize] != b'=' {
            return Err(Malformed { at: *at });
        }
        *at += 1;
        return Ok(Some(Item::Key { from, to }));
    }
    Ok(None)
}

pub(crate) fn scan_value(
    data: &[u8],
    at: &mut u64,
    mode: ValueMode,
    out: &mut Vec<u8>,
) -> Result<(), Malformed> {
    let collect = matches!(mode, ValueMode::Collect);
    if collect {
        out.clear();
    }
    let n = data.len() as u64;
    let mut in_quote = false;
    let mut trim_len: u64 = 0;
    while *at < n {
        let c = data[*at as usize];
        if c == 0 {
            return Err(Malformed { at: *at });
        }
        if c == b'\n' {
            if in_quote {
                return Err(Malformed { at: *at });
            }
            *at += 1;
            break;
        }
        if c == b'\r' && *at + 1 < n && data[(*at + 1) as usize] == b'\n' {
            if in_quote {
                return Err(Malformed { at: *at });
            }
            *at += 2;
            break;
        }
        if !in_quote && (c == b'#' || c == b';') {
            skip_comment(data, at)?;
            break;
        }
        if c == b'"' {
            *at += 1;
            in_quote = !in_quote;
            if collect {
                trim_len = out.len() as u64;
            }
            continue;
        }
        if c == b'\\' {
            if collect {
                trim_len = out.len() as u64;
            }
            *at += 1;
            if *at >= n {
                break;
            }
            let esc_at = *at;
            let e = data[*at as usize];
            *at += 1;
            if e == b'\n' {
                continue;
            }
            if e == b'\r' {
                if *at < n && data[*at as usize] == b'\n' {
                    *at += 1;
                    continue;
                }
                return Err(Malformed { at: esc_at });
            }
            let decoded: u8 = match e {
                b'\\' => b'\\',
                b'"' => b'"',
                b'n' => b'\n',
                b't' => b'\t',
                b'b' => 0x08,
                _ => return Err(Malformed { at: esc_at }),
            };
            if collect {
                out.push(decoded);
                trim_len = out.len() as u64;
            }
            continue;
        }
        *at += 1;
        if in_quote || (!is_hws(c) && c != b'\r') {
            if collect {
                out.push(c);
                trim_len = out.len() as u64;
            }
        } else if collect && !out.is_empty() {
            out.push(c);
        }
    }
    if in_quote {
        return Err(Malformed { at: n });
    }
    if collect {
        out.truncate(trim_len as usize);
    };
    Ok(())
}

/// Decodes one Git config value starting at `at` (right after `=`), clearing and replacing `out`
/// and advancing `at` past the terminating line break or to `data.len()`. Handles quoted
/// segments, `\\`, `\"`, `\n`, `\t`, and `\b` escapes, `\\\n` and `\\\r\n` continuations, bare
/// CR, inline `#`/`;` comments, and outer unquoted whitespace trimming. Fails with
/// `std.Malformed` at the offending byte (or `data.len()` at EOF) on NUL bytes, unterminated
/// quotes, or invalid escapes; `out` is cleared before scanning and may hold a partial prefix on
/// failure.
pub fn scan_value_into(data: &[u8], at: &mut u64, out: &mut Vec<u8>) -> Result<(), Malformed> {
    scan_value(data, at, ValueMode::Collect, out)
}

/// Validates and skips one Git config value starting at `at` (right after `=`) without
/// allocating, advancing `at` past the terminating line break or to `data.len()`. Applies the
/// same syntax and `std.Malformed` rules as [[scan_value_into]].
pub fn skip_value(data: &[u8], at: &mut u64) -> Result<(), Malformed> {
    let mut sink: Vec<u8> = Vec::new();
    scan_value(data, at, ValueMode::Skip, &mut sink)
}
