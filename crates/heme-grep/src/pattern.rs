//! Smart-case uppercase literal scanning and multi-pattern regex combining/escaping for `bgrep`.
use crate::*;

/// Whether scalar `sc` is Unicode uppercase (`Lu`): its simple uppercase form is itself and
/// its simple lowercase form differs. Titlecase (`Lt`, e.g. `ǅ`) has a distinct uppercase form,
/// so only `Lu` turns smart case off, as ripgrep's `char::is_uppercase` does.
#[inline]
pub fn scalar_is_upper_val(sc: u32) -> bool {
    if sc >= 0x110000 || (0xD800..=0xDFFF).contains(&sc) {
        return false;
    }
    let c = sc;
    text::upper_char(c) == c && lower_char(c) != c
}

#[inline]
pub fn scalar_is_upper(pat: &str, at: usize) -> (bool, usize) {
    let c = pat.as_bytes()[at];
    if c < 128 {
        (c.is_ascii_uppercase(), 1)
    } else {
        (scalar_is_upper_val(scalar_at(pat, at)), scalar_len(c))
    }
}

/// Matches `rg -S -P` (`grep-pcre2::literal_has_uppercase`): skips `\` plus one scalar and
/// disables case folding if any remaining scalar in `pat` is uppercase.
pub fn has_upper_pcre_literal(pat: &str) -> bool {
    let mut i: usize = 0;
    while i < pat.len() {
        let c = pat.as_bytes()[i];
        if c == b'\\' {
            if i + 1 >= pat.len() {
                break;
            }
            let nb = pat.as_bytes()[i + 1];
            i += 1 + (if nb >= 128 { scalar_len(nb) } else { 1 });
            continue;
        }
        let (up, step) = scalar_is_upper(pat, i);
        if up {
            return true;
        }
        i += step;
    }
    false
}

/// One open group's `(?x)` whitespace/comment scope for `regex_has_upper_literal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaseScope {
    pub x_mode: bool,
}

/// Up to `max_digits` hex digits at `start`: `(value, end, count)`.
pub fn case_hex_scalar(pat: &str, start: usize, max_digits: usize) -> (u32, usize, usize) {
    let mut i = start;
    let mut v: u32 = 0;
    let mut count: usize = 0;
    while i < pat.len() && count < max_digits {
        let Some(d) = hex_nibble(pat.as_bytes()[i]) else {
            break;
        };
        v = (v << 4) | d as u32;
        count += 1;
        i += 1;
    }
    (v, i, count)
}

/// Escapes that name a class, an assertion or a control character: never a literal scalar.
#[inline]
pub fn case_names_no_literal(b: u8) -> bool {
    (b == b'd' || b == b'D' || b == b'w' || b == b'W' || b == b's' || b == b'S')
        || (b == b'b' || b == b'B' || b == b'A' || b == b'z' || b == b'Z' || b == b'G' || b == b'K')
        || (b == b'R' || b == b'X' || b == b'h' || b == b'H' || b == b'v' || b == b'V')
        || (b == b'n' || b == b'r' || b == b't' || b == b'f' || b == b'a' || b == b'e')
        || (b == b'N' || b == b'C' || b.is_ascii_digit())
}

/// One `\` escape at `at`: `(has_upper_literal, next_byte)`. Property names and class
/// escapes name no literal; `\x`/`\u`/`\U` escapes and `\Q...\E` text are literals.
pub fn case_escape_upper(pat: &str, at: usize) -> (bool, usize) {
    let n = pat.len();
    if at + 1 >= n {
        return (false, n);
    }
    let b = pat.as_bytes()[at + 1];
    if b == b'Q' {
        let mut i = at + 2;
        while i < n {
            if pat.as_bytes()[i] == b'\\' && i + 1 < n && pat.as_bytes()[i + 1] == b'E' {
                return (false, i + 2);
            }
            let (up, step) = scalar_is_upper(pat, i);
            if up {
                return (true, i + step);
            }
            i += step;
        }
        return (false, n);
    }
    if b == b'p' || b == b'P' {
        if at + 2 < n && pat.as_bytes()[at + 2] == b'{' {
            let mut i = at + 3;
            while i < n && pat.as_bytes()[i] != b'}' {
                i += 1;
            }
            return (false, if i < n { i + 1 } else { n });
        }
        return (false, if at + 3 < n { at + 3 } else { n });
    }
    if b == b'x' || b == b'u' || b == b'U' {
        let fixed: usize = if b == b'x' {
            2
        } else if b == b'u' {
            4
        } else {
            8
        };
        if at + 2 < n && pat.as_bytes()[at + 2] == b'{' {
            let (v, end, count) = case_hex_scalar(pat, at + 3, 8);
            if count > 0 && end < n && pat.as_bytes()[end] == b'}' {
                return (scalar_is_upper_val(v), end + 1);
            }
            return (false, if end < n { end } else { n });
        }
        let (v, end, count) = case_hex_scalar(pat, at + 2, fixed);
        return (count == fixed && scalar_is_upper_val(v), end);
    }
    if case_names_no_literal(b) {
        return (false, at + 2);
    }
    let (up, step) = scalar_is_upper(pat, at + 1);
    (up, at + 1 + step)
}

