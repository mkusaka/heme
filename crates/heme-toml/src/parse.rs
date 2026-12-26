//! The document reader: one pass over the text into an arena of tables.
use crate::lex::{Kind, Scalar, float, key, scalar, string_value};
use crate::path::{Seg, array_index, resolve};
use crate::text::{Error, Fault, Spec, fault, normalize, raw_offset, skip_ws, stop};
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

const MAX_DEPTH: usize = 64;
/// Tables with more keys than this are looked up through a hash map.
const SMALL: usize = 24;

/// A value. Tables live in the arena of their document.
#[derive(Debug)]
pub enum Node<'a> {
    Str(Cow<'a, str>),
    Int(i64),
    Float(f64),
    Bool(bool),
    Time {
        raw: Cow<'a, str>,
        kind: Kind,
    },
    Array(Vec<Node<'a>>),
    /// `{ ... }`, which nothing can extend.
    Inline(usize),
    Table(usize),
    /// The elements of an array of tables.
    Tables(Vec<usize>),
    /// A value that was only checked.
    Skipped,
}

/// How a table came to be, which decides what may extend it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Origin {
    /// Only named as a parent in a header.
    Implicit,
    Explicit,
    /// By dotted keys in this section.
    Dotted(usize),
}

#[derive(Debug)]
struct Table<'a> {
    fields: Vec<(Cow<'a, str>, Node<'a>)>,
    /// Field numbers by key, filled once the table is no longer small.
    index: HashMap<Cow<'a, str>, usize, BuildHasherDefault<Fnv>>,
    origin: Origin,
}

struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

impl<'a> Table<'a> {
    fn find(&self, key: &str) -> Option<usize> {
        if self.fields.len() > SMALL {
            return self.index.get(key).copied();
        }
        self.fields.iter().position(|f| f.0 == key)
    }

    fn add(&mut self, key: Cow<'a, str>, value: Node<'a>) {
        let n = self.fields.len();
        if n == SMALL {
            let keys = self.fields.iter().map(|f| f.0.clone());
            self.index = keys.zip(0..).collect();
        }
        if n >= SMALL {
            self.index.insert(key.clone(), n);
        }
        self.fields.push((key, value));
    }
}

#[derive(Debug)]
pub struct Doc<'a> {
    tables: Vec<Table<'a>>,
}

impl<'a> Doc<'a> {
    fn table(&mut self, origin: Origin) -> usize {
        self.tables.push(Table {
            fields: Vec::new(),
            index: HashMap::default(),
            origin,
        });
        self.tables.len() - 1
    }

    pub fn fields(&self, table: usize) -> &[(Cow<'a, str>, Node<'a>)] {
        &self.tables[table].fields
    }

    /// The value that `path` leads to.
    pub fn select(&self, path: &[Seg]) -> Option<Found<'_, 'a>> {
        let mut at = Found::Table(0);
        for seg in path {
            let index = |len| match seg {
                Seg::Index(i) => resolve(*i, len),
                Seg::Key(k) => array_index(k).filter(|i| *i < len),
            };
            at = match at {
                Found::Table(t) => {
                    let Seg::Key(k) = seg else { return None };
                    let i = self.tables[t].find(k)?;
                    self.found(&self.tables[t].fields[i].1)
                }
                Found::Node(Node::Array(items)) => self.found(&items[index(items.len())?]),
                Found::Node(Node::Tables(items)) => Found::Table(items[index(items.len())?]),
                Found::Node(_) => return None,
            };
        }
        Some(at)
    }

