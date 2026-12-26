//! Text scans that run before parsing: which dialect a pattern needs, literal line breaks in
//! PCRE-only patterns, and uppercase detection for smart case.
use super::parse::octal;

fn skip_x(p: &[u8], mut k: usize, x: bool) -> usize {
    if !x {
        return k;
    }
    while k < p.len() {
        if p[k] == b'#' {
            while k < p.len() && p[k] != b'\n' {
                k += 1;
            }
            k = (k + 1).min(p.len());
        } else if matches!(p[k], b' ' | 9..=13) {
            k += 1;
        } else {
            break;
        }
    }
    k
}

fn digits(p: &[u8], mut k: usize) -> usize {
    while p.get(k).is_some_and(u8::is_ascii_digit) {
        k += 1;
    }
    k
}

fn possessive_after(p: &[u8], at: usize, x: bool) -> bool {
    let k = skip_x(p, at, x);
    match p.get(k) {
        Some(b'*' | b'+' | b'?') => p.get(skip_x(p, k + 1, x)) == Some(&b'+'),
        Some(b'{') => {
            let mut e = digits(p, k + 1);
            if e == k + 1 {
                return false;
            }
            if p.get(e) == Some(&b',') {
                e = digits(p, e + 1);
            }
            p.get(e) == Some(&b'}') && p.get(skip_x(p, e + 1, x)) == Some(&b'+')
        }
        _ => false,
    }
}

fn rust_brace_quant(p: &[u8], at: usize, x: bool) -> bool {
    let d0 = skip_x(p, at + 1, x);
    let mut k = digits(p, d0);
    if k == d0 {
        return false;
    }
    k = skip_x(p, k, x);
    if p.get(k) == Some(&b',') {
        k = digits(p, skip_x(p, k + 1, x));
        k = skip_x(p, k, x);
    }
    p.get(k) == Some(&b'}')
}

/// The end of a `[:name:]`, `[.x.]` or `[=x=]` token at `at`.
fn posix_token(p: &[u8], at: usize) -> Option<usize> {
    let kind = *p.get(at + 1)?;
    if !matches!(kind, b':' | b'.' | b'=') {
        return None;
    }
    let mut j = at + 2;
    while j + 1 < p.len() {
        if p[j] == kind && p[j + 1] == b']' {
            return Some(j + 2);
        }
        j += 1;
    }
    None
}

/// An inline flag group at `(?`: the offset of its `:` or `)`, and the new `x` state.
fn flag_group(p: &[u8], at: usize, x: bool) -> Option<(usize, bool, bool)> {
    let (mut k, mut x, mut neg, mut saw_r) = (at, x, false, false);
    while let Some(c) = p.get(k) {
        match c {
            b':' | b')' => return (k > at).then_some((k, x, saw_r)),
            b'-' => neg = true,
            b'x' => x = !neg,
            b'R' => saw_r = true,
            b'i' | b'm' | b's' | b'U' | b'u' => {}
            _ => return None,
        }
        k += 1;
    }
    None
}

fn skip_comment(p: &[u8], mut i: usize) -> usize {
    while i < p.len() {
        match p[i] {
            b'\\' if i + 1 < p.len() => i += 2,
            b')' => return i + 1,
            _ => i += 1,
        }
    }
    i
}

/// Whether `pattern` uses syntax the default dialect refuses.
pub fn needs_pcre(pattern: &str) -> bool {
    let p = pattern.as_bytes();
    let (found, unclosed_nested) = scan(p, false, false);
    found || (unclosed_nested && scan(p, false, true).0)
}

/// Whether `-P` would read `pattern` differently from the default dialect.
pub fn pcre_only_semantics(pattern: &str) -> bool {
    scan(pattern.as_bytes(), true, false).0
}

