//! Subscripts, path edits, and the evaluation of filters as path expressions.
use crate::ast::{Bin, Id, Node, Origin};
use crate::builtins;
use crate::eval::{Env, Exc, Growth, MAX_STEPS, Out, R, Run, counted, fail, iterable};
use crate::json::MAX_TREE;
use crate::ops::Op;
use crate::value::{self, Obj, Rule, Value, preview, take_rc};
use std::cmp::Ordering;
use std::rc::Rc;

const MAX_INDEX: i64 = 536_870_911;
const BAD_SLICE: &str = "Array/string slice indices must be integers";

fn bad_index(owner: &Value, key: &Value) -> Exc {
    if matches!(key, Value::Obj(_)) && matches!(owner, Value::Arr(_) | Value::Str(_)) {
        return BAD_SLICE.into();
    }
    let (o, k) = (owner.kind(), key.kind());
    format!("Cannot index {o} with {k} ({})", preview(key, 29)).into()
}

pub fn slice_key(from: Value, to: Value) -> Value {
    Value::obj(Obj::from_unique(vec![
        ("start".into(), from),
        ("end".into(), to),
    ]))
}

/// The bounds of a `{"start":..,"end":..}` key, when both are null or numbers.
fn slice_of(key: &Value) -> Option<(Option<f64>, Option<f64>)> {
    let Value::Obj(o) = key else { return None };
    let bound = |k| match o.get(k)? {
        Value::Null => Some(None),
        v => v.as_f64().map(Some),
    };
    Some((bound("start")?, bound("end")?))
}

/// Resolves slice bounds against a length: the start rounds down and the end up.
fn resolve((from, to): (Option<f64>, Option<f64>), n: usize) -> (usize, usize) {
    let len = n as f64;
    let fix = |x: f64| if x < 0.0 { x + len } else { x };
    // Out-of-range casts saturate, and NaN is an open end.
    let lo = from
        .filter(|x| !x.is_nan())
        .map_or(0, |x| fix(x).floor() as usize);
    let hi = to
        .filter(|x| !x.is_nan())
        .map_or(n, |x| fix(x).ceil() as usize);
    (lo.min(n), hi.min(n))
}

fn int_of(key: &Value) -> i64 {
    match key {
        Value::Int(i) => *i,
        k => k.as_f64().map_or(0, |f| f as i64),
    }
}

/// An index counted from the end when negative; `None` outside the array or for NaN.
fn resolve_index(key: &Value, n: usize) -> Option<usize> {
    if key.as_f64().is_some_and(f64::is_nan) {
        return None;
    }
    let i = int_of(key);
    let at = if i < 0 { i.checked_add(n as i64)? } else { i };
    usize::try_from(at).ok().filter(|i| *i < n)
}

fn slice_str(s: &str, b: (Option<f64>, Option<f64>)) -> Value {
    if s.is_ascii() {
        let (lo, hi) = resolve(b, s.len());
        return Value::from(if lo < hi { &s[lo..hi] } else { "" });
    }
    let (lo, hi) = resolve(b, s.chars().count());
    if lo >= hi {
        return Value::from("");
    }
    let at = |n: usize| s.char_indices().nth(n).map_or(s.len(), |x| x.0);
    Value::from(&s[at(lo)..at(hi)])
}

/// `v[key]`. An optional step answers `None` where a plain one faults.
pub fn step(v: Value, key: &Value, optional: bool) -> R<Option<Value>> {
    let got = match (&v, key) {
        (Value::Obj(o), Value::Str(k)) => Some(o.get(k).cloned().unwrap_or(Value::Null)),
        (Value::Null, Value::Str(_) | Value::Obj(_)) => Some(Value::Null),
        (Value::Null, k) if k.is_num() => Some(Value::Null),
        (Value::Arr(a), k) if k.is_num() => {
            let i = resolve_index(k, a.len());
            Some(i.map_or(Value::Null, |i| a[i].clone()))
        }
        (Value::Arr(a), Value::Arr(sub)) => Some(builtins::positions(a, sub)),
        (Value::Arr(a), k) => slice_of(k).map(|b| {
            let (lo, hi) = resolve(b, a.len());
            Value::arr(a.get(lo..hi).unwrap_or(&[]).to_vec())
        }),
        (Value::Str(s), k) => slice_of(k).map(|b| slice_str(s, b)),
        _ => None,
    };
    match got {
        None if !optional => Err(bad_index(&v, key)),
        got => Ok(got),
    }
}

