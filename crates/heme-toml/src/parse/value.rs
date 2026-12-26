//! The exact value parser (`parse/value.blood`). It builds values and words every error; the
//! fast scanners fall back to it.
use super::document::pair;
use super::tree::{Doc, Focus, ROOT, Seek};
use super::{MAX_DEPTH, Outcome, Source};
use crate::lex::{Kind, Scalar, float, key, scalar, string_value};
use crate::text::{Spec, bare_end, fault, is_bare, skip_ws, stop};
use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq)]
pub enum Value<'a> {
    Str(Cow<'a, str>),
    Int(i64),
    Float(f64),
    Bool(bool),
    Time { raw: Cow<'a, str>, kind: Kind },
    Array(Vec<Value<'a>>),
    Table(Vec<(Cow<'a, str>, Value<'a>)>),
}

impl Value<'_> {
    pub fn is_composite(&self) -> bool {
        matches!(self, Value::Array(_) | Value::Table(_))
    }
}

/// Inline tables with more keys, or with dotted keys, are read as a document of their own.
const SMALL_TABLE: usize = 32;
const TOO_DEEP: &str = "value nests deeper than 64 levels";
const INLINE_END: &str = "unterminated inline table";

/// The end of the single value at the start of `text`.
pub fn value_end(text: &str, spec: Spec) -> Outcome<usize> {
    let mut at = 0;
    value(Source::new(text, spec), &mut at, false, 0)?;
    Ok(at)
}

/// The end of the comment at `at`.
pub fn comment(s: &[u8], at: usize) -> Outcome<usize> {
    let mut i = at + 1;
    loop {
        i = stop(s, i, b'\n', b'\n');
        match s.get(i) {
            Some(b'\t') => i += 1,
            None | Some(b'\n') => return Ok(i),
            Some(_) => return fault(i, "control character in a comment"),
        }
    }
}

/// Skips spaces, newlines and comments.
#[inline]
pub fn skip_lines(s: &[u8], mut at: usize) -> Outcome<usize> {
    loop {
        match s.get(at) {
            Some(b' ' | b'\t' | b'\n') => at += 1,
            Some(b'#') => at = comment(s, at)?,
            _ => return Ok(at),
        }
    }
}

/// Reads the value at `at`. Without `keep` it is only checked, and an empty value stands in.
pub fn value<'a>(src: Source<'a>, at: &mut usize, keep: bool, depth: usize) -> Outcome<Value<'a>> {
    if depth > MAX_DEPTH {
        return fault(*at, TOO_DEEP);
    }
    let start = *at;
    match src.s.get(start) {
        None => fault(start, "expected a value"),
        Some(b'[') => array(src, at, keep, depth),
        Some(b'{') => inline(src, at, keep, depth),
        Some(b'"' | b'\'') => {
            let (text, end) = string_value(src.text, start, src.spec)?;
            *at = end;
            Ok(Value::Str(if keep { text } else { "".into() }))
        }
        Some(_) => {
            let (token, end) = scalar(src.s, start, src.spec)?;
            *at = end;
            let text = &src.text[start..end];
            Ok(match token {
                Scalar::Bool(b) => Value::Bool(b),
                Scalar::Int(i) => Value::Int(i),
                Scalar::Special(x) => Value::Float(x),
                Scalar::Decimal(under) if keep => Value::Float(float(text, under)),
                Scalar::Decimal(_) => Value::Float(0.0),
                Scalar::Time { kind, seconds_at } => Value::Time {
                    raw: match seconds_at.checked_sub(start) {
                        Some(n) if keep => format!("{}:00{}", &text[..n], &text[n..]).into(),
                        _ => text.into(),
                    },
                    kind,
                },
            })
        }
    }
}

/// Consumes the opening bracket or the separator before the next element. False at the end,
/// which may follow a trailing comma.
#[inline(always)]
pub fn array_next(s: &[u8], at: &mut usize, first: bool) -> Outcome<bool> {
    const END: &str = "unterminated array";
    if !first {
        *at = skip_lines(s, *at)?;
        match s.get(*at) {
            Some(b',') => {}
            Some(b']') => {
                *at += 1;
                return Ok(false);
            }
            None => return fault(*at, END),
            Some(_) => return fault(*at, "expected ',' or ']' in an array"),
        }
    }
    *at = skip_lines(s, *at + 1)?;
    match s.get(*at) {
        None => fault(*at, END),
        Some(b']') => {
            *at += 1;
            Ok(false)
        }
        Some(_) => Ok(true),
    }
}

fn array<'a>(src: Source<'a>, at: &mut usize, keep: bool, depth: usize) -> Outcome<Value<'a>> {
    if depth >= MAX_DEPTH {
        return fault(*at, TOO_DEEP);
    }
    let mut items = Vec::new();
    let mut first = true;
    while array_next(src.s, at, first)? {
        first = false;
        let item = value(src, at, keep, depth + 1)?;
        if keep {
            items.push(item);
        }
    }
    Ok(Value::Array(items))
}

#[inline(always)]
fn inline_space(src: Source, at: usize) -> Outcome<usize> {
    match src.spec {
        Spec::V1_0 => Ok(skip_ws(src.s, at)),
        Spec::V1_1 => skip_lines(src.s, at),
    }
}