/// One `[...]` class at `at`: `(has_upper_literal, next_byte)`, where `next_byte` is past
/// the closing `]` so a suppressed class still resumes outside it. Literal members count, while
/// property names, POSIX classes and nested set classes name no literal.
pub fn case_class_upper(pat: &str, at: usize) -> (bool, usize) {
    let n = pat.len();
    let mut i = at + 1;
    let mut depth: usize = 1;
    let mut found = false;
    if i < n && pat.as_bytes()[i] == b'^' {
        i += 1;
    }
    if i < n && pat.as_bytes()[i] == b']' {
        i += 1;
    }
    while i < n {
        let c = pat.as_bytes()[i];
        if c == b'\\' {
            let (up, next) = case_escape_upper(pat, i);
            if up {
                found = true;
            }
            i = next;
        } else if c == b'[' {
            let inner: u8 = if i + 1 < n { pat.as_bytes()[i + 1] } else { 0 };
            if inner == b':' || inner == b'.' || inner == b'=' {
                let mut j = i + 2;
                while j + 1 < n && !(pat.as_bytes()[j] == inner && pat.as_bytes()[j + 1] == b']') {
                    j += 1;
                }
                i = if j + 1 < n { j + 2 } else { n };
            } else {
                depth += 1;
                i += 1;
            }
        } else if c == b']' {
            depth -= 1;
            i += 1;
            if depth == 0 {
                return (found, i);
            }
        } else {
            let (up, step) = scalar_is_upper(pat, i);
            if up {
                found = true;
            }
            i += step;
        }
    }
    (found, n)
}

/// Whether `b` is an inline flag letter or the `-` that separates them.
#[inline]
pub fn case_flag_char(b: u8) -> bool {
    b == b'i'
        || b == b'm'
        || b == b's'
        || b == b'u'
        || b == b'x'
        || b == b'U'
        || b == b'R'
        || b == b'-'
}

/// Whether `pat` holds an uppercase literal that ripgrep 16.0.0's smart case sees: literals,
/// `\x`/`\u`/`\U` escapes, `\Q...\E` text and class members count regardless of inline `(?i)` or
/// `(?i:...)`, while group names, `(?#...)` comments, `(?x)` `#...\n` comments, flag letters,
/// and property names do not.
pub fn regex_has_upper_literal(pat: &str) -> bool {
    let n = pat.len();
    let mut stack: Vec<CaseScope> = Vec::new();
    let mut x_mode = false;
    let mut i: usize = 0;
    while i < n {
        let c = pat.as_bytes()[i];
        if x_mode && c == b'#' {
            let mut j = i + 1;
            while j < n && pat.as_bytes()[j] != NL {
                j += 1;
            }
            i = if j < n { j + 1 } else { n };
        } else if c == b'\\' {
            let (up, next) = case_escape_upper(pat, i);
            if up {
                return true;
            }
            i = next;
        } else if c == b'[' {
            let (up, next) = case_class_upper(pat, i);
            if up {
                return true;
            }
            i = next;
        } else if c == b')' {
            if !stack.is_empty() {
                let f = stack.pop().unwrap();
                x_mode = f.x_mode;
            }
            i += 1;
        } else if c == b'(' && i + 1 < n && pat.as_bytes()[i + 1] == b'?' {
            let kind: u8 = if i + 2 < n { pat.as_bytes()[i + 2] } else { 0 };
            if kind == b'#' {
                let mut j = i + 3;
                while j < n && pat.as_bytes()[j] != b')' {
                    j += 1;
                }
                i = if j < n { j + 1 } else { n };
            } else if kind == b'P' && i + 3 < n && pat.as_bytes()[i + 3] == b'<' {
                stack.push(CaseScope { x_mode });
                let mut j = i + 4;
                while j < n && pat.as_bytes()[j] != b'>' {
                    j += 1;
                }
                i = if j < n { j + 1 } else { n };
            } else if kind == b'<'
                && i + 3 < n
                && pat.as_bytes()[i + 3] != b'='
                && pat.as_bytes()[i + 3] != b'!'
            {
                stack.push(CaseScope { x_mode });
                let mut j = i + 3;
                while j < n && pat.as_bytes()[j] != b'>' {
                    j += 1;
                }
                i = if j < n { j + 1 } else { n };
            } else if kind == b'<' {
                stack.push(CaseScope { x_mode });
                i = if i + 4 < n { i + 4 } else { n };
            } else if case_flag_char(kind) {
                let mut j = i + 2;
                let mut negate = false;
                let mut next_x = x_mode;
                while j < n {
                    let f = pat.as_bytes()[j];
                    if f == b'-' {
                        negate = true;
                        j += 1;
                    } else if f == b'x' {
                        next_x = !negate;
                        j += 1;
                    } else if case_flag_char(f) {
                        j += 1;
                    } else {
                        break;
                    }
                }
                if j < n && pat.as_bytes()[j] == b':' {
                    stack.push(CaseScope { x_mode });
                    x_mode = next_x;
                    i = j + 1;
                } else {
                    x_mode = next_x;
                    i = if j < n { j + 1 } else { n };
                }
            } else {
                stack.push(CaseScope { x_mode });
                i = if i + 3 < n { i + 3 } else { n };
            }
        } else if c == b'(' {
            stack.push(CaseScope { x_mode });
            i += 1;
        } else {
            let (up, step) = scalar_is_upper(pat, i);
            if up {
                return true;
            }
            i += step;
        }
    }
    false
}

