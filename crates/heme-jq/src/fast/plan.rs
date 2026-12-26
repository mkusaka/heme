//! Queries that a scan over the raw text can answer: which ones, and how each is run.
use super::scan::{MAX_DEPTH, Track, load_name};
use crate::ast::{Assign, Bin, Id, Key, Node, Pattern, Patterns, Program};
use crate::num;
use crate::ops::Op;
use crate::value::Value;
use crate::write::{self, Format, Style};
use std::ops::Range;

pub const MAX_SLOTS: usize = 64;
const MAX_PRED_DEPTH: usize = 128;

/// One member name in the tree of paths that a query reads.
pub struct Edge {
    pub name: String,
    /// The first eight bytes of the name.
    pub word: u64,
    pub slot: Option<usize>,
    pub child: Option<usize>,
    /// Every slot under `child`, forgotten when the name repeats or holds null.
    pub below: u64,
}

/// One object level. The masks reject most names that the query does not read.
#[derive(Default)]
pub struct TrieNode {
    pub edges: Range<usize>,
    pub lens: u64,
    pub firsts: u64,
    pub long: bool,
}

pub struct NumLit {
    pub text: String,
    pub f: f64,
    pub int: Option<i64>,
    pub is_int: bool,
    /// At most 15 digits, so `f` is exact.
    pub exact: bool,
}

pub enum Lit {
    Null,
    Bool(bool),
    Num(NumLit),
    Str(String),
}

pub enum Pred {
    Cmp(usize, Bin, Lit),
    Truthy(usize),
    Not(Box<Pred>),
    And(Box<Pred>, Box<Pred>),
    Or(Box<Pred>, Box<Pred>),
}

pub enum Src {
    Slot(usize),
    Const(String),
    /// The length of the document that holds the array.
    RootLen,
}

/// A piece of output text and the value after it.
pub struct Field {
    pub prefix: String,
    pub src: Src,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Template {
    Interp,
    Csv,
    Tsv,
}

/// A number, and whether it is a safe integer.
#[derive(Clone)]
pub struct Rhs {
    pub f: f64,
    pub int: Option<i64>,
    /// The result of adding it to null.
    pub alone: String,
}

pub enum Emit {
    Field(usize),
    Whole,
    Construct {
        fields: Vec<Field>,
        suffix: String,
        mask: u64,
    },
    Template {
        mode: Template,
        fields: Vec<Field>,
        suffix: String,
        mask: u64,
    },
    Pair(Bin, usize, usize),
    /// `type`, `ascii_downcase`, `ascii_upcase`, `tojson`, or `length` of a field.
    Op(usize, Op),
    Arith {
        slot: usize,
        op: Bin,
        rhs: Rhs,
        flipped: bool,
    },
}

/// `.a.b`, `select(p)`, and `{k: .a}`, alone or combined.
pub struct FastPlan {
    pub nodes: Vec<TrieNode>,
    pub edges: Vec<Edge>,
    pub slots: usize,
    pub pred: Option<Pred>,
    pub emit: Emit,
    pub track: Track,
}

pub struct Builder {
    /// Each edge with the node it leaves.
    edges: Vec<(usize, Edge)>,
    nodes: usize,
    slots: usize,
}

impl Builder {
    pub fn new() -> Builder {
        Builder {
            edges: vec![],
            nodes: 1,
            slots: 0,
        }
    }

    fn edge(&mut self, parent: usize, name: &str) -> usize {
        let same = |e: &(usize, Edge)| e.0 == parent && e.1.name == name;
        if let Some(i) = self.edges.iter().position(same) {
            return i;
        }
        let edge = Edge {
            name: name.into(),
            word: load_name(name.as_bytes(), 0, name.len()),
            slot: None,
            child: None,
            below: 0,
        };
        self.edges.push((parent, edge));
        self.edges.len() - 1
    }

    /// The slot for a path, shared by every use of it; none once all are taken.
    pub fn slot(&mut self, path: &[&str]) -> Option<usize> {
        let (last, up) = path.split_last()?;
        if path.len() > MAX_DEPTH {
            return None;
        }
        let mut trail = vec![];
        let mut at = 0;
        for name in up {
            let i = self.edge(at, name);
            trail.push(i);
            at = *self.edges[i].1.child.get_or_insert_with(|| {
                self.nodes += 1;
                self.nodes - 1
            });
        }
        let i = self.edge(at, last);
        if self.edges[i].1.slot.is_some() {
            return self.edges[i].1.slot;
        }
        if self.slots >= MAX_SLOTS {
            return None;
        }
        let slot = self.slots;
        self.slots += 1;
        self.edges[i].1.slot = Some(slot);
        for i in trail {
            self.edges[i].1.below |= 1 << slot;
        }
        Some(slot)
    }