    fn found<'d>(&'d self, node: &'d Node<'a>) -> Found<'d, 'a> {
        match node {
            Node::Table(t) | Node::Inline(t) => Found::Table(*t),
            _ => Found::Node(node),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Found<'d, 'a> {
    Table(usize),
    Node(&'d Node<'a>),
}

struct Parser<'a> {
    src: &'a str,
    at: usize,
    spec: Spec,
    /// Whether to keep values, not only check them.
    keep: bool,
    doc: Doc<'a>,
}

type Outcome<T> = Result<T, Fault>;

/// Checks that `bytes` is UTF-8.
pub fn decode(bytes: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(bytes).map_err(|e| {
        let at = crate::cli::first_bad(bytes, e);
        let msg = "input is not valid UTF-8";
        Fault { at, msg }.locate(bytes)
    })
}

/// Checks `bytes` and returns them as text.
pub fn check(bytes: &[u8], spec: Spec) -> Result<&str, Error> {
    let raw = decode(bytes)?;
    read(raw, &normalize(raw), spec, false)?;
    Ok(raw)
}

/// Reads `text`, which is the normalized form of `raw`.
pub fn read<'a>(raw: &str, text: &'a str, spec: Spec, keep: bool) -> Result<Doc<'a>, Error> {
    let mut p = Parser {
        src: text,
        at: 0,
        spec,
        keep,
        doc: Doc { tables: Vec::new() },
    };
    p.doc.table(Origin::Explicit);
    match p.document() {
        Ok(()) => Ok(p.doc),
        Err(f) => {
            let mut e = f.locate(text.as_bytes());
            if raw.len() != text.len() {
                e.offset = raw_offset(raw.as_bytes(), e.offset);
            }
            Err(e)
        }
    }
}

/// The end of the single value at the start of `text`.
pub fn value_end(text: &str, spec: Spec) -> Outcome<usize> {
    let mut p = Parser {
        src: text,
        at: 0,
        spec,
        keep: false,
        doc: Doc { tables: Vec::new() },
    };
    p.value(0)?;
    Ok(p.at)
}