pub fn has_upper_literal(pat: &str, fixed: bool, engine: RegexEngine) -> bool {
    if !fixed {
        if matches!(engine, RegexEngine::Pcre2) {
            return has_upper_pcre_literal(pat);
        }
        if needs_regex(pat) {
            if matches!(engine, RegexEngine::Auto) {
                return match (|| -> Result<bool, heme_regex::Refused> {
                    Ok(heme_regex::analyze_runtime(pat)?.has_upper_literal
                        || regex_has_upper_literal(pat))
                })() {
                    Ok(v) => v,
                    Err(heme_regex::Refused { .. }) => {
                        if heme_regex::needs_pcre(pat) {
                            has_upper_pcre_literal(pat)
                        } else {
                            true
                        }
                    }
                };
            }
            return (|| -> Result<bool, heme_regex::Refused> {
                Ok(heme_regex::analyze_runtime(pat)?.has_upper_literal
                    || regex_has_upper_literal(pat))
            })()
            .unwrap_or(true);
        }
    }
    let mut i: usize = 0;
    while i < pat.len() {
        let (up, step) = scalar_is_upper(pat, i);
        if up {
            return true;
        }
        i += step;
    }
    false
}

/// Resolves the effective case-folding flag once every flag and pattern has been collected.
pub fn resolve_case(mode: CaseMode, patterns: &[String], fixed: bool, engine: RegexEngine) -> bool {
    match mode {
        CaseMode::Sensitive => false,
        CaseMode::Insensitive => true,
        CaseMode::Smart => {
            for p in patterns {
                if has_upper_literal(p, fixed, engine) {
                    return false;
                }
            }
            true
        }
    }
}

/// Joins multiple regex patterns as `(?:p1)|(?:p2)` so precedence and inline flags stay scoped.
pub fn combine_regex(patterns: &[String]) -> String {
    let mut cap: usize = 0;
    for p in patterns {
        cap += p.len() + 5;
    }
    let mut out = String::with_capacity(cap);
    for i in 0..patterns.len() {
        if i > 0 {
            out.push(b'|' as char);
        }
        out.push_str("(?:");
        out.push_str(&patterns[i]);
        out.push(b')' as char);
    }
    out
}

/// Escapes ASCII regex metacharacters while copying non-ASCII UTF-8 bytes in valid slice runs.
pub fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    let mut run_start: usize = 0;
    for i in 0..s.len() {
        let c = s.as_bytes()[i];
        if c < 128 && is_regex_meta(c) {
            if i > run_start {
                out.push_str(&s[run_start..i]);
            }
            out.push(b'\\' as char);
            out.push(c as char);
            run_start = i + 1;
        }
    }
    if run_start < s.len() {
        out.push_str(&s[run_start..]);
    }
    out
}

/// Anchors one or more patterns to match the whole line (`-x`/`--line-regexp`).
pub fn wrap_line_regexp(patterns: &[String], fixed: bool) -> String {
    let mut out = String::with_capacity(32);
    out.push_str("^(?:");
    for i in 0..patterns.len() {
        if i > 0 {
            out.push(b'|' as char);
        }
        let p = if fixed {
            escape_regex(&patterns[i])
        } else {
            patterns[i].clone()
        };
        if patterns.len() > 1 {
            out.push_str("(?:");
            out.push_str(&p);
            out.push(b')' as char);
        } else {
            out.push_str(&p);
        }
    }
    out.push_str(")$");
    out
}