    fn finish(mut self) -> (Vec<TrieNode>, Vec<Edge>) {
        self.edges.sort_by_key(|e| e.0);
        let mut nodes: Vec<TrieNode> = vec![];
        nodes.resize_with(self.nodes, TrieNode::default);
        let mut edges = vec![];
        for (parent, e) in self.edges {
            let n = &mut nodes[parent];
            if n.edges.is_empty() {
                n.edges = edges.len()..edges.len();
            }
            n.edges.end += 1;
            match e.name.len() {
                len @ 0..64 => n.lens |= 1 << len,
                _ => n.long = true,
            }
            n.firsts |= 1 << (e.name.as_bytes().first().unwrap_or(&0) & 63);
            edges.push(e);
        }
        (nodes, edges)
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

/// A pipeline's stages in order, without `.`.
pub fn steps(p: &Program, id: Id) -> Vec<Id> {
    let mut all = crate::ast::flatten(&p.nodes, id);
    all.retain(|id| !matches!(p.node(*id), Node::Identity));
    all
}

fn field(p: &Program, id: Id) -> Option<&str> {
    match p.node(id) {
        Node::Index {
            key: Value::Str(k),
            optional: false,
        } => Some(k),
        _ => None,
    }
}

fn fields<'a>(p: &'a Program, ids: &[Id]) -> Option<Vec<&'a str>> {
    ids.iter().map(|id| field(p, *id)).collect()
}

/// `.a.b.c`, or nothing. An optional step needs the evaluator, which knows what `?` swallows.
pub fn path(p: &Program, id: Id) -> Option<Vec<&str>> {
    fields(p, &steps(p, id)).filter(|k| !k.is_empty())
}

fn constant(p: &Program, id: Id) -> Option<&Value> {
    match p.node(id) {
        Node::Literal(v) => Some(v),
        Node::Global(i) => Some(&p.vars[*i].1),
        _ => None,
    }
}

fn number(text: &str) -> Option<NumLit> {
    let f: f64 = text.parse().ok().filter(|f: &f64| f.is_finite())?;
    let digits = text.trim_start_matches('-');
    let is_int = digits.bytes().all(|c| c.is_ascii_digit());
    let sig = digits
        .trim_start_matches(['0', '.'])
        .bytes()
        .filter(u8::is_ascii_digit);
    let frac = digits.split_once('.').map_or(0, |(_, f)| f.len());
    let plain = !text.contains(['e', 'E']);
    let text = match digits.trim_start_matches('0') {
        _ if !is_int => text.to_string(),
        "" => "0".into(),
        d if text.starts_with('-') => format!("-{d}"),
        d => d.into(),
    };
    Some(NumLit {
        int: if is_int {
            num::canon_int(text.as_bytes())
        } else {
            None
        },
        f,
        is_int,
        exact: plain && sig.count() <= 15 && frac <= 15,
        text,
    })
}

fn lit(p: &Program, id: Id) -> Option<Lit> {
    if let Node::Negate(e) = p.node(id) {
        // `-1`: a short literal under a minus sign.
        let Node::Literal(v) = p.node(*e) else {
            return None;
        };
        let t = number_text(v)?;
        if t.len() > 15 || t.contains(['e', 'E', '-']) {
            return None;
        }
        let zero = v.as_f64() == Some(0.0);
        return number(&if zero { t } else { format!("-{t}") }).map(Lit::Num);
    }
    match constant(p, id)? {
        Value::Null => Some(Lit::Null),
        Value::Bool(b) => Some(Lit::Bool(*b)),
        Value::Str(s) => Some(Lit::Str(s.to_string())),
        v => number(&number_text(v)?).map(Lit::Num),
    }
}

/// The text of a number literal; computed numbers have none.
fn number_text(v: &Value) -> Option<String> {
    match v {
        Value::Int(i) => Some(i.to_string()),
        Value::Lit(l) => Some(l.text.to_string()),
        _ => None,
    }
}

fn flip(op: Bin) -> Bin {
    match op {
        Bin::Lt => Bin::Gt,
        Bin::Le => Bin::Ge,
        Bin::Gt => Bin::Lt,
        Bin::Ge => Bin::Le,
        op => op,
    }
}

fn pred(p: &Program, id: Id, depth: usize, b: &mut Builder) -> Option<Pred> {
    if depth >= MAX_PRED_DEPTH {
        return None;
    }
    if let Node::Binary(op, l, r) = p.node(id) {
        if matches!(op, Bin::And | Bin::Or) {
            let l = Box::new(pred(p, *l, depth + 1, b)?);
            let r = Box::new(pred(p, *r, depth + 1, b)?);
            return Some(match op {
                Bin::And => Pred::And(l, r),
                _ => Pred::Or(l, r),
            });
        }
        if !matches!(
            op,
            Bin::Eq | Bin::Ne | Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge
        ) {
            return None;
        }
        let mut side = |l, r, op| {
            let (path, rhs) = (path(p, l)?, lit(p, r)?);
            Some(Pred::Cmp(b.slot(&path)?, op, rhs))
        };
        return side(*l, *r, *op).or_else(|| side(*r, *l, flip(*op)));
    }
    if let Node::Pipe(l, r) = p.node(id)
        && matches!(p.node(*r), Node::Call(Op::Not, _))
    {
        return Some(Pred::Not(Box::new(pred(p, *l, depth + 1, b)?)));
    }
    Some(Pred::Truthy(b.slot(&path(p, id)?)?))
}

/// The text of a scalar constant.
fn scalar(p: &Program, id: Id) -> Option<String> {
    let v = constant(p, id).filter(|v| !v.is_container())?;
    let mut out = vec![];
    write::compact(&mut out, v);
    String::from_utf8(out).ok()
}

fn end_of_line(style: Style) -> &'static str {
    if style == Style::Join { "" } else { "\n" }
}

