//! Compact JSON, plain or with a type tag on every scalar.
use crate::lex::Kind;
use crate::parse::{Doc, Found, Node};
use crate::text::stop;
use std::fmt::Write;

fn string(out: &mut String, text: &str) {
    let s = text.as_bytes();
    out.push('"');
    let mut run = 0;
    let mut at = 0;
    loop {
        at = stop(s, at, b'"', b'\\');
        let Some(&c) = s.get(at) else { break };
        if c != 0x7f {
            out.push_str(&text[run..at]);
            run = at + 1;
            let short = match c {
                b'"' | b'\\' => c as char,
                8 => 'b',
                9 => 't',
                10 => 'n',
                12 => 'f',
                13 => 'r',
                _ => {
                    write!(out, "\\u{c:04x}").unwrap();
                    at += 1;
                    continue;
                }
            };
            out.push('\\');
            out.push(short);
        }
        at += 1;
    }
    out.push_str(&text[run..]);
    out.push('"');
}

pub fn write(out: &mut String, doc: &Doc, value: Found, tagged: bool) {
    let node = match value {
        Found::Table(t) => return table(out, doc, t, tagged),
        Found::Node(node) => node,
    };
    match node {
        Node::Table(t) | Node::Inline(t) => return table(out, doc, *t, tagged),
        Node::Array(items) => {
            return list(out, items, |out, i| write(out, doc, Found::Node(i), tagged));
        }
        Node::Tables(items) => return list(out, items, |out, t| table(out, doc, *t, tagged)),
        _ => {}
    }
    if tagged {
        let kind = match node {
            Node::Str(_) => "string",
            Node::Int(_) => "integer",
            Node::Float(_) => "float",
            Node::Bool(_) => "bool",
            Node::Time { kind, .. } => match kind {
                Kind::Offset => "datetime",
                Kind::LocalDateTime => "datetime-local",
                Kind::LocalDate => "date-local",
                Kind::LocalTime => "time-local",
            },
            _ => unreachable!("containers were handled above"),
        };
        out.push_str("{\"type\":\"");
        out.push_str(kind);
        out.push_str("\",\"value\":");
    }
    // Numbers and booleans are bare in plain JSON; infinities and NaN are always strings.
    let bare = !tagged && !matches!(node, Node::Float(x) if !x.is_finite());
    let quote = if bare { "" } else { "\"" };
    match node {
        Node::Str(s) => string(out, s),
        Node::Time { raw, .. } => string(out, raw),
        Node::Int(i) => write!(out, "{quote}{i}{quote}").unwrap(),
        Node::Bool(b) => write!(out, "{quote}{b}{quote}").unwrap(),
        Node::Float(x) if x.is_nan() => out.push_str("\"nan\""),
        Node::Float(x) => write!(out, "{quote}{x:?}{quote}").unwrap(),
        _ => unreachable!("containers were handled above"),
    }
    if tagged {
        out.push('}');
    }
}

fn list<T>(out: &mut String, items: &[T], mut one: impl FnMut(&mut String, &T)) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        one(out, item);
    }
    out.push(']');
}

fn table(out: &mut String, doc: &Doc, t: usize, tagged: bool) {
    out.push('{');
    for (i, (key, value)) in doc.fields(t).iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string(out, key);
        out.push(':');
        write(out, doc, Found::Node(value), tagged);
    }
    out.push('}');
}
