//! The evaluator. `one` answers nodes that make at most one value and hands ownership through,
//! so folds edit their accumulator in place. `many` pushes a generator's values into a callback;
//! a fault raised by the callback passes through every `try` between it and its source.
use crate::ast::{Assign, Bin, Id, Key, Node, Pattern, Patterns, Program};
use crate::builtins;
use crate::input::Feed;
use crate::json::MAX_TREE;
use crate::ops::Op;
use crate::paths;
use crate::regex::Cache;
use crate::value::{self, Obj, Rule, Value, take_rc};
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

pub enum Exc {
    /// A catchable error with its payload.
    Err(Value),
    /// An error from downstream of the `try` with this number, which must not catch it.
    Passing(u64, Value),
    /// Unwinds to the generator consumer that has seen enough.
    Cut(u64),
    Halt(i64),
    /// Standard output cannot be written.
    Output(String),
}

pub type R<T = ()> = Result<T, Exc>;
pub type Out<'a> = &'a mut dyn FnMut(Value) -> R;

impl Exc {
    /// Marks an error that a `try` body's consumer raised.
    pub fn passing(self, id: u64) -> Exc {
        match self {
            Exc::Err(e) => Exc::Passing(id, e),
            e => e,
        }
    }

    /// The payload that the `try` numbered `id` catches, if its body failed by itself.
    pub fn caught(r: R, id: u64) -> R<Option<Value>> {
        match r {
            Ok(()) => Ok(None),
            Err(Exc::Err(e)) => Ok(Some(e)),
            Err(Exc::Passing(i, e)) if i == id => Err(Exc::Err(e)),
            Err(e) => Err(e),
        }
    }
}

impl From<String> for Exc {
    fn from(s: String) -> Exc {
        Exc::Err(Value::from(s))
    }
}
impl From<&str> for Exc {
    fn from(s: &str) -> Exc {
        Exc::Err(Value::from(s))
    }
}

pub fn fail<T>(s: impl Into<String>) -> R<T> {
    Err(Exc::from(s.into()))
}

/// A lexical frame: a binding's variables, or a call's arguments.
pub struct Frame {
    parent: Env,
    vars: Vars,
    funcs: Vec<(Id, Env)>,
}
pub type Env = Option<Rc<Frame>>;

enum Vars {
    One(Value),
    Many(Vec<Value>),
}

fn up(env: &Env, levels: usize) -> &Frame {
    let mut f = env.as_ref();
    for _ in 0..levels {
        f = f.and_then(|x| x.parent.as_ref());
    }
    // The parser resolves every reference against the scopes that build these frames.
    f.expect("a resolved name has a frame")
}

fn bind(parent: &Env, vars: Vars) -> Env {
    Some(Rc::new(Frame {
        parent: parent.clone(),
        vars,
        funcs: vec![],
    }))
}

/// Steps before a runaway loop becomes an error.
pub const MAX_STEPS: usize = 1_000_000;
/// Nested calls before runaway recursion becomes an error.
const MAX_CALLS: usize = 4096;

pub struct Run {
    pub prog: &'static Program,
    pub libs: crate::parse::Libs,
    pub feed: RefCell<Feed>,
    pub regexes: RefCell<Cache>,
    pub keys: RefCell<crate::json::Keys>,
    calls: Cell<usize>,
    labels: Cell<u64>,
    cuts: Cell<u64>,
}

/// Bounds how deep a loop can grow a value without measuring it on every step.
pub struct Growth {
    per_step: usize,
    grown: usize,
    next: usize,
}

impl Growth {
    pub fn new(run: &Run) -> Growth {
        Growth {
            per_step: run.prog.wraps + 1,
            grown: 0,
            next: MAX_TREE / 2,
        }
    }
    pub fn step(&mut self, v: &Value) -> R {
        self.grown += self.per_step;
        if self.grown < self.next {
            return Ok(());
        }
        self.next = self.grown * 2;
        Self::check(v)
    }
    pub fn end(&self, v: &Value) -> R {
        if self.grown < MAX_TREE {
            return Ok(());
        }
        Self::check(v)
    }
    fn check(v: &Value) -> R {
        Ok(value::note_deep(v, 0)?)
    }
}

impl Run {
    pub fn new(prog: &'static Program, libs: crate::parse::Libs, feed: Feed) -> Run {
        Run {
            prog,
            libs,
            feed: RefCell::new(feed),
            regexes: RefCell::default(),
            keys: RefCell::new(crate::json::Keys::new()),
            calls: Cell::new(0),
            labels: Cell::new(0),
            cuts: Cell::new(0),
        }
    }

    pub fn called<T>(&self, f: impl FnOnce() -> R<T>) -> R<T> {
        let n = self.calls.get();
        if n >= MAX_CALLS {
            return fail("recursion limit exceeded");
        }
        self.calls.set(n + 1);
        let r = f();
        self.calls.set(n);
        r
    }

    pub fn new_cut(&self) -> u64 {
        self.cuts.set(self.cuts.get() + 1);
        self.cuts.get()
    }

    /// Runs `f` until it raises the cut it is given.
    pub fn until_cut(&self, f: impl FnOnce(u64) -> R) -> R {
        let id = self.new_cut();
        match f(id) {
            Err(Exc::Cut(c)) if c == id => Ok(()),
            r => r,
        }
    }

    /// The first value, evaluating no further than that.
    pub fn first(&self, id: Id, env: &Env, input: Value) -> R<Option<Value>> {
        if !self.prog.multi(id) {
            return self.one(id, env, input);
        }
        let mut got = None;
        self.until_cut(|cut| {
            self.many(id, env, input, &mut |v| {
                got = Some(v);
                Err(Exc::Cut(cut))
            })
        })?;
        Ok(got)
    }

    pub fn collect(&self, id: Id, env: &Env, input: Value) -> R<Vec<Value>> {
        let mut items = vec![];
        self.each(id, env, input, &mut |v| {
            items.push(v);
            Ok(())
        })?;
        Ok(items)
    }

    /// `many` for any node.
    pub fn each(&self, id: Id, env: &Env, input: Value, out: Out) -> R {
        if self.prog.multi(id) {
            return self.many(id, env, input, out);
        }
        match self.one(id, env, input)? {
            Some(v) => out(v),
            None => Ok(()),
        }
    }

    pub fn var(&self, env: &Env, levels: usize, slot: usize) -> Value {
        match &up(env, levels).vars {
            Vars::One(v) => v.clone(),
            Vars::Many(v) => v[slot].clone(),
        }
    }