fn is_var(p: &Program, id: Id, want: Option<usize>) -> bool {
    matches!(p.node(id), Node::Var { levels: 0, slot } if Some(*slot) == want)
}

pub fn is_length(p: &Program, id: Id) -> bool {
    matches!(p.node(id), Node::Call(Op::Length, _))
}

/// The members of an object constructor, as text with holes.
fn object(
    p: &Program,
    entries: &[crate::ast::Entry],
    f: &Format,
    root: Option<usize>,
    b: &mut Builder,
) -> Option<Emit> {
    let nl = end_of_line(f.style);
    let mut mask = 0;
    let mut all: Vec<(&str, Src)> = vec![];
    for e in entries {
        let Key::Name(name) = &e.key else {
            return None;
        };
        if all.iter().any(|(n, _)| *n == name.as_str()) {
            return None;
        }
        let src = match path(p, e.value) {
            Some(path) => {
                let slot = b.slot(&path)?;
                mask |= 1 << slot;
                Src::Slot(slot)
            }
            None => match p.node(e.value) {
                Node::Pipe(l, r) if is_var(p, *l, root) && is_length(p, *r) => Src::RootLen,
                _ => Src::Const(scalar(p, e.value)?),
            },
        };
        all.push((name, src));
    }
    if f.sorted {
        all.sort_by(|a, b| a.0.cmp(b.0));
    }
    let suffix = match (all.is_empty(), f.compact) {
        (true, _) => "{}",
        (false, true) => "}",
        (false, false) => "\n}",
    };
    let fields = all.into_iter().enumerate().map(|(i, (name, src))| {
        let mut prefix = vec![if i == 0 { b'{' } else { b',' }];
        if !f.compact {
            write::newline(&mut prefix, 1, f);
        }
        write::string(&mut prefix, name, false);
        prefix.extend_from_slice(if f.compact { b":" } else { b": " });
        let prefix = String::from_utf8_lossy(&prefix).into_owned();
        Field { prefix, src }
    });
    Some(Emit::Construct {
        fields: fields.collect(),
        suffix: format!("{suffix}{nl}"),
        mask,
    })
}

/// `a, b, c` in order.
fn commas(p: &Program, id: Id) -> Vec<Id> {
    let (mut out, mut todo) = (vec![], vec![id]);
    while let Some(id) = todo.pop() {
        match p.node(id) {
            Node::Comma(a, b) => todo.extend([*b, *a]),
            _ => out.push(id),
        }
    }
    out
}

