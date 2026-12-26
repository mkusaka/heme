//! Values and documents as the tests look at them.
use super::tree::Selected;
use super::{Plan, Source, Value, document, plan, with_lf};
use crate::path::Seg;
use crate::text::{Error, Spec};

pub use super::fast::kept_scalar;
pub use super::tree::{Child, Doc, Focus, Key, Node, ROOT, Seek};

/// `v` on its own.
fn own(v: Value) -> Value<'static> {
    match v {
        Value::Str(s) => Value::Str(s.into_owned().into()),
        Value::Int(i) => Value::Int(i),
        Value::Float(x) => Value::Float(x),
        Value::Bool(b) => Value::Bool(b),
        Value::Time { raw, kind } => Value::Time {
            raw: raw.into_owned().into(),
            kind,
        },
        Value::Array(items) => Value::Array(items.into_iter().map(own).collect()),
        Value::Table(entries) => Value::Table(
            entries
                .into_iter()
                .map(|(k, v)| (k.into_owned().into(), own(v)))
                .collect(),
        ),
    }
}

/// The whole document as a value.
pub fn value_of(bytes: &[u8], spec: Spec) -> Result<Value<'static>, Error> {
    let (raw, cr) = super::decode(bytes)?;
    with_lf(raw, cr, |text| {
        let doc = Doc::new(text.len(), Focus::Keep, Focus::Keep, &[], false);
        let (mut doc, _) = document::read(Source::new(text, spec), doc, &mut Vec::new())?;
        Ok(own(doc.materialize(text, ROOT)))
    })
}

/// What `select_json` finds, before it is written.
pub fn select_value(
    bytes: &[u8],
    path: &[Seg],
    spec: Spec,
) -> Result<Option<Value<'static>>, Error> {
    let Some(Plan::Stream(path)) = (!path.is_empty()).then(|| plan(path)) else {
        return Ok(select(value_of(bytes, spec)?, path));
    };
    let (raw, cr) = super::decode(bytes)?;
    with_lf(raw, cr, |text| {
        let doc = Doc::new(text.len(), Focus::Seek(0), Focus::Keep, &path, false);
        let (mut doc, _) = document::read(Source::new(text, spec), doc, &mut Vec::new())?;
        Ok(match doc.selected.take() {
            Some(Selected::Closed(v)) => Some(own(v)),
            Some(Selected::Open(child)) => Some(own(doc.materialize_child(text, child))),
            Some(Selected::Json) => panic!("JSON was not asked for"),
            None => None,
        })
    })
}

/// The value at `path` in `root`.
pub fn select(root: Value<'static>, path: &[Seg]) -> Option<Value<'static>> {
    super::select(root, path)
}

/// `text` as the reader leaves it.
pub fn raw_doc<'a, 'p>(
    text: &'a str,
    focus: Focus,
    hit: Focus,
    path: &'p [Seek],
    tagged: bool,
) -> Doc<'a, 'p> {
    let doc = Doc::new(text.len(), focus, hit, path, tagged);
    let src = Source::new(text, Spec::V1_1);
    match document::read(src, doc, &mut Vec::new()) {
        Ok((doc, _)) => doc,
        Err(f) => panic!("{}: {}", f.at, f.msg),
    }
}

/// The tables and arrays that a field leads to.
pub fn open_child(doc: &Doc, node: usize, i: usize) -> Child {
    use super::tree::Tag;
    let f = doc.nodes[node].fields[i];
    match f.tag() {
        Tag::Table => Child::Table(f.number()),
        Tag::Array => Child::Array(f.number()),
        other => panic!("{other:?} is closed"),
    }
}
