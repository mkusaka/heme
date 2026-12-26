//! The compiled query: one node arena, functions, and per-node flow facts.
use crate::jstr::JStr;
use crate::ops::Op;
use crate::value::Value;

pub type Id = u32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Alt,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Assign {
    Set,
    Update,
    Op(Bin),
    Alt,
}

pub enum Key {
    Name(crate::jstr::JStr),
    Expr(Id),
}

pub struct Entry {
    pub key: Key,
    pub value: Id,
}

pub enum Pattern {
    Var(usize),
    Array(Vec<Pattern>),
    Object(Vec<(Key, Pattern)>),
}

/// The `?//` alternatives of one binding. One arm keeps the first value a repeated name takes;
/// several arms keep the last.
pub struct Patterns {
    pub arms: Vec<Pattern>,
    pub width: usize,
}

pub struct Regex {
    pub op: Op,
    pub pattern: Id,
    pub flags: Option<Id>,
    pub replace: Option<Id>,
}

pub enum Node {
    FreshLabel,
    Identity,
    /// `.name`, `."name"`, or `.["name"]`; also `.[n]` with a literal number.
    Index {
        key: Value,
        optional: bool,
    },
    DynIndex {
        target: Id,
        key: Id,
        optional: bool,
    },
    DynSlice {
        target: Id,
        from: Option<Id>,
        to: Option<Id>,
        optional: bool,
    },
    Iterate {
        optional: bool,
    },
    Pipe(Id, Id),
    Comma(Id, Id),
    Literal(Value),
    Array(Option<Id>),
    Object(Vec<Entry>),
    Regex(Regex),
    Call(Op, Vec<Id>),
    Binary(Bin, Id, Id),
    Negate(Id),
    If(Id, Id, Id),
    Global(usize),
    Var {
        levels: usize,
        slot: usize,
    },
    CallUser {
        func: usize,
        holder: usize,
        args: Vec<Id>,
    },
    CallParam {
        func: usize,
        holder: usize,
        slot: usize,
    },
    Try(Id, Option<Id>),
    Bind(Id, Patterns, Id),
    Reduce {
        expr: Id,
        pat: Patterns,
        init: Id,
        update: Id,
    },
    Foreach {
        expr: Id,
        pat: Patterns,
        init: Id,
        update: Id,
        extract: Option<Id>,
    },
    Assign(Id, Assign, Id),
    Del(Id),
}

impl Node {
    /// Whether it reads the input stream or the clock, writes to stderr, or ends the run.
    pub fn has_effects(&self) -> bool {
        matches!(
            self,
            Node::Call(
                Op::Debug
                    | Op::Stderr
                    | Op::Halt
                    | Op::HaltError
                    | Op::Now
                    | Op::Input
                    | Op::Inputs,
                _
            )
        )
    }
}

pub struct Param {
    pub name: String,
    pub is_val: bool,
}

pub struct Func {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Id,
}

/// What a variable read proves about the tracked path (see `origin.rs`).
#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Unknown,
    Input,
    Selected,
}

pub struct Program {
    pub nodes: Vec<Node>,
    pub funcs: Vec<Func>,
    pub vars: Vec<(String, Value)>,
    pub root: Id,
    /// True when the node can produce more than one output.
    pub multi: Vec<bool>,
    pub origins: Vec<Origin>,
    /// Container constructors in the query: how much one loop step can deepen a value.
    pub wraps: usize,
    /// Static path steps, which bound how much an assignment nests.
    pub steps: usize,
    pub origin_dir: String,
    pub libraries: Vec<std::path::PathBuf>,
}

impl Program {
    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }
    pub fn multi(&self, id: Id) -> bool {
        self.multi[id as usize]
    }
    /// Whether the filter itself reads the input stream or its position.
    pub fn reads_source(&self) -> bool {
        self.nodes.iter().any(|n| {
            matches!(
                n,
                Node::Call(
                    Op::Input | Op::Inputs | Op::InputFilename | Op::InputLineNumber,
                    _
                )
            )
        })
    }
}

/// A pipeline's stages in execution order.
pub fn flatten(nodes: &[Node], id: Id) -> Vec<Id> {
    let (mut out, mut todo) = (vec![], vec![id]);
    while let Some(id) = todo.pop() {
        if let Node::Pipe(a, b) = nodes[id as usize] {
            todo.push(b);
            todo.push(a);
        } else {
            out.push(id);
        }
    }
    out
}

/// Finds the nodes that can branch. Function bodies and filter arguments are forward
/// references, so this runs to a fixed point.
pub fn plan_flow(nodes: &[Node], funcs: &[Func]) -> Vec<bool> {
    let mut m = vec![false; nodes.len()];
    let mut filters: Vec<Vec<bool>> = funcs.iter().map(|f| vec![false; f.params.len()]).collect();
    loop {
        let mut changed = false;
        for (i, n) in nodes.iter().enumerate() {
            let many = match n {
                Node::CallParam { func, slot, .. } => filters[*func][*slot],
                Node::CallUser { func, args, .. } => {
                    let mut many = m[funcs[*func].body as usize];
                    for (j, a) in args.iter().enumerate() {
                        if m[*a as usize] {
                            many |= funcs[*func].params[j].is_val;
                            changed |= !filters[*func][j];
                            filters[*func][j] = true;
                        }
                    }
                    many
                }
                n => branches(n, &m),
            };
            changed |= many != m[i];
            m[i] = many;
        }
        if !changed {
            return m;
        }
    }
}