fn array(p: &Program, body: Option<Id>, f: &Format, b: &mut Builder) -> Option<Emit> {
    if !f.compact {
        return None;
    }
    let mut mask = 0;
    let mut fields = vec![];
    for id in body.map_or(vec![], |id| commas(p, id)) {
        let src = match path(p, id) {
            Some(path) => {
                let slot = b.slot(&path)?;
                mask |= 1 << slot;
                Src::Slot(slot)
            }
            None => Src::Const(scalar(p, id)?),
        };
        let prefix = if fields.is_empty() { "[" } else { "," }.into();
        fields.push(Field { prefix, src });
    }
    let close = if fields.is_empty() { "[]" } else { "]" };
    Some(Emit::Construct {
        fields,
        suffix: format!("{close}{}", end_of_line(f.style)),
        mask,
    })
}

/// `[.a, .b] | @csv` or `@tsv` as raw text.
fn row(p: &Program, body: Option<Id>, mode: Template, f: &Format, b: &mut Builder) -> Option<Emit> {
    let mut mask = 0;
    let mut fields = vec![];
    for id in body.map_or(vec![], |id| commas(p, id)) {
        let slot = b.slot(&path(p, id)?)?;
        mask |= 1 << slot;
        let src = Src::Slot(slot);
        fields.push(Field {
            prefix: String::new(),
            src,
        });
    }
    Some(Emit::Template {
        mode,
        fields,
        suffix: end_of_line(f.style).into(),
        mask,
    })
}

/// `"text \(.a) text"` as raw text.
fn interpolation(p: &Program, id: Id, f: &Format, b: &mut Builder) -> Option<Emit> {
    let mut todo = vec![id];
    let mut fields = vec![];
    let mut text = String::new();
    let mut mask = 0;
    while let Some(id) = todo.pop() {
        match p.node(id) {
            Node::Binary(Bin::Add, l, r) => todo.extend([*r, *l]),
            Node::Literal(Value::Str(s)) => text += s,
            Node::Pipe(l, r) if matches!(p.node(*r), Node::Call(Op::Tostring, _)) => {
                let slot = b.slot(&path(p, *l)?)?;
                mask |= 1 << slot;
                let prefix = std::mem::take(&mut text);
                let src = Src::Slot(slot);
                fields.push(Field { prefix, src });
            }
            _ => return None,
        }
    }
    if fields.is_empty() {
        return None;
    }
    Some(Emit::Template {
        mode: Template::Interp,
        fields,
        suffix: text + end_of_line(f.style),
        mask,
    })
}

fn row_format(p: &Program, id: Id) -> Option<Template> {
    let Node::Call(Op::Format, args) = p.node(id) else {
        return None;
    };
    match p.node(args[0]) {
        Node::Literal(Value::Str(s)) if s.as_str() == "csv" => Some(Template::Csv),
        Node::Literal(Value::Str(s)) if s.as_str() == "tsv" => Some(Template::Tsv),
        _ => None,
    }
}

fn is_sum(op: Bin) -> bool {
    matches!(op, Bin::Add | Bin::Sub | Bin::Mul)
}

fn rhs(p: &Program, id: Id, op: Bin) -> Option<Rhs> {
    let Lit::Num(n) = lit(p, id)? else {
        return None;
    };
    if !n.exact {
        return None;
    }
    let alone = match op {
        Bin::Add => scalar(p, id).or_else(|| n.is_int.then(|| n.text.clone()))?,
        _ => String::new(),
    };
    let int = n.int.filter(|_| n.f.to_bits() != (-0.0f64).to_bits());
    Some(Rhs { f: n.f, int, alone })
}

fn arith(p: &Program, l: Id, r: Id, op: Bin, flipped: bool, b: &mut Builder) -> Option<Emit> {
    let path = path(p, l)?;
    let rhs = rhs(p, r, op)?;
    let minus = matches!(p.node(r), Node::Negate(_));
    if rhs.f == 0.0 && (minus || rhs.f.is_sign_negative()) {
        return None;
    }
    let slot = b.slot(&path)?;
    Some(Emit::Arith {
        slot,
        op,
        rhs,
        flipped,
    })
}

impl FastPlan {
    pub fn new(p: &Program, root: Id, f: &Format) -> Option<FastPlan> {
        FastPlan::of(p, &steps(p, root), f, None, true)
    }

