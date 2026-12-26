//! Edits that touch only the bytes of the value or entry they name.
mod container;
mod section;

use crate::cst::{self, Doc, Key, Part};
use crate::parse;
use crate::path::{self, Seg, array_index, resolve};
use crate::text::{self, Error, Fault, Spec, is_bare, normalize, raw_offset, skip_ws, stop};
use std::fmt::Write;
use std::ops::Range;

pub enum Op {
    Set {
        path: String,
        value: String,
        /// Whether `value` is text to quote rather than TOML.
        string: bool,
    },
    Del {
        path: String,
        if_exists: bool,
    },
}

#[derive(Debug, PartialEq)]
pub enum Refusal {
    Parse(Error),
    NotFound(String),
    Conflict { path: String, msg: String },
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Refusal {
        Refusal::Parse(e)
    }
}

/// Replaces `range` with `text`.
#[derive(Debug, PartialEq)]
struct Splice {
    range: Range<usize>,
    text: String,
}

fn splice(range: Range<usize>, text: impl Into<String>) -> Vec<Splice> {
    let text = text.into();
    vec![Splice { range, text }]
}

fn cut(range: Range<usize>) -> Splice {
    let text = String::new();
    Splice { range, text }
}

/// Applies `edits`, which may overlap when they only delete.
fn apply(src: &str, mut edits: Vec<Splice>) -> String {
    edits.sort_by_key(|e| (e.range.start, e.range.end));
    let added: usize = edits.iter().map(|e| e.text.len()).sum();
    let mut out = String::with_capacity(src.len() + added);
    let mut at = 0;
    for e in edits {
        if e.range.start > at {
            out.push_str(&src[at..e.range.start]);
        }
        out.push_str(&e.text);
        at = at.max(e.range.end);
    }
    out.push_str(&src[at..]);
    out
}

/// Applies `ops` in order. Every intermediate document must be valid.
pub fn edit(bytes: &[u8], ops: &[Op], spec: Spec) -> Result<String, Refusal> {
    let mut src = parse::check(bytes, spec)?.to_string();
    for op in ops {
        let edits = match op {
            Op::Set {
                path,
                value,
                string,
            } => {
                let segs = path::parse(path, spec)?;
                let value = prepare(value, *string, spec)?;
                let doc = cst::parse(&src, spec);
                section::set(&src, &doc, path, &segs, &value)?
            }
            Op::Del { path, if_exists } => {
                let segs = path::parse(path, spec)?;
                match section::del(&src, &cst::parse(&src, spec), &segs) {
                    Some(edits) => edits,
                    None if *if_exists => continue,
                    None => return Err(Refusal::NotFound(path.clone())),
                }
            }
        };
        src = apply(&src, edits);
        parse::check(src.as_bytes(), spec)?;
    }
    Ok(src)
}

/// `text` as it will stand in the document: quoted, or checked to be exactly one value.
fn prepare(text: &str, string: bool, spec: Spec) -> Result<String, Error> {
    const PROBE: &str = "_ = ";
    if string {
        let mut out = String::with_capacity(text.len() + 2);
        quote(&mut out, text);
        return Ok(out);
    }
    let value = text.trim_matches([' ', '\t']);
    let start = skip_ws(text.as_bytes(), 0);
    let fail = |at, msg| Err(Fault { at, msg }.locate(text.as_bytes()));
    if value.is_empty() {
        return fail(0, "expected a TOML value");
    }
    // As part of a document, so that everything the grammar refuses is refused here.
    if let Err(e) = parse::check(format!("{PROBE}{value}").as_bytes(), spec) {
        return fail(start + e.offset.saturating_sub(PROBE.len()), e.msg);
    }
    let lf = normalize(value);
    let raw = |at| start + raw_offset(value.as_bytes(), at);
    match parse::value_end(&lf, spec) {
        Err(f) => fail(raw(f.at), f.msg),
        Ok(end) => match skip_ws(lf.as_bytes(), end) {
            at if at == lf.len() => Ok(value.into()),
            at => fail(raw(at), "unexpected trailing content after TOML value"),
        },
    }
}

/// Appends `text` as a basic string.
fn quote(out: &mut String, text: &str) {
    let s = text.as_bytes();
    out.push('"');
    let mut run = 0;
    loop {
        let at = stop(s, run, b'"', b'\\');
        out.push_str(&text[run..at]);
        let Some(&c) = s.get(at) else { break };
        match c {
            8 => out.push_str("\\b"),
            9 => out.push_str("\\t"),
            10 => out.push_str("\\n"),
            12 => out.push_str("\\f"),
            13 => out.push_str("\\r"),
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            _ => write!(out, "\\u{c:04X}").unwrap(),
        }
        run = at + 1;
    }
    out.push('"');
}

/// `a."b c"`, quoting only what has to be.
fn dotted<'k>(keys: impl IntoIterator<Item = &'k str>) -> String {
    let mut out = String::new();
    for (i, key) in keys.into_iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        if !key.is_empty() && key.bytes().all(is_bare) {
            out.push_str(key);
        } else {
            quote(&mut out, key);
        }
    }
    out
}