pub fn get(v: &Value, path: &[Value]) -> R<Value> {
    let mut cur = v.clone();
    for k in path {
        cur = step(cur, k, false)?.unwrap_or(Value::Null);
    }
    Ok(cur)
}

fn check_index(key: &Value) -> R {
    if key.as_f64().is_some_and(f64::is_nan) {
        return fail("Cannot set array element at NaN index");
    }
    let i = int_of(key);
    if i < 0 {
        return fail("Out of bounds negative array index");
    }
    if i > MAX_INDEX {
        return fail("Array index too large");
    }
    Ok(())
}

fn splice(mut a: Vec<Value>, lo: usize, hi: usize, part: Value) -> R<Value> {
    let Value::Arr(part) = part else {
        return fail("A slice of an array can only be assigned another array");
    };
    a.splice(lo..hi, take_rc(part));
    Ok(Value::arr(a))
}

/// Builds the containers a path names below a missing value.
fn build(path: &[Value], leaf: Value) -> R<Value> {
    for k in path {
        match k {
            Value::Str(_) => {}
            k if k.is_num() => check_index(k)?,
            k if slice_of(k).is_some() => {}
            Value::Obj(_) => return fail(BAD_SLICE),
            k => return Err(bad_index(&Value::Null, k)),
        }
    }
    path.iter().rev().try_fold(leaf, |v, k| match k {
        Value::Str(k) => Ok(Value::obj(Obj::from_unique(vec![(k.clone(), v)]))),
        k if k.is_num() => {
            let mut a = vec![Value::Null; int_of(k) as usize];
            a.push(v);
            Ok(Value::arr(a))
        }
        _ => splice(vec![], 0, 0, v),
    })
}

/// What an edit makes of the old value, and whether that counts as a write: a path that did not
/// exist is only created by a write.
pub type Edit<'a> = &'a mut dyn FnMut(Value) -> R<(Value, bool)>;

/// Blood writes several paths one after another through its general writer, which reads and
/// updates the old value before it finds out that a string's slice or a subarray cannot be written. `several`
/// asks for that order; the writer for one path refuses these first.
pub fn edit(v: Value, path: &[Value], several: bool, f: Edit) -> R<(Value, bool)> {
    if path.len() > MAX_TREE {
        return fail("Path too deep");
    }
    // An assigned slice joins the array around it.
    let above = path.len() - usize::from(matches!(path.last(), Some(Value::Obj(_))));
    edit_at(v, path, several, &mut |old| {
        let (new, wrote) = f(old)?;
        if wrote && (path.len() > 1000 || value::is_deep()) {
            value::note_deep(&new, above)?;
        }
        Ok((new, wrote))
    })
}