fn scan(p: &[u8], explicit: bool, flat: bool) -> (bool, bool) {
    let n = p.len();
    let mut i = 0;
    let mut class_first: Vec<bool> = vec![];
    let mut x = false;
    let mut stack: Vec<bool> = vec![];
    let mut nested = false;
    let max_depth = if explicit { 32 } else { 250 };
    while i < n {
        let b = p[i];
        let next = p.get(i + 1).copied();
        if let Some(first) = class_first.last().copied() {
            if let (b'\\', Some(e)) = (b, next) {
                if matches!(e, b'Q' | b'E' | b'h' | b'H')
                    || (explicit
                        && matches!(
                            e,
                            b'v' | b'V' | b'<' | b'>' | b'p' | b'P' | b'w' | b'W' | b'0'..=b'9'
                        ))
                {
                    return (true, nested);
                }
                i += 2;
                *class_first.last_mut().unwrap() = false;
                continue;
            }
            if b == b'[' && next.is_some() {
                if explicit {
                    return (true, nested);
                }
                *class_first.last_mut().unwrap() = false;
                if let Some(end) = posix_token(p, i) {
                    i = end;
                    continue;
                }
                i += 1;
                if flat {
                    continue;
                }
                nested = true;
                if p.get(i) == Some(&b'^') {
                    i += 1;
                }
                class_first.push(true);
                continue;
            }
            if explicit && matches!(b, b'&' | b'-' | b'~') && next == Some(b) {
                return (true, nested);
            }
            if b == b']' && !first {
                class_first.pop();
            } else {
                *class_first.last_mut().unwrap() = false;
            }
            i += 1;
            continue;
        }
        if x && b == b'#' {
            i = skip_x(p, i, true);
            continue;
        }
        match b {
            b'$' if explicit => return (true, nested),
            b'\\' => {
                let Some(e) = next else {
                    i += 1;
                    continue;
                };
                let after = p.get(i + 2).copied();
                let hit = match e {
                    b'1'..=b'9' | b'K' | b'Z' | b'Q' | b'E' | b'h' | b'H' | b'R' | b'X' | b'G' => {
                        true
                    }
                    b'v' | b'V' | b'<' | b'>' | b'p' | b'P' | b'w' | b'W' | b'b' | b'B' => explicit,
                    b'k' => matches!(after, Some(b'<' | b'\'' | b'{')),
                    b'g' => matches!(after, Some(b'0'..=b'9' | b'+' | b'-' | b'{' | b'<' | b'\'')),
                    b'0' => explicit && matches!(after, Some(b'0'..=b'7')),
                    _ => false,
                };
                if hit {
                    return (true, nested);
                }
                i += 2;
                continue;
            }
            b'{' if explicit || !rust_brace_quant(p, i, x) => return (true, nested),
            b'*' | b'+' | b'?' if explicit && p.get(skip_x(p, i + 1, x)) == Some(&b'+') => {
                return (true, nested);
            }
            b'[' => {
                i += 1;
                if p.get(i) == Some(&b'^') {
                    i += 1;
                }
                class_first.push(true);
                continue;
            }
            b'(' => {
                if next == Some(b'?') && i + 2 < n {
                    let c3 = p.get(i + 3).copied();
                    match p[i + 2] {
                        b'=' | b'!' | b'>' | b'|' => return (true, nested),
                        b'<' if matches!(c3, Some(b'=' | b'!')) => return (true, nested),
                        b'P' if c3 == Some(b'=') => return (true, nested),
                        b'#' => {
                            i = skip_comment(p, i + 3);
                            continue;
                        }
                        _ => {}
                    }
                    if explicit
                        && p[i + 2..]
                            .iter()
                            .take_while(|c| **c != b':' && **c != b')')
                            .take_while(|c| b"-ximsUuR".contains(c))
                            .any(|c| *c == b'R')
                    {
                        return (true, nested);
                    }
                    if let Some((k, next_x, _)) = flag_group(p, i + 2, x) {
                        if p[k] == b')' {
                            x = next_x;
                        } else {
                            if stack.len() + 1 >= max_depth {
                                return (true, nested);
                            }
                            stack.push(x);
                            x = next_x;
                        }
                        i = k + 1;
                        continue;
                    }
                }
                if stack.len() + 1 >= max_depth {
                    return (true, nested);
                }
                stack.push(x);
            }
            b')' => {
                if let Some(prev) = stack.pop() {
                    x = prev;
                }
                if possessive_after(p, i + 1, x) {
                    return (true, nested);
                }
            }
            _ => {}
        }
        i += 1;
    }
    (false, nested && !class_first.is_empty())
}