fn pattern_branches(p: &Pattern, m: &[bool]) -> bool {
    match p {
        Pattern::Var(_) => false,
        Pattern::Array(a) => a.iter().any(|p| pattern_branches(p, m)),
        Pattern::Object(f) => f
            .iter()
            .any(|(k, p)| matches!(k, Key::Expr(e) if m[*e as usize]) || pattern_branches(p, m)),
    }
}

fn branches(n: &Node, m: &[bool]) -> bool {
    let on = |id: &Id| m[*id as usize];
    let opt = |id: &Option<Id>| id.as_ref().is_some_and(on);
    match n {
        Node::Iterate { .. } | Node::Comma(..) | Node::Foreach { .. } => true,
        Node::Pipe(a, b) | Node::Binary(_, a, b) => on(a) || on(b),
        Node::Negate(a) => on(a),
        Node::Bind(e, p, b) => {
            // Later arms also catch faults from downstream, so those must run inside.
            on(e) || on(b) || p.arms.len() > 1 || pattern_branches(&p.arms[0], m)
        }
        Node::If(a, b, c) => on(a) || on(b) || on(c),
        Node::Regex(r) => !matches!(r.op, Op::Test | Op::Split) || on(&r.pattern) || opt(&r.flags),
        Node::DynIndex { target, key, .. } => on(target) || on(key),
        Node::DynSlice {
            target, from, to, ..
        } => on(target) || opt(from) || opt(to),
        Node::Assign(_, op, rhs) => *op != Assign::Update && on(rhs),
        Node::Reduce { init, .. } => on(init),
        Node::Try(b, h) => on(b) || opt(h),
        Node::Object(e) => e
            .iter()
            .any(|e| on(&e.value) || matches!(&e.key, Key::Expr(k) if on(k))),
        Node::Call(op, args) => match op {
            Op::Range | Op::Inputs | Op::Tostream | Op::Fromstream | Op::TruncateStream => true,
            Op::Repeat | Op::Combinations | Op::Recurse | Op::RecurseDown => true,
            Op::Paths | Op::LeafPaths | Op::Path | Op::While | Op::Until => true,
            Op::First | Op::Last | Op::Isempty | Op::Any | Op::All | Op::InStream => false,
            Op::Add | Op::Map | Op::MapValues | Op::MinBy | Op::MaxBy | Op::Debug => false,
            Op::GroupBy | Op::SortBy | Op::UniqueBy | Op::Error | Op::HaltError => false,
            Op::IndexStream | Op::Pick | Op::WithEntries => false,
            Op::Limit | Op::Skip | Op::Walk | Op::JoinIndex => true,
            Op::Nth if args.len() == 2 => on(&args[0]),
            _ => args.iter().any(on),
        },
        _ => false,
    }
}

/// How a document is read for the query.
pub enum Reading {
    Whole,
    /// Only parts of it are looked at.
    Parts(Want),
}

/// The parts of a value that a query looks at. Whatever is not an object is always kept.
#[derive(Default)]
pub struct Want {
    pub all: bool,
    pub members: Vec<(JStr, Want)>,
}

impl Want {
    fn at(&mut self, path: &[usize]) -> &mut Want {
        path.iter().fold(self, |w, i| &mut w.members[*i].1)
    }
}

/// Where in the document a filter's outputs may lie; values that it built are not listed.
type Places = Vec<Vec<usize>>;

impl Program {
    pub fn reading(&self) -> Reading {
        let mut want = Want::default();
        self.keep(self.root, &[], &mut want);
        if want.all {
            return Reading::Whole;
        }
        Reading::Parts(want)
    }

    /// Notes what a filter reads when its outputs are used in full.
    fn keep(&self, id: Id, at: &[usize], want: &mut Want) {
        for p in self.places(id, at, want) {
            want.at(&p).all = true;
        }
    }

    /// Notes what a filter reads from the part of the document at `at`.
    fn places(&self, id: Id, at: &[usize], want: &mut Want) -> Places {
        match self.node(id) {
            Node::Identity => vec![at.to_vec()],
            Node::Literal(_) | Node::Global(_) | Node::Array(None) => vec![],
            Node::Index {
                key: Value::Str(k), ..
            } => {
                let w = want.at(at);
                let i = w.members.iter().position(|m| m.0 == *k).unwrap_or_else(|| {
                    w.members.push((k.clone(), Want::default()));
                    w.members.len() - 1
                });
                vec![[at, &[i]].concat()]
            }
            Node::Pipe(a, b) => {
                let from = self.places(*a, at, want);
                from.iter().flat_map(|p| self.places(*b, p, want)).collect()
            }
            Node::Comma(a, b) => {
                let mut all = self.places(*a, at, want);
                all.extend(self.places(*b, at, want));
                all
            }
            Node::If(c, t, e) => {
                self.keep(*c, at, want);
                let mut all = self.places(*t, at, want);
                all.extend(self.places(*e, at, want));
                all
            }
            Node::Try(b, None) => self.places(*b, at, want),
            Node::Array(Some(e)) | Node::Negate(e) => {
                self.keep(*e, at, want);
                vec![]
            }
            Node::Object(entries) => {
                for e in entries {
                    if let Key::Expr(k) = &e.key {
                        self.keep(*k, at, want);
                    }
                    self.keep(e.value, at, want);
                }
                vec![]
            }
            Node::Binary(_, a, b) => {
                self.keep(*a, at, want);
                self.keep(*b, at, want);
                vec![]
            }
            Node::Call(Op::Select, args) => {
                self.keep(args[0], at, want);
                vec![at.to_vec()]
            }
            Node::Call(Op::Empty, _) => vec![],
            _ => {
                want.at(at).all = true;
                vec![]
            }
        }
    }
}