/// The end of the comment at `at`.
fn comment(s: &[u8], at: usize) -> Outcome<usize> {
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
fn skip_lines(s: &[u8], mut at: usize) -> Outcome<usize> {
    loop {
        match s.get(at) {
            Some(b' ' | b'\t' | b'\n') => at += 1,
            Some(b'#') => at = comment(s, at)?,
            _ => return Ok(at),
        }
    }
}

const TOO_DEEP: &str = "value nests deeper than 64 levels";
const DOC_TOO_DEEP: &str = "document nests deeper than 64 levels";
const SEALED: &str = "cannot extend an inline table or array";
const PLAIN: &str = "cannot open a table under a plain value";

impl<'a> Parser<'a> {
    fn bytes(&self) -> &'a [u8] {
        self.src.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.at).copied()
    }

    fn document(&mut self) -> Outcome<()> {
        let s = self.bytes();
        let (mut section, mut depth) = (0, 0);
        loop {
            self.at = skip_lines(s, self.at)?;
            match self.peek() {
                None => return Ok(()),
                Some(b'[') => (section, depth) = self.header()?,
                Some(_) => self.pair(section, depth)?,
            }
            self.at = skip_ws(s, self.at);
            if self.peek() == Some(b'#') {
                self.at = comment(s, self.at)?;
            }
            if !matches!(self.peek(), None | Some(b'\n')) {
                return fault(self.at, "expected a newline after the statement");
            }
        }
    }

    fn key(&mut self) -> Outcome<Cow<'a, str>> {
        let (text, end) = key(self.src, self.at, self.spec)?;
        self.at = end;
        Ok(text)
    }

    /// `[a.b]` or `[[a.b]]`: the table it opens and the depth of that table.
    fn header(&mut self) -> Outcome<(usize, usize)> {
        let s = self.bytes();
        let array = s.get(self.at + 1) == Some(&b'[');
        self.at += 1 + usize::from(array);
        let (mut owner, mut depth) = (0, 0);
        loop {
            self.at = skip_ws(s, self.at);
            let at = self.at;
            let name = self.key()?;
            self.at = skip_ws(s, self.at);
            if self.peek() != Some(b'.') {
                self.close_header(array)?;
                depth += 1 + usize::from(array);
                if depth > MAX_DEPTH {
                    return fault(at, DOC_TOO_DEEP);
                }
                return Ok((self.open(owner, name, array, at)?, depth));
            }
            depth += 1;
            if depth > MAX_DEPTH {
                return fault(at, DOC_TOO_DEEP);
            }
            owner = match self.doc.tables[owner].find(&name) {
                None => self.new_table(owner, name, Origin::Implicit),
                Some(i) => match &self.doc.tables[owner].fields[i].1 {
                    Node::Table(t) => *t,
                    Node::Tables(items) => {
                        depth += 1;
                        items[items.len() - 1]
                    }
                    other => return refuse(other, at),
                },
            };
            self.at += 1;
        }
    }

    fn close_header(&mut self, array: bool) -> Outcome<()> {
        if self.peek() != Some(b']') {
            return fault(self.at, "expected ']' to close the table header");
        }
        self.at += 1;
        if array {
            if self.peek() != Some(b']') {
                return fault(self.at, "expected ']]' to close the array-of-tables header");
            }
            self.at += 1;
        }
        Ok(())
    }

    fn new_table(&mut self, owner: usize, name: Cow<'a, str>, origin: Origin) -> usize {
        let t = self.doc.table(origin);
        self.doc.tables[owner].add(name, Node::Table(t));
        t
    }

    fn open(&mut self, owner: usize, name: Cow<'a, str>, array: bool, at: usize) -> Outcome<usize> {
        let Some(i) = self.doc.tables[owner].find(&name) else {
            if !array {
                return Ok(self.new_table(owner, name, Origin::Explicit));
            }
            let t = self.doc.table(Origin::Explicit);
            self.doc.tables[owner].add(name, Node::Tables(vec![t]));
            return Ok(t);
        };
        let next = self.doc.tables.len();
        match &mut self.doc.tables[owner].fields[i].1 {
            Node::Tables(_) if !array => fault(at, "cannot redefine an array of tables as a table"),
            Node::Tables(items) => {
                items.push(next);
                Ok(self.doc.table(Origin::Explicit))
            }
            Node::Table(t) => {
                let t = *t;
                if array || self.doc.tables[t].origin != Origin::Implicit {
                    return fault(at, "table is defined more than once");
                }
                self.doc.tables[t].origin = Origin::Explicit;
                Ok(t)
            }
            other => refuse(other, at),
        }
    }

    /// `a.b = value` in the table `section`, which is `depth` levels deep.
    fn pair(&mut self, section: usize, depth: usize) -> Outcome<()> {
        let s = self.bytes();
        let (mut owner, mut level) = (section, depth);
        loop {
            let at = self.at;
            let name = self.key()?;
            self.at = skip_ws(s, self.at);
            match self.peek() {
                Some(b'=') => {
                    self.at = skip_ws(s, self.at + 1);
                    let value = self.value(level)?;
                    if self.doc.tables[owner].find(&name).is_some() {
                        return fault(at, "duplicate key");
                    }
                    self.doc.tables[owner].add(name, value);
                    return Ok(());
                }
                Some(b'.') => {}
                _ => return fault(self.at, "expected '=' after a key"),
            }
            level += 1;
            if level > MAX_DEPTH || level - depth >= MAX_DEPTH {
                return fault(self.at, "a key nests deeper than 64 levels");
            }
            owner = self.dotted(section, owner, name, at)?;
            self.at = skip_ws(s, self.at + 1);
        }
    }

    /// Steps into `name` for a dotted key in `section`.
    fn dotted(
        &mut self,
        section: usize,
        owner: usize,
        name: Cow<'a, str>,
        at: usize,
    ) -> Outcome<usize> {
        let origin = Origin::Dotted(section);
        let Some(i) = self.doc.tables[owner].find(&name) else {
            return Ok(self.new_table(owner, name, origin));
        };
        let t = match &self.doc.tables[owner].fields[i].1 {
            Node::Table(t) => *t,
            Node::Tables(_) => {
                return fault(at, "cannot extend an array of tables with a dotted key");
            }
            other => return refuse(other, at),
        };
        let was = &mut self.doc.tables[t].origin;
        if *was != Origin::Implicit && *was != origin {
            return fault(
                at,
                "cannot extend an already-defined table with a dotted key",
            );
        }
        *was = origin;
        Ok(t)
    }

    fn value(&mut self, depth: usize) -> Outcome<Node<'a>> {
        if depth > MAX_DEPTH {
            return fault(self.at, TOO_DEEP);
        }
        let start = self.at;
        let node = match self.peek() {
            None => return fault(start, "expected a value"),
            Some(b'[') => return self.array(depth),
            Some(b'{') => return self.inline(depth),
            Some(b'"' | b'\'') => {
                let (text, end) = string_value(self.src, start, self.spec)?;
                self.at = end;
                Node::Str(text)
            }
            Some(_) => {
                let (token, end) = scalar(self.bytes(), start, self.spec)?;
                self.at = end;
                match token {
                    Scalar::Bool(b) => Node::Bool(b),
                    Scalar::Int(i) => Node::Int(i),
                    Scalar::Special(x) => Node::Float(x),
                    Scalar::Decimal(under) if self.keep => {
                        Node::Float(float(&self.src[start..end], under))
                    }
                    Scalar::Decimal(_) => Node::Skipped,
                    Scalar::Time { kind, seconds_at } => {
                        let raw = match seconds_at {
                            0 => self.src[start..end].into(),
                            i => format!("{}:00{}", &self.src[start..i], &self.src[i..end]).into(),
                        };
                        Node::Time { raw, kind }
                    }
                }
            }
        };
        Ok(if self.keep { node } else { Node::Skipped })
    }

    fn array(&mut self, depth: usize) -> Outcome<Node<'a>> {
        let s = self.bytes();
        if depth >= MAX_DEPTH {
            return fault(self.at, TOO_DEEP);
        }
        let mut items = Vec::new();
        self.at += 1;
        loop {
            self.at = skip_lines(s, self.at)?;
            if self.peek() == Some(b']') {
                break;
            }
            if self.at >= s.len() {
                return fault(self.at, "unterminated array");
            }
            let item = self.value(depth + 1)?;
            if self.keep {
                items.push(item);
            }
            self.at = skip_lines(s, self.at)?;
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => break,
                None => return fault(self.at, "unterminated array"),
                Some(_) => return fault(self.at, "expected ',' or ']' in an array"),
            }
        }
        self.at += 1;
        Ok(Node::Array(items))
    }

    /// Skips what may surround the entries of an inline table.
    fn inline_space(&mut self) -> Outcome<Option<u8>> {
        self.at = match self.spec {
            Spec::V1_0 => skip_ws(self.bytes(), self.at),
            Spec::V1_1 => skip_lines(self.bytes(), self.at)?,
        };
        Ok(self.peek())
    }

    fn inline(&mut self, depth: usize) -> Outcome<Node<'a>> {
        const END: &str = "unterminated inline table";
        let old = self.spec == Spec::V1_0;
        if depth >= MAX_DEPTH {
            return fault(self.at, TOO_DEEP);
        }
        let table = self.doc.table(Origin::Explicit);
        self.at += 1;
        match self.inline_space()? {
            None => return fault(self.at, END),
            Some(b'}') => {
                self.at += 1;
                return Ok(Node::Inline(table));
            }
            Some(_) => {}
        }
        loop {
            self.pair(table, depth + 1)?;
            match self.inline_space()? {
                None => return fault(self.at, END),
                Some(b'}') => break,
                Some(b',') => self.at += 1,
                Some(_) if old => {
                    let msg = "inline tables must stay on one line and end with '}'";
                    return fault(self.at, msg);
                }
                Some(_) => return fault(self.at, "expected ',' or '}' in an inline table"),
            }
            match self.inline_space()? {
                None => return fault(self.at, END),
                Some(b'}') if old => {
                    return fault(self.at, "an inline table cannot have a trailing comma");
                }
                Some(b'}') => break,
                Some(b'\n') if old => return fault(self.at, "inline tables must stay on one line"),
                Some(_) => {}
            }
        }
        self.at += 1;
        Ok(Node::Inline(table))
    }
}

/// The error for a key that names a value where a table is needed.
fn refuse<T>(node: &Node, at: usize) -> Outcome<T> {
    let sealed = matches!(node, Node::Inline(_) | Node::Array(_));
    fault(at, if sealed { SEALED } else { PLAIN })
}