fn hex(p: &[u8], at: usize, max: usize) -> (u32, usize, usize) {
    let (mut v, mut k) = (0u32, at);
    while k - at < max
        && let Some(d) = p.get(k).and_then(|c| (*c as char).to_digit(16))
    {
        v = (v << 4) | d;
        k += 1;
    }
    (v, k, k - at)
}

/// The scalar an escape at `at` names, if any, and the offset after it.
fn escape_scalar(p: &str, at: usize, in_class: bool, captures: usize) -> (usize, Option<u32>) {
    let b = p.as_bytes();
    let Some(&e) = b.get(at + 1) else {
        return (b.len(), None);
    };
    let oct = || {
        let (n, v) = octal(b, at + 1);
        (n, Some(v))
    };
    match e {
        b'0' => oct(),
        b'1'..=b'7' if in_class => oct(),
        b'1'..=b'9' => {
            let end = digits(b, at + 1);
            let n: usize = p[at + 1..end].parse().unwrap_or(usize::MAX);
            if n < 10 || e >= b'8' || n <= captures {
                (end, None)
            } else {
                oct()
            }
        }
        b'r' => (at + 2, Some(13)),
        b'n' => (at + 2, Some(10)),
        b't' => (at + 2, Some(9)),
        b'f' => (at + 2, Some(12)),
        b'v' => (at + 2, Some(11)),
        b'a' => (at + 2, Some(7)),
        b'x' | b'u' | b'U' => {
            if b.get(at + 2) == Some(&b'{') {
                let (v, k, n) = hex(b, at + 3, 8);
                if n > 0 && b.get(k) == Some(&b'}') {
                    return (k + 1, Some(v));
                }
                return (at + 2, None);
            }
            let width = match e {
                b'x' => 2,
                b'u' => 4,
                _ => 8,
            };
            let (v, k, n) = hex(b, at + 2, width);
            if n == width {
                (k, Some(v))
            } else {
                (at + 2, None)
            }
        }
        b'p' | b'P' => {
            if b.get(at + 2) == Some(&b'{') {
                let end = p[at..].find('}').map_or(b.len(), |k| at + k + 1);
                (end, None)
            } else {
                ((at + 3).min(b.len()), None)
            }
        }
        128.. => {
            let c = p[at + 1..].chars().next().unwrap();
            (at + 1 + c.len_utf8(), None)
        }
        _ if !e.is_ascii_alphanumeric() && e != b'_' => (at + 2, Some(u32::from(e))),
        _ => (at + 2, None),
    }
}