    /// `root` is the variable that holds the whole document, and `pairs` allows arithmetic.
    pub fn of(
        p: &Program,
        steps: &[Id],
        f: &Format,
        root: Option<usize>,
        pairs: bool,
    ) -> Option<FastPlan> {
        if steps.is_empty() {
            return None;
        }
        let mut b = Builder::new();
        let mut test: Option<Pred> = None;
        let mut rest = steps;
        while let Some((id, tail)) = rest.split_first()
            && let Node::Call(Op::Select, args) = p.node(*id)
        {
            let next = pred(p, args[0], 0, &mut b)?;
            test = Some(match test {
                None => next,
                Some(prev) => Pred::And(Box::new(prev), Box::new(next)),
            });
            rest = tail;
        }
        let raw = f.style != Style::Json;
        let mut track = Track::Ignore;
        let emit = match rest {
            [] => {
                if f.compact && !f.sorted {
                    track = Track::Clean;
                }
                Emit::Whole
            }
            [a, b2]
                if raw && matches!(p.node(*a), Node::Array(_)) && row_format(p, *b2).is_some() =>
            {
                let Node::Array(body) = p.node(*a) else {
                    return None;
                };
                row(p, *body, row_format(p, *b2)?, f, &mut b)?
            }
            [one] => match p.node(*one) {
                Node::Object(entries) => object(p, entries, f, root, &mut b)?,
                Node::Array(body) => array(p, *body, f, &mut b)?,
                Node::Binary(op, l, r) => {
                    let text = match op {
                        Bin::Add if raw => interpolation(p, *one, f, &mut b),
                        _ => None,
                    };
                    match (text, path(p, *l), path(p, *r)) {
                        (Some(t), ..) => t,
                        _ if !pairs || !is_sum(*op) => return None,
                        (_, Some(x), Some(y)) => Emit::Pair(*op, b.slot(&x)?, b.slot(&y)?),
                        _ => arith(p, *l, *r, *op, false, &mut b)
                            .or_else(|| arith(p, *r, *l, *op, true, &mut b))?,
                    }
                }
                _ => Emit::Field(b.slot(&fields(p, rest)?)?),
            },
            [up @ .., last] => match p.node(*last) {
                Node::Call(
                    op @ (Op::Type | Op::AsciiDowncase | Op::AsciiUpcase | Op::Tojson | Op::Length),
                    _,
                ) => Emit::Op(b.slot(&fields(p, up)?)?, *op),
                _ => Emit::Field(b.slot(&fields(p, rest)?)?),
            },
        };
        let slots = b.slots;
        let (nodes, edges) = b.finish();
        Some(FastPlan {
            nodes,
            edges,
            slots,
            pred: test,
            emit,
            track,
        })
    }

    pub fn is_plain_field(&self) -> bool {
        self.pred.is_none() && matches!(self.emit, Emit::Field(_))
    }
}

/// Plans for a whole document.
pub enum DocPlan {
    Length,
    /// `keys | length`.
    KeysLength,
    Keys {
        sorted: bool,
    },
    Sort {
        unique: bool,
    },
    /// `.. | strings` and the like; one bit per kind.
    Kinds(u8),
    /// `.[] | . + 1`, or `map(. + 1)` when `wrap` is set.
    MapNumber {
        op: Bin,
        rhs: Rhs,
        wrap: bool,
    },
}

pub const NULLS: u8 = 1;
pub const BOOLEANS: u8 = 2;
pub const NUMBERS: u8 = 4;
pub const STRINGS: u8 = 8;

fn dot_arith(p: &Program, id: Id) -> Option<(Bin, Rhs)> {
    let Node::Binary(op, l, r) = p.node(id) else {
        return None;
    };
    if !is_sum(*op) || !matches!(p.node(*l), Node::Identity) {
        return None;
    }
    Some((*op, rhs(p, *r, *op)?))
}

fn is_iterate(p: &Program, id: Id) -> bool {
    matches!(p.node(id), Node::Iterate { optional: false })
}