    pub fn param<'a>(&self, env: &'a Env, holder: usize, slot: usize) -> &'a (Id, Env) {
        &up(env, holder).funcs[slot]
    }

    /// Opens a call's frame for each combination of its `$value` arguments, first one outermost.
    pub fn with_call(
        &self,
        func: usize,
        holder: usize,
        args: &[Id],
        env: &Env,
        input: &Value,
        k: &mut dyn FnMut(&Env) -> R,
    ) -> R {
        let params = &self.prog.funcs[func].params;
        let vals: Vec<Id> = (0..args.len())
            .filter(|i| params[*i].is_val)
            .map(|i| args[i])
            .collect();
        self.combine(&vals, env, input, vec![], &mut |vars| {
            k(&self.frame(holder, args, env, vars))
        })
    }

    fn frame(&self, holder: usize, args: &[Id], env: &Env, vars: Vec<Value>) -> Env {
        let mut parent = env.clone();
        for _ in 0..holder {
            parent = parent.and_then(|f| f.parent.clone());
        }
        Some(Rc::new(Frame {
            parent,
            vars: Vars::Many(vars),
            funcs: args.iter().map(|a| (*a, env.clone())).collect(),
        }))
    }

    fn combine(
        &self,
        ids: &[Id],
        env: &Env,
        input: &Value,
        mut got: Vec<Value>,
        k: &mut dyn FnMut(Vec<Value>) -> R,
    ) -> R {
        let mut rest = ids;
        while let Some((id, tail)) = rest.split_first() {
            if self.prog.multi(*id) {
                return self.many(*id, env, input.clone(), &mut |v| {
                    let mut next = got.clone();
                    next.push(v);
                    self.combine(tail, env, input, next, k)
                });
            }
            match self.one(*id, env, input.clone())? {
                Some(v) => got.push(v),
                None => return Ok(()),
            }
            rest = tail;
        }
        k(got)
    }

    // ---- at most one value

    pub fn one(&self, id: Id, env: &Env, input: Value) -> R<Option<Value>> {
        let (mut id, mut input) = (id, input);
        loop {
            return Ok(Some(match self.prog.node(id) {
                Node::Pipe(a, b) => {
                    match self.one(*a, env, input)? {
                        Some(v) => input = v,
                        None => return Ok(None),
                    }
                    id = *b;
                    continue;
                }
                Node::Identity => input,
                Node::Index { key, optional } => {
                    return paths::step(input, key, *optional);
                }
                Node::Literal(v) => v.clone(),
                Node::Global(i) => self.prog.vars[*i].1.clone(),
                Node::Var { levels, slot } => self.var(env, *levels, *slot),
                Node::Binary(op, a, b) => match op {
                    Bin::And | Bin::Or => {
                        let Some(l) = self.one(*a, env, input.clone())? else {
                            return Ok(None);
                        };
                        if l.truthy() == (*op == Bin::Or) {
                            return Ok(Some(Value::Bool(l.truthy())));
                        }
                        match self.one(*b, env, input)? {
                            Some(r) => Value::Bool(r.truthy()),
                            None => return Ok(None),
                        }
                    }
                    Bin::Alt => {
                        match self.one(*a, env, input.clone()) {
                            Ok(Some(v)) if v.truthy() => return Ok(Some(v)),
                            Ok(_) => {}
                            Err(e) => return Err(e),
                        }
                        id = *b;
                        continue;
                    }
                    _ => {
                        let Some(r) = self.one(*b, env, input.clone())? else {
                            return Ok(None);
                        };
                        let Some(l) = self.one(*a, env, input)? else {
                            return Ok(None);
                        };
                        binary(*op, l, r)?
                    }
                },
                Node::Negate(e) => match self.one(*e, env, input)? {
                    Some(v) => value::negate(&v)?,
                    None => return Ok(None),
                },
                Node::If(c, t, e) => {
                    let Some(c) = self.one(*c, env, input.clone())? else {
                        return Ok(None);
                    };
                    id = if c.truthy() { *t } else { *e };
                    continue;
                }
                Node::Array(None) => Value::arr(vec![]),
                Node::Array(Some(e)) => value::guard(Value::arr(self.collect(*e, env, input)?))?,
                Node::Object(entries) => {
                    let mut items = Obj::new();
                    for e in entries {
                        let k = match &e.key {
                            Key::Name(k) => Value::Str(k.clone()),
                            Key::Expr(k) => match self.one(*k, env, input.clone())? {
                                Some(k) => k,
                                None => return Ok(None),
                            },
                        };
                        let Some(v) = self.one(e.value, env, input.clone())? else {
                            return Ok(None);
                        };
                        insert(&mut items, k, v)?;
                    }
                    value::guard(Value::obj(items))?
                }
                Node::DynIndex {
                    target,
                    key,
                    optional,
                } => {
                    let Some(k) = self.one(*key, env, input.clone())? else {
                        return Ok(None);
                    };
                    let Some(t) = self.one(*target, env, input)? else {
                        return Ok(None);
                    };
                    return paths::step(t, &k, *optional);
                }
                Node::DynSlice {
                    target,
                    from,
                    to,
                    optional,
                } => {
                    let bound = |b: &Option<Id>| match b {
                        Some(b) => self.one(*b, env, input.clone()),
                        None => Ok(Some(Value::Null)),
                    };
                    let Some(from) = bound(from)? else {
                        return Ok(None);
                    };
                    let Some(to) = bound(to)? else {
                        return Ok(None);
                    };
                    let Some(t) = self.one(*target, env, input)? else {
                        return Ok(None);
                    };
                    return paths::step(t, &paths::slice_key(from, to), *optional);
                }
                Node::Try(body, handler) => {
                    match self.one(*body, env, input) {
                        Err(Exc::Err(e)) => {
                            let Some(h) = handler else {
                                return Ok(None);
                            };
                            (id, input) = (*h, e);
                        }
                        r => return r,
                    }
                    continue;
                }
                Node::Bind(e, pat, body) => {
                    let Some(v) = self.one(*e, env, input.clone())? else {
                        return Ok(None);
                    };
                    let inner = match &pat.arms[0] {
                        Pattern::Var(0) => bind(env, Vars::One(v)),
                        _ => {
                            let mut inner = None;
                            self.destructure(pat, env, v, &mut |e| {
                                inner = e.clone();
                                Ok(())
                            })?;
                            if inner.is_none() {
                                return Ok(None);
                            }
                            inner
                        }
                    };
                    return self.one(*body, &inner, input);
                }
                Node::Reduce {
                    expr,
                    pat,
                    init,
                    update,
                } => {
                    let Some(acc) = self.one(*init, env, input.clone())? else {
                        return Ok(None);
                    };
                    self.reduce(*expr, pat, acc, *update, env, input)?
                }
                Node::CallUser { func, holder, args } => {
                    // Nothing here branches, so the input can move into the body.
                    let mut vals = vec![];
                    for (p, a) in self.prog.funcs[*func].params.iter().zip(args) {
                        if p.is_val {
                            let Some(v) = self.one(*a, env, input.clone())? else {
                                return Ok(None);
                            };
                            vals.push(v);
                        }
                    }
                    let inner = self.frame(*holder, args, env, vals);
                    return self.called(|| self.one(self.prog.funcs[*func].body, &inner, input));
                }
                Node::CallParam { holder, slot, .. } => {
                    let (body, inner) = self.param(env, *holder, *slot);
                    return self.called(|| self.one(*body, inner, input));
                }
                Node::Assign(path, op, rhs) => {
                    let rv = if *op == Assign::Update {
                        Value::Null
                    } else {
                        match self.one(*rhs, env, input.clone())? {
                            Some(v) => v,
                            None => return Ok(None),
                        }
                    };
                    self.assign(*path, *op, *rhs, rv, env, input)?
                }
                Node::Del(path) => {
                    let ps = self.collect_paths(*path, env, &input)?;
                    paths::delete(input, ps)?
                }
                Node::FreshLabel => {
                    let n = self.labels.get();
                    self.labels.set(n + 1);
                    let mut o = Obj::new();
                    o.set("__jq".into(), Value::Num(n as f64));
                    Value::obj(o)
                }
                Node::Regex(r) => {
                    let Some(p) = self.one(r.pattern, env, input.clone())? else {
                        return Ok(None);
                    };
                    let f = match r.flags {
                        Some(f) => match self.one(f, env, input.clone())? {
                            Some(f) => Some(f),
                            None => return Ok(None),
                        },
                        None => None,
                    };
                    let mut got = None;
                    self.regex(r, env, &input, p, f, &mut |v| {
                        got = Some(v);
                        Ok(())
                    })?;
                    return Ok(got);
                }
                Node::Call(op, args) => {
                    return self.call_one(*op, args, env, input);
                }
                Node::Iterate { .. } | Node::Comma(..) | Node::Foreach { .. } => {
                    unreachable!("generators are flagged by plan_flow")
                }
            }));
        }
    }

    // ---- any number of values

    pub fn many(&self, id: Id, env: &Env, input: Value, out: Out) -> R {
        let (mut id, mut input) = (id, input);
        loop {
            if !self.prog.multi(id) {
                return match self.one(id, env, input)? {
                    Some(v) => out(v),
                    None => Ok(()),
                };
            }
            match self.prog.node(id) {
                Node::Pipe(a, b) => {
                    if self.prog.multi(*a) {
                        return self.many(*a, env, input, &mut |v| self.many(*b, env, v, out));
                    }
                    match self.one(*a, env, input)? {
                        Some(v) => input = v,
                        None => return Ok(()),
                    }
                    id = *b;
                }
                Node::Comma(a, b) => {
                    self.many(*a, env, input.clone(), out)?;
                    id = *b;
                }
                Node::Iterate { optional } => return iterate(input, *optional, out),
                Node::If(c, t, e) => {
                    if self.prog.multi(*c) {
                        return self.many(*c, env, input.clone(), &mut |c| {
                            let arm = if c.truthy() { *t } else { *e };
                            self.many(arm, env, input.clone(), out)
                        });
                    }
                    let Some(c) = self.one(*c, env, input.clone())? else {
                        return Ok(());
                    };
                    id = if c.truthy() { *t } else { *e };
                }
                Node::Bind(e, pat, body) => {
                    if self.prog.multi(*e) {
                        return self.many(*e, env, input.clone(), &mut |v| {
                            self.destructure(pat, env, v, &mut |inner| {
                                self.many(*body, inner, input.clone(), out)
                            })
                        });
                    }
                    let Some(v) = self.one(*e, env, input.clone())? else {
                        return Ok(());
                    };
                    return self.destructure(pat, env, v, &mut |inner| {
                        self.many(*body, inner, input.clone(), out)
                    });
                }
                Node::Binary(op, a, b) => return self.binary_many(*op, *a, *b, env, input, out),
                Node::Negate(e) => {
                    return self.many(*e, env, input, &mut |v| out(value::negate(&v)?));
                }
                Node::Object(entries) => {
                    return self.object_many(entries, env, &input, Obj::new(), out);
                }
                Node::DynIndex {
                    target,
                    key,
                    optional,
                } => {
                    return self.each(*key, env, input.clone(), &mut |k| {
                        self.each(*target, env, input.clone(), &mut |t| {
                            paths::step(t, &k, *optional)?.map_or(Ok(()), &mut *out)
                        })
                    });
                }
                Node::DynSlice {
                    target,
                    from,
                    to,
                    optional,
                } => {
                    return self.bounds(from, to, env, &input, &mut |key| {
                        self.each(*target, env, input.clone(), &mut |t| {
                            paths::step(t, &key, *optional)?.map_or(Ok(()), &mut *out)
                        })
                    });
                }
                Node::Try(body, handler) => {
                    let mark = self.new_cut();
                    let r = self.many(*body, env, input, &mut |v| {
                        out(v).map_err(|e| e.passing(mark))
                    });
                    let (Some(e), Some(h)) = (Exc::caught(r, mark)?, handler) else {
                        return Ok(());
                    };
                    (id, input) = (*h, e);
                }
                Node::Reduce {
                    expr,
                    pat,
                    init,
                    update,
                } => {
                    return self.each(*init, env, input.clone(), &mut |acc| {
                        out(self.reduce(*expr, pat, acc, *update, env, input.clone())?)
                    });
                }
                Node::Foreach {
                    expr,
                    pat,
                    init,
                    update,
                    extract,
                } => {
                    return self.each(*init, env, input.clone(), &mut |acc| {
                        self.foreach(*expr, pat, acc, *update, *extract, env, input.clone(), out)
                    });
                }
                Node::CallUser { func, holder, args } => {
                    let body = self.prog.funcs[*func].body;
                    return self.called(|| {
                        self.with_call(*func, *holder, args, env, &input, &mut |inner| {
                            self.many(body, inner, input.clone(), out)
                        })
                    });
                }
                Node::CallParam { holder, slot, .. } => {
                    let (body, inner) = self.param(env, *holder, *slot);
                    return self.called(|| self.many(*body, inner, input, out));
                }
                Node::Assign(path, op, rhs) => {
                    return self.many(*rhs, env, input.clone(), &mut |rv| {
                        out(self.assign(*path, *op, *rhs, rv, env, input.clone())?)
                    });
                }
                Node::Regex(r) => {
                    // `match`, `test`, and `capture` read the flags first.
                    let form = matches!(r.op, Op::Test | Op::Match | Op::Capture);
                    let Some(flags) = r.flags else {
                        return self.each(r.pattern, env, input.clone(), &mut |p| {
                            self.regex(r, env, &input, p, None, out)
                        });
                    };
                    let (a, b) = if form {
                        (flags, r.pattern)
                    } else {
                        (r.pattern, flags)
                    };
                    return self.each(a, env, input.clone(), &mut |x| {
                        self.each(b, env, input.clone(), &mut |y| {
                            let (p, f) = if form { (y, x.clone()) } else { (x.clone(), y) };
                            self.regex(r, env, &input, p, Some(f), out)
                        })
                    });
                }
                Node::Call(op, args) => return self.call_many(*op, args, env, input, out),
                _ => unreachable!("plan_flow marks only generators"),
            }
        }
    }

    /// Every slice key that two bound filters make, start outermost.
    pub fn bounds(
        &self,
        from: &Option<Id>,
        to: &Option<Id>,
        env: &Env,
        input: &Value,
        k: &mut dyn FnMut(Value) -> R,
    ) -> R {
        let each = |b: &Option<Id>, f: Out| match b {
            Some(b) => self.each(*b, env, input.clone(), f),
            None => f(Value::Null),
        };
        each(from, &mut |a| {
            each(to, &mut |b| k(paths::slice_key(a.clone(), b)))
        })
    }

    fn binary_many(&self, op: Bin, a: Id, b: Id, env: &Env, input: Value, out: Out) -> R {
        match op {
            Bin::And | Bin::Or => self.each(a, env, input.clone(), &mut |l| {
                if l.truthy() == (op == Bin::Or) {
                    return out(Value::Bool(l.truthy()));
                }
                self.each(b, env, input.clone(), &mut |r| out(Value::Bool(r.truthy())))
            }),
            Bin::Alt => {
                let mut seen = false;
                self.each(a, env, input.clone(), &mut |v| {
                    if !v.truthy() {
                        return Ok(());
                    }
                    seen = true;
                    out(v)
                })?;
                if seen {
                    return Ok(());
                }
                self.each(b, env, input, out)
            }
            _ => self.each(b, env, input.clone(), &mut |r| {
                self.each(a, env, input.clone(), &mut |l| {
                    out(binary(op, l, r.clone())?)
                })
            }),
        }
    }

    fn object_many(
        &self,
        entries: &[crate::ast::Entry],
        env: &Env,
        input: &Value,
        mut row: Obj,
        out: Out,
    ) -> R {
        for (i, e) in entries.iter().enumerate() {
            let key_many = matches!(e.key, Key::Expr(k) if self.prog.multi(k));
            if key_many || self.prog.multi(e.value) {
                let mut with_key = |k: Value| {
                    self.each(e.value, env, input.clone(), &mut |v| {
                        let mut next = row.clone();
                        insert(&mut next, k.clone(), v)?;
                        self.object_many(&entries[i + 1..], env, input, next, out)
                    })
                };
                return match &e.key {
                    Key::Name(k) => with_key(Value::Str(k.clone())),
                    Key::Expr(k) => self.each(*k, env, input.clone(), &mut with_key),
                };
            }
            let k = match &e.key {
                Key::Name(k) => Value::Str(k.clone()),
                Key::Expr(k) => match self.one(*k, env, input.clone())? {
                    Some(k) => k,
                    None => return Ok(()),
                },
            };
            let Some(v) = self.one(e.value, env, input.clone())? else {
                return Ok(());
            };
            insert(&mut row, k, v)?;
        }
        out(value::guard(Value::obj(row))?)
    }

    // ---- bindings and folds

    /// Calls `k` with a frame for each way `pat` matches. A fault in a pattern or in `k` moves
    /// on to the next `?//` alternative.
    pub fn destructure(
        &self,
        pat: &Patterns,
        env: &Env,
        v: Value,
        k: &mut dyn FnMut(&Env) -> R,
    ) -> R {
        let last = pat.arms.len() - 1;
        if last == 0
            && let Pattern::Var(_) = pat.arms[0]
        {
            return k(&bind(env, Vars::One(v)));
        }
        for (i, arm) in pat.arms.iter().enumerate() {
            let row = vec![None; pat.width];
            let r = self.matching(&[(arm, v.clone())], env, row, last > 0, &mut |row| {
                let vars = row.into_iter().map(|v| v.unwrap_or(Value::Null)).collect();
                k(&bind(env, Vars::Many(vars)))
            });
            match r {
                Err(Exc::Err(_) | Exc::Passing(..)) if i < last => {}
                r => return r,
            }
        }
        Ok(())
    }

    /// Matches the pending `(pattern, value)` pairs, last first, extending `row`.
    fn matching(
        &self,
        todo: &[(&Pattern, Value)],
        env: &Env,
        mut row: Vec<Option<Value>>,
        overwrite: bool,
        k: &mut dyn FnMut(Vec<Option<Value>>) -> R,
    ) -> R {
        let mut todo = todo.to_vec();
        while let Some((p, v)) = todo.pop() {
            match p {
                Pattern::Var(slot) => {
                    if overwrite || row[*slot].is_none() {
                        row[*slot] = Some(v);
                    }
                }
                Pattern::Array(parts) => {
                    // Elements are read from the last one back.
                    let i = parts.len() - 1;
                    self.array_rest(&todo, parts, i, v, env, row, overwrite, k)?;
                    return Ok(());
                }
                Pattern::Object(fields) => {
                    return self.object_rest(&todo, fields, v, env, row, overwrite, k);
                }
            }
        }
        k(row)
    }

    #[allow(clippy::too_many_arguments)]
    fn array_rest(
        &self,
        todo: &[(&Pattern, Value)],
        parts: &[Pattern],
        i: usize,
        v: Value,
        env: &Env,
        row: Vec<Option<Value>>,
        overwrite: bool,
        k: &mut dyn FnMut(Vec<Option<Value>>) -> R,
    ) -> R {
        let item = paths::step(v.clone(), &Value::Int(i as i64), false)?.unwrap_or(Value::Null);
        self.matching(&[(&parts[i], item)], env, row, overwrite, &mut |row| {
            if i == 0 {
                self.matching(todo, env, row, overwrite, k)
            } else {
                self.array_rest(todo, parts, i - 1, v.clone(), env, row, overwrite, k)
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn object_rest(
        &self,
        todo: &[(&Pattern, Value)],
        fields: &[(Key, Pattern)],
        v: Value,
        env: &Env,
        row: Vec<Option<Value>>,
        overwrite: bool,
        k: &mut dyn FnMut(Vec<Option<Value>>) -> R,
    ) -> R {
        let Some(((key, pat), rest)) = fields.split_first() else {
            return self.matching(todo, env, row, overwrite, k);
        };
        let mut with = |key: Value| {
            let item = paths::step(v.clone(), &key, false)?.unwrap_or(Value::Null);
            self.matching(&[(pat, item)], env, row.clone(), overwrite, &mut |row| {
                self.object_rest(todo, rest, v.clone(), env, row, overwrite, k)
            })
        };
        match key {
            Key::Name(n) => with(Value::Str(n.clone())),
            Key::Expr(e) => self.each(*e, env, v.clone(), &mut with),
        }
    }

    /// Runs a fold step on the owned state and returns its last value, or null without one.
    fn update(&self, id: Id, env: &Env, state: &mut Value) -> R {
        let old = std::mem::replace(state, Value::Null);
        if !self.prog.multi(id) {
            if let Some(v) = self.one(id, env, old)? {
                *state = v;
            }
            return Ok(());
        }
        self.many(id, env, old, &mut |v| {
            *state = v;
            Ok(())
        })
    }

    fn reduce(
        &self,
        expr: Id,
        pat: &Patterns,
        mut acc: Value,
        update: Id,
        env: &Env,
        input: Value,
    ) -> R<Value> {
        let mut growth = Growth::new(self);
        self.each(expr, env, input, &mut |v| {
            self.destructure(pat, env, v, &mut |inner| {
                self.update(update, inner, &mut acc)?;
                growth.step(&acc)
            })
        })?;
        growth.end(&acc)?;
        Ok(acc)
    }

    #[allow(clippy::too_many_arguments)]
    fn foreach(
        &self,
        expr: Id,
        pat: &Patterns,
        mut acc: Value,
        update: Id,
        extract: Option<Id>,
        env: &Env,
        input: Value,
        out: Out,
    ) -> R {
        let mut growth = Growth::new(self);
        self.each(expr, env, input, &mut |v| {
            self.destructure(pat, env, v, &mut |inner| {
                let old = std::mem::replace(&mut acc, Value::Null);
                self.each(update, inner, old, &mut |v| {
                    growth.step(&v)?;
                    acc = v.clone();
                    match extract {
                        Some(e) => self.many(e, inner, v, out),
                        None => out(v),
                    }
                })
            })
        })?;
        growth.end(&acc)
    }

    // ---- assignment

    fn assign(
        &self,
        path: Id,
        op: Assign,
        rhs: Id,
        rv: Value,
        env: &Env,
        input: Value,
    ) -> R<Value> {
        // `.[] |= f` over a whole array or object needs no path list.
        if let Node::Iterate { optional: false } = self.prog.node(path)
            && input.is_container()
        {
            return self.assign_each(op, rhs, &rv, env, input);
        }
        let ps = self.collect_paths(path, env, &input)?;
        let mut base = input;
        let mut gone = vec![];
        let several = ps.len() > 1;
        for p in ps {
            let mut empty = false;
            base = paths::edit(base, &p, &mut |old| {
                Ok(match op {
                    Assign::Set => (rv.clone(), true),
                    Assign::Alt if old.truthy() => (old, false),
                    Assign::Alt => (rv.clone(), true),
                    Assign::Op(b) => (binary(b, old, rv.clone())?, true),
                    Assign::Update => {
                        // A later path may still read a value whose update made nothing.
                        let keep = if several { old.clone() } else { Value::Null };
                        match self.first(rhs, env, old)? {
                            Some(v) => (v, true),
                            None => {
                                empty = true;
                                (keep, false)
                            }
                        }
                    }
                })
            })?
            .0;
            if empty {
                gone.push(p);
            }
        }
        if !gone.is_empty() {
            base = paths::delete(base, gone)?;
        }
        Ok(base)
    }

    fn assign_each(&self, op: Assign, rhs: Id, rv: &Value, env: &Env, input: Value) -> R<Value> {
        let next = |old: Value| -> R<Option<Value>> {
            Ok(match op {
                Assign::Update => self.first(rhs, env, old)?,
                Assign::Set => Some(rv.clone()),
                Assign::Alt if old.truthy() => Some(old),
                Assign::Alt => Some(rv.clone()),
                Assign::Op(b) => Some(binary(b, old, rv.clone())?),
            })
        };
        Ok(match input {
            Value::Arr(a) => {
                let mut keep = Vec::with_capacity(a.len());
                for v in take_rc(a) {
                    keep.extend(next(v)?);
                }
                Value::arr(keep)
            }
            Value::Obj(o) => {
                let mut keep = Vec::with_capacity(o.len());
                for (k, v) in take_rc(o).into_items() {
                    if let Some(v) = next(v)? {
                        keep.push((k, v));
                    }
                }
                Value::obj(Obj::from_unique(keep))
            }
            v => v,
        })
    }

    pub fn collect_paths(&self, path: Id, env: &Env, input: &Value) -> R<Vec<Vec<Value>>> {
        let mut ps = vec![];
        self.paths(path, env, input.clone(), &mut |p| {
            ps.push(p.steps());
            Ok(())
        })?;
        Ok(ps)
    }

    // ---- calls

    fn call_one(&self, op: Op, args: &[Id], env: &Env, input: Value) -> R<Option<Value>> {
        let some = |v| Ok(Some(v));
        match (op, args) {
            (Op::Empty, _) => Ok(None),
            (Op::Not, _) => some(Value::Bool(!input.truthy())),
            (Op::Select, [f]) => {
                let hit = self.one(*f, env, input.clone())?;
                Ok(hit.filter(Value::truthy).map(|_| input))
            }
            (Op::Map, [f]) => {
                let mut items = vec![];
                iterate(input, false, &mut |v| {
                    self.each(*f, env, v, &mut |v| {
                        items.push(v);
                        Ok(())
                    })
                })?;
                some(Value::arr(items))
            }
            (Op::MapValues, [f]) => {
                iterable(&input)?;
                some(self.assign_each(Assign::Update, *f, &Value::Null, env, input)?)
            }
            (Op::First, [f]) => self.first(*f, env, input),
            (Op::Last, [f]) => {
                let mut last = None;
                self.each(*f, env, input, &mut |v| {
                    last = Some(v);
                    Ok(())
                })?;
                Ok(last)
            }
            (Op::Isempty, [f]) => some(Value::Bool(self.first(*f, env, input)?.is_none())),
            (Op::Any | Op::All, _) => {
                let all = op == Op::All;
                let mut found = false;
                self.until_cut(|cut| {
                    let mut probe = |v: Value| {
                        if v.truthy() != all {
                            found = true;
                            return Err(Exc::Cut(cut));
                        }
                        Ok(())
                    };
                    match args {
                        [] => iterate(input, false, &mut probe),
                        [f] => iterate(input, false, &mut |v| self.each(*f, env, v, &mut probe)),
                        [g, f, ..] => {
                            self.each(*g, env, input, &mut |v| self.each(*f, env, v, &mut probe))
                        }
                    }
                })?;
                some(Value::Bool(found != all))
            }
            (Op::InStream, [f]) => some(Value::Bool(self.any_equal(*f, env, &input, &input)?)),
            (Op::InStream, [src, s]) => {
                let mut found = false;
                self.until_cut(|cut| {
                    self.each(*s, env, input.clone(), &mut |v| {
                        if self.any_equal(*src, env, &input, &v)? {
                            found = true;
                            return Err(Exc::Cut(cut));
                        }
                        Ok(())
                    })
                })?;
                some(Value::Bool(found))
            }
            (Op::Add, [f]) => {
                let mut acc = Value::Null;
                let mut growth = Growth::new(self);
                self.each(*f, env, input, &mut |v| {
                    let a = std::mem::replace(&mut acc, Value::Null);
                    acc = value::add(a, v)?;
                    growth.step(&acc)
                })?;
                some(acc)
            }
            (Op::SortBy | Op::GroupBy | Op::UniqueBy | Op::MinBy | Op::MaxBy, [f]) => {
                let mut keys = vec![];
                iterate(input.clone(), false, &mut |v| {
                    keys.push(self.collect(*f, env, v)?);
                    Ok(())
                })?;
                some(builtins::by_key(op, input, keys)?)
            }
            (Op::WithEntries, [f]) => {
                let mut items = vec![];
                let entries = builtins::to_entries(&input)?;
                drop(input);
                iterate(entries, false, &mut |v| {
                    self.each(*f, env, v, &mut |v| {
                        items.push(v);
                        Ok(())
                    })
                })?;
                some(builtins::from_entries(&items)?)
            }
            (Op::IndexStream, _) => {
                let mut rows = vec![];
                let key = args[args.len() - 1];
                let mut push = |v| {
                    rows.push(v);
                    Ok(())
                };
                match args {
                    [s, _] => self.each(*s, env, input, &mut push)?,
                    _ => iterate(input, false, &mut push)?,
                }
                let mut o = Obj::new();
                for row in rows {
                    self.each(key, env, row.clone(), &mut |k| {
                        o.set(k.text(), row.clone());
                        Ok(())
                    })?;
                }
                some(Value::obj(o))
            }
            (Op::Pick, [f]) => {
                let mut acc = Value::Null;
                for p in self.collect_paths(*f, env, &input)? {
                    acc = paths::set(acc, &p, paths::get(&input, &p)?)?;
                }
                some(acc)
            }
            (Op::Debug, [f]) => {
                self.each(*f, env, input.clone(), &mut |v| {
                    builtins::debug(&v);
                    Ok(())
                })?;
                some(input)
            }
            (Op::Error, [f]) => match self.first(*f, env, input)? {
                Some(v) => Err(Exc::Err(v)),
                None => Ok(None),
            },
            (Op::HaltError, [f]) => match self.first(*f, env, input.clone())? {
                Some(c) => Err(builtins::halt_error(&input, &c)),
                None => Ok(None),
            },
            (Op::Nth, [n, f]) => {
                let Some(n) = self.one(*n, env, input.clone())? else {
                    return Ok(None);
                };
                self.nth(&n, *f, env, input)
            }
            (Op::Input, _) => match self.feed.borrow_mut().read()? {
                Some(v) => some(v),
                None => fail("break"),
            },
            (Op::InputFilename, _) => some(self.feed.borrow().filename()),
            (Op::InputLineNumber, _) => some(self.feed.borrow().line_number()),
            (Op::GetProgOrigin, _) => some(if self.prog.origin_dir.is_empty() {
                let d = std::env::current_dir().unwrap_or_default();
                Value::from(&*d.to_string_lossy())
            } else {
                Value::from(&*self.prog.origin_dir)
            }),
            (Op::GetJqOrigin, _) => some(Value::from(&*self.libs.origin.to_string_lossy())),
            (Op::GetSearchList, _) => {
                let dirs = self.libs.search(&Value::Null);
                let it = dirs.iter().map(|d| Value::from(&*d.to_string_lossy()));
                some(Value::arr(it.collect()))
            }
            (Op::Modulemeta, _) => match &input {
                Value::Str(s) => some(self.libs.meta(s)?),
                _ => fail("modulemeta input module name must be a string"),
            },
            (Op::Fromjson, _) => some(builtins::fromjson(&input, &mut self.keys.borrow_mut())?),
            (op, []) if builtins::selects(op) => Ok(builtins::is_kind(op, &input).then_some(input)),
            (_, []) => some(builtins::nullary(op, input)?),
            (_, [a]) => match self.one(*a, env, input.clone())? {
                Some(a) => some(builtins::unary(op, &input, &a)?),
                None => Ok(None),
            },
            // C functions evaluate their arguments from the last one back.
            (_, [a, b]) => {
                let Some(b) = self.one(*b, env, input.clone())? else {
                    return Ok(None);
                };
                let Some(a) = self.one(*a, env, input.clone())? else {
                    return Ok(None);
                };
                some(builtins::binary(op, input, a, b)?)
            }
            (_, [a, b, c, ..]) => {
                let Some(c) = self.one(*c, env, input.clone())? else {
                    return Ok(None);
                };
                let Some(b) = self.one(*b, env, input.clone())? else {
                    return Ok(None);
                };
                match self.one(*a, env, input)? {
                    Some(a) => some(crate::math::fma(&a, &b, &c)?),
                    None => Ok(None),
                }
            }
        }
    }

    fn any_equal(&self, id: Id, env: &Env, input: &Value, want: &Value) -> R<bool> {
        let mut found = false;
        self.until_cut(|cut| {
            self.each(id, env, input.clone(), &mut |v| {
                if value::eq(&v, want) {
                    found = true;
                    return Err(Exc::Cut(cut));
                }
                Ok(())
            })
        })?;
        Ok(found)
    }

    fn nth(&self, n: &Value, f: Id, env: &Env, input: Value) -> R<Option<Value>> {
        let mut got = None;
        self.until_cut(|cut| {
            self.counted(Op::Nth, n, f, env, input, &mut |v| {
                got = Some(v);
                Err(Exc::Cut(cut))
            })
        })?;
        Ok(got)
    }

    /// `limit`, `skip`, and `nth` over one count.
    fn counted(&self, op: Op, n: &Value, f: Id, env: &Env, input: Value, out: Out) -> R {
        let bound = builtins::count_bound(op, n)?;
        let mut run = |out: Out| self.each(f, env, input.clone(), out);
        counted(self, op, n, bound, &mut run, out)
    }

    fn call_many(&self, op: Op, args: &[Id], env: &Env, input: Value, out: Out) -> R {
        match (op, args) {
            (Op::Recurse, []) | (Op::RecurseDown, _) => recurse_tree(input, &mut 0, out),
            (Op::Recurse, [f, cond @ ..]) => self.recurse(*f, cond.first(), env, input, out),
            (Op::Select, [f]) => self.many(*f, env, input.clone(), &mut |c| {
                if c.truthy() {
                    out(input.clone())
                } else {
                    Ok(())
                }
            }),
            (Op::Path, [f]) => self.paths(*f, env, input, &mut |p| out(Value::arr(p.steps()))),
            (Op::Range, [n]) => self.each(*n, env, input, &mut |n| {
                builtins::range_bound(&n)?;
                self.range(Value::Int(0), &n, &Value::Int(1), out)
            }),
            (Op::Range, [a, b]) => self.each(*a, env, input.clone(), &mut |a| {
                self.each(*b, env, input.clone(), &mut |b| {
                    builtins::range_bound(&a)?;
                    builtins::range_bound(&b)?;
                    self.range(a.clone(), &b, &Value::Int(1), out)
                })
            }),
            (Op::Range, [a, b, c, ..]) => self.each(*a, env, input.clone(), &mut |a| {
                self.each(*b, env, input.clone(), &mut |b| {
                    self.each(*c, env, input.clone(), &mut |c| {
                        self.range(a.clone(), &b, &c, out)
                    })
                })
            }),
            (Op::Limit | Op::Skip, [n, f]) => self.each(*n, env, input.clone(), &mut |n| {
                self.counted(op, &n, *f, env, input.clone(), out)
            }),
            (Op::Nth, [n, f]) => self.each(*n, env, input.clone(), &mut |n| {
                self.nth(&n, *f, env, input.clone())?
                    .map_or(Ok(()), &mut *out)
            }),
            (Op::Repeat, [f]) => {
                for _ in 0..MAX_STEPS {
                    self.each(*f, env, input.clone(), out)?;
                }
                fail("repeat ran too long")
            }
            (Op::While | Op::Until, [c, f]) => self.looped(op, *c, *f, env, input, out),
            (Op::Inputs, _) => loop {
                let v = self.feed.borrow_mut().read()?;
                match v {
                    Some(v) => out(v)?,
                    None => return Ok(()),
                }
            },
            (Op::Combinations, []) => builtins::combinations(&input, None, out),
            (Op::Combinations, [n]) => {
                let mut total = 0;
                self.each(*n, env, input.clone(), &mut |n| {
                    total += builtins::pick_count(&n)?;
                    builtins::check_picks(total)
                })?;
                builtins::combinations(&input, Some(total), out)
            }
            (Op::Walk, [f]) => self.walk(*f, env, input, false, out),
            (Op::Paths | Op::LeafPaths, _) => {
                let leaves = op == Op::LeafPaths;
                paths::all(&input, None, &mut |p, v| {
                    if p.is_none() || (leaves && v.is_container()) {
                        return Ok(());
                    }
                    let path = || Value::arr(paths::unlink(p));
                    match args {
                        [f] => self.each(*f, env, v.clone(), &mut |c| {
                            if c.truthy() { out(path()) } else { Ok(()) }
                        }),
                        _ => out(path()),
                    }
                })
            }
            (Op::Tostream, _) => paths::tostream(&input, None, out),
            (Op::Fromstream, [f]) => {
                let mut partial = None;
                self.each(*f, env, input, &mut |e| {
                    builtins::from_event(&mut partial, &e)?.map_or(Ok(()), &mut *out)
                })
            }
            (Op::TruncateStream, [f]) => self.each(*f, env, Value::Null, &mut |e| {
                builtins::truncate_event(&input, &e)?.map_or(Ok(()), &mut *out)
            }),
            (Op::JoinIndex, [idx, key]) => {
                let mut rows: Option<Vec<Value>> = None;
                self.each(*idx, env, input.clone(), &mut |idx| {
                    if rows.is_none() {
                        let mut all = vec![];
                        iterate(input.clone(), false, &mut |v| {
                            all.push(v);
                            Ok(())
                        })?;
                        rows = Some(all);
                    }
                    let mut pairs = vec![];
                    for row in rows.iter().flatten() {
                        pairs.push(self.join_row(&idx, *key, env, row.clone())?);
                    }
                    out(Value::arr(pairs))
                })
            }
            (Op::JoinIndex, [idx, rows, key, join @ ..]) => {
                self.each(*idx, env, input.clone(), &mut |idx| {
                    self.each(*rows, env, input.clone(), &mut |row| {
                        let pair = self.join_row(&idx, *key, env, row)?;
                        match join.first() {
                            Some(j) => self.each(*j, env, pair, out),
                            None => out(pair),
                        }
                    })
                })
            }
            (_, [a]) => self.each(*a, env, input.clone(), &mut |a| {
                out(builtins::unary(op, &input, &a)?)
            }),
            (_, [a, b]) => self.each(*b, env, input.clone(), &mut |b| {
                self.each(*a, env, input.clone(), &mut |a| {
                    out(builtins::binary(op, input.clone(), a, b.clone())?)
                })
            }),
            (_, [a, b, c, ..]) => self.each(*c, env, input.clone(), &mut |c| {
                self.each(*b, env, input.clone(), &mut |b| {
                    self.each(*a, env, input.clone(), &mut |a| {
                        out(crate::math::fma(&a, &b, &c)?)
                    })
                })
            }),
            (op, []) if builtins::selects(op) => match builtins::is_kind(op, &input) {
                true => out(input),
                false => Ok(()),
            },
            (_, []) => out(builtins::nullary(op, input)?),
        }
    }

    fn join_row(&self, idx: &Value, key: Id, env: &Env, row: Value) -> R<Value> {
        let keys = self.collect(key, env, row.clone())?;
        let mut pair = vec![row];
        for k in keys {
            pair.extend(paths::step(idx.clone(), &k, false)?);
        }
        Ok(Value::arr(pair))
    }

    fn range(&self, from: Value, upto: &Value, by: &Value, out: Out) -> R {
        if let (Some(mut x), Some(end), Some(by)) = (from.as_f64(), upto.as_f64(), by.as_f64()) {
            let live = |x: f64| (by > 0.0 && x < end) || (by < 0.0 && x > end);
            if live(x) {
                out(from)?;
                x += by;
                while live(x) {
                    out(Value::Num(x))?;
                    x += by;
                }
            }
            return Ok(());
        }
        // Mixed operands follow jq's definition in terms of comparison and `+`.
        let dir = value::cmp(by, &Value::Int(0), Rule::Total);
        let mut v = from;
        for _ in 0..MAX_STEPS {
            let c = value::cmp(&v, upto, Rule::Total);
            if dir == Ordering::Equal || c != dir.reverse() {
                return Ok(());
            }
            out(v.clone())?;
            v = value::add(v, by.clone())?;
        }
        fail("range ran too long")
    }

    /// Preorder over the values `f` makes. The stack is explicit because a chain can be long.
    fn recurse(&self, f: Id, cond: Option<&Id>, env: &Env, input: Value, out: Out) -> R {
        let mut stack = vec![input];
        let mut held = Ok(());
        let mut growth = Growth::new(self);
        let mut steps = 0;
        while let Some(v) = stack.pop() {
            if steps >= MAX_STEPS {
                return fail("recurse ran too long");
            }
            steps += 1;
            out(v.clone())?;
            growth.step(&v)?;
            let mut kids = vec![];
            let r = self.each(f, env, v, &mut |c| match cond {
                Some(cond) => self.each(*cond, env, c.clone(), &mut |ok| {
                    if ok.truthy() {
                        kids.push(c.clone());
                    }
                    Ok(())
                }),
                None => {
                    kids.push(c);
                    Ok(())
                }
            });
            if r.is_err() {
                // The fault comes after the children made before it, and before everything else.
                stack.clear();
                held = r;
            }
            stack.extend(kids.into_iter().rev());
        }
        held
    }

    fn looped(&self, op: Op, cond: Id, step: Id, env: &Env, input: Value, out: Out) -> R {
        let name = op.name();
        let mut held = Ok(());
        let mut growth = Growth::new(self);
        // A state, and the outcomes of its condition still to act on, last one first.
        let mut stack: Vec<(Value, Option<Vec<bool>>)> = vec![(input, None)];
        let mut steps = 0;
        while let Some((v, flags)) = stack.pop() {
            if steps >= MAX_STEPS {
                return fail(format!("{name} ran too long"));
            }
            steps += 1;
            let mut flags = match flags {
                Some(f) => f,
                None => {
                    let mut got = vec![];
                    let r = self.each(cond, env, v.clone(), &mut |c| {
                        got.push(c.truthy());
                        Ok(())
                    });
                    if r.is_err() {
                        stack.clear();
                        held = r;
                    }
                    if op == Op::While {
                        got.retain(|b| *b);
                    }
                    got.reverse();
                    got
                }
            };
            let Some(hit) = flags.pop() else { continue };
            if hit {
                out(v.clone())?;
                if op == Op::Until {
                    if !flags.is_empty() {
                        stack.push((v, Some(flags)));
                    }
                    continue;
                }
            }
            growth.step(&v)?;
            let mut nexts = vec![];
            let mut state = v;
            if !flags.is_empty() {
                stack.push((state.clone(), Some(flags)));
            }
            let taken = std::mem::replace(&mut state, Value::Null);
            let r = self.each(step, env, taken, &mut |n| {
                nexts.push((n, None));
                Ok(())
            });
            if r.is_err() {
                stack.clear();
                held = r;
            }
            if nexts.len() + stack.len() + steps > MAX_STEPS {
                return fail(format!("{name} ran too long"));
            }
            stack.extend(nexts.into_iter().rev());
        }
        held
    }

    fn walk(&self, f: Id, env: &Env, v: Value, first: bool, out: Out) -> R {
        let rebuilt = match v {
            Value::Arr(a) => {
                let mut items = Vec::with_capacity(a.len());
                for v in take_rc(a) {
                    self.walk(f, env, v, false, &mut |v| {
                        items.push(v);
                        Ok(())
                    })?;
                }
                value::guard(Value::arr(items))?
            }
            Value::Obj(o) => {
                let mut items = Vec::with_capacity(o.len());
                for (k, v) in take_rc(o).into_items() {
                    self.walk(f, env, v, true, &mut |v| {
                        items.push((k.clone(), v));
                        Ok(())
                    })?;
                }
                value::guard(Value::obj(Obj::from_unique(items)))?
            }
            v => v,
        };
        // An object member keeps one output, as `map_values` does.
        if first {
            return self.first(f, env, rebuilt)?.map_or(Ok(()), out);
        }
        self.each(f, env, rebuilt, out)
    }
}

/// Receives a generator's outputs, which are values or path selections.
type Push<'a, T> = &'a mut dyn FnMut(T) -> R;

/// Applies a count to whatever `run` generates. Shared with path expressions.
pub fn counted<T>(
    run: &Run,
    op: Op,
    n: &Value,
    bound: builtins::Bound,
    source: &mut dyn FnMut(Push<T>) -> R,
    out: Push<T>,
) -> R {
    let bound = match bound {
        builtins::Bound::Bad => {
            // jq only subtracts from the count once a value arrives.
            return source(
                &mut |_| Err(value::arith_err(n, &Value::Num(1.0), "subtracted").into()),
            );
        }
        builtins::Bound::All => usize::MAX,
        builtins::Bound::Count(n) => n,
    };
    let mut seen = 0usize;
    if op == Op::Limit {
        if bound == 0 {
            return Ok(());
        }
        return run.until_cut(|cut| {
            source(&mut |v| {
                seen += 1;
                out(v)?;
                if seen >= bound {
                    return Err(Exc::Cut(cut));
                }
                Ok(())
            })
        });
    }
    source(&mut |v| {
        if seen < bound {
            seen += 1;
            return Ok(());
        }
        out(v)
    })
}

pub fn iterable(v: &Value) -> R {
    if v.is_container() {
        return Ok(());
    }
    fail(format!("Cannot iterate over {}", v.describe()))
}

pub fn iterate(v: Value, optional: bool, out: Out) -> R {
    match v {
        Value::Arr(a) => match Rc::try_unwrap(a) {
            Ok(a) => a.into_iter().try_for_each(out),
            Err(a) => a.iter().cloned().try_for_each(out),
        },
        Value::Obj(o) => match Rc::try_unwrap(o) {
            Ok(o) => o.into_items().into_iter().try_for_each(|x| out(x.1)),
            Err(o) => o.iter().try_for_each(|x| out(x.1.clone())),
        },
        _ if optional => Ok(()),
        v => iterable(&v),
    }
}

fn recurse_tree(v: Value, steps: &mut usize, out: Out) -> R {
    if *steps >= MAX_STEPS {
        return fail("recurse ran too long");
    }
    *steps += 1;
    if !v.is_container() {
        return out(v);
    }
    out(v.clone())?;
    iterate(v, true, &mut |c| recurse_tree(c, steps, out))
}

fn insert(o: &mut Obj, k: Value, v: Value) -> R {
    match k {
        Value::Str(k) => {
            o.set(k, v);
            Ok(())
        }
        k => fail(format!("Cannot use {} as object key", k.describe())),
    }
}

pub fn binary(op: Bin, a: Value, b: Value) -> R<Value> {
    let ord = |a: &Value, b: &Value| value::cmp(a, b, Rule::Relation);
    Ok(match op {
        Bin::Add => value::add(a, b)?,
        Bin::Sub => value::sub(a, b)?,
        Bin::Mul => value::mul(a, b)?,
        Bin::Div => value::div(a, b)?,
        Bin::Mod => value::modulo(a, b)?,
        Bin::Eq => Value::Bool(value::same(&a, &b)),
        Bin::Ne => Value::Bool(!value::same(&a, &b)),
        Bin::Lt => Value::Bool(ord(&a, &b) == Ordering::Less),
        Bin::Le => Value::Bool(ord(&a, &b) != Ordering::Greater),
        Bin::Gt => Value::Bool(ord(&a, &b) == Ordering::Greater),
        Bin::Ge => Value::Bool(ord(&a, &b) != Ordering::Less),
        Bin::And | Bin::Or | Bin::Alt => unreachable!("short-circuit operators run elsewhere"),
    })
}