/// Consumes `{`. False when the table is empty.
#[inline(always)]
pub fn inline_start(src: Source, at: &mut usize, depth: usize) -> Outcome<bool> {
    if depth >= MAX_DEPTH {
        return fault(*at, TOO_DEEP);
    }
    *at = inline_space(src, *at + 1)?;
    match src.s.get(*at) {
        None => fault(*at, INLINE_END),
        Some(b'}') => {
            *at += 1;
            Ok(false)
        }
        Some(_) => Ok(true),
    }
}

/// Consumes what follows an entry. True at the end of the table.
#[inline(always)]
pub fn inline_separator(src: Source, at: &mut usize) -> Outcome<bool> {
    let old = src.spec == Spec::V1_0;
    *at = inline_space(src, *at)?;
    match src.s.get(*at) {
        Some(b',') => {}
        Some(b'}') => {
            *at += 1;
            return Ok(true);
        }
        None => return fault(*at, INLINE_END),
        Some(_) if old => {
            let msg = "inline tables must stay on one line and end with '}'";
            return fault(*at, msg);
        }
        Some(_) => return fault(*at, "expected ',' or '}' in an inline table"),
    }
    *at = inline_space(src, *at + 1)?;
    match src.s.get(*at) {
        None => fault(*at, INLINE_END),
        Some(b'}') if old => fault(*at, "an inline table cannot have a trailing comma"),
        Some(b'}') => {
            *at += 1;
            Ok(true)
        }
        Some(b'\n') if old => fault(*at, "inline tables must stay on one line"),
        Some(_) => Ok(false),
    }
}

/// Reads the entries from `at` on into `doc`, which holds the ones before.
pub fn inline_rest<'a>(src: Source<'a>, at: &mut usize, doc: &mut Doc<'a, '_>) -> Outcome<()> {
    loop {
        pair(src, at, doc, true)?;
        if inline_separator(src, at)? {
            return Ok(());
        }
    }
}

fn inline<'a>(src: Source<'a>, at: &mut usize, keep: bool, depth: usize) -> Outcome<Value<'a>> {
    if !inline_start(src, at, depth)? {
        return Ok(Value::Table(Vec::new()));
    }
    if !keep {
        let mut doc = Doc::new(0, Focus::Skip, Focus::Keep, &[], false);
        doc.header_depth = depth + 1;
        inline_rest(src, at, &mut doc)?;
        return Ok(Value::Table(Vec::new()));
    }
    let mut entries: Vec<(Cow<str>, Value)> = Vec::with_capacity(4);
    loop {
        let start = *at;
        let (name, end) = if src.s.get(start).is_some_and(|b| is_bare(*b)) {
            let end = bare_end(src.s, start);
            (Cow::Borrowed(&src.text[start..end]), end)
        } else {
            key(src.text, start, src.spec)?
        };
        let equals = skip_ws(src.s, end);
        if src.s.get(equals) != Some(&b'=') || entries.len() >= SMALL_TABLE {
            let mut doc = Doc::new(0, Focus::Keep, Focus::Keep, &[], false);
            doc.header_depth = depth + 1;
            for (name, value) in entries {
                doc.adopt(src.s, name, value);
            }
            inline_rest(src, at, &mut doc)?;
            return Ok(doc.materialize(src.text, ROOT));
        }
        *at = skip_ws(src.s, equals + 1);
        let value = value(src, at, true, depth + 1)?;
        if entries.iter().any(|e| e.0 == name) {
            return fault(start, "duplicate key");
        }
        entries.push((name, value));
        if inline_separator(src, at)? {
            return Ok(Value::Table(entries));
        }
    }
}

/// Reads the value at `at` and follows `path` into it. Returns also whether it is composite.
/// Array elements off the path are only checked.
pub fn select_closed<'a>(
    src: Source<'a>,
    at: &mut usize,
    depth: usize,
    path: &[Seek],
) -> Outcome<(bool, Option<Value<'a>>)> {
    let Some((seek, rest)) = path.split_first().filter(|_| src.s.get(*at) == Some(&b'[')) else {
        let value = value(src, at, true, depth)?;
        let composite = value.is_composite();
        return Ok((composite, follow(value, path)));
    };
    if depth >= MAX_DEPTH {
        return fault(*at, TOO_DEEP);
    }
    let target = match seek {
        Seek::Key { index, .. } => *index,
        Seek::Index(i) => Some(*i),
        Seek::Last => None,
    };
    let mut last = None;
    let mut hit = None;
    let mut index = 0;
    while array_next(src.s, at, index == 0)? {
        last = Some(*at);
        let keep = target == Some(index);
        let item = value(src, at, keep, depth + 1)?;
        if keep {
            hit = Some(item);
        }
        index += 1;
    }
    if let (Seek::Last, Some(mut from)) = (seek, last) {
        let (_, hit) = select_closed(src, &mut from, depth + 1, rest)?;
        return Ok((true, hit));
    }
    Ok((true, hit.and_then(|v| follow(v, rest))))
}

fn follow<'a>(value: Value<'a>, path: &[Seek]) -> Option<Value<'a>> {
    let mut path = path.iter();
    path.try_fold(value, |at, seek| match (at, seek) {
        (Value::Array(mut items), seek) => {
            let i = match seek {
                Seek::Key { index, .. } => (*index)?,
                Seek::Index(i) => *i,
                Seek::Last => items.len().checked_sub(1)?,
            };
            (i < items.len()).then(|| items.swap_remove(i))
        }
        (Value::Table(entries), Seek::Key { name, .. }) => {
            let hit = entries.into_iter().find(|e| e.0 == *name);
            hit.map(|e| e.1)
        }
        _ => None,
    })
}