fn edit_at(v: Value, path: &[Value], several: bool, f: Edit) -> R<(Value, bool)> {
    let Some((k, rest)) = path.split_first() else {
        return f(v);
    };
    match (v, k) {
        (Value::Null, _) => {
            let (leaf, wrote) = f(Value::Null)?;
            Ok(if wrote {
                (build(path, leaf)?, true)
            } else {
                (Value::Null, false)
            })
        }
        (Value::Obj(mut rc), Value::Str(k)) => {
            let o = Rc::make_mut(&mut rc);
            if let Some(i) = o.find(k) {
                let old = std::mem::replace(o.at_mut(i), Value::Null);
                let (new, wrote) = edit_at(old, rest, several, f)?;
                *o.at_mut(i) = new;
                return Ok((Value::Obj(rc), wrote));
            }
            let (leaf, wrote) = f(Value::Null)?;
            if wrote {
                o.push_new(k.clone(), build(rest, leaf)?);
            }
            Ok((Value::Obj(rc), wrote))
        }
        (Value::Arr(mut rc), k) if k.is_num() => {
            let a = Rc::make_mut(&mut rc);
            if let Some(i) = resolve_index(k, a.len()) {
                let old = std::mem::replace(&mut a[i], Value::Null);
                let (new, wrote) = edit_at(old, rest, several, f)?;
                a[i] = new;
                return Ok((Value::Arr(rc), wrote));
            }
            let (leaf, wrote) = f(Value::Null)?;
            if wrote {
                check_index(k)?;
                let child = build(rest, leaf)?;
                a.resize(int_of(k) as usize, Value::Null);
                a.push(child);
            }
            Ok((Value::Arr(rc), wrote))
        }
        (Value::Arr(a), Value::Arr(sub)) => {
            if several && !f(get(&builtins::positions(&a, sub), rest)?)?.1 {
                return Ok((Value::Arr(a), false));
            }
            fail("Cannot update field at array index of array")
        }
        (Value::Arr(a), k) if slice_of(k).is_some() => {
            let (lo, hi) = resolve(slice_of(k).unwrap_or_default(), a.len());
            let hi = hi.max(lo);
            let part = Value::arr(a[lo..hi].to_vec());
            let (new, wrote) = edit_at(part, rest, several, f)?;
            if !wrote {
                return Ok((Value::Arr(a), false));
            }
            Ok((splice(take_rc(a), lo, hi, new)?, true))
        }
        (Value::Str(s), k) if slice_of(k).is_some() => {
            if several {
                let part = slice_str(&s, slice_of(k).unwrap_or_default());
                if !f(get(&part, rest)?)?.1 {
                    return Ok((Value::Str(s), false));
                }
            }
            fail("Cannot update string slices")
        }
        (v, k) => {
            if matches!(v, Value::Null) {
                // jq reads through null, so the new value is computed before the key is refused.
                edit_at(Value::Null, rest, several, f)?;
            }
            Err(bad_index(&v, k))
        }
    }
}

pub fn set(v: Value, path: &[Value], leaf: Value) -> R<Value> {
    let mut leaf = Some(leaf);
    let done = edit(v, path, false, &mut |_| {
        Ok((leaf.take().unwrap_or(Value::Null), true))
    })?;
    Ok(done.0)
}

fn check_removal(v: &Value, k: &Value) -> R {
    let kind = k.kind();
    match v {
        Value::Obj(_) if matches!(k, Value::Str(_)) => Ok(()),
        Value::Obj(_) => fail(format!("Cannot delete {kind} field of object")),
        Value::Arr(_) if k.is_num() || slice_of(k).is_some() => Ok(()),
        Value::Arr(_) if matches!(k, Value::Obj(_)) => fail(BAD_SLICE),
        Value::Arr(_) => fail(format!("Cannot delete {kind} element of array")),
        Value::Null => Ok(()),
        v => fail(format!("Cannot delete fields from {}", v.kind())),
    }
}

/// jq's order on two path steps. `None` is a tie between NaN steps, which ends the comparison of
/// two paths: later steps do not reorder them.
fn step_order(a: &Value, b: &Value) -> Option<Ordering> {
    match value::cmp(a, b, Rule::Relation) {
        Ordering::Less if value::cmp(b, a, Rule::Relation).is_lt() => None,
        c => Some(c),
    }
}

