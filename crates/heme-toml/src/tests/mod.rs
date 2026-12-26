//! Blood's own tests, one Rust test for each, with the same inputs and assertions.
mod args;
mod btoml;
mod cli_path_fidelity;
mod edit_fmt;
mod model;
mod rules;
mod tape;
mod toml;
pub mod world;

use crate::edit::{self, Op, Refusal};
use crate::fmt::{self, Style};
use crate::lex::Kind;
use crate::parse::{self, testing};
use crate::path::{self, Seg};
use crate::text::{Error, Spec};
use crate::{json, parse::testing::value_of};

type Value = parse::Value<'static>;

// The functions of `pkg/toml` by the names its tests use. Without a version they follow TOML 1.1.

fn parse(text: impl AsRef<[u8]>) -> Result<Value, Error> {
    value_of(text.as_ref(), Spec::V1_1)
}

fn parse_with(text: impl AsRef<[u8]>, spec: Spec) -> Result<Value, Error> {
    value_of(text.as_ref(), spec)
}

fn check(text: impl AsRef<[u8]>) -> Result<(), Error> {
    check_with(text, Spec::V1_1)
}

fn check_with(text: impl AsRef<[u8]>, spec: Spec) -> Result<(), Error> {
    parse::check(text.as_ref(), spec).map(|_| ())
}

fn encode_json(v: &Value, tagged: bool) -> String {
    let mut out = Vec::new();
    json::write(&mut out, v, tagged);
    String::from_utf8(out).unwrap()
}

/// The document as JSON, straight from the text.
fn to_json(text: impl AsRef<[u8]>, spec: Spec, tagged: bool) -> Result<String, Error> {
    let mut out = Vec::new();
    parse::to_json(text.as_ref(), spec, tagged, &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

fn json_of(text: impl AsRef<[u8]>) -> String {
    to_json(text, Spec::V1_1, false).unwrap()
}

fn tagged_json_of(text: impl AsRef<[u8]>) -> String {
    to_json(text, Spec::V1_1, true).unwrap()
}

/// The selected part as JSON, straight from the text.
fn select_json(text: impl AsRef<[u8]>, segs: &[Seg], spec: Spec) -> Result<Option<String>, Error> {
    let mut out = Vec::new();
    let found = parse::select_json(text.as_ref(), segs, spec, false, &mut out)?;
    assert!(found || out.is_empty());
    Ok(found.then(|| String::from_utf8(out).unwrap()))
}

fn select_segments(text: impl AsRef<[u8]>, segs: &[Seg]) -> Option<Value> {
    testing::select_value(text.as_ref(), segs, Spec::V1_1).unwrap()
}

fn parse_segments(path: &str) -> Result<Vec<Seg>, Error> {
    path::parse(path, Spec::V1_1)
}

#[track_caller]
fn segs(path: &str) -> Vec<Seg> {
    parse_segments(path).unwrap_or_else(|e| panic!("{path}: {}", e.msg))
}

fn key(name: &str) -> Seg {
    Seg::Key(name.into())
}

fn query(root: &Value, path: &str) -> Option<Value> {
    testing::select(root.clone(), &segs(path))
}

fn set_op(path: &str, value: &str) -> Op {
    Op::Set {
        path: path.into(),
        value: value.into(),
        string: false,
    }
}

fn set_string_op(path: &str, value: &str) -> Op {
    Op::Set {
        path: path.into(),
        value: value.into(),
        string: true,
    }
}

fn del_op(path: &str) -> Op {
    Op::Del {
        path: path.into(),
        if_exists: false,
    }
}

fn del_if_op(path: &str) -> Op {
    Op::Del {
        path: path.into(),
        if_exists: true,
    }
}

fn edit_text(text: &str, ops: &[Op]) -> Result<String, Refusal> {
    edit::edit(text.as_bytes(), ops, Spec::V1_1)
}

fn set_value(text: &str, path: &str, value: &str) -> Result<String, Refusal> {
    edit_text(text, &[set_op(path, value)])
}

fn delete_path(text: &str, path: &str) -> Result<String, Refusal> {
    edit_text(text, &[del_op(path)])
}

fn format(text: &str) -> Result<String, Error> {
    format_with(text, 2, false)
}

fn format_with(text: &str, indent: usize, sort: bool) -> Result<String, Error> {
    fmt::format(text.as_bytes(), Style { indent, sort }, Spec::V1_1)
}

fn quoted(text: &str) -> String {
    let mut out = String::new();
    edit::quote(&mut out, text);
    out
}

/// The member of a table, by type.
trait Members {
    fn get(&self, key: &str) -> Option<&Value>;

    fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    fn get_int(&self, key: &str) -> Option<i64> {
        match self.get(key)? {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
    fn get_float(&self, key: &str) -> Option<f64> {
        match self.get(key)? {
            Value::Float(x) => Some(*x),
            _ => None,
        }
    }
    fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn get_time(&self, key: &str) -> Option<(&str, Kind)> {
        match self.get(key)? {
            Value::Time { raw, kind } => Some((raw, *kind)),
            _ => None,
        }
    }
    fn get_array(&self, key: &str) -> Option<&[Value]> {
        match self.get(key)? {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }
    fn get_table(&self, key: &str) -> Option<&Value> {
        self.get(key).filter(|v| matches!(v, Value::Table(_)))
    }
}

impl Members for Value {
    fn get(&self, key: &str) -> Option<&Value> {
        let Value::Table(entries) = self else {
            return None;
        };
        entries.iter().find(|e| e.0 == key).map(|e| &e.1)
    }
}

/// Runs `htoml` with these arguments in the current world.
fn exec<A: AsRef<[u8]>>(args: &[A]) -> i32 {
    let text = |a: &[u8]| std::ffi::CString::new(a).unwrap();
    let args: Vec<_> = std::iter::once(text(b"htoml"))
        .chain(args.iter().map(|a| text(a.as_ref())))
        .collect();
    let argv: Vec<_> = args.iter().map(|a| a.as_ptr()).collect();
    crate::main(argv.len() as i32, argv.as_ptr())
}

/// What the current world got on standard output since the last call.
fn stdout() -> String {
    String::from_utf8(world::with(|w| std::mem::take(&mut w.out))).unwrap()
}

fn stderr() -> String {
    String::from_utf8(world::with(|w| std::mem::take(&mut w.err))).unwrap()
}
