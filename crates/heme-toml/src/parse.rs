//! The document reader (`pkg/toml/parse`): checks a document, and writes it or a part of it as
//! JSON or returns a part of it as a value, all in one pass.
mod document;
mod fast;
mod flat;
#[cfg(test)]
pub mod testing;
mod tree;
mod value;

use crate::json;
use crate::path::{Seg, array_index, resolve};
use crate::text::{Error, Fault, Spec, ascii_and_cr, normalize, raw_offset};
use tree::{Child, Doc, Focus, Seek, Selected};
pub use value::{Value, value_end};

pub const MAX_DEPTH: usize = 64;

type Outcome<T> = Result<T, Fault>;

/// What the scanners do with the values they pass.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Check,
    Json,
    Tagged,
}

impl Mode {
    fn json(tagged: bool) -> Mode {
        if tagged { Mode::Tagged } else { Mode::Json }
    }
}

/// Text and the version it follows. Line endings are LF.
#[derive(Clone, Copy)]
struct Source<'a> {
    text: &'a str,
    s: &'a [u8],
    spec: Spec,
}

impl<'a> Source<'a> {
    fn new(text: &'a str, spec: Spec) -> Source<'a> {
        let s = text.as_bytes();
        Source { text, s, spec }
    }
}

/// `bytes` as text, and whether it holds a carriage return.
fn decode(bytes: &[u8]) -> Result<(&str, bool), Error> {
    let (high, cr) = ascii_and_cr(bytes);
    if !high {
        // SAFETY: ASCII is valid UTF-8.
        return Ok((unsafe { std::str::from_utf8_unchecked(bytes) }, cr));
    }
    let text = std::str::from_utf8(bytes).map_err(|e| {
        let at = crate::cli::first_bad(bytes, e);
        let msg = "input is not valid UTF-8";
        Fault { at, msg }.locate(bytes)
    })?;
    Ok((text, cr))
}

/// Runs `read` on `raw` with LF line endings, and puts an error at its place in `raw`.
fn with_lf<T>(raw: &str, cr: bool, read: impl FnOnce(&str) -> Outcome<T>) -> Result<T, Error> {
    if !cr {
        return read(raw).map_err(|f| f.locate(raw.as_bytes()));
    }
    let text = normalize(raw);
    read(&text).map_err(|f| {
        let mut e = f.locate(text.as_bytes());
        e.offset = raw_offset(raw.as_bytes(), e.offset);
        e
    })
}

/// Checks `bytes`. Returns them as text, and whether they hold a carriage return.
pub fn check(bytes: &[u8], spec: Spec) -> Result<(&str, bool), Error> {
    let (raw, cr) = decode(bytes)?;
    check_text(raw, cr, spec)?;
    Ok((raw, cr))
}

/// `check` for what is known to be UTF-8.
pub fn check_text(raw: &str, cr: bool, spec: Spec) -> Result<(), Error> {
    with_lf(raw, cr, |text| {
        let mut out = Vec::new();
        let doc = Doc::new(text.len(), Focus::Skip, Focus::Keep, &[], false);
        document::read(Source::new(text, spec), doc, &mut out).map(|_| ())
    })
}

/// Appends the document to `out`, which stays as it was when the document is invalid.
pub fn to_json(bytes: &[u8], spec: Spec, tagged: bool, out: &mut Vec<u8>) -> Result<(), Error> {
    let (raw, cr) = decode(bytes)?;
    let saved = out.len();
    let result = with_lf(raw, cr, |text| {
        let doc = Doc::new(text.len(), Focus::Json, Focus::Json, &[], tagged);
        let (doc, streamed) = document::read(Source::new(text, spec), doc, out)?;
        if !streamed {
            out.reserve(text.len() * if tagged { 3 } else { 1 });
            doc.node_json(tree::ROOT, out);
        }
        Ok(())
    });
    if result.is_err() {
        out.truncate(saved);
    }
    result
}

/// How a path is followed while the document is read.
enum Plan {
    /// Nothing can match.
    Impossible,
    Stream(Vec<Seek>),
    /// Indices from the end need the whole document.
    Materialize,
}

fn plan(path: &[Seg]) -> Plan {
    let mut negative = 0;
    for seg in path {
        match seg {
            Seg::Index(i64::MIN) => return Plan::Impossible,
            Seg::Index(i) if *i < 0 => negative += if *i == -1 { 1 } else { 2 },
            _ => {}
        }
    }
    // Only the last element can be followed without knowing the length.
    if negative > 1 {
        return Plan::Materialize;
    }
    let seek = |seg: &Seg| match seg {
        Seg::Key(name) => Seek::Key {
            name: name.clone(),
            index: array_index(name).filter(|i| i64::try_from(*i).is_ok()),
        },
        Seg::Index(-1) => Seek::Last,
        Seg::Index(i) => Seek::Index(usize::try_from(*i).unwrap_or(usize::MAX)),
    };
    Plan::Stream(path.iter().map(seek).collect())
}

/// Appends the value at `path` to `out`; false when there is none. No path is the document.
pub fn select_json(
    bytes: &[u8],
    path: &[Seg],
    spec: Spec,
    tagged: bool,
    out: &mut Vec<u8>,
) -> Result<bool, Error> {
    if path.is_empty() {
        return to_json(bytes, spec, tagged, out).map(|()| true);
    }
    let (raw, cr) = decode(bytes)?;
    let segs = match plan(path) {
        Plan::Impossible => return check_text(raw, cr, spec).map(|()| false),
        Plan::Stream(segs) => segs,
        Plan::Materialize => {
            return with_lf(raw, cr, |text| {
                let doc = Doc::new(text.len(), Focus::Keep, Focus::Keep, &[], false);
                let src = Source::new(text, spec);
                let (mut doc, _) = document::read(src, doc, &mut Vec::new())?;
                let root = doc.materialize(text, tree::ROOT);
                let hit = select(root, path);
                if let Some(value) = &hit {
                    json::write(out, value, tagged);
                }
                Ok(hit.is_some())
            });
        }
    };
    with_lf(raw, cr, |text| {
        // Tagged output is made from values, as strings may need another spelling.
        let hit = if tagged { Focus::Keep } else { Focus::Json };
        let doc = Doc::new(text.len(), Focus::Seek(0), hit, &segs, false);
        let (mut doc, _) = document::read(Source::new(text, spec), doc, &mut Vec::new())?;
        match doc.selected.take() {
            None => return Ok(false),
            Some(Selected::Closed(value)) => json::write(out, &value, tagged),
            Some(Selected::Json) => out.extend_from_slice(&doc.selected_json),
            Some(Selected::Open(child)) if tagged => {
                let value = doc.materialize_child(text, child);
                json::write(out, &value, tagged);
            }
            Some(Selected::Open(Child::Table(id))) => doc.node_json(id, out),
            Some(Selected::Open(Child::Array(id))) => doc.array_json(id, out),
        }
        Ok(true)
    })
}

/// The value at `path` in a complete value.
fn select<'a>(root: Value<'a>, path: &[Seg]) -> Option<Value<'a>> {
    let mut path = path.iter();
    path.try_fold(root, |at, seg| match (at, seg) {
        (Value::Array(mut items), seg) => {
            let i = match seg {
                Seg::Index(i) => resolve(*i, items.len())?,
                Seg::Key(k) => array_index(k).filter(|i| *i < items.len())?,
            };
            Some(items.swap_remove(i))
        }
        (Value::Table(entries), Seg::Key(k)) => {
            let hit = entries.into_iter().find(|e| e.0 == *k);
            hit.map(|e| e.1)
        }
        _ => None,
    })
}

/// Whether `text` is one plain scalar, which can stand wherever a value can.
pub fn is_simple(text: &[u8]) -> bool {
    let mut at = 0;
    fast::kept_scalar(text, &mut at, tree::Key::safe(0, 0)).is_some() && at == text.len()
}