/// `delpaths`: inside each container the deletions below its keys run first, in key order, and
/// then its own keys go all at once.
pub fn delete(v: Value, mut ps: Vec<Vec<Value>>) -> R<Value> {
    if ps.iter().any(|p| p.len() > MAX_TREE) {
        return fail("Path too deep");
    }
    builtins::stable_sort(&mut ps, |a, b| {
        for (x, y) in a.iter().zip(b) {
            match step_order(x, y) {
                Some(Ordering::Equal) => {}
                Some(c) => return c,
                None => return Ordering::Equal,
            }
        }
        a.len().cmp(&b.len())
    });
    let same = |a: &[Value], b: &[Value]| a.iter().zip(b).all(|(x, y)| value::eq(x, y));
    ps.dedup_by(|b, a| b.len() >= a.len() && same(a, b));
    match ps.first() {
        None => Ok(v),
        Some(p) if p.is_empty() => Ok(Value::Null),
        _ => delete_at(v, &ps, 0),
    }
}

fn delete_at(mut v: Value, ps: &[Vec<Value>], at: usize) -> R<Value> {
    let mut leaves = vec![];
    let mut i = 0;
    while i < ps.len() {
        let k = &ps[i][at];
        let n = ps[i..]
            .iter()
            .take_while(|p| value::eq(&p[at], k))
            .count()
            .max(1);
        let group = &ps[i..i + n];
        i += n;
        if group[0].len() == at + 1 {
            leaves.push(k);
            continue;
        }
        v = match (v, k) {
            (Value::Null, _) => Value::Null,
            (Value::Str(_), k) if slice_of(k).is_some() => {
                return fail("Cannot delete fields from string");
            }
            // The edit reports no write, so nothing missing is created.
            (Value::Arr(a), k) if slice_of(k).is_some() => {
                let (lo, hi) = resolve(slice_of(k).unwrap_or_default(), a.len());
                let hi = hi.max(lo);
                let part = delete_at(Value::arr(a[lo..hi].to_vec()), group, at + 1)?;
                splice(take_rc(a), lo, hi, part)?
            }
            (v, k) => {
                let one = std::slice::from_ref(k);
                edit_at(v, one, false, &mut |c| {
                    Ok((delete_at(c, group, at + 1)?, false))
                })?
                .0
            }
        };
    }
    for k in &leaves {
        check_removal(&v, k)?;
    }
    if leaves.is_empty() {
        return Ok(v);
    }
    match v {
        Value::Obj(mut rc) => {
            let o = Rc::make_mut(&mut rc);
            let mut gone = vec![false; o.len()];
            for k in leaves {
                if let Value::Str(k) = k
                    && let Some(i) = o.find(k)
                {
                    gone[i] = true;
                }
            }
            o.retain(|i| !gone[i]);
            Ok(Value::Obj(rc))
        }
        Value::Arr(mut rc) => {
            let a = Rc::make_mut(&mut rc);
            let mut gone = vec![false; a.len()];
            for k in leaves {
                if let Some(b) = slice_of(k) {
                    let (lo, hi) = resolve(b, a.len());
                    if lo < hi {
                        gone[lo..hi].fill(true);
                    }
                } else if let Some(i) = resolve_index(k, a.len()) {
                    gone[i] = true;
                }
            }
            let mut i = 0;
            a.retain(|_| {
                i += 1;
                !gone[i - 1]
            });
            Ok(Value::Arr(rc))
        }
        v => Ok(v),
    }
}

// ---- path expressions

pub struct Link {
    key: Value,
    up: Trail,
}
/// The steps so far, shared between the branches of a generator.
pub type Trail = Option<Rc<Link>>;

fn push(up: &Trail, key: Value) -> Trail {
    Some(Rc::new(Link {
        key,
        up: up.clone(),
    }))
}

pub fn unlink(t: &Trail) -> Vec<Value> {
    let (mut v, mut t) = (vec![], t);
    while let Some(l) = t {
        v.push(l.key.clone());
        t = &l.up;
    }
    v.reverse();
    v
}

fn each_child(v: &Value, f: &mut dyn FnMut(Value, &Value) -> R) -> R {
    match v {
        Value::Arr(a) => (0..a.len()).try_for_each(|i| f(Value::len(i), &a[i])),
        Value::Obj(o) => o.iter().try_for_each(|(k, v)| f(Value::Str(k.clone()), v)),
        _ => Ok(()),
    }
}