fn conflict<T>(path: &str, msg: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::Conflict {
        path: path.into(),
        msg: msg.into(),
    })
}

/// The element that `seg` names in an array of `len`, or why there is none.
fn element(seg: &Seg, len: usize, path: &str) -> Result<usize, Refusal> {
    let found = match seg {
        Seg::Index(i) => resolve(*i, len).ok_or_else(|| i.to_string()),
        Seg::Key(k) => match array_index(k) {
            Some(i) if i < len => Ok(i),
            Some(i) => Err(i.to_string()),
            None => {
                return conflict(
                    path,
                    format!("cannot index array with non-integer key '{k}'"),
                );
            }
        },
    };
    found.or_else(|i| {
        conflict(
            path,
            format!("array index {i} out of bounds (length {len})"),
        )
    })
}

fn try_element(seg: &Seg, len: usize) -> Option<usize> {
    match seg {
        Seg::Index(i) => resolve(*i, len),
        Seg::Key(k) => array_index(k).filter(|i| *i < len),
    }
}

/// The names of `segs`, which must not hold an index.
fn names<'s>(segs: &'s [Seg], path: &str) -> Result<Vec<&'s str>, Refusal> {
    let name = |seg: &'s Seg| match seg {
        Seg::Key(k) => Ok(k.as_str()),
        Seg::Index(i) => conflict(
            path,
            format!("cannot create array element [{i}] under non-existent container"),
        ),
    };
    segs.iter().map(name).collect()
}

/// How the keys of an entry relate to the path looked for.
#[derive(PartialEq, Debug)]
enum Fit {
    Same,
    /// The path goes on below the entry.
    Above,
    /// The entry is inside the table that the path names.
    Below,
    None,
}

fn fit(keys: &[Key], segs: &[Seg]) -> Fit {
    let same = |(k, s): (&Key, &Seg)| matches!(s, Seg::Key(name) if *name == k.name);
    if !keys.iter().zip(segs).all(same) {
        return Fit::None;
    }
    match keys.len().cmp(&segs.len()) {
        std::cmp::Ordering::Less => Fit::Above,
        std::cmp::Ordering::Equal => Fit::Same,
        std::cmp::Ordering::Greater => Fit::Below,
    }
}

/// The number of leading `segs` that spell `addr`. With `short`, the path may end inside `addr`.
fn address(doc: &Doc, addr: &[Part], segs: &[Seg], short: bool) -> Option<usize> {
    let mut n = 0;
    let end = |n| if short { Some(n) } else { None };
    for (i, part) in addr.iter().enumerate() {
        match segs.get(n) {
            None => return end(n),
            Some(Seg::Key(k)) if *k == part.key => n += 1,
            Some(_) => return None,
        }
        if let Some(want) = part.index {
            let Some(seg) = segs.get(n) else {
                return end(n);
            };
            let holds = |path: &[Part]| {
                path.len() == i + 1 && path[..i] == addr[..i] && path[i].key == part.key
            };
            let len = doc.arrays.iter().find(|a| holds(&a.0)).map_or(0, |a| a.1);
            if try_element(seg, len) != Some(want) {
                return None;
            }
            n += 1;
        }
    }
    Some(n)
}

// Line geometry.

fn line_start(s: &[u8], at: usize) -> usize {
    memchr::memrchr(b'\n', &s[..at]).map_or(0, |n| n + 1)
}

/// The end of the line that holds `at`, with its line ending.
fn line_end(s: &[u8], at: usize) -> usize {
    memchr::memchr(b'\n', &s[at..]).map_or(s.len(), |n| at + n + 1)
}

fn without_newline(s: &[u8], end: usize) -> usize {
    let s = &s[..end];
    let cut = s.strip_suffix(b"\r\n").or_else(|| s.strip_suffix(b"\n"));
    cut.unwrap_or(s).len()
}

/// The end of the line that holds `at`, without its line ending.
fn content_end(s: &[u8], at: usize) -> usize {
    without_newline(s, line_end(s, at))
}

/// Whether there are only spaces and tabs from `from` to `to`.
fn blank(s: &[u8], from: usize, to: usize) -> bool {
    from >= to || s[from..to].iter().all(|c| matches!(c, b' ' | b'\t'))
}

/// The indentation of the line that holds `at`.
fn indent(s: &[u8], at: usize) -> Range<usize> {
    let start = line_start(s, at);
    start..text::skip_ws(s, start)
}

/// The start of the line that ends at `end`, if it is blank.
fn blank_line_before(s: &[u8], end: usize) -> Option<usize> {
    let content = without_newline(s, end);
    let start = if content < end {
        line_start(s, content)
    } else {
        end
    };
    (start < end && blank(s, start, content)).then_some(start)
}

/// Widens a deleted line by the blank line after it when there is also one before it.
fn with_blank(s: &[u8], line: Range<usize>) -> Range<usize> {
    if line.start > 0 && line.end < s.len() {
        let next = line_end(s, line.end);
        if blank_line_before(s, line.start).is_some()
            && blank(s, line.end, without_newline(s, next))
        {
            return line.start..next;
        }
    }
    line
}