/// The first literal `\n` and `\r` a PCRE-only pattern spells outside negated classes.
pub fn literal_breaks(pat: &str) -> (Option<usize>, Option<usize>) {
    struct Frame {
        x: bool,
        reset: Option<(usize, usize)>,
    }
    let p = pat.as_bytes();
    let (mut nl, mut cr) = (None::<usize>, None::<usize>);
    let mut note = |at: usize, lo: u32, hi: u32| {
        if lo <= 10 && 10 <= hi {
            nl.get_or_insert(at);
        }
        if lo <= 13 && 13 <= hi {
            cr.get_or_insert(at);
        }
    };
    let mut x = false;
    let mut stack: Vec<Frame> = vec![];
    let mut captures = 0;
    let mut i = 0;
    while i < p.len() {
        let c = p[i];
        if x && (c == b'#' || c == b' ' || (9..=13).contains(&c)) {
            i = skip_x(p, i, true);
            continue;
        }
        match c {
            b'\\' if p.get(i + 1) == Some(&b'Q') => {
                i += 2;
                while i < p.len() {
                    if p[i..].starts_with(b"\\E") {
                        i += 2;
                        break;
                    }
                    note(i, p[i].into(), p[i].into());
                    i += 1;
                }
            }
            b'\\' => {
                let (next, sc) = escape_scalar(pat, i, false, captures);
                if let Some(v) = sc {
                    note(i, v, v);
                }
                i = next;
            }
            b'\n' | b'\r' => {
                note(i, c.into(), c.into());
                i += 1;
            }
            b'[' => {
                i += 1;
                let neg = p.get(i) == Some(&b'^');
                if neg {
                    i += 1;
                }
                let mut first = true;
                let mut prev: Option<u32> = None;
                while i < p.len() {
                    let c = p[i];
                    if c == b']' && !first {
                        i += 1;
                        break;
                    }
                    if p[i..].starts_with(b"\\E") {
                        i += 2;
                        continue;
                    }
                    if p[i..].starts_with(b"\\Q") {
                        i += 2;
                        while i < p.len() && !p[i..].starts_with(b"\\E") {
                            let ch = pat[i..].chars().next().unwrap();
                            if !neg {
                                note(i, ch as u32, ch as u32);
                            }
                            prev = Some(ch as u32);
                            first = false;
                            i += ch.len_utf8();
                        }
                        i = (i + 2).min(p.len());
                        continue;
                    }
                    first = false;
                    if c == b'['
                        && let Some(end) = posix_token(p, i)
                    {
                        prev = None;
                        i = end;
                        continue;
                    }
                    let item = |at: usize| {
                        if p[at] == b'\\' {
                            escape_scalar(pat, at, true, captures)
                        } else {
                            let ch = pat[at..].chars().next().unwrap();
                            (at + ch.len_utf8(), Some(ch as u32))
                        }
                    };
                    if c == b'-'
                        && let Some(lo) = prev
                        && p.get(i + 1).is_some_and(|n| *n != b']')
                    {
                        let (next, hi) = item(i + 1);
                        if let (false, Some(hi)) = (neg, hi) {
                            note(i, lo, hi);
                        }
                        prev = None;
                        i = next;
                        continue;
                    }
                    let (next, sc) = item(i);
                    if let (false, Some(v)) = (neg, sc) {
                        note(i, v, v);
                    }
                    prev = sc;
                    i = next;
                }
            }
            b'(' => {
                let rest = &p[i..];
                let mut reset = None;
                let old_x = x;
                if rest.starts_with(b"(?#") {
                    i = skip_comment(p, i + 3);
                    continue;
                } else if rest.starts_with(b"(?P=") {
                    i = pat[i..].find(')').map_or(p.len(), |k| i + k + 1);
                    continue;
                } else if rest.starts_with(b"(?|") {
                    reset = Some((captures, captures));
                    i += 3;
                } else if rest.starts_with(b"(?P<")
                    || (rest.starts_with(b"(?<") && !matches!(rest.get(3), Some(b'=' | b'!')))
                {
                    captures += 1;
                    i += 3;
                } else if rest.starts_with(b"(?") {
                    match flag_group(p, i + 2, x) {
                        Some((k, next_x, _)) => {
                            x = next_x;
                            i = k + 1;
                            if p[k] == b')' {
                                continue;
                            }
                        }
                        None => i += 2,
                    }
                } else {
                    captures += 1;
                    i += 1;
                }
                stack.push(Frame { x: old_x, reset });
            }
            b'|' => {
                if let Some(Frame {
                    reset: Some((base, max)),
                    ..
                }) = stack.last_mut()
                {
                    *max = (*max).max(captures);
                    captures = *base;
                }
                i += 1;
            }
            b')' => {
                if let Some(f) = stack.pop() {
                    x = f.x;
                    if let Some((_, max)) = f.reset {
                        captures = captures.max(max);
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    (nl, cr)
}

fn is_upper(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_uppercase();
    }
    c.to_uppercase().eq([c]) && !c.to_lowercase().eq([c])
}

/// Smart case under `-P`: any uppercase character that is not itself escaped.
pub fn has_upper_pcre(pat: &str) -> bool {
    let mut it = pat.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            it.next();
        } else if is_upper(c) {
            return true;
        }
    }
    false
}

pub fn has_upper_plain(pat: &str) -> bool {
    pat.chars().any(is_upper)
}

/// An escape at `at`: whether it spells an uppercase literal, and the offset after it.
fn escape_upper(pat: &str, at: usize) -> (bool, usize) {
    let p = pat.as_bytes();
    let n = p.len();
    let Some(&b) = p.get(at + 1) else {
        return (false, n);
    };
    match b {
        b'Q' => {
            let end = pat[at + 2..].find("\\E").map(|k| at + 2 + k);
            (
                has_upper_plain(&pat[at + 2..end.unwrap_or(n)]),
                end.map_or(n, |e| e + 2),
            )
        }
        b'p' | b'P' => {
            if p.get(at + 2) == Some(&b'{') {
                (false, pat[at..].find('}').map_or(n, |k| at + k + 1))
            } else {
                (false, (at + 3).min(n))
            }
        }
        b'x' | b'u' | b'U' => {
            let up = |v| char::from_u32(v).is_some_and(is_upper);
            if p.get(at + 2) == Some(&b'{') {
                let (v, k, c) = hex(p, at + 3, 8);
                if c > 0 && p.get(k) == Some(&b'}') {
                    return (up(v), k + 1);
                }
                return (false, k);
            }
            let width = match b {
                b'x' => 2,
                b'u' => 4,
                _ => 8,
            };
            let (v, k, c) = hex(p, at + 2, width);
            (c == width && up(v), k)
        }
        _ if b"dDwWsSbBAzZGKRXhHvVnrtfaeNC0123456789".contains(&b) => (false, at + 2),
        _ => {
            let c = pat[at + 1..].chars().next().unwrap();
            (is_upper(c), at + 1 + c.len_utf8())
        }
    }
}

/// Smart case for the default dialect: uppercase in literals, escapes and class members counts;
/// group names, flags, comments and property names do not.
pub fn has_upper_regex(pat: &str) -> bool {
    let p = pat.as_bytes();
    let n = p.len();
    let mut stack: Vec<bool> = vec![];
    let mut x = false;
    let mut class = 0usize;
    let mut i = 0;
    let find = |from: usize, b: char| pat[from..].find(b).map_or(n, |k| from + k + 1);
    while i < n {
        let c = pat[i..].chars().next().unwrap();
        if c == '\\' {
            let (up, next) = escape_upper(pat, i);
            if up {
                return true;
            }
            i = next;
            continue;
        }
        if class > 0 {
            match c {
                '[' => match posix_token(p, i) {
                    Some(end) => {
                        i = end;
                        continue;
                    }
                    None => class += 1,
                },
                ']' => class -= 1,
                _ if is_upper(c) => return true,
                _ => {}
            }
            i += c.len_utf8();
            continue;
        }
        match c {
            '#' if x => {
                i = find(i, '\n');
                continue;
            }
            '[' => {
                class = 1;
                i += 1;
                if p.get(i) == Some(&b'^') {
                    i += 1;
                }
                if p.get(i) == Some(&b']') {
                    i += 1;
                }
                continue;
            }
            ')' => {
                if let Some(prev) = stack.pop() {
                    x = prev;
                }
            }
            '(' if p.get(i + 1) == Some(&b'?') => {
                let rest = &p[i..];
                if rest.starts_with(b"(?#") {
                    i = find(i, ')');
                    continue;
                }
                stack.push(x);
                if rest.starts_with(b"(?P<")
                    || (rest.starts_with(b"(?<") && !matches!(rest.get(3), Some(b'=' | b'!')))
                {
                    i = find(i, '>');
                } else if let Some((k, next_x, _)) = flag_group(p, i + 2, x) {
                    x = next_x;
                    if p[k] == b')' {
                        stack.pop();
                    }
                    i = k + 1;
                } else {
                    i = (i + 3).min(n);
                    while !pat.is_char_boundary(i) {
                        i += 1;
                    }
                }
                continue;
            }
            '(' => stack.push(x),
            _ if is_upper(c) => return true,
            _ => {}
        }
        i += c.len_utf8();
    }
    false
}