/// Every node in preorder with its path, the root first.
pub fn all(v: &Value, at: Trail, f: &mut dyn FnMut(&Trail, &Value) -> R) -> R {
    f(&at, v)?;
    each_child(v, &mut |k, c| all(c, push(&at, k), f))
}

pub fn tostream(v: &Value, at: Trail, out: Out) -> R {
    let mut last = None;
    each_child(v, &mut |k, c| {
        let p = push(&at, k);
        last = Some(p.clone());
        tostream(c, p, out)
    })?;
    match last {
        Some(p) => out(Value::arr(vec![Value::arr(unlink(&p))])),
        None => out(Value::arr(vec![Value::arr(unlink(&at)), v.clone()])),
    }
}

/// A selection: the tracked path, the value there, and `.` when it is no longer that value.
#[derive(Clone)]
pub struct Sel {
    trail: Trail,
    at: Value,
    off: Option<Value>,
}
type Each<'a> = &'a mut dyn FnMut(Sel) -> R;

impl Sel {
    pub fn steps(&self) -> Vec<Value> {
        unlink(&self.trail)
    }
    fn cur(&self) -> &Value {
        self.off.as_ref().unwrap_or(&self.at)
    }
    /// jq compares by identity, which holds for equal null and boolean values.
    fn with(&self, v: Value) -> Sel {
        let same = matches!(v, Value::Null | Value::Bool(_)) && value::eq(&v, &self.at);
        Sel {
            off: (!same).then_some(v),
            ..self.clone()
        }
    }
    fn down(&self, key: Value, at: Value) -> Sel {
        Sel {
            trail: push(&self.trail, key),
            at,
            off: None,
        }
    }
    fn access(&self, key: &Value, optional: bool) -> R<Option<Sel>> {
        if let Some(v) = &self.off {
            return fail(format!(
                "Invalid path expression near attempt to access element {} of {}",
                preview(key, 29),
                preview(v, 29)
            ));
        }
        let got = step(self.at.clone(), key, optional)?;
        Ok(got.map(|v| self.down(key.clone(), v)))
    }
    fn iterate(&self, optional: bool, out: Each) -> R {
        if let Some(v) = &self.off {
            return fail(format!(
                "Invalid path expression near attempt to iterate through {}",
                preview(v, 29)
            ));
        }
        if !optional {
            iterable(&self.at)?;
        }
        each_child(&self.at, &mut |k, c| out(self.down(k, c.clone())))
    }
}

impl Run {
    /// The paths that a filter selects in `input`.
    pub fn paths(&self, id: Id, env: &Env, input: Value, out: Each) -> R {
        let root = Sel {
            trail: None,
            at: input,
            off: None,
        };
        self.sel(id, env, root, &mut |s| match &s.off {
            Some(v) => fail(format!(
                "Invalid path expression with result {}",
                preview(v, 29)
            )),
            None => out(s),
        })
    }