impl DocPlan {
    pub fn new(p: &Program, root: Id, f: &Format) -> Option<DocPlan> {
        let map = |found: Option<(Bin, Rhs)>, wrap| {
            found.map(|(op, rhs)| DocPlan::MapNumber { op, rhs, wrap })
        };
        let steps = steps(p, root);
        if let [a, b] = steps[..] {
            if is_length(p, b) {
                let keys = matches!(p.node(a), Node::Call(Op::Keys | Op::KeysUnsorted, _));
                return keys.then_some(DocPlan::KeysLength);
            }
            if let (Node::Call(Op::Recurse, _), Node::Call(op, _)) = (p.node(a), p.node(b)) {
                return match op {
                    Op::Nulls => Some(DocPlan::Kinds(NULLS)),
                    Op::Booleans => Some(DocPlan::Kinds(BOOLEANS)),
                    Op::Numbers => Some(DocPlan::Kinds(NUMBERS)),
                    Op::Strings => Some(DocPlan::Kinds(STRINGS)),
                    Op::Scalars => Some(DocPlan::Kinds(NULLS | BOOLEANS | NUMBERS | STRINGS)),
                    _ => None,
                };
            }
            return map(dot_arith(p, b).filter(|_| is_iterate(p, a)), false);
        }
        let [one] = steps[..] else {
            return None;
        };
        if f.compact {
            let each = |path: Id| matches!(self::steps(p, path)[..], [a] if is_iterate(p, a));
            let found = match p.node(one) {
                Node::Call(Op::Map, args) => dot_arith(p, args[0]),
                Node::Array(Some(body)) => match self::steps(p, *body)[..] {
                    [a, b] if is_iterate(p, a) => dot_arith(p, b),
                    _ => None,
                },
                Node::Assign(path, Assign::Update, r) if each(*path) => dot_arith(p, *r),
                Node::Assign(path, Assign::Op(op), r) if is_sum(*op) && each(*path) => {
                    rhs(p, *r, *op).map(|r| (*op, r))
                }
                _ => None,
            };
            if found.is_some() {
                return map(found, true);
            }
        }
        match p.node(one) {
            Node::Call(op, args) if args.is_empty() => match op {
                Op::Length => Some(DocPlan::Length),
                Op::Keys => Some(DocPlan::Keys { sorted: true }),
                Op::KeysUnsorted => Some(DocPlan::Keys { sorted: false }),
                Op::Sort => Some(DocPlan::Sort { unique: false }),
                Op::Unique => Some(DocPlan::Sort { unique: true }),
                _ => None,
            },
            _ => None,
        }
    }
}

pub enum EditOp {
    Set(String),
    Del,
    Arith(Bin, Rhs),
}

/// One member path set, deleted, or changed by a number, in the document or in each element.
pub struct EditPlan {
    pub path: Vec<String>,
    pub op: EditOp,
    pub each: bool,
}

/// `.a.b` or `.[].a.b`.
fn target(p: &Program, id: Id) -> Option<(Vec<String>, bool)> {
    let steps = steps(p, id);
    let each = steps.len() > 1 && is_iterate(p, steps[0]);
    let path = fields(p, &steps[usize::from(each)..]).filter(|k| !k.is_empty())?;
    Some((path.into_iter().map(String::from).collect(), each))
}

impl EditPlan {
    fn of(p: &Program, id: Id, iterate: bool) -> Option<EditPlan> {
        let (path, each, op) = match p.node(id) {
            Node::Del(path) => {
                let (path, each) = target(p, *path)?;
                (path, each, EditOp::Del)
            }
            Node::Assign(path, op, r) => {
                let (path, each) = target(p, *path)?;
                let op = match op {
                    Assign::Set => EditOp::Set(scalar(p, *r)?),
                    Assign::Update => {
                        let (op, rhs) = dot_arith(p, *r)?;
                        EditOp::Arith(op, rhs)
                    }
                    Assign::Op(op) if is_sum(*op) => EditOp::Arith(*op, rhs(p, *r, *op)?),
                    _ => return None,
                };
                (path, each, op)
            }
            Node::Call(Op::Setpath, args) => {
                let Node::Array(Some(body)) = p.node(args[0]) else {
                    return None;
                };
                let name = |id: Id| match p.node(id) {
                    Node::Literal(Value::Str(s)) => Some(s.to_string()),
                    _ => None,
                };
                let path: Option<Vec<_>> = commas(p, *body).into_iter().map(name).collect();
                (path?, false, EditOp::Set(scalar(p, args[1])?))
            }
            _ => return None,
        };
        if (each && !iterate) || path.len() + 1 >= MAX_DEPTH {
            return None;
        }
        Some(EditPlan { path, op, each })
    }

