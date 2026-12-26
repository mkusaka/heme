//! Column selectors and decoded header names.
use crate::fault::{Fault, Res, bad_utf8, usage};
use crate::parse::{Dialect, Kind, Problem, Span, count_lines, record, unescape};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The first record of an input.
#[derive(Default)]
pub struct Header {
    pub data: Vec<u8>,
    pub spans: Vec<Span>,
    /// Physical line the record starts on.
    pub line: u64,
}

fn decode<'a>(data: &'a [u8], s: &Span, quote: u8) -> Cow<'a, [u8]> {
    let field = &data[s.start..s.end];
    if s.kind != Kind::Escaped {
        return field.into();
    }
    let mut out = vec![];
    unescape(field, quote, &mut out);
    out.into()
}

/// Escapes tabs, line breaks and backslashes to keep a name on one line.
pub fn escape_name(name: &[u8], out: &mut Vec<u8>) {
    for &b in name {
        match b {
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            _ => out.push(b),
        }
    }
}

fn quoted(name: &str) -> String {
    let mut out = vec![];
    escape_name(name.as_bytes(), &mut out);
    String::from_utf8(out).expect("escaping keeps UTF-8")
}

pub struct Columns<'a> {
    names: HashMap<Cow<'a, [u8]>, usize>,
    width: usize,
    named: bool,
}

impl<'a> Columns<'a> {
    pub fn new(h: &'a Header, quote: u8, named: bool) -> Self {
        let mut names = HashMap::new();
        if named {
            for (i, s) in h.spans.iter().enumerate() {
                names.entry(decode(&h.data, s, quote)).or_insert(i);
            }
        }
        Columns {
            names,
            width: h.spans.len(),
            named,
        }
    }

    fn named(&self, name: &str) -> Res<usize> {
        let shown = || quoted(name);
        if !self.named {
            return usage(format!(
                "cannot reference column '{}' by name with --no-headers",
                shown()
            ));
        }
        match self.names.get(name.as_bytes()) {
            Some(i) => Ok(*i),
            None => usage(format!("no column named '{}'", shown())),
        }
    }

    /// An unquoted selector: a name as written, a 1-based index, or a name with
    /// surrounding spaces trimmed. `spec` is the whole argument.
    fn plain(&self, spec: &str, raw: &str) -> Res<usize> {
        let name = raw.trim_matches(' ');
        if name != raw
            && let Some(i) = self.names.get(raw.as_bytes())
        {
            return Ok(*i);
        }
        if name.is_empty() {
            return usage(format!("empty column name in selector '{}'", quoted(spec)));
        }
        if !name.bytes().all(|b| b.is_ascii_digit()) {
            return self.named(name);
        }
        let Ok(n) = name.parse::<u64>() else {
            return usage(format!("column index '{name}' is too large"));
        };
        if n == 0 {
            return usage("column indices are 1-based (got 0)");
        }
        match self.width {
            0 => usage(format!("column index {n} out of range (0 columns)")),
            w if n > w as u64 => usage(format!("column index {n} out of range (1..={w})")),
            _ => Ok(n as usize - 1),
        }
    }

    /// One selector, in which commas and quotes are ordinary characters.
    pub fn one(&self, spec: &str) -> Res<usize> {
        self.plain(spec, spec)
    }