    fn sel(&self, id: Id, env: &Env, s: Sel, out: Each) -> R {
        // Subexpressions see `.`, whether or not it still is the tracked value.
        let on = |id: Id, f: Out| self.each(id, env, s.cur().clone(), f);
        match self.prog.node(id) {
            Node::Identity => out(s),
            Node::Var { .. } if self.prog.origins[id as usize] == Origin::Input => out(s),
            Node::Var { .. } if self.prog.origins[id as usize] == Origin::Selected => {
                out(Sel { off: None, ..s })
            }
            Node::Index { key, optional } => s.access(key, *optional)?.map_or(Ok(()), out),
            Node::Iterate { optional } => s.iterate(*optional, out),
            Node::Pipe(a, b) => self.sel(*a, env, s, &mut |s| self.stage(*b, env, s, out)),
            Node::Comma(a, b) => {
                self.sel(*a, env, s.clone(), out)?;
                self.sel(*b, env, s, out)
            }
            Node::DynIndex {
                target,
                key,
                optional,
            } => on(*key, &mut |k| {
                self.sel(*target, env, s.clone(), &mut |t| {
                    t.access(&k, *optional)?.map_or(Ok(()), &mut *out)
                })
            }),
            Node::DynSlice {
                target,
                from,
                to,
                optional,
            } => self.bounds(from, to, env, s.cur(), &mut |k| {
                self.sel(*target, env, s.clone(), &mut |t| {
                    t.access(&k, *optional)?.map_or(Ok(()), &mut *out)
                })
            }),
            Node::If(c, t, e) => on(*c, &mut |c| {
                let arm = if c.truthy() { *t } else { *e };
                self.sel(arm, env, s.clone(), out)
            }),
            Node::Try(body, handler) => {
                let mark = self.new_cut();
                let r = self.sel(*body, env, s.clone(), &mut |v| {
                    self.deeper(2, || out(v).map_err(|e| e.passing(mark)))
                });
                match (Exc::caught(r, mark)?, handler) {
                    (Some(e), Some(h)) => self.sel(*h, env, s.with(e), out),
                    _ => Ok(()),
                }
            }
            Node::Binary(Bin::Alt, a, b) => {
                let mut seen = false;
                self.sel(*a, env, s.clone(), &mut |v| {
                    if !v.cur().truthy() {
                        return Ok(());
                    }
                    seen = true;
                    out(v)
                })?;
                if seen {
                    return Ok(());
                }
                self.sel(*b, env, s, out)
            }
            Node::Bind(e, pat, body) => on(*e, &mut |v| {
                self.destructure(pat, env, v, &mut |inner| {
                    self.sel(*body, inner, s.clone(), out)
                })
            }),
            Node::CallUser { func, holder, args } => self.called(|| {
                self.with_call(*func, *holder, args, env, s.cur(), &mut |inner| {
                    self.sel(self.prog.funcs[*func].body, inner, s.clone(), out)
                })
            }),
            Node::CallParam { holder, slot, .. } => {
                let (body, inner) = self.param(env, *holder, *slot);
                self.called(|| self.sel(*body, inner, s, out))
            }
            Node::Call(op, args) => self.sel_call(id, *op, args, env, s, out),
            _ => on(id, &mut |v| out(s.with(v))),
        }
    }

    /// A later stage of a pipe. A generator there stays live while the rest of the pipe runs, so
    /// it is charged like a recursive call.
    fn stage(&self, id: Id, env: &Env, s: Sel, out: Each) -> R {
        match self.prog.node(id) {
            Node::Identity
            | Node::Pipe(..)
            | Node::Index { .. }
            | Node::Literal(_)
            | Node::Global(_)
            | Node::Var { .. }
            | Node::Call(Op::Empty | Op::Debug | Op::Stderr, _) => self.sel(id, env, s, out),
            _ => self.deeper(3, || self.sel(id, env, s, out)),
        }
    }