    pub fn new(p: &Program, root: Id, f: &Format) -> Option<EditPlan> {
        let [one] = steps(p, root)[..] else {
            return None;
        };
        if !f.compact || f.sorted {
            return None;
        }
        if let Some(plan) = EditPlan::of(p, one, true) {
            return Some(plan);
        }
        let inner = match p.node(one) {
            Node::Call(Op::Map, args) => args[0],
            Node::Array(Some(body)) => match steps(p, *body)[..] {
                [a, b] if is_iterate(p, a) => b,
                _ => return None,
            },
            _ => return None,
        };
        let plan = EditPlan::of(p, inner, false)?;
        Some(EditPlan { each: true, ..plan })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Agg {
    Stream,
    Count,
    /// Adds a field or a pair of fields of each element.
    Add,
    /// Adds the elements themselves.
    AddSelf,
    Map,
}

/// `.a.b[] | f`, or `[...]` of it, or its `length` or `add`.
pub struct ArrayPlan {
    pub prefix: Vec<String>,
    pub elem: Option<FastPlan>,
    pub agg: Agg,
    /// A sum that starts at 0 instead of null.
    pub zero: bool,
}

impl ArrayPlan {
    fn of(
        p: &Program,
        prefix: Vec<&str>,
        tail: &[Id],
        agg: Agg,
        f: &Format,
        root: Option<usize>,
    ) -> Option<ArrayPlan> {
        let prefix = prefix.into_iter().map(String::from).collect();
        if tail.is_empty() {
            let ok = agg == Agg::Count || (agg == Agg::Stream && !f.sorted);
            return ok.then_some(ArrayPlan {
                prefix,
                elem: None,
                agg,
                zero: false,
            });
        }
        let inner = match agg {
            Agg::Map => Format {
                compact: true,
                style: Style::Json,
                ..*f
            },
            _ => *f,
        };
        let pairs = matches!(agg, Agg::Add | Agg::Map | Agg::Stream);
        let plan = FastPlan::of(p, tail, &inner, root, pairs)?;
        let ok = match agg {
            Agg::AddSelf => false,
            Agg::Add => matches!(plan.emit, Emit::Field(_) | Emit::Pair(..)),
            // These can fail on a value, so counting has to evaluate them.
            Agg::Count => !matches!(
                plan.emit,
                Emit::Template { .. }
                    | Emit::Arith { .. }
                    | Emit::Pair(..)
                    | Emit::Op(_, Op::AsciiDowncase | Op::AsciiUpcase | Op::Length)
            ),
            _ => true,
        };
        ok.then_some(ArrayPlan {
            prefix,
            elem: Some(plan),
            agg,
            zero: false,
        })
    }

    /// Splits `.a.b[] | rest`.
    fn split<'a, 'b>(p: &'a Program, steps: &'b [Id]) -> Option<(Vec<&'a str>, &'b [Id])> {
        let at = steps.iter().position(|id| is_iterate(p, *id))?;
        let prefix = fields(p, &steps[..at]).filter(|k| k.len() <= MAX_DEPTH)?;
        Some((prefix, &steps[at + 1..]))
    }

    pub fn new(p: &Program, root: Id, f: &Format) -> Option<ArrayPlan> {
        let all = steps(p, root);
        let (last, up) = all.split_last()?;
        let own_sum = |prefix: Vec<&str>, zero| ArrayPlan {
            prefix: prefix.into_iter().map(String::from).collect(),
            elem: None,
            agg: Agg::AddSelf,
            zero,
        };
        let is_add = matches!(p.node(*last), Node::Call(Op::Add, args) if args.is_empty());
        if is_add && let Some(prefix) = fields(p, up).filter(|k| k.len() <= MAX_DEPTH) {
            return Some(own_sum(prefix, false));
        }
        // `[.a[] | f]` or `.a | map(f)`.
        let mapped = |steps: &[Id], agg| {
            let (last, up) = steps.split_last()?;
            match p.node(*last) {
                Node::Array(Some(body)) if up.is_empty() => {
                    let inner = self::steps(p, *body);
                    let (prefix, tail) = ArrayPlan::split(p, &inner)?;
                    Some(ArrayPlan::of(p, prefix, tail, agg, f, None))
                }
                Node::Call(Op::Map, args) => {
                    let prefix = fields(p, up).filter(|k| k.len() <= MAX_DEPTH)?;
                    Some(ArrayPlan::of(
                        p,
                        prefix,
                        &self::steps(p, args[0]),
                        agg,
                        f,
                        None,
                    ))
                }
                _ => None,
            }
        };
        if f.compact
            && let Some(plan) = mapped(&all, Agg::Map)
        {
            return plan;
        }
        if !up.is_empty() && (is_add || is_length(p, *last)) {
            return mapped(up, if is_add { Agg::Add } else { Agg::Count })?;
        }
        let var = |pat: &Patterns| match pat.arms[..] {
            [Pattern::Var(slot)] => Some(slot),
            _ => None,
        };
        if up.is_empty() {
            match p.node(*last) {
                // `reduce .a[] as $x (0; . + $x.b)`
                Node::Reduce {
                    expr,
                    pat,
                    init,
                    update,
                } if matches!(p.node(*init), Node::Literal(Value::Int(0))) => {
                    let source = steps(p, *expr);
                    let (prefix, []) = ArrayPlan::split(p, &source)? else {
                        return None;
                    };
                    let Node::Binary(Bin::Add, l, r) = p.node(*update) else {
                        return None;
                    };
                    let right = steps(p, *r);
                    let (first, tail) = right.split_first()?;
                    if !matches!(p.node(*l), Node::Identity) || !is_var(p, *first, var(pat)) {
                        return None;
                    }
                    if tail.is_empty() {
                        return Some(own_sum(prefix, true));
                    }
                    let plan = ArrayPlan::of(p, prefix, tail, Agg::Add, f, None)?;
                    let plain = plan.elem.as_ref().is_some_and(|e| e.pred.is_none());
                    return plain.then_some(ArrayPlan { zero: true, ..plan });
                }
                Node::Bind(expr, pat, body) => {
                    let slot = var(pat)?;
                    let (source, tail) = (steps(p, *expr), steps(p, *body));
                    if source.is_empty() {
                        // `. as $doc | .a[] | {n: ($doc | length)}`
                        let (prefix, tail) = ArrayPlan::split(p, &tail)?;
                        return ArrayPlan::of(p, prefix, tail, Agg::Stream, f, Some(slot));
                    }
                    let (prefix, []) = ArrayPlan::split(p, &source)? else {
                        return None;
                    };
                    let (first, tail) = tail.split_first()?;
                    if tail.is_empty() || !is_var(p, *first, Some(slot)) {
                        return None;
                    }
                    return ArrayPlan::of(p, prefix, tail, Agg::Stream, f, None);
                }
                _ => {}
            }
        }
        let (prefix, tail) = ArrayPlan::split(p, &all)?;
        ArrayPlan::of(p, prefix, tail, Agg::Stream, f, None)
    }

    pub fn needs_root_len(&self) -> bool {
        let fields = match &self.elem {
            Some(FastPlan {
                emit: Emit::Construct { fields, .. },
                ..
            }) => &fields[..],
            _ => &[],
        };
        fields.iter().any(|f| matches!(f.src, Src::RootLen))
    }
}

/// How each document is tried before the evaluator sees it.
pub enum Direct {
    General,
    Identity {
        objects_only: bool,
    },
    Fields(FastPlan),
    Array(ArrayPlan),
    Document(DocPlan),
    Edit(EditPlan),
    /// `sort_by(.k)` or, with `group`, `group_by(.k)`.
    ByKey {
        plan: FastPlan,
        group: bool,
    },
}

impl Direct {
    pub fn new(p: &Program, f: &Format, slurp: bool, unbuffered: bool) -> Direct {
        if slurp || f.zero || f.ascii || f.color || f.seq || f.tab || f.indent != 2 {
            return Direct::General;
        }
        let root = p.root;
        let all = steps(p, root);
        if all.is_empty() {
            return Direct::Identity {
                objects_only: false,
            };
        }
        if let [a, b] = all[..]
            && let (Node::Call(Op::ToEntries, _), Node::Call(Op::FromEntries, _)) =
                (p.node(a), p.node(b))
        {
            return Direct::Identity { objects_only: true };
        }
        if let Some(plan) = FastPlan::new(p, root, f) {
            return Direct::Fields(plan);
        }
        if let Some(plan) = ArrayPlan::new(p, root, f) {
            if unbuffered && plan.agg == Agg::Stream {
                return Direct::General;
            }
            return Direct::Array(plan);
        }
        if let Some(plan) = DocPlan::new(p, root, f) {
            let many = matches!(
                plan,
                DocPlan::Kinds(_) | DocPlan::MapNumber { wrap: false, .. }
            );
            if unbuffered && many {
                return Direct::General;
            }
            return Direct::Document(plan);
        }
        if let [one] = all[..]
            && f.compact
            && !f.sorted
            && let Node::Call(op @ (Op::SortBy | Op::GroupBy), args) = p.node(one)
        {
            let key = Format {
                style: Style::Json,
                ..*f
            };
            if let Some(plan) = FastPlan::new(p, args[0], &key).filter(FastPlan::is_plain_field) {
                return Direct::ByKey {
                    plan,
                    group: *op == Op::GroupBy,
                };
            }
        }
        match EditPlan::new(p, root, f) {
            Some(plan) => Direct::Edit(plan),
            None => Direct::General,
        }
    }
}