    /// A comma-separated list with CSV quoting.
    pub fn list(&self, spec: &str) -> Res<Vec<usize>> {
        if spec.is_empty() {
            return usage("empty column name in selector ''");
        }
        let d = Dialect {
            delim: b',',
            quote: b'"',
            strict: true,
            max_field: 1 << 24,
        };
        let shown = quoted(spec);
        let mut spans = vec![];
        if let Err(e) = record(spec.as_bytes(), 0, &d, 1, &mut spans) {
            return usage(match e.problem {
                Problem::UnclosedQuote => format!("unclosed quote in column selector '{shown}'"),
                Problem::BareQuote => format!(
                    "unescaped quote in column selector '{shown}' (wrap in '\"' and double inner '\"')"
                ),
                Problem::TrailingAfterQuote => {
                    format!("text after closing quote in column selector '{shown}'")
                }
                Problem::FieldTooLarge | Problem::TooManyFields => {
                    format!("column selector '{shown}' exceeds CSV limits")
                }
            });
        }
        let end = spans
            .last()
            .map(|s| s.end + usize::from(s.kind != Kind::Plain));
        if end != Some(spec.len()) {
            return usage(format!(
                "unquoted line break in column selector '{shown}' (wrap multiline names in '\"')"
            ));
        }
        spans
            .iter()
            .map(|s| {
                let text = decode(spec.as_bytes(), s, b'"');
                let text = std::str::from_utf8(&text).expect("part of a string");
                if s.kind == Kind::Plain {
                    self.plain(spec, text)
                } else {
                    self.named(text)
                }
            })
            .collect()
    }
}

/// `N<tab>name` for each column.
pub fn list_names(h: &Header, quote: u8, out: &mut Vec<u8>) {
    for (i, s) in h.spans.iter().enumerate() {
        out.extend_from_slice(format!("{}\t", i + 1).as_bytes());
        escape_name(&decode(&h.data, s, quote), out);
        out.push(b'\n');
    }
}

/// JSON keys: a repeated name becomes `name_2`, `name_3`, ..., skipping names
/// that are already taken.
pub fn unique_names(h: &Header, quote: u8) -> Res<Vec<String>> {
    let mut names = Vec::with_capacity(h.spans.len());
    for s in &h.spans {
        let name = decode(&h.data, s, quote).into_owned();
        if let Some(at) = bad_utf8(&name) {
            let before = count_lines(&h.data[..s.start]) + count_lines(&name[..at]);
            return Err(Fault::Utf8 {
                line: h.line + before,
                byte: at + 1,
            });
        }
        names.push(String::from_utf8(name).expect("just checked"));
    }
    let mut used: HashSet<String> = names.iter().cloned().collect();
    let mut next: HashMap<String, u64> = HashMap::new();
    for name in &mut names {
        let Some(n) = next.get_mut(name.as_str()) else {
            next.insert(name.clone(), 2);
            continue;
        };
        let fresh = loop {
            let candidate = format!("{name}_{n}");
            *n += 1;
            if used.insert(candidate.clone()) {
                break candidate;
            }
        };
        *name = fresh;
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(line: &str) -> Header {
        let d = Dialect {
            delim: b',',
            quote: b'"',
            strict: false,
            max_field: 1 << 24,
        };
        let mut h = Header {
            data: line.into(),
            line: 1,
            ..Header::default()
        };
        record(line.as_bytes(), 0, &d, 1, &mut h.spans).unwrap();
        h
    }

    #[test]
    fn selectors_mix_indices_names_and_quotes() {
        let h = header("id,\"a,b\",\"say \"\"hi\"\"\",2, pad ,id");
        let c = Columns::new(&h, b'"', true);
        let list = |s: &str| c.list(s).ok();
        assert_eq!(list("id,2,\"a,b\""), Some(vec![0, 1, 1]));
        assert_eq!(list("\"say \"\"hi\"\"\""), Some(vec![2]));
        // Quotes turn a number into a name.
        assert_eq!(list("\"2\", 4 "), Some(vec![3, 3]));
        assert_eq!(list(" pad "), Some(vec![4]));
        assert_eq!(list("pad"), None);
        assert_eq!(c.one("a,b").ok(), Some(1));
        for bad in [
            "",
            "0",
            "7",
            "x",
            "id,",
            "\"id",
            "i\"d",
            "id\n",
            "99999999999999999999",
        ] {
            assert_eq!(list(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn repeated_names_avoid_existing_suffixes() {
        let names = unique_names(&header("a,a,a_2,a,b"), b'"').unwrap();
        assert_eq!(names, ["a", "a_3", "a_2", "a_4", "b"]);
    }
}