    fn sel_call(&self, id: Id, op: Op, args: &[Id], env: &Env, s: Sel, out: Each) -> R {
        let on = |id: Id, f: Out| self.each(id, env, s.cur().clone(), f);
        match (op, args) {
            (Op::Empty, _) => Ok(()),
            (Op::Recurse, []) | (Op::RecurseDown, _) => self.sel_tree(s, out),
            (Op::Recurse, [f, cond @ ..]) => {
                let mut growth = Growth::new(self);
                self.sel_recurse(*f, cond.first(), env, s, &mut growth, out)
            }
            (Op::While | Op::Until, [c, f]) => self.sel_loop(op, *c, *f, env, s, out),
            (Op::Repeat, [f]) => {
                for _ in 0..MAX_STEPS {
                    self.sel(*f, env, s.clone(), out)?;
                }
                fail("repeat ran too long")
            }
            (Op::First, []) => s.access(&Value::Int(0), false)?.map_or(Ok(()), out),
            (Op::Last, []) => s.access(&Value::Int(-1), false)?.map_or(Ok(()), out),
            (Op::Nth, [n]) => on(*n, &mut |k| s.access(&k, false)?.map_or(Ok(()), &mut *out)),
            (Op::First, [f]) => self.until_cut(|cut| {
                self.sel(*f, env, s, &mut |v| {
                    self.deeper(2, || out(v))?;
                    Err(Exc::Cut(cut))
                })
            }),
            (Op::Limit | Op::Skip | Op::Nth, [n, f]) => on(*n, &mut |n| {
                let bound = builtins::count_bound(op, &n)?;
                let mut source = |f2: Each| self.sel(*f, env, s.clone(), f2);
                if op != Op::Nth {
                    let mut left = match bound {
                        builtins::Bound::Count(n) if op == Op::Limit => n,
                        _ => usize::MAX,
                    };
                    return counted(self, op, &n, bound, &mut source, &mut |v| {
                        // A retried pattern may come back after the last output failed.
                        left = left.saturating_sub(1);
                        if left == 0 {
                            return self.deeper(2, || out(v));
                        }
                        out(v)
                    });
                }
                self.until_cut(|cut| {
                    counted(self, op, &n, bound, &mut source, &mut |v| {
                        self.deeper(2, || out(v))?;
                        Err(Exc::Cut(cut))
                    })
                })
            }),
            (Op::Getpath, [p]) => on(*p, &mut |p| {
                let Value::Arr(ks) = &p else {
                    return fail("Path must be specified as an array");
                };
                let v = get(s.cur(), ks)?;
                if s.off.is_some() {
                    return out(s.with(v));
                }
                let trail = ks.iter().fold(s.trail.clone(), |t, k| push(&t, k.clone()));
                out(Sel {
                    trail,
                    at: v,
                    off: None,
                })
            }),
            (Op::Select, [f]) => on(*f, &mut |c| {
                if c.truthy() { out(s.clone()) } else { Ok(()) }
            }),
            (op, _) if builtins::selects(op) => {
                if builtins::is_kind(op, s.cur()) {
                    return out(s);
                }
                Ok(())
            }
            (Op::Debug | Op::Stderr, _) => {
                on(id, &mut |_| Ok(()))?;
                out(s)
            }
            _ => on(id, &mut |v| out(s.with(v))),
        }
    }

    fn sel_tree(&self, s: Sel, out: Each) -> R {
        out(s.clone())?;
        if s.off.is_none() && !s.at.is_container() {
            return Ok(());
        }
        s.iterate(false, &mut |c| self.sel_tree(c, out))
    }

    fn sel_recurse(
        &self,
        f: Id,
        cond: Option<&Id>,
        env: &Env,
        s: Sel,
        growth: &mut Growth,
        out: Each,
    ) -> R {
        out(s.clone())?;
        growth.step(s.cur())?;
        self.called(|| {
            self.sel(f, env, s, &mut |c| match cond {
                Some(cond) => self.each(*cond, env, c.cur().clone(), &mut |ok| {
                    if ok.truthy() {
                        return self.sel_recurse(f, Some(cond), env, c.clone(), growth, out);
                    }
                    Ok(())
                }),
                None => self.sel_recurse(f, None, env, c, growth, out),
            })
        })
    }

    fn sel_loop(&self, op: Op, cond: Id, f: Id, env: &Env, s: Sel, out: Each) -> R {
        self.each(cond, env, s.cur().clone(), &mut |c| {
            if c.truthy() {
                out(s.clone())?;
            }
            if c.truthy() == (op == Op::Until) {
                return Ok(());
            }
            self.called(|| {
                self.sel(f, env, s.clone(), &mut |n| {
                    self.sel_loop(op, cond, f, env, n, out)
                })
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_round_outwards_and_clamp() {
        assert_eq!(resolve((Some(1.2), Some(2.5)), 5), (1, 3));
        assert_eq!(resolve((Some(-2.0), None), 5), (3, 5));
        assert_eq!(resolve((Some(-9.0), Some(f64::MAX)), 5), (0, 5));
        assert_eq!(resolve((Some(f64::NAN), Some(f64::NAN)), 5), (0, 5));
    }
}
