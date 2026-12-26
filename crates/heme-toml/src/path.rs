//! Query and edit paths: `a."b.c".0`, `items[-1].name`.
use crate::lex::key;
use crate::text::{Error, Fault, Spec, fault, skip_ws};

const MAX_SEGMENTS: usize = 65;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Seg {
    Key(String),
    /// `[i]`, counted from the end when negative.
    Index(i64),
}

/// The offset that `index` stands for in an array of `len` elements.
pub fn resolve(index: i64, len: usize) -> Option<usize> {
    let i = if index < 0 {
        i64::try_from(len).ok()?.checked_add(index)?
    } else {
        index
    };
    usize::try_from(i).ok().filter(|i| *i < len)
}

/// A key that also works as an array index: a decimal without sign or leading zero.
pub fn array_index(key: &str) -> Option<usize> {
    let canonical =
        key.starts_with(|c: char| c.is_ascii_digit()) && (key == "0" || !key.starts_with('0'));
    if canonical { key.parse().ok() } else { None }
}

/// Parses `[i]` at `at` and returns the index and its end.
fn bracket(s: &[u8], at: usize) -> Result<(i64, usize), Fault> {
    let mut i = skip_ws(s, at + 1);
    if i >= s.len() {
        return fault(i, "expected an array index after '['");
    }
    let sign = i;
    let negative = s[i] == b'-';
    if negative {
        i += 1;
        if i >= s.len() {
            return fault(i, "expected a digit after '-' in array index");
        }
    }
    let start = i;
    while s.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if i == start {
        return fault(start, "expected an integer array index");
    }
    if s[start] == b'0' {
        if negative {
            return fault(sign, "negative zero is not a valid array index");
        }
        if i > start + 1 {
            return fault(start, "array index cannot have a leading zero");
        }
    }
    let digits = s[start..i].iter().map(|d| i64::from(d - b'0'));
    let value = digits
        .clone()
        .try_fold(0i64, |v, d| v.checked_mul(10)?.checked_add(d));
    let Some(value) = value else {
        // A magnitude that does not even fit 64 bits is reported at its digits.
        let fits = digits
            .clone()
            .try_fold(0u64, |v, d| v.checked_mul(10)?.checked_add(d as u64));
        let at = if fits.is_some() { sign } else { start };
        return fault(at, "array index out of range");
    };
    i = skip_ws(s, i);
    if s.get(i) != Some(&b']') {
        return fault(i, "expected ']' after array index");
    }
    Ok((if negative { -value } else { value }, i + 1))
}

/// Parses segments until something other than `.` or `[`; returns the end of the last segment
/// and where parsing stopped.
fn segments(text: &str, spec: Spec) -> Result<(Vec<Seg>, usize, usize), Fault> {
    let s = text.as_bytes();
    let mut segs = Vec::new();
    let mut at = 0;
    loop {
        at = skip_ws(s, at);
        // `+0` is a key that never matches, not a malformed path.
        let digits = s[at..].iter().skip(1).take_while(|c| c.is_ascii_digit());
        let digits = digits.count();
        if s.get(at) == Some(&b'+') && digits > 0 {
            let end = at + 1 + digits;
            segs.push(Seg::Key(text[at..end].into()));
            at = end;
        } else {
            let (name, end) = key(text, at, spec)?;
            segs.push(Seg::Key(name.into_owned()));
            at = end;
        }
        let end = loop {
            if segs.len() > MAX_SEGMENTS {
                return fault(at, "path is too deep");
            }
            let end = at;
            at = skip_ws(s, at);
            if s.get(at) != Some(&b'[') {
                break end;
            }
            let (index, next) = bracket(s, at)?;
            segs.push(Seg::Index(index));
            at = next;
        };
        if s.get(at) != Some(&b'.') {
            return Ok((segs, end, at));
        }
        at += 1;
    }
}

pub fn parse(text: &str, spec: Spec) -> Result<Vec<Seg>, Error> {
    let end = |(segs, _, at)| match at == text.len() {
        true => Ok(segs),
        false => fault(at, "expected '.' between path segments"),
    };
    let segs = segments(text, spec).and_then(end);
    segs.map_err(|f| f.locate(text.as_bytes()))
}

/// Splits `PATH=VALUE` at the `=` after the path, which may itself hold quoted `=`.
pub fn split_assignment(text: &str, spec: Spec) -> Result<(&str, &str), Error> {
    let split = segments(text, spec).and_then(|(_, end, at)| match text.as_bytes().get(at) {
        Some(b'=') => Ok((&text[..end], &text[at + 1..])),
        _ => fault(at, "expected '=' between path and value (PATH=VALUE)"),
    });
    split.map_err(|f| f.locate(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignments_split_after_quoted_keys_and_brackets() {
        let split = |t| split_assignment(t, Spec::V1_1).unwrap();
        assert_eq!(split("\"a=b\" . c [ 1 ] = 2"), ("\"a=b\" . c [ 1 ]", " 2"));
        assert_eq!(split("a.+0=x=y"), ("a.+0", "x=y"));
    }

    #[test]
    fn negative_indices_count_from_the_end() {
        assert_eq!(resolve(-1, 3), Some(2));
        assert_eq!(resolve(-4, 3), None);
        assert_eq!(resolve(i64::MIN, 3), None);
        assert_eq!(array_index("01"), None);
        assert_eq!(array_index("10"), Some(10));
    }
}
