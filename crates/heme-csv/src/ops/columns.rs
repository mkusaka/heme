//! Column selectors, header names, and the plan of a projection.
use crate::fault::{Fault, Res, bad_utf8, usage};
use crate::out::Out;
use heme_csv::{self as csv, FieldSpan, Options, Problem, Quoting};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

fn decode<'a>(data: &'a [u8], s: FieldSpan, o: &Options) -> Cow<'a, [u8]> {
    if s.quoting != Quoting::Escaped {
        return s.slice(data).into();
    }
    let mut out = vec![];
    csv::unescape_into(data, o, s.start, s.end, &mut out);
    out.into()
}

/// Writes tabs, line breaks and backslashes as escapes, so that a name stays on
/// one line.
fn write_escaped(out: &mut Out, name: &[u8]) {
    for part in name.split_inclusive(|b| matches!(b, b'\\' | b'\t' | b'\n' | b'\r')) {
        let (last, text) = part.split_last().expect("a part is not empty");
        let tag = match last {
            b'\\' => b'\\',
            b'\t' => b't',
            b'\n' => b'n',
            b'\r' => b'r',
            _ => {
                out.append(part);
                continue;
            }
        };
        out.append(text);
        out.append(&[b'\\', tag]);
    }
}

fn shown(name: &str) -> String {
    let mut out = Out::default();
    write_escaped(&mut out, name.as_bytes());
    String::from_utf8_lossy(out.view()).into_owned()
}

/// `N<tab>name` for one column.
pub fn write_name(out: &mut Out, i: usize, data: &[u8], span: FieldSpan, o: &Options) {
    out.append(format!("{}\t", i + 1).as_bytes());
    write_escaped(out, &decode(data, span, o));
    out.push(b'\n');
}

/// The header a selector refers to.
#[derive(Clone, Copy)]
pub struct Header<'a> {
    pub data: &'a [u8],
    pub spans: &'a [FieldSpan],
    pub opts: &'a Options,
    /// The number of columns.
    pub width: usize,
    /// Whether the first record holds names.
    pub named: bool,
}

impl Header<'_> {
    fn find(&self, name: &str) -> Option<usize> {
        let same = |s: &FieldSpan| decode(self.data, *s, self.opts) == name.as_bytes();
        self.spans.iter().position(same)
    }

    /// The first column of every name, for long selectors.
    fn index(&self) -> HashMap<Cow<'_, [u8]>, usize> {
        let mut index = HashMap::new();
        for (i, s) in self.spans.iter().enumerate() {
            index.entry(decode(self.data, *s, self.opts)).or_insert(i);
        }
        index
    }

    fn number(&self, text: &str) -> Res<usize> {
        let Ok(n) = text.parse::<u64>() else {
            return usage(format!("column index '{text}' is too large"));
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

    /// Resolves one selector out of `spec`. `find` looks names up. An unquoted
    /// one is a name as written, a 1-based index, or a name with the spaces
    /// around it dropped.
    fn resolve(
        &self,
        spec: &str,
        raw: &str,
        quoted: bool,
        find: impl Fn(&str) -> Option<usize>,
    ) -> Res<usize> {
        let mut name = raw;
        if !quoted {
            name = raw.trim_matches(' ');
            if self.named
                && name != raw
                && let Some(i) = find(raw)
            {
                return Ok(i);
            }
            if name.is_empty() {
                return usage(format!("empty column name in selector '{}'", shown(spec)));
            }
            if name.bytes().all(|b| b.is_ascii_digit()) {
                return self.number(name);
            }
        }
        if !self.named {
            let name = shown(name);
            return usage(format!(
                "cannot reference column '{name}' by name with --no-headers"
            ));
        }
        match find(name) {
            Some(i) => Ok(i),
            None => usage(format!("no column named '{}'", shown(name))),
        }
    }

    /// One selector, in which commas and quotes are ordinary characters.
    pub fn column(&self, spec: &str) -> Res<usize> {
        self.resolve(spec, spec, false, |name| self.find(name))
    }

    /// A comma-separated list with CSV quoting.
    pub fn columns(&self, spec: &str) -> Res<Vec<usize>> {
        if spec.is_empty() {
            return usage("empty column name in selector ''");
        }
        let o = Options {
            strict_quotes: true,
            ..Options::RFC4180
        };
        let line_break = || {
            let shown = shown(spec);
            usage(format!(
                "unquoted line break in column selector '{shown}' (wrap multiline names in '\"')"
            ))
        };
        let (text, mut spans) = (spec.as_bytes(), vec![]);
        if let Err(e) = csv::parse_row(text, 0, &o, 1, &mut spans) {
            let shown = shown(spec);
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
            .map(|s| s.end + usize::from(s.quoting != Quoting::Plain));
        if end != Some(spec.len()) {
            return line_break();
        }
        let index = (self.named && spans.len() > 8 && self.spans.len() > 8).then(|| self.index());
        let find = |name: &str| match &index {
            Some(index) => index.get(name.as_bytes()).copied(),
            None => self.find(name),
        };
        let resolve = |s: &FieldSpan| {
            let name = decode(text, *s, &o);
            let name = std::str::from_utf8(&name).expect("part of a string");
            self.resolve(spec, name, s.quoting != Quoting::Plain, find)
        };
        spans.iter().map(resolve).collect()
    }
}

/// Line breaks inside of `text`, as records count them.
pub fn count_breaks(text: &[u8]) -> usize {
    let lone = |(i, b): (usize, &u8)| *b == b'\n' || *b == b'\r' && text.get(i + 1) != Some(&b'\n');
    text.iter().enumerate().filter(|x| lone(*x)).count()
}

/// The names of all columns as distinct JSON keys: a repeated name becomes
/// `name_2`, `name_3`, ..., skipping the ones already taken. Lines count from
/// the start of the record.
pub fn distinct_names(data: &[u8], spans: &[FieldSpan], o: &Options) -> Res<Vec<String>> {
    let mut names = Vec::with_capacity(spans.len());
    let first = spans.first().map_or(0, |s| s.start);
    for s in spans {
        let name = decode(data, *s, o).into_owned();
        if let Some(at) = bad_utf8(&name) {
            return Err(Fault::Utf8 {
                line: 1 + count_breaks(&data[first..s.start]) + count_breaks(&name[..at]),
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
        *name = loop {
            let candidate = format!("{name}_{n}");
            *n += 1;
            if used.insert(candidate.clone()) {
                break candidate;
            }
        };
    }
    Ok(names)
}

/// The distinct columns in input order, and for each output column its place
/// among them.
pub fn select_plan(cols: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut distinct = cols.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    let place = |c| distinct.binary_search(c).expect("a copy of the list");
    let remap = cols.iter().map(place).collect();
    (distinct, remap)
}
